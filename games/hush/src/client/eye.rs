//! What the delver sees with, and the hands in front of it. The hands are posed from the
//! same clock the rules strike by: a blade is where it looks to be when it lands.

use super::{
    Play,
    actors::{Bits, rgb},
    garb,
    steel,
    options::{Options, Set},
    scene::v3,
};
use crate::{
    data::{
        arms::{Element, Path, Weapon},
        gear::What,
        lords,
        magic::Work,
        regions::{Layout, REGIONS},
    },
    sim::{Fx, foe::{Act, State}, hero::{self, Do}, map::{Prop, ahead, toward, turn}, works::ART_WIND},
};
use bevy::{camera::RenderTarget, core_pipeline::tonemapping::Tonemapping, light::NotShadowCaster, prelude::*};
use oz_engine::{art::Art, retro::Retro};
use oz_input::hands::{Devices, LookStick};
use std::f32::consts::{PI, TAU};
use oz_core::noise::smooth;
use oz_engine::sculpt::Shape;

/// How near the mist comes to the eye.
const MIST_BEGINS_METRES: f32 = 3.0;
/// The hands are drawn this small and this near, so that no wall can cut them.
const HANDS: f32 = 0.30;
/// Seconds the last of the stair takes, on the way in; how far off it is at most; and how much
/// it goes up for each metre along.
const ARRIVE: f32 = 1.7;
const LANDING: f32 = 3.2;
const STEEP: f32 = 1.05;
/// Degrees the view narrows while a guardian shows itself.
const CLOSER: f32 = 13.0;
pub const HIGH: f32 = 1.64;
/// Metres from the middle of a hall within which its fires light one's way, and how much they do.
const HALL_GLOWS: f32 = 26.0;
const BY_THE_FIRES: f32 = 420.0;
const ON_THE_STAGE: f32 = 520.0;

#[derive(Resource, Default)]
pub struct Eye {
    pub at: Vec3,
    pub turn: Quat,
    pub yaw: f32,
    pub pitch: f32,
    pub fov: f32,
    stick: LookStick,
    before: Vec2,
    after: Vec2,
    walked: f32,
    /// How far it is to a wall ahead, up to a little way.
    gap: f32,
    /// How far into a run the hands are.
    run: f32,
    lean: f32,
    shake: f32,
    knock: Vec2,
    /// Which way the blade is going across the picture, and how hard it carries the head with it.
    pub slash: Vec2,
    carry: Vec2,
    /// How hard the blade was stopped, or the guard was struck.
    jar: f32,
    guard: f32,
    landed: bool,
    pub bleed: f32,
    /// How far the lamps are out, and how red the hour is.
    pub gloom: f32,
    /// How many of the bowls of the hall one is in burn, 0..1.
    fires: f32,
    /// How much of the light of a play there is, 0..1: see [`Play::staged`].
    shown: f32,
    /// Seconds of the stair still to come, and which way it lies.
    arrive: f32,
    stair: Vec2,
    pub hour: f32,
    /// Down on hands and knees, 0..1.
    low: f32,
    /// How far into water the feet are, 0..1.
    wade: f32,
    punch: f32,
    sway: Vec2,
    /// How fast it went forward a frame ago, and how much of the change is still in the hands.
    went: f32,
    heave: f32,
    /// Seconds with nothing to do.
    idle: f32,
    /// Which way it looked a frame ago: yaw, pitch.
    looked: Vec2,
    held: Option<super::beings::Outfit>,
    /// How much of what a weapon does is owed to the air about it.
    shed: f32,
    hand: Option<Pose>,
    left: Option<Pose>,
    last_t: f32,
    /// How long what is in the right hand is.
    long: f32,
    drift: f32,
    /// How used to the dark the eyes are, 0 to 1.
    dark: f32,
}

/// `fov` is measured side to side on a window of this shape.
const WIDE_SCREEN: f32 = 16.0 / 9.0;
/// How far into a dodge the head is lowest.
const DODGE_PEAK: f32 = 0.35;
/// Seconds something takes to come into the hand.
const FLOURISH: f32 = 0.46;
/// Seconds of nothing to do before what is in the hand is looked at, how long that takes, and
/// how often it is done.
const IDLES_FROM: f32 = 7.0;
const LOOKS_FOR: f32 = 3.4;
const IDLES_EVERY: f32 = 16.0;

#[derive(Component)]
pub struct WorldEye;
#[derive(Component)]
pub struct Hands;
#[derive(Component)]
pub struct Right;
#[derive(Component)]
pub struct Left;
#[derive(Component)]
pub struct Glimmer;
#[derive(Component)]
pub struct HandLamp;

/// How much brighter the lamp is for a photograph.
const FLASH: f32 = 2.4;

#[derive(Component)]
pub struct Moon;

/// Every colour the world may be: ramps from the dark up, as an old card would have them.
const INKS: [u32; 46] = [
    0x050407, 0x0c0a10, 0x15121a, 0x201c26, 0x2d2833, 0x3d3742, 0x504a54, 0x6a636a, 0x878080, 0xa8a19a, // stone
    0x1a0f0c, 0x2b1911, 0x432718, 0x5f3a20, 0x80522c, 0xa3713e, 0xc4965a, 0xe0bf86, 0xf4e4bc, // wood, sand, bone
    0x8a4a12, 0xc27318, 0xeca233, 0xffd878, // lamplight
    0x2a0709, 0x4d0d11, 0x7d181a, 0xb03028, 0xdc5e48, // blood
    0x0b1410, 0x14241b, 0x203a29, 0x32583a, 0x4f7f4c, 0x82aa62, // moss
    0x080c18, 0x0f172b, 0x192645, 0x283d66, 0x3f618f, 0x6a95b8, 0xaad2dc, // night, water
    0x1a0e26, 0x33194a, 0x5a2f7c, 0x8f5ab0, 0xc89ad8, // what should not be there
];

#[derive(Resource)]
pub struct Target(pub Handle<Image>);

#[derive(Clone, Copy)]
struct Pose {
    at: Vec3,
    /// Yaw (left), pitch (up), and roll of the wrist, in degrees.
    turn: Vec3,
}

const fn pose(x: f32, y: f32, z: f32, yaw: f32, pitch: f32, roll: f32) -> Pose {
    Pose { at: Vec3::new(x, y, z), turn: Vec3::new(yaw, pitch, roll) }
}

impl Pose {
    fn to(self, other: Self, t: f32) -> Self {
        Self { at: self.at.lerp(other.at, t), turn: self.turn.lerp(other.turn, t) }
    }
    /// The same, by the other hand.
    fn mirror(self) -> Self {
        Self { at: self.at * Vec3::new(-1.0, 1.0, 1.0), turn: self.turn * Vec3::new(-1.0, 1.0, -1.0) }
    }
    fn quat(self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.turn.x.to_radians(), self.turn.y.to_radians(), self.turn.z.to_radians())
    }
    fn place(self) -> Transform {
        Transform { translation: self.at, rotation: self.quat(), scale: Vec3::ONE }
    }
}

fn rest(w: Weapon) -> Pose {
    match w {
        Weapon::Bow => pose(0.16, -0.30, -0.74, 6.0, 2.0, -24.0),
        Weapon::Spear | Weapon::Halberd => pose(0.36, -0.36, -0.42, 7.0, 11.0, 0.0),
        Weapon::Staff => pose(0.38, -0.44, -0.62, 10.0, 58.0, -6.0),
        Weapon::Crossbow => pose(0.34, -0.30, -0.60, 6.0, 8.0, -8.0),
        Weapon::Rapier => pose(0.40, -0.40, -0.66, 12.0, 26.0, -10.0),
        Weapon::Flail => pose(0.42, -0.30, -0.68, 8.0, -34.0, 0.0),
        Weapon::Greatblade | Weapon::Scythe | Weapon::Maul => pose(0.52, -0.52, -0.80, 20.0, 58.0, -14.0),
        Weapon::Handbell => pose(0.36, -0.30, -0.66, 8.0, -52.0, 0.0),
        Weapon::Lantern => pose(0.38, -0.26, -0.66, 6.0, -48.0, 0.0),
        Weapon::Dagger | Weapon::Hooks => pose(0.34, -0.32, -0.58, 14.0, 34.0, -14.0),
        _ => pose(0.50, -0.46, -0.76, 16.0, 56.0, -12.0),
    }
}

/// How a weapon's own blows differ from the common one: how wide they go, how far ahead of the
/// hand, how much the wrist turns over, and how high.
struct Style {
    wide: f32,
    reach: f32,
    wrist: f32,
    lift: f32,
}

fn style(w: Weapon) -> Style {
    let s = |wide, reach, wrist, lift| Style { wide, reach, wrist, lift };
    match w {
        // Close in, quick, all wrist.
        Weapon::Dagger | Weapon::Hooks => s(0.72, 0.05, 1.25, 0.05),
        Weapon::Shortsword => s(0.86, 0.02, 1.10, 0.02),
        // From the fingers, at arm's length.
        Weapon::Rapier => s(0.66, -0.12, 0.80, 0.04),
        // Heads that want to go on: wide, low, and slow to turn.
        Weapon::Axe | Weapon::Mace | Weapon::Flail => s(1.12, 0.03, 0.85, -0.03),
        Weapon::Greatblade | Weapon::Scythe | Weapon::Maul => s(1.18, -0.04, 1.0, -0.05),
        _ => s(1.0, 0.0, 1.0, 0.0),
    }
}

/// How something comes into the hand, `t` seconds after it was asked for.
fn flourish(w: Weapon, t: f32) -> Pose {
    let k = (t / FLOURISH).clamp(0.0, 1.0);
    let (ease, over) = (1.0 - (1.0 - k).powi(3), (k * PI).sin());
    match w {
        // Once round the finger, and caught.
        Weapon::Dagger | Weapon::Hooks | Weapon::Shortsword => pose(-0.04 * over, 0.06 * over, 0.0, 0.0, (ease - 1.0) * 360.0, 0.0),
        // Up before the face, and out.
        Weapon::Sword | Weapon::Rapier => pose(-0.22 * over, 0.12 * over, 0.08 * over, 10.0 * over, 34.0 * over, 70.0 * over),
        // Rolled over in the palm.
        Weapon::Axe | Weapon::Mace | Weapon::Handbell => pose(0.0, 0.05 * over, 0.0, -14.0 * over, 18.0 * over, (1.0 - ease) * 180.0),
        // Let hang, and swung up once.
        Weapon::Flail | Weapon::Lantern => pose(0.02 * over, -0.05 * over, 0.04 * over, 0.0, -46.0 * over, 0.0),
        // A turn from end to end.
        Weapon::Staff | Weapon::Spear => pose(-0.10 * over, 0.05 * over, 0.0, (1.0 - ease) * -150.0, 20.0 * over, 0.0),
        // Heaved up, and it wants to go on past.
        _ => pose(0.03 * over, -0.09 * over, 0.06 * over, 12.0 * over, -26.0 * over, 10.0 * over),
    }
}

/// Drawn back, where it lands, and where it ends.
fn blow(path: Path, w: Weapon) -> [Pose; 3] {
    let own = style(w);
    let mut all = usual_blow(path, w);
    if path != Path::Shot {
        for p in &mut all {
            p.at = Vec3::new(p.at.x * own.wide, p.at.y + own.lift, p.at.z + own.reach);
            p.turn.z *= own.wrist;
        }
    }
    all
}

fn usual_blow(path: Path, w: Weapon) -> [Pose; 3] {
    let long = if matches!(w, Weapon::Greatblade | Weapon::Scythe | Weapon::Maul | Weapon::Halberd) { 1.0 } else { 0.0 };
    match path {
        Path::Right => [pose(0.60, -0.10, -0.42, -72.0 - long * 14.0, 26.0, -70.0), pose(0.10, -0.16, -0.72, 6.0, 4.0, -88.0), pose(-0.44, -0.26, -0.48, 86.0, -10.0, -98.0)],
        Path::Left => [pose(-0.42, -0.06, -0.46, 78.0 + long * 10.0, 24.0, 72.0), pose(0.04, -0.16, -0.72, -4.0, 4.0, 88.0), pose(0.58, -0.28, -0.46, -80.0, -12.0, 98.0)],
        Path::Over => [pose(0.26, 0.16, -0.30, 8.0, 118.0, -8.0), pose(0.08, -0.10, -0.74, 6.0, 8.0, 0.0), pose(0.00, -0.50, -0.56, 6.0, -52.0, 4.0)],
        Path::Slam => [pose(0.16, 0.26, -0.24, 4.0, 138.0, 0.0), pose(0.04, -0.14, -0.76, 3.0, 2.0, 0.0), pose(0.02, -0.52, -0.62, 2.0, -48.0, 0.0)],
        Path::Up => [pose(0.34, -0.60, -0.36, -6.0, -58.0, -20.0), pose(0.10, -0.20, -0.72, 4.0, 12.0, -10.0), pose(-0.06, 0.18, -0.46, 14.0, 104.0, 0.0)],
        Path::Thrust => [pose(0.34, -0.24, -0.08, 5.0, 5.0, -30.0), pose(0.08, -0.14, -1.02, 3.0, 2.0, -60.0), pose(0.10, -0.16, -0.94, 4.0, 3.0, -60.0)],
        Path::Spin => [pose(0.62, -0.16, -0.36, -104.0, 10.0, -84.0), pose(0.08, -0.18, -0.74, 8.0, 0.0, -90.0), pose(-0.52, -0.22, -0.34, 128.0, -4.0, -94.0)],
        Path::Shot => match w {
            Weapon::Bow => [pose(0.02, -0.12, -0.80, 2.0, 0.0, -8.0), pose(0.02, -0.12, -0.78, 2.0, 3.0, -8.0), pose(0.10, -0.24, -0.76, 4.0, -4.0, -18.0)],
            Weapon::Crossbow => [pose(0.12, -0.17, -0.56, 3.0, 2.0, -4.0), pose(0.10, -0.15, -0.62, 3.0, 1.0, 0.0), pose(0.16, -0.12, -0.46, 4.0, 24.0, 0.0)],
            _ => [pose(0.40, -0.16, -0.40, 4.0, 84.0, -8.0), pose(0.16, -0.20, -0.80, 4.0, 14.0, 0.0), pose(0.14, -0.30, -0.74, 4.0, -8.0, 0.0)],
        },
    }
}

/// Where the weapon is, this long into a blow.
fn swing(w: Weapon, path: Path, t: f32, wind: f32, rest_for: f32) -> Pose {
    let home = rest(w);
    let [back, mid, end] = blow(path, w);
    let draw = wind * 0.58;
    if t < draw {
        let k = 1.0 - (1.0 - t / draw).powi(3);
        let mut p = home.to(back, k);
        if w == Weapon::Flail {
            // Its head goes once round on the way.
            let a = (1.0 - t / draw) * TAU;
            p.at += Vec3::new(a.sin() * 0.07, (1.0 - a.cos()) * 0.04, 0.0);
            p.turn.z += a.to_degrees();
        }
        return p;
    }
    if t < wind {
        let k = (t - draw) / (wind - draw);
        return back.to(mid, k * k);
    }
    let after = t - wind;
    let through = (rest_for * 0.30).min(0.11);
    if after < through {
        let k = 1.0 - (1.0 - after / through).powi(2);
        return mid.to(end, k);
    }
    end.to(home, smooth((after - through - rest_for * 0.10) / (rest_for * 0.6)))
}

pub fn set_up(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let target = images.add(oz_engine::present::target_image(640, 360));
    commands.insert_resource(Target(target.clone()));
    commands.insert_resource(oz_engine::retro::Palette(&INKS));
    commands.spawn((Moon, DirectionalLight { color: Color::srgb(0.55, 0.68, 1.0), illuminance: 0.0, shadow_maps_enabled: false, ..default() }, bevy::light::CascadeShadowConfigBuilder { num_cascades: 1, maximum_distance: 30.0, ..default() }.build(), Transform::from_xyz(-0.45, 0.62, -0.78).looking_at(Vec3::ZERO, Vec3::Y)));
    commands.insert_resource(GlobalAmbientLight { color: Color::srgb(0.6, 0.7, 1.0), brightness: 30.0, ..default() });
    commands
        .spawn((
            WorldEye, Camera3d::default(), Camera { order: 0, clear_color: ClearColorConfig::Custom(Color::BLACK), ..default() }, RenderTarget::Image(target.into()),
            Projection::Perspective(PerspectiveProjection { fov: 1.2, near: 0.03, far: 340.0, ..default() }), Msaa::Off, Tonemapping::Reinhard, Retro::default(),
            DistanceFog { color: Color::BLACK, falloff: FogFalloff::Linear { start: 4.0, end: 30.0 }, ..default() }, Transform::default(),
        ))
        .with_children(|eye| {
            eye.spawn((HandLamp, PointLight { intensity: 0.0, range: 16.0, radius: 2.2, shadow_depth_bias: 0.12, shadow_normal_bias: 1.4, ..default() }, Transform::from_xyz(-0.26, 0.22, 0.05)));
            eye.spawn((Hands, Transform::from_scale(Vec3::splat(HANDS)), Visibility::Inherited)).with_children(|hands| {
                hands.spawn((Right, Transform::default(), Visibility::Inherited));
                hands.spawn((Left, Transform::default(), Visibility::Inherited));
                // Its own small light: the hands are never lost in the dark.
                hands.spawn((Glimmer, PointLight { intensity: 0.0, range: 0.9, radius: 0.0, ..default() }, Transform::from_xyz(-0.25, 0.3, 0.1)));
            });
        });
}

/// Turns the head. Runs before the rules, so a blow goes where one looks.
pub fn look(time: Res<Time>, d: Res<Devices>, o: Res<Options>, mut play: ResMut<Play>, mut eye: ResMut<Eye>) {
    let eye = &mut *eye;
    let dt = time.delta_secs();
    let Some(game) = &play.game else { return };
    if play.fx.contains(&Fx::Enter) || play.later.contains(&Fx::Enter) {
        (eye.yaw, eye.pitch) = (game.body.yaw, 0.0);
    }
    if game.paused() || play.aside() || game.dying.is_some() {
        return;
    }
    let up = if o.on(Set::Invert) { -1.0 } else { 1.0 };
    let by = d.mouse * 0.0022 * (o.part(Set::Mouse) * 2.0);
    eye.stick.deadzone = o.part(Set::Dead);
    // On a pad the view drags a little over whatever is in the middle of it.
    let near = game.foes.iter().filter(|f| d.is_pad() && f.shows() && f.alive() && f.awake()).filter_map(|f| {
        let to = f.at - game.body.at;
        let (far, off) = (to.length(), turn(eye.yaw, toward(to)).abs());
        (far < 9.0 && off < (f.wide() * 1.2 / far.max(0.6)).atan() + 0.05).then_some(())
    }).next().is_some();
    let drag = if near { 1.0 - 0.6 * o.part(Set::Magnet) } else { 1.0 };
    let push = eye.stick.turn(o.sticks(&d).1, 2.0 * drag, dt) * Vec2::new(o.part(Set::StickX), o.part(Set::StickY));
    // (What has gone up is let go of until it is down again.)
    let lock = game.body.lock.and_then(|id| game.foes.iter().find(|f| f.id == id)).filter(|f| !f.airborne());
    let free = if lock.is_some() { 0.25 } else { 1.0 };
    eye.yaw -= (by.x + push.x) * free;
    eye.pitch = (eye.pitch - (by.y + push.y) * up * free).clamp(-1.35, 1.35);
    if let Some(foe) = lock {
        let to = foe.at - game.body.at;
        // It is shown to you; you are not thrown round to it.
        let k = 1.0 - (-if matches!(foe.state, State::Show { act: Act::Entrance, .. }) { 3.4 } else { 11.0 } * dt).exp();
        eye.yaw += turn(eye.yaw, toward(to)) * k;
        let want = f32::atan2(foe.tall() * 0.62 - HIGH, to.length().max(1.2)).clamp(-0.5, 0.5);
        eye.pitch += (want - eye.pitch) * k;
    } else if let Some(to) = meant_for(game).filter(|_| d.is_pad() && o.n(Set::Swing) > 0) {
        // The arm knows who it was for.
        eye.yaw += turn(eye.yaw, to) * (1.0 - (-9.0 * o.part(Set::Swing) * dt).exp());
    } else if d.is_pad() && push == Vec2::ZERO && game.body.pace.length() > 1.0 {
        // On a pad, walking levels the head by itself.
        eye.pitch *= (-1.2 * dt).exp();
    }
    eye.yaw = eye.yaw.rem_euclid(TAU);
    let look = (eye.yaw, eye.pitch);
    play.look = look;
}

/// Seconds it takes to leave one's own eyes when a guardian is to be looked at.
const LEAVES: f32 = 0.9;

/// The shares of an entrance at which it is looked at from somewhere else.
const FROM_AFAR: f32 = 0.34;
const FROM_CLOSE: f32 = 0.66;

/// How much of the way in it comes meanwhile, and how many metres to either side have to be free
/// of pillars for it not to look past one.
const COMES_IN: f32 = 0.38;
const LOOKS_PAST: f32 = 1.7;

/// How far off, at most `far`, something can be looked at from with nothing sliding across it on
/// the way in.
fn room_to_look(floor: &crate::sim::map::Floor, at: Vec2, way: Vec2, far: f32) -> f32 {
    let open = |out: f32| [-LOOKS_PAST, 0.0, LOOKS_PAST].iter().all(|side| floor.sees(at, at + way * out + way.perp() * *side));
    let all_the_way = |far: f32| (0..=8).all(|n| open(far * (1.0 - COMES_IN * n as f32 / 8.0)));
    (0..12).map(|n| far * (1.0 - n as f32 * 0.06)).find(|far| all_the_way(*far)).unwrap_or(far)
}

/// Where an entrance is looked at from, and what is looked at, `k` of the way to the shout. First
/// from high up by the door, the whole hall with the bowls taking fire along it; then close by its
/// feet, coming up it as it gets up; then from in front, from the floor, so that it stands over
/// everything.
fn staged(floor: &crate::sim::map::Floor, lord: &crate::sim::foe::Foe, hero: Vec2, k: f32) -> (Vec3, Vec3) {
    let tall = lord.tall().max(1.4);
    let front = (hero - lord.at).normalize_or(Vec2::Y);
    let door = floor.hall.map(|(_, gate)| crate::sim::map::Floor::middle(gate) - lord.at).filter(|d| d.length() < 40.0);
    let (way, out, high, look) = if k < FROM_AFAR {
        // Down and in, slowly.
        let k = smooth(k / FROM_AFAR);
        let far = door.map_or(13.0, |d| d.length() - 4.2);
        let way = door.map_or(front, |d| d.normalize_or(front));
        (way, room_to_look(floor, lord.at, way, far) * (1.0 - COMES_IN * k), 3.3 - 1.7 * k, tall * (0.75 - 0.10 * k))
    } else if k < FROM_CLOSE {
        let k = smooth((k - FROM_AFAR) / (FROM_CLOSE - FROM_AFAR));
        (Vec2::from_angle(2.3 - 1.2 * k).rotate(front), tall * 0.55 + 1.2, 0.25 + tall * 0.55 * k, tall * (0.25 + 0.60 * k))
    } else {
        let k = ((k - FROM_CLOSE) / (1.0 - FROM_CLOSE)).clamp(0.0, 1.0);
        (Vec2::from_angle(-0.55 + 0.75 * k).rotate(front), tall * (1.55 - 0.45 * k) + 1.2, 0.30, tall * (0.62 + 0.10 * k))
    };
    from_there(floor, lord.at, way, out, high, look)
}

/// Its end: from in front and low, going round it and back, so that what gets out of it has room.
fn ending(floor: &crate::sim::map::Floor, lord: &crate::sim::foe::Foe, hero: Vec2, t: f32) -> (Vec3, Vec3) {
    let tall = lord.tall().max(1.4);
    let front = (hero - lord.at).normalize_or(Vec2::Y);
    let (k, burst) = (smooth(t / lords::BURST), smooth((t - lords::BURST) / 0.25));
    let way = Vec2::from_angle(0.9 - 1.1 * k).rotate(front);
    from_there(floor, lord.at, way, tall * (1.15 + 0.35 * k + 0.5 * burst) + 1.6, 0.35 + 0.5 * k, tall * (0.62 - 0.12 * k))
}

fn from_there(floor: &crate::sim::map::Floor, at: Vec2, way: Vec2, out: f32, high: f32, look: f32) -> (Vec3, Vec3) {
    // Never from inside a wall.
    let out = (0..10).map(|n| out * (1.0 - n as f32 * 0.08)).find(|r| floor.sees(at, at + way * (r + 0.4))).unwrap_or(out * 0.25);
    (v3(at + way * out, high), v3(at, look))
}

/// Which way whatever a blow just begun was meant for lies, if there is any doubt.
fn meant_for(game: &crate::sim::Game) -> Option<f32> {
    let b = &game.body;
    if !matches!(b.now, Do::Strike { .. }) || b.t > 0.24 {
        return None;
    }
    let reach = game.weapon().facts();
    let far = if reach.shot > 0.0 { 13.0 } else { reach.reach + 1.6 };
    game.foes.iter().filter(|f| f.shows() && f.alive() && !f.tame).filter_map(|f| {
        let to = f.at - b.at;
        let (gap, way) = (to.length() - f.wide(), toward(to));
        let off = turn(b.yaw, way).abs();
        (gap < far && off < if reach.shot > 0.0 { 0.16 } else { 0.75 }).then_some((off + gap * 0.12, way))
    }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, way)| way)
}

/// Keeps where the feet were, so that between two steps of the rules one is between them.
pub fn stepped(play: Res<Play>, mut eye: ResMut<Eye>) {
    let Some(game) = &play.game else { return };
    if play.fx.contains(&Fx::Enter) {
        (eye.before, eye.after) = (game.body.at, game.body.at);
        eye.held = None;
    } else if play.steps > 0 {
        eye.before = if play.steps == 1 { eye.after } else { eye.after.lerp(game.body.at, 0.5) };
        eye.after = game.body.at;
        if eye.before.distance(eye.after) > 3.0 {
            eye.before = eye.after;
        }
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn see(
    time: Res<Time>, play: Res<Play>, o: Res<Options>, mut eye: ResMut<Eye>, mut bits: ResMut<Bits>, mut ambient: ResMut<GlobalAmbientLight>, mut moon: Query<&mut DirectionalLight, With<Moon>>,
    mut camera: Query<(&mut Transform, &mut Projection, &mut DistanceFog, &mut Retro), With<WorldEye>>,
    dread: Res<super::watchers::Dread>, mut lamp: Query<&mut PointLight, (With<HandLamp>, Without<Glimmer>)>, mut glimmer: Query<&mut PointLight, (With<Glimmer>, Without<HandLamp>)>,
    mut hands: Query<&mut Visibility, With<Hands>>, mut sky: Query<&mut Camera, With<WorldEye>>, worth: Res<super::lod::Worth>,
    mut right: Query<&mut Transform, (With<Right>, Without<WorldEye>, Without<Left>)>, mut left: Query<&mut Transform, (With<Left>, Without<WorldEye>, Without<Right>)>,
) {
    let (dt, now) = (time.delta_secs(), time.elapsed_secs());
    let Ok((mut place, mut projection, mut fog, mut retro)) = camera.single_mut() else { return };
    let eye = &mut *eye;
    let Some(floor) = play.floor() else { return };
    let region = &REGIONS[floor.region];
    let town = floor.number == 0;
    // The dark of the place.
    let (dark, sight, glow) = if town { ([0.150, 0.172, 0.180], 74.0, 1.0) } else { (region.fog, region.sight, region.glow) };
    fog.color = Color::srgb(dark[0], dark[1], dark[2]);
    if let Ok(mut c) = sky.single_mut() {
        // Under the open sky the mist goes all the way up.
        c.clear_color = ClearColorConfig::Custom(if town || region.layout == Layout::Snow { Color::srgb(dark[0], dark[1], dark[2]) } else { Color::BLACK });
    }
    fog.falloff = FogFalloff::Linear { start: MIST_BEGINS_METRES, end: sight };
    let tint = Vec3::from(dark).normalize_or(Vec3::ONE);
    ambient.color = Color::srgb(0.45 + tint.x * 0.55, 0.45 + tint.y * 0.55, 0.45 + tint.z * 0.55);
    // The eyes get used to the dark: without the lamp there is less to see, and never nothing.
    let lamp_on = play.game.as_ref().is_none_or(|g| g.save.lamp && g.save.oil > 0.0);
    eye.dark += (if lamp_on || town { 0.0 } else { 1.0 } - eye.dark) * (1.0 - (-dt * if lamp_on { 5.0 } else { 0.9 }).exp());
    ambient.brightness = if town { 300.0 } else { 190.0 * glow.sqrt() * (1.0 - eye.dark) + eye.dark * (430.0 + 62.0 * glow) };
    // The bowls light a hall as far up as it goes: each that burns is so much less of the dark.
    if let Some(g) = play.game.as_ref().filter(|g| g.floor.hall.is_some_and(|(middle, _)| middle.distance(g.body.at) < HALL_GLOWS)) {
        let (all, lit) = g.floor.props.iter().filter(|p| p.prop == Prop::Brazier).fold((0, 0), |(all, lit), p| (all + 1, lit + i32::from(p.used)));
        eye.fires += (lit as f32 / all.max(1) as f32 - eye.fires) * (1.0 - (-2.5 * dt).exp());
    } else {
        eye.fires = 0.0;
    }
    // And while a guardian has the picture to itself there is light enough to see its hall by.
    let shows = f32::from(u8::from(play.staged()));
    eye.shown += (shows - eye.shown) * (1.0 - (-3.0 * dt).exp());
    ambient.brightness += BY_THE_FIRES * eye.fires + ON_THE_STAGE * eye.shown;
    ambient.color = Color::from(ambient.color.to_linear().mix(&LinearRgba::rgb(1.0, 0.62, 0.36), 0.55 * eye.fires));
    if let Ok(mut m) = moon.single_mut() {
        m.shadow_maps_enabled = town && o.on(Set::Shadows) && worth.moon_shadows();
        m.illuminance = if town { 900.0 } else if matches!(region.layout, Layout::Streets | Layout::Fair) { 260.0 } else if region.layout == Layout::Snow { 620.0 } else if region.layout == Layout::Islands { 160.0 } else { 0.0 };
    }
    retro.enabled = f32::from(u8::from(o.on(Set::Inks) || o.on(Set::Dither)));
    retro.keep = o.part(Set::Inks);
    retro.lift = o.part(Set::Bright);
    let odd = play.game.as_ref().and_then(|g| g.strange_for());
    let (gloom, hour) = match odd {
        Some((crate::sim::omen::Strange::Blackout, t)) => (1.0 - crate::sim::omen::lamplight(t), 0.0),
        Some((crate::sim::omen::Strange::RedHour, _)) => (0.0, 1.0),
        Some((crate::sim::omen::Strange::Toll | crate::sim::omen::Strange::Bearers | crate::sim::omen::Strange::Stampede, _)) => (0.22, 0.0),
        Some((crate::sim::omen::Strange::Kneel, _)) => (0.45, 0.0),
        _ => (0.0, 0.0),
    };
    // The lamps go down for a guardian, as they do for anybody with a name.
    let lord = play.game.as_ref().and_then(|g| g.lord_shows());
    let gloom = match lord {
        Some((_, Act::Entrance, t, long)) => 0.5 * smooth(t / 0.8) * (1.0 - smooth((t - long + 0.6) / 0.3)),
        Some((_, Act::Turn, t, _)) => 0.65 * (1.0 - smooth((t - lords::TURN_BREAKS) / 0.2)),
        _ => gloom,
    };
    eye.gloom += (gloom - eye.gloom) * (1.0 - (-3.0 * dt).exp());
    eye.hour += (hour - eye.hour) * (1.0 - (-1.2 * dt).exp());
    retro.lift *= 1.0 - 0.42 * eye.gloom;
    if retro.colours < 1.0 {
        retro.colours = INKS.len() as f32;
    }
    retro.strength = o.part(Set::Dither) * 1.4;
    retro.grain = 0.0;
    retro.time = now;
    retro.contrast = 1.12;
    retro.shadows = Vec3::ONE.lerp(tint * 1.3, 0.35);
    retro.highlights = Vec3::new(1.02, 1.0, 0.96).lerp(Vec3::new(1.35, 0.52, 0.44), eye.hour);
    retro.shadows = retro.shadows.lerp(Vec3::new(1.5, 0.35, 0.30), eye.hour * 0.8);
    let show = |v: &mut Query<&mut Visibility, With<Hands>>, on: bool| {
        if let Ok(mut v) = v.single_mut() {
            v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
        }
    };

    let Some(game) = &play.game else {
        // The title: once round the well, slowly, for ever.
        eye.drift += dt;
        let well = Vec3::new(96.0, 0.0, 69.0);
        let a = eye.drift * 0.025 + 0.9;
        eye.at = well + Vec3::new(a.cos() * 17.0, 3.4, a.sin() * 17.0);
        *place = Transform::from_translation(eye.at).looking_at(well + Vec3::Y * 4.4, Vec3::Y);
        eye.turn = place.rotation;
        if let Projection::Perspective(p) = &mut *projection {
            p.fov = 0.95;
        }
        (retro.edge_a, retro.aberration) = (0.0, 0.0);
        show(&mut hands, false);
        for mut l in lamp.iter_mut().chain(&mut glimmer) {
            l.intensity = 0.0;
        }
        return;
    };
    let b = &game.body;
    for fx in &play.fx {
        match fx {
            Fx::Shake(k) => eye.shake = eye.shake.max(*k),
            Fx::Knock(way) => {
                // To the right, and ahead: the rules have turned it to face as one does.
                eye.knock += *way * 0.06;
            }
            Fx::Bleed(k) => eye.bleed = eye.bleed.max(*k),
            Fx::Harm { great, mine: true, .. } => {
                eye.punch = eye.punch.max(if *great { 0.05 } else { 0.018 });
                if matches!(b.now, Do::Strike { .. }) && game.weapon() != Weapon::Bow {
                    // A blade that meets something slows, and the arm behind it feels that.
                    let k = if *great { 1.0 } else { 0.55 };
                    eye.jar = eye.jar.max(k);
                    eye.carry += eye.slash * 0.030 * k;
                }
            }
            Fx::Cry(_) => eye.punch = -0.16,
            Fx::Sound(crate::sim::Snd::Block, None) => eye.guard = 1.0,
            Fx::Sound(crate::sim::Snd::Perfect, _) => (eye.guard, eye.punch) = (-0.8, 0.045),
            _ => {}
        }
    }
    let shake = o.part(Set::Shake);
    eye.shake *= (-7.0 * dt).exp();
    eye.knock *= (-9.0 * dt).exp();
    eye.punch *= (-12.0 * dt).exp();
    eye.carry *= (-10.0 * dt).exp();
    eye.guard *= (-11.0 * dt).exp();
    if game.hitstop <= 0.0 {
        eye.jar *= (-13.0 * dt).exp();
    }
    eye.bleed *= (-1.8 * dt).exp();

    let at = eye.before.lerp(eye.after, play.between);
    let speed = b.pace.length();
    // The rules are kept sixty times a second; what is seen of them is drawn between.
    let held = game.hitstop > 0.0 || game.paused();
    let between = |t: f32| if held { t } else { (t + (play.between - 1.0) * crate::sim::game::STEP).max(0.0) };
    let done = between(b.t);
    if matches!(b.now, Do::Stand | Do::Strike { .. } | Do::Cast { .. } | Do::Art { .. }) && !held {
        eye.walked += speed * dt;
    }
    let running = speed > crate::sim::hero::WALK * 1.15 && matches!(b.now, Do::Stand) && !b.blocking;
    eye.run += (f32::from(u8::from(running)) - eye.run) * (1.0 - (-9.0 * dt).exp());
    let gait = (speed / 5.0).min(1.3) * o.part(Set::Bob);
    let step = eye.walked * 1.9;
    let bob = Vec3::new((step).sin() * 0.022, (step * 2.0).cos().abs() * 0.034 - 0.017, 0.0) * gait;
    // On hands and knees.
    eye.low += (if game.down.is_some() { 1.0 } else { 0.0 } - eye.low) * (1.0 - (-5.0 * dt).exp());
    let mut high = HIGH - eye.low * 0.95;
    let mut roll = -(step).sin() * 0.0035 * gait;
    let side = ahead(b.yaw).perp();
    let mut lean = -b.pace.dot(side) * 0.0045;
    let (mut dip, mut rush) = (0.0, 0.0);
    if let Do::Dodge { way } = b.now {
        // Quick away, and slower to settle.
        let k = done / crate::sim::hero::DODGE;
        let k = if k < DODGE_PEAK { (k / DODGE_PEAK * PI / 2.0).sin() } else { ((k - DODGE_PEAK) / (1.0 - DODGE_PEAK) * PI / 2.0).cos().max(0.0) };
        // A slide goes nearly to the floor, and stays there longer.
        let k = if b.slides { smooth(done / 0.10) * (1.0 - smooth((done / crate::sim::hero::DODGE - 0.62) / 0.38)) } else { k };
        high -= if b.slides { 0.80 } else { 0.28 } * k;
        if b.slides {
            roll += 0.05 * k;
        }
        lean -= way.dot(side) * 0.07 * k;
        rush = k * 3.0;
        dip = -way.dot(ahead(b.yaw)) * 0.05 * k;
    }
    eye.lean += (lean - eye.lean) * (1.0 - (-12.0 * dt).exp());
    roll += eye.lean;
    eye.wade += (f32::from(u8::from(floor.tile_at(at) == crate::sim::map::Tile::Water)) - eye.wade) * (1.0 - (-8.0 * dt).exp());
    high -= 0.22 * eye.wade;
    let mut pitch = eye.pitch + dip;
    // One arrives by the stair: the last few steps of it, and then the floor.
    if play.fx.contains(&Fx::Enter) {
        let below = game.floor.find(|p| p == Prop::Up).map(|i| game.floor.props[i].at).filter(|up| up.distance(b.at) < LANDING);
        (eye.arrive, eye.stair) = (if below.is_some() { ARRIVE } else { 0.0 }, below.map_or(Vec2::ZERO, |up| (up - b.at).normalize_or_zero()));
    }
    let mut down = Vec3::ZERO;
    if eye.arrive > 0.0 && !game.paused() {
        eye.arrive -= dt;
        let left = (eye.arrive / ARRIVE).clamp(0.0, 1.0);
        let back = LANDING * 0.85 * left * (1.2 - 0.2 * left);
        // A step at a time, each with a little weight to it.
        let steps = (back - 1.5).max(0.0) * STEEP / 0.3;
        down = v3(eye.stair * back, (steps.floor() + smooth(steps.fract())) * 0.3);
        pitch -= 0.16 * (left * PI).sin();
        roll += (steps * PI).sin() * 0.012;
    }
    if let Some(t) = game.dying {
        let k = smooth(between(t) / 1.4);
        high += (0.28 - high) * k;
        roll += 1.1 * k;
        pitch += 0.4 * k;
    }
    let n = |k: f32| (now * k).sin() * (now * k * 0.61 + 1.7).sin();
    let quake = Vec3::new(n(61.0), n(53.0), n(47.0)) * eye.shake.min(1.4) * 0.045 * shake;
    let level = Quat::from_rotation_y(eye.yaw);
    let own_eyes = v3(at, high);
    eye.at = v3(at, high) + down + level * (bob + quake);
    eye.turn = Quat::from_euler(EulerRot::YXZ, eye.yaw - (eye.knock.x * 0.55 + eye.carry.x) * shake + quake.x * 0.4, pitch - (eye.knock.y * 0.65 - eye.carry.y) * shake + quake.y * 0.5, roll + (eye.knock.x * 0.5 - eye.carry.x * 0.8) * shake);
    if let Some((lord, _, t, long)) = lord.filter(|_| play.staged()) {
        let (from, to) = staged(floor, lord, at, t / (long - lords::SHOUT));
        // Out of one's own head, quickly; and back into it all at once, with the shout.
        let k = smooth(t / LEAVES);
        let turn = Transform::from_translation(from).looking_at(to, Vec3::Y).rotation;
        eye.at = own_eyes.lerp(from, k) + turn * quake * 0.5;
        eye.turn = eye.turn.slerp(turn, k);
        // The bowls are lit behind one's back, too: one looks the right way when it is over.
        eye.yaw = toward(lord.at - at);
        eye.pitch = 0.05;
    }
    if let Some((lord, t)) = game.lord_ends().filter(|_| play.staged()) {
        let (from, to) = ending(floor, lord, at, t);
        let k = smooth(t / LEAVES) * (1.0 - smooth((t - lords::BURST - lords::SEEN_OUT + LEAVES) / LEAVES));
        let turn = Transform::from_translation(from).looking_at(to, Vec3::Y).rotation;
        eye.at = own_eyes.lerp(from, k) + turn * quake * 0.5;
        eye.turn = eye.turn.slerp(turn, k);
    }
    *place = Transform::from_translation(eye.at).with_rotation(eye.turn);
    let wide = (o.n(Set::View) as f32 + rush + 5.0 * ((speed - hero::WALK) / (hero::RUN - hero::WALK)).clamp(0.0, 1.0) - eye.punch * 90.0 - lord.filter(|l| l.1 == Act::Entrance).map_or(0.0, |(_, _, t, long)| CLOSER * smooth(t / (long * 0.7)) * (1.0 - smooth((t - long + lords::SHOUT) / 0.12)))).to_radians();
    eye.fov += (wide - eye.fov) * (1.0 - (-14.0 * dt).exp());
    if eye.fov < 0.3 {
        eye.fov = wide;
    }
    if let Projection::Perspective(p) = &mut *projection {
        // `fov` is measured side to side on a 16:9 window.
        p.fov = eye.vertical();
    }
    // Red at the edges when hurt; gold while there is an answer to give.
    let low = (1.0 - b.life / b.max_life * 3.2).clamp(0.0, 1.0) * (0.55 + 0.2 * (now * 4.0).sin());
    let red = eye.bleed.max(low);
    let answer = (b.answer / 0.6).clamp(0.0, 1.0) * 0.35;
    let slow = if game.crawl > 0.0 { 0.45 } else { 0.0 };
    if red > answer.max(slow) {
        (retro.edge_r, retro.edge_g, retro.edge_b, retro.edge_a) = (0.62, 0.02, 0.03, red * 0.62);
    } else if slow > 0.0 {
        (retro.edge_r, retro.edge_g, retro.edge_b, retro.edge_a) = (0.35, 0.55, 0.85, slow);
    } else {
        (retro.edge_r, retro.edge_g, retro.edge_b, retro.edge_a) = (1.0, 0.72, 0.3, answer);
    }
    retro.aberration = (eye.shake * 0.5).min(0.8) * shake;
    retro.saturation = if game.crawl > 0.0 { 0.35 } else if b.unseen > 0.0 { 0.4 } else { 0.74 };

    // The lamp.
    let lit = game.save.lamp && game.save.oil > 0.0;
    let flick = 0.95 + 0.05 * n(7.0) + 0.03 * n(17.0) - eye.gloom * (0.15 + 0.3 * n(23.0).max(0.0));
    let low = (game.save.oil * 6.0).min(1.0) * 0.6 + 0.4;
    // Right against a wall there is not much for it to do.
    // One at the side of the view counts for less than one straight ahead: less of it is seen.
    let gap = [(0.0, 1.0), (0.45, 1.25), (-0.45, 1.25), (0.85, 1.7), (-0.85, 1.7)].into_iter().map(|(way, less)| {
        (1..28).map(|i| i as f32 * 0.1).find(|k| !floor.tile_at(at + ahead(eye.yaw + way) * *k).sees()).unwrap_or(2.8) * less
    }).fold(2.8, f32::min);
    eye.gap += (gap - eye.gap) * (1.0 - (-8.0 * dt).exp());
    // Its softness (its `radius`) does most of this; what is left is for the eye to get used to.
    let near_wall = (0.3 + eye.gap / 2.7 * 0.7).min(1.0) * (1.0 - dread.dip * 0.93);
    if let Ok(mut l) = lamp.single_mut() {
        l.color = Color::srgb(1.0, 0.86, 0.70);
        l.color = if lit { l.color } else { Color::srgb(0.62, 0.74, 1.0) };
        l.intensity = if lit { 1_600_000.0 * flick * low * near_wall * if play.photo { FLASH } else { 1.0 } } else { 60_000.0 + 330_000.0 * eye.dark };
        l.range = if lit { 25.0 } else { 19.0 };
        l.shadow_maps_enabled = o.on(Set::Shadows) && lit && worth.lamp_shadows();
    }
    if let Ok(mut l) = glimmer.single_mut() {
        l.color = if lit || town { Color::srgb(1.0, 0.90, 0.78) } else { Color::srgb(0.6, 0.7, 1.0) };
        l.intensity = if lit { 150_000.0 * flick } else if town { 40_000.0 } else { 700.0 };
    }

    // Setting off, and pulling up: the hands are late for both.
    let went = b.pace.dot(ahead(b.yaw));
    if dt > 0.0 && !held {
        eye.heave += (went - eye.went).clamp(-1.5, 1.5) * 0.16;
        eye.idle = if matches!(b.now, Do::Stand) && speed < 0.2 && !b.blocking && (Vec2::new(eye.yaw, eye.pitch) - eye.looked).length() < 0.002 && b.since_blow > 1.0 { eye.idle + dt } else { 0.0 };
    }
    eye.went = went;
    eye.heave *= (-7.5 * dt).exp();

    // The hands.
    show(&mut hands, !play.photo && !(play.staged() && game.lord_ends().is_some()) && !matches!(lord, Some((_, Act::Entrance, t, long)) if t < long - lords::SHOUT) && game.dying.is_none() && !game.paused() && !play.aside());
    let w = game.weapon();
    let home = rest(w);
    let mut hand = home;
    let mut quick = 16.0;
    let mut cutting = false;
    let mut other: Option<Pose> = None;
    let mut spun = 0.0;
    if let Do::Strike { blow: n, heavy, .. } = b.now {
        let (facts, wind, rest_for) = game.timing(n, heavy);
        let made = game.swing(n, heavy);
        let by = made.weapon;
        // Two blades both come in at the end of a string.
        let both = !made.off && game.hands() == hero::Hands::Two && (made.last || heavy);
        let arc = |t: f32| if made.off { swing(by, facts.path, t, wind, rest_for).mirror() } else { swing(by, facts.path, t, wind, rest_for) };
        if made.off {
            other = Some(arc(done));
        } else {
            hand = arc(done);
            quick = 90.0;
            if both && let Some(What::Arm(o)) = game.other_hand() {
                other = Some(swing(o, facts.path, (done - 0.04).max(0.0), wind, rest_for).mirror());
            }
        }
        let [mut back, _, mut end] = blow(facts.path, by);
        if made.off {
            (back, end) = (back.mirror(), end.mirror());
        }
        eye.slash = (end.at - back.at).truncate().normalize_or_zero();
        // The body goes with the blade, whether or not it finds anything.
        if b.t < wind {
            eye.landed = false;
        } else if !eye.landed {
            eye.landed = true;
            eye.carry += eye.slash * if heavy { 0.018 } else { 0.008 };
        }
        cutting = done > wind * 0.58 && done < wind + 0.12 && facts.path != Path::Shot;
        if facts.path == Path::Spin {
            spun = smooth((done - wind * 0.4) / 0.3) * (1.0 - smooth((done - wind - 0.12) / 0.2)) * 0.05;
        }
        if cutting && eye.last_t < done {
            // Many places for each frame, or a fast blade would leave a broken line.
            let long = eye.long;
            for i in 1..=8 {
                let t = eye.last_t.max(wind * 0.58) + (done - eye.last_t.max(wind * 0.58)) * i as f32 / 8.0;
                let p = arc(t);
                let out = |z: f32| eye.at + eye.turn * ((p.at + p.quat() * Vec3::new(0.0, 0.0, -z)) * HANDS);
                bits.trail.push((out(long), out(long * 0.45), 0.0));
            }
            let own = if made.off { game.save.other() } else { game.save.arm() }.map_or(Element::None, crate::data::gear::Thing::element);
            bits.trail_color = if b.turned { [1.0, 0.78, 0.34] } else { rgb(own) };
        }
    }
    // What it does comes off it all the time, and more while it is swung.
    let touch = game.save.arm().map_or(Element::None, crate::data::gear::Thing::element);
    if touch != Element::None && !game.paused() && let Some(p) = eye.hand {
        eye.shed += dt * if cutting { 90.0 } else { 9.0 };
        while eye.shed > 1.0 {
            eye.shed -= 1.0;
            let along = 0.35 + 0.65 * ((now * 37.0 + eye.shed * 9.0).sin() * 43.7).fract().abs();
            let spot = eye.at + eye.turn * ((p.at + p.quat() * Vec3::new(0.0, 0.0, -eye.long * along)) * HANDS);
            bits.touch(touch, spot, HANDS * 0.40);
        }
    }
    eye.last_t = if matches!(b.now, Do::Strike { .. }) { b.t } else { 0.0 };
    let shield = game.has_shield();
    match b.now {
        Do::Stand if b.blocking && !shield => (hand, quick) = (pose(0.24, -0.16, -0.56, 66.0, 20.0, -20.0), 26.0),
        Do::Cast { .. } | Do::Drink { .. } => hand = pose(0.46, -0.52, -0.52, 10.0, 40.0, -10.0),
        Do::Art { said } => (hand, quick) = if said { (pose(0.40, -0.44, -0.80, -34.0, 14.0, -30.0), 40.0) } else { (pose(0.34, 0.02, -0.46, 78.0, 22.0, 14.0), 13.0) },
        Do::Dodge { .. } => hand = pose(0.44, -0.46, -0.50, 26.0, 60.0, -20.0),
        Do::Stagger { .. } => hand = pose(0.52, -0.56, -0.44, -20.0, 30.0, -30.0),
        _ => {}
    }
    if b.swapped < FLOURISH {
        hand.at.y -= (1.0 - (b.swapped / 0.26).min(1.0)) * 0.7;
        if matches!(b.now, Do::Stand) && !b.blocking {
            let own = flourish(w, b.swapped);
            hand = Pose { at: hand.at + own.at, turn: hand.turn + own.turn };
            quick = 60.0;
        }
    }
    if eye.idle > IDLES_FROM {
        // Nothing to do: it is turned over and looked at, and put back.
        let t = (eye.idle - IDLES_FROM) % IDLES_EVERY;
        let k = smooth(t / 0.7) * (1.0 - smooth((t - LOOKS_FOR + 0.7) / 0.7));
        let over = smooth((t - 1.1) / 0.5) * (1.0 - smooth((t - 2.3) / 0.5));
        hand = hand.to(pose(0.12, -0.20, -0.60, 62.0, 26.0, -30.0 + over * 150.0), k);
        quick = 9.0;
    }
    if eye.run > 0.01 && matches!(b.now, Do::Stand) {
        // Carried across and out of the way, and swung with the other foot.
        hand = hand.to(Pose { at: home.at + Vec3::new(0.05, -0.09, 0.06), turn: home.turn + Vec3::new(16.0, 18.0, -10.0) }, eye.run);
        quick = 11.0;
    }
    let was = eye.hand.unwrap_or(hand);
    let hand = was.to(hand, 1.0 - (-quick * dt).exp());
    eye.hand = Some(hand);
    // They trail behind the head, and a heavy thing further than a light one.
    let looks = Vec2::new(eye.yaw, eye.pitch);
    let rate = Vec2::new(turn(eye.looked.x, looks.x), eye.looked.y - looks.y) / dt.max(0.001);
    eye.looked = looks;
    let heavy = if w.facts().two_hands { 0.015 } else { 0.010 };
    let pull = (rate * heavy).clamp_length_max(0.075) * (0.4 + 0.6 * o.part(Set::Bob)) + Vec2::new(-b.pace.dot(side) * 0.006, 0.0);
    eye.sway += (pull - eye.sway) * (1.0 - (-11.0 * dt).exp());
    let idle = Vec3::new((now * 1.1).sin() * 0.004 + eye.sway.x, (now * 1.7).sin() * 0.006 + eye.sway.y, 0.0) + Vec3::new((step).sin() * 0.020, -(step * 2.0).cos().abs() * 0.022, 0.0) * gait;
    let pump = (step).sin() * eye.run * (0.35 + 0.65 * o.part(Set::Bob));
    let idle = idle + Vec3::new(0.0, -eye.heave.abs() * 0.035, eye.heave * 0.075);
    let drive = |k: f32| Vec3::new(-k.abs() * 0.020, k * 0.050, -k * 0.085);
    // Held in what it hit, shivering, and then thrown a little back the way it came.
    let shiver = if game.hitstop > 0.0 { (now * 170.0).sin() * 0.010 * eye.jar } else { 0.0 };
    let thrown = (-eye.slash * 0.055 * eye.jar).extend(0.045 * eye.jar + 0.07 * eye.guard);
    if let Ok(mut t) = right.single_mut() {
        *t = hand.place();
        let two = w.facts().two_hands || game.hands() == hero::Hands::Both;
        t.translation += idle + thrown + drive(pump * if two { 0.4 } else { 1.0 }) + Vec3::new(shiver, -shiver, 0.0);
        // The point of it comes round last.
        t.rotation = Quat::from_euler(EulerRot::YXZ, spun - eye.sway.x * 2.2, eye.sway.y * 1.8, -eye.sway.x * 1.4) * Quat::from_rotation_x(pump * if two { 0.05 } else { 0.14 }) * t.rotation;
    }
    if let Ok(mut t) = left.single_mut() {
        let two = w.facts().two_hands;
        let k = if b.blocking { smooth(b.block_for / 0.09) } else { 1.0 - smooth(b.since_block / 0.16) };
        let mut p = if two && w != Weapon::Hooks {
            // The other hand is on it too.
            let hold = hand.at + hand.quat() * match w {
                Weapon::Bow => Vec3::new(-0.02, 0.0, 0.22 - draw_of(game) * -0.30),
                Weapon::Spear | Weapon::Halberd => Vec3::new(0.0, 0.0, -0.42),
                Weapon::Staff => Vec3::new(0.0, 0.0, 0.26),
                _ => Vec3::new(0.0, 0.0, 0.20),
            };
            Pose { at: hold, turn: Vec3::new(-14.0, hand.turn.y * 0.3, 0.0) }
        } else if w == Weapon::Hooks {
            hand.mirror()
        } else if let Some(What::Arm(o)) = game.other_hand() {
            // It waits a little lower, and comes across when there is something to stop.
            let still = rest(o).mirror();
            let low = Pose { at: still.at + Vec3::new(0.0, -0.04 + (step).sin() * 0.012 * gait, 0.0), ..still };
            if b.blocking { low.to(pose(-0.20, -0.18, -0.58, -58.0, 24.0, 24.0), k) } else { low }
        } else if game.hands() == hero::Hands::Both {
            Pose { at: hand.at + hand.quat() * Vec3::new(0.0, 0.0, 0.105), turn: Vec3::new(-14.0, hand.turn.y * 0.3, 0.0) }
        } else if shield {
            // A small one is held out ahead, where it will be wanted.
            let low = if game.other_hand() == Some(What::Held(crate::data::gear::Held::Buckler)) { pose(-0.42, -0.31, -0.72, 24.0, -6.0, 6.0) } else { pose(-0.62, -0.56, -0.78, 30.0, -4.0, 8.0) };
            low.to(pose(-0.13, -0.17, -0.60, 6.0, 4.0, 2.0), k)
        } else {
            let swing = (step).sin() * 4.0 * gait;
            pose(-0.46, -0.34, -0.72, 0.0, 0.0, swing)
        };
        match b.now {
            Do::Cast { spell, said } => {
                let k = smooth(b.t / 0.12);
                let out = if said { 1.0 } else { 0.0 };
                p = p.to(pose(-0.20, -0.14 + 0.05 * out, -0.62 - 0.22 * out, -8.0, 40.0, 0.0), k);
                let c = rgb(spell.facts().element);
                let c = if matches!(spell.facts().work, Work::Heal(_) | Work::Share(_) | Work::Balm(_)) { [0.5, 1.0, 0.55] } else { c };
                let spot = eye.at + eye.turn * ((p.at + Vec3::new(0.0, 0.12, -0.04)) * HANDS);
                bits.push(super::actors::Bit { at: spot, pace: Vec3::Y * 0.10, life: 0.12, size: 0.020, color: c, ..default() });
            }
            Do::Art { said } => {
                // The free hand comes up with what is in the other, and out it all goes.
                let k = smooth(b.t / 0.16);
                p = p.to(if said { pose(-0.42, -0.26, -0.86, -20.0, 30.0, 20.0) } else { pose(-0.22, 0.02, -0.48, 40.0, 30.0, 0.0) }, k);
                let color = rgb(game.art().element);
                for i in 0..3 {
                    let a = now * 11.0 + i as f32 * 2.1;
                    let wide = 0.30 * (1.0 - (b.t / ART_WIND).min(1.0)) + 0.04;
                    let spot = eye.at + eye.turn * ((p.at + Vec3::new(a.cos() * wide, 0.12 + a.sin() * wide, -0.04)) * HANDS);
                    bits.push(super::actors::Bit { at: spot, pace: Vec3::Y * 0.15, life: 0.16, size: 0.024, color, ..default() });
                }
            }
            Do::Drink { .. } => {
                let k = smooth(b.t / 0.18);
                p = p.to(pose(-0.06, -0.12, -0.36, 0.0, -30.0, 0.0), k);
            }
            _ => {}
        }
        // It eases from what it did to what it does, as the first one does.
        let was = eye.left.unwrap_or(p);
        let p = was.to(other.unwrap_or(p), 1.0 - (-if other.is_some() { 90.0 } else if two { 60.0 } else { 20.0 } * dt).exp());
        eye.left = Some(p);
        *t = p.place();
        if b.swapped < 0.26 {
            t.translation.y -= (1.0 - b.swapped / 0.26) * 0.7;
        }
        t.translation += idle * Vec3::new(1.0, 0.8, 1.0) + Vec3::new(0.0, -0.03, 0.13) * eye.guard;
        t.rotation *= Quat::from_rotation_x(0.22 * eye.guard);
    }
}

/// How far a bow is drawn.
fn draw_of(game: &crate::sim::Game) -> f32 {
    match game.body.now {
        Do::Strike { blow, heavy, .. } => {
            let (_, wind, _) = game.timing(blow, heavy);
            if game.body.t < wind { smooth(game.body.t / wind / 0.8) } else { 0.0 }
        }
        _ => 0.0,
    }
}

/// Puts what is carried into the hands.
pub fn take_up(mut commands: Commands, play: Res<Play>, art: Res<Art>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut skin: Local<Option<Handle<StandardMaterial>>>, mut eye: ResMut<Eye>, right: Query<Entity, With<Right>>, left: Query<Entity, With<Left>>) {
    let Some(game) = &play.game else { return };
    let fit = super::beings::Outfit::of(&game.save, game.me);
    if eye.held == Some(fit) {
        return;
    }
    eye.held = Some(fit);
    let (w, off, touch) = (game.weapon(), game.other_hand(), [fit.weapon.map_or(Element::None, |w| w.1), fit.off.map_or(Element::None, |o| o.1)]);
    let sleeve = |left: bool| garb::sleeve(left, &fit.looks, fit.seat, &fit.worn);
    let made = |mut s: Shape, e: Element| {
        garb::touched(&mut s, e);
        s
    };
    let (Ok(right), Ok(left)) = (right.single(), left.single()) else { return };
    // The lamp is far nearer to the hands than to anything else, so they take less of it.
    let skin = skin.get_or_insert_with(|| materials.add(StandardMaterial { base_color: Color::linear_rgb(0.05, 0.05, 0.05), perceptual_roughness: 0.7, reflectance: 0.05, ..default() })).clone();
    let mut fill = |hand: Entity, m: &Shape| {
        commands.entity(hand).despawn_related::<Children>();
        let baked = m.bake(&mut meshes);
        commands.entity(hand).with_children(|h| {
            for (mesh, skin) in [(&baked.lit, &skin), (&baked.unlit, &art.unlit)] {
                if let Some(mesh) = mesh {
                    h.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(skin.clone()), NotShadowCaster));
                }
            }
        });
    };
    let arm = steel::weapon(w);
    eye.long = arm.reach();
    let arm = made(arm, touch[0]);
    let both = |mut thing: Shape, left: bool, at: Vec3| {
        thing.join(&sleeve(left), Transform::from_translation(at));
        thing
    };
    fill(right, &both(arm.clone(), false, Vec3::ZERO));
    let other = if w == Weapon::Hooks {
        both(arm, true, Vec3::ZERO)
    } else {
        match off {
            None => sleeve(true),
            Some(What::Arm(o)) => both(made(steel::weapon(o), touch[1]), true, Vec3::ZERO),
            Some(What::Held(h)) if h.is_shield() => both(made(steel::held(h), touch[1]), true, Vec3::new(0.0, 0.0, 0.07)),
            Some(What::Held(h)) => both(made(steel::held(h), if h == crate::data::gear::Held::Torch { Element::None } else { touch[1] }), true, Vec3::ZERO),
            Some(_) => both(steel::shield(), true, Vec3::new(0.0, 0.0, 0.07)),
        }
    };
    fill(left, &other);
}

/// The picture is as many pixels as the options say, and the window stretches them.
pub fn resize(o: Res<Options>, target: Res<Target>, worth: Res<super::lod::Worth>, sheet: Res<super::screen::Sheet>, windows: Query<&Window>, mut images: ResMut<Assets<Image>>, mut world: Query<&mut Camera, With<WorldEye>>, mut picture: ResMut<oz_engine::present::Picture>, mut turn: Local<u32>) {
    let Ok(window) = windows.single() else { return };
    // Under a page there is next to nothing of the world to see, and it is drawn seldom.
    *turn = turn.wrapping_add(1);
    if let Ok(mut camera) = world.single_mut() {
        let active = !sheet.covers || (*turn).is_multiple_of(5);
        if camera.is_active != active {
            camera.is_active = active;
        }
    }
    let (each, size) = oz_engine::present::fit(window.physical_size().max(UVec2::splat(16)), o.rows(), worth.coarser());
    picture.each = each;
    if picture.world != target.0 {
        picture.world = target.0.clone();
    }
    oz_engine::present::resize(&mut images, &target.0, size);
}

/// Where a place in the world is on the sheet, 0..1 across and down, if it is ahead.
pub fn on_sheet(eye: &Eye, aspect: f32, vertical: f32, at: Vec3) -> Option<Vec2> {
    let p = eye.turn.inverse() * (at - eye.at);
    if p.z > -0.1 {
        return None;
    }
    let t = (vertical / 2.0).tan();
    Some(Vec2::new(p.x / -p.z / (t * aspect) * 0.5 + 0.5, 0.5 - p.y / -p.z / t * 0.5))
}

impl Eye {
    /// The angle of view from top to bottom.
    pub fn vertical(&self) -> f32 {
        2.0 * ((self.fov / 2.0).tan() / WIDE_SCREEN).atan()
    }
}
