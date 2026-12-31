//! The places of the small wild maps, each built on a board of its own with its front to the
//! south (-Z): the two camps, and one landmark or two that nothing else on the shelf has.

use super::*;
use crate::worldgen::{
    Block, DOOR_WIDTH, Ladder,
    shapes::{Furnish, Plan, Roof},
};

/// The rise and tread of an outdoor step, in metres: walked up without a jump.
const RISE: f32 = 0.29;
const TREAD: f32 = 0.34;
/// How many can come in at one camp at once.
pub(super) const COMERS: usize = 6;

impl World {
    /// A straight flight of solid steps `width` wide, from `foot` up to `rise` above `low`, going
    /// the way `way` (one of the four quarters). Gives back where its top is.
    fn flight(&mut self, foot: Vec2, way: Vec2, width: f32, low: f32, rise: f32, paint: Paint) -> Vec2 {
        let n = (rise / RISE).ceil().max(1.0) as usize;
        let side = way.perp() * width * 0.5;
        for k in 0..n {
            let (a, b) = (foot + way * (k as f32 * TREAD), foot + way * ((k + 1) as f32 * TREAD));
            let top = low + rise * (k + 1) as f32 / n as f32;
            let (lo, hi) = ((a - side).min(b + side).min(a + side), (a - side).max(b + side).max(a + side));
            self.solid(Aabb::span(Vec3::new(lo.x, low - 0.6, lo.y), Vec3::new(hi.x, top, hi.y)), paint);
        }
        foot + way * (n as f32 * TREAD)
    }

    /// A bridge for people along x, `half` its length: planks on posts, or a stone deck on piers
    /// where nothing is made of wood. High up it hangs from cables between two towers.
    pub(super) fn walkers_bridge(&mut self, half: f32, width: f32, lift: f32, floor: Floor) {
        /// From one post to the next, and how high a bridge may stand on posts.
        const BAY: f32 = 3.6;
        const ON_POSTS: f32 = 6.0;
        let w = width * 0.5;
        let stone = matches!(floor, Floor::Ash | Floor::Stone);
        let (deck, rail) = if stone { (Paint::Cobble, Paint::Iron) } else if floor == Floor::Jungle { (Paint::Planks, Paint::Bamboo) } else { (Paint::Planks, Paint::Wood) };
        self.solid(Aabb::span(Vec3::new(-half, DECK - 0.28, -w), Vec3::new(half, DECK + 0.03, w)), deck);
        if !stone {
            for k in 0..(half * 2.0 / 0.52) as usize {
                self.trim(Vec3::new(-half + k as f32 * 0.52, DECK + 0.03, -w), Vec3::new(-half + k as f32 * 0.52 + 0.04, DECK + 0.042, w), Paint::Dark);
            }
        }
        let bays = (half * 2.0 / BAY).ceil().max(1.0) as usize;
        let x = |i: usize| -half + 2.0 * half * i as f32 / bays as f32;
        let hung = lift + DECK > ON_POSTS + self.water.max(0.0) && half > 12.0;
        for s in [-1.0, 1.0f32] {
            let z = s * (w - 0.08);
            // (A rail to lean on: nobody falls off, and shots go under it and over.)
            self.solid(Aabb::span(Vec3::new(-half, DECK + 0.92, z - 0.05), Vec3::new(half, DECK + 1.02, z + 0.05)), rail);
            self.trim(Vec3::new(-half, DECK + 0.45, z - 0.03), Vec3::new(half, DECK + 0.52, z + 0.03), rail);
            for i in 0..=bays {
                self.solid(Aabb::span(Vec3::new(x(i) - 0.07, DECK, z - 0.07), Vec3::new(x(i) + 0.07, DECK + 1.06, z + 0.07)), rail);
                if !hung && i % 2 == usize::from(bays > 3) {
                    let foot = self.height(x(i), z) - 0.6;
                    let thick = if stone { 0.34 } else { 0.16 };
                    self.solid(Aabb::span(Vec3::new(x(i) - thick, foot, z - thick), Vec3::new(x(i) + thick, DECK - 0.2, z + thick)), if stone { Paint::Cobble } else { rail });
                }
            }
            if hung {
                const TOWER: f32 = 5.4;
                let sag = |t: f32| DECK + 1.3 + (TOWER - 1.3) * (2.0 * t - 1.0).powi(2);
                for e in [-1.0, 1.0f32] {
                    let q = Vec3::new(e * (half - 0.7), DECK, s * (w + 0.22));
                    self.solid(Aabb::span(Vec3::new(q.x - 0.2, DECK - 2.6, q.z - 0.2), Vec3::new(q.x + 0.2, DECK + TOWER + 0.3, q.z + 0.2)), rail);
                    self.trim_rod(q + Vec3::Y * TOWER, Vec3::new(e * (half + 5.0), DECK - 0.6, q.z), 0.06, Paint::Dark);
                }
                let n = bays * 2;
                let at = |i: usize| { let t = i as f32 / n as f32; Vec3::new((half - 0.7) * (2.0 * t - 1.0), sag(t), s * (w + 0.22)) };
                for i in 0..n {
                    self.trim_rod(at(i), at(i + 1), 0.07, Paint::Dark);
                    self.trim_rod(at(i), at(i).with_y(DECK), 0.025, Paint::Dark);
                }
            }
        }
        if hung {
            for e in [-1.0, 1.0f32] {
                self.trim(Vec3::new(e * (half - 0.7) - 0.16, DECK + 4.9, -w - 0.4), Vec3::new(e * (half - 0.7) + 0.16, DECK + 5.3, w + 0.4), rail);
            }
        }
        for e in [-1.0, 1.0f32] {
            self.jetty_lamp(Vec3::new(e * (half - 0.3), DECK, e * (w + 0.05)), rail, Paint::Mustard);
        }
    }

    /// A small lamp on a post, always lit: stone, wood or iron as it suits the place.
    pub(super) fn post_lamp(&mut self, p: Vec2, post: Paint, light: Paint) {
        let foot = self.at(p);
        self.solid(Aabb::new(foot + Vec3::Y * 0.55, Vec3::new(0.13, 0.75, 0.13)), post);
        self.trim_part(Shape::Cube, light, foot + Vec3::Y * 1.45, Vec3::new(0.3, 0.32, 0.3), Quat::IDENTITY);
        self.trim_part(Shape::Cube, post, foot + Vec3::Y * 1.66, Vec3::new(0.62, 0.1, 0.62), Quat::IDENTITY);
        self.trim_part(Shape::Cone, post, foot + Vec3::Y * 1.82, Vec3::new(0.5, 0.26, 0.5), Quat::IDENTITY);
        self.lights.push(MapLight { at: foot + Vec3::Y * 1.5, paint: light, intensity: 26_000.0, range: 8.0, flicker: crate::lighting::Flicker::Gutter, ..Default::default() });
    }

    /// Where a team comes in: shelters as people build them here, a flag, stores, and low cover
    /// toward the front.
    pub(super) fn camp(&mut self, rng: &mut Rng, team: u8, floor: Floor) {
        let colour = if team == 0 { Paint::Teal } else { Paint::Coral };
        for x in [-10.8, 10.8] {
            let c = Vec2::new(x, 4.5);
            match floor {
                Floor::Snow => self.cabin(rng, c, 0),
                Floor::Desert => self.hut(rng, c, Vec2::new(3.8, 3.4), 1, Some(0)),
                Floor::Jungle | Floor::Autumn | Floor::Glow => self.shelter(c, Vec2::new(3.6, 3.0), Paint::Thatch),
                Floor::Ash => self.container(rng, c, false, 1),
                Floor::Stone | Floor::Meadow => self.pavilion(c, colour),
            }
        }
        for (x, wide) in [(-9.5, 2.6), (0.0, 3.0), (9.5, 2.6)] {
            self.sandbag_wall(Vec2::new(x - wide, -8.0), Vec2::new(x + wide, -8.0));
        }
        let foot = self.at(Vec2::new(0.0, 9.6));
        self.pole(foot, 7.0, Paint::Metal);
        self.flags.push(foot + Vec3::Y * 7.0);
        for x in [-5.6, 5.6] {
            self.post_lamp(Vec2::new(x, -7.4), Paint::Iron, colour);
        }
        for (x, z, turned) in [(-6.0, 9.6, false), (-4.0, 10.1, true), (5.2, 9.4, false)] {
            self.clutter.push(Clutter { kind: ClutterKind::Crates, pos: self.at(Vec2::new(x, z)), turned, yaw: 0.0 });
        }
        self.team_spawns[usize::from(team)] = (0..COMERS).map(|k| Vec2::new((k % 3) as f32 * 3.2 - 3.2, 1.2 + (k / 3) as f32 * 3.4)).collect();
        self.areas.push(Area { lo: Vec2::new(-6.0, -4.0), hi: Vec2::new(6.0, 8.0), kind: AreaKind::Base });
    }

    /// A field tent with its sides rolled up: cloth over four poles.
    fn pavilion(&mut self, c: Vec2, cloth: Paint) {
        let g = self.at(c).y;
        let half = Vec2::new(3.4, 2.8);
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0f32)] {
            let q = c + half * Vec2::new(x, z);
            self.solid(Aabb::span(Vec3::new(q.x - 0.09, g - 0.3, q.y - 0.09), Vec3::new(q.x + 0.09, g + 2.35, q.y + 0.09)), Paint::Wood);
        }
        let eave = |x: f32, z: f32| Vec3::new(c.x + half.x * 1.12 * x, g + 2.3, c.y + half.y * 1.12 * z);
        let (a, b) = (Vec3::new(c.x - 1.5, g + 3.7, c.y), Vec3::new(c.x + 1.5, g + 3.7, c.y));
        let points = vec![eave(-1.0, -1.0), eave(1.0, -1.0), eave(-1.0, 1.0), eave(1.0, 1.0), a, b];
        self.roofs.push(Hull { paint: Paint::Canvas, points, anim: crate::model::Anim::None });
        self.trim_bar(eave(-1.0, -1.0), eave(1.0, -1.0), 0.16, cloth);
        self.trim_bar(eave(-1.0, 1.0), eave(1.0, 1.0), 0.16, cloth);
        // The side away from the front hangs down, and a table stands before it.
        self.solid(Aabb::span(Vec3::new(c.x - half.x, g - 0.2, c.y + half.y - 0.05), Vec3::new(c.x + half.x, g + 2.3, c.y + half.y + 0.05)), Paint::Canvas);
        self.solid(Aabb::span(Vec3::new(c.x - 1.3, g, c.y + 0.8), Vec3::new(c.x + 1.3, g + 0.85, c.y + 1.7)), Paint::Planks);
    }

    /// Mud houses piled up against each other, ladders from roof to roof.
    pub(super) fn cliff_houses(&mut self, rng: &mut Rng) {
        self.hut(rng, Vec2::new(-9.4, 3.4), Vec2::new(4.4, 4.6), 2, Some(0));
        self.hut(rng, Vec2::new(1.2, 4.4), Vec2::new(4.0, 3.8), 1, Some(0));
        self.hut(rng, Vec2::new(10.8, 2.4), Vec2::new(3.6, 4.2), 2, Some(1));
        self.hut(rng, Vec2::new(-10.6, -7.6), Vec2::new(3.6, 2.9), 1, Some(2));
        // A kiva: a round room half in the ground, with a ladder standing out of its roof.
        let c = Vec2::new(3.6, -6.4);
        let g = self.at(c).y;
        self.round_core(c, 2.9, g - 0.5, g + 1.05, Paint::Adobe);
        self.lathe(c, &[(3.1, g - 0.4), (3.1, g + 1.0), (2.75, g + 1.12), (0.0, g + 1.12)], Paint::Adobe, 22);
        self.trim_part(Shape::Cube, Paint::Dark, Vec3::new(c.x, g + 1.13, c.y), Vec3::new(1.0, 0.03, 1.0), Quat::IDENTITY);
        for s in [-0.24, 0.24] {
            self.trim_rod(Vec3::new(c.x + s, g + 0.9, c.y), Vec3::new(c.x + s, g + 3.2, c.y - 0.8), 0.05, Paint::Wood);
        }
        for k in 0..5 {
            let t = k as f32 / 5.0;
            let at = Vec3::new(c.x, g + 1.3 + t * 1.8, c.y - 0.14 - t * 0.62);
            self.trim_rod(at - Vec3::X * 0.26, at + Vec3::X * 0.26, 0.035, Paint::Wood);
        }
        self.low_wall(Vec2::new(8.6, -9.6), Vec2::new(13.6, -9.6), 1.15, 0.5, Paint::Adobe);
        for (x, z) in [(-3.2, -2.4), (-2.3, -2.9), (7.2, -3.6), (-5.6, -10.4)] {
            // Pots, taller than wide.
            let y = self.at(Vec2::new(x, z)).y;
            self.lathe(Vec2::new(x, z), &[(0.2, y), (0.42, y + 0.35), (0.4, y + 0.62), (0.2, y + 0.86), (0.26, y + 0.96)], if x < -3.0 { Paint::Rust } else { Paint::Sandstone }, 12);
        }
        self.post_lamp(Vec2::new(-4.6, -3.4), Paint::Wood, Paint::Mustard);
    }

    /// Two jetties out over the water with boats at them; a fish shed, nets and barrels ashore.
    pub(super) fn quay(&mut self, rng: &mut Rng) {
        self.shack(rng, Vec2::new(-9.6, 4.0));
        self.market_stall(Vec2::new(7.6, 4.4), Vec2::NEG_Y, rng);
        self.market_stall(Vec2::new(12.6, 4.4), Vec2::NEG_Y, rng);
        let deck = self.water + 1.15;
        for (x, long) in [(-6.0, 25.0), (9.0, 19.0)] {
            let near = -1.0;
            self.areas.push(Area { lo: Vec2::new(x - 1.4, near - long), hi: Vec2::new(x + 1.4, near), kind: AreaKind::Steps });
            self.solid(Aabb::span(Vec3::new(x - 1.4, deck - 0.22, near - long), Vec3::new(x + 1.4, deck, near)), Paint::Planks);
            // (Up from the shore, however high that stands.)
            let shore = self.at(Vec2::new(x, near + 0.4)).y;
            if shore < deck - 0.3 {
                let run = ((deck - shore) / RISE).ceil() * TREAD;
                self.flight(Vec2::new(x, near + run), Vec2::NEG_Y, 2.8, shore, deck - shore, Paint::Planks);
            } else if shore > deck + 0.3 {
                let run = ((shore - deck) / RISE).ceil() * TREAD;
                self.flight(Vec2::new(x, near - run), Vec2::Y, 2.8, deck, shore - deck, Paint::Planks);
            }
            let head = near - long;
            self.solid(Aabb::span(Vec3::new(x - 3.6, deck - 0.22, head - 1.4), Vec3::new(x + 3.6, deck, head + 1.4)), Paint::Planks);
            for k in 0..=(long / 3.4) as usize {
                let z = near - 0.6 - k as f32 * 3.4;
                for s in [-1.32, 1.32] {
                    let bed = self.height(x + s, z) - 0.4;
                    self.solid(Aabb::span(Vec3::new(x + s - 0.13, bed, z - 0.13), Vec3::new(x + s + 0.13, deck + if k % 2 == 0 { 0.75 } else { -0.1 }, z + 0.13)), Paint::Wood);
                }
            }
            self.jetty_lamp(Vec3::new(x, deck, head), Paint::Wood, Paint::Mustard);
        }
        self.trawler(Vec2::new(-10.4, -15.0), Paint::Teal, rng);
        self.trawler(Vec2::new(1.6, -13.0), Paint::Coral, rng);
        for (x, z) in [(-14.4, -0.2), (-12.5, -0.8), (4.0, 2.0)] {
            self.clutter.push(Clutter { kind: ClutterKind::Crates, pos: self.at(Vec2::new(x, z)), turned: false, yaw: 0.0 });
        }
        // Nets hung up to dry.
        for x in [-2.6, 1.6] {
            let (a, b) = (self.at(Vec2::new(x, 5.4)), self.at(Vec2::new(x + 3.4, 5.4)));
            for foot in [a, b] {
                self.solid(Aabb::new(foot + Vec3::Y * 1.0, Vec3::new(0.07, 1.2, 0.07)), Paint::Wood);
            }
            for k in 0..9 {
                let t = k as f32 / 8.0;
                let sag = 0.35 * (1.0 - (2.0 * t - 1.0).powi(2));
                let top = a.lerp(b, t) + Vec3::Y * (2.05 - sag);
                self.trim_rod(top, top - Vec3::Y * 1.3, 0.012, Paint::Olive);
                if k < 8 {
                    for h in 0..5 {
                        let q = a.lerp(b, (k + 1) as f32 / 8.0) + Vec3::Y * (2.05 - 0.35 * (1.0 - (2.0 * (k + 1) as f32 / 8.0 - 1.0).powi(2)));
                        self.trim_rod(top - Vec3::Y * h as f32 * 0.3, q - Vec3::Y * h as f32 * 0.3, 0.012, Paint::Olive);
                    }
                }
            }
        }
    }

    fn jetty_lamp(&mut self, foot: Vec3, post: Paint, light: Paint) {
        self.solid(Aabb::new(foot + Vec3::Y * 1.0, Vec3::new(0.08, 1.0, 0.08)), post);
        self.trim_part(Shape::Cube, light, foot + Vec3::Y * 2.1, Vec3::new(0.26, 0.3, 0.26), Quat::IDENTITY);
        self.trim_part(Shape::Cone, post, foot + Vec3::Y * 2.35, Vec3::new(0.44, 0.22, 0.44), Quat::IDENTITY);
        self.lights.push(MapLight { at: foot + Vec3::Y * 2.1, paint: light, intensity: 40_000.0, range: 10.0, flicker: crate::lighting::Flicker::Gutter, ..Default::default() });
    }

    /// A fishing boat at its moorings, its bow out to sea: a hull to walk about on, a wheelhouse, a mast.
    fn trawler(&mut self, c: Vec2, paint: Paint, rng: &mut Rng) {
        let y = self.water;
        let deck = y + 1.0;
        let at = |x: f32, h: f32, z: f32| Vec3::new(c.x + x, h, c.y + z);
        self.solid(Aabb::span(at(-1.5, y - 0.9, -3.2), at(1.5, deck, 4.2)), paint);
        self.solid(Aabb::span(at(-1.0, y - 0.7, -4.6), at(1.0, deck, -3.2)), paint);
        for s in [-1.0, 1.0f32] {
            self.solid(Aabb::span(at(s * 1.55 - 0.1, y, -3.0), at(s * 1.55 + 0.1, deck + 0.6, 4.2)), paint);
            self.trim_bar(at(s * 1.55, deck + 0.35, -3.0), at(0.0, deck + 0.8, -5.6), 0.5, paint);
            self.trim_bar(at(s * 1.6, y + 0.3, -3.0), at(0.0, y + 0.45, -5.4), 0.6, Paint::Cream);
            self.trim_bar(at(s * 1.62, deck + 0.62, -3.0), at(s * 1.62, deck + 0.62, 4.2), 0.1, Paint::Oak);
        }
        self.solid(Aabb::span(at(-1.0, deck, 0.8), at(1.0, deck + 2.0, 3.2)), Paint::Cream);
        self.trim(at(-1.2, deck + 2.0, 0.5), at(1.2, deck + 2.14, 3.5), paint);
        self.trim(at(-0.85, deck + 1.1, 0.76), at(0.85, deck + 1.75, 0.8), Paint::Glass);
        self.trim_rod(at(0.0, deck, -1.2), at(0.0, deck + 5.2, -1.2), 0.08, Paint::Wood);
        self.trim_rod(at(0.0, deck + 1.6, -1.2), at(0.0, deck + 3.4, -4.6), 0.05, Paint::Wood);
        self.trim_rod(at(0.0, deck + 5.1, -1.2), at(0.0, deck + 0.8, -5.5), 0.015, Paint::Bone);
        self.trim_rod(at(0.0, deck + 5.1, -1.2), at(0.0, deck + 2.1, 3.3), 0.015, Paint::Bone);
        self.trim_part(Shape::Cube, Paint::Coral, at(0.0, deck + 4.9, -0.9), Vec3::new(0.02, 0.34, 0.6), Quat::from_rotation_y(rng.range(-0.3, 0.3)));
    }

    /// Where stone is cut: a crane over the blocks, a saw under a roof, an office.
    pub(super) fn stone_works(&mut self, rng: &mut Rng) {
        // The crane: a mast on a round foot, a long jib and the block it holds up.
        let c = Vec2::new(-1.0, 3.0);
        let g = self.at(c).y;
        self.round_core(c, 1.9, g - 0.9, g + 0.7, Paint::Concrete);
        self.round(c, 1.95, g - 0.9, g + 0.72, Paint::Concrete, 20);
        self.solid(Aabb::span(Vec3::new(c.x - 0.45, g, c.y - 0.45), Vec3::new(c.x + 0.45, g + 13.0, c.y + 0.45)), Paint::Mustard);
        let top = Vec3::new(c.x, g + 13.4, c.y);
        let (jib, tail) = (top + Vec3::new(11.0, 1.4, -5.0), top + Vec3::new(-4.6, -0.2, 2.1));
        self.trim_bar(tail, jib, 0.42, Paint::Mustard);
        self.trim_bar(top + Vec3::Y * 2.6, jib, 0.07, Paint::Iron);
        self.trim_bar(top + Vec3::Y * 2.6, tail, 0.07, Paint::Iron);
        self.trim_bar(top - Vec3::Y * 0.4, top + Vec3::Y * 2.7, 0.3, Paint::Mustard);
        self.trim_part(Shape::Cube, Paint::Concrete, tail - Vec3::Y * 0.8, Vec3::new(1.5, 1.5, 1.2), Quat::from_rotation_y(0.43));
        let hook = tail.lerp(jib, 0.86) - Vec3::Y * 0.3;
        let load = Vec3::new(hook.x, g + 6.0, hook.z);
        self.trim_rod(hook, load, 0.03, Paint::Dark);
        self.trim_part(Shape::Cube, Paint::Marble, load - Vec3::Y * 1.0, Vec3::new(2.2, 1.5, 1.6), Quat::from_rotation_y(0.7));
        self.lights.push(MapLight { at: top + Vec3::new(0.0, -1.0, -0.8), paint: Paint::Cream, intensity: 260_000.0, range: 26.0, dusk: true, ..Default::default() });
        // Cut blocks in stacks, a lane or two between them.
        for (x, z, n) in [(-13.0, -7.0, 2), (-9.4, -8.6, 1), (-14.0, -2.6, 1), (5.4, -8.4, 2), (9.6, -7.2, 1), (12.8, -9.0, 2), (6.2, 2.0, 1), (-7.0, 9.0, 1), (0.6, -5.2, 1)] {
            let half = Vec3::new(rng.range(0.95, 1.6), 0.62, rng.range(0.8, 1.2));
            let g = self.at(Vec2::new(x, z)).y;
            for k in 0..n {
                let slip = Vec3::new(rng.range(-0.25, 0.25), 0.0, rng.range(-0.2, 0.2)) * k as f32;
                self.solid(Aabb::new(Vec3::new(x, g + 0.52 + 1.24 * k as f32, z) + slip, half), Paint::Marble);
            }
        }
        // The saw, still in its cut.
        self.shelter(Vec2::new(11.6, 6.4), Vec2::new(4.6, 3.6), Paint::Rust);
        let g = self.at(Vec2::new(11.6, 1.6)).y;
        self.trim_part(Shape::Cylinder, Paint::Steel, Vec3::new(11.6, g + 1.3, 1.6), Vec3::new(2.2, 0.06, 2.2), Quat::from_rotation_x(FRAC_PI_2));
        self.solid(Aabb::span(Vec3::new(10.0, g - 0.2, 1.75), Vec3::new(13.2, g + 1.1, 2.9)), Paint::Marble);
        self.building_plan(rng, Vec2::new(-11.8, 5.4), Vec2::new(4.4, 3.6), 1, &Plan { walls: Some(Paint::Cream), trim: Some(Paint::Teal), roof: Roof::Flat, furnish: Furnish::Plain, ..Plan::default() });
    }

    /// The monastery: a hall under two roofs on a terrace, a gate before it, a bell to one side
    /// and the monks' cells to the other.
    pub(super) fn monastery(&mut self, rng: &mut Rng) {
        let g = self.at(Vec2::ZERO).y;
        let terrace = 1.45;
        // The terrace, and steps up to it from the front and both sides.
        self.solid(Aabb::span(Vec3::new(-12.0, g - 1.0, 0.0), Vec3::new(12.0, g + terrace, 16.0)), Paint::Sandstone);
        self.trim(Vec3::new(-12.12, g + terrace - 0.16, -0.12), Vec3::new(12.12, g + terrace + 0.012, 16.12), Paint::Bone);
        let run = (terrace / RISE).ceil() * TREAD;
        self.flight(Vec2::new(0.0, -run), Vec2::Y, 5.0, g, terrace, Paint::Sandstone);
        self.flight(Vec2::new(-12.0 - run, 7.0), Vec2::X, 3.0, g, terrace, Paint::Sandstone);
        self.flight(Vec2::new(12.0 + run, 7.0), Vec2::NEG_X, 3.0, g, terrace, Paint::Sandstone);
        let floor = g + terrace;
        // The hall: red posts, white walls with wide openings between them, a gilded figure inside.
        let (hx, z0, z1, tall) = (8.6, 3.2, 13.2, 3.6);
        for (x0, x1, z) in [(-hx, -5.4, z0), (-2.4, -1.8, z0), (1.8, 2.4, z0), (5.4, hx, z0), (-hx, -1.6, z1), (1.6, hx, z1)] {
            self.solid(Aabb::span(Vec3::new(x0, floor, z - 0.16), Vec3::new(x1, floor + tall, z + 0.16)), Paint::Cream);
        }
        for (x0, x1) in [(-5.4, -2.4), (2.4, 5.4)] {
            self.solid(Aabb::span(Vec3::new(x0, floor, z0 - 0.16), Vec3::new(x1, floor + 1.0, z0 + 0.16)), Paint::Wood);
        }
        for x in [-hx, hx] {
            for (a, b) in [(z0, 6.4), (9.6, z1)] {
                self.solid(Aabb::span(Vec3::new(x - 0.16, floor, a), Vec3::new(x + 0.16, floor + tall, b)), Paint::Cream);
            }
        }
        self.solid(Aabb::span(Vec3::new(-hx - 0.2, floor + tall - 0.5, z0 - 0.2), Vec3::new(hx + 0.2, floor + tall, z1 + 0.2)), Paint::Wood);
        for i in 0..6 {
            let x = -10.4 + i as f32 * 4.16;
            for z in [1.2, 15.0] {
                self.round_core(Vec2::new(x, z), 0.22, floor - 0.1, floor + tall, Paint::Coral);
                self.round(Vec2::new(x, z), 0.26, floor - 0.1, floor + tall, Paint::Coral, 12);
            }
        }
        self.upturned(Vec2::new(0.0, 8.1), Vec2::new(12.4, 9.0), floor + tall, 2.6);
        let upper = floor + tall + 2.0;
        self.solid(Aabb::span(Vec3::new(-5.0, upper - 0.4, 5.6), Vec3::new(5.0, upper + 2.1, 10.8)), Paint::Cream);
        for x in [-5.0, -1.7, 1.7, 5.0] {
            for z in [5.5, 10.9] {
                self.trim(Vec3::new(x - 0.12, upper - 0.3, z - 0.12), Vec3::new(x + 0.12, upper + 2.1, z + 0.12), Paint::Coral);
            }
        }
        self.upturned(Vec2::new(0.0, 8.2), Vec2::new(7.6, 5.4), upper + 2.1, 2.3);
        self.trim_part(Shape::Shard, Paint::Gold, Vec3::new(0.0, upper + 4.9, 8.2), Vec3::new(0.35, 1.1, 0.35), Quat::IDENTITY);
        // (Whoever sits there has sat there a long time.)
        self.solid(Aabb::span(Vec3::new(-1.3, floor, 10.6), Vec3::new(1.3, floor + 1.0, 12.6)), Paint::Oak);
        self.lathe(Vec2::new(0.0, 11.6), &[(1.05, floor + 1.0), (1.0, floor + 1.25), (0.55, floor + 1.5), (0.6, floor + 2.0), (0.24, floor + 2.3), (0.3, floor + 2.55), (0.0, floor + 2.85)], Paint::Gold, 16);
        for x in [-4.4, 4.4] {
            self.lights.push(MapLight { at: Vec3::new(x, floor + 2.6, 8.0), paint: Paint::Mustard, intensity: 45_000.0, range: 10.0, flicker: crate::lighting::Flicker::Gutter, ..Default::default() });
            self.trim_part(Shape::Shard, Paint::Glow, Vec3::new(x, floor + 2.7, 8.0), Vec3::new(0.44, 0.56, 0.44), Quat::IDENTITY);
        }
        // The gate, and lanterns from it to the steps.
        for x in [-2.6, 2.6] {
            self.round_core(Vec2::new(x, -12.0), 0.3, g - 0.4, g + 4.6, Paint::Coral);
            self.round(Vec2::new(x, -12.0), 0.34, g - 0.4, g + 4.6, Paint::Coral, 12);
        }
        self.trim(Vec3::new(-3.3, g + 3.5, -12.13), Vec3::new(3.3, g + 3.8, -11.87), Paint::Coral);
        self.trim_bar(Vec3::new(0.0, g + 4.65, -12.0), Vec3::new(4.3, g + 5.0, -12.0), 0.42, Paint::Dark);
        self.trim_bar(Vec3::new(0.0, g + 4.65, -12.0), Vec3::new(-4.3, g + 5.0, -12.0), 0.42, Paint::Dark);
        for (x, z) in [(-3.8, -8.6), (3.8, -8.6), (-3.8, -4.4), (3.8, -4.4)] {
            self.post_lamp(Vec2::new(x, z), Paint::Cobble, Paint::Mustard);
        }
        // The bell.
        let c = Vec2::new(-15.0, -4.4);
        let y = self.at(c).y;
        for (x, z) in [(-1.7, -1.7), (1.7, -1.7), (-1.7, 1.7), (1.7, 1.7)] {
            self.solid(Aabb::span(Vec3::new(c.x + x - 0.14, y - 0.3, c.y + z - 0.14), Vec3::new(c.x + x + 0.14, y + 3.2, c.y + z + 0.14)), Paint::Coral);
        }
        self.upturned(c, Vec2::splat(2.9), y + 3.2, 1.6);
        self.round_core(c, 0.62, y + 1.1, y + 2.6, Paint::Copper);
        self.lathe(c, &[(0.78, y + 1.05), (0.68, y + 1.25), (0.62, y + 2.1), (0.42, y + 2.55), (0.1, y + 2.7), (0.08, y + 3.2)], Paint::Copper, 16);
        // The cells.
        self.building_plan(rng, Vec2::new(16.6, -5.2), Vec2::new(4.2, 4.6), 1, &Plan { walls: Some(Paint::Cream), trim: Some(Paint::Coral), roof: Roof::Hip(Paint::Slate), furnish: Furnish::Plain, ..Plan::default() });
        for (a, b) in [((-20.0, -14.0), (-6.0, -14.0)), ((6.0, -14.0), (21.0, -14.0)), ((-20.0, -14.0), (-20.0, 2.0)), ((-20.0, 11.0), (-20.0, 17.0))] {
            self.low_wall(Vec2::from(a), Vec2::from(b), 1.1, 0.5, Paint::Cobble);
        }
    }

    /// A hipped roof whose corners turn up, over a box `half` in size: `y` at the eaves.
    fn upturned(&mut self, c: Vec2, half: Vec2, y: f32, tall: f32) {
        // Two slopes, the lower one shallower, and lifted corners.
        let ring = |s: f32, h: f32| [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0f32)].map(|(x, z)| Vec3::new(c.x + half.x * s * x, h, c.y + half.y * s * z));
        let lower: Vec<Vec3> = ring(1.0, y).into_iter().chain(ring(0.98, y - 0.12)).chain(ring(0.66, y + tall * 0.32)).collect();
        let ridge = (half.x - half.y).max(0.0) * 0.6;
        let mut upper: Vec<Vec3> = ring(0.7, y + tall * 0.26).into_iter().collect();
        upper.extend([Vec3::new(c.x - ridge - 0.2, y + tall, c.y), Vec3::new(c.x + ridge + 0.2, y + tall, c.y)]);
        for points in [lower, upper] {
            self.roofs.push(Hull { paint: Paint::Slate, points, anim: crate::model::Anim::None });
        }
        for corner in ring(0.9, y + 0.06) {
            let out = Vec3::new((corner.x - c.x).signum(), 0.0, (corner.z - c.y).signum());
            self.trim_bar(corner, corner + out * half.min_element() * 0.17 + Vec3::Y * 0.55, 0.22, Paint::Slate);
        }
        // (Something to stand on, for whoever lands there.)
        self.blocks.push(Block { aabb: Aabb::new(Vec3::new(c.x, y + tall * 0.17, c.y), Vec3::new(half.x * 0.72, tall * 0.19, half.y * 0.72)), paint: Paint::Slate, solid: true, hidden: true });
    }

    /// The research station: a laboratory, a listening dome, stores in drums, masts and cables.
    pub(super) fn station(&mut self, rng: &mut Rng) {
        self.building_plan(rng, Vec2::new(-8.0, 4.6), Vec2::new(7.4, 4.8), 1, &Plan { walls: Some(Paint::Coral), trim: Some(Paint::Cream), roof: Roof::Flat, furnish: Furnish::Plain, ..Plan::default() });
        self.building_plan(rng, Vec2::new(-10.6, -8.0), Vec2::new(4.6, 3.4), 1, &Plan { walls: Some(Paint::Mustard), trim: Some(Paint::Cream), roof: Roof::Flat, furnish: Furnish::Plain, ..Plan::default() });
        // The dome, on a drum, seams all over it.
        let c = Vec2::new(10.4, 4.0);
        let g = self.at(c).y;
        let r = 4.6;
        self.round_core(c, r * 0.96, g - 0.4, g + 2.4, Paint::Steel);
        self.lathe(c, &[(r, g - 0.4), (r, g + 1.7)], Paint::Steel, 24);
        let ring = |k: usize| { let a = k as f32 / 8.0 * FRAC_PI_2 * 1.0; (r * 1.04 * a.cos(), g + 1.7 + r * 1.04 * a.sin()) };
        self.lathe(c, &(0..=8).map(ring).collect::<Vec<_>>(), Paint::Shell, 20);
        self.round_core(c, r * 0.72, g + 2.4, g + 4.9, Paint::Shell);
        for k in 0..10 {
            let a = Vec2::from_angle(k as f32 * TAU / 10.0);
            for n in 0..7 {
                let (p, q) = (ring(n), ring(n + 1));
                self.trim_rod(Vec3::new(c.x + a.x * (p.0 + 0.02), p.1, c.y + a.y * (p.0 + 0.02)), Vec3::new(c.x + a.x * (q.0 + 0.02), q.1, c.y + a.y * (q.0 + 0.02)), 0.035, Paint::Steel);
            }
        }
        // A mast with its stays, a lamp at the top that anyone lost could steer by.
        let foot = self.at(Vec2::new(2.6, -8.6));
        self.solid(Aabb::new(foot + Vec3::Y * 6.0, Vec3::new(0.16, 6.4, 0.16)), Paint::Coral);
        for k in 0..3 {
            let a = Vec2::from_angle(k as f32 * TAU / 3.0 + 0.4) * 5.0;
            let end = self.at(Vec2::new(2.6, -8.6) + a);
            self.trim_rod(foot + Vec3::Y * 11.4, end, 0.02, Paint::Dark);
        }
        self.trim_part(Shape::Shard, Paint::Red, foot + Vec3::Y * 12.6, Vec3::splat(0.4), Quat::IDENTITY);
        self.lights.push(MapLight { at: foot + Vec3::Y * 12.4, paint: Paint::Red, intensity: 90_000.0, range: 24.0, flicker: crate::lighting::Flicker::Pulse, ..Default::default() });
        self.container(rng, Vec2::new(12.4, -7.8), true, 1);
        for (x, z) in [(-2.6, -10.0), (-1.8, -10.4), (-2.2, -9.2), (6.4, -4.4), (7.2, -4.7)] {
            self.clutter.push(Clutter { kind: ClutterKind::Barrel, pos: self.at(Vec2::new(x, z)), turned: false, yaw: 0.0 });
        }
        for (x, z) in [(-17.0, -2.0), (17.6, 0.0)] {
            self.floodlight(Vec2::new(x, z), 6.0);
        }
        self.sandbag_wall(Vec2::new(3.0, -2.6), Vec2::new(3.0, 1.4));
    }

    /// A stepped temple: steps up the front and the back, a way through under it, and a shrine on
    /// top with a light that never went out.
    pub(super) fn temple(&mut self, rng: &mut Rng) {
        let g = self.at(Vec2::ZERO).y;
        const TIERS: [f32; 3] = [15.5, 11.2, 7.0];
        const TALL: f32 = 2.7;
        /// Half the width of the way through, and how high it is.
        const WAY: f32 = 1.6;
        const HEAD: f32 = 2.3;
        for (k, half) in TIERS.into_iter().enumerate() {
            let (lo, hi) = (g + k as f32 * TALL, g + (k + 1) as f32 * TALL);
            let paint = if k == 1 { Paint::Cobble } else { Paint::Sandstone };
            if k == 0 {
                // (Two halves and a ceiling: people go through between.)
                for s in [-1.0, 1.0f32] {
                    let (a, b) = (s * WAY, s * half);
                    self.solid(Aabb::span(Vec3::new(-half, lo - 0.8, a.min(b)), Vec3::new(half, hi, a.max(b))), paint);
                }
                self.solid(Aabb::span(Vec3::new(-half, lo + HEAD, -WAY), Vec3::new(half, hi, WAY)), paint);
            } else {
                self.solid(Aabb::span(Vec3::new(-half, lo, -half), Vec3::new(half, hi, half)), paint);
            }
            // A carved band under each edge, and what is left of the kerb on it.
            self.trim(Vec3::new(-half - 0.1, hi - 0.5, -half - 0.1), Vec3::new(half + 0.1, hi - 0.22, half + 0.1), Paint::Bone);
            for side in 0..4 {
                for i in 0..5 {
                    let along = (i as f32 - 2.0) * half * 0.42;
                    let gone = rng.chance(0.4) || side % 2 == 0 && along.abs() < 3.4 || k == 2;
                    if gone {
                        continue;
                    }
                    let (p, h) = match side {
                        0 => (Vec2::new(along, -half + 0.35), Vec2::new(half * 0.17, 0.35)),
                        1 => (Vec2::new(half - 0.35, along), Vec2::new(0.35, half * 0.17)),
                        2 => (Vec2::new(along, half - 0.35), Vec2::new(half * 0.17, 0.35)),
                        _ => (Vec2::new(-half + 0.35, along), Vec2::new(0.35, half * 0.17)),
                    };
                    self.solid(Aabb::span(Vec3::new(p.x - h.x, hi, p.y - h.y), Vec3::new(p.x + h.x, hi + rng.range(0.6, 1.05), p.y + h.y)), Paint::Cobble);
                }
            }
            // Green has taken the corners.
            for _ in 0..9 {
                let a = Vec2::new(rng.range(-1.0, 1.0), if rng.chance(0.5) { 1.0 } else { -1.0 });
                let p = if rng.chance(0.5) { a } else { Vec2::new(a.y, a.x) } * (half - 0.4);
                if p.x.abs() > 3.4 {
                    self.trim_part(Shape::Shard, Paint::Moss, Vec3::new(p.x, hi, p.y), Vec3::new(rng.range(1.0, 2.4), 0.16, rng.range(0.9, 2.0)), Quat::from_rotation_y(rng.range(0.0, TAU)));
                    if rng.chance(0.55) {
                        self.props.push(Prop { kind: PropKind::Bush, pos: Vec3::new(p.x, hi - 0.05, p.y), yaw: rng.range(0.0, TAU), scale: rng.range(0.6, 1.1) });
                    }
                    let out = Vec3::new(if p.x.abs() > p.y.abs() { p.x.signum() } else { 0.0 }, 0.0, if p.x.abs() > p.y.abs() { 0.0 } else { p.y.signum() });
                    for v in 0..3 {
                        let slip = Vec3::new(out.z, 0.0, out.x) * (v as f32 - 1.0) * 0.4;
                        let from = Vec3::new(p.x, hi, p.y) + out * 0.5 + slip;
                        self.trim_rod(from, from - Vec3::Y * rng.range(0.8, 2.4), 0.05, Paint::Leaf);
                    }
                }
            }
        }
        let rise = TALL * 3.0;
        let run = (rise / RISE).ceil() * TREAD;
        for s in [-1.0, 1.0f32] {
            self.flight(Vec2::new(0.0, s * (TIERS[2] + run)), Vec2::new(0.0, -s), 4.4, g, rise, Paint::Sandstone);
        }
        // The shrine.
        let top = g + rise;
        for (x, z) in [(-3.4, -3.0), (3.4, -3.0), (-3.4, 3.0), (3.4, 3.0)] {
            self.solid(Aabb::span(Vec3::new(x - 0.5, top, z - 0.5), Vec3::new(x + 0.5, top + 3.0, z + 0.5)), Paint::Sandstone);
        }
        self.solid(Aabb::span(Vec3::new(-4.4, top + 3.0, -4.0), Vec3::new(4.4, top + 3.6, 4.0)), Paint::Cobble);
        self.solid(Aabb::span(Vec3::new(-3.2, top + 3.6, -2.8), Vec3::new(3.2, top + 4.3, 2.8)), Paint::Sandstone);
        self.solid(Aabb::span(Vec3::new(-1.9, top + 4.3, -1.6), Vec3::new(1.9, top + 5.1, 1.6)), Paint::Cobble);
        self.solid(Aabb::span(Vec3::new(-1.1, top, -0.8), Vec3::new(1.1, top + 0.95, 0.8)), Paint::Cobble);
        self.trim_part(Shape::Shard, Paint::Aether, Vec3::new(0.0, top + 1.5, 0.0), Vec3::new(0.6, 0.95, 0.6), Quat::from_rotation_y(0.4));
        self.lights.push(MapLight { at: Vec3::new(0.0, top + 1.9, 0.0), paint: Paint::Aether, intensity: 240_000.0, range: 22.0, flicker: crate::lighting::Flicker::Pulse, ..Default::default() });
        for x in [-9.0, 0.0, 9.0] {
            self.trim_part(Shape::Shard, Paint::Aether, Vec3::new(x, g + HEAD - 0.1, 0.0), Vec3::new(0.3, 0.3, 0.3), Quat::IDENTITY);
            self.lights.push(MapLight { at: Vec3::new(x, g + HEAD - 0.4, 0.0), paint: Paint::Aether, intensity: 30_000.0, range: 8.0, ..Default::default() });
        }
        // Fires in bowls at the foot of the steps.
        for (x, z) in [(-3.6, -17.4), (3.6, -17.4), (-3.6, 17.4), (3.6, 17.4)] {
            let y = self.at(Vec2::new(x, z)).y;
            self.solid(Aabb::span(Vec3::new(x - 0.4, y - 0.3, z - 0.4), Vec3::new(x + 0.4, y + 1.05, z + 0.4)), Paint::Cobble);
            self.lathe(Vec2::new(x, z), &[(0.3, y + 1.0), (0.68, y + 1.35), (0.5, y + 1.3)], Paint::Copper, 12);
            self.flames.push(Vec3::new(x, y + 1.35, z));
            self.lights.push(MapLight { at: Vec3::new(x, y + 1.9, z), paint: Paint::Ember, intensity: 60_000.0, range: 12.0, flicker: crate::lighting::Flicker::Fire, ..Default::default() });
        }
    }

    /// A round windmill of whitewashed stone, four sails of lattice and cloth, sacks at its door.
    pub(super) fn mill(&mut self, rng: &mut Rng) {
        let c = Vec2::new(0.0, 1.0);
        let g = self.lowest(c, Vec2::splat(3.2)) - 0.2;
        let r = |h: f32| 3.4 - 1.25 * h / 10.0;
        for k in 0..5 {
            let h = k as f32 * 2.0;
            self.round_core(c, r(h + 1.0), g + h, g + h + 2.0, Paint::Cream);
        }
        self.lathe(c, &[(r(0.0) + 0.14, g), (r(0.8) + 0.14, g + 0.8), (r(0.8), g + 0.86)], Paint::Cobble, 22);
        self.lathe(c, &[(r(0.8), g + 0.8), (r(10.0), g + 10.0)], Paint::Cream, 22);
        self.lathe(c, &[(r(10.0) + 0.45, g + 9.9), (r(10.0) + 0.3, g + 10.2), (1.5, g + 11.6), (0.0, g + 12.5)], Paint::Rust, 18);
        self.trim(Vec3::new(-0.62, g, c.y - 3.42), Vec3::new(0.62, g + 2.35, c.y - 3.1), Paint::Oak);
        for (h, x) in [(4.2, -0.9), (6.8, 0.6)] {
            let z = c.y - r(h) * 0.96;
            self.trim(Vec3::new(x - 0.4, g + h, z - 0.08), Vec3::new(x + 0.4, g + h + 0.9, z + 0.2), Paint::Dark);
        }
        // The sails, stopped where the wind left them.
        let hub = Vec3::new(0.0, g + 9.6, c.y - 3.0);
        self.trim_rod(hub + Vec3::Z * 1.6, hub - Vec3::Z * 0.3, 0.2, Paint::Oak);
        let from = rng.range(0.1, 0.6);
        for k in 0..4 {
            let turn = Quat::from_rotation_z(from + k as f32 * FRAC_PI_2);
            let at = |x: f32, y: f32| hub - Vec3::Z * 0.2 + turn * Vec3::new(x, y, 0.0);
            self.trim_bar(at(0.0, 0.2), at(0.0, 6.6), 0.16, Paint::Oak);
            for y in 0..8 {
                self.trim_bar(at(0.0, 1.5 + y as f32 * 0.72), at(1.5, 1.5 + y as f32 * 0.72), 0.06, Paint::Oak);
            }
            self.trim_bar(at(1.5, 1.5), at(1.5, 6.54), 0.06, Paint::Oak);
            self.trim_part(Shape::Cube, Paint::Linen, at(0.76, 4.0) - Vec3::Z * 0.06, Vec3::new(1.4, 4.9, 0.03), turn);
        }
        // Sacks, a spare stone and a cart's worth of cover.
        for (x, z, y) in [(-2.6, -5.0, 0.0), (-1.9, -5.4, 0.0), (-2.3, -5.2, 0.5), (3.2, -4.6, 0.0)] {
            let foot = self.at(Vec2::new(x, z));
            self.trim_part(Shape::Shard, Paint::Linen, foot + Vec3::Y * (0.28 + y), Vec3::new(0.86, 0.62, 0.66), Quat::from_rotation_y(x * 3.0));
        }
        let stone = self.at(Vec2::new(4.6, -2.4));
        self.trim_part(Shape::Cylinder, Paint::Cobble, stone + Vec3::Y * 0.85, Vec3::new(1.8, 0.32, 1.8), Quat::from_rotation_z(1.45));
        self.blocks.push(Block { aabb: Aabb::new(stone + Vec3::Y * 0.85, Vec3::new(0.24, 0.95, 0.9)), paint: Paint::Cobble, solid: true, hidden: true });
        self.low_wall(Vec2::new(-7.4, -6.6), Vec2::new(-2.0, -6.6), 1.0, 0.45, Paint::Cobble);
        self.low_wall(Vec2::new(2.4, -6.6), Vec2::new(7.4, -6.6), 1.0, 0.45, Paint::Cobble);
        self.low_wall(Vec2::new(7.4, -6.6), Vec2::new(7.4, 2.6), 1.0, 0.45, Paint::Cobble);
    }

    /// A works that lives on the heat below: a turbine hall, two cooling towers, a wellhead, and
    /// pipes between them all to hide behind.
    pub(super) fn power_works(&mut self, rng: &mut Rng) {
        self.building_plan(rng, Vec2::new(-10.0, 5.6), Vec2::new(8.0, 5.8), 2, &Plan { walls: Some(Paint::Steel), trim: Some(Paint::Mustard), roof: Roof::Flat, furnish: Furnish::Plain, ..Plan::default() });
        for (x, z, s) in [(6.4, 7.4, 1.0), (14.4, 4.0, 0.84f32)] {
            let c = Vec2::new(x, z);
            let g = self.at(c).y - 0.3;
            // Wide at the foot, narrow at the waist, wider again at the lip.
            let ring = |t: f32| (s * (3.7 - 5.6 * t * (1.0 - t * 0.72)).max(1.9), g + 11.5 * s * t);
            self.round_core(c, s * 3.3, g, g + 3.0 * s, Paint::Concrete);
            self.round_core(c, s * 2.3, g + 3.0 * s, g + 11.4 * s, Paint::Concrete);
            self.lathe(c, &(0..=10).map(|k| ring(k as f32 / 10.0)).collect::<Vec<_>>(), Paint::Concrete, 24);
            let (r, y) = ring(1.0);
            self.lathe(c, &[(r + 0.12, y - 0.5), (r + 0.12, y), (r - 0.2, y), (r - 0.4, y - 0.8), (0.0, y - 0.9)], Paint::Coral, 24);
        }
        // The well: steam pipes come up red hot.
        let c = Vec2::new(4.6, -5.4);
        let g = self.at(c).y;
        self.round_core(c, 1.7, g - 0.4, g + 0.75, Paint::Dark);
        self.lathe(c, &[(1.8, g - 0.3), (1.8, g + 0.75), (1.35, g + 0.8), (1.35, g + 0.5)], Paint::Dark, 18);
        self.trim_part(Shape::Cylinder, Paint::Ember, Vec3::new(c.x, g + 0.56, c.y), Vec3::new(2.7, 0.06, 2.7), Quat::IDENTITY);
        self.solid(Aabb::span(Vec3::new(c.x - 0.3, g, c.y - 0.3), Vec3::new(c.x + 0.3, g + 3.4, c.y + 0.3)), Paint::Copper);
        self.lights.push(MapLight { at: Vec3::new(c.x, g + 1.8, c.y), paint: Paint::Ember, intensity: 190_000.0, range: 18.0, flicker: crate::lighting::Flicker::Pulse, ..Default::default() });
        // Pipes, on feet, in runs with room to pass between.
        let pipe = |w: &mut World, a: Vec2, b: Vec2, h: f32, paint: Paint| {
            let base = w.at((a + b) * 0.5).y;
            let (p, q) = (Vec3::new(a.x, base + h, a.y), Vec3::new(b.x, base + h, b.y));
            w.trim_rod(p, q, 0.42, paint);
            let half = (b - a).abs() * 0.5 + Vec2::splat(0.36);
            let mid = (a + b) * 0.5;
            w.blocks.push(Block { aabb: Aabb::span(Vec3::new(mid.x - half.x, base - 0.1, mid.y - half.y), Vec3::new(mid.x + half.x, base + h + 0.38, mid.y + half.y)), paint, solid: true, hidden: true });
            let n = (a.distance(b) / 3.0).ceil() as usize;
            for k in 0..=n {
                let s = a.lerp(b, k as f32 / n as f32);
                w.trim(Vec3::new(s.x - 0.16, base - 0.2, s.y - 0.16), Vec3::new(s.x + 0.16, base + h, s.y + 0.16), Paint::Iron);
                w.trim_part(Shape::Shard, Paint::Dark, Vec3::new(s.x, base + h, s.y), Vec3::splat(0.96), Quat::IDENTITY);
            }
        };
        pipe(self, Vec2::new(-2.6, -5.4), Vec2::new(2.4, -5.4), 0.62, Paint::Copper);
        pipe(self, Vec2::new(-15.6, -5.4), Vec2::new(-6.0, -5.4), 0.62, Paint::Copper);
        pipe(self, Vec2::new(7.6, -9.4), Vec2::new(14.0, -9.4), 0.62, Paint::Steel);
        pipe(self, Vec2::new(11.0, -5.4), Vec2::new(11.0, -1.2), 0.62, Paint::Steel);
        for (x, z) in [(-17.4, -10.6), (17.2, -10.6)] {
            self.floodlight(Vec2::new(x, z), 6.5);
        }
        for (x, z) in [(-1.4, -10.4), (-0.5, -10.8), (0.2, 1.0)] {
            self.clutter.push(Clutter { kind: ClutterKind::Barrel, pos: self.at(Vec2::new(x, z)), turned: false, yaw: 0.0 });
        }
    }

    /// A ring of columns, some standing, some lying, round a floor of worn slabs.
    pub(super) fn colonnade(&mut self, rng: &mut Rng, stone: Paint) {
        let g = self.at(Vec2::ZERO).y;
        self.round_core(Vec2::ZERO, 7.0, g - 1.2, g + 0.28, stone);
        self.lathe(Vec2::ZERO, &[(8.0, g - 1.2), (8.0, g + 0.14), (7.5, g + 0.14), (7.5, g + 0.3), (0.0, g + 0.3)], stone, 28);
        for k in 0..10 {
            let a = Vec2::from_angle(k as f32 * TAU / 10.0 + 0.15);
            let c = a * 6.5;
            let whole = [true, true, false, true, false, true, true, false, true, false][k];
            let h = if whole { 4.6 } else { rng.range(1.0, 2.4) };
            self.round_core(c, 0.46, g + 0.2, g + 0.3 + h, stone);
            self.lathe(c, &[(0.7, g + 0.28), (0.7, g + 0.5), (0.5, g + 0.6), (0.44, g + 0.3 + h)], stone, 14);
            if whole {
                self.trim_part(Shape::Cube, stone, Vec3::new(c.x, g + 0.44 + h, c.y), Vec3::new(1.3, 0.28, 1.3), Quat::from_rotation_y(-a.to_angle()));
            } else {
                // The rest of it lies outside.
                let p = a * 10.0;
                let way = Vec3::new(a.y, 0.0, -a.x) * 1.5;
                let foot = self.at(p) + Vec3::Y * 0.4;
                self.trim_rod(foot - way, foot + way, 0.44, stone);
                self.blocks.push(Block { aabb: Aabb::new(foot, Vec3::new(1.5, 0.44, 0.4)).turned(f32::atan2(-way.z, way.x)), paint: stone, solid: true, hidden: true });
            }
        }
        for (k, next) in [(0usize, 1usize), (5, 6)] {
            let at = |k: usize| { let a = Vec2::from_angle(k as f32 * TAU / 10.0 + 0.15) * 6.5; Vec3::new(a.x, g + 5.3, a.y) };
            self.trim_bar(at(k), at(next), 0.7, stone);
        }
        self.solid(Aabb::span(Vec3::new(-1.1, g + 0.2, -0.8), Vec3::new(1.1, g + 1.25, 0.8)), stone);
    }

    /// A fire tower's worth of view on stilts: a plank platform with a rail, and a ladder to it.
    pub(super) fn stilts(&mut self) {
        let g = self.lowest(Vec2::ZERO, Vec2::splat(2.4)) - 0.2;
        let deck = self.at(Vec2::ZERO).y + 5.2;
        for (x, z) in [(-2.1, -2.1), (2.1, -2.1), (-2.1, 2.1), (2.1, 2.1)] {
            self.solid(Aabb::span(Vec3::new(x - 0.14, g, z - 0.14), Vec3::new(x + 0.14, deck + 2.6, z + 0.14)), Paint::Bamboo);
        }
        self.solid(Aabb::span(Vec3::new(-2.5, deck - 0.2, -2.5), Vec3::new(2.5, deck, 2.5)), Paint::Planks);
        for (x0, x1, z0, z1) in [(-2.5, 2.5, 2.4, 2.5), (-2.5, -2.4, -2.5, 2.5), (2.4, 2.5, -2.5, 2.5), (-2.5, -0.7, -2.5, -2.4), (0.7, 2.5, -2.5, -2.4)] {
            self.solid(Aabb::span(Vec3::new(x0, deck, z0), Vec3::new(x1, deck + 0.95, z1)), Paint::Bamboo);
        }
        let points = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0f32)].map(|(x, z)| Vec3::new(3.0 * x, deck + 2.5, 3.0 * z)).into_iter().chain([Vec3::new(0.0, deck + 4.3, 0.0)]).collect();
        self.roofs.push(Hull { paint: Paint::Thatch, points, anim: crate::model::Anim::None });
        for (a, b) in [((-2.1, -2.1), (2.1, 2.1)), ((2.1, -2.1), (-2.1, 2.1))] {
            self.trim_rod(Vec3::new(a.0, g + 0.4, a.1), Vec3::new(b.0, deck - 0.3, b.1), 0.06, Paint::Bamboo);
        }
        let foot = self.at(Vec2::new(0.0, -2.6));
        for s in [-0.3, 0.3] {
            self.trim_rod(foot + Vec3::X * s, Vec3::new(s, deck + 0.9, -2.6), 0.045, Paint::Bamboo);
        }
        for k in 0..((deck - foot.y) / 0.34) as usize {
            let y = foot.y + 0.3 + k as f32 * 0.34;
            self.trim_rod(Vec3::new(-0.3, y, -2.6), Vec3::new(0.3, y, -2.6), 0.03, Paint::Bamboo);
        }
        self.ladders.push(Ladder { foot, top: deck, out: Vec2::NEG_Y });
        self.post_lamp(Vec2::new(3.4, -3.2), Paint::Bamboo, Paint::Mustard);
    }

    /// The door of a hut on the board, for places that build plain ones.
    pub(super) fn keepers_house(&mut self, rng: &mut Rng) {
        let mut plan = Plan { walls: Some(Paint::Cream), trim: Some(Paint::Coral), roof: Roof::Hip(Paint::Rust), furnish: Furnish::Home, chimney: true, ..Plan::default() };
        plan.doors[0] = Some((0.0, DOOR_WIDTH));
        self.building_plan(rng, Vec2::new(9.6, 0.6), Vec2::new(4.2, 3.6), 1, &plan);
        self.lighthouse(Vec2::new(0.0, 1.0));
        self.low_wall(Vec2::new(-5.6, -5.6), Vec2::new(-5.6, 6.0), 1.0, 0.45, Paint::Cobble);
        self.low_wall(Vec2::new(-5.6, -5.6), Vec2::new(-1.6, -5.6), 1.0, 0.45, Paint::Cobble);
    }
}
