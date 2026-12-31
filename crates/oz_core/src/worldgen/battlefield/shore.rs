//! Where a battlefield ends: the coast of the island it is on.
//!
//! No walls. Low land runs out in beaches, high land breaks off in bluffs; past them the bed of
//! the sea drops away until it is too deep to wade, rocks and islets stand off the shore, and
//! then there is only water. Each map says how far inside its coastline a spot is (its `shore`,
//! in metres, below zero at sea) and everything here works from that one number.

use super::*;

/// A rock or an islet off the shore: middle, how wide, and how high its top stands.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stack {
    pub at: Vec2,
    pub wide: f32,
    pub top: f32,
}

/// How far a spot is inside a coastline made of round pieces of land (middle and radius) run
/// together: the big ones where the war is, small ones for capes and islets. `melt` is how
/// widely they flow into one another.
pub(super) fn outline(p: Vec2, pieces: &[(f32, f32, f32)], melt: f32) -> f32 {
    let mut sum = 0.0;
    for (x, z, r) in pieces {
        let inside = r - p.distance(Vec2::new(*x, *z));
        // (Far inland nothing depends on how far.)
        if inside > 150.0 {
            return inside;
        }
        sum += (inside / melt).exp();
    }
    melt * sum.max(1e-30).ln()
}

/// How far inland the coast shapes the land (metres).
pub(super) const BLUFFS: f32 = 90.0;

/// How much the shore here is a bluff (1) and not a beach (0).
fn steep(seed: u64, p: Vec2) -> f32 {
    smooth(noise::fbm(seed ^ 0x51, p.x * 0.0085, p.y * 0.0085, 2) * 2.6 + 0.25)
}

/// The land `h`, brought down to the sea. `deep` is how much of the open sea's depth there is
/// here, `bluff` how much of a bluff there may be.
pub(super) fn fall(seed: u64, p: Vec2, inside: f32, h: f32, deep: f32, stacks: &[Stack], bluff: f32) -> f32 {
    use crate::worldgen::WATER_LEVEL as SEA;
    if inside > BLUFFS {
        return h;
    }
    let steep = steep(seed, p);
    let mut y = if inside > 0.0 {
        // A bluff stands higher than the land behind it, and a strip of shingle runs along its foot.
        let ragged = 1.0 + 0.45 * noise::fbm(seed ^ 0x52, p.x * 0.07, p.y * 0.07, 2);
        // (Where a river comes out there is neither bluff nor beach.)
        let dry = smooth((h - SEA) / 2.2);
        let rise = bluff * dry * 7.5 * steep * ragged * smooth(inside / 14.0) * (1.0 - smooth((inside - 22.0) / 60.0));
        let (foot, run) = (mix(0.0, 3.2, steep), mix(30.0, 8.5, steep));
        let up = smooth((inside - foot) / run);
        // (A beach does not begin flat: it comes up out of the water.)
        let beach = dry * (inside * 0.075).min(1.1) * (1.0 - up);
        mix(h.min(SEA), h + rise, up) + beach
    } else {
        let out = -inside;
        h.min(SEA) - (out * 0.115).min(2.2) - 8.0 * deep * smooth((out - 12.0) / 50.0)
    };
    if inside < 14.0 {
        for s in stacks {
            let d = p.distance(s.at) / s.wide;
            if d < 1.25 {
                let ragged = 0.2 * noise::fbm(seed ^ 0x53, p.x * 0.16, p.y * 0.16, 2);
                // (An islet is a low dome with a beach of its own, a rock goes straight up.)
                let rock = 1.0 - smooth((d + ragged - 0.42) / if s.wide > 12.0 { 0.78 } else { 0.5 });
                y = y.max(mix(-9.0, s.top * (1.0 + ragged), rock));
            }
        }
    }
    y
}

/// The rocks and islets off a coast: about `n` lots of them, one to three together.
pub(super) fn stacks(seed: u64, shore: &dyn Fn(Vec2) -> f32, n: usize, half: f32) -> Vec<Stack> {
    let mut rng = Rng::new(seed ^ 0x57ac);
    let mut out: Vec<Stack> = Vec::new();
    for i in 0..n {
        let round = Vec2::from_angle((i as f32 + rng.range(0.1, 0.9)) / n as f32 * TAU);
        let far = rng.range(16.0, 34.0);
        // (Out from the middle until the coast is behind.)
        let Some(at) = (0..).map(|k| round * k as f32 * 2.0).take_while(|p| p.abs().max_element() < half - 24.0).find(|p| shore(*p) < -far) else { continue };
        let islet = i % 5 == 2;
        for k in 0..if islet { 1 } else { 1 + rng.below(3) } {
            let wide = if islet { rng.range(14.0, 20.0) } else { rng.range(4.5, 9.5) * (1.0 - 0.2 * k as f32) };
            let off = if k == 0 { Vec2::ZERO } else { Vec2::from_angle(rng.range(0.0, TAU)) * rng.range(8.0, 16.0) };
            let top = if islet { rng.range(2.2, 4.5) } else { wide * rng.range(0.7, 1.9) };
            let at = at + off;
            if at.abs().max_element() < half - wide - 6.0 && shore(at) < -wide - 4.0 {
                out.push(Stack { at, wide, top });
            }
        }
    }
    out
}

/// The ground's colour by the sea: `turf` inland, `y` above the water, on a slope of normal `up`.
pub(super) fn color(seed: u64, of: &Palette, p: Vec2, inside: f32, y: f32, up: f32, turf: Vec3) -> Vec3 {
    let steep = steep(seed, p);
    let ragged = noise::fbm(seed ^ 0x54, p.x * 0.09, p.y * 0.09, 2);
    let fine = noise::value(seed ^ 0x55, p.x * 0.7, p.y * 0.7);
    // Dry sand up to the turf, darker where the water has been, shingle under the bluffs.
    let sand = Vec3::from(of.sand[0]).lerp(Vec3::from(of.sand[1]), 0.5 + 0.5 * fine);
    let shingle = Vec3::from(of.shingle) * (1.0 + 0.12 * fine);
    let beach = sand.lerp(shingle, steep);
    let wet = beach * Vec3::new(0.66, 0.64, 0.62);
    let beach = wet.lerp(beach, smooth((y - 0.12 + 0.12 * ragged) / 0.35));
    let bare = if inside > 0.0 { 1.0 - smooth((inside + 7.0 * ragged - mix(15.0, 7.0, steep)) / 6.0) } else { 1.0 - smooth((y - 1.5 + ragged) / 0.7) };
    // A bluff's face is banded rock.
    let band = noise::value(seed ^ 0x56, y * 1.3, p.x * 0.02 + p.y * 0.02);
    let rock = Vec3::from(of.bluff) * (0.95 + 0.16 * band);
    let c = turf.lerp(beach, bare);
    c.lerp(rock, smooth((0.86 - up) / 0.12) * smooth((y - 0.4) / 0.8))
}

impl World {
    /// Along the whole coast: rocks in the surf, the defences of the beaches, landing craft that
    /// were left there, driftwood, and out in the deep a ring of lit buoys.
    pub(super) fn dress_shore(&mut self, rng: &mut Rng) {
        let shore = &land(self.recipe.layout).shore;
        let (seed, half) = (land(self.recipe.layout).seed, self.recipe.half_extent);
        let spot = |round: Vec2, inside: f32| {
            // (From the edge of the map in, so a cove is found and not the lake behind it.)
            let mut far = half * std::f32::consts::SQRT_2;
            while far > 20.0 && shore(round * far) < inside {
                far -= 1.0;
            }
            round * far
        };
        let n = (half * TAU * 0.86 / 11.0) as usize;
        let (mut boats, mut last_buoy) = (0, Vec2::INFINITY);
        for i in 0..n {
            let round = Vec2::from_angle(i as f32 / n as f32 * TAU);
            let edge = spot(round, 0.0);
            // Which way the sea is.
            let slope = Vec2::new(shore(edge + Vec2::X * 2.0) - shore(edge - Vec2::X * 2.0), shore(edge + Vec2::Y * 2.0) - shore(edge - Vec2::Y * 2.0));
            let out = -slope.normalize_or(-round);
            let along = out.perp();
            let buoy = spot(round, -46.0);
            if buoy.distance(last_buoy) > 62.0 && buoy.abs().max_element() < half - 3.0 {
                last_buoy = buoy;
                self.buoy(buoy);
            }
            // (Only where land meets the water here: not along the outer side of the shallows.)
            if self.height(edge.x - out.x * 14.0, edge.y - out.y * 14.0) < self.water + 0.4 {
                continue;
            }
            let steep = steep(seed, edge);
            let rocks = if steep > 0.5 { 3 } else { usize::from(rng.chance(0.3)) };
            for _ in 0..rocks {
                let p = edge + along * rng.range(-6.0, 6.0) + out * rng.range(-2.0, 6.0);
                let rock = Prop { kind: PropKind::Rock, pos: self.at(p) - Vec3::Y * 0.25, yaw: rng.range(0.0, TAU), scale: rng.range(0.9, 2.6) };
                if self.recipe.layout.is_great() || !self.occupied(p, 0.6 * rock.scale) && self.props.iter().rev().take(4000).all(|o| Vec2::new(o.pos.x, o.pos.z).distance(p) > 0.7 * rock.scale + 0.4) {
                    self.props.push(rock);
                }
            }
            if steep > 0.25 {
                continue;
            }
            // The beaches: obstacles at the water's edge, wire behind them.
            if self.recipe.layout.is_wild() {
                // (Nobody ever landed here but fishermen.)
                if i % 6 == 1 && !self.occupied(edge - out * 3.0, 3.0) {
                    // (Along the beach, where it is level.)
                    let yaw = f32::atan2(along.x, along.y) + rng.range(-0.3, 0.3);
                    self.sight(theatre::wild::Sight::Boat, edge - out * 3.0, yaw, rng);
                    continue;
                }
            } else if noise::value(seed ^ 0x58, i as f32 * 0.16, 0.5) > -0.1 {
                for k in 0..3 {
                    let p = edge + along * ((k as f32 - 1.0) * 3.9 + rng.range(-0.5, 0.5)) - out * if k == 1 { 1.0 } else { 4.2 };
                    if !self.occupied(p, 0.8) {
                        self.hedgehog(p, rng.range(0.0, TAU));
                    }
                }
                let wire = edge - out * 15.0;
                if i % 2 == 0 && !self.near_road(wire, 3.0) && !self.occupied(wire, 5.0) {
                    self.barbed(wire - along * 4.8, wire + along * 4.8);
                }
            } else if i % 7 == 3 && !self.occupied(edge - out * 3.0, 6.0) && boats < 12 {
                boats += 1;
                self.landing_craft(edge - out * 3.0, out, rng.range(-0.25, 0.25));
            } else if rng.chance(0.5) {
                // Driftwood.
                let p = self.at(edge - out * rng.range(3.0, 7.0) + along * rng.range(-4.0, 4.0)) + Vec3::Y * 0.12;
                let lie = Quat::from_rotation_y(rng.range(0.0, TAU)) * Vec3::X * rng.range(0.9, 2.2);
                self.trim_rod(p - lie, p + lie, rng.range(0.09, 0.2), Paint::Bone);
                self.trim_rod(p + lie * 0.3, p + lie * 0.7 + Vec3::new(0.3, 0.5, 0.2), 0.06, Paint::Bone);
            }
        }
    }

    /// A buoy: past them the water is deep and there is nothing more to fight over.
    fn buoy(&mut self, p: Vec2) {
        let y = self.water;
        self.lathe(p, &[(0.75, y - 0.2), (0.8, y + 0.35), (0.62, y + 0.55)], Paint::Coral, 10);
        for k in 0..3 {
            let a = Vec2::from_angle(k as f32 * TAU / 3.0);
            self.trim_rod(Vec3::new(p.x + a.x * 0.55, y + 0.5, p.y + a.y * 0.55), Vec3::new(p.x + a.x * 0.12, y + 2.1, p.y + a.y * 0.12), 0.04, Paint::Iron);
        }
        self.lathe(p, &[(0.17, y + 2.05), (0.17, y + 2.4), (0.0, y + 2.5)], Paint::Spark, 8);
    }

    /// A landing craft on the sand, its ramp down toward the land. `out` is the way to the sea.
    fn landing_craft(&mut self, p: Vec2, out: Vec2, skew: f32) {
        let yaw = f32::atan2(out.x, out.y) + skew;
        let turn = Quat::from_rotation_y(yaw);
        // (Its stern is to the sea: +z is out.)
        let y = self.height(p.x, p.y).max(self.water) - 0.1;
        let at = |c: Vec3| Vec3::new(p.x, y, p.y) + turn * c;
        let mut plate = |c: Vec3, half: Vec3, paint: Paint| self.solid(Aabb::new(at(c), half).turned(yaw), paint);
        plate(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.75, 0.22, 4.6), Paint::Iron);
        for s in [-1.0, 1.0] {
            plate(Vec3::new(s * 1.7, 0.95, 0.0), Vec3::new(0.12, 0.85, 4.6), Paint::Iron);
        }
        plate(Vec3::new(0.0, 1.0, 4.5), Vec3::new(1.75, 0.9, 0.14), Paint::Iron);
        plate(Vec3::new(0.0, 1.15, 3.6), Vec3::new(0.85, 1.0, 0.75), Paint::Rust);
        // The ramp, let down on the beach; ribs and a rusted rub rail.
        self.trim_part(Shape::Cube, Paint::Rust, at(Vec3::new(0.0, 0.12, -5.6)), Vec3::new(3.2, 0.14, 2.2), turn * Quat::from_rotation_x(-0.12));
        for s in [-1.0, 1.0] {
            self.trim_bar(at(Vec3::new(s * 1.86, 1.72, -4.6)), at(Vec3::new(s * 1.86, 1.72, 4.6)), 0.12, Paint::Rust);
            for k in 0..5 {
                let z = -3.8 + k as f32 * 1.9;
                self.trim_bar(at(Vec3::new(s * 1.86, 0.1, z)), at(Vec3::new(s * 1.86, 1.7, z)), 0.1, Paint::Iron);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::worldgen::{Biome, Layout, WADE_DEPTH, Weather, World, WorldRecipe};
    use glam::Vec2;

    /// Both battlefields end in the sea all the way round, and nothing anybody needs is near it.
    #[test]
    fn the_big_maps_are_islands() {
        for layout in [Layout::Battlefield, Layout::BrokenCoast] {
            let w = World::generate(WorldRecipe::war(layout, Biome::IronShoals, Weather::Clear));
            let half = w.recipe.half_extent - 6.0;
            for k in 0..720 {
                let round = Vec2::from_angle(k as f32 / 720.0 * std::f32::consts::TAU);
                let edge = round / round.abs().max_element() * half;
                let deep = w.water - w.height(edge.x, edge.y);
                assert!(deep > 2.0 || deep < -1.5, "{layout:?}: {edge} is {deep} deep");
                // Whoever walks that way is stopped by the water well before the edge.
                let wet = (0..60).map(|m| edge - round * m as f32 * 0.5).filter(|p| w.height(p.x, p.y) < w.water - WADE_DEPTH).count();
                assert!(wet > 10, "{layout:?}: land runs to the edge at {edge}");
            }
            // Not a square, nor anything near one: how far off the coast is changes all the way round.
            let shore = &super::land(layout).shore;
            let reach: Vec<f32> = (0..72).map(|k| {
                let round = Vec2::from_angle(k as f32 / 72.0 * std::f32::consts::TAU);
                (0..1200).map(|m| half * 1.4 - m as f32).find(|far| shore(round * *far) > 0.0).expect("land")
            }).collect();
            let turns = (0..72).filter(|k| (reach[(k + 2) % 72] - reach[*k]).abs() > half * 0.04).count();
            assert!(turns > 24, "{layout:?}: a plain outline, {turns} turns");
            // Everything that was dug, built or driven over is on it.
            let g = super::land(layout);
            for p in g.sites.iter().map(|s| s.0).chain(g.trenches.iter().flatten().copied()).chain(g.track_near.pieces.iter().map(|p| p.0)).chain(g.lanes.iter().flat_map(|l| l.line.iter().copied())) {
                assert!(shore(p) > 9.0, "{layout:?}: {p} is {} from the sea", shore(p));
            }
            // Every river gets to the sea.
            for (from, to) in match layout {
                Layout::Battlefield => vec![(Vec2::new(-13.0, 150.0), 1.0), (Vec2::new(-13.0, -150.0), -1.0)],
                _ => vec![(Vec2::new(-182.0, -380.0), -1.0), (Vec2::new(214.0, -372.0), -1.0)],
            } {
                let mut z = from.y;
                while shore(Vec2::new(from.x, z)) > -20.0 {
                    let low = (-60..60).map(|x| w.height(from.x + x as f32, z)).fold(f32::MAX, f32::min);
                    assert!(low < w.water - 0.15, "{layout:?}: the river is dammed at z {z}");
                    z += to;
                }
            }
            let war = w.war.as_ref().expect("a battlefield");
            for p in war.points.iter().map(|p| p.1).chain(war.pads.iter().map(|p| p.at)).chain(w.team_spawns.iter().flatten().copied()) {
                assert!(w.height(p.x, p.y) > w.water + 0.3 && (super::land(layout).shore)(p) > 12.0, "{layout:?}: {p} is in the surf");
            }
        }
    }
}
