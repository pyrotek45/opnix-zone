//! Puts a level, its surroundings and the machines on it into the 3D world.

use crate::{
    play::Snap,
    scenery::{self, FLOOR, Mood},
    shapes::{Shape, Skin, skin},
    textures::{self, BOOST},
};
use bevy::{
    light::{CascadeShadowConfigBuilder, NotShadowCaster, NotShadowReceiver},
    post_process::dof::{DepthOfField, DepthOfFieldMode},
    render::view::Tonemapping,
    pbr::{DistanceFog, FogFalloff, ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel},
    platform::collections::HashMap,
    prelude::*,
};
use oz_brick::{
    build::{Build, Finish},
    level::{Block, Form, Ground, Level, Place},
    part::{Material, Prim},
    sim::Pose,
};

/// Meshes and materials made so far; asking twice gives the same one.
#[derive(Resource, Default)]
pub struct Kit {
    maps: HashMap<Ground, [Handle<Image>; 3]>,
    surfaces: HashMap<(Ground, u32, u32), Handle<StandardMaterial>>,
    parts: HashMap<(u16, u8), Vec<(Skin, Handle<Mesh>)>>,
    skins: HashMap<(Skin, [u8; 3], Material, Finish), Handle<StandardMaterial>>,
}

/// Everything of the level now showing; despawned with it.
#[derive(Component)]
pub struct Stage;

/// A body of a machine, a loose thing or a moving block, placed every frame from the snap.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub enum Moves {
    Body(usize, usize),
    Prop(usize),
    Mover(usize),
    /// A body of the best run so far, to race against.
    Ghost(usize),
}

/// Half of a part of a machine: which machine, part and half. In a battle it can come off.
#[derive(Component, Clone, Copy, Debug)]
pub struct Half(pub usize, pub usize, pub usize);

pub struct Bench<'a> {
    pub meshes: &'a mut Assets<Mesh>,
    pub materials: &'a mut Assets<StandardMaterial>,
    pub images: &'a mut Assets<Image>,
}

pub fn hex(h: u32) -> LinearRgba {
    Color::srgb_u8((h >> 16) as u8, (h >> 8) as u8, h as u8).to_linear()
}

pub fn place(p: &Pose) -> Transform {
    Transform::from_translation(p.at).with_rotation(p.rot)
}

impl Kit {
    fn maps(&mut self, g: Ground, images: &mut Assets<Image>) -> [Handle<Image>; 3] {
        self.maps.entry(g).or_insert_with(|| {
            let m = textures::paint(g);
            [images.add(m.colour), images.add(m.normal), images.add(m.rough)]
        }).clone()
    }

    /// What a block of the level or its surroundings is made of.
    pub fn surface(&mut self, b: &mut Bench, g: Ground, colour: u32, glow: f32) -> Handle<StandardMaterial> {
        let key = (g, colour, glow.to_bits());
        if let Some(h) = self.surfaces.get(&key) { return h.clone() }
        let c = hex(colour);
        let m = if glow > 0.0 {
            StandardMaterial { base_color: c.into(), emissive: c * glow, perceptual_roughness: 0.6, ..default() }
        } else {
            let [colour, normal, rough] = self.maps(g, b.images);
            StandardMaterial {
                base_color: (c * BOOST).with_alpha(1.0).into(),
                base_color_texture: Some(colour),
                normal_map_texture: Some(normal),
                metallic_roughness_texture: Some(rough),
                perceptual_roughness: 1.0,
                metallic: 1.0,
                reflectance: if matches!(g, Ground::Fabric | Ground::Carpet | Ground::Grass | Ground::Dirt | Ground::Sand) { 0.2 } else { 0.5 },
                uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(1.0 / textures::tile(g))),
                ..default()
            }
        };
        let h = b.materials.add(m);
        self.surfaces.insert(key, h.clone());
        h
    }

    /// What a part of a machine is finished with.
    pub fn skin(&mut self, b: &mut Bench, s: Skin, colour: [u8; 3], material: Material, finish: Finish) -> Handle<StandardMaterial> {
        let key = if s == Skin::Paint { (s, colour, material, finish) } else { (s, [0; 3], Material::Plastic, Finish::Gloss) };
        if let Some(h) = self.skins.get(&key) { return h.clone() }
        let c = Color::srgb_u8(colour[0], colour[1], colour[2]).to_linear();
        let m = match s {
            Skin::Metal => StandardMaterial { base_color: Color::linear_rgb(0.62, 0.64, 0.67), metallic: 1.0, perceptual_roughness: 0.28, ..default() },
            Skin::Flat => StandardMaterial { perceptual_roughness: 0.62, reflectance: 0.4, ..default() },
            Skin::Glow(h) => StandardMaterial { base_color: hex(h).into(), emissive: hex(h) * 2.5, perceptual_roughness: 0.4, ..default() },
            Skin::Paint => {
                let mut m = StandardMaterial { base_color: c.into(), perceptual_roughness: 0.24, reflectance: 0.5, ..default() };
                let ground = match material {
                    Material::Plastic => None,
                    Material::Wood => Some(Ground::Wood),
                    Material::Steel => Some(Ground::Metal),
                    Material::Rubber | Material::Foam => Some(Ground::Fabric),
                    Material::Glide => Some(Ground::Plastic),
                };
                if let Some(g) = ground {
                    let [colour, normal, _] = self.maps(g, b.images);
                    m.base_color = (c * BOOST).with_alpha(1.0).into();
                    (m.base_color_texture, m.normal_map_texture) = (Some(colour), Some(normal));
                    m.uv_transform = bevy::math::Affine2::from_scale(Vec2::splat(2.0 / textures::tile(g)));
                }
                match material {
                    Material::Steel => (m.metallic, m.perceptual_roughness) = (0.9, 0.35),
                    Material::Wood => m.perceptual_roughness = 0.55,
                    Material::Rubber => (m.perceptual_roughness, m.reflectance) = (0.85, 0.25),
                    Material::Foam => (m.perceptual_roughness, m.reflectance) = (1.0, 0.1),
                    Material::Glide => (m.perceptual_roughness, m.clearcoat) = (0.12, 1.0),
                    Material::Plastic => {}
                }
                match finish {
                    Finish::Gloss => {}
                    Finish::Matte => m.perceptual_roughness = m.perceptual_roughness.max(0.7),
                    Finish::Metallic => (m.metallic, m.perceptual_roughness, m.clearcoat) = (0.75, 0.38, 0.8),
                    Finish::Clear => (m.base_color, m.alpha_mode, m.perceptual_roughness, m.clearcoat) = (m.base_color.with_alpha(0.42), AlphaMode::Blend, 0.08, 1.0),
                    Finish::Neon => m.emissive = c * 2.2,
                }
                m
            }
        };
        let h = b.materials.add(m);
        self.skins.insert(key, h.clone());
        h
    }

    /// One half of a part as a few meshes, one for each kind of surface.
    pub fn part(&mut self, b: &mut Bench, kind: u16, node: u8) -> Vec<(Skin, Handle<Mesh>)> {
        self.parts.entry((kind, node)).or_insert_with(|| {
            let mut by: Vec<(Skin, Shape)> = Vec::new();
            for l in oz_brick::catalog::def(kind).looks.iter().filter(|l| l.node == node) {
                let (s, tint) = skin(l.tint);
                let i = by.iter().position(|(k, _)| *k == s).unwrap_or_else(|| { by.push((s, Shape::new())); by.len() - 1 });
                by[i].1.tint(tint).at(Transform::from_translation(l.at).with_rotation(l.rot)).prim(l.prim);
            }
            by.into_iter().map(|(s, shape)| (s, b.meshes.add(shape.textured_mesh()))).collect()
        }).clone()
    }
}

/// The mesh of a level block about its middle.
fn block_mesh(s: &mut Shape, b: &Block, at: Transform) {
    match b.form {
        Form::Box => { s.at(at).block(b.size, 0.14); }
        Form::Ball => { s.at(at).ball(b.size.x * 0.5); }
        Form::Drum => { s.at(at * Transform::from_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))).disc(b.size.x * 0.5, b.size.y); }
        Form::Ramp => { s.at(at).ramp(b.size, 1.0); }
    }
}

/// Ground, colour, glow, and whether it lets the sun through.
type Key = (Ground, u32, u32, bool);

/// Everything that stands still and looks alike becomes one mesh.
#[derive(Default)]
struct Still(HashMap<Key, Shape>);

impl Still {
    fn of(&mut self, ground: Ground, colour: u32, glow: f32, shell: bool) -> &mut Shape {
        self.0.entry((ground, colour, glow.to_bits(), shell)).or_default()
    }

    fn bit(&mut self, x: &scenery::Bit, shell: bool) {
        let s = self.of(x.ground, x.colour, x.glow, shell);
        s.at(Transform::from_translation(x.at).with_rotation(x.rot));
        match x.prim {
            Prim::Block(size) => { s.block(size, 0.35); }
            Prim::Ball(r) => { s.far_ball(r); }
            p => { s.prim(p); }
        }
    }

    fn spawn(self, commands: &mut Commands, kit: &mut Kit, b: &mut Bench) -> Vec<Entity> {
        self.0.into_iter().map(|((ground, colour, glow, shell), shape)| {
            let glow = f32::from_bits(glow);
            let mut e = commands.spawn((Stage, Mesh3d(b.meshes.add(if glow > 0.0 { shape.mesh() } else { shape.textured_mesh() })), MeshMaterial3d(kit.surface(b, ground, colour, glow))));
            if glow > 0.0 || shell { e.insert(NotShadowCaster); }
            e.id()
        }).collect()
    }
}

/// Builds the whole set. `seed` picks among variations of the scenery.
pub fn stage(commands: &mut Commands, kit: &mut Kit, b: &mut Bench, level: &Level, seed: u32) {
    let set = scenery::around(level, seed);
    room(commands, kit, b, level, &set);
    course(commands, kit, b, level, &set);
}

/// The place: everything that is there whatever the course looks like.
pub fn room(commands: &mut Commands, kit: &mut Kit, b: &mut Bench, level: &Level, set: &scenery::Set) {
    let mood = scenery::mood(level.place);
    let mut still = Still::default();
    for x in &set.bits { still.bit(x, false) }
    for x in &set.shell { still.bit(x, true) }
    still.spawn(commands, kit, b);
    for (i, bits) in set.loose.iter().enumerate() {
        let mid = scenery::middle(bits);
        let root = commands.spawn((Stage, Moves::Prop(level.props.len() + i), Transform::from_translation(mid), Visibility::default())).id();
        let mut looks: HashMap<(Ground, u32, u32), Shape> = HashMap::default();
        for x in bits {
            let s = looks.entry((x.ground, x.colour, x.glow.to_bits())).or_default();
            s.at(Transform::from_translation(x.at - mid).with_rotation(x.rot));
            match x.prim {
                Prim::Block(size) => { s.block(size, 0.35); }
                p => { s.prim(p); }
            }
        }
        for ((g, c, glow), s) in looks {
            let glow = f32::from_bits(glow);
            commands.spawn((Mesh3d(b.meshes.add(if glow > 0.0 { s.mesh() } else { s.textured_mesh() })), MeshMaterial3d(kit.surface(b, g, c, glow)), ChildOf(root)));
        }
    }
    sky(commands, b, &mood);
    lights(commands, &mood, set);
}

/// Goes round by itself, for looks: about its own x, this fast.
#[derive(Component)]
pub struct Whirl(f32);

/// Slides from `from` along `by` (studs a second) and starts again after `far` studs.
#[derive(Component)]
pub struct Drift { from: Vec3, by: Vec3, far: f32, ahead: f32 }

pub fn drift(time: Res<Time>, mut all: Query<(&Drift, &mut Transform), Without<Whirl>>, mut fans: Query<(&Whirl, &mut Transform)>) {
    let t = time.elapsed_secs_wrapped();
    for (d, mut at) in &mut all {
        let gone = (d.ahead + t * d.by.length()).rem_euclid(d.far);
        at.translation = d.from + d.by.normalize_or_zero() * gone;
        // Comes and goes softly instead of popping up.
        let edge = (gone.min(d.far - gone) / 1.5).clamp(0.02, 1.0);
        at.scale = Vec3::new(1.0, edge, 1.0);
    }
    for (w, mut at) in &mut fans { at.rotate_local_x(w.0 * time.delta_secs()) }
}

/// A gold stud on the course: gone once it is taken.
#[derive(Component)]
pub struct Coin(usize);

/// The banner of a checkpoint before (false) or after (true) it is passed.
#[derive(Component)]
pub struct Banner(usize, bool);

/// The lit part of a button, off (false) or on (true).
#[derive(Component)]
pub struct Lamp(usize, bool);

pub fn lamps(game: Option<Res<crate::game::Game>>, mut lamps: Query<(&Lamp, &mut Visibility)>) {
    let now = game.as_ref().filter(|g| !g.making()).and_then(|g| g.play.as_ref().or(g.demo.as_ref()));
    for (l, mut seen) in &mut lamps {
        let on = now.is_some_and(|p| p.now.pressed.get(l.0) == Some(&true));
        seen.set_if_neq(if on == l.1 { Visibility::Inherited } else { Visibility::Hidden });
    }
}

pub fn marks(game: Option<Res<crate::game::Game>>, time: Res<Time>, mut coins: Query<(&Coin, &mut Transform, &mut Visibility), Without<Banner>>, mut banners: Query<(&Banner, &mut Visibility), Without<Coin>>) {
    // There is no game while pictures are taken.
    let now = game.as_ref().filter(|g| !g.making()).and_then(|g| g.play.as_ref().or(g.demo.as_ref()));
    let show = |yes: bool| if yes { Visibility::Inherited } else { Visibility::Hidden };
    for (c, mut at, mut seen) in &mut coins {
        at.rotation = Quat::from_rotation_y(time.elapsed_secs() * 2.4 + c.0 as f32);
        seen.set_if_neq(show(now.is_none_or(|p| p.now.taken.get(c.0) != Some(&true))));
    }
    let passed = now.and_then(|p| p.now.checks.get(p.me)).map_or(0, |c| *c as usize);
    for (b, mut seen) in &mut banners { seen.set_if_neq(show((b.0 < passed) == b.1)); }
}

/// The course itself, with what holds it up. Returns what was made, so that a level being
/// edited can be put up again without its surroundings.
pub fn course(commands: &mut Commands, kit: &mut Kit, b: &mut Bench, level: &Level, set: &scenery::Set) -> Vec<Entity> {
    let mut still = Still::default();
    for x in &level.blocks {
        block_mesh(still.of(x.ground, x.colour, 0.0, false), x, Transform::from_translation(x.at).with_rotation(x.rot));
    }
    for x in &set.supports { still.bit(x, false) }
    let (lo, hi) = (level.goal.lo, level.goal.hi);
    // The workbench is a place too, but nothing finishes there.
    if hi.x > lo.x && level.ring == 0.0 {
        // The finish: a chequered band and a flag.
        let n = ((hi.z - lo.z) / 2.0).floor() as i32;
        for i in 0..n {
            for j in 0..2 {
                let at = vec3(lo.x + 1.0 + j as f32 * 2.0, lo.y + 0.53, (lo.z + hi.z) * 0.5 - (n - 1) as f32 + i as f32 * 2.0);
                still.of(Ground::Paper, if (i + j) % 2 == 0 { 0x202226 } else { 0xf4f2ec }, 0.0, false).at(Transform::from_translation(at)).block(vec3(2.0, 0.08, 2.0), 0.01);
            }
        }
        let pole = scenery::flag_pole(lo);
        still.of(Ground::Metal, 0xd8dde2, 0.0, false).at(Transform::from_translation(pole + Vec3::Y * 12.0).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))).disc(0.35, 24.0);
        for i in 0..8 {
            let x = i as f32 + 0.5;
            still.of(Ground::Fabric, 0xe8453a, 0.0, false).at(Transform::from_xyz(pole.x + x, pole.y + 20.5 - x * 0.06, pole.z + (x * 0.8).sin() * 0.5).with_rotation(Quat::from_rotation_y(-(x * 0.8).cos() * 0.4))).block(vec3(1.16, 6.0, 0.16), 0.02);
        }
    }
    for x in &level.buttons {
        // Plates lie, switches stand on walls; what is shot at is a round target.
        let turn = Quat::from_rotation_arc(Vec3::Y, x.way);
        let flat = |up: f32| Transform::from_translation(x.at + x.way * up).with_rotation(turn);
        still.of(Ground::Metal, 0x50565e, 0.0, false).at(flat(-0.12)).block(vec3(x.size + 1.0, 0.16, x.size + 1.0), 0.05);
        if x.shot {
            for (k, c) in [0xf4f2ec, 0xe8453a, 0xf4f2ec].into_iter().enumerate() {
                still.of(Ground::Paper, c, 0.1, false).at(Transform::from_translation(x.at + x.way * (k as f32 * 0.05)).with_rotation(Quat::from_rotation_arc(Vec3::X, x.way))).disc(x.size * (0.5 - k as f32 * 0.13), 0.2);
            }
        }
    }
    for x in &level.checks {
        // Two posts; the banner between them comes in two colours.
        for z in [-0.5, 0.5] {
            let foot = x.at + Vec3::Z * x.wide * z * 0.96;
            still.of(Ground::Metal, 0xd8dde2, 0.0, false).at(Transform::from_translation(foot + Vec3::Y * 12.5).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))).disc(0.5, 25.0);
            still.of(Ground::Plastic, 0x33383f, 0.0, false).at(Transform::from_translation(foot + Vec3::Y * 0.3)).block(vec3(3.0, 0.6, 3.0), 0.15);
        }
        for i in 0..(x.wide / 2.0) as i32 { still.of(Ground::Paper, if i % 2 == 0 { 0xffffff } else { 0x5fd06a }, 0.0, false).at(Transform::from_translation(x.at + vec3(0.0, 0.03, 1.0 - x.wide * 0.5 + i as f32 * 2.0))).block(vec3(1.2, 0.08, 2.0), 0.01); }
    }
    let mut made = still.spawn(commands, kit, b);
    if !level.road.line.is_empty() { made.append(&mut road(commands, kit, b, level)) }
    if level.hill > 0.0 {
        // A glowing ring around what counts as the top.
        let mut s = Shape::new();
        let r = level.hill;
        let top = level.blocks.iter().filter(|x| x.at.x.abs() < 1.0 && x.at.z.abs() < 1.0).map(|x| x.at.y + x.size.y * 0.5).fold(level.start.y, f32::max);
        for k in 0..40 { let t = k as f32 * std::f32::consts::TAU / 40.0; if (t.cos() * r).abs() < 8.0 && (t.sin() * r).abs() < 8.0 { s.at(Transform::from_xyz(t.cos() * r * 0.8, top + 0.04, t.sin() * r * 0.8).with_rotation(Quat::from_rotation_y(-t))).block(vec3(0.5, 0.08, 1.1), 0.02); } }
        for k in 0..32 { let t = k as f32 * std::f32::consts::TAU / 32.0; s.at(Transform::from_xyz(t.cos() * 7.0, top + 0.04, t.sin() * 7.0).with_rotation(Quat::from_rotation_y(-t))).block(vec3(0.6, 0.08, 1.2), 0.02); }
        made.push(commands.spawn((Stage, Mesh3d(b.meshes.add(s.mesh())), MeshMaterial3d(kit.surface(b, Ground::Plastic, 0xffc21e, 1.6)), NotShadowCaster)).id());
    }
    for (i, x) in level.checks.iter().enumerate() {
        for on in [false, true] {
            let mut s = Shape::new();
            s.at(Transform::IDENTITY).block(vec3(0.5, 3.4, x.wide * 0.96), 0.1);
            // Studs along the top: it is a brick after all.
            for k in 0..(x.wide / 2.6) as i32 { s.at(Transform::from_xyz(0.0, 1.9, -x.wide * 0.46 + k as f32 * 2.6).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))).disc(0.55, 0.5); }
            let look = kit.surface(b, Ground::Plastic, if on { 0x3fae4c } else { 0xe8b83c }, if on { 0.5 } else { 0.0 });
            made.push(commands.spawn((Stage, Banner(i, on), Mesh3d(b.meshes.add(s.textured_mesh())), MeshMaterial3d(look), Transform::from_translation(x.at + Vec3::Y * 23.0), if on { Visibility::Hidden } else { Visibility::Inherited })).id());
        }
    }
    // The part of a button that lights up: red while off, green once on.
    for (i, x) in level.buttons.iter().enumerate() {
        for on in [false, true] {
            let mut s = Shape::new();
            if x.shot { s.at(Transform::IDENTITY).disc(x.size * 0.12, 0.36) } else { s.at(Transform::from_rotation(Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2))).block(vec3(x.size, if on { 0.1 } else { 0.24 }, x.size), 0.04) };
            let look = kit.surface(b, Ground::Plastic, if on { 0x4cd964 } else { 0xff5a3c }, if on { 1.6 } else { 0.7 });
            made.push(commands.spawn((Stage, Lamp(i, on), Mesh3d(b.meshes.add(s.mesh())), MeshMaterial3d(look), Transform::from_translation(x.at + x.way * if x.shot { 0.1 } else { 0.0 }).with_rotation(Quat::from_rotation_arc(Vec3::X, x.way)), if on { Visibility::Hidden } else { Visibility::Inherited })).id());
        }
    }
    if !level.coins.is_empty() {
        let mut s = Shape::new();
        s.at(Transform::IDENTITY).disc(1.25, 0.5);
        s.at(Transform::IDENTITY).disc(0.8, 0.8);
        let (mesh, look) = (b.meshes.add(s.mesh()), kit.surface(b, Ground::Metal, 0xffc21e, 0.7));
        for (i, at) in level.coins.iter().enumerate() { made.push(commands.spawn((Stage, Coin(i), Mesh3d(mesh.clone()), MeshMaterial3d(look.clone()), Transform::from_translation(*at), Visibility::Inherited)).id()); }
    }
    for (i, block) in level.props.iter().map(|p| &p.block).chain(level.movers.iter().map(|m| &m.block)).enumerate() {
        let mut s = Shape::new();
        block_mesh(&mut s, block, Transform::IDENTITY);
        let what = if i < level.props.len() { Moves::Prop(i) } else { Moves::Mover(i - level.props.len()) };
        let root = commands.spawn((Stage, what, Transform::from_translation(block.at).with_rotation(block.rot), Mesh3d(b.meshes.add(s.textured_mesh())), MeshMaterial3d(kit.surface(b, block.ground, block.colour, 0.0)))).id();
        made.push(root);
        // What swings hangs on something.
        if let Some(m) = i.checked_sub(level.props.len()).map(|i| &level.movers[i]).filter(|m| m.swing != Vec3::ZERO) {
            let mut s = Shape::new();
            let far = m.swing.length();
            s.at(Transform::from_translation(m.swing * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::X, m.swing / far))).disc(0.3, far);
            commands.spawn((Mesh3d(b.meshes.add(s.textured_mesh())), MeshMaterial3d(kit.surface(b, Ground::Metal, 0x4a4e56, 0.0)), ChildOf(root)));
            let mut s = Shape::new();
            let (top, wide) = (block.at + m.swing, 15.5);
            s.at(Transform::from_translation(top + Vec3::Y * 0.6)).block(vec3(1.6, 1.6, wide * 2.0), 0.1);
            for z in [-wide, wide] { s.at(Transform::from_translation(vec3(top.x, top.y - far * 0.5 - 2.0, z))).block(vec3(1.6, far + 6.0, 1.6), 0.1); }
            made.push(commands.spawn((Stage, Mesh3d(b.meshes.add(s.textured_mesh())), MeshMaterial3d(kit.surface(b, Ground::Wood, 0x7a4e32, 0.0)), Transform::IDENTITY)).id());
        }
        // Something plain and round does not show that it turns, so it gets stripes.
        let Some(m) = i.checked_sub(level.props.len()).map(|i| &level.movers[i]).filter(|m| m.spin != Vec3::ZERO && m.swing == Vec3::ZERO) else { continue };
        let mut s = Shape::new();
        let (r, long) = (block.size.x * 0.5, block.size.y);
        for k in 0..6 {
            let turn = Quat::from_rotation_y(k as f32 * std::f32::consts::FRAC_PI_3);
            if m.spin.y != 0.0 { s.at(Transform::from_translation(turn * Vec3::X * r * 0.62 + Vec3::Y * (long * 0.5 + 0.02)).with_rotation(turn)).block(vec3(r * 0.6, 0.06, 0.5), 0.01); }
            else { s.at(Transform::from_translation(turn * Vec3::X * r).with_rotation(turn)).block(vec3(0.12, long - 0.4, 0.5), 0.02); }
        }
        commands.spawn((Mesh3d(b.meshes.add(s.textured_mesh())), MeshMaterial3d(kit.surface(b, Ground::Paper, if m.spin.y != 0.0 { 0x3f6fae } else { 0x4a4640 }, 0.0)), ChildOf(root)));
    }
    // Conveyors have slats that go along with what they carry.
    for x in level.blocks.iter().filter(|x| x.flow != 0.0) {
        let n = (x.size.x / 4.0).floor().max(1.0);
        let mesh = b.meshes.add({ let mut s = Shape::new(); s.at(Transform::IDENTITY).block(vec3(0.5, 0.1, x.size.z - 0.6), 0.02); s.textured_mesh() });
        let from = x.at + vec3(-x.flow.signum() * x.size.x * 0.5, x.size.y * 0.5, 0.0);
        for i in 0..n as usize {
            made.push(commands.spawn((Stage, Drift { from, by: Vec3::X * x.flow, far: x.size.x, ahead: i as f32 * x.size.x / n }, Mesh3d(mesh.clone()), MeshMaterial3d(kit.surface(b, Ground::Rubber, 0xe0b13c, 0.0)), Transform::from_translation(from), NotShadowCaster)).id());
        }
    }
    // Wind: blades in every fan, and streaks where it blows.
    for (at, away) in scenery::fans(level) {
        let mut s = Shape::new();
        for k in 0..4 {
            let turn = Quat::from_rotation_x(k as f32 * std::f32::consts::FRAC_PI_2);
            s.at(Transform::from_translation(turn * Vec3::Y * scenery::FAN * 0.5).with_rotation(turn * Quat::from_rotation_y(0.5))).block(vec3(0.2, scenery::FAN * 0.86, 2.4), 0.05);
        }
        made.push(commands.spawn((Stage, Whirl(16.0), Mesh3d(b.meshes.add(s.textured_mesh())), MeshMaterial3d(kit.surface(b, Ground::Plastic, 0x4a90c8, 0.0)), Transform::from_translation(at + away * 0.2).with_rotation(Quat::from_rotation_arc(Vec3::X, away)))).id());
    }
    for w in &level.winds {
        let away = w.blow.normalize_or(Vec3::Z);
        let size = w.zone.hi - w.zone.lo;
        let far = if away.x.abs() > 0.5 { size.x } else { size.z };
        let look = b.materials.add(StandardMaterial { base_color: Color::srgba(1.0, 1.0, 1.0, 0.5), unlit: true, alpha_mode: AlphaMode::Blend, ..default() });
        let mesh = b.meshes.add({ let mut s = Shape::new(); s.at(Transform::IDENTITY).block(vec3(3.4, 0.07, 0.07), 0.01); s.mesh() });
        for i in 0..18 {
            // Spread out evenly without a pattern showing.
            let (p, q) = ((i as f32 * 0.618).fract(), (i as f32 * 0.755).fract());
            let mid = w.zone.lo + size * if away.x.abs() > 0.5 { vec3(0.5, 0.3 + 0.6 * q, p) } else { vec3(p, 0.3 + 0.6 * q, 0.5) };
            let from = mid - away * far * 0.5;
            made.push(commands.spawn((Stage, Drift { from, by: w.blow * 1.2, far, ahead: i as f32 * far * 0.41 }, Mesh3d(mesh.clone()), MeshMaterial3d(look.clone()), Transform::from_translation(from).with_rotation(Quat::from_rotation_arc(Vec3::X, away)), NotShadowCaster, NotShadowReceiver)).id());
        }
    }
    let wet = b.materials.add(StandardMaterial { base_color: Color::srgba(0.10, 0.42, 0.55, 0.62), perceptual_roughness: 0.06, reflectance: 0.6, alpha_mode: AlphaMode::Blend, ..default() });
    for w in &level.water {
        let mut s = Shape::new();
        s.at(Transform::from_translation((w.lo + w.hi) * 0.5)).block(w.hi - w.lo - vec3(0.0, 0.0, 0.1), 0.02);
        made.push(commands.spawn((Stage, Mesh3d(b.meshes.add(s.mesh())), MeshMaterial3d(wet.clone()), NotShadowCaster)).id());
    }
    made
}

/// The road of a racetrack: one long ribbon with white edges, kerbs in the bends, a start line
/// with a gantry over it, and arrows that glow where it pushes.
fn road(commands: &mut Commands, kit: &mut Kit, b: &mut Bench, level: &Level) -> Vec<Entity> {
    let r = &level.road;
    let n = r.line.len() as i32;
    let mut made = Vec::new();
    // A flat strip from `a` to `z` studs right of the middle, over the pieces `on` agrees to.
    let mut strip = |a: f32, z: f32, up: f32, ground: Ground, colour: u32, glow: f32, on: &dyn Fn(i32) -> bool| {
        let mut s = Shape::new();
        let edge = |i: i32, by: f32| { let w = r.way(i); r.at(i) + vec3(-w.z, 0.0, w.x) * by + Vec3::Y * up };
        for i in (0..n).filter(|i| on(*i)) {
            let corner: Vec<u32> = [(i, a), (i, z), (i + 1, z), (i + 1, a)].iter().map(|(k, by)| s.vert(edge(*k, *by), Vec3::Y, vec2(*k as f32 * 0.25, *by * 0.12))).collect();
            s.tri(corner[0], corner[1], corner[2]);
            s.tri(corner[0], corner[2], corner[3]);
        }
        let look = kit.surface(b, ground, colour, glow);
        commands.spawn((Stage, Mesh3d(b.meshes.add(s.textured_mesh())), MeshMaterial3d(look), NotShadowCaster)).id()
    };
    let h = r.wide * 0.5;
    let (tar, line) = match level.place {
        Place::Beach => (0xc9a868, 0xffffff), Place::Winter => (0xb9d4e4, 0x2f6fb0), Place::Moon => (0x77746e, 0xffffff), Place::Party => (0x8a5a3c, 0xffffff), Place::Bedroom => (0x3d434c, 0xffe27a), _ => (0x3a3f47, 0xffffff),
    };
    // Bends, a little before and after as well.
    let bend = |i: i32| r.way(i - 5).angle_between(r.way(i + 5)) > 0.42;
    made.push(strip(-h, h, 0.05, Ground::Concrete, tar, 0.0, &|_| true));
    for s in [-1.0_f32, 1.0] {
        let (a, z) = ((s * h).min(s * (h - 0.5)), (s * h).max(s * (h - 0.5)));
        made.push(strip(a, z, 0.08, Ground::Paper, line, 0.0, &|i| !bend(i)));
        let (a, z) = ((s * h).min(s * (h - 1.3)), (s * h).max(s * (h - 1.3)));
        made.push(strip(a, z, 0.09, Ground::Plastic, 0xd8382c, 0.0, &|i| bend(i) && i.rem_euclid(4) < 2));
        made.push(strip(a, z, 0.09, Ground::Plastic, 0xf6f4ee, 0.0, &|i| bend(i) && i.rem_euclid(4) >= 2));
    }
    made.push(strip(-0.25, 0.25, 0.08, Ground::Paper, line, 0.0, &|i| i.rem_euclid(6) < 3 && (3..n - 3).contains(&i)));
    let mut still = Still::default();
    let (at, way) = (r.at(0), r.way(0));
    let turn = Quat::from_rotation_y((-way.z).atan2(way.x));
    let place = |p: Vec3| Transform::from_translation(at + turn * p).with_rotation(turn);
    let squares = (r.wide / 1.5) as i32;
    for i in 0..squares { for k in 0..3 { still.of(Ground::Paper, if (i + k) % 2 == 0 { 0x15171b } else { 0xf6f4ee }, 0.0, false).at(place(vec3(k as f32 * 1.5 - 1.5, 0.1, (i as f32 + 0.5 - squares as f32 * 0.5) * 1.5))).block(vec3(1.5, 0.05, 1.5), 0.01); } }
    // Boxes to start from.
    for k in 0..8 {
        let i = -5 - (k / 2) * 8 - (k % 2) * 3 + 2;
        let (p, w) = (r.at(i), r.way(i));
        let q = Quat::from_rotation_y((-w.z).atan2(w.x));
        let z = r.wide * if k % 2 == 0 { -0.24 } else { 0.24 };
        still.of(Ground::Paper, 0xf6f4ee, 0.0, false).at(Transform::from_translation(p + q * vec3(0.0, 0.09, z)).with_rotation(q)).block(vec3(0.35, 0.05, r.wide * 0.36), 0.01);
    }
    // The gantry, with lamps under it.
    let (side, high) = (h + 1.8, 15.0);
    for z in [-side, side] {
        still.of(Ground::Metal, 0x30353d, 0.0, false).at(place(vec3(0.0, high * 0.5, z))).block(vec3(1.0, high, 1.0), 0.1);
        still.of(Ground::Plastic, 0xe0b13c, 0.0, false).at(place(vec3(0.0, 0.6, z))).block(vec3(2.0, 1.2, 2.0), 0.15);
    }
    still.of(Ground::Plastic, 0xd8382c, 0.0, false).at(place(vec3(0.0, high + 1.0, 0.0))).block(vec3(1.4, 3.0, side * 2.0 + 1.6), 0.15);
    for i in 0..(side * 2.0 / 1.5) as i32 { for k in 0..2 { if (i + k) % 2 == 0 { still.of(Ground::Paper, 0xf6f4ee, 0.0, false).at(place(vec3(-0.72, high + 0.35 + k as f32 * 1.3, (i as f32 + 0.5) * 1.5 - side))).block(vec3(0.06, 1.3, 1.5), 0.01); } } }
    for i in 0..5 { still.of(Ground::Glass, if i < 4 { 0xff4030 } else { 0x4cff70 }, 3.0, false).at(place(vec3(-0.4, high - 1.0, (i as f32 - 2.0) * 2.4)).with_rotation(turn * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))).disc(0.6, 0.8); }
    // Pads that push: three arrows each.
    for x in &level.boosts {
        let turn = Quat::from_rotation_y((-x.way.z).atan2(x.way.x));
        still.of(Ground::Metal, 0x20242a, 0.0, false).at(Transform::from_translation(x.at + Vec3::Y * 0.1).with_rotation(turn)).block(vec3(8.0, 0.06, 8.4), 0.02);
        for k in 0..3 { for z in [-1.0_f32, 1.0] {
            still.of(Ground::Plastic, 0x35d0ff, 4.0, false).at(Transform::from_translation(x.at + turn * vec3(k as f32 * 2.4 - 2.6, 0.16, z * 1.7)).with_rotation(turn * Quat::from_rotation_y(z * 0.8))).block(vec3(0.7, 0.08, 4.4), 0.02);
        } }
    }
    made.extend(still.spawn(commands, kit, b));
    made
}

/// A dome that fades from the sky's colour overhead to the haze at the horizon.
fn sky(commands: &mut Commands, b: &mut Bench, mood: &Mood) {
    let (top, low) = (hex(mood.sky), hex(mood.air));
    let mut s = Shape::new();
    s.lathe(&(0..=20).map(|i| { let a = i as f32 / 20.0 * std::f32::consts::PI; (-a.cos(), a.sin()) }).collect::<Vec<_>>(), 32);
    for (p, c) in s.pos.iter().zip(&mut s.col) {
        // The lathe turns about x; the dome stands on its end.
        let t = p[0].max(0.0).powf(0.55);
        let k = low.mix(&top, t);
        *c = [k.red, k.green, k.blue, 1.0];
    }
    let bright = if mood.indoors { 1.0 } else { 1.15 };
    let m = b.materials.add(StandardMaterial { base_color: Color::linear_rgb(bright, bright, bright), unlit: true, cull_mode: None, fog_enabled: false, ..default() });
    commands.spawn((Stage, Mesh3d(b.meshes.add(s.mesh())), MeshMaterial3d(m), NotShadowCaster, NotShadowReceiver, Transform::from_xyz(0.0, FLOOR, 0.0).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)).with_scale(Vec3::splat(3500.0))));
}

fn lights(commands: &mut Commands, mood: &Mood, set: &scenery::Set) {
    commands.spawn((
        Stage,
        DirectionalLight { color: hex(mood.sun).into(), illuminance: mood.lux * 0.8, shadow_maps_enabled: true, shadow_depth_bias: 0.06, shadow_normal_bias: 2.0, ..default() },
        CascadeShadowConfigBuilder { num_cascades: 3, first_cascade_far_bound: 70.0, maximum_distance: 520.0, minimum_distance: 1.0, overlap_proportion: 0.2 }.build(),
        Transform::default().looking_to(mood.towards, Vec3::Y),
    ));
    for (at, colour, strength, reach) in &set.lamps {
        commands.spawn((Stage, Transform::from_translation(*at), PointLight { color: hex(*colour).into(), intensity: strength * reach * reach * 2600.0, range: reach * 1.7, radius: 2.0, ..default() }));
    }
}

/// How good it should look, out of the settings.
#[derive(Clone, Copy, Debug)]
pub struct Quality {
    pub bloom: f32,
    /// How strongly things near and far go soft, as if it were all tiny.
    pub miniature: f32,
}

/// The camera's own effects for a place.
pub fn eye(b: &mut Bench, mood: &Mood, q: Quality, distance: f32) -> impl Bundle + use<> {
    let c = |h: u32| { let l = hex(h); vec3(l.red, l.green, l.blue) };
    let sun = -mood.towards.normalize();
    let (diffuse, specular) = textures::studio(c(mood.sky), c(mood.side), c(mood.below), &[(sun, c(mood.sun) * 5.0, 0.25), (vec3(-0.6, 0.7, 0.5), Vec3::splat(1.4), 0.35)]);
    (
        bevy::camera::Hdr,
        Tonemapping::AcesFitted,
        oz_engine::swift::glow(0.16 * q.bloom),
        EnvironmentMapLight { diffuse_map: b.images.add(diffuse), specular_map: b.images.add(specular), intensity: mood.fill * 0.72, ..default() },
        DistanceFog { color: hex(mood.air).into(), falloff: FogFalloff::Linear { start: mood.far * 0.35, end: mood.far * 2.6 }, ..default() },
        DepthOfField { mode: DepthOfFieldMode::Gaussian, focal_distance: distance, aperture_f_stops: 0.0065 / q.miniature.max(0.05), max_circle_of_confusion_diameter: 24.0, ..default() },
        Msaa::Off,
        ScreenSpaceAmbientOcclusion { quality_level: ScreenSpaceAmbientOcclusionQualityLevel::Low, constant_object_thickness: 2.0, ..default() },
    )
}

/// Spawns a machine: one entity for each body, with the part halves that belong to it inside.
pub fn machine(commands: &mut Commands, kit: &mut Kit, b: &mut Bench, build: &Build, number: usize) -> Vec<(usize, Entity)> {
    let skeleton = build.skeleton();
    let bodies: Vec<Entity> = (0..skeleton.bodies).map(|i| commands.spawn((Stage, Moves::Body(number, i), Transform::default(), Visibility::default())).id()).collect();
    for (p, part) in build.parts.iter().enumerate() {
        let at = Transform::from_translation(part.at.as_vec3()).with_rotation(part.orient().quat());
        for node in 0..part.def().nodes {
            for (s, mesh) in kit.part(b, part.kind, node) {
                let look = kit.skin(b, s, part.colour, part.material, part.finish);
                commands.spawn((Mesh3d(mesh), MeshMaterial3d(look), at, Half(number, p, node as usize), ChildOf(bodies[skeleton.body[p][node as usize]])));
            }
        }
    }
    build.parts.iter().enumerate().filter(|(_, p)| !p.stickers.is_empty()).map(|(i, _)| (i, bodies[skeleton.body[i][0]])).collect()
}

/// The best run so far, as if made of thin glass.
pub fn ghost(commands: &mut Commands, kit: &mut Kit, b: &mut Bench, best: &crate::play::Trace) {
    let look = b.materials.add(StandardMaterial { base_color: Color::srgba(0.75, 0.9, 1.0, 0.20), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.3, ..default() });
    let n = best.body_of.iter().flatten().max().map_or(0, |m| m + 1);
    let bodies: Vec<Entity> = (0..n).map(|i| commands.spawn((Stage, Moves::Ghost(i), Transform::from_scale(Vec3::ZERO), Visibility::default())).id()).collect();
    for (part, at) in best.build.parts.iter().zip(&best.body_of) {
        let seat = Transform::from_translation(part.at.as_vec3()).with_rotation(part.orient().quat());
        for node in 0..part.def().nodes {
            for (_, mesh) in kit.part(b, part.kind, node) { commands.spawn((Mesh3d(mesh), MeshMaterial3d(look.clone()), seat, NotShadowCaster, NotShadowReceiver, ChildOf(bodies[at[node as usize]]))); }
        }
    }
}

/// Hands parts that came off to the bodies they belong to now.
pub fn come_off(mut commands: Commands, game: Option<Res<crate::game::Game>>, mut seen: Local<(u64, u32)>, bodies: Query<(Entity, &Moves)>, halves: Query<(Entity, &Half, &ChildOf)>) {
    let Some(p) = game.as_ref().and_then(|g| g.play.as_ref()) else { return };
    let now = (p.id, p.breaks);
    if now == *seen { return }
    if p.breaks == 0 { *seen = now; return }
    let mut at: HashMap<(usize, usize), Entity> = bodies.iter().filter_map(|(e, m)| if let Moves::Body(m, i) = m { Some(((*m, *i), e)) } else { None }).collect();
    // The scene is not up yet.
    if at.is_empty() { return }
    *seen = now;
    for (e, h, parent) in &halves {
        let Some(body) = p.body_of.get(h.0).and_then(|m| m.get(h.1)).and_then(|q| q.get(h.2)) else { continue };
        let to = *at.entry((h.0, *body)).or_insert_with(|| commands.spawn((Stage, Moves::Body(h.0, *body), place(&p.body(h.0, *body)), Visibility::default())).id());
        if parent.parent() != to { commands.entity(e).insert(ChildOf(to)); }
    }
}

/// Puts everything that moves where the snap says.
pub fn follow<F: bevy::ecs::query::QueryFilter>(snap: &Snap, moving: &mut Query<(&Moves, &mut Transform), F>) {
    for (what, mut at) in moving {
        let pose = match *what {
            Moves::Body(m, i) => snap.bodies.get(m).and_then(|m| m.get(i)),
            Moves::Prop(i) => snap.props.get(i),
            Moves::Mover(i) => snap.movers.get(i),
            Moves::Ghost(_) => None,
        };
        if let Some(p) = pose { *at = place(p) }
    }
}

/// Whether every shader asked for so far is ready to draw with. Things whose shader is still
/// being compiled are simply not in the picture, so nothing should be shown before this is true.
#[derive(Resource, Clone, Default)]
pub struct Ready(std::sync::Arc<std::sync::atomic::AtomicU32>);

impl Ready {
    /// Frames since the last shader was compiled.
    pub fn calm(&self) -> u32 {
        self.0.load(std::sync::atomic::Ordering::Relaxed)
    }
}

pub fn plugin(app: &mut App) {
    use bevy::render::{Render, RenderApp, render_resource::PipelineCache};
    let ready = Ready::default();
    app.insert_resource(ready.clone()).init_resource::<Kit>().add_systems(Update, (drift, marks, lamps, come_off.after(crate::drive::drive)));
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.insert_resource(ready).add_systems(Render, |cache: Res<PipelineCache>, ready: Res<Ready>| {
            let busy = cache.waiting_pipelines().next().is_some();
            ready.0.store(if busy { 0 } else { ready.calm() + 1 }, std::sync::atomic::Ordering::Relaxed);
        });
    }
}
