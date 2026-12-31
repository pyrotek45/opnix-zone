//! One's own figure, turning in the light of a page: what is worn and held, and the face that
//! was chosen in the mirror. In the guide, anybody at all, and what they do. It is looked at by an eye of its own, and only while a page asks.

use super::{
    Play,
    actors::Flesh,
    beings::{self, Outfit},
    manner::{self, Mind, Seen},
    eye::WorldEye,
    options::Options,
    screen::Sheet,
};
use crate::{data::foes::{Body, Kind}, sim::{foe::Foe, save::Save}};
use bevy::{
    camera::{RenderTarget, visibility::RenderLayers},
    core_pipeline::tonemapping::Tonemapping,
    mesh::skinning::SkinnedMeshInverseBindposes,
    prelude::*,
};
use oz_engine::{art::Art, present::{Picture, fit}, retro::Retro};
use oz_input::hands::{Bind, Devices};
use std::sync::{Arc, Mutex};
use oz_engine::skeleton::{hide, CHEST, HEAD, HEM, HEM2, HIPS, Hide, NECK, Pose, Puppet, WAIST};

const LAYER: usize = 1;
/// It stands far under everything, where no lamp of the world comes.
const AT: Vec3 = Vec3::new(0.0, -500.0, 0.0);

/// Metres a foe is made to be, for the light to fall on it as on anybody, and how much it needs
/// round it for its arms and what they hold.
const MIDDLING: f32 = 1.85;
const ROOM_UP: f32 = 1.35;
const ROOM_ASIDE: f32 = 1.05;
/// Where whoever it looks at would stand.
const WATCHES_FROM: f32 = 4.0;

/// A page wants the figure here.
#[derive(Clone)]
pub struct Figure {
    /// Where on the sheet: left, top, width, height.
    pub at: [i32; 4],
    pub who: Model,
    /// Only the face.
    pub near: bool,
    /// It is about what is in the hand: that is held up, and there is room over it.
    pub shown: bool,
}

/// Who stands there.
#[derive(Clone)]
pub enum Model {
    Delver(Outfit),
    /// One of them, as it is at this moment of what it does.
    Foe(Box<Foe>),
}

/// What has to be made anew for another one.
#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Delver(Outfit),
    Foe(Kind),
}

impl Model {
    fn shape(&self) -> Shape {
        match self { Model::Delver(o) => Shape::Delver(*o), Model::Foe(f) => Shape::Foe(f.kind) }
    }
}

impl Shape {
    fn body(self) -> Body {
        match self { Shape::Delver(_) => Body::Man, Shape::Foe(k) => k.facts().body }
    }
}

#[derive(Component)]
pub struct PortraitEye;

/// Whatever belongs to the figure, so that nobody else hides it or puts it in the world.
pub use super::lod::Elsewhere as Sitter;

type Slot = Arc<Mutex<Option<Arc<oz_engine::rig::Rig>>>>;

#[derive(Resource, Default)]
pub struct Portrait {
    image: Handle<Image>,
    doll: Option<(Shape, Puppet)>,
    /// How one of them holds itself.
    mind: Mind,
    hide: Option<Hide>,
    /// One at a time: whoever turns a knob quickly wants the last of them, not every one.
    making: Option<(Shape, Slot)>,
    turned: f32,
    pushed: f32,
    idle: f32,
    near: f32,
}

pub fn set_up(mut commands: Commands, mut portrait: ResMut<Portrait>, mut images: ResMut<Assets<Image>>) {
    portrait.image = images.add(oz_engine::present::target_image(120, 200));
    let layer = RenderLayers::layer(LAYER);
    commands.spawn((
        PortraitEye, Camera3d::default(), Camera { order: -1, is_active: false, clear_color: ClearColorConfig::Custom(Color::srgb(0.030, 0.027, 0.036)), ..default() }, RenderTarget::Image(portrait.image.clone().into()),
        Projection::Perspective(PerspectiveProjection { fov: 0.5, near: 0.05, far: 20.0, ..default() }), Msaa::Off, Tonemapping::Reinhard, Retro::default(), Transform::default(), layer.clone(),
    ));
    // Warm from one side, cold from behind, and enough in front to see by.
    for (at, color, power) in [(Vec3::new(-1.1, 2.1, -1.7), Color::srgb(1.0, 0.76, 0.50), 620_000.0), (Vec3::new(1.5, 2.2, 1.2), Color::srgb(0.45, 0.62, 1.0), 520_000.0), (Vec3::new(0.9, 1.3, -2.3), Color::srgb(0.86, 0.86, 1.0), 330_000.0)] {
        commands.spawn((PointLight { intensity: power, color, range: 9.0, radius: 0.0, shadow_maps_enabled: false, ..default() }, Transform::from_translation(AT + at), layer.clone()));
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn sit(
    mut commands: Commands, time: Res<Time>, sheet: Res<Sheet>, play: Res<Play>, o: Res<Options>, d: Res<Devices>, art: Res<Art>, skin: Res<Flesh>, windows: Query<&Window>, (mut portrait, mut picture): (ResMut<Portrait>, ResMut<Picture>),
    (mut meshes, mut bones, mut images): (ResMut<Assets<Mesh>>, ResMut<Assets<SkinnedMeshInverseBindposes>>, ResMut<Assets<Image>>),
    mut eye: Query<(&mut Camera, &mut Transform, &mut Retro), (With<PortraitEye>, Without<WorldEye>)>, world: Query<&Retro, (With<WorldEye>, Without<PortraitEye>)>, mut at: Query<&mut Transform, Without<PortraitEye>>,
) {
    let p = &mut *portrait;
    let (Ok((mut camera, mut place, mut retro)), Ok(window)) = (eye.single_mut(), windows.single()) else { return };
    let (dt, now) = (time.delta_secs(), time.elapsed_secs());
    let Some(figure) = sheet.figure.clone().filter(|_| play.black <= 0.5) else {
        picture.inset = None;
        camera.is_active = false;
        p.idle += dt;
        if p.idle > 20.0 && let Some((_, doll)) = p.doll.take() {
            commands.entity(doll.root).despawn();
            p.hide = None;
        }
        return;
    };
    if p.idle > 0.0 {
        (p.turned, p.pushed, p.near) = (0.0, 0.0, f32::from(u8::from(figure.near)));
    }
    p.idle = 0.0;

    // Sculpted out of the way; until it is done the old one stands there.
    let made = p.making.as_ref().and_then(|(fit, slot)| slot.lock().ok().and_then(|mut s| s.take()).map(|rig| (*fit, rig)));
    if let Some((fit, rig)) = made {
        p.making = None;
        let hide = hide(&rig, fit.body(), &mut meshes, &mut bones);
        let mut doll = Puppet::new(&mut commands, &hide, &skin.0, &art);
        commands.entity(doll.root).insert((Visibility::Inherited, Transform::from_translation(AT).with_scale(Vec3::splat(doll.scale))));
        for (e, _) in &doll.skins {
            commands.entity(*e).insert((Sitter, super::lod::AsItIs, RenderLayers::layer(LAYER), bevy::camera::visibility::NoFrustumCulling, bevy::light::NotShadowCaster));
        }
        p.mind = Mind::default();
        if let Some((old_fit, old)) = p.doll.take() {
            if matches!((old_fit, fit), (Shape::Delver(_), Shape::Delver(_))) {
                doll.like(&old);
            }
            commands.entity(old.root).despawn();
        }
        (p.doll, p.hide) = (Some((fit, doll)), Some(hide));
    }
    if p.making.is_none() && p.doll.as_ref().is_none_or(|(fit, _)| *fit != figure.who.shape()) {
        let slot = Slot::default();
        let (fit, to) = (figure.who.shape(), slot.clone());
        std::thread::spawn(move || {
            let rig = match fit { Shape::Delver(o) => Arc::new(beings::delver(&o)), Shape::Foe(kind) => beings::made(kind) };
            if let Ok(mut to) = to.lock() {
                *to = Some(rig);
            }
        });
        p.making = Some((fit, slot));
    }

    // Where it is on the glass, in whole pixels of the world's own size.
    let size = sheet.size.max(1);
    picture.inset = p.doll.as_ref().map(|_| (p.image.clone(), figure.at.map(|n| n * size)));
    camera.is_active = true;
    let each = fit(window.physical_size(), o.rows(), 0).0 as f32;
    let pixels = UVec2::new(((figure.at[2] * size) as f32 / each).ceil() as u32, ((figure.at[3] * size) as f32 / each).ceil() as u32).max(UVec2::splat(8));
    oz_engine::present::resize(&mut images, &p.image, pixels);
    if let Ok(world) = world.single() {
        *retro = *world;
        (retro.shadows, retro.highlights) = (Vec3::ONE, Vec3::ONE);
        // However badly the evening is going, it is not going badly in the mirror.
        (retro.edge_a, retro.aberration) = (0.0, 0.0);
    }

    // It turns by itself, and can be turned: with the other stick, or by dragging.
    let push = o.sticks(&d).1.x * 2.6 * dt + if d.down(Bind::Mouse(MouseButton::Right)) { d.mouse.x * 0.012 } else { 0.0 };
    if push.abs() > 0.0005 {
        p.pushed = 2.5;
        p.turned += push;
    }
    p.pushed -= dt;
    let k = 1.0 - (-7.0 * dt).exp();
    p.near += (f32::from(u8::from(figure.near)) - p.near) * k;
    if p.pushed <= 0.0 {
        if figure.near {
            // Side to side, as one looks at oneself.
            let to = (now * 0.55).sin() * 0.75;
            let gap = (to - p.turned + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            p.turned += gap * (1.0 - (-2.4 * dt).exp());
        } else {
            // Enough to see round the side of everything.
            let to = 0.15 + (now * 0.42).sin() * 0.62;
            let gap = (to - p.turned + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            p.turned += gap * (1.0 - (-1.8 * dt).exp());
        }
    }
    // `HUSH_TURN`: held still, for a picture.
    static HELD: std::sync::LazyLock<Option<f32>> = std::sync::LazyLock::new(|| std::env::var("HUSH_TURN").ok().and_then(|t| t.parse().ok()));
    p.turned = HELD.unwrap_or(p.turned);
    let aspect = pixels.x as f32 / pixels.y as f32;
    let Some((fit, doll)) = &mut p.doll else { return };
    if let Shape::Foe(kind) = *fit {
        // Until the next one is made, the last goes on standing there.
        let Model::Foe(foe) = &figure.who else { return };
        let still = Foe::new(1, kind, Vec2::ZERO, 0.0, 1.0);
        let foe = if foe.kind == kind { &**foe } else { &still };
        let seen = Seen { at: Vec2::ZERO, yaw: 0.0, gone: 0.0, speed: 0.0, hero: Vec2::NEG_Y * WATCHES_FROM, won: false, now, dt };
        let want = manner::want(foe, &mut p.mind, doll, &seen);
        doll.drive(&want, dt, |e, to, turn| {
            if let Ok(mut t) = at.get_mut(e) {
                *t = Transform::from_translation(to).with_rotation(turn);
            }
        });
        // All of them as large as the light is made for, whatever they are below.
        let (tall, wide) = (kind.facts().tall, kind.facts().wide);
        let small = MIDDLING / tall.max(wide * 1.1).max(0.1);
        if let Ok(mut t) = at.get_mut(doll.root) {
            *t = Transform::from_translation(AT + Vec3::Y * foe.aloft() * small).with_rotation(Quat::from_rotation_y(p.turned)).with_scale(Vec3::splat(doll.scale * small));
        }
        let half = 0.25f32.tan();
        let far = (ROOM_UP / half).max(ROOM_ASIDE / (half * aspect));
        // What flies hangs higher than it is tall.
        let middle = if matches!(kind.facts().body, Body::Moth | Body::Wisp) { 0.95 } else { 0.52 };
        let look = AT + Vec3::Y * tall * small * middle;
        *place = Transform::from_translation(look + Vec3::new(0.0, 0.25, -far)).looking_at(look, Vec3::Y);
        return;
    }
    let Shape::Delver(fit) = fit else { return };
    let breath = (now * 1.7).sin();
    let mut want = Pose::default();
    want.set(HIPS, 0.0, 0.0, (now * 0.6).sin() * 0.02);
    want.set(WAIST, -0.03, 0.0, (now * 0.6).sin() * -0.03);
    want.set(CHEST, -0.03 + breath * 0.022, 0.0, 0.0);
    want.set(NECK, 0.03, 0.0, 0.0);
    want.set(HEAD, 0.03 + (now * 0.43).sin() * 0.03, (now * 0.37).sin() * 0.10 * (1.0 - p.near), 0.0);
    // What is held is held out to the sides, so that what is worn can be seen.
    if fit.off.is_none() {
        want.arm(0, 0.55 + breath * 0.02, 0.0, -0.20, 0.85, 0.0);
    } else {
        want.arm(0, 0.10 + breath * 0.02, 0.35, -0.42, 1.10, 0.0);
    }
    if figure.shown {
        // Upright, and flat to whoever looks.
        want.arm(1, 0.12 + breath * 0.02, -1.20, 0.40, 0.95, 0.60);
    } else {
        want.arm(1, 0.12 + breath * 0.02, -0.30, 0.40, 0.95, -0.55);
    }
    want.leg(0, 0.02, 0.05, -0.07);
    want.leg(1, 0.05, 0.10, 0.09);
    want.set(HEM, (now * 1.1).sin() * 0.03, 0.0, 0.0);
    want.set(HEM2, (now * 1.1 - 0.8).sin() * 0.04, 0.0, 0.0);
    want.fast = 9.0;
    doll.drive(&want, dt, |e, to, turn| {
        if let Ok(mut t) = at.get_mut(e) {
            *t = Transform::from_translation(to).with_rotation(turn);
        }
    });
    if let Ok(mut t) = at.get_mut(doll.root) {
        *t = Transform::from_translation(AT).with_rotation(Quat::from_rotation_y(p.turned)).with_scale(Vec3::splat(doll.scale));
    }
    // All of them, with what they carry, whichever way the glass is longer.
    let half = 0.25f32.tan();
    let (up, over) = if figure.shown { (1.55, 0.42) } else { (1.10, 0.0) };
    let all = (up / half).max(0.62 / (half * aspect));
    let face = (0.190 / half).max(0.165 / (half * aspect));
    let far = all + (face - all) * p.near;
    let look = AT + Vec3::Y * (0.98 + over + (1.625 - 0.98) * p.near) * doll.scale;
    *place = Transform::from_translation(look + Vec3::new(0.0, 0.10 * (1.0 - p.near), -far)).looking_at(look, Vec3::Y);
}

/// The figure for one of those at the front, who are nowhere yet.
pub fn of(save: &Save) -> Outfit {
    Outfit { lit: true, ..Outfit::of(save, 0) }
}
