//! Makes a chunk: streets and lots in town, woods and fields and the odd lonely place outside it.

use super::{
    build::{Plan, Sort, raise},
    chunk::{CarKind, CarSpot, Chunk, Hold, Holds, Job, Lamp, Person, Ribbon, Scenery, Stand, Station},
    world::{CELL, CHUNK, Corners, HIGHWAY, Land, ROAD_HALF, SIDE, World, chunk_seed, level_at, middle_of},
};
use crate::data::{bodies, names, stuff::Rare, touch::Touchy};
use glam::{IVec2, Mat3, Vec2, Vec3};
use oz_core::{model::{BlockModel, Paint, Part, Shape}, noise::{fbm, smooth}, rng::Rng};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// How far the pavement reaches from the middle of the street.
pub(super) const KERB: f32 = 8.0;
pub(super) const KERB_TALL: f32 = 0.12;

/// Makes the chunk at `at`. The same one every time.
pub fn make(world: &World, at: IVec2) -> Chunk {
    let land = world.land(at);
    let mut rng = Rng::new(chunk_seed(world.seed, at));
    let mut c = Chunk::new(at, land, level_at(middle_of(at)));
    let corners = world.corners(at);
    let place = lonely(world, at, land, &mut rng);
    let large = super::finds::landmark(world, at, land, place.is_some());
    let small = if place.is_some() || large.is_some() || at == super::pit::AT || at == super::fairground::AT { Vec::new() } else { super::finds::plan(world, at, land) };
    let pad = if place.is_some() && by_road(at) { Pad::Road } else if place.is_some() || large.is_some() || land == Land::Settlement { Pad::Land } else { Pad::None };
    heights(world, &mut c, &corners, pad, &small);
    roads(world, &mut c, place.is_some() || large.is_some());
    match land {
        Land::Kindling => kindling(&mut c, &mut rng),
        Land::Settlement => settlement(world, &mut c, &mut rng),
        _ if at == super::pit::AT => pit(&mut c),
        _ if at == super::fairground::AT => super::fairground::build(&mut c, &mut rng),
        Land::City | Land::Homes | Land::Works => town(world, &mut c, &mut rng),
        _ => {
            let mut dice = Rng::new(chunk_seed(world.seed ^ 0xf1d5, at));
            let yaw = dice.below(4) as f32 * FRAC_PI_2;
            if let Some(what) = large { super::finds::build(&mut c, &mut dice, super::finds::Spot { what, at: Vec2::splat(CHUNK / 2.0), yaw, level: 0.0 }) }
            for s in small { super::finds::build(&mut c, &mut dice, s) }
            wild(world, &mut c, &mut rng, place.is_some() || large.is_some());
            if let Some(place) = place {
                alone(&mut c, &mut rng, place);
            }
        }
    }
    if at != super::pit::AT && at != super::fairground::AT {
        super::tableaux::tell(world, &mut c, &mut Rng::new(chunk_seed(world.seed ^ 0x7e11, at)));
        pastimes(world, &mut c, &mut Rng::new(chunk_seed(world.seed ^ 0x9a57, at)));
    }
    super::furnish::furnish(world, &mut c, &mut Rng::new(chunk_seed(world.seed ^ 0xf0a1, at)));
    harden(&mut c);
    // Whatever was put there after them, nobody parks in it.
    if land != Land::Kindling {
        for car in std::mem::take(&mut c.cars) {
            let half = car.kind.facts().half;
            if parks(&c, car.at - c.corner(), car.yaw, Vec2::new(half.x, half.z)) { c.cars.push(car) }
        }
    }
    c.sort();
    super::contact::settle(&mut c);
    // Nobody is found standing inside of something.
    let stand = |c: &Chunk, p: &Vec3| !c.near(*p + Vec3::new(-0.4, 0.4, -0.4), *p + Vec3::new(0.4, 1.6, 0.4)).any(|s| s.min.y < p.y + 1.6 && s.max.y > p.y + 0.4 && s.min.x < p.x + 0.4 && s.max.x > p.x - 0.4 && s.min.z < p.z + 0.4 && s.max.z > p.z - 0.4);
    let keep = |list: &[Vec3]| -> Vec<Vec3> { list.iter().filter(|p| stand(&c, p)).copied().collect() };
    let (lairs, open) = (keep(&c.lairs), keep(&c.open));
    (c.lairs, c.open) = (lairs, open);
    c
}

/// What stands about and is at least this tall (m) is walked round, not through, and is this wide.
const HARD_TALL: f32 = 0.6;
const HARD_WIDE: f32 = 0.15;
/// What hangs higher than this over the ground is walked under.
const WALKED_UNDER: f32 = 1.3;
/// A foot goes over what is lower than this.
const STEPPED_OVER: f32 = 0.45;
/// How many flights of stairs there are round a radio mast.
const MAST_FLIGHTS: usize = 10;
/// Higher over the ground than this nobody's head is.
const HEADS: f32 = 2.0;
/// Metres: what is turned or leans is made hard in pieces of this size, so that they fit it.
const PIECE: f32 = 0.45;
/// Metres round a door or a window that stay free.
const DOORWAY: f32 = 0.9;

/// Makes hard whatever can be seen standing in the way and was not made so by whoever put it there.
fn harden(c: &mut Chunk) {
    let corner = c.corner();
    let gates: Vec<_> = c.solids.iter().filter(|s| s.gate > 0).copied().collect();
    let mut new: Vec<(Vec3, Vec3)> = Vec::new();
    for p in c.layers.iter().flat_map(|l| &l.model.parts) {
        let turn = Mat3::from_quat(p.rot);
        let reach = |size: Vec3| (turn.x_axis.abs() * size.x + turn.y_axis.abs() * size.y + turn.z_axis.abs() * size.z) / 2.0;
        let (at, whole) = (p.pos + corner, reach(p.size));
        let ground = c.height(at.x, at.z);
        if whole.y * 2.0 < HARD_TALL || whole.x.max(whole.z) * 2.0 < HARD_WIDE || at.y - whole.y > ground + WALKED_UNDER || at.y + whole.y < ground + HARD_TALL { continue }
        let many = if p.rot.is_near_identity() { Vec3::ONE } else { (p.size / PIECE).ceil().max(Vec3::ONE) };
        // Round things do not fill their corners.
        let piece = p.size / many;
        let half = reach(piece * if p.shape == Shape::Cube { 0.9 } else { 0.75 });
        for i in 0..(many.x * many.y * many.z) as usize {
            let (x, y) = (many.x as usize, many.y as usize);
            let n = Vec3::new((i % x) as f32, (i / x % y) as f32, (i / (x * y)) as f32);
            let mid = at + turn * ((n + 0.5) * piece - p.size / 2.0);
            if mid.y + half.y < ground + STEPPED_OVER || mid.y - half.y > ground + HEADS { continue }
            if gates.iter().any(|g| (mid + half + DOORWAY).cmpge(g.min).all() && (mid - half - DOORWAY).cmple(g.max).all()) { continue }
            if c.solids.iter().any(|s| s.min.cmple(mid + 0.1).all() && s.max.cmpge(mid - 0.1).all()) { continue }
            new.push((mid - half, mid + half));
        }
    }
    for (min, max) in new { c.solid(min, max, 0) }
}

/// A place out in the country with something in it.
#[derive(Clone, Copy, PartialEq, Eq)]
#[rustfmt::skip]
enum Alone { Cabin, Camp, Farm, Fuel, Motel, Mast, Graves, Crash, Lodge, Ring, Vault, Range }

/// How many of the chunks along a road have something beside it.
const BY_ROAD: f32 = 0.265;
/// Metres a road may wind into a chunk that has something built beside it.
const ROAD_LEAVES: f32 = 9.0;

fn beside(v: i32) -> bool {
    v.rem_euclid(HIGHWAY) == 0 || v.rem_euclid(HIGHWAY) == HIGHWAY - 1
}
/// One highway goes along a side of it, and only one.
fn by_road(at: IVec2) -> bool {
    beside(at.x) != beside(at.y)
}
/// How far that highway winds into the chunk, off its straight.
fn road_comes_in(world: &World, at: IVec2) -> f32 {
    const LOOKS: i32 = 8;
    let across_x = beside(at.x);
    let (v, along) = if across_x { (at.x, at.y) } else { (at.y, at.x) };
    let near = v.rem_euclid(HIGHWAY) == 0;
    (0..=LOOKS).map(|i| {
        let off = world.wander(if near { v } else { v + 1 }, across_x, (along as f32 + i as f32 / LOOKS as f32) * CHUNK);
        if near { off } else { -off }
    }).fold(f32::MIN, f32::max)
}

fn lonely(world: &World, at: IVec2, land: Land, rng: &mut Rng) -> Option<Alone> {
    if land.urban() || land == Land::Settlement || world.rail(at) || world.corners(at).height_free() {
        return None;
    }
    let chance = rng.unit();
    if by_road(at) {
        if chance < BY_ROAD && road_comes_in(world, at) > ROAD_LEAVES { return None }
        return match chance { c if c < 0.16 => Some(Alone::Fuel), c if c < 0.22 => Some(Alone::Motel), c if c < 0.26 => Some(Alone::Crash), c if c < BY_ROAD => Some(Alone::Range), _ => None };
    }
    if beside(at.x) || beside(at.y) {
        return None;
    }
    match land {
        Land::Farms if chance < 0.42 => Some(Alone::Farm),
        Land::Hills if chance < 0.12 => Some(Alone::Mast),
        Land::Glass if chance < 0.22 => Some(Alone::Ring),
        _ => match chance { c if c < 0.10 => Some(Alone::Cabin), c if c < 0.18 => Some(Alone::Camp), c if c < 0.205 => Some(Alone::Graves), c if c < 0.222 => Some(Alone::Lodge), c if c < 0.24 => Some(Alone::Crash), c if c < 0.268 => Some(Alone::Vault), c if c < 0.28 => Some(Alone::Range), _ => None },
    }
}

impl Corners {
    /// It is town on every side: nothing here is wild.
    pub(super) fn height_free(&self) -> bool {
        *self == Corners::default()
    }
}

/// How the ground is dressed.
fn dress(land: Land, noise: f32) -> Paint {
    match land {
        Land::Woods => if noise > 0.1 { Paint::Leaf } else { Paint::Mud },
        Land::Hills => if noise > 0.0 { Paint::Rock } else { Paint::Mud },
        Land::Farms => if noise > 0.15 { Paint::Olive } else { Paint::Mud },
        Land::Marsh => if noise > 0.0 { Paint::Olive } else { Paint::Mud },
        Land::Ash => if noise > 0.0 { Paint::Burnt } else { Paint::Slate },
        Land::Snow => Paint::Snow,
        Land::Glass => if noise > 0.2 { Paint::Purple } else { Paint::Slate },
        _ => Paint::Mud,
    }
}

/// The least height (m) anything is built at: the lakes are frozen at -2.6.
const SHORE: f32 = -1.6;

/// Whether the middle of a chunk is levelled, and to what: to the land there, or to the road it lies by.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pad { None, Land, Road }

fn heights(world: &World, c: &mut Chunk, corners: &Corners, pad: Pad, spots: &[super::finds::Spot]) {
    let corner = c.corner();
    let middle = middle_of(c.at);
    // Nobody builds on a frozen lake: there it is an island.
    let level = if pad == Pad::Land { world.height(corners, c.at, middle).max(SHORE) } else { 0.0 };
    for k in 0..SIDE {
        for i in 0..SIDE {
            let p = Vec2::new(corner.x + i as f32 * CELL, corner.z + k as f32 * CELL);
            let mut h = world.height(corners, c.at, p);
            if pad != Pad::None {
                let off = (p - middle).abs().max_element();
                h = level + (h - level) * smooth((off - 20.0) / 11.5);
            }
            for s in spots { h += (s.level - h) * s.levels(p - Vec2::new(corner.x, corner.z)) }
            c.heights[k * SIDE + i] = h;
        }
    }
    for k in 0..SIDE - 1 {
        for i in 0..SIDE - 1 {
            let p = Vec2::new(corner.x + (i as f32 + 0.5) * CELL, corner.z + (k as f32 + 0.5) * CELL);
            let h: Vec<f32> = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(a, b)| c.heights[(k + b) * SIDE + i + a]).collect();
            let steep = h.iter().copied().fold(f32::MIN, f32::max) - h.iter().copied().fold(f32::MAX, f32::min);
            let low = h.iter().all(|h| *h < -2.5);
            // The edges of one land run into the next.
            let near = IVec2::new(((p.x + 26.0 * fbm(world.seed ^ 31, p.x / 21.0, p.y / 21.0, 2)) / CHUNK).floor() as i32, ((p.y + 26.0 * fbm(world.seed ^ 32, p.x / 21.0, p.y / 21.0, 2)) / CHUNK).floor() as i32);
            let land = if c.land.urban() { c.land } else { world.land(near) };
            c.ground[k * (SIDE - 1) + i] = if low { Paint::Haze } else if steep > 2.3 { Paint::Rock } else { dress(land, fbm(world.seed ^ 33, p.x / 17.0, p.y / 17.0, 2)) };
        }
    }
}

/// The streets along the edges, highways, trails and rails: each is laid by the chunk whose near
/// edge it runs along.
fn roads(world: &World, c: &mut Chunk, place: bool) {
    let corner = c.corner();
    let paved = Paint::Dark;
    for across_x in [true, false] {
        let line = if across_x { c.at.x } else { c.at.y };
        let start = if across_x { corner.z } else { corner.x };
        let highway = line.rem_euclid(HIGHWAY) == 0;
        let beside = c.at - if across_x { IVec2::X } else { IVec2::Y };
        if highway || c.land.urban() || world.land(beside).urban() {
            let points = (0..=16).map(|s| {
                let along = start + s as f32 * 4.0;
                let off = if highway { world.wander(line, across_x, along) } else { 0.0 };
                if across_x { Vec3::new(corner.x + off, 0.0, along) } else { Vec3::new(along, 0.0, corner.z + off) }
            }).collect();
            c.ribbons.push(Ribbon { points, half: ROAD_HALF, paint: paved, lift: if across_x { 0.03 } else { 0.045 }, line: true });
        }
        // Trails, half way between the highways.
        // The rails lie where one along them would go.
        if line.rem_euclid(HIGHWAY) == HIGHWAY / 2 && !c.land.urban() && !(across_x && world.rail(c.at)) {
            let point = |along: f32, off: f32| if across_x { Vec2::new(off, along) } else { Vec2::new(along, off) };
            let off = |s: f32| CHUNK / 2.0 + trail(world, line, across_x, start + s);
            if c.land == Land::Settlement {
                // To one of its two gates, along the outside of its wall when it comes from the side.
                const GATE: f32 = 11.5;
                const OUTSIDE: f32 = 6.0;
                for far in [false, true] {
                    let turned = |v: f32| if far { CHUNK - v } else { v };
                    let mid = CHUNK / 2.0;
                    let way = if across_x { vec![point(turned(0.0), off(turned(0.0))), Vec2::new(mid, turned(GATE))] } else { vec![point(turned(0.0), off(turned(0.0))), Vec2::new(turned(OUTSIDE), off(turned(0.0))), Vec2::new(turned(OUTSIDE), turned(OUTSIDE)), Vec2::new(mid, turned(OUTSIDE)), Vec2::new(mid, turned(GATE))] };
                    strip(c, &way);
                }
                continue;
            }
            // It leads to what stands here, and on from there; and ends at the edge of whatever is paved.
            let paved = Ways::of(world, c);
            let mut way: Vec<Vec2> = Vec::new();
            for s in 0..=(CHUNK / CELL) as usize {
                let s = s as f32 * CELL;
                let p = point(s, off(s));
                if paved.off(world, c, p) > -0.6 && !(place && (p - CHUNK / 2.0).abs().max_element() < YARD) { way.push(p); continue }
                strip(c, &way);
                way.clear();
            }
            strip(c, &way);
        }
    }
    if world.rail(c.at) {
        let x = corner.x + CHUNK / 2.0;
        let along = |x: f32| vec![Vec3::new(x, 0.0, corner.z), Vec3::new(x, 0.0, corner.z + CHUNK)];
        c.ribbons.push(Ribbon { points: along(x), half: 4.6, paint: Paint::Rock, lift: 0.055, line: false });
        let track = super::train::TRACK;
        for s in [-track - 0.75, -track + 0.75, track - 0.75, track + 0.75] {
            c.ribbons.push(Ribbon { points: along(x + s), half: 0.06, paint: Paint::Rust, lift: 0.2, line: false });
        }
        for s in 0..32 {
            for t in [-track, track] { c.seen(0, Paint::Walnut, Vec3::new(32.0 + t - 1.4, 0.06, s as f32 * 2.0 + 0.8), Vec3::new(32.0 + t + 1.4, 0.15, s as f32 * 2.0 + 1.15)) }
        }
        if super::train::halt(world, c.at) { super::train::build(world, c) }
    }
}

/// Metres from the middle of a place out in the country to where trails end at it.
const YARD: f32 = 19.0;

/// A trail along these places of a chunk, on the ground.
fn strip(c: &mut Chunk, way: &[Vec2]) {
    if way.len() < 2 { return }
    let w = c.corner();
    let points = way.iter().map(|p| { let (x, z) = (w.x + p.x, w.z + p.y); Vec3::new(x, c.height(x, z), z) }).collect();
    c.ribbons.push(Ribbon { points, half: 1.3, paint: Paint::Sand, lift: 0.07, line: false });
}

/// Everything in a chunk that is driven, walked or ridden along, its neighbours' streets as well.
pub(super) struct Ways {
    lines: Vec<(Vec2, Vec2, f32)>,
}

impl Ways {
    pub(super) fn of(world: &World, c: &Chunk) -> Self {
        let w = Vec2::new(c.corner().x, c.corner().z);
        let mut lines: Vec<_> = c.ribbons.iter().flat_map(|r| r.points.windows(2).map(move |p| (Vec2::new(p[0].x, p[0].z) - w, Vec2::new(p[1].x, p[1].z) - w, r.half))).collect();
        // The chunk beyond lays the street along a far edge.
        for (d, a) in [(IVec2::X, Vec2::new(CHUNK, 0.0)), (IVec2::Y, Vec2::new(0.0, CHUNK))] {
            if c.land.urban() || world.land(c.at + d).urban() { lines.push((a, Vec2::splat(CHUNK), ROAD_HALF)) }
        }
        Self { lines }
    }
    /// Metres from the edge of the nearest of them to a place in the chunk: less than nothing on one.
    pub(super) fn off(&self, world: &World, c: &Chunk, p: Vec2) -> f32 {
        let highway = world.roads_near(Vec2::new(c.corner().x, c.corner().z) + p).into_iter().fold(f32::MAX, f32::min) - ROAD_HALF;
        self.lines.iter().map(|(a, b, half)| {
            let d = *b - *a;
            let t = ((p - *a).dot(d) / d.length_squared().max(0.01)).clamp(0.0, 1.0);
            (*a + d * t).distance(p) - half
        }).fold(highway, f32::min)
    }
}

/// How far off the middle of its chunks a trail is.
pub fn trail(world: &World, line: i32, across_x: bool, along: f32) -> f32 {
    13.0 * fbm(world.seed ^ 40 ^ (line as u64) << 3 ^ u64::from(across_x), along / 60.0, 0.5, 2)
}

fn lamp_post(c: &mut Chunk, at: Vec3, toward: Vec2, on: bool, warm: bool) {
    let rgb = if warm { [1.0, 0.6, 0.26] } else { [0.62, 0.82, 1.0] };
    let head = Vec3::new(toward.x, 0.0, toward.y) * 1.5;
    let m = BlockModel::new().cylinder(Paint::Iron, [0.0, 2.6, 0.0], [0.13, 5.2, 0.13]).cylinder(Paint::Iron, [0.0, 0.3, 0.0], [0.26, 0.6, 0.26]).segment(Paint::Iron, [0.0, 5.1, 0.0], [head.x, 5.45, head.z], 0.08).cube(Paint::Iron, [head.x, 5.45, head.z], [0.4, 0.1, 0.4]).cube(if on { if warm { Paint::Glow } else { Paint::Aether } } else { Paint::Glass }, [head.x, 5.37, head.z], [0.32, 0.07, 0.32]);
    c.put(0, &m, at, 0.0);
    let w = c.corner() + at;
    c.solid(w - Vec3::new(0.1, 0.0, 0.1), w + Vec3::new(0.1, 5.0, 0.1), 0);
    c.offers(Touchy::LampPost, w + head, 0.0);
    if on {
        c.lamps.push(Lamp { at: w + head + Vec3::Y * 5.1, rgb, power: 1.0, reach: 17.0, flickers: !warm });
    }
}

/// Metres to either side of the rails that are free: half a wagon, and half of the longest car across it.
const RAILS_CLEAR: f32 = 8.0;

/// Whether there is room for a car of that half size: nothing stands in it, and no other car.
fn parks(c: &Chunk, at: Vec3, yaw: f32, half: Vec2) -> bool {
    const LOOKS: i32 = 4;
    const LOW: f32 = 0.4;
    const HIGH: f32 = 1.6;
    /// Metres that stay free all round.
    const ROUND: f32 = 0.25;
    let (w, turn) = (c.corner(), glam::Quat::from_rotation_y(yaw));
    let spots: Vec<Vec3> = (-LOOKS..=LOOKS).flat_map(|i| (-LOOKS..=LOOKS).map(move |k| Vec3::new(i as f32, 0.0, k as f32) / LOOKS as f32)).map(|p| w + at + turn * (p * Vec3::new(half.x, 0.0, half.y))).collect();
    let stands = |lo: Vec3, hi: Vec3| spots.iter().any(|p| p.x > lo.x - ROUND && p.x < hi.x + ROUND && p.z > lo.z - ROUND && p.z < hi.z + ROUND && lo.y < p.y + HIGH && hi.y > p.y + LOW);
    let cars = c.cars.iter().any(|o| { let (h, back) = (o.kind.facts().half + ROUND, glam::Quat::from_rotation_y(-o.yaw)); spots.iter().any(|p| { let q = (back * (*p - o.at)).abs(); q.x < h.x && q.z < h.z }) });
    !cars && !c.solids.iter().any(|s| stands(s.min, s.max))
}

/// Where the middle of the lid of its boot is, from the middle of a wreck on the ground (m).
const WRECK_BOOT: Vec3 = Vec3::new(0.0, 0.94, -1.70);

/// A car nobody will ever drive again.
fn wreck(c: &mut Chunk, rng: &mut Rng, at: Vec3, yaw: f32) {
    let paint = *rng.pick(&[Paint::Rust, Paint::Burnt, Paint::Teal, Paint::Mustard, Paint::Slate, Paint::Bone]).unwrap_or(&Paint::Rust);
    if !parks(c, at, yaw, Vec2::new(0.9, 2.1)) { return }
    let m = BlockModel::new().cube(paint, [0.0, 0.62, 0.0], [1.8, 0.55, 4.2]).cube(paint, [0.0, 1.12, -0.2], [1.6, 0.55, 2.1]).cube(Paint::Dark, [0.0, 1.12, -0.2], [1.63, 0.38, 1.8]).cube(Paint::Dark, [0.0, 1.12, -0.2], [1.3, 0.38, 2.14]).cube(Paint::Rust, [0.0, 0.42, 2.12], [1.8, 0.2, 0.1]).cube(Paint::Rust, [0.3, 0.92, 1.4], [1.0, 0.06, 1.2])
        .cylinder(Paint::Rubber, [-0.85, 0.28, 1.35], [0.2, 0.2, 0.2]).cube(Paint::Iron, [-0.8, 0.2, 1.3], [0.2, 0.4, 0.4]).cube(Paint::Rubber, [0.82, 0.3, 1.3], [0.22, 0.6, 0.6]).cube(Paint::Rubber, [-0.82, 0.3, -1.3], [0.22, 0.6, 0.6]).cube(Paint::Iron, [0.8, 0.2, -1.3], [0.2, 0.4, 0.4]);
    c.put(0, &m, at, yaw);
    // The lid of its boot is a thing of its own, looking backward: it is what opens, and not the whole car.
    let boot = at + glam::Quat::from_rotation_y(yaw) * WRECK_BOOT;
    c.put(0, &BlockModel::new().cube(paint, [0.0; 3], [1.5, 0.12, 0.74]).cube(Paint::Iron, [0.0, 0.0, 0.385], [0.22, 0.05, 0.03]), boot, yaw + std::f32::consts::PI);
    let w = c.corner() + at;
    c.turned(w, Vec2::new(0.88, 2.1), 1.3, yaw);
    c.offers(Touchy::Wreck, w, yaw);
    // Its bonnet is as good as a bench.
    c.offers(Touchy::Chair, w + glam::Quat::from_rotation_y(yaw) * Vec3::new(0.0, 0.46, 1.6), yaw).twin = true;
    c.holds.push(Hold { at: c.corner() + boot, kind: Holds::Trunk, locked: false, least: Rare::Plain });
}

fn car(c: &mut Chunk, rng: &mut Rng, at: Vec3, yaw: f32) {
    let kind = *rng.pick(&[CarKind::Hatch, CarKind::Hatch, CarKind::Pickup, CarKind::Van, CarKind::Bike, CarKind::Truck]).unwrap_or(&CarKind::Hatch);
    let state = rng.range(0.1, 0.6);
    let half = kind.facts().half;
    if !parks(c, at, yaw, Vec2::new(half.x, half.z)) { return }
    let at = c.corner() + at;
    c.cars.push(CarSpot { at, yaw, kind, state });
}

fn fence(c: &mut Chunk, a: Vec2, b: Vec2, base: f32, paint: Paint, tall: f32) {
    let (lo, hi) = (a.min(b) - 0.04, a.max(b) + 0.04);
    c.seen(0, paint, Vec3::new(lo.x, base + tall * 0.75, lo.y), Vec3::new(hi.x, base + tall * 0.9, hi.y));
    c.seen(0, paint, Vec3::new(lo.x, base + tall * 0.35, lo.y), Vec3::new(hi.x, base + tall * 0.5, hi.y));
    let long = a.distance(b);
    let many = (long / 1.6).ceil() as usize;
    for i in 0..=many {
        let p = a + (b - a) * i as f32 / many.max(1) as f32;
        c.seen(0, paint, Vec3::new(p.x - 0.06, base, p.y - 0.06), Vec3::new(p.x + 0.06, base + tall, p.y + 0.06));
    }
    let w = c.corner();
    c.solid(Vec3::new(lo.x, base, lo.y) + w, Vec3::new(hi.x, base + tall, hi.y) + w, 0);
}

fn tree(c: &mut Chunk, rng: &mut Rng, what: Scenery, x: f32, z: f32) {
    let w = c.corner();
    let (wx, wz) = (w.x + x, w.z + z);
    let size = rng.range(0.75, 1.35);
    let y = c.height(wx, wz);
    c.scenery.push(Stand { what, at: Vec3::new(wx, y - 0.08, wz), yaw: rng.range(0.0, TAU), size });
    let r = match what { Scenery::Pine | Scenery::DeadTree | Scenery::Snag => 0.26, Scenery::Birch => 0.18, Scenery::Rock => 0.6, Scenery::Boulder => 1.5, Scenery::Stump => 0.3, Scenery::Shard => 0.55, _ => return } * size;
    let tall = match what { Scenery::Rock => 0.7, Scenery::Boulder => 2.0, Scenery::Stump => 0.45, _ => 4.0 } * size;
    c.solid(Vec3::new(wx - r, y - 0.5, wz - r), Vec3::new(wx + r, y + tall, wz + r), 0);
}

fn town(world: &World, c: &mut Chunk, rng: &mut Rng) {
    let rail = world.rail(c.at);
    pavement(c);
    for s in 0..4 {
        // One lamp in the middle of each side, and a few of them still burn.
        let on = rng.chance(0.42);
        let warm = rng.chance(0.75);
        let (at, toward) = [(Vec2::new(20.0, KERB - 1.8), Vec2::NEG_Y), (Vec2::new(44.0, CHUNK - KERB + 1.8), Vec2::Y), (Vec2::new(KERB - 1.8, 44.0), Vec2::NEG_X), (Vec2::new(CHUNK - KERB + 1.8, 20.0), Vec2::X)][s];
        lamp_post(c, Vec3::new(at.x, KERB_TALL, at.y), toward, on, warm);
    }
    // What was left in the street.
    for _ in 0..rng.below(3) + usize::from(c.land == Land::City) {
        let (mut at, yaw) = if rng.chance(0.5) { (Vec3::new(rng.range(12.0, 52.0), 0.03, rng.range(1.6, 3.4)), FRAC_PI_2 + rng.range(-0.4, 0.4)) } else { (Vec3::new(rng.range(1.6, 3.4), 0.03, rng.range(12.0, 52.0)), rng.range(-0.4, 0.4)) };
        // The train still comes through.
        let off = at.x - CHUNK / 2.0;
        if rail && off.abs() < RAILS_CLEAR { at.x += RAILS_CLEAR.copysign(off) }
        if rng.chance(0.2) { car(c, rng, at, yaw) } else { wreck(c, rng, at, yaw) }
    }
    let w = c.corner();
    for p in [Vec2::new(5.0, 30.0), Vec2::new(30.0, 5.0), Vec2::new(59.0, 40.0), Vec2::new(40.0, 59.0), Vec2::new(2.0, 2.0), Vec2::new(32.0, 16.0), Vec2::new(32.0, 48.0)] {
        c.open.push(w + Vec3::new(p.x, 0.12, p.y));
    }
    // Nothing but the halt: there is a square round it.
    if super::train::halt(world, c.at) { return }
    if c.land == Land::Works {
        works(c, rng, rail);
        super::finds::in_town(world, c);
        return;
    }
    let taken = rng.below(4);
    let find = super::finds::lot(world, c.at, c.land, (c.land == Land::City).then_some(taken));
    for lot in 0..4 {
        let (col, row) = (lot % 2, lot / 2);
        let min = Vec2::new(if col == 0 { KERB + 0.5 } else if rail { 38.0 } else { 35.0 }, if row == 0 { KERB + 0.5 } else { 33.5 });
        let max = Vec2::new(if col == 0 { if rail { 26.0 } else { 29.0 } } else { CHUNK - KERB - 0.5 }, if row == 0 { 30.5 } else { CHUNK - KERB - 0.5 });
        let front = if row == 0 { 0 } else { 2 };
        if let Some((n, what)) = find && n == lot {
            // It looks out over the street.
            let at = Vec2::new((min.x + max.x) / 2.0, if row == 0 { min.y + 8.6 } else { max.y - 8.6 });
            super::finds::build(c, rng, super::finds::Spot { what, at, yaw: if row == 0 { PI } else { 0.0 }, level: 0.0 });
        } else if c.land == Land::City {
            city_lot(world, c, rng, (min, max), front, lot, lot == taken);
        } else {
            homes_lot(c, rng, min, max, front, lot);
        }
    }
    super::finds::in_town(world, c);
}

fn pavement(c: &mut Chunk) {
    let k = KERB;
    let (i, o) = (k, ROAD_HALF + 0.2);
    for (a, b) in [((o, o), (CHUNK - o, i)), ((o, CHUNK - i), (CHUNK - o, CHUNK - o)), ((o, i), (i, CHUNK - i)), ((CHUNK - i, i), (CHUNK - o, CHUNK - i))] {
        c.block(0, Paint::Concrete, Vec3::new(a.0, -0.3, a.1), Vec3::new(b.0, KERB_TALL, b.1));
    }
}

/// Counts the lots of a town so that no two within a street of each other have the same number.
fn nth_lot(c: &Chunk, lot: usize) -> i32 {
    (c.at.x + 3 * c.at.y) * 4 + lot as i32
}

fn city_lot(world: &World, c: &mut Chunk, rng: &mut Rng, (min, max): (Vec2, Vec2), front: u8, lot: usize, tall: bool) {
    let w = c.corner();
    let from_center = (c.at - world.downtown).as_vec2().length();
    let chance = rng.unit();
    if tall && (from_center < 2.3 || rng.chance(0.4)) {
        let floors = 5 + rng.below(5) as u8 + if from_center < 1.5 { 2 } else { 0 };
        let sort = if rng.chance(0.55) { Sort::Offices } else { Sort::Hotel };
        let name = names::tower(rng, sort == Sort::Hotel);
        raise(c, Plan { min: min + 0.6, max: max - 0.6, base: 0.0, floors, sort, front, name }, rng);
        return;
    }
    if chance < 0.13 {
        // A parking lot.
        c.seen(0, Paint::Slate, Vec3::new(min.x, -0.05, min.y), Vec3::new(max.x, 0.05, max.y));
        for i in 0..4 {
            let at = Vec3::new(min.x + 3.0 + i as f32 * 4.6, 0.05, (min.y + max.y) / 2.0 + rng.range(-1.0, 1.0));
            c.seen(0, Paint::Cream, Vec3::new(at.x + 2.2, 0.05, at.z - 2.6), Vec3::new(at.x + 2.32, 0.06, at.z + 2.6));
            let yaw = if rng.chance(0.5) { 0.0 } else { PI };
            if rng.chance(0.3) { car(c, rng, at, yaw) } else if rng.chance(0.5) { wreck(c, rng, at, yaw + 0.06) }
        }
        c.open.push(w + Vec3::new((min.x + max.x) / 2.0, 0.05, min.y + 2.0));
    } else if chance < 0.24 {
        // A park, or what a park is without a sun.
        for _ in 0..7 {
            let (x, z) = (rng.range(min.x + 1.0, max.x - 1.0), rng.range(min.y + 1.0, max.y - 1.0));
            tree(c, rng, Scenery::DeadTree, x, z);
        }
        let mid = (min + max) / 2.0;
        c.block(0, Paint::Rock, Vec3::new(mid.x - 0.7, 0.0, mid.y - 0.7), Vec3::new(mid.x + 0.7, 1.1, mid.y + 0.7));
        c.put(0, &BlockModel::new().cube(Paint::Copper, [0.0, 1.9, 0.0], [0.5, 1.6, 0.4]).cube(Paint::Copper, [0.0, 2.9, 0.0], [0.34, 0.36, 0.34]).segment(Paint::Copper, [0.2, 2.5, 0.0], [0.9, 3.3, 0.2], 0.14).segment(Paint::Copper, [-0.2, 2.5, 0.0], [-0.4, 1.7, 0.2], 0.14), Vec3::new(mid.x, 0.0, mid.y), rng.range(0.0, TAU));
        c.offers(Touchy::Statue, w + Vec3::new(mid.x, 0.0, mid.y), 0.0).twin = true;
        c.open.push(w + Vec3::new(mid.x + 3.0, 0.0, mid.y));
    } else {
        let (sort, floors) = match rng.unit() { x if x < 0.38 => (Sort::Shop, 1 + rng.below(3) as u8), x if x < 0.5 => (Sort::Diner, 1), x if x < 0.6 => (Sort::Clinic, 2), x if x < 0.68 => (Sort::Garage, 1), _ => (Sort::Flats, 3 + rng.below(3) as u8) };
        let nth = nth_lot(c, lot);
        let name = match sort { Sort::Shop => names::business(nth, 0), Sort::Diner => names::business(nth, 1), Sort::Clinic => names::business(nth, 2), Sort::Garage => names::business(nth, 3), _ => "FLATS".into() };
        let shrink = Vec2::new(rng.range(0.8, 3.0), rng.range(0.6, 5.0));
        raise(c, Plan { min: min + 0.4, max: max - shrink, base: 0.0, floors, sort, front, name }, rng);
        // A machine on the other side of the house, where there is room beside it.
        if shrink.x > 1.9 && rng.chance(0.35) { super::build::vending(c, rng, Vec3::new(max.x - shrink.x + 0.5, 0.0, (min.y + max.y) / 2.0 - 5.0), Vec2::X) }
        if rng.chance(0.5) {
            // Bins along the side of the house, where there is never a door.
            let at = Vec3::new(max.x - 0.25, 0.0, (min.y + max.y) / 2.0);
            c.holds.push(Hold { at: w + at + Vec3::Y, kind: Holds::Bin, locked: false, least: Rare::Plain });
            c.put(0, &BlockModel::new().cube(Paint::Teal, [0.0, 0.6, 0.0], [1.6, 1.2, 0.9]).cube(Paint::Dark, [0.0, 1.24, -0.05], [1.64, 0.08, 0.95]), at, FRAC_PI_2);
            let (mid, half) = (c.corner() + at, Vec3::new(0.45, 0.0, 0.8));
            c.solid(mid - half, mid + half + Vec3::Y * 1.28, 0);
        }
    }
}

/// How many of the houses have a garage, and in how many of those the car is still there.
const GARAGES: f32 = 0.55;
const GARAGE_CARS: f32 = 0.45;

/// A mailbox on a post, its flap to the street.
fn mailbox(c: &mut Chunk, at: Vec2, north: bool) {
    let s = if north { -1.0 } else { 1.0 };
    let m = BlockModel::new().cube(Paint::Oak, [0.0, 0.5, 0.0], [0.09, 1.0, 0.09]).cube(Paint::Teal, [0.0, 1.13, 0.0], [0.26, 0.26, 0.44]).cube(Paint::Red, [0.145, 1.2, -0.08], [0.02, 0.16, 0.05]).cube(Paint::Cream, [0.0, 1.13, 0.225], [0.2, 0.2, 0.01]);
    let p = Vec3::new(at.x, 0.0, at.y);
    c.put(0, &m, p, if north { PI } else { 0.0 });
    let w = c.corner() + p;
    c.solid(w - Vec3::new(0.13, 0.0, 0.22), w + Vec3::new(0.13, 1.26, 0.22), 0);
    c.holds.push(Hold { at: w + Vec3::new(0.0, 1.1, s * 0.17), kind: Holds::Mailbox, locked: false, least: Rare::Plain });
}

fn homes_lot(c: &mut Chunk, rng: &mut Rng, min: Vec2, max: Vec2, front: u8, lot: usize) {
    let nth = nth_lot(c, lot);
    let chance = rng.unit();
    if chance < 0.12 {
        for _ in 0..5 {
            let (x, z) = (rng.range(min.x + 1.0, max.x - 1.0), rng.range(min.y + 1.0, max.y - 1.0));
            tree(c, rng, Scenery::DeadTree, x, z);
        }
        return;
    }
    let (sort, floors) = match chance { x if x < 0.22 => (Sort::Shop, 1), x if x < 0.28 => (Sort::Diner, 1), x if x < 0.36 => (Sort::Garage, 1), x if x < 0.45 => (Sort::Flats, 3), _ => (Sort::House, 1 + rng.below(2) as u8) };
    let size = Vec2::new(rng.range(10.0, 13.0), rng.range(10.5, 13.5));
    let slack = max - min - size;
    // Beside every other house is a garage; then the house stands on the one side of the lot and that on the other.
    let garage = (sort == Sort::House && slack.x > super::build::GARAGE.x + 1.5 && rng.chance(GARAGES)).then(|| rng.chance(0.5));
    let share = match garage { Some(true) => 0.03, Some(false) => 0.97, None => rng.range(0.2, 0.8) };
    let at = min + Vec2::new(slack.x * share, if front == 0 { 3.5 } else { slack.y - 3.5 });
    let name = match sort { Sort::Shop => names::business(nth, 0), Sort::Diner => names::business(nth, 1), Sort::Garage => names::business(nth, 3), Sort::Flats => "FLATS".into(), _ => "HOUSE".into() };
    raise(c, Plan { min: at, max: at + size, base: 0.0, floors, sort, front, name }, rng);
    if let Some(right) = garage {
        let half = super::build::GARAGE.x / 2.0 + 0.45;
        let gate = Vec2::new(if right { max.x - half } else { min.x + half }, if front == 0 { at.y } else { at.y + size.y });
        super::build::garage(c, rng, gate, if front == 0 { 1.0 } else { -1.0 });
        if rng.chance(GARAGE_CARS) { let yaw = if rng.chance(0.5) { 0.0 } else { PI }; car(c, rng, Vec3::new(gate.x, 0.05, gate.y + if front == 0 { 3.5 } else { -3.5 }), yaw) }
    }
    if matches!(sort, Sort::House | Sort::Flats) && rng.chance(0.6) { mailbox(c, Vec2::new((min.x + max.x) / 2.0, if front == 0 { min.y + 0.5 } else { max.y - 0.5 }), front == 0) }
    if sort == Sort::House {
        let paint = if rng.chance(0.5) { Paint::Cream } else { Paint::Wood };
        let back = if front == 0 { max.y } else { min.y };
        fence(c, Vec2::new(min.x, back), Vec2::new(max.x, back), 0.0, paint, 1.1);
        let side = if rng.chance(0.5) { min.x } else { max.x };
        fence(c, Vec2::new(side, min.y + 3.0), Vec2::new(side, max.y - 3.0), 0.0, paint, 1.1);
    }
    let yard = if front == 0 { max.y - 2.5 } else { min.y + 2.5 };
    let x = min.x + rng.range(2.0, 6.0);
    if rng.chance(0.8) { tree(c, rng, Scenery::DeadTree, x, yard) }
    if garage.is_none() && rng.chance(0.22) {
        let x = if at.x - min.x > 3.6 { min.x + 1.7 } else if max.x - at.x - size.x > 3.6 { max.x - 1.7 } else { return };
        car(c, rng, Vec3::new(x, 0.0, (min.y + max.y) / 2.0), 0.0);
    }
}

fn works(c: &mut Chunk, rng: &mut Rng, rail: bool) {
    let w = c.corner();
    raise(c, Plan { min: Vec2::new(KERB + 1.0, KERB + 1.5), max: Vec2::new(if rail { 26.0 } else { 27.5 }, 52.0), base: 0.0, floors: 1, sort: Sort::Warehouse, front: 3, name: "WAREHOUSE".into() }, rng);
    // Containers in the yard, stacked so that one can get up on them.
    for i in 0..6 {
        let at = Vec2::new(39.0 + (i % 3) as f32 * 5.4, if i < 3 { 14.0 } else { 26.5 });
        if rng.chance(0.75) {
            let paint = *rng.pick(&[Paint::Rust, Paint::Teal, Paint::Mustard, Paint::Coral, Paint::Navy]).unwrap_or(&Paint::Rust);
            let high = if rng.chance(0.3) { 2 } else { 1 };
            for n in 0..high {
                let y = n as f32 * 2.6;
                c.block(0, paint, Vec3::new(at.x - 1.2, y, at.y - 3.0), Vec3::new(at.x + 1.2, y + 2.55, at.y + 3.0));
                for k in 0..7 {
                    c.seen(0, paint, Vec3::new(at.x - 1.25, y + 0.1, at.y - 2.8 + k as f32 * 0.9), Vec3::new(at.x + 1.25, y + 2.45, at.y - 2.6 + k as f32 * 0.9));
                }
            }
            c.holds.push(Hold { at: w + Vec3::new(at.x, 1.0, at.y + 3.1), kind: Holds::Crate, locked: rng.chance(0.3), least: Rare::Plain });
            c.offers(Touchy::Container, w + Vec3::new(at.x - 1.2, 0.0, at.y), -FRAC_PI_2);
        }
    }
    if !rail {
        raise(c, Plan { min: Vec2::new(38.0, 38.0), max: Vec2::new(50.0, 49.0), base: 0.0, floors: 1, sort: Sort::Garage, front: 2, name: "WORKSHOP".into() }, rng);
        car(c, rng, Vec3::new(53.5, 0.0, 44.0), 0.0);
    }
    // A chimney, for finding the way by.
    c.put(0, &BlockModel::new().cylinder(Paint::Brick, [0.0, 9.0, 0.0], [2.2, 18.0, 2.2]).cylinder(Paint::Cream, [0.0, 16.0, 0.0], [2.24, 1.0, 2.24]).cube(Paint::Red, [0.0, 18.1, 0.0], [0.24, 0.24, 0.24]), Vec3::new(52.0, 0.0, 34.0), 0.0);
    c.solid(w + Vec3::new(51.1, 0.0, 33.1), w + Vec3::new(52.9, 18.0, 34.9), 0);
    c.lamps.push(Lamp { at: w + Vec3::new(52.0, 18.4, 34.0), rgb: [1.0, 0.12, 0.08], power: 0.5, reach: 18.0, flickers: true });
}

/// A fire that never goes out, with somewhere to sit.
fn hearth(c: &mut Chunk, at: Vec3, large: bool) {
    let s = if large { 1.7 } else { 1.0 };
    let mut m = BlockModel::new();
    for i in 0..10 {
        let a = i as f32 / 10.0 * TAU;
        m = m.shard(Paint::Rock, [a.cos() * 0.75 * s, 0.12, a.sin() * 0.75 * s], [0.34 * s, 0.3, 0.34 * s]);
    }
    for i in 0..4 {
        let a = i as f32 / 4.0 * TAU + 0.4;
        m = m.segment(Paint::Burnt, [a.cos() * 0.6 * s, 0.1, a.sin() * 0.6 * s], [-a.cos() * 0.1, 0.65 * s, -a.sin() * 0.1], 0.13 * s);
        m = m.segment(Paint::Walnut, [(a + 0.8).cos() * 2.5 * s - 0.8 * (a + 0.8).sin(), 0.22, (a + 0.8).sin() * 2.5 * s + 0.8 * (a + 0.8).cos()], [(a + 0.8).cos() * 2.5 * s + 0.8 * (a + 0.8).sin(), 0.22, (a + 0.8).sin() * 2.5 * s - 0.8 * (a + 0.8).cos()], 0.36);
    }
    c.put(0, &m, at, 0.0);
    let w = c.corner() + at;
    for i in 0..4 { let a = i as f32 / 4.0 * TAU + 1.2; c.offers(Touchy::Log, w + Vec3::new(a.cos(), 0.0, a.sin()) * 2.5 * s, -a - FRAC_PI_2); }
    c.stations.push((Station::Fire, w + Vec3::Y * 0.4));
    c.lamps.push(Lamp { at: w + Vec3::Y * 1.3, rgb: [1.0, 0.5, 0.17], power: if large { 1.5 } else { 1.0 }, reach: if large { 26.0 } else { 17.0 }, flickers: true });
}

pub(super) fn person(c: &mut Chunk, rng: &mut Rng, at: Vec3, yaw: f32, job: Job) {
    let w = c.corner();
    let y = c.height(w.x + at.x, w.z + at.z).max(at.y);
    c.people.push(Person { at: Vec3::new(w.x + at.x, y, w.z + at.z), yaw, name: names::someone(rng), job, seed: rng.next_u64() as u32 });
}

/// A wall of doors, car roofs and road signs, with two ways in.
fn palisade(c: &mut Chunk, rng: &mut Rng, base: f32, edge: f32) {
    let step = 2.0;
    for side in 0..4 {
        let mut s = edge;
        while s < CHUNK - edge - 0.1 {
            let gate = side < 2 && (s + step / 2.0 - CHUNK / 2.0).abs() < 4.2;
            if !gate {
                // The corners belong to two of the sides: twice there, a corner flickers.
                let (z0, z1) = (s.max(edge + 0.25), (s + step).min(CHUNK - edge - 0.25));
                let (a, b) = match side { 0 => (Vec2::new(s, edge), Vec2::new(s + step, edge + 0.25)), 1 => (Vec2::new(s, CHUNK - edge - 0.25), Vec2::new(s + step, CHUNK - edge)), 2 => (Vec2::new(edge, z0), Vec2::new(edge + 0.25, z1)), _ => (Vec2::new(CHUNK - edge - 0.25, z0), Vec2::new(CHUNK - edge, z1)) };
                let paint = *rng.pick(&[Paint::Rust, Paint::Metal, Paint::Teal, Paint::Wood, Paint::Mustard, Paint::Iron]).unwrap_or(&Paint::Rust);
                let tall = rng.range(2.5, 3.4);
                c.block(0, paint, Vec3::new(a.x, base - 0.4, a.y), Vec3::new(b.x, base + tall, b.y));
            }
            s += step;
        }
    }
    let w = c.corner();
    for z in [edge, CHUNK - edge] {
        for x in [CHUNK / 2.0 - 4.4, CHUNK / 2.0 + 4.4] {
            c.block(0, Paint::Iron, Vec3::new(x - 0.25, base, z - 0.25), Vec3::new(x + 0.25, base + 4.4, z + 0.25));
            c.seen(0, Paint::Glow, Vec3::new(x - 0.18, base + 4.4, z - 0.18), Vec3::new(x + 0.18, base + 4.75, z + 0.18));
        }
        c.lamps.push(Lamp { at: w + Vec3::new(CHUNK / 2.0, base + 4.6, z), rgb: [1.0, 0.72, 0.4], power: 0.9, reach: 17.0, flickers: false });
        // Lights on a string.
        let hangs = |i: usize| { let t = i as f32 / 9.0; Vec3::new(CHUNK / 2.0 - 4.4 + 8.8 * t, base + 4.4 - (t * PI).sin() * 0.7, z) };
        for i in 0..9 { c.put(0, &BlockModel::new().segment(Paint::Dark, hangs(i).into(), hangs(i + 1).into(), 0.025), Vec3::ZERO, 0.0) }
        for i in 1..9 {
            let p = hangs(i);
            c.seen(0, [Paint::Glow, Paint::Red, Paint::Aether][i % 3], p - 0.06, p + 0.06);
        }
    }
}

fn kindling(c: &mut Chunk, rng: &mut Rng) {
    pavement(c);
    c.name = Some("KINDLING".into());
    let w = c.corner();
    palisade(c, rng, 0.0, 9.0);
    c.seen(0, Paint::Slate, Vec3::new(9.3, -0.05, 9.3), Vec3::new(54.7, 0.04, 54.7));
    hearth(c, Vec3::new(32.0, 0.04, 32.0), true);
    super::fairground::speaker(c, Vec3::new(36.6, 0.04, 47.0));
    // The houses: a store, a workshop, a kitchen, somewhere to sleep.
    raise(c, Plan { min: Vec2::new(10.5, 10.5), max: Vec2::new(22.5, 20.5), base: 0.0, floors: 1, sort: Sort::Home, front: 2, name: "THE LONG BED".into() }, rng);
    raise(c, Plan { min: Vec2::new(42.0, 10.5), max: Vec2::new(53.5, 20.5), base: 0.0, floors: 2, sort: Sort::Home, front: 2, name: "THE KITCHEN".into() }, rng);
    raise(c, Plan { min: Vec2::new(10.5, 43.5), max: Vec2::new(22.5, 53.5), base: 0.0, floors: 2, sort: Sort::Home, front: 0, name: "THE LAST LIBRARY".into() }, rng);
    let stall = |awning: Paint| BlockModel::new().cube(Paint::Oak, [0.0, 0.5, 0.0], [3.2, 1.0, 0.8]).cube(Paint::Walnut, [0.0, 1.02, 0.0], [3.4, 0.07, 1.0]).cube(Paint::Iron, [-1.6, 1.4, -0.9], [0.09, 2.8, 0.09]).cube(Paint::Iron, [1.6, 1.4, -0.9], [0.09, 2.8, 0.09]).cube(Paint::Iron, [-1.6, 1.2, 0.5], [0.09, 2.4, 0.09]).cube(Paint::Iron, [1.6, 1.2, 0.5], [0.09, 2.4, 0.09]).cube(awning, [0.0, 2.62, -0.2], [3.6, 0.07, 1.9]).rotated([12.0, 0.0, 0.0]).cube(Paint::Coral, [-0.9, 1.2, 0.1], [0.4, 0.3, 0.3]).cube(Paint::Teal, [0.1, 1.16, 0.0], [0.5, 0.22, 0.4]).cylinder(Paint::Copper, [1.0, 1.24, 0.1], [0.26, 0.4, 0.26]).cylinder(Paint::Glow, [0.0, 2.3, 0.3], [0.16, 0.2, 0.16]);
    for (at, yaw, paint, job) in [(Vec2::new(44.5, 30.0), -FRAC_PI_2, Paint::Mustard, Job::Trader), (Vec2::new(44.5, 37.0), -FRAC_PI_2, Paint::Teal, Job::Cook), (Vec2::new(20.0, 30.0), FRAC_PI_2, Paint::Coral, Job::Teacher)] {
        c.put(0, &stall(paint), Vec3::new(at.x, 0.04, at.y), yaw);
        let half = Vec3::new(0.5, 0.0, 1.7);
        let p = w + Vec3::new(at.x, 0.04, at.y);
        c.solid(p - half, p + half + Vec3::Y * 1.05, 0);
        let back = Vec2::new(yaw.sin(), yaw.cos()) * -1.1;
        person(c, rng, Vec3::new(at.x + back.x, 0.04, at.y + back.y), yaw, job);
        super::fairground::bulb(c, p + Vec3::Y * 2.2, 0.35);
        c.offers(Touchy::Stall, p, yaw);
        c.lamps.push(Lamp { at: p + Vec3::Y * 2.2, rgb: [1.0, 0.72, 0.38], power: 0.7, reach: 9.0, flickers: false });
    }
    // The yard: a lift for cars, a bench, dummies to hit.
    c.put(0, &BlockModel::new().cube(Paint::Iron, [-2.0, 1.6, 0.0], [0.2, 3.2, 0.2]).cube(Paint::Iron, [2.0, 1.6, 0.0], [0.2, 3.2, 0.2]).cube(Paint::Iron, [0.0, 3.2, 0.0], [4.4, 0.24, 0.24]).segment(Paint::Metal, [0.6, 3.1, 0.0], [0.6, 2.1, 0.0], 0.05).cube(Paint::Mustard, [0.6, 2.0, 0.0], [0.3, 0.3, 0.2]).cube(Paint::Glow, [0.0, 3.04, 0.0], [0.8, 0.06, 0.12]), Vec3::new(44.0, 0.04, 47.0), 0.0);
    c.lamps.push(Lamp { at: w + Vec3::new(44.0, 2.9, 47.0), rgb: [0.75, 0.9, 1.0], power: 0.7, reach: 11.0, flickers: false });
    c.cars.push(CarSpot { at: w + Vec3::new(44.0, 0.04, 48.5), yaw: 0.0, kind: CarKind::Hatch, state: 0.42 });
    c.cars.push(CarSpot { at: w + Vec3::new(36.5, 0.04, 57.0), yaw: FRAC_PI_2, kind: CarKind::Bike, state: 0.5 });
    person(c, rng, Vec3::new(40.5, 0.04, 48.0), FRAC_PI_2, Job::Mechanic);
    person(c, rng, Vec3::new(27.4, 0.04, 26.5), 2.4, Job::Keeper);
    c.people.last_mut().expect("just put there").name = "ALMA WHO KEEPS THE FIRE".into();
    person(c, rng, Vec3::new(36.5, 0.04, 26.8), -2.4, Job::Friend);
    for (at, yaw) in [(Vec2::new(36.4, 34.8), -2.2), (Vec2::new(28.0, 36.0), 2.4), (Vec2::new(24.0, 22.5), 0.4), (Vec2::new(40.0, 23.0), -0.6), (Vec2::new(31.0, 51.0), 3.0)] {
        person(c, rng, Vec3::new(at.x, 0.04, at.y), yaw, Job::Resident);
    }
    let bench = BlockModel::new().cube(Paint::Oak, [0.0, 0.88, 0.0], [2.2, 0.1, 0.85]).cube(Paint::Iron, [-0.95, 0.42, 0.0], [0.1, 0.84, 0.7]).cube(Paint::Iron, [0.95, 0.42, 0.0], [0.1, 0.84, 0.7]).cube(Paint::Red, [0.6, 1.03, 0.0], [0.4, 0.2, 0.24]).cube(Paint::Steel, [-0.5, 1.04, 0.1], [0.2, 0.22, 0.34]);
    c.put(0, &bench, Vec3::new(49.5, 0.04, 43.0), 0.0);
    c.solid(w + Vec3::new(48.4, 0.0, 42.6), w + Vec3::new(50.6, 0.95, 43.4), 0);
    c.stations.push((Station::Bench, w + Vec3::new(49.5, 1.0, 43.2)));
    c.put(0, &BlockModel::new().cube(Paint::Walnut, [0.0, 0.4, 0.0], [1.5, 0.76, 0.8]).cube(Paint::Copper, [0.0, 0.82, 0.0], [1.54, 0.1, 0.84]).cube(Paint::Copper, [0.0, 0.5, 0.41], [0.24, 0.24, 0.04]), Vec3::new(25.0, 0.04, 43.0), 0.0);
    c.solid(w + Vec3::new(24.2, 0.0, 42.6), w + Vec3::new(25.8, 0.9, 43.4), 0);
    c.stations.push((Station::Stash, w + Vec3::new(25.0, 0.9, 43.2)));
    c.put(0, &BlockModel::new().cube(Paint::Walnut, [0.0, 1.4, 0.0], [2.2, 1.4, 0.1]).cube(Paint::Wood, [-1.0, 0.9, -0.04], [0.12, 1.8, 0.12]).cube(Paint::Wood, [1.0, 0.9, -0.04], [0.12, 1.8, 0.12]).cube(Paint::Bone, [-0.6, 1.6, 0.07], [0.5, 0.6, 0.02]).cube(Paint::Cream, [0.1, 1.45, 0.07], [0.5, 0.7, 0.02]).cube(Paint::Mustard, [0.72, 1.6, 0.07], [0.4, 0.5, 0.02]).cube(Paint::Glow, [0.0, 2.2, 0.1], [1.6, 0.05, 0.05]), Vec3::new(25.6, 0.04, 23.4), 0.8);
    c.stations.push((Station::Quests, w + Vec3::new(25.7, 1.3, 23.6)));
    for i in 0..3 {
        let at = Vec3::new(14.0 + i as f32 * 2.6, 0.04, 38.5);
        c.stations.push((Station::Dummy, w + at + Vec3::Y));
    }
    c.stations.push((Station::Guitar, w + Vec3::new(29.0, 0.6, 28.6)));
    slots(c, Vec3::new(41.0, 0.04, 26.0), 0.9);
    c.put(0, &BlockModel::new().cube(Paint::Iron, [0.0, 0.08, 0.0], [0.24, 0.16, 0.26]).cube(Paint::Oak, [0.0, 0.34, 0.0], [0.36, 0.4, 0.1]).cube(Paint::Oak, [0.0, 0.6, 0.0], [0.27, 0.24, 0.1]).cylinder(Paint::Dark, [0.0, 0.44, 0.05], [0.12, 0.02, 0.12]).cube(Paint::Walnut, [0.0, 0.94, 0.0], [0.06, 0.6, 0.04]), Vec3::new(29.0, 0.04, 28.6), 2.2);
    for (x, z) in [(20.0, 6.2), (44.0, 57.8), (6.2, 44.0), (57.8, 20.0)] {
        lamp_post(c, Vec3::new(x, KERB_TALL, z), Vec2::new((x - 32.0_f32).signum() * f32::from(!(10.0..54.0).contains(&x)), (z - 32.0_f32).signum() * f32::from(!(10.0..54.0).contains(&z))), true, true);
    }
}

/// Where they fight for tokens: a ring of seats and car doors under lights, four gates, and a bell.
fn pit(c: &mut Chunk) {
    pavement(c);
    c.name = Some("THE PIT".into());
    let (w, mid, ring) = (c.corner(), CHUNK / 2.0, super::pit::RING);
    c.seen(0, Paint::Slate, Vec3::new(9.3, -0.05, 9.3), Vec3::new(54.7, 0.03, 54.7));
    // Sand, with the last evening still in it.
    let mut floor = BlockModel::new().cylinder(Paint::Sand, [0.0, 0.0, 0.0], [ring * 2.0, 0.06, ring * 2.0]).cylinder(Paint::Ochre, [0.0, 0.035, 0.0], [ring * 0.7, 0.02, ring * 0.7]).cylinder(Paint::Sand, [0.0, 0.05, 0.0], [ring * 0.62, 0.02, ring * 0.62]);
    for i in 0..11 { let a = i as f32 * 2.4; floor = floor.cube([Paint::Rust, Paint::Burnt, Paint::Mud][i % 3], [a.sin() * (3.0 + i as f32), 0.045, a.cos() * (3.0 + i as f32)], [0.9 + 0.1 * i as f32, 0.02, 0.5]).rotated([0.0, a * 40.0, 0.0]) }
    c.put(0, &floor, Vec3::new(mid, 0.05, mid), 0.0);
    let paints = [Paint::Rust, Paint::Teal, Paint::Coral, Paint::Metal, Paint::Mustard, Paint::Navy];
    const PARTS: usize = 40;
    for i in 0..PARTS {
        let a = i as f32 / PARTS as f32 * TAU;
        let at = |r: f32, y: f32| Vec3::new(mid + a.cos() * r, y, mid + a.sin() * r);
        // Four gates across the corners for them, and one toward home for you.
        let gate = (a - TAU / 8.0).rem_euclid(TAU / 4.0);
        let gate = gate.min(TAU / 4.0 - gate) < 0.17;
        let door = (a - PI).abs() < 0.24;
        let yaw = -a.to_degrees() + 90.0;
        if door { continue }
        if gate {
            c.put(0, &BlockModel::new().cube(Paint::Dark, [0.0, 1.5, 0.0], [2.9, 3.0, 0.14]).cube(Paint::Iron, [-0.8, 1.5, -0.1], [0.1, 3.0, 0.1]).cube(Paint::Iron, [0.0, 1.5, -0.1], [0.1, 3.0, 0.1]).cube(Paint::Iron, [0.8, 1.5, -0.1], [0.1, 3.0, 0.1]).cube(Paint::Red, [0.0, 3.05, -0.1], [2.8, 0.12, 0.1]), at(ring + 0.3, 0.05), -a - FRAC_PI_2);
        } else {
            c.put(0, &BlockModel::new().cube(paints[i % paints.len()], [0.0, 0.65, 0.0], [2.8, 1.3, 0.2]).cube(Paint::Cream, [0.0, 1.0, -0.11], [2.4, 0.12, 0.02]).cube(Paint::Iron, [0.0, 1.32, 0.0], [2.85, 0.08, 0.26]), at(ring + 0.3, 0.05), -a - FRAC_PI_2);
        }
        let p = w + at(ring + 0.3, 0.0);
        c.turned(p, Vec2::new(1.42, 0.13), if gate { 3.0 } else { 1.35 }, -a - FRAC_PI_2);
        // The seats behind, three rows of them, and who still comes.
        if !gate {
            for row in 0..3_u8 {
                let (r, y) = (ring + 1.9 + f32::from(row) * 1.3, 0.5 + f32::from(row) * 0.55);
                c.put(0, &BlockModel::new().cube(Paint::Planks, [0.0, 0.0, 0.0], [2.9 + 0.2 * f32::from(row), 0.1, 0.9]).cube(Paint::Iron, [0.0, -y / 2.0, 0.3], [2.4, y, 0.08]), at(r, y), -a - FRAC_PI_2);
                if (i * 7 + usize::from(row) * 5).is_multiple_of(4) {
                    let look = (i + usize::from(row)) as u32;
                    let mut who = bodies::person((look % 8) as u8, look).still(&if look.is_multiple_of(2) { bodies::sits() } else { bodies::reaches() });
                    for p in &mut who.parts { if look.is_multiple_of(3) { p.paint = Paint::Slate } }
                    c.put(0, &who, at(r, y + 0.05), -a - FRAC_PI_2 + PI);
                }
            }
            let p = w + at(ring + 3.2, 0.0);
            c.solid(p - Vec3::new(1.2, 0.0, 1.2), p + Vec3::new(1.2, 1.7, 1.2), 0);
        }
        let _ = yaw;
    }
    // Four masts with everything on them that still burned.
    for (i, rgb) in [[1.0, 0.72, 0.38], [0.55, 0.8, 1.0], [1.0, 0.72, 0.38], [0.55, 0.8, 1.0]].into_iter().enumerate() {
        let a = i as f32 * TAU / 4.0 + 0.45;
        let at = Vec3::new(mid + a.cos() * (ring + 6.5), 0.0, mid + a.sin() * (ring + 6.5));
        c.put(0, &BlockModel::new().cube(Paint::Iron, [0.0, 4.5, 0.0], [0.24, 9.0, 0.24]).cube(Paint::Gunmetal, [0.0, 8.9, -0.2], [2.4, 0.9, 0.2]).cube(Paint::Glow, [-0.7, 8.9, -0.32], [0.55, 0.6, 0.05]).cube(Paint::Glow, [0.0, 8.9, -0.32], [0.55, 0.6, 0.05]).cube(Paint::Glow, [0.7, 8.9, -0.32], [0.55, 0.6, 0.05]), at, -a + FRAC_PI_2);
        c.lamps.push(Lamp { at: w + Vec3::new(mid + a.cos() * ring * 0.55, 6.2, mid + a.sin() * ring * 0.55), rgb, power: 1.5, reach: 24.0, flickers: i == 2 });
    }
    // By the door: the bell, and the machine.
    let bell = Vec3::new(mid - ring - 1.4, 0.05, mid - 5.6);
    c.put(0, &BlockModel::new().cube(Paint::Oak, [-0.5, 1.2, 0.0], [0.14, 2.4, 0.14]).cube(Paint::Oak, [0.5, 1.2, 0.0], [0.14, 2.4, 0.14]).cube(Paint::Oak, [0.0, 2.4, 0.0], [1.3, 0.14, 0.2]).cone(Paint::Gold, [0.0, 1.95, 0.0], [0.6, 0.7, 0.6]).shard(Paint::Gold, [0.0, 1.62, 0.0], [0.16, 0.16, 0.16]).segment(Paint::Linen, [0.0, 1.6, 0.0], [0.0, 1.0, 0.0], 0.03), bell, FRAC_PI_2);
    c.stations.push((Station::Bell, w + bell + Vec3::Y * 1.4));
    c.put(0, &BlockModel::new().segment(Paint::Iron, [0.0, 2.4, 0.0], [-0.6, 2.7, 0.0], 0.05), bell, 0.0);
    super::fairground::bulb(c, w + bell + Vec3::new(-0.6, 2.4, 0.0), 0.3);
    c.lamps.push(Lamp { at: w + bell + Vec3::new(-0.6, 2.4, 0.0), rgb: [1.0, 0.7, 0.35], power: 0.7, reach: 9.0, flickers: false });
    slots(c, Vec3::new(mid - ring - 3.4, 0.05, mid + 5.8), FRAC_PI_2);
    // What the wall says, from the street.
    c.put(0, &BlockModel::new().cube(Paint::Dark, [0.0, 4.6, 0.0], [5.6, 1.5, 0.2]).cube(Paint::Red, [0.0, 5.4, -0.02], [5.8, 0.12, 0.26]).cube(Paint::Red, [0.0, 3.8, -0.02], [5.8, 0.12, 0.26]).cube(Paint::Iron, [-2.9, 2.6, 0.0], [0.2, 5.2, 0.2]).cube(Paint::Iron, [2.9, 2.6, 0.0], [0.2, 5.2, 0.2])
        // P I T, in lamps.
        .cube(Paint::Glow, [1.7, 4.6, -0.13], [0.16, 1.0, 0.06]).cube(Paint::Glow, [1.4, 5.02, -0.13], [0.6, 0.16, 0.06]).cube(Paint::Glow, [1.4, 4.62, -0.13], [0.6, 0.16, 0.06]).cube(Paint::Glow, [1.12, 4.82, -0.13], [0.16, 0.5, 0.06])
        .cube(Paint::Glow, [0.0, 4.6, -0.13], [0.16, 1.0, 0.06]).cube(Paint::Glow, [-1.5, 5.02, -0.13], [0.9, 0.16, 0.06]).cube(Paint::Glow, [-1.5, 4.55, -0.13], [0.16, 0.9, 0.06]), Vec3::new(mid - ring - 4.6, 0.05, mid), FRAC_PI_2);
    c.lamps.push(Lamp { at: w + Vec3::new(mid - ring - 5.6, 4.6, mid), rgb: [1.0, 0.35, 0.2], power: 0.9, reach: 14.0, flickers: true });
}

/// A machine that takes tokens and mostly keeps them.
pub(super) fn slots(c: &mut Chunk, at: Vec3, yaw: f32) {
    c.put(0, &BlockModel::new().cube(Paint::Red, [0.0, 0.85, 0.0], [0.86, 1.7, 0.62]).cube(Paint::Gold, [0.0, 1.74, 0.0], [0.94, 0.1, 0.7]).cube(Paint::Glow, [0.0, 1.98, 0.0], [0.7, 0.34, 0.2]).cube(Paint::Dark, [0.0, 1.2, -0.315], [0.66, 0.34, 0.02]).cube(Paint::Cream, [-0.21, 1.2, -0.33], [0.17, 0.26, 0.02]).cube(Paint::Cream, [0.0, 1.2, -0.33], [0.17, 0.26, 0.02]).cube(Paint::Cream, [0.21, 1.2, -0.33], [0.17, 0.26, 0.02]).cube(Paint::Coral, [-0.21, 1.2, -0.345], [0.09, 0.1, 0.01]).cube(Paint::Gold, [0.0, 1.2, -0.345], [0.09, 0.1, 0.01]).cube(Paint::Coral, [0.21, 1.2, -0.345], [0.09, 0.1, 0.01]).cube(Paint::Steel, [0.0, 0.5, -0.36], [0.6, 0.08, 0.2]).cube(Paint::Dark, [0.0, 0.66, -0.315], [0.5, 0.2, 0.02]).segment(Paint::Steel, [0.48, 0.95, 0.0], [0.56, 1.45, -0.05], 0.05).shard(Paint::Spark, [0.56, 1.5, -0.05], [0.13, 0.13, 0.13]), at, yaw);
    let w = c.corner() + at;
    c.solid(w - Vec3::new(0.45, 0.0, 0.45), w + Vec3::new(0.45, 1.9, 0.45), 0);
    c.stations.push((Station::Slots, w + Vec3::Y * 1.2));
    let out = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
    c.lamps.push(Lamp { at: w + Vec3::Y * 1.7 + out * 0.8, rgb: [1.0, 0.45, 0.35], power: 0.6, reach: 7.0, flickers: false });
}

/// What a settlement is called, without making it.
pub fn settlement_name(world: &World, at: IVec2) -> String {
    names::place(&mut Rng::new(chunk_seed(world.seed ^ 0x9a3e, at)))
}

fn settlement(world: &World, c: &mut Chunk, rng: &mut Rng) {
    let base = c.heights[16 * SIDE + 16];
    c.name = Some(settlement_name(world, c.at));
    let w = c.corner();
    palisade(c, rng, base, 12.5);
    hearth(c, Vec3::new(32.0, base, 32.0), false);
    for (at, front) in [(Vec2::new(14.0, 14.0), 2), (Vec2::new(39.0, 14.0), 2), (Vec2::new(14.0, 39.5), 0), (Vec2::new(39.0, 39.5), 0)] {
        if rng.chance(0.85) {
            let size = Vec2::new(rng.range(9.5, 11.0), rng.range(8.8, 10.0));
            let at = Vec2::new(at.x, if front == 2 { at.y } else { at.y + 10.0 - size.y });
            raise(c, Plan { min: at, max: at + size, base, floors: 1 + rng.below(2) as u8, sort: Sort::Home, front, name: "SOMEBODY'S HOUSE".into() }, rng);
        }
    }
    let y = base;
    person(c, rng, Vec3::new(36.5, y, 30.0), -1.6, Job::Trader);
    if rng.chance(0.7) { person(c, rng, Vec3::new(35.0, y, 36.0), -2.4, Job::Mechanic) }
    person(c, rng, Vec3::new(27.5, y, 31.0), 1.6, Job::Keeper);
    if rng.chance(0.5) { person(c, rng, Vec3::new(29.0, y, 36.0), 2.4, Job::Friend) }
    for _ in 0..3 {
        let a = rng.range(0.0, TAU);
        person(c, rng, Vec3::new(32.0 + a.cos() * 6.5, y, 32.0 + a.sin() * 4.0), a * 7.0 % TAU, Job::Resident);
    }
    c.stations.push((Station::Stash, w + Vec3::new(26.0, y + 0.9, 27.0)));
    c.put(0, &BlockModel::new().cube(Paint::Walnut, [0.0, 0.4, 0.0], [1.5, 0.76, 0.8]).cube(Paint::Copper, [0.0, 0.82, 0.0], [1.54, 0.1, 0.84]), Vec3::new(26.0, y, 27.0), 0.0);
    if rng.chance(0.6) { car(c, rng, Vec3::new(32.0, y, 17.5), FRAC_PI_2) }
}

fn wild(world: &World, c: &mut Chunk, rng: &mut Rng, place: bool) {
    let w = c.corner();
    let (many, kinds): (usize, &[(Scenery, f32)]) = match c.land {
        Land::Woods => (62, &[(Scenery::Pine, 6.0), (Scenery::Birch, 2.0), (Scenery::Bush, 2.0), (Scenery::Grass, 4.0), (Scenery::Stump, 0.6), (Scenery::Rock, 0.7), (Scenery::Snag, 0.4)]),
        Land::Hills => (34, &[(Scenery::Pine, 3.0), (Scenery::Rock, 3.0), (Scenery::Boulder, 1.4), (Scenery::Grass, 2.0), (Scenery::DeadTree, 0.8)]),
        Land::Farms => (26, &[(Scenery::Crop, 6.0), (Scenery::Grass, 3.0), (Scenery::DeadTree, 0.5), (Scenery::Bush, 1.0)]),
        Land::Marsh => (46, &[(Scenery::Reed, 6.0), (Scenery::DeadTree, 2.0), (Scenery::Snag, 1.0), (Scenery::Grass, 2.0)]),
        Land::Ash => (28, &[(Scenery::Snag, 4.0), (Scenery::DeadTree, 2.0), (Scenery::Rock, 1.5), (Scenery::Stump, 1.0)]),
        Land::Snow => (36, &[(Scenery::Pine, 4.0), (Scenery::Rock, 1.2), (Scenery::Stump, 0.6), (Scenery::Boulder, 0.4)]),
        _ => (34, &[(Scenery::Shard, 5.0), (Scenery::Snag, 1.2), (Scenery::Rock, 1.5)]),
    };
    let all: f32 = kinds.iter().map(|k| k.1).sum();
    let ways = Ways::of(world, c);
    // Metres that stay free beside a way, and beside a highway.
    let (verge, shoulder) = (1.4, 3.0);
    let mut stems: Vec<(Vec2, bool)> = Vec::new();
    for _ in 0..many {
        let p = Vec2::new(rng.range(0.5, CHUNK - 0.5), rng.range(0.5, CHUNK - 0.5));
        let at = Vec2::new(w.x, w.z) + p;
        let mut left = rng.unit() * all;
        let what = kinds.iter().find(|k| { left -= k.1; left <= 0.0 }).map_or(Scenery::Grass, |k| k.0);
        let near_road = world.roads_near(at).iter().any(|d| *d < ROAD_HALF + shoulder) || ways.off(world, c, p) < verge;
        // Woods have clearings in them.
        let thick = fbm(world.seed ^ 50, at.x / 38.0, at.y / 38.0, 2);
        let small = matches!(what, Scenery::Grass | Scenery::Bush | Scenery::Reed | Scenery::Crop);
        let cleared = place && (p - CHUNK / 2.0).abs().max_element() < 21.0;
        let ice = c.height(at.x, at.y) < -2.4;
        let rail = world.rail(c.at) && (p.x - CHUNK / 2.0).abs() < if super::train::halt(world, c.at) { 11.0 } else { 6.5 };
        if near_road || rail || cleared || ice || super::finds::taken(c, at, 0.5) || (!small && thick < -0.25) {
            continue;
        }
        // Nothing grows out of something else.
        let apart = |other_small: bool| if small && other_small { 0.0 } else if small || other_small { 0.9 } else if what == Scenery::Boulder { 3.2 } else { 1.9 };
        if stems.iter().any(|(o, s)| o.distance(p) < apart(*s)) { continue }
        stems.push((p, small));
        tree(c, rng, what, p.x, p.y);
        if c.land == Land::Glass && what == Scenery::Shard && rng.chance(0.25) {
            let h = c.height(at.x, at.y);
            c.lamps.push(Lamp { at: Vec3::new(at.x, h + 2.2, at.y), rgb: [0.72, 0.5, 1.0], power: 0.55, reach: 13.0, flickers: false });
        }
    }
    for _ in 0..5 {
        let p = Vec2::new(rng.range(8.0, 56.0), rng.range(8.0, 56.0));
        c.open.push(Vec3::new(w.x + p.x, c.height(w.x + p.x, w.z + p.y), w.z + p.y));
    }
    // Something somebody dropped. There is always something.
    if rng.chance(0.3) {
        let p = Vec2::new(rng.range(6.0, 58.0), rng.range(6.0, 58.0));
        if ways.off(world, c, p) > verge && super::tableaux::free(c, p, 0.4) {
            let y = c.height(w.x + p.x, w.z + p.y);
            c.put(0, &BlockModel::new().cube(Paint::Olive, [0.0, 0.2, 0.0], [0.5, 0.4, 0.34]).cube(Paint::Walnut, [0.0, 0.26, 0.18], [0.3, 0.2, 0.06]), Vec3::new(p.x, y, p.y), rng.range(0.0, TAU));
            c.holds.push(Hold { at: Vec3::new(w.x + p.x, y + 0.5, w.z + p.y), kind: Holds::Bag, locked: false, least: Rare::Plain });
        }
    }
    let highway = c.at.x.rem_euclid(HIGHWAY) == 0;
    if highway && rng.chance(0.4) {
        let z = rng.range(8.0, 56.0);
        let off = world.wander(c.at.x, true, w.z + z) + if rng.chance(0.5) { 2.4 } else { -2.4 };
        // Only inside its own chunk; the other half of the road belongs to the next one.
        if off > 2.0 {
            let at = Vec3::new(off, 0.03, z);
            let yaw = rng.range(-0.3, 0.3);
            if rng.chance(0.3) { car(c, rng, at, yaw) } else { wreck(c, rng, at, yaw) }
        }
    }
}

/// The large thing to come across in a chunk, if it has one, without anybody making it.
pub fn large_at(world: &World, at: IVec2) -> Option<crate::data::finds::Find> {
    let land = world.land(at);
    super::finds::landmark(world, at, land, lonely(world, at, land, &mut Rng::new(chunk_seed(world.seed, at))).is_some())
}

/// What somebody up on a mast would know of a chunk, without anybody making it.
pub fn hearsay(world: &World, at: IVec2) -> Option<(String, super::together::Place)> {
    use super::together::Place as P;
    let land = world.land(at);
    if super::train::halt(world, at) { return Some((super::train::halt_name(world, at), P::Halt)) }
    if at == super::fairground::AT { return Some(("THE LAST FAIR".into(), P::Fair)) }
    if land == Land::Settlement { return Some((settlement_name(world, at), P::Settlement)) }
    if post_of(world, at).is_some() && land.urban() { return Some(("A RACE".into(), P::Race)) }
    if speaker_of(world, at).is_some() && land.urban() { return Some(("A LOUDSPEAKER".into(), P::Speaker)) }
    if let Some(f) = large_at(world, at) { return Some((f.facts().name.into(), P::Odd)) }
    let (name, what) = match lonely(world, at, land, &mut Rng::new(chunk_seed(world.seed, at)))? {
        Alone::Cabin => ("CABIN", P::Camp), Alone::Camp => ("A CAMP", P::Camp), Alone::Farm => ("FARMHOUSE", P::Farm), Alone::Fuel => ("LAST FUEL", P::Fuel), Alone::Motel => ("A MOTEL", P::Odd), Alone::Mast => ("RADIO MAST", P::Mast),
        Alone::Lodge => ("A TALL HOTEL", P::Tower), Alone::Ring => ("STONES OF GLASS", P::Odd), Alone::Crash => ("FLIGHT 41", P::Odd), Alone::Vault => ("A VAULT", P::Vault), Alone::Range => ("SHOOTING RANGE", P::Range), Alone::Graves => return None,
    };
    Some((name.into(), what))
}

/// How many of the crossings have a post at which one can race, how many yards a drain that was left
/// open, and how many places in the country a well.
const POSTS: f32 = 0.12;
const DRAINS: f32 = 0.16;
const WELLS: f32 = 0.07;

/// Where in its chunk a post for races stands, if there is one: beside a crossing, off the road.
fn post_of(world: &World, at: IVec2) -> Option<Vec2> {
    let land = world.land(at);
    if matches!(land, Land::Kindling | Land::Settlement) || at == super::pit::AT || at == super::fairground::AT { return None }
    let mut rng = Rng::new(chunk_seed(world.seed ^ 0x7ace, at));
    let cross = at.x.rem_euclid(HIGHWAY) == 0 && at.y.rem_euclid(HIGHWAY) == 0;
    ((land.urban() && rng.chance(POSTS)) || (cross && rng.chance(0.8))).then_some(Vec2::splat(KERB + 0.1))
}

/// Where a loudspeaker stands, if there is one and no race begins there: beside a crossing, off the road.
fn speaker_of(world: &World, at: IVec2) -> Option<Vec2> {
    let land = world.land(at);
    if matches!(land, Land::Kindling | Land::Settlement) || at == super::pit::AT || at == super::fairground::AT || super::train::halt(world, at) || post_of(world, at).is_some() { return None }
    let mut rng = Rng::new(chunk_seed(world.seed ^ 0x5bea_c3, at));
    let way = at.x.rem_euclid(HIGHWAY) == 0 || at.y.rem_euclid(HIGHWAY) == 0;
    (land.urban() && rng.chance(SPEAKERS) || way && rng.chance(SPEAKERS_OUT)).then_some(Vec2::splat(KERB + 0.1))
}
/// How many of the crossings in a town have a loudspeaker, and how many along the roads outside.
const SPEAKERS: f32 = 0.15;
const SPEAKERS_OUT: f32 = 0.22;

/// Something to do besides staying alive, here and there.
fn pastimes(world: &World, c: &mut Chunk, rng: &mut Rng) {
    let w = c.corner();
    if let Some(p) = post_of(world, c.at) && super::tableaux::free(c, p, 0.5) { super::fairground::race_post(c, Vec3::new(p.x, c.height(w.x + p.x, w.z + p.y), p.y)); }
    else if let Some(p) = speaker_of(world, c.at) && super::tableaux::free(c, p, 0.5) { super::fairground::speaker(c, Vec3::new(p.x, c.height(w.x + p.x, w.z + p.y), p.y)); }
    let town = c.land.urban() && c.land != Land::Kindling;
    if (town && rng.chance(DRAINS) || !c.land.urban() && c.land != Land::Settlement && rng.chance(WELLS)) && let Some(p) = super::tableaux::room_for(world, c, rng, 2.2) {
        super::fairground::well(c, Vec3::new(p.x, c.height(w.x + p.x, w.z + p.y), p.y));
    }
}

fn alone(c: &mut Chunk, rng: &mut Rng, place: Alone) {
    let base = c.heights[16 * SIDE + 16];
    let w = c.corner();
    let mid = CHUNK / 2.0;
    match place {
        Alone::Cabin => {
            raise(c, Plan { min: Vec2::new(27.0, 27.0), max: Vec2::new(35.0, 34.5), base, floors: 1, sort: Sort::Cabin, front: rng.below(4) as u8, name: "CABIN".into() }, rng);
            c.put(0, &BlockModel::new().cube(Paint::Wood, [0.0, 0.4, 0.0], [2.4, 0.8, 0.9]).cube(Paint::Oak, [0.2, 0.9, 0.0], [1.8, 0.25, 0.7]), Vec3::new(38.5, base, 30.0), FRAC_PI_2);
        }
        Alone::Camp => {
            hearth(c, Vec3::new(mid, base, mid), false);
            c.lamps.pop();
            for (a, paint) in [(0.6, Paint::Mustard), (2.4, Paint::Petrol), (4.3, Paint::Coral)] {
                if rng.chance(0.75) {
                    let at = Vec3::new(mid + f32::cos(a) * 5.4, base, mid + f32::sin(a) * 5.4);
                    let m = BlockModel::new().cube(paint, [-0.6, 0.85, 0.0], [0.05, 2.0, 2.5]).rotated([0.0, 0.0, -38.0]).cube(paint, [0.6, 0.85, 0.0], [0.05, 2.0, 2.5]).rotated([0.0, 0.0, 38.0]).cube(Paint::Canvas, [0.0, 0.05, 0.0], [2.2, 0.06, 2.4]).cube(Paint::Linen, [0.0, 0.14, 0.0], [0.7, 0.14, 1.9]);
                    c.put(0, &m, at, -a + FRAC_PI_2);
                    c.stations.push((Station::Bed, w + at + Vec3::Y * 0.4));
                }
            }
            c.put(0, &Thingless::crate_model(), Vec3::new(mid - 3.0, base, mid - 2.5), 0.4);
            c.holds.push(Hold { at: w + Vec3::new(mid - 3.0, base + 0.7, mid - 2.5), kind: Holds::Crate, locked: false, least: Rare::Plain });
            c.pages.push((w + Vec3::new(mid + 2.4, base + 0.05, mid + 1.0), super::tableaux::page_anywhere(rng)));
        }
        Alone::Farm => {
            raise(c, Plan { min: Vec2::new(17.0, 16.0), max: Vec2::new(29.0, 27.0), base, floors: 2, sort: Sort::House, front: 2, name: "FARMHOUSE".into() }, rng);
            raise(c, Plan { min: Vec2::new(36.0, 20.0), max: Vec2::new(47.0, 36.0), base, floors: 1, sort: Sort::Barn, front: 3, name: "BARN".into() }, rng);
            // The field, all round it a fence with a way in, and what still comes up in rows.
            for (a, b) in [((14.0, 40.0), (21.0, 40.0)), ((24.0, 40.0), (33.0, 40.0)), ((14.0, 40.0), (14.0, 51.0)), ((33.0, 40.0), (33.0, 51.0)), ((14.0, 51.0), (33.0, 51.0))] {
                fence(c, Vec2::new(a.0, a.1), Vec2::new(b.0, b.1), base, Paint::Wood, 1.1);
            }
            let scarecrow = Vec2::new(24.0, 45.0);
            for row in 0..6 {
                for i in 0..11 {
                    let p = Vec2::new(15.4 + i as f32 * 1.6, 41.6 + row as f32 * 1.6);
                    if p.distance(scarecrow) > 1.4 && rng.chance(0.75) { tree(c, rng, Scenery::Crop, p.x, p.y) }
                }
            }
            // It has moved again. What it looks like is in data::touch_shapes, for it can be turned.
            let looks = f32::from(rng.below(4) as u8) * FRAC_PI_2 + FRAC_PI_2 / 2.0 + rng.range(-0.3, 0.3);
            c.offers(Touchy::Scarecrow, w + Vec3::new(24.0, base, 45.0), looks);
            c.turned(w + Vec3::new(24.0, base, 45.0), Vec2::splat(0.12), 2.0, 0.0);
            c.put(0, &BlockModel::new().cube(Paint::Iron, [-0.6, 3.5, -0.6], [0.12, 7.0, 0.12]).cube(Paint::Iron, [0.6, 3.5, -0.6], [0.12, 7.0, 0.12]).cube(Paint::Iron, [0.6, 3.5, 0.6], [0.12, 7.0, 0.12]).cube(Paint::Iron, [-0.6, 3.5, 0.6], [0.12, 7.0, 0.12]), Vec3::new(47.0, base, 47.0), 0.4);
            c.offers(Touchy::WindPump, w + Vec3::new(47.0, base, 47.0), 0.4);
            if rng.chance(0.5) { c.cars.push(CarSpot { at: w + Vec3::new(32.5, base, 31.0), yaw: 0.0, kind: if rng.chance(0.5) { CarKind::Pickup } else { CarKind::Bike }, state: rng.range(0.2, 0.7) }) }
        }
        Alone::Fuel => {
            raise(c, Plan { min: Vec2::new(30.0, 34.0), max: Vec2::new(42.0, 43.0), base, floors: 1, sort: Sort::Garage, front: 0, name: "LAST FUEL".into() }, rng);
            // A roof over the pumps.
            for x in [26.0, 40.0] {
                c.block(0, Paint::Iron, Vec3::new(x - 0.2, base, 24.8), Vec3::new(x + 0.2, base + 4.2, 25.2));
            }
            c.block(0, Paint::Cream, Vec3::new(22.5, base + 4.2, 21.0), Vec3::new(43.5, base + 4.7, 29.0));
            c.seen(0, Paint::Coral, Vec3::new(22.4, base + 4.35, 20.9), Vec3::new(43.6, base + 4.55, 29.1));
            c.seen(0, Paint::Slate, Vec3::new(20.0, base - 0.1, 19.0), Vec3::new(45.0, base + 0.04, 33.0));
            for x in [30.0, 36.0] {
                c.block(0, Paint::Red, Vec3::new(x - 0.3, base, 24.6), Vec3::new(x + 0.3, base + 1.5, 25.4));
                c.seen(0, Paint::Aether, Vec3::new(x - 0.2, base + 1.1, 24.55), Vec3::new(x + 0.2, base + 1.35, 25.45));
                c.holds.push(Hold { at: w + Vec3::new(x, base + 1.0, 24.5), kind: Holds::Pump, locked: false, least: Rare::Plain });
            }
            // Water comes out of the wall, not out of the pumps.
            c.put(0, &BlockModel::new().cylinder(Paint::Copper, [0.0, 0.5, 0.0], [0.07, 1.0, 0.07]).segment(Paint::Copper, [0.0, 0.96, 0.0], [-0.22, 0.9, 0.0], 0.06).cylinder(Paint::Red, [0.0, 1.04, 0.0], [0.16, 0.04, 0.16]).cube(Paint::Metal, [-0.24, 0.14, 0.0], [0.4, 0.28, 0.4]), Vec3::new(29.8, base, 38.5), 0.0);
            c.stations.push((Station::Tap, w + Vec3::new(29.6, base + 0.9, 38.5)));
            c.lamps.push(Lamp { at: w + Vec3::new(33.0, base + 3.9, 25.0), rgb: [0.7, 0.95, 1.0], power: 1.0, reach: 16.0, flickers: true });
            c.seen(0, Paint::Aether, Vec3::new(31.5, base + 4.14, 24.8), Vec3::new(34.5, base + 4.2, 25.2));
            if rng.chance(0.6) { car(c, rng, Vec3::new(33.0, base + 0.04, 22.0), FRAC_PI_2) }
        }
        Alone::Motel => {
            raise(c, Plan { min: Vec2::new(16.0, 30.0), max: Vec2::new(48.0, 40.5), base, floors: 2, sort: Sort::Hotel, front: 0, name: format!("{} MOTEL", names::place(rng)) }, rng);
            c.throne = None;
            for i in 0..3 {
                if rng.chance(0.5) { car(c, rng, Vec3::new(22.0 + i as f32 * 8.0, base, 23.0), 0.0) }
            }
            c.put(0, &BlockModel::new().cube(Paint::Iron, [0.0, 3.0, 0.0], [0.25, 6.0, 0.25]).cube(Paint::Dark, [0.0, 6.0, 0.0], [4.0, 1.6, 0.3]).cube(Paint::Violet, [0.0, 6.55, 0.17], [3.4, 0.1, 0.05]).cube(Paint::Violet, [0.0, 5.45, 0.17], [3.4, 0.1, 0.05]).cube(Paint::Red, [-1.0, 6.0, 0.17], [0.9, 0.5, 0.05]).cube(Paint::Red, [0.7, 6.0, 0.17], [1.3, 0.5, 0.05]), Vec3::new(44.0, base, 19.0), 0.3);
            c.offers(Touchy::MotelSign, w + Vec3::new(44.0, base, 19.0), 0.3);
            c.lamps.push(Lamp { at: w + Vec3::new(44.0, base + 5.4, 20.2), rgb: [1.0, 0.3, 0.7], power: 0.9, reach: 18.0, flickers: true });
        }
        Alone::Mast => {
            // Stairs round the outside of it, all the way up.
            let tall = 22.0;
            for (x, z) in [(-1.6, -1.6), (1.6, -1.6), (1.6, 1.6), (-1.6, 1.6)] {
                c.block(0, Paint::Iron, Vec3::new(mid + x - 0.12, base, mid + z - 0.12), Vec3::new(mid + x + 0.12, base + tall, mid + z + 0.12));
            }
            let y = base + tall - 0.24;
            let foot = Vec3::new(mid, base, mid);
            let up = super::winding::winding(y - base, MAST_FLIGHTS, Paint::Iron);
            for (a, b) in up.treads { c.seen(0, Paint::Metal, foot + a, foot + b) }
            for (a, b) in up.hard { c.solid(w + foot + a, w + foot + b, 0) }
            c.layers[0].model.parts.extend(up.bars.parts.into_iter().map(|p| Part { pos: p.pos + foot, ..p }));
            c.block(0, Paint::Iron, Vec3::new(mid - 2.0, y - 0.12, mid - 2.0), Vec3::new(mid + 2.0, y, mid + 2.0));
            c.put(0, &BlockModel::new().cube(Paint::Iron, [0.0, 4.0, 0.0], [0.2, 8.0, 0.2]).cube(Paint::Red, [0.0, 8.1, 0.0], [0.4, 0.4, 0.4]).cube(Paint::Teal, [0.9, 0.35, 0.9], [1.0, 0.7, 0.7]).cube(Paint::Gold, [0.9, 0.72, 0.9], [1.04, 0.1, 0.74]), Vec3::new(mid, y, mid), 0.0);
            c.holds.push(Hold { at: w + Vec3::new(mid + 0.9, y + 0.7, mid + 0.9), kind: Holds::Prize, locked: false, least: Rare::Fine });
            // What wakes it, at the foot.
            let foot = Vec3::new(mid + 5.4, base, mid + 1.0);
            c.put(0, &BlockModel::new().cube(Paint::Olive, [0.0, 0.55, 0.0], [1.0, 1.0, 1.7]).cube(Paint::Dark, [-0.52, 0.7, 0.2], [0.05, 0.5, 0.8]).cube(Paint::Spark, [-0.56, 0.9, -0.5], [0.05, 0.12, 0.12]).cube(Paint::Red, [-0.56, 0.6, -0.5], [0.08, 0.2, 0.1]).cylinder(Paint::Iron, [0.2, 1.3, 0.5], [0.16, 0.6, 0.16]).segment(Paint::Rubber, [-0.4, 0.1, -0.8], [-3.6, 0.06, -1.2], 0.09), foot, 0.0);
            c.solid(w + foot - Vec3::new(0.5, 0.0, 0.85), w + foot + Vec3::new(0.5, 1.05, 0.85), 0);
            c.stations.push((Station::Mast, w + foot + Vec3::new(-0.55, 0.9, -0.4)));
            c.lamps.push(Lamp { at: w + foot + Vec3::new(-0.8, 1.7, 0.0), rgb: [1.0, 0.66, 0.26], power: 0.6, reach: 8.0, flickers: true });
            c.lamps.push(Lamp { at: w + Vec3::new(mid, y + 8.0, mid), rgb: [1.0, 0.14, 0.1], power: 1.4, reach: 34.0, flickers: true });
        }
        Alone::Vault => {
            super::fairground::vault(c, Vec3::new(mid, base, mid - 2.0));
            for (x, z) in [(mid - 9.5, mid + 6.0), (mid + 8.0, mid + 9.0)] { tree(c, rng, Scenery::DeadTree, x, z) }
            for (x, yaw) in [(mid - 4.2, 0.3), (mid + 4.6, -0.5)] { c.put(0, &Thingless::crate_model(), Vec3::new(x, base, mid + 3.4), yaw) }
            // What was written on it.
            c.pages.push((w + Vec3::new(mid + 2.0, base + 0.05, mid + 1.6), [14, 32, 33][rng.below(3)]));
        }
        Alone::Range => {
            super::fairground::range(c, Vec3::new(mid, base, mid + 9.0));
            super::fairground::dice_table(c, Vec3::new(mid + 11.0, base, mid + 11.0));
            if rng.chance(0.6) { car(c, rng, Vec3::new(mid - 11.0, base, mid + 13.0), 0.4) }
        }
        Alone::Graves => {
            for i in 0..18 {
                let p = Vec2::new(18.0 + (i % 6) as f32 * 4.6, 20.0 + (i / 6) as f32 * 7.0);
                if rng.chance(0.85) {
                    c.block(0, Paint::Rock, Vec3::new(p.x - 0.35, base - 0.2, p.y - 0.09), Vec3::new(p.x + 0.35, base + rng.range(0.7, 1.2), p.y + 0.09));
                    c.offers(Touchy::Grave, w + Vec3::new(p.x, base, p.y), 0.0);
                    c.seen(0, Paint::Mud, Vec3::new(p.x - 0.45, base, p.y + 0.2), Vec3::new(p.x + 0.45, base + 0.14, p.y + 2.1));
                }
                if rng.chance(0.15) {
                    c.seen(0, Paint::Glow, Vec3::new(p.x - 0.06, base + 0.14, p.y + 0.3), Vec3::new(p.x + 0.06, base + 0.34, p.y + 0.42));
                    c.lamps.push(Lamp { at: w + Vec3::new(p.x, base + 0.6, p.y + 0.4), rgb: [1.0, 0.6, 0.25], power: 0.35, reach: 7.0, flickers: true });
                }
            }
            for _ in 0..5 {
                let (x, z) = (rng.range(14.0, 50.0), rng.range(42.0, 50.0));
                tree(c, rng, Scenery::DeadTree, x, z);
            }
            c.pages.push((w + Vec3::new(mid, base + 0.05, 41.0), super::tableaux::page_anywhere(rng)));
        }
        Alone::Crash => {
            // Flight 41, or most of it.
            let m = BlockModel::new().cylinder(Paint::Cream, [0.0, 1.6, 0.0], [3.4, 11.0, 3.4]).rotated([90.0, 0.0, 0.0]).cube(Paint::Coral, [0.0, 1.9, 0.0], [3.5, 0.24, 11.0]).cube(Paint::Cream, [6.0, 0.7, 0.8], [9.0, 0.3, 2.4]).rotated([0.0, 0.0, -6.0]).cube(Paint::Cream, [0.0, 4.6, -5.0], [0.25, 3.6, 1.8]).cube(Paint::Dark, [0.0, 1.6, 5.5], [2.4, 2.4, 0.2]);
            let yaw = FRAC_PI_2 * rng.below(2) as f32;
            c.put(0, &m, Vec3::new(mid, base, mid), yaw);
            let half = if yaw == 0.0 { Vec3::new(1.7, 0.0, 5.5) } else { Vec3::new(5.5, 0.0, 1.7) };
            let p = w + Vec3::new(mid, base, mid);
            c.solid(p - half, p + half + Vec3::Y * 3.2, 0);
            c.offers(Touchy::Plane, p, yaw + FRAC_PI_2);
            for _ in 0..4 {
                let q = Vec3::new(mid + rng.range(-9.0, 9.0), base, mid + if rng.chance(0.5) { 7.4 } else { -7.4 } + rng.range(-1.0, 1.0));
                c.put(0, &BlockModel::new().cube(*rng.pick(&[Paint::Rose, Paint::Petrol, Paint::Mustard]).unwrap_or(&Paint::Rose), [0.0, 0.3, 0.0], [0.9, 0.55, 0.35]), q, rng.range(0.0, TAU));
                c.holds.push(Hold { at: w + q + Vec3::Y * 0.6, kind: Holds::Bag, locked: false, least: Rare::Plain });
            }
            // Something under its wing still glows.
            let engine = glam::Quat::from_rotation_y(yaw) * Vec3::new(5.2, 0.75, 2.0);
            c.put(0, &BlockModel::new().cylinder(Paint::Gunmetal, [0.0, 0.0, 0.0], [1.3, 2.2, 1.3]).rotated([90.0, 0.0, 0.0]).cylinder(Paint::Burnt, [0.0, 0.0, 1.06], [1.1, 0.12, 1.1]).rotated([90.0, 0.0, 0.0]).cylinder(Paint::Glow, [0.0, 0.0, 1.11], [0.6, 0.08, 0.6]).rotated([90.0, 0.0, 0.0]), Vec3::new(mid, base, mid) + engine, yaw);
            c.turned(p + engine - Vec3::Y * 0.7, Vec2::new(0.6, 1.05), 1.35, yaw);
            c.lamps.push(Lamp { at: p + engine + glam::Quat::from_rotation_y(yaw) * Vec3::Z * 1.7, rgb: [1.0, 0.45, 0.15], power: 0.6, reach: 13.0, flickers: true });
            c.pages.push((w + Vec3::new(mid + 4.0, base + 0.05, mid + 8.8), 45));
        }
        Alone::Lodge => {
            // A hotel where nobody would have built one.
            let name = names::tower(rng, true);
            raise(c, Plan { min: Vec2::new(21.0, 20.0), max: Vec2::new(43.0, 42.0), base, floors: 6 + rng.below(3) as u8, sort: Sort::Hotel, front: rng.below(4) as u8, name }, rng);
        }
        Alone::Ring => {
            for i in 0..9 {
                let a = i as f32 / 9.0 * TAU;
                let (x, z) = (mid + a.cos() * 9.0, mid + a.sin() * 9.0);
                let tall = rng.range(3.0, 6.0);
                c.put(0, &BlockModel::new().shard(Paint::Violet, [0.0, tall / 2.0, 0.0], [0.7, tall, 0.7]).shard(Paint::Purple, [0.5, tall / 4.0, 0.2], [0.8, tall / 2.0, 0.8]), Vec3::new(x, base, z), a);
                let p = w + Vec3::new(x, base, z);
                c.solid(p - Vec3::new(0.4, 0.0, 0.4), p + Vec3::new(0.4, tall, 0.4), 0);
                // How tall it is, in centimetres: that is how low it sounds.
                c.offers(Touchy::Shard, p, -a - FRAC_PI_2).look = (tall * 100.0) as u32;
            }
            c.lamps.push(Lamp { at: w + Vec3::new(mid, base + 3.0, mid), rgb: [0.75, 0.5, 1.0], power: 1.6, reach: 26.0, flickers: false });
            c.put(0, &BlockModel::new().cube(Paint::Purple, [0.0, 0.36, 0.0], [1.3, 0.62, 0.8]).cube(Paint::Gold, [0.0, 0.7, 0.0], [1.34, 0.12, 0.84]), Vec3::new(mid, base, mid), 0.0);
            c.holds.push(Hold { at: w + Vec3::new(mid, base + 0.7, mid), kind: Holds::Prize, locked: false, least: Rare::Good });
            c.throne = Some(w + Vec3::new(mid, base, mid + 4.0));
        }
    }
    for h in &c.homes {
        c.open.push(Vec3::new(h.min.x - 2.0, base, h.min.z - 2.0));
    }
}

/// Shapes that belong to no room.
struct Thingless;
impl Thingless {
    fn crate_model() -> BlockModel {
        BlockModel::new().cube(Paint::Wood, [0.0, 0.35, 0.0], [0.9, 0.7, 0.7]).cube(Paint::Oak, [0.0, 0.66, 0.0], [0.94, 0.08, 0.74]).cube(Paint::Oak, [0.0, 0.06, 0.0], [0.94, 0.08, 0.74])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::places::Places;

    const WIDE: f32 = 0.3;
    const TALL: f32 = 1.75;
    const SEEDS: u64 = 4;

    #[test]
    fn what_opens_on_an_old_car_is_its_boot_and_not_the_whole_of_it() {
        for yaw in [0.0, 0.7, 2.2, 4.0] {
            let mut c = Chunk::new(IVec2::new(3, -2), Land::Homes, 1);
            wreck(&mut c, &mut Rng::new(1), Vec3::new(30.0, 0.0, 30.0), yaw);
            super::super::contact::settle(&mut c);
            let s = c.lies.holds[0].section;
            assert!(s.half.x < 0.8 && s.half.y < 0.1 && s.half.z < 0.45, "{yaw}: {:?}", s.half);
            // It looks away from the car, so that the lid goes up against the cab.
            let out = s.turn * Vec3::Z;
            assert!(out.dot(s.at - (c.corner() + Vec3::new(30.0, 0.0, 30.0))) > 1.0, "{yaw}");
        }
    }

    #[test]
    fn there_is_no_wall_of_air_round_a_turned_wreck() {
        let at = IVec2::new(1, 1);
        for yaw in [0.0, 0.4, -0.4, FRAC_PI_2 + 0.3] {
            let mut c = Chunk::new(at, Land::Homes, 1);
            let mid = Vec3::new(30.0, 0.0, 30.0);
            wreck(&mut c, &mut Rng::new(1), mid, yaw);
            c.sort();
            let foot = c.corner() + mid;
            let mut places = Places::new(1);
            places.made.insert(at, std::sync::Arc::new(c));
            let turn = glam::Quat::from_rotation_y(yaw);
            for (x, z) in [(1.5, 1.9), (-1.5, 1.9), (1.5, -1.9), (-1.5, -1.9), (1.5, 0.0), (0.0, 2.75)] {
                assert!(places.blocked(foot + turn * Vec3::new(x, 0.0, z), WIDE, TALL).is_none(), "air at {x} {z}, turned {yaw}");
            }
            for (x, z) in [(0.8, 1.9), (-0.8, 1.9), (0.0, 0.0), (0.8, -1.9)] {
                assert!(places.blocked(foot + turn * Vec3::new(x, 0.0, z), WIDE, TALL).is_some(), "nothing at {x} {z}, turned {yaw}");
            }
        }
    }

    #[test]
    fn one_gets_to_the_wall_of_the_pit() {
        let mut places = Places::new(1);
        let c = places.chunk(super::super::pit::AT);
        let mid = c.corner() + Vec3::new(CHUNK / 2.0, 0.1, CHUNK / 2.0);
        let ring = super::super::pit::RING;
        assert!(places.blocked(mid + Vec3::X * (ring - 0.2), WIDE, TALL).is_none());
        assert!(places.blocked(mid + Vec3::X * (ring + 0.3), WIDE, TALL).is_some());
    }

    #[test]
    fn boards_and_posts_at_home_are_walked_round() {
        for seed in 0..SEEDS {
            let mut places = Places::new(seed);
            places.chunk(IVec2::ZERO);
            for (what, x, z) in [("the board", 25.6, 23.4), ("the lift", 42.0, 47.0), ("the lift", 46.0, 47.0)] {
                assert!(places.blocked(Vec3::new(x, 0.1, z), WIDE, TALL).is_some(), "seed {seed}: {what} is air");
            }
        }
    }

    #[test]
    fn nothing_is_built_on_ice_nor_on_rails_nor_into_houses() {
        let (mut yards, mut bins, mut crossings) = (0, 0, 0);
        for seed in 0..SEEDS {
            let world = World::new(seed);
            let mut places = Places::new(seed);
            for x in -9..9 {
                for z in -9..9 {
                    let at = IVec2::new(x, z);
                    let land = world.land(at);
                    let place = lonely(&world, at, land, &mut Rng::new(chunk_seed(world.seed, at)));
                    let crossing = world.rail(at) && land.urban();
                    if place.is_none() && !crossing && land != Land::City { continue }
                    let c = places.chunk(at);
                    if place.is_some() {
                        yards += 1;
                        let p = c.corner() + Vec3::new(CHUNK / 2.0, 0.0, CHUNK / 2.0);
                        assert!(!places.ice(p), "seed {seed} {at}: on the ice");
                    }
                    for h in c.holds.iter().filter(|h| land == Land::City && h.kind == Holds::Bin && h.at.y == 1.0) {
                        bins += 1;
                        assert!(c.home(h.at).is_none(), "seed {seed} {at}: a bin in a wall");
                        assert!(c.gates.iter().all(|g| !g.door || g.mid.distance(h.at) > 1.5), "seed {seed} {at}: a bin before a door");
                    }
                    if crossing {
                        crossings += 1;
                        let line = c.corner().x + CHUNK / 2.0;
                        assert!(c.solids.iter().all(|s| s.max.y < 0.5 || s.max.x < line - 1.5 || s.min.x > line + 1.5), "seed {seed} {at}: something on the rails");
                    }
                }
            }
        }
        assert!(yards > 20 && bins > 5 && crossings > 5, "{yards} {bins} {crossings}");
    }

    #[test]
    fn a_boulder_is_as_hard_from_the_next_chunk() {
        let at = IVec2::new(1, 1);
        let mut c = Chunk::new(at, Land::Hills, 1);
        let w = c.corner();
        c.solid(w + Vec3::new(-1.5, -0.5, 20.0), w + Vec3::new(2.5, 2.0, 24.0), 0);
        c.sort();
        let mut places = Places::new(1);
        places.made.insert(at, std::sync::Arc::new(c));
        assert!(places.blocked(w + Vec3::new(-1.0, 0.0, 22.0), WIDE, TALL).is_some());
        assert!(places.support(w + Vec3::new(-1.0, 2.0, 22.0), WIDE, 0.1) > 1.9);
        assert!(places.blocked(w + Vec3::new(-2.0, 0.0, 22.0), WIDE, TALL).is_none());
    }

    #[test]
    fn a_pitched_roof_can_be_stood_on() {
        for front in 0..4 {
            let at = IVec2::new(1, 1);
            let mut c = Chunk::new(at, Land::Farms, 1);
            raise(&mut c, Plan { min: Vec2::new(20.0, 20.0), max: Vec2::new(32.0, 30.0), base: 0.0, floors: 1, sort: Sort::Barn, front, name: "BARN".into() }, &mut Rng::new(3));
            c.sort();
            let (w, top) = (c.corner(), c.homes[0].max.y);
            let mut places = Places::new(1);
            places.made.insert(at, std::sync::Arc::new(c));
            // On the ridge, and half way down across it.
            let across = if front % 2 == 0 { Vec3::X * 3.0 } else { Vec3::Z * 2.5 };
            let mid = w + Vec3::new(26.0, 30.0, 25.0);
            let (ridge, side) = (places.support(mid, 0.2, 0.1), places.support(mid + across, 0.2, 0.1));
            assert!(ridge > top + 4.0 && side > top + 1.5 && side < ridge - 1.5, "front {front}: {top} {side} {ridge}");
            // And walked up.
            let mut p = Vec3::new(mid.x, side, mid.z) + across;
            for _ in 0..40 { p = places.walk(p, -Vec2::new(across.x, across.z) / 30.0, WIDE, TALL, crate::sim::places::STEP).0; }
            assert!(p.y > ridge - 0.5, "front {front}: only up to {p}");
        }
    }
}

#[cfg(test)]
mod garages {
    use super::*;
    use crate::sim::chunk::Station;

    /// Beside houses there are garages, with parts and a bench in them and now and then guns, and nothing stands in the way of getting in.
    #[test]
    fn there_are_garages_and_one_gets_into_them() {
        let (mut parts, mut guns, mut mail, mut machines, mut benches) = (0, 0, 0, 0, 0);
        let world = World::new(44);
        let mut places = super::super::places::Places::new(44);
        for (x, z) in (-6..6).flat_map(|x| (-6..6).map(move |z| (x, z))) {
            let at = IVec2::new(x, z);
            if !make(&world, at).land.urban() { continue }
            let c = places.chunk(at).clone();
            for h in &c.holds {
                match h.kind {
                    Holds::PartsRack => {
                        parts += 1;
                        assert!(places.free_near(h.at - Vec3::Y * 1.0, 0.3, 1.78, 1.6).is_some(), "nobody can stand before {}", h.at);
                        benches += usize::from(c.stations.iter().any(|(s, p)| *s == Station::Bench && p.distance(h.at) < 6.0));
                    }
                    Holds::GunSafe => { guns += 1; assert!(h.locked && h.least >= Rare::Good) }
                    Holds::Mailbox => mail += 1,
                    Holds::Vending => machines += 1,
                    _ => {}
                }
            }
        }
        println!("{parts} racks of parts, {guns} gun safes, {mail} mailboxes, {machines} machines");
        assert!(parts > 12 && guns > 5 && mail > 12 && machines > 5 && benches * 2 > parts, "{parts} {guns} {mail} {machines} {benches}");
    }

    /// Rooms are wide enough to fight in.
    #[test]
    fn rooms_are_not_cramped() {
        let world = World::new(44);
        for (x, z) in (-3..5).flat_map(|x| (-3..5).map(move |z| (x, z))) {
            for s in make(&world, IVec2::new(x, z)).spaces { let d = s.max - s.min; assert!(d.x.min(d.z) > 3.0, "{:?} is {} by {}", s.room, d.x, d.z) }
        }
    }
}
