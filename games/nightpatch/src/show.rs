//! Pictures that move and lights that dance: televisions, the arcade's screen, boards people
//! write on, the dance floor, stage lights, lasers, and what a mirror ball throws about.

use crate::{
    app::Eye,
    arcade::Arcade,
    computer::{self, Desk, Info},
    hands::Me,
    pad::Pad,
    reach,
    together::{self, Eyes, Tables},
    ink::{Canvas, Side, cloud, hash, hex},
    more,
    room,
    session::Session,
    sound::Sound,
    studio::Id,
    things::Item,
};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
    render::{
        mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    },
};
use std::f32::consts::{PI, TAU};

/// A colour from round the wheel: 0 and 1 are the same red.
pub fn wheel(h: f32) -> Vec3 {
    let k = |o: f32| (((h + o).rem_euclid(1.0) * 6.0 - 3.0).abs() - 1.0).clamp(0.0, 1.0);
    let c = Vec3::new(k(0.0), k(2.0 / 3.0), k(1.0 / 3.0));
    c * c * (3.0 - 2.0 * c)
}

#[derive(Component)]
pub struct Picture {
    id: Id,
    key: &'static str,
    image: Handle<Image>,
    material: Handle<StandardMaterial>,
    canvas: Canvas,
    /// When it is drawn next.
    next: f32,
    /// What was written on it when it was drawn last.
    said: Option<String>,
    glimmer: Option<Entity>,
    /// What only changes when somebody does something, and what it was like when it was painted.
    base: Canvas,
    like: Like,
    screen: computer::Screen,
    /// Shows the computer instead of its own picture.
    mirror: bool,
}

#[derive(PartialEq, Default)]
enum Like {
    #[default]
    Nothing,
    Game(u32, Box<Eyes>),
}

/// A stage light and its beams.
#[derive(Component)]
pub struct Rig {
    id: Id,
    key: &'static str,
    head: Entity,
    beams: Vec<(Entity, Handle<StandardMaterial>)>,
    light: Entity,
}

/// Points of light on the walls.
#[derive(Component)]
pub struct Sparks {
    root: Entity,
    id: Id,
    from: Vec3,
    mesh: Handle<Mesh>,
    stars: bool,
}

fn glowing(c: Vec3) -> StandardMaterial {
    StandardMaterial { base_color: LinearRgba::rgb(c.x, c.y, c.z).into(), unlit: true, alpha_mode: AlphaMode::Add, cull_mode: None, fog_enabled: false, double_sided: true, ..default() }
}

/// Flat pieces with colours of their own.
fn flat(pieces: &[([Vec3; 4], [f32; 4])]) -> Mesh {
    let (mut at, mut color, mut index) = (vec![], vec![], vec![]);
    for (c, k) in pieces {
        let i = at.len() as u32;
        at.extend(c.map(|p| p.to_array()));
        color.extend(k.map(|k| [k, k, k, 1.0]));
        index.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    }
    let n = at.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, color)
        .with_inserted_indices(Indices::U32(index))
}

/// Puts a projector's picture on the wall it looks at: how far away that is decides how big.
pub fn throw(session: Res<Session>, mut pictures: Query<(&Picture, &mut Transform)>) {
    for (p, mut at) in pictures.iter_mut().filter(|p| p.0.key == "projector") {
        let Some(root) = reach::place(&session.studio, p.id) else { continue };
        let to = thrown(root, session.studio.room.size);
        if at.translation.distance(to.translation) > 0.001 || at.scale.distance(to.scale) > 0.001 || at.rotation.dot(to.rotation).abs() < 0.99999 {
            *at = to;
        }
    }
}

fn thrown(root: Transform, room: [f32; 3]) -> Transform {
    let (from, dir) = (root.transform_point(Vec3::new(0.0, 0.055, 0.0)), root.rotation * Vec3::NEG_Z);
    let wall = |p: f32, d: f32, half: f32| if d.abs() < 1e-3 { f32::MAX } else { (half * d.signum() - p) / d };
    let (x, z) = (wall(from.x, dir.x, room[0] * 0.5), wall(from.z, dir.z, room[2] * 0.5));
    let far = x.min(z).max(0.1);
    // (Flat on the wall, not square to the lens: that is what the keystone knob is for.)
    let out = if x < z { Vec3::X * -dir.x.signum() } else { Vec3::Z * -dir.z.signum() };
    let high = (far * 0.36).clamp(0.2, room[1] * 0.8);
    let y = (from.y + 0.1 + high * 0.5).min(room[1] - high * 0.5 - 0.08);
    let at = from + dir * far + out * 0.03;
    let there = Transform::from_translation(Vec3::new(at.x, y, at.z)).with_rotation(Quat::from_rotation_arc(Vec3::Z, out));
    let back = root.rotation.inverse();
    Transform { translation: back * (there.translation - root.translation), rotation: back * there.rotation, scale: Vec3::splat(high / 0.9) }
}

/// Gives a thing its screen or its beams, if it has any.
pub fn fit(commands: &mut Commands, item: &'static Item, id: Id, root: Entity, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>) {
    if let Some((at, size)) = more::screen_of(item) {
        let wide = match item.key { "wallscreen" | "projector" => 256.0, "tv" => 224.0, "whiteboard" => 420.0, "stand_music" => 300.0, "tape" => 172.0, "dancefloor" => 80.0, _ => 176.0 };
        let points = together::points(item.key).unwrap_or(Vec2::new(wide, wide * size.y / size.x));
        let canvas = Canvas::new(points.x as usize, points.y as usize, Vec3::ZERO);
        let mut image = canvas.image(false);
        image.data = Some([4, 4, 5, 255].repeat(canvas.w * canvas.h));
        image.texture_descriptor.mip_level_count = 1;
        image.asset_usage = RenderAssetUsages::all();
        let image = images.add(image);
        let paper = matches!(item.key, "whiteboard" | "stand_music" | "tape");
        let k = if item.key == "dancefloor" { 1.5 } else { 1.25 };
        let material = materials.add(if matches!(item.key, "games_table" | "dartboard") {
            // (Lit by the room, and a little by itself: one wants to read cards at night.)
            StandardMaterial { base_color_texture: Some(image.clone()), emissive_texture: Some(image.clone()), emissive: LinearRgba::rgb(0.22, 0.22, 0.22), perceptual_roughness: 0.8, ..default() }
        } else if item.key == "projector" {
            // Only light: where the picture is black, the wall stays what it is.
            StandardMaterial { base_color_texture: Some(image.clone()), unlit: true, alpha_mode: AlphaMode::Add, fog_enabled: false, ..default() }
        } else if paper {
            StandardMaterial { base_color_texture: Some(image.clone()), perceptual_roughness: 0.5, ..default() }
        } else {
            StandardMaterial { base_color_texture: Some(image.clone()), base_color: LinearRgba::rgb(k, k, k).into(), unlit: true, ..default() }
        });
        let screen = commands.spawn((Mesh3d(meshes.add(Rectangle::from_size(size))), MeshMaterial3d(material.clone()), at, NotShadowCaster, ChildOf(root))).id();
        // What is on the screen lights the room.
        let glimmer = (!paper && !matches!(item.key, "laptop" | "clock_beat" | "games_table" | "dartboard")).then(|| {
            let ahead = at * Transform::from_xyz(0.0, 0.0, if item.key == "dancefloor" { 0.5 } else { 0.35 });
            commands.spawn((crate::light::Live, Visibility::Hidden, PointLight { intensity: 0.0, range: 6.0, radius: 0.0, shadow_maps_enabled: false, ..default() }, if item.key == "projector" { Transform::from_xyz(0.0, 0.0, 0.5) } else { ahead }, ChildOf(if item.key == "projector" { screen } else { root }))).id()
        });
        commands.entity(screen).insert(Picture { id, key: item.key, image, material, canvas, next: 0.0, said: None, glimmer, base: Canvas::new(1, 1, Vec3::ZERO), like: Like::Nothing, screen: default(), mirror: false });
    }
    match item.key {
        "spot" | "laser" | "tubes" => {
            let quiet = || (NotShadowCaster, NotShadowReceiver, NoFrustumCulling);
            let at = match item.key { "spot" => Transform::from_xyz(0.0, -0.42, 0.0), "laser" => Transform::from_xyz(0.0, 0.15, 0.106), _ => Transform::from_xyz(0.0, 0.1, 0.0) };
            let head = commands.spawn((at, Visibility::Inherited, ChildOf(root))).id();
            let mut beams = Vec::new();
            match item.key {
                "spot" => {
                    let material = materials.add(glowing(Vec3::ZERO));
                    let ring = |k: usize, y: f32, r: f32| { let a = k as f32 / 32.0 * TAU; Vec3::new(a.cos() * r, y, a.sin() * r) };
                    let mut all = Vec::new();
                    for (y0, r0, k0, y1, r1, k1) in [(0.08, 0.095, 0.30, 1.2, 0.36, 0.10), (1.2, 0.36, 0.10, 5.5, 1.5, 0.0)] {
                        all.extend((0..32).map(|k| ([ring(k, y0, r0), ring(k + 1, y0, r0), ring(k + 1, y1, r1), ring(k, y1, r1)], [k0, k0, k1, k1])));
                    }
                    // The lens.
                    all.extend((0..32).map(|k| ([Vec3::Y * 0.085, ring(k, 0.085, 0.095), ring(k + 1, 0.085, 0.095), Vec3::Y * 0.085], [6.0, 2.0, 2.0, 6.0])));
                    let e = commands.spawn((Mesh3d(meshes.add(flat(&all))), MeshMaterial3d(material.clone()), quiet(), ChildOf(head))).id();
                    beams.push((e, material));
                }
                "laser" => {
                    for _ in 0..9 {
                        let material = materials.add(glowing(Vec3::ZERO));
                        let line = |side: Vec3, k: f32| [([-side, Vec3::ZERO, Vec3::Z * 9.0, Vec3::Z * 9.0 - side], [0.0, k, k * 0.5, 0.0]), ([side, Vec3::ZERO, Vec3::Z * 9.0, Vec3::Z * 9.0 + side], [0.0, k, k * 0.5, 0.0])];
                        let all: Vec<_> = [line(Vec3::X * 0.012, 0.9), line(Vec3::Y * 0.012, 0.9)].into_iter().flatten().collect();
                        let e = commands.spawn((Mesh3d(meshes.add(flat(&all))), MeshMaterial3d(material.clone()), quiet(), ChildOf(head))).id();
                        beams.push((e, material));
                    }
                }
                _ => {
                    for k in 0..5 {
                        let material = materials.add(StandardMaterial { base_color: Color::BLACK, unlit: true, ..default() });
                        let e = commands.spawn((Mesh3d(meshes.add(Capsule3d::new(0.026, 1.3).mesh().longitudes(16).latitudes(6))), MeshMaterial3d(material.clone()), Transform::from_xyz((k as f32 - 2.0) * item.size[0] * 0.21, 0.67, 0.0), quiet(), ChildOf(head))).id();
                        beams.push((e, material));
                    }
                }
            }
            let light = if item.key == "spot" {
                commands.spawn((crate::light::Live, Visibility::Hidden, SpotLight { intensity: 0.0, range: 12.0, inner_angle: 0.12, outer_angle: 0.34, radius: 0.0, shadow_maps_enabled: false, ..default() }, Transform::from_xyz(0.0, 0.12, 0.0).looking_to(Vec3::Y, Vec3::Z), ChildOf(head))).id()
            } else {
                commands.spawn((crate::light::Live, Visibility::Hidden, PointLight { intensity: 0.0, range: 6.0, radius: 0.0, shadow_maps_enabled: false, ..default() }, Transform::from_xyz(0.0, 0.5, 0.45), ChildOf(head))).id()
            };
            commands.entity(root).insert(Rig { id, key: item.key, head, beams, light });
        }
        "disco" | "lamp_star" if id != u32::MAX => {
            let mesh = meshes.add(flat(&vec![([Vec3::ZERO; 4], [1.0; 4]); room::sparkles().len() * if item.key == "disco" { 1 } else { 2 }]));
            // Every point is round and soft.
            if let Some(mut m) = meshes.get_mut(&mesh) {
                let points = m.count_vertices() / 4;
                m.insert_attribute(Mesh::ATTRIBUTE_UV_0, [[0.0f32, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]].repeat(points));
            }
            let mut dot = Canvas::new(32, 32, Vec3::ZERO);
            for y in 0..32 { for x in 0..32 { let r = Vec2::new(x as f32 - 15.5, y as f32 - 15.5).length() / 15.5; dot.px[y * 32 + x] = Vec3::splat((1.0 - r * r).max(0.0).powi(2)); } }
            let dot = images.add(dot.image(false));
            let from = if item.key == "disco" { Vec3::new(0.0, -0.55, 0.0) } else { Vec3::new(0.0, 0.14, 0.0) };
            let material = materials.add(StandardMaterial { base_color_texture: Some(dot), ..glowing(Vec3::splat(1.6)) });
            // (In the room's own measure, not the ball's: it is moved by hand.)
            commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material), NotShadowCaster, NotShadowReceiver, NoFrustumCulling, Sparks { root, id, from, mesh, stars: item.key == "lamp_star" }));
        }
        _ => {}
    }
}

/// Moves the beams and paints the points on the walls.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn dance(
    mut commands: Commands, time: Res<Time>, session: Res<Session>, sound: Res<Sound>, rigs: Query<&Rig>, sparks: Query<(Entity, &Sparks)>, mut places: Query<&mut Transform>, mut materials: ResMut<Assets<StandardMaterial>>, mut meshes: ResMut<Assets<Mesh>>,
    mut spots: Query<&mut SpotLight>, mut points: Query<&mut PointLight, Without<SpotLight>>,
) {
    let t = time.elapsed_secs();
    let Ok(view) = sound.view.lock() else { return };
    for rig in &rigs {
        let look = sound.patch.slot(rig.id).and_then(|s| view.looks.get(s));
        let (level, hue) = look.map_or((0.8, 0.8), |l| (l.leds[0], l.leds[1]));
        let c = wheel(hue).max(Vec3::splat(0.02));
        let own = rig.id as f32 * 1.7;
        for (k, (e, m)) in rig.beams.iter().enumerate() {
            let k = k as f32;
            let v = match rig.key {
                "spot" => c * level * 0.55,
                "laser" => wheel(hue + k * 0.012).max(Vec3::splat(0.02)) * level * 2.2,
                // As many tubes as it is loud, each a little further round the wheel.
                _ => { let full = (level * 5.4 - (k - 2.0).abs() * 1.5).clamp(0.06, 1.0); wheel(hue + (k - 2.0) * 0.05).max(Vec3::splat(0.03)) * full * 3.0 }
            };
            // (A touched material goes to the graphics card anew: only for a change that can be seen.)
            let was = materials.get(m).map_or(Vec3::splat(-1.0), |m| { let c = m.base_color.to_linear(); Vec3::new(c.red, c.green, c.blue) });
            if (was - v).abs().max_element() > 0.004 + 0.03 * v.max_element() && let Some(mut m) = materials.get_mut(m) {
                m.base_color = LinearRgba::rgb(v.x, v.y, v.z).into();
            }
            if rig.key == "laser" && let Ok(mut at) = places.get_mut(*e) {
                let wide = (0.05 + 0.16 * level) * (t * 0.7 + own).cos();
                at.rotation = Quat::from_rotation_y((k - 4.0) * wide) * Quat::from_rotation_x(-0.30 - 0.16 * (t * 0.43 + own).sin());
            }
        }
        if rig.key == "spot" && let Ok(mut at) = places.get_mut(rig.head) {
            at.rotation = Quat::from_rotation_y(0.35 * (t * 0.31 + own).sin()) * Quat::from_rotation_x(more::spot_tilt() + 0.12 * (t * 0.23 + own).cos());
        }
        let (color, power) = (LinearRgba::rgb(c.x, c.y, c.z).into(), level / c.element_sum().max(0.3));
        if let Ok(mut l) = spots.get_mut(rig.light) {
            (l.color, l.intensity) = (color, power * 420_000.0);
        } else if let Ok(mut l) = points.get_mut(rig.light) {
            (l.color, l.intensity) = (color, power * if rig.key == "tubes" { 32_000.0 } else { 9000.0 });
        }
    }
    let size = session.studio.room.size;
    for (e, s) in &sparks {
        let Some(thing) = session.studio.things.get(&s.id).filter(|_| places.contains(s.root)) else {
            commands.entity(e).despawn();
            continue;
        };
        let Some(place) = crate::reach::place(&session.studio, s.id) else { continue };
        let Some(mut mesh) = meshes.get_mut(&s.mesh) else { continue };
        let from = place.transform_point(s.from);
        let turn = Quat::from_rotation_y(t * if s.stars { 0.02 } else { 0.22 });
        let tint = hex(crate::things::GLOWS[thing.color as usize % crate::things::GLOWS.len()].1);
        let all = room::sparkles();
        let (mut at, mut color) = (Vec::new(), Vec::new());
        for n in 0..all.len() * if s.stars { 2 } else { 1 } {
            let mut dir = all[n % all.len()];
            if s.stars {
                dir = (dir * Vec3::new(1.0, 1.0, 1.0) + Vec3::new(hash(n as i32, 1) - 0.5, 0.45, hash(n as i32, 2) - 0.5)).normalize();
            }
            let dir = turn * dir;
            let hit = room::meet(size, from, dir).filter(|_| thing.on && !(s.stars && dir.y < 0.05));
            let Some((far, normal)) = hit else {
                at.extend([[0.0; 3]; 4]);
                color.extend([[0.0, 0.0, 0.0, 1.0]; 4]);
                continue;
            };
            let p = from + dir * far + normal * 0.012;
            let (x, y) = normal.any_orthonormal_pair();
            let r = if s.stars { 0.008 + 0.012 * hash(n as i32, 3) } else { 0.022 + 0.010 * far };
            at.extend([x + y, y - x, -x - y, x - y].map(|o| (p + o * r).to_array()));
            let c = (if s.stars { tint.lerp(Vec3::ONE, hash(n as i32, 4)) * (0.6 + 0.5 * (t * 2.0 + n as f32).sin()) } else { tint.lerp(wheel(n as f32 * 0.13), 0.35) * 0.9 }) * if s.stars { 1.3 } else { 1.0 };
            color.extend([[c.x, c.y, c.z, 1.0]; 4]);
        }
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, VertexAttributeValues::Float32x3(at));
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, VertexAttributeValues::Float32x4(color));
    }
}

/// Every screen in the room, each as often as it needs, and only what is near.
#[allow(clippy::too_many_arguments)]
pub fn draw(time: Res<Time>, session: Res<Session>, sound: Res<Sound>, game: Res<Arcade>, (me, desk, tables, pad): (Res<Me>, Res<Desk>, Res<Tables>, Res<Pad>), eyes: Query<&GlobalTransform, With<Eye>>, mut pictures: Query<(&mut Picture, &GlobalTransform)>, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<StandardMaterial>>, mut lights: Query<&mut PointLight>) {
    let now = time.elapsed_secs();
    let eye = eyes.iter().next().map_or(Vec3::ZERO, |e| e.translation());
    // What a television on channel 9 shows: the nearest computer.
    let computer = pictures.iter().filter(|p| p.0.key == "computer").min_by(|a, b| a.1.translation().distance(eye).total_cmp(&b.1.translation().distance(eye))).map(|p| p.0.image.clone());
    for (mut p, at) in &mut pictures {
        let far = at.translation().distance(eye);
        // (Behind one's back it only has to be right by the time one turns round. A computer may be
        // on the television too, and is always drawn.)
        let behind = far > 2.0 && p.key != "computer" && eyes.iter().next().is_some_and(|e| e.forward().dot(at.translation() - eye) < -0.5);
        if p.next > now || ((far > 16.0 || behind) && p.next > 0.0) {
            continue;
        }
        let p = &mut *p;
        // (Not all in the same frame.)
        p.next = now + if me.desk == Some(p.id) || me.arcade == Some(p.id) { 0.015 } else if far < 5.0 { 0.045 } else { 0.1 } + 0.004 * (p.id % 5) as f32;
        let thing = session.studio.things.get(&p.id);
        let paper = matches!(p.key, "whiteboard" | "stand_music" | "tape");
        if matches!(p.key, "tv" | "oldtv" | "wallscreen" | "projector") {
            let set = |n: usize| thing.and_then(|t| t.params.get(n)).copied().unwrap_or(0.0);
            let mirror = computer.clone().filter(|_| set(0) as usize == 8 && set(3) > 0.5);
            // (Its very picture, not a copy: every letter is as sharp as over there.)
            if let Some(mut m) = materials.get_mut(&p.material).filter(|_| p.mirror || mirror.is_some()) {
                m.base_color_texture = Some(mirror.clone().unwrap_or(p.image.clone()));
            }
            p.mirror = mirror.is_some();
            if p.mirror {
                if let Some(Ok(mut l)) = p.glimmer.map(|e| lights.get_mut(e)) {
                    (l.color, l.intensity) = (Color::linear_rgb(0.25, 0.32, 0.5), if matches!(p.key, "wallscreen" | "projector") { 9000.0 } else { 4000.0 });
                }
                continue;
            }
        }
        let shared = thing.and_then(|t| t.shared.as_ref());
        if let Some((s, song, view)) = shared.and_then(|s| s.song().map(|(song, v)| (s, song, v))) {
            let info = Info::of(&session, p.id, (me.desk == Some(p.id)).then_some(&*desk));
            if p.base.w != p.canvas.w {
                p.base = Canvas::new(p.canvas.w, p.canvas.h, Vec3::ZERO);
            }
            let _ = s;
            let beat = session.time(p.id).beat;
            let dirty = p.screen.paint(&mut p.base, &mut p.canvas, song, &view, &info, &computer::live(&session, &sound, p.id, beat, now));
            if dirty.is_empty() {
                continue;
            }
            // (Only what has changed: it is a big picture.)
            if let Some(mut image) = images.get_mut(&p.image) && let Some(data) = image.data.as_mut() {
                for d in dirty {
                    for y in d[1]..d[3] {
                        for x in d[0]..d[2] {
                            let (c, at) = (p.canvas.px[y * p.canvas.w + x], (y * p.canvas.w + x) * 4);
                            for k in 0..3 { data[at + k] = (c[k].clamp(0.0, 1.0).sqrt() * 255.0) as u8 }
                        }
                    }
                }
            }
            materials.get_mut(&p.material).map(|m| m.into_inner());
            if let Some(Ok(mut l)) = p.glimmer.map(|e| lights.get_mut(e)) {
                (l.color, l.intensity) = (Color::linear_rgb(0.3, 0.42, 0.62), 1500.0);
            }
            continue;
        } else if let Some((s, g)) = shared.and_then(|s| Some((s, s.game()?))) {
            let Some(eyes) = tables.eyes(&session, p.id, &me, &desk) else { continue };
            let like = Like::Game(s.rev, Box::new(eyes));
            if p.like == like {
                continue;
            }
            if let Like::Game(_, eyes) = &like {
                together::paint(&mut p.canvas, g, eyes);
            }
            p.like = like;
        }
        let words = thing.map_or(String::new(), |t| t.words.clone());
        if shared.is_some_and(|s| s.arcade().is_none()) {
        } else if paper {
            if p.said.as_ref() == Some(&words) {
                continue;
            }
            if p.key == "tape" { label(&mut p.canvas, &words) } else { board(&mut p.canvas, &words, p.key == "stand_music") }
        } else {
            let look = sound.view.lock().ok().and_then(|v| sound.patch.slot(p.id).and_then(|s| v.looks.get(s)).map(|l| (l.leds[0], l.leds[1], l.leds[2], l.screen)));
            let (beat, per) = (sound.now.beat, sound.now.playing);
            let beat = if per { beat as f32 } else { now * 1.6 };
            match p.key {
                k if crate::arcade::is_arcade(k) => game.draw(&mut p.canvas, p.id, &session, &me, pad.device.is_pad(), now),
                "dancefloor" => tiles(&mut p.canvas, beat, thing.is_none_or(|t| t.on), thing.map_or(11, |t| t.color)),
                "clock_beat" => counter(&mut p.canvas, beat, if per { sound.now.bpm } else { session.studio.bpm }, per),
                "laptop" => roll(&mut p.canvas, beat),
                _ => {
                    let set = |n: usize, or: f32| thing.and_then(|t| t.params.get(n)).copied().unwrap_or(or);
                    let (loud, bass, high, points) = look.unwrap_or((0.0, 0.0, 0.0, [0.0; 128]));
                    if set(0, 3.0) as usize == 8 {
                        // There is no computer to show.
                        p.canvas.px.fill(hex(0x0b1a4a));
                        let (w, h) = (p.canvas.w as f32, p.canvas.h as f32);
                        p.canvas.text(Vec2::new(w, h) * 0.5, "NO COMPUTER IN THIS ROOM", h * 0.07, w * 0.9, Side::Middle, Vec3::ONE);
                    } else { channel(&mut p.canvas, &Now { ch: set(0, 3.0) as u8, hue: set(1, 0.5), t: now * (0.25 + set(2, 0.5) * 1.5), beat, loud, bass, high, points: &points, on: set(3, 1.0) > 0.5 }) }
                }
            }
        }
        p.said = Some(words);
        let Some(mut image) = images.get_mut(&p.image) else { continue };
        let Some(data) = image.data.as_mut() else { continue };
        let mut sum = Vec3::ZERO;
        for (c, out) in p.canvas.px.iter().zip(data.chunks_mut(4)) {
            sum += *c;
            for k in 0..3 {
                out[k] = (c[k].clamp(0.0, 1.0).sqrt() * 255.0) as u8;
            }
        }
        // (The material has to notice that its picture is another one now.)
        materials.get_mut(&p.material).map(|m| m.into_inner());
        if let Some(Ok(mut l)) = p.glimmer.map(|e| lights.get_mut(e)) {
            let c = sum / p.canvas.px.len() as f32;
            l.color = LinearRgba::rgb(c.x + 0.001, c.y + 0.001, c.z + 0.001).into();
            l.intensity = 34_000.0 * match p.key { "wallscreen" | "projector" => 3.2, "tv" => 1.6, "arcade" | "pinball" => 0.5, "arcade_duo" => 0.9, "arcade_table" => 0.4, "computer" => 0.35, "dancefloor" => 1.4, _ => 0.6 };
        }
    }
}

struct Now<'a> {
    ch: u8,
    hue: f32,
    t: f32,
    beat: f32,
    loud: f32,
    bass: f32,
    high: f32,
    points: &'a [f32],
    on: bool,
}

fn fade(c: &mut Canvas, k: f32) {
    c.px.iter_mut().for_each(|p| *p *= k);
}

fn each(c: &mut Canvas, f: impl Fn(f32, f32) -> Vec3) {
    let (w, h) = (c.w, c.h);
    let aspect = w as f32 / h as f32;
    for y in 0..h {
        for x in 0..w {
            c.px[y * w + x] = f(((x as f32 + 0.5) / w as f32 * 2.0 - 1.0) * aspect, 1.0 - (y as f32 + 0.5) / h as f32 * 2.0);
        }
    }
}

/// What is on.
fn channel(c: &mut Canvas, n: &Now) {
    let (w, h) = (c.w as f32, c.h as f32);
    let v = Vec2::new;
    if !n.on {
        c.px.fill(Vec3::splat(0.003));
        return;
    }
    let own = wheel(n.hue).max(Vec3::splat(0.05));
    let quiet = n.loud < 0.02;
    let pulse = (1.0 - n.beat.fract()).powi(3);
    let wave = |k: usize, side: usize| if quiet { let x = k as f32 / 64.0; (x * 9.0 + n.t * 2.0 + side as f32 * 1.6).sin() * 0.35 * (x * PI).sin() + (x * 23.0 - n.t * 3.0).sin() * 0.08 } else { n.points[k.min(63) + side * 64] * 1.6 };
    match n.ch {
        0 => {
            fade(c, 0.62);
            for side in 0..2 {
                let tint = if side == 0 { own } else { wheel(n.hue + 0.16) };
                let line: Vec<Vec2> = (0..64).map(|k| v(k as f32 / 63.0 * w, h * (0.38 + 0.24 * side as f32) - wave(k, side) * h * 0.42)).collect();
                c.path(&line, 7.0, tint * 0.35, 0.35);
                c.path(&line, 2.2, tint * 0.8 + 0.2, 1.0);
            }
        }
        1 => {
            fade(c, 0.86);
            let turn = Vec2::from_angle(n.t * 0.35);
            let line: Vec<Vec2> = (0..64).map(|k| { let k = if quiet { k as f32 / 63.0 } else { -1.0 };  if k >= 0.0 { v((k * TAU * 3.0 + n.t).sin(), (k * TAU * 2.0).cos()) * 0.75 } else { v(0.0, 0.0) } }).collect();
            let line: Vec<Vec2> = line.into_iter().enumerate().map(|(k, p)| { let p = if quiet { p } else { v(wave(k, 0) + wave(k, 1), wave(k, 0) - wave((k + 11).min(63), 1)) * 0.75 }; v(w * 0.5, h * 0.5) + turn.rotate(p) * h * 0.46 }).collect();
            c.path(&line, 2.0, wheel(n.hue + n.t * 0.03) * 0.9 + 0.1, 0.95);
        }
        2 => {
            let (t, hue, bass) = (n.t * 0.7, n.hue, n.bass);
            each(c, |x, y| {
                let (x, y) = (x + (t * 0.5).sin() * 0.3, y + (t * 0.4).cos() * 0.2);
                let r = (x * x + y * y).sqrt().max(0.02);
                let a = y.atan2(x) / TAU;
                let z = 0.35 / r + t;
                let on = ((a * 12.0 + (z * 0.6).sin()).rem_euclid(1.0) - 0.5).abs() < 0.32 && (z * 3.0).rem_euclid(1.0) < 0.72;
                wheel(hue + z * 0.05 + a * 0.2) * if on { 0.9 } else { 0.06 } * (r * 1.1).min(1.0) * (0.55 + bass + 0.4 * pulse)
            });
        }
        3 => {
            let (t, hue, loud) = (n.t * 0.6, n.hue, n.loud);
            each(c, |x, y| {
                let a = (x * 2.1 + t).sin() + (y * 2.7 - t * 1.3).sin() + ((x + y) * 1.7 + t * 0.7).sin() + ((x * x + y * y).sqrt() * 4.0 - t * 2.0).sin() * (0.7 + loud);
                let k = (a * 1.1).sin() * 0.5 + 0.5;
                wheel(hue + a * 0.07 + t * 0.02) * (0.08 + 0.75 * k * k) + Vec3::splat(k.powi(9) * 0.35)
            });
        }
        4 => {
            // A road at night, for ever.
            let hue = n.hue;
            let sky = |y: f32| wheel(hue + 0.12).lerp(hex(0x0a0618), (y * 1.4).clamp(0.0, 1.0).sqrt()) * 0.55;
            let t = n.t * 3.0;
            each(c, |x, y| {
                let y0 = y - 0.05;
                if y0 > 0.0 {
                    let d = (x * x + (y0 - 0.28) * (y0 - 0.28)).sqrt();
                    let sun = d < 0.36 && (y0 > 0.3 || (y0 * 22.0).rem_euclid(1.0) > 0.36);
                    let hill = 0.10 + 0.16 * cloud(Vec2::new(x * 2.3 + 20.0, 3.0), 4096, 3) * x.abs().min(1.2);
                    if y0 < hill { return hex(0x07050f) + own * 0.25 * (1.0 - ((hill - y0) * 60.0).min(1.0)) }
                    return if sun { hex(0xffc04a).lerp(hex(0xff3a7a), 1.0 - ((y0 + 0.05) / 0.62)) } else { sky(y0) };
                }
                let z = 0.16 / -y0;
                let gx = x * z * 3.2;
                let soft = (z * 0.09).min(0.45);
                let line = |q: f32| 1.0 - (((q.rem_euclid(1.0) - 0.5).abs() - 0.5).abs() / (0.04 + soft)).min(1.0);
                let k = line(gx).max(line(z * 3.0 + t)) * (1.0 - (z * 0.16).min(1.0));
                let road = if gx.abs() < 0.9 { 0.0 } else { k };
                let dash = if gx.abs() < 0.05 + soft * 0.1 && (z * 1.5 + t * 0.5).rem_euclid(1.0) < 0.5 { 0.9 } else { 0.0 };
                own * road * 0.9 + Vec3::splat(dash * 0.7) + sky(0.0) * 0.12
            });
            let bob = (n.t * 9.0).sin() * 0.6;
            let m = v(w * 0.5 + (n.t * 0.6).sin() * w * 0.05, h * 0.84 + bob);
            c.slab(m, v(w * 0.17, h * 0.10), 3.0, hex(0x15131f), 1.0);
            c.slab(m - v(0.0, h * 0.065), v(w * 0.11, h * 0.07), 3.0, hex(0x0a0910), 1.0);
            for x in [-1.0, 1.0] { c.slab(m + v(x * w * 0.063, -h * 0.005), v(w * 0.034, h * 0.022), 1.0, hex(0xff2a3a) * (1.0 + pulse), 1.0); }
        }
        5 => {
            let t = n.t;
            each(c, |x, y| {
                let ray = (((x + y * 0.4) * 5.0 + t * 0.6).sin() * ((x + y * 0.4) * 11.0 - t * 0.4).sin()).max(0.0) * (y * 0.5 + 0.5);
                let sand = y < -0.78 + 0.05 * (x * 5.0).sin();
                if sand { hex(0xb99a62) * (0.5 + 0.3 * ray) } else { hex(0x0a4a7a).lerp(hex(0x2fb8e0), y * 0.5 + 0.5) * 0.6 + Vec3::splat(ray * 0.10) }
            });
            for k in 0..9 {
                let x = w * (0.06 + 0.11 * k as f32);
                let line: Vec<Vec2> = (0..=9).map(|q| v(x + (t * 0.8 + q as f32 * 0.6 + k as f32).sin() * q as f32 * 0.9, h * 0.93 - q as f32 * h * (0.02 + 0.045 * hash(k, 3)))).collect();
                c.path(&line, 3.0, hex([0x2f8a5a, 0x6a9a3a, 0x8a3a6a][k as usize % 3]) * 0.7, 1.0);
            }
            for k in 0..8 {
                let s = if k % 2 == 0 { 1.0 } else { -1.0 };
                let size = h * (0.035 + 0.05 * hash(k, 1));
                let x = ((t * (0.05 + 0.06 * hash(k, 2)) * s + hash(k, 4)).rem_euclid(1.2) - 0.1) * w;
                let y = h * (0.15 + 0.62 * hash(k, 5)) + (t * 1.3 + k as f32).sin() * 3.0;
                let tone = hex([0xff8a3a, 0xffe04a, 0xff5fc0, 0x9df7e4, 0xffffff][k as usize % 5]) * 0.9;
                c.paint(v(x - size * 2.0, y - size * 1.5), v(x + size * 2.0, y + size * 1.5), tone, |p| { let q = (p - v(x, y)) / size * v(s, 1.0); let body = 1.0 - (q.x * q.x / 1.9 + q.y * q.y / 0.45); let tail = q.x < -0.9 && q.x > -1.9 && q.y.abs() < (-q.x - 0.8) * 0.75; if tail { 0.85 } else { (body * size * 0.6).clamp(0.0, 1.0) } });
                c.disc(v(x + size * 0.75 * s, y - size * 0.12), size * 0.13, Vec3::splat(0.01), 1.0);
            }
            for k in 0..14 { let y = 1.0 - (t * 0.12 * (0.6 + hash(k, 8)) + hash(k, 7)).rem_euclid(1.0); c.ring(v(w * hash(k, 6) + (t * 2.0 + k as f32).sin() * 2.0, y * h), 1.2 + 2.0 * hash(k, 9), 0.8, Vec3::splat(0.75), 0.7); }
        }
        6 => {
            c.px.fill(hex(0x05050a));
            let tri = |a: f32| 1.0 - ((a.rem_euclid(2.0)) - 1.0).abs();
            let t = n.t * 0.35;
            let (bw, bh) = (w * 0.34, h * 0.17);
            let m = v(bw * 0.5 + (w - bw) * tri(t * 0.83), bh * 0.5 + (h - bh) * tri(t * 1.27));
            let tint = wheel(((t * 0.83).floor() + (t * 1.27).floor()) * 0.17 + n.hue);
            c.slab(m, v(bw, bh), 6.0, tint * (0.5 + 0.5 * pulse + 0.3 * n.high), 1.0);
            c.text(m, "NIGHTPATCH", bh * 0.5, bw * 0.86, Side::Middle, hex(0x05050a));
        }
        _ => {
            fade(c, 0.90);
            for k in 0..5 {
                let life = n.t * 0.45 + k as f32 * 0.37;
                let (i, a) = (life.floor() as i32 * 5 + k, life.fract());
                let from = v(w * (0.15 + 0.7 * hash(i, 1)), h * (0.18 + 0.32 * hash(i, 2)));
                if a < 0.3 {
                    c.disc(v(from.x, h + (from.y - h) * (a / 0.3).sqrt()), 1.4, hex(0xffe0a0), 1.0);
                    continue;
                }
                let b = (a - 0.3) / 0.7;
                let tint = wheel(n.hue + hash(i, 3) * 0.6);
                for q in 0..44 {
                    let dir = Vec2::from_angle(q as f32 * 2.399_963) * ((q as f32 + 0.5) / 44.0).sqrt();
                    let p = from + dir * h * 0.42 * (1.0 - (-b * 3.2).exp()) + v(0.0, b * b * h * 0.16);
                    c.disc(p, 1.2, (tint + 0.12) * (1.0 - b), 1.0);
                }
            }
        }
    }
}

/// Words people wrote, as big as fits.
/// What is written on a cassette.
fn label(c: &mut Canvas, words: &str) {
    let (w, h) = (c.w as f32, c.h as f32);
    c.px.fill(hex(0xf4eedd));
    c.line(Vec2::new(4.0, h - 5.0), Vec2::new(w - 4.0, h - 5.0), 1.5, hex(0x5a86c0), 0.8);
    let words = words.lines().next().unwrap_or("").trim();
    c.text(Vec2::new(w * 0.5, h * 0.45), if words.is_empty() { "A" } else { words }, h * 0.55, w - 14.0, Side::Middle, if words.is_empty() { Vec3::splat(0.5) } else { hex(0x1c2440) });
}

fn board(c: &mut Canvas, words: &str, music: bool) {
    let (w, h) = (c.w as f32, c.h as f32);
    let v = Vec2::new;
    c.px.fill(if music { hex(0xf1e8d2) } else { hex(0xf2f4f5) });
    let ink = [hex(0x1c2440), hex(0xb0202c), hex(0x1f5fb0)];
    if words.trim().is_empty() {
        c.text(v(w * 0.5, h * 0.5), "E: WRITE SOMETHING", h * 0.075, w * 0.8, Side::Middle, Vec3::splat(0.55));
        return;
    }
    // As many letters to a line as makes the most of the board.
    let wrap = |most: usize| -> Vec<(String, usize)> {
        let mut out = Vec::new();
        for (n, line) in words.split('\n').enumerate() {
            let mut now = String::new();
            for word in line.split(' ') {
                if !now.is_empty() && now.len() + 1 + word.len() > most {
                    out.push((std::mem::take(&mut now), n));
                }
                if !now.is_empty() { now.push(' ') }
                now.push_str(word);
            }
            out.push((now, n));
        }
        out
    };
    let mut most_worth = 0.0;
    let mut best = (10.0, Vec::new());
    for most in [8, 12, 16, 22, 28, 36, 46, 60] {
        let lines = wrap(most);
        let long = lines.iter().map(|l| crate::ink::text_width(&l.0)).fold(1.0f32, f32::max);
        let size = ((h - 24.0) / lines.len() as f32 / 1.45).min((w - 32.0) / long).min(h * 0.2);
        // (Fewer lines read better than slightly bigger letters.)
        let worth = size * (1.0 - 0.05 * lines.len() as f32).max(0.2);
        if worth > most_worth { (most_worth, best) = (worth, (size, lines)) }
    }
    let (size, lines) = best;
    for (k, (line, n)) in lines.iter().enumerate() {
        c.text(v(16.0, 14.0 + size * (0.7 + 1.45 * k as f32)), line, size, w - 28.0, Side::Left, ink[if line.starts_with('*') { 1 } else if line.starts_with('-') { 2 } else { let _ = n; 0 }]);
    }
}

fn tiles(c: &mut Canvas, beat: f32, on: bool, color: u8) {
    let n = 8i32;
    let step = beat.floor() as i32;
    let kick = (1.0 - beat.fract()).powi(2);
    let base = color as f32 / 14.0;
    let (w, h) = (c.w as f32, c.h as f32);
    c.px.fill(Vec3::splat(0.004));
    for x in 0..n {
        for y in 0..n {
            let (dx, dy) = (x as f32 - 3.5, y as f32 - 3.5);
            let k = match step.div_euclid(8).rem_euclid(5) {
                0 => if (x + y + step) % 2 == 0 { 1.0 } else { 0.08 },
                1 => { let r = dx.abs().max(dy.abs()); if (r as i32 + step).rem_euclid(4) == 0 { 1.0 } else { 0.1 } }
                2 => hash(x + step * 8, y) .powi(2),
                3 => if (x + step).rem_euclid(4) == 0 || (y - step).rem_euclid(4) == 0 { 1.0 } else { 0.06 },
                _ => ((dx * dx + dy * dy).sqrt() - beat * 3.0).sin().max(0.05),
            };
            let tint = wheel(base + hash(x * 3 + step.div_euclid(4), y) * 0.22 + step as f32 * 0.03);
            c.slab(Vec2::new((x as f32 + 0.5) * w / 8.0, (y as f32 + 0.5) * h / 8.0), Vec2::new(w / 8.0 - 1.2, h / 8.0 - 1.2), 1.0, tint * if on { k * (0.35 + 0.65 * kick) } else { 0.01 }, 1.0);
        }
    }
}

fn counter(c: &mut Canvas, beat: f32, bpm: f32, playing: bool) {
    let (w, h) = (c.w as f32, c.h as f32);
    c.px.fill(Vec3::splat(0.004));
    let (bar, at) = if playing { (beat as u32 / 4 + 1, beat as u32 % 4) } else { (0, 9) };
    let red = hex(0xff3a2a);
    let words = if playing { format!("{bar}.{}", at + 1) } else { "- . -".into() };
    c.text(Vec2::new(w * 0.36, h * 0.42), &words, h * 0.6, w * 0.6, Side::Middle, red);
    c.text(Vec2::new(w * 0.84, h * 0.34), &format!("{bpm:.0}"), h * 0.34, w * 0.26, Side::Middle, hex(0xffa21f));
    c.text(Vec2::new(w * 0.84, h * 0.62), "BPM", h * 0.14, w * 0.2, Side::Middle, hex(0xffa21f) * 0.5);
    for k in 0..4 {
        c.slab(Vec2::new(w * (0.12 + 0.16 * k as f32), h * 0.88), Vec2::new(w * 0.13, h * 0.07), 1.0, if k == at { hex(0x3dff5a) } else { hex(0x3dff5a) * 0.08 }, 1.0);
    }
}

/// Somebody's half-finished song.
fn roll(c: &mut Canvas, beat: f32) {
    let (w, h) = (c.w as f32, c.h as f32);
    c.px.fill(hex(0x15171f));
    for k in 0..16 { c.line(Vec2::new(k as f32 / 16.0 * w, h * 0.1), Vec2::new(k as f32 / 16.0 * w, h), 0.8, hex(if k % 4 == 0 { 0x3a3f50 } else { 0x242834 }), 1.0); }
    c.slab(Vec2::new(w * 0.5, h * 0.04), Vec2::new(w, h * 0.09), 0.0, hex(0x2a2e3a), 1.0);
    for k in 0..30 {
        let (x, y) = (hash(k, 1), (hash(k, 2) * 11.0).floor());
        let x = (x * 16.0).floor() / 16.0;
        c.slab(Vec2::new((x + 0.03) * w, h * (0.18 + y * 0.072)), Vec2::new(w * 0.055, h * 0.05), 1.5, hex([0x2fe6ff, 0xff8a3a, 0xff4dc4][k as usize % 3]) * 0.8, 1.0);
    }
    let x = (beat / 16.0).fract() * w;
    c.line(Vec2::new(x, h * 0.09), Vec2::new(x, h), 1.4, Vec3::ONE, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_channel_shows_something() {
        for ch in 0..8 {
            for loud in [0.0, 0.7] {
                let points: Vec<f32> = (0..128).map(|k| (k as f32 * 0.4).sin() * loud).collect();
                let mut c = Canvas::new(96, 54, Vec3::ZERO);
                for t in 0..12 {
                    channel(&mut c, &Now { ch, hue: 0.3, t: 5.0 + t as f32 * 0.1, beat: t as f32 * 0.2, loud, bass: loud, high: loud, points: &points, on: true });
                }
                let sum: Vec3 = c.px.iter().copied().sum();
                assert!(sum.is_finite() && sum.element_sum() > 20.0, "channel {ch}: {sum}");
            }
        }
    }

    #[test]
    fn a_board_takes_any_words() {
        let mut c = Canvas::new(200, 120, Vec3::ZERO);
        for words in ["", "A", "*VERSE\nAM F C G\n- SLOWLY", &"LONG ".repeat(80), &"X".repeat(400), "\n\n\n"] {
            board(&mut c, words, false);
        }
    }

    /// It lands on the wall it looks at, inside it, and grows with the distance.
    #[test]
    fn a_projector_reaches_the_wall() {
        let room = [12.0, 3.4, 9.0];
        let mut last = 0.0;
        for (z, turn) in [(-3.5, 0.0), (0.0, 0.0), (3.0, 0.0), (0.0, 1.7), (0.0, 3.0), (0.0, -1.2)] {
            let root = Transform::from_xyz(0.5, 0.75, z).with_rotation(Quat::from_rotation_y(turn));
            let p = root * thrown(root, room);
            let gap = (p.translation.x.abs() - 6.0).abs().min((p.translation.z.abs() - 4.5).abs());
            assert!((gap - 0.03).abs() < 1e-3, "{p:?}");
            assert!(p.translation.y + p.scale.y * 0.45 < 3.4 && p.translation.y - p.scale.y * 0.45 > 0.5);
            assert!((p.rotation * Vec3::Z).dot(root.translation - p.translation) > 0.0);
            if turn == 0.0 { assert!(p.scale.y > last); last = p.scale.y }
        }
    }
}
