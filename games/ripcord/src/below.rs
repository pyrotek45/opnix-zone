//! The town below: a round cavern far under the plaza, where the first of all tops lies asleep.
//! One half of it belongs to what grows, the other to what ticks. It is laid out beside the city
//! in the same plan, so everything that finds its way up there does so down here; a lift goes
//! between the two.

use crate::{
    city::{self, BODY, CITY, DISH_ROOM, SITES, Shop, TOWN},
    models::sign,
    rules::Tribe,
};
use oz_arcade::{easel::{Air, Surface, around}, prelude::*, sparks::Spark};
use oz_core::rng::Rng;
use std::{f32::consts::{PI, TAU}, sync::LazyLock};

/// Its middle on the plan, and how far one can walk from there.
pub const BELOW: Vec2 = Vec2::new(420.0, 0.0);
pub const HALL: f32 = 50.0;
/// Around the first top nobody gets nearer than this.
const SLEEPER: f32 = 12.0;
/// Its dishes: what grows, what ticks, and the one over the shaft that goes on down.
pub const GROTTO: usize = TOWN;
pub const BELFRY: usize = TOWN + 1;
pub const WELL: usize = TOWN + 2;
/// The middle of each and how large it is, from the middle of the hall.
pub const ROOMS: [(f32, f32, f32); 3] = [(-29.0, -10.0, 11.0), (29.0, -10.0, 11.0), (0.0, 31.0, 11.0)];
/// Where the lift stands down here, and where one steps out of it.
pub const LIFT: Vec2 = Vec2::new(BELOW.x, BELOW.y - 45.0);
/// How near one has to be to take it.
pub const LIFT_REACH: f32 = 3.0;
const ROSE: Vec3 = Vec3::new(1.0, 0.34, 0.62);
const CREAM: Vec3 = Vec3::new(1.0, 0.86, 0.52);
const JADE: Vec3 = Vec3::new(0.25, 0.95, 0.70);

/// Whether a place is down there.
pub fn is(p: Vec2) -> bool {
    p.distance_squared(BELOW) < 90.0 * 90.0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Growth {
    Mushroom,
    Fern,
    Clock,
    Bell,
    Lantern,
    Stall(Shop),
}
/// What stands about: what, where, how large, and which way it looks.
pub static THINGS: LazyLock<Vec<(Growth, Vec2, f32)>> = LazyLock::new(|| {
    let mut rng = Rng::new(61);
    let mut out: Vec<(Growth, Vec2, f32)> = vec![(Growth::Stall(Shop::Packs), Vec2::new(-17.0, 26.0), 1.7), (Growth::Stall(Shop::Bench), Vec2::new(17.0, 26.0), 1.7)];
    // Lanterns around the sleeper, so nobody walks into it.
    for (a, d) in around(8) {
        let _ = a;
        out.push((Growth::Lantern, Vec2::new(d.x, d.z) * 16.0, 0.25));
    }
    for n in 0..600 {
        let at = Vec2::from_angle(rng.range(0.0, TAU)) * if n < 300 { rng.range(40.0, HALL - 0.5) } else { rng.range(17.0, HALL - 0.5) };
        let grows = at.x < 0.0;
        let what = match (grows, rng.below(3)) {
            (true, 0) => Growth::Fern,
            (true, _) => Growth::Mushroom,
            (false, 0) => Growth::Bell,
            (false, _) => Growth::Clock,
        };
        let size = rng.range(0.5, 1.3);
        let free = ROOMS.iter().all(|r| Vec2::new(r.0, r.1).distance(at) > r.2 + size)
            && out.iter().all(|o| o.1.distance(at) > o.2 + size + 1.9)
            && at.distance(LIFT - BELOW) > 5.5 && at.x.abs() > 3.0;
        if free && out.len() < 74 {
            out.push((what, at, size));
        }
    }
    out.iter_mut().for_each(|o| o.1 += BELOW);
    out
});

/// Where one stands to buy something down here.
pub fn stalls_at() -> impl Iterator<Item = (Shop, Vec2)> {
    THINGS.iter().filter_map(|(what, at, size)| if let Growth::Stall(shop) = what { Some((*shop, *at + (BELOW - *at).normalize() * (size + 1.2))) } else { None })
}

/// Pushes somebody out of whatever stands there, and keeps them in the hall.
pub fn bump(p: Vec2) -> Vec2 {
    bump_in(p, &CITY.dishes)
}
/// The same while the city is still being laid out.
pub fn bump_in(mut p: Vec2, dishes: &[Vec2]) -> Vec2 {
    for _ in 0..2 {
        let mut round = |at: Vec2, r: f32| {
            let d = p - at;
            if d.length_squared() < (r + BODY) * (r + BODY) {
                p = at + d.normalize_or(Vec2::X) * (r + BODY);
            }
        };
        round(BELOW, SLEEPER);
        // (The cage is open in front.)
        round(LIFT - Vec2::Y * 1.2, 0.9);
        for (what, at, size) in THINGS.iter() {
            // (One walks under a mushroom, not through its stem.)
            round(*at, match what { Growth::Mushroom => size * 0.42, Growth::Bell => size * 0.9, _ => *size });
        }
        for at in &dishes[TOWN..SITES] {
            round(*at, DISH_ROOM - BODY);
        }
    }
    BELOW + (p - BELOW).clamp_length_max(HALL)
}

/// How far one sees before something large is in the way.
pub fn clear(from: Vec3, way: Vec3, far: f32) -> f32 {
    const STEP: f32 = 0.25;
    let mut k = 0.0;
    while k < far {
        let p = from + way * k;
        let d = (Vec2::new(p.x, p.z) - BELOW).length();
        if d > HALL + 1.5 || (d < SLEEPER && p.y < 6.0) {
            return (k - STEP).max(0.0);
        }
        k += STEP;
    }
    far
}

// ---- What it is made of --------------------------------------------------------------------------------

fn up(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}
/// What light there is comes off the walls: green from one side, golden from the other.
fn dark(d: Vec3) -> Vec3 {
    let side = Vec3::new(0.10, 0.20, 0.17).lerp(Vec3::new(0.24, 0.17, 0.09), (d.x * 0.5 + 0.5).clamp(0.0, 1.0));
    side.lerp(Vec3::new(0.05, 0.10, 0.13), d.y.abs())
}
/// No sky, no sun: only what glows by itself.
pub fn air() -> Air {
    Air { name: "below".into(), sky: dark, sun_from: Vec3::new(0.2, 1.0, 0.1), sun: Vec3::new(0.35, 0.6, 0.65), lux: 90.0, fill: 9.0, fog: Vec3::new(0.035, 0.085, 0.085), fog_far: 150.0, shadow_far: 40.0 }
}

/// A flat piece looking up, or any way its corners say.
fn face(s: &mut Sculpt, a: Vec3, b: Vec3, c: Vec3, d: Vec3, tint: Vec3) {
    s.plate(&[a, b, c, d], tint);
}

pub fn build(easel: &mut Easel) {
    let mut rng = Rng::new(83);
    const SLICES: usize = 12;
    for k in 0..SLICES {
        let mut s = Sculpt::new();
        let s = &mut s;
        for i in 0..4 {
            let turn = |i: f32| Vec2::from_angle((k as f32 + i / 4.0) / SLICES as f32 * TAU);
            let (a, b) = (turn(i as f32), turn(i as f32 + 1.0));
            let grows = a.x < 0.0;
            // The floor: slabs, darker and wetter towards the wall.
            for band in 0..9 {
                let (r0, r1) = (9.0 + band as f32 * 5.0, 14.0 + band as f32 * 5.0);
                let tint = if grows { Vec3::new(0.055, 0.12, 0.085) } else { Vec3::new(0.15, 0.105, 0.06) } * rng.range(0.8, 1.2) * if band % 2 == 0 { 1.0 } else { 0.82 };
                s.of(if grows { Surface::Ground } else { Surface::Stone });
                face(s, up(BELOW + a * r0, 0.0), up(BELOW + b * r0, 0.0), up(BELOW + b * r1, 0.0), up(BELOW + a * r1, 0.0), tint);
            }
            // Where the one people's ground meets the other's lies a band of brass, with lights let in.
            if i == 0 && a.x.abs() < 0.01 {
                s.of(Surface::Tread).block(up(BELOW + a * (HALL * 0.5 + 6.0), 0.02), Vec3::new(1.1, 0.08, HALL - 6.0), Vec3::new(0.34, 0.24, 0.10));
                for n in 0..14 {
                    s.glow(1.3).block(up(BELOW + a * (12.5 + n as f32 * 2.8), 0.07), Vec3::new(0.16, 0.02, 0.5), if n % 2 == 0 { JADE } else { CREAM });
                }
            }
            // The wall leans in as it goes up, and closes far overhead.
            let ribs = [(HALL + 3.6, -0.2), (HALL + 5.0, 4.0), (HALL + 3.0, 10.0), (HALL - 6.0, 18.0), (HALL - 22.0, 25.0), (HALL - 38.0, 29.0), (2.0, 30.0)];
            for w in ribs.windows(2) {
                let rough = |r: f32, turn: Vec2, y: f32| up(BELOW + turn * (r + 1.6 * (turn.to_angle() * 9.0 + y).sin()), y);
                s.of(Surface::Ground);
                let tint = if grows { Vec3::new(0.10, 0.19, 0.17) } else { Vec3::new(0.22, 0.16, 0.10) } * rng.range(0.7, 1.25) * (1.0 - w[0].1 / 60.0);
                face(s, rough(w[0].0, a, w[0].1), rough(w[1].0, a, w[1].1), rough(w[1].0, b, w[1].1), rough(w[0].0, b, w[0].1), tint);
            }
            // What hangs down, and small lights far up that might be stars.
            for _ in 0..3 {
                let d = turn(i as f32 + rng.unit()) * rng.range(14.0, HALL - 4.0);
                let high = 30.0 - (d.length() / HALL).powi(3) * 16.0;
                let long = rng.range(1.5, 6.5);
                s.of(Surface::Stone).rod(up(BELOW + d, high), up(BELOW + d, high - long), rng.range(0.4, 1.0), 0.03, Vec3::new(0.11, 0.12, 0.12));
                let q = turn(i as f32 + rng.unit()) * rng.range(6.0, HALL - 8.0);
                s.glow(rng.range(0.8, 2.4)).ball(up(BELOW + q, 29.0 - (q.length() / HALL).powi(3) * 15.0), Vec3::splat(0.12), if grows { JADE } else { CREAM });
            }
            // Veins of light in the rock.
            let (mut vein, hue) = (up(BELOW + turn(i as f32 + 0.5) * (HALL + 3.4), 0.4), if grows { [JADE, ROSE][rng.below(2)] } else { CREAM });
            for step in 0..5 {
                let next = up(BELOW + turn(i as f32 + 0.5 + rng.range(-0.4, 0.4)) * (HALL + 3.9 - step as f32 * 0.35), vein.y + rng.range(1.2, 2.6));
                s.glow(1.0 - step as f32 * 0.16).rod(vein, next, 0.09, 0.05, hue);
                vein = next;
            }
            // Roots down the wall on one side, pipes and wheels on the other.
            let foot = BELOW + a * (HALL + 1.8);
            if grows {
                let (mut p, mut thick) = (up(BELOW + a * (HALL - 3.0), 17.0), rng.range(0.35, 0.7));
                while p.y > 0.0 {
                    let side = a.perp() * rng.range(-1.3, 1.3);
                    let q = up(BELOW + a * (HALL + 2.6 - (p.y / 17.0) * 4.0) + side, p.y - 2.6);
                    s.of(Surface::Planks).rod(p, q, thick, thick * 0.92, Vec3::new(0.17, 0.12, 0.09));
                    if rng.chance(0.6) { s.glow(1.6).ball(q - up(a, 0.0) * thick, Vec3::splat(0.13), [ROSE, JADE][rng.below(2)]); }
                    (p, thick) = (q, thick * 0.95);
                }
            } else {
                s.of(Surface::Corroded).rod(up(foot, 0.0), up(foot - a * 3.0, 15.0), 0.32, 0.32, Vec3::new(0.30, 0.20, 0.12));
                let (hub, r) = (up(foot - a * 1.4, rng.range(4.0, 9.0)), rng.range(1.2, 2.6));
                wheel(s, hub, up(a, 0.0), r, Vec3::new(0.42, 0.30, 0.13));
            }
        }
        easel.build(std::mem::take(s));
    }
    // ---- Where one plays ----------------------------------------------------------------------------
    for (n, site) in (TOWN..SITES).enumerate() {
        let mut s = Sculpt::new();
        let (at, r) = (CITY.dishes[site], city::room(site));
        let hue = [ROSE, CREAM, JADE][n];
        for k in 0..4 {
            let (r0, r1) = (DISH_ROOM - 0.4 + k as f32 * 1.5, DISH_ROOM + 1.1 + k as f32 * 1.5);
            for i in 0..32 {
                let (a, b) = (Vec2::from_angle(i as f32 / 32.0 * TAU), Vec2::from_angle((i + 1) as f32 / 32.0 * TAU));
                s.wet(Surface::Tiles);
                face(&mut s, up(at + a * r0, 0.05), up(at + b * r0, 0.05), up(at + b * r1, 0.05), up(at + a * r1, 0.05), Vec3::new(0.20, 0.20, 0.21) * if (k + i / 4) % 2 == 0 { 1.0 } else { 0.7 });
            }
        }
        s.glow(1.3).ring(up(at, 0.07), Vec3::Y, DISH_ROOM + 1.0, 0.035, hue).ring(up(at, 0.07), Vec3::Y, r - 0.2, 0.05, hue);
        s.pool(up(at, 0.075), Vec3::Y, Vec3::X * r, r, hue * 0.30);
        for k in 0..4 {
            let d = Vec2::from_angle(k as f32 * PI * 0.5 + 0.8);
            let (p, head) = (at + d * (r - 0.6), at + d * (r - 2.0));
            s.of(Surface::Corroded).rod(up(p, 0.0), up(p, 5.8), 0.12, 0.07, Vec3::new(0.22, 0.16, 0.10)).rod(up(p, 5.8), up(head, 6.3), 0.06, 0.05, Vec3::new(0.22, 0.16, 0.10));
            s.glow(3.2).ball(up(head, 6.2), Vec3::new(0.26, 0.2, 0.26), hue.lerp(Vec3::ONE, 0.4));
            s.shaft(up(head, 6.2), up(at, 0.6), 0.2, 2.8, hue.lerp(Vec3::ONE, 0.4) * 0.03);
        }
        if site == WELL {
            // Lights that go on down: the floor beneath this dish is only a lid.
            for k in 0..3 {
                s.glow(0.8 - k as f32 * 0.2).ring(up(at, 0.09 + k as f32 * 0.001), Vec3::Y, DISH_ROOM + 1.4 + k as f32 * 0.55, 0.03, JADE);
            }
        }
        easel.build(s);
    }
    let mut s = Sculpt::new();
    for (n, (what, at, size)) in THINGS.iter().enumerate() {
        thing(&mut s, *what, *at, *size, n, &mut rng);
        if n % 12 == 11 {
            easel.build(std::mem::take(&mut s));
        }
    }
    easel.build(s);
    let mut s = Sculpt::new();
    sleeper(&mut s);
    easel.build(s);
    let mut s = Sculpt::new();
    lift(&mut s, LIFT, Vec2::Y);
    lift(&mut s, CITY.lift, (CITY.dishes[city::TOWER_SITE] - CITY.lift).normalize());
    easel.build(s);
}

/// A gear on a wall: its hub, which way its flat side looks, and how large.
fn wheel(s: &mut Sculpt, hub: Vec3, axis: Vec3, r: f32, tint: Vec3) {
    let side = axis.cross(Vec3::Y).normalize_or(Vec3::X);
    s.of(Surface::Corroded).ring(hub, axis, r * 0.82, r * 0.11, tint);
    for k in 0..12 {
        let a = k as f32 / 12.0 * TAU;
        let d = side * a.cos() + Vec3::Y * a.sin();
        s.rod(hub + d * r * 0.86, hub + d * r * 1.05, r * 0.1, r * 0.08, tint);
        if k % 2 == 0 {
            s.rod(hub, hub + d * r * 0.8, r * 0.05, r * 0.05, tint * 0.8);
        }
    }
    s.glow(1.3).ball(hub - axis * 0.1, Vec3::splat(r * 0.13), CREAM);
}

fn thing(s: &mut Sculpt, what: Growth, at: Vec2, size: f32, n: usize, rng: &mut Rng) {
    let p = up(at, 0.0);
    match what {
        Growth::Mushroom => {
            let high = size * rng.range(2.6, 5.2);
            let bend = Vec3::new(rng.range(-0.4, 0.4), high, rng.range(-0.4, 0.4));
            let hue = [ROSE, JADE, Vec3::new(0.65, 0.4, 1.0)][n % 3];
            s.of(Surface::Plaster).rod(p, p + bend, size * 0.36, size * 0.22, Vec3::new(0.52, 0.46, 0.40));
            s.of(Surface::Enamel).ball(p + bend, Vec3::new(size * 1.5, size * 0.62, size * 1.5), hue * 0.28 + 0.03);
            // Light under its hat, and spots on it.
            s.glow(1.7).ring(p + bend - Vec3::Y * size * 0.16, Vec3::Y, size * 1.12, size * 0.07, hue);
            for (k, (_, d)) in around(7).enumerate() {
                s.ball(p + bend + d * size * (0.55 + 0.45 * (k % 2) as f32) + Vec3::Y * size * (0.52 - 0.18 * (k % 2) as f32), Vec3::splat(size * 0.12), hue);
            }
            s.pool(p + Vec3::Y * 0.03, Vec3::Y, Vec3::X * size * 4.2, size * 4.2, hue * 0.45);
        }
        Growth::Fern => {
            for (k, (a, d)) in around(9).enumerate() {
                let long = size * rng.range(1.1, 1.9);
                let mid = p + d * long * 0.6 + Vec3::Y * long * 0.8;
                s.of(Surface::Foliage).rod(p, mid, 0.05, 0.04, Vec3::new(0.10, 0.34, 0.20)).rod(mid, p + d * long * 1.25 + Vec3::Y * long * 0.5, 0.04, 0.01, Vec3::new(0.12, 0.42, 0.24));
                let turned = Quat::from_rotation_y(a);
                s.block_at(Transform::from_translation(mid - Vec3::Y * 0.02).with_rotation(turned), Vec3::new(0.34, 0.02, long * 0.8), Vec3::new(0.09, 0.30, 0.17));
                if k % 3 == 0 { s.glow(2.0).ball(p + d * long * 1.25 + Vec3::Y * long * 0.48, Vec3::splat(0.06), ROSE); }
            }
        }
        Growth::Clock => {
            // A tall clock, its face to the middle.
            let look = Transform::from_translation(p).with_rotation(Quat::from_rotation_y(city::yaw_of(BELOW - at)));
            let high = size * 4.2;
            let wood = [Vec3::new(0.24, 0.13, 0.07), Vec3::new(0.14, 0.17, 0.20), Vec3::new(0.27, 0.19, 0.09)][n % 3];
            s.of(Surface::Planks).block_at(look * Transform::from_xyz(0.0, high * 0.5, 0.0), Vec3::new(size * 1.3, high, size * 0.95), wood);
            s.block_at(look * Transform::from_xyz(0.0, high + size * 0.1, 0.0), Vec3::new(size * 1.6, size * 0.22, size * 1.2), wood * 1.3);
            let (c, axis) = (look.transform_point(Vec3::new(0.0, high * 0.78, size * 0.50)), *look.back());
            s.of(Surface::Enamel).add(Cylinder::new(size * 0.52, 0.04).mesh().build(), Transform::from_translation(c).with_rotation(Quat::from_rotation_arc(Vec3::Y, axis)), Vec3::new(0.55, 0.50, 0.38));
            s.glow(1.5).ring(c + axis * 0.03, axis, size * 0.53, 0.035, CREAM);
            for (long, a) in [(0.42, n as f32 * 0.9), (0.28, n as f32 * 2.3)] {
                let d = look.rotation * Vec3::new(a.sin(), a.cos(), 0.0);
                s.rod(c + axis * 0.05, c + axis * 0.05 + d * size * long, 0.025, 0.012, CREAM);
            }
            s.block_at(look * Transform::from_xyz(0.0, high * 0.32, size * 0.485), Vec3::new(size * 0.5, high * 0.4, 0.02), CREAM * 0.35);
            s.pool(p + up((BELOW - at).normalize() * size * 1.6, 0.03), Vec3::Y, Vec3::X * size * 3.0, size * 3.0, CREAM * 0.40);
        }
        Growth::Bell => {
            // A bell too heavy to hang anywhere, on two beams.
            let brass = Vec3::new(0.62, 0.42, 0.15);
            for k in 0..7 {
                let (a, b) = (k as f32 / 7.0, (k + 1) as f32 / 7.0);
                let r = |t: f32| size * (1.0 - 0.52 * t.powf(0.6)) * if t > 0.9 { 0.5 } else { 1.0 };
                s.of(Surface::Sheet).rod(p + Vec3::Y * (0.25 + a * size * 1.7), p + Vec3::Y * (0.25 + b * size * 1.7), r(a), r(b), brass * (0.75 + 0.35 * a));
            }
            s.of(Surface::Planks).block(p + Vec3::Y * 0.12, Vec3::new(size * 2.3, 0.24, 0.3), Vec3::new(0.20, 0.13, 0.08));
            s.glow(1.2).ring(p + Vec3::Y * 0.42, Vec3::Y, size * 1.0, 0.03, CREAM);
        }
        Growth::Lantern => {
            let hue = if at.x < BELOW.x { ROSE } else { CREAM };
            s.of(Surface::Grime).rod(p, p + Vec3::Y * 1.5, 0.07, 0.05, Vec3::splat(0.12));
            s.glow(2.6).ball(p + Vec3::Y * 1.68, Vec3::new(0.16, 0.22, 0.16), hue);
            s.pool(p + Vec3::Y * 0.03, Vec3::Y, Vec3::X * 3.8, 3.8, hue * 0.5);
        }
        Growth::Stall(shop) => {
            let look = Transform::from_translation(p).with_rotation(Quat::from_rotation_y(city::yaw_of(BELOW - at)));
            let b = |x: f32, y: f32, z: f32| look * Transform::from_xyz(x, y, z);
            let hue = shop.color();
            s.of(Surface::Planks).block_at(b(0.0, 0.5, 0.7), Vec3::new(3.0, 1.0, 0.6), Vec3::new(0.27, 0.17, 0.10));
            for x in [-1.5, 1.5] {
                for z in [-0.9, 0.95] {
                    s.rod(b(x, 0.0, z).translation, b(x, 2.6, z).translation, 0.05, 0.05, Vec3::new(0.20, 0.13, 0.08));
                }
            }
            for k in 0..6 {
                s.of(Surface::Fabric).block_at(b(-1.35 + k as f32 * 0.54, 2.66, 0.1) * Transform::from_rotation(Quat::from_rotation_x(0.16)), Vec3::new(0.54, 0.05, 2.5), if k % 2 == 0 { hue * 0.5 } else { Vec3::splat(0.45) });
            }
            for k in 0..7 {
                s.of(Surface::Enamel).ball(b(-1.2 + k as f32 * 0.4, 1.1, 0.7).translation, Vec3::splat(0.13), Tribe::ALL[k % 8].color() * 0.5);
            }
            s.glow(2.2);
            sign(s, shop.name(), b(0.0, 3.15, 1.2), 0.36, 0.022, hue);
            s.pool(b(0.0, 0.03, 2.0).translation, Vec3::Y, Vec3::X * 3.6, 3.6, hue * 0.3);
        }
    }
}

/// The first of all tops, lying as it fell: half in the ground, moss on it, and not quite dark.
fn sleeper(s: &mut Sculpt) {
    let tilt = Transform::from_translation(up(BELOW, 0.6)).with_rotation(Quat::from_euler(EulerRot::XYZ, 0.24, 0.3, -0.10));
    let at = |v: Vec3| tilt.transform_point(v);
    let axis = *tilt.up();
    let stone = Vec3::new(0.34, 0.27, 0.20);
    let layer = |s: &mut Sculpt, y0: f32, y1: f32, r0: f32, r1: f32, tint: Vec3| {
        s.of(Surface::Corroded).add(ConicalFrustum { radius_bottom: r0, radius_top: r1, height: y1 - y0 }.mesh().resolution(40).build(), tilt * Transform::from_xyz(0.0, (y0 + y1) * 0.5, 0.0), tint);
    };
    layer(s, -3.0, 0.4, 5.5, 9.6, stone * 0.7);
    layer(s, 0.4, 1.6, 9.6, 9.6, stone);
    layer(s, 1.6, 2.6, 9.6, 7.0, stone * 1.1);
    layer(s, 2.6, 3.3, 7.2, 6.8, stone * 0.8);
    layer(s, 3.3, 4.9, 4.4, 2.6, stone * 1.15);
    for (k, (_, d)) in around(8).enumerate() {
        // Eight wings, one for each tribe: their colors are still in the grooves.
        let hue = Tribe::ALL[k].color();
        let wing = tilt * Transform::from_translation(d * 9.2 + Vec3::Y * 1.0).with_rotation(Quat::from_rotation_y(d.x.atan2(d.z) + 0.35));
        s.of(Surface::Corroded).block_at(wing, Vec3::new(3.6, 1.5, 3.4), stone * (0.85 + 0.1 * (k % 3) as f32));
        s.glow(2.2).block_at(wing * Transform::from_xyz(0.0, 0.76, 0.0), Vec3::new(0.3, 0.06, 2.9), hue);
        s.rod(at(d * 7.0 + Vec3::Y * 2.66), at(d * 3.9 + Vec3::Y * 3.8), 0.13, 0.09, hue);
        s.of(Surface::Foliage);
        for j in 0..3 {
            let q = d * (6.0 + j as f32 * 1.7) + Vec3::Y * (2.6 - j as f32 * 0.35) + d.cross(Vec3::Y) * (j as f32 - 1.0) * 1.4;
            s.ball(at(q), Vec3::new(1.1, 0.24, 0.9), Vec3::new(0.09, 0.24, 0.13));
        }
    }
    s.glow(1.2).ring(at(Vec3::Y * 2.62), axis, 7.1, 0.07, JADE).ring(at(Vec3::Y * 1.0), axis, 9.68, 0.05, JADE);
    s.pool(up(BELOW, 0.04), Vec3::Y, Vec3::X * 17.0, 17.0, JADE * 0.42);
    // Rubble where it came down.
    for (k, (_, d)) in around(17).enumerate() {
        s.of(Surface::Corroded).gem(up(BELOW, 0.1) + d * (10.6 + (k * 7 % 5) as f32 * 0.35), Vec3::new(0.9, 0.5 + (k % 3) as f32 * 0.25, 0.7), stone * 0.75);
    }
}

/// A cage of glass and iron, open to the front.
fn lift(s: &mut Sculpt, at: Vec2, front: Vec2) {
    let look = Transform::from_translation(up(at, 0.06)).with_rotation(Quat::from_rotation_y(city::yaw_of(front)));
    let b = |x: f32, y: f32, z: f32| look * Transform::from_xyz(x, y, z);
    s.of(Surface::Tread).block_at(b(0.0, 0.06, 0.0), Vec3::new(2.5, 0.12, 2.5), Vec3::splat(0.2));
    s.of(Surface::Grime);
    for (x, z) in [(-1.2, -1.2), (1.2, -1.2), (-1.2, 1.2), (1.2, 1.2)] {
        s.block_at(b(x, 1.6, z), Vec3::new(0.12, 3.2, 0.12), Vec3::splat(0.14));
    }
    for k in 0..5 {
        let y = 0.5 + k as f32 * 0.62;
        s.block_at(b(0.0, y, -1.2), Vec3::new(2.4, 0.05, 0.05), Vec3::splat(0.14));
        for x in [-1.2, 1.2] {
            s.block_at(b(x, y, 0.0), Vec3::new(0.05, 0.05, 2.4), Vec3::splat(0.14));
        }
    }
    s.of(Surface::Panel).block_at(b(0.0, 3.3, 0.0), Vec3::new(2.8, 0.25, 2.8), Vec3::splat(0.18));
    s.glow(2.6).block_at(b(0.0, 3.16, 0.0), Vec3::new(1.4, 0.04, 1.4), JADE);
    s.glow(2.0);
    sign(s, "DOWN", b(0.0, 3.75, 1.2), 0.42, 0.028, JADE);
    s.pool(b(0.0, 0.12, 1.4).translation, Vec3::Y, Vec3::X * 3.2, 3.2, JADE * 0.42);
}

/// What moves and breathes down there.
pub fn draw(easel: &mut Easel, sparks: &mut Sparks, clock: f32, from: Vec3, dt: f32, awake: bool) {
    if !is(Vec2::new(from.x, from.z)) {
        let p = up(CITY.lift, 2.6);
        if p.distance(from) < 40.0 {
            easel.lamp(p, JADE, 420.0, 9.0);
        }
        return;
    }
    // It breathes, slowly, and its heart is brighter for it.
    let breath = 0.6 + 0.4 * (clock * if awake { 2.6 } else { 0.7 }).sin();
    if awake {
        // It has turned over already: light runs around its rim.
        for k in 0..8 {
            let d = Vec2::from_angle(clock * 1.7 + k as f32 * TAU / 8.0);
            sparks.add(Spark { at: up(BELOW + d * 9.9, 2.0 + d.x * 1.2), vel: up(d.perp() * 2.0, 0.6), color: Tribe::ALL[k].color(), size: 0.12, life: 0.7, ..default() });
        }
    }
    let heart = up(BELOW, 5.6) + Vec3::new(-0.7, 0.0, 1.1);
    easel.put_light("ball", Transform::from_translation(heart).with_scale(Vec3::splat(0.9 + breath * 0.25)), Paint::Light(JADE * (0.7 + breath)));
    easel.lamp(heart + Vec3::Y * 1.6, JADE, 2_600.0 * (0.5 + breath * 0.5), 34.0);
    for (site, hue) in [(GROTTO, ROSE), (BELFRY, CREAM), (WELL, JADE)] {
        easel.lamp(up(CITY.dishes[site], 6.2), hue.lerp(Vec3::ONE, 0.35), 1_500.0, 22.0);
    }
    easel.lamp(up(LIFT, 2.8), JADE, 500.0, 11.0);
    let mut near: Vec<&(Growth, Vec2, f32)> = THINGS.iter().filter(|t| !matches!(t.0, Growth::Fern | Growth::Bell)).collect();
    near.sort_by(|a, b| up(a.1, 1.5).distance(from).total_cmp(&up(b.1, 1.5).distance(from)));
    for (what, at, size) in near.into_iter().take(6) {
        let hue = match what { Growth::Stall(s) => s.color(), Growth::Mushroom => ROSE.lerp(JADE, (at.x * 0.7).fract().abs()), _ => if at.x < BELOW.x { ROSE } else { CREAM } };
        easel.lamp(up(*at + (BELOW - *at).normalize() * (size + 0.6), 1.7), hue, 260.0, 9.0);
    }
    // Spores on one side, golden dust on the other, all of it rising.
    if sparks.rng.chance((dt * 40.0).min(1.0)) {
        let off = sparks.way() * Vec3::new(20.0, 5.0, 20.0);
        let at = Vec3::new(from.x, 3.5, from.z) + off;
        let color = if at.x < BELOW.x { ROSE.lerp(JADE, sparks.rng.unit()) } else { CREAM } * 0.8;
        let vel = Vec3::Y * 0.25 + sparks.way() * 0.2;
        sparks.add(Spark { at, vel, color, size: 0.035, life: 3.0, ..default() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_can_walk_to_everything() {
        // From the lift, over a grid of half metres.
        const K: f32 = 2.0;
        let n = (HALL * 2.0 * K) as i32 + 2;
        let place = |x: i32, y: i32| BELOW + Vec2::new(x as f32, y as f32) / K - HALL;
        let mut been = vec![false; (n * n) as usize];
        let start = ((LIFT + Vec2::Y * 2.0 - BELOW + HALL) * K).as_ivec2();
        let mut open = vec![start];
        while let Some(p) = open.pop() {
            for d in [IVec2::X, IVec2::Y, -IVec2::X, -IVec2::Y] {
                let q = p + d;
                if q.min_element() < 0 || q.max_element() >= n || been[(q.y * n + q.x) as usize] { continue }
                let at = place(q.x, q.y);
                if bump(at).distance(at) < 0.01 {
                    been[(q.y * n + q.x) as usize] = true;
                    open.push(q);
                }
            }
        }
        let can = |p: Vec2, r: f32| (0..n).any(|y| (0..n).any(|x| been[(y * n + x) as usize] && place(x, y).distance(p) < r));
        for site in TOWN..SITES {
            assert!(can(CITY.dishes[site], DISH_ROOM + 1.0), "nobody gets to dish {site}");
        }
        for (shop, door) in stalls_at() {
            assert!(can(door, 1.2), "nobody gets to {}", shop.name());
        }
        assert!(THINGS.len() > 45, "{}", THINGS.len());
    }
}
