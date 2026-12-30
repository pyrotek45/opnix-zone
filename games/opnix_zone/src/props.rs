//! What the scenes on the shelf are built with: the games' own models, robots, track and
//! marbles, plus lamps and embers. And what makes them move.

use bevy::{ecs::system::SystemParam, light::NotShadowCaster, prelude::*};
use oz_client::{
    art::{AnimPart, Art, ArtPlugin, Baked},
    avatar::{Pose, RobotParts, animate_rigs, bake_robots, spawn_robot},
};
use oz_core::model::{Anim, BlockModel};
use oz_engine::sculpt::Shape;
use oz_sim::player::stance;
use slipstone::{
    geometry::Patch,
    marbles::{self, Tailor, Wardrobe},
    stage::{Kit, all_layers, make_kit},
};
use std::f32::consts::TAU;

/// The world whose colors the Slipstone track wears here: the night city.
const WORLD: u8 = 2;
/// Paints that shine by themselves are this much brighter than white, for the bloom.
const SHINE: f32 = 3.0;

#[derive(SystemParam)]
pub struct Props<'w, 's> {
    pub commands: Commands<'w, 's>,
    pub meshes: ResMut<'w, Assets<Mesh>>,
    pub materials: ResMut<'w, Assets<StandardMaterial>>,
    images: ResMut<'w, Assets<Image>>,
    art: Res<'w, Art>,
    robots: Res<'w, RobotParts>,
    kit: ResMut<'w, Kit>,
    wardrobe: ResMut<'w, Wardrobe>,
    looks: Res<'w, nightpatch::shape::Looks>,
    rooms: ResMut<'w, nightpatch::stage::Stage>,
    plates: ResMut<'w, nightpatch::panel::Plates>,
}

/// How a thing moves by itself.
#[derive(Component, Clone, Copy)]
pub enum Motion {
    Turn(Vec3, f32),
    Bob { base: f32, by: f32, speed: f32 },
    /// Rolls round in a circle (`round`), at `speed`, as a ball of `radius` does.
    Roll { round: f32, height: f32, radius: f32, speed: f32, start: f32 },
    /// Rises, wavers and starts again below.
    Ember(f32),
    /// Looks about.
    Watch(f32),
}

/// A light that is only at full strength while its scene is the chosen one.
#[derive(Component)]
pub struct Lamp(pub f32);

impl Props<'_, '_> {
    pub fn model(&mut self, root: Entity, model: &BlockModel, at: Transform) -> Entity {
        let baked = self.art.bake(model, &mut self.meshes);
        let entity = self.commands.spawn((at, ChildOf(root))).id();
        self.art.spawn(&mut self.commands, entity, &baked);
        entity
    }

    /// An Iron Town robot of team 0 or 1, with a gun, at the ready or down behind cover.
    pub fn robot(&mut self, root: Entity, team: u8, gun: Option<&BlockModel>, at: Transform, crouched: bool) {
        let gun: Option<Baked> = gun.map(|gun| self.art.bake(gun, &mut self.meshes));
        let entity = self.commands.spawn((at, ChildOf(root))).id();
        let rig = spawn_robot(&mut self.commands, &self.art, &self.robots, entity, team, gun.as_ref());
        self.commands.entity(entity).insert((rig, Pose { stance: if crouched { stance::CROUCH } else { stance::STAND }, aiming: !crouched, ..default() }, Motion::Watch(at.rotation.to_euler(EulerRot::YXZ).0)));
    }

    /// Something sculpted with `oz_engine`: what takes the light, and what gives it.
    pub fn sculpted(&mut self, root: Entity, shape: &Shape, at: Transform) -> Entity {
        let entity = self.commands.spawn((at, Visibility::default(), ChildOf(root))).id();
        let baked = shape.bake(&mut self.meshes);
        if let Some(mesh) = baked.lit {
            let dull = self.materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.62, reflectance: 0.28, ..default() });
            self.commands.spawn((Mesh3d(mesh), MeshMaterial3d(dull), ChildOf(entity)));
        }
        if let Some(mesh) = baked.unlit {
            let alight = self.materials.add(StandardMaterial { base_color: Color::linear_rgb(SHINE, SHINE, SHINE), unlit: true, ..default() });
            self.commands.spawn((Mesh3d(mesh), MeshMaterial3d(alight), NotShadowCaster, ChildOf(entity)));
        }
        entity
    }

    /// A stretch of Slipstone track.
    pub fn track(&mut self, root: Entity, patch: Patch, at: Transform) {
        let material = self.kit.surface(&mut self.materials, WORLD, patch.skin, patch.tint);
        self.commands.spawn((Mesh3d(self.meshes.add(patch.mesh())), MeshMaterial3d(material), at, ChildOf(root)));
    }

    /// One of Slipstone's marbles (an index into `marbles::DESIGNS`), `size` across.
    pub fn marble(&mut self, root: Entity, design: usize, size: f32) -> Entity {
        let body = self.commands.spawn((Transform::from_scale(Vec3::splat(size)), Visibility::default(), ChildOf(root))).id();
        Tailor { commands: &mut self.commands, wardrobe: &mut self.wardrobe, kit: &mut self.kit, materials: &mut self.materials, images: &mut self.images }.dress(body, design, &all_layers());
        body
    }

    /// Gapworks' desks with a machine across them. What comes back wants to turn.
    pub fn gapworks(&mut self, root: Entity) -> Entity {
        gapworks::shelf::scene(&mut self.commands, &mut self.meshes, &mut self.materials, &mut self.images, root)
    }

    /// A corner of a Nightpatch studio.
    pub fn studio(&mut self, root: Entity) {
        nightpatch::showcase::build(&mut self.commands, &mut self.rooms, &mut self.plates, &self.looks, (&mut self.meshes, &mut self.materials, &mut self.images), root);
    }

    pub fn lamp(&mut self, root: Entity, at: Vec3, color: Vec3, lumens: f32) {
        self.commands.spawn((Lamp(lumens), PointLight { color: Color::linear_rgb(color.x, color.y, color.z), intensity: 0.0, range: 9.0, radius: 0.12, ..default() }, Transform::from_translation(at), ChildOf(root)));
    }

    pub fn embers(&mut self, root: Entity, count: usize, color: Vec3) {
        let mesh = self.meshes.add(Sphere::new(0.022).mesh().ico(1).unwrap_or_else(|_| Sphere::new(0.022).mesh().uv(6, 4)));
        let glow = color * 9.0;
        let material = self.materials.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(glow.x, glow.y, glow.z), ..default() });
        for i in 0..count {
            self.commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), Transform::default(), NotShadowCaster, Motion::Ember(i as f32 / count as f32), ChildOf(root)));
        }
    }
}

pub struct PropsPlugin;

/// When the shared models are there, and scenes can be built from them.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Stocked;

impl Plugin for PropsPlugin {
    fn build(&self, app: &mut App) {
        nightpatch::showcase::install(app);
        app.add_plugins(ArtPlugin)
            .init_resource::<Wardrobe>()
            .add_systems(PreStartup, make_kit)
            .add_systems(Startup, (polish, nightpatch::shape::setup, marbles::open, bake_robots, ApplyDeferred).chain().in_set(Stocked))
            .add_systems(Update, (moves, pulse, watch.before(animate_rigs), animate_rigs, marbles::whirl));
    }
}

/// The shooters light their paints in a pass of their own; here they stand in plain light,
/// a little glossier, and what glows is bright enough to bloom.
fn polish(art: Res<Art>, mut materials: ResMut<Assets<StandardMaterial>>) {
    if let Some(mut lit) = materials.get_mut(&art.lit) {
        lit.perceptual_roughness = 0.55;
    }
    if let Some(mut unlit) = materials.get_mut(&art.unlit) {
        unlit.base_color = Color::linear_rgb(SHINE, SHINE, SHINE);
    }
    for (_, handle) in art.glowing() {
        if let Some(mut paint) = materials.get_mut(handle) {
            let c = paint.base_color.to_linear() * SHINE;
            paint.base_color = Color::linear_rgb(c.red, c.green, c.blue);
        }
    }
}

fn moves(time: Res<Time>, mut things: Query<(&Motion, &mut Transform)>) {
    let (now, dt) = (time.elapsed_secs(), time.delta_secs());
    for (motion, mut at) in &mut things {
        match *motion {
            Motion::Turn(axis, speed) => at.rotate_local(Quat::from_axis_angle(axis, speed * dt)),
            Motion::Bob { base, by, speed } => at.translation.y = base + (now * speed).sin() * by,
            Motion::Roll { round, height, radius, speed, start } => {
                let angle = start + now * speed / round;
                let out = Vec3::new(angle.cos(), 0.0, -angle.sin());
                at.translation = out * round + Vec3::Y * height;
                // Rolling forward turns it about the line that points out of the circle.
                at.rotation = (Quat::from_axis_angle(out, -speed / radius * dt) * at.rotation).normalize();
            }
            Motion::Ember(start) => {
                let life = (start + now * 0.11 * (1.0 + (start * 37.0).sin().abs())).fract();
                let around = start * TAU * 7.3 + now * 0.25;
                let far = 0.5 + 1.9 * (start * 91.7).sin().abs();
                at.translation = Vec3::new(around.cos() * far, 0.3 + life * 3.6, around.sin() * far) + Vec3::X * (now * 1.3 + start * 50.0).sin() * 0.12;
                at.scale = Vec3::splat((life * TAU * 0.5).sin().max(0.0) + 0.001);
            }
            Motion::Watch(_) => {}
        }
    }
}

fn watch(time: Res<Time>, mut robots: Query<(&Motion, &mut Transform, &mut Pose)>) {
    let now = time.elapsed_secs();
    for (motion, mut at, mut pose) in &mut robots {
        if let Motion::Watch(yaw) = *motion {
            let phase = yaw * 5.0;
            at.rotation = Quat::from_rotation_y(yaw + 0.22 * (now * 0.55 + phase).sin() + 0.08 * (now * 1.3 + phase).sin());
            pose.pitch = 0.05 * (now * 0.8 + phase).sin();
        }
    }
}

/// Turning and beating parts of block models.
fn pulse(time: Res<Time>, mut parts: Query<(&AnimPart, &mut Transform)>) {
    let now = time.elapsed_secs();
    for (part, mut at) in &mut parts {
        match part.anim {
            Anim::Spin { speed } => at.rotation = part.base.rotation * Quat::from_rotation_y(now * speed),
            Anim::Pulse => at.scale = part.base.scale * (1.0 + 0.08 * (now * 3.0).sin()),
            Anim::Bob => at.translation.y = part.base.translation.y + 0.06 * (now * 2.0).sin(),
            _ => {}
        }
    }
}
