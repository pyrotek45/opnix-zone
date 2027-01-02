//! One's own two hands, and what is in them: how it is held, brought up to the eye, fired, reloaded,
//! swung and put away.

use super::{Play, easel::{Easel, key}, fists, props, riders::{self, Shown}, sky::Eye};
use crate::{
    data::{blades::{BladeKind, Path}, guns::{Gun, GunSeed}},
    sim::{Game, arms::SWAP, bag::Item, body::{Do, Hand}},
};
use bevy::prelude::*;
use oz_core::{
    arsenal::{GunClass, GunLayout, MagShape, ReloadStyle, assemble, muzzle_distance, sight_line},
    handling::{self, Grasp, Held, Holds, Kick, NEAR_CLEAR, Placed, SHOULDER, VIEW_SCALE},
    model::{BlockModel, Paint as P},
    noise::smooth,
    spring::Spring,
    swing::{Pose, Way, pose},
};

/// A charm is a little larger in the hand than it would be, or nobody would see what it is.
const CHARM_IN_HAND: f32 = 1.5;
/// Where a gun is held at the hip: a little nearer than with its stock drawn, so that both hands are seen.
/// One with its action in its butt is close in, and the butt goes past the ribs.
const HIP: Vec3 = Vec3::new(0.20, -0.168, -0.465);
const HIP_SHORT: Vec3 = Vec3::new(0.215, -0.15, -0.33);
/// Where the left one is for a hand that comes over the top, and how quickly it gets there.
const ELBOW_OVER: Vec3 = Vec3::new(-0.62, -0.24, -0.12);
const ELBOW_QUICK: f32 = 16.0;
/// How far a gun comes up and to the middle while it is loaded, so that one sees what the hands do; and how
/// much of its roll it has the other way for the hand at the magazine.
const LOADED: Vec3 = Vec3::new(-0.12, 0.095, -0.05);
const LOADED_SHORT: Vec3 = Vec3::new(-0.12, 0.10, -0.24);
const TO_THE_LEFT: f32 = 0.75;
/// The shares of a reload between which it is turned over to its handle.
const TURNS_OVER: [f32; 2] = [0.71, 0.80];
/// Where the elbows are, as the eye sees them: close to the ribs, at the hip and with the gun at the eye.
const ELBOW_R: [Vec3; 2] = [Vec3::new(0.33, -0.45, 0.05), Vec3::new(0.17, -0.46, 0.04)];
const ELBOW_L: [Vec3; 2] = [Vec3::new(-0.20, -0.50, 0.05), Vec3::new(-0.16, -0.46, -0.06)];
/// How quickly what is loaded round by round is brought round for it and back, and the hand goes to and fro.
const COMES_ROUND: f32 = 13.0;
const HAND_QUICK: f32 = 30.0;
/// How much less a gun at the eye is thrown about than one at the hip.
const AIMED_STEADY: f32 = 0.35;
/// A blade's poses are written for arms of their own length; here they are drawn this much smaller.
const ARMS_SIZE: f32 = 0.66;
const BLADE_SIZE: f32 = 0.86;
/// How thick the handle of a blade is.
const HANDLE: f32 = 0.036;
/// How quickly a blade follows the hand's next pose: in rest, in a run, on guard, and in a blow.
const FOLLOWS: (f32, f32, f32, f32) = (16.0, 11.0, 26.0, 90.0);
/// How many places of its way an edge shows for each picture.
const EDGE_STEPS: i32 = 8;

/// How much of a turn of the head the hands lag behind by, and at most.
const SWAYS: f32 = 0.6;
const SWAY_MOST: f32 = 0.05;
/// How soon they are where they belong again (1/s).
const SWAY_BACK: f32 = 12.0;

/// What the hands do by themselves.
#[derive(Resource, Default)]
pub struct Feel {
    /// What the last shots do to the gun and to the view.
    pub kick: Kick,
    /// Where the gun in hand is held, found once for each gun.
    held: Option<(GunSeed, Holds)>,
    /// How it is brought round to be loaded, and where the left hand is on it, both on their way.
    round: Vec4,
    left: Option<Held>,
    /// A case that is still in the gun until somebody works it.
    case: bool,
    /// How far the gun is drawn in from a wall.
    tuck: f32,
    /// How far the left elbow is out to the side.
    aside: f32,
    bob: f32,
    stride: f32,
    /// What lags behind the head, sideways and up; what a landing, a sidestep and a jump do.
    sway: [Spring; 2],
    pull: Vec2,
    was: Vec2,
    land: Spring,
    tilt: Spring,
    float: Spring,
    /// Where the blade is, how hard it was stopped, and which way it goes across the picture.
    hand: Option<Pose>,
    jar: f32,
    slash: Vec2,
    struck: f32,
    /// How hard one sets off or stops, that the hands are late for.
    went: f32,
    heave: f32,
    /// How far the head goes with a blow: turned, and nodded.
    pub carry: Vec2,
    fell: f32,
    shots: u32,
    /// Where the muzzle is in the world, for flashes and tracers.
    pub muzzle: Vec3,
    flash: f32,
    lower: f32,
    pub sway_level: f32,
    /// Which way they look who sit in something, as it is drawn: to the left, and up.
    pub looks: Vec2,
}

/// The gun that is in one's hands.
fn in_hand(game: &Game) -> Option<&crate::data::guns::Gun> {
    let Hand::Gun(n) = game.hero.life.hand else { return None };
    game.hero.built[usize::from(n)].as_ref()
}

/// Whoever plays, if they sit in something: held just as everybody else sees them.
pub fn aboard(game: &Game, rolling: &super::glide::Rolling, f: &Feel) -> Option<Shown> {
    let (h, (_, seat)) = (&game.hero, game.hero.seat?);
    if h.down.is_some() { return None }
    let gun = in_hand(game).filter(|_| seat != 0).map(|g| {
        let whole = g.stats.reload / game.reload_haste().max(0.1);
        (riders::held(g).0, riders::Works { kick: Vec2::new(0.036, 0.040) * f.kick.recoil, load: h.arms.reload.map(|t| (t / whole.max(0.1)).clamp(0.0, 1.0)) })
    });
    Some(riders::shown(rolling, game.my_car()?, game.me, seat, f.looks, gun))
}

/// One's own body in a car, without the head one looks out of, and what it holds.
fn rides(game: &Game, outside: bool, eye: &Eye, f: &mut Feel, s: &Shown, easel: &mut Easel, meshes: &mut Assets<Mesh>) {
    let h = &game.hero;
    let gun = s.gun.and_then(|t| in_hand(game).map(|g| (t, g)));
    if let Some((t, gun)) = gun { f.muzzle = t.transform_point(Vec3::new(0.0, 0.03, -muzzle_distance(&gun.def, &gun.parts) - 0.05)) }
    // Seen from outside it is drawn with everybody else.
    if outside { return }
    if let Some((_, gun)) = gun && gun.has_tube() && h.arms.aim > super::hud::THROUGH_TUBE { f.muzzle = eye.at + eye.dir() * 1.5 - Vec3::Y * 0.12; return }
    static MINE: std::sync::Mutex<Option<(u8, u8, crate::data::bodies::Body)>> = std::sync::Mutex::new(None);
    let paint = h.life.paint;
    let Ok(mut mine) = MINE.lock() else { return };
    if mine.as_ref().is_none_or(|m| (m.0, m.1) != (paint, game.me)) { *mine = Some((paint, game.me, super::ride::seated(&crate::data::bodies::person(paint, riders::looks_of(game.me))))) }
    let Some((.., body)) = &*mine else { return };
    riders::body(easel, meshes, body, key("oneself in a car"), key(("oneself in a car", paint, game.me)), s, &s.rides.stance, false);
    let Some((t, gun)) = gun else { return };
    let (load, haste) = (h.arms.reload, game.reload_haste().max(0.1));
    let k = load.map(|t| (t / (gun.stats.reload / haste).max(0.1)).clamp(0.0, 1.0));
    // Its pieces go as they do on foot, but for the magazine: that is where the hand is that takes it.
    if f.held.is_none_or(|(seed, _)| seed != gun.seed) { f.held = Some((gun.seed, holds_of(gun))) }
    let Some((_, on)) = f.held else { return };
    let (w, out) = (handling::works(&gun.def, k, h.arms.empty, f.kick.cycle), riders::loads(k).1);
    for part in 0..4 {
        let place = match part { 1 => Placed::at(Vec3::new(0.0, -0.36, 0.05) * out), 2 => w.action(&on), 3 if handling::breaks_open(&gun.def) => w.barrels(&on), 3 => continue, _ => Placed::IDENTITY };
        easel.light(meshes, key(("gun in hand", part)), key(("gun part", gun.seed, part)), t * Transform::from_translation(place.at).with_rotation(place.turn), || props::gun_part(gun, part));
    }
    flashes(gun, h.arms.shots, eye, f, easel, meshes);
}

/// The fire before the muzzle.
fn flashes(gun: &crate::data::guns::Gun, shots: u32, eye: &Eye, f: &Feel, easel: &mut Easel, meshes: &mut Assets<Mesh>) {
    if f.flash <= 0.0 { return }
    let p = if gun.element == crate::data::stuff::Element::None { P::Spark } else { gun.element.paint() };
    let s = (0.06 + 0.12 * f.flash) * if shots.is_multiple_of(2) { 1.0 } else { 1.3 } * (f32::from(gun.stats.muzzle_flash) / 100.0).clamp(0.25, 1.0);
    easel.light(meshes, key("flash"), key(("shard", p)), Transform { translation: f.muzzle, rotation: eye.turn * Quat::from_rotation_z(shots as f32 * 2.4), scale: Vec3::new(s, s, s * 2.8) }, move || BlockModel::new().shard(p, [0.0; 3], [1.0; 3]));
}

/// One round for this gun, or the two of one that breaks open, lying ahead.
fn round_of(gun: &Gun) -> BlockModel {
    let one = |m: BlockModel, x: f32, wide: f32, long: f32, paint: P| m.cylinder(paint, [x, 0.0, -long * 0.12], [wide, long * 0.76, wide]).rotated([90.0, 0.0, 0.0]).cylinder(P::Gold, [x, 0.0, long * 0.38], [wide * 1.08, long * 0.24, wide * 1.08]).rotated([90.0, 0.0, 0.0]);
    let m = BlockModel::new();
    match gun.def.class {
        GunClass::Launcher => one(m, 0.0, 0.066, 0.13, P::Olive),
        GunClass::Shotgun if handling::breaks_open(&gun.def) => one(one(m, -0.024, 0.034, 0.075, P::Red), 0.024, 0.034, 0.075, P::Red),
        GunClass::Shotgun => one(m, 0.0, 0.034, 0.075, P::Red),
        _ => one(m, 0.0, 0.016, 0.062, P::Copper),
    }
}

/// Where this gun is held.
fn holds_of(gun: &Gun) -> Holds {
    Holds::of(&gun.def, &gun.parts, &handling::past_the_cheek(&gun.def, &assemble(&gun.def, &gun.parts)), &sight_line(&gun.def, &gun.parts))
}

/// A hand and its sleeve, as the eye sees them: the hand holds something at `on`, and the arm goes to that elbow.
#[allow(clippy::too_many_arguments)]
fn arm_on(easel: &mut Easel, meshes: &mut Assets<Mesh>, root: Transform, cloth: P, side: usize, held: &Held, trigger: Vec3, on: Transform, elbow: Vec3) {
    let s = if side == 0 { -1.0 } else { 1.0 };
    let t = on * Transform::from_translation(held.place.at).with_rotation(held.place.turn);
    easel.light(meshes, key(("fist", side)), key(("fist", side, fists::shape(held), trigger.to_array().map(f32::to_bits))), root * t, || { let mut m = fists::hand(s, held, trigger); oz_core::flush::separate(&mut m.parts, oz_core::flush::MODEL_GAP); m });
    let wrist = t.transform_point(fists::wrist(s, held));
    let way = (elbow - wrist).normalize_or(Vec3::Z);
    easel.light(meshes, key(("forearm", side)), key(("forearm", cloth)), root * Transform { translation: wrist, rotation: Quat::from_rotation_arc(Vec3::Z, way), scale: t.scale }, || fists::sleeve(cloth));
}

fn rest(kind: BladeKind) -> Pose {
    match kind {
        BladeKind::Rebar => pose(0.36, -0.36, -0.42, 7.0, 11.0, 0.0),
        BladeKind::Sledge | BladeKind::FireAxe => pose(0.52, -0.52, -0.80, 20.0, 58.0, -14.0),
        BladeKind::Bat | BladeKind::Pipe | BladeKind::Crowbar => pose(0.48, -0.44, -0.76, 18.0, 58.0, -14.0),
        BladeKind::Knife => pose(0.34, -0.32, -0.58, 14.0, 34.0, -14.0),
        _ => pose(0.50, -0.46, -0.76, 16.0, 56.0, -12.0),
    }
}

/// Drawn back, where it lands and where it ends, for this blade.
fn blow(path: Path, kind: BladeKind) -> [Pose; 3] {
    let way = match path { Path::Right => Way::Right, Path::Left => Way::Left, Path::Over => Way::Over, Path::Slam => Way::Slam, Path::Up => Way::Up, Path::Thrust => Way::Thrust, Path::Spin => Way::Spin };
    let long = matches!(kind, BladeKind::Sledge | BladeKind::FireAxe);
    // A knife is close in and all wrist; a heavy head wants to go on.
    let (wide, wrist, lift) = match kind { BladeKind::Knife => (0.72, 1.25, 0.05), BladeKind::Sledge | BladeKind::FireAxe => (1.18, 1.0, -0.05), BladeKind::Bat | BladeKind::Pipe | BladeKind::Crowbar => (1.12, 0.85, -0.03), _ => (1.0, 1.0, 0.0) };
    oz_core::swing::blow(way, long).map(|p| Pose { at: Vec3::new(p.at.x * wide, p.at.y + lift, p.at.z), turn: Vec3::new(p.turn.x, p.turn.y, p.turn.z * wrist) })
}

/// A pose as a place before the eye. Blades are made standing up; a pose has them lie ahead.
fn placed(p: Pose) -> Transform {
    Transform { translation: p.at * ARMS_SIZE, rotation: p.quat() * Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2), scale: Vec3::splat(BLADE_SIZE) }
}

/// How far the hands lag behind a head that turned so far in so many seconds. At one pace it is the same whether a picture took
/// long or not: a stick turns at one pace, and then every step of it would be seen.
fn lags(was: Vec2, moved: Vec2, dt: f32) -> Vec2 {
    let wants = (moved / dt.max(1e-3) * SWAYS / SWAY_BACK).clamp_length_max(SWAY_MOST);
    was + (wants - was) * (1.0 - (-SWAY_BACK * dt).exp())
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub fn take_up(time: Res<Time>, play: Res<Play>, eye: Res<Eye>, mut feel: ResMut<Feel>, mut fx: ResMut<super::fx::Fx>, mut easel: ResMut<Easel>, mut meshes: ResMut<Assets<Mesh>>) {
    let (Some(game), true) = (&play.game, play.on) else { return };
    let game: &Game = game;
    let dt = time.delta_secs().min(0.05);
    let now = time.elapsed_secs();
    let h = &game.hero;
    let f = &mut *feel;
    let (easel, meshes) = (&mut *easel, &mut *meshes);
    // Everything that is felt eases by itself.
    let look = Vec2::new(eye.yaw, eye.pitch);
    let moved = if f.was == Vec2::ZERO { Vec2::ZERO } else { look - f.was };
    f.was = look;
    f.pull = lags(f.pull, moved, dt);
    let sway = Vec2::new(f.sway[0].update(f.pull.x, 260.0, 0.5, dt), f.sway[1].update(f.pull.y, 260.0, 0.5, dt));
    let pace = Vec2::new(h.vel.x, h.vel.z).length();
    let walks = if h.on_ground && h.seat.is_none() { (pace / 5.0).min(1.6) } else { 0.0 };
    f.stride += (walks - f.stride) * (1.0 - (-8.0 * dt).exp());
    f.bob += pace * dt * 1.55;
    let ahead = crate::sim::body::flat(eye.yaw);
    let side = h.vel.x * -ahead.y + h.vel.z * ahead.x;
    f.tilt.update(side / crate::sim::body::WALK, 80.0, 0.65, dt);
    f.float.update(if h.on_ground { 0.0 } else { (h.vel.y / 7.0).clamp(-1.4, 1.0) }, 110.0, 0.55, dt);
    let went = h.vel.x * ahead.x + h.vel.z * ahead.y;
    f.heave = (f.heave + (went - f.went).clamp(-1.5, 1.5) * 0.16) * (-7.5 * dt).exp();
    f.went = went;
    f.carry *= (-10.0 * dt).exp();
    let holds = h.hitstop > 0.0;
    if !holds { f.jar *= (-13.0 * dt).exp() }
    f.kick.settle(dt, h.gun().map_or(0.2, |(g, _)| g.stats.interval));
    f.flash = (f.flash - dt * 16.0).max(0.0);
    if h.on_ground && f.fell < -3.0 { f.land.velocity += (-f.fell / 9.0).min(1.3) * 22.0 }
    f.fell = if h.on_ground { 0.0 } else { h.vel.y };
    let land = f.land.update(0.0, 150.0, 0.55, dt);
    let busy = play.film.camera.is_some() || game.task.is_some() || h.emote.is_some() || h.rides.is_some() || h.sits() || game.fiddle.is_some() || play.pages_open() || h.down.is_some() || h.resting;
    f.lower += (f32::from(u8::from(busy)) - f.lower) * (1.0 - (-10.0 * dt).exp());
    let root = Transform::from_translation(eye.at).with_rotation(eye.turn);
    let cloth = crate::data::bodies::PAINTS[usize::from(h.life.paint) % 8];
    // In a car one has all of oneself, just as others see it.
    if h.seat.is_some() && let Some(gun) = in_hand(game) && h.arms.shots != f.shots {
        if f.shots != 0 || h.arms.shots == 1 {
            f.kick.shot(oz_core::arsenal::shot_kick(gun.def.class, gun.stats.recoil, 1.0, h.arms.aim > 0.6), h.arms.shots);
            f.flash = 1.0;
        }
        f.shots = h.arms.shots;
    }
    if let Some(s) = aboard(game, &play.rolling, f) {
        rides(game, play.outside || play.film.camera.is_some(), &eye, f, &s, easel, meshes);
        return;
    }
    // From outside one is seen whole, and has no loose arms.
    if play.outside { return }
    if f.lower > 0.98 { return }
    let aim = play.aims;
    let idle = 1.0 - aim;
    let level = f.sway_level;
    let (tilt, float) = (f.tilt.value * level, f.float.value);
    let breath = Vec3::new((now * 0.9).sin() * 0.006, (now * 1.8).sin() * 0.004, 0.0) * idle;
    let lower = Vec3::new(0.05, -0.55, 0.1) * smooth(f.lower);
    let strikes = if let Do::Strike { n, heavy, .. } = h.now { Some((n, heavy)) } else { None };
    let blade_out = h.life.hand == Hand::Blade || strikes.is_some() || h.block.is_some();
    if blade_out {
        let kind = h.blade.seed.kind;
        let home = rest(kind);
        let (mut hand, mut quick) = (home, FOLLOWS.0);
        let mut spun = 0.0;
        if let Some((n, heavy)) = strikes {
            let (b, wind, back) = game.timing(n, heavy);
            let ways = blow(b.path, kind);
            // The rules go sixty times a second; what is seen of them is drawn between.
            let t = if holds { h.t } else { (h.t + (play.between - 1.0) * super::STEP).max(0.0) };
            let arc = |t: f32| oz_core::swing::swing(home, ways, t, wind, back);
            (hand, quick) = (arc(t), FOLLOWS.3);
            f.slash = (ways[2].at - ways[0].at).truncate().normalize_or_zero();
            if t < f.struck { f.struck = 0.0 }
            if h.t >= wind && f.struck < wind {
                // The body goes with the blade, whether or not it finds anything.
                f.carry += f.slash * if heavy { 0.018 } else { 0.008 };
            }
            if holds && f.jar < 0.5 && h.t >= wind {
                // What it met slows it, and the arm behind it feels that.
                f.jar = if heavy { 1.0 } else { 0.6 };
                f.carry += f.slash * 0.030 * f.jar;
            }
            if b.path == Path::Spin { spun = smooth((t - wind * 0.4) / 0.3) * (1.0 - smooth((t - wind - 0.12) / 0.2)) * 0.05 }
            let from = wind * oz_core::swing::DRAWS;
            if t > from && t < wind + 0.12 && t > f.struck {
                let start = f.struck.max(from);
                let long = kind.facts().reach * 0.3;
                for i in 1..=EDGE_STEPS {
                    let p = root * placed(arc(start + (t - start) * i as f32 / EDGE_STEPS as f32));
                    fx.edge(p.transform_point(Vec3::Y * long), p.transform_point(Vec3::Y * long * 0.45), h.blade.element, if heavy { 1.3 } else { 0.8 });
                }
            } else if t >= wind + 0.12 { fx.edge_ends() }
            f.struck = t.max(f.struck);
        } else {
            f.struck = 0.0;
            match h.now {
                Do::Dodge { .. } => hand = pose(0.44, -0.46, -0.50, 26.0, 60.0, -20.0),
                Do::Stagger { .. } => hand = pose(0.52, -0.56, -0.44, -20.0, 30.0, -30.0),
                _ if h.block.is_some() => (hand, quick) = (pose(0.24, -0.16, -0.56, 66.0, 20.0, -20.0), FOLLOWS.2),
                _ if play.runs > 0.01 => (hand, quick) = (home.to(Pose { at: home.at + Vec3::new(0.05, -0.09, 0.06), turn: home.turn + Vec3::new(16.0, 18.0, -10.0) }, play.runs), FOLLOWS.1),
                _ => {}
            }
        }
        let drawn = if h.life.hand == Hand::Blade { (1.0 - h.arms.drawn / SWAP).clamp(0.0, 1.0) } else { 0.0 };
        hand.at.y -= 0.7 * drawn;
        let held = f.hand.unwrap_or(hand).to(hand, 1.0 - (-quick * dt).exp());
        f.hand = Some(held);
        let pump = f.bob.sin() * play.runs * (0.35 + 0.65 * level);
        let bob = Vec3::new(f.bob.sin() * 0.013, -(f.bob * 2.0).cos().abs() * 0.014, 0.0) * f.stride * level;
        // Held in what it hit, shivering, and then thrown a little back the way it came.
        let shiver = if holds { (now * 170.0).sin() * 0.007 * f.jar } else { 0.0 };
        let thrown = (-f.slash * 0.036 * f.jar).extend(0.03 * f.jar + 0.05 * f.kick.recoil);
        let mut t = placed(held);
        t.translation += bob + breath + lower + thrown + Vec3::new(sway.x * 0.5 - tilt * 0.006 + shiver, -sway.y * 0.4 - land * 0.04 - float * 0.03 - f.heave.abs() * 0.023 - pump.abs() * 0.013 - shiver, f.heave * 0.05 - pump * 0.055);
        // The point of it comes round last.
        t.rotation = Quat::from_euler(EulerRot::YXZ, spun - sway.x * 1.6, sway.y * 1.4 + float * 0.05 + pump * 0.14, -sway.x * 1.2 - tilt * 0.03) * t.rotation;
        if let Item::Blade { seed, .. } = h.life.blade { easel.light(meshes, key("blade in hand"), key(("blade", seed.kind, seed.rare)), root * t, || props::blade(seed.kind, seed.rare)) }
        // Held like a post: the fingers go round it.
        let mut grip = |side: usize, down: f32, elbow: Vec3| arm_on(easel, meshes, root, cloth, side, &fists::round(HANDLE), Vec3::ZERO, Transform { translation: t.transform_point(Vec3::new(0.0, down, 0.0)), rotation: t.rotation, scale: Vec3::splat(0.78) }, elbow);
        grip(1, 0.0, Vec3::new(0.34, -0.55, -0.05));
        if matches!(kind, BladeKind::Sledge | BladeKind::FireAxe | BladeKind::Bat | BladeKind::Rebar) { grip(0, if kind == BladeKind::Rebar { 0.42 } else { -0.12 }, Vec3::new(-0.25, -0.55, -0.1)) }
        return;
    }
    (f.hand, f.struck) = (None, 0.0);
    let Hand::Gun(n) = h.life.hand else { return };
    let Some(gun) = &h.built[usize::from(n)] else { return };
    if f.held.is_none_or(|(seed, _)| seed != gun.seed) {
        f.held = Some((gun.seed, holds_of(gun)));
        (f.left, f.case, f.round) = (None, false, Vec4::ZERO);
    }
    let Some((_, on)) = f.held else { return };
    let def = &gun.def;
    let sight = sight_line(def, &gun.parts);
    // A shot that was fired since the last frame.
    if h.arms.shots != f.shots {
        if f.shots != 0 || h.arms.shots == 1 {
            f.kick.shot(oz_core::arsenal::shot_kick(def.class, gun.stats.recoil, 1.0, h.arms.aim > 0.6), h.arms.shots);
            // A shotgun is a shove into the shoulder.
            if def.class == GunClass::Shotgun { f.kick.wide = (f.kick.wide + 0.6).min(3.5) }
            (f.flash, f.case) = (1.0, true);
        }
        f.shots = h.arms.shots;
    }
    if let Some((cycle, recoil)) = play.film.fired { (f.kick.cycle, f.kick.recoil, f.case) = (cycle, recoil, false) }
    let aimed = handling::aimed(&sight, on.relief);
    let short = def.frame.is_some_and(|f| f.layout == GunLayout::Bullpup);
    let sprint = play.runs * idle;
    let settled = sway * (1.0 - 0.8 * aim);
    // Coming up: quick at first, a little past the mark, and settled.
    let drawn = { let u = (1.0 - h.arms.drawn / (SWAP * 1.4)).clamp(0.0, 1.0); u * u * (2.4 * u - 1.4) };
    let tuck = { let far = game.places.ray(eye.at, eye.dir(), 0.9).map_or(0.9, |s| s.far); ((0.8 - far) / 0.6).clamp(0.0, 1.0) * idle };
    f.tuck += (tuck - f.tuck) * (1.0 - (-12.0 * dt).exp());
    let tuck = f.tuck;
    // How far a reload is, drawn between two steps of the rules, and what the hands do about it.
    let load = h.arms.reload.map(|t| ((t + play.between * super::STEP) / gun.stats.reload.max(0.1)).clamp(0.0, 1.0));
    let single = def.reload_style == ReloadStyle::Single;
    let w = handling::works(def, load, h.arms.empty, f.kick.cycle);
    // While the left hand is at the magazine its side of the gun is turned to it, and to the eye; then the
    // side with the handle, if there is one to pull.
    let handle = h.arms.empty && !single && def.class != GunClass::Pistol && !handling::breaks_open(def) && !def.shoulder_fired();
    let over = load.filter(|_| handle).map_or(0.0, |p| smooth((p - TURNS_OVER[0]) / (TURNS_OVER[1] - TURNS_OVER[0])));
    let turned = if load.is_some() { (-TO_THE_LEFT).lerp(1.0, over) } else { 1.0 };
    let round = Vec4::new(w.reload_pose, w.tilt, w.dip, w.roll * turned);
    // One that is loaded round by round is brought round once for all of them.
    f.round = if single { f.round + (round - f.round) * (1.0 - (-COMES_ROUND * dt).exp()) } else { round };
    let [tip, tilts, dips, rolls] = f.round.to_array();
    let sprint = sprint * (1.0 - tip.min(1.0));
    // It turns with each stride as well as moving: the muzzle draws a flat figure eight.
    let walks = f.stride * level;
    let gait = Vec3::new((f.bob * 2.0).sin() * 0.007, f.bob.sin() * (0.012 + 0.05 * sprint), f.bob.cos() * (0.012 + 0.03 * sprint)) * walks * idle;
    let steps = walks * idle.max(0.12);
    let steady = 1.0 - AIMED_STEADY * aim;
    // Back into the shoulder, but never into the eye.
    let back = (f.kick.recoil.min(3.0) * 0.07 * steady).min(0.21 + (on.relief - NEAR_CLEAR - 0.21).min(0.0) * aim).max(0.0);
    let at = (if def.shoulder_fired() { SHOULDER } else if short { HIP_SHORT } else { HIP }).lerp(aimed.at, aim) + breath + lower
        + Vec3::new(
            f.bob.sin() * (0.012 + 0.014 * sprint) * steps + settled.x * 0.5 + 0.04 * sprint - tilt * 0.012 * idle + f.kick.side * steady,
            ((f.bob * 2.0).cos() * 0.008 - f.bob.cos().abs() * 0.007 * (1.0 + sprint)) * steps - drawn * 0.3 - land * 0.05 - float * 0.03 * idle - settled.y * 0.5 - 0.06 * sprint - dips,
            back + 0.04 * sprint,
        )
        + (if short { LOADED_SHORT } else { LOADED }) * tip + Vec3::new(0.03, -0.1, 0.26) * tuck;
    let rotation = Quat::from_rotation_y(0.55 * sprint + f.kick.side * 2.0 * steady + gait.y - settled.x * 0.7)
        * Quat::from_rotation_x(f.kick.recoil * 0.075 * steady + tilts - 0.9 * drawn - 0.35 * sprint + 0.85 * tuck + gait.x + settled.y * 0.7 + float * 0.05 * idle - land * 0.06)
        * Quat::from_rotation_z(rolls + settled.x * 1.6 + 0.25 * sprint + f.kick.roll * steady + gait.z - tilt * 0.045 * idle + 0.35 * drawn + (now * 0.7).sin() * 0.012 * idle)
        * Quat::IDENTITY.slerp(aimed.turn, aim);
    let t = Transform { translation: at, rotation, scale: Vec3::splat(VIEW_SCALE) };
    let seed = gun.seed;
    // Through a tube one sees what it shows, not the gun it is on.
    let through = gun.has_tube() && aim > super::hud::THROUGH_TUBE;
    if through { f.muzzle = eye.at + eye.dir() * 1.5 - Vec3::Y * 0.12; return }
    if gun.seed.worked.charm > 0 {
        // It hangs down, and swings with every step, turn and shot.
        let which = gun.seed.worked.charm;
        let from = t.transform_point(Vec3::from(props::charm_at(gun)));
        let swing = Quat::from_rotation_z(-sway.x * 7.0 + (f.bob * 1.0).sin() * 0.30 * f.stride - f.kick.side * 16.0) * Quat::from_rotation_x(sway.y * 5.0 + (f.bob * 2.0).cos() * 0.16 * f.stride - f.kick.recoil * 0.45);
        easel.light(meshes, key("charm"), key(("charm", which)), root * Transform { translation: from, rotation: Quat::from_rotation_y(-0.35) * swing, scale: Vec3::splat(VIEW_SCALE * CHARM_IN_HAND) }, || props::charm(which));
    }
    let as_placed = |p: Placed| Transform::from_translation(p.at).with_rotation(p.turn);
    for part in 0..4 {
        let place = match part { 1 if w.mag_hidden => continue, 1 => Placed::at(w.mag), 2 => w.action(&on), 3 if handling::breaks_open(def) => w.barrels(&on), 3 => continue, _ => Placed::IDENTITY };
        easel.light(meshes, key(("gun in hand", part)), key(("gun part", seed, part)), root * t * as_placed(place), || props::gun_part(gun, part));
    }
    if let Some(from) = w.shell {
        let port = if handling::breaks_open(def) { Vec3::Z * handling::breech(def) } else { on.port };
        // It lies along the barrel by the time it goes in.
        let turn = Quat::from_rotation_x(-0.9 * (from.length() / 0.3).min(1.0));
        easel.light(meshes, key("round in hand"), key(("round", seed)), root * t * Transform::from_translation(port + from).with_rotation(turn), || round_of(gun));
    }
    let long = muzzle_distance(def, &gun.parts);
    f.muzzle = (root * t).transform_point(Vec3::new(0.0, 0.03, -long - 0.05));
    flashes(gun, h.arms.shots, &eye, f, easel, meshes);
    // The case goes out to the right when the action opens: at once, or when somebody works it.
    if f.case && (!handling::worked_by_hand(def) || f.kick.cycle < OPENS) {
        f.case = false;
        let brass = gun.element == crate::data::stuff::Element::None && def.class != GunClass::Launcher && def.frame.is_none_or(|g| g.mag != MagShape::Cylinder) && !handling::breaks_open(def);
        if brass {
            let shell = def.class == GunClass::Shotgun;
            let out = eye.turn * Vec3::X;
            fx.casing((root * t).transform_point(Vec3::new(0.05, 0.02, -0.10)), out * 2.1 + Vec3::Y * 1.7 + h.vel, eye.turn * Quat::from_rotation_x(1.57), if shell { 0.055 } else { 0.03 }, if shell { P::Coral } else { P::Gold });
        }
    }
    // Both hands, where the gun wants them.
    let elbow = |of: [Vec3; 2]| of[0].lerp(of[1], aim) + Vec3::Y * at.y.min(-0.2) * 0.3 + Vec3::Y * 0.06;
    let right = handling::right_hand(def, &on, &w, load, h.arms.empty, f.kick.cycle);
    let trigger = if right.grasp == Grasp::Trigger { on.trigger } else { Vec3::ZERO };
    arm_on(easel, meshes, root, cloth, 1, &right, trigger, t, elbow(ELBOW_R));
    let wants = handling::left_hand(def, &on, &w, load, h.arms.empty);
    let left = match f.left {
        Some(was) if single => Held { place: was.place.toward(wants.place, 1.0 - (-HAND_QUICK * dt).exp()), ..wants },
        _ => wants,
    };
    f.left = Some(left);
    // A hand that comes over the top of a gun comes from the side, not through what one looks at.
    f.aside += (f32::from(u8::from(wants.grasp == Grasp::Over)) - f.aside) * (1.0 - (-ELBOW_QUICK * dt).exp());
    let ribs = elbow(ELBOW_L).lerp(ELBOW_OVER, f.aside);
    arm_on(easel, meshes, root, cloth, 0, &left, Vec3::ZERO, t, ribs);
}

/// How far the action of a gun that is worked by hand has yet to go when the case flies out of it.
const OPENS: f32 = 0.58;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stick_held_at_one_pace_holds_the_gun_still() {
        for pace in [0.4_f32, 1.5, 3.5, 6.0] {
            let mut pull = Vec2::ZERO;
            for n in 0..400 {
                // Now and then a picture takes twice as long.
                let dt = if n % 7 == 3 { 1.0 / 30.0 } else { 1.0 / 60.0 };
                let was = pull;
                pull = lags(pull, Vec2::X * pace * dt, dt);
                assert!(n < 120 || (pull - was).length() < 1e-4, "at {pace} it jumps by {}", (pull - was).length());
            }
            assert!(pull.x > 0.01);
        }
    }
}
