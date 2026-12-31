//! How far one solid thing is in another: for tests that want nobody's knee in a door. Both are the parts
//! models are made of, as they are drawn, so that what is tested is what is seen.

use crate::model::{Part, Shape};
use glam::Vec3;

/// How far a part reaches from its middle along a way of length one.
fn reach(p: &Part, way: Vec3) -> f32 {
    let (d, h) = (p.rot.inverse() * way, p.size * 0.5);
    let round = (d.x * d.x * h.x * h.x + d.z * d.z * h.z * h.z).sqrt();
    match p.shape {
        Shape::Cube => (d.abs() * h).element_sum(),
        Shape::Cylinder => d.y.abs() * h.y + round,
        Shape::Cone => (d.y * h.y).max(round - d.y * h.y),
        Shape::Shard => (d.abs() * h).max_element(),
    }
}

/// Metres one of them would have to be moved to be clear of the other; nothing or less when it is.
pub fn depth(a: &Part, b: &Part) -> f32 {
    let between = b.pos - a.pos;
    // Most are nowhere near.
    let apart = between.length() - (a.size.length() + b.size.length()) * 0.5;
    if apart > 0.0 { return -apart }
    let axes = |p: &Part| [p.rot * Vec3::X, p.rot * Vec3::Y, p.rot * Vec3::Z];
    let (own, other) = (axes(a), axes(b));
    let edges = own.iter().flat_map(|x| other.iter().map(move |y| x.cross(*y)));
    let mut least = f32::MAX;
    for way in own.iter().copied().chain(other).chain(edges).chain([between]) {
        let Some(way) = way.try_normalize() else { continue };
        let far = between.dot(way);
        let way = if far < 0.0 { -way } else { way };
        least = least.min(reach(a, way) + reach(b, -way) - far.abs());
        if least <= 0.0 { return least }
    }
    least
}

/// The two that are deepest in each other, of all the pairs of two things, and how deep that is.
pub fn deepest(a: &[Part], b: &[Part]) -> Option<(usize, usize, f32)> {
    a.iter().enumerate().flat_map(|(i, p)| b.iter().enumerate().map(move |(j, q)| (i, j, depth(p, q)))).filter(|d| d.2 > 0.0).max_by(|x, y| x.2.total_cmp(&y.2))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BlockModel, Paint};

    #[test]
    fn it_tells_how_deep() {
        let one = BlockModel::new().cube(Paint::Dark, [0.0; 3], [1.0; 3]).parts[0];
        let at = |x: f32, turn: f32| BlockModel::new().cube(Paint::Dark, [x, 0.0, 0.0], [1.0; 3]).rotated([0.0, turn, 0.0]).parts[0];
        assert!((depth(&one, &at(0.9, 0.0)) - 0.1).abs() < 1e-4);
        assert!(depth(&one, &at(1.1, 0.0)) <= 0.0);
        // Its corner comes nearer when it is turned.
        assert!(depth(&one, &at(1.1, 45.0)) > 0.09);
        // What is round has no corners.
        let round = BlockModel::new().cylinder(Paint::Dark, [0.8, 0.0, 0.8], [1.0; 3]).parts[0];
        assert!(depth(&one, &round) < 0.12 && depth(&one, &round) > 0.05, "{}", depth(&one, &round));
        assert_eq!(deepest(&[one], &[at(3.0, 0.0), at(0.9, 0.0)]).map(|d| d.1), Some(1));
    }
}
