//! The halls of the guardians: how high they are, what hangs in them, the sign on the floor, the
//! bowls that take fire one after another; and what burns about the guardian itself.

use super::{
    actors::{Bit, Bits, Shines, ticks},
    scene::{Lamp, Shaper, v3},
};
use crate::{
    data::lords::{self, Entrance},
    sim::{
        Game,
        foe::{Act, Foe, State},
        map::{CELL, Floor, Prop, Tile, toward},
    },
};
use bevy::prelude::*;
use oz_core::{
    model::{BlockModel, Paint as P},
    noise::{hash3, smooth, value3},
};
use std::f32::consts::TAU;

/// Metres the middle of a hall is higher than the rest of the floor.
pub const DOME: f32 = 8.0;
/// Cells between the walls of a hall and where it goes up.
const LEDGE: i32 = 3;
/// How wide the sign on the floor is, in metres from its middle.
const SIGN: f32 = 7.2;
/// Metres from which a bowl that burns is worth drawing.
const BOWL_SEEN: f32 = 45.0;
/// The colour of a plain fire.
const FLAME: [f32; 3] = [1.0, 0.46, 0.14];

/// A moment, and who is looking.
pub struct Moment {
    pub now: f32,
    pub dt: f32,
    pub eye: Vec3,
}

/// Where the middle of the hall is, which way in is, and how many cells it is from the middle to
/// a wall.
fn plan(floor: &Floor) -> Option<(IVec2, IVec2, i32)> {
    let (middle, gate) = floor.hall?;
    let middle = Floor::cell(middle);
    let half = (gate - middle).abs().max_element() - 1;
    Some((middle, gate, half))
}

/// How much higher it is over this cell than over the rest.
pub fn dome(floor: &Floor, c: IVec2) -> f32 {
    plan(floor).map_or(0.0, |(middle, _, half)| if (c - middle).abs().max_element() <= half - LEDGE { DOME } else { 0.0 })
}

/// What hangs in it and stands along it: cloth from the pillars, ribs under the vault, and a ring
/// of iron on chains that nobody has lit candles on for a long time.
pub(super) fn dress(s: &mut Shaper, floor: &Floor, high: f32, vaulted: bool) {
    let Some((middle, gate, half)) = plan(floor) else { return };
    let m = BlockModel::new;
    let centre = Floor::middle(middle);
    let into = (centre - Floor::middle(gate)).normalize_or(Vec2::Y);
    let into = if into.x.abs() > into.y.abs() { Vec2::new(into.x.signum(), 0.0) } else { Vec2::new(0.0, into.y.signum()) };
    for c in (-half..=half).flat_map(|y| (-half..=half).map(move |x| middle + IVec2::new(x, y))).filter(|c| floor.tile(*c) == Tile::Pillar) {
        // On the side that faces the way up to it.
        let at = Floor::middle(c);
        let across = (at - centre).dot(into.perp());
        let face = -into.perp() * across.signum();
        let turn = Quat::from_rotation_y(toward(-face));
        let r = |k: i32| hash3(c.x, c.y, 700 + k);
        let (top, long) = (high - 0.75, (high - 1.9).min(3.4 + r(1) * 0.5));
        let mut n = m().cylinder(P::Iron, [0.0, top, 0.0], [0.07, 1.5, 0.07]).rotated([0.0, 0.0, 90.0]);
        // Cloth, in strips, no two torn off at the same place.
        for i in 0..5 {
            let (x, torn) = (-0.48 + i as f32 * 0.24, long * (0.80 + 0.20 * r(10 + i)));
            let paint = if i == 2 { P::Gold } else { P::Carpet };
            n = n.cube(paint, [x, top - torn / 2.0, 0.02 * (i % 2) as f32], [0.235, torn, 0.025]);
        }
        n = n.cube(P::Gold, [0.0, top - 0.32, 0.03], [1.18, 0.07, 0.03]).shard(P::Gold, [0.0, top - long * 0.42, 0.05], [0.42, 0.62, 0.05]).shard(P::Dark, [0.0, top - long * 0.42, 0.08], [0.18, 0.30, 0.04]);
        s.model(&n, Transform::from_translation(v3(at + face * 0.66, 0.0)).with_rotation(turn));
    }
    if !vaulted {
        return;
    }
    let (top, wide) = (high + DOME, ((half - LEDGE) * 2 + 1) as f32 * CELL);
    let mut n = m();
    for i in -1..=1 {
        let x = i as f32 * wide / 3.0;
        n = n.cube(P::Slate, [x, top - 0.22, 0.0], [0.5, 0.44, wide]).cube(P::Slate, [0.0, top - 0.18, x], [wide, 0.36, 0.5]);
    }
    // The lip it goes up from.
    for (x, z, sx, sz) in [(0.0, 1.0, 1.0, 0.0), (0.0, -1.0, 1.0, 0.0), (1.0, 0.0, 0.0, 1.0), (-1.0, 0.0, 0.0, 1.0)] {
        let out = wide / 2.0;
        n = n.cube(P::Gold, [x * out, high + 0.05, z * out], [sx * wide + 0.3, 0.20, sz * wide + 0.3]).cube(P::Slate, [x * out, high + 0.30, z * out], [sx * wide + 0.5, 0.32, sz * wide + 0.5]);
    }
    let ring = high + 1.1;
    const ARMS: usize = 12;
    const ROUND: f32 = 3.0;
    let spot = |i: usize, r: f32| { let a = i as f32 / ARMS as f32 * TAU; [a.cos() * r, a.sin() * r] };
    for i in 0..ARMS {
        let ([x, z], [u, w]) = (spot(i, ROUND), spot(i + 1, ROUND));
        n = n.segment(P::Iron, [x, ring, z], [u, ring, w], 0.13).cylinder(P::Cream, [x, ring + 0.20, z], [0.10, 0.10 + hash3(i as i32, 3, 9) * 0.25, 0.10]);
        if i % 3 == 0 {
            n = n.segment(P::Iron, [x, ring, z], [0.0, top - 0.3, 0.0], 0.05);
        }
    }
    s.model(&n, Transform::from_translation(v3(centre, 0.0)));
}

/// The lamp that hangs out of sight at the top of the vault, in the colour of whoever lives here.
pub(super) fn high_lamp(floor: &Floor, high: f32, lord: Option<&Entrance>) -> Option<Lamp> {
    let (middle, _, _) = plan(floor)?;
    let color = lord.map_or([0.8, 0.8, 0.9], |e| e.light.map(|c| 0.25 + 0.75 * c));
    Some(Lamp { at: v3(Floor::middle(middle), high + DOME * 0.6), color, power: 3.2, reach: 28.0 })
}

/// A tongue of fire, or of light: broad at the foot, turned to whoever looks, never still.
#[allow(clippy::too_many_arguments)]
fn tongue(bits: &mut Bits, foot: Vec3, tall: f32, wide: f32, c: [f32; 3], a: f32, seed: f32, o: &Moment) {
    let way = Vec3::new(o.eye.x - foot.x, 0.0, o.eye.z - foot.z);
    let a = a * ((way.length() - 0.5) / 1.5).clamp(0.0, 1.0);
    let way = way.normalize_or(Vec3::Z);
    let side = way.cross(Vec3::Y);
    let sway = |k: f32| value3(Vec3::new(seed * 3.7, o.now * 2.6 - k * 1.8, seed)) * 0.55 * k * tall.min(2.0);
    let ink = |a: f32| [c[0], c[1], c[2], a];
    let at = |k: f32, w: f32| foot + Vec3::Y * tall * k + side * (sway(k) * 0.5 + w);
    let (low, mid) = (wide * 0.5, wide * 0.42);
    bits.quad([(at(0.0, -low), ink(a * 0.55)), (at(0.0, low), ink(a * 0.55)), (at(0.45, mid), ink(a)), (at(0.45, -mid), ink(a))]);
    bits.quad([(at(0.45, -mid), ink(a)), (at(0.45, mid), ink(a)), (at(1.0, 0.0), ink(0.0)), (at(1.0, 0.0), ink(0.0))]);
}

/// What burns about a guardian: a fire that does not touch it, stones that forget to lie on the
/// floor, and a pillar of light when there is most of it.
pub(super) fn burns(bits: &mut Bits, foe: &Foe, e: &Entrance, at: Vec2, k: f32, o: &Moment) {
    const TONGUES: i32 = 16;
    let (tall, wide) = (foe.tall(), foe.wide().clamp(0.6, 2.2));
    let shown = matches!(foe.state, State::Show { .. } | State::Feat { .. });
    for i in 0..TONGUES {
        let seed = i as f32 * 1.31 + foe.id as f32;
        let a = i as f32 / TONGUES as f32 * TAU + (o.now * 0.4 + seed).sin() * 0.2;
        let life = (o.now * (0.9 + 0.5 * hash3(i, 1, 81)) + hash3(i, 2, 81) * 7.0).fract();
        let grows = smooth(life * 3.0) * (1.0 - smooth((life - 0.55) / 0.45));
        let foot = v3(at + Vec2::from_angle(a) * wide * (0.9 + 0.15 * k), 0.05 + life * 0.5);
        let height = tall * (0.45 + 0.35 * hash3(i, 3, 81)) * (0.6 + 0.5 * k);
        tongue(bits, foot, height, wide * 0.55, e.light, 0.13 * k.min(2.0) * grows, seed, o);
    }
    if shown || foe.part == 2 {
        // Stones come up off the floor round it, and turn.
        for _ in 0..ticks(o.now, o.dt, 9.0 * k) {
            let n = (o.now * 97.0) as i32;
            let (a, r) = (hash3(n, 1, 82) * TAU, wide + 0.6 + hash3(n, 2, 82) * 2.4);
            let round = Vec2::from_angle(a);
            let grey = 0.10 + 0.14 * hash3(n, 3, 82);
            bits.push_air(Bit { at: v3(at + round * r, 0.05), pace: v3(round.perp() * 0.5, 0.5 + hash3(n, 4, 82)), life: 1.9, size: 0.05 + 0.11 * hash3(n, 5, 82), color: [grey, grey * 0.95, grey], fall: -0.35, ..Bit::default() });
        }
    }
    let pillar = match foe.state {
        State::Show { act: Act::Turn, t, .. } => {
            let breaks = lords::TURN_BREAKS;
            if t < breaks { smooth(t / breaks) * 0.55 } else { 1.0 - smooth((t - breaks) / 0.9) }
        }
        State::Show { act: Act::Entrance, t, long } => {
            let shout = long - lords::SHOUT;
            if t < shout { smooth((t / shout - 0.55) / 0.4) * 0.35 } else { 1.0 - smooth((t - shout) / 0.7) }
        }
        State::Dead { t } => smooth((t - 1.2) / (lords::BURST - 1.2)) * (1.0 - smooth((t - lords::BURST) / 1.2)),
        _ => 0.0,
    };
    if pillar > 0.01 {
        const TO: f32 = 14.0;
        bits.column(v3(at, 0.04), TO, wide * (1.2 + 2.2 * pillar), e.light, 0.42 * pillar, o.eye);
        bits.column(v3(at, 0.04), TO, wide * (0.4 + 0.9 * pillar), e.light.map(|c| 0.5 + 0.5 * c), 0.50 * pillar, o.eye);
    }
}

/// The sign on the floor of the hall, the light that falls on it, and the bowls.
pub(super) fn lit(bits: &mut Bits, shines: &mut Shines, game: &Game, now: f32, dt: f32, eye: Vec3) {
    let o = Moment { now, dt, eye };
    let Some((middle, _, _)) = plan(&game.floor) else { return bowls(bits, shines, game, FLAME, false, &o) };
    let lord = game.foes.iter().find(|f| f.kind.is_lord());
    let e = lord.and_then(|f| lords::entrance(f.kind));
    let light = e.map_or([0.9, 0.75, 0.5], |e| e.light);
    let (awake, last) = lord.map_or((false, false), |f| (f.awake() && f.alive(), f.part == 2));
    let at = v3(Floor::middle(middle), 0.03);
    if eye.distance(at) < BOWL_SEEN {
        let beat = 0.5 + 0.5 * (now * if last { 3.4 } else { 1.7 }).sin();
        let a = if awake { 0.34 + 0.20 * beat } else if lord.is_some() { 0.10 + 0.05 * beat } else { 0.05 };
        sign(bits, at, light, a, now * if awake { 0.12 } else { 0.03 });
        bits.column(at, super::scene::high(&game.floor) + 0.5, 3.6, light, if awake { 0.10 } else { 0.06 }, eye);
    }
    // In the last of the fight they burn in its colour.
    bowls(bits, shines, game, if last { light } else { FLAME }, last, &o);
}

/// What burns in the bowls somebody has lit: in a hall, or in a camp of the vigil.
fn bowls(bits: &mut Bits, shines: &mut Shines, game: &Game, c: [f32; 3], last: bool, o: &Moment) {
    let Moment { now, dt, eye } = *o;
    for (i, p) in game.floor.props.iter().enumerate().filter(|(_, p)| p.prop == Prop::Brazier && p.used) {
        let bowl = v3(p.at, 1.34);
        if eye.distance(bowl) > BOWL_SEEN {
            continue;
        }
        let seed = i as f32 * 2.3;
        for k in 0..5 {
            let spot = bowl + v3(Vec2::from_angle(k as f32 / 5.0 * TAU + seed) * if k == 0 { 0.0 } else { 0.20 }, 0.0);
            let leap = 0.75 + 0.35 * value3(Vec3::new(seed + k as f32, now * 3.1, 0.0));
            tongue(bits, spot, leap * if last { 1.7 } else { 1.15 }, 0.42, c, 0.60, seed + k as f32, o);
        }
        tongue(bits, bowl, 0.6, 0.30, c.map(|c| 0.6 + 0.4 * c), 0.9, seed + 9.0, o);
        let flick = 1.0 + 0.12 * (now * 11.0 + seed).sin() * (now * 7.3 + seed).sin();
        shines.0.push(Lamp { at: bowl + Vec3::Y * 0.5, color: c, power: if last { 1.5 } else { 0.95 } * flick, reach: 13.0 });
        for _ in 0..ticks(now + seed, dt, 5.0) {
            let r = |k: i32| hash3((now * 60.0) as i32, i as i32, k) - 0.5;
            bits.push_air(Bit { at: bowl + Vec3::new(r(1) * 0.4, 0.3, r(2) * 0.4), pace: Vec3::new(r(3) * 0.5, 1.3 + r(4), r(5) * 0.5), life: 1.1, size: 0.035, color: c, fall: -0.7, ..Bit::default() });
        }
    }
}

/// Two rings, a star of nine points between them, and a mark at each point.
fn sign(bits: &mut Bits, at: Vec3, c: [f32; 3], a: f32, turn: f32) {
    const POINTS: usize = 9;
    /// Each point is joined to the one this many on.
    const ON: usize = 4;
    const LINE: f32 = 0.05;
    let ink = [c[0], c[1], c[2], a];
    for (r, thick) in [(SIGN, 0.10), (SIGN - 0.35, 0.04), (SIGN * 0.42, 0.05)] {
        bits.ring(at, r, thick, c, a);
    }
    let point = |i: usize, r: f32| Vec2::from_angle(turn + i as f32 / POINTS as f32 * TAU) * r;
    for i in 0..POINTS {
        let (p, q) = (point(i, SIGN - 0.35), point(i + ON, SIGN - 0.35));
        let side = (q - p).normalize_or_zero().perp() * LINE;
        let corner = |v: Vec2| (at + v3(v, 0.005), ink);
        bits.quad([corner(p - side), corner(q - side), corner(q + side), corner(p + side)]);
        let (out, along) = (point(i, 1.0), point(i, 1.0).perp());
        let spot = |r: f32, x: f32| (at + v3(out * r + along * x, 0.006), ink);
        bits.quad([spot(SIGN + 0.18, 0.0), spot(SIGN + 0.42, 0.13), spot(SIGN + 0.75, 0.0), spot(SIGN + 0.42, -0.13)]);
    }
}
