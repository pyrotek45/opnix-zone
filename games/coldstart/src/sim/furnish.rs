//! Where the things of [`crate::data::touch`] stand: in rooms by what the room is for, at front doors, along
//! the pavement and out in the country; and the places of [`crate::data::secrets`], each with its hint
//! beside it. The same for a land every time it is made, and never in the way of a door.

use super::{
    build::{Room, Sort},
    chunk::{Chunk, Lamp, Scenery, Stand},
    secrets::STREETS,
    tableaux::{In, Out, room_for},
    touch::{HINT, Touch},
    world::{CHUNK, Land, World, chunk_seed},
};
use crate::data::{
    secrets::Secret,
    touch::{Drawn, Touchy as T},
    touch_shapes::{pivot, rest, shape},
};
use glam::{IVec2, Vec2, Vec3};
use oz_core::{model::{BlockModel, Paint as P}, rng::Rng};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// A room of a house that is there: its corners on the floor, how high it is, and which layer shows it.
#[derive(Clone, Copy, Debug)]
pub struct Space {
    pub min: Vec3,
    pub max: Vec3,
    pub tall: f32,
    pub room: Room,
    pub layer: usize,
    pub home: usize,
    pub lived_in: bool,
}

/// Metres to walk past in, free before whatever is put on a floor; and beside it, so that no way through is.
const PAST: f32 = 0.85;
const BESIDE: f32 = 0.5;
/// How far from the edge of its room a wall may be.
const WALL_DEEP: f32 = 0.55;
/// How near another thing to touch, look into or read nothing is put.
const APART: f32 = 0.75;
/// Metres: a door has nothing hard before it.
const DOORWAY: f32 = 1.5;
/// Metres between a wall and what hangs on it or stands against it: near enough to touch it, too far to flicker.
const OFF_THE_WALL: f32 = 0.005;
/// The pavement's middle, in from the edge of a chunk; and how thick its stone is.
const PAVEMENT: f32 = 7.1;
const KERB_TALL: f32 = 0.12;
/// From how near small things out of doors are drawn.
const SEEN_OUT: f32 = 60.0;
/// How many crops of a field can be picked: one in so many.
const CROPS: usize = 5;
/// The dark room on a roof: half as wide, and how tall.
const BOXROOM: f32 = 1.7;
const BOXROOM_TALL: f32 = 2.6;

/// What each room may have in it, and how likely.
fn wants(room: Room) -> &'static [(T, f32)] {
    match room {
        Room::Kitchen | Room::Canteen => &[(T::Chair, 0.8), (T::Chair, 0.5), (T::Washer, 0.45), (T::Curtain, 0.5), (T::Picture, 0.4), (T::Telephone, 0.2), (T::Bottle, 0.25), (T::Candle, 0.2), (T::Fuses, 0.35), (T::Radio, 0.4)],
        Room::Bedroom | Room::Bedsit => &[(T::Mirror, 0.5), (T::Curtain, 0.6), (T::Picture, 0.6), (T::Chair, 0.4), (T::Doll, 0.25), (T::MusicBox, 0.15), (T::Candle, 0.2), (T::Fan, 0.2), (T::Telephone, 0.15), (T::Globe, 0.1), (T::Radio, 0.2)],
        Room::Living => &[(T::Picture, 0.8), (T::Curtain, 0.6), (T::Clock, 0.4), (T::Telephone, 0.35), (T::Chandelier, 0.2), (T::Chair, 0.5), (T::Globe, 0.22), (T::Candle, 0.3), (T::Typewriter, 0.15), (T::Fan, 0.2), (T::Ball, 0.12)],
        Room::Bath => &[(T::Toilet, 1.0), (T::Mirror, 0.8), (T::Duck, 0.5), (T::Curtain, 0.2)],
        Room::Office => &[(T::Typewriter, 0.5), (T::Telephone, 0.4), (T::Cooler, 0.35), (T::Picture, 0.5), (T::Board, 0.3), (T::Extinguisher, 0.3), (T::Chair, 0.7), (T::Globe, 0.2), (T::Poster, 0.3), (T::Fan, 0.15)],
        Room::Shop => &[(T::Fuses, 0.4), (T::Poster, 0.6), (T::Vending, 0.2), (T::Extinguisher, 0.3), (T::Trolley, 0.45), (T::Ball, 0.2), (T::Doll, 0.3), (T::Gnome, 0.15), (T::Can, 0.3)],
        Room::Diner => &[(T::Jukebox, 0.7), (T::Darts, 0.6), (T::Pool, 0.4), (T::Arcade, 0.55), (T::Chair, 0.8), (T::Chair, 0.7), (T::Bottle, 0.6), (T::Poster, 0.4), (T::Chandelier, 0.25), (T::Clock, 0.2)],
        Room::Store => &[(T::Barrel, 0.5), (T::Tyre, 0.35), (T::GasBottle, 0.25), (T::Fuses, 0.4), (T::Extinguisher, 0.3), (T::Ball, 0.15), (T::Can, 0.4), (T::Poster, 0.2)],
        Room::Workshop => &[(T::Tyre, 0.7), (T::Barrel, 0.5), (T::GasBottle, 0.5), (T::Fuses, 0.6), (T::Poster, 0.5), (T::Fan, 0.3), (T::Can, 0.4), (T::Chair, 0.3), (T::Radio, 0.5)],
        Room::Ward => &[(T::Picture, 0.5), (T::Curtain, 0.5), (T::Cooler, 0.4), (T::Mirror, 0.4), (T::Chair, 0.6), (T::Toilet, 0.3), (T::Telephone, 0.2)],
        Room::Lobby => &[(T::Chandelier, 0.6), (T::Telephone, 0.5), (T::Clock, 0.5), (T::Picture, 0.6), (T::Vending, 0.45), (T::Arcade, 0.3), (T::Globe, 0.2), (T::Candle, 0.2), (T::Extinguisher, 0.4)],
        Room::Hay => &[(T::Barrel, 0.6), (T::Tyre, 0.4), (T::Doll, 0.15), (T::Ball, 0.2), (T::Candle, 0.2), (T::Bottle, 0.3)],
    }
}

/// What it is hung on or stood against: a wall's face behind it, the floor, or the ceiling; and how wide and
/// deep it is, and between which heights.
enum Fits { Wall { wide: f32, deep: f32, low: f32, high: f32 }, Floor(f32), Ceiling }

fn fits(what: T) -> Fits {
    let wall = |wide: f32, low: f32, high: f32| Fits::Wall { wide, deep: 0.1, low, high };
    match what {
        T::Mirror => wall(0.7, 0.95, 1.95), T::Curtain => wall(1.6, 0.6, 2.4), T::Picture => wall(0.8, 1.25, 1.85), T::Board => wall(1.6, 0.9, 1.9), T::Darts => wall(0.7, 1.25, 1.95), T::Fuses => wall(0.55, 1.1, 1.8), T::Poster => wall(0.7, 1.05, 1.95),
        T::Extinguisher => wall(0.3, 0.6, 1.2), T::Hollow => wall(1.2, 0.1, 2.05), T::PaintedDoor => wall(1.0, 0.1, 2.1), T::Lift => Fits::Wall { wide: 2.0, deep: 0.1, low: 0.1, high: 2.3 },
        T::Clock => Fits::Wall { wide: 0.5, deep: 0.2, low: 0.1, high: 2.1 }, T::Telephone => Fits::Wall { wide: 0.45, deep: 0.38, low: 0.1, high: 1.0 }, T::Typewriter => Fits::Wall { wide: 0.75, deep: 0.5, low: 0.1, high: 1.1 }, T::NumberRadio | T::Radio => Fits::Wall { wide: 0.65, deep: 0.38, low: 0.1, high: 1.1 }, T::RedBook => Fits::Wall { wide: 0.7, deep: 0.3, low: 0.9, high: 1.7 },
        T::Washer => Fits::Wall { wide: 0.68, deep: 0.68, low: 0.1, high: 0.9 }, T::Toilet => Fits::Wall { wide: 0.72, deep: 0.75, low: 0.1, high: 0.85 }, T::Jukebox => Fits::Wall { wide: 0.85, deep: 0.65, low: 0.1, high: 1.5 }, T::Arcade => Fits::Wall { wide: 0.8, deep: 0.85, low: 0.1, high: 1.8 }, T::Vending => Fits::Wall { wide: 1.1, deep: 0.8, low: 0.1, high: 1.9 },
        T::Cooler => Fits::Wall { wide: 0.4, deep: 0.4, low: 0.1, high: 1.25 }, T::Combination => Fits::Wall { wide: 0.9, deep: 0.8, low: 0.1, high: 1.0 }, T::Bottle => Fits::Wall { wide: 0.7, deep: 0.35, low: 0.1, high: 1.0 }, T::KeyBox => Fits::Wall { wide: 0.7, deep: 0.5, low: 0.05, high: 0.4 },
        T::Chandelier => Fits::Ceiling,
        T::Pool => Fits::Floor(1.35), T::Barrel => Fits::Floor(0.4), T::Trolley => Fits::Floor(0.55), T::Tyre => Fits::Floor(0.35), T::Chair => Fits::Floor(0.35), T::Fan | T::Candle | T::Globe | T::MusicBox => Fits::Floor(0.28), T::GasBottle => Fits::Floor(0.3),
        _ => Fits::Floor(0.25),
    }
}
/// Its back is to the wall; else its middle is so far from it.
fn back(what: T) -> f32 {
    match what { T::Washer => 0.32, T::Toilet => 0.36, T::Jukebox => 0.31, T::Arcade => 0.4, T::Vending => 0.4, T::Cooler => 0.2, T::Combination => 0.38, T::Bottle => 0.17, T::KeyBox => 0.24, _ => 0.0 }
}

impl Chunk {
    /// Something that is there already can be touched: where its foot is in the world, and which way it looks.
    pub fn offers(&mut self, what: T, foot: Vec3, yaw: f32) -> &mut Touch {
        let look = (foot.x * 13.7 + foot.z * 7.9 + foot.y * 3.1).to_bits().wrapping_mul(0x9e37_79b9) >> 7;
        self.touches.push(Touch { what, foot, yaw, look, part: None, twin: false, find: None });
        let last = self.touches.len() - 1;
        &mut self.touches[last]
    }
}

struct Kit<'a> { world: &'a World, c: &'a mut Chunk, rng: &'a mut Rng, w: Vec3, out: usize }

impl Kit<'_> {
    /// Puts it there for good: seen, hard and to be touched.
    fn puts(&mut self, what: T, foot: Vec3, yaw: f32, layer: usize) -> usize {
        let look = self.rng.below(1 << 24) as u32;
        let r = what.row();
        let at = foot - self.w;
        if r.drawn == Drawn::Still { self.c.put(layer, &shape(what, look), at + Vec3::from(pivot(what)), yaw) }
        if let Some(m) = rest(what, look) { self.c.put(layer, &m, at, yaw) }
        let solids = self.c.solids.len();
        if let Some([x, z, tall]) = r.hard { self.c.turned(foot, Vec2::new(x, z), tall, yaw) }
        if r.drawn == Drawn::Live { let thing = self.c.touches.len() as u16 + 1; for s in &mut self.c.solids[solids..] { s.thing = thing } }
        self.c.touches.push(Touch { what, foot, yaw, look, part: None, twin: false, find: None });
        self.c.touches.len() - 1
    }
    fn part(&mut self, n: usize, s: Secret, part: u8) { self.c.touches[n].part = Some((s, part)) }
    fn drawn(&mut self, m: &BlockModel, foot: Vec3, yaw: f32) { let at = foot - self.w; self.c.put(self.out, m, at, yaw) }

    /// Nothing else to use is so near.
    fn alone(&self, at: Vec3, room: f32) -> bool {
        let far = |p: Vec3, r: f32| (p.y - at.y).abs() > 1.7 || Vec2::new(p.x - at.x, p.z - at.z).length() > r;
        self.c.touches.iter().all(|t| far(t.aim(), room)) && self.c.holds.iter().all(|h| far(h.at, room)) && self.c.stations.iter().all(|s| far(s.1, room)) && self.c.pages.iter().all(|p| far(p.0, room * 0.7)) && self.c.mess.iter().all(|p| far(*p, room))
    }
    /// Whether anything is to be seen between two corners, hard or not.
    fn shows(&self, lo: Vec3, hi: Vec3) -> bool {
        let (lo, hi) = (lo - self.w, hi - self.w);
        self.c.layers.iter().flat_map(|l| &l.model.parts).any(|p| {
            let m = glam::Mat3::from_quat(p.rot);
            let half = (m.x_axis.abs() * p.size.x + m.y_axis.abs() * p.size.y + m.z_axis.abs() * p.size.z) / 2.0;
            (p.pos - half).cmplt(hi).all() && (p.pos + half).cmpgt(lo).all()
        })
    }
    /// Whether something else hangs on a wall just there that is wide enough to be in the way of one so wide.
    fn hangs(&self, wall: Vec3, wide: f32) -> bool {
        const BETWEEN: f32 = 0.08;
        self.c.touches.iter().any(|t| matches!(fits(t.what), Fits::Wall { wide: other, .. } if (t.foot.y - wall.y).abs() < 1.0 && Vec2::new(t.foot.x - wall.x, t.foot.z - wall.z).length() < (wide + other) / 2.0 + BETWEEN))
    }
    /// How far what is seen of a wall stands out beyond what is hard of it: paper, and whatever else is on it.
    /// `p` is on its hard face, `out` the way it looks.
    fn paper(&self, layer: usize, p: Vec3, out: Vec3) -> f32 {
        /// No wall is papered thicker than this (m).
        const THICK: f32 = 0.08;
        let p = p - self.w;
        let across = Vec3::ONE - out.abs();
        self.c.layers[layer].model.parts.iter().chain(&self.c.layers[0].model.parts).filter(|k| k.shape == oz_core::model::Shape::Cube && k.rot.is_near_identity()).filter_map(|k| {
            let d = k.pos - p;
            if !(d.abs() * across).cmple(k.size / 2.0).all() { return None }
            let front = d.dot(out) + (k.size / 2.0).dot(out.abs());
            (front > 0.0 && front < THICK).then_some(front)
        }).fold(0.0, f32::max)
    }
    fn doorless(&self, at: Vec3, room: f32) -> bool { self.c.gates.iter().all(|g| (g.mid.y - at.y).abs() > 2.4 || Vec2::new(g.mid.x - at.x, g.mid.z - at.z).length() > room + if g.door { DOORWAY } else { 0.4 }) }

    /// A place in a room where it can hang or stand.
    fn spot(&mut self, s: &Space, what: T) -> Option<(Vec3, f32)> {
        let near: Vec<(Vec3, Vec3, bool)> = self.c.solids.iter().filter(|k| k.max.x > s.min.x - 0.4 && k.min.x < s.max.x + 0.4 && k.max.z > s.min.z - 0.4 && k.min.z < s.max.z + 0.4 && k.max.y > s.min.y + 0.04 && k.min.y < s.min.y + s.tall - 0.1).map(|k| (k.min, k.max, k.gate > 0)).collect();
        let meets = |lo: Vec3, hi: Vec3, gates: bool| near.iter().any(|(a, b, g)| (gates || !g) && a.cmplt(hi).all() && b.cmpgt(lo).all());
        let size = s.max - s.min;
        match fits(what) {
            Fits::Wall { wide, deep, low, high } => (0..14).find_map(|_| {
                let side = self.rng.below(4);
                let (along, out) = [(Vec3::X, Vec3::Z), (Vec3::X, Vec3::NEG_Z), (Vec3::Z, Vec3::X), (Vec3::Z, Vec3::NEG_X)][side];
                let long = size.dot(along);
                let room = wide / 2.0 + 0.2;
                if long < room * 2.0 + 0.2 { return None }
                let t = self.rng.range(room, long - room);
                let edge = if out.dot(Vec3::ONE) > 0.0 { s.min } else { Vec3::new(s.max.x, s.min.y, s.max.z) };
                let base = Vec3::new(s.min.x, s.min.y, s.min.z) * along + edge * out.abs() + Vec3::Y * s.min.y + along * t;
                // Where the wall's face is: the farthest any of it stands into the room, near its edge.
                let mid = Vec3::Y * (low + high) / 2.0;
                let mid_high = mid;
                let face = near.iter().filter(|(a, b, g)| { let p = base + mid; !g && a.y < p.y && b.y > p.y && a.dot(along) < p.dot(along) + 0.05 && b.dot(along) > p.dot(along) - 0.05 }).map(|(a, b, _)| { let f = if out.dot(Vec3::ONE) > 0.0 { b.dot(out) } else { -a.dot(out.abs()) }; f - base.dot(out) }).filter(|f| (-0.3..WALL_DEEP).contains(f)).fold(f32::MIN, f32::max);
                if face < -0.3 { return None }
                let wall = base + out * face;
                // It is a wall all along it, and a little farther.
                let hard = deep > 0.3;
                let more = if hard { BESIDE } else { 0.08 };
                let top = high.min(s.tall - 0.3);
                // At every height: a window has wall under it and over it.
                let whole = [-(wide / 2.0 + more), -wide / 4.0, 0.0, wide / 4.0, wide / 2.0 + more].into_iter().all(|x| [low + 0.02, low + (top - low) / 3.0, low + (top - low) / 1.5, top].into_iter().all(|y| { let p = wall + along * x + Vec3::Y * y - out * 0.04; meets(p - 0.01, p + 0.01, false) }));
                if !whole { return None }
                let bx = |a: f32, b: f32, y0: f32, y1: f32, x: f32| { let (p, q) = (wall + along * -x + out * a + Vec3::Y * y0, wall + along * x + out * b + Vec3::Y * y1); (p.min(q), p.max(q)) };
                let (lo, hi) = bx(0.02, deep.max(0.12), low.max(0.06), high, wide / 2.0);
                if meets(lo, hi, true) || self.shows(lo, hi) || self.hangs(wall, wide) { return None }
                // One gets at it, and past it.
                let (lo, hi) = bx(deep.max(0.12), deep + PAST, 0.5, 1.6, if hard { wide / 2.0 } else { 0.25 });
                if meets(lo, hi, true) { return None }
                let foot = wall + out * (self.paper(s.layer, wall + mid_high, out) + OFF_THE_WALL + back(what));
                let at = foot + Vec3::Y * 0.9;
                // Not where the middle of the room is, for something stands there.
                let mid = (s.min + s.max) / 2.0;
                if !self.alone(at, APART.max(wide / 2.0 + 0.35)) || (hard && (!self.doorless(at, wide / 2.0) || Vec2::new(mid.x - at.x, mid.z - at.z).length() < deep + 0.7)) { return None }
                Some((foot, out.x.atan2(out.z)))
            }),
            Fits::Floor(r) => (0..12).find_map(|_| {
                if size.x < r * 2.0 + 1.0 || size.z < r * 2.0 + 1.0 { return None }
                let p = Vec3::new(self.rng.range(s.min.x + r + 0.35, s.max.x - r - 0.35), s.min.y, self.rng.range(s.min.z + r + 0.35, s.max.z - r - 0.35));
                let hard = what.row().hard.is_some();
                let room = if hard { r + PAST * 0.75 } else { r + 0.12 };
                if self.shows(p - Vec3::new(r, -0.05, r), p + Vec3::new(r, 1.2, r)) { return None }
                if meets(p - Vec3::new(room, -0.05, room), p + Vec3::new(room, 1.5, room), true) || !self.alone(p + Vec3::Y * 0.6, r + 0.55) || !self.doorless(p + Vec3::Y, r) { return None }
                let mid = (s.min + s.max) / 2.0;
                if what != T::Pool && Vec2::new(mid.x - p.x, mid.z - p.z).length() < r + 0.55 { return None }
                Some((p, if what == T::Pool { if size.x > size.z { 0.0 } else { FRAC_PI_2 } } else { self.rng.range(0.0, TAU) }))
            }),
            Fits::Ceiling => {
                let p = (s.min + s.max) / 2.0;
                let p = Vec3::new(p.x, s.min.y + s.tall - 0.2, p.z);
                (size.x > 3.0 && size.z > 3.0 && self.c.lamps.iter().all(|l| l.at.distance(p) > 1.6)).then_some((p, 0.0))
            }
        }
    }
    fn in_room(&mut self, s: &Space, what: T) -> Option<usize> {
        let (foot, yaw) = self.spot(s, what)?;
        Some(self.puts(what, foot, yaw, s.layer))
    }
    /// A note on the wall of a room, or that one near it.
    fn hint_in(&mut self, s: &Space, secret: Secret) -> bool {
        let done = (0..4).find_map(|_| self.in_room(s, T::Poster));
        if let Some(n) = done { self.part(n, secret, HINT) }
        done.is_some()
    }
    /// A board on a stick, looking that way.
    fn hint_out(&mut self, foot: Vec3, yaw: f32, secret: Secret) { let foot = self.ground(foot); let n = self.puts(T::Plaque, foot, yaw, self.out); self.part(n, secret, HINT) }
    /// On the ground, or on the pavement.
    fn ground(&self, p: Vec3) -> Vec3 {
        let y = self.c.height(p.x, p.z);
        let q = p - self.w;
        let near = q.x.min(q.z).min(CHUNK - q.x).min(CHUNK - q.z);
        let paved = self.c.land.urban() && (5.2..8.0).contains(&near);
        Vec3::new(p.x, if paved { y.max(0.0) + KERB_TALL } else { y }, p.z)
    }
    /// A free spot on the pavement: where, and the yaw that looks into the street.
    fn street(&mut self, room: f32) -> Option<(Vec3, f32)> {
        (0..16).find_map(|_| {
            let t = self.rng.range(10.0, CHUNK - 10.0);
            let (p, yaw) = [(Vec2::new(t, PAVEMENT), PI), (Vec2::new(t, CHUNK - PAVEMENT), 0.0), (Vec2::new(PAVEMENT, t), -FRAC_PI_2), (Vec2::new(CHUNK - PAVEMENT, t), FRAC_PI_2)][self.rng.below(4)];
            let at = self.w + Vec3::new(p.x, KERB_TALL, p.y);
            // The pavement itself is hard, and low.
            let clear = self.c.solids.iter().all(|s| s.max.y < KERB_TALL + 0.1 || s.min.y > 2.4 || s.min.x > at.x + room || s.max.x < at.x - room || s.min.z > at.z + room || s.max.z < at.z - room);
            let rails = self.world.rail(self.c.at) && (p.x - CHUNK / 2.0).abs() < if super::train::halt(self.world, self.c.at) { 10.5 } else { 6.5 };
            (clear && !rails && self.alone(at + Vec3::Y, room + 0.6) && self.doorless(at + Vec3::Y, room)).then_some((at, yaw))
        })
    }
    fn in_street(&mut self, what: T, room: f32) -> Option<usize> {
        let (at, yaw) = self.street(room)?;
        let yaw = if matches!(what, T::Can | T::Ball | T::Tyre | T::Trolley | T::Barrel) { self.rng.range(0.0, TAU) } else { yaw };
        Some(self.puts(what, at, yaw, self.out))
    }
    /// A level place out of doors with so much room.
    fn clearing(&mut self, room: f32) -> Option<Vec3> {
        for _ in 0..4 {
            let p = room_for(self.world, self.c, self.rng, room)?;
            let at = self.w + Vec3::new(p.x, 0.0, p.y);
            let at = Vec3::new(at.x, self.c.height(at.x, at.z), at.z);
            let flowers = self.c.scenery.iter().all(|s| s.at.distance(at) > room * 0.6 || matches!(s.what, Scenery::Grass | Scenery::Crop));
            if flowers && self.alone(at + Vec3::Y * 0.7, room + 0.5) && self.doorless(at + Vec3::Y, room) { return Some(at) }
        }
        None
    }
    /// The outside of a house: the face of a wall beside its door or anywhere, and which way it looks.
    fn facade(&mut self, home: usize, wide: f32, high: f32) -> Option<(Vec3, f32)> {
        let h = self.c.homes[home].clone();
        (0..16).find_map(|_| {
            let (along, out) = [(Vec3::X, Vec3::NEG_Z), (Vec3::X, Vec3::Z), (Vec3::Z, Vec3::NEG_X), (Vec3::Z, Vec3::X)][self.rng.below(4)];
            let size = h.max - h.min;
            let room = wide / 2.0 + 0.4;
            if size.dot(along) < room * 2.0 { return None }
            let t = self.rng.range(room, size.dot(along) - room);
            let p = h.min * along + along * t + if out.dot(Vec3::ONE) > 0.0 { h.max } else { h.min } * out.abs();
            let y = self.ground(p + out * 0.6).y;
            self.wall_at(Vec3::new(p.x, y, p.z), along, out, wide, high)
        })
    }
    /// Whether that is whole wall, seen from outside, with somewhere to stand before it.
    fn wall_at(&self, p: Vec3, along: Vec3, out: Vec3, wide: f32, high: f32) -> Option<(Vec3, f32)> {
        let is = |q: Vec3| self.c.solids.iter().any(|s| s.gate == 0 && s.min.cmplt(q).all() && s.max.cmpgt(q).all());
        // Its face is a hand's breadth further in or out.
        const IN_OR_OUT: f32 = 0.4;
        let chest = p + Vec3::Y * 1.2;
        let across = Vec3::ONE - out.abs();
        let face = self.c.solids.iter().filter(|s| s.gate == 0 && ((s.min - chest) * across).cmple(Vec3::ZERO).all() && ((s.max - chest) * across).cmpge(Vec3::ZERO).all()).map(|s| ((s.min + s.max) / 2.0 - chest).dot(out) + ((s.max - s.min) / 2.0).dot(out.abs())).filter(|d| d.abs() < IN_OR_OUT).max_by(f32::total_cmp)?;
        let p = p + out * face;
        let p = p + out * (self.paper(0, p + Vec3::Y * 1.2, out) + OFF_THE_WALL);
        let whole = [-wide / 2.0, 0.0, wide / 2.0].into_iter().all(|x| [0.4, 1.2, high].into_iter().all(|y| is(p + along * x + Vec3::Y * y - out * 0.12)));
        let clear = |q: Vec3, r: f32| self.c.solids.iter().all(|s| s.max.y < q.y + 0.3 || s.min.y > q.y + 1.6 || s.min.x > q.x + r || s.max.x < q.x - r || s.min.z > q.z + r || s.max.z < q.z - r);
        (whole && clear(p + out * 0.75, 0.4) && self.alone(p + Vec3::Y * 1.2, wide / 2.0 + 0.4)).then_some((p, out.x.atan2(out.z)))
    }
    /// The front door of a house, how wide it is, and out of it.
    fn door(&self, home: usize) -> Option<(Vec3, Vec3, f32)> {
        let h = &self.c.homes[home];
        self.c.gates.iter().find(|g| g.door && g.out != Vec3::ZERO && usize::from(g.home) == home && g.mid.y < h.min.y + 2.6).map(|g| (g.mid - Vec3::Y * g.half.y, g.out, g.half.x.max(g.half.z)))
    }
    fn chance(&mut self, p: f32) -> bool { self.rng.chance(p) }
}

/// Puts all of it into a chunk that is finished otherwise.
pub fn furnish(world: &World, c: &mut Chunk, rng: &mut Rng) {
    let w = c.corner();
    c.layers.push(super::chunk::Layer { model: BlockModel::new(), reach: SEEN_OUT + CHUNK / 2.0, middle: Vec3::new(CHUNK / 2.0, 0.5, CHUNK / 2.0) });
    let out = c.layers.len() - 1;
    grown(c);
    let mut k = Kit { world, c, rng, w, out };
    // Secrets first: they need their place more than a chair does.
    hides(&mut k);
    let spaces = k.c.spaces.clone();
    for s in &spaces {
        if s.lived_in {
            for (what, p) in [(T::Picture, 0.7), (T::Curtain, 0.5), (T::Clock, 0.2), (T::Mirror, 0.2)] { if k.chance(p) { k.in_room(s, what); } }
            continue;
        }
        for (what, p) in wants(s.room) {
            if *what == T::Fuses && k.c.touches.iter().any(|t| t.what == T::Fuses && k.c.homes[s.home].min.cmplt(t.foot).all() && k.c.homes[s.home].max.cmpgt(t.foot).all()) { continue }
            if k.chance(*p) { k.in_room(s, *what); }
        }
    }
    for h in 0..k.c.homes.len() { doorstep(&mut k, h) }
    if k.c.land.urban() { street(&mut k) } else { country(&mut k) }
}

/// What was there already and is not in any room: what grows.
fn grown(c: &mut Chunk) {
    let all: Vec<Stand> = c.scenery.clone();
    for (n, s) in all.into_iter().enumerate() {
        match of_scenery(s.what) {
            Some(T::Crop) if n % CROPS != 0 => {}
            Some(what) => { c.offers(what, s.at + Vec3::Y * 0.08, s.yaw); }
            None => {}
        }
    }
}

fn doorstep(k: &mut Kit, home: usize) {
    let sort = k.c.homes[home].sort;
    if !matches!(sort, Sort::House | Sort::Cabin | Sort::Flats | Sort::Home | Sort::Clinic) { return }
    let Some((foot, out, half)) = k.door(home) else { return };
    let along = Vec3::new(out.z, 0.0, -out.x);
    let front = k.ground(foot + out * 0.85);
    // No wider than the wall beside a door: the bell.
    if !k.c.touches.iter().any(|t| t.what == T::Doorbell && t.foot.distance(foot) < 3.0) && k.chance(0.75) { bell(k, home); }
    if k.alone(front, 0.7) && k.chance(0.7) { k.puts(T::Mat, front, out.x.atan2(out.z), k.out); }
    let clear = |k: &Kit, p: Vec3, r: f32| k.c.solids.iter().all(|s| s.max.y < p.y + 0.15 || s.min.y > p.y + 1.6 || s.min.x > p.x + r || s.max.x < p.x - r || s.min.z > p.z + r || s.max.z < p.z - r);
    for (what, p, off) in [(T::Letterbox, 0.6, 1.0), (T::Gnome, 0.4, -1.1), (T::Gnome, 0.2, -1.5), (T::Bench, 0.12, 2.0)] {
        let at = k.ground(foot + out * 1.9 + along * (off + half * f32::signum(off)));
        if sort != Sort::Clinic && k.chance(p) && clear(k, at, 0.35) && !k.shows(at + Vec3::new(-0.2, 0.05, -0.2), at + Vec3::new(0.2, 1.0, 0.2)) && k.alone(at + Vec3::Y * 0.6, 0.5) { let aside = if what == T::Gnome { k.rng.range(-0.5, 0.5) } else { 0.0 }; k.puts(what, at, out.x.atan2(out.z) + aside, k.out); }
    }
}
/// Beside the front door, on whichever side there is wall.
fn bell(k: &mut Kit, home: usize) -> Option<usize> {
    let (foot, out, half) = k.door(home)?;
    let along = Vec3::new(out.z, 0.0, -out.x).abs();
    [1.0, -1.0].into_iter().find_map(|s| {
        let p = foot + along * s * (half + 0.42) + out * 0.2;
        let (at, yaw) = k.wall_at(Vec3::new(p.x, foot.y, p.z), along, out, 0.16, 1.5)?;
        Some(k.puts(T::Doorbell, at, yaw, k.out))
    })
}

fn street(k: &mut Kit) {
    let land = k.c.land;
    let all: &[(T, f32, f32)] = match land {
        Land::City => &[(T::Vending, 0.3, 0.75), (T::PhoneBox, 0.3, 0.7), (T::Hydrant, 0.6, 0.35), (T::Bench, 0.6, 0.9), (T::DustBin, 0.8, 0.35), (T::DustBin, 0.5, 0.35), (T::Postbox, 0.4, 0.4), (T::Trolley, 0.35, 0.6), (T::Sign, 0.7, 0.3), (T::Can, 0.8, 0.2), (T::Can, 0.5, 0.2), (T::Barrel, 0.2, 0.45), (T::GasBottle, 0.2, 0.35), (T::WriteWall, 0.14, 1.2), (T::Tyre, 0.2, 0.4), (T::Valve, 0.2, 0.6), (T::Ball, 0.15, 0.2)],
        Land::Works => &[(T::Barrel, 0.8, 0.45), (T::Barrel, 0.6, 0.45), (T::GasBottle, 0.6, 0.35), (T::GasBottle, 0.5, 0.35), (T::Tyre, 0.7, 0.4), (T::Tyre, 0.4, 0.4), (T::Valve, 0.6, 0.6), (T::Hydrant, 0.5, 0.35), (T::Sign, 0.6, 0.3), (T::Can, 0.6, 0.2), (T::DustBin, 0.4, 0.35), (T::Vending, 0.15, 0.75)],
        _ => &[(T::Bench, 0.45, 0.9), (T::DustBin, 0.8, 0.35), (T::DustBin, 0.6, 0.35), (T::Hydrant, 0.4, 0.35), (T::Postbox, 0.35, 0.4), (T::Sign, 0.6, 0.3), (T::Can, 0.5, 0.2), (T::Ball, 0.35, 0.2), (T::PhoneBox, 0.12, 0.7), (T::Tyre, 0.2, 0.4), (T::Trolley, 0.12, 0.6), (T::WriteWall, 0.06, 1.2)],
    };
    for (what, p, room) in all { if k.chance(*p) { k.in_street(*what, *room); } }
    for (x, z, yaw, p) in [(6.3, 6.3, PI, 0.55), (CHUNK - 6.3, CHUNK - 6.3, 0.0, 0.35)] {
        let at = k.w + Vec3::new(x, KERB_TALL, z);
        if land == Land::City && k.chance(p) && k.alone(at + Vec3::Y, 1.2) && k.c.solids.iter().all(|s| s.max.y < 0.3 || s.min.x > at.x + 0.4 || s.max.x < at.x - 0.4 || s.min.z > at.z + 0.4 || s.max.z < at.z - 0.4) { k.puts(T::Signals, at, yaw, k.out); }
    }
    for h in 0..k.c.homes.len() { if k.chance(0.35) && let Some((at, yaw)) = k.facade(h, 0.7, 1.95) { k.puts(T::Poster, at, yaw, k.out); } }
    if land != Land::Works && k.chance(0.3) { playground(k) }
    for _ in 0..2 { if k.chance(0.4) && let Some(at) = k.clearing(0.4) { let look = k.rng.range(0.0, TAU); k.puts(if k.world.seed & 1 == 0 && land == Land::City { T::Mushrooms } else { T::Flowers }, at, look, k.out); } }
}

/// Where the children were.
fn playground(k: &mut Kit) {
    for (what, room) in [(T::Swing, 1.6), (T::SeeSaw, 1.7), (T::Slide, 1.8)] {
        if !k.chance(0.7) { continue }
        let Some(at) = k.clearing(room) else { continue };
        let yaw = k.rng.below(4) as f32 * FRAC_PI_2;
        k.puts(what, at, yaw, k.out);
        // It has another end.
        if what == T::SeeSaw { let n = k.c.touches.len(); let mut other = k.c.touches[n - 1]; other.yaw += PI; other.twin = true; k.c.touches.push(other) }
    }
}

fn country(k: &mut Kit) {
    let land = k.c.land;
    if matches!(land, Land::Settlement | Land::Kindling) {
        for (what, p) in [(T::Ball, 0.8), (T::Bench, 0.7), (T::Barrel, 0.6), (T::Can, 0.5), (T::WriteWall, 0.6)] { if k.chance(p) && let Some(at) = k.clearing(if what == T::WriteWall { 1.4 } else { 0.8 }) { let yaw = k.rng.below(4) as f32 * FRAC_PI_2; k.puts(what, at, yaw, k.out); } }
        return;
    }
    let (flowers, shrooms) = match land { Land::Woods | Land::Marsh => (2, 3), Land::Farms | Land::Hills => (3, 1), Land::Glass => (0, 2), _ => (1, 0) };
    for (what, n) in [(T::Flowers, flowers), (T::Mushrooms, shrooms)] { for _ in 0..n { if k.chance(0.6) && let Some(at) = k.clearing(0.4) { let yaw = k.rng.range(0.0, TAU); k.puts(what, at, yaw, k.out); } } }
    for (what, p, room) in [(T::Bench, 0.07, 1.0), (T::Tyre, 0.08, 0.5), (T::Barrel, 0.08, 0.5), (T::PhoneBox, 0.025, 0.9), (T::Ball, 0.04, 0.4), (T::Can, 0.1, 0.3), (T::Trolley, 0.03, 0.7), (T::Chair, 0.03, 0.6), (T::Gnome, 0.03, 0.4), (T::Swing, 0.02, 1.7)] {
        if k.chance(p) && let Some(at) = k.clearing(room) { let yaw = k.rng.range(0.0, TAU); k.puts(what, at, yaw, k.out); }
    }
}

// ---- Secrets ----

/// Whether a chunk is meant to have one: known without making it.
fn drawn_for(world: &World, s: Secret, at: IVec2, one_in: u64) -> bool { chunk_seed(world.seed ^ 0x51ed ^ ((s as u64) << 40), at).is_multiple_of(one_in) }
/// Where the lady reads numbers: only where the safe can be, too.
fn has_radio(world: &World, at: IVec2) -> bool {
    let town = |c: IVec2| world.land(c).urban() && world.land(c) != Land::Works && c != super::pit::AT && c != super::fairground::AT;
    town(at) && town(at + IVec2::X * STREETS) && drawn_for(world, Secret::NumbersOnAir, at, 5)
}

#[allow(clippy::too_many_lines)]
fn hides(k: &mut Kit) {
    let (world, at) = (k.world, k.c.at);
    let land = k.c.land;
    let spaces: Vec<Space> = k.c.spaces.iter().filter(|s| !s.lived_in).copied().collect();
    let first = |k: &Kit| -> Vec<Space> { spaces.iter().filter(|s| s.min.y < k.c.homes[s.home].min.y + 1.5).copied().collect() };
    let ground = first(k);
    let somewhere = |k: &mut Kit| -> Option<Space> { if ground.is_empty() { None } else { Some(ground[k.rng.below(ground.len())]) } };

    // ---- That are part of a place ----
    if let Some(n) = k.c.touches.iter().position(|t| t.what == T::Statue) { k.part(n, Secret::OneSalute, HINT) }
    if let Some(n) = k.c.touches.iter().position(|t| t.what == T::Scarecrow) {
        k.part(n, Secret::Scarecrow, 0);
        let t = k.c.touches[n];
        let at = t.out(Vec3::new(1.3, 0.0, 0.5));
        k.hint_out(at, t.yaw, Secret::Scarecrow);
    }
    let graves: Vec<usize> = (0..k.c.touches.len()).filter(|n| k.c.touches[*n].what == T::Grave).collect();
    if graves.len() > 8 {
        let yours = graves[k.rng.below(graves.len())];
        k.part(yours, Secret::YourGrave, 0);
        for (i, g) in graves.iter().filter(|g| **g != yours).take(5).enumerate() { let t = k.c.touches[*g]; let n = k.puts(T::GraveLight, t.out(Vec3::new(0.62, 0.0, 0.25)), 0.0, k.out); k.part(n, Secret::FiveCandles, i as u8) }
        k.hint_out(k.w + Vec3::new(30.0, 0.0, 16.6), 0.0, Secret::FiveCandles);
    }
    let mut glass: Vec<usize> = (0..k.c.touches.len()).filter(|n| k.c.touches[*n].what == T::Shard && k.c.touches[*n].look < 1000).collect();
    if glass.len() == 9 {
        // How tall each is was written into its look, in centimetres.
        glass.sort_by_key(|n| k.c.touches[*n].look);
        for (i, n) in glass.into_iter().enumerate() { k.part(n, Secret::GlassSong, i as u8); k.c.touches[n].look = i as u32 }
        k.hint_out(k.w + Vec3::new(35.0, 0.0, 35.2), 0.0, Secret::GlassSong);
    }
    for h in 0..k.c.homes.len() { if k.c.homes[h].tower && k.c.homes[h].sort != Sort::Home { thirteenth(k, h, &ground) } }

    // ---- In houses ----
    if land == Land::Kindling || drawn_for(world, Secret::RedBook, at, 11) {
        let all: Vec<Space> = if land == Land::Kindling { k.c.spaces.iter().filter(|s| k.c.homes[s.home].name == "THE LAST LIBRARY").copied().collect() } else { ground.clone() };
        for s in all { if let Some(n) = k.in_room(&s, T::RedBook) {
            // Among others, that are only books.
            let t = k.c.touches[n];
            let mut m = BlockModel::new().cube(P::Walnut, [0.0, 1.25, 0.13], [0.74, 0.03, 0.26]);
            for i in 0..9 { if i != 4 { let x = i as f32 * 0.075 - 0.3; m = m.cube([P::Petrol, P::Olive, P::Slate, P::Walnut, P::Tan][i % 5], [x, 1.38 - 0.01 * (i % 3) as f32, 0.12], [0.06, 0.25 - 0.02 * (i % 3) as f32, 0.19]) } }
            k.c.put(s.layer, &m, t.foot - k.w, t.yaw);
            k.part(n, Secret::RedBook, 0);
            if !k.hint_in(&s, Secret::RedBook) { k.hint_in_any(&k.c.spaces.clone(), s.home, Secret::RedBook) }
            break;
        } }
    }
    if drawn_for(world, Secret::HollowWall, at, 9) && let Some(s) = somewhere(k) && let Some(n) = k.in_room(&s, T::Hollow) { k.part(n, Secret::HollowWall, 0); if !k.hint_in(&s, Secret::HollowWall) { k.hint_in_any(&ground, s.home, Secret::HollowWall) } }
    if drawn_for(world, Secret::ShyMirror, at, 9) && let Some(s) = somewhere(k) && let Some(n) = k.in_room(&s, T::Mirror) { k.part(n, Secret::ShyMirror, 0); if !k.hint_in(&s, Secret::ShyMirror) { k.hint_in_any(&ground, s.home, Secret::ShyMirror) } }
    if has_radio(world, at) {
        let done = ground.iter().find_map(|s| k.in_room(s, T::NumberRadio));
        if let Some(n) = done { k.part(n, Secret::NumbersOnAir, HINT) } else if let Some((p, yaw)) = k.street(0.5) { let n = k.puts(T::NumberRadio, p, yaw, k.out); k.part(n, Secret::NumbersOnAir, HINT) }
    }
    if has_radio(world, at - IVec2::X * STREETS) {
        let done = ground.iter().find_map(|s| k.in_room(s, T::Combination));
        if let Some(n) = done { k.part(n, Secret::NumbersOnAir, 0) } else if let Some((p, yaw)) = k.street(0.6) { let n = k.puts(T::Combination, p, yaw, k.out); k.part(n, Secret::NumbersOnAir, 0) }
    }
    if drawn_for(world, Secret::OneCupADay, at, 5) && let Some(n) = k.c.touches.iter().position(|t| t.what == T::Plant && k.c.homes.iter().any(|h| h.sort != Sort::Home && h.min.cmplt(t.foot).all() && h.max.cmpgt(t.foot).all())) {
        let foot = k.c.touches[n].foot;
        if let Some(s) = spaces.iter().find(|s| foot.cmpge(s.min - 0.2).all() && foot.x < s.max.x && foot.z < s.max.z && foot.y < s.min.y + 1.0).copied() && k.hint_in(&s, Secret::OneCupADay) { k.part(n, Secret::OneCupADay, 0) }
    }
    // ---- At doors ----
    let lonely: Vec<usize> = (0..k.c.homes.len()).filter(|h| matches!(k.c.homes[*h].sort, Sort::House | Sort::Cabin)).collect();
    if !lonely.is_empty() {
        let h = lonely[k.rng.below(lonely.len())];
        if drawn_for(world, Secret::KeyUnderMat, at, 5) && let Some((foot, out, half)) = k.door(h) {
            let along = Vec3::new(out.z, 0.0, -out.x);
            if let Some(n) = ground.iter().filter(|s| s.home == h).find_map(|s| k.in_room(s, T::KeyBox)) {
                k.part(n, Secret::KeyUnderMat, 1);
                let mat = k.ground(foot + out * 0.85);
                let n = k.puts(T::Mat, mat, out.x.atan2(out.z), k.out);
                k.part(n, Secret::KeyUnderMat, 0);
                k.hint_out(foot + out * 1.7 + along * (half + 0.7), out.x.atan2(out.z), Secret::KeyUnderMat);
            }
        } else if drawn_for(world, Secret::KnockTwice, at, 5) && let Some((foot, out, half)) = k.door(h) && let Some(n) = bell(k, h) {
            k.part(n, Secret::KnockTwice, 0);
            let along = Vec3::new(out.z, 0.0, -out.x);
            k.hint_out(foot + out * 1.7 - along * (half + 0.7), out.x.atan2(out.z), Secret::KnockTwice);
        } else if drawn_for(world, Secret::ThirdGnome, at, 4) && let Some((foot, out, half)) = k.door(h) {
            // Two before the house; the third behind it, against the wall.
            let along = Vec3::new(out.z, 0.0, -out.x);
            let home = k.c.homes[h].clone();
            let mid = (home.min + home.max) / 2.0;
            let deep = (home.max - home.min).dot(out.abs()) / 2.0;
            let back = [0.0, 1.5, -1.5, 3.0, -3.0].into_iter().map(|x| k.ground(Vec3::new(mid.x, 0.0, mid.z) - out * (deep + 0.5) + along * x)).find(|p| { let r = 0.22; k.c.solids.iter().all(|s| s.max.y < p.y + 0.15 || s.min.y > p.y + 1.0 || s.min.x > p.x + r || s.max.x < p.x - r || s.min.z > p.z + r || s.max.z < p.z - r) && !super::finds::taken(k.c, Vec2::new(p.x, p.z), r) });
            if let Some(p) = back {
                let yaw = out.x.atan2(out.z);
                for (i, p, yaw) in [(0, k.ground(foot + out * 1.8 + along * (half + 0.8)), yaw), (1, k.ground(foot + out * 1.8 - along * (half + 0.8)), yaw), (2, p, yaw + PI)] { let n = k.puts(T::Gnome, p, yaw, k.out); k.part(n, Secret::ThirdGnome, i) }
                k.hint_out(foot + out * 2.0 + along * (half + 1.6), yaw, Secret::ThirdGnome);
            }
        }
    }
    // ---- In the street ----
    if land == Land::City {
        if drawn_for(world, Secret::DoorAtDusk, at, 6) && !k.c.homes.is_empty() { let h = k.rng.below(k.c.homes.len()); if let Some((p, yaw)) = k.facade(h, 1.1, 2.1) { let n = k.puts(T::PaintedDoor, p, yaw, k.out); k.part(n, Secret::DoorAtDusk, 0); let t = k.c.touches[n]; k.hint_out(t.out(Vec3::new(0.95, 0.0, 0.35)), yaw, Secret::DoorAtDusk) } }
        if drawn_for(world, Secret::GreenMan, at, 6) { let p = k.w + Vec3::new(CHUNK - 6.3, KERB_TALL, 6.3); if k.alone(p + Vec3::Y, 1.2) { let n = k.puts(T::Signals, p, PI, k.out); k.part(n, Secret::GreenMan, 0); k.hint_out(p + Vec3::new(-1.1, 0.0, 0.4), PI, Secret::GreenMan) } }
    }
    if land.urban() && land != Land::Works {
        for (s, what, one_in, room) in [(Secret::OwesYou, T::Vending, 7, 1.0), (Secret::FortyOne, T::Bench, 9, 1.3)] {
            if drawn_for(world, s, at, one_in) && let Some((p, yaw)) = k.street(room) { let n = k.puts(what, p, yaw, k.out); k.part(n, s, 0); let t = k.c.touches[n]; k.hint_out(t.out(Vec3::new(if what == T::Bench { 1.25 } else { 0.95 }, 0.0, 0.1)), yaw, s) }
        }
        for (s, one_in) in [(Secret::StillDelivers, 5), (Secret::NineForty, 8)] {
            if drawn_for(world, s, at, one_in) && !k.c.homes.is_empty() {
                let h = k.rng.below(k.c.homes.len());
                if let Some((p, yaw)) = k.facade(h, 0.7, 1.95) { let n = k.puts(T::Poster, p, yaw, k.out); k.part(n, s, HINT); k.in_street(T::PhoneBox, 0.7); }
            }
        }
        if drawn_for(world, Secret::HighScore, at, 6) && let Some((p, yaw)) = k.street(0.9) { let n = k.puts(T::Arcade, p, yaw, k.out); let t = k.c.touches[n]; k.hint_out(t.out(Vec3::new(0.85, 0.0, 0.1)), yaw, Secret::HighScore) }
        if drawn_for(world, Secret::WallAnswers, at, 8) && let Some((p, yaw)) = k.street(1.5) { let n = k.puts(T::WriteWall, p, yaw, k.out); let t = k.c.touches[n]; k.hint_out(t.out(Vec3::new(1.45, 0.0, 0.1)), yaw, Secret::WallAnswers) }
        if drawn_for(world, Secret::DuckTrail, at, 7) {
            // From one corner of the block along the kerb: each can be seen from the one before.
            let mut n = 0;
            for i in 0..30 {
                if n == 5 { break }
                let p = k.w + Vec3::new(11.0 + i as f32 * 1.4, KERB_TALL, 6.2);
                let far = n == 0 || k.c.touches.last().is_some_and(|t| t.foot.distance(p) > 5.0);
                let clear = k.c.solids.iter().all(|s| s.max.y < 0.3 || s.min.x > p.x + 0.25 || s.max.x < p.x - 0.25 || s.min.z > p.z + 0.25 || s.max.z < p.z - 0.25);
                if far && clear && k.alone(p, 0.5) && !(world.rail(at) && (p.x - k.w.x - 32.0).abs() < 6.5) { let d = k.puts(T::Duck, p, FRAC_PI_2, k.out); k.part(d, Secret::DuckTrail, n); n += 1 }
            }
            if n < 5 { for t in &mut k.c.touches { if t.part.is_some_and(|p| p.0 == Secret::DuckTrail) { t.part = None } } } else { k.hint_out(k.w + Vec3::new(10.0, 0.0, 7.0), PI, Secret::DuckTrail) }
        }
        return;
    }
    if matches!(land, Land::Settlement | Land::Kindling | Land::Works) { return }
    // ---- Out in the country: one at most, for each needs room ----
    let all = [(Secret::LonelySeat, 26_u64, 1.3), (Secret::StepsToNowhere, 22, 3.6), (Secret::FourSisters, 22, 2.6), (Secret::LostSong, 24, 1.7), (Secret::FourBells, 24, 2.8)];
    for (s, one_in, room) in all {
        if !drawn_for(world, s, at, one_in) { continue }
        let Some(p) = k.clearing(room) else { continue };
        let on = |k: &Kit, x: f32, z: f32| k.ground(p + Vec3::new(x, 0.0, z));
        match s {
            Secret::LonelySeat => { let n = k.puts(T::Toilet, p, 0.0, k.out); k.part(n, s, 0); k.drawn(&BlockModel::new().cube(P::Tile, [0.0, 0.01, 0.0], [1.6, 0.04, 1.6]).cube(P::Walnut, [-0.75, 0.6, -0.6], [0.05, 1.2, 0.05]).cube(P::Cream, [-0.62, 0.95, -0.6], [0.2, 0.14, 0.14]), p, 0.0); k.hint_out(p + Vec3::new(1.05, 0.0, 0.2), 0.0, s) }
            Secret::StepsToNowhere => {
                for i in 0..14 { let q = on(k, (i as f32 * 0.7).sin() * 0.25, 3.0 - i as f32 * 0.4); k.drawn(&BlockModel::new().cube(P::Dark, [if i % 2 == 0 { 0.1 } else { -0.1 }, 0.012, 0.0], [0.1, 0.014, 0.27]), q, 0.0) }
                let q = on(k, 0.0, -2.7);
                let n = k.puts(T::LastStep, q, 0.0, k.out);
                k.part(n, s, 0);
                k.hint_out(p + Vec3::new(0.9, 0.0, 3.2), 0.0, s);
            }
            Secret::FourSisters => { for i in 0..4 { let q = on(k, i as f32 * 1.1 - 1.65, 0.0); let n = k.puts(T::OldLamp, q, 0.0, k.out); k.part(n, s, i) } k.hint_out(p + Vec3::new(0.0, 0.0, 1.5), 0.0, s) }
            Secret::LostSong => {
                let n = k.puts(T::Organ, p, 0.0, k.out);
                k.part(n, s, 0);
                k.drawn(&BlockModel::new().cube(P::Rock, [0.0, 0.9, -0.8], [2.8, 1.8, 0.24]).cube(P::Rock, [-1.2, 2.1, -0.8], [0.5, 0.7, 0.24]).cone(P::Cream, [0.85, 0.05, 0.6], [0.09, 0.2, 0.09]).cylinder(P::Glow, [0.85, 0.22, 0.6], [0.03, 0.08, 0.03]), p, 0.0);
                k.c.turned(p - Vec3::Z * 0.8, Vec2::new(1.4, 0.12), 1.8, 0.0);
                k.c.lamps.push(Lamp { at: p + Vec3::new(0.85, 0.5, 0.7), rgb: [1.0, 0.6, 0.26], power: 0.5, reach: 7.0, flickers: true });
                k.hint_out(p + Vec3::new(-1.25, 0.0, 0.5), 0.0, s);
            }
            Secret::FourBells => { for i in 0..4 { let q = on(k, i as f32 * 1.3 - 1.95, 0.0); let n = k.puts(T::HandBell, q, 0.0, k.out); k.part(n, s, i) } k.hint_out(p + Vec3::new(0.0, 0.0, 1.9), 0.0, s) }
            _ => {}
        }
        break;
    }
}

impl Kit<'_> {
    /// Somewhere else in the same house, if the room itself is full.
    fn hint_in_any(&mut self, spaces: &[Space], home: usize, s: Secret) { let all: Vec<Space> = spaces.iter().filter(|r| r.home == home).copied().collect(); for r in all { if self.hint_in(&r, s) { return } } if let Some((p, yaw)) = self.facade(home, 0.7, 1.95) { let n = self.puts(T::Poster, p, yaw, self.out); self.part(n, s, HINT) } }
}

/// The floor that is not on the plan: a lift in the hall, and a room on the roof without a door.
fn thirteenth(k: &mut Kit, home: usize, ground: &[Space]) {
    let h = k.c.homes[home].clone();
    let below: Vec<Space> = ground.iter().filter(|s| s.home == home).copied().collect();
    let Some(n) = below.iter().find_map(|s| (0..3).find_map(|_| k.in_room(s, T::Lift))) else { return };
    let top = h.max.y - 2.5;
    let (lo, hi) = (h.min + BOXROOM + 0.5, h.max - BOXROOM - 0.5);
    let throne = k.c.throne;
    let spot = [(lo.x, hi.z), (hi.x, hi.z), (hi.x, lo.z), (lo.x, lo.z), ((lo.x + hi.x) / 2.0, hi.z), ((lo.x + hi.x) / 2.0, lo.z), (lo.x, (lo.z + hi.z) / 2.0)].into_iter().map(|(x, z)| Vec3::new(x, top, z)).find(|p| {
        let r = BOXROOM + 0.25;
        k.c.solids.iter().all(|s| s.max.y < top + 0.02 || s.min.y > top + BOXROOM_TALL || s.min.x > p.x + r || s.max.x < p.x - r || s.min.z > p.z + r || s.max.z < p.z - r)
            // A floor under all of it.
            && [(-r, -r), (r, -r), (-r, r), (r, r), (0.0, 0.0)].into_iter().all(|(x, z)| k.c.solids.iter().any(|s| (s.max.y - top).abs() < 0.03 && s.min.x < p.x + x && s.max.x > p.x + x && s.min.z < p.z + z && s.max.z > p.z + z))
            && throne.is_none_or(|t| t.distance(*p) > BOXROOM + 2.2)
    });
    let Some(p) = spot else { return };
    k.part(n, Secret::Thirteen, 0);
    let (q, r, t) = (p - k.w, BOXROOM, 0.14);
    for (a, b) in [(Vec3::new(-r, 0.0, -r), Vec3::new(r, BOXROOM_TALL, -r + t)), (Vec3::new(-r, 0.0, r - t), Vec3::new(r, BOXROOM_TALL, r)), (Vec3::new(-r, 0.0, -r + t), Vec3::new(-r + t, BOXROOM_TALL, r - t)), (Vec3::new(r - t, 0.0, -r + t), Vec3::new(r, BOXROOM_TALL, r - t)), (Vec3::new(-r - 0.1, BOXROOM_TALL, -r - 0.1), Vec3::new(r + 0.1, BOXROOM_TALL + 0.12, r + 0.1))] { k.c.block(0, P::Bone, q + a, q + b) }
    let inner = r - t;
    k.c.layers.push(super::chunk::Layer { model: BlockModel::new(), reach: 12.0, middle: q + Vec3::Y });
    let layer = k.c.layers.len() - 1;
    // The sun, as somebody remembered it.
    let mut m = BlockModel::new().cube(P::Walnut, [0.0, 1.45, 0.015], [1.3, 1.0, 0.03]).cube(P::Haze, [0.0, 1.45, 0.034], [1.18, 0.88, 0.01]).cube(P::Leaf, [0.0, 1.14, 0.04], [1.18, 0.26, 0.01]).ball(P::Glow, [0.2, 1.62, 0.04], [0.3, 0.3, 0.03]).cube(P::Walnut, [0.0, 1.45, 0.05], [0.04, 0.88, 0.01]);
    for i in 0..10 { let a = i as f32 * TAU / 10.0; m = m.segment(P::Mustard, [0.2 + a.cos() * 0.2, 1.62 + a.sin() * 0.2, 0.045], [0.2 + a.cos() * 0.27, 1.62 + a.sin() * 0.27, 0.045], 0.018) }
    k.c.put(layer, &m, q + Vec3::Z * -inner, 0.0);
    k.c.put(layer, &BlockModel::new().cube(P::Rose, [0.0, 0.01, 0.0], [2.0, 0.02, 1.7]).cube(P::Mustard, [0.0, 0.015, 0.0], [1.6, 0.02, 1.3]).cylinder(P::Glow, [0.0, BOXROOM_TALL - 0.06, 0.0], [0.16, 0.1, 0.16]).cube(P::Walnut, [0.9, 0.31, -1.1], [0.7, 0.59, 0.45]).cube(P::Dark, [0.9, 0.86, -1.1], [0.6, 0.5, 0.42]), q, 0.0);
    k.c.lamps.push(Lamp { at: p + Vec3::Y * (BOXROOM_TALL - 0.35), rgb: [1.0, 0.75, 0.4], power: 0.5, reach: 7.0, flickers: false });
    k.c.turned(p + Vec3::new(0.9, 0.0, -1.1), Vec2::new(0.35, 0.22), 1.1, 0.0);
    k.c.offers(T::Television, p + Vec3::new(0.9, 0.12, -1.1), 0.0);
    k.puts(T::Chair, p + Vec3::new(0.3, 0.02, 0.2), PI, layer);
    let n = k.puts(T::Lift, p + Vec3::new(0.0, 0.0, inner - OFF_THE_WALL), PI, layer);
    k.part(n, Secret::Thirteen, 1);
    for s in &below { if k.hint_in(s, Secret::Thirteen) { return } }
    k.hint_in_any(ground, home, Secret::Thirteen);
}

// ---- What the rest of the land is full of: each has its line, or says why not ----

/// What something that is everywhere is; nothing: one walks through it, or it is a stone.
pub fn of_scenery(s: Scenery) -> Option<T> {
    match s {
        Scenery::Pine | Scenery::Birch | Scenery::DeadTree | Scenery::Snag => Some(T::Tree),
        Scenery::Stump => Some(T::Stump),
        Scenery::Crop => Some(T::Crop),
        Scenery::Shard => Some(T::Shard),
        // Stones are climbed, and grass is only grass.
        Scenery::Rock | Scenery::Boulder | Scenery::Bush | Scenery::Grass | Scenery::Reed => None,
    }
}

type Laid = (T, [f32; 3], f32);

/// What can be used of a scene out of doors, where in it, and which way it looks. Those who stand and sit in
/// them are there by themselves.
pub fn of_out(o: Out) -> &'static [Laid] {
    match o {
        Out::Queue => &[], // Only people, and what they carry.
        Out::BusStop => &[(T::Bench, [0.0, 0.0, 0.2], PI), (T::Sign, [2.1, 0.0, -0.5], 0.0)],
        Out::Sunset => &[(T::Chair, [-1.9, -0.05, 0.0], PI), (T::Chair, [0.2, -0.05, 0.0], PI)],
        Out::Birthday => &[(T::Chair, [-0.6, 0.0, 0.75], PI), (T::Chair, [0.6, 0.0, 0.75], PI), (T::Chair, [-0.6, 0.0, -0.75], 0.0), (T::Chair, [0.6, 0.0, -0.75], 0.0), (T::Table, [0.0, 0.0, -0.1], PI)],
        Out::School => &[(T::Board, [0.0, 0.0, -2.56], 0.0), (T::Bear, [0.0, 0.6, 0.9], 0.0)],
        Out::Wedding => &[(T::Chair, [-0.9, 0.0, -0.4], PI), (T::Chair, [1.0, 0.0, -0.4], PI), (T::Chair, [-1.5, 0.0, -0.4], PI)],
        Out::Roadblock => &[(T::Sign, [2.6, -0.4, 0.3], 0.0), (T::Gong, [0.0, -0.4, -1.0], 0.0)],
        Out::Crash => &[(T::Wreck, [0.0, 0.0, -0.4], 0.0)],
        Out::OneApart => &[(T::Chair, [1.666, 0.0, 0.338], PI / 2.0 - 0.2 + PI), (T::Chair, [-1.457, 0.0, 0.876], PI / 2.0 - 2.6 + PI)],
        Out::Shrine => &[(T::Picture, [0.9, -0.6, -1.06], 0.0)],
        Out::ChalkSun => &[(T::WriteWall, [0.0, -1.3, 0.2], 0.0)],
        Out::Protest => &[(T::Sign, [-0.7, -0.6, 0.0], 0.2)],
        Out::Booth => &[(T::Gong, [0.55, 0.0, 0.3], PI)],
        Out::Piano => &[], // The piano is a station.
        Out::Phone => &[(T::PhoneBox, [0.0, 0.0, 0.0], PI)],
        Out::Dog => &[(T::Grave, [0.0, 0.0, -0.6], 0.0)],
        Out::Laundry => &[(T::Basket, [1.4, -0.2, 0.7], 0.0)],
        Out::Swing => &[(T::Bear, [-0.7, 0.4, 0.0], 0.0)],
        Out::ThisWay => &[(T::Sign, [-1.4, -0.6, -2.6], 0.0), (T::Pram, [0.0, 0.0, -1.2], 0.0), (T::Pram, [0.0, 0.0, 1.5], 0.0)],
        Out::Bulbs => &[(T::Sign, [1.5, -0.6, 0.6], 0.3), (T::Tree, [0.0, 0.0, 0.0], 0.0)],
        Out::Chess => &[(T::Table, [0.0, 0.0, 0.0], FRAC_PI_2)],
        Out::Boat => &[(T::Gong, [0.6, -0.6, -0.9], FRAC_PI_2)],
        Out::Photo => &[(T::Gong, [0.0, 0.2, 1.5], PI)],
        Out::Dancers => &[(T::MusicBox, [1.5, 0.0, -0.6], 0.5)],
    }
}

/// The same for a scene in a room.
pub fn of_in(i: In) -> &'static [Laid] {
    match i {
        In::Camp => &[(T::Board, [-0.1, -0.85, -0.93], 0.0)],
        In::TwoPlates => &[(T::Chair, [0.0, 0.0, -0.62], 0.0), (T::Table, [0.2, 0.0, 0.0], FRAC_PI_2)],
        In::Crib => &[(T::Bear, [0.0, 0.4, 0.2], 0.0), (T::Pram, [-0.2, 0.0, -0.3], -FRAC_PI_2)],
        In::Boxes => &[(T::Box, [0.0, 0.0, 0.25], 0.0)],
        In::HoldingOn => &[],
        In::TrainSet => &[(T::Gong, [0.0, -1.0, 0.0], 0.0)],
        In::Machine => &[],
        // Its glass is a little higher than that of a set in a house.
        In::Watching => &[(T::Television, [0.0, 0.08, -0.75], 0.0)],
        In::String_ => &[(T::Board, [0.0, -0.1, -0.5], 0.0)],
        In::Candles => &[(T::Picture, [0.0, -1.35, 0.0], 0.2)],
        In::Mirror => &[(T::Mirror, [0.0, -0.3, -0.56], 0.0)],
        In::Blocks => &[(T::Bear, [0.6, 0.0, 0.2], -0.7)],
    }
}

/// What of a scene can be touched, where it was put; `at` in the chunk's own metres.
pub fn scene(c: &mut Chunk, at: Vec3, yaw: f32, all: &[Laid]) {
    let w = c.corner();
    for (what, p, turn) in all {
        let q = w + at + glam::Quat::from_rotation_y(yaw) * Vec3::from(*p);
        c.offers(*what, q, yaw + turn).twin = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{places::Places, touch::How};
    use std::collections::{BTreeMap, BTreeSet};

    /// Every line of the table is somewhere in the land, and every secret, with its hint near it.
    #[test]
    fn everything_there_is_can_be_come_across() {
        let _ = How::Tap;
        let mut seen: BTreeSet<T> = BTreeSet::new();
        let mut parts: BTreeMap<Secret, (usize, usize)> = BTreeMap::new();
        for seed in [1, 44, 9] {
            let mut places = Places::new(seed);
            for x in -13..13 { for z in -13..13 {
                let c = places.chunk(IVec2::new(x, z));
                for t in &c.touches { seen.insert(t.what); if let Some((s, n)) = t.part { let e = parts.entry(s).or_default(); if n == HINT { e.1 += 1 } else { e.0 += 1 } } }
                for t in &c.touches { assert!(t.foot.is_finite() && t.foot.x >= c.corner().x - 3.0 && t.foot.x <= c.corner().x + CHUNK + 3.0, "{:?} at {} is outside its chunk", t.what, t.foot) }
            } }
        }
        let gone: Vec<T> = crate::data::touch::TABLE.iter().map(|r| r.what).filter(|t| !seen.contains(t) && *t != T::Niche).collect();
        assert!(gone.is_empty(), "nowhere in the land: {gone:?}");
        for t in &crate::data::secrets::TALES {
            let (things, hints) = parts.get(&t.what).copied().unwrap_or_default();
            let told = !matches!(t.what, Secret::YourGrave);
            assert!(!told || hints > 0, "{:?} has no hint anywhere", t.what);
            let has = !matches!(t.what, Secret::StillDelivers | Secret::NineForty | Secret::HighScore | Secret::WallAnswers | Secret::OneSalute);
            assert!(!has || things > 0, "{:?} is nowhere", t.what);
        }
        eprintln!("{parts:?}");
    }

    /// What has its back to a wall is not in it, and is no wider than the room that is looked for.
    #[test]
    fn nothing_on_a_wall_is_in_the_wall() {
        /// Metres a leg or a frame may be let into the paper, or stand out to the sides.
        const LET_IN: f32 = 0.004;
        const ASIDE: f32 = 0.04;
        let mut bad = Vec::new();
        for r in &crate::data::touch::TABLE {
            let Fits::Wall { wide, .. } = fits(r.what) else { continue };
            for look in 0..12 {
                let still = rest(r.what, look).unwrap_or_default();
                let moves = shape(r.what, look);
                let all = [(moves, Vec3::from(pivot(r.what))), (still, Vec3::ZERO)];
                for (m, at) in all { let Some((lo, hi)) = m.bounds() else { continue }; if lo.z + at.z + back(r.what) < -LET_IN || (r.what != T::Curtain && lo.x.abs().max(hi.x.abs()) > wide / 2.0 + ASIDE) { bad.push(format!("{:?} {look}: {lo} to {hi}, and {at}", r.what)); break } }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// Nothing that was put here lies in the plane of a wall, a floor or its neighbor, and nothing is there twice.
    #[test]
    fn nothing_put_here_flickers_against_what_is_there() {
        /// Metres round a thing in which something may lie against it.
        const ROUND_IT: f32 = 4.0;
        let mut bad: BTreeMap<String, usize> = BTreeMap::new();
        let mut first: Vec<String> = Vec::new();
        for seed in [1, 44] {
            let mut places = Places::new(seed);
            for (x, z) in (-6..6).flat_map(|x| (-6..6).map(move |z| (x, z))) {
                let c = places.chunk(IVec2::new(x, z));
                for (n, t) in c.touches.iter().enumerate() {
                    // It was drawn by whoever put it there, or is the other end of one thing.
                    if t.twin { continue }
                    if c.touches[..n].iter().any(|o| o.what == t.what && o.foot.distance(t.foot) < 0.05 && o.part == t.part && !o.twin) { *bad.entry(format!("{:?} is there twice", t.what)).or_default() += 1 }
                    if t.what.row().drawn == crate::data::touch::Drawn::Already { continue }
                    let turn = glam::Quat::from_rotation_y(t.yaw);
                    let mine: Vec<_> = shape(t.what, t.look).parts.into_iter().map(|mut p| { p.pos += Vec3::from(pivot(t.what)); p }).chain(rest(t.what, t.look).into_iter().flat_map(|m| m.parts)).map(|mut p| { p.pos = turn * p.pos; p.rot = turn * p.rot; p }).collect();
                    // What stands still is in the chunk's own model already.
                    let own = |p: &oz_core::model::Part| mine.iter().any(|m| m.pos.distance(p.pos) < 0.01 && m.paint == p.paint);
                    let near = c.layers.iter().flat_map(|l| &l.model.parts).filter_map(|p| { let mut p = *p; p.pos += c.corner() - t.foot; (p.pos.length() < ROUND_IT + p.size.max_element() / 2.0 && !own(&p)).then_some(p) });
                    let mut all = mine.clone();
                    all.extend(near);
                    for (a, b) in oz_core::flush::fights(&all, oz_core::flush::MODEL_GAP) {
                        if (a < mine.len()) != (b < mine.len()) { let (a, b) = (a.min(b), a.max(b)); *bad.entry(format!("{:?}: its {:?} and the {:?} there", t.what, all[a].paint, all[b].paint)).or_insert_with(|| { first.push(format!("seed {seed}: {:?} {} yaw {:.2} | {:?} {} {} | {:?} {} {}", t.what, t.foot, t.yaw, all[a].paint, all[a].pos, all[a].size, all[b].paint, all[b].pos, all[b].size)); 0 }) += 1 }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?} {first:#?}");
    }
}
