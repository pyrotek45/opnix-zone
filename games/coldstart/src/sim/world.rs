//! The ground everything stands on: which land is where, how high it is, and where the roads and
//! the rails go. All of it follows from one number and a place, so nobody ever has to send it.

use glam::{IVec2, Vec2, Vec3};
use oz_core::noise::{fbm, smooth, value};
use serde::{Deserialize, Serialize};
use std::{cmp::Reverse, collections::{BinaryHeap, HashMap}};

/// Metres along one side of a chunk.
pub const CHUNK: f32 = 64.0;
/// Metres from one height to the next.
pub const CELL: f32 = 2.0;
/// Heights along one side of a chunk, both ends counted.
pub const SIDE: usize = 33;
/// Every so many chunks there is a highway, both ways.
pub const HIGHWAY: i32 = 8;
/// Half as wide as a road is.
pub const ROAD_HALF: f32 = 5.0;
/// Every so many chunks there is a line of rails, going north, through the middle of its chunks.
pub const RAILS: i32 = 16;
/// Which chunk of those has it.
pub const RAIL_AT: i32 = 4;
/// Metres to go for everything to be a level stronger.
pub const PER_LEVEL_METRES: f32 = 430.0;
/// Settlements are one to each square of so many chunks.
pub const REGION: i32 = 12;

/// What sort of place it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[rustfmt::skip]
pub enum Land { Kindling, Settlement, City, Homes, Works, Woods, Hills, Farms, Marsh, Ash, Snow, Glass }

impl Land {
    pub fn urban(self) -> bool {
        matches!(self, Land::Kindling | Land::City | Land::Homes | Land::Works)
    }
    pub fn name(self) -> &'static str {
        ["KINDLING", "SETTLEMENT", "DOWNTOWN", "THE SUBURBS", "THE WORKS", "THE WOODS", "THE HIGH ROAD", "THE FIELDS", "THE LOW GROUND", "THE ASH", "THE WHITE", "THE GLASS"][self as usize]
    }
}

/// The world, which is a number and some arithmetic.
#[derive(Clone, Copy, Debug)]
pub struct World {
    pub seed: u64,
    /// The chunk the first downtown is around.
    pub downtown: IVec2,
}

/// The chunk a place is in.
pub fn chunk_of(at: Vec3) -> IVec2 {
    IVec2::new((at.x / CHUNK).floor() as i32, (at.z / CHUNK).floor() as i32)
}
/// Its corner, on the ground.
pub fn corner_of(c: IVec2) -> Vec2 {
    c.as_vec2() * CHUNK
}
/// Its middle, on the ground.
pub fn middle_of(c: IVec2) -> Vec2 {
    corner_of(c) + CHUNK / 2.0
}
/// How strong everything is here.
pub fn level_at(at: Vec2) -> u8 {
    (1.0 + (at.length() - 90.0).max(0.0) / PER_LEVEL_METRES).min(60.0) as u8
}
/// A number of its own for each chunk.
pub fn chunk_seed(seed: u64, c: IVec2) -> u64 {
    let mut h = seed ^ (c.x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (c.y as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^ (h >> 27)
}

/// How wild the four corners of a chunk are: nothing at all where a street touches them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Corners([f32; 4]);

impl World {
    pub fn new(seed: u64) -> Self {
        let turn = (chunk_seed(seed, IVec2::new(77, 3)) % 6283) as f32 / 1000.0;
        Self { seed, downtown: (Vec2::from_angle(turn) * 6.4).round().as_ivec2() }
    }

    /// The chunk of a region with people in it.
    pub fn settlement(&self, region: IVec2) -> IVec2 {
        let h = chunk_seed(self.seed ^ 0x5e77, region);
        region * REGION + IVec2::new(2 + (h % 8) as i32, 2 + ((h >> 16) % 8) as i32)
    }

    pub fn land(&self, c: IVec2) -> Land {
        if c == IVec2::ZERO {
            return Land::Kindling;
        }
        let from_home = c.as_vec2().length();
        if from_home > 5.0 && self.settlement(c.div_euclid(IVec2::splat(REGION))) == c && !self.rail(c) {
            return Land::Settlement;
        }
        if from_home < 2.3 {
            return Land::Homes;
        }
        let p = c.as_vec2();
        let near = |to: Vec2, reach: f32| (-(p.distance(to) / reach).powi(2)).exp();
        let urban = fbm(self.seed ^ 1, p.x * 0.085, p.y * 0.085, 3) + 0.62 * near(Vec2::ZERO, 3.4) + 1.6 * near(self.downtown.as_vec2(), 2.3);
        let works = value(self.seed ^ 2, p.x * 0.21, p.y * 0.21);
        if urban > 0.2 {
            return if works > 0.42 && urban < 0.6 { Land::Works } else if urban > 0.42 { Land::City } else { Land::Homes };
        }
        let (warm, use_of, tall) = (fbm(self.seed ^ 3, p.x * 0.05, p.y * 0.05, 2), fbm(self.seed ^ 4, p.x * 0.07, p.y * 0.07, 2), self.mountain(middle_of(c)));
        if from_home > 16.0 && value(self.seed ^ 5, p.x * 0.09, p.y * 0.09) > 0.62 {
            Land::Glass
        } else if warm < -0.3 {
            Land::Snow
        } else if warm > 0.34 && from_home > 9.0 {
            Land::Ash
        } else if tall > 0.4 {
            Land::Hills
        } else if use_of > 0.22 {
            Land::Farms
        } else if use_of < -0.36 {
            Land::Marsh
        } else {
            Land::Woods
        }
    }

    /// How much of a mountain there is, from 0 to 1.
    fn mountain(&self, at: Vec2) -> f32 {
        smooth(fbm(self.seed ^ 6, at.x / 900.0, at.y / 900.0, 2) * 2.4 - 0.15)
    }

    /// The rails go through this chunk.
    pub fn rail(&self, c: IVec2) -> bool {
        c.x.rem_euclid(RAILS) == RAIL_AT
    }

    pub fn corners(&self, c: IVec2) -> Corners {
        let wild = |x: i32, z: i32| if [(0, 0), (-1, 0), (0, -1), (-1, -1)].iter().any(|(i, k)| { let l = self.land(IVec2::new(x + i, z + k)); l.urban() || l == Land::Settlement }) { 0.0 } else { 1.0 };
        Corners([wild(c.x, c.y), wild(c.x + 1, c.y), wild(c.x, c.y + 1), wild(c.x + 1, c.y + 1)])
    }

    /// How wild it is here, given the corners of the chunk it is in.
    fn wild(corners: &Corners, c: IVec2, at: Vec2) -> f32 {
        let f = ((at - corner_of(c)) / CHUNK).clamp(Vec2::ZERO, Vec2::ONE);
        let (u, v) = (smooth(f.x), smooth(f.y));
        let [a, b, c, d] = corners.0;
        (a + (b - a) * u) * (1.0 - v) + (c + (d - c) * u) * v
    }

    /// Where a line that goes along an axis is, off its straight: `along` is how far along it.
    /// Highways wind through the country and are straight in town.
    pub fn wander(&self, line: i32, across_x: bool, along: f32) -> f32 {
        let at = |s: f32| {
            let p = if across_x { Vec2::new(line as f32 * CHUNK, s) } else { Vec2::new(s, line as f32 * CHUNK) };
            let c = IVec2::new((p.x / CHUNK).floor() as i32, (p.y / CHUNK).floor() as i32);
            Self::wild(&self.corners(c), c, p)
        };
        // Straight where another line crosses it as well.
        let cross = HIGHWAY as f32 * CHUNK;
        let off = (along / cross - (along / cross).round()).abs() * cross;
        let free = at(along) * smooth((off - 30.0) / 70.0);
        if free <= 0.0 { 0.0 } else { free * 20.0 * value(self.seed ^ 7 ^ (line as u64) << 8 ^ u64::from(across_x), along / 105.0, line as f32 * 3.7) }
    }

    /// The highway lines nearest to a place: the one going along z and the one going along x, and
    /// how far off each is.
    pub fn roads_near(&self, at: Vec2) -> [f32; 2] {
        let step = HIGHWAY as f32 * CHUNK;
        let (lx, lz) = ((at.x / step).round() as i32 * HIGHWAY, (at.y / step).round() as i32 * HIGHWAY);
        let (dx, dz) = (at.x - lx as f32 * CHUNK, at.y - lz as f32 * CHUNK);
        // Looking for the wander costs something: only where it can matter.
        let far = 130.0;
        [if dx.abs() < far { (dx - self.wander(lx, true, at.y)).abs() } else { far }, if dz.abs() < far { (dz - self.wander(lz, false, at.x)).abs() } else { far }]
    }

    /// How high the ground is, before anybody levelled it for a house.
    pub fn height(&self, corners: &Corners, c: IVec2, at: Vec2) -> f32 {
        let wild = Self::wild(corners, c, at);
        if wild <= 0.0 {
            return 0.0;
        }
        let rolling = 9.0 * fbm(self.seed ^ 8, at.x / 170.0, at.y / 170.0, 3);
        let tall = self.mountain(at);
        let ridge = 1.0 - fbm(self.seed ^ 9, at.x / 210.0, at.y / 210.0, 4).abs() * 2.2;
        // The low places are frozen lakes.
        let mut h = (rolling + tall * (18.0 + 46.0 * ridge.max(0.0))).max(-2.6);
        let steep = 26.0 + 60.0 * tall;
        for off in self.roads_near(at) {
            h *= smooth((off - 7.5) / steep);
        }
        let rail_x = (at.x / CHUNK - RAIL_AT as f32 - 0.5).rem_euclid(RAILS as f32);
        let off = rail_x.min(RAILS as f32 - rail_x) * CHUNK;
        if off < 120.0 {
            h *= smooth((off - 5.0) / steep);
        }
        h * wild
    }
}

/// The 9:40: where the front of the train on this line is, a number of whole trains apart.
pub mod train {
    use super::{CHUNK, RAIL_AT, RAILS};
    use glam::Vec3;

    /// Metres from one train to the next on the same line.
    pub const APART: f32 = 3072.0;
    /// Metres between the places it slows down for.
    const LEG: f32 = 1024.0;
    const SLOW: f32 = 90.0;
    /// Metres a second.
    pub const FAST: f32 = 16.0;
    pub const SLOWLY: f32 = 3.2;
    pub const WAGONS: usize = 6;
    pub const WAGON: Vec3 = Vec3::new(1.45, 1.55, 6.6);
    /// How high the middle of a wagon is.
    pub const MIDDLE: f32 = 2.35;
    const GAP: f32 = 14.2;

    /// How far it has come after so many seconds, and how fast it is.
    fn gone(seconds: f64) -> (f32, f32) {
        let (quick, slow) = (f64::from((LEG - SLOW) / FAST), f64::from(SLOW / SLOWLY));
        let leg = quick + slow;
        let (whole, rest) = ((seconds / leg).floor(), seconds.rem_euclid(leg));
        // Kept inside one gap between trains, so that it is exact after a week as well.
        let base = (whole * f64::from(LEG)).rem_euclid(f64::from(APART)) as f32;
        if rest < quick { (base + rest as f32 * FAST, FAST) } else { (base + (LEG - SLOW) + (rest - quick) as f32 * SLOWLY, SLOWLY) }
    }

    /// The middles of the wagons near a place, front first, and how fast they go (all toward +z).
    pub fn near(at: Vec3, seconds: f64) -> impl Iterator<Item = (Vec3, f32)> {
        let line = ((at.x / CHUNK - RAIL_AT as f32 - 0.5) / RAILS as f32).round();
        let x = (line * RAILS as f32 + RAIL_AT as f32 + 0.5) * CHUNK;
        let (gone, pace) = gone(seconds + f64::from(line) * 71.0);
        let front = gone + ((at.z - gone) / APART).round() * APART;
        (0..WAGONS).map(move |i| (Vec3::new(x, MIDDLE, front - i as f32 * GAP), pace))
    }
}

/// What a metre across country costs, against one on a road.
const ROUGH_GOING: f32 = 2.3;
/// Crossings that are looked at before a way is taken for too long to find.
const MOST_CROSSINGS: usize = 60_000;

/// Along roads as far as there are any: over the crossings, the shortest first.
pub fn way(world: &World, from: Vec2, to: Vec2) -> Vec<Vec2> {
    let mut towns: HashMap<IVec2, bool> = HashMap::new();
    let mut town = |c: IVec2| *towns.entry(c).or_insert_with(|| world.land(c).urban());
    let near = |p: Vec2| (p / CHUNK).round().as_ivec2();
    let (start, end) = (near(from), near(to));
    let guess = |c: IVec2| ((end - c).as_vec2().length() * 10.0) as u32;
    let mut best: HashMap<IVec2, (u32, IVec2)> = HashMap::from([(start, (0, start))]);
    let mut next = BinaryHeap::from([Reverse((guess(start), 0, start.x, start.y))]);
    while let Some(Reverse((_, cost, x, z))) = next.pop() {
        let at = IVec2::new(x, z);
        if at == end || best.len() > MOST_CROSSINGS { break }
        if best.get(&at).is_some_and(|b| b.0 < cost) { continue }
        for d in [IVec2::X, -IVec2::X, IVec2::Y, -IVec2::Y] {
            let low = at.min(at + d);
            let road = if d.x == 0 { x.rem_euclid(HIGHWAY) == 0 || town(low) || town(low - IVec2::X) } else { z.rem_euclid(HIGHWAY) == 0 || town(low) || town(low - IVec2::Y) };
            let to = cost + if road { 10 } else { (10.0 * ROUGH_GOING) as u32 };
            if best.get(&(at + d)).is_none_or(|b| to < b.0) { best.insert(at + d, (to, at)); next.push(Reverse((to + guess(at + d), to, x + d.x, z + d.y))) }
        }
    }
    if !best.contains_key(&end) { return vec![from, to] }
    let mut stops = vec![end];
    let mut at = end;
    while at != start && let Some((_, back)) = best.get(&at) { at = *back; stops.push(at) }
    stops.reverse();
    let mut all = vec![from];
    for w in stops.windows(2) {
        let (a, b) = (w[0].as_vec2() * CHUNK, w[1].as_vec2() * CHUNK);
        for i in 0..4 {
            let p = a.lerp(b, i as f32 / 4.0);
            let line = if w[0].x == w[1].x { w[0].x } else { w[0].y };
            all.push(if line.rem_euclid(HIGHWAY) != 0 { p } else if w[0].x == w[1].x { p + Vec2::new(world.wander(line, true, p.y), 0.0) } else { p + Vec2::new(0.0, world.wander(line, false, p.x)) });
        }
    }
    // The first and the last of it are cut where one is nearer already.
    let cut = |all: &[Vec2], p: Vec2| all.iter().enumerate().skip(1).min_by(|a, b| a.1.distance(p).total_cmp(&b.1.distance(p))).map_or(0, |n| n.0);
    let (a, b) = (cut(&all, from), cut(&all, to));
    if a <= b && b > 0 { all = all[a..=b].to_vec() }
    all.push(to);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_begins_at_home_with_a_city_in_reach() {
        for seed in 0..40 {
            let w = World::new(seed);
            assert_eq!(w.land(IVec2::ZERO), Land::Kindling);
            assert!(w.downtown.as_vec2().length() * CHUNK < 520.0);
            let city = (-1..=1).flat_map(|x| (-1..=1).map(move |z| IVec2::new(x, z))).filter(|o| w.land(w.downtown + *o) == Land::City).count();
            assert!(city >= 4, "seed {seed}: {city}");
        }
    }

    #[test]
    fn there_is_some_of_everything() {
        let w = World::new(9);
        let mut seen = std::collections::HashMap::new();
        for x in -60..60 {
            for z in -60..60 {
                *seen.entry(w.land(IVec2::new(x, z))).or_insert(0) += 1;
            }
        }
        assert!(seen.len() >= 11, "{seen:?}");
    }

    #[test]
    fn the_ground_has_no_cracks_and_the_roads_are_level() {
        let w = World::new(3);
        for i in -30..30 {
            let c = IVec2::new(i, i * 7 % 23);
            let next = c + IVec2::X;
            let x = (c.x + 1) as f32 * CHUNK;
            for k in 0..8 {
                let p = Vec2::new(x, (c.y as f32 + k as f32 / 8.0) * CHUNK);
                let (a, b) = (w.height(&w.corners(c), c, p), w.height(&w.corners(next), next, p));
                assert!((a - b).abs() < 0.02, "{a} {b}");
            }
        }
        for s in 0..200 {
            let z = s as f32 * 37.0;
            let p = Vec2::new(8.0 * CHUNK + w.wander(8, true, z), z);
            let c = IVec2::new((p.x / CHUNK).floor() as i32, (p.y / CHUNK).floor() as i32);
            assert!(w.height(&w.corners(c), c, p).abs() < 0.01);
        }
    }

    #[test]
    fn the_train_comes_by_and_does_not_jump() {
        let at = Vec3::new(4.5 * CHUNK, 0.0, 0.0);
        let mut last: Option<f32> = None;
        let mut seen = false;
        for i in 0..40_000 {
            let front = train::near(at, f64::from(i) * 0.05).next().unwrap().0;
            assert_eq!(front.x, at.x);
            seen |= front.z.abs() < 5.0;
            if let Some(was) = last {
                let step = front.z - was;
                assert!((0.1..=0.85).contains(&step) || step < -train::APART * 0.9, "{step}");
            }
            last = Some(front.z);
        }
        assert!(seen);
    }
}
