//! How everything there is to come across is built: each from its middle, with its face to +z, on ground
//! that was made level for it.

use super::{
    chunk::{Chunk, Holds, Layer},
    finds::Head,
    tableaux::{Set, bear, chair, letters, table},
};
use crate::data::{bodies::{self, Stance, dances, kneels, lies, looks_up, man, reaches, sits, slumps, stands}, finds::{Find, Where}, foes::Kind, stuff::Rare};
use glam::{Quat, Vec3};
use oz_core::{model::{BlockModel, Paint as P}, rng::Rng};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// How near the small ones have to be to be drawn. The large ones are drawn from as far as the land is.
const REACH: f32 = 95.0;
/// A step of a stair: so high, and so far on.
const RISE: f32 = 0.34;
const TREAD: f32 = 0.36;
/// Half as wide as the ring of steps round a tower, and how many there are on a side of it.
const RING: f32 = 2.6;
const PER_SIDE: usize = 14;
/// Half as wide as what those steps lead up to: they pass by on all sides of it.
const TOP: f32 = 2.0;
/// How many steps go up to a lamp, and to a lookout.
const TO_LAMP: usize = 58;
const TO_LOOKOUT: usize = 35;
/// Where the rope from a lookout begins and ends, for one's feet.
pub const ROPE_ENDS: ([f32; 3], [f32; 3]) = ([0.0, TO_LOOKOUT as f32 * RISE + 0.5, -2.5], [0.0, 0.15, -16.0]);
/// How far over one's feet the rope is.
const ROPE_OVER: f32 = 2.15;
/// Where the lamp of the lighthouse is, the hub of the mill's sails, and the picture of the drive-in.
pub const LAMP_UP: f32 = TO_LAMP as f32 * RISE + 1.35;
pub const HUB: [f32; 3] = [0.0, 8.4, 2.75];
pub const PICTURE: [f32; 3] = [0.0, 5.2, -11.8];

const WARM: [f32; 3] = [1.0, 0.62, 0.28];
const RED: [f32; 3] = [1.0, 0.2, 0.12];
const COOL: [f32; 3] = [0.62, 0.84, 1.0];

fn b() -> BlockModel { BlockModel::new() }

impl Set<'_> {
    /// A block that is both seen and hard. Everything here stands at a quarter turn, so it fits exactly.
    fn block(&mut self, paint: P, min: [f32; 3], max: [f32; 3]) {
        let (a, b) = (self.to(Vec3::from(min)), self.to(Vec3::from(max)));
        self.c.block(self.layer, paint, a.min(b), a.max(b));
    }
    /// One that is only seen: high up, or as thin as a carpet.
    fn seen(&mut self, paint: P, min: [f32; 3], max: [f32; 3]) {
        let (a, b) = (self.to(Vec3::from(min)), self.to(Vec3::from(max)));
        self.c.seen(self.layer, paint, a.min(b), a.max(b));
    }
    /// A hand goes here.
    fn touch(&mut self, p: [f32; 3]) {
        let n = self.c.finds.len().saturating_sub(1) as u8;
        let at = self.to(Vec3::from(p)) + self.c.corner();
        self.c.offers(crate::data::touch::Touchy::Handle, at, 0.0).find = Some(n);
    }
    /// A page that says something in particular.
    fn reads(&mut self, p: [f32; 3], note: u16) {
        let at = self.to(Vec3::from(p)) + self.c.corner();
        self.c.pages.push((at, note));
    }
    /// Somebody whose head is not still for ever: whoever draws them draws that.
    fn minds(&mut self, s: &Stance, p: [f32; 3], yaw: f32, nods: f32) {
        let (paint, look) = (self.rng.below(8) as u8, self.rng.below(7) as u32);
        let mut n = bodies::person(paint, look);
        let (at, _) = n.place(s)[man::HEAD];
        n.limbs[man::HEAD].model = b();
        self.body(&n, s, p, yaw);
        let at = self.to(Vec3::from(p) + Quat::from_rotation_y(yaw) * at) + self.c.corner();
        let head = Head { at, yaw: self.yaw + yaw, nods, paint, look };
        if let Some(f) = self.c.finds.last_mut() { f.heads.push(head) }
    }
    /// Steps that lead up along -z, solid to the ground, from the middle of the lowest one. Says how high they go.
    fn stairs(&mut self, paint: P, from: [f32; 3], steps: usize, wide: f32) -> f32 {
        for i in 0..steps {
            let (z, y) = (from[2] - i as f32 * TREAD, from[1] + (i + 1) as f32 * RISE);
            self.block(paint, [from[0] - wide / 2.0, from[1] - 0.1, z - TREAD], [from[0] + wide / 2.0, y, z]);
        }
        from[1] + steps as f32 * RISE
    }
    /// Steps round the outside of something square, and what they lead up to. Says how high that is.
    fn winds_up(&mut self, tread: P, floor: P, steps: usize) -> f32 {
        let ring = [[-RING, -RING], [RING, -RING], [RING, RING], [-RING, RING]];
        for s in 0..steps {
            let t = s as f32 / PER_SIDE as f32;
            let (n, f) = (t as usize % 4, t.fract());
            let (a, b) = (ring[n], ring[(n + 1) % 4]);
            let (x, z) = (a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f);
            let y = RISE * (s + 1) as f32;
            // Alternately a hair apart, for they overlap at the corners.
            self.block(tread, [x - 0.62, y - 0.1, z - 0.62], [x + 0.62, y, z + 0.62]);
            // Each stands on the one below.
            self.seen(P::Iron, [x - 0.05, y - RISE - 0.02, z - 0.05], [x + 0.05, y - 0.1, z + 0.05]);
        }
        let y = RISE * steps as f32;
        self.block(floor, [-TOP, y - 0.12, -TOP], [TOP, y, TOP]);
        y
    }
    fn crate_at(&mut self, p: [f32; 3], least: Rare) {
        self.put(&b().cube(P::Olive, [0.0, 0.33, 0.0], [0.84, 0.62, 0.56]).cube(P::Walnut, [0.0, 0.67, 0.0], [0.88, 0.08, 0.6]).cube(P::Iron, [0.0, 0.45, 0.29], [0.14, 0.16, 0.05]), p, 0.0);
        self.hold([p[0], p[1] + 0.7, p[2]], if least >= Rare::Fine { Holds::Prize } else { Holds::Crate }, least);
    }
    /// A lantern that burns, on a post.
    fn lantern(&mut self, p: [f32; 3], tall: f32, burns: bool) {
        self.put(&b().cube(P::Wood, [0.0, tall / 2.0, 0.0], [0.09, tall, 0.09]).cube(P::Iron, [0.0, tall + 0.03, 0.0], [0.24, 0.05, 0.24]).cube(if burns { P::Glow } else { P::Glass }, [0.0, tall + 0.17, 0.0], [0.15, 0.22, 0.15]).cone(P::Iron, [0.0, tall + 0.36, 0.0], [0.3, 0.16, 0.3]), p, 0.0);
        if burns { self.lamp([p[0], p[1] + tall + 0.5, p[2]], WARM, 0.8, 13.0, true) }
    }
}

/// A car that will not go anywhere again.
fn sedan(paint: P) -> BlockModel {
    b().cube(paint, [0.0, 0.62, 0.0], [1.76, 0.5, 4.1]).cube(paint, [0.0, 1.1, 0.25], [1.56, 0.5, 2.1]).cube(P::Dark, [0.0, 1.12, 0.25], [1.6, 0.34, 1.8]).cube(P::Dark, [0.0, 1.12, 0.25], [1.3, 0.34, 2.14]).cube(P::Iron, [0.0, 0.42, -2.08], [1.7, 0.18, 0.1]).cube(P::Iron, [0.0, 0.42, 2.08], [1.7, 0.18, 0.1])
        .cube(P::Rubber, [0.8, 0.3, 1.3], [0.24, 0.58, 0.6]).cube(P::Rubber, [-0.8, 0.3, 1.3], [0.24, 0.58, 0.6]).cube(P::Rubber, [0.8, 0.3, -1.3], [0.24, 0.58, 0.6]).cube(P::Rubber, [-0.8, 0.3, -1.3], [0.24, 0.58, 0.6]).cube(P::Bone, [-0.6, 0.66, -2.06], [0.28, 0.16, 0.06]).cube(P::Bone, [0.6, 0.66, -2.06], [0.28, 0.16, 0.06])
}

/// Everything of a model turned about its middle and moved.
fn turned(m: BlockModel, q: Quat, by: Vec3) -> BlockModel {
    let mut m = m;
    for p in &mut m.parts { p.pos = q * p.pos + by; p.rot = q * p.rot }
    m
}

/// Builds one into a chunk.
pub(super) fn build(c: &mut Chunk, rng: &mut Rng, what: Find, at: Vec3, yaw: f32) {
    let large = what.facts().place == Where::Alone;
    let layer = if large { 0 } else { c.layers.push(Layer { model: b(), reach: REACH, middle: at }); c.layers.len() - 1 };
    let mut s = Set { c, rng, layer, at, yaw };
    match what {
        Find::Lighthouse | Find::Lookout | Find::Ship | Find::Windmill | Find::Chapel | Find::Dish => towers(&mut s, what),
        Find::Giant | Find::DriveIn | Find::Greenhouse | Find::Stair | Find::Carousel => wide(&mut s, what),
        Find::Treehouse | Find::ToyTea | Find::Lanterns | Find::Mailboxes | Find::WoodPile | Find::Cairn | Find::Telescope | Find::Gondola | Find::Mine => upland(&mut s, what),
        Find::Snowmen | Find::IceHut | Find::Sledge | Find::FirstHere | Find::IceBlock | Find::Pier | Find::LastRoof | Find::Bandstand => cold(&mut s, what),
        Find::Parliament | Find::Tractor | Find::Beehives | Find::Shadows | Find::FireEngine | Find::LastTree | Find::Listening | Find::GlassOrgan | Find::NoonDome => open(&mut s, what),
        Find::Playground | Find::GarageSale | Find::Lemonade | Find::Pool | Find::Clock | Find::FullBus | Find::Televisions | Find::Fountain | Find::Heads | Find::TimeClock => town(&mut s, what),
        _ => wayside(&mut s, what),
    }
}

fn towers(s: &mut Set, what: Find) {
    match what {
        Find::Lighthouse => {
            let y = s.winds_up(P::Iron, P::Iron, TO_LAMP);
            let mut m = b();
            for i in 0..6 { let (y0, d) = (i as f32 * 3.27, 3.6 - i as f32 * 0.08); m = m.cylinder(if i % 2 == 0 { P::Cream } else { P::Coral }, [0.0, y0 + 1.63, 0.0], [d, 3.26, d]) }
            for i in 0..5 { let a = i as f32 * 1.4; m = m.cube(P::Dark, [a.sin() * 1.74, 2.4 + i as f32 * 3.4, a.cos() * 1.74], [0.5, 0.8, 0.2]).rotated([0.0, a.to_degrees(), 0.0]) }
            m = m.cube(P::Walnut, [0.0, 1.05, 1.76], [1.0, 2.1, 0.14]).cylinder(P::Iron, [0.0, y + 0.2, 0.0], [1.5, 0.4, 1.5]).cylinder(P::Glass, [0.0, y + 1.3, 0.0], [0.5, 1.2, 0.5]).cylinder(P::Iron, [0.0, y + 0.55, 0.0], [0.3, 0.36, 0.3]).cone(P::Coral, [0.0, y + 3.0, 0.0], [2.6, 1.0, 2.6]).cylinder(P::Iron, [0.0, y + 2.4, 0.0], [2.2, 0.12, 2.2]);
            for i in 0..8 { let a = i as f32 / 8.0 * TAU; m = m.cube(P::Iron, [a.sin() * 0.82, y + 1.4, a.cos() * 0.82], [0.07, 2.0, 0.07]) }
            s.put(&m, [0.0; 3], 0.0);
            s.hard([0.0; 3], [1.5, 1.5], y - 0.2);
            s.hard([0.0, y, 0.0], [0.8, 0.8], 2.4);
            // The little one that still burns, for whoever flies.
            s.seen(P::Red, [-0.11, y + 3.45, -0.11], [0.11, y + 3.75, 0.11]);
            s.touch([0.0, y + 1.1, 0.95]);
            s.crate_at([1.45, y, -1.5], Rare::Good);
            // Whoever kept it sits where the water was, and a boat waits with them.
            s.one(&sits(), [-5.6, 0.0, 6.0], PI - 0.3);
            s.put(&chair(P::Teal), [-5.6, 0.0, 6.0], PI - 0.3);
            s.put(&b().cube(P::Teal, [0.0, 0.34, 0.0], [1.4, 0.6, 3.0]).cone(P::Teal, [0.0, 0.34, 0.0], [1.0, 1.4, 0.6]).cube(P::Oak, [0.0, 0.66, 0.4], [1.2, 0.06, 0.3]).segment(P::Wood, [-0.9, 0.05, 1.5], [0.4, 0.8, -0.6], 0.06), [-7.8, 0.0, 6.6], 0.4);
            s.sign("THE SEA IS LATE", [-4.0, 0.0, 7.6], 0.2, P::Cream, P::Dark);
            s.reads([-5.0, 0.05, 7.0], 28);
            s.lamp([0.0, 2.7, 2.4], WARM, 0.8, 13.0, true);
            s.seen(P::Glow, [-0.12, 2.35, 1.84], [0.12, 2.55, 2.0]);
        }
        Find::Lookout => {
            let y = s.winds_up(P::Planks, P::Planks, TO_LOOKOUT);
            for (x, z) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                s.block(P::Wood, [x * 1.8 - 0.12, -0.1, z * 1.8 - 0.12], [x * 1.8 + 0.12, y - 0.12, z * 1.8 + 0.12]);
                s.block(P::Wood, [x * 1.88 - 0.07, y, z * 1.88 - 0.07], [x * 1.88 + 0.07, y + 2.6, z * 1.88 + 0.07]);
            }
            let mut m = b();
            for i in 0..3 { let (a, z) = (2.4 + i as f32 * 3.1, 1.8); for q in [0.0_f32, 90.0, 180.0, 270.0] { m.parts.extend(turned(b().segment(P::Oak, [-1.8, a, z], [1.8, a + 2.8, z], 0.1), Quat::from_rotation_y(q.to_radians()), Vec3::ZERO).parts) } }
            m = m.cube(P::Slate, [0.0, y + 2.68, 0.0], [4.7, 0.14, 4.7]).cone(P::Slate, [0.0, y + 3.2, 0.0], [4.2, 0.9, 4.2]);
            // Rails on two of the sides: the others are for the steps and for the rope.
            for x in [-1.9_f32, 1.9] { m = m.cube(P::Oak, [x, y + 0.95, 0.0], [0.07, 0.08, 3.6]) }
            s.put(&m, [0.0; 3], 0.0);
            for x in [-1.9_f32, 1.9] { s.block(P::Planks, [x - 0.04, y, -1.8], [x + 0.04, y + 0.85, 1.8]) }
            s.put(&chair(P::Oak), [1.2, y, 0.7], FRAC_PI_2);
            s.one(&sits(), [1.2, y, 0.7], -FRAC_PI_2);
            s.put(&table(P::Oak, 0.8, 0.6), [-1.3, y, 1.2], 0.0);
            s.reads([-1.3, y + 0.82, 1.2], 47);
            s.crate_at([-1.3, y, -1.2], Rare::Fine);
            s.lamp([0.0, y + 2.2, 0.0], WARM, 1.0, 16.0, true);
            s.seen(P::Glow, [-0.09, y + 2.35, -0.09], [0.09, y + 2.6, 0.09]);
            let (from, to) = ROPE_ENDS;
            s.put(&b().segment(P::Steel, [0.0, from[1] + ROPE_OVER, -1.9], [0.0, to[1] + ROPE_OVER, to[2] - 1.2], 0.035), [0.0; 3], 0.0);
            s.block(P::Wood, [-0.14, -0.1, to[2] - 1.35], [0.14, to[1] + ROPE_OVER + 0.3, to[2] - 1.07]);
            for i in 0..9 { let a = i as f32; s.put(&b().shard(P::Leaf, [0.0, 0.12, 0.0], [0.9, 0.34, 0.8]), [a.sin() * 0.9, 0.0, to[2] + 0.2 + (a * 1.7).cos() * 0.7], a) }
            s.touch([0.0, y + 1.3, -1.75]);
            s.sign("SMOKE? RING. NO SMOKE? RING ANYWAY", [4.6, 0.0, 4.6], 0.4, P::Mustard, P::Dark);
        }
        Find::Ship => {
            let deck = RISE * 9.0;
            s.block(P::Rust, [-9.0, -0.3, -2.5], [6.6, deck, 2.5]);
            s.block(P::Rust, [6.6, -0.3, -1.9], [8.2, deck, 1.9]);
            s.block(P::Rust, [8.2, -0.3, -1.1], [9.5, deck + 0.2, 1.1]);
            s.block(P::Rust, [9.5, 0.5, -0.4], [10.4, deck + 0.4, 0.4]);
            s.seen(P::Carpet, [-9.05, -0.2, -2.55], [6.65, 0.9, 2.55]);
            // A rail all round, but for where one comes up.
            for (x0, x1, z0, z1) in [(-9.0, 6.6, -2.5, -2.38), (-2.6, 6.6, 2.38, 2.5), (-9.0, -4.4, 2.38, 2.5), (-9.0, -8.88, -2.38, 2.38)] { s.block(P::Cream, [x0, deck, z0], [x1, deck + 0.8, z1]) }
            s.put(&letters("BACK BY SPRING", P::Cream, 0.55, 0.09), [2.2, 2.2, 2.53], 0.0);
            // Steps along the side of it.
            for i in 0..9 { let (x, y) = (-7.2 + i as f32 * TREAD, (i + 1) as f32 * RISE); s.block(P::Oak, [x, -0.1, 2.6], [x + TREAD, y, 3.7]) }
            s.block(P::Oak, [-7.2 + 9.0 * TREAD, -0.1, 2.51], [-2.4, deck, 3.7]);
            // Where it was steered from.
            for (x0, x1, z0, z1, h) in [(-8.2, -5.2, -1.7, -1.55, 2.4), (-8.2, -5.2, 1.55, 1.7, 2.4), (-8.2, -8.05, -1.55, 1.55, 2.4), (-5.35, -5.2, -1.55, 0.1, 1.1), (-5.35, -5.2, 1.3, 1.55, 2.4)] { s.block(P::Cream, [x0, deck, z0], [x1, deck + h, z1]) }
            s.seen(P::Slate, [-8.5, deck + 2.4, -2.0], [-4.8, deck + 2.52, 2.0]);
            s.put(&b().cylinder(P::Coral, [0.0, 1.5, 0.0], [1.2, 3.0, 1.2]).cylinder(P::Dark, [0.0, 2.8, 0.0], [1.24, 0.5, 1.24]), [-1.0, deck, 0.0], 0.0);
            s.hard([-1.0, deck, 0.0], [0.5, 0.5], 3.0);
            s.put(&b().cylinder(P::Wood, [0.0, 4.0, 0.0], [0.2, 8.0, 0.2]).cube(P::Wood, [0.0, 5.8, 0.0], [0.12, 0.12, 4.0]).segment(P::Rubber, [0.0, 7.8, 0.0], [5.0, 0.8, 0.0], 0.03).segment(P::Rubber, [0.0, 7.8, 0.0], [-6.0, 2.4, 0.0], 0.03).cube(P::Red, [0.0, 8.1, 0.0], [0.24, 0.3, 0.24]), [3.4, deck, 0.0], 0.0);
            s.hard([3.4, deck, 0.0], [0.1, 0.1], 3.0);
            s.lamp([3.4, deck + 8.4, 0.0], RED, 1.2, 28.0, true);
            // The captain, still at it.
            s.put(&b().cylinder(P::Oak, [0.0, 0.5, 0.0], [0.16, 1.0, 0.16]).cylinder(P::Walnut, [0.0, 1.05, 0.1], [0.8, 0.06, 0.8]).rotated([90.0, 0.0, 0.0]).cylinder(P::Gold, [0.0, 1.05, 0.14], [0.2, 0.05, 0.2]).rotated([90.0, 0.0, 0.0]), [-5.9, deck, -0.7], FRAC_PI_2);
            s.one(&reaches(), [-6.6, deck, -0.7], -FRAC_PI_2);
            s.put(&b().cube(P::Gold, [0.0, 0.0, 0.0], [0.3, 0.1, 0.1]).segment(P::Linen, [0.0, 0.0, 0.0], [0.0, 0.83, 0.0], 0.02), [-7.5, deck + 1.6, 0.9], 0.0);
            s.touch([-7.5, deck + 1.5, 0.9]);
            s.lamp([-6.6, deck + 2.1, 0.0], WARM, 0.7, 10.0, true);
            s.seen(P::Glow, [-6.7, deck + 2.28, -0.1], [-6.5, deck + 2.4, 0.1]);
            s.crate_at([5.6, deck, -1.4], Rare::Fine);
            s.crate_at([5.4, deck, 1.6], Rare::Plain);
            s.put(&b().cylinder(P::Coral, [0.0, 0.0, 0.0], [0.8, 0.14, 0.8]).rotated([90.0, 0.0, 0.0]).cylinder(P::Rust, [0.0, 0.0, 0.02], [0.46, 0.15, 0.46]).rotated([90.0, 0.0, 0.0]), [-3.0, deck - 1.0, 2.52], 0.0);
            s.put(&b().cube(P::Iron, [0.0, 0.7, 0.0], [0.18, 1.6, 0.18]).segment(P::Iron, [0.0, 0.1, 0.0], [0.8, 0.6, 0.0], 0.16).segment(P::Iron, [0.0, 0.1, 0.0], [-0.8, 0.6, 0.0], 0.16).segment(P::Iron, [0.0, 1.4, 0.0], [1.0, 2.6, -1.6], 0.07), [8.6, 0.0, 2.8], 0.0);
        }
        Find::Windmill => {
            let mut m = b();
            for i in 0..5 { let d = 5.6 - i as f32 * 0.55; m = m.cylinder(if i % 2 == 0 { P::Cream } else { P::Ivory }, [0.0, i as f32 * 1.9 + 0.94, 0.0], [d, 1.9, d]) }
            m = m.cone(P::Brick, [0.0, 10.7, 0.0], [4.0, 2.6, 4.0]).cube(P::Walnut, [0.0, 1.05, 2.78], [1.1, 2.1, 0.12]).cylinder(P::Iron, [0.0, HUB[1], 2.1], [0.4, 1.3, 0.4]).rotated([90.0, 0.0, 0.0]);
            for (x, y, z) in [(-1.4, 4.4, 2.05), (1.2, 6.6, 1.85)] { m = m.cube(P::Glow, [x, y, z], [0.5, 0.7, 0.1]) }
            s.put(&m, [0.0; 3], 0.0);
            s.hard([0.0; 3], [2.2, 2.2], 9.0);
            s.put(&b().cube(P::Iron, [0.0, 0.5, 0.0], [0.3, 1.0, 0.3]).segment(P::Red, [0.0, 0.9, 0.0], [0.5, 1.5, 0.3], 0.09), [3.6, 0.0, 3.0], 0.0);
            s.touch([3.9, 1.35, 3.2]);
            for (x, y, z, a) in [(-3.6, 0.0, 2.6, 0.2), (-4.5, 0.0, 2.4, 0.9), (-4.0, 0.42, 2.5, 0.5), (-3.8, 0.0, 3.5, 1.5)] { s.put(&b().shard(P::Linen, [0.0, 0.26, 0.0], [0.86, 0.56, 0.62]), [x, y, z], a) }
            s.one(&slumps(), [-3.0, 0.0, 3.4], PI - 0.5);
            s.crate_at([-5.6, 0.0, 3.4], Rare::Good);
            s.sign("NO WIND SINCE APRIL", [2.4, 0.0, 5.4], -0.1, P::Oak, P::Cream);
            s.lamp([0.0, 2.7, 3.6], WARM, 0.8, 13.0, true);
            s.seen(P::Glow, [-0.12, 2.3, 2.9], [0.12, 2.52, 3.06]);
            s.seen(P::Iron, [-0.04, 2.49, 2.4], [0.04, 2.56, 3.0]);
        }
        Find::Chapel => {
            for (x0, x1, z0, z1) in [(-3.4, -3.2, -5.0, 5.0), (3.2, 3.4, -5.0, 5.0), (-3.2, 3.2, -5.0, -4.8), (-3.2, -0.9, 4.8, 5.0), (0.9, 3.2, 4.8, 5.0)] { s.block(P::Cream, [x0, -0.1, z0], [x1, 3.4, z1]) }
            s.seen(P::Cream, [-0.9, 2.5, 4.8], [0.9, 3.4, 5.0]);
            s.seen(P::Planks, [-3.2, -0.05, -4.8], [3.2, 0.03, 4.8]);
            let mut m = b();
            for x in [-1.0_f32, 1.0] { m = m.cube(P::Slate, [x * 1.9, 4.45, 0.0], [4.5, 0.14, 10.6]).rotated([0.0, 0.0, x * -30.0]) }
            for (i, z) in [-4.9_f32, 4.9].into_iter().enumerate() { for k in 0..5 { let w = 6.2 - k as f32 * 1.4; m = m.cube(P::Cream, [0.0, 3.6 + k as f32 * 0.4, z + i as f32 * 0.0], [w, 0.4, 0.17]) } }
            // A window of colored glass, with light behind it.
            for i in 0..12 { let a = i as f32 / 12.0 * TAU; m = m.cube([P::Coral, P::Mustard, P::Teal, P::Violet][i % 4], [a.sin() * 0.6, 3.9 + a.cos() * 0.6, 5.02], [0.26, 0.26, 0.06]).rotated([0.0, 0.0, -a.to_degrees()]) }
            m = m.cylinder(P::Glow, [0.0, 3.9, 5.0], [0.66, 0.08, 0.66]).rotated([90.0, 0.0, 0.0]);
            for (x, z) in [(-0.7, 2.6), (0.7, 2.6), (-0.7, 4.0), (0.7, 4.0)] { m = m.cube(P::Cream, [x, 6.6, z], [0.16, 2.6, 0.16]) }
            m = m.cube(P::Cream, [0.0, 5.4, 3.3], [1.7, 0.5, 1.7]).cone(P::Slate, [0.0, 9.6, 3.3], [2.3, 3.6, 2.3]).cube(P::Gold, [0.0, 11.7, 3.3], [0.1, 0.9, 0.1]).cube(P::Gold, [0.0, 11.8, 3.3], [0.5, 0.1, 0.1]).cone(P::Gold, [0.0, 6.9, 3.3], [0.8, 0.9, 0.8]).cylinder(P::Gold, [0.0, 6.44, 3.3], [0.92, 0.12, 0.92]).cube(P::Iron, [0.0, 7.55, 3.3], [0.08, 0.8, 0.08]);
            m = m.segment(P::Linen, [2.4, 3.6, 4.2], [2.4, 1.1, 4.2], 0.05).shard(P::Coral, [2.4, 1.05, 4.2], [0.12, 0.2, 0.12]);
            s.put(&m, [0.0; 3], 0.0);
            s.touch([2.4, 1.3, 4.2]);
            for i in 0..3 { let z = -1.4 + i as f32 * 1.55; for x in [-1.0_f32, 1.0] {
                s.block(P::Oak, [(x * 0.75).min(x * 2.6), 0.36, z - 0.2], [(x * 0.75).max(x * 2.6), 0.46, z + 0.2]);
                s.block(P::Oak, [(x * 0.75).min(x * 2.6), 0.03, z + 0.2], [(x * 0.75).max(x * 2.6), 0.95, z + 0.27]);
                for k in 0..2 { if (i + k) % 3 != 1 { let px = x * (1.15 + k as f32 * 0.8); s.minds(&sits(), [px, 0.0, z + 0.02], 0.0, -0.6) } }
            } }
            s.block(P::Walnut, [-0.7, 0.03, -3.9], [0.7, 1.0, -3.3]);
            s.reads([0.0, 1.06, -3.5], 44);
            for x in [-1.2, 1.2] { s.candle([x * 0.4, 1.0, -3.6]) }
            s.one(&stands().set(man::ARM_L, 0.9, 0.0, -0.4).set(man::ARM_R, 0.9, 0.0, 0.4), [0.0, 0.03, -4.3], PI);
            s.crate_at([-2.5, 0.03, -4.1], Rare::Good);
            s.lamp([0.0, 2.0, -3.0], WARM, 1.1, 15.0, true);
            s.lamp([0.0, 3.7, 6.2], [1.0, 0.6, 0.45], 0.7, 14.0, true);
        }
        _ => {
            // The great ear.
            s.block(P::Concrete, [-1.7, -0.1, -1.7], [1.7, 3.0, 1.7]);
            s.block(P::Steel, [-0.7, 3.0, -0.7], [0.7, 6.4, 0.7]);
            let mut bowl = b();
            for (r, many, tilt, long) in [(1.5_f32, 10, 0.16_f32, 2.5_f32), (3.9, 18, 0.42, 2.7), (6.1, 26, 0.66, 2.3)] {
                for i in 0..many {
                    let a = i as f32 / many as f32 * TAU;
                    let up = match many { 10 => 0.2, 18 => 0.98, _ => 2.3 };
                    let q = Quat::from_rotation_y(a) * Quat::from_rotation_x(-tilt);
                    bowl.parts.extend(turned(b().cube(if (i + many) % 7 == 3 { P::Rust } else { P::Cream }, [0.0; 3], [TAU * (r + 1.1) / many as f32, 0.09, long]), q, Vec3::new(a.sin() * r, up, a.cos() * r)).parts);
                }
            }
            for i in 0..3 { let a = i as f32 / 3.0 * TAU; bowl = bowl.segment(P::Steel, [a.sin() * 4.4, 1.4, a.cos() * 4.4], [0.0, 5.4, 0.0], 0.12) }
            bowl = bowl.cylinder(P::Dark, [0.0, 5.4, 0.0], [0.6, 0.9, 0.6]).cube(P::Red, [0.0, 6.0, 0.0], [0.24, 0.24, 0.24]).cylinder(P::Iron, [0.0, -0.3, 0.0], [2.2, 0.9, 2.2]);
            s.put(&turned(bowl, Quat::from_rotation_x(0.55), Vec3::new(0.0, 7.0, 0.3)), [0.0; 3], 0.0);
            s.lamp([0.0, 12.0, 3.6], RED, 1.2, 30.0, true);
            // Whoever listens, and at what.
            s.put(&table(P::Olive, 1.7, 0.7).cube(P::Iron, [0.0, 1.02, -0.05], [1.3, 0.5, 0.4]).cube(P::Screen, [-0.3, 1.06, 0.16], [0.5, 0.3, 0.03]).cube(P::Spark, [0.3, 1.12, 0.16], [0.08, 0.08, 0.03]).cube(P::Green, [0.45, 1.12, 0.16], [0.08, 0.08, 0.03]), [0.0, 0.0, 3.1], 0.0);
            s.touch([0.3, 1.1, 3.4]);
            s.put(&chair(P::Olive), [-0.4, 0.0, 4.0], 0.0);
            s.one(&sits().set(man::HEAD, -0.3, 0.3, 0.0), [-0.4, 0.0, 4.0], 0.0);
            s.reads([-1.9, 0.04, 4.4], 29);
            s.crate_at([-2.9, 0.0, 2.6], Rare::Good);
            s.sign("QUIET PLEASE", [3.0, 0.0, 5.0], -0.3, P::Cream, P::Coral);
            s.lamp([0.0, 2.3, 2.9], COOL, 0.8, 12.0, false);
            s.seen(P::Aether, [-0.4, 2.5, 1.71], [0.4, 2.6, 1.85]);
        }
    }
}

fn wide(s: &mut Set, what: Find) {
    match what {
        Find::Giant => {
            // It lies on its back, its head to the left, and one arm out.
            s.block(P::Bone, [-10.6, -0.3, -1.3], [-7.9, 2.5, 1.3]);
            s.block(P::Iron, [-7.9, -0.2, -0.6], [-7.2, 1.6, 0.6]);
            s.block(P::Teal, [-7.2, -0.4, -2.5], [-1.6, 2.9, 2.5]);
            s.block(P::Iron, [-1.6, -0.3, -1.4], [-0.6, 1.9, 1.4]);
            s.block(P::Rust, [-0.6, -0.4, -1.8], [1.6, 2.2, 1.8]);
            // One leg is stretched out, and one knee is up, as of somebody who only meant to rest.
            {
                let z = -1.05_f32;
                s.block(P::Bone, [1.6, -0.3, z - 0.7], [5.0, 1.6, z + 0.7]);
                s.block(P::Iron, [5.0, -0.3, z - 0.5], [5.8, 1.35, z + 0.5]);
                s.block(P::Bone, [5.8, -0.3, z - 0.7], [9.2, 1.45, z + 0.7]);
                s.block(P::Rust, [9.2, -0.3, z - 0.75], [10.2, 2.3, z + 0.75]);
            }
            const KNEE: Vec3 = Vec3::new(6.1, 4.7, 1.05);
            const HIP: Vec3 = Vec3::new(1.5, 1.45, 1.05);
            const THIGH: f32 = 1.3;
            /// The thigh is as hard as it looks in so many pieces, each low enough to step up.
            const PIECES: usize = 9;
            let way = KNEE - HIP;
            let tilt = way.y.atan2(way.x);
            s.put(&b().cube(P::Bone, ((HIP + KNEE) / 2.0).to_array(), [way.length(), THIGH, 1.36]).rotated([0.0, 0.0, tilt.to_degrees()]).cylinder(P::Iron, KNEE.to_array(), [1.7, 1.5, 1.7]).rotated([90.0, 0.0, 0.0]).cylinder(P::Rust, KNEE.to_array(), [0.8, 1.56, 0.8]).rotated([90.0, 0.0, 0.0]), [0.0; 3], 0.0);
            for i in 0..PIECES {
                let p = HIP + way * ((i as f32 + 0.5) / PIECES as f32);
                let half = THIGH / 2.0 / tilt.cos();
                s.hard([p.x, p.y - half, p.z], [way.x / PIECES as f32 / 2.0, 0.68], half * 2.0);
            }
            s.hard([KNEE.x, KNEE.y - 0.8, KNEE.z], [0.7, 0.75], 1.6);
            s.block(P::Bone, [5.55, 0.5, 0.45], [6.75, KNEE.y - 0.6, 1.65]);
            s.block(P::Rust, [5.4, -0.3, 0.3], [8.0, 0.62, 1.8]);
            // An ear with its aerial, a grille to speak through, and what holds the shoulder.
            s.put(&b().cylinder(P::Rust, [-9.2, 1.3, 1.36], [1.1, 0.2, 1.1]).rotated([90.0, 0.0, 0.0]).cylinder(P::Iron, [-9.2, 1.3, 1.42], [0.6, 0.2, 0.6]).rotated([90.0, 0.0, 0.0]).segment(P::Iron, [-9.9, 1.6, 1.4], [-11.8, 3.6, 1.5], 0.07).cube(P::Red, [-11.8, 3.65, 1.5], [0.18, 0.18, 0.18]).cylinder(P::Iron, [-5.5, 1.5, 2.6], [1.8, 0.3, 1.8]).rotated([90.0, 0.0, 0.0]), [0.0; 3], 0.0);
            for i in 0..5 { let x = -3.9 + i as f32 * 0.42; s.seen(P::Dark, [x, 0.7, 2.49], [x + 0.2, 2.1, 2.53]) }
            s.seen(P::Mustard, [-7.22, 2.2, -2.52], [-1.58, 2.45, 2.52]);
            // What it ran on lies between its legs.
            s.block(P::Walnut, [1.6, -0.3, -0.36], [9.2, 1.3, 0.36]);
            s.block(P::Bone, [-6.8, -0.3, -3.9], [-1.4, 1.2, -2.6]);
            // The other arm is out to one side, and over it one gets up.
            for (i, (z0, z1, h)) in [(2.55, 3.5, 2.5), (3.5, 4.3, 2.1), (4.3, 5.1, 1.7), (5.1, 6.4, 1.3), (6.4, 7.4, 0.88), (7.4, 8.4, 0.44)].into_iter().enumerate() { s.block(if i % 3 == 0 { P::Iron } else { P::Bone }, [-6.2, -0.3, z0], [-4.8, h, z1]) }
            for i in 0..4 { let x = -6.1 + i as f32 * 0.36; s.block(P::Iron, [x, -0.1, 8.42], [x + 0.24, 0.3, 9.4]) }
            // Its face looks up. One eye is gone; the other is under years of dirt.
            s.seen(P::Dark, [-10.1, 2.5, -1.0], [-8.4, 2.52, 1.0]);
            s.put(&b().cylinder(P::Iron, [0.0, 0.04, 0.0], [0.9, 0.12, 0.9]).cylinder(P::Glass, [0.0, 0.1, 0.0], [0.66, 0.06, 0.66]), [-9.1, 2.52, 0.55], 0.0);
            s.put(&b().cylinder(P::Iron, [0.0, 0.04, 0.0], [0.9, 0.12, 0.9]).shard(P::Dark, [0.0, 0.1, 0.0], [0.7, 0.1, 0.7]), [-9.1, 2.52, -0.55], 0.0);
            s.touch([-9.1, 2.8, 0.55]);
            s.seen(P::Glow, [-4.7, 2.9, -0.3], [-4.1, 2.93, 0.3]);
            s.lamp([-4.4, 3.5, 0.0], WARM, 0.9, 14.0, true);
            s.crate_at([-2.4, 2.9, 0.9], Rare::Fine);
            for i in 0..22 { let (x, z) = (s.rng.range(-10.0, 9.0), s.rng.range(-2.2, 2.2)); let y = if x < -7.9 { 2.5 } else if x < -7.2 { continue } else if x < -1.6 { 2.9 } else if x < -0.6 { continue } else if x < 1.6 { 2.2 } else { continue }; s.put(&b().shard(if i % 3 == 0 { P::Olive } else { P::Leaf }, [0.0, 0.03, 0.0], [0.9, 0.16, 0.7]), [x, y, z], i as f32) }
            // They keep it company, and have brought flowers.
            for (x, z, y) in [(-9.6, 3.2, 0.0), (-8.6, 3.6, 0.3)] { s.one(&sits_low(), [x, 0.0, z], y) }
            s.child(&sits_low(), [-7.8, 0.0, 3.0], 0.5);
            for i in 0..12 { let a = i as f32 * 2.4; let (x, z) = (-9.0 + a.sin() * 1.2, 2.1 + a.cos() * 0.4); s.put(&b().segment(P::Leaf, [0.0, 0.0, 0.0], [0.05, 0.3, 0.0], 0.03).shard([P::Rose, P::Mustard, P::Coral, P::Snow][i % 4], [0.05, 0.34, 0.0], [0.12, 0.1, 0.12]), [x, 0.0, z], a) }
            s.lantern([-10.4, 0.0, 3.9], 1.4, true);
            s.sign("LET IT SLEEP", [-11.6, 0.0, 4.6], 0.4, P::Cream, P::Dark);
        }
        Find::DriveIn => {
            let [_, y, z] = PICTURE;
            for x in [-5.4_f32, 0.0, 5.4] { s.block(P::Iron, [x - 0.18, -0.1, z - 0.55], [x + 0.18, y + 3.2, z - 0.2]) }
            s.seen(P::Dark, [-6.8, y - 3.3, z - 0.2], [6.8, y + 3.5, z - 0.08]);
            s.seen(P::Snow, [-6.4, y - 3.0, z - 0.09], [6.4, y + 3.2, z - 0.03]);
            for (i, (x, z)) in [(-6.6, -3.4), (-2.2, -3.0), (2.4, -3.4), (6.8, -3.0), (-4.4, 2.6), (0.3, 3.0), (4.9, 2.6)].into_iter().enumerate() {
                let p = [P::Rust, P::Teal, P::Mustard, P::Slate, P::Bone, P::Coral, P::Petrol][i];
                let t = s.rng.range(-0.08, 0.08);
                s.put(&sedan(p), [x, 0.0, z], t);
                s.hard([x, 0.0, z], [0.95, 2.05], 1.34);
                s.put(&b().cube(P::Iron, [0.0, 0.6, 0.0], [0.07, 1.2, 0.07]).cube(P::Olive, [0.0, 1.2, 0.0], [0.2, 0.26, 0.14]), [x - 1.5, 0.0, z], 0.0);
                // On the bonnet, or in the seat.
                if i != 3 { s.minds(&sits(), [x + 0.35, if i % 2 == 0 { 0.4 } else { 0.86 }, if i % 2 == 0 { z - 1.4 } else { z - 0.4 }], 0.0, -0.4) }
                if i == 1 || i == 4 { s.minds(&sits().set(man::CHEST, 0.0, 0.0, -0.14), [x - 0.32, if i % 2 == 0 { 0.4 } else { 0.86 }, if i % 2 == 0 { z - 1.4 } else { z - 0.4 }], 0.0, -0.3) }
            }
            s.put(&table(P::Iron, 1.0, 0.8).cube(P::Gunmetal, [0.0, 1.0, 0.0], [0.4, 0.44, 0.6]).cylinder(P::Glass, [0.0, 1.02, -0.36], [0.2, 0.16, 0.2]).rotated([90.0, 0.0, 0.0]).cylinder(P::Dark, [0.22, 1.4, 0.1], [0.5, 0.05, 0.5]).rotated([0.0, 0.0, 90.0]).cylinder(P::Dark, [0.22, 1.4, -0.42], [0.5, 0.05, 0.5]).rotated([0.0, 0.0, 90.0]), [0.0, 0.0, 8.6], 0.0);
            s.touch([0.0, 1.15, 8.8]);
            s.one(&stands().set(man::HEAD, -0.3, 0.0, 0.0), [-1.0, 0.0, 8.7], 0.0);
            s.block(P::Coral, [4.0, -0.1, 8.0], [7.0, 1.0, 9.0]);
            s.block(P::Cream, [4.0, -0.1, 9.9], [7.0, 1.7, 10.1]);
            for x in [4.1_f32, 6.9] { s.block(P::Iron, [x - 0.06, 1.7, 9.94], [x + 0.06, 2.6, 10.06]) }
            s.seen(P::Awning, [3.7, 2.6, 7.7], [7.3, 2.74, 10.2]);
            for x in [4.1_f32, 6.9] { s.seen(P::Iron, [x - 0.06, 1.0, 8.02], [x + 0.06, 2.6, 8.14]) }
            s.put(&letters("POPCORN", P::Cream, 0.34, 0.05), [5.5, 0.5, 7.97], PI);
            s.hold([5.0, 1.05, 8.5], Holds::Register, Rare::Good);
            s.put(&b().cube(P::Iron, [0.0, 0.15, 0.0], [0.4, 0.3, 0.3]).cube(P::Coral, [0.0, 0.24, 0.0], [0.42, 0.06, 0.32]), [5.0, 1.0, 8.5], 0.0);
            s.lamp([5.5, 2.3, 8.4], WARM, 0.9, 13.0, true);
            s.seen(P::Glow, [5.2, 2.5, 8.4], [5.8, 2.6, 8.6]);
            s.page([6.2, 1.05, 8.4]);
        }
        Find::Greenhouse => {
            for (x0, x1, z0, z1) in [(-3.3, -3.1, -5.0, 5.0), (3.1, 3.3, -5.0, 5.0), (-3.1, 3.1, -5.0, -4.8), (-3.1, -0.8, 4.8, 5.0), (0.8, 3.1, 4.8, 5.0)] { s.block(P::Brick, [x0, -0.1, z0], [x1, 0.9, z1]) }
            let mut m = b();
            for i in 0..=8 {
                let z = -4.9 + i as f32 * 1.225;
                for x in [-1.0_f32, 1.0] { m = m.cube(P::Cream, [x * 3.2, 1.7, z], [0.09, 1.6, 0.09]).segment(P::Cream, [x * 3.2, 2.5, z], [0.0, 4.0, z], 0.08) }
                if i == 8 { break }
                // Most of the glass is still in it.
                for x in [-1.0_f32, 1.0] {
                    if s.rng.chance(0.55) { m = m.cube(P::Haze, [x * 3.2, 1.7, z + 0.61], [0.03, 1.5, 1.1]) }
                    if s.rng.chance(0.6) { m.parts.extend(turned(b().cube(P::Haze, [0.0; 3], [3.4, 0.03, 1.1]), Quat::from_rotation_z(x * -0.4385), Vec3::new(x * 1.6, 3.26, z + 0.61)).parts) }
                }
            }
            m = m.cube(P::Cream, [0.0, 4.03, 0.0], [0.14, 0.12, 10.0]).cube(P::Cream, [-3.2, 2.52, 0.0], [0.12, 0.1, 10.0]).cube(P::Cream, [3.2, 2.52, 0.0], [0.12, 0.1, 10.0]);
            for x in [-1.9_f32, 1.9] { m = m.cube(P::White, [x, 2.4, -0.6], [0.09, 0.07, 6.4]).cube(P::Iron, [x, 2.48, -0.6], [0.2, 0.09, 6.6]) }
            s.put(&m, [0.0; 3], 0.0);
            for x in [-1.9_f32, 1.9] {
                s.block(P::Oak, [x - 0.65, -0.05, -4.0], [x + 0.65, 0.6, 2.8]);
                s.seen(P::Mud, [x - 0.58, 0.55, -3.93], [x + 0.58, 0.64, 2.73]);
                for i in 0..9 {
                    let z = -3.6 + i as f32 * 0.74;
                    let mut p = b().cube(P::Wood, [0.0, 0.5, 0.0], [0.03, 1.0, 0.03]);
                    for k in 0..4 { let a = k as f32 * 1.7 + i as f32; p = p.shard(if k % 2 == 0 { P::Leaf } else { P::LeafLight }, [a.sin() * 0.14, 0.28 + k as f32 * 0.22, a.cos() * 0.14], [0.42, 0.2, 0.36]).shard(P::Coral, [a.cos() * 0.2, 0.22 + k as f32 * 0.2, a.sin() * 0.2], [0.11, 0.11, 0.11]) }
                    s.put(&p, [x, 0.62, z], i as f32);
                }
            }
            s.touch([1.4, 1.2, 0.6]);
            s.one(&reaches().set(man::HEAD, -0.2, 0.0, 0.0), [-0.8, 0.0, -1.2], FRAC_PI_2);
            s.put(&b().cylinder(P::Teal, [0.0, 0.18, 0.0], [0.26, 0.32, 0.26]).segment(P::Teal, [0.1, 0.12, 0.0], [0.34, 0.36, 0.0], 0.05), [0.3, 0.0, -2.2], 0.6);
            s.crate_at([0.0, 0.0, -4.3], Rare::Good);
            s.reads([1.9, 0.68, 2.4], 36);
            s.lamp([-1.6, 2.2, -0.6], [1.0, 0.62, 0.72], 1.3, 17.0, false);
            s.lamp([1.6, 2.2, 1.6], [1.0, 0.74, 0.5], 1.2, 17.0, false);
            s.sign("SHUT THE DOOR. THEY FEEL IT.", [2.6, 0.0, 6.6], -0.2, P::Cream, P::Leaf);
        }
        Find::Stair => {
            const STEPS: usize = 22;
            let deep = 0.46;
            for i in 0..STEPS {
                let (z, y) = (6.4 - i as f32 * deep, (i + 1) as f32 * RISE);
                s.block(P::Sandstone, [-1.8, -0.2, z - deep], [1.8, y, z]);
                s.seen(P::Carpet, [-0.8, y - 0.06, z - deep - 0.012], [0.8, y + 0.015, z + 0.012]);
            }
            let (y, z) = (STEPS as f32 * RISE, 6.4 - STEPS as f32 * deep);
            s.block(P::Sandstone, [-1.8, -0.2, z - 3.6], [1.8, y, z]);
            for x in [-1.0_f32, 1.0] { s.block(P::Cream, [x * 0.68 - 0.1, y, z - 2.1], [x * 0.68 + 0.1, y + 2.3, z - 1.85]) }
            s.block(P::Coral, [-0.57, y, z - 2.03], [0.57, y + 2.2, z - 1.93]);
            s.seen(P::Cream, [-0.98, y + 2.3, z - 2.14], [0.98, y + 2.5, z - 1.81]);
            s.put(&b().cube(P::Walnut, [0.0, 1.62, 0.0], [0.8, 0.8, 0.03]).cube(P::Walnut, [0.0, 0.6, 0.0], [0.8, 0.8, 0.03]).shard(P::Gold, [0.42, 1.05, 0.06], [0.1, 0.1, 0.1]).merged(&letters("41", P::Gold, 0.2, 0.035), [0.0, 1.7, 0.03]), [0.0, y, z - 1.915], 0.0);
            s.seen(P::Olive, [-0.6, y, z - 1.6], [0.6, y + 0.03, z - 0.9]);
            s.put(&letters("WELCOME", P::Cream, 0.18, 0.03).rotated([0.0; 3]), [0.0, y + 0.04, z - 1.2], 0.0);
            s.touch([0.0, y + 1.3, z - 1.85]);
            s.one(&sits(), [1.2, y - 0.36, z - 0.1], PI);
            s.put(&b().cylinder(P::Petrol, [0.0, 0.3, 0.0], [0.3, 0.6, 0.3]).segment(P::Dark, [0.05, 0.3, 0.0], [0.12, 0.95, 0.05], 0.05).segment(P::Coral, [-0.05, 0.3, 0.0], [-0.14, 0.9, 0.0], 0.06), [-1.35, y, z - 1.6], 0.0);
            s.crate_at([0.9, y, z - 3.0], Rare::Fine);
            s.lamp([0.0, y + 3.0, z - 1.2], WARM, 1.2, 20.0, false);
            s.put(&b().cube(P::Iron, [0.0, 0.0, 0.0], [0.05, 0.3, 0.05]).cube(P::Glow, [0.0, 0.28, 0.0], [0.26, 0.3, 0.26]), [0.0, y + 2.62, z - 1.97], 0.0);
        }
        _ => {
            // The roundabout. It turns overhead; those on it only go up and down.
            for (x, z, high) in [(4.6_f32, 1.9_f32, 0.05), (1.9, 4.6, 0.062), (3.6, 3.6, 0.074)] { s.seen(P::Planks, [-x, -0.05, -z], [x, high, z]) }
            s.put(&b().cylinder(P::Cream, [0.0, 1.8, 0.0], [1.7, 3.6, 1.7]).cylinder(P::Gold, [0.0, 0.3, 0.0], [1.9, 0.5, 1.9]).cylinder(P::Gold, [0.0, 3.3, 0.0], [1.9, 0.3, 1.9]).cylinder(P::Rose, [0.0, 1.9, 0.0], [1.74, 0.4, 1.74]), [0.0; 3], 0.0);
            s.hard([0.0; 3], [0.75, 0.75], 3.4);
            for i in 0..6 { let a = i as f32 / 6.0 * TAU; s.hard([a.sin() * 3.0, 0.0, a.cos() * 3.0], [0.4, 0.4], 1.5); s.put(&b().cylinder(P::Gold, [0.0, 1.9, 0.0], [0.07, 3.7, 0.07]), [a.sin() * 3.0, 0.0, a.cos() * 3.0], 0.0) }
            s.put(&b().cube(P::Iron, [0.0, 0.55, 0.0], [0.5, 1.1, 0.4]).cube(P::Coral, [0.0, 1.12, 0.0], [0.56, 0.08, 0.46]).segment(P::Red, [0.1, 1.1, 0.0], [0.25, 1.5, 0.0], 0.07).merged(&letters("GO", P::Cream, 0.24, 0.04), [0.0, 0.75, 0.215]), [2.6, 0.0, 5.6], 0.0);
            s.touch([2.7, 1.3, 5.7]);
            s.one(&stands().set(man::ARM_R, 2.6, 0.0, 0.2), [3.5, 0.0, 5.6], PI - 0.2);
            s.child(&looks_up(), [-2.4, 0.0, 6.0], 0.3);
            s.child(&stands(), [-3.1, 0.0, 5.8], 0.2);
            s.crate_at([-5.8, 0.0, 3.0], Rare::Good);
            s.sign("CHILDREN FREE. ALL CHILDREN.", [0.2, 0.0, 7.4], 0.0, P::Rose, P::Cream);
            s.seen(P::Glow, [-0.14, 2.76, 0.84], [0.14, 3.0, 0.98]);
            s.lamp([0.0, 2.7, 1.9], [1.0, 0.66, 0.4], 0.8, 14.0, true);
            s.page([-5.2, 0.05, 4.4]);
        }
    }
}

/// On the ground, legs out, but awake.
fn sits_low() -> Stance {
    slumps().set(man::HEAD, 0.25, 0.0, 0.0).set(man::HIPS, -0.05, 0.0, 0.0)
}

fn upland(s: &mut Set, what: Find) {
    match what {
        Find::Treehouse => {
            s.put(&b().cylinder(P::Walnut, [0.0, 3.4, 0.0], [0.95, 6.8, 0.95]).segment(P::Walnut, [0.0, 4.6, 0.0], [1.9, 6.8, -0.6], 0.32).segment(P::Walnut, [0.0, 5.2, 0.0], [-1.7, 7.4, 0.5], 0.28).segment(P::Walnut, [0.0, 6.4, 0.0], [0.4, 8.6, 0.7], 0.24).shard(P::Leaf, [0.2, 8.4, 0.2], [3.4, 2.0, 3.4]).shard(P::Leaf, [2.2, 7.2, -0.7], [2.2, 1.4, 2.2]).shard(P::Olive, [-2.0, 7.8, 0.6], [2.4, 1.5, 2.2]), [0.0; 3], 0.0);
            s.hard([0.0; 3], [0.36, 0.36], 6.0);
            // Up along the front of it, on steps somebody's father made.
            const STEPS: usize = 9;
            let y = STEPS as f32 * RISE;
            for i in 0..STEPS { let (x, h) = (-2.9 + i as f32 * TREAD, (i + 1) as f32 * RISE); s.block(P::Planks, [x, h - 0.1, 1.55], [x + TREAD, h, 2.55]) }
            // The two beams they are nailed to.
            for z in [1.68_f32, 2.42] { s.put(&b().segment(P::Wood, [-2.9, 0.05, z], [-2.9 + STEPS as f32 * TREAD, STEPS as f32 * RISE - 0.2, z], 0.1), [0.0; 3], 0.0) }
            for (x, h) in [(-1.4, 4), (0.2, 8)] { s.block(P::Wood, [x - 0.06, -0.1, 2.36], [x + 0.06, h as f32 * RISE, 2.48]) }
            s.block(P::Planks, [-1.6, y - 0.12, -1.7], [1.7, y, 1.5]);
            s.block(P::Planks, [0.34, y - 0.12, 1.5], [1.7, y, 2.55]);
            for (x0, x1, z0, z1) in [(-1.6, -1.52, -1.7, 1.5), (1.62, 1.7, -1.7, 2.55), (-1.52, 1.62, -1.7, -1.62), (-1.52, 0.2, 1.42, 1.5)] { s.block(P::Oak, [x0, y, z0], [x1, y + 0.85, z1]) }
            s.put(&letters("NO ROBOTS", P::Cream, 0.2, 0.034), [-0.65, y + 0.45, 1.53], 0.0);
            s.put(&letters("(YOU ARE OK)", P::Cream, 0.12, 0.022), [-0.65, y + 0.2, 1.53], 0.0);
            s.child(&sits_low(), [1.1, y - 0.0, -1.1], PI - 0.7);
            s.put(&bear(), [0.5, y, -1.3], 2.8);
            s.put(&b().cylinder(P::Tan, [0.0, 0.05, 0.0], [0.09, 0.12, 0.09]).segment(P::Linen, [0.0, 0.06, 0.0], [0.9, -0.6, 0.5], 0.012), [1.5, y + 0.9, 1.9], 0.0);
            s.put(&b().cube(P::Iron, [0.0, 0.03, 0.0], [0.22, 0.05, 0.22]).cube(P::Glass, [0.0, 0.17, 0.0], [0.14, 0.22, 0.14]).cone(P::Iron, [0.0, 0.34, 0.0], [0.26, 0.14, 0.26]), [1.2, y, 1.1], 0.0);
            s.touch([1.2, y + 0.5, 1.1]);
            s.put(&b().cube(P::Rose, [0.0, 0.16, 0.0], [0.5, 0.3, 0.36]), [-1.1, y, -1.2], 0.2);
            s.hold([-1.1, y + 0.45, -1.2], Holds::Trunk, Rare::Good);
            // Somebody still comes by to see that it stands.
            s.one(&looks_up(), [2.6, 0.0, 3.2], 0.6);
            s.lamp([2.4, 1.6, 3.0], WARM, 0.5, 9.0, true);
            s.put(&b().cube(P::Glow, [0.0, 0.0, 0.0], [0.1, 0.14, 0.1]), [2.38, 1.0, 2.9], 0.0);
        }
        Find::ToyTea => {
            s.put(&table(P::Cream, 1.3, 0.9).scaled(0.62), [0.0; 3], 0.0);
            s.put(&b().cube(P::Rose, [0.0, 0.0, 0.0], [0.86, 0.02, 0.6]).shard(P::Porcelain, [0.0, 0.1, 0.0], [0.22, 0.2, 0.22]).segment(P::Porcelain, [0.08, 0.08, 0.0], [0.2, 0.17, 0.0], 0.04).cylinder(P::Porcelain, [-0.25, 0.04, 0.12], [0.08, 0.06, 0.08]).cylinder(P::Porcelain, [0.27, 0.04, 0.14], [0.08, 0.06, 0.08]).cylinder(P::Porcelain, [0.2, 0.04, -0.17], [0.08, 0.06, 0.08]), [0.0, 0.5, 0.0], 0.0);
            for (x, z, y) in [(-0.85, 0.0, -FRAC_PI_2), (0.85, 0.0, FRAC_PI_2), (0.0, -0.75, PI)] { s.put(&chair(P::Mustard).scaled(0.6), [x, 0.0, z], y); s.put(&bear().scaled(1.25), [x, 0.3, z], y) }
            // The one with the ribbon is hers.
            s.put(&chair(P::Coral).scaled(0.6), [0.0, 0.0, 0.8], 0.0);
            s.put(&b().shard(P::Rose, [0.0, 0.0, 0.0], [0.2, 0.12, 0.06]), [0.0, 0.68, 0.94], 0.0);
            s.touch([0.0, 0.75, 0.1]);
            let mut p = [1.4, 1.4];
            for i in 0..7 { p = [p[0] + 0.12, p[1] + 0.08]; s.put(&b().cube(P::Dark, [if i % 2 == 0 { 0.05 } else { -0.05 }, 0.0, 0.0], [0.06, 0.012, 0.11]), [p[0], 0.015, p[1]], 2.2) }
            s.put(&b().cube(P::Coral, [0.0, 0.06, 0.0], [0.11, 0.1, 0.24]), [-1.5, 0.0, 1.2], 0.6);
            s.hold([-1.6, 0.4, -1.1], Holds::Trunk, Rare::Plain);
            s.put(&b().cube(P::Petrol, [0.0, 0.18, 0.0], [0.5, 0.36, 0.34]).cube(P::Walnut, [0.0, 0.38, 0.0], [0.52, 0.05, 0.36]), [-1.6, 0.0, -1.1], 0.5);
            s.candle([-0.02, 0.51, -0.14]);
            s.lamp([0.0, 1.2, 0.2], WARM, 0.5, 8.0, true);
        }
        Find::Lanterns => {
            for (i, (x, z)) in LANTERNS.into_iter().enumerate() { s.lantern([x, 0.0, z], 1.5 + (i % 3) as f32 * 0.3, false) }
            for w in LANTERNS.windows(2) { let ((a, b1), (c, d)) = (w[0], w[1]); s.put(&b().segment(P::Linen, [a, 1.5, b1], [(a + c) / 2.0, 1.25, (b1 + d) / 2.0], 0.02).segment(P::Linen, [(a + c) / 2.0, 1.25, (b1 + d) / 2.0], [c, 1.5, d], 0.02), [0.0; 3], 0.0) }
            s.one(&kneels(), [0.5, 0.0, 0.3], 0.0);
            s.put(&b().cube(P::Oak, [0.0, 0.2, 0.0], [0.6, 0.4, 0.4]).cylinder(P::Mustard, [0.1, 0.5, 0.0], [0.16, 0.2, 0.16]), [-0.5, 0.0, 0.2], 0.2);
            s.touch([-0.4, 0.7, 0.2]);
            s.sign("SO SHE FINDS THE WAY BACK", [0.0, 0.0, 3.1], 0.0, P::Oak, P::Cream);
            s.page([0.9, 0.05, 1.1]);
            s.candle([-0.7, 0.4, 0.1]);
            s.lamp([-0.6, 0.9, 0.4], WARM, 0.35, 7.0, true);
        }
        Find::Mailboxes => {
            s.put(&b().cube(P::Wood, [0.0, 1.0, 0.0], [4.9, 0.1, 0.24]).cube(P::Wood, [-2.2, 0.5, 0.0], [0.12, 1.0, 0.12]).cube(P::Wood, [2.2, 0.5, 0.0], [0.12, 1.0, 0.12]), [0.0; 3], 0.0);
            s.hard([0.0; 3], [2.4, 0.12], 1.4);
            for i in 0..9 {
                let x = i as f32 * 0.54 - 2.16;
                let p = [P::Coral, P::Teal, P::Cream, P::Mustard, P::Petrol, P::Rose, P::Olive, P::Snow, P::Rust][i];
                s.put(&b().cube(p, [0.0, 0.14, 0.0], [0.34, 0.28, 0.46]).cube(P::Red, [0.19, 0.24, 0.05], [0.03, 0.2, 0.05]).cube(P::Linen, [0.0, 0.13, 0.26], [0.26, 0.05, 0.16]).cube(P::Linen, [0.02, 0.2, 0.25], [0.24, 0.05, 0.14]), [x, 1.05, 0.0], 0.0);
                s.put(&b().cube(P::Linen, [0.0, 0.01, 0.0], [0.2, 0.012, 0.13]), [x + 0.1, 0.0, 0.7 + (i % 3) as f32 * 0.25], i as f32);
            }
            s.touch([0.0, 1.25, 0.3]);
            // The postman, who has run out of doors to go to.
            let post = bodies::of(Kind::Husk, 1);
            s.body(&post, &sits_low(), [2.2, 0.0, 1.0], PI - 0.4);
            s.put(&b().cube(P::Navy, [0.0, 0.2, 0.0], [0.5, 0.4, 0.24]).cube(P::Linen, [0.0, 0.42, 0.0], [0.36, 0.1, 0.16]), [1.5, 0.0, 1.2], 0.4);
            s.reads([1.0, 0.04, 1.3], 39);
            s.lantern([-2.7, 0.0, 0.5], 1.4, true);
        }
        Find::WoodPile => {
            for (z, n, r) in [(-2.4_f32, 11, 4), (-1.4, 9, 3)] {
                let mut m = b();
                for k in 0..r { for i in 0..n - k { m = m.cylinder(if (i + k) % 4 == 0 { P::Walnut } else { P::Wood }, [i as f32 * 0.42 + k as f32 * 0.21 - n as f32 * 0.21, 0.2 + k as f32 * 0.36, 0.0], [0.4, 0.8, 0.4]).rotated([90.0, 0.0, 0.0]) } }
                s.put(&m, [0.0, 0.0, z], 0.0);
                s.hard([0.0, 0.0, z], [n as f32 * 0.2, 0.42], r as f32 * 0.38);
            }
            s.put(&b().cylinder(P::Walnut, [0.0, 0.28, 0.0], [0.62, 0.56, 0.62]).cylinder(P::Wood, [0.0, 0.72, 0.0], [0.24, 0.34, 0.24]), [0.5, 0.0, 0.9], 0.0);
            s.one(&stands().set(man::ARM_L, 2.7, 0.3, 0.0).set(man::ARM_R, 2.7, -0.3, 0.0).set(man::FORE_L, 0.4, 0.0, 0.0).set(man::FORE_R, 0.4, 0.0, 0.0), [0.5, 0.0, 1.8], 0.0);
            s.put(&b().segment(P::Wood, [0.0, 0.0, 0.1], [0.0, 0.5, -0.5], 0.05).cube(P::Steel, [0.0, 0.5, -0.52], [0.06, 0.3, 0.14]), [0.5, 1.9, 1.6], 0.0);
            for i in 0..12 { let a = i as f32 * 2.4; s.put(&b().shard(P::Wood, [0.0, 0.03, 0.0], [0.26, 0.05, 0.1]), [0.5 + a.sin() * (0.6 + i as f32 * 0.06), 0.0, 0.9 + a.cos() * 0.8], a) }
            s.touch([-0.6, 0.9, -0.9]);
            s.sign("STILL NOT ENOUGH", [-2.2, 0.0, 1.4], 0.2, P::Oak, P::Cream);
            s.lantern([2.4, 0.0, 0.2], 1.3, true);
        }
        Find::Cairn => {
            let mut m = b();
            for i in 0..34 { let (k, a) = (i as f32 / 34.0, i as f32 * 2.4); let r = 1.0 * (1.0 - k); m = m.shard(if i % 3 == 0 { P::Slate } else { P::Rock }, [a.sin() * r, 0.12 + k * 1.75, a.cos() * r], [0.62 - k * 0.2, 0.36, 0.52 - k * 0.14]).rotated([0.0, a.to_degrees(), 0.0]) }
            s.put(&m, [0.0; 3], 0.0);
            s.hard([0.0; 3], [0.62, 0.62], 1.7);
            // What each of them left.
            for (i, a) in [0.4_f32, 1.3, 2.2, 3.4, 4.5, 5.4].into_iter().enumerate() {
                let at = [a.sin() * 1.35, 0.0, a.cos() * 1.35];
                let m = match i { 0 => b().cube(P::Gold, [0.0, 0.02, 0.0], [0.12, 0.03, 0.12]), 1 => b().cube(P::Coral, [0.0, 0.05, 0.0], [0.1, 0.09, 0.24]), 2 => b().cylinder(P::Teal, [0.0, 0.06, 0.0], [0.1, 0.12, 0.1]), 3 => b().cube(P::Linen, [0.0, 0.01, 0.0], [0.2, 0.012, 0.15]), 4 => bear().scaled(0.7), _ => b().cylinder(P::Steel, [0.0, 0.07, 0.0], [0.1, 0.14, 0.1]) };
                s.put(&m, at, a);
            }
            s.touch([0.0, 1.0, 0.9]);
            s.put(&b().segment(P::Wood, [0.0, 1.6, 0.0], [0.1, 2.9, 0.0], 0.06).cube(P::Coral, [0.42, 2.7, 0.0], [0.66, 0.32, 0.02]), [0.0; 3], 0.0);
            s.candle([-0.6, 0.0, 1.25]);
            s.lamp([-0.7, 0.6, 1.5], WARM, 0.45, 8.0, true);
            s.page([1.0, 0.04, 1.4]);
        }
        Find::Telescope => {
            s.block(P::Planks, [-1.7, -0.3, -1.8], [1.7, 0.14, 1.6]);
            for x in [-1.6_f32, 0.0, 1.6] { s.put(&b().cube(P::Iron, [x, 0.5, -1.68], [0.07, 1.1, 0.07]), [0.0; 3], 0.0) }
            s.put(&b().cube(P::Iron, [0.0, 1.08, -1.68], [3.36, 0.06, 0.09]).cube(P::Iron, [0.0, 0.62, -1.68], [3.3, 0.04, 0.05]), [0.0; 3], 0.0);
            s.hard([0.0, 0.1, -1.68], [1.65, 0.06], 1.05);
            s.put(&b().cylinder(P::Iron, [0.0, 0.55, 0.0], [0.16, 1.1, 0.16]).cube(P::Teal, [0.0, 1.3, 0.05], [0.3, 0.34, 0.6]).cylinder(P::Teal, [0.0, 1.36, -0.4], [0.24, 0.4, 0.24]).rotated([80.0, 0.0, 0.0]).cube(P::Gold, [0.16, 1.24, 0.1], [0.03, 0.1, 0.08]).cylinder(P::Dark, [0.0, 1.36, -0.58], [0.2, 0.05, 0.2]).rotated([80.0, 0.0, 0.0]), [0.5, 0.14, -1.1], 0.0);
            s.touch([0.5, 1.45, -0.75]);
            s.put(&b().cube(P::Oak, [0.0, 0.42, 0.0], [1.5, 0.07, 0.42]).cube(P::Oak, [0.0, 0.75, 0.2], [1.5, 0.3, 0.05]).cube(P::Iron, [-0.6, 0.2, 0.0], [0.07, 0.4, 0.38]).cube(P::Iron, [0.6, 0.2, 0.0], [0.07, 0.4, 0.38]), [-0.7, 0.14, 0.9], 0.0);
            s.one(&sits(), [-1.0, 0.1, 0.9], 0.1);
            s.sign("BEST SUNSET FOR MILES", [-2.9, 0.0, 0.6], 0.5, P::Teal, P::Cream);
            s.lamp([0.5, 2.0, -0.6], COOL, 0.35, 7.0, false);
            s.seen(P::Aether, [0.38, 1.6, -1.1], [0.62, 1.66, -1.0]);
        }
        Find::Gondola => {
            s.put(&b().cube(P::Coral, [0.0, 0.5, 0.0], [1.9, 0.9, 2.5]).cube(P::Coral, [0.0, 2.1, 0.0], [1.9, 0.2, 2.5]).cube(P::Cream, [0.0, 1.0, 0.0], [1.94, 0.12, 2.54]).cube(P::Iron, [-0.88, 1.5, -1.18], [0.1, 1.1, 0.1]).cube(P::Iron, [0.88, 1.5, -1.18], [0.1, 1.1, 0.1]).cube(P::Iron, [-0.88, 1.5, 1.18], [0.1, 1.1, 0.1]).cube(P::Iron, [0.88, 1.5, 1.18], [0.1, 1.1, 0.1]).segment(P::Iron, [0.0, 2.2, 0.0], [0.5, 3.3, 0.0], 0.14).cylinder(P::Iron, [0.5, 3.3, 0.0], [0.5, 0.14, 0.5]).rotated([90.0, 0.0, 0.0]).merged(&letters("12", P::Cream, 0.5, 0.08), [0.0, 0.52, 1.265]), [0.0, -0.1, 0.0], 0.0);
            s.hard([0.0; 3], [0.95, 1.25], 2.1);
            // Side by side, looking down at a valley that came up to meet them.
            s.one(&sits().set(man::HEAD, -0.2, -0.4, 0.0), [-0.3, 0.42, 0.2], 0.0);
            s.one(&sits().set(man::HEAD, 0.0, 0.4, 0.15), [0.32, 0.42, 0.2], 0.0);
            s.touch([0.4, 1.2, 1.35]);
            s.put(&b().segment(P::Steel, [0.5, 3.3, 0.0], [2.6, 0.05, 1.6], 0.06).segment(P::Steel, [2.6, 0.04, 1.6], [1.4, 0.04, 2.6], 0.06).segment(P::Steel, [0.5, 3.3, 0.0], [-2.7, 0.05, -1.4], 0.06), [0.0; 3], 0.0);
            s.block(P::Iron, [-2.75, -0.1, 0.9], [-2.35, 4.2, 1.3]);
            s.put(&b().cube(P::Iron, [0.0, 0.0, 0.0], [2.2, 0.24, 0.24]).cylinder(P::Rust, [0.9, -0.2, 0.0], [0.6, 0.12, 0.6]).rotated([90.0, 0.0, 0.0]), [-2.55, 4.1, 1.1], 0.0);
            s.lamp([0.0, 1.8, 0.0], WARM, 0.7, 10.0, true);
            s.seen(P::Glow, [-0.2, 1.84, -0.15], [0.2, 1.9, 0.15]);
        }
        _ => {
            // The mine.
            s.block(P::Rock, [-3.2, -0.3, -3.2], [-1.2, 2.9, 0.6]);
            s.block(P::Rock, [1.2, -0.3, -3.2], [3.2, 2.7, 0.7]);
            s.block(P::Dark, [-1.2, -0.3, -3.2], [1.2, 2.8, -2.2]);
            s.seen(P::Rock, [-1.2, 2.5, -2.2], [1.2, 3.3, 0.5]);
            for (x, y, z, w) in [(-2.4, 2.9, -1.4, 2.2), (0.2, 3.3, -1.8, 2.6), (2.2, 2.7, -1.0, 2.2), (-3.0, 0.7, -0.2, 1.6), (3.0, 0.6, -0.4, 1.7), (0.0, 3.2, -3.0, 3.0)] { s.put(&b().shard(P::Rock, [0.0; 3], [w, 1.1, w]), [x, y, z], x) }
            for x in [-1.05_f32, 1.05] { s.block(P::Walnut, [x - 0.14, -0.1, 0.55], [x + 0.14, 2.3, 0.85]) }
            s.seen(P::Walnut, [-1.4, 2.3, 0.5], [1.4, 2.62, 0.9]);
            s.put(&letters("NO. 9", P::Cream, 0.2, 0.035), [0.0, 2.46, 0.92], 0.0);
            for x in [-0.35_f32, 0.35] { s.seen(P::Rust, [x - 0.04, 0.05, -2.2], [x + 0.04, 0.12, 3.2]) }
            for i in 0..8 { let z = -1.9 + i as f32 * 0.68; s.seen(P::Wood, [-0.6, -0.02, z], [0.6, 0.05, z + 0.2]) }
            s.put(&b().cube(P::Rust, [0.0, 0.55, 0.0], [0.84, 0.56, 1.0]).shard(P::Rock, [0.0, 0.86, 0.0], [0.74, 0.3, 0.86]).cylinder(P::Iron, [0.36, 0.2, 0.3], [0.3, 0.08, 0.3]).rotated([0.0, 0.0, 90.0]).cylinder(P::Iron, [-0.36, 0.2, 0.3], [0.3, 0.08, 0.3]).rotated([0.0, 0.0, 90.0]).cylinder(P::Iron, [0.36, 0.2, -0.3], [0.3, 0.08, 0.3]).rotated([0.0, 0.0, 90.0]).cylinder(P::Iron, [-0.36, 0.2, -0.3], [0.3, 0.08, 0.3]).rotated([0.0, 0.0, 90.0]), [0.0, 0.1, -1.6], 0.0);
            s.hold([0.0, 1.1, -1.5], Holds::Crate, Rare::Good);
            let mut m = b().cylinder(P::Gold, [0.0, 0.0, 0.0], [0.3, 0.04, 0.3]).cylinder(P::Gold, [0.0, 0.4, 0.0], [0.3, 0.04, 0.3]).segment(P::Iron, [0.0, 0.42, 0.0], [0.0, 0.66, 0.0], 0.03);
            for i in 0..8 { let a = i as f32 / 8.0 * TAU; m = m.cube(P::Gold, [a.sin() * 0.14, 0.2, a.cos() * 0.14], [0.012, 0.4, 0.012]) }
            s.put(&m, [1.05, 1.5, 1.05], 0.0);
            s.touch([1.05, 1.7, 1.1]);
            for (x, z) in [(-1.8, 1.5), (-2.4, 1.7)] { s.put(&b().shard(P::Mustard, [0.0, 0.1, 0.0], [0.34, 0.22, 0.3]).cube(P::Glass, [0.0, 0.12, 0.15], [0.09, 0.07, 0.03]), [x, 0.0, z], x) }
            s.one(&sits_low(), [1.9, 0.0, 1.4], PI + 0.2);
            s.lamp([0.0, 2.1, -0.4], WARM, 0.7, 10.0, true);
            s.seen(P::Glow, [-0.08, 2.26, -0.5], [0.08, 2.52, -0.3]);
        }
    }
}

/// Where the lanterns stand.
pub const LANTERNS: [(f32, f32); 6] = [(-3.2, 1.4), (-2.2, -0.9), (-0.8, -2.4), (1.0, -2.7), (2.4, -1.4), (3.2, 0.9)];

fn cold(s: &mut Set, what: Find) {
    match what {
        Find::Snowmen => {
            for (i, (x, z, k)) in [(-2.0, -0.2, 1.0_f32), (-0.9, -0.5, 0.9), (0.2, -0.1, 0.55), (2.0, 0.3, 0.62)].into_iter().enumerate() {
                let m = b().ball(P::Snow, [0.0, 0.42, 0.0], [1.0, 0.9, 1.0]).ball(P::Snow, [0.0, 1.05, 0.0], [0.74, 0.7, 0.74]).ball(P::Snow, [0.0, 1.55, 0.0], [0.5, 0.5, 0.5]).cone(P::Coral, [0.0, 1.55, 0.34], [0.09, 0.3, 0.09]).rotated([90.0, 0.0, 0.0]).cube(P::Dark, [-0.1, 1.65, 0.23], [0.05, 0.05, 0.04]).cube(P::Dark, [0.1, 1.65, 0.23], [0.05, 0.05, 0.04]).segment(P::Walnut, [-0.3, 1.1, 0.0], [-0.85, 1.45, 0.05], 0.05).segment(P::Walnut, [0.3, 1.1, 0.0], [0.85, 1.4, 0.05], 0.05).cylinder([P::Rose, P::Petrol, P::Mustard, P::Teal][i], [0.0, 1.33, 0.0], [0.5, 0.12, 0.5]);
                s.put(&m.scaled(k), [x, 0.0, z], 0.1 * i as f32);
                s.hard([x, 0.0, z], [0.4 * k, 0.4 * k], 1.8 * k);
            }
            // And the one that is not one.
            s.child(&stands(), [1.1, 0.0, 0.1], PI);
            s.put(&b().shard(P::Snow, [0.0, 0.98, 0.0], [0.3, 0.14, 0.3]).shard(P::Snow, [-0.16, 0.78, 0.0], [0.18, 0.1, 0.2]).shard(P::Snow, [0.16, 0.78, 0.0], [0.18, 0.1, 0.2]).shard(P::Snow, [0.0, 0.1, 0.0], [0.7, 0.4, 0.6]), [1.1, 0.0, 0.1], 0.0);
            s.touch([1.1, 0.95, 0.3]);
            s.put(&letters("98 99 100", P::Dark, 0.16, 0.03), [1.9, 0.75, -1.8], 0.0);
            s.put(&b().cube(P::Oak, [0.0, 0.5, -0.04], [1.6, 0.9, 0.06]).cube(P::Wood, [-0.6, 0.1, -0.08], [0.07, 0.72, 0.05]).cube(P::Wood, [0.6, 0.1, -0.08], [0.07, 0.72, 0.05]), [1.9, 0.25, -1.8], 0.0);
            s.lantern([-3.0, 0.0, 1.0], 1.2, true);
        }
        Find::IceHut => {
            for (x0, x1, z0, z1) in [(-1.6, -1.5, -1.5, 1.4), (1.5, 1.6, -1.5, 1.4), (-1.5, 1.5, -1.5, -1.4)] { s.block(P::Planks, [x0, -0.1, z0], [x1, 2.1, z1]) }
            s.put(&b().cube(P::Slate, [-0.86, 2.4, 0.0], [2.0, 0.08, 3.3]).rotated([0.0, 0.0, 20.0]).cube(P::Slate, [0.86, 2.4, 0.0], [2.0, 0.08, 3.3]).rotated([0.0, 0.0, -20.0]).cylinder(P::Iron, [0.9, 3.0, -0.8], [0.18, 1.3, 0.18]), [0.0; 3], 0.0);
            s.put(&b().cylinder(P::Snow, [0.0, 0.03, 0.0], [1.1, 0.08, 1.1]).cylinder(P::Dark, [0.0, 0.05, 0.0], [0.86, 0.06, 0.86]), [0.0; 3], 0.0);
            s.put(&b().segment(P::Wood, [-0.5, 0.4, 0.5], [0.0, 1.0, 0.05], 0.04).segment(P::Linen, [0.0, 1.0, 0.05], [0.0, 0.06, 0.0], 0.012), [0.0; 3], 0.0);
            s.one(&sits(), [-0.9, 0.02, 0.4], -FRAC_PI_2 - 0.3);
            s.put(&b().cube(P::Teal, [0.0, 0.22, 0.0], [0.44, 0.44, 0.44]), [-0.9, 0.0, 0.4], 0.0);
            s.touch([0.0, 0.8, 0.15]);
            s.put(&b().cylinder(P::Rust, [0.0, 0.35, 0.0], [0.42, 0.7, 0.42]).cube(P::Spark, [0.0, 0.3, 0.2], [0.18, 0.12, 0.04]).cylinder(P::Iron, [0.0, 1.3, 0.0], [0.14, 1.3, 0.14]), [0.95, 0.0, -0.9], 0.0);
            s.lamp([0.7, 1.0, -0.4], [1.0, 0.45, 0.16], 0.9, 11.0, true);
            s.put(&b().cube(P::Olive, [0.0, 0.18, 0.0], [0.5, 0.36, 0.3]), [-1.1, 0.0, -1.0], 0.1);
            s.hold([-1.1, 0.5, -1.0], Holds::Toolbox, Rare::Plain);
            s.put(&letters("GONE FISHING", P::Cream, 0.17, 0.028), [0.0, 1.8, -1.54], PI);
        }
        Find::Sledge => {
            s.put(&b().segment(P::Wood, [-0.4, 0.08, -1.2], [-0.4, 0.08, 1.2], 0.08).segment(P::Wood, [0.4, 0.08, -1.2], [0.4, 0.08, 1.2], 0.08).cube(P::Oak, [0.0, 0.26, 0.0], [0.9, 0.08, 2.3]).shard(P::Canvas, [0.0, 0.6, 0.1], [0.95, 0.8, 1.9]).segment(P::Wood, [-0.4, 0.2, 1.2], [-0.4, 1.15, 1.45], 0.06).segment(P::Wood, [0.4, 0.2, 1.2], [0.4, 1.15, 1.45], 0.06).segment(P::Wood, [-0.4, 1.15, 1.45], [0.4, 1.15, 1.45], 0.06), [0.0, 0.0, 1.6], 0.0);
            s.hard([0.0, 0.0, 1.6], [0.44, 1.1], 0.95);
            s.one(&reaches().set(man::ARM_L, 1.3, 0.0, 0.0), [0.0, 0.0, 3.6], 0.0);
            s.touch([0.3, 0.95, 1.7]);
            for i in 0..9 {
                let (x, z) = (if i == 8 { 0.0 } else if i % 2 == 0 { -0.45 } else { 0.45 }, 0.0 - (i / 2) as f32 * 0.88);
                let dog = b().cube(P::Iron, [0.0, 0.42, 0.0], [0.22, 0.24, 0.6]).cube(if i % 3 == 0 { P::Bone } else { P::Slate }, [0.0, 0.5, 0.05], [0.25, 0.14, 0.47]).cube(P::Iron, [0.0, 0.62, -0.38], [0.17, 0.17, 0.26]).cube(P::Dark, [-0.05, 0.75, -0.32], [0.05, 0.11, 0.03]).cube(P::Dark, [0.05, 0.75, -0.32], [0.05, 0.11, 0.03]).cube(P::Iron, [-0.08, 0.16, -0.2], [0.05, 0.34, 0.06]).cube(P::Iron, [0.08, 0.16, -0.2], [0.05, 0.34, 0.06]).cube(P::Iron, [-0.08, 0.16, 0.22], [0.05, 0.34, 0.06]).cube(P::Iron, [0.08, 0.16, 0.22], [0.05, 0.34, 0.06]).segment(P::Iron, [0.0, 0.52, 0.3], [0.0, 0.7, 0.5], 0.04).cube(P::Coral, [0.0, 0.52, -0.2], [0.26, 0.18, 0.06]).shard(P::Snow, [0.0, 0.6, 0.06], [0.24, 0.1, 0.5]);
                s.put(&dog, [x, if i == 5 { -0.2 } else { 0.0 }, z], 0.0);
                s.put(&b().segment(P::Coral, [x, 0.45, z + 0.3], [0.0, 0.4, z + 0.7], 0.025), [0.0; 3], 0.0);
                s.hard([x, 0.0, z - 0.06], [0.1, 0.34], 0.62);
            }
            s.put(&b().segment(P::Coral, [0.0, 0.42, 0.7], [0.0, 0.42, -3.2], 0.03), [0.0; 3], 0.0);
            s.lantern([1.6, 0.0, 2.6], 1.3, true);
            s.page([-1.2, 0.04, 2.6]);
        }
        Find::FirstHere => {
            for (x, z, p, w) in [(-1.7, -0.6, P::Coral, "WE WERE FIRST"), (1.7, -0.9, P::Teal, "NO YOU WERE NOT")] {
                s.put(&b().cylinder(P::Iron, [0.0, 1.9, 0.0], [0.07, 3.8, 0.07]).cube(p, [0.72, 3.3, 0.0], [1.4, 0.86, 0.03]).ball(P::Gold, [0.0, 3.84, 0.0], [0.14, 0.14, 0.14]), [x, 0.0, z], 0.0);
                s.sign(w, [x + 0.5, 0.0, z + 0.9], 0.0, P::Oak, P::Cream);
            }
            s.one(&reaches(), [-0.7, 0.0, -1.6], -FRAC_PI_2);
            s.one(&reaches(), [0.6, 0.0, -1.6], FRAC_PI_2);
            s.touch([-1.7, 1.3, -0.5]);
            // Both slept in the one tent.
            s.put(&b().cube(P::Mustard, [-0.55, 0.72, 0.0], [0.05, 1.7, 2.0]).rotated([0.0, 0.0, -40.0]).cube(P::Mustard, [0.55, 0.72, 0.0], [0.05, 1.7, 2.0]).rotated([0.0, 0.0, 40.0]).cube(P::Canvas, [0.0, 0.05, 0.0], [1.9, 0.06, 1.9]).cube(P::Petrol, [-0.4, 0.12, 0.0], [0.5, 0.12, 1.6]).cube(P::Rose, [0.4, 0.12, 0.0], [0.5, 0.12, 1.6]), [0.0, 0.0, 1.4], 0.0);
            s.hold([0.0, 0.4, 2.2], Holds::Trunk, Rare::Good);
            s.put(&b().cube(P::Olive, [0.0, 0.18, 0.0], [0.5, 0.36, 0.3]), [0.0, 0.05, 2.2], 0.0);
            s.lamp([0.0, 1.0, 2.3], WARM, 0.6, 9.0, true);
            s.seen(P::Glow, [-0.06, 0.95, 1.9], [0.06, 1.1, 2.0]);
            s.page([1.1, 0.04, 2.4]);
        }
        Find::IceBlock => {
            // Somebody, a hand on the inside of it. The ice is the edges of it: what is between shows.
            for (x, z) in [(-0.8_f32, -0.6_f32), (0.8, -0.6), (0.8, 0.6), (-0.8, 0.6)] { s.put(&b().cube(P::Snow, [x, 1.2, z], [0.2, 2.4, 0.2]), [0.0; 3], 0.0) }
            s.put(&b().cube(P::Snow, [0.0, 2.44, 0.0], [1.9, 0.26, 1.5]).cube(P::Haze, [0.0, 0.1, 0.0], [1.9, 0.3, 1.5]).shard(P::Snow, [0.5, 2.6, 0.1], [0.9, 0.5, 0.8]).shard(P::Snow, [-0.9, 0.3, 0.5], [0.8, 0.9, 0.7]).shard(P::Haze, [0.9, 0.3, -0.5], [0.8, 0.8, 0.7]).cube(P::Haze, [0.0, 1.25, -0.6], [1.5, 2.2, 0.06]).segment(P::White, [-0.5, 2.2, 0.66], [0.1, 1.5, 0.66], 0.02).segment(P::White, [0.1, 1.5, 0.66], [0.45, 0.9, 0.66], 0.02), [0.0; 3], 0.0);
            s.hard([0.0; 3], [0.9, 0.7], 2.5);
            let mut n = bodies::person(3, 4);
            n.size = 0.98;
            s.body(&n, &reaches().set(man::HEAD, 0.1, 0.0, 0.1), [-0.1, 0.24, 0.05], PI);
            s.touch([0.1, 1.4, 0.75]);
            s.lamp([0.0, 1.6, 0.9], COOL, 0.7, 9.0, true);
            s.seen(P::Aether, [-0.5, 0.2, 0.3], [0.5, 0.27, 0.5]);
            // They have tried with what there was.
            s.put(&b().segment(P::Wood, [0.0, 0.05, 0.0], [0.9, 0.3, 0.3], 0.05).cube(P::Steel, [0.92, 0.32, 0.31], [0.1, 0.1, 0.5]), [0.9, 0.0, 1.2], 0.4);
            for i in 0..8 { let a = i as f32 * 2.4; s.put(&b().shard(P::Haze, [0.0, 0.06, 0.0], [0.3, 0.16, 0.24]), [a.sin() * 1.3, 0.0, 0.9 + a.cos() * 0.5], a) }
            s.page([-1.1, 0.05, 1.4]);
        }
        Find::Pier => {
            s.block(P::Planks, [-0.9, 0.36, -4.4], [0.9, 0.5, 3.6]);
            s.block(P::Planks, [-0.9, -0.1, 3.6], [0.9, 0.24, 4.1]);
            for (x, z) in [(-1.0_f32, -4.2_f32), (1.0, -4.2), (-1.0, -1.4), (1.0, -1.4), (-1.0, 1.4), (1.0, 1.4)] { s.put(&b().cylinder(P::Walnut, [0.0, 0.5, 0.0], [0.2, 1.2, 0.2]).cylinder(P::Snow, [0.0, 1.12, 0.0], [0.22, 0.06, 0.22]), [x, 0.0, z], 0.0) }
            s.hard([0.0, -0.3, -0.4], [0.85, 3.9], 0.7);
            s.one(&sits().set(man::HEAD, -0.3, 0.0, 0.0), [-0.35, 0.05, -4.0], 0.0);
            s.put(&b().segment(P::Wood, [0.0, 0.0, 0.0], [0.3, 1.1, -2.0], 0.035).segment(P::Linen, [0.3, 1.1, -2.0], [0.3, -0.45, -2.1], 0.012), [-0.2, 0.8, -4.2], 0.0);
            s.put(&chair(P::Petrol).scaled(0.9), [0.45, 0.5, -3.5], 0.0);
            s.touch([0.95, 0.9, -1.9]);
            s.put(&b().segment(P::Linen, [1.0, 1.0, -1.4], [1.35, 0.0, -2.4], 0.04).cylinder(P::Linen, [1.0, 0.95, -1.4], [0.26, 0.1, 0.26]), [0.0; 3], 0.0);
            s.put(&b().cube(P::Teal, [0.0, 0.2, 0.0], [0.5, 0.36, 0.34]).cube(P::Cream, [0.0, 0.4, 0.0], [0.52, 0.06, 0.36]), [-0.5, 0.5, -2.4], 0.1);
            s.hold([-0.5, 1.0, -2.4], Holds::Fridge, Rare::Plain);
            s.lantern([0.75, 0.5, 3.2], 1.3, true);
            s.sign("HE ONLY WENT TO LOOK AT THE WATER", [2.0, 0.0, 3.6], -0.2, P::Oak, P::Cream);
        }
        Find::LastRoof => {
            for i in 0..5 { let (h, w) = (0.42 * (i + 1) as f32, 2.5 - i as f32 * 0.5); s.block(P::Brick, [-2.8, -0.2, -w], [2.8, h, w]); s.seen(P::Slate, [-2.9, h - 0.08, -w - 0.06], [2.9, h - 0.012, w + 0.06]) }
            s.block(P::Brick, [1.6, 1.0, -1.1], [2.2, 3.0, -0.5]);
            s.put(&letters("HELP", P::Cream, 0.8, 0.13), [-1.3, 1.0, 2.62], 0.0);
            s.one(&sits(), [0.4, 1.7, 0.1], PI);
            s.put(&b().cube(P::Oak, [0.0, 0.14, 0.0], [0.5, 0.28, 0.32]).segment(P::Red, [-0.1, 0.32, 0.0], [0.14, 0.36, 0.0], 0.06), [-0.7, 2.1, 0.0], 0.3);
            s.touch([-0.7, 2.5, 0.0]);
            s.put(&b().segment(P::Wood, [0.0, 0.0, 0.0], [0.0, 1.9, 0.0], 0.06).cube(P::Linen, [0.44, 1.6, 0.0], [0.8, 0.5, 0.02]), [-2.3, 2.1, 0.0], 0.0);
            // What was carried up, in the order it was thought of.
            for (x, p) in [(-2.2, P::Rose), (-1.7, P::Mustard)] { s.put(&b().cube(p, [0.0, 0.17, 0.0], [0.4, 0.34, 0.2]), [x, 2.1, -0.02], x) }
            s.hold([-1.9, 2.5, 0.0], Holds::Trunk, Rare::Good);
            s.lamp([0.0, 2.9, 0.9], RED, 0.7, 12.0, true);
            s.seen(P::Red, [0.0, 2.1, 0.3], [0.08, 2.2, 0.38]);
            s.page([1.0, 2.13, 0.2]);
        }
        _ => {
            // The band.
            s.block(P::Planks, [-2.6, -0.3, -2.0], [2.6, 0.3, 2.0]);
            s.block(P::Planks, [-2.0, -0.3, -2.6], [2.0, 0.296, 2.6]);
            for (x, z) in [(-2.3_f32, -1.7_f32), (2.3, -1.7), (2.3, 1.7), (-2.3, 1.7)] { s.block(P::Cream, [x - 0.07, 0.3, z - 0.07], [x + 0.07, 3.0, z + 0.07]) }
            s.put(&b().cylinder(P::Teal, [0.0, 3.1, 0.0], [6.0, 0.2, 6.0]).cone(P::Teal, [0.0, 3.8, 0.0], [5.6, 1.2, 5.6]).ball(P::Gold, [0.0, 4.5, 0.0], [0.3, 0.3, 0.3]), [0.0; 3], 0.0);
            let play = stands().set(man::ARM_R, 1.0, 0.4, 0.0).set(man::FORE_R, 1.0, 0.0, 0.0).set(man::ARM_L, 0.9, -0.4, 0.0).set(man::FORE_L, 0.9, 0.0, 0.0);
            for (i, (x, z)) in [(-1.5_f32, -0.8_f32), (-0.4, -1.4), (0.8, -1.3), (1.6, -0.4)].into_iter().enumerate() {
                s.minds(&if i == 1 { dances() } else { play }, [x, 0.3, z], PI + x * 0.2, -0.5);
                let m = match i { 0 => b().segment(P::Gold, [0.0, 1.1, 0.25], [0.1, 1.35, 0.9], 0.07).cone(P::Gold, [0.1, 1.38, 0.95], [0.3, 0.3, 0.3]).rotated([110.0, 0.0, 0.0]), 1 => b().cube(P::Walnut, [0.05, 0.75, 0.36], [0.42, 0.8, 0.2]).cube(P::Walnut, [0.05, 1.45, 0.36], [0.08, 0.8, 0.07]), 2 => b().cylinder(P::Coral, [0.0, 0.345, 0.55], [0.6, 0.65, 0.6]).cylinder(P::Cream, [0.0, 0.69, 0.55], [0.58, 0.04, 0.58]), _ => b().cube(P::Carpet, [0.0, 1.05, 0.32], [0.5, 0.34, 0.16]).cube(P::Porcelain, [0.26, 1.05, 0.32], [0.06, 0.3, 0.17]) };
                s.put(&m, [x, 0.3, z], x * 0.2);
            }
            s.put(&b().cube(P::Iron, [0.0, 0.5, 0.0], [0.06, 1.0, 0.06]).cube(P::Oak, [0.0, 1.08, 0.05], [0.56, 0.4, 0.05]).rotated([-24.0, 0.0, 0.0]).cube(P::Linen, [0.0, 1.1, 0.02], [0.4, 0.28, 0.05]).rotated([-24.0, 0.0, 0.0]), [0.0, 0.3, 0.9], PI);
            s.touch([0.0, 1.5, 1.0]);
            for (x, z) in [(-1.2, 3.5), (0.0, 3.5), (1.2, 3.5)] { s.put(&chair(P::Cream), [x, 0.0, z], 0.0) }
            s.hold([2.0, 0.8, 1.2], Holds::Trunk, Rare::Good);
            s.put(&b().cube(P::Walnut, [0.0, 0.14, 0.0], [0.7, 0.26, 0.3]), [2.0, 0.3, 1.2], 0.6);
            s.lamp([0.0, 2.7, 0.0], WARM, 0.9, 12.0, true);
            s.seen(P::Glow, [-0.14, 2.86, -0.14], [0.14, 3.0, 0.14]);
        }
    }
}

fn open(s: &mut Set, what: Find) {
    match what {
        Find::Parliament => {
            for i in 0..7 {
                let a = (i as f32 - 3.0) * 0.52;
                let (x, z) = (a.sin() * 3.2, -a.cos() * 3.2 + 0.6);
                let p = [P::Rose, P::Petrol, P::Olive, P::Mustard, P::Navy, P::Coral, P::Linen][i];
                s.put(&b().cube(P::Wood, [0.0, 0.8, 0.0], [0.09, 1.6, 0.09]).cube(P::Wood, [0.0, 1.35, 0.0], [1.5, 0.08, 0.08]).cube(p, [0.0, 1.15, 0.0], [0.5, 0.7, 0.28]).cube(p, [-0.49, 1.35, 0.0], [0.5, 0.17, 0.17]).cube(p, [0.49, 1.35, 0.0], [0.5, 0.17, 0.17]).segment(P::Ochre, [0.75, 1.35, 0.0], [0.95, 1.2, 0.0], 0.09).segment(P::Ochre, [-0.75, 1.35, 0.0], [-0.95, 1.5, 0.0], 0.09), [x, 0.0, z], PI - a);
                s.hard([x, 0.0, z], [0.2, 0.2], 1.7);
                let at = s.to(Vec3::new(x, 1.62, z)) + s.c.corner();
                let head = Head { at, yaw: s.yaw + PI - a, nods: 0.0, paint: i as u8, look: STRAW };
                if let Some(f) = s.c.finds.last_mut() { f.heads.push(head) }
            }
            s.put(&b().cube(P::Walnut, [0.0, 0.5, 0.0], [0.6, 0.1, 0.56]).cube(P::Walnut, [0.0, 1.05, 0.26], [0.6, 1.2, 0.08]).cube(P::Carpet, [0.0, 0.57, 0.0], [0.5, 0.06, 0.46]).cube(P::Walnut, [-0.26, 0.22, 0.0], [0.07, 0.46, 0.5]).cube(P::Walnut, [0.26, 0.22, 0.0], [0.07, 0.46, 0.5]).ball(P::Gold, [0.0, 1.7, 0.26], [0.16, 0.16, 0.16]), [0.0, 0.0, 1.8], 0.0);
            s.touch([0.0, 0.8, 1.7]);
            s.put(&table(P::Oak, 0.8, 0.5).cylinder(P::Walnut, [0.1, 0.82, 0.0], [0.12, 0.08, 0.12]).segment(P::Walnut, [0.1, 0.8, 0.0], [-0.18, 0.84, 0.1], 0.03), [1.2, 0.0, 1.8], 0.0);
            s.sign("ITEM 1: THE CROWS", [-1.8, 0.0, 2.6], 0.2, P::Oak, P::Cream);
            s.page([1.3, 0.82, 1.8]);
            s.lantern([2.6, 0.0, 2.4], 1.4, true);
        }
        Find::Tractor => {
            // The furrow it has made is a ring, and deep by now.
            for i in 0..30 { let a = i as f32 / 30.0 * TAU; for r in [3.4_f32, 4.5] { s.put(&b().cube(P::Mud, [0.0, 0.02, 0.0], [0.42, 0.09, r * 0.23]), [a.sin() * r, 0.0, a.cos() * r], a + FRAC_PI_2) } }
            let x = 3.9;
            s.put(&b().cube(P::Coral, [0.0, 0.95, -0.6], [0.8, 0.66, 1.5]).cube(P::Dark, [0.0, 0.95, -1.37], [0.6, 0.5, 0.05]).cube(P::Coral, [0.0, 0.8, 0.5], [0.9, 0.36, 0.9]).cube(P::Iron, [0.0, 1.05, 0.7], [0.5, 0.12, 0.5]).cylinder(P::Iron, [0.25, 1.7, -0.7], [0.09, 0.9, 0.09]).cylinder(P::Rubber, [-0.66, 0.68, 0.5], [1.36, 0.36, 1.36]).rotated([0.0, 0.0, 90.0]).cylinder(P::Rubber, [0.66, 0.68, 0.5], [1.36, 0.36, 1.36]).rotated([0.0, 0.0, 90.0]).cylinder(P::Mustard, [-0.86, 0.68, 0.5], [0.5, 0.05, 0.5]).rotated([0.0, 0.0, 90.0]).cylinder(P::Mustard, [0.86, 0.68, 0.5], [0.5, 0.05, 0.5]).rotated([0.0, 0.0, 90.0]).cylinder(P::Rubber, [-0.45, 0.38, -1.1], [0.76, 0.22, 0.76]).rotated([0.0, 0.0, 90.0]).cylinder(P::Rubber, [0.45, 0.38, -1.1], [0.76, 0.22, 0.76]).rotated([0.0, 0.0, 90.0]).cube(P::Glow, [-0.26, 1.02, -1.4], [0.14, 0.14, 0.04]).segment(P::Iron, [0.0, 1.2, 0.0], [0.0, 1.5, 0.25], 0.05).cylinder(P::Dark, [0.0, 1.5, 0.26], [0.42, 0.04, 0.42]).rotated([50.0, 0.0, 0.0]), [x, 0.0, 0.0], 0.0);
            s.hard([x, 0.0, -0.1], [0.75, 1.2], 1.5);
            let mut one = bodies::of(Kind::Husk, 2);
            for l in &mut one.limbs { for p in &mut l.model.parts { if p.paint.unlit() { p.paint = P::Dark } } }
            s.body(&one, &sits().set(man::ARM_L, 1.1, 0.0, 0.0).set(man::ARM_R, 1.1, 0.0, 0.0), [x, 0.66, 0.7], 0.0);
            s.touch([x - 0.9, 1.3, 0.2]);
            s.put(&b().shard(P::Ochre, [0.0, 0.4, 0.0], [1.8, 1.1, 1.8]).shard(P::Ochre, [0.1, 1.0, 0.0], [1.0, 0.8, 1.0]), [0.0; 3], 0.4);
            s.crate_at([-1.7, 0.0, 0.8], Rare::Plain);
            s.lamp([x - 0.2, 1.2, -2.2], WARM, 0.7, 12.0, true);
        }
        Find::Beehives => {
            for (i, (x, z)) in [(-2.0, -0.6), (-0.9, -1.0), (0.3, -0.8), (1.5, -1.1), (-1.4, 0.8)].into_iter().enumerate() {
                let p = [P::Cream, P::Teal, P::Mustard, P::Rose, P::Haze][i];
                s.put(&b().cube(P::Wood, [0.0, 0.14, 0.0], [0.56, 0.28, 0.5]).cube(p, [0.0, 0.5, 0.0], [0.64, 0.42, 0.58]).cube(p, [0.0, 0.9, 0.0], [0.6, 0.34, 0.54]).cube(P::Slate, [0.0, 1.1, 0.0], [0.74, 0.07, 0.68]).cube(P::Dark, [0.0, 0.36, 0.3], [0.3, 0.05, 0.02]).cube(P::Glow, [0.0, 0.7, 0.295], [0.4, 0.02, 0.02]), [x, 0.0, z], 0.0);
                s.hard([x, 0.0, z], [0.3, 0.27], 1.12);
            }
            s.touch([0.3, 1.2, -0.5]);
            s.one(&kneels(), [1.2, 0.0, 0.3], 0.5);
            for i in 0..16 { let a = i as f32 * 2.4; let r = 1.0 + (i % 5) as f32 * 0.35; s.put(&b().segment(P::Leaf, [0.0, 0.0, 0.0], [0.03, 0.26, 0.0], 0.025).shard([P::Violet, P::Mustard, P::Coral][i % 3], [0.03, 0.3, 0.0], [0.11, 0.09, 0.11]), [a.sin() * r, 0.0, 1.0 + a.cos() * r * 0.8], a) }
            s.sign("TELL THE BEES", [2.3, 0.0, 1.0], -0.2, P::Mustard, P::Dark);
            s.lamp([0.0, 1.3, 0.2], [1.0, 0.72, 0.25], 0.7, 10.0, false);
            s.page([1.9, 0.04, 1.7]);
        }
        Find::Shadows => {
            s.block(P::Bone, [-3.0, -0.2, -1.3], [3.0, 2.7, -1.0]);
            for (i, x) in [-2.3_f32, -1.5, 0.6, 1.4, 2.3].into_iter().enumerate() {
                let k = if i == 2 || i == 3 { 0.66 } else { 1.0 };
                shadow(s, x, k, i == 3);
            }
            s.touch([-0.4, 1.3, -0.8]);
            s.put(&b().ball(P::Coral, [0.0, 0.16, 0.0], [0.32, 0.32, 0.32]), [1.5, 0.0, 0.3], 0.0);
            s.put(&b().segment(P::Linen, [-0.8, 0.02, 0.0], [0.8, 0.02, 0.1], 0.03), [1.0, 0.0, 0.0], 0.0);
            s.suitcase([-2.2, 0.0, -0.5], 0.1);
            s.hold([-2.2, 0.6, -0.5], Holds::Trunk, Rare::Good);
            s.one(&reaches(), [2.4, 0.0, 0.2], 0.1);
            for x in [-1.0, -0.3, 0.3] { s.candle([x, 0.0, -0.6]) }
            s.lamp([-0.3, 0.8, 0.0], WARM, 0.9, 11.0, true);
        }
        Find::FireEngine => {
            // Its nose to the left, along the road.
            s.block(P::Carpet, [-3.6, 0.4, -1.2], [1.6, 2.2, 1.0]);
            s.block(P::Carpet, [1.6, 0.4, -1.1], [3.6, 2.5, 0.9]);
            s.seen(P::Dark, [2.0, 1.5, -1.14], [3.64, 2.2, 0.94]);
            s.seen(P::Cream, [-3.64, 1.0, -1.24], [1.64, 1.14, 1.04]);
            s.put(&letters("ENGINE 9", P::Gold, 0.4, 0.07), [-1.0, 1.65, 1.03], 0.0);
            for x in [-2.4_f32, 2.5] { for z in [-1.0_f32, 0.8] { s.put(&b().cylinder(P::Rubber, [0.0; 3], [1.0, 0.36, 1.0]).rotated([90.0, 0.0, 0.0]).cylinder(P::Steel, [0.0, 0.0, 0.0], [0.4, 0.4, 0.4]).rotated([90.0, 0.0, 0.0]), [x, 0.5, z], 0.0) } }
            for z in [-0.7_f32, 0.3] { s.put(&b().segment(P::Steel, [-3.9, 2.45, z], [2.6, 2.75, z], 0.09), [0.0; 3], 0.0) }
            for i in 0..11 { let x = -3.7 + i as f32 * 0.6; s.put(&b().segment(P::Steel, [x, 2.45 + i as f32 * 0.028, -0.7], [x, 2.45 + i as f32 * 0.028, 0.3], 0.06), [0.0; 3], 0.0) }
            s.put(&b().cube(P::Glass, [0.0; 3], [0.5, 0.2, 0.3]), [2.6, 2.6, -0.1], 0.0);
            // The hose, and him at the end of it.
            let hose = [[-3.4, 0.1, 1.3], [-2.4, 0.1, 2.6], [-0.8, 0.1, 2.2], [0.6, 0.1, 3.2], [1.9, 0.12, 2.9], [2.6, 1.05, 3.0]];
            let mut m = b();
            for w in hose.windows(2) { m = m.segment(P::Ochre, w[0], w[1], 0.13) }
            s.put(&m.segment(P::Gold, [2.6, 1.05, 3.0], [3.4, 1.3, 2.9], 0.12), [0.0; 3], 0.0);
            s.one(&reaches().set(man::ARM_L, 1.2, -0.3, 0.0), [2.4, 0.0, 3.1], -FRAC_PI_2);
            s.put(&b().cylinder(P::Gold, [0.0, 0.0, 0.08], [0.44, 0.06, 0.44]).rotated([90.0, 0.0, 0.0]).cube(P::Iron, [0.0, 0.0, 0.04], [0.12, 0.12, 0.1]), [-3.0, 1.35, 1.02], 0.0);
            s.touch([-3.0, 1.35, 1.15]);
            // The house, what there is of it.
            for (x, h, z) in [(4.4, 1.6, 0.6), (4.7, 0.9, -1.2), (4.5, 2.2, -0.4)] { s.put(&b().cube(P::Burnt, [0.0, h / 2.0, 0.0], [0.3, h, 0.3]), [x, 0.0, z], 0.0) }
            s.hold([0.9, 1.5, 1.05], Holds::Toolbox, Rare::Good);
            s.put(&b().cube(P::Steel, [0.0; 3], [0.7, 0.6, 0.06]), [0.9, 1.45, 1.03], 0.0);
            s.lamp([1.2, 2.9, 0.9], RED, 0.7, 12.0, true);
            s.seen(P::Red, [1.0, 2.2, -0.2], [1.4, 2.36, 0.2]);
        }
        Find::LastTree => {
            s.put(&b().cylinder(P::Walnut, [0.0, 0.7, 0.0], [0.24, 1.5, 0.24]).segment(P::Walnut, [0.0, 1.2, 0.0], [0.5, 2.0, 0.1], 0.1).segment(P::Walnut, [0.0, 1.3, 0.0], [-0.4, 2.1, -0.2], 0.1).shard(P::LeafLight, [0.5, 2.1, 0.1], [0.8, 0.5, 0.8]).shard(P::Leaf, [-0.4, 2.25, -0.2], [0.9, 0.6, 0.8]), [0.0; 3], 0.0);
            for (x0, z0, x1, z1) in [(-1.3_f32, -1.3_f32, 1.3_f32, -1.3_f32), (-1.3, -1.3, -1.3, 1.3), (1.3, -1.3, 1.3, 1.3)] {
                s.put(&b().segment(P::Cream, [x0, 0.65, z0], [x1, 0.65, z1], 0.06).segment(P::Cream, [x0, 0.35, z0], [x1, 0.35, z1], 0.06), [0.0; 3], 0.0);
                for k in 0..4 { let f = k as f32 / 3.0; s.put(&b().cube(P::Cream, [0.0, 0.42, 0.0], [0.09, 0.84, 0.09]), [x0 + (x1 - x0) * f, 0.0, z0 + (z1 - z0) * f], 0.0) }
                s.hard([(x0 + x1) / 2.0, 0.0, (z0 + z1) / 2.0], [((x1 - x0) / 2.0).max(0.04), ((z1 - z0) / 2.0).max(0.04)], 0.8);
            }
            s.put(&b().cylinder(P::Mud, [0.0, 0.03, 0.0], [1.9, 0.08, 1.9]).shard(P::Leaf, [0.3, 0.1, 0.3], [0.3, 0.12, 0.3]).shard(P::Leaf, [-0.4, 0.1, 0.1], [0.24, 0.12, 0.3]), [0.0; 3], 0.0);
            s.one(&kneels(), [0.9, 0.0, 0.6], 0.6);
            s.put(&b().cylinder(P::Teal, [0.0, 0.16, 0.0], [0.26, 0.32, 0.26]).segment(P::Teal, [0.1, 0.12, 0.0], [0.38, 0.36, 0.0], 0.05), [-0.5, 0.0, 0.9], 0.6);
            s.touch([-0.3, 0.7, 0.8]);
            s.sign("PLEASE", [0.0, 0.0, 2.2], 0.0, P::Cream, P::Leaf);
            s.lamp([0.0, 2.9, 0.6], [1.0, 0.85, 0.6], 0.9, 11.0, false);
            s.put(&b().segment(P::Iron, [1.3, 0.0, -1.3], [1.3, 3.0, -1.3], 0.08).segment(P::Iron, [1.3, 3.0, -1.3], [0.2, 3.2, 0.2], 0.07).cube(P::Glow, [0.15, 3.15, 0.25], [0.24, 0.1, 0.24]), [0.0; 3], 0.0);
            s.page([1.6, 0.04, 1.8]);
        }
        Find::Listening => {
            for (i, (x, k)) in [(-2.8_f32, 0.85_f32), (0.0, 1.15), (2.8, 0.7)].into_iter().enumerate() {
                let h = 3.4 * k;
                s.block(P::Concrete, [x - 1.1 * k, -0.2, -1.6 - i as f32 * 0.011], [x + 1.1 * k, h, -0.9 - i as f32 * 0.011]);
                // A hollow, in rings, each a little further in than the one round it.
                let mut m = b();
                for (n, d) in [1.9_f32, 1.5, 1.1, 0.7].into_iter().enumerate() { m = m.cylinder([P::Bone, P::Slate, P::Bone, P::Dark][n], [0.0, 0.0, n as f32 * 0.014], [d * k, 0.03, d * k]).rotated([90.0, 0.0, 0.0]) }
                s.put(&m, [x, h * 0.62, -0.88], 0.0);
            }
            s.put(&b().cube(P::Iron, [0.0, 0.7, 0.0], [0.07, 1.4, 0.07]).cylinder(P::Dark, [0.0, 1.46, -0.05], [0.16, 0.2, 0.16]).rotated([90.0, 0.0, 0.0]), [0.0, 0.0, 0.5], 0.0);
            s.touch([0.0, 1.45, 0.5]);
            s.one(&stands().set(man::HEAD, 0.0, 0.0, 0.3).set(man::ARM_R, 1.9, 0.5, 0.0).set(man::FORE_R, 1.7, 0.0, 0.0), [-1.5, 0.0, 0.3], 0.1);
            s.crate_at([1.7, 0.0, 0.4], Rare::Good);
            s.reads([-0.8, 0.04, 1.3], 34);
            s.lamp([0.0, 3.2, -0.1], [0.75, 0.55, 1.0], 0.7, 12.0, false);
            s.seen(P::Violet, [-0.5, 3.92, -0.88], [0.5, 4.0, -0.8]);
        }
        Find::GlassOrgan => {
            for i in 0..PIPES { let (x, h) = pipe(i); s.put(&b().shard(if i % 2 == 0 { P::Purple } else { P::Slate }, [0.0, h / 2.0, 0.0], [0.5, h, 0.5]).cylinder(P::Iron, [0.0, 0.12, 0.0], [0.5, 0.24, 0.5]), [x, 0.0, -1.2], i as f32); s.hard([x, 0.0, -1.2], [0.18, 0.18], h * 0.8) }
            s.put(&b().cube(P::Walnut, [0.0, 0.42, 0.0], [1.6, 0.84, 0.5]).cube(P::Porcelain, [0.0, 0.87, 0.06], [1.4, 0.05, 0.3]).cube(P::Dark, [0.0, 0.905, 0.0], [1.2, 0.02, 0.14]), [0.0, 0.0, 0.3], 0.0);
            s.touch([0.0, 1.05, 0.4]);
            s.put(&b().cube(P::Oak, [0.0, 0.44, 0.0], [1.0, 0.07, 0.36]).cube(P::Oak, [-0.4, 0.2, 0.0], [0.07, 0.42, 0.3]).cube(P::Oak, [0.4, 0.2, 0.0], [0.07, 0.42, 0.3]), [0.0, 0.0, 1.1], 0.0);
            s.one(&sits_low(), [2.4, 0.0, 0.9], 0.5);
            s.hold([1.0, 0.95, 0.3], Holds::Trunk, Rare::Good);
            s.put(&b().cube(P::Petrol, [0.0, 0.1, 0.0], [0.3, 0.2, 0.24]), [1.05, 0.0, 0.5], 0.0);
            s.lamp([0.0, 2.2, -0.2], [0.75, 0.5, 1.0], 0.9, 13.0, false);
            s.seen(P::Violet, [-0.6, 0.93, 0.1], [0.6, 0.96, 0.14]);
            s.reads([-1.4, 0.04, 1.2], 34);
        }
        _ => {
            // Noon, under glass.
            let mut m = b();
            for i in 0..8 { let a = i as f32 / 8.0 * TAU + 0.39; m = m.segment(P::Cream, [a.sin() * 2.7, 0.0, a.cos() * 2.7], [a.sin() * 2.2, 2.0, a.cos() * 2.2], 0.09).segment(P::Cream, [a.sin() * 2.2, 2.0, a.cos() * 2.2], [0.0, 3.3, 0.0], 0.08) }
            for i in 0..8 { let (a, c) = (i as f32 / 8.0 * TAU + 0.39, (i + 1) as f32 / 8.0 * TAU + 0.39); m = m.segment(P::Cream, [a.sin() * 2.2, 2.0, a.cos() * 2.2], [c.sin() * 2.2, 2.0, c.cos() * 2.2], 0.07) }
            m = m.ball(P::White, [0.0, 2.75, 0.0], [0.5, 0.5, 0.5]);
            s.put(&m, [0.0; 3], 0.0);
            for i in 1..8 { let a = i as f32 / 8.0 * TAU; s.put(&b().cube(P::Haze, [0.0, 0.3, 0.0], [1.9, 0.62, 0.05]), [a.sin() * 2.5, 0.0, a.cos() * 2.5], a) }
            for i in 0..26 { let a = i as f32 * 2.4; let r = 2.0 * (i as f32 / 26.0).sqrt(); s.put(&b().shard(if i % 3 == 0 { P::LeafLight } else { P::Leaf }, [0.0, 0.03, 0.0], [0.7, 0.12, 0.6]), [a.sin() * r, 0.0, a.cos() * r], a) }
            s.put(&super::tableaux::deck_chair(P::Mustard), [-0.7, 0.0, 0.2], 0.3);
            s.put(&super::tableaux::deck_chair(P::Coral), [0.7, 0.0, 0.2], -0.3);
            s.one(&sits().set(man::HIPS, 0.35, 0.0, 0.0), [0.7, -0.05, 0.3], -0.3);
            s.touch([-0.7, 0.8, 0.3]);
            s.put(&b().cylinder(P::Cream, [0.0, 0.25, 0.0], [0.5, 0.5, 0.5]).cylinder(P::Coral, [0.05, 0.58, 0.0], [0.09, 0.16, 0.09]), [0.0, 0.0, -0.6], 0.0);
            s.hold([0.0, 0.7, -0.6], Holds::Fridge, Rare::Good);
            s.lamp([0.0, 2.4, 0.0], [1.0, 0.86, 0.58], 1.9, 17.0, false);
            s.reads([-1.3, 0.1, 1.0], 31);
        }
    }
}

/// Whoever wears no paint of anybody's, but straw.
pub const STRAW: u32 = 77;
/// How many pipes the glass organ has, and where each is and how tall.
pub const PIPES: usize = 9;
pub fn pipe(n: usize) -> (f32, f32) {
    (n as f32 * 0.68 - 2.72, 0.9 + n as f32 * 0.42)
}

/// The shape of somebody, burnt onto a wall.
fn shadow(s: &mut Set, x: f32, k: f32, runs: bool) {
    let lean = if runs { 16.0 } else { 0.0 };
    let m = b().cube(P::Dark, [0.0, 1.05, 0.0], [0.42, 0.7, 0.02]).rotated([0.0, 0.0, lean]).cylinder(P::Dark, [if runs { -0.14 } else { 0.0 }, 1.58, 0.0], [0.28, 0.02, 0.28]).rotated([90.0, 0.0, 0.0]).segment(P::Dark, [-0.1, 0.75, 0.0], [if runs { -0.4 } else { -0.13 }, 0.02, 0.0], 0.018).cube(P::Dark, [-0.12, 0.38, 0.0], [0.15, 0.76, 0.02]).rotated([0.0, 0.0, -lean * 1.4]).cube(P::Dark, [0.12, 0.38, 0.0], [0.15, 0.76, 0.02]).rotated([0.0, 0.0, lean * 1.4]).cube(P::Dark, [0.27, 1.05, 0.0], [0.12, 0.62, 0.02]).rotated([0.0, 0.0, if runs { 60.0 } else { 6.0 }]);
    s.put(&m.scaled(k), [x, 0.0, -0.985], 0.0);
}

fn town(s: &mut Set, what: Find) {
    match what {
        Find::Playground => {
            s.seen(P::Sand, [-7.0, -0.05, -6.4], [7.0, 0.04, 6.4]);
            // A slide one can go up and down.
            let y = s.stairs(P::Teal, [-4.8, 0.0, 3.2], 6, 0.9);
            s.block(P::Teal, [-5.25, y - 0.12, 0.04], [-4.35, y, 1.04]);
            for x in [-5.2_f32, -4.4] { s.block(P::Coral, [x - 0.05, -0.1, 0.1], [x + 0.05, y - 0.12, 0.2]) }
            for i in 0..9 { let k = (i + 1) as f32 / 9.0; let (z0, h) = (0.04 - i as f32 * 0.36, y * (1.0 - k) + 0.1); s.block(P::Mustard, [-5.2, h - 0.12, z0 - 0.36], [-4.4, h, z0]) }
            // What the way down lies on: two beams from the platform to the sand.
            for x in [-5.1_f32, -4.5] { s.put(&b().segment(P::Coral, [x, y - 0.1, 0.02], [x, 0.0, -3.24], 0.09), [0.0; 3], 0.0) }
            // Swings: one of them moves.
            for x in [-1.4_f32, 2.2] { s.put(&b().segment(P::Coral, [x, 2.6, -2.0], [x, 0.0, -1.0], 0.11).segment(P::Coral, [x, 2.6, -2.0], [x, 0.0, -3.0], 0.11), [0.0; 3], 0.0) }
            s.put(&b().segment(P::Coral, [-1.4, 2.6, -2.0], [2.2, 2.6, -2.0], 0.11), [0.0; 3], 0.0);
            s.touch([1.1, 1.0, -1.7]);
            // A seesaw, with a friend at the lower end.
            s.put(&b().cube(P::Iron, [0.0, 0.25, 0.0], [0.3, 0.5, 0.3]).segment(P::Mustard, [-1.7, 0.2, 0.0], [1.7, 0.86, 0.0], 0.16), [3.4, 0.0, 2.6], 0.0);
            s.child(&sits(), [1.95, 0.02, 2.6], -FRAC_PI_2);
            s.put(&bear().scaled(1.3), [4.9, 0.86, 2.6], FRAC_PI_2);
            s.put(&b().cube(P::Oak, [0.0, 0.42, 0.0], [1.7, 0.07, 0.42]).cube(P::Oak, [0.0, 0.75, -0.2], [1.7, 0.3, 0.05]).cube(P::Iron, [-0.7, 0.2, 0.0], [0.07, 0.4, 0.38]).cube(P::Iron, [0.7, 0.2, 0.0], [0.07, 0.4, 0.38]), [0.4, 0.0, -5.6], 0.0);
            // All of them still wait here at four o'clock.
            for x in [-0.1, 0.8] { s.one(&sits(), [x, 0.0, -5.6], PI) }
            s.suitcase([1.7, 0.0, -5.5], 0.2);
            s.hold([1.7, 0.6, -5.5], Holds::Trunk, Rare::Good);
            s.put(&b().cylinder(P::Iron, [0.0, 2.0, 0.0], [0.12, 4.0, 0.12]).cube(P::Glow, [0.0, 4.0, 0.0], [0.4, 0.14, 0.4]), [5.6, 0.0, -3.6], 0.0);
            s.lamp([5.2, 3.7, -3.0], WARM, 1.1, 16.0, true);
            s.page([-0.7, 0.05, -4.8]);
        }
        Find::GarageSale => {
            for (i, (x, z)) in [(-4.0, -1.0), (-1.2, -1.4), (1.6, -1.0), (4.2, -1.4), (-2.6, 2.0), (2.8, 2.2)].into_iter().enumerate() {
                s.put(&table(P::Oak, 1.9, 0.8), [x, 0.0, z], 0.0);
                s.hard([x, 0.0, z], [0.95, 0.4], 0.78);
                for k in 0..5 {
                    let p = [x - 0.74 + k as f32 * 0.37, 0.77, z + if k % 2 == 0 { 0.14 } else { -0.14 }];
                    let m = match (i * 5 + k) % 9 { 0 => b().cylinder(P::Porcelain, [0.0, 0.08, 0.0], [0.13, 0.16, 0.13]), 1 => b().cube(P::Walnut, [0.0, 0.1, 0.0], [0.26, 0.2, 0.16]).cube(P::Cream, [0.0, 0.11, 0.09], [0.12, 0.12, 0.02]), 2 => bear().scaled(0.8), 3 => b().cube(P::Teal, [0.0, 0.03, 0.0], [0.2, 0.05, 0.28]).cube(P::Coral, [0.01, 0.08, 0.0], [0.19, 0.05, 0.26]).cube(P::Cream, [0.0, 0.13, 0.01], [0.2, 0.05, 0.27]), 4 => b().cylinder(P::Gold, [0.0, 0.02, 0.0], [0.12, 0.04, 0.12]).cylinder(P::Gold, [0.0, 0.14, 0.0], [0.03, 0.22, 0.03]).cone(P::Rose, [0.0, 0.3, 0.0], [0.26, 0.16, 0.26]), 5 => b().cube(P::Iron, [0.0, 0.09, 0.0], [0.24, 0.18, 0.16]).cylinder(P::Dark, [0.05, 0.1, 0.09], [0.1, 0.03, 0.1]).rotated([90.0, 0.0, 0.0]), 6 => b().cylinder(P::Mustard, [0.0, 0.1, 0.0], [0.14, 0.2, 0.14]).shard(P::Leaf, [0.0, 0.28, 0.0], [0.22, 0.22, 0.22]), 7 => b().cube(P::Coral, [-0.06, 0.05, 0.0], [0.1, 0.1, 0.26]).cube(P::Coral, [0.07, 0.05, 0.02], [0.1, 0.1, 0.26]), _ => b().cube(P::Gunmetal, [0.0, 0.12, 0.0], [0.28, 0.24, 0.24]).cube(P::Glass, [0.0, 0.13, 0.125], [0.2, 0.16, 0.02]) };
                    s.put(&m, p, k as f32 * 0.7);
                    s.put(&b().cube(P::Cream, [0.0, 0.0, 0.0], [0.09, 0.05, 0.01]).rotated([-20.0, 0.0, 0.0]), [p[0], 0.8, z + 0.36], 0.0);
                }
            }
            s.put(&b().cube(P::Wood, [-1.9, 1.2, 0.0], [0.09, 2.4, 0.09]).cube(P::Wood, [1.9, 1.2, 0.0], [0.09, 2.4, 0.09]).cube(P::Linen, [0.0, 2.1, 0.0], [3.9, 0.6, 0.03]).merged(&letters("EVERYTHING MUST GO", P::Coral, 0.3, 0.05), [0.0, 2.1, 0.03]), [0.0, 0.0, 4.8], 0.0);
            // She sits by the box with the change.
            s.put(&table(P::Cream, 1.0, 0.6).cube(P::Iron, [0.2, 0.82, 0.0], [0.3, 0.12, 0.22]), [0.0, 0.0, 3.4], 0.0);
            s.one(&sits(), [0.0, 0.0, 2.7], PI);
            s.put(&chair(P::Mustard), [0.0, 0.0, 2.7], PI);
            s.touch([0.2, 1.0, 3.5]);
            s.reads([-2.5, 0.8, 1.8], 37);
            s.put(&b().cube(P::Oak, [-0.5, 0.9, 0.0], [0.05, 1.8, 0.05]).cube(P::Oak, [0.5, 0.9, 0.0], [0.05, 1.8, 0.05]).segment(P::Oak, [-0.6, 1.75, 0.0], [2.4, 1.75, 0.0], 0.05).cube(P::Oak, [2.3, 0.9, 0.0], [0.05, 1.8, 0.05]).cube(P::Rose, [0.2, 1.35, 0.0], [0.5, 0.72, 0.08]).cube(P::Petrol, [0.85, 1.3, 0.0], [0.46, 0.8, 0.08]).cube(P::Linen, [1.5, 1.2, 0.0], [0.5, 1.0, 0.08]), [-1.0, 0.0, -4.4], 0.0);
            s.hold([4.6, 0.5, -3.6], Holds::Wardrobe, Rare::Good);
            s.put(&b().cube(P::Walnut, [0.0, 0.95, 0.0], [1.1, 1.9, 0.6]).cube(P::Gold, [0.05, 0.95, 0.31], [0.04, 0.2, 0.03]).cube(P::Dark, [0.0, 0.95, 0.302], [0.02, 1.7, 0.01]), [4.6, 0.0, -4.0], 0.0);
            for i in 0..8 { let x = i as f32 * 0.5 - 1.75; s.seen([P::Glow, P::Coral, P::Mustard, P::Teal][i % 4], [x - 0.05, 2.44, 4.75], [x + 0.05, 2.56, 4.85]) }
            s.lamp([0.0, 2.3, 4.0], WARM, 1.1, 15.0, true);
        }
        Find::Lemonade => {
            s.put(&b().cube(P::Mustard, [0.0, 0.48, 0.0], [1.7, 0.94, 0.56]).cube(P::Cream, [0.0, 0.98, 0.0], [1.84, 0.07, 0.7]).cube(P::Wood, [-0.84, 1.5, 0.0], [0.07, 1.1, 0.07]).cube(P::Wood, [0.84, 1.5, 0.0], [0.07, 1.1, 0.07]).cube(P::Cream, [0.0, 2.14, 0.0], [1.96, 0.42, 0.06]).merged(&letters("LEMONADE", P::Coral, 0.24, 0.045), [0.0, 2.16, 0.045]).merged(&letters("1", P::Coral, 0.3, 0.05), [0.0, 0.5, 0.295]).cylinder(P::Haze, [0.4, 1.17, 0.0], [0.22, 0.3, 0.22]).cylinder(P::Mustard, [0.4, 1.12, 0.0], [0.23, 0.18, 0.23]).cylinder(P::Haze, [0.0, 1.07, 0.12], [0.08, 0.12, 0.08]).cylinder(P::Haze, [-0.2, 1.07, 0.12], [0.08, 0.12, 0.08]).cylinder(P::Haze, [-0.4, 1.07, 0.12], [0.08, 0.12, 0.08]), [0.0; 3], 0.0);
            s.hard([0.0; 3], [0.88, 0.3], 1.0);
            s.child(&stands().set(man::ARM_R, 2.7, 0.0, 0.3), [-0.1, 0.3, -0.7], PI);
            s.block(P::Oak, [-0.5, -0.1, -1.0], [0.3, 0.3, -0.42]);
            s.touch([0.0, 1.15, 0.2]);
            s.put(&b().cylinder(P::Iron, [0.0, 0.08, 0.0], [0.16, 0.16, 0.16]), [0.7, 1.02, 0.1], 0.0);
            s.lamp([0.0, 1.8, 0.8], [1.0, 0.8, 0.4], 0.8, 10.0, false);
            s.seen(P::Glow, [-0.7, 1.86, 0.02], [0.7, 1.91, 0.08]);
            s.reads([1.4, 0.04, 0.6], 41);
        }
        Find::Pool => {
            for (x0, x1, z0, z1) in [(-6.0, 6.0, -4.4, -3.8), (-6.0, 6.0, 2.2, 2.8), (-6.0, -5.4, -3.8, 2.2), (5.4, 6.0, -3.8, 2.2)] { s.block(P::Tile, [x0, -0.1, z0], [x1, 0.4, z1]) }
            s.block(P::Haze, [-5.4, -0.1, -3.8], [5.4, 0.26, 2.2]);
            for i in 0..4 { let z = -3.0 + i as f32 * 1.4; s.seen(P::Navy, [-5.0, 0.26, z], [5.0, 0.275, z + 0.1]) }
            // Frozen as they were: one floats, one has just jumped.
            s.put(&b().cylinder(P::Coral, [0.0, 0.1, 0.0], [1.1, 0.22, 1.1]).cylinder(P::Cream, [0.0, 0.1, 0.0], [0.5, 0.225, 0.5]), [2.0, 0.26, -1.6], 0.0);
            s.one(&lies(), [-2.4, 0.2, -0.4], 0.6);
            s.put(&b().cylinder(P::Mustard, [0.0, 0.07, 0.0], [0.5, 0.12, 0.5]), [-3.2, 0.27, 0.8], 0.0);
            s.block(P::Cream, [-0.4, 0.4, -4.3], [0.4, 0.5, -2.6]);
            s.child(&Stance { up: Vec3::new(0.0, 0.0, 0.0), ..reaches() }.set(man::ARM_L, 1.5, 0.0, 0.0), [0.0, 0.5, -2.9], PI);
            // The chair of whoever sees that nobody drowns.
            for (x, z) in [(3.2_f32, 3.5_f32), (4.2, 3.5), (3.2, 4.5), (4.2, 4.5)] { s.put(&b().cube(P::Wood, [0.0, 0.85, 0.0], [0.09, 1.7, 0.09]), [x, 0.0, z], 0.0) }
            s.seen(P::Coral, [3.1, 1.7, 3.4], [4.3, 1.8, 4.6]);
            s.seen(P::Coral, [3.1, 1.8, 4.5], [4.3, 2.6, 4.6]);
            s.one(&sits(), [3.7, 1.35, 4.1], 0.0);
            s.put(&b().segment(P::Linen, [0.0, 0.5, 0.0], [0.0, 0.0, 0.0], 0.015).cube(P::Gold, [0.0, -0.02, 0.0], [0.08, 0.05, 0.05]), [3.08, 1.3, 3.5], 0.0);
            s.touch([3.08, 1.3, 3.5]);
            s.sign("NO RUNNING  NO DIVING", [-3.0, 0.0, 3.8], 0.0, P::Cream, P::Coral);
            for (x, p) in [(-5.0, P::Rose), (-4.1, P::Mustard)] { s.put(&super::tableaux::deck_chair(p), [x, 0.0, 4.6], 0.1) }
            s.crate_at([5.2, 0.0, 3.6], Rare::Good);
            s.lamp([0.0, 0.8, -2.7], [0.4, 0.85, 1.0], 1.0, 15.0, false);
            for x in [-3.0_f32, 0.0, 3.0] { s.seen(P::Aether, [x - 0.2, 0.28, -3.79], [x + 0.2, 0.38, -3.74]) }
        }
        Find::Clock => {
            s.put(&b().cylinder(P::Iron, [0.0, 1.6, 0.0], [0.24, 3.2, 0.24]).cylinder(P::Iron, [0.0, 0.25, 0.0], [0.6, 0.5, 0.6]).cylinder(P::Gold, [0.0, 0.54, 0.0], [0.4, 0.08, 0.4]).cylinder(P::Iron, [0.0, 3.7, 0.0], [1.3, 0.4, 1.3]).rotated([90.0, 0.0, 0.0]).cylinder(P::Glow, [0.0, 3.7, 0.0], [1.1, 0.44, 1.1]).rotated([90.0, 0.0, 0.0]).cone(P::Iron, [0.0, 4.5, 0.0], [0.4, 0.5, 0.4]), [0.0; 3], 0.0);
            let mut m = b();
            for i in 0..12 { let a = i as f32 / 12.0 * TAU; m = m.cube(P::Dark, [a.sin() * 0.45, 3.7 + a.cos() * 0.45, 0.225], [0.05, 0.1, 0.014]).rotated([0.0, 0.0, -a.to_degrees()]) }
            s.put(&m, [0.0; 3], 0.0);
            s.put(&b().cube(P::Gold, [0.0, 0.0, 0.14], [0.2, 0.26, 0.06]).cylinder(P::Dark, [0.0, 0.0, 0.17], [0.07, 0.04, 0.07]).rotated([90.0, 0.0, 0.0]), [0.0, 1.35, 0.0], 0.0);
            s.touch([0.0, 1.35, 0.25]);
            s.one(&looks_up(), [0.7, 0.0, 1.1], 0.4);
            s.put(&b().shard(P::Rose, [0.0, 0.0, 0.0], [0.2, 0.2, 0.2]).segment(P::Leaf, [0.0, -0.1, 0.0], [0.0, -0.4, 0.0], 0.04), [0.42, 0.95, 0.9], 0.0);
            s.lamp([0.0, 3.7, 0.9], WARM, 0.9, 14.0, false);
        }
        Find::FullBus => {
            s.block(P::Mustard, [-5.0, 0.35, -2.4], [5.0, 1.35, 0.2]);
            s.seen(P::Cream, [-5.0, 2.6, -2.4], [5.0, 2.95, 0.2]);
            s.hard([0.0, 1.3, -1.1], [5.0, 1.3], 1.7);
            for i in 0..=6 { let x = -4.93 + i as f32 * 1.643; for z in [-2.33_f32, 0.13] { s.seen(P::Mustard, [x - 0.07, 1.35, z - 0.06], [x + 0.07, 2.6, z + 0.06]) } }
            for x in [-3.4_f32, 3.2] { for z in [-2.2_f32, 0.0] { s.put(&b().cylinder(P::Rubber, [0.0; 3], [0.96, 0.34, 0.96]).rotated([90.0, 0.0, 0.0]), [x, 0.48, z], 0.0) } }
            s.put(&b().cube(P::Dark, [0.0; 3], [2.6, 0.32, 0.05]).merged(&letters("41 HOME", P::Spark, 0.2, 0.035), [0.0, 0.0, 0.035]), [-2.6, 2.77, 0.22], 0.0);
            for i in 0..5 { for z in [-1.8_f32, -0.4] { let x = -3.7 + i as f32 * 1.5; if (i, z > -1.0) == (3, false) { continue } s.minds(&sits(), [x, 0.75, z], -FRAC_PI_2, -0.55); s.seen(P::Petrol, [x - 0.44, 1.2, z - 0.24], [x - 0.36, 1.86, z + 0.24]) } }
            // The door, and the stop by it.
            s.seen(P::Dark, [3.9, 0.5, 0.2], [4.8, 2.5, 0.23]);
            s.put(&b().cube(P::Iron, [0.0, 1.2, 0.0], [0.08, 2.4, 0.08]).cube(P::Cream, [0.0, 2.2, 0.0], [0.6, 0.5, 0.05]).merged(&letters("STOP", P::Coral, 0.16, 0.03), [0.0, 2.2, 0.035]).cube(P::Iron, [0.0, 1.25, 0.05], [0.16, 0.2, 0.07]).cylinder(P::Red, [0.0, 1.25, 0.09], [0.09, 0.03, 0.09]).rotated([90.0, 0.0, 0.0]), [3.4, 0.0, 1.5], 0.0);
            s.touch([3.4, 1.3, 1.6]);
            s.one(&stands(), [2.4, 0.0, 1.8], 0.0);
            s.suitcase([1.8, 0.0, 1.7], 0.1);
            s.hold([1.8, 0.6, 1.7], Holds::Trunk, Rare::Good);
            // A light over the door, for whoever gets off.
            s.seen(P::Glow, [4.0, 2.56, 0.2], [4.7, 2.66, 0.3]);
            s.lamp([3.7, 2.4, 1.0], COOL, 0.8, 14.0, true);
            s.seen(P::Aether, [-4.4, 2.54, -1.2], [3.4, 2.59, -1.0]);
            s.page([4.4, 0.05, 2.4]);
        }
        Find::Televisions => {
            for (i, (x, y, w)) in SCREENS.into_iter().enumerate() { let p = [P::Walnut, P::Gunmetal, P::Olive, P::Oak][i % 4]; s.block(p, [x - w / 2.0, y - 0.31, -1.1], [x + w / 2.0, y + 0.31, -0.5]); s.seen(P::Glass, [x - w / 2.0 + 0.07, y - 0.24, -0.5], [x + w / 2.0 - 0.2, y + 0.24, -0.484]); s.seen(P::Gold, [x + w / 2.0 - 0.14, y + 0.08, -0.5], [x + w / 2.0 - 0.07, y + 0.15, -0.47]) }
            s.one(&sits(), [0.2, 0.0, 1.4], 0.0);
            s.put(&b().cube(P::Carpet, [0.0, 0.3, 0.0], [1.0, 0.36, 0.8]).cube(P::Carpet, [0.0, 0.7, 0.36], [1.0, 0.7, 0.2]).cube(P::Carpet, [-0.5, 0.45, 0.0], [0.16, 0.56, 0.8]).cube(P::Carpet, [0.5, 0.45, 0.0], [0.16, 0.56, 0.8]), [0.2, 0.0, 1.45], 0.0);
            s.put(&b().cube(P::Iron, [0.0, 0.4, 0.0], [0.4, 0.8, 0.3]).segment(P::Red, [0.0, 0.8, 0.1], [0.0, 1.05, 0.25], 0.06), [-1.5, 0.0, 0.1], 0.0);
            s.touch([-1.5, 1.0, 0.25]);
            s.put(&b().segment(P::Rubber, [-1.5, 0.03, 0.0], [-0.6, 0.03, -0.5], 0.05).segment(P::Rubber, [-1.5, 0.03, 0.2], [-2.1, 0.03, 0.8], 0.05), [0.0; 3], 0.0);
            s.hold([1.4, 0.5, 0.5], Holds::Toolbox, Rare::Plain);
            s.put(&b().cube(P::Olive, [0.0, 0.18, 0.0], [0.5, 0.36, 0.3]), [1.4, 0.0, 0.5], 0.3);
            s.lamp([-1.4, 1.3, 0.6], RED, 0.3, 6.0, true);
            s.page([0.9, 0.04, 1.8]);
        }
        Find::Fountain => {
            for (x0, x1, z0, z1) in [(-3.4, 3.4, -3.4, -3.0), (-3.4, 3.4, 3.0, 3.4), (-3.4, -3.0, -3.0, 3.0), (3.0, 3.4, -3.0, 3.0)] { s.block(P::Sandstone, [x0, -0.1, z0], [x1, 0.56, z1]) }
            s.block(P::Slate, [-3.0, -0.1, -3.0], [3.0, 0.32, 3.0]);
            for i in 0..46 { let (a, r) = (i as f32 * 2.4, 1.1 + (i % 7) as f32 * 0.27); s.put(&b().cylinder(if i % 3 == 0 { P::Copper } else { P::Gold }, [0.0; 3], [0.07, 0.012, 0.07]), [a.sin() * r, 0.332, a.cos() * r], 0.0) }
            s.put(&b().cylinder(P::Sandstone, [0.0, 0.7, 0.0], [0.7, 1.4, 0.7]).cylinder(P::Sandstone, [0.0, 1.45, 0.0], [2.2, 0.22, 2.2]).cylinder(P::Slate, [0.0, 1.565, 0.0], [1.9, 0.02, 1.9]).cylinder(P::Sandstone, [0.0, 1.9, 0.0], [0.36, 0.8, 0.36]), [0.0; 3], 0.0);
            s.hard([0.0; 3], [0.3, 0.3], 2.3);
            // On top of it somebody holds up a sun.
            let mut stone = bodies::person(5, 0);
            for l in &mut stone.limbs { for p in &mut l.model.parts { p.paint = P::Bone } }
            s.body(&stone, &looks_up().set(man::ARM_L, 2.9, 0.0, -0.2).set(man::ARM_R, 2.9, 0.0, 0.2), [0.0, 2.3, 0.0], PI);
            s.put(&b().ball(P::Gold, [0.0; 3], [0.7, 0.7, 0.7]), [0.0, 4.75, 0.0], 0.0);
            s.touch([0.0, 0.8, 3.0]);
            s.one(&sits(), [-1.6, 0.1, 3.25], PI);
            s.child(&reaches(), [1.4, 0.0, 3.9], 0.0);
            for (x, z) in [(-5.2, -5.2), (5.2, -5.2)] { s.put(&b().cylinder(P::Concrete, [0.0, 0.35, 0.0], [1.2, 0.7, 1.2]).cylinder(P::Walnut, [0.0, 1.6, 0.0], [0.16, 2.0, 0.16]).segment(P::Walnut, [0.0, 2.3, 0.0], [0.5, 3.2, 0.1], 0.09).segment(P::Walnut, [0.0, 2.1, 0.0], [-0.5, 3.0, -0.1], 0.09), [x, 0.0, z], x) }
            s.crate_at([4.6, 0.0, 3.6], Rare::Good);
            s.lamp([0.0, 1.3, 2.4], [0.5, 0.85, 1.0], 1.0, 14.0, false);
            for x in [-2.0_f32, 0.0, 2.0] { s.seen(P::Aether, [x - 0.14, 0.32, 2.4], [x + 0.14, 0.4, 2.6]) }
        }
        Find::Heads => {
            for x in [-1.9_f32, 1.9] { s.block(P::Iron, [x - 0.05, -0.1, -1.2], [x + 0.05, 2.3, -0.7]) }
            for r in 0..3 {
                let y = 0.55 + r as f32 * 0.65;
                s.seen(P::Steel, [-1.85, y - 0.04, -1.2], [1.85, y, -0.7]);
                for i in 0..6 {
                    if (r, i) == (1, 3) { continue }
                    let (paint, look) = (s.rng.below(8) as u8, s.rng.below(7) as u32);
                    let mut h = bodies::person(paint, look).limbs[man::HEAD].model.clone();
                    for p in &mut h.parts { if p.paint == P::Glow { p.paint = P::Dark } }
                    let t = s.rng.range(-0.3, 0.3);
                    s.put(&h, [-1.5 + i as f32 * 0.6, y, -0.95], PI + t);
                }
            }
            s.hard([0.0, 0.0, -0.95], [1.9, 0.26], 2.2);
            // One sits ready, without.
            let mut n = bodies::person(2, 0);
            let sat = sits();
            let (at, _) = n.place(&sat)[man::HEAD];
            n.limbs[man::HEAD].model = b();
            s.put(&chair(P::Iron), [0.3, 0.0, 0.7], PI);
            s.body(&n, &sat, [0.3, 0.0, 0.7], PI);
            let at = s.to(Vec3::new(0.3, 0.0, 0.7) + Quat::from_rotation_y(PI) * at) + s.c.corner();
            let head = Head { at, yaw: s.yaw + PI, nods: 0.0, paint: 2, look: 3 };
            if let Some(f) = s.c.finds.last_mut() { f.heads.push(head) }
            s.touch([0.3, 1.4, 0.75]);
            s.reads([-1.2, 0.05, 0.6], 46);
            s.put(&b().cube(P::Mustard, [0.0; 3], [1.6, 0.34, 0.04]).merged(&letters("ONE SIZE", P::Dark, 0.18, 0.03), [0.0, 0.0, 0.03]), [0.0, 2.48, -0.72], 0.0);
            // What the sign and its lamp are fixed to.
            s.seen(P::Steel, [-1.86, 2.2, -0.8], [1.86, 2.33, -0.725]);
            s.hold([1.6, 0.5, 0.6], Holds::Toolbox, Rare::Plain);
            s.put(&b().cube(P::Coral, [0.0, 0.18, 0.0], [0.5, 0.36, 0.3]), [1.6, 0.0, 0.6], 0.3);
            s.lamp([0.0, 2.5, 0.4], COOL, 0.8, 10.0, true);
            s.seen(P::Aether, [-0.6, 2.63, -0.8], [0.6, 2.7, -0.6]);
        }
        _ => {
            // The end of a shift: a queue at the clock.
            s.block(P::Concrete, [-1.6, -0.1, -2.4], [1.6, 2.5, -2.1]);
            s.put(&b().cube(P::Oak, [0.0, 0.0, 0.1], [0.5, 0.7, 0.2]).cylinder(P::Glow, [0.0, 0.14, 0.21], [0.34, 0.03, 0.34]).rotated([90.0, 0.0, 0.0]).cube(P::Dark, [0.0, 0.2, 0.235], [0.02, 0.12, 0.01]).cube(P::Dark, [0.05, 0.14, 0.235], [0.1, 0.02, 0.012]).cube(P::Iron, [0.0, -0.22, 0.22], [0.3, 0.08, 0.06]), [0.0, 1.45, -2.1], 0.0);
            for r in 0..3 { for i in 0..5 { s.put(&b().cube(P::Cream, [0.0; 3], [0.1, 0.18, 0.02]), [0.6 + i as f32 * 0.16, 1.2 + r as f32 * 0.26, -2.08], 0.0) } }
            s.touch([0.0, 1.35, -1.8]);
            for i in 0..4 { s.husk(&if i == 1 { slumps() } else { stands().set(man::HEAD, -0.3, 0.0, 0.0) }, [-0.9, 0.0, -1.5 + i as f32 * 0.95], 0.05) }
            s.put(&letters("THANK YOU FOR YOUR TIME", P::Mustard, 0.16, 0.03), [0.0, 2.25, -2.08], 0.0);
            s.put(&b().cube(P::Teal, [0.0, 0.14, 0.0], [0.3, 0.26, 0.18]).segment(P::Iron, [-0.08, 0.3, 0.0], [0.08, 0.3, 0.0], 0.03), [-0.4, 0.0, -0.6], 0.3);
            s.put(&b().cube(P::Steel, [0.0, 0.95, 0.0], [0.9, 1.9, 0.5]).cube(P::Dark, [0.0, 0.95, 0.252], [0.02, 1.7, 0.01]).cube(P::Dark, [-0.22, 1.5, 0.252], [0.24, 0.16, 0.01]).cube(P::Dark, [0.22, 1.5, 0.252], [0.24, 0.16, 0.01]), [2.2, 0.0, -1.6], 0.0);
            s.hold([2.2, 1.2, -1.3], Holds::Locker, Rare::Good);
            s.reads([1.1, 0.04, -0.7], 25);
            s.lamp([0.0, 2.6, -1.2], COOL, 0.8, 11.0, true);
            s.seen(P::Aether, [-0.5, 2.5, -2.3], [0.5, 2.56, -1.9]);
        }
    }
}

/// The screens in the wall of televisions: where the middle of each is, and how wide it is with its case.
pub const SCREENS: [(f32, f32, f32); 8] = [(-1.35, 0.31, 0.86), (-0.44, 0.31, 0.9), (0.48, 0.31, 0.86), (1.38, 0.31, 0.88), (-0.92, 0.95, 0.88), (0.0, 0.95, 0.86), (0.93, 0.95, 0.9), (0.1, 1.59, 0.94)];

/// Where the lamps over a billboard are.
pub const BOARD_LAMPS: [f32; 3] = [-2.4, 0.0, 2.4];

fn wayside(s: &mut Set, what: Find) {
    match what {
        Find::Billboard => {
            let y = 8.0 * RISE;
            for i in 0..8 { let (x, h) = (-3.9 + i as f32 * TREAD, (i + 1) as f32 * RISE); s.block(P::Iron, [x, h - 0.1, -0.1], [x + TREAD, h, 1.0]) }
            for z in [0.05_f32, 0.85] { s.put(&b().segment(P::Iron, [-3.9, 0.05, z], [-3.9 + 8.0 * TREAD, y - 0.2, z], 0.08), [0.0; 3], 0.0) }
            s.block(P::Planks, [-3.9 + 8.0 * TREAD, y - 0.12, -0.4], [3.6, y, 1.0]);
            s.block(P::Planks, [-3.6, y - 0.115, -0.4], [-3.9 + 8.0 * TREAD, y - 0.005, -0.12]);
            for x in [-3.2_f32, 0.0, 3.2] { s.block(P::Walnut, [x - 0.14, -0.1, -0.75], [x + 0.14, y + 3.0, -0.47]) }
            s.block(P::Cream, [-3.6, y + 0.3, -0.46], [3.6, y + 3.1, -0.4]);
            s.put(&b().cube(P::Teal, [0.0, 1.4, 0.0], [7.4, 0.14, 0.16]).cube(P::Teal, [0.0, -1.4, 0.0], [7.4, 0.14, 0.16]).cube(P::Teal, [-3.66, 0.0, 0.0], [0.14, 2.7, 0.16]).cube(P::Teal, [3.66, 0.0, 0.0], [0.14, 2.7, 0.16]), [0.0, y + 1.7, -0.41], 0.0);
            const SAYS: [[&str; 2]; 6] = [["TOMORROW", "WILL BE BRIGHTER"], ["YOU ARE", "ALMOST THERE"], ["SUN CREAM", "NEVER BE WITHOUT"], ["BEACHES", "THIS WAY, 2 MILES"], ["WAS IT YOU?", "WE STILL MISS YOU"], ["LIVE FOR EVER", "ASK US HOW"]];
            let says = SAYS[s.rng.below(SAYS.len())];
            s.put(&letters(says[0], P::Coral, 0.74, 0.13), [0.0, y + 2.2, -0.36], 0.0);
            s.put(&letters(says[1], P::Dark, 0.36, 0.06), [0.0, y + 1.25, -0.37], 0.0);
            for x in BOARD_LAMPS { s.put(&b().segment(P::Iron, [0.0, 0.0, 0.0], [0.0, 0.35, 0.9], 0.05).cube(P::Iron, [0.0, 0.33, 0.95], [0.4, 0.12, 0.2]), [x, y + 3.1, -0.4], 0.0) }
            s.one(&reaches(), [1.9, y, 0.2], 0.0);
            s.put(&b().cylinder(P::Coral, [0.0, 0.14, 0.0], [0.26, 0.26, 0.26]), [2.5, y, 0.4], 0.0);
            s.put(&b().cube(P::Iron, [0.0, 0.0, 0.0], [0.24, 0.3, 0.12]).segment(P::Red, [0.0, 0.05, 0.06], [0.0, 0.18, 0.2], 0.05), [-0.4, y + 0.95, -0.3], 0.0);
            s.touch([-0.4, y + 1.05, -0.1]);
            s.crate_at([3.1, y, 0.5], Rare::Good);
            s.lamp([-3.4, 1.7, 1.6], WARM, 0.5, 9.0, true);
            s.put(&b().cube(P::Wood, [0.0, 0.6, 0.0], [0.08, 1.2, 0.08]).cube(P::Glow, [0.0, 1.3, 0.0], [0.14, 0.2, 0.14]), [-4.1, 0.0, 1.5], 0.0);
        }
        Find::TollGate => {
            for (x0, x1, z0, z1, h) in [(-1.0, 1.0, -1.6, -1.5, 2.3), (-1.0, -0.9, -1.5, 0.3, 2.3), (0.9, 1.0, -1.5, -0.5, 2.3), (-0.9, 1.0, 0.3, 0.4, 1.0)] { s.block(P::Cream, [x0, -0.1, z0], [x1, h, z1]) }
            s.seen(P::Coral, [-1.3, 2.3, -1.9], [1.3, 2.5, 0.8]);
            s.put(&letters("TOLL", P::Cream, 0.16, 0.03), [0.0, 2.4, 0.81], 0.0);
            let mut n = bodies::of(Kind::Husk, 0);
            for l in &mut n.limbs { for p in &mut l.model.parts { if p.paint.unlit() { p.paint = P::Glow } } }
            s.body(&n, &reaches(), [0.0, 0.0, -0.5], PI);
            s.put(&b().cylinder(P::Gold, [0.0, 0.06, 0.0], [0.3, 0.1, 0.3]), [0.4, 1.0, 0.32], 0.0);
            s.touch([0.2, 1.2, 0.4]);
            s.block(P::Iron, [1.4, -0.1, 0.9], [1.8, 1.05, 1.3]);
            s.sign("NO CHANGE GIVEN. NOTHING CHANGES.", [-1.6, 0.0, 1.2], 0.1, P::Cream, P::Dark);
            s.hold([-0.6, 1.0, -1.2], Holds::Register, Rare::Good);
            s.put(&b().cube(P::Iron, [0.0, 0.42, 0.0], [0.4, 0.84, 0.4]), [-0.6, 0.0, -1.2], 0.0);
            s.lamp([0.0, 2.0, 0.5], COOL, 0.8, 11.0, true);
            s.seen(P::Aether, [-0.5, 2.24, -0.3], [0.5, 2.3, -0.1]);
        }
        Find::SpeedCamera => {
            s.put(&b().cylinder(P::Iron, [0.0, 1.1, 0.0], [0.16, 2.2, 0.16]).cube(P::Mustard, [0.0, 2.45, 0.0], [0.6, 0.62, 0.8]).cube(P::Dark, [0.0, 2.32, 0.41], [0.44, 0.26, 0.03]).cube(P::Porcelain, [0.0, 2.62, 0.41], [0.44, 0.18, 0.03]).cube(P::Iron, [0.0, 0.1, 0.0], [0.5, 0.2, 0.5]), [0.0; 3], 0.0);
            s.put(&b().cube(P::Iron, [0.0, 0.0, 0.0], [0.3, 0.4, 0.2]).cube(P::Red, [0.0, 0.08, 0.105], [0.06, 0.06, 0.02]), [0.0, 1.2, 0.14], 0.0);
            s.touch([0.0, 1.2, 0.3]);
            for i in 0..6 { let a = i as f32 * 1.7; s.put(&b().cube(P::Porcelain, [0.0, 0.01, 0.0], [0.2, 0.012, 0.22]).cube(P::Slate, [0.0, 0.018, -0.01], [0.16, 0.008, 0.15]), [a.sin() * 0.7, 0.0, 0.5 + a.cos() * 0.4], a) }
            s.husk(&slumps(), [-0.6, 0.0, -0.4], PI - 0.4);
            s.lamp([0.0, 1.5, 0.6], RED, 0.35, 8.0, true);
        }
        Find::BearTruck => {
            // On its side, its doors to the road, and its load all over the place.
            s.block(P::Cream, [-3.4, -0.2, -1.8], [1.4, 2.1, -1.68]);
            s.block(P::Cream, [-3.4, -0.2, -1.68], [-3.28, 2.1, 0.4]);
            s.block(P::Cream, [1.28, -0.2, -1.68], [1.4, 2.1, 0.4]);
            s.seen(P::Cream, [-3.4, 2.1, -1.8], [1.4, 2.22, 0.4]);
            s.block(P::Coral, [1.7, -0.2, -1.7], [3.4, 1.9, 0.3]);
            s.seen(P::Dark, [2.3, 0.2, 0.3], [3.2, 1.6, 0.33]);
            for x in [-2.6_f32, 0.6, 2.6] { for y in [0.4_f32, 1.7] { s.put(&b().cylinder(P::Rubber, [0.0; 3], [0.9, 0.3, 0.9]).rotated([90.0, 0.0, 0.0]), [x, y, if x > 2.0 { -1.87 } else { -1.98 }], 0.0) } }
            s.put(&letters("SOFT TOYS", P::Coral, 0.5, 0.08), [-1.0, 2.26, -0.7], 0.0);
            for i in 0..46 {
                let k = i as f32 / 46.0;
                let (x, z) = (-1.0 + (i as f32 * 2.4).sin() * (1.0 + k * 2.4), -0.9 + k * 4.6 + (i as f32 * 1.7).cos() * 0.4);
                let y = if z < 0.4 { (0.28 + (i % 7) as f32 * 0.012) * (i % 3) as f32 } else { 0.0 };
                if z < 0.5 && !(-3.0..1.0).contains(&x) { continue }
                // Those further up sit on the boxes they came in.
                if y > 0.0 { s.put(&b().cube(P::Tan, [0.0, y / 2.0 - 0.05, 0.0], [0.34, y + 0.1, 0.3]), [x, 0.0, z], i as f32 * 1.3) }
                let mut m = bear().scaled(1.1);
                let p = [P::Oak, P::Tan, P::Walnut, P::Rose, P::Cream][i % 5];
                for q in &mut m.parts { if q.paint == P::Oak { q.paint = p } }
                s.put(&if i % 4 == 0 { turned(m, Quat::from_rotation_x(1.4), Vec3::Y * 0.1) } else { m }, [x, y, z], i as f32 * 1.3);
            }
            s.touch([0.6, 0.7, 1.4]);
            // The driver has begun to put them in a row.
            s.one(&kneels(), [2.6, 0.0, 2.2], FRAC_PI_2);
            s.crate_at([2.6, 0.0, 1.0], Rare::Good);
            s.lamp([-1.0, 1.7, -0.2], WARM, 0.8, 11.0, true);
            s.seen(P::Glow, [-1.2, 2.02, -0.8], [-0.8, 2.09, -0.5]);
        }
        Find::ShoeTree => {
            let mut m = b().cylinder(P::Walnut, [0.0, 1.7, 0.0], [0.5, 3.4, 0.5]);
            for i in 0..8 {
                let a = i as f32 * 0.8;
                let (x, y, z) = (a.sin() * 1.9, 3.4 + (i % 3) as f32 * 0.7, a.cos() * 1.9);
                m = m.segment(P::Walnut, [0.0, 2.4 + i as f32 * 0.12, 0.0], [x, y, z], 0.12);
                for k in 0..3 {
                    let f = 0.45 + k as f32 * 0.25;
                    let low = 2.4 + i as f32 * 0.12;
                    let (sx, sy, sz) = (x * f, low + (y - low) * f, z * f);
                    let long = 0.4 + (i * 3 + k) as f32 % 4.0 * 0.22;
                    let p = [P::Coral, P::Teal, P::Cream, P::Walnut, P::Mustard, P::Navy, P::Dark][(i * 3 + k) % 7];
                    m = m.segment(P::Linen, [sx, sy, sz], [sx, sy - long, sz], 0.015).cube(p, [sx - 0.06, sy - long - 0.05, sz], [0.1, 0.1, 0.26]).cube(p, [sx + 0.06, sy - long - 0.12, sz + 0.03], [0.1, 0.1, 0.26]);
                }
            }
            s.put(&m, [0.0; 3], 0.0);
            s.hard([0.0; 3], [0.2, 0.2], 3.2);
            s.touch([0.0, 1.3, 0.35]);
            s.sign("LEAVE THEM. WALK ON.", [1.2, 0.0, 1.5], -0.1, P::Oak, P::Cream);
            s.one(&sits_low(), [-0.9, 0.0, 0.6], PI - 0.3);
            for i in 0..5 { let a = i as f32 * 2.0; s.put(&b().cube([P::Coral, P::Cream, P::Teal][i % 3], [0.0, 0.05, 0.0], [0.11, 0.1, 0.27]), [a.sin() * 1.3, 0.0, a.cos() * 1.3], a) }
            s.lantern([-1.7, 0.0, 1.5], 1.3, true);
        }
        Find::Platform => {
            s.block(P::Concrete, [-3.8, -0.2, 0.2], [3.8, 0.42, 2.6]);
            s.seen(P::Mustard, [-3.8, 0.42, 2.3], [3.8, 0.435, 2.42]);
            for x in [-2.6_f32, 2.6] { s.block(P::Iron, [x - 0.07, 0.42, 0.4], [x + 0.07, 3.0, 0.54]) }
            s.put(&b().cube(P::Teal, [0.0, 3.06, 1.3], [7.2, 0.12, 2.4]).rotated([5.0, 0.0, 0.0]), [0.0; 3], 0.0);
            s.put(&b().cube(P::Navy, [0.0; 3], [2.6, 0.5, 0.07]).cube(P::Iron, [-1.1, 0.35, 0.0], [0.04, 0.34, 0.04]).cube(P::Iron, [1.1, 0.35, 0.0], [0.04, 0.34, 0.04]).merged(&letters("PLATFORM 1", P::Cream, 0.24, 0.04), [0.0, 0.0, 0.05]), [0.0, 2.55, 0.44], 0.0);
            s.put(&b().cube(P::Oak, [0.0, 0.44, 0.0], [1.7, 0.07, 0.42]).cube(P::Oak, [0.0, 0.76, -0.2], [1.7, 0.3, 0.05]).cube(P::Iron, [-0.7, 0.2, 0.0], [0.07, 0.4, 0.38]).cube(P::Iron, [0.7, 0.2, 0.0], [0.07, 0.4, 0.38]), [-1.3, 0.42, 0.8], 0.0);
            s.one(&sits(), [-1.6, 0.42, 0.8], PI);
            s.one(&stands().set(man::HEAD, 0.0, 0.7, 0.0), [0.6, 0.42, 1.5], PI);
            s.suitcase([1.05, 0.42, 1.5], 0.0);
            s.hold([1.05, 1.0, 1.5], Holds::Trunk, Rare::Good);
            s.put(&b().cylinder(P::Iron, [0.0, 0.0, 0.0], [0.7, 0.14, 0.7]).rotated([90.0, 0.0, 0.0]).cylinder(P::Glow, [0.0, 0.0, 0.0], [0.58, 0.17, 0.58]).rotated([90.0, 0.0, 0.0]).segment(P::Dark, [0.0, 0.0, 0.095], [-0.16, 0.02, 0.095], 0.03).segment(P::Dark, [0.0, 0.0, 0.095], [-0.18, -0.12, 0.095], 0.02), [1.9, 2.5, 0.6], 0.0);
            s.put(&b().cone(P::Gold, [0.0, 0.0, 0.0], [0.26, 0.28, 0.26]).segment(P::Iron, [0.0, 0.1, 0.0], [0.0, 0.87, 0.0], 0.03).segment(P::Linen, [0.0, -0.1, 0.0], [0.0, -0.6, 0.0], 0.03), [2.6, 2.2, 0.75], 0.0);
            s.touch([2.6, 1.75, 0.8]);
            s.reads([-0.8, 0.96, 0.8], 38);
            s.lamp([0.0, 2.7, 1.6], WARM, 0.9, 14.0, true);
            s.seen(P::Glow, [-0.4, 2.88, 1.5], [0.4, 2.95, 1.7]);
        }
        Find::Signal => {
            s.put(&b().cube(P::Iron, [0.0, 2.6, 0.0], [0.2, 5.2, 0.2]).cube(P::Dark, [0.0, 4.6, 0.12], [0.5, 1.3, 0.2]).cone(P::Iron, [0.0, 5.4, 0.0], [0.3, 0.3, 0.3]), [0.8, 0.0, -0.6], 0.0);
            for i in 0..4 { s.put(&b().cube(P::Iron, [0.0, 0.0, 0.0], [0.09, 0.5, 0.16]).segment(P::Iron, [0.0, 0.2, 0.0], [0.0, 1.0, -0.16], 0.05).cube([P::Coral, P::Teal, P::Mustard, P::Snow][i], [0.0, 1.02, -0.16], [0.08, 0.16, 0.07]), [-1.1 + i as f32 * 0.32, 0.25, 0.4], 0.0) }
            s.block(P::Iron, [-1.4, -0.1, 0.15], [0.1, 0.3, 0.65]);
            s.touch([-0.6, 1.2, 0.35]);
            s.one(&reaches(), [-1.5, 0.0, 1.1], 0.4);
            s.put(&b().cube(P::Planks, [0.0, 1.0, 0.0], [1.3, 2.0, 1.1]).cube(P::Slate, [0.0, 2.08, 0.0], [1.6, 0.14, 1.4]).cube(P::Walnut, [0.0, 0.9, 0.56], [0.7, 1.7, 0.03]).cube(P::Glow, [0.45, 1.4, 0.555], [0.26, 0.36, 0.03]), [-1.2, 0.0, -1.4], 0.0);
            s.hold([-1.2, 1.1, -0.75], Holds::Locker, Rare::Good);
            s.lamp([-0.6, 1.7, -0.3], WARM, 0.5, 9.0, true);
            s.page([0.6, 0.05, 0.9]);
        }
        Find::SwapBox => {
            s.put(&b().cube(P::Wood, [0.0, 0.5, 0.0], [0.14, 1.0, 0.14]).cube(P::Teal, [0.0, 1.3, 0.0], [0.8, 0.64, 0.5]).cube(P::Dark, [0.0, 1.3, 0.252], [0.66, 0.5, 0.01]).cube(P::Spines, [-0.14, 1.22, 0.262], [0.3, 0.3, 0.02]).cube(P::Coral, [0.18, 1.14, 0.264], [0.16, 0.14, 0.02]).cube(P::Slate, [-0.24, 1.74, 0.0], [0.62, 0.05, 0.7]).rotated([0.0, 0.0, 26.0]).cube(P::Slate, [0.24, 1.74, 0.0], [0.62, 0.05, 0.7]).rotated([0.0, 0.0, -26.0]), [0.0; 3], 0.0);
            s.touch([0.0, 1.3, 0.3]);
            s.sign("TAKE ONE  LEAVE ONE", [0.0, 0.0, -0.7], 0.0, P::Oak, P::Cream);
            s.put(&b().cube(P::Glow, [0.0, 0.0, 0.0], [0.1, 0.12, 0.08]), [0.0, 1.88, 0.3], 0.0);
            s.lamp([0.0, 1.8, 0.7], WARM, 0.5, 8.0, false);
            s.page([0.8, 0.04, 0.5]);
        }
        _ => {
            // A bench at the way, and a book on a stand.
            s.put(&b().cube(P::Oak, [0.0, 0.44, 0.0], [1.9, 0.07, 0.44]).cube(P::Oak, [0.0, 0.8, -0.2], [1.9, 0.34, 0.05]).cube(P::Rock, [-0.75, 0.2, 0.0], [0.24, 0.42, 0.42]).cube(P::Rock, [0.75, 0.2, 0.0], [0.24, 0.42, 0.42]), [-0.6, 0.0, -0.9], 0.0);
            s.one(&sits().set(man::HEAD, 0.0, 0.5, 0.0), [-1.1, 0.0, -0.9], PI);
            s.put(&b().cube(P::Wood, [0.0, 0.55, 0.0], [0.14, 1.1, 0.14]).cube(P::Wood, [0.0, 1.12, 0.0], [0.62, 0.06, 0.46]).rotated([24.0, 0.0, 0.0]).cube(P::Linen, [0.0, 1.17, 0.0], [0.5, 0.05, 0.34]).rotated([24.0, 0.0, 0.0]).cube(P::Carpet, [0.0, 1.145, 0.0], [0.56, 0.03, 0.4]).rotated([24.0, 0.0, 0.0]), [1.3, 0.0, -0.4], 0.0);
            s.touch([1.3, 1.3, -0.2]);
            for (x, z) in [(-1.8_f32, -1.4_f32), (1.9, -1.4)] { s.put(&b().cube(P::Wood, [0.0, 1.2, 0.0], [0.11, 2.4, 0.11]), [x, 0.0, z], 0.0) }
            s.put(&b().cube(P::Slate, [0.0, 2.5, -0.9], [4.4, 0.09, 1.9]).rotated([12.0, 0.0, 0.0]), [0.0; 3], 0.0);
            s.put(&b().segment(P::Linen, [0.05, 2.3, -0.9], [0.05, 1.9, -0.9], 0.02).cube(P::Glow, [0.05, 1.8, -0.9], [0.16, 0.22, 0.16]), [0.0; 3], 0.0);
            s.lamp([0.05, 1.8, -0.5], WARM, 0.8, 11.0, true);
            s.hold([0.35, 0.8, -0.9], Holds::Trunk, Rare::Plain);
            s.put(&b().cube(P::Petrol, [0.0, 0.12, 0.0], [0.4, 0.24, 0.26]), [0.1, 0.48, -0.9], 0.1);
            s.page([-0.2, 0.04, 0.4]);
        }
    }
}
