//! Stairs that wind up round a tower on the outside: straight flights with a landing at every corner and a rail on both
//! sides, as shallow as those in a house. One walks up without jumping and does not fall off.

use glam::{Vec2, Vec3};
use oz_core::model::{BlockModel, Paint};

/// From the middle of the tower to the middle of a flight, and how wide the flights and landings are (m).
const RING: f32 = 2.75;
const WIDE: f32 = 1.5;
/// From there outward there is nothing of the stairs: what stands in the middle has to stay within it.
pub const INSIDE: f32 = RING - WIDE / 2.0;
/// How high one step is, about, and how thick it is.
const RISE: f32 = 0.19;
const THICK: f32 = 0.05;
/// How high the rail is, how thick what stops whoever leans on it, and how many steps there are from post to post.
const RAIL: f32 = 0.98;
const STOPS: f32 = 0.06;
const POSTS: usize = 3;
/// How long the way is on top along the floor one gets to.
const BRIDGE: f32 = 2.6;
/// The ways round: along which side each flight goes, and to which side it lies out.
const WAYS: [(Vec2, Vec2); 4] = [(Vec2::X, Vec2::NEG_Y), (Vec2::Y, Vec2::X), (Vec2::NEG_X, Vec2::Y), (Vec2::NEG_Y, Vec2::NEG_X)];

/// All that such stairs are made of, round the middle of the foot of the tower.
#[derive(Default)]
pub struct Winding {
    /// What is trodden on, as it is seen.
    pub treads: Vec<(Vec3, Vec3)>,
    /// What of it is hard, the rails as well. It is not drawn.
    pub hard: Vec<(Vec3, Vec3)>,
    /// What carries it, and the rails.
    pub bars: BlockModel,
}

/// Stairs up to a floor so high, in so many flights. The way from them onto it is at the side of `flights % 4`: -z, +x, +z or -x.
pub fn winding(tall: f32, flights: usize, paint: Paint) -> Winding {
    let mut w = Winding { bars: BlockModel::new(), ..Winding::default() };
    let each = tall / flights as f32;
    let steps = (each / RISE).round().max(2.0) as usize;
    let (rise, long) = (each / steps as f32, 2.0 * RING - WIDE);
    let tread = long / (steps - 1) as f32;
    let box_of = |way: Vec2, out: Vec2, (a0, a1): (f32, f32), (o0, o1): (f32, f32), (y0, y1): (f32, f32)| {
        let (p, q) = (way * a0 + out * o0, way * a1 + out * o1);
        let (lo, hi) = (p.min(q), p.max(q));
        (Vec3::new(lo.x, y0, lo.y), Vec3::new(hi.x, y1, hi.y))
    };
    let (near, far) = (RING - WIDE / 2.0, RING + WIDE / 2.0);
    for n in 0..flights {
        let (way, out) = WAYS[n % 4];
        let (from, start) = (each * n as f32, -long / 2.0);
        let at = |along: f32, o: f32, y: f32| { let p = way * along + out * o; [p.x, y, p.y] };
        for s in 1..steps {
            let (a, y) = (start + tread * (s - 1) as f32, from + rise * s as f32);
            w.treads.push(box_of(way, out, (a - 0.02, a + tread), (near + 0.02, far - 0.02), (y - THICK, y)));
            w.hard.push(box_of(way, out, (a, a + tread), (near, far), (y - rise - THICK, y)));
            for o in [(near, near + STOPS), (far - STOPS, far)] { w.hard.push(box_of(way, out, (a, a + tread), o, (y, y + RAIL))) }
            if s % POSTS == 1 { for o in [near + 0.03, far - 0.03] { w.bars = std::mem::take(&mut w.bars).segment(paint, at(a + tread / 2.0, o, y - 0.02), at(a + tread / 2.0, o, y + RAIL), 0.035) } }
        }
        let (foot, head) = (from + rise * 0.5, from + each - rise * 0.5);
        for o in [near + 0.03, far - 0.03] {
            // A beam under the ends of the steps, and the rail over them.
            w.bars = std::mem::take(&mut w.bars).segment(paint, at(start, o, foot - 0.09), at(-start, o, head - 0.09), 0.09).segment(paint, at(start, o, foot + RAIL), at(-start, o, head + RAIL), 0.055);
        }
        // The landing at the corner behind it. Toward the outside it has a rail, and the last one goes on along the floor.
        let (next, side) = WAYS[(n + 1) % 4];
        let (y, last) = (each * (n + 1) as f32, n + 1 == flights);
        let end = if last { -near + BRIDGE } else { -near };
        w.treads.push(box_of(next, side, (-far, end), (near, far), (y - THICK * 1.4, y - 0.004)));
        w.hard.push(box_of(next, side, (-far, end), (near, far), (y - 0.14, y)));
        w.hard.push(box_of(next, side, (-far, end), (far - STOPS, far), (y, y + RAIL)));
        w.hard.push(box_of(next, side, (-far, -far + STOPS), (near, far), (y, y + RAIL)));
        if last { w.hard.push(box_of(next, side, (end - STOPS, end), (near, far), (y, y + RAIL))) }
        let at = |along: f32, o: f32, y: f32| { let p = next * along + side * o; [p.x, y, p.y] };
        let (corner, e) = (-far + 0.03, far - 0.03);
        let mut m = std::mem::take(&mut w.bars).segment(paint, at(corner, near, y + RAIL), at(corner, e, y + RAIL), 0.05).segment(paint, at(corner, e, y + RAIL), at(end, e, y + RAIL), 0.05).segment(paint, at(corner, e, y - 0.1), at(corner, e, y + RAIL + 0.03), 0.06);
        if last { m = m.segment(paint, at(end - 0.03, near, y + RAIL), at(end - 0.03, e, y + RAIL), 0.05).segment(paint, at(end - 0.03, near + 0.03, y - 0.1), at(end - 0.03, near + 0.03, y + RAIL + 0.02), 0.05) }
        // And a brace from it to what stands in the middle.
        w.bars = m.segment(paint, at(-near + 0.1, near - 0.1, y - 0.9), at(-RING, RING, y - 0.08), 0.07);
    }
    w
}

/// The way up such stairs for feet: the corner at the foot of them, each landing, the way along the floor on top, and the floor.
pub fn way_up(tall: f32, flights: usize) -> Vec<Vec3> {
    let on = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
    let corner = |n: usize| { let (way, out) = WAYS[n % 4]; (out - way) * RING };
    let mut all: Vec<Vec3> = (0..=flights).map(|n| on(corner(n), tall * n as f32 / flights as f32)).collect();
    let (way, out) = WAYS[flights % 4];
    all.push(on(out * RING - way * (INSIDE - BRIDGE / 2.0), tall));
    all.push(on(out * (INSIDE - 0.5) - way * (INSIDE - BRIDGE / 2.0), tall));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_up_evenly_and_as_high_as_asked() {
        for (tall, flights) in [(19.72, 10), (11.9, 6), (21.76, 10)] {
            let w = winding(tall, flights, Paint::Iron);
            let mut tops: Vec<f32> = w.hard.iter().filter(|b| b.1.y - b.0.y < 0.5).map(|b| b.1.y).collect();
            tops.sort_by(f32::total_cmp);
            assert!((tops[tops.len() - 1] - tall).abs() < 1e-3);
            assert!(tops[0] < 0.24 && tops.windows(2).all(|t| t[1] - t[0] < 0.24), "no step is a climb: {tops:?}");
            let (lo, hi) = w.hard.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), h| (a.min(h.0), b.max(h.1)));
            assert!(lo.x > -4.0 && hi.x < 4.0 && lo.z > -4.0 && hi.z < 4.0);
        }
    }
}
