//! How each of them ends, as it is seen: thrown by the blow that did it, limp or in pieces or drawn
//! into itself, heard where it lands; and then, where it lies, gone to embers from the ends inward.

use super::{actors::{Bits, Shines}, scene::{Lamp, v3}};
use crate::{
    data::{foes::Kind, lords},
    sim::{foe::{Foe, LIES, State, WEARS}, map::{CELL, Floor}},
    sound::cues::{Stuff, stuff},
};
use bevy::prelude::*;
use oz_core::body::Body;
use oz_engine::skeleton::{Fallen, Manner, Puppet, Thud};

/// Metres a second that the last blow gives somebody of ordinary weight, and what comes apart.
const THROWN: f32 = 6.4;
const STREWN: f32 = 2.9;
/// A blow is hardly ever straight ahead: how far to the side of that it may throw, in radians, at
/// least and at most.
const ASIDE: (f32, f32) = (0.45, 1.15);
/// What was in a guardian throws it farther than any blow.
const BURSTS: f32 = 6.5;
/// Seconds for which the light that was in a guardian is seen after it.
const SHONE: f32 = 1.4;
/// How dark it is when it begins to go, and when it is nearly gone: by how much of it is worn.
pub const CHARS: [(f32, f32); 3] = [(0.02, 0.62), (0.22, 0.34), (0.50, 0.14)];

/// What came down, for whoever makes the noise of it.
pub struct Landed {
    pub at: Vec3,
    /// Metres a second.
    pub hard: f32,
    pub stuff: Stuff,
}

/// How something of this kind ends. The crawling fold up first; see [`super::manner`].
pub fn manner(kind: Kind) -> Manner {
    if kind.is_lord() {
        return Manner::Apart;
    }
    match (stuff(kind), kind.facts().body) {
        (Stuff::Bone | Stuff::Metal | Stuff::Stone | Stuff::Straw, _) | (_, Body::Chest) => Manner::Apart,
        (Stuff::Nothing, _) | (_, Body::Wisp | Body::Hole) => Manner::Drawn,
        (_, Body::Crab) => Manner::Still,
        _ => Manner::Limp,
    }
}

/// Seconds for which a body is still moved by its own joints after it has ended.
fn its_own(foe: &Foe) -> f32 {
    if foe.kind.is_lord() {
        lords::BURST
    } else if manner(foe.kind) == Manner::Still {
        LIES * 0.8
    } else {
        0.0
    }
}

/// How long it has been over with it, if it is and its joints are no longer its own.
pub fn over(foe: &Foe) -> Option<f32> {
    let State::Dead { t } = foe.state else { return None };
    (t >= its_own(foe)).then(|| t - if foe.kind.is_lord() { lords::BURST } else { 0.0 })
}

/// How much of it has gone to embers.
fn worn(t: f32) -> f32 {
    ((t - LIES) / WEARS).clamp(0.0, 1.0)
}

/// How dark it is by now: a place in [`CHARS`], counted from one.
pub fn charred(t: f32) -> usize {
    CHARS.iter().filter(|c| worn(t) > c.0).count()
}

/// The first moment of it. `pace` is how it was moving and `from` where the blow came from.
pub fn begin(foe: &Foe, doll: &Puppet, yaw: f32, pace: Vec2, from: Vec2, size: f32) -> Fallen {
    let manner = manner(foe.kind);
    let lord = foe.kind.is_lord();
    let hard = if lord { BURSTS } else if manner == Manner::Apart { STREWN } else { THROWN / foe.weight().max(0.6).sqrt() };
    let way = (foe.at - from).normalize_or(-crate::sim::map::ahead(yaw));
    let side = oz_core::noise::hash3(foe.id as i32, 7, 23) * 2.0 - 1.0;
    let way = Vec2::from_angle(side.signum() * (ASIDE.0 + (ASIDE.1 - ASIDE.0) * side.abs())).rotate(way);
    let back = Quat::from_rotation_y(-yaw);
    let blow = back * (v3(way, 0.0) * hard + Vec3::Y * if manner == Manner::Apart { 1.6 } else { 1.0 });
    let blow = if lord { Vec3::Y * hard } else { blow };
    Fallen::new(doll, manner, back * v3(pace, 0.0), blow, foe.aloft(), size, foe.id)
}

/// The colour of what the edges of something give off as it goes.
fn ash(of: Stuff) -> [f32; 3] {
    match of {
        Stuff::Nothing => [0.10, 0.04, 0.20],
        Stuff::Bone => [0.55, 0.95, 0.80],
        Stuff::Stone => [0.75, 0.80, 1.0],
        Stuff::Metal => [1.0, 0.72, 0.28],
        _ => [1.0, 0.42, 0.10],
    }
}

/// One frame of it: everything but where the joints go.
pub struct Going<'a> {
    pub foe: &'a Foe,
    pub floor: &'a Floor,
    pub at: Vec2,
    pub yaw: f32,
    pub size: f32,
    pub t: f32,
    pub now: f32,
    pub dt: f32,
}

/// Goes on with it, and puts its joints where they have come to.
pub fn go(g: &Going, it: &mut Fallen, doll: &Puppet, bits: &mut Bits, shines: &mut Shines, put: impl FnMut(Entity, Transform)) {
    let turn = Quat::from_rotation_y(g.yaw);
    let world = |p: Vec3| v3(g.at, g.foe.aloft()) + turn * p * g.size;
    let open = |p: Vec3| {
        let w = world(p);
        let at = Vec2::new(w.x, w.z);
        // What stands on something that is no floor stays where it is.
        at.distance(g.at) < CELL * 0.4 || g.floor.tile_at(at).walks()
    };
    let what = stuff(g.foe.kind);
    let mut thuds: Vec<Thud> = Vec::new();
    it.go(g.dt, open, &mut thuds);
    for (p, hard) in thuds {
        let p = world(p);
        bits.dust_ring(p, hard, g.foe.wide());
        bits.landed.push(Landed { at: p, hard, stuff: what });
    }
    if let Some(e) = lords::entrance(g.foe.kind).filter(|_| g.t < SHONE) {
        // What got out of it lights its pieces on their way down.
        shines.0.push(Lamp { at: world(it.middle()) + Vec3::Y * 0.6, color: e.light, power: 4.0 * (1.0 - g.t / SHONE), reach: 24.0 });
    }
    let worn = worn(g.t);
    let mut edges = Vec::new();
    it.put(doll, worn, &mut edges, put);
    let color = ash(what);
    for (n, e) in edges.iter().enumerate() {
        bits.cinder(world(*e), color, what == Stuff::Nothing, g.now, n);
    }
    if !edges.is_empty() && what != Stuff::Nothing {
        let k = (worn * std::f32::consts::PI).sin();
        shines.0.push(Lamp { at: world(it.middle()) + Vec3::Y * 0.35, color, power: 0.26 * k, reach: 4.0 });
    }
}
