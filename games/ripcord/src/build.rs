//! Puts Whirl City up: streets and water, houses of six kinds, shops, the tower, and all the small
//! things that show somebody lives there. Built once, in squares, so what is out of sight costs
//! nothing. Much of the light is laid on here too: a soft patch under each lamp and before each
//! window costs next to nothing, however many there are.

use crate::{
    city::{self, Build, CANAL, CITY, DISH_ROOM, EDGE, HIDDEN, House, Prop, TOWN, STREET_WIDE, Shop, TOWER_SITE, WATER, inward, outward, room},
    folk::HOMES,
    models::sign,
};
use oz_arcade::{easel::{Surface, around}, prelude::*};
use oz_core::rng::Rng;
use std::{collections::HashMap, f32::consts::{PI, TAU}};

const DARK: Vec3 = Vec3::new(0.05, 0.055, 0.07);
const WARM: Vec3 = Vec3::new(1.0, 0.62, 0.28);
/// The lamps of the hidden courts.
pub const GREEN: Vec3 = Vec3::new(0.35, 1.0, 0.55);
/// How large the squares are in which the town is built.
const PIECE: f32 = 32.0;
/// How high the first floor above the ground is, and each after it.
const GROUND: f32 = 3.3;
const FLOOR: f32 = 2.8;
/// The tram runs around the town on this.
pub const RAIL_FAR: f32 = EDGE + 8.5;
pub const RAIL_HIGH: f32 = 7.4;

fn up(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}

#[derive(Default)]
struct Pieces(HashMap<(i32, i32), Sculpt>);

impl Pieces {
    fn at(&mut self, p: Vec2) -> &mut Sculpt {
        self.0.entry(((p.x / PIECE).floor() as i32, (p.y / PIECE).floor() as i32)).or_default()
    }
}

/// A flat four-cornered piece looking up.
fn flat(s: &mut Sculpt, a: Vec3, b: Vec3, c: Vec3, d: Vec3, tint: Vec3) {
    let (p, n) = (vec![a.to_array(), b.to_array(), c.to_array(), d.to_array()], vec![[0.0, 1.0, 0.0]; 4]);
    let turned = (b - a).cross(c - a).y < 0.0;
    let mesh = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, n)
        .with_inserted_indices(bevy::mesh::Indices::U32(if turned { vec![0, 2, 1, 0, 3, 2] } else { vec![0, 1, 2, 0, 2, 3] }));
    s.add(mesh, Transform::IDENTITY, tint);
}

/// The way across a street at each of its points.
fn across(points: &[Vec2]) -> Vec<Vec2> {
    (0..points.len()).map(|i| (points[(i + 1).min(points.len() - 1)] - points[i.saturating_sub(1)]).normalize_or(Vec2::X).perp()).collect()
}

pub fn town(easel: &mut Easel) {
    crate::below::build(easel);
    let mut all = Pieces::default();
    let mut rng = Rng::new(9);
    ground(&mut all, &mut rng);
    water(&mut all);
    for h in &CITY.houses {
        let s = all.at(h.at);
        match h.what {
            Build::Home => house(s, h),
            Build::Shop(kind) => shop(s, h, kind),
            Build::Tower => tower(s, h),
        }
    }
    for (what, at, yaw) in &CITY.props {
        prop(all.at(*at), *what, Transform::from_translation(up(*at, 0.05)).with_rotation(Quat::from_rotation_y(*yaw)), &mut rng);
    }
    for (n, (at, size)) in CITY.trees.iter().enumerate() {
        tree(all.at(*at), up(*at, 0.05), *size, n, &mut rng);
    }
    for (at, arm) in &CITY.lamps {
        let hidden = (HIDDEN..TOWN).any(|s| CITY.dishes[s].distance(*at) < room(s) + 9.0);
        lamp(all.at(*at), *at, *arm, hidden);
    }
    hangings(&mut all, &mut rng);
    for s in all.0.into_values() {
        easel.build(s);
    }
    beyond(easel, &mut rng);
}

// ---- Underfoot --------------------------------------------------------------------------------------

fn ground(all: &mut Pieces, rng: &mut Rng) {
    // Bare ground, except where the water is.
    const STEP: f32 = 2.0;
    let n = ((EDGE + 14.0) / STEP) as i32;
    for z in -n..n {
        for x in -n..n {
            let p = (Vec2::new(x as f32, z as f32) + 0.5) * STEP;
            if p.length() > EDGE + 14.0 || water_near(p) < CANAL + 1.25 {
                continue;
            }
            let h = Vec2::splat(STEP * 0.5);
            let tint = Vec3::new(0.17, 0.16, 0.155) * rng.range(0.92, 1.08);
            let s = all.at(p);
            s.of(Surface::Ground);
            flat(s, up(p + Vec2::new(-h.x, -h.y), -0.01), up(p + Vec2::new(-h.x, h.y), -0.01), up(p + h, -0.01), up(p + Vec2::new(h.x, -h.y), -0.01), tint);
        }
    }
    for (n, street) in CITY.streets.iter().enumerate() {
        let y = 0.012 + n as f32 * 0.003;
        let side = across(&street.points);
        let (main, narrow) = (street.half >= STREET_WIDE, street.half < 2.0);
        // How far the roadway goes; beside it one walks.
        let road = if main { street.half - 1.35 } else { street.half + if narrow { 0.5 } else { 0.35 } };
        for i in 0..street.points.len() - 1 {
            let (a, b, sa, sb) = (street.points[i], street.points[i + 1], side[i], side[i + 1]);
            let s = all.at(a);
            if main {
                s.wet(Surface::Asphalt);
            } else {
                s.wet(Surface::Stone);
            }
            let tint = if main { Vec3::splat(0.115) } else if narrow { Vec3::new(0.15, 0.15, 0.17) } else { Vec3::new(0.24, 0.22, 0.21) };
            flat(s, up(a - sa * road, y), up(a + sa * road, y), up(b + sb * road, y), up(b - sb * road, y), tint * rng.range(0.93, 1.07));
            if main {
                for k in [-1.0, 1.0] {
                    let mid = a + sa * k * (road + 0.7);
                    if CITY.streets.iter().enumerate().any(|(m, o)| m != n && city::close(&o.points, mid) < o.half - 0.9) {
                        continue;
                    }
                    let (o, h) = (street.half + 0.95, y + 0.05);
                    s.of(Surface::Tiles);
                    flat(s, up(a + sa * k * road, h), up(a + sa * k * o, h), up(b + sb * k * o, h), up(b + sb * k * road, h), Vec3::new(0.27, 0.255, 0.25));
                    s.of(Surface::Concrete);
                    let along = facing_flat(b - a);
                    s.block_at(Transform::from_translation(up((a + b) * 0.5 + (sa + sb) * 0.5 * k * road, h - 0.03)).with_rotation(along), Vec3::new(0.16, 0.09, a.distance(b) + 0.06), Vec3::splat(0.36));
                }
                // Tram rails nobody pulled out, down the middle.
                if n < 3 {
                    for k in [-0.75, 0.75] {
                        s.wet(Surface::Plain);
                        flat(s, up(a + sa * (k - 0.05), y + 0.004), up(a + sa * (k + 0.05), y + 0.004), up(b + sb * (k + 0.05), y + 0.004), up(b + sb * (k - 0.05), y + 0.004), Vec3::splat(0.34));
                    }
                }
            }
            // Puddles.
            let p = a + sa * rng.range(-0.7, 0.7) * street.half;
            if rng.chance(0.13) && (0..TOWN).all(|n| CITY.dishes[n].distance(p) > room(n) + 2.2) {
                puddle(s, p, y + 0.06, rng);
            }
        }
    }
    for site in 0..TOWN {
        square(all.at(CITY.dishes[site]), site, rng);
    }
}

fn water_near(p: Vec2) -> f32 {
    city::close(&CITY.canal.points, p)
}
/// Turned along a direction on the ground.
fn facing_flat(d: Vec2) -> Quat {
    Quat::from_rotation_y(city::yaw_of(d))
}

fn puddle(s: &mut Sculpt, at: Vec2, y: f32, rng: &mut Rng) {
    let (r, turn) = (rng.range(0.35, 1.0), rng.range(0.0, TAU));
    let edge = |k: i32| {
        let a = k as f32 / 12.0 * TAU;
        at + Vec2::from_angle(a + turn) * r * (1.0 + 0.35 * (a * 2.0 + turn).sin()) * Vec2::new(1.0, 0.75)
    };
    s.wet(Surface::Plain);
    for k in 0..12 {
        flat(s, up(at, y), up(edge(k), y), up(edge(k + 1), y), up(at, y), Vec3::new(0.025, 0.03, 0.045));
    }
}

fn ring(s: &mut Sculpt, at: Vec2, y: f32, r0: f32, r1: f32, tint: Vec3) {
    const N: i32 = 40;
    let p = |k: i32, r: f32| up(at + Vec2::from_angle(k as f32 / N as f32 * TAU) * r, y);
    for k in 0..N {
        flat(s, p(k, r0), p(k, r1), p(k + 1, r1), p(k + 1, r0), tint);
    }
}

fn square(s: &mut Sculpt, site: usize, rng: &mut Rng) {
    let (at, r) = (CITY.dishes[site], room(site));
    let y = 0.075;
    let hue = match site {
        0 => WARM,
        1..7 => HOMES[site - 1].color(),
        7..10 => Vec3::new(0.6, 0.9, 0.5),
        TOWER_SITE => Vec3::new(0.3, 0.85, 1.0),
        _ => GREEN,
    };
    let (stone, tint) = match site {
        0 => (Surface::Tiles, Vec3::new(0.30, 0.27, 0.27)),
        1 => (Surface::Sandstone, Vec3::new(0.34, 0.29, 0.22)),
        3 => (Surface::Tiles, Vec3::new(0.27, 0.31, 0.35)),
        4 | TOWER_SITE => (Surface::Panel, Vec3::new(0.20, 0.22, 0.26)),
        5 => (Surface::Tread, Vec3::new(0.27, 0.21, 0.19)),
        s if s >= HIDDEN => (Surface::Stone, Vec3::new(0.19, 0.19, 0.21)),
        _ => (Surface::Stone, Vec3::new(0.27, 0.26, 0.28)),
    };
    if (7..10).contains(&site) {
        s.of(Surface::Foliage);
        ring(s, at, y, 7.6, r + 0.6, Vec3::new(0.10, 0.20, 0.08));
        s.wet(Surface::Stone);
        ring(s, at, y + 0.004, DISH_ROOM - 0.4, 7.7, tint);
        s.of(Surface::Stone).ring(up(at, y + 0.02), Vec3::Y, 7.7, 0.09, Vec3::splat(0.34));
        for _ in 0..46 {
            let p = at + Vec2::from_angle(rng.range(0.0, TAU)) * rng.range(8.1, r);
            let ink = [Vec3::new(0.9, 0.35, 0.3), Vec3::new(0.95, 0.8, 0.3), Vec3::new(0.75, 0.5, 0.95), Vec3::new(0.12, 0.3, 0.1)][rng.below(4)];
            s.plain().gem(up(p, y + 0.12), Vec3::new(0.05, 0.10, 0.05), ink);
        }
    } else {
        let bands = 5;
        for k in 0..bands {
            let (a, b) = (DISH_ROOM - 0.4 + (r + 0.9 - DISH_ROOM + 0.4) * k as f32 / bands as f32, DISH_ROOM - 0.4 + (r + 0.9 - DISH_ROOM + 0.4) * (k + 1) as f32 / bands as f32);
            s.wet(stone);
            ring(s, at, y, a, b, tint * if k % 2 == 0 { 1.0 } else { 0.78 });
        }
        for _ in 0..if site == 0 { 7 } else { 3 } {
            let p = at + Vec2::from_angle(rng.range(0.0, TAU)) * rng.range(DISH_ROOM + 1.0, r);
            puddle(s, p, y + 0.006, rng);
        }
    }
    s.glow(if site >= HIDDEN { 0.7 } else { 1.1 }).ring(up(at, y + 0.01), Vec3::Y, DISH_ROOM + 1.0, 0.03, hue);
    s.pool(up(at, y + 0.02), Vec3::Y, Vec3::X * (r + 1.0), r + 1.0, hue.lerp(Vec3::ONE, 0.3) * 0.16);
    // The masts that light a dish, two or four.
    for k in 0..if site >= HIDDEN { 2 } else { 4 } {
        let a = (k as f32 + 0.5) * if site >= HIDDEN { PI } else { PI * 0.5 } + site as f32;
        let d = Vec2::from_angle(a);
        // (Well back, out of the way of whoever looks into it.)
        let p = at + d * (r - 0.9);
        let head = p - d * 1.5;
        s.of(Surface::Grime).rod(up(p, 0.0), up(p, 6.2), 0.08, 0.05, Vec3::splat(0.14));
        s.rod(up(p, 6.2), up(head, 6.7), 0.05, 0.05, Vec3::splat(0.14));
        s.glow(3.4).ball(up(head, 6.62), Vec3::new(0.24, 0.1, 0.24), hue.lerp(Vec3::ONE, 0.55));
        s.shaft(up(head, 6.6), up(at, 0.6), 0.18, 2.8, hue.lerp(Vec3::ONE, 0.5) * 0.030);
    }
    if site == 0 {
        // The plaza keeps the pattern of the thing that sleeps under it.
        for k in 0..6 {
            let a = k as f32 / 6.0 * TAU + 0.3;
            let d = Vec2::from_angle(a);
            s.glow(1.2).block_at(Transform::from_translation(up(at + d * 10.5, y + 0.012)).with_rotation(facing_flat(d.perp() + d * 0.8)), Vec3::new(0.07, 0.012, 4.6), HOMES[k].color());
            s.ring(up(at + d * 13.4, y + 0.012), Vec3::Y, 0.55, 0.035, HOMES[k].color());
        }
    }
}

fn water(all: &mut Pieces) {
    let points = &CITY.canal.points;
    let side = across(points);
    for i in 0..points.len() - 1 {
        let (a, b, sa, sb) = (points[i], points[i + 1], side[i], side[i + 1]);
        let s = all.at(a);
        let at = |p: Vec2, d: Vec2, far: f32, y: f32| up(p + d * far, y);
        s.wet(Surface::Sand);
        let ink = Vec3::new(0.018, 0.045, 0.065) * (1.0 + 0.3 * (i as f32 * 0.9).sin());
        flat(s, at(a, -sa, CANAL + 0.2, WATER), at(a, sa, CANAL + 0.2, WATER), at(b, sb, CANAL + 0.2, WATER), at(b, -sb, CANAL + 0.2, WATER), ink);
        for k in [-1.0, 1.0] {
            // The wall, and the walk along it.
            s.of(Surface::Stone);
            s.plate(&[at(a, sa * k, CANAL, WATER - 0.3), at(b, sb * k, CANAL, WATER - 0.3), at(b, sb * k, CANAL, 0.03), at(a, sa * k, CANAL, 0.03)], Vec3::new(0.21, 0.20, 0.20));
            flat(s, at(a, sa * k, CANAL, 0.005), at(a, sa * k, CANAL + 2.8, 0.005), at(b, sb * k, CANAL + 2.8, 0.005), at(b, sb * k, CANAL, 0.005), Vec3::new(0.25, 0.24, 0.23));
            let mid = (a + b) * 0.5 + (sa + sb) * 0.5 * k * (CANAL + 0.12);
            let street = CITY.streets.iter().any(|t| city::close(&t.points, mid) < t.half + 0.2);
            if !street && mid.length() < EDGE + 8.0 {
                let along = facing_flat(b - a);
                s.of(Surface::Stone).block_at(Transform::from_translation(up(mid, 0.09)).with_rotation(along), Vec3::new(0.34, 0.18, a.distance(b) + 0.08), Vec3::splat(0.30));
                s.of(Surface::Grime);
                s.block_at(Transform::from_translation(up(mid, 0.88)).with_rotation(along), Vec3::new(0.05, 0.05, a.distance(b) + 0.05), Vec3::splat(0.12));
                s.rod(up(mid, 0.1), up(mid, 0.9), 0.03, 0.03, Vec3::splat(0.12));
            }
            // Lamps shine on it from the other side.
            if i % 4 == 0 {
                let hue = [WARM, WARM, Vec3::new(1.0, 0.3, 0.5), Vec3::new(0.3, 0.7, 1.0)][(i / 4 + (k > 0.0) as usize) % 4];
                let p = a + sa * k * CANAL * 0.55;
                s.pool(up(p, WATER + 0.02), Vec3::Y, up(sa * CANAL * 0.8, 0.0), 0.34, hue * 0.7);
            }
        }
    }
    // Bridges: a deck with something to lean on.
    for street in &CITY.streets {
        let side = across(&street.points);
        for i in 0..street.points.len() - 1 {
            let mid = (street.points[i] + street.points[i + 1]) * 0.5;
            if water_near(mid) > CANAL + 1.0 {
                continue;
            }
            let (long, along) = (street.points[i].distance(street.points[i + 1]) + 0.05, facing_flat(street.points[i + 1] - street.points[i]));
            let s = all.at(mid);
            s.of(Surface::Stone).block_at(Transform::from_translation(up(mid, -0.24)).with_rotation(along), Vec3::new(street.half * 2.0 + 0.5, 0.46, long), Vec3::new(0.27, 0.25, 0.24));
            for k in [-1.0, 1.0] {
                let p = mid + side[i] * k * (street.half + 0.12);
                s.of(Surface::Stone).block_at(Transform::from_translation(up(p, 0.42)).with_rotation(along), Vec3::new(0.30, 0.85, long), Vec3::new(0.29, 0.27, 0.26));
                s.block_at(Transform::from_translation(up(p, 0.88)).with_rotation(along), Vec3::new(0.40, 0.10, long), Vec3::splat(0.36));
                s.glow(1.4).block_at(Transform::from_translation(up(p - side[i] * k * 0.17, 0.16)).with_rotation(along), Vec3::new(0.03, 0.04, long), WARM);
                s.pool(up(p - side[i] * k * 0.6, 0.075), Vec3::Y, up(street.points[i + 1] - street.points[i], 0.0) * 0.6, 0.8, WARM * 0.16);
            }
        }
    }
}

// ---- Houses --------------------------------------------------------------------------------------------

/// What the houses of a quarter are made of: walls, their color, trim, roof, and the light of its signs.
fn style(quarter: u8, rng: &mut Rng) -> (Surface, Vec3, Vec3, Vec3, Vec3) {
    let v = Vec3::new;
    let own = HOMES[quarter as usize % 6].color();
    let (walls, trim, roof): ([(Surface, Vec3); 3], Vec3, Vec3) = match quarter % 6 {
        0 => ([(Surface::Brick, v(0.40, 0.21, 0.14)), (Surface::Sandstone, v(0.46, 0.36, 0.24)), (Surface::Plaster, v(0.48, 0.38, 0.27))], v(0.46, 0.42, 0.34), v(0.30, 0.15, 0.11)),
        1 => ([(Surface::Plaster, v(0.42, 0.46, 0.38)), (Surface::Planks, v(0.30, 0.36, 0.30)), (Surface::Chipped, v(0.50, 0.46, 0.34))], v(0.52, 0.50, 0.42), v(0.16, 0.24, 0.20)),
        2 => ([(Surface::Tiles, v(0.27, 0.36, 0.44)), (Surface::Plaster, v(0.44, 0.49, 0.54)), (Surface::Brick, v(0.29, 0.32, 0.38))], v(0.50, 0.54, 0.58), v(0.14, 0.19, 0.26)),
        3 => ([(Surface::Panel, v(0.28, 0.28, 0.35)), (Surface::Brick, v(0.30, 0.24, 0.26)), (Surface::Sheet, v(0.32, 0.30, 0.26))], v(0.42, 0.38, 0.26), v(0.15, 0.14, 0.18)),
        4 => ([(Surface::Corroded, v(0.40, 0.23, 0.15)), (Surface::Brick, v(0.36, 0.17, 0.13)), (Surface::Chipped, v(0.42, 0.29, 0.22))], v(0.36, 0.28, 0.23), v(0.18, 0.12, 0.11)),
        _ => ([(Surface::Stone, v(0.25, 0.22, 0.32)), (Surface::Chipped, v(0.28, 0.24, 0.34)), (Surface::Planks, v(0.21, 0.17, 0.22))], v(0.36, 0.32, 0.42), v(0.12, 0.10, 0.17)),
    };
    let (wall, ink) = walls[rng.below(3)];
    (wall, ink * rng.range(0.85, 1.2), trim * rng.range(0.85, 1.1), roof, own)
}

/// A window with its frame, sill and whoever is still awake behind it. Light that falls out of it
/// colors the wall around it.
fn window(s: &mut Sculpt, at: Transform, size: Vec2, trim: Vec3, neon: Vec3, fine: bool, rng: &mut Rng) {
    let lit = rng.chance(0.42);
    let b = |x: f32, y: f32, z: f32| at * Transform::from_xyz(x, y, z);
    s.plain();
    if fine {
        s.block_at(b(0.0, 0.0, 0.03), Vec3::new(size.x + 0.2, size.y + 0.2, 0.09), trim);
        s.block_at(b(0.0, -size.y * 0.5 - 0.12, 0.10), Vec3::new(size.x + 0.34, 0.09, 0.24), trim * 0.9);
    }
    if lit {
        let warm = [WARM, Vec3::new(1.0, 0.76, 0.48), Vec3::new(1.0, 0.70, 0.36), Vec3::new(0.55, 0.78, 1.0), neon.lerp(Vec3::ONE, 0.45)][rng.below(5)];
        let bright = rng.range(0.35, 0.95);
        s.glow(bright).block_at(b(0.0, 0.0, 0.05), Vec3::new(size.x, size.y, 0.08), warm);
        // A curtain, a plant, or somebody's shadow.
        match rng.below(4) {
            0 => { s.glow(bright * 0.45).block_at(b(-size.x * 0.3, 0.0, 0.055), Vec3::new(size.x * 0.4, size.y, 0.08), warm * Vec3::new(1.0, 0.7, 0.6)); }
            1 => { s.plain().ball(at.transform_point(Vec3::new(size.x * 0.2, -size.y * 0.32, 0.08)), Vec3::new(0.16, 0.2, 0.04), Vec3::new(0.03, 0.08, 0.03)); }
            2 if fine => { s.plain().ball(at.transform_point(Vec3::new(-size.x * 0.1, 0.0, 0.08)), Vec3::new(0.12, 0.14, 0.03), DARK).block_at(b(-size.x * 0.1, -size.y * 0.33, 0.08), Vec3::new(0.34, size.y * 0.35, 0.05), DARK); }
            _ => {}
        }
        s.pool(at.transform_point(Vec3::new(0.0, 0.0, 0.11)), at.rotation * Vec3::Z, at.rotation * Vec3::Y * size.y * 1.15, size.x * 1.2, warm * 0.10 * bright);
    } else {
        s.wet(Surface::Plain).block_at(b(0.0, 0.0, 0.05), Vec3::new(size.x, size.y, 0.07), Vec3::new(0.03, 0.045, 0.075));
    }
    if fine {
        s.plain().block_at(b(0.0, 0.0, 0.07), Vec3::new(0.05, size.y, 0.09), trim * 0.8).block_at(b(0.0, size.y * 0.12, 0.07), Vec3::new(size.x, 0.05, 0.09), trim * 0.8);
        if rng.chance(0.16) {
            // Flowers before it.
            s.of(Surface::Planks).block_at(b(0.0, -size.y * 0.5, 0.24), Vec3::new(size.x, 0.18, 0.2), Vec3::new(0.25, 0.14, 0.09));
            s.of(Surface::Foliage).ball(at.transform_point(Vec3::new(0.0, -size.y * 0.5 + 0.14, 0.25)), Vec3::new(size.x * 0.5, 0.15, 0.14), Vec3::new(0.12, 0.27, 0.09));
            for k in 0..3 {
                s.plain().gem(at.transform_point(Vec3::new((k as f32 - 1.0) * 0.3, -size.y * 0.5 + 0.26, 0.32)), Vec3::splat(0.05), [Vec3::new(0.9, 0.3, 0.3), Vec3::new(0.95, 0.75, 0.3), Vec3::new(0.8, 0.5, 0.9)][k]);
            }
        }
    }
}

const TRADES: [&str; 26] = ["NOODLES", "OIL BAR", "TOPS", "GEARS", "TEA", "HATS", "BAKERY", "BOLTS", "RADIO", "FISH", "SHOES", "HOTEL", "LAUNDRY", "BOOKS", "SPRINGS", "WAX", "KEYS", "SOUP", "CLOCKS", "PAWN", "DENTIST", "RECORDS", "FLOWERS", "LAMPS", "BUNS", "REPAIRS"];

fn house(s: &mut Sculpt, h: &House) {
    let mut rng = Rng::new(h.seed);
    let rng = &mut rng;
    let (wall, ink, trim, roof, neon) = style(h.quarter, rng);
    let place = Transform::from_translation(up(h.at, 0.0)).with_rotation(Quat::from_rotation_y(h.yaw));
    let small = h.half.min_element() < 2.0;
    let floors = (((h.tall - GROUND) / FLOOR).round() as i32).max(0);
    let tall = GROUND + floors as f32 * FLOOR;
    let (w, d) = (h.half.x, h.half.y);
    // Whether its front looks at a street, or only at other houses' backs.
    let foot = h.at + outward(Vec2::Y, h.yaw) * (d + 1.2);
    let street = CITY.paved(foot) < 0.4;
    // Some lean out over the street from the first floor on.
    let out = if street && rng.chance(0.35) && !small { 0.35 } else { 0.0 };
    s.of(wall).block_at(place * Transform::from_xyz(0.0, GROUND * 0.5, 0.0), Vec3::new(w * 2.0, GROUND, d * 2.0), ink * 0.86);
    if floors > 0 {
        s.block_at(place * Transform::from_xyz(0.0, (GROUND + tall) * 0.5, out * 0.5), Vec3::new(w * 2.0, tall - GROUND, d * 2.0 + out), ink);
    }
    s.of(Surface::Stone).block_at(place * Transform::from_xyz(0.0, 0.22, 0.0), Vec3::new(w * 2.0 + 0.1, 0.44, d * 2.0 + 0.1), trim * 0.5);
    s.plain().block_at(place * Transform::from_xyz(0.0, GROUND, out * 0.5), Vec3::new(w * 2.0 + 0.16, 0.16, d * 2.0 + out + 0.16), trim * 0.8);
    top(s, h, place, tall, out, roof, trim, small, rng);
    // ---- The four walls, the front with care.
    for side in 0..4 {
        let turned = Quat::from_rotation_y(side as f32 * PI * 0.5);
        let (wide, far) = if side % 2 == 0 { (w, d) } else { (d, w) };
        let front = side == 0;
        let normal = outward(inward(Vec2::Y, -(side as f32) * PI * 0.5), h.yaw);
        let look = place * Transform::from_rotation(turned);
        let seen = h.at + Vec2::new((look.rotation * Vec3::Z).x, (look.rotation * Vec3::Z).z) * (far + 0.9);
        let _ = normal;
        // (Not where the next house stands against it.)
        if CITY.houses.iter().any(|o| !std::ptr::eq(o, h) && o.at.distance(seen) < 9.0 && { let q = inward(seen - o.at, o.yaw).abs(); q.x < o.half.x && q.y < o.half.y && o.tall > h.tall * 0.8 }) {
            continue;
        }
        let shift = if front { out } else { 0.0 };
        let n = (((wide * 2.0 - 0.7) / 1.75) as i32).max(1);
        for row in 0..floors {
            for col in 0..n {
                if !front && rng.chance(0.45) {
                    continue;
                }
                let x = (col as f32 - (n - 1) as f32 * 0.5) * (wide * 2.0 - 0.5) / n as f32;
                let y = GROUND + 1.42 + row as f32 * FLOOR;
                window(s, look * Transform::from_xyz(x, y, far + shift), Vec2::new(0.92, 1.35), trim, neon, front, rng);
                if front && street && row < 3 && rng.chance(0.11) {
                    balcony(s, look * Transform::from_xyz(x, y - 0.95, far + shift), trim, rng);
                } else if rng.chance(0.06) {
                    let p = look * Transform::from_xyz(x + 0.2, y - 1.0, far + shift + 0.22);
                    s.of(Surface::Sheet).block_at(p, Vec3::new(0.75, 0.5, 0.4), Vec3::splat(0.32));
                    s.plain().block_at(p * Transform::from_xyz(-0.1, 0.0, 0.21), Vec3::new(0.4, 0.36, 0.02), DARK * 2.0);
                }
            }
            if front && !small {
                s.plain().block_at(look * Transform::from_xyz(0.0, GROUND + (row + 1) as f32 * FLOOR, far + shift), Vec3::new(wide * 2.0, 0.08, 0.10), trim * 0.7);
            }
        }
        // A pipe down the corner.
        if rng.chance(0.5) {
            let x = if rng.chance(0.5) { wide - 0.14 } else { 0.14 - wide };
            s.of(Surface::Corroded).rod(look.transform_point(Vec3::new(x, 0.2, far + 0.09)), look.transform_point(Vec3::new(x, GROUND, far + 0.09)), 0.06, 0.06, Vec3::new(0.24, 0.19, 0.16));
        }
        if rng.chance(0.13) {
            ivy(s, look * Transform::from_xyz(rng.range(-0.6, 0.6) * wide, 0.0, far), rng.range(1.6, 5.0).min(tall), rng);
        }
        if front {
            ground_floor(s, look, wide, far, street && !small, neon, trim, rng);
        } else if rng.chance(0.4) {
            back_door(s, look, wide, far, rng);
        }
    }
}

fn balcony(s: &mut Sculpt, at: Transform, trim: Vec3, rng: &mut Rng) {
    s.of(Surface::Concrete).block_at(at * Transform::from_xyz(0.0, 0.0, 0.5), Vec3::new(1.7, 0.12, 1.0), trim * 0.6);
    s.of(Surface::Grime);
    for (x, z, wide, deep) in [(0.0, 0.98, 1.7, 0.04), (-0.84, 0.5, 0.04, 1.0), (0.84, 0.5, 0.04, 1.0)] {
        s.block_at(at * Transform::from_xyz(x, 0.85, z), Vec3::new(wide, 0.05, deep), Vec3::splat(0.12));
        for k in 0..6 {
            let t = k as f32 / 5.0 - 0.5;
            let p = at.transform_point(Vec3::new(x + t * (wide - 0.04), 0.0, z + t * (deep - 0.04)));
            s.rod(p, p + Vec3::Y * 0.85, 0.014, 0.014, Vec3::splat(0.12));
        }
    }
    if rng.chance(0.6) {
        s.of(Surface::Planks).block_at(at * Transform::from_xyz(-0.5, 0.2, 0.7), Vec3::new(0.35, 0.35, 0.35), Vec3::new(0.35, 0.18, 0.11));
        s.of(Surface::Foliage).ball(at.transform_point(Vec3::new(-0.5, 0.65, 0.7)), Vec3::new(0.32, 0.38, 0.32), Vec3::new(0.11, 0.28, 0.10));
    }
}

fn ivy(s: &mut Sculpt, at: Transform, high: f32, rng: &mut Rng) {
    s.of(Surface::Foliage);
    let mut y = 0.2;
    while y < high {
        let wide = (1.0 - y / high) * 0.9 + 0.25;
        for _ in 0..3 {
            s.ball(at.transform_point(Vec3::new(rng.range(-wide, wide), y + rng.range(-0.2, 0.2), 0.02)), Vec3::new(rng.range(0.25, 0.5), rng.range(0.25, 0.45), 0.12), Vec3::new(0.09, 0.22, 0.08) * rng.range(0.7, 1.3));
        }
        y += 0.4;
    }
}

#[allow(clippy::too_many_arguments)]
fn top(s: &mut Sculpt, h: &House, place: Transform, tall: f32, out: f32, roof: Vec3, trim: Vec3, small: bool, rng: &mut Rng) {
    let (w, d) = (h.half.x, h.half.y + out * 0.5);
    let mid = place * Transform::from_xyz(0.0, tall, out * 0.5);
    let pitched = rng.chance(match h.quarter { 0 | 1 | 5 => 0.75, 3 => 0.15, _ => 0.45 });
    if pitched {
        // A ridge along the street or across it.
        let along = rng.chance(0.6);
        let (half, long) = if along { (d + 0.3, w + 0.2) } else { (w + 0.3, d + 0.2) };
        let high = half * rng.range(0.55, 0.95);
        let base = if along { mid } else { mid * Transform::from_rotation(Quat::from_rotation_y(PI * 0.5)) };
        let p = |x: f32, y: f32, z: f32| base.transform_point(Vec3::new(x, y, z));
        s.of(Surface::Tiles);
        for k in [-1.0, 1.0] {
            s.plate(&[p(-long, -0.05, k * half), p(long, -0.05, k * half), p(long, high, 0.0), p(-long, high, 0.0)], roof);
        }
        s.of(Surface::Plaster);
        for k in [-1.0, 1.0] {
            s.plate(&[p(k * (long - 0.22), 0.0, -half + 0.25), p(k * (long - 0.22), 0.0, half - 0.25), p(k * (long - 0.22), high - 0.2, 0.0)], trim * 0.62);
        }
        s.plain().block_at(base * Transform::from_xyz(0.0, high, 0.0), Vec3::new(long * 2.0, 0.12, 0.16), roof * 0.6);
        if rng.chance(0.6) && !small {
            // A chimney, and a window in the roof.
            let x = rng.range(-0.6, 0.6) * long;
            s.of(Surface::Brick).block_at(base * Transform::from_xyz(x, high * 0.8, half * 0.35), Vec3::new(0.6, high * 0.9 + 0.8, 0.6), Vec3::new(0.32, 0.17, 0.12));
            s.plain().block_at(base * Transform::from_xyz(x, high * 1.25 + 0.42, half * 0.35), Vec3::new(0.72, 0.1, 0.72), Vec3::splat(0.12));
            let x = -x;
            let y = high * 0.38;
            s.of(Surface::Plaster).block_at(base * Transform::from_xyz(x, y, half * 0.52), Vec3::new(1.3, 1.2, half * 0.5), trim * 0.6);
            s.glow(0.7).block_at(base * Transform::from_xyz(x, y, half * 0.78), Vec3::new(0.7, 0.75, 0.05), WARM);
        }
        return;
    }
    // Flat, with an edge, and what people put up there.
    s.of(Surface::Concrete).block_at(mid * Transform::from_xyz(0.0, 0.03, 0.0), Vec3::new(w * 2.0, 0.08, d * 2.0), Vec3::splat(0.16));
    s.plain();
    for (x, z, sx, sz) in [(0.0, d, w * 2.0 + 0.24, 0.24), (0.0, -d, w * 2.0 + 0.24, 0.24), (w, 0.0, 0.24, d * 2.0), (-w, 0.0, 0.24, d * 2.0)] {
        s.block_at(mid * Transform::from_xyz(x, 0.22, z), Vec3::new(sx, 0.5, sz), trim * 0.72);
    }
    if small {
        return;
    }
    match rng.below(6) {
        0 => {
            // A tank on legs.
            let c = mid * Transform::from_xyz(rng.range(-0.3, 0.3) * w, 0.0, rng.range(-0.3, 0.3) * d);
            for (_, a) in around(4) {
                s.of(Surface::Corroded).rod(c.transform_point(a * 0.8), c.transform_point(a * 0.7 + Vec3::Y * 1.5), 0.06, 0.06, Vec3::splat(0.2));
            }
            s.of(Surface::Planks).rod(c.transform_point(Vec3::Y * 1.5), c.transform_point(Vec3::Y * 3.3), 1.05, 1.0, Vec3::new(0.30, 0.19, 0.12));
            s.of(Surface::Corroded).rod(c.transform_point(Vec3::Y * 3.3), c.transform_point(Vec3::Y * 4.0), 1.12, 0.05, Vec3::new(0.24, 0.16, 0.13));
        }
        1 | 2 => {
            // A garden with lights.
            for _ in 0..7 {
                let p = Vec3::new(rng.range(-0.8, 0.8) * w, 0.35, rng.range(-0.8, 0.8) * d);
                s.of(Surface::Foliage).ball(mid.transform_point(p), Vec3::splat(rng.range(0.3, 0.7)), Vec3::new(0.10, 0.26, 0.09) * rng.range(0.7, 1.4));
            }
            for k in 0..7 {
                let t = k as f32 / 6.0 * 2.0 - 1.0;
                s.glow(2.4).ball(mid.transform_point(Vec3::new(t * w * 0.9, 1.9 - (1.0 - t * t) * 0.5, d * 0.7)), Vec3::splat(0.06), WARM);
            }
            for x in [-0.9, 0.9] {
                s.of(Surface::Grime).rod(mid.transform_point(Vec3::new(x * w, 0.0, d * 0.7)), mid.transform_point(Vec3::new(x * w, 2.0, d * 0.7)), 0.03, 0.03, Vec3::splat(0.12));
            }
        }
        3 => {
            let foot = mid.transform_point(Vec3::new(w * 0.4, 0.0, -d * 0.3));
            s.of(Surface::Grime).rod(foot, foot + Vec3::Y * 4.2, 0.05, 0.02, Vec3::splat(0.2));
            for k in 1..4 {
                s.block_at(Transform::from_translation(foot + Vec3::Y * (2.2 + k as f32 * 0.5)).with_rotation(mid.rotation), Vec3::new(1.5 - k as f32 * 0.3, 0.03, 0.03), Vec3::splat(0.2));
            }
            s.glow(3.0).ball(foot + Vec3::Y * 4.25, Vec3::splat(0.08), Vec3::new(1.0, 0.1, 0.06));
        }
        _ => {
            for _ in 0..2 {
                let c = mid * Transform::from_xyz(rng.range(-0.5, 0.5) * w, 0.5, rng.range(-0.5, 0.5) * d);
                s.of(Surface::Sheet).block_at(c, Vec3::new(1.3, 0.95, 1.0), Vec3::splat(0.26));
                s.plain().rod(c.transform_point(Vec3::Y * 0.47), c.transform_point(Vec3::Y * 0.52), 0.36, 0.36, DARK * 1.6);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn ground_floor(s: &mut Sculpt, look: Transform, wide: f32, far: f32, street: bool, neon: Vec3, trim: Vec3, rng: &mut Rng) {
    let normal = look.rotation * Vec3::Z;
    let b = |x: f32, y: f32, z: f32| look * Transform::from_xyz(x, y, far + z);
    let p = |x: f32, y: f32, z: f32| look.transform_point(Vec3::new(x, y, far + z));
    let trade = street && wide > 2.4 && rng.chance(0.62);
    let door = if trade { if rng.chance(0.5) { wide - 0.95 } else { 0.95 - wide } } else { rng.range(-0.5, 0.5) * (wide - 0.8) };
    // The door, a step, and a lamp over it.
    s.plain().block_at(b(door, 1.15, 0.03), Vec3::new(1.25, 2.3, 0.10), trim * 0.75);
    s.of(Surface::Planks).block_at(b(door, 1.08, 0.06), Vec3::new(1.0, 2.1, 0.09), [Vec3::new(0.30, 0.13, 0.09), Vec3::new(0.10, 0.20, 0.23), Vec3::new(0.14, 0.22, 0.12), Vec3::new(0.28, 0.22, 0.10)][rng.below(4)]);
    s.of(Surface::Stone).block_at(b(door, 0.10, 0.35), Vec3::new(1.4, 0.16, 0.6), Vec3::splat(0.3));
    s.glow(2.2).ball(p(door, 2.62, 0.18), Vec3::new(0.10, 0.12, 0.10), WARM);
    s.pool(p(door, 0.13, 0.9), Vec3::Y, normal * 1.6, 1.4, WARM * 0.20);
    s.pool(p(door, 2.3, 0.12), normal, Vec3::Y * 1.5, 1.2, WARM * 0.16);
    if !trade {
        for x in [-0.62, 0.62] {
            let x = x * wide;
            if (x - door).abs() > 1.3 && wide > 1.7 {
                window(s, look * Transform::from_xyz(x, 1.7, far), Vec2::new(0.95, 1.2), trim, neon, true, rng);
            }
        }
        if rng.chance(0.35) {
            poster(s, b(door + if door > 0.0 { -1.1 } else { 1.1 }, 1.6, 0.05), rng);
        }
        return;
    }
    // Somebody sells something here.
    let x = -door.signum() * 0.62;
    let w = wide * 2.0 - 2.4;
    let warm = [WARM, Vec3::new(1.0, 0.78, 0.5), Vec3::new(0.75, 0.9, 1.0)][rng.below(3)];
    let ink = neon.lerp([Vec3::new(1.0, 0.3, 0.35), Vec3::new(0.3, 0.8, 1.0), Vec3::new(1.0, 0.75, 0.25), Vec3::new(0.6, 1.0, 0.5)][rng.below(4)], 0.55);
    s.plain().block_at(b(x, 1.45, 0.02), Vec3::new(w + 0.25, 2.15, 0.12), trim * 0.6);
    s.glow(0.55).block_at(b(x, 1.5, 0.05), Vec3::new(w, 1.85, 0.12), warm);
    // Its shelves, as shadows in the light.
    for k in 0..(w / 0.55) as i32 {
        let q = x - w * 0.5 + 0.3 + k as f32 * 0.55;
        let high = rng.range(0.2, 0.6);
        s.plain().block_at(b(q, 0.62 + high * 0.5, 0.10), Vec3::new(rng.range(0.2, 0.42), high, 0.06), ink * rng.range(0.05, 0.4) + 0.02);
        if rng.chance(0.6) {
            s.block_at(b(q, 1.62 + high * 0.3, 0.10), Vec3::new(rng.range(0.15, 0.36), high * 0.6, 0.06), warm * rng.range(0.05, 0.3));
        }
    }
    s.plain().block_at(b(x, 1.55, 0.11), Vec3::new(w, 0.05, 0.08), DARK);
    for k in 0..=(w / 1.4) as i32 {
        s.block_at(b(x - w * 0.5 + k as f32 * w / ((w / 1.4) as i32).max(1) as f32, 1.5, 0.11), Vec3::new(0.07, 1.9, 0.08), trim * 0.7);
    }
    // An awning, striped.
    let stripes = ((w + 0.4) / 0.5) as i32;
    for k in 0..stripes {
        let q = x - (w + 0.4) * 0.5 + (k as f32 + 0.5) * (w + 0.4) / stripes as f32;
        s.of(Surface::Fabric).block_at(b(q, 2.62, 0.55).mul_transform(Transform::from_rotation(Quat::from_rotation_x(0.42))), Vec3::new((w + 0.4) / stripes as f32, 0.04, 1.15), if k % 2 == 0 { ink * 0.45 } else { Vec3::new(0.62, 0.58, 0.50) });
    }
    s.pool(p(x, 0.13, 1.0), Vec3::Y, look.rotation * Vec3::X * (w * 0.62), 2.1, warm * 0.34);
    s.glow(1.9);
    let words = TRADES[rng.below(TRADES.len())];
    let tall = (w / words.len() as f32 * 1.05).clamp(0.32, 0.62);
    sign(s, words, b(x, GROUND - 0.12, 0.20), tall, 0.028, ink);
    s.pool(p(x, GROUND - 0.12, 0.14), normal, look.rotation * Vec3::X * (w * 0.7), 1.1, ink * 0.22);
    s.pool(p(x, 0.14, 1.9), Vec3::Y, look.rotation * Vec3::X * (w * 0.6), 1.6, ink * 0.14);
    // A sign that sticks out into the street.
    if rng.chance(0.45) {
        let q = b(-x.signum() * (wide - 0.35), GROUND + 1.1, 0.62);
        s.of(Surface::Grime).block_at(q, Vec3::new(0.10, 1.5, 0.75), Vec3::splat(0.08));
        s.glow(1.7).block_at(q, Vec3::new(0.13, 1.3, 0.05), ink).block_at(q * Transform::from_xyz(0.0, 0.35, 0.0), Vec3::new(0.13, 0.05, 0.55), ink).block_at(q * Transform::from_xyz(0.0, -0.35, 0.0), Vec3::new(0.13, 0.05, 0.55), ink);
    }
}

fn poster(s: &mut Sculpt, at: Transform, rng: &mut Rng) {
    let ink = [Vec3::new(0.7, 0.25, 0.15), Vec3::new(0.15, 0.4, 0.55), Vec3::new(0.65, 0.5, 0.15)][rng.below(3)];
    s.of(Surface::Paper).block_at(at, Vec3::new(0.62, 0.86, 0.02), Vec3::new(0.62, 0.58, 0.48));
    s.plain().block_at(at * Transform::from_xyz(0.0, 0.1, 0.012), Vec3::new(0.5, 0.48, 0.01), ink);
    s.ring(at.transform_point(Vec3::new(0.0, 0.1, 0.02)), at.rotation * Vec3::Z, 0.15, 0.03, Vec3::new(0.85, 0.8, 0.65));
}

fn back_door(s: &mut Sculpt, look: Transform, wide: f32, far: f32, rng: &mut Rng) {
    let x = rng.range(-0.6, 0.6) * (wide - 0.6).max(0.0);
    let b = |x: f32, y: f32, z: f32| look * Transform::from_xyz(x, y, far + z);
    s.of(Surface::Corroded).block_at(b(x, 1.0, 0.03), Vec3::new(0.95, 2.0, 0.08), Vec3::new(0.24, 0.22, 0.20));
    s.glow(1.4).block_at(b(x, 2.2, 0.10), Vec3::new(0.3, 0.10, 0.12), Vec3::new(1.0, 0.8, 0.5));
    s.pool(look.transform_point(Vec3::new(x, 0.09, far + 0.8)), Vec3::Y, look.rotation * Vec3::Z * 1.3, 1.1, WARM * 0.16);
    if rng.chance(0.4) {
        poster(s, b(x + 0.95, 1.5, 0.03), rng);
    }
}

fn shop(s: &mut Sculpt, h: &House, kind: Shop) {
    let place = Transform::from_translation(up(h.at, 0.0)).with_rotation(Quat::from_rotation_y(h.yaw));
    let (w, d, tall, ink) = (h.half.x, h.half.y, h.tall, kind.color());
    let mut rng = Rng::new(h.seed);
    let b = |x: f32, y: f32, z: f32| place * Transform::from_xyz(x, y, d + z);
    let p = |x: f32, y: f32, z: f32| place.transform_point(Vec3::new(x, y, d + z));
    let x_way = place.rotation * Vec3::X;
    let cafe = kind == Shop::Cafe;
    let (wall, tint) = if cafe { (Surface::Brick, Vec3::new(0.38, 0.20, 0.13)) } else { (Surface::Panel, Vec3::splat(0.17) + ink * 0.05) };
    s.of(wall).block_at(place * Transform::from_xyz(0.0, tall * 0.5, 0.0), Vec3::new(w * 2.0, tall, d * 2.0), tint);
    s.plain().block_at(place * Transform::from_xyz(0.0, tall + 0.1, 0.0), Vec3::new(w * 2.0 + 0.4, 0.3, d * 2.0 + 0.4), DARK * 2.0);
    // A front of glass, and the door in it.
    let warm = if cafe { WARM } else { ink.lerp(Vec3::ONE, 0.45) };
    for k in [-1.0, 1.0] {
        let (x, wide) = (k * (w * 0.5 + 0.45), w - 1.5);
        s.plain().block_at(b(x, 1.6, 0.02), Vec3::new(wide + 0.24, 2.7, 0.14), DARK * 1.6);
        s.glow(0.62).block_at(b(x, 1.6, 0.05), Vec3::new(wide, 2.45, 0.14), warm);
        for n in 0..3 {
            s.plain().block_at(b(x + (n as f32 - 1.0) * wide * 0.5, 1.6, 0.13), Vec3::new(0.07, 2.45, 0.06), DARK);
        }
        for n in 0..(wide / 0.7) as i32 {
            let q = x - wide * 0.5 + 0.4 + n as f32 * 0.7;
            if cafe {
                // Cups on a shelf, heads over tables.
                s.plain().rod(p(q, 1.95, 0.16), p(q, 2.12, 0.16), 0.05, 0.07, Vec3::new(0.7, 0.66, 0.6));
                s.ball(p(q, 1.05, 0.14), Vec3::new(0.15, 0.17, 0.03), DARK * 1.5).block_at(b(q, 0.68, 0.14), Vec3::new(0.4, 0.42, 0.03), DARK * 1.5);
            } else {
                s.of(Surface::Enamel).ball(p(q, 1.1, 0.24), Vec3::new(0.25, 0.11, 0.2), ink * 0.45 + 0.08);
                s.wet(Surface::Plain).rod(p(q, 0.9, 0.24), p(q, 1.1, 0.24), 0.03, 0.12, Vec3::splat(0.5));
                s.plain().block_at(b(q, 1.9, 0.16), Vec3::new(0.36, 0.5, 0.05), ink * rng.range(0.1, 0.5));
            }
        }
        s.pool(p(x, 0.14, 1.5), Vec3::Y, x_way * (wide * 0.75), 2.8, warm * 0.42);
    }
    s.plain().block_at(b(0.0, 1.45, 0.02), Vec3::new(1.9, 2.9, 0.14), DARK * 1.4);
    s.glow(0.9).block_at(b(0.0, 1.4, 0.06), Vec3::new(1.5, 2.6, 0.12), Vec3::new(1.0, 0.76, 0.48));
    s.pool(p(0.0, 0.15, 1.4), Vec3::Y, place.rotation * Vec3::Z * 3.0, 1.8, Vec3::new(1.0, 0.76, 0.48) * 0.4);
    for k in 0..(w * 2.0 / 0.6) as i32 {
        let q = -w + (k as f32 + 0.5) * 0.6;
        s.of(Surface::Fabric).block_at(b(q, 3.2, 0.7).mul_transform(Transform::from_rotation(Quat::from_rotation_x(0.35))), Vec3::new(0.6, 0.05, 1.5), if k % 2 == 0 { ink * 0.5 } else { Vec3::new(0.62, 0.58, 0.5) });
    }
    s.glow(2.2);
    sign(s, kind.name(), b(0.0, 4.35, 0.2), if cafe { 0.92 } else { 1.0 }, 0.05, ink);
    s.pool(p(0.0, 4.35, 0.12), place.rotation * Vec3::Z, x_way * w * 1.15, 2.0, ink * 0.30);
    s.pool(p(0.0, 0.16, 3.0), Vec3::Y, x_way * w, 2.6, ink * 0.16);
    s.glow(1.5).block_at(b(0.0, tall - 0.3, 0.07), Vec3::new(w * 2.0, 0.07, 0.07), ink);
    if cafe {
        for k in 0..4 {
            window(s, place * Transform::from_xyz((k as f32 - 1.5) * 1.9, 6.6, d), Vec2::new(1.0, 1.4), Vec3::new(0.5, 0.44, 0.36), ink, true, &mut rng);
        }
        // Lights over the tables, from the wall to two poles, and a cup of light on the roof.
        for k in [-1.0, 1.0] {
            let pole = p(k * (w + 0.6), 0.0, 4.4);
            s.of(Surface::Grime).rod(pole, pole + Vec3::Y * 3.1, 0.045, 0.04, Vec3::splat(0.12));
            for n in 0..=9 {
                let t = n as f32 / 9.0;
                let q = p(k * w * 0.9, 3.7, 0.1).lerp(pole + Vec3::Y * 3.1, t) - Vec3::Y * (t * (1.0 - t)) * 1.4;
                s.glow(2.6).ball(q, Vec3::splat(0.055), WARM);
            }
            s.pool(p(k * 3.2, 0.15, 2.3), Vec3::Y, x_way * 2.8, 2.4, WARM * 0.34);
        }
        let c = place.transform_point(Vec3::new(0.0, tall + 0.3, d - 1.2));
        s.glow(1.6).rod(c, c + Vec3::Y * 1.3, 0.62, 0.85, Vec3::new(1.0, 0.72, 0.45)).ring(c + x_way * 1.0 + Vec3::Y * 0.7, place.rotation * Vec3::Z, 0.36, 0.08, Vec3::new(1.0, 0.72, 0.45));
    } else {
        // What it is about, turning on the roof in thought.
        let c = place.transform_point(Vec3::new(0.0, tall + 1.2, d - 1.5));
        s.glow(1.5).ring(c, place.rotation * Vec3::Z, 0.95, 0.07, ink).gem(c, Vec3::new(0.34, 0.6, 0.34), ink);
    }
}

fn tower(s: &mut Sculpt, h: &House) {
    let place = Transform::from_translation(up(h.at, 0.0)).with_rotation(Quat::from_rotation_y(h.yaw));
    let (w, d, tall) = (h.half.x, h.half.y, h.tall);
    let ice = Vec3::new(0.30, 0.85, 1.0);
    let mut rng = Rng::new(3);
    // Three glass boxes on top of each other, each a little turned away from the last.
    for (k, (from, to, size)) in [(0.0, 0.42, 1.0), (0.42, 0.76, 0.84), (0.76, 1.0, 0.66)].into_iter().enumerate() {
        let (y0, y1) = (from * tall, to * tall);
        s.wet(Surface::Panel).block_at(place * Transform::from_xyz(0.0, (y0 + y1) * 0.5, 0.0), Vec3::new(w * 2.0 * size, y1 - y0, d * 2.0 * size), Vec3::new(0.055, 0.085, 0.11));
        for side in 0..4 {
            let look = place * Transform::from_rotation(Quat::from_rotation_y(side as f32 * PI * 0.5));
            let (wide, far) = if side % 2 == 0 { (w * size, d * size) } else { (d * size, w * size) };
            let mut y = y0 + if k == 0 { 5.6 } else { 1.2 };
            while y < y1 - 0.6 {
                let mut x = -wide + 0.7;
                while x < wide - 0.4 {
                    let long = rng.range(0.6, 2.6).min(wide - 0.3 - x);
                    if rng.chance(0.55) {
                        let ink = if rng.chance(0.8) { Vec3::new(0.75, 0.93, 1.0) } else { WARM };
                        s.glow(rng.range(0.25, 0.8)).block_at(look * Transform::from_xyz(x + long * 0.5, y, far), Vec3::new(long, 0.7, 0.05), ink);
                    }
                    x += long + 0.25;
                }
                y += 1.55;
            }
            for x in [-1.0, 1.0] {
                s.glow(1.6).block_at(look * Transform::from_xyz(x * (wide - 0.06), (y0 + y1) * 0.5, far), Vec3::new(0.09, y1 - y0, 0.09), ice);
            }
        }
        s.glow(1.4).block_at(place * Transform::from_xyz(0.0, y1, 0.0), Vec3::new(w * 2.0 * size + 0.3, 0.14, d * 2.0 * size + 0.3), ice);
    }
    let b = |x: f32, y: f32, z: f32| place * Transform::from_xyz(x, y, d + z);
    s.glow(0.9).block_at(b(0.0, 2.3, 0.05), Vec3::new(9.0, 4.2, 0.1), Vec3::new(0.75, 0.93, 1.0));
    for k in -3..=3 {
        s.plain().block_at(b(k as f32 * 1.3, 2.3, 0.12), Vec3::new(0.09, 4.2, 0.08), DARK);
    }
    s.of(Surface::Panel).block_at(b(0.0, 4.75, 1.5), Vec3::new(10.5, 0.3, 3.2), Vec3::splat(0.12));
    s.glow(2.0);
    sign(s, "OVERWIND", b(0.0, 5.7, 0.3), 1.15, 0.06, ice);
    sign(s, "OVERWIND", place * Transform::from_xyz(0.0, tall * 0.70, d * 0.84 + 0.25), 2.0, 0.12, ice);
    let normal = place.rotation * Vec3::Z;
    s.pool(b(0.0, 0.15, 3.2).translation, Vec3::Y, normal * 5.5, 7.5, ice * 0.34);
    s.pool(b(0.0, 5.7, 0.14).translation, normal, place.rotation * Vec3::X * 7.0, 2.6, ice * 0.25);
    // Its crown: a ring that thinks it is a top.
    let c = place.transform_point(Vec3::Y * (tall + 2.6));
    s.glow(1.9).ring(c, Vec3::new(0.15, 1.0, 0.1), 4.6, 0.18, ice).ring(c, Vec3::new(-0.1, 1.0, 0.0), 3.4, 0.08, ice);
    s.of(Surface::Sheet).rod(place.transform_point(Vec3::Y * tall), c + Vec3::Y * 4.0, 0.5, 0.06, Vec3::splat(0.25));
    s.glow(3.0).ball(c + Vec3::Y * 4.1, Vec3::splat(0.2), Vec3::new(1.0, 0.1, 0.06));
}

// ---- Small things ------------------------------------------------------------------------------------------

fn lamp(s: &mut Sculpt, at: Vec2, arm: Vec2, hidden: bool) {
    let ink = if hidden { GREEN } else { WARM };
    if hidden {
        // A lantern on a bracket, low.
        let head = up(at + arm * 0.35, 2.5);
        s.of(Surface::Grime).rod(up(at, 0.0), up(at, 2.7), 0.035, 0.035, Vec3::splat(0.10)).rod(up(at, 2.7), head + Vec3::Y * 0.15, 0.025, 0.025, Vec3::splat(0.10));
        s.glow(2.2).ball(head, Vec3::new(0.12, 0.17, 0.12), ink);
        s.pool(up(at + arm * 0.8, 0.09), Vec3::Y, Vec3::X * 2.6, 2.6, ink * 0.30);
        return;
    }
    let head = up(at + arm * 1.3, 4.35);
    s.of(Surface::Grime).rod(up(at, 0.0), up(at, 0.7), 0.13, 0.09, Vec3::splat(0.12)).rod(up(at, 0.7), up(at, 4.3), 0.07, 0.05, Vec3::splat(0.12));
    s.rod(up(at, 4.3), up(at + arm * 0.6, 4.75), 0.04, 0.04, Vec3::splat(0.12)).rod(up(at + arm * 0.6, 4.75), head + Vec3::Y * 0.22, 0.04, 0.035, Vec3::splat(0.12));
    s.plain().rod(head + Vec3::Y * 0.04, head + Vec3::Y * 0.26, 0.34, 0.06, DARK);
    s.glow(3.4).ball(head, Vec3::new(0.19, 0.13, 0.19), ink);
    s.shaft(head, up(at + arm * 1.4, 0.1), 0.18, 2.5, ink * 0.055);
    s.pool(up(at + arm * 1.5, 0.125), Vec3::Y, Vec3::X * 5.2, 5.2, ink * 0.42);
}

fn tree(s: &mut Sculpt, p: Vec3, size: f32, n: usize, rng: &mut Rng) {
    let bend = Vec3::new(rng.range(-0.3, 0.3), 0.0, rng.range(-0.3, 0.3)) * size;
    let fork = p + Vec3::Y * 2.0 * size + bend;
    s.of(Surface::Planks).rod(p, fork, 0.22 * size, 0.13 * size, Vec3::new(0.20, 0.135, 0.09));
    let ink = [Vec3::new(0.13, 0.27, 0.10), Vec3::new(0.42, 0.20, 0.07), Vec3::new(0.17, 0.29, 0.12), Vec3::new(0.46, 0.18, 0.22)][n % 4];
    for k in 0..5 {
        let a = k as f32 * TAU / 5.0 + n as f32;
        let tip = fork + Vec3::new(a.sin() * 0.95, 0.9 + (k % 2) as f32 * 0.5, a.cos() * 0.95) * size;
        s.of(Surface::Planks).rod(fork, tip, 0.08 * size, 0.03 * size, Vec3::new(0.20, 0.135, 0.09));
        s.of(Surface::Foliage);
        for _ in 0..4 {
            let off = Vec3::new(rng.range(-0.6, 0.6), rng.range(-0.25, 0.55), rng.range(-0.6, 0.6)) * size;
            s.ball(tip + off, Vec3::new(rng.range(0.4, 0.7), rng.range(0.3, 0.5), rng.range(0.4, 0.7)) * size, ink * rng.range(0.65, 1.35));
        }
    }
    // A chain of lights through some of them.
    if n.is_multiple_of(3) {
        for k in 0..12 {
            let a = k as f32 * 0.9;
            s.glow(2.6).ball(fork + Vec3::new(a.sin() * 1.35, 0.5 + k as f32 * 0.09, a.cos() * 1.35) * size, Vec3::splat(0.045), WARM);
        }
        s.pool(p + Vec3::Y * 0.09, Vec3::Y, Vec3::X * 3.0, 3.0, WARM * 0.16);
    }
}

fn prop(s: &mut Sculpt, what: Prop, at: Transform, rng: &mut Rng) {
    let b = |x: f32, y: f32, z: f32| at * Transform::from_xyz(x, y, z);
    let p = |x: f32, y: f32, z: f32| at.transform_point(Vec3::new(x, y, z));
    let iron = Vec3::splat(0.13);
    match what {
        Prop::Bench => {
            s.of(Surface::Planks);
            for z in [-0.18, 0.0, 0.18] {
                s.block_at(b(0.0, 0.46, z), Vec3::new(1.75, 0.05, 0.14), Vec3::new(0.38, 0.22, 0.12));
            }
            s.block_at(b(0.0, 0.78, -0.27), Vec3::new(1.75, 0.16, 0.05), Vec3::new(0.38, 0.22, 0.12));
            s.of(Surface::Grime);
            for x in [-0.7, 0.7] {
                s.block_at(b(x, 0.22, 0.0), Vec3::new(0.06, 0.45, 0.45), iron).block_at(b(x, 0.62, -0.28), Vec3::new(0.06, 0.5, 0.05), iron);
            }
        }
        Prop::Planter => {
            s.of(Surface::Concrete).block_at(b(0.0, 0.28, 0.0), Vec3::new(1.5, 0.56, 0.8), Vec3::splat(0.3));
            s.of(Surface::Foliage);
            for k in 0..6 {
                s.ball(p((k as f32 - 2.5) * 0.24, 0.68 + (k % 2) as f32 * 0.12, rng.range(-0.15, 0.15)), Vec3::splat(rng.range(0.22, 0.36)), Vec3::new(0.11, 0.27, 0.09) * rng.range(0.7, 1.4));
            }
            for _ in 0..5 {
                s.plain().gem(p(rng.range(-0.6, 0.6), 0.98, rng.range(-0.25, 0.25)), Vec3::splat(0.055), [Vec3::new(0.9, 0.35, 0.3), Vec3::new(0.95, 0.8, 0.35), Vec3::new(0.75, 0.5, 0.95)][rng.below(3)]);
            }
        }
        Prop::Vending => {
            let ink = [Vec3::new(1.0, 0.25, 0.3), Vec3::new(0.25, 0.65, 1.0), Vec3::new(0.4, 0.9, 0.5)][rng.below(3)];
            s.of(Surface::Enamel).block_at(b(0.0, 1.0, 0.0), Vec3::new(1.0, 1.95, 0.75), ink * 0.35);
            s.glow(0.8).block_at(b(-0.12, 1.25, 0.37), Vec3::new(0.64, 1.1, 0.03), ink.lerp(Vec3::ONE, 0.6));
            for k in 0..12 {
                s.plain().rod(p(-0.36 + (k % 4) as f32 * 0.16, 0.85 + (k / 4) as f32 * 0.36, 0.40), p(-0.36 + (k % 4) as f32 * 0.16, 1.05 + (k / 4) as f32 * 0.36, 0.40), 0.05, 0.05, [ink, Vec3::new(0.8, 0.6, 0.2), Vec3::splat(0.6)][k % 3] * 0.6);
            }
            s.pool(p(0.0, 0.09, 1.1), Vec3::Y, at.rotation * Vec3::Z * 1.7, 1.3, ink.lerp(Vec3::ONE, 0.4) * 0.34);
        }
        Prop::Boxes => {
            s.of(Surface::Planks);
            for (x, y, z, k) in [(-0.35, 0.3, 0.0, 0.6), (0.4, 0.25, 0.05, 0.5), (-0.25, 0.82, 0.0, 0.44)] {
                s.block_at(b(x, y, z).mul_transform(Transform::from_rotation(Quat::from_rotation_y(rng.range(-0.3, 0.3)))), Vec3::splat(k), Vec3::new(0.40, 0.26, 0.14) * rng.range(0.8, 1.2));
            }
        }
        Prop::Scooter => {
            let ink = [Vec3::new(0.65, 0.16, 0.12), Vec3::new(0.12, 0.38, 0.45), Vec3::new(0.62, 0.55, 0.4), Vec3::new(0.2, 0.42, 0.2)][rng.below(4)];
            for z in [-0.55, 0.55] {
                s.plain().ring(p(0.0, 0.24, z), at.rotation * Vec3::X, 0.19, 0.075, DARK);
            }
            s.of(Surface::Enamel).ball(p(0.0, 0.52, -0.42), Vec3::new(0.18, 0.24, 0.38), ink).block_at(b(0.0, 0.28, 0.1), Vec3::new(0.3, 0.07, 0.6), ink);
            s.block_at(b(0.0, 0.62, 0.42).mul_transform(Transform::from_rotation(Quat::from_rotation_x(-0.25))), Vec3::new(0.34, 0.7, 0.07), ink);
            s.plain().block_at(b(0.0, 0.78, -0.35), Vec3::new(0.24, 0.09, 0.62), DARK * 2.0).block_at(b(0.0, 1.02, 0.36), Vec3::new(0.56, 0.05, 0.05), iron);
            s.glow(1.4).ball(p(0.0, 0.86, 0.50), Vec3::splat(0.065), Vec3::new(1.0, 0.9, 0.7));
        }
        Prop::Bins => {
            for (x, ink) in [(-0.36, Vec3::new(0.12, 0.26, 0.16)), (0.36, Vec3::new(0.2, 0.2, 0.24))] {
                s.of(Surface::Grime).block_at(b(x, 0.5, 0.0), Vec3::new(0.62, 1.0, 0.62), ink);
                s.block_at(b(x, 1.03, 0.0).mul_transform(Transform::from_rotation(Quat::from_rotation_x(0.08))), Vec3::new(0.68, 0.07, 0.7), ink * 0.8);
            }
        }
        Prop::Stall => {
            let ink = [Vec3::new(0.75, 0.2, 0.15), Vec3::new(0.15, 0.45, 0.5), Vec3::new(0.7, 0.5, 0.12), Vec3::new(0.35, 0.5, 0.18)][rng.below(4)];
            s.of(Surface::Planks).block_at(b(0.0, 0.45, 0.2), Vec3::new(2.9, 0.9, 0.8), Vec3::new(0.34, 0.21, 0.12));
            for x in [-1.4, 1.4] {
                for z in [-0.7, 0.65] {
                    s.rod(p(x, 0.0, z), p(x, 2.25, z), 0.04, 0.04, Vec3::new(0.30, 0.19, 0.11));
                }
            }
            for k in 0..7 {
                s.of(Surface::Fabric).block_at(b((k as f32 - 3.0) * 0.44, 2.35, 0.1).mul_transform(Transform::from_rotation(Quat::from_rotation_x(0.16))), Vec3::new(0.44, 0.05, 1.9), if k % 2 == 0 { ink } else { Vec3::new(0.66, 0.62, 0.54) });
            }
            // Fruit, or gears; who can tell in this light.
            for k in 0..18 {
                let q = p(-1.2 + (k % 6) as f32 * 0.48, 0.98, -0.02 + (k / 6) as f32 * 0.24);
                s.plain().ball(q, Vec3::splat(0.11), [Vec3::new(0.8, 0.3, 0.12), Vec3::new(0.75, 0.62, 0.15), Vec3::new(0.35, 0.55, 0.15)][(k % 6) / 2]);
            }
            s.glow(2.6).ball(p(0.0, 2.0, 0.2), Vec3::new(0.09, 0.12, 0.09), WARM);
            s.pool(p(0.0, 0.10, 1.0), Vec3::Y, at.rotation * Vec3::X * 2.6, 2.2, WARM * 0.42);
            s.pool(p(0.0, 0.92, 0.3), Vec3::Y, at.rotation * Vec3::X * 1.6, 0.6, WARM * 0.5);
        }
        Prop::Board => {
            for k in [-1.0, 1.0] {
                s.of(Surface::Planks).block_at(b(0.0, 0.5, k * 0.16).mul_transform(Transform::from_rotation(Quat::from_rotation_x(k * -0.2))), Vec3::new(0.64, 1.0, 0.04), Vec3::new(0.33, 0.21, 0.12));
                s.plain().block_at(b(0.0, 0.53, k * 0.185).mul_transform(Transform::from_rotation(Quat::from_rotation_x(k * -0.2))), Vec3::new(0.52, 0.8, 0.03), DARK);
                for n in 0..4 {
                    s.glow(0.7).block_at(b(-0.05 + n as f32 * 0.02, 0.78 - n as f32 * 0.15, k * (0.165 + n as f32 * 0.03)), Vec3::new(0.32 - n as f32 * 0.04, 0.025, 0.03), Vec3::new(0.95, 0.9, 0.8));
                }
            }
        }
        Prop::Table => {
            s.of(Surface::Grime).rod(p(0.0, 0.0, 0.0), p(0.0, 0.72, 0.0), 0.035, 0.035, iron);
            s.of(Surface::Planks).rod(p(0.0, 0.72, 0.0), p(0.0, 0.76, 0.0), 0.42, 0.42, Vec3::new(0.42, 0.26, 0.15));
            s.plain().rod(p(0.12, 0.76, 0.1), p(0.12, 0.85, 0.1), 0.035, 0.05, Vec3::new(0.75, 0.7, 0.64));
            for x in [-0.78, 0.78] {
                s.of(Surface::Planks).block_at(b(x, 0.45, 0.0), Vec3::new(0.4, 0.05, 0.4), Vec3::new(0.36, 0.18, 0.11)).block_at(b(x * 1.22, 0.72, 0.0), Vec3::new(0.05, 0.5, 0.4), Vec3::new(0.36, 0.18, 0.11));
                s.of(Surface::Grime).rod(p(x, 0.0, 0.0), p(x, 0.45, 0.0), 0.03, 0.03, iron);
            }
            s.glow(2.0).ball(p(-0.1, 0.84, -0.08), Vec3::new(0.03, 0.06, 0.03), WARM);
            s.pool(p(0.0, 0.775, 0.0), Vec3::Y, Vec3::X * 0.42, 0.42, WARM * 0.5);
        }
        Prop::Barrel => {
            s.of(Surface::Corroded).rod(p(0.0, 0.0, 0.0), p(0.0, 0.88, 0.0), 0.33, 0.33, Vec3::new(0.32, 0.17, 0.11));
            s.plain().ring(p(0.0, 0.3, 0.0), Vec3::Y, 0.335, 0.02, iron).ring(p(0.0, 0.6, 0.0), Vec3::Y, 0.335, 0.02, iron);
            // A fire to stand around.
            s.glow(2.2).rod(p(0.0, 0.84, 0.0), p(0.0, 0.89, 0.0), 0.27, 0.22, Vec3::new(1.0, 0.36, 0.08));
            s.pool(p(0.0, 0.10, 0.0), Vec3::Y, Vec3::X * 2.9, 2.9, Vec3::new(1.0, 0.4, 0.12) * 0.42);
        }
        Prop::Hydrant => {
            s.of(Surface::Enamel).rod(p(0.0, 0.0, 0.0), p(0.0, 0.55, 0.0), 0.12, 0.11, Vec3::new(0.62, 0.13, 0.09)).ball(p(0.0, 0.57, 0.0), Vec3::new(0.13, 0.1, 0.13), Vec3::new(0.62, 0.13, 0.09));
            s.rod(p(-0.18, 0.38, 0.0), p(0.18, 0.38, 0.0), 0.05, 0.05, Vec3::new(0.5, 0.45, 0.4));
        }
        Prop::Post => {
            s.of(Surface::Enamel).block_at(b(0.0, 0.62, 0.0), Vec3::new(0.46, 1.1, 0.4), Vec3::new(0.12, 0.2, 0.34));
            s.plain().block_at(b(0.0, 0.98, 0.21), Vec3::new(0.32, 0.05, 0.02), DARK);
            s.of(Surface::Enamel).block_at(b(0.0, 1.2, 0.0), Vec3::new(0.52, 0.08, 0.46), Vec3::new(0.1, 0.17, 0.3));
        }
    }
}

/// Whatever hangs between two houses: lights, wires, and washing in the alleys.
fn hangings(all: &mut Pieces, rng: &mut Rng) {
    for street in &CITY.streets {
        let side = across(&street.points);
        let narrow = street.half < 3.5;
        for i in (4..street.points.len().saturating_sub(4)).step_by(if narrow { 4 } else { 6 }) {
            let (at, d) = (street.points[i], side[i]);
            // From wall to wall, if there is one on both sides.
            let wall = |k: f32| {
                (0..24).map(|n| street.half + n as f32 * 0.25).find(|far| {
                    let p = at + d * k * *far;
                    CITY.houses.iter().any(|h| h.tall > 6.5 && { let q = inward(p - h.at, h.yaw).abs(); q.x < h.half.x + 0.05 && q.y < h.half.y + 0.05 })
                })
            };
            let (Some(a), Some(b)) = (wall(-1.0), wall(1.0)) else { continue };
            let (a, b) = (at - d * a, at + d * b);
            let high = rng.range(4.6, 5.9);
            let s = all.at(at);
            let sag = a.distance(b) * 0.09;
            let q = |t: f32| up(a.lerp(b, t), high - t * (1.0 - t) * 4.0 * sag);
            s.plain();
            for n in 0..10 {
                s.rod(q(n as f32 / 10.0), q((n + 1) as f32 / 10.0), 0.012, 0.012, DARK);
            }
            match rng.below(if narrow { 4 } else { 3 }) {
                0 | 1 => {
                    let ink = if rng.chance(0.75) { WARM } else { [Vec3::new(1.0, 0.35, 0.4), Vec3::new(0.35, 0.8, 1.0), GREEN][rng.below(3)] };
                    let n = (a.distance(b) / 0.75) as i32;
                    for k in 1..n {
                        s.glow(2.6).ball(q(k as f32 / n as f32) - Vec3::Y * 0.08, Vec3::new(0.055, 0.075, 0.055), ink);
                    }
                    s.pool(up(at, 0.13), Vec3::Y, up(d * a.distance(b) * 0.5, 0.0), 1.9, ink * 0.18);
                }
                2 => {
                    // Paper lanterns.
                    for k in 1..4 {
                        let p = q(k as f32 / 4.0) - Vec3::Y * 0.3;
                        s.glow(0.9).ball(p, Vec3::new(0.2, 0.26, 0.2), [Vec3::new(1.0, 0.36, 0.2), Vec3::new(1.0, 0.62, 0.25)][k % 2]);
                        s.plain().rod(p + Vec3::Y * 0.24, p + Vec3::Y * 0.29, 0.09, 0.09, DARK);
                    }
                    s.pool(up(at, 0.13), Vec3::Y, up(d * a.distance(b) * 0.5, 0.0), 2.0, Vec3::new(1.0, 0.45, 0.2) * 0.16);
                }
                _ => {
                    let along = facing_flat(d.perp());
                    for k in 1..6 {
                        let p = q(k as f32 / 6.0);
                        let (w, h) = (rng.range(0.3, 0.55), rng.range(0.45, 0.8));
                        s.of(Surface::Fabric).block_at(Transform::from_translation(p - Vec3::Y * h * 0.5).with_rotation(along), Vec3::new(w, h, 0.02), [Vec3::new(0.62, 0.6, 0.56), Vec3::new(0.45, 0.2, 0.17), Vec3::new(0.2, 0.32, 0.45), Vec3::new(0.55, 0.45, 0.2)][rng.below(4)]);
                    }
                }
            }
        }
    }
    // A net of lights over each hidden court.
    for site in HIDDEN..TOWN {
        let (at, r) = (CITY.dishes[site], room(site));
        let s = all.at(at);
        for k in 0..7 {
            let d = Vec2::from_angle(k as f32 / 7.0 * TAU + site as f32);
            for n in 0..9 {
                let t = n as f32 / 8.0;
                s.glow(2.2).ball(up(at + d * r * (0.12 + t * 0.95), 4.9 + t * 0.9 - (t * (1.0 - t)) * 1.6), Vec3::splat(0.05), if k % 3 == 0 { WARM } else { GREEN });
            }
        }
    }
}

// ---- Beyond the last street -----------------------------------------------------------------------------------

fn beyond(easel: &mut Easel, rng: &mut Rng) {
    const PARTS: i32 = 8;
    for part in 0..PARTS {
        let mut s = Sculpt::new();
        let s_ = &mut s;
        const EACH: i32 = 9;
        for k in 0..EACH {
            let turn = |k: f32| (part as f32 + k / EACH as f32) / PARTS as f32 * TAU;
            let (a, b) = (Vec2::from_angle(turn(k as f32)), Vec2::from_angle(turn(k as f32 + 1.0)));
            // The line the tram runs on, on legs.
            let mid = (a + b) * 0.5 * RAIL_FAR;
            let (long, along) = (a.distance(b) * RAIL_FAR + 0.2, facing_flat(b - a));
            s_.of(Surface::Corroded).block_at(Transform::from_translation(up(mid, RAIL_HIGH - 0.5)).with_rotation(along), Vec3::new(3.6, 0.7, long), Vec3::new(0.22, 0.19, 0.18));
            for x in [-0.75, 0.75] {
                s_.plain().block_at(Transform::from_translation(up(mid, RAIL_HIGH - 0.1)).with_rotation(along).mul_transform(Transform::from_xyz(x, 0.0, 0.0)), Vec3::new(0.1, 0.12, long), Vec3::splat(0.4));
            }
            s_.of(Surface::Stone).block_at(Transform::from_translation(up(a * RAIL_FAR, RAIL_HIGH * 0.5 - 0.5)).with_rotation(along), Vec3::new(2.4, RAIL_HIGH - 0.8, 1.5), Vec3::new(0.24, 0.22, 0.21));
            s_.glow(1.2).block_at(Transform::from_translation(up(mid * (1.0 - 1.85 / RAIL_FAR), RAIL_HIGH - 0.75)).with_rotation(along), Vec3::new(0.05, 0.07, long), WARM);
            // A wall below, and the town going on behind.
            s_.of(Surface::Brick).block_at(Transform::from_translation(up((a + b) * 0.5 * (EDGE + 5.6), 1.4)).with_rotation(along), Vec3::new(0.5, 2.8, long), Vec3::new(0.27, 0.17, 0.14));
            for row in 0..3 {
                let far = EDGE + 21.0 + row as f32 * 24.0;
                let d = Vec2::from_angle(turn(k as f32 + rng.range(0.2, 0.8)));
                let tall = rng.range(9.0, 20.0) + row as f32 * rng.range(6.0, 26.0);
                let half = Vec2::new(rng.range(4.5, 8.0) + row as f32, rng.range(4.0, 6.0));
                let place = Transform::from_translation(up(d * far, 0.0)).with_rotation(facing_flat(-d));
                s_.of(Surface::Concrete).block_at(place * Transform::from_xyz(0.0, tall * 0.5, 0.0), Vec3::new(half.x * 2.0, tall, half.y * 2.0), Vec3::new(0.13, 0.12, 0.17) * rng.range(0.8, 1.2));
                if rng.chance(0.5) {
                    let step = rng.range(3.0, 8.0);
                    s_.block_at(place * Transform::from_xyz(rng.range(-0.3, 0.3) * half.x, tall + step * 0.5, 0.0), Vec3::new(half.x, step, half.y), Vec3::new(0.12, 0.11, 0.16));
                }
                for _ in 0..(tall * 1.5) as usize {
                    let (x, y) = ((rng.range(-half.x + 0.8, half.x - 0.8) / 1.7).round() * 1.7, (rng.range(3.0, tall - 1.5) / 2.5).round() * 2.5);
                    s_.glow(rng.range(0.3, 0.9)).block_at(place * Transform::from_xyz(x, y, half.y), Vec3::new(0.85, 1.25, 0.06), [WARM, WARM, Vec3::new(0.6, 0.8, 1.0), Vec3::new(1.0, 0.8, 0.6)][rng.below(4)]);
                }
            }
        }
        easel.build(s);
    }
}

/// What drives about up there and flies overhead.
pub fn shapes(easel: &mut Easel) {
    let mut make = |name: &str, f: &dyn Fn(&mut Sculpt)| {
        let mut s = Sculpt::new();
        f(&mut s);
        easel.shape(name, s);
    };
    make("tram", &|s| {
        s.of(Surface::Enamel).block(Vec3::Y * 1.55, Vec3::new(2.3, 2.5, 7.6), Vec3::new(0.55, 0.16, 0.10)).block(Vec3::Y * 2.0, Vec3::new(2.34, 0.5, 7.64), Vec3::new(0.62, 0.55, 0.42));
        s.plain().block(Vec3::Y * 2.88, Vec3::new(2.0, 0.2, 7.2), DARK * 2.0).block(Vec3::Y * 0.25, Vec3::new(1.9, 0.35, 6.6), DARK);
        for z in 0..5 {
            for x in [-1.17, 1.17] {
                s.glow(0.9).block(Vec3::new(x, 1.95, (z as f32 - 2.0) * 1.42), Vec3::new(0.04, 0.85, 1.1), Vec3::new(1.0, 0.78, 0.5));
            }
        }
        for z in [-3.84, 3.84] {
            s.glow(2.6).ball(Vec3::new(0.0, 0.85, z), Vec3::new(0.2, 0.2, 0.06), Vec3::new(1.0, 0.92, 0.75));
        }
    });
    make("pigeon", &|s| {
        s.plain().ball(Vec3::Y * 0.12, Vec3::new(0.075, 0.08, 0.14), Vec3::new(0.30, 0.32, 0.38)).ball(Vec3::new(0.0, 0.23, -0.11), Vec3::splat(0.05), Vec3::new(0.18, 0.30, 0.30));
        s.gem(Vec3::new(0.0, 0.22, -0.17), Vec3::new(0.012, 0.012, 0.035), Vec3::new(0.7, 0.45, 0.15)).block(Vec3::new(0.0, 0.12, 0.16), Vec3::new(0.08, 0.015, 0.12), Vec3::new(0.18, 0.19, 0.23));
    });
    make("wing", &|s| {
        s.plain().plate(&[Vec3::ZERO, Vec3::new(0.30, 0.0, 0.03), Vec3::new(0.26, 0.0, 0.12), Vec3::new(0.0, 0.0, 0.13)], Vec3::new(0.34, 0.36, 0.42));
    });
    make("drone", &|s| {
        s.of(Surface::Sheet).block(Vec3::ZERO, Vec3::new(0.4, 0.14, 0.4), Vec3::splat(0.3));
        s.of(Surface::Planks).block(Vec3::Y * -0.24, Vec3::new(0.32, 0.26, 0.32), Vec3::new(0.45, 0.3, 0.17));
        for (_, d) in around(4) {
            s.of(Surface::Grime).rod(Vec3::ZERO, d * 0.42, 0.02, 0.02, Vec3::splat(0.15));
            s.glow(0.3).rod(d * 0.42 + Vec3::Y * 0.05, d * 0.42 + Vec3::Y * 0.06, 0.17, 0.17, Vec3::splat(0.6));
        }
        s.glow(3.0).ball(Vec3::new(0.0, 0.0, -0.21), Vec3::splat(0.035), Vec3::new(1.0, 0.2, 0.1)).ball(Vec3::new(0.0, 0.0, 0.21), Vec3::splat(0.035), Vec3::new(0.2, 1.0, 0.3));
    });
    make("cat", &|s| {
        let ink = Vec3::new(0.05, 0.045, 0.06);
        s.plain().ball(Vec3::new(0.0, 0.20, 0.03), Vec3::new(0.085, 0.11, 0.19), ink).ball(Vec3::new(0.0, 0.33, -0.15), Vec3::splat(0.075), ink);
        for x in [-0.045, 0.045] {
            s.plain().gem(Vec3::new(x, 0.41, -0.14), Vec3::new(0.022, 0.05, 0.018), ink).rod(Vec3::new(x, 0.0, -0.10), Vec3::new(x, 0.16, -0.08), 0.02, 0.026, ink).rod(Vec3::new(x, 0.0, 0.14), Vec3::new(x, 0.16, 0.11), 0.02, 0.028, ink);
            s.glow(1.6).ball(Vec3::new(x * 0.7, 0.34, -0.215), Vec3::splat(0.013), Vec3::new(0.7, 1.0, 0.3));
        }
    });
    // Who can only be seen from the waist up, behind a counter.
    make("cup", &|s| {
        s.plain().rod(Vec3::ZERO, Vec3::Y * 0.1, 0.035, 0.05, Vec3::new(0.78, 0.72, 0.66));
    });
}
