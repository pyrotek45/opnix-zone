//! The inside of everything that is driven: where people sit in it and put their hands and feet, what
//! opens on it and how. The rules, the pictures and the bodies all go by these numbers, so that a door
//! is where it is drawn and whoever sits, sits on something. All places are the car's own: right, up and
//! back from the middle of it on the ground.

use crate::sim::chunk::CarKind;
use glam::{Quat, Vec3};
use std::f32::consts::PI;

/// Seats one can change between from inside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space { Front, Rear, Bed, Saddle }

impl Space {
    /// There is a roof over it.
    pub fn is_closed(self) -> bool { matches!(self, Space::Front | Space::Rear) }
}

/// Where somebody sits.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    /// Where the hips turn: a little over the cushion.
    pub hips: Vec3,
    /// Radians the seat is turned from looking ahead, to the left.
    pub faces: f32,
    /// Radians the back of it leans back.
    pub leans: f32,
    /// Metres over the road of what the feet stand on.
    pub floor: f32,
    /// Half as far as the feet are apart, and how far ahead of the hips they stand.
    pub apart: f32,
    pub ahead: f32,
    pub space: Space,
}

/// Metres from where the hips turn down to the cushion that bears them.
pub const CUSHION: f32 = 0.095;
/// How much of that a saddle takes between the legs.
pub const SADDLE: f32 = 0.05;

/// The way something opens.
#[derive(Clone, Copy, Debug)]
pub enum Hinge {
    /// Round a line through `at`, along `axis`, by so many radians when it is wide open.
    Turns { at: Vec3, axis: Vec3, by: f32 },
    /// First off its rail and then along it.
    Slides { off: Vec3, along: Vec3 },
    /// It does not: one climbs over it.
    Stays,
}

impl Hinge {
    /// Where what hangs on it is, open so far (0 to 1): a point of it goes to `turn * p + by`.
    pub fn opened(&self, k: f32) -> (Vec3, Quat) {
        match *self {
            Hinge::Turns { at, axis, by } => { let q = Quat::from_axis_angle(axis, by * k); (at - q * at, q) }
            Hinge::Slides { off, along } => (off * (k * OFF_THE_RAIL).min(1.0) + along * ((k * OFF_THE_RAIL - 1.0) / (OFF_THE_RAIL - 1.0)).max(0.0), Quat::IDENTITY),
            Hinge::Stays => (Vec3::ZERO, Quat::IDENTITY),
        }
    }
}
/// A sliding door is out of its frame after one part in so many of its way.
const OFF_THE_RAIL: f32 = 6.0;

/// What one gets in by: it belongs to one seat, and to no other.
#[derive(Clone, Copy, Debug)]
pub struct Door {
    pub seat: u8,
    /// The box of it when it is shut.
    pub mid: Vec3,
    pub half: Vec3,
    pub hinge: Hinge,
    /// It leads under a roof. Otherwise it is the side one climbs over, or a saddle.
    pub inside: bool,
}

/// What else can be opened on one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Part { Bonnet, Back, Cap }

/// A lid: some have two leaves.
#[derive(Clone, Copy, Debug)]
pub struct Panel { pub part: Part, pub mid: Vec3, pub half: Vec3, pub hinge: Hinge }

/// What one steers with: where its middle is, how far it leans to whoever holds it, half as wide as it is,
/// and radians it turns at most.
#[derive(Clone, Copy, Debug)]
pub struct Wheel { pub mid: Vec3, pub leans: f32, pub round: f32, pub turns: f32 }

/// Everything about one.
pub struct Cabin {
    pub places: &'static [Place],
    pub doors: &'static [Door],
    pub panels: &'static [Panel],
    pub wheel: Wheel,
    /// Metres over the road of what is under the roof, where there is one.
    pub roof: f32,
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 { Vec3::new(x, y, z) }
const fn place(space: Space, hips: Vec3, floor: f32, ahead: f32) -> Place {
    Place { hips, faces: 0.0, leans: 0.17, floor, apart: 0.11, ahead, space }
}
/// On a bench along the side, looking inward.
const fn bench(x: f32, y: f32, z: f32, floor: f32) -> Place {
    Place { hips: v(x, y, z), faces: if x < 0.0 { -std::f32::consts::FRAC_PI_2 } else { std::f32::consts::FRAC_PI_2 }, leans: 0.06, floor, apart: 0.12, ahead: 0.44, space: Space::Bed }
}
const fn side(x: f32) -> f32 { if x < 0.0 { -1.0 } else { 1.0 } }
/// A door hung at its front edge.
const fn hung(seat: u8, x: f32, low: f32, high: f32, front: f32, back: f32) -> Door {
    Door { seat, mid: v(x, (low + high) / 2.0, (front + back) / 2.0), half: v(0.035, (high - low) / 2.0, (back - front) / 2.0), hinge: Hinge::Turns { at: v(x, 0.0, front), axis: Vec3::Y, by: 1.2 * side(x) }, inside: true }
}
/// One that goes back along the side.
const fn slid(seat: u8, x: f32, low: f32, high: f32, front: f32, back: f32) -> Door {
    Door { seat, mid: v(x, (low + high) / 2.0, (front + back) / 2.0), half: v(0.035, (high - low) / 2.0, (back - front) / 2.0), hinge: Hinge::Slides { off: v(0.085 * side(x), 0.0, 0.0), along: v(0.0, 0.0, back - front) }, inside: true }
}
/// The side of a bed behind a seat.
const fn climbed(seat: u8, x: f32, low: f32, high: f32, z: f32) -> Door {
    Door { seat, mid: v(x, (low + high) / 2.0, z), half: v(0.05, (high - low) / 2.0, 0.42), hinge: Hinge::Stays, inside: false }
}
const fn lid(part: Part, mid: Vec3, half: Vec3, at: Vec3, axis: Vec3, by: f32) -> Panel {
    Panel { part, mid, half, hinge: Hinge::Turns { at, axis, by } }
}

static HATCH: Cabin = Cabin {
    places: &[place(Space::Front, v(-0.385, 0.575, -0.10), 0.26, 0.74), place(Space::Front, v(0.385, 0.575, -0.10), 0.26, 0.70), place(Space::Rear, v(-0.385, 0.62, 0.84), 0.26, 0.40), place(Space::Rear, v(0.385, 0.62, 0.84), 0.26, 0.40)],
    doors: &[hung(0, -0.825, 0.24, 1.62, -0.74, 0.25), hung(1, 0.825, 0.24, 1.62, -0.74, 0.25), hung(2, -0.825, 0.24, 1.62, 0.28, 1.12), hung(3, 0.825, 0.24, 1.62, 0.28, 1.12)],
    panels: &[
        lid(Part::Bonnet, v(0.0, 0.97, -1.51), v(0.76, 0.03, 0.40), v(0.0, 0.98, -1.12), Vec3::X, 0.95),
        lid(Part::Back, v(0.0, 1.12, 1.93), v(0.74, 0.52, 0.04), v(0.0, 1.64, 1.90), Vec3::X, -1.5),
        lid(Part::Cap, v(0.862, 0.82, 1.42), v(0.02, 0.085, 0.085), v(0.862, 0.82, 1.335), Vec3::Y, 1.9),
    ],
    wheel: Wheel { mid: v(-0.385, 1.05, -0.485), leans: 0.45, round: 0.18, turns: 1.25 },
    roof: 1.66,
};
static PICKUP: Cabin = Cabin {
    places: &[place(Space::Front, v(-0.43, 0.895, -0.42), 0.53, 0.72), place(Space::Front, v(0.43, 0.895, -0.42), 0.53, 0.68), bench(-0.665, 1.155, 0.72, 0.74), bench(0.665, 1.155, 1.28, 0.74)],
    doors: &[hung(0, -0.94, 0.48, 1.93, -1.06, -0.08), hung(1, 0.94, 0.48, 1.93, -1.06, -0.08), climbed(2, -0.94, 0.66, 1.25, 0.72), climbed(3, 0.94, 0.66, 1.25, 1.28)],
    panels: &[
        lid(Part::Bonnet, v(0.0, 1.17, -1.83), v(0.84, 0.03, 0.56), v(0.0, 1.18, -1.28), Vec3::X, 0.95),
        lid(Part::Back, v(0.0, 0.99, 2.41), v(0.88, 0.25, 0.035), v(0.0, 0.74, 2.41), Vec3::X, 1.5),
        lid(Part::Cap, v(0.985, 1.0, 0.36), v(0.02, 0.085, 0.085), v(0.985, 1.0, 0.275), Vec3::Y, 1.9),
    ],
    wheel: Wheel { mid: v(-0.43, 1.375, -0.805), leans: 0.45, round: 0.18, turns: 1.25 },
    roof: 1.99,
};
static VAN: Cabin = Cabin {
    places: &[place(Space::Front, v(-0.47, 0.955, -1.0), 0.52, 0.66), place(Space::Front, v(0.47, 0.955, -1.0), 0.52, 0.62), place(Space::Rear, v(-0.50, 0.93, 0.36), 0.52, 0.44), place(Space::Rear, v(0.50, 0.93, 0.36), 0.52, 0.44)],
    doors: &[hung(0, -0.965, 0.48, 2.10, -1.60, -0.66), hung(1, 0.965, 0.48, 2.10, -1.60, -0.66), slid(2, -0.965, 0.48, 2.06, -0.26, 0.80), slid(3, 0.965, 0.48, 2.06, -0.26, 0.80)],
    panels: &[
        lid(Part::Bonnet, v(0.0, 1.24, -2.25), v(0.80, 0.03, 0.26), v(0.0, 1.27, -2.0), Vec3::X, 1.0),
        lid(Part::Back, v(-0.485, 1.30, 2.51), v(0.475, 0.80, 0.035), v(-0.96, 0.0, 2.51), Vec3::Y, -1.9),
        lid(Part::Back, v(0.485, 1.30, 2.51), v(0.475, 0.80, 0.035), v(0.96, 0.0, 2.51), Vec3::Y, 1.9),
        lid(Part::Cap, v(1.005, 0.86, -0.46), v(0.02, 0.085, 0.085), v(1.005, 0.86, -0.545), Vec3::Y, 1.9),
    ],
    wheel: Wheel { mid: v(-0.47, 1.435, -1.375), leans: 0.55, round: 0.19, turns: 1.25 },
    roof: 2.12,
};
static TRUCK: Cabin = Cabin {
    places: &[place(Space::Front, v(-0.55, 1.345, -1.55), 0.96, 0.70), place(Space::Front, v(0.55, 1.345, -1.55), 0.96, 0.66), bench(-0.86, 1.45, 0.30, 1.02), bench(0.86, 1.45, 0.60, 1.02)],
    doors: &[hung(0, -1.085, 0.93, 2.42, -2.28, -1.20), hung(1, 1.085, 0.93, 2.42, -2.28, -1.20), climbed(2, -1.15, 0.94, 1.55, 0.30), climbed(3, 1.15, 0.94, 1.55, 0.60)],
    panels: &[
        lid(Part::Bonnet, v(0.0, 1.64, -3.08), v(0.60, 0.03, 0.52), v(0.0, 1.66, -2.57), Vec3::X, 0.9),
        lid(Part::Back, v(0.0, 1.29, 3.63), v(1.08, 0.27, 0.04), v(0.0, 1.02, 3.63), Vec3::X, 1.5),
        lid(Part::Cap, v(1.10, 0.86, -0.42), v(0.07, 0.03, 0.07), v(1.10, 0.86, -0.49), Vec3::X, -1.9),
    ],
    wheel: Wheel { mid: v(-0.55, 1.825, -1.925), leans: 0.55, round: 0.19, turns: 1.25 },
    roof: 2.45,
};
/// From where to where the box and the bags reach that hang behind on a bike, under the lid of [`Part::Back`].
pub const BAGS: [Vec3; 2] = [v(-0.18, 0.58, 0.86), v(0.18, 1.0, 1.08)];
static BIKE: Cabin = Cabin {
    places: &[
        Place { hips: v(0.0, 0.93, 0.20), faces: 0.0, leans: -0.35, floor: 0.36, apart: 0.21, ahead: 0.08, space: Space::Saddle },
        Place { hips: v(0.0, 0.98, 0.66), faces: 0.0, leans: -0.10, floor: 0.44, apart: 0.25, ahead: 0.16, space: Space::Saddle },
    ],
    doors: &[
        Door { seat: 0, mid: v(0.0, 0.835, 0.19), half: v(0.105, 0.075, 0.24), hinge: Hinge::Stays, inside: false },
        Door { seat: 1, mid: v(0.0, 0.885, 0.65), half: v(0.115, 0.075, 0.20), hinge: Hinge::Stays, inside: false },
    ],
    panels: &[
        Panel { part: Part::Bonnet, mid: v(0.0, 0.50, 0.0), half: v(0.15, 0.17, 0.22), hinge: Hinge::Stays },
        lid(Part::Back, v(0.0, 1.03, 0.98), v(0.17, 0.03, 0.10), v(0.0, 1.03, 1.08), Vec3::X, -1.4),
        lid(Part::Cap, v(0.0, 0.995, -0.16), v(0.05, 0.02, 0.05), v(0.0, 0.995, -0.21), Vec3::X, -1.9),
    ],
    // The middle of its bars, and half as wide as they are to the middle of the grips.
    wheel: Wheel { mid: v(0.0, 1.395, -0.55), leans: 0.0, round: 0.34, turns: 0.32 },
    roof: f32::MAX,
};

/// Radians round at which somebody at a window has come as far as straight behind the car, and a little past it.
const STRAIGHT_BACK: f32 = PI + 0.12;
/// Radians aside from straight ahead at which somebody in front begins to lean out, before the pillar of the windscreen is in
/// the way, and how many more it takes until they are all the way out.
const LEANS_FROM: f32 = 0.20;
const LEANS_WITHIN: f32 = 0.22;

impl CarKind {
    pub const ALL: [CarKind; 5] = [CarKind::Hatch, CarKind::Pickup, CarKind::Van, CarKind::Truck, CarKind::Bike];
    /// Where everybody and everything in it is.
    pub fn cabin(self) -> &'static Cabin {
        match self { CarKind::Hatch => &HATCH, CarKind::Pickup => &PICKUP, CarKind::Van => &VAN, CarKind::Truck => &TRUCK, CarKind::Bike => &BIKE }
    }
    /// What one gets into it by, one for each seat, in their order.
    pub fn doors(self) -> &'static [Door] { self.cabin().doors }
    /// What else opens on it.
    pub fn panels(self) -> &'static [Panel] { self.cabin().panels }
    /// Where somebody sits; the driver's place for a seat it has not got.
    pub fn place(self, seat: u8) -> &'static Place { let p = self.cabin().places; p.get(usize::from(seat)).unwrap_or(&p[0]) }
}

// ---- In and out ----

/// The way somebody goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Way {
    /// By the door of this seat: their own, or that of the one beside them if their own is blocked.
    Door(u8),
    /// From this seat over to theirs.
    Across(u8),
}

/// Somebody on their way into a seat or out of it. All that is seen of it follows from this alone, on every
/// machine: how they move, and how far the door is open.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Board {
    /// From 0, where they stand outside, to 1, where they sit.
    pub k: f32,
    pub out: bool,
    pub way: Way,
    /// Where they stand or stood, and the way they look there, as the car sees it.
    pub spot: Vec3,
    pub yaw: f32,
}

/// Seconds it takes to get in by a door, on a saddle, over the side of a bed, and to the seat beside.
const TURNS_TO: f32 = 0.20;
const BY_DOOR: f32 = 0.78;
const ASTRIDE: f32 = 0.70;
const OVER_THE_SIDE: f32 = 1.15;
const HIGH_OR_SLIDES: f32 = 0.92;
const BESIDE: f32 = 1.0;
/// Metres a second somebody takes the last steps to the door with.
const STEPS_UP: f32 = 4.5;
/// Metres from a seat's door up to which somebody walks to it; from farther off they are simply there.
const WALKS_UP: f32 = 3.5;
/// The parts of the way in at which a door begins to open, is wide open, begins to shut and is shut.
const OPENS: [f32; 4] = [0.09, 0.30, 0.80, 0.985];

fn eased(k: f32) -> f32 { let k = k.clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) }

impl Board {
    /// Somebody who stands there gets in.
    pub fn into(kind: CarKind, seat: u8, spot: Vec3, yaw: f32) -> Self {
        let to = kind.stands(seat, spot.x);
        let near = spot.distance(to) < WALKS_UP && (kind == CarKind::Bike || spot.x * to.x > 0.0);
        Self { k: 0.0, out: false, way: Way::Door(seat), spot: if near { spot } else { to }, yaw }
    }
    /// The part of the way that is only steps up to the door, and how long all of it takes.
    pub fn takes(&self, kind: CarKind) -> (f32, f32) {
        let Way::Door(door) = self.way else { return (0.0, BESIDE) };
        // Whatever is said, it is one there is.
        let door = door.min(kind.doors().len() as u8 - 1);
        // Even right before it one turns to it first.
        let walks = (self.spot.with_y(0.0).distance(kind.stands(door, self.spot.x)) / STEPS_UP).max(TURNS_TO);
        let long = match kind.place(door).space { Space::Bed => OVER_THE_SIDE, Space::Saddle => ASTRIDE, _ if kind == CarKind::Truck || matches!(kind.doors()[usize::from(door)].hinge, Hinge::Slides { .. }) => HIGH_OR_SLIDES, _ => BY_DOOR };
        (walks / (walks + long), walks + long)
    }
    /// So many seconds further. Returns whether that is all of it.
    pub fn goes(&mut self, kind: CarKind, dt: f32) -> bool {
        let by = dt / self.takes(kind).1;
        self.k = (self.k + if self.out { -by } else { by }).clamp(0.0, 1.0);
        self.k == if self.out { 0.0 } else { 1.0 }
    }
    /// How far into the way through the door itself they are.
    pub fn through(&self, kind: CarKind) -> f32 { let walks = self.takes(kind).0; ((self.k - walks) / (1.0 - walks)).clamp(0.0, 1.0) }
    /// How far they have opened the door of that seat.
    pub fn opens(&self, kind: CarKind, door: u8) -> f32 {
        if self.way != Way::Door(door) || !kind.doors().get(usize::from(door)).is_some_and(|d| d.inside) { return 0.0 }
        Self::open_at(self.through(kind))
    }
    /// How far a door is open to whoever is so far through it.
    pub fn open_at(k: f32) -> f32 {
        let o = OPENS;
        eased((k - o[0]) / (o[1] - o[0])) * eased((o[3] - k) / (o[3] - o[2]))
    }
}

impl CarKind {
    /// Where one stands to get in by that seat's door, on the ground beside it. `side` tells which side of a
    /// bike.
    pub fn stands(self, door: u8, side: f32) -> Vec3 {
        let Some(d) = self.doors().get(usize::from(door)) else { return Vec3::X };
        let p = self.place(door);
        let out = d.mid.x.signum();
        match p.space {
            Space::Saddle => v(if side > 0.0 { 0.52 } else { -0.52 }, 0.0, p.hips.z + if door == 0 { -0.22 } else { 0.12 }),
            Space::Bed => v(d.mid.x + out * 0.50, 0.0, p.hips.z),
            // Clear of the door as it swings, or of the one that slides.
            _ => v(d.mid.x + out * 0.54, 0.0, if matches!(d.hinge, Hinge::Slides { .. }) { p.hips.z - 0.28 } else { d.mid.z + d.half.z + 0.34 }),
        }
    }
    /// How far to either side of straight ahead (to the left is more) somebody there can hold a gun without
    /// holding it into somebody else or the wall behind.
    pub fn field(self, seat: u8) -> (f32, f32) {
        let p = self.place(seat);
        let right = match p.space { Space::Front => (-STRAIGHT_BACK, 0.12), Space::Rear => (-STRAIGHT_BACK, -0.25), Space::Bed | Space::Saddle => (-PI, PI) };
        if p.hips.x < 0.0 { (-right.1, -right.0) } else { right }
    }
    /// How far somebody there leans out of their window to hold a gun that way, from 0 to 1: past the pillar of the windscreen,
    /// and as far round as straight behind the car. Nobody does where there is no window.
    pub fn leans_out(self, seat: u8, way: f32) -> f32 {
        let p = self.place(seat);
        if !p.space.is_closed() { return 0.0 }
        // To the side their window is on.
        let out = way * -p.hips.x.signum();
        let from = if p.space == Space::Front { LEANS_FROM } else { 0.0 };
        eased((out - from) / LEANS_WITHIN)
    }
    /// Whether somebody there can hold a gun that way: within their field.
    pub fn may_hold(self, seat: u8, way: f32) -> bool {
        let (least, most) = self.field(seat);
        (least..=most).contains(&way)
    }
    /// Those who sit beside, in the same space.
    pub fn beside(self, seat: u8) -> impl Iterator<Item = u8> {
        let space = self.place(seat).space;
        (0..self.cabin().places.len() as u8).filter(move |n| *n != seat && self.place(*n).space == space)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_seat_has_its_own_door_on_its_own_side() {
        for kind in CarKind::ALL {
            let c = kind.cabin();
            assert_eq!(c.places.len(), kind.facts().seats.len());
            assert_eq!(c.doors.len(), c.places.len());
            for (n, (d, p)) in c.doors.iter().zip(c.places).enumerate() {
                assert_eq!(usize::from(d.seat), n);
                assert!(kind == CarKind::Bike || d.mid.x * p.hips.x > 0.0);
                assert!((d.mid.z - p.hips.z).abs() < d.half.z + 0.1, "{kind:?} {n}");
            }
        }
    }

    #[test]
    fn what_is_shut_is_in_its_frame_and_what_is_open_is_out_of_it() {
        for kind in CarKind::ALL {
            for (mid, half, hinge) in kind.doors().iter().map(|d| (d.mid, d.half, d.hinge)).chain(kind.panels().iter().map(|p| (p.mid, p.half, p.hinge))) {
                let at = |k: f32| { let (by, q) = hinge.opened(k); q * mid + by };
                assert!(at(0.0).distance(mid) < 1e-5);
                // Measured across the hinge: along it nothing moves.
                let across = if let Hinge::Turns { axis, .. } = hinge { half * (Vec3::ONE - axis.abs()) } else { half };
                if !matches!(hinge, Hinge::Stays) { assert!(at(1.0).distance(mid) > across.max_element() * 0.8, "{kind:?} {mid}") }
                // A door goes outward, never in on those who sit there.
                let on_a_side = match hinge { Hinge::Turns { axis, .. } => axis.y != 0.0, Hinge::Slides { .. } => true, Hinge::Stays => false };
                if on_a_side { assert!(at(0.4).x.abs() > mid.x.abs() + 0.01, "{kind:?} {mid}") }
            }
        }
    }
}
