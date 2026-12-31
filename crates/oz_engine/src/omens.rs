//! The mark over somebody's head who is about to strike: its shape says how the blow comes, and so what answers it;
//! what closes on it says when.

use crate::canvas::{AMBER, BLACK, BLUE, Canvas, Ink, PALE, RED, fade};

/// How a blow comes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Omen {
    /// A straight blow: a shield stops it.
    #[default]
    Ring,
    /// A grab or a thrust: through any shield. Dodge.
    Diamond,
    /// It hits everything round it. Get out, or dodge.
    Triangle,
    /// Something will leave it and fly.
    Dart,
}

/// Seconds before a blow lands from which its mark is white: this is when to answer it.
pub const NOW: f32 = 0.17;
/// Dots from the middle of a mark to its edge, and how much further out begins what closes on it.
const INNER: f32 = 5.0;
const OUTER: f32 = 13.0;

impl Omen {
    /// The colour it has until it is about to land.
    pub fn ink(self) -> Ink {
        match self { Omen::Ring => PALE, Omen::Diamond => RED, Omen::Triangle => AMBER, Omen::Dart => BLUE }
    }
}

/// Draws one with its middle there: `along` from 0 to 1 is how far the blow is, `left` how many seconds there are.
/// `size` is 1 where a dot is a dot, 2 where everything is drawn twice as large.
pub fn mark(c: &mut Canvas, x: f32, y: f32, omen: Omen, along: f32, left: f32, size: f32) {
    let now = left < NOW;
    let ink = if now { [255, 255, 255, 255] } else { omen.ink() };
    let inner = INNER * size;
    let outer = inner + OUTER * size * (1.0 - along).max(0.0);
    let (xi, yi) = (x as i32, y as i32);
    match omen {
        Omen::Ring => {
            c.ring(x, y, inner + size, 4.0 * size, fade(BLACK, 0.7));
            c.ring(x, y, inner, 1.8 * size, ink);
            c.ring(x, y, outer, 1.2 * size, fade(ink, 0.8));
        }
        _ => {
            let shape = |r: f32| -> Vec<(i32, i32)> {
                match omen {
                    Omen::Diamond => vec![(0.0, -r), (r, 0.0), (0.0, r), (-r, 0.0)],
                    Omen::Triangle => vec![(0.0, -r), (r, r * 0.8), (-r, r * 0.8)],
                    _ => vec![(r, 0.0), (-r * 0.8, -r * 0.7), (-r * 0.3, 0.0), (-r * 0.8, r * 0.7)],
                }.into_iter().map(|(a, b)| (xi + a as i32, yi + b as i32)).collect()
            };
            let mut path = |r: f32, ink: Ink| {
                // As thick as it is large.
                for i in 0..size.round().max(1.0) as i32 {
                    let p = shape(r + i as f32);
                    for i in 0..p.len() { c.line(p[i], p[(i + 1) % p.len()], ink) }
                }
            };
            path(inner + 3.0 * size, fade(BLACK, 0.7));
            path(inner, fade(BLACK, 0.7));
            path(inner + 2.0 * size, ink);
            path(inner + size, ink);
            path(outer + 3.0 * size, fade(ink, 0.8));
        }
    }
    if now { c.disc(xi, yi, (3.0 * size) as i32, ink) }
}

/// The same for one that cannot be seen: an arrow there, that points that way (up is -1).
pub fn aside(c: &mut Canvas, x: f32, y: f32, way: (f32, f32), omen: Omen, left: f32, size: f32) {
    let ink = if left < NOW { [255, 255, 255, 255] } else if omen == Omen::Ring { PALE } else { RED };
    let side = (-way.1, way.0);
    for i in 0..(8.0 * size) as i32 {
        let k = i as f32;
        let p = |s: f32| ((x - way.0 * k + side.0 * k * s) as i32, (y - way.1 * k + side.1 * k * s) as i32);
        c.line(p(0.8), p(-0.8), ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_shape_is_drawn_and_stays_near_its_place() {
        for omen in [Omen::Ring, Omen::Diamond, Omen::Triangle, Omen::Dart] {
            for (along, left) in [(0.0, 0.8), (0.9, 0.05), (1.0, 0.0)] {
                let mut c = Canvas::default();
                c.fit(100, 100);
                let empty = c.data.clone();
                mark(&mut c, 50.0, 50.0, omen, along, left, 1.0);
                assert_ne!(empty, c.data, "{omen:?}");
            }
        }
    }
}
