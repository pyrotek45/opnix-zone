//! A little photo studio far below the floor: takes a picture of everything in the catalogue,
//! one at a time, while somebody is looking at them there. The slow part, its shapes and its print,
//! is made on another thread, and nothing goes on here once the catalogue is closed.

use crate::{
    ink::hex,
    panel::Plates,
    shape::Looks,
    menu::Menu,
    stage::{self, Ready, Stage},
    things::{Item, On, What, find},
};
use bevy::{
    asset::RenderAssetUsages,
    camera::RenderTarget,
    core_pipeline::tonemapping::Tonemapping,
    platform::collections::HashMap,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
    render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages},
};

const WHERE: Vec3 = Vec3::new(0.0, -400.0, 0.0);
const SIZE: (u32, u32) = (276, 216);

#[derive(Resource, Default)]
pub struct Booth {
    done: HashMap<&'static str, Handle<Image>>,
    /// Wanted next, the last of these first.
    pub queue: Vec<&'static str>,
    camera: Option<Entity>,
    /// The lamps are up.
    lamps: Vec<Entity>,
    /// The next one is being made.
    making: Option<(&'static Item, Task<Ready>)>,
    /// What its shapes are ready for.
    made: Option<&'static str>,
    model: Option<(&'static str, Entity, Handle<Image>, u8)>,
}

impl Booth {
    pub fn get(&self, key: &str) -> Option<Handle<Image>> {
        self.done.get(key).cloned()
    }
    /// Takes these before any others.
    pub fn want(&mut self, keys: impl DoubleEndedIterator<Item = &'static str>) {
        self.queue.clear();
        for key in keys.rev() {
            if !self.done.contains_key(key) {
                self.queue.push(key);
            }
        }
    }
}

/// The middle of a thing and how big it is, whatever it hangs from.
fn frame(item: &Item) -> (Vec3, Vec3) {
    let [w, h, d] = item.size;
    let mid = match (item.what, item.on) {
        (What::Module(_) | What::Unit(_), _) => Vec3::ZERO,
        (_, On::Floor) => Vec3::Y * h * 0.5,
        (_, On::Ceiling) => Vec3::NEG_Y * h * 0.5,
        (_, On::Wall) => Vec3::ZERO,
    };
    (mid, Vec3::new(w, h, d))
}

#[allow(clippy::too_many_arguments)]
pub fn shoot(mut commands: Commands, menu: Res<Menu>, mut booth: ResMut<Booth>, looks: Option<Res<Looks>>, mut stage: ResMut<Stage>, mut plates: ResMut<Plates>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let Some(looks) = looks else { return };
    let booth = &mut *booth;
    if let Some((key, e, image, left)) = &mut booth.model {
        *left -= 1;
        if *left > 0 {
            return;
        }
        commands.entity(*e).despawn();
        booth.done.insert(key, image.clone());
        booth.model = None;
        if let Some(c) = booth.camera.take() {
            commands.entity(c).despawn();
        }
        // (A frame in between, so nobody is in somebody else's picture.)
        return;
    }
    if !menu.shopping() {
        booth.queue.clear();
        booth.lamps.drain(..).for_each(|e| commands.entity(e).despawn());
    }
    if let Some((item, task)) = &mut booth.making {
        let Some(ready) = block_on(poll_once(task)) else { return };
        stage.keep(ready, &mut plates, (&mut meshes, &mut materials, &mut images));
        let key = item.key;
        booth.making = None;
        // (The menu was closed meanwhile: made is made, the picture can wait.)
        if !menu.shopping() {
            return;
        }
        booth.queue.push(key);
        booth.made = Some(key);
    }
    let Some(item) = std::iter::from_fn(|| booth.queue.pop()).find(|k| !booth.done.contains_key(k)).and_then(find) else { return };
    if booth.made != Some(item.key) {
        booth.making = Some((item, AsyncComputeTaskPool::get().spawn(async move { stage::ready(item, item.color) })));
        return;
    }
    let mut image = Image::new_fill(Extent3d { width: SIZE.0, height: SIZE.1, depth_or_array_layers: 1 }, TextureDimension::D2, &[0; 4], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
    let image = images.add(image);
    let (mid, size) = frame(item);
    let flat = matches!(item.what, What::Module(_) | What::Unit(_)) || item.on == On::Wall;
    let from = if flat { Vec3::new(0.25, 0.12, 1.0) } else if matches!(item.what, What::Gear(_)) && size.y < 0.25 { Vec3::new(0.35, 1.1, 0.9) } else if ["monitor", "tower", "subwoofer"].contains(&item.key) { Vec3::new(0.6, 0.35, 1.0) } else { Vec3::new(0.65, 0.5, 1.0) }.normalize();
    // As near as shows all of it: every corner inside the picture.
    let look = Transform::from_translation(from).looking_at(Vec3::ZERO, Vec3::Y);
    let (tall, wide) = ((28f32.to_radians() * 0.5).tan(), (28f32.to_radians() * 0.5).tan() * SIZE.0 as f32 / SIZE.1 as f32);
    let far = (0..8)
        .map(|k| {
            let corner = size * 0.5 * Vec3::new(if k & 1 == 0 { 1.0 } else { -1.0 }, if k & 2 == 0 { 1.0 } else { -1.0 }, if k & 4 == 0 { 1.0 } else { -1.0 });
            let q = look.rotation.inverse() * corner;
            q.z + (q.y.abs() / tall).max(q.x.abs() / wide)
        })
        .fold(0.05, f32::max)
        * 1.08;
    let place = Transform::from_translation(WHERE + mid + from * far).with_rotation(look.rotation);
    let target = RenderTarget::Image(image.clone().into());
    // (A camera of its own for every picture: one that is switched off and on again forgets what it should draw.)
    let lens = Projection::Perspective(PerspectiveProjection { fov: 28f32.to_radians(), near: 0.02, far: 60.0, ..default() });
    booth.camera = Some(commands.spawn((Camera3d::default(), target, Camera { order: -1, clear_color: ClearColorConfig::Custom(Color::srgb(0.075, 0.07, 0.095)), ..default() }, lens, Tonemapping::AcesFitted, Msaa::Sample4, place)).id());
    if booth.lamps.is_empty() {
        for (at, c, k) in [(Vec3::new(2.4, 3.2, 3.2), 0xffdcb0, 1_000_000.0), (Vec3::new(-3.2, 1.4, 1.8), 0x86a8ff, 520_000.0), (Vec3::new(-0.6, 2.6, -2.6), 0xffffff, 520_000.0)] {
            let c = hex(c);
            let lamp = commands.spawn((PointLight { color: LinearRgba::rgb(c.x, c.y, c.z).into(), intensity: k, range: 12.0, ..default() }, Transform::from_translation(WHERE + at))).id();
            booth.lamps.push(lamp);
        }
    }
    let e = stage::spawn(&mut commands, &mut stage, &mut plates, &looks, (&mut meshes, &mut materials, &mut images), u32::MAX, item, item.color, Transform::from_translation(WHERE));
    booth.model = Some((item.key, e, image, 3));
}
