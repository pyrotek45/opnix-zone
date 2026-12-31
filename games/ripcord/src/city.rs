//! Whirl City on paper: an old town that grew by itself. Winding streets between six quarters, a
//! canal, squares with dishes, shops, and courts behind the houses that no map shows. Always the
//! same city, so everybody knows their way.

use crate::{below::{self, BELOW}, folk::{self, ALLEYS, CORPOS, EACH, FOLK, LAST}};
use bevy::prelude::*;
use oz_core::rng::Rng;
use std::{f32::consts::{PI, TAU}, sync::LazyLock};

/// Nobody gets farther from the middle than this.
pub const EDGE: f32 = 124.0;
/// Half as wide as somebody is.
pub const BODY: f32 = 0.38;
/// How far from the middle of a dish one can stand.
pub const DISH_ROOM: f32 = 5.3;
/// How high the floor of a dish is over the street.
pub const DISH_Y: f32 = 0.42;
/// Half as wide as the water, and how far below the street it stands.
pub const CANAL: f32 = 3.6;
pub const WATER: f32 = -1.3;
/// Dishes: the plaza's, one in each quarter, three greens', the one before the tower, the hidden ones,
/// and those of the town below.
pub const SITES: usize = TOWN + below::ROOMS.len();
/// Those under the sky.
pub const TOWN: usize = 11 + ALLEYS;
pub const TOWER_SITE: usize = 10;
pub const HIDDEN: usize = 11;

/// The middle of each square and how large it is, in the order of the dishes.
const SQUARES: [(f32, f32, f32); SITES] = [
    (0.0, 0.0, 17.0),
    (-58.0, 66.0, 14.0), (12.0, 92.0, 13.0), (82.0, 52.0, 14.0), (94.0, -34.0, 14.0), (28.0, -88.0, 14.0), (-72.0, -64.0, 14.0),
    (-98.0, 10.0, 13.0), (44.0, 66.0, 11.5), (62.0, -72.0, 11.5),
    (54.0, -14.0, 13.0),
    (-36.0, 26.0, 7.9), (34.0, 42.0, 7.9), (-44.0, -86.0, 7.9), (84.0, 8.0, 7.9), (-24.0, -58.0, 7.9),
    deep(0), deep(1), deep(2),
];
/// A room of the town below, on the plan of the whole.
const fn deep(n: usize) -> (f32, f32, f32) {
    let (x, z, r) = below::ROOMS[n];
    (BELOW.x + x, BELOW.y + z, r)
}

type Way = &'static [(f32, f32)];
/// Half as wide as a street, a lane, an alley; and where they go.
pub const STREET_WIDE: f32 = 4.3;
const STREET: f32 = STREET_WIDE;
const LANE: f32 = 2.9;
const ALLEY: f32 = 1.35;
const WAYS: &[(f32, Way)] = &[
    (STREET, &[(-58.0, 66.0), (-42.0, 46.0), (-16.0, 34.0), (0.0, 0.0), (22.0, -14.0), (54.0, -14.0), (76.0, -22.0), (94.0, -34.0)]),
    (STREET, &[(12.0, 92.0), (20.0, 66.0), (6.0, 38.0), (0.0, 0.0), (-7.0, -28.0), (9.0, -58.0), (28.0, -88.0)]),
    (STREET, &[(-72.0, -64.0), (-50.0, -44.0), (-32.0, -12.0), (0.0, 0.0), (30.0, 14.0), (56.0, 28.0), (82.0, 52.0)]),
    // Around the town.
    (STREET, &[(-58.0, 66.0), (-24.0, 88.0), (12.0, 92.0), (44.0, 90.0), (82.0, 52.0), (106.0, 10.0), (94.0, -34.0), (88.0, -64.0), (62.0, -72.0), (28.0, -88.0), (-14.0, -102.0), (-46.0, -106.0), (-72.0, -64.0), (-106.0, -30.0), (-98.0, 10.0), (-92.0, 44.0), (-58.0, 66.0)]),
    (LANE, &[(-98.0, 10.0), (-66.0, 4.0), (-34.0, 10.0), (0.0, 0.0)]),
    (LANE, &[(-66.0, 4.0), (-70.0, 34.0), (-58.0, 66.0)]),
    (LANE, &[(56.0, 28.0), (62.0, 6.0), (54.0, -14.0), (44.0, -46.0), (62.0, -72.0)]),
    (LANE, &[(-50.0, -44.0), (-32.0, -40.0), (-7.0, -28.0)]),
    (LANE, &[(20.0, 66.0), (44.0, 66.0), (66.0, 56.0), (82.0, 52.0)]),
    (LANE, &[(44.0, -46.0), (26.0, -52.0), (9.0, -58.0)]),
    // Ways one has to look for.
    (ALLEY, &[(-34.0, 10.0), (-41.0, 15.0), (-36.0, 26.0)]),
    (ALLEY, &[(11.0, 48.0), (20.0, 47.0), (24.0, 40.0), (34.0, 42.0)]),
    (ALLEY, &[(-46.0, -106.0), (-51.0, -98.0), (-44.0, -86.0)]),
    (ALLEY, &[(106.0, 10.0), (98.0, 14.0), (93.0, 5.0), (84.0, 8.0)]),
    (ALLEY, &[(9.0, -58.0), (-4.0, -62.0), (-10.0, -54.0), (-24.0, -58.0)]),
    (ALLEY, &[(-32.0, -40.0), (-36.0, -50.0), (-24.0, -58.0)]),
    (ALLEY, &[(56.0, 28.0), (46.0, 32.0), (43.0, 41.0), (34.0, 42.0)]),
];
const STREAM: Way = &[(-150.0, -4.0), (-122.0, -10.0), (-84.0, -20.0), (-54.0, -24.0), (-24.0, -30.0), (6.0, -38.0), (34.0, -34.0), (62.0, -44.0), (96.0, -52.0), (124.0, -48.0), (152.0, -52.0)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shop {
    Packs,
    Parts,
    Arenas,
    Bench,
    Cafe,
}

impl Shop {
    pub const ALL: [Shop; 5] = [Shop::Packs, Shop::Parts, Shop::Arenas, Shop::Bench, Shop::Cafe];
    pub fn name(self) -> &'static str {
        ["LUCKY PACKS", "SPARE PARTS", "DISH DEALER", "THE WORKBENCH", "THE WARM CUP"][self as usize]
    }
    pub fn color(self) -> Vec3 {
        [Vec3::new(1.0, 0.25, 0.55), Vec3::new(0.25, 0.8, 1.0), Vec3::new(1.0, 0.65, 0.15), Vec3::new(0.45, 1.0, 0.45), Vec3::new(1.0, 0.52, 0.22)][self as usize]
    }
}
/// Where each shop would like to be, and half of its size.
const SHOPS: [(Shop, f32, f32, Vec2); 7] = [
    (Shop::Packs, 12.0, 19.0, Vec2::new(5.6, 4.5)),
    (Shop::Parts, 22.0, 2.0, Vec2::new(5.4, 4.5)),
    (Shop::Arenas, 8.0, -21.0, Vec2::new(5.4, 4.5)),
    (Shop::Bench, -14.0, -17.0, Vec2::new(5.6, 4.5)),
    (Shop::Cafe, -22.0, 10.0, Vec2::new(4.4, 4.2)),
    (Shop::Cafe, -52.0, 82.0, Vec2::new(4.4, 4.2)),
    (Shop::Cafe, 74.0, 66.0, Vec2::new(4.4, 4.2)),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Build {
    Home,
    Shop(Shop),
    /// OVERWIND's.
    Tower,
}

/// A house: its front looks to its own +Z, turned by `yaw`.
#[derive(Clone, Copy, Debug)]
pub struct House {
    pub at: Vec2,
    pub half: Vec2,
    pub yaw: f32,
    pub tall: f32,
    pub quarter: u8,
    pub seed: u64,
    pub what: Build,
}

/// Small things in the streets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prop {
    Bench,
    Planter,
    Vending,
    Boxes,
    Scooter,
    Bins,
    Stall,
    Board,
    Table,
    Barrel,
    Hydrant,
    Post,
}

impl Prop {
    /// Half of the room it takes, and how high it is.
    pub fn size(self) -> (Vec2, f32) {
        match self {
            Prop::Bench => (Vec2::new(0.9, 0.3), 0.5),
            Prop::Planter => (Vec2::new(0.8, 0.45), 0.7),
            Prop::Vending => (Vec2::new(0.5, 0.4), 2.0),
            Prop::Boxes => (Vec2::new(0.75, 0.5), 1.0),
            Prop::Scooter => (Vec2::new(0.3, 0.85), 1.0),
            Prop::Bins => (Vec2::new(0.7, 0.35), 1.1),
            Prop::Stall => (Vec2::new(1.5, 0.8), 2.3),
            Prop::Board => (Vec2::new(0.35, 0.3), 1.0),
            Prop::Table => (Vec2::new(0.45, 0.45), 0.8),
            Prop::Barrel => (Vec2::new(0.34, 0.34), 0.9),
            Prop::Hydrant => (Vec2::new(0.2, 0.2), 0.7),
            Prop::Post => (Vec2::new(0.28, 0.28), 1.3),
        }
    }
}

pub struct Street {
    pub half: f32,
    /// Two metres from one to the next.
    pub points: Vec<Vec2>,
}

impl Street {
    pub fn long(&self) -> f32 {
        (self.points.len() - 1) as f32 * STRIDE
    }
    /// Where one is so many metres along it, and which way it goes there.
    pub fn along(&self, s: f32) -> (Vec2, Vec2) {
        let k = (s / STRIDE).clamp(0.0, self.points.len() as f32 - 1.001);
        let (a, b) = (self.points[k as usize], self.points[k as usize + 1]);
        (a.lerp(b, k.fract()), (b - a).normalize_or(Vec2::X))
    }
}

pub struct ShopAt {
    pub kind: Shop,
    /// Its house, if it is not a stall.
    pub house: Option<usize>,
    /// Where one stands to buy.
    pub door: Vec2,
}

pub struct City {
    pub streets: Vec<Street>,
    pub canal: Street,
    pub houses: Vec<House>,
    pub props: Vec<(Prop, Vec2, f32)>,
    pub trees: Vec<(Vec2, f32)>,
    pub dishes: Vec<Vec2>,
    pub shops: Vec<ShopAt>,
    /// Where a lamp stands and which way its arm points.
    pub lamps: Vec<(Vec2, Vec2)>,
    /// Quiet corners where crates turn up.
    pub nooks: Vec<Vec2>,
    /// Between which two places everybody of [`crate::folk`] walks.
    pub beats: Vec<(Vec2, Vec2)>,
    /// The cage that goes down.
    pub lift: Vec2,
    /// What somebody lost all over the town, and how high it hangs.
    pub springs: Vec<(Vec2, f32)>,
    /// How far each square metre is from the nearest street or square; below 0: on it.
    paved: Vec<f32>,
    /// Houses and things near each [`CELL`].
    cells: Vec<Vec<(bool, u16)>>,
}

/// Metres between points of a street, and of the lists of what is near.
const STRIDE: f32 = 2.0;
const CELL: f32 = 8.0;
const CELLS: i32 = 38;
const FIELD: i32 = 280;
const FAR: f32 = 14.0;

pub static CITY: LazyLock<City> = LazyLock::new(lay);

/// A direction seen from the street in a thing's own directions, and back.
pub fn inward(d: Vec2, yaw: f32) -> Vec2 {
    let (s, c) = yaw.sin_cos();
    Vec2::new(d.x * c - d.y * s, d.x * s + d.y * c)
}
pub fn outward(d: Vec2, yaw: f32) -> Vec2 {
    inward(d, -yaw)
}
/// How something must be turned for its front to look this way.
pub fn yaw_of(front: Vec2) -> f32 {
    front.x.atan2(front.y)
}

/// The quarter nearest to a place.
pub fn quarter(p: Vec2) -> u8 {
    (0..6).min_by(|a, b| v(*a as usize + 1).distance(p).total_cmp(&v(*b as usize + 1).distance(p))).unwrap_or(0)
}
fn v(site: usize) -> Vec2 {
    Vec2::new(SQUARES[site].0, SQUARES[site].1)
}
/// How much room there is around a dish.
pub fn room(site: usize) -> f32 {
    SQUARES[site].2
}

/// A smooth way through all of these.
fn spline(way: Way, half: f32) -> Street {
    let p: Vec<Vec2> = way.iter().map(|w| Vec2::new(w.0, w.1)).collect();
    let get = |i: i32| p[i.clamp(0, p.len() as i32 - 1) as usize];
    let mut fine = Vec::new();
    for i in 0..p.len() as i32 - 1 {
        let (a, b, c, d) = (get(i - 1), get(i), get(i + 1), get(i + 2));
        for k in 0..40 {
            let t = k as f32 / 40.0;
            fine.push(0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t));
        }
    }
    fine.push(p[p.len() - 1]);
    // The same distance between all of them.
    let mut points = vec![fine[0]];
    let mut left = STRIDE;
    for w in fine.windows(2) {
        let (mut from, to) = (w[0], w[1]);
        while from.distance(to) >= left {
            from += (to - from).normalize() * left;
            points.push(from);
            left = STRIDE;
        }
        left -= from.distance(to);
    }
    points.push(p[p.len() - 1]);
    Street { half, points }
}

/// How far it is from there to a line.
pub fn close(line: &[Vec2], p: Vec2) -> f32 {
    nearest(line, p).distance(p)
}
fn nearest(line: &[Vec2], p: Vec2) -> Vec2 {
    let mut best = (f32::MAX, line[0]);
    for w in line.windows(2) {
        let d = w[1] - w[0];
        let q = w[0] + d * ((p - w[0]).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
        let far = q.distance_squared(p);
        if far < best.0 {
            best = (far, q);
        }
    }
    best.1
}

fn cell(p: Vec2) -> usize {
    let k = |x: f32| ((x / CELL) as i32 + CELLS / 2).clamp(0, CELLS - 1);
    // (Rounding is towards 0 here and there alike.)
    (k(p.y) * CELLS + k(p.x)) as usize
}

/// Whether two turned boxes touch.
fn touch(a: (Vec2, Vec2, f32), b: (Vec2, Vec2, f32), gap: f32) -> bool {
    let d = b.0 - a.0;
    let axes = |yaw: f32| [outward(Vec2::X, yaw), outward(Vec2::Y, yaw)];
    let reach = |x: &(Vec2, Vec2, f32), along: Vec2| {
        let [u, w] = axes(x.2);
        u.dot(along).abs() * x.1.x + w.dot(along).abs() * x.1.y
    };
    axes(a.2).into_iter().chain(axes(b.2)).all(|along| d.dot(along).abs() < reach(&a, along) + reach(&b, along) + gap)
}

impl City {
    /// How far a place is from the nearest street or square; below 0 it is on one.
    pub fn paved(&self, p: Vec2) -> f32 {
        let k = |x: f32| ((x + FIELD as f32 * 0.5) as i32).clamp(0, FIELD - 1);
        self.paved[(k(p.y) * FIELD + k(p.x)) as usize]
    }
    fn pave(&mut self, line: &[Vec2], half: f32) {
        let mid = FIELD as f32 * 0.5;
        for p in line {
            let reach = (half + FAR) as i32;
            for z in (p.y + mid) as i32 - reach..=(p.y + mid) as i32 + reach {
                for x in (p.x + mid) as i32 - reach..=(p.x + mid) as i32 + reach {
                    if (0..FIELD).contains(&x) && (0..FIELD).contains(&z) {
                        let far = Vec2::new(x as f32 + 0.5 - mid, z as f32 + 0.5 - mid).distance(*p) - half;
                        let was = &mut self.paved[(z * FIELD + x) as usize];
                        *was = was.min(far);
                    }
                }
            }
        }
    }
    fn fits(&self, at: Vec2, half: Vec2, yaw: f32, gap: f32) -> bool {
        let far = half.length();
        if at.length() + half.min_element() > EDGE + 3.0 {
            return false;
        }
        let n = |x: f32| (x * 2.0 / 1.1).ceil().max(1.0) as i32;
        for i in 0..=n(half.x) {
            for k in 0..=n(half.y) {
                let p = at + outward(Vec2::new(i as f32 / n(half.x) as f32 * 2.0 - 1.0, k as f32 / n(half.y) as f32 * 2.0 - 1.0) * half, yaw);
                if self.paved(p) < 0.35 || nearest(&self.canal.points, p).distance(p) < CANAL + 1.7 {
                    return false;
                }
            }
        }
        self.houses.iter().all(|h| h.at.distance(at) > far + h.half.length() + gap || !touch((at, half, yaw), (h.at, h.half, h.yaw), gap))
    }
    fn settle(&mut self, at: Vec2, half: Vec2, yaw: f32, tall: f32, what: Build, rng: &mut Rng) {
        let n = self.houses.len();
        self.houses.push(House { at, half, yaw, tall, quarter: quarter(at), seed: rng.next_u64(), what });
        self.note(false, n, at, half.length());
    }
    fn note(&mut self, prop: bool, n: usize, at: Vec2, far: f32) {
        let far = far + BODY + 0.5;
        let (lo, hi) = (((at - far) / CELL).floor(), ((at + far) / CELL).floor());
        let mut put = Vec::new();
        for z in lo.y as i32..=hi.y as i32 {
            for x in lo.x as i32..=hi.x as i32 {
                put.push(cell((Vec2::new(x as f32, z as f32) + 0.5) * CELL));
            }
        }
        put.sort_unstable();
        put.dedup();
        for c in put {
            self.cells[c].push((prop, n as u16));
        }
    }
    fn stand(&mut self, prop: Prop, at: Vec2, yaw: f32) -> bool {
        let half = prop.size().0;
        let free = self.houses.iter().all(|h| h.at.distance(at) > half.length() + h.half.length() || !touch((at, half, yaw), (h.at, h.half, h.yaw), 0.02))
            && self.props.iter().all(|p| p.1.distance(at) > half.length() + p.0.size().0.length() + 0.4)
            && self.dishes.iter().all(|d| d.distance(at) > DISH_ROOM + 1.7 + half.length())
            && self.shops.iter().all(|s| s.door.distance(at) > 1.2 + half.length())
            && self.lift.distance(at) > 3.4 + half.length()
            && (nearest(&self.canal.points, at).distance(at) > CANAL + half.length());
        if free {
            let n = self.props.len();
            self.props.push((prop, at, yaw));
            self.note(true, n, at, half.length());
        }
        free
    }
    /// Every place along a street or a square where a house could look at it: the wall's foot, and
    /// the way it would look.
    fn fronts(&self) -> Vec<(Vec2, Vec2)> {
        let mut out = Vec::new();
        for s in &self.streets {
            for w in s.points.windows(2) {
                let side = (w[1] - w[0]).normalize_or(Vec2::X).perp();
                out.extend([(w[0] + side * (s.half + 0.75), -side), (w[0] - side * (s.half + 0.75), side)]);
            }
        }
        for site in 0..TOWN {
            let n = (room(site) * TAU / STRIDE) as usize;
            for i in 0..n {
                let d = Vec2::from_angle(i as f32 / n as f32 * TAU);
                out.push((v(site) + d * (room(site) + 0.75), -d));
            }
        }
        out
    }
}

fn lay() -> City {
    let mut c = City {
        streets: WAYS.iter().map(|(half, way)| spline(way, *half)).collect(),
        canal: spline(STREAM, CANAL),
        houses: Vec::new(), props: Vec::new(), trees: Vec::new(),
        dishes: (0..SITES).map(v).collect(),
        shops: Vec::new(), lamps: Vec::new(), lift: Vec2::ZERO, springs: Vec::new(), nooks: Vec::new(), beats: Vec::new(),
        paved: vec![FAR; (FIELD * FIELD) as usize],
        cells: vec![Vec::new(); (CELLS * CELLS) as usize],
    };
    let mut rng = Rng::new(77);
    for i in 0..c.streets.len() {
        let (points, half) = (c.streets[i].points.clone(), c.streets[i].half);
        let fine: Vec<Vec2> = points.windows(2).flat_map(|w| [w[0], w[0].lerp(w[1], 0.5)]).collect();
        c.pave(&fine, half);
    }
    for site in 0..TOWN {
        c.pave(&[v(site)], room(site));
    }
    let fronts = c.fronts();
    // The tower first: it asked nobody.
    let place = |c: &mut City, want: Vec2, half: Vec2, tall: f32, what: Build, rng: &mut Rng| {
        let best = fronts.iter().filter(|f| f.0.distance(want) < 34.0).filter(|f| c.fits(f.0 - f.1 * half.y, half, yaw_of(f.1), 0.3)).min_by(|a, b| a.0.distance(want).total_cmp(&b.0.distance(want)));
        if let Some((foot, front)) = best.copied() {
            c.settle(foot - front * half.y, half, yaw_of(front), tall, what, rng);
            Some((foot, front))
        } else {
            None
        }
    };
    place(&mut c, Vec2::new(54.0, -28.0), Vec2::new(8.5, 6.5), 66.0, Build::Tower, &mut rng);
    for (kind, x, z, half) in SHOPS {
        if let Some((foot, front)) = place(&mut c, Vec2::new(x, z), half, if kind == Shop::Cafe { 8.2 } else { 6.4 }, Build::Shop(kind), &mut rng) {
            let house = Some(c.houses.len() - 1);
            c.shops.push(ShopAt { kind, house, door: foot + front * 1.5 });
        }
    }
    // Rows of houses along everything, wide ones before narrow ones.
    let mut order: Vec<usize> = (0..fronts.len()).collect();
    for (wide, tries) in [((3.8, 5.4), 2), ((2.8, 3.9), 2), ((2.0, 2.7), 2)] {
        for i in (1..order.len()).rev() {
            order.swap(i, rng.below(i + 1));
        }
        for i in &order {
            let (foot, front) = fronts[*i];
            for _ in 0..tries {
                let half = Vec2::new(rng.range(wide.0, wide.1), rng.range(3.2, 5.0));
                // (No two walls stand in quite one line.)
                let back = rng.range(0.0, 0.7);
                let at = foot - front * (half.y + back);
                if c.fits(at, half, yaw_of(front) + rng.range(-0.03, 0.03), 0.08) {
                    let far = at.length() / 120.0;
                    let hidden = (HIDDEN..TOWN).any(|s| v(s).distance(at) < 20.0);
                    c.settle(at, half, yaw_of(front), rng.range(6.2, 11.5) + far * rng.range(0.0, 7.0) + if hidden { 2.5 } else { 0.0 }, Build::Home, &mut rng);
                    break;
                }
            }
        }
    }
    // And whatever fits behind them, with a gap to squeeze through here and there.
    for size in [4.5f32, 3.2, 2.2, 1.5] {
        for _ in 0..2600 {
            let at = Vec2::from_angle(rng.range(0.0, TAU)) * EDGE * rng.unit().sqrt();
            let half = Vec2::new(size * rng.range(0.8, 1.25), size * rng.range(0.8, 1.25));
            let near = c.houses.iter().min_by(|a, b| a.at.distance_squared(at).total_cmp(&b.at.distance_squared(at))).map_or(0.0, |h| h.yaw);
            if c.fits(at, half, near, if rng.chance(0.5) { 1.7 } else { 0.2 }) {
                c.settle(at, half, near, rng.range(5.0, 9.0) + size, Build::Home, &mut rng);
            }
        }
    }
    // The way down, at the edge of the forecourt, where nothing goes in or out.
    let (mid, r) = (v(TOWER_SITE), room(TOWER_SITE));
    let open = |p: Vec2| c.streets.iter().map(|s| nearest(&s.points, p).distance(p) - s.half).fold(f32::MAX, f32::min);
    let lift = (0..48).map(|k| mid + Vec2::from_angle(k as f32 / 48.0 * TAU) * (r - 1.6)).max_by(|a, b| open(*a).total_cmp(&open(*b)));
    c.lift = lift.unwrap_or(mid);
    furnish(&mut c, &mut rng);
    c.shops.extend(below::stalls_at().map(|(kind, door)| ShopAt { kind, house: None, door }));
    c.nooks = nooks(&c);
    c.beats = beats(&c, &mut rng);
    c.springs = springs(&c);
    c
}

/// Lamps, trees, benches and all the rest.
fn furnish(c: &mut City, rng: &mut Rng) {
    for i in 0..c.streets.len() {
        let (points, half) = (c.streets[i].points.clone(), c.streets[i].half);
        let every = if half > LANE { 8 } else if half > ALLEY { 7 } else { 6 };
        for (n, w) in points.windows(2).enumerate().skip(3) {
            let side = (w[1] - w[0]).normalize_or(Vec2::X).perp() * if (n / every).is_multiple_of(2) { 1.0 } else { -1.0 };
            let p = w[0] + side * (half + 0.15);
            let clear = (0..TOWN).all(|s| v(s).distance(p) > DISH_ROOM + 2.6);
            if n % every == 0 && clear && nearest(&c.canal.points, p).distance(p) > CANAL + 0.5 && c.lamps.iter().all(|l| l.0.distance(p) > 7.0) {
                c.lamps.push((p, -side.normalize()));
            } else if half > ALLEY && rng.chance(0.34) {
                let what = *rng.pick(&[Prop::Bench, Prop::Planter, Prop::Planter, Prop::Vending, Prop::Boxes, Prop::Scooter, Prop::Scooter, Prop::Bins, Prop::Board, Prop::Barrel, Prop::Hydrant, Prop::Post]).unwrap_or(&Prop::Bench);
                let deep = what.size().0;
                let turned = matches!(what, Prop::Scooter);
                let side = if rng.chance(0.5) { side } else { -side };
                let at = w[0] + side.normalize() * (half + 0.45 - if turned { deep.x } else { deep.y });
                let front = -side.normalize();
                // (Not where a street meets another.)
                if (0..c.streets.len()).all(|k| k == i || nearest(&c.streets[k].points, at).distance(at) > c.streets[k].half + 0.8) {
                    c.stand(what, at, yaw_of(front) + if turned { rng.range(0.9, 1.3) } else { 0.0 });
                }
            } else if half <= ALLEY && rng.chance(0.2) {
                // (In an alley only what lies against the wall.)
                c.stand(Prop::Post, w[0] + side.normalize() * (half + 0.2), 0.0);
            }
        }
    }
    for site in 0..TOWN {
        let (at, r) = (v(site), room(site));
        let green = (7..10).contains(&site);
        let n = if green { 13 } else if site == 0 { 12 } else if site >= HIDDEN { 5 } else { 9 };
        for i in 0..n {
            let a = i as f32 / n as f32 * TAU + rng.range(-0.12, 0.12) + 0.4;
            let d = Vec2::from_angle(a);
            // Where a street comes in stays free.
            let p = at + d * (r - rng.range(0.7, 1.4));
            let clear = c.streets.iter().all(|s| nearest(&s.points, p).distance(p) > s.half + 0.7);
            let room = c.shops.iter().all(|s| s.door.distance(p) > 2.6) && c.lift.distance(p) > 4.0;
            if !clear || !room {
                continue;
            }
            if green && i % 3 != 0 {
                c.trees.push((at + d * rng.range(8.6, r - 0.8), rng.range(0.8, 1.35)));
                continue;
            }
            let what = match (site, i % 4) {
                (10, _) => Prop::Planter,
                (s, 0 | 2) if s >= HIDDEN => Prop::Barrel,
                (s, _) if s >= HIDDEN => Prop::Boxes,
                (_, 0) => Prop::Stall,
                (_, 1) => Prop::Bench,
                (0, 2) => { c.trees.push((p, 1.1)); continue }
                (_, 2) => Prop::Stall,
                _ => Prop::Planter,
            };
            c.stand(what, p, yaw_of(-d));
        }
    }
    // Tables before the cafes.
    for n in 0..c.shops.len() {
        if c.shops[n].kind == Shop::Cafe {
            let Some(h) = c.shops[n].house.map(|h| c.houses[h]) else { continue };
            for (x, z) in [(-3.4, 1.4), (-3.0, 3.1), (3.4, 1.4), (3.0, 3.1), (-4.6, 2.6), (4.7, 2.6)] {
                let p = h.at + outward(Vec2::new(x, h.half.y + z), h.yaw);
                c.stand(Prop::Table, p, h.yaw + x);
            }
        }
    }
}

/// Which places of a metre's size one can walk to from the plaza.
fn walked(c: &City) -> Vec<bool> {
    let side = (EDGE * 2.0) as i32;
    let at = |i: i32| Vec2::new((i % side) as f32 + 0.5 - EDGE, (i / side) as f32 + 0.5 - EDGE);
    let mut been = vec![false; (side * side) as usize];
    let start = (EDGE as i32) * side + EDGE as i32 + 9;
    let mut open = vec![start];
    been[start as usize] = true;
    while let Some(i) = open.pop() {
        for d in [1, -1, side, -side] {
            let k = i + d;
            if (0..side * side).contains(&k) && !been[k as usize] && at(k).distance(at(i)) < 1.5 {
                let p = at(k);
                if c.bump(p, 0.0).distance(p) < 0.01 {
                    been[k as usize] = true;
                    open.push(k);
                }
            }
        }
    }
    been
}

/// Corners off the streets that can be reached.
fn nooks(c: &City) -> Vec<Vec2> {
    let been = walked(c);
    let side = (EDGE * 2.0) as i32;
    let mut out: Vec<Vec2> = Vec::new();
    let mut rng = Rng::new(5);
    for _ in 0..30_000 {
        let i = rng.below(been.len()) as i32;
        let p = Vec2::new((i % side) as f32 + 0.5 - EDGE, (i / side) as f32 + 0.5 - EDGE);
        let hidden = (HIDDEN..TOWN).any(|s| v(s).distance(p) < room(s) - 0.4 && v(s).distance(p) > DISH_ROOM + 1.0);
        if been[i as usize] && (c.paved(p) > 1.2 || hidden) && p.length() < EDGE - 3.0 && out.iter().all(|q| q.distance(p) > 11.0) && c.props.iter().all(|q| q.1.distance(p) > 1.6) {
            out.push(p);
        }
    }
    out
}

/// So many springs lie about in the town, and so many below it.
pub const SPRINGS: usize = 60;
const SPRINGS_BELOW: usize = 12;
/// Those one has to jump for hang this high.
pub const HANGS: f32 = 1.15;

/// Where the lost springs are: some in the streets, most of them off them, every third in the air.
fn springs(c: &City) -> Vec<(Vec2, f32)> {
    let been = walked(c);
    let side = (EDGE * 2.0) as i32;
    let mut rng = Rng::new(404);
    let mut out: Vec<(Vec2, f32)> = Vec::new();
    for n in 0..60_000 {
        if out.len() >= SPRINGS - SPRINGS_BELOW {
            break;
        }
        let i = rng.below(been.len()) as i32;
        let p = Vec2::new((i % side) as f32 + 0.5 - EDGE, (i / side) as f32 + 0.5 - EDGE);
        let gap = if n < 30_000 { 17.0 } else { 10.0 };
        let clear = c.dishes.iter().all(|d| d.distance(p) > DISH_ROOM + 1.5) && c.shops.iter().all(|s| s.door.distance(p) > 5.0) && c.nooks.iter().all(|q| q.distance(p) > 2.5);
        if been[i as usize] && clear && c.bump(p, 0.0).distance(p) < 0.01 && (c.paved(p) > 0.3 || out.len().is_multiple_of(3)) && out.iter().all(|q| q.0.distance(p) > gap) {
            out.push((p, if out.len() % 3 == 1 { HANGS } else { 0.0 }));
        }
    }
    let mut tries = 0;
    while out.len() < SPRINGS && tries < 20_000 {
        tries += 1;
        let p = BELOW + Vec2::from_angle(rng.range(0.0, TAU)) * rng.range(15.0, below::HALL - 1.0);
        if below::bump_in(p, &c.dishes).distance(p) < 0.01 && c.dishes.iter().all(|d| d.distance(p) > DISH_ROOM + 1.5) && out.iter().all(|q| q.0.distance(p) > 11.0) {
            out.push((p, if out.len() % 3 == 1 { HANGS } else { 0.0 }));
        }
    }
    out
}

/// Everybody's place, and somewhere near to walk to and back.
fn beats(c: &City, rng: &mut Rng) -> Vec<(Vec2, Vec2)> {
    let free = |p: Vec2| c.bump(p, 0.0).distance(p) < 0.01;
    let line = |a: Vec2, b: Vec2| (0..=12).all(|k| free(a.lerp(b, k as f32 / 12.0)));
    let mut out: Vec<(Vec2, Vec2)> = Vec::new();
    let free = |p: Vec2| if below::is(p) { below::bump_in(p, &c.dishes).distance(p) < 0.01 } else { free(p) };
    let line = |a: Vec2, b: Vec2| if below::is(a) { (0..=12).all(|k| free(a.lerp(b, k as f32 / 12.0))) } else { line(a, b) };
    for n in 0..FOLK as u8 {
        if n == LAST {
            out.push((Vec2::new(0.0, -8.4), Vec2::new(0.0, -8.4)));
            continue;
        }
        let site = site_of(n);
        let (mid, r) = (v(site), room(site));
        let mut found = (mid + Vec2::Y * (DISH_ROOM + 1.0), mid + Vec2::Y * (DISH_ROOM + 1.0));
        for _ in 0..4000 {
            let small = r < 9.0;
            let far = if small { rng.range(DISH_ROOM + 0.8, r - 0.5) } else if (n as usize).is_multiple_of(2) { rng.range(DISH_ROOM + 1.6, r - 1.0) } else { rng.range(r - 2.0, r + 9.0) };
            let home = mid + Vec2::from_angle(rng.range(0.0, TAU)) * far;
            let to = home + Vec2::from_angle(rng.range(0.0, TAU)) * if small { rng.range(1.0, 2.0) } else { rng.range(3.0, 6.5) };
            let apart = out.iter().all(|o| o.0.distance(home) > 2.4 && o.1.distance(to) > 1.6 && o.0.distance(to) > 1.6);
            let doors = c.shops.iter().all(|s| s.door.distance(home) > 3.2 && s.door.distance(to) > 3.2);
            if apart && doors && (below::is(home) || (c.paved(home) < -0.3 && c.paved(to) < -0.3)) && line(home, to) {
                found = (home, to);
                break;
            }
        }
        out.push(found);
    }
    out
}

/// The dish somebody is found at.
pub fn site_of(n: u8) -> usize {
    let n = n as usize;
    let last = LAST as usize;
    if n >= folk::FIRST_BELOW {
        below::GROTTO + (n - folk::FIRST_BELOW) / EACH
    } else if n < last {
        n / EACH + 1
    } else if n == last {
        0
    } else if n <= last + ALLEYS * 2 {
        HIDDEN + (n - last - 1) / 2
    } else {
        // Five before their tower, and three who look at what else could be bought.
        let k = n - last - 1 - ALLEYS * 2;
        if k < CORPOS - 3 { TOWER_SITE } else { 7 + k - (CORPOS - 3) }
    }
}
pub fn home(n: u8) -> Vec2 {
    CITY.beats[n as usize % FOLK].0
}

/// Pushes something round out of a turned box.
fn push(p: &mut Vec2, at: Vec2, half: Vec2, yaw: f32) {
    let d = inward(*p - at, yaw);
    let deep = half + BODY - d.abs();
    if deep.x > 0.0 && deep.y > 0.0 {
        let to = if deep.x < deep.y { Vec2::new(d.x + deep.x * if d.x < 0.0 { -1.0 } else { 1.0 }, d.y) } else { Vec2::new(d.x, d.y + deep.y * if d.y < 0.0 { -1.0 } else { 1.0 }) };
        *p = at + outward(to, yaw);
    }
}

impl City {
    pub fn bump(&self, mut p: Vec2, y: f32) -> Vec2 {
        if below::is(p) {
            return below::bump(p);
        }
        // (Twice, for corners between two walls.)
        for _ in 0..2 {
            for (prop, n) in &self.cells[cell_of(p)] {
                if *prop {
                    let (what, at, yaw) = self.props[*n as usize];
                    let (half, tall) = what.size();
                    if y < tall {
                        push(&mut p, at, half, yaw);
                    }
                } else {
                    let h = &self.houses[*n as usize];
                    push(&mut p, h.at, h.half, h.yaw);
                }
            }
        }
        let mut round = |at: Vec2, r: f32| {
            let d = p - at;
            if d.length_squared() < (r + BODY) * (r + BODY) {
                p = at + d.normalize_or(Vec2::X) * (r + BODY);
            }
        };
        for (at, size) in &self.trees {
            round(*at, 0.3 * size);
        }
        for at in &self.dishes[..TOWN] {
            round(*at, DISH_ROOM - BODY);
        }
        // The water, but for the bridges.
        let c = nearest(&self.canal.points, p);
        let d = p - c;
        if d.length() < CANAL + BODY {
            let bridge = self.streets.iter().map(|s| (nearest(&s.points, p), s.half)).min_by(|a, b| (a.0.distance(p) - a.1).total_cmp(&(b.0.distance(p) - b.1)));
            if let Some((b, half)) = bridge {
                let off = b.distance(p) - (half - BODY);
                if off > 0.0 {
                    let out = CANAL + BODY - d.length();
                    p = if off < out { b + (p - b).normalize_or(Vec2::X) * (half - BODY) } else { c + d.normalize_or(Vec2::Y) * (CANAL + BODY) };
                }
            }
        }
        p.clamp_length_max(EDGE)
    }
}
fn cell_of(p: Vec2) -> usize {
    cell(((p / CELL).floor() + 0.5) * CELL)
}

/// Pushes somebody out of whatever stands there.
pub fn bump(p: Vec2, y: f32) -> Vec2 {
    CITY.bump(p, y)
}

/// How far one sees from there before a house is in the way.
pub fn clear(from: Vec3, way: Vec3, far: f32) -> f32 {
    if below::is(Vec2::new(from.x, from.z)) {
        return below::clear(from, way, far);
    }
    let mut best = far;
    for h in &CITY.houses {
        if h.at.distance(Vec2::new(from.x, from.z)) > far + h.half.length() {
            continue;
        }
        let (o, d) = (inward(Vec2::new(from.x, from.z) - h.at, h.yaw), inward(Vec2::new(way.x, way.z), h.yaw));
        let (o, d) = (Vec3::new(o.x, from.y, o.y), Vec3::new(d.x, way.y, d.y));
        let (lo, hi) = (Vec3::new(-h.half.x, 0.0, -h.half.y) - 0.25, Vec3::new(h.half.x, h.tall, h.half.y) + 0.25);
        let (a, b) = ((lo - o) / d, (hi - o) / d);
        let (enter, leave) = (a.min(b).max_element(), a.max(b).min_element());
        if enter < leave && leave > 0.0 {
            best = best.min(enter.max(0.0));
        }
    }
    best
}

/// Crates lie about in the back streets and are somewhere else every few minutes, by the clock on
/// the wall: the same for everybody in the city.
pub const CRATE_SECONDS: u64 = 300;
pub const CRATES: usize = 12;

pub fn epoch() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| (d.as_secs() / CRATE_SECONDS) as i64)
}
pub fn crates(epoch: i64) -> [usize; CRATES] {
    let mut all: Vec<usize> = (0..CITY.nooks.len()).collect();
    let mut rng = Rng::new(epoch as u64);
    std::array::from_fn(|_| all.swap_remove(rng.below(all.len())))
}

/// Which way a passer-by looks who walks this way.
pub fn heading(d: Vec2) -> f32 {
    let yaw = (-d.x).atan2(-d.y);
    if yaw.is_finite() { yaw } else { PI }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `MAP=town.ppm cargo test`: the city from above.
    fn draw(c: &City) {
        let Some(path) = std::env::var_os("MAP") else { return };
        println!("dishes {:?}", c.dishes);
        for s in &c.shops {
            println!("{:?} {} {}", s.kind, s.house.map_or(s.door, |h| c.houses[h].at), s.door);
        }
        println!("canal {:?}", c.canal.points.iter().step_by(6).collect::<Vec<_>>());
        const K: f32 = 4.0;
        let n = (EDGE * 2.0 * K) as usize + 40;
        let been = walked(c);
        let mut out = format!("P6 {n} {n} 255\n").into_bytes();
        for y in 0..n {
            for x in 0..n {
                let p = Vec2::new(x as f32, y as f32) / K - EDGE - 5.0;
                let q = p + EDGE;
                let i = q.y as i32 * (EDGE * 2.0) as i32 + q.x as i32;
                let on = q.min_element() >= 0.0 && been.get(i as usize).copied().unwrap_or(false);
                let mut ink = if nearest(&c.canal.points, p).distance(p) < CANAL { [40, 90, 160] } else if on { [190, 185, 170] } else { [90, 70, 70] };
                if c.paved(p) < 0.0 { ink = if on { [230, 225, 205] } else { [200, 120, 120] } }
                for h in &c.houses {
                    let d = inward(p - h.at, h.yaw).abs();
                    if d.x < h.half.x && d.y < h.half.y {
                        ink = match h.what { Build::Home => { let q = h.quarter; [70 + q * 22, 60 + (h.tall * 6.0) as u8, 120 - q * 12] } Build::Shop(_) => [255, 140, 40], Build::Tower => [40, 220, 220] };
                    }
                }
                if c.props.iter().any(|q| q.1.distance(p) < 0.6) { ink = [120, 90, 40] }
                if c.trees.iter().any(|q| q.0.distance(p) < 1.6) { ink = [60, 140, 60] }
                if c.lamps.iter().any(|q| q.0.distance(p) < 0.5) { ink = [255, 200, 0] }
                if c.nooks.iter().any(|q| q.distance(p) < 0.8) { ink = [255, 0, 160] }
                if c.beats.iter().any(|q| q.0.distance(p) < 0.6) { ink = [200, 0, 0] }
                if c.dishes.iter().any(|q| q.distance(p) < DISH_ROOM) { ink = [150, 150, 190] }
                out.extend(ink);
            }
        }
        let _ = std::fs::write(path, out);
    }

    fn can_stand(p: Vec2) -> bool {
        bump(p, 0.0).distance(p) < 0.02
    }

    #[test]
    fn everybody_has_room() {
        draw(&CITY);
        assert_eq!((CITY.dishes.len(), CITY.shops.len()), (SITES, SHOPS.len() + 2));
        assert!(CITY.houses.iter().any(|h| h.what == Build::Tower));
        for n in 0..FOLK as u8 {
            for t in 0..60 {
                let (p, ..) = folk::stroll(n, t as f32);
                assert!(bump(p, 0.0).distance(p) < 0.02, "{} walks into something at {p}", folk::person(n).name);
            }
        }
        for p in CITY.nooks.iter().chain(CITY.shops.iter().map(|s| &s.door)) {
            assert!(bump(*p, 0.0).distance(*p) < 0.02, "{p} is taken");
        }
        assert_eq!(CITY.springs.len(), SPRINGS);
        assert!(can_stand(CITY.lift + (CITY.dishes[TOWER_SITE] - CITY.lift).normalize() * 2.0));
        assert!(CITY.nooks.len() > CRATES * 2, "{} corners", CITY.nooks.len());
    }

    #[test]
    fn every_place_can_be_walked_to() {
        let been = walked(&CITY);
        let side = (EDGE * 2.0) as i32;
        let can = |p: Vec2| {
            let q = p + EDGE;
            (-1..=1).any(|x| (-1..=1).any(|z| been[((q.y as i32 + z).clamp(0, side - 1) * side + (q.x as i32 + x).clamp(0, side - 1)) as usize]))
        };
        for n in 0..folk::FIRST_BELOW as u8 {
            assert!(can(home(n)), "nobody gets to {}", folk::person(n).name);
        }
        for s in CITY.shops.iter().filter(|s| s.house.is_some()) {
            assert!(can(s.door), "nobody gets to {}", s.kind.name());
        }
        for site in 0..TOWN {
            assert!((0..8).any(|k| can(v(site) + Vec2::from_angle(k as f32) * (DISH_ROOM + 1.0))), "nobody gets to dish {site}");
        }
    }

    #[test]
    fn walls_stop_the_eye_and_the_feet() {
        let h = CITY.houses[3];
        assert!(bump(h.at, 0.0).distance(h.at) > 2.0);
        let out = outward(Vec2::Y, h.yaw);
        let from = h.at + out * (h.half.y + 3.0);
        assert!((clear(Vec3::new(from.x, 2.0, from.y), Vec3::new(-out.x, 0.0, -out.y), 20.0) - 2.75).abs() < 0.1);
        assert_eq!(clear(Vec3::new(0.0, 90.0, 0.0), Vec3::Y, 20.0), 20.0);
    }
}
