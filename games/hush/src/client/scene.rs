//! The floor one stands on, built out of its cells: walls, vaults, water, what stands
//! about, and the lamps. Built in squares of 8 cells, so that opening a wall builds one
//! square again and not the whole floor.

use super::{
    actors::{RIM, Rim}, Play, models, village, options::{Options, Set},
};
use crate::{
    data::regions::{Layout, REGIONS},
    sim::{
        Snd,
        Fx,
        map::{AROUND, CELL, Floor, Placed, Prop, Tile, toward, turn},
        town,
    },
};
use bevy::{light::{NotShadowCaster, NotShadowReceiver}, mesh::skinning::SkinnedMeshInverseBindposes, prelude::*};
use oz_engine::{
    art::{Art, Baked, MeshBuilder},
    surfaces::Surfaces,
};
use oz_core::model::{BlockModel, Paint, Paint as P};
use std::collections::HashMap;
use oz_engine::skeleton::{Hide, Puppet, hide};
use oz_core::noise::{hash3, value3};

const SQUARE: i32 = 8;
const DOOR_HIGH: f32 = 2.75;

/// A thing as it stands, and the part of it that moves.
#[derive(Clone)]
struct Relic {
    still: Baked,
    moving: Option<(Vec3, Baked)>,
    /// The line round what stays, and round what moves, if it is something to be had.
    rims: [Option<Handle<Mesh>>; 2],
    cast: bool,
}

#[derive(Resource, Default)]
pub struct Stage {
    /// Tiles as they were dug, and as they were last drawn.
    was: Vec<Tile>,
    now: Vec<Tile>,
    squares: HashMap<(i32, i32), Vec<Entity>>,
    props: Vec<Stood>,
    doors: Vec<(Entity, IVec2, Tile)>,
    all: Vec<Entity>,
    pub lamps: Vec<Lamp>,
    dressing: Vec<Baked>,
    skull: Option<Baked>,
    relics: HashMap<String, Relic>,
    folk: HashMap<crate::data::story::Who, Hide>,
    homes: Vec<(Vec<Handle<Mesh>>, Option<Handle<Mesh>>)>,
    home_lamps: Vec<Lamp>,
    trees: Vec<Baked>,
    junk: Vec<Baked>,
    lines: Vec<Baked>,
    leaf: Option<Leaves>,
    water: Option<Handle<StandardMaterial>>,
    pub built: bool,
}

/// A prop that has been stood on the floor, and what it was when it was.
struct Stood {
    prop: Prop,
    at: Vec2,
    root: Entity,
    /// The part of it that moves, or the root again.
    handle: Entity,
    used: bool,
    /// The line round it, for as long as there is something in it to be had.
    rims: Vec<Entity>,
}

/// Which of those that stand already each prop of the floor is; none for what is new. Things come
/// and go while one is on a floor: a chest is conjured up, something is put down, a door in the
/// air opens and shuts.
fn who_stands(standing: &[(Prop, Vec2)], wanted: &[Placed]) -> Vec<Option<usize>> {
    let mut taken = vec![false; standing.len()];
    wanted.iter().map(|p| {
        let i = (0..standing.len()).find(|i| !taken[*i] && standing[*i] == (p.prop, p.at))?;
        taken[i] = true;
        Some(i)
    }).collect()
}

#[derive(Clone)]
struct Leaves {
    door: Baked,
    locked: Baked,
    gate: Baked,
    crack: Baked,
}

/// Something that gives light.
#[derive(Clone, Copy)]
pub struct Lamp {
    pub at: Vec3,
    pub color: [f32; 3],
    pub power: f32,
    pub reach: f32,
}

/// The moving part of a door or a prop: eased to where it should be.
#[derive(Component)]
pub struct Hinge {
    axis: Vec3,
    turn: f32,
    slide: Vec3,
    base: Vec3,
    pub on: f32,
    pub to: f32,
    speed: f32,
}

#[derive(Component)]
pub struct Rung(f32);

#[derive(Component)]
pub struct Someone {
    prop: usize,
    who: crate::data::story::Who,
    doll: Puppet,
    asleep: bool,
}

#[derive(Component)]
pub struct Spins;

#[derive(Component)]
pub struct Sky;

pub fn v3(at: Vec2, y: f32) -> Vec3 {
    Vec3::new(at.x, y, at.y)
}

/// How a layout's walls are made.
struct Style {
    layout: Layout,
    town: bool,
    walls: Paint,
    floor: Paint,
    roof: Paint,
    trim: Paint,
    high: f32,
    ceiling: bool,
    /// Metres the rock wanders.
    rough: f32,
    /// Water in the deep places, or nothing at all.
    flooded: bool,
}

fn style(floor: &Floor) -> Style {
    let r = &REGIONS[floor.region];
    if floor.number == 0 {
        return Style { layout: Layout::Wood, town: true, walls: P::Leaf, floor: P::Leaf, roof: P::Dark, trim: P::Wood, high: 4.0, ceiling: false, rough: 0.8, flooded: true };
    }
    let rough = match r.layout {
        Layout::Wood => 0.85,
        Layout::Foundry => 0.38,
        Layout::Rooms => 0.10,
        Layout::Rings => 0.06,
        Layout::Snow => 0.80,
        Layout::Flesh => 0.72,
        _ => 0.0,
    };
    Style {
        layout: r.layout, town: false, walls: r.walls, floor: r.floor, roof: r.roof, trim: r.trim, high: r.height.unwrap_or(5.4), ceiling: r.height.is_some(), rough,
        flooded: matches!(r.layout, Layout::Halls | Layout::Wood | Layout::Mirror | Layout::Rooms | Layout::Snow | Layout::Flesh),
    }
}

/// Whether a cell is part of something with a roof of its own, out in the open.
fn roofed(floor: &Floor, st: &Style, c: IVec2) -> bool {
    if st.town || !matches!(st.layout, Layout::Snow | Layout::Fair) {
        return false;
    }
    match floor.tile(c) {
        Tile::House => true,
        Tile::Rock | Tile::Hidden | Tile::Path | Tile::Tree => false,
        // Between two walls of the same house, both ways; or in one of them, for a door.
        t => {
            let meets = |w: IVec2| (1..11).map(|k| floor.tile(c + w * k)).find_map(|t| match t {
                Tile::House => Some(true),
                Tile::Rock | Tile::Path | Tile::Tree => Some(false),
                _ => None,
            }).unwrap_or(false);
            let (a, b) = (meets(IVec2::X) && meets(-IVec2::X), meets(IVec2::Y) && meets(-IVec2::Y));
            let beside = |w: IVec2| floor.tile(c + w) == Tile::House && floor.tile(c - w) == Tile::House;
            if matches!(t, Tile::Door | Tile::Open | Tile::Locked | Tile::Gate) { beside(IVec2::X) || beside(IVec2::Y) } else { a && b }
        }
    }
}

/// How high such a roof is over a corner of the cells: up from the eaves, towards the middle.
fn ridge(floor: &Floor, st: &Style, corner: IVec2) -> f32 {
    let steps = (0..4).take_while(|k| (-k - 1..=*k).all(|j| (-k - 1..=*k).all(|i| roofed(floor, st, corner + IVec2::new(i, j))))).count();
    DOOR_HIGH + 0.40 + steps as f32 * if st.layout == Layout::Fair { 1.15 } else { 0.62 }
}


pub(super) struct Shaper<'a> {
    art: &'a Art,
    lit: MeshBuilder,
    /// Walls, floors and roofs, when they are kept from the rest: these are never made coarser,
    /// so one stretch of wall always meets the next.
    firm: Option<MeshBuilder>,
    glow: MeshBuilder,
    /// Those who are kept in the walls.
    skulls: Vec<Transform>,
    /// Other sculpted things that are part of a wall, by which ([`super::beings::dressing`]).
    pieces: Vec<(usize, Transform)>,
}

impl Shaper<'_> {
    /// Corners go round counter-clockwise from the front, with a tint each.
    pub(super) fn quad(&mut self, p: [Vec3; 4], paint: Paint, t: [f32; 4]) {
        let n = (p[1] - p[0]).cross(p[3] - p[0]) + (p[3] - p[2]).cross(p[1] - p[2]);
        let n = n.normalize_or_zero();
        let mesh = if paint.unlit() { &mut self.glow } else { self.firm.as_mut().unwrap_or(&mut self.lit) };
        // Split along whichever way keeps the shade even.
        let order = if t[0] + t[2] > t[1] + t[3] { [0, 1, 2, 0, 2, 3] } else { [1, 2, 3, 1, 3, 0] };
        for i in order {
            mesh.corner(p[i], n, paint, t[i]);
        }
    }
    pub(super) fn model(&mut self, m: &BlockModel, at: Transform) {
        self.art.add_model(&mut self.lit, &mut self.glow, m, at);
    }
}

/// Where rough rock really is: the same nudge for the same place, so nothing comes apart.
fn nudge(p: Vec3, rough: f32) -> Vec3 {
    if rough == 0.0 {
        return p;
    }
    let up = (p.y / 0.7).clamp(0.0, 1.0);
    let q = p * 0.55;
    p + Vec3::new(value3(q), value3(q + Vec3::splat(31.7)) * 0.5, value3(q + Vec3::new(9.1, 77.3, 5.0))) * rough * up
}

fn draw_square(s: &mut Shaper, water: &mut MeshBuilder, floor: &Floor, was: &[Tile], st: &Style, sx: i32, sy: i32) {
    let solid = |t: Tile| matches!(t, Tile::Rock | Tile::Hidden | Tile::House);
    let pits: Vec<IVec2> = floor.props.iter().filter(|p| matches!(p.prop, Prop::Down | Prop::Aside(_))).map(|p| Floor::cell(p.at)).collect();
    for y in sy * SQUARE..((sy + 1) * SQUARE).min(floor.h) {
        for x in sx * SQUARE..((sx + 1) * SQUARE).min(floor.w) {
            let c = IVec2::new(x, y);
            let t = floor.tile(c);
            let covered = roofed(floor, st, c);
            if covered {
                let q = [(0, 1), (1, 1), (1, 0), (0, 0)].map(|(i, j)| v3((c + IVec2::new(i, j)).as_vec2() * CELL, ridge(floor, st, c + IVec2::new(i, j))));
                let thick = Vec3::Y * 0.14;
                let (over, under) = if st.layout == Layout::Fair { (if (x + y) % 2 == 0 { P::Carpet } else { P::Canvas }, if (x + y) % 2 == 0 { P::Carpet } else { P::Canvas }) } else { (P::Snow, P::Planks) };
                s.quad(q.map(|p| p + thick), over, [0.95; 4]);
                s.quad([q[3], q[2], q[1], q[0]], under, [0.62; 4]);
                // Its edge, where it stands out over the wall.
                for (side, way) in AROUND.iter().enumerate() {
                    if roofed(floor, st, c + *way) {
                        continue;
                    }
                    let out = way.as_vec2();
                    let along = Vec2::new(-out.y, out.x);
                    let mid = (c.as_vec2() + 0.5) * CELL + out * CELL / 2.0;
                    let (a, b) = (mid + along * CELL / 2.0, mid - along * CELL / 2.0);
                    let low = DOOR_HIGH + 0.40;
                    let lip = |p: Vec2, y: f32| v3(p + out * 0.42, y);
                    s.quad([v3(b, low + 0.14), v3(a, low + 0.14), lip(a, low - 0.06), lip(b, low - 0.06)], over, [0.95, 0.95, 0.85, 0.85]);
                    s.quad([v3(a, low + 0.02), v3(b, low + 0.02), lip(b, low - 0.18), lip(a, low - 0.18)], under, [0.5; 4]);
                    s.quad([lip(b, low - 0.06), lip(a, low - 0.06), lip(a, low - 0.18), lip(b, low - 0.18)], over, [0.7; 4]);
                    if st.layout == Layout::Fair {
                        // Points along the edge, most of them still on.
                        for k in 0..6 {
                            let r = hash3(x * 6 + k, y * 4 + side as i32, 88);
                            if r < 0.12 {
                                continue;
                            }
                            let (u, w) = (a.lerp(b, k as f32 / 6.0), a.lerp(b, (k + 1) as f32 / 6.0));
                            let tip = v3((u + w) / 2.0 + out * 0.42, low - 0.44 - r * 0.12);
                            let ink = if k % 2 == 0 { P::Carpet } else { P::Canvas };
                            s.quad([lip(w, low - 0.17), lip(u, low - 0.17), tip, tip], ink, [0.8; 4]);
                            s.quad([lip(u, low - 0.17), lip(w, low - 0.17), tip, tip], ink, [0.5; 4]);
                        }
                    } else {
                        for k in 0..5 {
                            let r = hash3(x * 5 + k, y * 4 + side as i32, 89);
                            let p = a.lerp(b, (k as f32 + r) / 5.0) + out * 0.40;
                            s.model(&BlockModel::new().cone(P::Tile, [0.0, -0.12 - r * 0.16, 0.0], [0.07, 0.24 + r * 0.32, 0.07]).rotated([180.0, 0.0, 0.0]), Transform::from_translation(v3(p, low - 0.16)));
                        }
                    }
                }
            }
            if solid(t) && t != Tile::Hidden {
                continue;
            }
            if t == Tile::Hidden {
                continue;
            }
            let low = c.as_vec2() * CELL;
            let r = hash3(x, y, 1);
            let deep = t == Tile::Deep;
            // Shade gathers in corners.
            let shade = |dx: i32, dy: i32| {
                let near = [(dx, 0), (0, dy), (dx, dy)].iter().filter(|(a, b)| solid(floor.tile(c + IVec2::new(*a, *b)))).count();
                [1.0, 0.72, 0.56, 0.46][near] * (0.90 + r * 0.16)
            };
            let tints = [shade(-1, 1), shade(1, 1), shade(1, -1), shade(-1, -1)];
            let base = if t == Tile::Water { -0.34 } else { 0.0 };
            let corners = |y: f32| [v3(low + Vec2::new(0.0, CELL), y), v3(low + CELL, y), v3(low + Vec2::new(CELL, 0.0), y), v3(low, y)];
            if st.town && !deep {
                village::ground(s, water, floor, c);
            } else if !deep {
                let paint = match t {
                    Tile::Path => st.trim,
                    Tile::Water => if st.layout == Layout::Flesh { P::Flesh } else { P::Slate },
                    _ if covered => if st.layout == Layout::Fair { P::Sand } else { P::Planks },
                    _ => st.floor,
                };
                // Where a stair goes down there is no floor.
                if !pits.contains(&c) {
                    s.quad(corners(base), paint, tints);
                }
            }
            if t == Tile::Water || deep && st.flooded {
                let level = if deep { -0.42 } else { -0.10 };
                let q = corners(level);
                for i in [0, 1, 2, 0, 2, 3] {
                    water.corner(q[i], Vec3::Y, match st.layout { Layout::Flesh => P::Carpet, Layout::Snow => P::Tile, _ => P::Teal }, if deep { 0.35 } else { 0.8 });
                }
            }
            if st.ceiling {
                let up = super::hall::dome(floor, c);
                let q = corners(st.high + up);
                if up > 0.0 {
                    for way in AROUND.iter().filter(|w| super::hall::dome(floor, c + **w) == 0.0) {
                        let out = way.as_vec2();
                        let along = Vec2::new(-out.y, out.x) * CELL / 2.0;
                        let mid = low + CELL / 2.0 + out * CELL / 2.0;
                        let (a, b) = (mid - along, mid + along);
                        s.quad([v3(a, st.high), v3(b, st.high), v3(b, st.high + up), v3(a, st.high + up)], st.walls, [0.9, 0.9, 0.45, 0.45]);
                    }
                }
                // In as many pieces as the walls under it, so that they meet all the way along.
                let n = split(st).0;
                let part = |i: i32, j: i32| {
                    let (u, w) = (i as f32 / n as f32, j as f32 / n as f32);
                    let tint = (tints[3] + (tints[2] - tints[3]) * u) * (1.0 - w) + (tints[0] + (tints[1] - tints[0]) * u) * w;
                    (nudge(q[3].lerp(q[2], u).lerp(q[0].lerp(q[1], u), w), st.rough), tint * 0.8)
                };
                for (i, j) in (0..n * n).map(|k| (k % n, k / n)) {
                    let q = [part(i, j), part(i + 1, j), part(i + 1, j + 1), part(i, j + 1)];
                    s.quad(q.map(|p| p.0), st.roof, q.map(|p| p.1));
                }
            }
            for (side, way) in AROUND.iter().enumerate() {
                let n = c + *way;
                let next = floor.tile(n);
                let out = way.as_vec2();
                let along = Vec2::new(-out.y, out.x);
                let mid = low + CELL / 2.0 + out * CELL / 2.0;
                // Left and right as seen from inside.
                let (a, b) = (mid - along * CELL / 2.0, mid + along * CELL / 2.0);
                let edge = |to: Tile| match to {
                    Tile::Water => -0.34,
                    Tile::Deep => -0.42,
                    _ => 0.0,
                };
                // A step down into water, or into nothing.
                if !solid(next) {
                    let (here, there) = (if deep { -9.0 } else { base }, if next == Tile::Deep { -9.0 } else { edge(next) });
                    if deep && next != Tile::Deep {
                        // Seen across the gap: the rim goes a long way down.
                        let top = edge(next);
                        for i in 0..3 {
                            let (y1, y0) = (top - i as f32 * 3.0, top - (i + 1) as f32 * 3.0);
                            let k = |y: f32| (1.0 + (y - top) / 7.0).max(0.04);
                            s.quad([v3(a, y0), v3(b, y0), v3(b, y1), v3(a, y1)], if st.town { P::Rock } else { st.trim }, [k(y0), k(y0), k(y1), k(y1)]);
                        }
                    } else if there > here {
                        s.quad([v3(a, here), v3(b, here), v3(b, there), v3(a, there)], st.trim, [0.5, 0.5, 0.8, 0.8]);
                    }
                    if next == Tile::Deep && !deep && matches!(st.layout, Layout::Rings | Layout::Islands) && t != Tile::Path && hash3(x * 4 + side as i32, y, 2) < 0.8 {
                        // A kerb, broken here and there.
                        let turn = Quat::from_rotation_y(f32::atan2(-along.y, along.x));
                        let high = 0.16 + hash3(x, y * 4 + side as i32, 3) * 0.16;
                        s.model(&BlockModel::new().cube(st.trim, [0.0, high / 2.0, 0.0], [CELL * (0.55 + hash3(x, y, 4) * 0.42), high, 0.28]), Transform::from_translation(v3(mid - out * 0.12, 0.0)).with_rotation(turn));
                    }
                    continue;
                }
                if next == Tile::House && st.town {
                    continue;
                }
                if next == Tile::House && matches!(st.layout, Layout::Snow | Layout::Fair) {
                    let tops = [a, b].map(|p| ridge(floor, st, (p / CELL).round().as_ivec2()));
                    side_of_house(s, st, (a, b), out, tops, covered, (x, y, side as i32));
                    continue;
                }
                wall(s, st, (a, b), out, base.min(0.0), (x, y, side as i32));
                if next == Tile::Hidden {
                    // It is only a little too clean.
                    let turn = Quat::from_rotation_y(f32::atan2(-along.y, along.x));
                    let seam = BlockModel::new().cube(P::Dark, [-1.15, 1.25, 0.0], [0.03, 2.5, 0.03]).cube(P::Dark, [1.15, 1.25, 0.0], [0.03, 2.5, 0.03]).cube(P::Dark, [0.0, 2.5, 0.0], [2.33, 0.03, 0.03]);
                    s.model(&seam, Transform::from_translation(v3(mid - out * (0.02 + st.rough * 0.4), 0.0)).with_rotation(turn));
                }
            }
            stands(s, floor, was, st, c, t);
        }
    }
}

type Place = (i32, i32, i32);

/// How many pieces a wall is made of, across and up.
fn split(st: &Style) -> (i32, i32) {
    if st.rough > 0.3 { (4, 5) } else if st.rough > 0.0 { (2, 4) } else { (1, 4) }
}

/// One cell's width of wall, facing in.
fn wall(s: &mut Shaper, st: &Style, (a, b): (Vec2, Vec2), out: Vec2, foot: f32, (x, y, side): Place) {
    let turn = Quat::from_rotation_y(f32::atan2(-(b - a).y, (b - a).x));
    let mid = (a + b) / 2.0;
    let place = |inward: f32| Transform::from_translation(v3(mid - out * inward, 0.0)).with_rotation(turn);
    let r = |k: i32| hash3(x * 5 + side, y * 7 + k, 11);
    // Two walls that meet have the same height there, and the same bumps all the way up.
    let high = |at: Vec2| st.high + if st.ceiling { 0.0 } else { value3(v3(at, 0.0) * 0.2) * 1.6 };
    let (cols, rows) = split(st);
    let shade = |v: f32| {
        // Dark at the foot, and again under the roof.
        let low = 0.42 + 0.58 * (v * 4.0).min(1.0);
        low * if st.ceiling { 1.0 - 0.45 * ((v - 0.7) / 0.3).max(0.0) } else { 1.0 - 0.75 * ((v - 0.5) / 0.5).max(0.0) }
    };
    for i in 0..cols {
        for j in 0..rows {
            let p = |i: i32, j: i32| {
                let at = a.lerp(b, i as f32 / cols as f32);
                nudge(v3(at, high(at) * j as f32 / rows as f32), st.rough)
            };
            let k = 0.92 + hash3(x * 9 + i, y * 9 + j, side) * if st.rough > 0.3 { 0.22 } else { 0.08 };
            let (v0, v1) = (shade(j as f32 / rows as f32) * k, shade((j + 1) as f32 / rows as f32) * k);
            // Canvas is put up in strips.
            let paint = if st.layout == Layout::Fair && !st.town && (x + y).rem_euclid(2) == 0 { P::Carpet } else { st.walls };
            s.quad([p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)], paint, [v0, v0, v1, v1]);
        }
    }
    if foot < 0.0 {
        let k = shade(0.0);
        s.quad([v3(a, foot), v3(b, foot), v3(b, 0.0), v3(a, 0.0)], st.walls, [k * 0.8, k * 0.8, k, k]);
    }
    // Just as long as the wall: a length that ran on into the next would lie in one plane with
    // it, and the two would take turns to be in front.
    let w = CELL;
    let m = BlockModel::new;
    match st.layout {
        _ if st.town => {
            // The wood's edge: brambles and trunks.
            for k in 0..2 {
                let (u, h) = ((r(k) - 0.5) * 2.4, 0.5 + r(k + 4) * 0.8);
                s.model(&m().shard(P::Leaf, [u, h * 0.4, 0.0], [0.7 + r(k + 7) * 0.5, h, 0.6]), place(0.1));
            }
        }
        Layout::Rooms => {
            s.model(&m().cube(P::Slate, [0.0, 0.16, 0.0], [w, 0.34, 0.24]).cube(P::Slate, [0.0, st.high - 0.14, 0.0], [w, 0.30, 0.30]), place(0.02));
            if (x + y) % 2 == 0 {
                s.model(&m().cube(P::Slate, [-1.5, st.high / 2.0, 0.0], [0.42, st.high, 0.34]).cube(P::Rock, [-1.5, 0.3, 0.0], [0.56, 0.6, 0.46]).cube(P::Rock, [-1.5, st.high - 0.45, 0.0], [0.56, 0.34, 0.46]), place(0.02));
            }
            if r(1) < 0.36 {
                // A shelf in the wall, and who is on it.
                let n = m().cube(P::Slate, [0.0, 1.00, 0.06], [1.75, 0.10, 0.26]).cube(P::Slate, [0.0, 1.70, 0.06], [1.75, 0.10, 0.22]).cube(P::Rock, [-0.80, 1.35, 0.03], [0.12, 0.62, 0.16]).cube(P::Rock, [0.80, 1.35, 0.03], [0.12, 0.62, 0.16]);
                let hole = place(0.06);
                s.quad([[-0.75, 1.04], [0.75, 1.04], [0.75, 1.66], [-0.75, 1.66]].map(|[x, y]| hole.transform_point(Vec3::new(x, y, 0.0))), P::Dark, [0.10, 0.10, 0.02, 0.02]);
                for i in 0..4 {
                    if r(30 + i) < 0.75 {
                        let u = -0.55 + i as f32 * 0.36 + r(20 + i) * 0.1;
                        let turn = Quat::from_rotation_y(std::f32::consts::PI + (r(40 + i) - 0.5) * 1.3) * Quat::from_rotation_z((r(50 + i) - 0.5) * 0.5);
                        s.skulls.push(place(0.12) * Transform::from_xyz(u, 1.05, 0.10).with_rotation(turn));
                    }
                }
                s.model(&n, place(0.12));
            }
        }
        Layout::Halls => {
            s.model(&m().cube(P::Teal, [0.0, 0.30, 0.0], [w, 0.62, 0.12]).cube(P::Shell, [0.0, 0.66, 0.0], [w, 0.10, 0.22]).cube(P::Shell, [0.0, st.high - 0.2, 0.0], [w, 0.4, 0.34]), place(0.0));
            if (x + y) % 2 == 0 {
                s.model(&m().cylinder(P::Shell, [-1.5, st.high / 2.0, 0.0], [0.5, st.high, 0.5]).cylinder(P::Tile, [-1.5, 0.25, 0.0], [0.72, 0.5, 0.72]).cylinder(P::Tile, [-1.5, st.high - 0.6, 0.0], [0.72, 0.3, 0.72]), place(0.05));
            } else if r(2) < 0.3 {
                // Weed, and something in it that shines.
                let mut n = m();
                for i in 0..5 {
                    let u = -0.9 + i as f32 * 0.42;
                    n = n.cube(P::Leaf, [u, 1.0 + r(40 + i) * 0.5, 0.0], [0.14, 1.5 + r(50 + i), 0.05]);
                }
                s.model(&n.shard(P::Aether, [r(3) - 0.5, 1.5, 0.05], [0.08, 0.08, 0.08]).shard(P::Aether, [r(4) - 0.2, 0.9, 0.05], [0.05, 0.05, 0.05]), place(0.06));
            }
        }
        Layout::Mirror => {
            s.model(&m().cube(P::Gold, [0.0, 0.10, 0.0], [w, 0.20, 0.20]).cube(P::Wood, [0.0, 0.66, 0.0], [w, 0.92, 0.10]).cube(P::Gold, [0.0, 1.16, 0.0], [w, 0.07, 0.18]).cube(P::Gold, [0.0, st.high - 0.12, 0.0], [w, 0.24, 0.26]), place(0.0));
            if (x + y) % 2 == 0 {
                s.model(&m().cube(P::Wood, [-1.5, st.high / 2.0, 0.0], [0.34, st.high, 0.24]).cube(P::Gold, [-1.5, 2.6, 0.0], [0.40, 0.08, 0.30]), place(0.0));
            } else if r(1) < 0.62 {
                let k = 0.7 + r(2) * 0.7;
                // Every one of them stopped at the same minute.
                let n = m().cylinder(P::Gold, [0.0, 2.5, 0.0], [k * 1.15, 0.10, k * 1.15]).rotated([90.0, 0.0, 0.0]).cylinder(P::Cream, [0.0, 2.5, 0.05], [k, 0.04, k]).rotated([90.0, 0.0, 0.0]).segment(P::Dark, [0.0, 2.5, 0.09], [-k * 0.14, 2.5 + k * 0.22, 0.09], 0.05).segment(P::Dark, [0.0, 2.5, 0.09], [-k * 0.38, 2.5 + k * 0.08, 0.09], 0.035)
                    .cube(P::Dark, [0.0, 2.5 + k * 0.42, 0.08], [0.03, k * 0.08, 0.02]).cube(P::Dark, [0.0, 2.5 - k * 0.42, 0.08], [0.03, k * 0.08, 0.02]).cube(P::Dark, [k * 0.42, 2.5, 0.08], [k * 0.08, 0.03, 0.02]).cube(P::Dark, [-k * 0.42, 2.5, 0.08], [k * 0.08, 0.03, 0.02]);
                s.model(&n, place(0.05));
            }
        }
        Layout::Wood => {
            for k in 0..3 {
                let u = -1.1 + k as f32 * 1.1 + (r(k) - 0.5) * 0.6;
                match (r(k + 10) * 7.0) as i32 {
                    0 | 1 => s.model(&m().segment(P::Wood, [u, 0.0, 0.25], [u + r(k + 2) - 0.5, st.high * 0.9, -0.2], 0.34).segment(P::Wood, [u, 0.0, 0.25], [u + 0.7, -0.1, 0.9], 0.2), place(0.1)),
                    2 | 3 => s.model(&m().shard(P::LeafLight, [u, 0.25, 0.1], [0.5, 0.45, 0.4]), place(0.2)),
                    4 => {
                        // Caps that shine.
                        let glow = if r(k + 20) < 0.5 { P::Aether } else { P::Green };
                        let mut n = m();
                        for i in 0..3 {
                            let (du, h) = ((i - 1) as f32 * 0.24, 0.24 + r(k * 3 + i + 60) * 0.35);
                            n = n.cylinder(P::Cream, [u + du, h / 2.0, 0.1 + i as f32 * 0.07], [0.07, h, 0.07]).cone(glow, [u + du, h + 0.05, 0.1 + i as f32 * 0.07], [0.26, 0.13, 0.26]);
                        }
                        s.model(&n, place(0.35));
                    }
                    _ => {}
                }
            }
        }
        Layout::Foundry => {
            if r(1) < 0.20 {
                // The rock is still warm.
                let mut n = m();
                let mut p = [-1.2, 0.1 + r(2), 0.12];
                for i in 0..4 {
                    let q = [p[0] + 0.6, (p[1] + (r(20 + i) - 0.45) * 0.9).clamp(0.05, 3.5), 0.12];
                    n = n.segment(P::Glow, p, q, 0.07);
                    p = q;
                }
                s.model(&n, place(0.16));
            } else if r(1) < 0.42 {
                s.model(&m().cylinder(P::Iron, [0.0, 3.2, 0.0], [0.34, w, 0.34]).rotated([0.0, 0.0, 90.0]).cylinder(P::Rust, [0.0, 3.2, 0.0], [0.46, 0.2, 0.46]).rotated([0.0, 0.0, 90.0]).cylinder(P::Rust, [0.8, 1.6, 0.0], [0.24, 3.2, 0.24]), place(0.35));
            } else if r(1) < 0.55 {
                s.model(&m().cube(P::Rust, [0.0, 1.0, 0.0], [1.5, 2.0, 0.30]).cube(P::Dark, [0.0, 1.0, 0.14], [1.1, 1.2, 0.10]).cube(P::Glow, [0.0, 0.62, 0.16], [0.95, 0.34, 0.08]).cube(P::Iron, [-0.3, 0.95, 0.21], [0.07, 1.1, 0.05]).cube(P::Iron, [0.0, 0.95, 0.21], [0.07, 1.1, 0.05]).cube(P::Iron, [0.3, 0.95, 0.21], [0.07, 1.1, 0.05]), place(0.24));
            }
        }
        Layout::Streets => facade(s, st, &place, &r, w),
        Layout::Naves => {
            s.model(&m().cube(P::Tile, [0.0, 0.22, 0.0], [w, 0.44, 0.22]).cube(P::Tile, [0.0, 5.2, 0.0], [w, 0.16, 0.24]).cube(P::Tile, [0.0, st.high - 0.2, 0.0], [w, 0.4, 0.4]), place(0.0));
            if (x + y) % 2 == 0 {
                s.model(&m().cube(P::Cream, [-1.5, st.high / 2.0, 0.0], [0.42, st.high, 0.5]).cube(P::Tile, [-1.5, 0.4, 0.0], [0.6, 0.8, 0.7]), place(0.05));
            } else if r(1) < 0.7 {
                // A tall window, and white behind it.
                s.model(&m().cube(P::White, [0.0, 3.0, 0.0], [0.66, 2.7, 0.04]).cone(P::White, [0.0, 4.65, 0.0], [0.66, 0.6, 0.04]).cube(P::Tile, [0.0, 3.0, 0.03], [0.07, 2.9, 0.06]).cube(P::Tile, [0.0, 2.5, 0.03], [0.7, 0.07, 0.06]).cube(P::Tile, [0.0, 3.5, 0.03], [0.7, 0.07, 0.06]).cube(P::Tile, [-0.42, 3.0, 0.02], [0.18, 3.0, 0.14]).cube(P::Tile, [0.42, 3.0, 0.02], [0.18, 3.0, 0.14]).cube(P::Tile, [0.0, 1.55, 0.04], [1.1, 0.16, 0.26]), place(0.03));
            }
        }
        Layout::Rings => {
            s.model(&m().cube(P::Iron, [0.0, 0.14, 0.0], [w, 0.28, 0.22]).cube(P::Iron, [0.0, 3.2, 0.0], [w, 0.26, 0.20]).cube(P::Iron, [0.0, st.high - 0.16, 0.0], [w, 0.32, 0.3]), place(0.02));
            if (x + y) % 2 == 0 {
                s.model(&m().cube(P::Wood, [-1.5, st.high / 2.0, 0.0], [0.4, st.high, 0.4]).segment(P::Wood, [-1.5, st.high - 1.5, 0.1], [-1.5, st.high - 0.1, 1.4], 0.26), place(0.05));
            }
            if r(1) < 0.3 {
                // Ropes that go up to nothing.
                let mut n = m();
                for i in 0..3 {
                    let u = -0.6 + i as f32 * 0.6;
                    let h = 1.1 + r(9 + i) * 1.0;
                    n = n.cube(P::Sand, [u, (st.high + h) / 2.0, 0.0], [0.045, st.high - h, 0.045]).cube(P::Carpet, [u, h, 0.0], [0.10, 0.42, 0.10]);
                }
                s.model(&n, place(0.5));
            }
        }
        Layout::Islands => {}
        Layout::Snow => {
            // Drifted up against what is left of a wood.
            for k in 0..3 {
                let u = -1.1 + k as f32 * 1.1 + (r(k) - 0.5) * 0.7;
                if r(k + 10) < 0.55 {
                    let (lean, tall) = (r(k + 2) - 0.5, 5.0 + r(k + 5) * 4.0);
                    s.model(&m().segment(P::Wood, [u, 0.0, 0.0], [u + lean, tall, -0.6], 0.26 + r(k + 7) * 0.16).segment(P::Wood, [u + lean * 0.5, tall * 0.5, -0.3], [u + lean + 1.1, tall * 0.74, 0.3], 0.10).segment(P::Wood, [u + lean * 0.6, tall * 0.64, -0.4], [u + lean - 1.2, tall * 0.92, 0.2], 0.09), place(0.0));
                }
                s.model(&m().shard(P::Snow, [u, 0.10, 0.1], [1.2 + r(k + 4) * 0.7, 0.45 + r(k + 8) * 0.4, 0.9]), place(0.15));
            }
        }
        Layout::Flesh => {
            // What sticks out of it is sculpted.
            let piece = if (x + y) % 2 == 0 { 0 } else if r(1) < 0.42 { 1 } else if r(1) < 0.66 { 2 } else { return };
            let turn = Quat::from_rotation_z(if piece == 0 { (r(3) - 0.5) * 0.16 } else { (r(3) - 0.5) * 1.6 });
            let at = if piece == 0 { Vec3::new(-1.3 + r(4) * 0.4, -0.1, 0.0) } else { Vec3::new((r(4) - 0.5) * 0.9, 1.1 + r(5) * 1.5, 0.0) };
            s.pieces.push((super::beings::GROWN + piece, place(0.10) * Transform::from_translation(at).with_rotation(turn).with_scale(Vec3::splat(0.9 + r(6) * 0.25))));
        }
        Layout::Stacks => {
            // Shelves, all the way up, and what was put on them.
            let mut n = m().cube(P::Wood, [-1.45, st.high / 2.0, 0.14], [0.14, st.high, 0.36]).cube(P::Wood, [0.0, 0.12, 0.14], [w, 0.24, 0.40]).cube(P::Wood, [0.0, st.high - 0.2, 0.14], [w, 0.4, 0.44]);
            for i in 0..5 {
                let y = 0.95 + i as f32 * 0.78;
                n = n.cube(P::Wood, [0.0, y, 0.14], [w, 0.07, 0.34]);
                if i > 3 {
                    continue;
                }
                let mut u = -1.30f32;
                let mut k = 0;
                while u < 1.25 {
                    let (thick, tall) = (0.07 + r(60 + i * 12 + k) * 0.10, 0.42 + r(130 + i * 12 + k) * 0.26);
                    if r(200 + i * 12 + k) < 0.62 {
                        let ink = [P::Carpet, P::Navy, P::Wood, P::Rust, P::Shell, P::Sandstone][(r(260 + i * 12 + k) * 6.0) as usize % 6];
                        n = n.cube(ink, [u + thick / 2.0, y - 0.74 + tall / 2.0, 0.18], [thick * 0.9, tall, 0.24]);
                    }
                    u += thick * 1.6 + 0.02;
                    k += 1;
                    if k > 11 {
                        break;
                    }
                }
            }
            if r(2) < 0.12 {
                // The ladder that goes along it.
                n = n.segment(P::Planks, [0.3, 0.0, 0.95], [0.3, 4.6, 0.36], 0.07).segment(P::Planks, [0.9, 0.0, 0.95], [0.9, 4.6, 0.36], 0.07);
                for i in 0..9 {
                    let t = i as f32 / 9.0;
                    n = n.cube(P::Planks, [0.6, 0.3 + t * 4.4, 0.92 - t * 0.56], [0.6, 0.05, 0.05]);
                }
            }
            s.model(&n, place(0.0));
        }
        Layout::Fair => {
            // Hoardings, and bills on them.
            s.model(&m().cube(P::Wood, [-1.5, st.high / 2.0, 0.0], [0.16, st.high, 0.16]).cube(P::Wood, [0.0, 0.2, 0.0], [w, 0.4, 0.10]), place(0.05));
            if r(1) < 0.30 {
                let tilt = (r(2) - 0.5) * 14.0;
                s.model(&m().cube(P::Cream, [0.0, 1.7, 0.0], [0.9, 1.25, 0.03]).rotated([0.0, 0.0, tilt]).cylinder(P::Dark, [0.0, 1.85, 0.02], [0.56, 0.03, 0.56]).rotated([90.0, 0.0, 0.0]).shard(P::Red, [-0.10, 1.92, 0.05], [0.07, 0.07, 0.03]).shard(P::Red, [0.10, 1.92, 0.05], [0.07, 0.07, 0.03]).cube(P::Bone, [0.0, 1.72, 0.05], [0.34, 0.06, 0.02]).cube(P::Carpet, [0.0, 1.28, 0.02], [0.7, 0.14, 0.02]), place(0.10));
            }
        }
    }
}

/// The wall of something that stands in the open, seen from outside or from within.
fn side_of_house(s: &mut Shaper, st: &Style, (a, b): (Vec2, Vec2), out: Vec2, tops: [f32; 2], within: bool, (x, y, side): Place) {
    let turn = Quat::from_rotation_y(f32::atan2(-(b - a).y, (b - a).x));
    let place = |inward: f32| Transform::from_translation(v3((a + b) / 2.0 - out * inward, 0.0)).with_rotation(turn);
    let r = |k: i32| hash3(x * 5 + side, y * 7 + k, 12);
    let fair = st.layout == Layout::Fair;
    let cols = if fair { 5 } else { 1 };
    for i in 0..cols {
        let (u, w) = (i as f32 / cols as f32, (i + 1) as f32 / cols as f32);
        let (p, q) = (a.lerp(b, u), a.lerp(b, w));
        let (hp, hq) = (tops[0] + (tops[1] - tops[0]) * u + 0.03, tops[0] + (tops[1] - tops[0]) * w + 0.03);
        let paint = if !fair { P::Wood } else if i % 2 == 0 { P::Carpet } else { P::Canvas };
        let k = if within { 0.75 } else { 0.95 };
        s.quad([v3(p, 0.0), v3(q, 0.0), v3(q, 1.0), v3(p, 1.0)], paint, [0.45, 0.45, k, k]);
        s.quad([v3(p, 1.0), v3(q, 1.0), v3(q, hq), v3(p, hp)], paint, [k; 4]);
    }
    let m = BlockModel::new;
    let w = CELL + 0.02;
    if fair {
        s.model(&m().segment(P::Concrete, [-1.5, 0.0, 0.0], [-1.5, 3.0, 0.0], 0.07), place(0.03));
        if !within && r(1) < 0.4 {
            // Pegged down.
            s.model(&m().segment(P::Concrete, [0.6, 2.6, 0.1], [0.6, 0.0, 1.0], 0.035).cube(P::Wood, [0.6, 0.12, 1.0], [0.07, 0.3, 0.07]).rotated([20.0, 0.0, 0.0]), place(0.0));
        }
        return;
    }
    // Logs, one on another.
    let mut n = m();
    for i in 0..5 {
        n = n.cylinder(P::Wood, [0.0, 0.30 + i as f32 * 0.62, 0.0], [0.30, w, 0.30]).rotated([0.0, 0.0, 90.0]);
    }
    if r(1) < 0.45 {
        // Lit, and nobody has been in to light it.
        let pane = if r(2) < 0.6 { P::Glow } else { P::Screen };
        n = n.cube(pane, [0.0, 1.65, 0.12], [0.72, 0.72, 0.12]).cube(P::Planks, [0.0, 1.65, 0.19], [0.06, 0.78, 0.06]).cube(P::Planks, [0.0, 1.65, 0.19], [0.78, 0.06, 0.06]);
        for (px, py, sx, sy) in [(0.0, 2.07, 1.0, 0.12), (0.0, 1.23, 1.0, 0.12), (-0.44, 1.65, 0.12, 0.8), (0.44, 1.65, 0.12, 0.8)] {
            n = n.cube(P::Planks, [px, py, 0.18], [sx, sy, 0.10]);
        }
        if !within {
            n = n.cube(P::Snow, [0.0, 1.32, 0.24], [0.9, 0.07, 0.18]);
        }
    }
    s.model(&n, place(0.0));
    if !within {
        s.model(&m().shard(P::Snow, [r(4) - 0.5, 0.06, 0.1], [2.4, 0.5 + r(5) * 0.5, 0.8]), place(0.1));
    }
}

fn facade(s: &mut Shaper, st: &Style, place: &dyn Fn(f32) -> Transform, r: &dyn Fn(i32) -> f32, w: f32) {
    let m = BlockModel::new;
    let beam = |n: BlockModel, x: f32, y: f32, sx: f32, sy: f32| n.cube(P::Wood, [x, y, 0.0], [sx, sy, 0.16]);
    let mut n = beam(beam(beam(m(), 0.0, 2.75, w, 0.22), -1.5, 2.6, 0.22, 5.2), 0.0, 5.0, w, 0.2);
    n = n.cube(P::Rock, [0.0, 0.25, 0.0], [w, 0.5, 0.2]);
    let lit = r(1) < 0.22;
    let pane = if lit { P::Glow } else { P::Screen };
    if r(2) < 0.55 {
        n = n.cube(pane, [0.1, 1.6, 0.02], [0.8, 0.9, 0.08]).cube(P::Wood, [0.1, 1.6, 0.05], [0.06, 0.95, 0.08]).cube(P::Wood, [0.1, 1.6, 0.05], [0.85, 0.06, 0.08]).cube(P::Wood, [0.1, 1.10, 0.08], [1.05, 0.10, 0.22]).cube(P::Wood, [-0.42, 1.6, 0.05], [0.12, 1.0, 0.10]).cube(P::Wood, [0.62, 1.6, 0.05], [0.12, 1.0, 0.10]);
    } else if r(2) < 0.8 {
        n = n.cube(P::Wood, [0.1, 1.05, 0.03], [1.05, 2.1, 0.12]).cube(P::Navy, [0.1, 1.02, 0.08], [0.85, 1.95, 0.08]).shard(P::Gold, [0.40, 1.0, 0.15], [0.04, 0.04, 0.04]).cube(P::Rock, [0.1, 0.06, 0.3], [1.2, 0.12, 0.5]);
    } else {
        n = n.segment(P::Wood, [-1.4, 0.5, 0.02], [0.0, 2.65, 0.02], 0.16).segment(P::Wood, [1.4, 0.5, 0.02], [0.0, 2.65, 0.02], 0.16);
    }
    if r(3) < 0.6 {
        let up = if r(4) < 0.16 { P::Glow } else { P::Screen };
        n = n.cube(up, [0.1, 3.95, 0.02], [0.7, 0.8, 0.08]).cube(P::Wood, [0.1, 3.95, 0.05], [0.06, 0.85, 0.08]).cube(P::Wood, [0.1, 3.95, 0.05], [0.75, 0.06, 0.08]).cube(P::Wood, [0.1, 3.5, 0.08], [0.95, 0.09, 0.2]);
    }
    // The eaves lean out over the street.
    n = n.cube(P::Slate, [0.0, st.high + 0.05, 0.28], [w, 0.12, 1.1]).rotated([32.0, 0.0, 0.0]);
    s.model(&n, place(0.04));
}

/// What fills a cell of its own: pillars, trees, fences, the frames of doors.
fn stands(s: &mut Shaper, floor: &Floor, was: &[Tile], st: &Style, c: IVec2, t: Tile) {
    let at = Transform::from_translation(v3(Floor::middle(c), 0.0));
    let r = |k: i32| hash3(c.x, c.y, 40 + k);
    let m = BlockModel::new;
    let old = floor.index(c).map_or(t, |i| was[i]);
    match t {
        Tile::Pillar => {
            let h = st.high;
            let n = match st.layout {
                Layout::Foundry => m().cube(P::Brick, [0.0, h / 2.0, 0.0], [1.2, h, 1.2]).cube(P::Iron, [0.0, 0.3, 0.0], [1.45, 0.6, 1.45]).cube(P::Iron, [0.0, 2.6, 0.0], [1.32, 0.2, 1.32]).cube(P::Iron, [0.0, h - 0.3, 0.0], [1.6, 0.6, 1.6]),
                Layout::Mirror => m().cylinder(P::Copper, [0.0, h / 2.0, 0.0], [0.95, h, 0.95]).cylinder(P::Gold, [0.0, 0.2, 0.0], [1.4, 0.4, 1.4]).cylinder(P::Gold, [0.0, 2.2, 0.0], [1.05, 0.14, 1.05]).cylinder(P::Gold, [0.0, h - 0.25, 0.0], [1.5, 0.5, 1.5]),
                Layout::Islands => m().cube(P::Dark, [0.0, 1.6, 0.0], [0.9, 3.2 + r(1) * 2.0, 0.9]).rotated([r(2) * 8.0 - 4.0, r(3) * 90.0, r(4) * 8.0 - 4.0]).cube(P::Steel, [0.0, 0.2, 0.0], [1.3, 0.4, 1.3]),
                Layout::Flesh => {
                    s.pieces.push((super::beings::GROWN + 3, at * Transform::from_rotation(Quat::from_rotation_y(r(3) * 6.3)).with_scale(Vec3::new(0.9 + r(4) * 0.3, h / 4.4, 0.9 + r(5) * 0.3))));
                    return;
                }
                Layout::Fair => {
                    // A pole, and lights from it to the next.
                    let mut n = m().cylinder(P::Wood, [0.0, 2.1, 0.0], [0.20, 4.2, 0.20]).cylinder(P::Carpet, [0.0, 1.0, 0.0], [0.23, 0.5, 0.23]).cylinder(P::Carpet, [0.0, 2.2, 0.0], [0.23, 0.5, 0.23]).shard(P::Gold, [0.0, 4.3, 0.0], [0.30, 0.30, 0.30]);
                    for w in [IVec2::X, IVec2::Y] {
                        if floor.tile(c + w * 4) != Tile::Pillar {
                            continue;
                        }
                        let on = |k: i32| hash3(c.x * 9 + k, c.y * 9 + w.x, 77);
                        let at = |t: f32| Vec3::new(w.x as f32 * CELL * 4.0 * t, 4.1 - (t * std::f32::consts::PI).sin() * 0.9, w.y as f32 * CELL * 4.0 * t).to_array();
                        for k in 0..9 {
                            let (a, b) = (at(k as f32 / 9.0), at((k + 1) as f32 / 9.0));
                            n = n.segment(P::Dark, a, b, 0.03);
                            if k > 0 {
                                let ink = if on(k) < 0.22 { P::Dark } else if on(k) < 0.45 { P::Red } else { P::Glow };
                                n = n.shard(ink, [a[0], a[1] - 0.10, a[2]], [0.13, 0.17, 0.13]);
                            }
                        }
                    }
                    n
                }
                Layout::Rings => m().cube(P::Wood, [0.0, h / 2.0, 0.0], [0.7, h, 0.7]).cube(P::Iron, [0.0, 0.3, 0.0], [0.95, 0.6, 0.95]).cube(P::Iron, [0.0, 3.0, 0.0], [0.85, 0.2, 0.85]).segment(P::Wood, [0.0, h - 1.6, 0.0], [1.4, h, 0.0], 0.28).segment(P::Wood, [0.0, h - 1.6, 0.0], [-1.4, h, 0.0], 0.28),
                _ => {
                    let (shaft, foot) = (if st.layout == Layout::Naves { P::Cream } else { st.trim }, if st.layout == Layout::Rooms { P::Rock } else { P::Tile });
                    m().cylinder(shaft, [0.0, h / 2.0, 0.0], [1.0, h, 1.0]).cube(foot, [0.0, 0.14, 0.0], [1.6, 0.28, 1.6]).cylinder(foot, [0.0, 0.42, 0.0], [1.3, 0.28, 1.3]).cylinder(foot, [0.0, h - 0.65, 0.0], [1.3, 0.24, 1.3]).cube(foot, [0.0, h - 0.27, 0.0], [1.7, 0.54, 1.7])
                }
            };
            s.model(&n, at);
        }
        Tile::Tree if st.town => {}
        // The trees themselves are those of the town (`dress`).
        Tile::Tree if st.layout == Layout::Snow => s.model(&m().shard(P::Snow, [0.0, 0.05, 0.0], [1.7, 0.6 + r(1) * 0.4, 1.7]), at),
        Tile::Tree => {
            // Trunks that go up out of the light.
            let k = 0.8 + r(1) * 0.5;
            let lean = Vec2::new(r(2) - 0.5, r(3) - 0.5) * 1.6;
            let mut n = m().segment(P::Wood, [0.0, -0.1, 0.0], [lean.x * 0.4, 5.0, lean.y * 0.4], 0.62 * k).segment(P::Wood, [lean.x * 0.4, 4.9, lean.y * 0.4], [lean.x * 1.6, 11.0, lean.y * 1.6], 0.46 * k);
            for i in 0..4 {
                let a = i as f32 * 1.57 + r(4) * 3.0;
                n = n.segment(P::Wood, [a.cos() * 0.1, 0.55, a.sin() * 0.1], [a.cos() * 1.0, -0.08, a.sin() * 1.0], 0.24 * k).segment(P::Wood, [lean.x * 0.3, 3.6 + i as f32 * 0.7, lean.y * 0.3], [a.cos() * 2.4, 5.6 + i as f32 * 0.6, a.sin() * 2.4], 0.16);
                n = n.shard(P::Leaf, [a.cos() * 2.4, 5.8 + i as f32 * 0.6, a.sin() * 2.4], [1.3, 0.6, 1.3]);
            }
            if r(8) < 0.35 {
                n = n.cone(P::Aether, [0.36, 1.1, 0.12], [0.34, 0.12, 0.34]).cone(P::Aether, [0.34, 1.45, -0.1], [0.26, 0.10, 0.26]).cone(P::Aether, [-0.36, 0.8, 0.1], [0.24, 0.09, 0.24]);
            }
            s.model(&n, at);
        }
        Tile::Fence => {
            let runs = floor.tile(c + IVec2::X) == Tile::Fence || floor.tile(c - IVec2::X) == Tile::Fence;
            let mut n = m();
            for i in 0..3 {
                n = n.cube(P::Wood, [-1.0 + i as f32, 0.55, 0.0], [0.14, 1.1 + hash3(c.x, i, 5) * 0.1, 0.14]);
            }
            n = n.cube(P::Wood, [0.0, 0.85, 0.05], [3.0, 0.12, 0.06]).rotated([0.0, 0.0, 1.5]).cube(P::Wood, [0.0, 0.45, 0.05], [3.0, 0.12, 0.06]).rotated([0.0, 0.0, -1.0]);
            s.model(&n, at.with_rotation(Quat::from_rotation_y(if runs { 0.0 } else { std::f32::consts::FRAC_PI_2 })));
        }
        Tile::Door | Tile::Locked | Tile::Gate | Tile::Open => {
            let turned = across(floor, c);
            let house = roofed(floor, st, c);
            let h = if house { ridge(floor, st, c) } else { st.high };
            let (post, lintel) = (match st.layout {
                Layout::Naves => P::Tile,
                Layout::Streets | Layout::Wood | Layout::Rings => P::Wood,
                Layout::Mirror => P::Gold,
                Layout::Foundry => P::Iron,
                Layout::Snow | Layout::Stacks | Layout::Fair => P::Wood,
                Layout::Flesh => P::Bone,
                _ => P::Slate,
            }, match st.layout {
                Layout::Snow if house => P::Wood,
                Layout::Stacks => P::Wood,
                _ => st.walls,
            });
            let mut n = m().cube(post, [-1.36, DOOR_HIGH / 2.0, 0.0], [0.34, DOOR_HIGH, 0.7]).cube(post, [1.36, DOOR_HIGH / 2.0, 0.0], [0.34, DOOR_HIGH, 0.7]).cube(post, [0.0, DOOR_HIGH + 0.14, 0.0], [3.06, 0.34, 0.8]);
            // The wall goes on behind the frame, and into the rock on every side of it, however
            // far that wanders: nothing is seen between them.
            let into = 0.06 + st.rough;
            let up = if house { DOOR_HIGH + 0.55 } else { h } + if house { 0.0 } else if st.ceiling { st.rough * 0.5 + 0.05 } else { 1.6 };
            n = n.cube(lintel, [0.0, (up + DOOR_HIGH) / 2.0 + 0.12, 0.0], [3.0 + into * 2.0, up - DOOR_HIGH - 0.2, 0.5]);
            for side in [-1.0, 1.0] {
                n = n.cube(lintel, [side * (1.4 + into / 2.0), DOOR_HIGH / 2.0 + 0.1, 0.0], [0.2 + into, DOOR_HIGH + 0.3, 0.5]);
            }
            if old == Tile::Hidden {
                for i in 0..7 {
                    n = n.shard(st.walls, [r(i) * 2.4 - 1.2, 0.08, r(i + 9) * 1.6 - 0.8], [0.2 + r(i + 20) * 0.2, 0.16, 0.2]);
                }
            }
            s.model(&n, at.with_rotation(Quat::from_rotation_y(turned)));
        }
        _ => {}
    }
}

/// How a door stands: turned so that it shuts the way through.
pub(super) fn across(floor: &Floor, c: IVec2) -> f32 {
    let open = |w: IVec2| floor.tile(c + w).sees();
    let east = u8::from(open(IVec2::X)) + u8::from(open(-IVec2::X));
    let south = u8::from(open(IVec2::Y)) + u8::from(open(-IVec2::Y));
    if east > south { std::f32::consts::FRAC_PI_2 } else { 0.0 }
}

fn leaves(art: &Art, meshes: &mut Assets<Mesh>) -> Leaves {
    let m = BlockModel::new;
    let plank = |gold: bool| {
        // The two leaves meet, and a strip covers where they do.
        let mut n = m().cube(P::Wood, [0.59, DOOR_HIGH / 2.0 - 0.005, 0.0], [1.198, DOOR_HIGH + 0.01, 0.11]).cube(P::Iron, [1.165, DOOR_HIGH / 2.0, 0.0], [0.05, DOOR_HIGH - 0.02, 0.15]);
        for (y, k) in [(0.5, 0.16), (2.1, 0.16)] {
            n = n.cube(P::Iron, [0.55, y, 0.0], [1.08, k, 0.17]);
        }
        for i in 0..4 {
            n = n.cube(P::Dark, [0.12 + i as f32 * 0.29, DOOR_HIGH / 2.0, 0.0], [0.02, DOOR_HIGH - 0.1, 0.125]);
        }
        n = n.cylinder(P::Iron, [1.0, 1.15, 0.0], [0.17, 0.26, 0.17]).rotated([90.0, 0.0, 0.0]);
        if gold { n.cube(P::Gold, [1.08, 1.3, 0.0], [0.26, 0.4, 0.28]).cube(P::Iron, [0.6, 1.3, 0.0], [1.1, 0.1, 0.22]) } else { n }
    };
    let mut gate = m();
    for i in 0..7 {
        let x = -1.05 + i as f32 * 0.35;
        gate = gate.cube(P::Iron, [x, DOOR_HIGH / 2.0, 0.0], [0.085, DOOR_HIGH, 0.085]).cone(P::Iron, [x, 0.0, 0.0], [0.09, 0.2, 0.09]).rotated([180.0, 0.0, 0.0]);
    }
    for i in 0..4 {
        gate = gate.cube(P::Iron, [0.0, 0.5 + i as f32 * 0.62, 0.0], [2.4, 0.08, 0.11]);
    }
    let mut crack = m();
    let mut p = [0.1f32, 0.2, 0.0];
    for i in 0..6 {
        let q = [(hash3(i, 3, 3) - 0.5) * 0.9, p[1] + 0.36, 0.0];
        crack = crack.segment(P::White, p, q, 0.03);
        p = q;
    }
    Leaves { door: art.bake(&plank(false), meshes), locked: art.bake(&plank(true), meshes), gate: art.bake(&gate, meshes), crack: art.bake(&crack, meshes) }
}

#[allow(clippy::too_many_arguments)]
pub fn build(
    mut commands: Commands, play: Res<Play>, skin: Res<super::actors::Flesh>, mut stage: ResMut<Stage>, art: Res<Art>, surfaces: Res<Surfaces>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>,
    mut bones: ResMut<Assets<SkinnedMeshInverseBindposes>>, mut hinges: Query<&mut Hinge>, mut rung: Query<&mut Rung>, mut seen: Query<&mut Visibility>, mut works: ResMut<super::lod::Works>, mut people: Query<&mut Someone>,
) {
    let Some(floor) = play.floor() else { return };
    let enter = play.fx.contains(&Fx::Enter) || !stage.built;
    let stage = &mut *stage;
    if stage.leaf.is_none() {
        stage.leaf = Some(leaves(&art, &mut meshes));
        stage.water = Some(materials.add(StandardMaterial { base_color: Color::srgba(0.20, 0.27, 0.27, 0.86), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.30, metallic: 0.0, reflectance: 0.35, ..default() }));
    }
    let st = style(floor);
    if stage.trees.is_empty() && (st.town || st.layout == Layout::Snow) {
        for n in 0..6 {
            let [near, mid, far] = [0, 1, 2].map(|k| village::tree(n, k).bake(&mut meshes));
            if let (Some(a), Some(b), Some(c)) = (&near.lit, &mid.lit, &far.lit) {
                works.keep([a, a, b, b, c, c]);
            }
            stage.trees.push(near);
        }
    }
    let began = std::time::Instant::now();
    if enter {
        stage.built = true;
        for e in stage.all.drain(..).chain(stage.squares.drain().flat_map(|(_, e)| e)) {
            commands.entity(e).despawn();
        }
        (stage.props, stage.doors, stage.lamps) = (Vec::new(), Vec::new(), Vec::new());
        stage.was.clone_from(&floor.tiles);
        stage.now.clear();
        put_props(&mut commands, stage, floor, &st, &mut Makes { art: &art, meshes: &mut meshes, play: &play, skin: &skin, bones: &mut bones });
        let props = began.elapsed();
        put_doors(&mut commands, stage, floor, &art);
        dress(&mut commands, stage, floor, &st, &art, &mut meshes, &skin);
        debug!("props took {props:?}, dressing {:?}", began.elapsed() - props);
        if st.town {
            // Each house by itself, so that those behind one's back are not drawn. They are the
            // same every time one comes home, so they are only built once.
            if stage.homes.is_empty() {
                for n in 0..=town::HOUSES.len() {
                    let mut s = Shaper { art: &art, lit: MeshBuilder::default(), firm: None, glow: MeshBuilder::default(), skulls: Vec::new(), pieces: Vec::new() };
                    match town::HOUSES.get(n) {
                        Some(h) => village::house(&mut s, &mut stage.home_lamps, *h, n as i32),
                        None => village::chapel(&mut s, &mut stage.home_lamps),
                    }
                    stage.homes.push((s.lit.build_parts().into_iter().map(|m| meshes.add(m)).collect(), (!s.glow.is_empty()).then(|| meshes.add(s.glow.build()))));
                }
            }
            stage.lamps.extend(&stage.home_lamps);
            for (lit, glow) in &stage.homes {
                for part in lit {
                    stage.all.push(commands.spawn((Mesh3d(part.clone()), MeshMaterial3d(surfaces.material.clone()), Transform::IDENTITY, super::lod::Closely(1.8))).id());
                }
                if let Some(glow) = glow {
                    stage.all.push(commands.spawn((Mesh3d(glow.clone()), MeshMaterial3d(art.unlit.clone()), Transform::IDENTITY, NotShadowCaster, super::lod::AtMost(1))).id());
                }
            }
        }
    }
    let (gw, gh) = (floor.w.div_euclid(SQUARE) + 1, floor.h.div_euclid(SQUARE) + 1);
    let changed: Vec<IVec2> = if stage.now.len() == floor.tiles.len() {
        (0..floor.tiles.len()).filter(|i| stage.now[*i] != floor.tiles[*i]).map(|i| IVec2::new(i as i32 % floor.w, i as i32 / floor.w)).collect()
    } else {
        Vec::new()
    };
    if enter || !changed.is_empty() {
        let mut redo: Vec<(i32, i32)> = if enter {
            (0..gh).flat_map(|y| (0..gw).map(move |x| (x, y))).collect()
        } else {
            changed.iter().flat_map(|c| [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)].map(|(x, y)| ((c.x + x).div_euclid(SQUARE), (c.y + y).div_euclid(SQUARE)))).collect()
        };
        redo.sort_unstable();
        redo.dedup();
        for (x, y) in redo {
            for e in stage.squares.remove(&(x, y)).unwrap_or_default() {
                commands.entity(e).despawn();
            }
            let mut s = Shaper { art: &art, lit: MeshBuilder::default(), firm: None, glow: MeshBuilder::default(), skulls: Vec::new(), pieces: Vec::new() };
            s.firm = Some(MeshBuilder::default());
            let mut water = MeshBuilder::default();
            draw_square(&mut s, &mut water, floor, &stage.was, &st, x, y);
            let mut made = Vec::new();
            for at in s.skulls.drain(..) {
                let skull = stage.skull.get_or_insert_with(|| super::beings::kept().bake(&mut meshes));
                let e = commands.spawn(at).id();
                skin.spawn(&mut commands, e, skull, &art);
                made.push(e);
            }
            for (n, at) in s.pieces.drain(..) {
                let e = commands.spawn(at).id();
                skin.spawn(&mut commands, e, &stage.dressing[n], &art);
                made.push(e);
            }
            if let Some(firm) = s.firm.take().filter(|f| !f.is_empty()) {
                made.push(commands.spawn((Mesh3d(meshes.add(firm.build())), MeshMaterial3d(surfaces.material.clone()), Transform::IDENTITY, super::lod::AsItIs, bevy::camera::visibility::RenderLayers::layer(0))).id());
            }
            for part in (!s.lit.is_empty()).then(|| s.lit.build_parts()).into_iter().flatten() {
                made.push(commands.spawn((Mesh3d(meshes.add(part)), MeshMaterial3d(surfaces.material.clone()), Transform::IDENTITY, super::lod::AtMost(if st.town { 4 } else { 3 }))).id());
            }
            if !s.glow.is_empty() {
                made.push(commands.spawn((Mesh3d(meshes.add(s.glow.build())), MeshMaterial3d(art.unlit.clone()), Transform::IDENTITY, NotShadowCaster, super::lod::AtMost(1))).id());
            }
            if !water.is_empty() {
                let material = stage.water.clone().expect("it was made above");
                made.push(commands.spawn((Mesh3d(meshes.add(water.build())), MeshMaterial3d(material), Transform::IDENTITY, NotShadowCaster)).id());
            }
            if st.town {
                // Cobbles and grass, in smaller squares, and only underfoot.
                const PART: i32 = SQUARE / 2;
                for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let mut s = Shaper { art: &art, lit: MeshBuilder::default(), firm: None, glow: MeshBuilder::default(), skulls: Vec::new(), pieces: Vec::new() };
                    for c in (0..PART * PART).map(|k| IVec2::new(x * SQUARE + i * PART + k % PART, y * SQUARE + j * PART + k / PART)) {
                        village::underfoot(&mut s, floor, c);
                    }
                    if !s.lit.is_empty() {
                        made.push(commands.spawn((Mesh3d(meshes.add(s.lit.build())), MeshMaterial3d(surfaces.material.clone()), Transform::IDENTITY, NotShadowCaster, super::lod::Reach(19.0))).id());
                    }
                }
            }
            stage.squares.insert((x, y), made);
        }
        stage.now.clone_from(&floor.tiles);
    }
    if enter {
        if floor.hall.is_some() && let Some(lord) = play.game.as_ref().and_then(|g| g.foes.iter().find(|f| f.kind.is_lord()).map(|f| f.kind)).or(Some(REGIONS[floor.region].lord)) {
            let mut s = Shaper { art: &art, lit: MeshBuilder::default(), firm: None, glow: MeshBuilder::default(), skulls: Vec::new(), pieces: Vec::new() };
            super::hall::dress(&mut s, floor, st.high, st.ceiling);
            for part in (!s.lit.is_empty()).then(|| s.lit.build_parts()).into_iter().flatten() {
                stage.all.push(commands.spawn((Mesh3d(meshes.add(part)), MeshMaterial3d(surfaces.material.clone()), Transform::IDENTITY, super::lod::AtMost(3))).id());
            }
            if st.ceiling {
                stage.lamps.extend(super::hall::high_lamp(floor, st.high, crate::data::lords::entrance(lord)));
            }
        }
        info!("floor {} built in {:?}", floor.number, began.elapsed());
    }
    // Doors and lids go where the rules say they are.
    for (e, cell, was) in &stage.doors {
        let open = floor.tile(*cell) == Tile::Open;
        if let Ok(mut h) = hinges.get_mut(*e) {
            h.to = f32::from(u8::from(open));
        } else if *was == Tile::Hidden && let Ok(mut v) = seen.get_mut(*e) {
            let felt = play.game.as_ref().is_some_and(|g| g.drafts().contains(cell));
            v.set_if_neq(if felt && !open { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
    // What was not there when one came in is stood there now, and what is gone is taken away.
    let same = stage.props.len() == floor.props.len() && stage.props.iter().zip(&floor.props).all(|(s, p)| (s.prop, s.at) == (p.prop, p.at));
    if !same {
        let whose = who_stands(&stage.props.iter().map(|s| (s.prop, s.at)).collect::<Vec<_>>(), &floor.props);
        let mut old: Vec<Option<Stood>> = std::mem::take(&mut stage.props).into_iter().map(Some).collect();
        for (i, (p, was)) in floor.props.iter().zip(whose).enumerate() {
            let stood = match was.and_then(|k| old[k].take()) {
                Some(stood) => {
                    if let Ok(mut who) = people.get_mut(stood.root) {
                        who.prop = i;
                    }
                    stood
                }
                None => put_prop(&mut commands, stage, floor, &st, (i, p), &mut Makes { art: &art, meshes: &mut meshes, play: &play, skin: &skin, bones: &mut bones }),
            };
            stage.props.push(stood);
        }
        for gone in old.into_iter().flatten() {
            stage.all.retain(|e| *e != gone.root);
            commands.entity(gone.root).despawn();
        }
    }
    let given = play.game.as_ref().is_some_and(|g| g.has_been_given());
    for (Stood { handle: e, used, rims, .. }, p) in stage.props.iter_mut().zip(&floor.props) {
        if p.prop == Prop::Watcher && let Ok(mut h) = hinges.get_mut(*e) {
            // The short way round to where it is to look.
            let to = h.on + short_way(p.yaw - h.on);
            if (h.to - to).abs() > 1e-3 {
                h.to = to;
            }
            continue;
        }
        if p.prop == Prop::Hand && let Ok(mut v) = seen.get_mut(*e) {
            // Whoever has taken something from it has let go of it.
            v.set_if_neq(if given { Visibility::Hidden } else { Visibility::Inherited });
            continue;
        }
        if *used == p.used {
            continue;
        }
        *used = p.used;
        if goes(p.prop) && let Ok(mut v) = seen.get_mut(*e) {
            *v = Visibility::Hidden;
        }
        for rim in rims {
            if let Ok(mut v) = seen.get_mut(*rim) {
                *v = if p.used { Visibility::Hidden } else { Visibility::Inherited };
            }
        }
        if let Ok(mut h) = hinges.get_mut(*e) {
            h.to = f32::from(u8::from(p.used));
        }
        if let Ok(mut r) = rung.get_mut(*e) {
            r.0 = 6.0;
        }
    }
    // Those that can be rung again and again swing each time.
    for fx in &play.fx {
        let Fx::Sound(Snd::LowBell | Snd::MidBell | Snd::HighBell, Some(at)) = fx else { continue };
        let near = stage.props.iter().zip(&floor.props).find(|(_, p)| matches!(p.prop, Prop::Chime(_)) && p.at.distance(*at) < 0.5);
        if let Some((stood, _)) = near && let Ok(mut r) = rung.get_mut(stood.handle) {
            r.0 = 6.0;
        }
    }
}

fn put_doors(commands: &mut Commands, stage: &mut Stage, floor: &Floor, art: &Art) {
    let l = stage.leaf.clone().expect("they are made first");
    for (i, t) in floor.tiles.iter().enumerate() {
        let c = IVec2::new(i as i32 % floor.w, i as i32 / floor.w);
        let turned = Quat::from_rotation_y(across(floor, c));
        let at = v3(Floor::middle(c), 0.0);
        match t {
            Tile::Door | Tile::Locked => {
                for side in [1.0f32, -1.0] {
                    let base = turned * Vec3::new(-1.19 * side, 0.0, 0.0) + at;
                    let hold = commands.spawn((Transform::from_translation(base).with_rotation(turned * Quat::from_rotation_y(if side > 0.0 { 0.0 } else { std::f32::consts::PI })), Visibility::Inherited)).id();
                    let e = commands.spawn((Transform::IDENTITY, Hinge { axis: Vec3::Y, turn: -1.75 * side, slide: Vec3::ZERO, base: Vec3::ZERO, on: 0.0, to: 0.0, speed: 7.0 })).id();
                    art.spawn(commands, e, if *t == Tile::Door { &l.door } else { &l.locked });
                    commands.entity(hold).add_child(e);
                    stage.all.push(hold);
                    stage.doors.push((e, c, *t));
                }
            }
            Tile::Gate => {
                let e = commands.spawn((Transform::from_translation(at).with_rotation(turned), Hinge { axis: Vec3::Y, turn: 0.0, slide: Vec3::Y * (DOOR_HIGH - 0.15), base: at, on: 0.0, to: 0.0, speed: 2.2 })).id();
                art.spawn(commands, e, &l.gate);
                stage.all.push(e);
                stage.doors.push((e, c, *t));
            }
            Tile::Hidden => {
                for way in AROUND.iter().filter(|w| floor.tile(c + **w).walks()) {
                    let out = way.as_vec2();
                    let e = commands.spawn(Transform::from_translation(at + v3(out * (CELL / 2.0 + 0.12), 0.0)).with_rotation(Quat::from_rotation_y(f32::atan2(out.x, out.y)))).id();
                    art.spawn(commands, e, &l.crack);
                    commands.entity(e).insert(Visibility::Hidden);
                    stage.all.push(e);
                    stage.doors.push((e, c, *t));
                }
            }
            _ => {}
        }
    }
}

/// Whether there is anything to be had from it, and so a line round it; and of which colour.
fn had(p: Prop) -> Option<Rim> {
    Some(match p {
        Prop::Key | Prop::Chest { rich: false } => Rim::Gold,
        Prop::Chest { rich: true } => Rim::Rare(4),
        Prop::Casket(_) => Rim::Rare(3),
        Prop::Lever | Prop::Quest(_) | Prop::Leaf(_) => Rim::Wanted,
        _ => return None,
    })
}

/// What props are made with.
struct Makes<'a> {
    art: &'a Art,
    meshes: &'a mut Assets<Mesh>,
    play: &'a Play,
    skin: &'a super::actors::Flesh,
    bones: &'a mut Assets<SkinnedMeshInverseBindposes>,
}

fn put_props(commands: &mut Commands, stage: &mut Stage, floor: &Floor, st: &Style, with: &mut Makes) {
    // Whoever is new here is sculpted all at once, one to a thread.
    let new: Vec<_> = floor.props.iter().filter_map(|p| match p.prop { Prop::Person(w) if !stage.folk.contains_key(&w) => Some(w), _ => None }).collect();
    super::beings::gather(&new);
    for (i, p) in floor.props.iter().enumerate() {
        let stood = put_prop(commands, stage, floor, st, (i, p), with);
        stage.props.push(stood);
    }
}

/// Stands one prop where it is to be: which of the floor's it is, and what.
fn put_prop(commands: &mut Commands, stage: &mut Stage, floor: &Floor, st: &Style, (i, p): (usize, &Placed), with: &mut Makes) -> Stood {
    let Makes { art, meshes, play, skin, bones } = with;
    let (art, play, skin) = (*art, *play, *skin);
    let region = &REGIONS[floor.region];
    let warm = if st.town { [1.0, 0.60, 0.26] } else { region.lamp };
    let wet = if floor.tile_at(p.at) == Tile::Water { -0.30 } else { 0.0 };
    let at = v3(p.at, wet);
    let turn = Quat::from_rotation_y(p.yaw);
    let mut lamp = |up: f32, color, power, reach| stage.lamps.push(Lamp { at: at + Vec3::Y * up, color, power, reach });
    match p.prop {
        // Nobody fills all of them any more.
        Prop::Lamp if st.town => if i % 5 != 3 { lamp(2.7, warm, if i % 4 == 1 { 0.55 } else { 0.85 }, 12.0) },
        Prop::Lamp => lamp(1.7, warm, 1.0, 11.0),
        Prop::Event(_) => lamp(0.9, [1.0, 0.6, 0.25], 0.6, 7.0),
        Prop::Spring => lamp(1.1, [0.4, 0.9, 1.0], 0.7, 7.0),
        Prop::Down | Prop::Aside(_) | Prop::Up => {
            // One lamp over it, and one that is where it goes: cold below, warm above.
            let color = match p.prop {
                Prop::Aside(k) => REGIONS[(crate::data::regions::COUNT + usize::from(k)) % REGIONS.len()].lamp,
                Prop::Up => [1.0, 0.66, 0.32],
                _ => [0.45, 0.80, 0.92],
            };
            let mut put = |x: f32, y: f32, z: f32, power, reach| stage.lamps.push(Lamp { at: at + turn * Vec3::new(x, y, z), color, power, reach });
            if p.prop == Prop::Up {
                put(0.0, 1.5, -1.7, 0.45, 6.5);
                put(0.0, 4.4, 0.7, 0.4, 4.0);
            } else {
                put(0.0, 1.5, 0.6, 0.5, 7.0);
                put(0.0, -1.5, 0.4, 0.6, 4.0);
            }
        }
        Prop::Bell(_) | Prop::Heartbell => lamp(2.2, [1.0, 0.85, 0.5], 0.6, 8.0),
        Prop::Hand => lamp(1.1, [0.80, 0.78, 1.0], 0.5, 6.0),
        Prop::Mouth(_) => lamp(0.9, [0.62, 0.50, 1.0], 0.45, 6.0),
        Prop::Key => lamp(1.0, [1.0, 0.66, 0.22], 0.35, 4.5),
        Prop::Leaf(_) => lamp(0.3, [0.85, 0.95, 0.75], 0.10, 2.6),
        Prop::Casket(_) => lamp(0.9, [0.62, 0.55, 1.0], 0.45, 6.0),
        Prop::Quest(_) => lamp(1.2, [1.0, 0.75, 0.35], 0.6, 6.0),
        Prop::Bed | Prop::SmallBed => lamp(1.1, [1.0, 0.65, 0.3], 0.5, 6.0),
        _ => {}
    }
    if let Prop::Person(who) = p.prop {
        let asleep = play.game.as_ref().is_some_and(|g| town::people(&g.save).iter().any(|(w, awake)| *w == who && !awake));
        let body = if who == crate::data::story::Who::Wren { crate::data::foes::Body::Child } else { crate::data::foes::Body::Man };
        let hide = stage.folk.entry(who).or_insert_with(|| hide(&super::beings::someone(who), body, meshes, bones));
        let (doll, scale) = (Puppet::new(commands, hide, &skin.0, art), hide.scale);
        let root = doll.root;
        commands.entity(root).insert((Transform::from_translation(at).with_rotation(turn).with_scale(Vec3::splat(scale)), Visibility::Inherited, Someone { prop: i, who, doll, asleep }));
        stage.all.push(root);
        return Stood { prop: p.prop, at: p.at, root, handle: root, used: p.used, rims: Vec::new() };
    }
    // Each kind of thing is sculpted once, however many of it there are.
    let relic = stage.relics.entry(format!("{:?}{}{:?}", kind_of(p.prop), st.town, st.trim)).or_insert_with(|| match super::relics::relic(p.prop, st.town, floor.region) {
        Some((still, moving)) => {
            let rims = if had(p.prop).is_some() { [still.rim(RIM, meshes), moving.as_ref().and_then(|(_, m)| m.rim(RIM, meshes))] } else { [None, None] };
            Relic { rims, still: still.bake(meshes), moving: moving.map(|(at, m)| (at, m.bake(meshes))), cast: true }
        }
        None => {
            let thing = models::prop(p.prop, st.town);
            Relic { rims: [None, None], still: art.bake(&thing.model, meshes), moving: thing.moving.as_ref().map(|(at, m)| (*at, art.bake(m, meshes))), cast: false }
        }
    }).clone();
    let Relic { still, moving, cast, rims } = relic;
    // A key is larger than a key is: it has to be found.
    const FOUND: f32 = 1.5;
    let (at, size) = if p.prop == Prop::Key { (at - Vec3::Y * 0.30, FOUND) } else { (at, 1.0) };
    let root = commands.spawn(Transform::from_translation(at).with_rotation(turn).with_scale(Vec3::splat(size))).id();
    if cast { skin.spawn(commands, root, &still, art) } else { art.spawn(commands, root, &still) }
    stage.all.push(root);
    let mut handle = root;
    if let Some((joint, model)) = moving {
        let e = commands.spawn(Transform::from_translation(joint)).id();
        if cast { skin.spawn(commands, e, &model, art) } else { art.spawn(commands, e, &model) }
        commands.entity(root).add_child(e);
        let hinge = |turn: f32| Hinge { axis: Vec3::X, turn, slide: Vec3::ZERO, base: joint, on: f32::from(u8::from(p.used)), to: f32::from(u8::from(p.used)), speed: 6.0 };
        match p.prop {
            Prop::Chest { .. } | Prop::Casket(_) => { commands.entity(e).insert(hinge(1.9)); }
            // The flame waits under the floor.
            Prop::Taper => { commands.entity(e).insert(Hinge { slide: Vec3::Y * 3.0, speed: 30.0, ..hinge(0.0) }); }
            Prop::Lever => { commands.entity(e).insert(hinge(1.5)); }
            _ => { commands.entity(e).insert(Rung(0.0)); }
        }
        handle = e;
    }
    let [still, moving] = rims;
    let rims: Vec<Entity> = had(p.prop).map_or(Vec::new(), |which| [(root, still), (handle, moving)].into_iter().filter_map(|(on, rim)| rim.map(|rim| skin.1.spawn(commands, on, &rim, which))).collect());
    if p.used {
        for rim in &rims {
            commands.entity(*rim).insert(Visibility::Hidden);
        }
    }
    if matches!(p.prop, Prop::Key | Prop::Quest(_)) {
        commands.entity(root).insert(Spins);
    }
    if p.used && goes(p.prop) {
        commands.entity(root).insert(Visibility::Hidden);
    }
    if p.prop == Prop::Watcher {
        commands.entity(root).insert(Hinge { axis: Vec3::Y, turn: 1.0, slide: Vec3::ZERO, base: at, on: p.yaw, to: p.yaw, speed: 5.0 });
    }
    Stood { prop: p.prop, at: p.at, root, handle, used: p.used, rims }
}

/// The dead, and what has been done with them, along the walls and overhead.
fn dress(commands: &mut Commands, stage: &mut Stage, floor: &Floor, st: &Style, art: &Art, meshes: &mut Assets<Mesh>, skin: &super::actors::Flesh) {
    use super::beings::{CANDLES, HUNG, dressed_all};
    if st.town {
        return dress_town(commands, stage, floor, art, meshes, skin);
    }
    if stage.dressing.is_empty() {
        stage.dressing = dressed_all().map(|s| s.bake(meshes)).collect();
    }
    let seed = i32::from(floor.number) * 131;
    let own = match st.layout {
        Layout::Snow => Some(0),
        Layout::Flesh => Some(2),
        Layout::Stacks => Some(4),
        Layout::Fair => Some(6),
        _ => None,
    }.map(|k| k + super::beings::ASIDE);
    if st.layout == Layout::Snow {
        for c in (0..floor.w * floor.h).map(|i| IVec2::new(i % floor.w, i / floor.w)).filter(|c| floor.tile(*c) == Tile::Tree) {
            let r = |k: i32| hash3(c.x, c.y, 220 + k);
            let e = commands.spawn(Transform::from_translation(v3(Floor::middle(c), -0.05)).with_rotation(Quat::from_rotation_y(r(1) * 6.3)).with_scale(Vec3::splat(0.95 + r(2) * 0.6))).id();
            skin.spawn(commands, e, &stage.trees[(r(0) * 6.0) as usize % 6].clone(), art);
            stage.all.push(e);
        }
    }
    if st.layout == Layout::Fair {
        for c in (0..floor.w * floor.h).map(|i| IVec2::new(i % floor.w, i / floor.w)).filter(|c| floor.tile(*c) == Tile::Pillar && (c.x + c.y) % 3 == 0) {
            stage.lamps.push(Lamp { at: v3(Floor::middle(c), 3.6), color: if hash3(c.x, c.y, 78) < 0.3 { [1.0, 0.30, 0.22] } else { [1.0, 0.66, 0.34] }, power: 0.5, reach: 9.0 });
        }
    }
    for y in 1..floor.h - 1 {
        for x in 1..floor.w - 1 {
            let c = IVec2::new(x, y);
            if floor.tile(c) != Tile::Floor {
                continue;
            }
            let r = hash3(x + seed, y, 41);
            let middle = (c.as_vec2() + 0.5) * CELL;
            let wall = crate::sim::map::AROUND.into_iter().find(|w| matches!(floor.tile(c + *w), Tile::Rock) || own.is_some() && floor.tile(c + *w) == Tile::House);
            let pick = (hash3(x, y + seed, 43) * 97.0) as usize;
            let (n, at, yaw) = if let Some((own, w)) = own.zip(wall).filter(|_| r < 0.075) {
                (own + pick % 2, v3(middle + w.as_vec2() * 0.75, 0.0), toward(-w.as_vec2()))
            } else if let Some(w) = wall.filter(|_| r < if own.is_some() { 0.10 } else { 0.085 }) {
                let ground = [0usize, 2, CANDLES, 4, 5, 8, 1, 2, CANDLES];
                (ground[pick % ground.len()], v3(middle + w.as_vec2() * 1.02, 0.0), toward(-w.as_vec2()))
            } else if st.ceiling && r > 0.978 {
                let n = HUNG[pick % 2];
                // Out of the way of heads.
                if st.high < if n == HUNG[0] { 4.7 } else { 3.3 } {
                    continue;
                }
                (n, v3(middle, st.high), r * 900.0)
            } else {
                continue;
            };
            if floor.props.iter().any(|p| p.at.distance(middle) < 2.4) {
                continue;
            }
            let e = commands.spawn(Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw + (hash3(x, y, 47) - 0.5) * 0.5)).with_scale(Vec3::splat(0.92 + hash3(x, y, 49) * 0.2))).id();
            skin.spawn(commands, e, &stage.dressing[n], art);
            stage.all.push(e);
            if n == CANDLES || n == 8 {
                stage.lamps.push(Lamp { at: at + Vec3::Y * 0.35, color: [1.0, 0.62, 0.28], power: 0.42, reach: 5.5 });
            }
        }
    }
}

/// Dead trees, what was left out, and washing over the lanes.
fn dress_town(commands: &mut Commands, stage: &mut Stage, floor: &Floor, art: &Art, meshes: &mut Assets<Mesh>, skin: &super::actors::Flesh) {
    if stage.junk.is_empty() {
        stage.junk = (0..village::JUNK).map(|n| village::junk(n).bake(meshes)).collect();
        stage.lines = village::lines().into_iter().enumerate().filter(|(i, _)| i % 2 == 0).map(|(i, (a, b))| village::washing(a, b, i as i32).bake(meshes)).collect();
    }
    let mut stand = |stage: &mut Stage, baked: &Baked, at: Transform| {
        let e = commands.spawn(at).id();
        skin.spawn(commands, e, baked, art);
        stage.all.push(e);
    };
    for line in stage.lines.clone() {
        stand(stage, &line, Transform::IDENTITY);
    }
    for y in 1..floor.h - 1 {
        for x in 1..floor.w - 1 {
            let c = IVec2::new(x, y);
            let r = |k: i32| hash3(x, y, 200 + k);
            let middle = (c.as_vec2() + 0.5) * CELL;
            match floor.tile(c) {
                Tile::Tree => {
                    let tree = stage.trees[(r(0) * 6.0) as usize % 6].clone();
                    stand(stage, &tree, Transform::from_translation(v3(middle, -0.05)).with_rotation(Quat::from_rotation_y(r(1) * 6.3)).with_scale(Vec3::splat(0.85 + r(2) * 0.55)));
                }
                Tile::Floor | Tile::Path => {
                    let Some(w) = AROUND.into_iter().find(|w| floor.tile(c + *w) == Tile::House) else { continue };
                    // Against the wall, and beside the middle, where the door is.
                    let side = w.as_vec2().perp() * if r(3) < 0.5 { 1.05 } else { -1.05 };
                    let at = middle + w.as_vec2() * 0.95 + side;
                    if r(4) > 0.36 || floor.props.iter().any(|p| p.at.distance(middle) < 2.2) {
                        continue;
                    }
                    let n = [0, 1, 2, 3, 4, 5, 5, 6, 1, 4][(r(5) * 10.0) as usize % 10];
                    let out = if n == 3 { 0.35 } else { 0.0 };
                    let junk = stage.junk[n].clone();
                    stand(stage, &junk, Transform::from_translation(v3(at - w.as_vec2() * out, -0.03)).with_rotation(Quat::from_rotation_y(toward(-w.as_vec2()) + (r(6) - 0.5) * 0.7)));
                    if n == 5 {
                        stage.lamps.push(Lamp { at: v3(at - w.as_vec2() * 0.2, 0.4), color: [1.0, 0.55, 0.22], power: 0.24, reach: 5.0 });
                    }
                }
                _ => {}
            }
        }
    }
}

/// A turn of so much, the short way round.
fn short_way(turn: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (turn + PI).rem_euclid(TAU) - PI
}

/// Whether nothing is left of it once it has been used.
fn goes(p: Prop) -> bool {
    matches!(p, Prop::Urn | Prop::Barrel | Prop::Key | Prop::Leaf(_))
}

/// Props that look the same share their meshes.
fn kind_of(p: Prop) -> Prop {
    use crate::data::quests::Quest;
    match p {
        Prop::Tablet(..) => Prop::Tablet(0, 0),
        Prop::Event(_) => Prop::Event(0),
        Prop::Bell(_) => Prop::Bell(0),
        Prop::Casket(_) => Prop::Casket(0),
        Prop::Mouth(_) => Prop::Mouth(0),
        Prop::Leaf(_) => Prop::Leaf(0),
        Prop::Quest(_) => Prop::Quest(Quest::ALL[0]),
        p => p,
    }
}

pub fn move_things(
    time: Res<Time>, play: Res<Play>, mut hinges: Query<(&mut Hinge, &mut Transform), (Without<Rung>, Without<Spins>)>, mut bells: Query<(&mut Rung, &mut Transform), Without<Spins>>,
    mut spins: Query<&mut Transform, With<Spins>>, mut people: Query<(&mut Someone, &mut Transform), (Without<Hinge>, Without<Rung>, Without<Spins>)>,
    mut limbs: Query<&mut Transform, (Without<Someone>, Without<Hinge>, Without<Rung>, Without<Spins>)>,
) {
    let (dt, now) = (time.delta_secs(), time.elapsed_secs());
    for (mut h, mut t) in &mut hinges {
        if (h.on - h.to).abs() < 1e-3 && !h.is_added() {
            continue;
        }
        h.on += (h.to - h.on) * (1.0 - (-h.speed * dt).exp());
        t.translation = h.base + h.slide * h.on;
        if h.turn != 0.0 {
            t.rotation = Quat::from_axis_angle(h.axis, h.turn * h.on);
        }
    }
    for (mut r, mut t) in &mut bells {
        if r.0 > 0.0 {
            r.0 -= dt;
            t.rotation = Quat::from_rotation_z((r.0 * 5.2).sin() * 0.55 * (r.0 / 6.0).powi(2));
        }
    }
    for mut t in &mut spins {
        t.rotate_y(dt * 1.4);
    }
    let Some(floor) = play.floor() else { return };
    let hero = play.game.as_ref().map_or(Vec2::splat(-99.0), |g| g.body.at);
    let talk = play.game.as_ref().is_some_and(|g| g.paused());
    for (mut who, mut t) in &mut people {
        let who = &mut *who;
        let Some(p) = floor.props.get(who.prop) else { continue };
        let seed = who.prop as f32 * 1.7;
        let mut put = |e: Entity, to: Vec3, q: Quat| {
            if let Ok(mut l) = limbs.get_mut(e) {
                *l = Transform::from_translation(to).with_rotation(q);
            }
        };
        if who.asleep {
            who.doll.drive(&super::manner::at_rest(who.who, now, seed, Vec2::ZERO, false, true), dt, &mut put);
            t.rotation = Quat::from_rotation_y(p.yaw) * who.doll.lean();
            t.translation.y = 0.16;
            continue;
        }
        let near = hero.distance(p.at) < 5.0;
        let want = if near { toward(hero - p.at) } else { p.yaw };
        let (yaw, _, _) = t.rotation.to_euler(EulerRot::YXZ);
        t.rotation = Quat::from_rotation_y(yaw + turn(yaw, want) * (1.0 - (-4.0 * dt).exp()));
        // The eyes come round before the feet do.
        let far = hero.distance(p.at);
        if far > 40.0 {
            continue;
        }
        let look = if far < 9.0 { Vec2::new(turn(yaw, toward(hero - p.at)).clamp(-1.3, 1.3), 0.02) } else { Vec2::ZERO };
        who.doll.drive(&super::manner::at_rest(who.who, now, seed, look, talk && far < 3.2, false), dt, &mut put);
    }
}

/// Lights are moved to whatever is nearest: a few real ones go a long way.
#[derive(Component)]
pub struct Pool(usize);

pub const LIGHTS: usize = 10;

pub fn set_up(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, art: Res<Art>) {
    for i in 0..LIGHTS {
        commands.spawn((Pool(i), PointLight { intensity: 0.0, shadow_maps_enabled: false, radius: 0.1, ..default() }, Transform::from_xyz(0.0, -90.0, 0.0)));
    }
    // Stars, or what passes for them.
    let mut stars = MeshBuilder::default();
    for i in 0..520 {
        let (a, up) = (hash3(i, 1, 9) * std::f32::consts::TAU, hash3(i, 2, 9).powf(0.8) * 0.97 + 0.03);
        let flat = (1.0 - up * up).sqrt();
        let to = Vec3::new(a.cos() * flat, up, a.sin() * flat);
        let size = 0.35 + hash3(i, 3, 9).powi(4) * 1.1;
        let part = BlockModel::new().cube(if hash3(i, 4, 9) < 0.12 { P::Spark } else { P::White }, [0.0; 3], [size, size, 0.01]);
        art.add_model(&mut MeshBuilder::default(), &mut stars, &part, Transform::from_translation(to * 300.0).looking_at(Vec3::ZERO, Vec3::Y));
    }
    let moon = BlockModel::new().cylinder(P::Cream, [0.0; 3], [26.0, 0.2, 26.0]).rotated([90.0, 0.0, 0.0]);
    art.add_model(&mut stars, &mut MeshBuilder::default(), &moon, Transform::from_translation(Vec3::new(-0.45, 0.42, -0.78).normalize() * 296.0).looking_at(Vec3::ZERO, Vec3::Y));
    let material = materials.add(StandardMaterial { base_color: Color::WHITE, unlit: true, fog_enabled: false, ..default() });
    commands.spawn((Sky, super::lod::AsItIs, Mesh3d(meshes.add(stars.build())), MeshMaterial3d(material), Transform::default(), Visibility::Hidden, NotShadowCaster, NotShadowReceiver, bevy::camera::visibility::NoFrustumCulling));
}

/// How high it is under the roof here.
pub(super) fn high(floor: &Floor) -> f32 {
    if floor.number == 0 { 7.5 } else { let st = style(floor); st.high + if st.ceiling && floor.hall.is_some() { super::hall::DOME } else { 0.0 } }
}

/// Whether this is one of the lamps that are nearly done.
pub(super) fn fails(l: &Lamp) -> bool {
    hash3((l.at.x * 3.1 + l.at.z * 1.7) as i32, 3, 303) <= 0.22
}

/// How bright a lamp is just now, 1 being as bright as it goes. Some are nearly done.
pub fn flicker(l: &Lamp, now: f32, may: bool) -> f32 {
    let seed = l.at.x * 3.1 + l.at.z * 1.7;
    let steady = 0.92 + 0.08 * ((now * 9.0 + seed).sin() * (now * 5.3 + seed * 2.0).sin());
    if !may || !fails(l) {
        return steady;
    }
    // It holds, and holds, and then it does not.
    let t = now * 0.35 + seed;
    let bad = value3(Vec3::new(t, seed, 0.0)) > 0.12;
    if bad { steady * (0.35 + 0.65 * f32::from(u8::from(value3(Vec3::new(now * 11.0, seed, 5.0)) > 0.0))) } else { steady }
}

pub fn shine(o: Res<Options>, worth: Res<super::lod::Worth>, time: Res<Time>, play: Res<Play>, stage: Res<Stage>, eye: Res<super::eye::Eye>, extra: Res<super::actors::Shines>, mut pool: Query<(&Pool, &mut PointLight, &mut Transform)>, mut sky: Query<(&mut Transform, &mut Visibility), (With<Sky>, Without<Pool>)>, mut seen: Local<std::collections::HashMap<(i32, i32), f32>>) {
    // Lamps that hang where they are have lit the place already (`rays`). What is left is what
    // moves, and what is nearly done; and none of it shines through a wall.
    let Some(floor) = play.floor() else { return };
    let (from, now) = (eye.at, time.elapsed_secs());
    let near = |l: &Lamp| l.at.distance(from) - l.reach * 0.9;
    let dt = time.delta_secs();
    let mut some: Vec<(f32, Lamp)> = extra.0.iter().map(|l| Lamp { power: l.power * flicker(l, now, false), ..*l }).filter(|l| floor.sees(from.xz(), l.at.xz())).map(|l| (near(&l), l)).collect();
    // A few of the others keep a small light of their own, for the glint on what is wet.
    for l in stage.lamps.iter().filter(|l| near(l) < 26.0) {
        let k = seen.entry((l.at.x as i32, l.at.z as i32)).or_default();
        *k = (*k + if floor.sees(from.xz(), l.at.xz()) { dt } else { -dt } * 4.0).clamp(0.0, 1.0);
        let own = if fails(l) { 0.55 * flicker(l, now, o.on(Set::Flash)) } else if worth.level == 0 { 0.0 } else { 0.16 };
        if *k * own > 0.01 {
            some.push((near(l) + if fails(l) { 0.0 } else { 6.0 }, Lamp { power: l.power * own * *k, ..*l }));
        }
    }
    let mut all: Vec<(f32, Lamp)> = some.into_iter().filter(|(d, _)| *d < 34.0).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all.truncate(worth.lights());
    for (p, mut light, mut t) in &mut pool {
        let Some((d, l)) = all.get(p.0) else {
            light.intensity = 0.0;
            continue;
        };
        // Fades out before the light is wanted elsewhere.
        let far = ((34.0 - d) / 10.0).clamp(0.0, 1.0);
        t.translation = l.at;
        light.color = Color::srgb(l.color[0], l.color[1], l.color[2]);
        light.range = l.reach;
        light.intensity = 520_000.0 * l.power * far;
    }
    if let Ok((mut t, mut v)) = sky.single_mut() {
        t.translation = from;
        let open = play.floor().is_some_and(|f| f.number != 0 && matches!(REGIONS[f.region].layout, Layout::Streets | Layout::Islands | Layout::Snow | Layout::Fair));
        v.set_if_neq(if open { Visibility::Visible } else { Visibility::Hidden });
    }
}

/// As steep as the side of anything painted on a wall is.
const STEEP: f32 = 1.1;

/// Coarser and harder than the framework's surfaces come: each fleck of a wall is a pixel
/// one could point at, near or far, and the lamp does not round it off.
pub fn coarsen(mut done: Local<bool>, surfaces: Res<Surfaces>, mut materials: ResMut<Assets<oz_engine::surfaces::Textured>>, mut images: ResMut<Assets<Image>>) {
    if *done {
        return;
    }
    let Some(mut material) = materials.get_mut(&surfaces.material) else { return };
    *done = true;
    material.extension.strength = Vec4::new(1.0, 0.20, 60.0, 0.55);
    // Nothing here has been clean for forty years.
    material.base.base_color = Color::srgb(0.80, 0.78, 0.76);
    // The joints between stones are so steep in there that a lamp beside a wall cannot reach
    // them: they came out as black strokes, here and there. No side is steeper than this.
    if let Some(mut image) = images.get_mut(&material.extension.normal) && let Some(data) = &mut image.data {
        for t in data.as_chunks_mut::<4>().0 {
            let n = Vec3::new(f32::from(t[0]), f32::from(t[1]), f32::from(t[2])) / 127.5 - 1.0;
            let slope = n.truncate() / n.z.max(0.02);
            let n = slope.clamp_length_max(STEEP).extend(1.0).normalize();
            for (t, n) in t.iter_mut().zip(n.to_array()) {
                *t = ((n + 1.0) * 127.5).round() as u8;
            }
        }
    }
    for map in [&material.extension.detail, &material.extension.normal] {
        if let Some(mut image) = images.get_mut(map) && let bevy::image::ImageSampler::Descriptor(s) = &mut image.sampler {
            s.lod_min_clamp = 1.0;
            (s.mag_filter, s.min_filter, s.mipmap_filter) = (bevy::image::ImageFilterMode::Nearest, bevy::image::ImageFilterMode::Nearest, bevy::image::ImageFilterMode::Nearest);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_comes_to_a_floor_is_stood_there_and_the_rest_is_left_as_it_was() {
        let put = |prop, x: f32| Placed { prop, at: Vec2::new(x, 0.0), yaw: 0.0, used: false };
        let (urn, lever, chest) = (put(Prop::Urn, 1.0), put(Prop::Lever, 2.0), put(Prop::Chest { rich: true }, 3.0));
        let standing = [(urn.prop, urn.at), (lever.prop, lever.at)];
        // The chest nobody saw: conjured up while one was on the floor.
        assert_eq!(who_stands(&standing, &[urn, lever, chest]), [Some(0), Some(1), None]);
        // One that is gone takes nothing else with it.
        assert_eq!(who_stands(&standing, &[lever]), [Some(1)]);
        // Two of a kind on one spot are two.
        assert_eq!(who_stands(&standing, &[urn, urn]), [Some(0), None]);
    }
}
