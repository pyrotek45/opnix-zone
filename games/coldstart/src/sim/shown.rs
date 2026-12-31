//! How everybody was last drawn, piece by piece, so that a shot meets what is seen and not a post that
//! stands about where it is.

use crate::data::{bodies::{Body, man::HEAD}, foes::{Build, Kind}};
use glam::{Quat, Vec3};
use oz_core::model::Shape;
use std::collections::HashMap;

/// Metres round a limb that still count, and round those of something small, which nobody would hit.
const GIVES: f32 = 0.045;
const GIVES_SMALL: f32 = 0.12;
/// What is small is smaller still from afar: so much more counts for each metre, and never more than this.
const GIVES_A_METRE: f32 = 0.006;
const GIVES_AFAR: f32 = 0.1;
/// Metres tall at which something is no longer small.
const SMALL: f32 = 0.75;
/// A head this little behind what is met first is what was meant.
const HEAD_BEHIND: f32 = 0.14;

/// A piece of a limb: a block, a crystal, a drum or a cone that lies somewhere, turned somehow.
#[derive(Clone, Copy, Debug)]
pub struct Limb { pub mid: Vec3, pub turn: Quat, pub half: Vec3, pub head: bool, pub shape: Shape }

/// The sides of a shape that reaches one to all sides of its middle: which way each looks, and how far out it is.
type Sides = &'static [(Vec3, f32)];
/// Half the root of two: what looks to a corner.
const R: f32 = std::f32::consts::FRAC_1_SQRT_2;
const CUBE: Sides = &[(Vec3::X, 1.0), (Vec3::NEG_X, 1.0), (Vec3::Y, 1.0), (Vec3::NEG_Y, 1.0), (Vec3::Z, 1.0), (Vec3::NEG_Z, 1.0)];
const SHARD: Sides = &[
    (Vec3::new(1.0, 1.0, 1.0), 1.0), (Vec3::new(-1.0, 1.0, 1.0), 1.0), (Vec3::new(1.0, 1.0, -1.0), 1.0), (Vec3::new(-1.0, 1.0, -1.0), 1.0),
    (Vec3::new(1.0, -1.0, 1.0), 1.0), (Vec3::new(-1.0, -1.0, 1.0), 1.0), (Vec3::new(1.0, -1.0, -1.0), 1.0), (Vec3::new(-1.0, -1.0, -1.0), 1.0),
];
const CYLINDER: Sides = &[
    (Vec3::Y, 1.0), (Vec3::NEG_Y, 1.0), (Vec3::X, 1.0), (Vec3::NEG_X, 1.0), (Vec3::Z, 1.0), (Vec3::NEG_Z, 1.0),
    (Vec3::new(R, 0.0, R), 1.0), (Vec3::new(-R, 0.0, R), 1.0), (Vec3::new(R, 0.0, -R), 1.0), (Vec3::new(-R, 0.0, -R), 1.0),
];
const CONE: Sides = &[
    (Vec3::NEG_Y, 1.0), (Vec3::new(1.0, 0.5, 0.0), 0.5), (Vec3::new(-1.0, 0.5, 0.0), 0.5), (Vec3::new(0.0, 0.5, 1.0), 0.5), (Vec3::new(0.0, 0.5, -1.0), 0.5),
    (Vec3::new(R, 0.5, R), 0.5), (Vec3::new(-R, 0.5, R), 0.5), (Vec3::new(R, 0.5, -R), 0.5), (Vec3::new(-R, 0.5, -R), 0.5),
];

impl Limb {
    /// How far along a line it is met, with so many metres round it.
    pub fn met(&self, from: Vec3, dir: Vec3, gives: f32) -> Option<f32> {
        // Most are nowhere near.
        let (to, half) = (self.mid - from, self.half + gives);
        if (to - dir * to.dot(dir)).length_squared() > half.length_squared() { return None }
        let back = self.turn.inverse();
        let (o, d) = (back * -to / half, back * dir / half);
        let (mut near, mut far) = (0.0_f32, f32::MAX);
        let sides = match self.shape { Shape::Cube => CUBE, Shape::Shard => SHARD, Shape::Cylinder => CYLINDER, Shape::Cone => CONE };
        for (way, out) in sides {
            let (goes, left) = (way.dot(d), out - way.dot(o));
            if goes.abs() < 1e-7 { if left < 0.0 { return None } else { continue } }
            if goes < 0.0 { near = near.max(left / goes) } else { far = far.min(left / goes) }
        }
        (near <= far).then_some(near)
    }
}

/// All the pieces of a body whose limbs are placed like that, with its feet there, turned and as large as that.
pub fn pieces(kind: Kind, body: &Body, placed: &[(Vec3, Quat)], (at, turn, scale): (Vec3, Quat, Vec3)) -> Vec<Limb> {
    let build = kind.facts().build;
    let (up, wide) = kind.head();
    let face = Vec3::new(0.0, up, -kind.head_ahead());
    let mut all = Vec::new();
    for (i, (l, (from, q))) in body.limbs.iter().zip(placed).enumerate() {
        for p in &l.model.parts {
            let head = match build {
                Build::Man | Build::Crawl => i == HEAD,
                // The whole front of it is steel: only its lamp and its eyes are not.
                Build::Beast if kind == Kind::Locomotive => i == 1 && p.paint.unlit(),
                Build::Beast | Build::Tripod => i == 1,
                // All in one piece: what lies where the head is.
                Build::Flyer | Build::Mite => i == 0 && wide > 0.0 && ((l.at + p.pos) * body.size).distance(face) < wide,
            };
            all.push(Limb { mid: at + turn * (scale * (*from + *q * (p.pos * body.size))), turn: turn * *q * p.rot, half: p.size * 0.5 * body.size * scale.y, head, shape: p.shape });
        }
    }
    all
}

/// Everybody who was drawn, by their number.
pub type Shown = HashMap<u32, Vec<Limb>>;

/// Where a line meets somebody made of these, and whether in the head.
pub fn met(limbs: &[Limb], tall: f32, from: Vec3, dir: Vec3) -> Option<(f32, bool)> {
    let gives = if tall < SMALL { GIVES_SMALL + limbs.first().map_or(0.0, |l| l.mid.distance(from) * GIVES_A_METRE).min(GIVES_AFAR) } else { GIVES };
    let first = |head: bool| limbs.iter().filter(|l| l.head == head).filter_map(|l| l.met(from, dir, gives)).min_by(f32::total_cmp);
    match (first(true), first(false)) {
        (Some(h), Some(b)) if h > b + HEAD_BEHIND => Some((b, false)),
        (Some(h), _) => Some((h, true)),
        (None, Some(b)) => Some((b, false)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_meets_a_turned_block_where_it_is() {
        let l = Limb { mid: Vec3::new(0.0, 1.0, -5.0), turn: Quat::from_rotation_y(std::f32::consts::FRAC_PI_4), half: Vec3::new(0.5, 0.5, 0.05), head: false, shape: Shape::Cube };
        // Across its corner it is wide and thin: beside it there is nothing, though a round post would be there.
        assert!(met(&[l], 1.8, Vec3::new(0.0, 1.0, 0.0), Vec3::NEG_Z).is_some_and(|(t, h)| (t - 4.9).abs() < 0.1 && !h));
        assert!(met(&[l], 1.8, Vec3::new(0.55, 1.0, 0.0), Vec3::NEG_Z).is_none());
        assert!(met(&[l], 1.8, Vec3::new(0.0, 1.0, 0.0), Vec3::Z).is_none(), "nothing behind one is met");
    }

    #[test]
    fn a_head_in_front_of_a_chest_is_a_head() {
        let of = |z: f32, head: bool| Limb { mid: Vec3::new(0.0, 0.0, z), turn: Quat::IDENTITY, half: Vec3::splat(0.2), head, shape: Shape::Cube };
        assert_eq!(met(&[of(-5.0, false), of(-5.1, true)], 1.8, Vec3::ZERO, Vec3::NEG_Z).map(|m| m.1), Some(true));
        assert_eq!(met(&[of(-5.0, false), of(-6.0, true)], 1.8, Vec3::ZERO, Vec3::NEG_Z).map(|m| m.1), Some(false));
    }

    /// Somebody of that kind who stands at nought and looks north.
    fn stands(kind: Kind, look: u32) -> Vec<Limb> {
        let b = crate::data::bodies::of(kind, look);
        pieces(kind, &b, &b.place(&crate::data::bodies::Stance::default()), (Vec3::ZERO, Quat::IDENTITY, Vec3::ONE))
    }

    #[test]
    fn a_head_is_where_the_rules_say() {
        for kind in Kind::ALL {
            let (up, wide) = kind.head();
            // Those who crawl are drawn lying down, which is not how they stand here.
            if wide <= 0.0 || kind == Kind::Dummy || kind.facts().build == Build::Crawl { continue }
            let face = Vec3::new(0.0, up, -kind.head_ahead());
            for look in 0..crate::data::bodies::LOOKS {
                let near = stands(kind, look).iter().filter(|l| l.head).map(|l| (l.mid.distance(face) - l.half.max_element()).max(0.0)).fold(f32::MAX, f32::min);
                assert!(near < wide, "the head of {kind:?} is {near} from where it should be");
            }
        }
    }

    #[test]
    fn a_shot_in_the_face_is_one_and_one_in_the_belly_is_not() {
        // How high the face and the belly of each are drawn.
        for (kind, face, belly) in [(Kind::Angel, 1.04, 0.5), (Kind::Owl, 0.77, 0.32), (Kind::Moth, 0.69, 0.35), (Kind::Magpie, 0.42, 0.27)] {
            let of = stands(kind, 0);
            let at = |y: f32| met(&of, kind.facts().tall, Vec3::new(0.0, y, -8.0), Vec3::Z).map(|m| m.1);
            assert_eq!(at(face), Some(true), "{kind:?}");
            if kind != Kind::Magpie { assert_eq!(at(belly), Some(false), "{kind:?}") }
        }
    }

    #[test]
    fn the_blade_of_a_plough_is_no_head() {
        let of = stands(Kind::Plough, 0);
        for x in [-0.7, 0.0, 0.7] {
            let m = (0..12).filter_map(|i| met(&of, 1.8, Vec3::new(x, 0.75 + 0.03 * i as f32, -9.0), Vec3::Z)).next().expect("it is in the way");
            assert!(!m.1, "at {x}");
        }
        assert!(of.iter().any(|l| l.head));
    }

    #[test]
    fn the_air_round_what_is_carried_is_air() {
        // Beside the pole of the horse, over its back.
        let horse = stands(Kind::Carousel, 0);
        let top = horse.iter().map(|l| l.mid.y + l.half.y).fold(f32::MIN, f32::max);
        for z in [-0.3, 0.4] { assert!(met(&horse, 1.55, Vec3::new(-6.0, top - 0.35, z), Vec3::X).is_none(), "at {z}") }
    }

    #[test]
    fn small_ones_are_fair_to_shoot() {
        // A hand's breadth beside a tick will do, and a little more from afar; but not half a metre.
        let tick = stands(Kind::Tick, 0);
        let hit = |x: f32, far: f32| met(&tick, 0.4, Vec3::new(x, 0.2, -far), Vec3::Z).is_some();
        for far in [3.0, 12.0, 30.0] { assert!(hit(0.0, far) && hit(0.3, far) && hit(-0.3, far) && !hit(0.62, far), "at {far}") }
    }

    /// How far a line that comes from the north passes from what is drawn of a piece, seen from there; less
    /// than nought if it goes through.
    fn passes(l: &Limb, x: f32, y: f32) -> f32 {
        let corners: Vec<Vec3> = (0..8).map(|i| l.mid + l.turn * (l.half * Vec3::new(if i & 1 == 0 { 1.0 } else { -1.0 }, if i & 2 == 0 { 1.0 } else { -1.0 }, if i & 4 == 0 { 1.0 } else { -1.0 }))).collect();
        (0..48).map(|i| {
            let (s, c) = (i as f32 * std::f32::consts::TAU / 48.0).sin_cos();
            x * c + y * s - corners.iter().map(|p| p.x * c + p.y * s).fold(f32::MIN, f32::max)
        }).fold(f32::MIN, f32::max)
    }

    #[test]
    fn what_is_seen_is_hit_and_a_hands_width_beside_it_is_not() {
        const HAND: f32 = 0.10;
        for kind in Kind::ALL {
            let tall = kind.facts().tall;
            // What is small gives a little more, so that it is fair.
            let beside = if tall < SMALL { GIVES_SMALL + GIVES_AFAR + 0.02 } else { HAND };
            for look in 0..crate::data::bodies::LOOKS {
                let of = stands(kind, look);
                assert!(!of.is_empty(), "{kind:?} has nothing to hit");
                let (lo, hi) = of.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), l| (lo.min(l.mid - l.half.length()), hi.max(l.mid + l.half.length())));
                for l in &of { assert!(met(&of, tall, Vec3::new(l.mid.x, l.mid.y, lo.z - 5.0), Vec3::Z).is_some(), "{kind:?}: nothing at {}", l.mid) }
                for i in 0..900 {
                    let (u, v) = ((i % 30) as f32 / 29.0, (i / 30) as f32 / 29.0);
                    let (x, y) = (lo.x - 0.3 + (hi.x - lo.x + 0.6) * u, lo.y - 0.3 + (hi.y - lo.y + 0.6) * v);
                    let near = of.iter().map(|l| passes(l, x, y)).fold(f32::MAX, f32::min);
                    let hit = met(&of, tall, Vec3::new(x, y, lo.z - 5.0), Vec3::Z).is_some();
                    assert!(!hit || near < beside, "{kind:?} is hit {near} beside what is seen, at {x} {y}");
                    // (Well inside: at a corner the measure is a little off.)
                    let through = of.iter().any(|l| l.shape == Shape::Cube && passes(l, x, y) < -0.01 - 0.02 * l.half.max_element());
                    assert!(hit || !through, "{kind:?} is not hit at {x} {y}, where it is seen");
                }
            }
        }
    }
}
