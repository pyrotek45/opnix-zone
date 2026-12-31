//! The campaign: five worlds of ten levels, laid out with a [`Track`] - a cursor that moves
//! along and leaves pieces behind it, and the route a good player takes with them.

use crate::race::Handling;
use crate::{
    geometry,
    level::{Kind, Laws, Level, Piece, Skin},
    marbles::Need,
    pilot::{Act, Way},
};
use bevy::prelude::*;
use std::sync::OnceLock;

#[path = "playgrounds.rs"]
mod playgrounds;

pub struct WorldInfo {
    pub name: &'static str,
    pub blurb: &'static str,
    /// Medals (one point each: bronze, silver, gold, platinum) needed to enter.
    pub medals: u32,
}

pub const WORLDS: [WorldInfo; 5] = [
    WorldInfo { name: "SKY GARDENS", blurb: "GRASS, STONE AND A LONG WAY DOWN", medals: 0 },
    WorldInfo { name: "NEON HARBOR", blurb: "NIGHT LANES OVER A SLEEPING CITY", medals: 10 },
    WorldInfo { name: "GLASSWIND", blurb: "ICE, WIND AND THIN BRIDGES", medals: 28 },
    WorldInfo { name: "CINDERWORKS", blurb: "MACHINES ABOVE A SEA OF FIRE", medals: 52 },
    WorldInfo { name: "FAR ORBIT", blurb: "WHERE DOWN IS A SUGGESTION", medals: 80 },
];

pub const LEVELS_PER_WORLD: usize = 10;

pub struct Entry {
    pub level: Level,
    pub route: Vec<Way>,
}

/// Lays a course. Lengths are in half metres, like the pieces.
pub struct Track {
    pieces: Vec<Piece>,
    route: Vec<Way>,
    pub at: IVec3,
    pub rot: u8,
    width: i32,
    pub skin: Skin,
    speed: f32,
    name: &'static str,
    hint: &'static str,
}

impl Track {
    pub fn new(name: &'static str, hint: &'static str) -> Self {
        let mut t = Self { pieces: Vec::new(), route: Vec::new(), at: IVec3::ZERO, rot: 0, width: 10, skin: Skin::Track, speed: 16.0, name, hint };
        t.put(Kind::Start, [0, 0, 0], &[]);
        let mut pad = t.put(Kind::Box, [0, 0, 0], &[12, 1, 12]);
        pad.skin = Skin::Accent;
        *t.pieces.last_mut().unwrap() = pad;
        t.at = t.spot([0, 0, 6]);
        t.way(Act::Roll);
        t
    }

    /// A grid point from the cursor: right, up, ahead.
    pub fn spot(&self, [side, up, ahead]: [i32; 3]) -> IVec3 {
        self.at + geometry::spin(IVec3::new(side, up, -ahead), self.rot)
    }

    pub fn put(&mut self, kind: Kind, off: [i32; 3], p: &[i32]) -> Piece {
        let mut piece = Piece { rot: self.rot, skin: self.skin, ..Piece::new(kind, self.spot(off)) };
        for (slot, n) in piece.p.iter_mut().zip(p) {
            *slot = *n as i16;
        }
        self.pieces.push(piece);
        piece
    }

    pub fn last(&self) -> usize {
        self.pieces.len() - 1
    }

    pub fn skinned(&mut self, skin: Skin, lay: impl FnOnce(&mut Self)) -> &mut Self {
        let before = std::mem::replace(&mut self.skin, skin);
        lay(self);
        self.skin = before;
        self
    }

    pub fn way(&mut self, act: Act) {
        self.way_at([0, 0, 0], act);
    }

    pub fn way_at(&mut self, off: [i32; 3], act: Act) -> &mut Self {
        let at = self.spot(off).as_vec3() * 0.5;
        self.route.push(Way { at, speed: self.speed, act });
        self
    }

    pub fn act(&mut self, act: Act) -> &mut Self {
        if let Some(last) = self.route.last_mut() {
            last.act = act;
        }
        self
    }

    /// From here on, how fast the route is taken.
    pub fn pace(&mut self, speed: f32) -> &mut Self {
        self.speed = speed;
        if let Some(last) = self.route.last_mut() {
            last.speed = speed;
        }
        self
    }

    pub fn wide(&mut self, width: i32) -> &mut Self {
        self.width = width;
        self
    }

    pub fn flat(&mut self, length: i32) -> &mut Self {
        let width = self.width;
        // Pieces sit on half metres, so an odd length would leave a gap.
        let length = length / 2 * 2;
        self.put(Kind::Box, [0, 0, length / 2], &[width, 1, length]);
        self.at = self.spot([0, 0, length]);
        self.way(Act::Roll);
        self
    }

    /// Kerbs along the last `flat`.
    pub fn walls(&mut self, length: i32) -> &mut Self {
        let side = self.width / 2;
        self.skinned(Skin::Wall, |t| {
            for s in [-1, 1] {
                t.put(Kind::Box, [s * side, 2, -length / 2], &[1, 3, length]);
            }
        })
    }

    pub fn slope(&mut self, kind: Kind, rise: i32, length: i32) -> &mut Self {
        let width = self.width;
        self.put(kind, [0, 0, 0], &[width, rise, length]);
        self.at = self.spot([0, rise, length]);
        self.way(Act::Roll);
        self
    }

    pub fn hill(&mut self, rise: i32, length: i32) -> &mut Self {
        self.slope(Kind::Hill, rise, length)
    }

    pub fn ramp(&mut self, rise: i32, length: i32) -> &mut Self {
        self.slope(Kind::Ramp, rise, length)
    }

    /// A quarter turn: `side` 1 is right, -1 left.
    pub fn bend(&mut self, side: i32, radius: i32, bank: i32, rise: i32) -> &mut Self {
        let width = self.width;
        self.put(Kind::Bend, [0, 0, 0], &[radius, width, bank, rise, (side > 0) as i32]);
        let from = self.at;
        for i in 1..=6 {
            let a = i as f32 / 6.0 * std::f32::consts::FRAC_PI_2;
            let (r, k) = (radius as f32 * 0.5, i as f32 / 6.0);
            let local = Vec3::new(side as f32 * r * (1.0 - a.cos()), rise as f32 * 0.5 * k * k * (3.0 - 2.0 * k), -r * a.sin());
            let at = from.as_vec3() * 0.5 + crate::level::turn(self.rot) * local;
            self.route.push(Way { at, speed: self.speed, act: Act::Roll });
        }
        self.at = self.spot([side * radius, rise, radius]);
        self.rot = (self.rot + if side > 0 { 3 } else { 1 }) % 4;
        self
    }

    pub fn right(&mut self, radius: i32, bank: i32) -> &mut Self {
        self.bend(1, radius, bank, 0)
    }

    pub fn left(&mut self, radius: i32, bank: i32) -> &mut Self {
        self.bend(-1, radius, bank, 0)
    }

    /// Empty space to jump across (or to drop over: `up` below zero).
    pub fn gap(&mut self, length: i32, up: i32) -> &mut Self {
        self.way_at([0, 0, -2], Act::Jump);
        let n = self.route.len();
        self.route.swap(n - 1, n - 2);
        self.route.pop();
        self.at = self.spot([0, up, length]);
        self.way_at([0, 0, 2], Act::Fly);
        self
    }

    /// A gap the speed carries you over.
    pub fn fly(&mut self, length: i32, up: i32) -> &mut Self {
        self.runway();
        self.at = self.spot([0, up, length]);
        self.way_at([0, 0, 3], Act::Fly);
        self
    }

    /// No slowing down for the last point.
    pub fn fast(&mut self, speed: f32) {
        if let Some(last) = self.route.last_mut() {
            last.speed = speed;
        }
    }

    /// Flat out for the last two points.
    pub fn runway(&mut self) {
        self.fast(40.0);
        if let Some(way) = self.route.iter_mut().nth_back(1) {
            way.speed = 40.0;
        }
    }

    /// Stop a little short of the edge we are at, until `act` says go.
    pub fn halt(&mut self, act: Act) {
        let at = self.spot([0, 0, -4]).as_vec3() * 0.5;
        if let Some(last) = self.route.last_mut() {
            *last = Way { at, speed: 6.0, act };
        }
    }

    pub fn boost(&mut self, back: i32, speed: i32) -> &mut Self {
        self.put(Kind::Boost, [0, 0, -back], &[self.width - 4, 6, speed]);
        self.fast(speed as f32);
        self
    }

    pub fn looped(&mut self, radius: i32, side: i32) -> &mut Self {
        let shift = side * (self.width + 2);
        self.runway();
        self.put(Kind::Loop, [0, 0, 0], &[radius, self.width, shift]);
        self.at = self.spot([shift, 0, 0]);
        // A runway under the way out.
        self.flat(8);
        self.act(Act::Fly);
        self
    }

    /// A long turn, `quarters` quarter turns of it, climbing or dropping all the way.
    pub fn spiral(&mut self, side: i32, radius: i32, bank: i32, rise: i32, quarters: i32) -> &mut Self {
        let width = self.width;
        self.put(Kind::Spiral, [0, 0, 0], &[radius, width, bank, rise, (side > 0) as i32, quarters]);
        let piece = *self.pieces.last().unwrap();
        let turn = crate::level::turn(self.rot);
        let from = self.at.as_vec3() * 0.5;
        let steps = quarters * 6;
        for i in 1..=steps {
            let k = i as f32 / steps as f32;
            let a = k * quarters as f32 * std::f32::consts::FRAC_PI_2;
            let r = radius as f32 * 0.5;
            let local = Vec3::new(side as f32 * r * (1.0 - a.cos()), rise as f32 * 0.5 * k * k * (3.0 - 2.0 * k), -r * a.sin());
            self.route.push(Way { at: from + turn * local, speed: self.speed, act: Act::Roll });
        }
        (self.at, self.rot) = geometry::exit(&piece);
        self
    }

    pub fn wave(&mut self, length: i32, rise: i32, high: i32, bumps: i32) -> &mut Self {
        let width = self.width;
        self.put(Kind::Wave, [0, 0, 0], &[width, rise, length, high, bumps]);
        self.at = self.spot([0, rise, length]);
        self.way(Act::Roll);
        self
    }

    pub fn tube(&mut self, radius: i32, length: i32, rise: i32) -> &mut Self {
        self.put(Kind::Tube, [0, 0, 0], &[radius, length, rise]);
        self.at = self.spot([0, rise, length]);
        self.way(Act::Roll);
        self
    }

    /// A tube that turns, with holes in it: turn time, how many holes, which ones, which way.
    pub fn drum(&mut self, radius: i32, length: i32, rise: i32, [tenths, holes, pattern, back]: [i32; 4]) -> &mut Self {
        self.put(Kind::Drum, [0, 0, 0], &[radius, length, rise, tenths, holes, pattern, back]);
        let piece = self.last();
        self.at = self.spot([0, rise, length]);
        self.way(Act::Weave(piece));
        self
    }

    /// Down a glass shaft of turning floors with gaps, and out over a landing at the bottom.
    /// For each floor: turn time, gaps, hot slices, pattern, which way.
    pub fn shaft(&mut self, radius: i32, deep: i32, floors: &[[i32; 5]]) -> &mut Self {
        let before = std::mem::replace(&mut self.speed, 5.0);
        self.act(Act::Roll).pace(5.0);
        // Something to stop whoever comes in too fast.
        let skin = std::mem::replace(&mut self.skin, Skin::Bouncy);
        self.put(Kind::Box, [0, 8, 2 * radius + 1], &[2 * radius, 8, 2]);
        self.skin = skin;
        for (n, [tenths, gaps, hot, pattern, back]) in floors.iter().enumerate() {
            let down = -deep * (n as i32 + 1);
            self.put(Kind::Sieve, [0, down, radius], &[radius, deep, *tenths, *gaps, *hot, *pattern, *back]);
            let piece = self.last();
            self.way_at([0, down, radius], Act::Sink(piece));
        }
        let down = -deep * (floors.len() as i32 + 1);
        self.put(Kind::Box, [0, down, radius], &[2 * radius + 6, 1, 2 * radius + 6]);
        self.at = self.spot([0, down, 2 * radius + 3]);
        self.way_at([0, 0, -2], Act::Fly);
        self.speed = before;
        self
    }

    /// Any piece that leads on by itself.
    pub fn lead(&mut self, kind: Kind, p: &[i32]) -> &mut Self {
        let piece = self.put(kind, [0, 0, 0], p);
        (self.at, self.rot) = geometry::exit(&piece);
        self.way(Act::Roll);
        self
    }

    /// Rows of bumpers between two walls, and a way through.
    pub fn pinball(&mut self, rows: i32, apart: i32, mut side: i32) -> &mut Self {
        let width = self.width;
        let length = (rows + 1) * apart / 2 * 2;
        self.put(Kind::Box, [0, 0, length / 2], &[width, 1, length]);
        for s in [-1, 1] {
            self.put(Kind::Box, [s * (width / 2), 4, length / 2], &[2, 5, length]);
        }
        let step = width / 4;
        for row in 1..=rows {
            for k in -1..=1 {
                // (Rows take turns, so a straight line never works for long.)
                let x = k * step * 2 + if row % 2 == 0 { step } else { 0 };
                if x.abs() < width / 2 - 1 {
                    self.put(Kind::Bumper, [x, 0, row * apart], &[2, 13]);
                }
            }
            let x = if row % 2 == 0 { 0 } else { side * step };
            side = if row % 4 == 1 { -side } else { side };
            self.way_at([x, 0, row * apart], Act::Roll);
        }
        self.at = self.spot([0, 0, length]);
        self.way(Act::Roll);
        self
    }

    /// Wait at the last point for `kind`, `ahead` of it, then go through to `beyond`.
    pub fn dodge(&mut self, kind: Kind, ahead: i32, p: &[i32], beyond: i32) -> &mut Self {
        self.put(kind, [0, 0, ahead], p);
        let piece = self.last();
        self.halt(if kind == Kind::Laser { Act::Dark(piece) } else { Act::Pass(piece) });
        let speed = std::mem::replace(&mut self.speed, 14.0);
        self.way_at([0, 0, beyond], Act::Roll);
        self.speed = speed;
        self
    }

    /// A cannon at the end of the last floor that lands you `ahead` and `up`.
    pub fn cannon(&mut self, power: i32, angle: i32, ahead: i32, up: i32) -> &mut Self {
        self.put(Kind::Cannon, [0, 0, -3], &[power, angle]);
        self.at = self.spot([0, up, ahead]);
        self.way_at([0, 0, 4], Act::Fly);
        self
    }

    pub fn check(&mut self) -> &mut Self {
        self.check_at(4)
    }

    /// Further back, where something at the end of the floor would catch whoever comes back.
    pub fn check_at(&mut self, back: i32) -> &mut Self {
        self.put(Kind::Check, [0, 0, -back], &[self.width]);
        self
    }

    pub fn gem(&mut self, off: [i32; 3]) -> &mut Self {
        self.put(Kind::Gem, off, &[]);
        self
    }

    pub fn relic(&mut self, off: [i32; 3]) -> &mut Self {
        self.put(Kind::Relic, off, &[]);
        self
    }

    pub fn clock(&mut self, off: [i32; 3], tenths: i32) -> &mut Self {
        self.put(Kind::Clock, off, &[tenths]);
        self
    }

    /// A platform that slides from here to a place `ahead` (its near edge to its far edge),
    /// boarded and ridden.
    pub fn ferry(&mut self, travel: i32, up: i32, tenths: i32) -> &mut Self {
        let size = 10;
        self.put(Kind::Mover, [0, 0, size / 2 + 1], &[size, size, 0, up, travel, tenths, 0]);
        let piece = self.last();
        self.halt(Act::Board(piece, 1.2));
        self.speed = 9.0;
        self.way_at([0, 0, size / 2 + 1], Act::Ride(piece, 6.5));
        self.at = self.spot([0, up, travel + size + 2]);
        self.way_at([0, 0, 3], Act::Roll);
        self.speed = 16.0;
        self
    }

    /// A round floor with turning arms, crossed straight over the edge of the hub.
    pub fn pinwheel(&mut self, radius: i32, tenths: i32, arms: i32) -> &mut Self {
        self.put(Kind::Disc, [0, 0, radius - 1], &[radius, 1]);
        self.put(Kind::Spinner, [0, 0, radius - 1], &[radius - 2, tenths, arms, 0]);
        let piece = self.last();
        self.halt(Act::Pass(piece));
        self.speed = 14.0;
        let (side, half) = (radius / 3, radius - 1);
        self.way_at([side, 0, half], Act::Roll);
        self.at = self.spot([0, 0, 2 * (radius - 1)]);
        self.way(Act::Roll);
        self.speed = 16.0;
        self
    }

    /// Right round and upside down; `side` is the way it twists.
    pub fn corkscrew(&mut self, radius: i32, length: i32, side: i32) -> &mut Self {
        self.runway();
        self.put(Kind::Corkscrew, [0, 0, 0], &[radius, 7, length, (side > 0) as i32]);
        self.at = geometry::exit(self.pieces.last().unwrap()).0;
        self.flat(10);
        self.act(Act::Fly);
        self
    }

    /// Thin rails instead of a floor.
    pub fn rails(&mut self, length: i32, rise: i32) -> &mut Self {
        self.put(Kind::Rails, [0, 0, 0], &[length, rise, 0]);
        self.at = self.spot([0, rise, length]);
        self.way(Act::Roll);
        self
    }

    /// A platform that takes you `up` once you are on it.
    pub fn lift(&mut self, up: i32, tenths: i32) -> &mut Self {
        let size = 10;
        self.put(Kind::Lift, [0, 0, size / 2 + 1], &[size, size, up, tenths, 12, 0]);
        let piece = self.last();
        self.halt(Act::Board(piece, 1.2));
        self.speed = 9.0;
        self.way_at([0, 0, size / 2 + 1], Act::Ride(piece, 6.5));
        self.at = self.spot([0, up, size + 2]);
        self.way_at([0, 0, 3], Act::Roll);
        self.speed = 16.0;
        self
    }

    /// A trampoline across a hole, on to a floor `up` higher.
    pub fn bounce(&mut self, power: i32, ahead: i32, up: i32, speed: f32) -> &mut Self {
        let width = self.width;
        self.fast(speed);
        self.put(Kind::Trampoline, [0, 0, 5], &[width, 10, power]);
        let before = std::mem::replace(&mut self.speed, speed);
        self.way_at([0, 0, 5], Act::Fly);
        self.at = self.spot([0, up, 10 + ahead]);
        self.way_at([0, 0, 6], Act::Fly);
        self.speed = before;
        self
    }

    /// A wave of tiles for a floor.
    pub fn piano(&mut self, length: i32, high: i32, tenths: i32) -> &mut Self {
        let width = self.width;
        self.put(Kind::Piano, [0, 0, 0], &[width, length, length / 5, high, tenths]);
        self.at = self.spot([0, 0, length]);
        self.way(Act::Roll);
        self
    }

    /// Logs side by side across the way, turning with you or against you.
    pub fn logs(&mut self, count: i32, speed: i32) -> &mut Self {
        let width = self.width;
        self.fast(12.0);
        for i in 0..count {
            self.put(Kind::Roller, [0, 0, 3 + i * 6], &[4, width, if i % 2 == 0 { speed } else { speed / 2 }, 1]);
        }
        self.at = self.spot([0, 0, count * 6]);
        self.way(Act::Roll);
        self
    }

    /// Glass across the last floor that only speed breaks.
    pub fn glass(&mut self, back: i32, speed: i32) -> &mut Self {
        let width = self.width;
        self.put(Kind::Smash, [0, 0, -back], &[width, 8, speed, 0]);
        self
    }

    pub fn key(&mut self, off: [i32; 3], color: i32) -> &mut Self {
        self.put(Kind::Key, off, &[color]);
        self
    }

    pub fn door(&mut self, back: i32, color: i32) -> &mut Self {
        let width = self.width;
        self.put(Kind::Door, [0, 0, -back], &[width, 7, color]);
        self
    }

    pub fn goal(&mut self) -> &mut Self {
        self.wide(14);
        self.skinned(Skin::Accent, |t| {
            t.flat(16);
        });
        self.put(Kind::Goal, [0, 0, -8], &[10]);
        self
    }

    pub fn build(&mut self, world: u8) -> Entry {
        // Past the line, so the pilot does not slow for it.
        self.way_at([0, 0, 10], Act::Fly);
        let level = Level { name: self.name.into(), author: "OPNIX".into(), world, hint: self.hint.into(), par: 0, laws: Default::default(), pieces: std::mem::take(&mut self.pieces) };
        Entry { level, route: std::mem::take(&mut self.route) }
    }
}

// ---- Sky Gardens -------------------------------------------------------------------------

fn first_roll() -> Entry {
    let mut t = Track::new("FIRST ROLL", "Roll to the light. The faster, the better.");
    t.flat(24).hill(-8, 24).flat(16).right(20, 10).flat(20).check().hill(-10, 28).left(20, 15).flat(16).relic([-16, -4, -8]);
    // A ledge off the side of the last straight, for the curious.
    t.put(Kind::Box, [-15, -5, -8], &[8, 1, 8]);
    t.hill(6, 20).flat(8).goal().build(0)
}

fn high_banks() -> Entry {
    let mut t = Track::new("HIGH BANKS", "Lean on the banked turns and never let go of the stick.");
    t.flat(12).hill(-14, 30).right(24, 32).right(24, 32).hill(-10, 24).left(28, 36).check().flat(12).left(20, 30).hill(-8, 20).right(20, 34);
    t.flat(24).relic([0, 9, -12]).hill(8, 24).flat(10).goal().build(0)
}

fn stepping_stones() -> Entry {
    let mut t = Track::new("STEPPING STONES", "Jump late: the last step counts. Speed makes gaps shorter.");
    t.flat(24).gap(12, 0).flat(28).gap(14, 0).flat(28).gap(14, 2).flat(28).check().right(16, 0).flat(20).gap(16, -4).flat(28);
    t.put(Kind::Box, [20, 0, -10], &[8, 1, 8]);
    t.relic([20, 0, -10]);
    t.gap(14, 0).wide(8).flat(28).gap(14, 2).wide(10).flat(26).goal().build(0)
}

fn pocket_change() -> Entry {
    let mut t = Track::new("POCKET CHANGE", "The goal opens when every gem is yours. Plan the route.");
    t.wide(44).flat(44);
    // A garden of steps: gems on and around them.
    for (x, z, h) in [(-14, -34, 2), (12, -34, 2), (14, -12, 3), (-14, -10, 3)] {
        t.put(Kind::Box, [x, h, z], &[10, h, 10]);
    }
    t.put(Kind::Dome, [0, 0, -22], &[10, 3]);
    let gems = [[-14, 2, -34], [0, 3, -22], [12, 2, -34], [14, 3, -12], [-14, 3, -10]];
    gems.into_iter().for_each(|g| {
        t.gem(g);
    });
    t.route.pop();
    t.speed = 7.0;
    // Round the stones with a hop onto each.
    t.way_at([-14, 0, -42], Act::Jump).way_at([-14, 2, -34], Act::Fly).way_at([-4, 0, -26], Act::Roll).way_at([0, 3, -22], Act::Roll);
    t.way_at([4, 0, -30], Act::Jump).way_at([12, 2, -34], Act::Fly).way_at([13, 0, -24], Act::Roll).way_at([14, 0, -21], Act::Jump).way_at([14, 3, -12], Act::Fly);
    t.way_at([4, 0, -11], Act::Roll).way_at([-5, 0, -10], Act::Jump).way_at([-14, 3, -10], Act::Fly).way_at([-6, 0, -4], Act::Roll);
    t.relic([0, 7, -22]);
    t.speed = 14.0;
    t.way(Act::Roll);
    t.wide(10).flat(12);
    t.put(Kind::Gate, [0, 0, -4], &[10, 6, 0]);
    t.goal().build(0)
}

fn garden_loop() -> Entry {
    let mut t = Track::new("GARDEN LOOP", "Boost pads feed loops. Aim before you hit one.");
    t.flat(30).hill(-8, 24).flat(24).boost(10, 30).looped(9, 1).flat(24).check().right(24, 34).flat(20).gap(12, 0).flat(24).clock([0, 0, -8], 10);
    t.left(22, 30).flat(30).boost(14, 32).looped(10, -1).flat(20);
    t.relic([0, 12, 8]);
    t.hill(12, 32).goal().build(0)
}

fn rolling_hills() -> Entry {
    let mut t = Track::new("ROLLING HILLS", "Every crest can be a jump. Not every crest should be.");
    t.flat(16).wave(60, -10, 3, 3).flat(20).check().right(24, 30).flat(12);
    t.put(Kind::Ring, [0, 0, -4], &[8, 1]);
    t.put(Kind::Stairs, [0, 0, 0], &[10, -10, 40, 5]);
    t.at = t.spot([0, -10, 40]);
    t.way(Act::Roll);
    t.flat(24).left(24, 30).check().flat(16);
    t.put(Kind::Bowl, [0, 0, 18], &[18, 7]);
    t.gem([0, -7, 18]);
    t.pace(11.0);
    t.way_at([0, -7, 18], Act::Roll);
    t.at = t.spot([0, 0, 36]);
    t.way(Act::Roll);
    t.pace(16.0).flat(20).relic([0, 9, -4]).wave(70, -6, 2, 5).flat(12).goal().build(0)
}

fn lily_pads() -> Entry {
    let mut t = Track::new("LILY PADS", "Trampolines throw you further if you hold jump.");
    t.wide(12).flat(26).bounce(15, 12, 6, 11.0).wide(16).flat(26).check().wide(12).right(18, 10).flat(16).bounce(16, 14, 8, 11.0).wide(16).flat(26).check();
    t.relic([0, 13, -8]).wide(12).left(18, 10).flat(16).bounce(17, 20, -4, 13.0).wide(18).flat(34).goal().build(0)
}

fn log_ride() -> Entry {
    let mut t = Track::new("LOG RIDE", "The logs never stop. Neither should you.");
    t.flat(26).logs(6, 5).flat(20).check().right(20, 26).flat(14).logs(7, -5).flat(22).check().hill(-10, 26).left(22, 30).flat(16).logs(8, 8).flat(12);
    t.relic([-13, 3, -6]);
    t.put(Kind::Box, [-13, 3, -6], &[6, 1, 6]);
    t.ramp(4, 12).fly(20, -8).wide(14).flat(40).goal().build(0)
}

fn greenhouse() -> Entry {
    let mut t = Track::new("THE GREENHOUSE", "Doors want keys. Glass wants speed.");
    t.flat(16).wide(30).flat(36);
    // The key grows on a mound in the corner.
    t.put(Kind::Dome, [-9, 0, -12], &[7, 3]);
    t.key([-9, 3, -12], 5);
    t.route.pop();
    t.speed = 9.0;
    t.way_at([-9, 0, -26], Act::Roll).way_at([-9, 3, -12], Act::Roll).way_at([-2, 0, -4], Act::Roll);
    t.speed = 16.0;
    t.way(Act::Roll);
    t.wide(10).flat(20).door(8, 5).check().hill(-10, 26).flat(30).boost(18, 28).glass(4, 18).right(24, 34).flat(18).check();
    t.relic([0, 9, -8]).flat(20).boost(12, 30).flat(16).glass(6, 20).flat(20).left(24, 34).goal().build(0)
}

fn skylark() -> Entry {
    let mut t = Track::new("SKYLARK", "No brakes. The whole garden in one breath.");
    t.flat(18).boost(6, 32).flat(16).corkscrew(7, 44, 1).flat(16).bend(1, 28, 40, -8).flat(14).boost(6, 34).looped(10, 1).flat(16).check();
    t.bend(-1, 28, 40, -8).flat(12).boost(4, 32).ramp(6, 14).fly(40, -10).wide(14).flat(54).relic([0, 9, -30]).wide(10).bend(-1, 28, 40, 0).flat(20).goal().build(0)
}

// ---- Neon Harbor -------------------------------------------------------------------------

fn green_light() -> Entry {
    let mut t = Track::new("GREEN LIGHT", "Ramps throw you further the faster you leave them.");
    t.flat(20).boost(8, 26).flat(20).ramp(6, 16).fly(30, -6).flat(40).check().boost(26, 22).right(28, 38).flat(24).boost(10, 30).ramp(6, 14).fly(36, -8).wide(12).flat(40);
    t.relic([0, 8, 0]);
    t.wide(10).left(26, 36).goal().build(1)
}

fn crosstown() -> Entry {
    let mut t = Track::new("CROSSTOWN", "Platforms keep time. Learn the beat and arrive on it.");
    t.flat(24).ferry(20, 0, 50).flat(16).check().right(16, 0).flat(12).ferry(16, 8, 50).flat(16).check().left(16, 0).flat(10).ferry(26, 0, 56).flat(14);
    t.relic([-14, 0, -6]);
    t.put(Kind::Box, [-14, 0, -6], &[6, 1, 6]);
    t.hill(-10, 24).goal().build(1)
}

fn last_call() -> Entry {
    let mut t = Track::new("LAST CALL", "Switches open gates. Some gates do not wait.");
    t.flat(24);
    // First: a switch off to the side that opens for good.
    t.put(Kind::Box, [16, 0, -8], &[22, 1, 10]);
    t.put(Kind::Switch, [22, 0, -8], &[1, 0]);
    t.route.pop();
    t.speed = 9.0;
    t.way_at([2, 0, -10], Act::Roll).way_at([22, 0, -8], Act::Roll).way_at([2, 0, -7], Act::Roll);
    t.speed = 14.0;
    t.way(Act::Gate(1));
    t.flat(14);
    t.put(Kind::Gate, [0, 0, -8], &[10, 8, 1]);
    t.check().left(18, 10).flat(20);
    // Second: against the clock.
    t.put(Kind::Switch, [0, 0, -4], &[2, 55]);
    t.speed = 16.0;
    t.right(20, 28).flat(16).gap(10, 0).flat(20).right(20, 28).flat(24);
    t.put(Kind::Gate, [0, 0, -4], &[10, 8, 2]);
    t.check();
    t.relic([0, 9, -14]);
    t.hill(-8, 20).goal().build(1)
}

fn rooftops() -> Entry {
    let mut t = Track::new("ROOFTOPS", "Springs only throw you up. Bring your own speed.");
    let hop = |t: &mut Track, length: i32, up: i32, power: i32| {
        t.put(Kind::Spring, [0, 0, -3], &[power]);
        t.at = t.spot([0, up, length]);
        t.speed = 11.0;
        t.way_at([0, 0, 6], Act::Fly);
        t.speed = 14.0;
    };
    t.flat(24);
    t.pace(13.0);
    hop(&mut t, 14, 8, 17);
    t.wide(16).flat(24).check();
    t.pace(13.0);
    hop(&mut t, 16, 10, 18);
    t.flat(24).right(16, 0).flat(14).check();
    t.pace(13.0);
    hop(&mut t, 14, 14, 21);
    t.flat(26);
    t.relic([-22, 6, -10]);
    t.put(Kind::Box, [-22, 6, -10], &[6, 1, 6]);
    t.gap(14, -10).flat(26).left(16, 0).wide(10).flat(16).gap(14, -8).flat(26).goal().build(1)
}

fn overpass() -> Entry {
    let mut t = Track::new("OVERPASS", "Everything the harbor taught you, with no red lights.");
    t.flat(24).boost(8, 30).flat(16).looped(9, 1).flat(20).right(26, 38).flat(16).boost(6, 28).ramp(6, 14).fly(32, -4).flat(36).check();
    t.left(24, 36).flat(12).ferry(20, 0, 44).flat(28).check().boost(12, 32).looped(10, -1).flat(16).relic([0, 10, -2]);
    t.bend(-1, 24, 34, -8).bend(-1, 24, 34, -8).flat(24).gap(14, 0).flat(20).goal().build(1)
}

fn the_drop() -> Entry {
    let mut t = Track::new("THE DROP", "Nine floors down the drain, then out through the tube.");
    t.flat(24).spiral(1, 24, 32, -40, 6).flat(20).check().boost(8, 26).tube(7, 60, -14).flat(24);
    t.relic([0, 9, -12]);
    t.boost(6, 26).ramp(6, 14);
    for i in 0..2 {
        t.put(Kind::Hoop, [0, 3 - i, 12 + 18 * i], &[8, 28]);
    }
    t.fly(48, -10).wide(14).flat(50).check().wide(10).spiral(-1, 20, 30, -20, 4).flat(24).tube(6, 40, 0).flat(16).goal().build(1)
}

fn soundcheck() -> Entry {
    let mut t = Track::new("SOUNDCHECK", "Ride the crest and it carries you. Meet it and it stops you.");
    t.flat(24).piano(40, 2, 40).flat(16).check().right(20, 28).flat(12).piano(50, 2, 34).flat(16).left(20, 28).check();
    t.relic([0, 9, 24]).piano(60, 3, 30).flat(20).hill(-8, 22).goal().build(1)
}

fn keycard() -> Entry {
    let mut t = Track::new("KEYCARD", "Red opens blue's room. Blue opens the way out.");
    t.wide(14).flat(20).wide(50).flat(20);
    // Two side rooms, each behind a wall with a gap; the second gap is a door.
    t.key([-20, 0, -5], 1);
    t.skinned(Skin::Wall, |t| {
        t.put(Kind::Box, [10, 5, -10], &[1, 5, 20]);
    });
    t.pieces.pop();
    t.skinned(Skin::Wall, |t| {
        t.put(Kind::Box, [10, 5, -16], &[1, 5, 8]);
        t.put(Kind::Box, [10, 5, -2], &[1, 5, 4]);
    });
    t.rot = (t.rot + 1) % 4;
    let door = t.at + geometry::spin(IVec3::new(10, 0, 8), (t.rot + 3) % 4);
    t.pieces.push(Piece { rot: t.rot, skin: t.skin, at: door, ..Piece::new(Kind::Door, door) });
    t.pieces.last_mut().unwrap().p[..3].copy_from_slice(&[8, 7, 1]);
    t.rot = (t.rot + 3) % 4;
    t.key([20, 0, -8], 2);
    t.route.pop();
    t.speed = 8.0;
    t.way_at([-6, 0, -14], Act::Roll).way_at([-20, 0, -5], Act::Roll).way_at([-6, 0, -8], Act::Roll).way_at([6, 0, -8], Act::Roll).way_at([20, 0, -8], Act::Roll).way_at([6, 0, -8], Act::Roll).way_at([0, 0, -4], Act::Roll);
    t.speed = 14.0;
    t.way(Act::Roll);
    t.wide(10).flat(20).door(10, 2).check().right(20, 26).flat(20).relic([12, 3, -8]);
    t.put(Kind::Box, [12, 3, -8], &[6, 1, 6]);
    t.gap(12, 0).flat(24).goal().build(1)
}

fn elevator_pitch() -> Entry {
    let mut t = Track::new("ELEVATOR PITCH", "Stand still, go up. Then make up for the lost time.");
    t.flat(24).lift(20, 22).flat(20).check().right(20, 24).flat(18).boost(8, 28).ramp(5, 12).fly(26, -6).wide(14).flat(40).wide(10).check();
    t.flat(8).lift(24, 24).flat(16).relic([-12, 0, -6]);
    t.put(Kind::Box, [-12, 0, -6], &[6, 1, 6]);
    t.check().spiral(-1, 22, 32, -36, 5).flat(20).goal().build(1)
}

fn twister() -> Entry {
    let mut t = Track::new("TWISTER", "Speed holds you to the wall. Trust it.");
    t.flat(20).boost(6, 32).flat(14).corkscrew(7, 42, 1).flat(18).boost(6, 32).corkscrew(8, 48, -1).flat(16).check().right(26, 38).flat(16).boost(6, 33).looped(9, -1).flat(14).boost(4, 33).corkscrew(7, 42, 1);
    t.flat(16).check().left(26, 38).flat(14).relic([0, 9, -4]).boost(6, 30).ramp(6, 14).fly(34, -8).wide(14).flat(48).goal().build(1)
}

// ---- Glasswind ---------------------------------------------------------------------------

fn thin_ice() -> Entry {
    let mut t = Track::new("THIN ICE", "Ice keeps the speed you have. Turn before the turn.");
    t.flat(24).wide(14).skinned(Skin::Ice, |t| {
        t.flat(40);
    });
    t.walls(40).flat(12).pace(12.0).wide(12).right(24, 24).check();
    t.skinned(Skin::Ice, |t| {
        t.hill(-10, 30).flat(30);
    });
    t.walls(30).flat(16).pace(12.0).left(24, 30).flat(8);
    t.skinned(Skin::Ice, |t| {
        t.flat(20);
    });
    t.gap(10, 0).flat(20).relic([12, -6, -10]);
    t.put(Kind::Box, [12, -6, -10], &[6, 1, 6]);
    t.goal().build(2)
}

fn updraft() -> Entry {
    let mut t = Track::new("UPDRAFT", "Wind lifts. Lean forward and let it.");
    let lift = |t: &mut Track, reach: i32, up: i32| {
        t.put(Kind::Fan, [0, -4, 7], &[14, 14, reach, 46, 0]);
        t.at = t.spot([0, up, 14]);
        t.speed = 6.0;
        t.route.last_mut().unwrap().speed = 9.0;
        t.route.push(Way { at: t.spot([0, 0, -7]).as_vec3() * 0.5, speed: 2.0, act: Act::Fly });
        t.speed = 11.0;
        t.way_at([0, 0, 5], Act::Fly);
        t.speed = 14.0;
    };
    t.wide(14).flat(26);
    lift(&mut t, 26, 14);
    t.flat(20).check().right(18, 0).flat(14);
    lift(&mut t, 34, 20);
    t.flat(20).check();
    t.relic([0, 14, -34]);
    t.wide(10).hill(-12, 30).left(22, 30).flat(20).gap(14, -2).flat(24).goal().build(2)
}

fn frozen_pipes() -> Entry {
    let mut t = Track::new("FROZEN PIPES", "Swing up the sides, come down faster. Gems line the way.");
    let pipe = |t: &mut Track, length: i32, rise: i32| {
        t.put(Kind::Pipe, [0, 0, 0], &[10, length, rise]);
        t.at = t.spot([0, rise, length]);
    };
    t.flat(22).hill(-10, 24);
    t.skin = Skin::Ice;
    pipe(&mut t, 50, -12);
    t.put(Kind::Gem, [-2, 9, -36], &[]);
    t.put(Kind::Gem, [1, 3, -18], &[]);
    let n = t.route.len();
    t.speed = 11.0;
    t.route[n - 1].speed = 9.0;
    t.way_at([-3, 0, -37], Act::Roll).way_at([3, 0, -19], Act::Roll);
    t.way(Act::Roll);
    t.skin = Skin::Track;
    t.speed = 14.0;
    t.flat(20).check().right(20, 26).flat(10);
    t.skin = Skin::Ice;
    pipe(&mut t, 60, -16);
    t.gem([0, 10, -34]);
    t.relic([-9, 10, -20]);
    t.way(Act::Roll);
    t.skin = Skin::Track;
    t.flat(20).goal().build(2)
}

fn crystal_bridge() -> Entry {
    let mut t = Track::new("CRYSTAL BRIDGE", "The bridge remembers every touch. Keep moving.");
    let crumble = |t: &mut Track, count: i32, delay: i32| {
        for _ in 0..count {
            t.put(Kind::Crumble, [0, 0, 4], &[8, 8, delay]);
            t.at = t.spot([0, 0, 8]);
        }
        t.way(Act::Roll);
    };
    t.flat(24);
    crumble(&mut t, 6, 5);
    t.flat(16).check().left(18, 10).flat(8);
    crumble(&mut t, 4, 4);
    // A hop between two halves of a broken span.
    t.gap(8, 0);
    crumble(&mut t, 4, 4);
    t.flat(16).check().right(18, 10).flat(10);
    t.relic([16, 0, 14]);
    t.put(Kind::Crumble, [16, 0, 14], &[6, 6, 8]);
    crumble(&mut t, 9, 3);
    t.flat(16).goal().build(2)
}

fn avalanche() -> Entry {
    let mut t = Track::new("AVALANCHE", "Straight down. Brake for nobody.");
    t.flat(16).wide(14).skinned(Skin::Ice, |t| {
        t.hill(-24, 60);
    });
    t.wide(12).flat(14).right(32, 40).check().skinned(Skin::Ice, |t| {
        t.hill(-20, 50);
    });
    t.flat(20).left(32, 42).ramp(5, 14).fly(28, -14).wide(16).flat(50).check().wide(12).pace(18.0).hill(-16, 40).right(34, 44).flat(30).boost(10, 34).looped(11, 1).flat(20);
    t.relic([0, 13, 4]);
    t.hill(10, 30).goal().build(2)
}

fn pendulum() -> Entry {
    let mut t = Track::new("PENDULUM", "Ice under you, iron over you. Count, then go.");
    t.flat(24).dodge(Kind::Hammer, 8, &[16, 4, 70, 30, 0], 16);
    t.skinned(Skin::Ice, |t| {
        t.flat(34);
    });
    t.flat(16).check().spiral(-1, 22, 28, 16, 3).flat(16);
    t.dodge(Kind::Hammer, 8, &[16, 5, 75, 26, 0], 16).flat(28).check();
    t.put(Kind::Hammer, [0, 0, 12], &[14, 3, 60, 24, 6]);
    t.relic([12, 0, -8]);
    t.put(Kind::Box, [12, 0, -8], &[6, 1, 6]);
    let (piece, mut lanes) = (t.last() - 2, 0);
    t.halt(Act::Pass(piece));
    t.speed = 14.0;
    while lanes < 2 {
        t.put(Kind::Blinker, [0, 0, 5 + lanes * 10], &[10, 10, 60, 14, 0]);
        lanes += 1;
    }
    t.at = t.spot([0, 0, 20]);
    t.way(Act::Roll);
    t.flat(24).hill(-14, 34).goal().build(2)
}

fn glass_house() -> Entry {
    let mut t = Track::new("GLASS HOUSE", "Hit it hard or not at all.");
    t.flat(20).hill(-10, 26).flat(20).glass(6, 11).flat(16).check().right(22, 30).skinned(Skin::Ice, |t| {
        t.hill(-14, 34).flat(20);
    });
    t.walls(20).glass(6, 18).flat(20).check().left(24, 34).flat(20).boost(14, 32).flat(16).glass(10, 22).glass(2, 16).flat(20);
    t.relic([0, 9, 0]).hill(8, 24).flat(8).goal().build(2)
}

fn tightrope() -> Entry {
    let mut t = Track::new("TIGHTROPE", "Two rails, one marble. Small pushes.");
    t.flat(20).pace(11.0).rails(30, 0).flat(16).check().pace(12.0).right(18, 14).flat(12).pace(11.0).rails(40, -8).flat(16).check().pace(12.0).left(18, 14).flat(12).pace(11.0).rails(36, 4);
    t.wide(14).flat(18).relic([13, -3, -8]);
    t.put(Kind::Box, [13, -3, -8], &[6, 1, 6]);
    t.wide(10).pace(14.0).hill(-8, 24).goal().build(2)
}

fn whirlpool() -> Entry {
    let mut t = Track::new("WHIRLPOOL", "Everything ends up in the middle. So do you.");
    let drain = |t: &mut Track| {
        t.put(Kind::Funnel, [0, 0, 16], &[16, 9, 4]);
        t.speed = 6.0;
        t.way_at([0, -9, 16], Act::Roll);
        t.at = t.spot([0, -18, 6]);
        t.wide(20).flat(30);
        t.wide(10);
        t.speed = 14.0;
        t.flat(14).check();
    };
    t.pace(10.0).flat(24);
    drain(&mut t);
    t.right(20, 24).pace(10.0).flat(16);
    drain(&mut t);
    t.relic([0, 10, -34]);
    t.left(20, 26).flat(20).gap(12, 0).flat(22).goal().build(2)
}

fn bobsled() -> Entry {
    let mut t = Track::new("BOBSLED", "Ice all the way down. High on the wall is the fast way.");
    t.wide(12).flat(16);
    t.skinned(Skin::Ice, |t| {
        t.hill(-14, 34).bend(1, 30, 44, -6).bend(-1, 30, 44, -6).flat(12).hill(-12, 30);
    });
    t.flat(12).check();
    t.skinned(Skin::Ice, |t| {
        t.bend(-1, 32, 46, -6).flat(14).tube(8, 50, -10);
    });
    t.flat(14).check().relic([0, 9, -4]);
    t.skinned(Skin::Ice, |t| {
        t.bend(1, 30, 44, -4).hill(-10, 28);
    });
    t.flat(24).goal().build(2)
}

// ---- Cinderworks -------------------------------------------------------------------------

fn pinwheel() -> Entry {
    let mut t = Track::new("PINWHEEL", "Arms sweep both wheels. Go behind one, not in front.");
    t.flat(24).pinwheel(18, 44, 2).flat(16).check().right(18, 15).flat(16).pinwheel(20, 40, 2).flat(18).check().relic([-16, 2, -8]);
    t.put(Kind::Box, [-16, 2, -8], &[6, 1, 6]);
    t.left(18, 15).flat(14).pinwheel(18, 48, 3).flat(16).goal().build(3)
}

fn pinball() -> Entry {
    let mut t = Track::new("PINBALL", "Bumpers give back more than they take. Use them.");
    t.flat(20).wide(28).flat(60).walls(60);
    for (x, z) in [(-7, -50), (7, -50), (0, -40), (-9, -30), (9, -30), (0, -20), (-6, -10), (6, -10)] {
        t.put(Kind::Bumper, [x, 0, z], &[2, 14]);
    }
    let n = t.route.len();
    t.route.truncate(n - 1);
    t.speed = 11.0;
    t.way_at([0, 0, -50], Act::Roll).way_at([4, 0, -40], Act::Roll).way_at([4, 0, -30], Act::Roll).way_at([4, 0, -21], Act::Roll).way_at([0, 0, -10], Act::Roll).way_at([0, 0, 0], Act::Roll);
    t.speed = 15.0;
    t.wide(10).flat(16).check().bend(1, 20, 26, -8).wide(24).flat(44).walls(44);
    for (x, z) in [(0, -36), (-7, -24), (7, -24), (0, -12)] {
        t.put(Kind::Bumper, [x, 0, z], &[3, 18]);
    }
    let n = t.route.len();
    t.route.truncate(n - 1);
    t.speed = 11.0;
    t.way_at([0, 0, -43], Act::Roll).way_at([5, 0, -36], Act::Roll).way_at([0, 0, -24], Act::Roll).way_at([-6, 0, -12], Act::Roll).way_at([0, 0, 0], Act::Roll);
    t.speed = 15.0;
    t.relic([10, 0, -40]);
    t.wide(10).flat(14).goal().build(3)
}

fn burning_bridges() -> Entry {
    let mut t = Track::new("BURNING BRIDGES", "Take the gems on the way out. There is no way back.");
    let tile = |t: &mut Track, off: [i32; 3]| {
        t.put(Kind::Crumble, off, &[6, 6, 6]);
    };
    t.flat(20);
    // A zig-zag of tiles, a gem on each corner.
    t.pace(8.0);
    for (x, z) in [(0, 3), (0, 9), (6, 9), (12, 9), (12, 15), (12, 21), (6, 21), (0, 21), (0, 27)] {
        tile(&mut t, [x, 0, z]);
    }
    t.gem([12, 0, 10]).gem([0, 0, 21]);
    t.speed = 7.0;
    t.way_at([0, 0, 8], Act::Roll).way_at([3, 0, 9], Act::Roll).way_at([12, 0, 10], Act::Roll).way_at([12, 0, 18], Act::Roll).way_at([9, 0, 21], Act::Roll).way_at([0, 0, 21], Act::Roll);
    t.at = t.spot([0, 0, 30]);
    t.speed = 14.0;
    t.way(Act::Roll);
    t.flat(20).check().left(18, 10).flat(16).gap(10, 0);
    for i in 0..5 {
        tile(&mut t, [0, 0, 3 + 6 * i]);
    }
    t.gem([0, 0, 15]);
    t.relic([-14, 0, 15]);
    tile(&mut t, [-14, 0, 15]);
    t.at = t.spot([0, 0, 30]);
    t.way(Act::Roll);
    t.gap(10, 0).flat(24);
    t.put(Kind::Gate, [0, 0, -4], &[10, 8, 0]);
    t.goal().build(3)
}

fn assembly_line() -> Entry {
    let mut t = Track::new("ASSEMBLY LINE", "Belts, hammers and arms. Each has a rhythm.");
    t.flat(20);
    let belt = |t: &mut Track, length: i32, speed: i32| {
        t.put(Kind::Belt, [0, 0, length / 2], &[10, length, speed]);
        t.at = t.spot([0, 0, length]);
        t.way(Act::Roll);
    };
    belt(&mut t, 30, -7);
    t.flat(12).ferry(18, 6, 46).flat(20).check().right(18, 12).flat(16);
    t.dodge(Kind::Hammer, 8, &[14, 4, 65, 26, 0], 16).flat(26).pinwheel(18, 40, 2).flat(12).check();
    belt(&mut t, 40, 12);
    t.fast(30.0);
    t.ramp(5, 12).fly(24, -5).flat(44).relic([0, 9, -30]);
    t.left(20, 26).flat(14).ferry(22, 0, 44).flat(16).goal().build(3)
}

fn press_room() -> Entry {
    let mut t = Track::new("PRESS ROOM", "It comes down hard and goes up slowly. Go under as it leaves.");
    t.flat(26).dodge(Kind::Crusher, 9, &[10, 6, 6, 9, 30, 0], 18).flat(34).check();
    t.right(20, 24).flat(18).dodge(Kind::Laser, 6, &[10, 1, 14, 16, 0], 16).flat(26).dodge(Kind::Laser, 6, &[10, 1, 12, 12, 5], 16).flat(24).check();
    t.left(20, 26).flat(20).dodge(Kind::Crusher, 9, &[10, 6, 8, 10, 26, 8], 18).flat(30);
    t.dodge(Kind::Hammer, 8, &[16, 5, 70, 28, 0], 16).flat(26).relic([0, 11, -14]);
    t.put(Kind::Belt, [0, 0, 20], &[10, 40, 16]);
    t.at = t.spot([0, 0, 40]);
    t.way(Act::Roll);
    t.boost(6, 30).fly(20, -3).flat(40).goal().build(3)
}

fn meltdown() -> Entry {
    let mut t = Track::new("MELTDOWN", "Leave by the front door. It is a long front door.");
    t.flat(20).bend(1, 26, 36, -8).flat(16).gap(14, 0).flat(16).pinwheel(18, 42, 2).flat(16).check();
    t.left(20, 28);
    for _ in 0..5 {
        t.put(Kind::Crumble, [0, 0, 4], &[8, 8, 4]);
        t.at = t.spot([0, 0, 8]);
    }
    t.way(Act::Roll);
    t.flat(16).ferry(20, 8, 44).flat(20).check().hill(-14, 30).left(26, 38).flat(26).boost(10, 33).looped(10, 1).flat(16).relic([-14, 2, -6]);
    t.put(Kind::Box, [-14, 2, -6], &[6, 1, 6]);
    t.ramp(6, 14).fly(26, -8).wide(14).flat(54).goal().build(3)
}

fn sawmill() -> Entry {
    let mut t = Track::new("SAWMILL", "Blades keep to their slots. Keep out of them.");
    t.flat(24).wide(16);
    // A slalom of blades, each running up and down its own side.
    let saws = |t: &mut Track, count: i32, tenths: i32| {
        t.flat(count * 16);
        let end = t.route.pop().unwrap();
        t.speed = 13.0;
        for i in 0..count {
            let (side, z) = (if i % 2 == 0 { 4 } else { -4 }, (i - count) * 16 + 8);
            t.put(Kind::Saw, [side, 0, z], &[3, 10, tenths, i * 7]);
            t.way_at([-side, 0, z - 4], Act::Roll).way_at([-side, 0, z + 4], Act::Roll);
        }
        t.speed = 16.0;
        t.route.push(end);
        t.flat(8);
    };
    t.flat(14);
    saws(&mut t, 3, 28);
    t.check().wide(12).right(20, 24).flat(14).logs(6, 6).flat(18).check().wide(16).flat(14);
    saws(&mut t, 4, 24);
    t.relic([-14, 2, -26]);
    t.put(Kind::Box, [-14, 2, -26], &[6, 1, 6]);
    t.wide(10).flat(14).left(20, 26).logs(6, -6).flat(20).goal().build(3)
}

fn punch_clock() -> Entry {
    let mut t = Track::new("PUNCH CLOCK", "They punch on the beat. You go off it.");
    let punch = |t: &mut Track, z: i32, delay: i32| {
        let at = t.spot([-5, 0, z]);
        let rot = (t.rot + 3) % 4;
        let mut p = Piece { rot, skin: Skin::Wall, ..Piece::new(Kind::Pusher, at) };
        p.p[..5].copy_from_slice(&[6, 5, 9, 30, delay as i16]);
        t.pieces.push(p);
    };
    t.flat(24).flat(40);
    for (z, d) in [(-32, 0), (-20, 10), (-8, 20)] {
        punch(&mut t, z, d);
    }
    t.check().right(20, 26).flat(16).flat(50);
    for (z, d) in [(-42, 5), (-30, 15), (-18, 25), (-10, 5)] {
        punch(&mut t, z, d);
    }
    t.check().relic([0, 10, -24]).left(20, 26).flat(20).boost(10, 28).ramp(5, 12).fly(24, -6).wide(14).flat(40).goal().build(3)
}

fn hotplates() -> Entry {
    let mut t = Track::new("HOTPLATES", "Every plate turns over sooner or later. Be on the next one.");
    let plates = |t: &mut Track, count: i32, tenths: i32, step: i32| {
        for i in 0..count {
            t.put(Kind::Flipper, [0, 0, 5 + i * 10], &[10, 10, tenths, i * step]);
        }
        t.at = t.spot([0, 0, count * 10]);
        t.way(Act::Roll);
    };
    t.flat(24);
    plates(&mut t, 3, 50, 4);
    t.flat(16).check().right(20, 26).flat(16);
    plates(&mut t, 5, 46, 4);
    t.flat(18).check().left(20, 26).flat(14).relic([-12, 0, 20]);
    t.put(Kind::Box, [-12, 0, 20], &[6, 1, 6]);
    plates(&mut t, 6, 42, 3);
    t.flat(20).goal().build(3)
}

fn blast_doors() -> Entry {
    let mut t = Track::new("BLAST DOORS", "Yellow key up top. Then straight through everything.");
    t.flat(24).lift(16, 22).wide(24).flat(24).key([8, 0, -8], 3).relic([-8, 0, -8]);
    t.route.pop();
    t.speed = 9.0;
    t.way_at([8, 0, -9], Act::Roll).way_at([2, 0, -3], Act::Roll);
    t.speed = 16.0;
    t.way(Act::Roll);
    t.wide(10).flat(14).check().hill(-16, 36).flat(20).door(6, 3).flat(14).boost(6, 32).flat(16).glass(6, 22).right(26, 38).flat(16).check().boost(8, 32).glass(2, 22).looped(10, 1);
    t.flat(16).dodge(Kind::Crusher, 9, &[10, 6, 6, 9, 30, 0], 18).flat(30).goal().build(3)
}

// ---- Far Orbit ---------------------------------------------------------------------------

fn folded_space() -> Entry {
    let mut t = Track::new("FOLDED SPACE", "Warps keep your speed. Which one leads home?");
    t.wide(30).flat(30);
    // Three doors: the left one holds a gem, the right one a gem, the middle one the way out,
    // and it is no use until both are in hand.
    let hub = t.at;
    let room = |t: &mut Track, side: i32| {
        t.put(Kind::Warp, [side * 10, 0, -6], &[side * 60, 10, 0, 0]);
        t.put(Kind::Box, [side * 70, 10, -2], &[14, 1, 26]);
        t.gem([side * 70, 10, 4]);
        t.put(Kind::Warp, [side * 70, 10, 9], &[side * -70, -10, -30, 0]);
    };
    room(&mut t, -1);
    room(&mut t, 1);
    t.route.pop();
    t.speed = 10.0;
    for side in [-1, 1] {
        t.way_at([side * 10, 0, -14], Act::Roll).way_at([side * 10, 0, -6], Act::Roll);
        t.route.push(Way { at: t.spot([side * 70, 10, 4]).as_vec3() * 0.5, speed: 10.0, act: Act::Fly });
        t.route.push(Way { at: t.spot([side * 70, 10, 9]).as_vec3() * 0.5, speed: 10.0, act: Act::Fly });
        t.route.push(Way { at: t.spot([0, 0, -18]).as_vec3() * 0.5, speed: 8.0, act: Act::Fly });
    }
    t.at = hub;
    t.speed = 14.0;
    t.way(Act::Roll);
    t.wide(10).flat(10);
    t.put(Kind::Gate, [0, 0, -4], &[10, 8, 0]);
    t.flat(16).check().right(18, 20).flat(16);
    t.put(Kind::Warp, [0, 0, -2], &[0, 40, 30, 1]);
    t.at = t.spot([0, 40, 28]);
    t.rot = (t.rot + 1) % 4;
    t.at = t.spot([0, 0, -4]);
    t.speed = 12.0;
    t.wide(14).flat(30).act(Act::Fly);
    t.relic([16, 4, -10]);
    t.put(Kind::Box, [16, 4, -10], &[6, 1, 6]);
    t.wide(10).hill(-12, 28).goal().build(4)
}

fn long_fall() -> Entry {
    let mut t = Track::new("LONG FALL", "Leap with the power button. Feather turns a fall into a flight.");
    t.flat(24);
    t.put(Kind::Power, [0, 0, -12], &[1]);
    t.pace(10.0).act(Act::Power);
    t.at = t.spot([0, 10, 18]);
    t.speed = 12.0;
    t.way_at([0, 0, 4], Act::Fly);
    t.speed = 14.0;
    t.wide(16).flat(26).check().right(18, 0).flat(20);
    t.put(Kind::Power, [0, 0, -12], &[2]);
    t.act(Act::Power);
    t.at = t.spot([0, -14, 36]);
    t.speed = 16.0;
    t.way_at([0, 0, 6], Act::Fly);
    t.wide(20).flat(40).check().relic([0, 14, -34]);
    t.wide(10).left(20, 26).flat(20);
    t.put(Kind::Power, [0, 0, -14], &[0]);
    t.act(Act::Power);
    t.fly(24, -6).wide(16).flat(60).goal().build(4)
}

fn switchyard() -> Entry {
    let mut t = Track::new("SWITCHYARD", "Two switches, one short clock. Touch them in the right order.");
    t.wide(40).flat(40);
    let end = t.at;
    // The far gate needs channel 1 and, right behind it, channel 2, both on timers.
    t.put(Kind::Switch, [-15, 0, -8], &[1, 75]);
    t.put(Kind::Switch, [15, 0, -30], &[2, 48]);
    for (x, z, w, l) in [(-6, -20, 1, 26), (8, -16, 14, 1)] {
        t.skinned(Skin::Wall, |t| {
            t.put(Kind::Box, [x, 4, z], &[w, 4, l]);
        });
    }
    t.gem([-14, 0, -34]);
    t.route.pop();
    t.speed = 9.0;
    t.way_at([-14, 0, -36], Act::Roll).way_at([-15, 0, -26], Act::Roll).way_at([-15, 0, -8], Act::Roll).way_at([-3, 0, -4], Act::Roll).way_at([-3, 0, -14], Act::Roll).way_at([-1, 0, -21], Act::Roll);
    t.way_at([15, 0, -30], Act::Roll).way_at([1, 0, -22], Act::Roll).way_at([-3, 0, -14], Act::Roll).way_at([-1, 0, -6], Act::Roll);
    t.at = end;
    t.speed = 14.0;
    t.way(Act::Gate(2));
    t.wide(10).flat(20);
    t.put(Kind::Gate, [0, 0, -16], &[10, 8, 1]);
    t.put(Kind::Gate, [0, 0, -10], &[10, 8, 2]);
    t.check().right(20, 26).flat(24).gap(12, 2).flat(20).relic([-13, 5, -6]);
    t.put(Kind::Box, [-13, 5, -6], &[6, 1, 6]);
    t.goal().build(4)
}

fn slingshot() -> Entry {
    let mut t = Track::new("SLINGSHOT", "Three loops. The only brake is your nerve.");
    t.flat(24).boost(6, 32).flat(14).looped(10, 1).flat(20).boost(6, 34).looped(11, -1).flat(20).check().bend(1, 30, 42, 10).bend(1, 30, 42, 10).flat(20).boost(8, 32).ramp(7, 16).fly(44, -10);
    t.wide(14).flat(50).check().wide(10).left(28, 42).flat(28).boost(10, 38).looped(13, 1).flat(20).relic([0, 14, 2]);
    t.bend(-1, 26, 38, -10).flat(20).gap(16, 0).flat(24).goal().build(4)
}

fn cannonade() -> Entry {
    let mut t = Track::new("CANNONADE", "Roll in, fly out. Steer a little; the barrel does the rest.");
    t.flat(24);
    t.pace(10.0).cannon(24, 45, 48, 0);
    t.wide(16).flat(50).check();
    // Light air: a jump that would never reach, does.
    t.wide(10).right(20, 20).flat(20);
    t.put(Kind::Gravity, [0, -10, 16], &[14, 44, 40, 25]);
    t.pace(16.0).gap(38, 6).wide(16).flat(50).check_at(16).relic([0, 12, -30]);
    t.pace(10.0).cannon(30, 68, 50, 24);
    t.wide(20).flat(40).check().wide(10).left(20, 24).flat(16);
    t.put(Kind::Turntable, [0, 0, 15], &[16, 1, 50, 0]);
    t.at = t.spot([0, 0, 30]);
    t.way(Act::Roll);
    t.flat(20).pace(10.0).cannon(34, 30, 72, -10);
    t.wide(20).flat(56).goal().build(4)
}

fn event_horizon() -> Entry {
    let mut t = Track::new("EVENT HORIZON", "All of it. Once more, without falling.");
    t.flat(20).bend(-1, 26, 36, -6).flat(16).gap(14, 2).flat(18).ferry(20, 0, 44).flat(16).check();
    t.pinwheel(18, 40, 2).flat(14).right(20, 30);
    for _ in 0..6 {
        t.put(Kind::Crumble, [0, 0, 4], &[8, 8, 3]);
        t.at = t.spot([0, 0, 8]);
    }
    t.way(Act::Roll);
    t.flat(16).check();
    t.put(Kind::Warp, [0, 0, 2], &[0, 60, 20, 3]);
    t.flat(6);
    t.way(Act::Roll);
    t.at = t.spot([0, 60, 16]);
    t.rot = (t.rot + 3) % 4;
    t.at = t.spot([0, 0, -4]);
    t.speed = 12.0;
    t.wide(14).flat(26).act(Act::Fly).check();
    t.speed = 16.0;
    t.wide(12).skinned(Skin::Ice, |t| {
        t.hill(-24, 56);
    });
    t.flat(16).right(32, 42).flat(28).boost(10, 36).looped(12, 1).flat(20).check().relic([0, 14, 8]);
    t.wide(10).ramp(6, 14).fly(30, -12).wide(16).flat(50).goal().build(4)
}

fn moonwalk() -> Entry {
    let mut t = Track::new("MOONWALK", "One small push. Wait. Then the giant leap.");
    t.wide(14).flat(26);
    t.put(Kind::Gravity, [0, -14, 36], &[40, 80, 80, 22]);
    t.put(Kind::Gravity, [0, -14, 116], &[40, 80, 80, 22]);
    t.put(Kind::Gravity, [0, -14, 190], &[40, 68, 80, 22]);
    t.pace(12.0).gap(30, 4).wide(18).flat(30).check().gap(34, 6).flat(30).check().relic([0, 16, -14]).gap(30, -8).flat(30).wide(10).left(22, 24).flat(20).goal().build(4)
}

fn sky_hook() -> Entry {
    let mut t = Track::new("SKY HOOK", "Up, and up again. Mind the last step.");
    t.wide(12).flat(24).bounce(18, 14, 12, 10.0).wide(18).flat(28).check().wide(12).lift(30, 26).flat(24).check().bounce(20, 14, 16, 10.0).wide(18).flat(28).check();
    t.relic([0, 13, -8]).wide(10).left(20, 26).flat(16).boost(6, 30).ramp(6, 14).fly(46, -24).wide(20).flat(60).goal().build(4)
}

fn clockwork() -> Entry {
    let mut t = Track::new("CLOCKWORK", "The machine has a rhythm. Find the green light through it.");
    t.flat(24).pinwheel(18, 44, 2).flat(16).check().piano(40, 2, 36).flat(16).right(20, 28).flat(20).dodge(Kind::Hammer, 8, &[14, 4, 65, 28, 0], 16).flat(26).check();
    t.ferry(20, 0, 46).flat(20).relic([12, 3, -8]);
    t.put(Kind::Box, [12, 3, -8], &[6, 1, 6]);
    t.logs(6, 6).flat(16).left(20, 28).flat(20).dodge(Kind::Crusher, 9, &[10, 6, 6, 9, 30, 0], 18).flat(30).goal().build(4)
}

fn comet_tail() -> Entry {
    let mut t = Track::new("COMET TAIL", "The fastest thing out here is you.");
    t.flat(16).boost(6, 36).flat(16).corkscrew(8, 50, 1).flat(14).boost(4, 38).looped(12, -1).flat(20).check().bend(1, 32, 44, -10).bend(1, 32, 44, -10).flat(16).boost(4, 36).ramp(7, 16).fly(44, -12);
    t.wide(16).flat(60).check().relic([0, 9, -20]).wide(10).flat(30).boost(6, 36).flat(12).corkscrew(8, 50, -1).flat(16).bend(-1, 32, 44, -6).flat(28).boost(10, 38).looped(13, 1).flat(20).goal().build(4)
}

/// Best time of the pilot in every level, in milliseconds: the platinum time. Printed by
/// `cargo test -p slipstone --test campaign -- --nocapture`; a test keeps them honest.
const TIMES: [u32; 50] = [8567, 14205, 11430, 10979, 16347, 15388, 15193, 13048, 13365, 15256, 10011, 21053, 18956, 13684, 14773, 11984, 21086, 23568, 17517, 25407, 10397, 16723, 11974, 8036, 10566, 12544, 10594, 15227, 16207, 23475, 15420, 11157, 14786, 10911, 24084, 25068, 11409, 18336, 19382, 25096, 11148, 14590, 18255, 13521, 24009, 14332, 17958, 22276, 24166, 31950];

/// Every campaign level, in order.
pub fn all() -> &'static [Entry] {
    static ALL: OnceLock<Vec<Entry>> = OnceLock::new();
    ALL.get_or_init(|| {
        let build: [fn() -> Entry; 50] = [
            first_roll, high_banks, stepping_stones, lily_pads, pocket_change, rolling_hills, log_ride, greenhouse, garden_loop, skylark,
            green_light, crosstown, soundcheck, last_call, rooftops, keycard, elevator_pitch, the_drop, twister, overpass,
            thin_ice, updraft, tightrope, frozen_pipes, glass_house, crystal_bridge, whirlpool, pendulum, bobsled, avalanche,
            pinwheel, pinball, punch_clock, burning_bridges, sawmill, assembly_line, hotplates, press_room, blast_doors, meltdown,
            folded_space, long_fall, moonwalk, switchyard, slingshot, sky_hook, cannonade, clockwork, comet_tail, event_horizon,
        ];
        build
            .iter()
            .zip(TIMES)
            .map(|(build, par)| {
                let mut entry = build();
                entry.level.par = par;
                entry
            })
            .collect()
    })
}

/// Maps that are earned like marbles, with rules of their own, and what each takes.
/// Where the playgrounds begin in the list: open maps, there from the start.
pub const PARKS: usize = 10;

pub const BONUS: [(u32, Need); 20] = [
    (29583, Need::Medals(8)),
    (13531, Need::Falls(10)),
    (15777, Need::World(0)),
    (15864, Need::Relics(4)),
    (31376, Need::Built(1)),
    (24635, Need::Golds(5)),
    (20900, Need::World(2)),
    (22961, Need::Marathons(1)),
    (11865, Need::Relics(14)),
    (28336, Need::Medals(90)),
    (28480, Need::Free),
    (20949, Need::Free),
    (56188, Need::Free),
    (36854, Need::Free),
    (26868, Need::Free),
    (21113, Need::Free),
    (32144, Need::Free),
    (40945, Need::Free),
    (8931, Need::Free),
    (87534, Need::Free),
];

pub fn bonus() -> &'static [Entry] {
    static ALL: OnceLock<Vec<Entry>> = OnceLock::new();
    ALL.get_or_init(|| {
        let build: [fn() -> Entry; 20] = [small_step, bumper_crop, big_dipper, down_the_drain, copycat, loop_the_loop, slip_and_slide, cannon_circus, rebound, escape_speed, playgrounds::plaza, playgrounds::deep_end, playgrounds::pillar_forest, playgrounds::car_park, playgrounds::vert, playgrounds::pinball, playgrounds::quarry, playgrounds::clock_tower, playgrounds::big_air, playgrounds::maze];
        build
            .iter()
            .zip(BONUS)
            .map(|(build, (par, _))| {
                let mut entry = build();
                entry.level.par = par;
                entry
            })
            .collect()
    })
}

fn ruled(mut entry: Entry, gravity: i16, speed: i16, jump: i16, bounce: i16) -> Entry {
    entry.level.laws = Laws { gravity, speed, jump, bounce };
    entry
}

fn small_step() -> Entry {
    let mut t = Track::new("SMALL STEP", "The whole map is on the moon. Jump early, land late.");
    t.wide(16).flat(26).pace(13.0).gap(38, 2).flat(30).check().gap(36, -4).flat(30).right(20, 20).flat(24).check().gap(34, 4).flat(30).gap(36, -10).wide(20).flat(40).goal();
    ruled(t.build(4), 26, 100, 90, 100)
}

fn bumper_crop() -> Entry {
    let mut t = Track::new("BUMPER CROP", "They are not in your way. They are the way.");
    t.wide(26).flat(20).flat(70).walls(70);
    for row in 0..6 {
        for i in 0..3 {
            let shift = if row % 2 == 0 { 0 } else { 4 };
            t.put(Kind::Bumper, [(i - 1) * 8 + shift, 0, -62 + row * 10], &[2, 20]);
        }
    }
    let n = t.route.len();
    t.route.truncate(n - 1);
    t.speed = 10.0;
    for row in 0..6 {
        t.way_at([if row % 2 == 0 { 4 } else { 0 }, 0, -62 + row * 10], Act::Roll);
    }
    t.speed = 16.0;
    t.way(Act::Roll);
    t.wide(12).check().hill(-12, 30).flat(16).bend(1, 24, 34, -8).wide(24).flat(50).walls(50);
    for (x, z) in [(-6, -40), (6, -40), (-6, -24), (6, -24), (-6, -8), (6, -8)] {
        t.put(Kind::Bumper, [x, 0, z], &[4, 26]);
    }
    t.wide(12).flat(16).goal();
    ruled(t.build(1), 100, 110, 100, 160)
}

fn big_dipper() -> Entry {
    let mut t = Track::new("BIG DIPPER", "One hill. It is a big one.");
    t.wide(14).flat(16).hill(-60, 80).flat(20).hill(24, 60).flat(8).hill(-30, 60).flat(20).check().bend(1, 34, 46, -6).hill(-24, 50).flat(24).relic([0, 9, -8]).ramp(6, 16).fly(50, -16).wide(20).flat(90).goal();
    ruled(t.build(0), 100, 140, 100, 100)
}

fn down_the_drain() -> Entry {
    let mut t = Track::new("DOWN THE DRAIN", "Round and round and down. Four times.");
    t.pace(10.0).flat(24);
    for n in 0..4 {
        t.put(Kind::Funnel, [0, 0, 16], &[16, 10, 4]);
        t.speed = 6.0;
        t.way_at([0, -10, 16], Act::Roll);
        t.at = t.spot([0, -20, 6]);
        t.wide(20).flat(28).wide(10);
        t.speed = 10.0;
        t.flat(14);
        if n < 3 {
            t.check().right(20, 24).flat(12);
        }
    }
    t.goal();
    ruled(t.build(2), 100, 100, 100, 60)
}

fn copycat() -> Entry {
    let mut t = Track::new("BUILDER'S YARD", "One of everything that moves. Take notes.");
    t.flat(24).lift(14, 22).flat(20).check().piano(40, 2, 38).flat(16).logs(6, 6).flat(16).check().right(20, 26).flat(20).ferry(20, 4, 46).flat(20).pinwheel(18, 44, 2).flat(16).check();
    t.bounce(16, 14, 6, 11.0).wide(16).flat(26).wide(10).left(20, 26).flat(24).dodge(Kind::Hammer, 8, &[14, 4, 65, 28, 0], 16).flat(26).goal().build(3)
}

fn loop_the_loop() -> Entry {
    let mut t = Track::new("LOOP THE LOOP", "And again. And again. And again.");
    t.flat(20);
    for n in 0..6 {
        t.flat(14).boost(8, 33).looped(9 + n % 3, if n % 2 == 0 { 1 } else { -1 }).flat(16);
        if n == 2 {
            t.check().bend(1, 30, 42, -10).bend(1, 30, 42, -10).flat(16);
        }
    }
    t.goal().build(1)
}

fn slip_and_slide() -> Entry {
    let mut t = Track::new("SLIP AND SLIDE", "Everything is ice. Everything.");
    t.wide(16).flat(12);
    t.skinned(Skin::Ice, |t| {
        t.pace(12.0).hill(-6, 30).bend(1, 34, 40, -4).flat(20).bend(-1, 34, 40, -4).flat(20).check();
        t.tube(8, 50, -8).flat(24).check().wave(50, -6, 2, 3).flat(20).tube(8, 40, -10).flat(30);
    });
    t.goal().build(2)
}

fn cannon_circus() -> Entry {
    let mut t = Track::new("CANNON CIRCUS", "Your feet hardly touch the ground.");
    t.flat(24);
    t.pace(10.0).cannon(24, 45, 48, 0).wide(18).flat(46).check().wide(10).flat(24).cannon(30, 68, 50, 24).wide(20).flat(44).check().wide(10).flat(24).cannon(34, 34, 66, 0).wide(22).flat(80).check();
    t.wide(10).flat(24).cannon(24, 45, 48, 0).wide(20).flat(70).goal().build(4)
}

fn rebound() -> Entry {
    let mut t = Track::new("REBOUND", "Rubber, all of it. Land gently or not at all.");
    t.wide(16).flat(22).bounce(16, 14, 8, 10.0).flat(28).bounce(18, 14, 12, 10.0).flat(28).check().right(24, 20).flat(16).bounce(20, 14, 16, 10.0).wide(20).flat(30).check().wide(12);
    t.boost(6, 30).ramp(6, 14).fly(46, -30).wide(24).flat(70).goal();
    ruled(t.build(0), 100, 100, 110, 140)
}

fn escape_speed() -> Entry {
    let mut t = Track::new("ESCAPE SPEED", "No top speed. No excuses.");
    t.wide(12).flat(20).boost(6, 44).flat(60).corkscrew(9, 60, 1).flat(50).check().boost(8, 46).looped(14, -1).flat(40).hill(-20, 70).flat(40).bend(1, 40, 50, 0).bend(1, 40, 50, 0).flat(30).check();
    t.boost(6, 48).flat(50).corkscrew(9, 60, -1).flat(40).boost(8, 48).looped(15, 1).flat(40).ramp(7, 18).fly(70, -20).wide(24).flat(120).goal();
    ruled(t.build(4), 100, 170, 100, 100)
}

/// Neither runs into itself nor comes back too close under or over an earlier stretch.
fn clear_of_itself(route: &[Way]) -> bool {
    route.iter().enumerate().all(|(i, a)| {
        route.iter().skip(i + 1).enumerate().all(|(n, b)| {
            // (Points close along the way may be close together.)
            let along: f32 = route[i..=i + n + 1].windows(2).map(|w| w[0].at.distance(w[1].at)).sum();
            let gap = a.at - b.at;
            along < 26.0 || gap.xz().length() > 9.0 || gap.y.abs() > 7.0
        })
    })
}

/// A level nobody has seen before, that the pilot has finished without a fall.
pub fn surprise(seed: u64) -> Level {
    let mut rng = oz_core::rng::Rng::new(seed);
    const FIRST: [&str; 8] = ["LUCKY", "WILD", "SUDDEN", "CROOKED", "MIDNIGHT", "LITTLE", "ELECTRIC", "LOST"];
    const LAST: [&str; 8] = ["TANGLE", "DESCENT", "ERRAND", "RIBBON", "DETOUR", "CIRCUIT", "GAMBLE", "SPRINT"];
    for _ in 0..60 {
        let world = rng.below(5) as u8;
        let name = format!("{} {}", FIRST[rng.below(8)], LAST[rng.below(8)]);
        let mut t = Track::new("", "Made up a moment ago. Nobody has rolled it before you.");
        t.flat(24);
        for part in 0..5 + rng.below(5) {
            let side = if rng.below(2) == 0 { -1 } else { 1 };
            let even = |rng: &mut oz_core::rng::Rng, lo: i32, hi: i32| lo + rng.below(((hi - lo) / 2 + 1) as usize) as i32 * 2;
            match rng.below(10) {
                0 | 1 => { let r = even(&mut rng, 18, 28); let rise = -even(&mut rng, 0, 8); t.bend(side, r, 30, rise).flat(12); }
                2 => { let r = even(&mut rng, 20, 26); t.bend(side, r, 32, 0).bend(-side, r, 32, 0).flat(12); }
                3 => { let d = even(&mut rng, 8, 16); t.hill(-d, d * 2 + 8).flat(14); }
                4 => { let l = even(&mut rng, 10, 14); t.flat(20).gap(l, 0).flat(26); }
                5 => { t.flat(16).boost(8, 30).flat(16).looped(9, side).flat(20); }
                6 => { let l = even(&mut rng, 26, 34); t.flat(16).boost(8, 28).ramp(6, 14).fly(l, -8).wide(14).flat(44).wide(10); }
                7 => { let d = even(&mut rng, 16, 28); t.spiral(side, 22, 30, -d, 4).flat(18); }
                8 => { t.wave(48, -6, 2, 3).flat(14); }
                _ => { t.flat(12).ferry(18, 0, 46).flat(18); }
            }
            if part % 2 == 1 {
                t.check();
            }
        }
        t.flat(12).goal();
        let mut entry = t.build(world);
        if !clear_of_itself(&entry.route) {
            continue;
        }
        entry.level.name = name;
        let course = crate::physics::Course::new(&entry.level);
        if let Some((drove, _)) = crate::pilot::best(&course, &entry.route)
            && drove.falls == 0
            && let Some(ms) = drove.ms
        {
            entry.level.par = ms;
            return entry.level;
        }
    }
    all()[0].level.clone()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Medal {
    Bronze,
    Silver,
    Gold,
    Platinum,
}

impl Medal {
    pub const ALL: [Medal; 4] = [Medal::Bronze, Medal::Silver, Medal::Gold, Medal::Platinum];

    pub fn title(self) -> &'static str {
        ["BRONZE", "SILVER", "GOLD", "PLATINUM"][self as usize]
    }

    /// The time to beat for this medal, given the author's.
    pub fn time(self, par: u32) -> u32 {
        // Rounded to a tenth: easier to remember, easier to chase.
        let ms = par as u64 * [220, 150, 115, 100][self as usize] / 100;
        if self == Medal::Platinum { ms as u32 } else { (ms / 100 * 100) as u32 }
    }

    /// What a time is worth with this handling: all of them only for the standard marble.
    pub fn with(ms: u32, par: u32, handling: Handling) -> Option<Medal> {
        match handling {
            Handling::Standard => Self::earned(ms, par),
            Handling::Powers => Self::earned(ms, par).map(|m| m.min(Medal::Gold)),
            Handling::Own => None,
        }
    }

    pub fn earned(ms: u32, par: u32) -> Option<Medal> {
        if par == 0 {
            return None;
        }
        Self::ALL.into_iter().rev().find(|m| ms <= m.time(par))
    }
}
