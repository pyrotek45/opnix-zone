//! What is outside, painted once. A forest or a town is a million triangles and a costly picture,
//! and through a window none of it changes: so it is drawn six times from the middle of the room,
//! once each way, and from then on those six pictures stand outside instead.
//!
//! With EVERYTHING it stays as it is, and things near and far move past each other as they should.

use crate::{app::Eye, outside, room::hole, session::Session, shape::Looks, stage::Quality, studio::Room};
use bevy::{
    camera::{Hdr, RenderTarget, visibility::{NoFrustumCulling, RenderLayers}},
    core_pipeline::tonemapping::Tonemapping,
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
    render::render_resource::{Extent3d, TextureFormat},
};
use oz_engine::{lod::{AsItIs, Elsewhere}, warmup::Warmup};

/// How far off the pictures stand, and how high the eye was that saw them.
const FAR: f32 = 60.0;
const EYES: f32 = 1.6;
/// How long each way is looked at: the picture asked for now is there a frame or two later.
const EACH: u32 = 4;
/// Nothing is painted before the graphics card has been ready for this many frames.
const READY: u32 = 8;

const WAYS: [(Vec3, Vec3); 6] = [(Vec3::NEG_Z, Vec3::Y), (Vec3::X, Vec3::Y), (Vec3::Z, Vec3::Y), (Vec3::NEG_X, Vec3::Y), (Vec3::Y, Vec3::Z), (Vec3::NEG_Y, Vec3::NEG_Z)];

#[derive(Resource, Default)]
pub struct Panorama {
    of: Option<([f32; 3], [u8; 4], u8, u8)>,
    /// What is really there, what moves, and the pictures.
    still: Option<Entity>,
    live: Option<Entity>,
    walls: Option<Entity>,
    painting: Option<Painting>,
    /// Whether the eye should see what is really there.
    real: bool,
}

impl Panorama {
    /// It is still being painted.
    pub fn busy(&self) -> bool {
        self.painting.is_some()
    }
}

struct Painting {
    camera: Entity,
    faces: [Handle<Image>; 6],
    ready: u32,
    frame: u32,
}

fn side(quality: u8, face: usize) -> u32 {
    let whole = if quality == 0 { 768 } else { 1536 };
    if face < 4 { whole } else { whole / 2 }
}

fn windows(room: &Room) -> bool {
    room.windows.iter().enumerate().any(|(n, w)| hole(*w, room.size[if n % 2 == 0 { 0 } else { 2 }], room.size[1]).is_some())
}

/// Keeps what is outside as it should be.
#[allow(clippy::too_many_arguments)]
pub fn follow(mut commands: Commands, session: Res<Session>, quality: Res<Quality>, looks: Res<Looks>, warm: Res<Warmup>, mut p: ResMut<Panorama>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>, mut eyes: Query<&mut RenderLayers, With<Eye>>, mut cameras: Query<(&mut RenderTarget, &mut Projection, &mut Transform), Without<Eye>>) {
    let p = &mut *p;
    let room = &session.studio.room;
    let now = (room.size, room.windows, room.outside, quality.0 as u8);
    // (The pictures there are do for LIGHT as well: painting them again is a second of waiting.)
    if let Some(of) = &mut p.of && p.walls.is_some() && (of.0, of.1, of.2) == (now.0, now.1, now.2) && now.3 < of.3 && of.3 < 2 {
        of.3 = now.3;
    }
    if p.of != Some(now) {
        p.of = Some(now);
        for e in [p.still.take(), p.live.take(), p.walls.take(), p.painting.take().map(|c| c.camera)].into_iter().flatten() {
            commands.entity(e).despawn();
        }
        if !windows(room) {
            return;
        }
        let root = || (Transform::IDENTITY, Visibility::Inherited);
        let (still, live) = (commands.spawn(root()).id(), commands.spawn(root()).id());
        outside::raise(&mut commands, still, live, room, &looks, &mut meshes, &mut materials);
        (p.still, p.live, p.real) = (Some(still), Some(live), true);
        if quality.0 < crate::save::Picture::Everything {
            let faces: [Handle<Image>; 6] = std::array::from_fn(|n| {
                let mut image = Image::new_target_texture(1, 1, TextureFormat::Rgba16Float, None);
                let s = side(quality.0 as u8, n);
                image.resize(Extent3d { width: s, height: s, depth_or_array_layers: 1 });
                image.sampler = bevy::image::ImageSampler::linear();
                images.add(image)
            });
            let camera = commands.spawn((
                Camera3d::default(),
                Camera { order: -20, clear_color: ClearColorConfig::Custom(Color::BLACK), is_active: false, ..default() },
                Hdr,
                Tonemapping::None,
                Msaa::Sample4,
                Projection::Perspective(PerspectiveProjection { near: 0.1, far: 3000.0, aspect_ratio: 1.0, fov: 1.5, ..default() }),
                RenderLayers::layer(outside::LAYER),
                RenderTarget::Image(faces[0].clone().into()),
                Transform::from_xyz(0.0, EYES, 0.0),
            )).id();
            p.painting = Some(Painting { camera, faces, ready: 0, frame: 0 });
        }
    }
    if let Some(it) = &mut p.painting {
        it.ready = if it.frame > 0 || warm.is_done() { it.ready + 1 } else { 0 };
        if it.ready > READY {
            let n = (it.frame / EACH) as usize;
            if n < 6 {
                if it.frame.is_multiple_of(EACH) && let Ok((mut target, mut lens, mut at)) = cameras.get_mut(it.camera) {
                    *target = RenderTarget::Image(it.faces[n].clone().into());
                    // (One pixel more on every side, so there is no seam between two of them.)
                    let s = side(quality.0 as u8, n) as f32;
                    if let Projection::Perspective(l) = &mut *lens {
                        l.fov = 2.0 * (s / (s - 2.0)).atan();
                    }
                    *at = Transform::from_xyz(0.0, EYES, 0.0).looking_to(WAYS[n].0, WAYS[n].1);
                    commands.entity(it.camera).entry::<Camera>().and_modify(|mut c| c.is_active = true);
                }
                // (This camera draws with shaders of its own, asked for when it first looks. Until
                // they are there it sees nothing, and what is painted now is there to stay.)
                if it.frame % EACH < EACH - 1 || warm.is_done() {
                    it.frame += 1;
                }
            } else {
                commands.entity(it.camera).despawn();
                let walls = commands.spawn((Transform::from_xyz(0.0, EYES, 0.0), Visibility::Inherited)).id();
                for (n, (way, up)) in WAYS.iter().enumerate() {
                    let look = materials.add(StandardMaterial { base_color_texture: Some(it.faces[n].clone()), unlit: true, fog_enabled: false, ..default() });
                    let edge = 1.0 / side(quality.0 as u8, n) as f32;
                    let mesh = Rectangle::new(FAR * 2.0, FAR * 2.0).mesh().build().with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[1.0 - edge, edge], [edge, edge], [edge, 1.0 - edge], [1.0 - edge, 1.0 - edge]]);
                    commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(look), Transform::from_translation(*way * FAR).looking_to(*way, *up), NotShadowCaster, NotShadowReceiver, NoFrustumCulling, AsItIs, Elsewhere, ChildOf(walls)));
                }
                p.walls = Some(walls);
                if let Some(e) = p.still.take() {
                    commands.entity(e).despawn();
                }
                (p.painting, p.real) = (None, false);
            }
        }
    }
    let want = if p.real { RenderLayers::from_layers(&[0, outside::LAYER, outside::FALLING]) } else { RenderLayers::from_layers(&[0, outside::FALLING]) };
    for mut l in &mut eyes {
        if *l != want {
            *l = want.clone();
        }
    }
}
