//! How a town grows: side streets wander off the roads that meet in its square, bending with
//! the hill, and houses stand along them wherever there is room, each facing its street. Thick
//! in the middle and thin at the edge.

use super::{routes::Road, *};

/// What a house in a town is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum Form {
    House,
    /// With a wing.
    Winged,
    Cabin,
    Hut,
    Shack,
    /// A flat-roofed block of flats or offices.
    Block,
    /// A skyscraper, shut.
    Tower,
    Warehouse,
    Garage,
    Ruin,
}

/// How far a front wall stands back from the edge of the road.
const SET_BACK: (f32, f32) = (2.4, 4.6);
/// Room between two houses.
const ALLEY: f32 = 2.6;
/// How much the ground may fall from one side of a house to the other.
const FALL: f32 = 3.6;
const STREET_WIDTH: f32 = 5.0;

impl Style {
    /// One house of this kind: what it is, half its size and how many floors, `out` of the way
    /// out from the middle of town (0) to its edge (1).
    fn house(self, rng: &mut Rng, out: f32) -> (Form, Vec2, u32) {
        let v = Vec2::new;
        let r = rng.unit();
        let size = |rng: &mut Rng, x: (f32, f32), z: (f32, f32)| v(rng.range(x.0, x.1), rng.range(z.0, z.1));
        if r > 0.93 && self != Style::City {
            return (Form::Ruin, size(rng, (4.2, 5.6), (3.8, 5.0)), 1);
        }
        match self {
            Style::Alpine if r < 0.4 => (Form::Cabin, v(4.4, 3.6), 1),
            Style::Alpine | Style::Hill if r < 0.78 => (Form::House, size(rng, (4.8, 6.6), (4.4, 5.4)), 2),
            Style::Alpine => (Form::Winged, v(5.2, 4.6), 2),
            Style::Hill if r < 0.86 => (Form::Garage, v(2.2, 3.3), 1),
            Style::Hill => (Form::Winged, v(5.4, 4.7), 2),
            Style::Adobe => (Form::Hut, size(rng, (3.6, 5.6), (3.2, 4.8)), if rng.chance(0.42) { 2 } else { 1 }),
            Style::Miners if r < 0.3 => (Form::Warehouse, size(rng, (8.0, 11.0), (6.0, 8.0)), 1),
            Style::Miners if r < 0.55 => (Form::Block, size(rng, (5.0, 7.0), (4.6, 6.0)), 2 + rng.below(2) as u32),
            Style::Miners => (Form::Shack, v(3.2, 2.8), 1),
            Style::Tropic if r < 0.45 => (Form::Shack, v(3.2, 2.8), 1),
            Style::Tropic if r < 0.7 => (Form::Cabin, v(4.4, 3.6), 1),
            Style::Tropic => (Form::House, size(rng, (4.6, 5.8), (4.2, 5.0)), if rng.chance(0.4) { 2 } else { 1 }),
            Style::Overgrown if r < 0.55 => (Form::Block, size(rng, (5.6, 7.8), (5.2, 6.8)), 2 + rng.below(3) as u32),
            Style::Overgrown => (Form::House, size(rng, (5.0, 6.8), (4.6, 5.6)), 2),
            // Towers in the middle, then blocks, then brick houses.
            Style::City if r > 0.25 + out * 1.1 => (Form::Tower, v(9.6, 9.6), 1),
            Style::City if r < 0.75 => {
                let half = size(rng, (6.0, 8.6), (5.4, 7.4));
                (Form::Block, half, (3 + rng.below(4)).saturating_sub((out * 3.0) as usize).max(2) as u32)
            }
            Style::City => (Form::House, size(rng, (5.0, 6.8), (4.6, 5.6)), 2),
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn grow(town: &Town, scale: &Scale, square: &Stand, rng: &mut Rng, roads: &mut Vec<Road>, levels: &mut Levels, houses: &mut Vec<House>, natural: &dyn Fn(Vec2) -> f32, solid: &dyn Fn(Vec2) -> bool) {
    let middle = square.at;
    let inside = |p: Vec2| p.distance(middle) < town.reach * (1.0 + 0.3 * noise::fbm(0x70e4, p.x * 0.012, p.y * 0.012, 2));
    // Everything there is of road hereabouts, in short pieces: (from, to, width).
    let mut near: Vec<(Vec2, Vec2, f32)> = roads.iter().flat_map(|r| r.line.windows(2).map(|w| (w[0], w[1], r.width))).filter(|(a, _, _)| a.distance(middle) < town.reach * 1.6).collect();
    let steep = |a: Vec2, b: Vec2| (natural(a) - natural(b)).abs() / a.distance(b).max(0.1);
    let mut grown = 0;
    for _ in 0..town.streets * 120 {
        if grown >= town.streets || near.is_empty() {
            break;
        }
        // (The nearer the middle, the more readily.)
        let mut pick = || near[rng.below(near.len())];
        let (one, other) = (pick(), pick());
        let (a, b, _) = if one.0.distance(middle) < other.0.distance(middle) { one } else { other };
        let from = a.lerp(b, rng.unit());
        if !inside(from) || from.distance(middle) < scale.apart * 0.9 {
            continue;
        }
        let side = if rng.chance(0.5) { 1.0 } else { -1.0 };
        let mut way = (b - a).normalize_or(Vec2::X).perp().to_angle() + if side > 0.0 { 0.0 } else { PI } + rng.range(-0.35, 0.35);
        let mut bend = rng.range(-0.05, 0.05);
        let mut line = vec![from];
        const STEP: f32 = 7.0;
        let long = (rng.range(8.0, 24.0)) as usize;
        let mut joined = false;
        for k in 0..long {
            let at = line[line.len() - 1];
            bend = (bend + rng.range(-0.05, 0.05)).clamp(-0.16, 0.16);
            // Along the slope rather than up it.
            let next = [0.0, 0.25, -0.25, 0.5, -0.5].map(|t| way + bend + t).into_iter().map(|a| (a, at + Vec2::from_angle(a) * STEP)).min_by(|p, q| {
                let cost = |x: &(f32, Vec2)| steep(at, x.1) * 6.0 + (x.0 - way - bend).abs();
                cost(p).total_cmp(&cost(q))
            });
            let Some((turn, next)) = next else { break };
            if !inside(next) || !solid(next) || steep(at, next) > 0.28 || levels.outside(next) < 8.0 {
                break;
            }
            // Another street ahead: into it. Beside one: too close for houses between.
            let close = near.iter().map(|r| (segment(next, r.0, r.1), *r)).min_by(|p, q| p.0.total_cmp(&q.0));
            if let Some((d, r)) = close
                && k > 2
                && d < scale.apart
            {
                let along = (r.1 - r.0).normalize_or(Vec2::X).dot(Vec2::from_angle(turn)).abs();
                if along > 0.6 {
                    break;
                }
                let end = r.0.lerp(r.1, ((next - r.0).dot(r.1 - r.0) / (r.1 - r.0).length_squared().max(1e-6)).clamp(0.0, 1.0));
                if steep(at, end) < 0.28 {
                    line.push(end);
                    joined = true;
                }
                break;
            }
            way = turn;
            line.push(next);
        }
        // (Its first stretch is beside the road it left; the rest has to be clear of others.)
        let clear = line.iter().skip(4).rev().skip(usize::from(joined) * 4).all(|p| near.iter().all(|r| segment(*p, r.0, r.1) > scale.apart * 0.8));
        if line.len() < 5 || !clear {
            continue;
        }
        near.extend(line.windows(2).map(|w| (w[0], w[1], STREET_WIDTH)));
        roads.push(Road { line, width: STREET_WIDTH, dry: false });
        grown += 1;
    }
    // Houses along all of them, from the middle out.
    let mut spots: Vec<(Vec2, Vec2, f32)> = near.iter().filter(|(a, _, _)| inside(*a)).flat_map(|(a, b, w)| {
        let n = (a.distance(*b) / 4.0).ceil().max(1.0) as usize;
        (0..n).map(move |k| (a.lerp(*b, k as f32 / n as f32), (*b - *a).normalize_or(Vec2::X), *w))
    }).collect();
    spots.sort_by(|a, b| a.0.distance_squared(middle).total_cmp(&b.0.distance_squared(middle)));
    let mut built = 0;
    for (at, along, width) in spots {
        for side in [-1.0, 1.0f32] {
            if built >= town.houses {
                return;
            }
            let out = at.distance(middle) / town.reach;
            // (Gaps, more of them further out.)
            if rng.unit() < out * 0.42 {
                continue;
            }
            let (form, half, floors) = town.style.house(rng, out);
            let street = along.perp() * side;
            let c = at - street * (width * 0.5 + rng.range(SET_BACK.0, SET_BACK.1) + half.y);
            let yaw = f32::atan2(-street.x, -street.y) + rng.range(-0.06, 0.06);
            let mut level = Level { at: c, half: half + 0.6, yaw, height: 0.0, margin: 6.0 };
            let corners = level.corners();
            let heights = corners.map(natural);
            let (low, high) = (heights.iter().fold(f32::MAX, |a, b| a.min(*b)), heights.iter().fold(f32::MIN, |a, b| a.max(*b)));
            let edge = |p: Vec2| near.iter().map(|r| segment(p, r.0, r.1) - r.2 * 0.5).fold(f32::MAX, f32::min);
            let edges = (0..4).map(|k| (corners[k] + corners[(k + 1) % 4]) * 0.5);
            if high - low > FALL || !solid(c) || corners.iter().copied().chain(edges).any(|p| edge(p) < 1.4) || edge(c) < half.min_element() || levels.near(c).any(|l| l.meets(&level, ALLEY)) {
                continue;
            }
            level.height = levels.over(c, (low + high) * 0.5);
            levels.push(level);
            houses.push(House { level, style: town.style, form, floors, seed: (rng.unit() * 1e9) as u64 });
            built += 1;
        }
    }
}
