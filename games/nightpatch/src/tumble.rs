//! Things as something solid: they push each other aside instead of standing in one another,
//! and what is let go of falls, tumbles, bounces and comes to rest. Whoever let go works out
//! where it ends up; everybody else sees the same throw and is told the end of it.

use crate::{
    hands::{Grip, Me},
    reach::{self, box_of},
    session::Session,
    sound::{Fx, Sound},
    stage::Stage,
    studio::{Id, Op, Place, Studio},
    things::{Item, On, What, find},
};
use bevy::prelude::*;

const STEP: f32 = 1.0 / 240.0;
const PULL: f32 = 9.81;
/// The rim of the hoop, seen from the middle of its board: how far out, how high, how wide.
pub const RIM: (Vec3, f32) = (Vec3::new(0.0, -0.14, 0.3), 0.2);

/// A box somewhere, whichever way it is turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid {
    pub mid: Vec3,
    pub half: Vec3,
    pub turn: Quat,
    /// What it is a part of.
    pub id: Id,
}

/// Light enough to be held in one hand, turned over and thrown.
pub fn light(item: &Item) -> bool {
    let [w, h, d] = item.size;
    item.on == On::Floor && !matches!(item.what, What::Module(_) | What::Unit(_) | What::Rack { .. } | What::Bay { .. }) && w.max(h).max(d) < 0.85 && w * h * d < 0.1 && h > 0.021
}

/// What bends or bounces, and how it sounds.
fn springy(key: &str) -> f32 {
    match key { "ball" => 0.78, "rubber_duck" => 0.5, "dice" => 0.42, "bear" | "cushion" | "pouf" | "beanbag" => 0.08, _ => 0.24 }
}

fn round(key: &str) -> bool {
    key == "ball"
}

/// The boxes a thing is made of, for whatever leans on it. A table is its top: chairs go under.
pub fn solids(item: &Item, at: &Transform, id: Id) -> Vec<Solid> {
    let (lo, hi) = box_of(item);
    let boxed = |lo: Vec3, hi: Vec3| Solid { mid: at.transform_point((lo + hi) * 0.5), half: (hi - lo) * 0.5, turn: at.rotation, id };
    let v = Vec3::new;
    match item.key {
        "desk_big" | "desk_mid" | "desk_corner" | "stand_keys" | "table_low" | "table_round" | "desk_stand" | "cart" | "games_table" => {
            let top = item.top.unwrap_or(hi.y);
            let mut out = vec![boxed(v(lo.x, top - 0.06, lo.z), v(hi.x, top, hi.z))];
            if item.key == "desk_big" { out.push(boxed(v(lo.x, top, lo.z), v(hi.x, top + 0.145, -0.22))) }
            out
        }
        "hoop" => {
            let mut out = vec![boxed(v(lo.x, -0.2, 0.0), v(hi.x, hi.y, 0.03))];
            for k in 0..10 {
                let a = k as f32 * 0.628_318_5;
                let p = RIM.0 + v(a.cos(), 0.0, a.sin()) * RIM.1;
                out.push(boxed(p - 0.014, p + 0.014));
            }
            out
        }
        // Mostly air: only its foot is in the way.
        "drumkit" => vec![boxed(lo * v(0.7, 1.0, 0.7), v(hi.x * 0.7, 0.05, hi.z * 0.7))],
        k if crate::loud::airy(k) => vec![boxed(lo, v(hi.x, lo.y + 0.05, hi.z))],
        k if item.size[1] > 0.7 && (k.starts_with("plant_") || matches!(k, "lamp_floor" | "lamp_arc" | "lamp_tree" | "stand_mic" | "stand_music" | "tripod" | "telescope")) => vec![boxed(lo * v(0.35, 1.0, 0.35), hi * v(0.35, 1.0, 0.35))],
        _ => match item.seat {
            Some(seat) if item.size[1] > seat + 0.15 => vec![boxed(lo, v(hi.x, seat, hi.z)), boxed(v(lo.x, seat, lo.z), v(hi.x, hi.y, lo.z + 0.2))],
            _ => vec![boxed(lo, hi)],
        },
    }
}

/// The shortest way `a` has to go to be clear of `b`; none if it is. With `across`, only along
/// the plane that stands on it.
fn apart(a: &Solid, b: &Solid, across: Option<Vec3>) -> Option<Vec3> {
    let d = a.mid - b.mid;
    if d.length() > a.half.length() + b.half.length() {
        return None;
    }
    let axes = |s: &Solid| [s.turn * Vec3::X, s.turn * Vec3::Y, s.turn * Vec3::Z];
    let (u, v) = (axes(a), axes(b));
    let mut best: Option<(f32, Vec3)> = None;
    let mut all = [Vec3::ZERO; 15];
    all[..3].copy_from_slice(&u);
    all[3..6].copy_from_slice(&v);
    for n in 0..9 { all[6 + n] = u[n / 3].cross(v[n % 3]) }
    for axis in all {
        let long = axis.length();
        if long < 0.05 { continue }
        let axis = axis / long;
        let reach = |s: &Solid, x: &[Vec3; 3]| (0..3).map(|k| s.half[k] * x[k].dot(axis).abs()).sum::<f32>();
        let depth = reach(a, &u) + reach(b, &v) - d.dot(axis).abs();
        if depth <= 0.0 { return None }
        let push = axis * if d.dot(axis) < 0.0 { -depth } else { depth };
        let push = match across {
            None => push,
            Some(n) => {
                let flat = axis - n * axis.dot(n);
                let k = flat.length_squared();
                if k < 0.02 { continue }
                flat * (push.dot(axis) / k)
            }
        };
        if best.is_none_or(|b| push.length() < b.0) { best = Some((push.length(), push)) }
    }
    best.map(|b| b.1)
}

/// Everything solid in the room, but what is left out.
pub fn world(studio: &Studio, but: &[Id]) -> Vec<Solid> {
    studio.things.iter().filter(|(id, _)| !but.contains(id)).filter_map(|(id, t)| Some((*id, find(&t.key)?, reach::place(studio, *id)?))).filter(|(_, i, _)| !matches!(i.what, What::Module(_) | What::Unit(_)) && i.size[1] > 0.031).flat_map(|(id, i, at)| solids(i, &at, id)).collect()
}

/// Shoves something about to stand somewhere aside until it is in nobody's way. Says whether
/// that worked.
pub fn make_room(studio: &Studio, item: &Item, at: &mut Transform, but: &[Id]) -> bool {
    if item.size[1] < 0.031 || matches!(item.what, What::Module(_) | What::Unit(_)) {
        return true;
    }
    let others: Vec<Solid> = world(studio, but).into_iter().filter(|s| studio.things.get(&s.id).and_then(|t| find(&t.key)).is_some_and(|o| o.on == item.on || o.on != On::Ceiling && item.on != On::Ceiling && (if o.on == On::Wall { o } else { item }).size[2] > 0.1)).collect();
    let across = if item.on == On::Wall { at.rotation * Vec3::Z } else { Vec3::Y };
    let [w, h, d] = studio.room.size;
    let mut last = Vec3::ZERO;
    for turn in 0..14 {
        let own = solids(item, at, 0);
        let worst = own.iter().flat_map(|a| others.iter().filter_map(|b| apart(a, b, Some(across)).filter(|_| apart(a, b, None).is_some_and(|p| p.length() > 0.004)))).min_by(|a, b| a.length().total_cmp(&b.length()));
        let Some(mut push) = worst else { return true };
        // (Between two things it would go back and forth for ever: past one of them, then.)
        if turn > 2 && push.dot(last) < 0.0 { push = across.cross(push) + last * 1.2 }
        last = push;
        at.translation += push + push.normalize_or_zero() * 0.001;
        let reach = own.iter().map(|s| { let m = Mat3::from_quat(s.turn); Vec3::from_array(std::array::from_fn(|r| (0..3).map(|c| m.col(c)[r].abs() * s.half[c]).sum::<f32>())) }).fold(Vec3::ZERO, Vec3::max);
        let room = (Vec3::new(w, h, d) * 0.5 - reach).max(Vec3::ZERO);
        let p = &mut at.translation;
        if across.x.abs() < 0.5 { p.x = p.x.clamp(-room.x, room.x) }
        if across.z.abs() < 0.5 { p.z = p.z.clamp(-room.z, room.z) }
        if across.y.abs() < 0.5 { p.y = p.y.clamp(h * 0.5 - room.y, h * 0.5 + room.y) }
    }
    false
}

/// What meets a line first, and how far off.
pub fn ray(solids: &[Solid], from: Vec3, dir: Vec3) -> f32 {
    solids.iter().filter_map(|s| {
        let back = s.turn.inverse();
        let (o, d) = (back * (from - s.mid), back * dir);
        let (mut near, mut far) = (0.0f32, f32::MAX);
        for n in 0..3 {
            if d[n].abs() < 1e-6 { if o[n].abs() > s.half[n] { return None } continue }
            let (a, b) = ((-s.half[n] - o[n]) / d[n], (s.half[n] - o[n]) / d[n]);
            (near, far) = (near.max(a.min(b)), far.min(a.max(b)));
        }
        (near <= far && near > 0.0).then_some(near)
    }).fold(f32::MAX, f32::min)
}

/// Something in the hand does not go through anything either.
pub fn clear(studio: &Studio, solids: &[Solid], item: &Item, turn: Quat, mid: Vec3) -> Vec3 {
    let half = Vec3::from(item.size) * 0.5;
    let mut own = Solid { mid, half, turn, id: 0 };
    let [w, h, d] = studio.room.size;
    for _ in 0..6 {
        let push = solids.iter().filter_map(|s| apart(&own, s, None)).max_by(|a, b| a.length().total_cmp(&b.length()));
        if let Some(p) = push { own.mid += p }
        let r = corners(half).map(|c| turn * c).into_iter().fold(Vec3::ZERO, |a, c| a.max(c.abs()));
        own.mid = own.mid.clamp(Vec3::new(r.x - w * 0.5, r.y, r.z - d * 0.5).min(Vec3::new(0.0, h * 0.5, 0.0)), Vec3::new(w * 0.5 - r.x, h - r.y, d * 0.5 - r.z).max(Vec3::new(0.0, h * 0.5, 0.0)));
        if push.is_none() { break }
    }
    own.mid
}

fn corners(half: Vec3) -> [Vec3; 8] {
    std::array::from_fn(|n| half * Vec3::new((n & 1) as f32 * 2.0 - 1.0, (n >> 1 & 1) as f32 * 2.0 - 1.0, (n >> 2 & 1) as f32 * 2.0 - 1.0))
}

/// Something on its way.
#[derive(Clone, Debug)]
pub struct Body {
    pub mid: Vec3,
    pub turn: Quat,
    pub speed: Vec3,
    pub spin: Vec3,
    half: Vec3,
    round: bool,
    spring: f32,
    still: f32,
    pub age: f32,
    left: f32,
}

/// What a body ran into: where, how fast, and into what.
#[derive(Clone, Copy, Debug)]
pub struct Bump {
    pub at: Vec3,
    pub speed: f32,
    pub into: Option<Id>,
}

struct Touch { at: Vec3, out: Vec3, depth: f32, id: Option<Id>, want: f32, push: f32 }

impl Body {
    pub fn new(item: &Item, at: &Transform, speed: Vec3, spin: Vec3) -> Self {
        let half = Vec3::from(item.size) * 0.5;
        Self { mid: at.translation + at.rotation * Vec3::Y * half.y, turn: at.rotation, speed, spin, half, round: round(item.key), spring: springy(item.key), still: 0.0, age: 0.0, left: 0.0 }
    }

    /// Where the thing stands, by the middle of its foot.
    pub fn at(&self) -> Transform {
        Transform::from_translation(self.mid - self.turn * Vec3::Y * self.half.y).with_rotation(self.turn)
    }

    pub fn done(&self) -> bool {
        self.still > 0.25 || self.age > 12.0
    }

    /// Flat on whichever side it ended up on.
    pub fn settle(&mut self) {
        let up = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z].map(|a| self.turn * a).into_iter().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap_or(Vec3::Y);
        if up.y > 0.985 && !self.round {
            self.turn = (Quat::from_rotation_arc(up, Vec3::Y) * self.turn).normalize();
        }
        (self.speed, self.spin) = (Vec3::ZERO, Vec3::ZERO);
    }

    fn turned(&self, v: Vec3) -> Vec3 {
        // (How hard it is to turn about each of its axes, for its weight.)
        let h = self.half * self.half;
        let i = if self.round { Vec3::splat(0.5 * h.x) } else { Vec3::new(h.y + h.z, h.x + h.z, h.x + h.y) / 3.0 };
        self.turn * ((self.turn.inverse() * v) / i.max(Vec3::splat(1e-5)))
    }

    pub fn go(&mut self, dt: f32, room: [f32; 3], solids: &[Solid], bumps: &mut Vec<Bump>) {
        self.left = (self.left + dt).min(0.05);
        while self.left >= STEP && !self.done() {
            self.left -= STEP;
            self.step(room, solids, bumps);
        }
    }

    fn step(&mut self, [w, h, d]: [f32; 3], solids: &[Solid], bumps: &mut Vec<Bump>) {
        self.age += STEP;
        self.speed.y -= PULL * STEP;
        self.speed = self.speed.clamp_length_max(14.0) * (1.0 - 0.06 * STEP);
        self.spin = self.spin.clamp_length_max(30.0) * (1.0 - 0.5 * STEP);
        self.mid += self.speed * STEP;
        self.turn = (Quat::from_scaled_axis(self.spin * STEP) * self.turn).normalize();
        if !self.mid.is_finite() || !self.turn.is_finite() {
            (self.mid, self.turn, self.speed, self.spin) = (Vec3::new(0.0, self.half.length(), 0.0), Quat::IDENTITY, Vec3::ZERO, Vec3::ZERO);
        }
        let mut all: Vec<Touch> = Vec::new();
        let r = self.half.length();
        let mut touch = |at: Vec3, out: Vec3, depth: f32, id: Option<Id>| if depth > 0.0 { all.push(Touch { at, out, depth, id, want: 0.0, push: 0.0 }) };
        let points = corners(self.half).map(|c| self.mid + self.turn * c);
        for (out, far) in [(Vec3::Y, 0.0), (Vec3::NEG_Y, h), (Vec3::X, w * 0.5), (Vec3::NEG_X, w * 0.5), (Vec3::Z, d * 0.5), (Vec3::NEG_Z, d * 0.5)] {
            let far = if out.y < 0.0 { h } else if out.y > 0.0 { 0.0 } else { far };
            if self.mid.dot(out) + far > r { continue }
            if self.round { touch(self.mid - out * self.half.x, out, self.half.x - self.mid.dot(out) - far, None) }
            else { for p in points { touch(p, out, -(p.dot(out) + far), None) } }
        }
        for s in solids.iter().filter(|s| s.mid.distance(self.mid) < s.half.length() + r) {
            let back = s.turn.inverse();
            if self.round {
                let q = back * (self.mid - s.mid);
                let near = q.clamp(-s.half, s.half);
                let off = q - near;
                let far = off.length();
                if far > 1e-5 { touch(s.mid + s.turn * near, s.turn * (off / far), self.half.x - far, Some(s.id)) }
                else { let (out, depth) = shallow(q, s.half); touch(self.mid, s.turn * out, depth + self.half.x, Some(s.id)) }
                continue;
            }
            let Some(way) = apart(&Solid { mid: self.mid, half: self.half, turn: self.turn, id: 0 }, s, None) else { continue };
            let (out, deep) = (way.normalize_or(Vec3::Y), way.length());
            let mut any = false;
            // Its corners in the other, and the other's in it: all pushed out the same way.
            for p in points {
                let q = back * (p - s.mid);
                if q.abs().cmple(s.half + 0.002).all() { touch(p, out, deep.min(0.05), Some(s.id)); any = true }
            }
            for c in corners(s.half) {
                let p = s.mid + s.turn * c;
                if (self.turn.inverse() * (p - self.mid)).abs().cmple(self.half + 0.002).all() { touch(p, out, deep.min(0.05), Some(s.id)); any = true }
            }
            if !any {
                // Edge on edge: about where they are nearest.
                let q = back * (self.mid - s.mid);
                touch(s.mid + s.turn * q.clamp(-s.half, s.half), out, deep.min(0.05), Some(s.id));
            }
        }
        let mut hardest: Option<Bump> = None;
        for t in &mut all {
            let v = (self.speed + self.spin.cross(t.at - self.mid)).dot(t.out);
            t.want = if v < -0.5 { -v * self.spring } else { 0.0 };
            if v < -0.35 && hardest.is_none_or(|b| b.speed < -v) { hardest = Some(Bump { at: t.at, speed: -v, into: t.id }) }
        }
        bumps.extend(hardest);
        for _ in 0..6 {
            for t in &mut all {
                let arm = t.at - self.mid;
                let ease = |s: &Self, n: Vec3| 1.0 / (1.0 + n.dot(s.turned(arm.cross(n)).cross(arm)));
                let v = self.speed + self.spin.cross(arm);
                let j = (t.want - v.dot(t.out)) * ease(self, t.out);
                let new = (t.push + j).max(0.0);
                let j = t.out * (new - t.push);
                t.push = new;
                self.speed += j;
                self.spin += self.turned(arm.cross(j));
                let v = self.speed + self.spin.cross(arm);
                let along = v - t.out * v.dot(t.out);
                let slip = along.length();
                if slip > 1e-4 {
                    let n = along / slip;
                    let j = n * -(slip * ease(self, n)).min(0.55 * t.push);
                    self.speed += j;
                    self.spin += self.turned(arm.cross(j));
                }
            }
        }
        for t in &all { self.mid += t.out * ((t.depth - 0.001).max(0.0) * 0.3 / (all.len() as f32).sqrt()) }
        if !all.is_empty() {
            self.spin *= 1.0 - if self.round { 0.9 } else { 2.5 } * STEP;
            if self.round { self.speed *= 1.0 - 0.35 * STEP }
        }
        let calm = !all.is_empty() && self.speed.length() < 0.09 && self.spin.length() < if self.round { 0.9 } else { 0.35 };
        self.still = if calm { self.still + STEP } else { 0.0 };
    }
}

/// The nearest way out of a box from inside.
fn shallow(q: Vec3, half: Vec3) -> (Vec3, f32) {
    let room = half - q.abs();
    let n = if room.x < room.y && room.x < room.z { 0 } else if room.y < room.z { 1 } else { 2 };
    let mut out = Vec3::ZERO;
    out[n] = if q[n] < 0.0 { -1.0 } else { 1.0 };
    (out, room[n])
}

// ---- In the room ----------------------------------------------------------------------------

struct Flight {
    id: Id,
    body: Body,
    /// This player let go of it, and says where it ends up.
    mine: bool,
    /// Not flying: in somebody's hand, and since when nothing was heard of it.
    held: Option<f32>,
    /// Where the studio has it: once that changes, the flight is over.
    was: Option<(Place, Option<[f32; 4]>)>,
    told: Option<f32>,
    noise: f32,
}

#[derive(Resource, Default)]
pub struct Air {
    visit: u32,
    all: Vec<Flight>,
    solids: (u32, Vec<Id>, Vec<Solid>),
    /// When others were last told what this player holds.
    said: f32,
}

fn where_is(studio: &Studio, id: Id) -> Option<(Place, Option<[f32; 4]>)> {
    studio.things.get(&id).map(|t| (t.place, t.lean))
}

fn say(id: Id, who: u8, b: &Body, held: bool) -> Op {
    let at = b.at();
    Op::Fly { id, who, at: at.translation.to_array(), turn: at.rotation.to_array(), speed: b.speed.to_array(), spin: b.spin.to_array(), held }
}

/// Lets go of something that is at `at`.
pub fn let_fly(air: &mut Air, id: Id, item: &Item, at: &Transform, speed: Vec3, spin: Vec3, session: &mut Session, sound: &mut Sound) {
    let body = Body::new(item, at, speed, spin);
    let me = session.me;
    session.act(say(id, me, &body, false), sound);
    air.all.retain(|f| f.id != id);
    air.all.push(Flight { id, body, mine: true, held: None, was: where_is(&session.studio, id), told: None, noise: 0.0 });
}

/// Moves everything that is in the air.
pub fn fly(time: Res<Time>, mut air: ResMut<Air>, me: Res<Me>, mut session: ResMut<Session>, mut sound: ResMut<Sound>, mut stage: ResMut<Stage>) {
    let (air, session, sound) = (&mut *air, &mut *session, &mut *sound);
    let dt = time.delta_secs().min(0.05);
    if air.visit != session.visit {
        *air = Air { visit: session.visit, ..default() };
    }
    for op in std::mem::take(&mut session.flung) {
        let Op::Fly { id, who, at, turn, speed, spin, held } = op else { continue };
        let Some(item) = session.studio.things.get(&id).and_then(|t| find(&t.key)) else { continue };
        if who == session.me { continue }
        let at = Transform::from_translation(at.into()).with_rotation(Quat::from_array(turn).normalize());
        let mut body = Body::new(item, &at, speed.into(), spin.into());
        // (On from where it is seen now, so that nothing jumps.)
        if let (Some(f), true) = (air.all.iter().find(|f| f.id == id), held) { (body.mid, body.turn, body.speed) = (body.mid.lerp(f.body.mid, 0.5), body.turn.slerp(f.body.turn, 0.5), Vec3::ZERO) }
        air.all.retain(|f| f.id != id);
        air.all.push(Flight { id, body, mine: false, held: held.then_some(0.0), was: where_is(&session.studio, id), told: None, noise: 0.0 });
    }
    // What this player carries, for the others.
    air.said -= dt;
    let carried = if let Grip::Carry(c) = &me.grip { c.id.map(|id| (id, c)) } else { None };
    if let Some((id, c)) = carried {
        air.all.retain(|f| f.id != id);
        if air.said < 0.0 && !session.people.is_empty() && session.may(1) && let Some(item) = find(&c.thing.key) {
            air.said = 0.1;
            let who = session.me;
            session.act(say(id, who, &Body::new(item, &c.at, Vec3::ZERO, Vec3::ZERO), true), sound);
        }
    }
    air.all.retain(|f| {
        let now = where_is(&session.studio, f.id);
        // (Something new is not here yet: a guest's things come by way of the host.)
        let same = now == f.was || f.was.is_none() && f.mine && f.told.is_none();
        same && f.held.is_none_or(|t| t < 0.7) && f.told.is_none_or(|t| t < 2.5) && f.body.age < 16.0
    });
    if air.all.is_empty() {
        air.solids.0 = u32::MAX;
        return;
    }
    let ids: Vec<Id> = air.all.iter().map(|f| f.id).chain(carried.map(|c| c.0)).collect();
    if air.solids.0 != session.version || air.solids.1 != ids {
        let all = world(&session.studio, &ids);
        air.solids = (session.version, ids, all);
    }
    let room = session.studio.room.size;
    let mut knocked: Vec<(Id, Vec3, Vec3)> = Vec::new();
    let mut ends: Vec<Op> = Vec::new();
    let mut scored = false;
    for f in &mut air.all {
        if f.was.is_none() { f.was = where_is(&session.studio, f.id) }
        if let Some(t) = &mut f.held {
            *t += dt;
            stage.carried.push((f.id, f.body.at()));
            continue;
        }
        if let Some(t) = &mut f.told {
            *t += dt;
            stage.carried.push((f.id, f.body.at()));
            continue;
        }
        let key = session.studio.things.get(&f.id).map_or("", |t| find(&t.key).map_or("", |i| i.key));
        let (before, was) = (f.body.speed, f.body.mid);
        let mut bumps = Vec::new();
        f.body.go(dt, room, &air.solids.2, &mut bumps);
        f.noise -= dt;
        for b in bumps {
            if b.speed > 0.5 && f.noise < 0.0 {
                f.noise = 0.06;
                let loud = (b.speed / 6.0).clamp(0.05, 0.9);
                sound.fx(match key { "ball" => Fx::Bounce, "rubber_duck" if b.speed > 1.5 => Fx::Quack, "bear" | "cushion" | "pouf" => Fx::Step, _ if f.body.half.length() > 0.24 => Fx::Clunk, _ => Fx::Put }, Some(b.at), loud);
            }
            // What is light and gets hit goes along.
            if f.mine && b.speed > 1.3 && let Some(id) = b.into && !knocked.iter().any(|k| k.0 == id) && session.studio.things.get(&id).and_then(|t| find(&t.key)).is_some_and(|i| light(i) && i.module().is_none()) {
                let kick = before * 0.45 + Vec3::Y * 0.5;
                knocked.push((id, kick, (b.at - f.body.mid).cross(before) * 4.0 + before.cross(Vec3::Y) * -1.2));
                f.body.speed *= 0.75;
            }
        }
        if f.mine && key == "ball" {
            for (_, t) in session.studio.things.iter().filter(|t| t.1.key == "hoop") {
                let Some(at) = reach::place_of(&session.studio, "hoop", &t.place) else { continue };
                let rim = at.transform_point(RIM.0);
                scored |= was.y > rim.y && f.body.mid.y <= rim.y && f.body.mid.xz().distance(rim.xz()) < RIM.1;
            }
        }
        if f.body.done() {
            f.body.settle();
            f.told = Some(0.0);
            if f.mine {
                let at = f.body.at();
                let [w, h, d] = room;
                let p = at.translation.clamp(Vec3::new(-w * 0.5, 0.0, -d * 0.5), Vec3::new(w * 0.5, h, d * 0.5));
                ends.push(Op::Rest { id: f.id, at: p.to_array(), turn: at.rotation.to_array() });
            }
        }
        stage.carried.push((f.id, f.body.at()));
    }
    for op in ends { session.act_kept(vec![op], sound); }
    if scored {
        sound.fx(Fx::Coin, None, 0.6);
        session.say("SCORES");
    }
    for (id, speed, spin) in knocked {
        if let (Some(item), Some(at)) = (session.studio.things.get(&id).and_then(|t| find(&t.key)), reach::place(&session.studio, id)) {
            let_fly(air, id, item, &at, speed, spin, session, sound);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::Thing;

    fn lands(key: &str, at: Transform, speed: Vec3, spin: Vec3, studio: &Studio) -> (Body, usize) {
        let mut b = Body::new(find(key).unwrap(), &at, speed, spin);
        let all = world(studio, &[]);
        let mut bumps = vec![];
        while !b.done() {
            b.go(1.0 / 60.0, studio.room.size, &all, &mut bumps);
        }
        b.settle();
        (b, bumps.len())
    }

    /// The deepest a thing is inside another, or in a wall.
    fn inside(b: &Body, studio: &Studio) -> f32 {
        let own = Solid { mid: b.mid, half: b.half, turn: b.turn, id: 0 };
        let [w, h, d] = studio.room.size;
        let walls = corners(b.half).map(|c| b.mid + b.turn * c).into_iter().map(|p| (p.x.abs() - w * 0.5).max(p.z.abs() - d * 0.5).max(-p.y).max(p.y - h)).fold(0.0, f32::max);
        world(studio, &[]).iter().filter_map(|s| apart(&own, s, None)).map(Vec3::length).fold(if b.round { 0.0 } else { walls }, f32::max)
    }

    #[test]
    fn what_falls_comes_to_rest_and_not_in_anything() {
        let mut studio = Studio::default();
        for (id, key, at, yaw) in [(1, "desk_big", [0.0, 0.0, -1.0], 0.4), (2, "sofa", [1.5, 0.0, 1.0], 2.0), (3, "crate", [-1.2, 0.0, 0.8], 0.7), (4, "pedestal", [-1.5, 0.0, -0.8], 0.0)] {
            assert!(studio.apply(&Op::Add { id, thing: Thing::new(key, Place::Room { at, yaw }) }));
        }
        let mut slept = 0;
        for key in ["mug", "ball", "dice", "books", "gnome", "bear", "tape", "laptop", "trophy"] {
            for k in 0..14 {
                let a = k as f32 * 0.9;
                let from = Transform::from_xyz(a.sin() * 1.2, 1.5, a.cos() * 1.2).with_rotation(Quat::from_euler(EulerRot::XYZ, a, a * 2.0, a * 3.0));
                let (b, hits) = lands(key, from, Vec3::new((a * 3.0).cos() * 4.0, 1.0, (a * 3.0).sin() * 4.0), Vec3::new(a, 3.0, -a), &studio);
                assert!(hits > 0 && inside(&b, &studio) < 0.02, "{key} {k}: {} deep at {:?}", inside(&b, &studio), b.mid);
                slept += (b.age < 11.9) as usize;
            }
        }
        assert!(slept > 9 * 14 * 9 / 10, "only {slept} came to rest by themselves");
    }

    #[test]
    fn a_ball_bounces_and_a_bear_does_not() {
        let studio = Studio::default();
        let top = |key: &str| {
            let mut b = Body::new(find(key).unwrap(), &Transform::from_xyz(0.0, 1.5, 0.0), Vec3::ZERO, Vec3::ZERO);
            let (mut down, mut high, mut bumps) = (false, 0.0f32, vec![]);
            for _ in 0..90 {
                b.go(1.0 / 60.0, studio.room.size, &[], &mut bumps);
                down |= !bumps.is_empty();
                if down { high = high.max(b.at().translation.y) }
            }
            high
        };
        assert!(top("ball") > 0.6, "{}", top("ball"));
        assert!(top("bear") < 0.1, "{}", top("bear"));
        // Dropped straight down, a mug stands where it fell.
        let (b, _) = lands("mug", Transform::from_xyz(0.3, 0.1, 0.2), Vec3::ZERO, Vec3::ZERO, &studio);
        assert!((b.turn * Vec3::Y).y > 0.999 && b.at().translation.distance(Vec3::new(0.3, 0.0, 0.2)) < 0.02);
    }

    /// Nothing stands in anything else in the studios one can start with.
    #[test]
    fn first_studios_are_tidy() {
        let mut bad = vec![];
        for (n, start) in crate::starts::ALL.iter().enumerate() {
            let studio = (start.1)();
            let all = world(&studio, &[]);
            for (k, a) in all.iter().enumerate() {
                for b in all[k + 1..].iter().filter(|b| b.id != a.id) {
                    let (i, j) = (&studio.things[&a.id].key, &studio.things[&b.id].key);
                    if let Some(p) = apart(a, b, None).filter(|p| p.length() > 0.02) { bad.push(format!("{n}: {i} and {j}, {:.2} at {:.1}", p.length(), a.mid)) }
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// What was thrown lies where it ended up, whichever way round, and one step takes it back.
    #[test]
    fn a_throw_can_be_taken_back() {
        let mut studio = Studio::default();
        studio.apply(&Op::Add { id: 1, thing: Thing::new("mug", Place::Room { at: [0.5, 0.0, 0.5], yaw: 0.3 }) });
        let was = studio.clone();
        let turn = (Quat::from_rotation_y(1.0) * Quat::from_rotation_x(1.6)).to_array();
        let op = Op::Rest { id: 1, at: [1.0, 0.05, -1.0], turn };
        let back = studio.undo(&op);
        assert!(studio.apply(&op) && reach::place(&studio, 1).unwrap().rotation.angle_between(Quat::from_array(turn)) < 0.01);
        let again = studio.undo(&back[0]);
        assert!(studio.apply(&back[0]));
        assert_eq!(studio, was);
        assert!(studio.apply(&again[0]) && studio.things[&1].lean.is_some());
        assert!(!studio.apply(&Op::Rest { id: 1, at: [f32::NAN, 0.0, 0.0], turn }) && !studio.apply(&Op::Rest { id: 1, at: [90.0, 0.0, 0.0], turn }));
        assert!(!studio.apply(&Op::Fly { id: 1, who: 0, at: [0.0; 3], turn: [0.0; 4], speed: [0.0; 3], spin: [0.0; 3], held: false }));
    }

    #[test]
    fn furniture_moves_over() {
        let mut studio = Studio::default();
        studio.apply(&Op::Add { id: 1, thing: Thing::new("sofa", Place::Room { at: [0.0; 3], yaw: 0.0 }) });
        studio.apply(&Op::Add { id: 2, thing: Thing::new("desk_mid", Place::Room { at: [0.0, 0.0, -1.6], yaw: 0.0 }) });
        let place = |key: &str, at: Vec3| { let mut t = Transform::from_translation(at); (make_room(&studio, find(key).unwrap(), &mut t, &[]), t.translation) };
        let (ok, at) = place("armchair", Vec3::new(0.7, 0.0, 0.1));
        assert!(ok && (at.x > 1.5 || at.z > 0.9) && at.y == 0.0, "{at}");
        // A chair goes under a desk, a rug under everything.
        assert_eq!(place("stool", Vec3::new(0.2, 0.0, -1.6)), (true, Vec3::new(0.2, 0.0, -1.6)));
        assert_eq!(place("rug_long", Vec3::ZERO), (true, Vec3::ZERO));
    }
}
