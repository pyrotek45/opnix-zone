//! The room itself: walls with windows in them, floor, ceiling, and the light it is lived in.

use crate::{
    ink::{Canvas, cloud, hash, hex},
    outside,
    shape::*,
    studio::Room,
    things::{COLORS, GLOWS},
};
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageSampler, ImageSamplerDescriptor},
    light::CascadeShadowConfigBuilder,
    pbr::{DistanceFog, FogFalloff},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension},
};
use std::f32::consts::{FRAC_PI_2, PI};

/// Everything that is taken down when the room changes.
#[derive(Component)]
pub struct Shell;

/// What the eyes of this player should see of the air and the light around.
#[derive(Resource, Default, Clone)]
pub struct Air {
    pub fog: Option<DistanceFog>,
    pub map: Option<EnvironmentMapLight>,
    pub fresh: bool,
}

/// The thickness of walls.
const THICK: f32 = 0.22;

/// A hole for a window in a wall `long` and `high`: left, right, bottom, top, from the middle
/// of the wall's foot.
pub fn hole(kind: u8, long: f32, high: f32) -> Option<[f32; 4]> {
    let (w, lo, hi) = match kind {
        1 => (1.8f32.min(long * 0.5), 0.92, (high - 0.55).min(2.35)),
        2 => (long * 0.68, 0.78, high - 0.42),
        3 => (long - 0.5, 0.06, high - 0.22),
        _ => return None,
    };
    Some([-w * 0.5, w * 0.5, lo, hi])
}

/// North, east, south, west: how the wall stands, how long it is.
pub fn wall(n: usize, size: [f32; 3]) -> (Transform, f32) {
    let [w, _, d] = size;
    let (at, yaw, long) = match n {
        0 => (Vec3::new(0.0, 0.0, -d * 0.5), 0.0, w),
        1 => (Vec3::new(w * 0.5, 0.0, 0.0), -FRAC_PI_2, d),
        2 => (Vec3::new(0.0, 0.0, d * 0.5), PI, w),
        _ => (Vec3::new(-w * 0.5, 0.0, 0.0), FRAC_PI_2, d),
    };
    (Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)), long)
}

/// A picture for a wall or floor, two metres square, with its bumps and how shiny it is.
fn skin(floor: bool, kind: u8, images: &mut Assets<Image>) -> (Handle<Image>, Handle<Image>, f32) {
    const N: usize = 512;
    #[allow(non_upper_case_globals)]
    const n: f32 = N as f32;
    // (tone, height) at a point given in pixels.
    type Look = Box<dyn Fn(f32, f32) -> (Vec3, f32)>;
    let grain = |x: f32, y: f32, seed: f32| { let l = cloud(Vec2::new(x / n * 4.0 + seed * 3.0, y / n * 64.0), 64, 3); 0.7 + 0.45 * l };
    let gap = |v: f32, half: f32| 1.0 - ((v.fract() - 0.5).abs() * 2.0 - (1.0 - half)).max(0.0) / half;
    let (look, bump, rough): (Look, f32, f32) = match (floor, kind) {
        (false, 0) => (Box::new(move |x, y| { let c = cloud(Vec2::new(x, y) / n * 8.0, 8, 5); (Vec3::splat(0.88 + 0.14 * c), c) }), 1.6, 0.93),
        (false, 1) => (
            Box::new(move |x, y| {
                let row = (y / n * 16.0).floor();
                let u = x / n * 8.0 + if row as i32 % 2 == 0 { 0.5 } else { 0.0 };
                let edge = gap(u, 0.07).min(gap(y / n * 16.0, 0.14));
                let id = hash((u.floor() as i32).rem_euclid(8), row as i32);
                let rough = cloud(Vec2::new(x, y) / n * 32.0, 32, 3);
                let brick = Vec3::splat(0.55 + 0.5 * id) * (0.8 + 0.3 * rough);
                (Vec3::splat(0.42).lerp(brick, edge.clamp(0.0, 1.0).powf(0.5)), edge.clamp(0.0, 1.0) * 1.0 + rough * 0.3)
            }),
            3.0,
            0.9,
        ),
        (false, 2) => (
            Box::new(move |x, y| {
                let s = x / n * 20.0;
                let e = gap(s, 0.36).clamp(0.0, 1.0).powf(0.4);
                let id = hash(s.floor() as i32, 3);
                (Vec3::splat((0.12 + 0.95 * e) * grain(y, x * 1.7 + id * 400.0, id) * (0.8 + 0.3 * id)), e * 1.6)
            }),
            3.4,
            0.6,
        ),
        (false, 3) => (
            Box::new(move |x, y| {
                let c = cloud(Vec2::new(x, y) / n * 6.0, 6, 6);
                let (u, v) = (x / n * 2.0, y / n * 2.0);
                let seam = gap(u, 0.012).min(gap(v, 0.012)).clamp(0.0, 1.0);
                let peg = Vec2::new((u * 2.0).fract() - 0.5, (v * 2.0).fract() - 0.5).length();
                let peg = if peg < 0.045 { 0.35 } else { 1.0 };
                (Vec3::splat((0.72 + 0.4 * c) * (0.6 + 0.4 * seam) * peg), seam * 0.8 + c * 0.4 + peg * 0.5)
            }),
            2.4,
            0.82,
        ),
        (false, 4) => (
            Box::new(move |x, y| {
                let (u, v) = (x / n * 4.0, y / n * 4.0);
                let e = gap(u, 0.16).min(gap(v, 0.16)).clamp(0.0, 1.0);
                let w = hash(x as i32, y as i32) * 0.2 + ((x * 0.8).sin() * (y * 0.8).sin()) * 0.1;
                (Vec3::splat((0.25 + 0.75 * e.powf(0.5)) * (0.86 + w)), (1.0 - (1.0 - e).powi(2)) * 3.0 + w * 0.25)
            }),
            4.0,
            0.95,
        ),
        (false, 5) => (
            Box::new(move |x, y| {
                let cell = Vec2::new((x / n * 24.0).floor(), (y / n * 24.0).floor());
                let at = Vec2::new(hash(cell.x as i32, cell.y as i32), hash(cell.y as i32 + 50, cell.x as i32)) * 0.7 + 0.15;
                let d = (Vec2::new(x, y) / n * 24.0 - cell - at).length();
                let on = hash(cell.x as i32 + 9, cell.y as i32 + 70);
                let star = if on > 0.72 { (1.0 - d / (0.05 + 0.1 * (on - 0.72))).clamp(0.0, 1.0) } else { 0.0 };
                (Vec3::splat(0.35 + 0.1 * cloud(Vec2::new(x, y) / n * 6.0, 6, 4)) + star * Vec3::new(2.4, 2.1, 1.4), 0.0)
            }),
            0.6,
            0.9,
        ),
        (false, _) => (
            Box::new(move |x, y| {
                let row = (y / n * 20.0).floor();
                let (u, v) = (x / n * 10.0 + if row as i32 % 2 == 0 { 0.5 } else { 0.0 }, y / n * 20.0);
                let e = gap(u, 0.05).min(gap(v, 0.1)).clamp(0.0, 1.0);
                (Vec3::splat(0.5).lerp(Vec3::splat(0.86 + 0.2 * hash(u.floor() as i32 % 10, row as i32)), e), e)
            }),
            2.4,
            0.16,
        ),
        (true, 0 | 1) => (
            Box::new(move |x, y| {
                let s = y / n * 14.0;
                let id = hash(s.floor() as i32, 8);
                let along = x / n * 1.0 + id;
                let e = gap(s, 0.045).min(gap(along, 0.006)).clamp(0.0, 1.0);
                let tone = grain(x, y * 1.0 + id * 200.0, id * 7.0) * (0.72 + 0.45 * hash(s.floor() as i32, along.floor() as i32 + 20));
                (Vec3::splat(tone * (0.35 + 0.65 * e)), e * 0.8 + tone * 0.12)
            }),
            1.5,
            0.42,
        ),
        (true, 2) => (Box::new(move |x, y| { let c = cloud(Vec2::new(x, y) / n * 5.0, 5, 6); (Vec3::splat(0.62 + 0.6 * c), c * 0.4) }), 1.0, 0.36),
        (true, 3) => (Box::new(move |x, y| { let w = hash(x as i32, y as i32); (Vec3::splat(0.72 + 0.4 * w), w) }), 1.4, 0.98),
        (true, 4) => (
            Box::new(move |x, y| {
                let (u, v) = (x / n * 4.0, y / n * 4.0);
                let e = gap(u, 0.015).min(gap(v, 0.015)).clamp(0.0, 1.0);
                let dark = (u.floor() + v.floor()) as i32 % 2 == 0;
                let c = cloud(Vec2::new(x, y) / n * 6.0, 6, 5);
                (Vec3::splat(if dark { 0.05 } else { 0.85 } * (0.8 + 0.4 * c) * (0.5 + 0.5 * e)), e)
            }),
            0.8,
            0.14,
        ),
        (true, _) => (
            Box::new(move |x, y| {
                // Blocks of five short boards, turned one against the next.
                let (bx, by) = ((x / n * 5.0).floor(), (y / n * 5.0).floor());
                let flip = (bx + by) as i32 % 2 == 0;
                let (u, v) = if flip { (x, y) } else { (y, x) };
                let s = v / n * 25.0;
                let e = gap(s, 0.06).min(gap(u / n * 5.0, 0.012)).clamp(0.0, 1.0);
                let id = hash(s.floor() as i32 + bx as i32 * 40, by as i32 + flip as i32 * 9);
                let tone = grain(u, v + id * 300.0, id) * (0.75 + 0.4 * id);
                (Vec3::splat(tone * (0.4 + 0.6 * e)), e * 0.7)
            }),
            1.3,
            0.3,
        ),
    };
    let mut c = Canvas::new(N, N, Vec3::ONE);
    let mut high = vec![0.0; N * N];
    for i in 0..N * N {
        let (tone, h) = look((i % N) as f32, (i / N) as f32);
        // (Tones are written as seen; the picture stores light.)
        c.px[i] = tone.max(Vec3::ZERO).powf(1.6) * 0.95;
        high[i] = h;
    }
    (images.add(c.image(true)), images.add(Canvas::bumps(N, N, bump, |x, y| high[y * N + x])), rough)
}

fn flat(corners: [Vec3; 4], uv: impl Fn(Vec3) -> Vec2, normal: Vec3, into: &mut (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>)) {
    let i = into.0.len() as u32;
    for c in corners {
        into.0.push(c.to_array());
        into.1.push(normal.to_array());
        into.2.push(uv(c).to_array());
    }
    into.3.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
}

fn to_mesh(m: (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>)) -> Mesh {
    let mesh = Mesh::new(bevy::render::mesh::PrimitiveTopology::TriangleList, RenderAssetUsages::all())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, m.0)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, m.1)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, m.2)
        .with_inserted_indices(bevy::render::mesh::Indices::U32(m.3));
    let plain = mesh.clone();
    mesh.with_generated_tangents().unwrap_or(plain)
}

/// Puts the room up. Whatever [`Shell`] stood there before is the caller's to clear.
pub fn raise(commands: &mut Commands, room: &Room, looks: &Looks, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, air: &mut Air, shadows: bool) {
    let [w, h, d] = room.size;
    let root = commands.spawn((Shell, Transform::IDENTITY, Visibility::Inherited)).id();
    let paint = hex(COLORS[room.wall_color as usize % COLORS.len()].1);
    let paint = match room.wall { 2 => hex(0x8a5a36).lerp(paint, 0.35), 3 => Vec3::splat(0.42).lerp(paint, 0.3), 1 => hex(0xa8553f).lerp(paint, 0.5), 5 => paint * 0.6, _ => paint };
    let surface = |tone: Vec3, floor: bool, kind: u8, metres: f32, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>| {
        let (map, bumps, rough) = skin(floor, kind, images);
        let _ = metres;
        materials.add(StandardMaterial { base_color: LinearRgba::rgb(tone.x, tone.y, tone.z).into(), base_color_texture: Some(map), normal_map_texture: Some(bumps), perceptual_roughness: rough, reflectance: 0.4, ..default() })
    };
    let wall_look = surface(paint, false, room.wall, 2.0, materials, images);
    let floor_tone = match room.floor { 0 => hex(0xc08a55), 1 => hex(0x5a3a28), 2 => hex(0x8a8d92), 3 => hex(0x4a4e5e), 4 => hex(0xe8e2d4), _ => hex(0xa06a3c) };
    let floor_look = surface(floor_tone, true, room.floor, 2.0, materials, images);

    let mut floor = default();
    let half = Vec3::new(w * 0.5, 0.0, d * 0.5);
    flat([Vec3::new(-half.x, 0.0, half.z), Vec3::new(half.x, 0.0, half.z), Vec3::new(half.x, 0.0, -half.z), Vec3::new(-half.x, 0.0, -half.z)], |p| p.xz() * 0.5, Vec3::Y, &mut floor);
    commands.spawn((Mesh3d(meshes.add(to_mesh(floor))), MeshMaterial3d(floor_look), ChildOf(root)));

    let mut trim = Shape::default();
    let white = hex(0xd8d2c4) * 0.8;
    let frame = hex(0x1b1c21);
    let mut walls = default();
    for n in 0..4 {
        let (place, long) = wall(n, room.size);
        let l = long * 0.5;
        let put = |x0: f32, x1: f32, y0: f32, y1: f32, walls: &mut _| {
            if x1 - x0 > 1e-3 && y1 - y0 > 1e-3 {
                let c = [Vec3::new(x0, y0, 0.0), Vec3::new(x1, y0, 0.0), Vec3::new(x1, y1, 0.0), Vec3::new(x0, y1, 0.0)];
                let normal = place.rotation * Vec3::Z;
                let off = n as f32 * 0.37;
                flat(c.map(|p| place.transform_point(p)), |p| { let q = place.compute_affine().inverse().transform_point3(p); Vec2::new(q.x * 0.5 + off, -q.y * 0.5) }, normal, walls);
                // The outside of it, which keeps the sun out.
                let b = [c[1], c[0], c[3], c[2]].map(|p| place.transform_point(p - Vec3::Z * THICK));
                flat(b, |_| Vec2::ZERO, -normal, walls);
            }
        };
        match hole(room.windows[n], long, h) {
            None => put(-l, l, 0.0, h, &mut walls),
            Some([a, b, lo, hi]) => {
                put(-l, a, 0.0, h, &mut walls);
                put(b, l, 0.0, h, &mut walls);
                put(a, b, 0.0, lo, &mut walls);
                put(a, b, hi, h, &mut walls);
                trim.with(place, |s| {
                    let deep = THICK + 0.02;
                    let z = -THICK * 0.5;
                    let wide = b - a;
                    // Reveal and sill.
                    s.slab(Matte, Vec3::new((a + b) * 0.5, lo - 0.015, z + 0.05), Vec3::new(wide + 0.12, 0.035, deep + 0.12), 0.006, white);
                    s.slab(Matte, Vec3::new((a + b) * 0.5, hi + 0.01, z), Vec3::new(wide, 0.03, deep), 0.004, white * 0.8);
                    for x in [a - 0.01, b + 0.01] {
                        s.slab(Matte, Vec3::new(x, (lo + hi) * 0.5, z), Vec3::new(0.03, hi - lo, deep), 0.004, white * 0.8);
                    }
                    let panes = ((wide / 1.5).round() as i32).max(1);
                    for k in 0..=panes {
                        let x = a + wide * k as f32 / panes as f32;
                        s.slab(Metal, Vec3::new(x, (lo + hi) * 0.5, z - 0.03), Vec3::new(0.045, hi - lo, 0.05), 0.006, frame);
                    }
                    for y in [lo + 0.02, hi - 0.02] {
                        s.slab(Metal, Vec3::new((a + b) * 0.5, y, z - 0.03), Vec3::new(wide, 0.045, 0.05), 0.006, frame);
                    }
                    s.quad(Glass, [Vec3::new(a, lo, z - 0.03), Vec3::new(b, lo, z - 0.03), Vec3::new(b, hi, z - 0.03), Vec3::new(a, hi, z - 0.03)], Vec3::splat(0.5));
                });
            }
        }
        trim.with(place, |s| {
            let gap = if room.windows[n] == 3 { hole(3, long, h) } else { None };
            for (x0, x1) in match gap { Some([a, b, ..]) => vec![(-l, a), (b, l)], None => vec![(-l, l)] } {
                s.slab(Matte, Vec3::new((x0 + x1) * 0.5, 0.045, 0.008), Vec3::new(x1 - x0, 0.09, 0.018), 0.004, white * 0.7);
            }
        });
    }
    commands.spawn((Mesh3d(meshes.add(to_mesh(walls))), MeshMaterial3d(wall_look), ChildOf(root)));

    // The ceiling: dark, with a lip that hides a line of light.
    let ceiling = Vec3::splat(0.16).lerp(paint, 0.25);
    trim.quad(Matte, [Vec3::new(-half.x, h, -half.z), Vec3::new(half.x, h, -half.z), Vec3::new(half.x, h, half.z), Vec3::new(-half.x, h, half.z)], ceiling);
    trim.quad(Matte, [Vec3::new(-half.x - THICK, h + 0.1, half.z + THICK), Vec3::new(half.x + THICK, h + 0.1, half.z + THICK), Vec3::new(half.x + THICK, h + 0.1, -half.z - THICK), Vec3::new(-half.x - THICK, h + 0.1, -half.z - THICK)], ceiling);
    let glow = hex(GLOWS[room.strip as usize % GLOWS.len()].1);
    for n in 0..4 {
        let (place, long) = wall(n, room.size);
        trim.with(place, |s| {
            s.slab(Matte, Vec3::new(0.0, h - 0.1, 0.1), Vec3::new(long - 0.2, 0.05, 0.03), 0.006, ceiling * 1.3);
            if room.strip_light > 0.02 {
                s.slab(Glow, Vec3::new(0.0, h - 0.062, 0.065), Vec3::new(long - 0.16, 0.026, 0.012), 0.0, glow * (0.3 + room.strip_light * 0.9));
            }
        });
    }
    // Lamps let into the ceiling.
    let (nx, nz) = (((w / 2.6).round() as i32).max(1), ((d / 2.6).round() as i32).max(1));
    for x in 0..nx {
        for z in 0..nz {
            let p = Vec3::new(((x as f32 + 0.5) / nx as f32 - 0.5) * w, h - 0.012, ((z as f32 + 0.5) / nz as f32 - 0.5) * d);
            trim.lathe(Metal, p, &[(0.075, 0.012), (0.075, 0.0), (0.055, 0.0), (0.05, 0.01)], 24, 0.0, frame);
            trim.lathe(Glow, p, &[(0.0, 0.008), (0.05, 0.008)], 20, 0.0, hex(0xffd9a6) * (0.02 + room.light * 1.3));
        }
    }
    trim.meshes(meshes).spawn(commands, looks, root);

    // ---- Light --------------------------------------------------------------------------------
    let area = w * d;
    if room.light > 0.01 {
        let (nx, nz) = (((w / 7.0).round() as i32).clamp(1, 2), ((d / 7.0).round() as i32).clamp(1, 2));
        for x in 0..nx {
            for z in 0..nz {
                let p = Vec3::new(((x as f32 + 0.5) / nx as f32 - 0.5) * w, h - 0.06, ((z as f32 + 0.5) / nz as f32 - 0.5) * d);
                commands.spawn((
                    SpotLight { color: Color::srgb(1.0, 0.83, 0.64), intensity: room.light * room.light * 60_000.0 * area / (nx * nz) as f32, range: 26.0, radius: 0.12, inner_angle: 0.7, outer_angle: 1.45, shadow_maps_enabled: shadows, shadow_normal_bias: 1.2, ..default() },
                    Transform::from_translation(p).looking_at(p - Vec3::Y, Vec3::Z),
                    ChildOf(root),
                ));
            }
        }
    }
    if room.strip_light > 0.02 {
        for n in 0..4 {
            let (place, long) = wall(n, room.size);
            let count = (long / 3.2).round().max(1.0) as i32;
            for k in 0..count {
                let p = place.transform_point(Vec3::new(((k as f32 + 0.5) / count as f32 - 0.5) * long, h - 0.12, 0.3));
                commands.spawn((PointLight { color: LinearRgba::rgb(glow.x, glow.y, glow.z).into(), intensity: room.strip_light * 24_000.0 / glow.element_sum().max(0.3), range: 6.5, radius: 0.0, shadow_maps_enabled: false, ..default() }, Transform::from_translation(p), ChildOf(root)));
            }
        }
    }
    let view = outside::look(room.outside);
    let open = room.windows.iter().enumerate().map(|(n, k)| { let (_, long) = wall(n, room.size); hole(*k, long, h).map_or(0.0, |[a, b, lo, hi]| (b - a) * (hi - lo)) });
    let open: Vec<f32> = open.collect();
    // The sky comes in at every window as soft light of its own colour.
    for (n, m2) in open.iter().enumerate().filter(|o| *o.1 > 0.1) {
        let (place, long) = wall(n, room.size);
        let Some([a, b, lo, hi]) = hole(room.windows[n], long, h) else { continue };
        let count = ((b - a) / 3.0).ceil().max(1.0) as i32;
        for k in 0..count {
            let p = Vec3::new(a + (b - a) * (k as f32 + 0.5) / count as f32, (lo + hi) * 0.5, 0.15);
            commands.spawn((
                SpotLight { color: LinearRgba::rgb(view.sky.x, view.sky.y, view.sky.z).into(), intensity: view.spill * m2 / count as f32 * 9000.0, range: 14.0, radius: 0.5, inner_angle: 0.4, outer_angle: 1.5, shadow_maps_enabled: false, ..default() },
                Transform::from_translation(place.transform_point(p)).looking_to(place.rotation * Vec3::new(0.0, -0.25, 1.0), Vec3::Y),
                ChildOf(root),
            ));
        }
    }
    if view.sun_light > 0.0 {
        commands.spawn((
            DirectionalLight { color: LinearRgba::rgb(view.sun.x, view.sun.y, view.sun.z).into(), illuminance: view.sun_light, shadow_maps_enabled: shadows, shadow_depth_bias: 0.04, shadow_normal_bias: 1.4, ..default() },
            CascadeShadowConfigBuilder { num_cascades: 2, first_cascade_far_bound: 9.0, maximum_distance: 40.0, ..default() }.build(),
            Transform::default().looking_to(-outside::sun_way(room, view.high), Vec3::Y),
            ChildOf(root),
        ));
    }
    outside::raise(commands, root, room, looks, meshes, materials);

    let inside = glow * room.strip_light * 0.35 + hex(0xffd9a6) * room.light * 0.5 + 0.02;
    air.map = Some(reflections(inside, paint, floor_tone, view.sky * view.spill, &open, images));
    air.fog = Some(DistanceFog { color: LinearRgba::rgb(view.haze.x, view.haze.y, view.haze.z).into(), falloff: FogFalloff::Linear { start: 22.0, end: view.far }, ..default() });
    air.fresh = true;
    commands.insert_resource(GlobalAmbientLight { color: LinearRgba::rgb(inside.x + 0.25, inside.y + 0.25, inside.z + 0.28).into(), brightness: 70.0 + 150.0 * room.light, affects_lightmapped_meshes: true });
}

/// What shiny things mirror: a rough picture of the room in all six directions, sharp and blurred.
fn reflections(light: Vec3, wall_tone: Vec3, floor: Vec3, sky: Vec3, open: &[f32], images: &mut Assets<Image>) -> EnvironmentMapLight {
    let see = |dir: Vec3| {
        let up = dir.y;
        let mut c = if up > 0.55 { light * 0.45 } else if up < -0.45 { floor * light * 1.1 } else { wall_tone * light * 1.2 };
        // The line of light round the ceiling, and lamps in it.
        c += light * 5.0 * (-((up - 0.5) * 14.0).powi(2)).exp();
        if up > 0.6 {
            let p = Vec2::new(dir.x, dir.z) / up * 2.2;
            let q = p - p.round();
            c += Vec3::new(1.0, 0.8, 0.55) * 7.0 * (-(q.length() * 5.0).powi(2)).exp() * light.max_element();
        }
        for (n, m2) in open.iter().enumerate() {
            let way = [Vec3::NEG_Z, Vec3::X, Vec3::Z, Vec3::NEG_X][n];
            let k = dir.dot(way);
            if *m2 > 0.1 && k > 0.6 && up.abs() < 0.42 {
                c += sky * 1.6 + 0.02;
            }
        }
        c
    };
    let face = |f: usize, u: f32, v: f32| {
        match f { 0 => Vec3::new(1.0, -v, -u), 1 => Vec3::new(-1.0, -v, u), 2 => Vec3::new(u, 1.0, v), 3 => Vec3::new(u, -1.0, -v), 4 => Vec3::new(u, -v, 1.0), _ => Vec3::new(-u, -v, -1.0) }.normalize()
    };
    let half = |x: f32| {
        // To sixteen bits, by hand: positive, no surprises.
        let x = x.clamp(0.0, 60_000.0);
        if x < 6.2e-5 { return 0u16 }
        let b = x.to_bits();
        (((b >> 23) as i32 - 112) << 10) as u16 | (b >> 13 & 0x3ff) as u16
    };
    let mut cube = |size: usize, mips: usize, spread: &dyn Fn(usize) -> f32| {
        let mut data = Vec::new();
        for f in 0..6 {
            for m in 0..mips {
                let n = size >> m;
                let wide = spread(m);
                for i in 0..n * n {
                    let (u, v) = (((i % n) as f32 + 0.5) / n as f32 * 2.0 - 1.0, ((i / n) as f32 + 0.5) / n as f32 * 2.0 - 1.0);
                    let dir = face(f, u, v);
                    let c = if wide < 0.01 {
                        see(dir)
                    } else {
                        const K: usize = 48;
                        let (x, y) = dir.any_orthonormal_pair();
                        (0..K).map(|k| { let r = ((k as f32 + 0.5) / K as f32).sqrt() * wide; let a = k as f32 * 2.399_963; see((dir + x * a.cos() * r + y * a.sin() * r).normalize()) }).sum::<Vec3>() / K as f32
                    };
                    for v in [c.x, c.y, c.z, 1.0] {
                        data.extend(half(v).to_le_bytes());
                    }
                }
            }
        }
        let mut image = Image::new_uninit(Extent3d { width: size as u32, height: size as u32, depth_or_array_layers: 6 }, TextureDimension::D2, TextureFormat::Rgba16Float, RenderAssetUsages::RENDER_WORLD);
        image.data = Some(data);
        image.texture_descriptor.mip_level_count = mips as u32;
        image.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::linear());
        images.add(image)
    };
    let specular_map = cube(64, 5, &|m| [0.0, 0.18, 0.45, 0.9, 1.6][m]);
    let diffuse_map = cube(8, 1, &|_| 1.9);
    EnvironmentMapLight { diffuse_map, specular_map, intensity: 260.0, rotation: Quat::IDENTITY, affects_lightmapped_mesh_diffuse: true }
}

/// Points of light a mirror ball throws round the room.
pub fn sparkles() -> Vec<Vec3> {
    (0..70)
        .map(|k| {
            let a = k as f32 * 2.399_963;
            let y = 1.0 - (k as f32 + 0.5) / 70.0 * 1.7;
            let r = (1.0 - y * y).max(0.0).sqrt();
            Vec3::new(a.cos() * r, y, a.sin() * r)
        })
        .collect()
}

/// Where a line from inside the room meets its walls, floor or ceiling, and which way that faces.
pub fn meet(size: [f32; 3], from: Vec3, dir: Vec3) -> Option<(f32, Vec3)> {
    let (lo, hi) = (Vec3::new(-size[0] * 0.5, 0.0, -size[2] * 0.5), Vec3::new(size[0] * 0.5, size[1], size[2] * 0.5));
    let mut best: Option<(f32, Vec3)> = None;
    for n in 0..3 {
        let (plane, face) = if dir[n] > 1e-6 { (hi[n], -1.0) } else if dir[n] < -1e-6 { (lo[n], 1.0) } else { continue };
        let t = (plane - from[n]) / dir[n];
        if t >= 0.0 && best.is_none_or(|b| t < b.0) {
            let mut normal = Vec3::ZERO;
            normal[n] = face;
            best = Some((t, normal));
        }
    }
    best
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_from_inside_always_meets_something() {
        for k in 0..200 {
            let dir = Vec3::new(hash(k, 1) - 0.5, hash(k, 2) - 0.5, hash(k, 3) - 0.5).normalize();
            let (t, n) = meet([8.0, 3.0, 6.0], Vec3::new(1.0, 1.6, -1.0), dir).unwrap();
            let p = Vec3::new(1.0, 1.6, -1.0) + dir * t;
            assert!(p.x.abs() < 4.01 && p.z.abs() < 3.01 && p.y > -0.01 && p.y < 3.01);
            assert!(n.dot(dir) < 0.0);
        }
    }

    #[test]
    fn windows_stay_inside_their_wall() {
        for kind in 1..4 {
            for (long, high) in [(4.0, 2.6), (20.0, 6.0)] {
                let [a, b, lo, hi] = hole(kind, long, high).unwrap();
                assert!(a > -long * 0.5 && b < long * 0.5 && lo > 0.0 && hi < high && hi > lo + 0.5);
            }
        }
    }
}
