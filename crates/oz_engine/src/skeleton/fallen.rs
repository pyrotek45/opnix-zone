//! Bodies that no longer hold themselves up. Whatever pose a [`Puppet`] was in when it ended is
//! where this begins, thrown by the blow that ended it: it goes limp, comes apart, or is drawn into
//! itself. After that it can be worn away from its ends inward, so that nothing has to sink through
//! a floor.

use super::{ARM, CHEST, Frame, HEAD, HEM, HEM2, HIPS, JAW, JOINTS, LEG, NECK, Puppet, TAIL, TAIL2, WAIST, parent};
use bevy::prelude::*;
use oz_core::{body::Body, noise::{hash3, smooth}};

/// How something ends.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Manner {
    /// As flesh does: every joint gives, and the bones stay on each other.
    Limp,
    /// As bones, armour and stone do: every piece falls by itself. Wants a hide made to come
    /// apart, see [`super::Hide::parts`].
    Apart,
    /// As shadows do: into the middle of itself, and gone.
    Drawn,
    /// It stays as it is, and is only worn away.
    Still,
}

/// The ends of limbs, which are no joints but have to touch the floor: head, hands, feet.
const TIPS: usize = 5;
const POINTS: usize = JOINTS + TIPS;
const CROWN: usize = JOINTS;
const HAND: [usize; 2] = [JOINTS + 1, JOINTS + 2];
const TOE: [usize; 2] = [JOINTS + 3, JOINTS + 4];

/// Metres a second, each second.
const GRAVITY: f32 = 9.8;
/// Seconds of one step, and how often the bones are pulled back to their lengths in it.
const STEP: f32 = 1.0 / 120.0;
const PULLS: usize = 7;
/// Seconds in which the knees give.
const KNEES_GIVE: f32 = 0.62;
/// How much of its way along the floor is lost in a step it touches it.
const RUB: f32 = 0.16;
/// Bones shorter than this are no bones: what hangs there goes with what it hangs on.
const SHORT: f32 = 0.03;
/// Seconds until it is drawn all the way into itself.
const DRAWN_IN: f32 = 0.75;
/// How hard a landing has to be to be told of, in metres a second.
const HARD: f32 = 0.9;
/// Seconds between two that are told of.
const APART: f32 = 0.10;

/// Two points that may be no nearer and no farther than this.
struct Tie {
    a: usize,
    b: usize,
    least: f32,
    most: f32,
    /// How near they may come once the knees have given.
    later: f32,
}

/// One piece of something that has come apart.
#[derive(Clone, Copy)]
struct Piece {
    /// Its middle, from its joint, before it was turned.
    middle: Vec3,
    /// Its two ends from the middle, and how thick it is there.
    ends: [Vec3; 2],
    thick: f32,
    at: Vec3,
    pace: Vec3,
    turn: Quat,
    spin: Vec3,
    /// Seconds before it lets go.
    holds: f32,
}

/// Something that landed: where (in the space of the body), and how hard in metres a second.
pub type Thud = (Vec3, f32);

/// A body on its way down, and after.
pub struct Fallen {
    frame: Frame,
    manner: Manner,
    at: [Vec3; POINTS],
    was: [Vec3; POINTS],
    turn: [Quat; JOINTS],
    /// What the turn of each joint has besides pointing where its bone points.
    twist: [Quat; JOINTS],
    ties: Vec<Tie>,
    pieces: Vec<Piece>,
    age: f32,
    owed: f32,
    /// When the last landing was told of.
    told: f32,
    seed: i32,
    /// Metres here for each metre of the world.
    small: f32,
    ground: f32,
}

fn rest(f: &Frame) -> [Vec3; POINTS] {
    let mut p = [Vec3::ZERO; POINTS];
    p[..JOINTS].copy_from_slice(&f.at);
    let long = if f.body == Body::Stag { 1.75 } else if f.body == Body::Child { 0.6 } else { 1.0 };
    p[CROWN] = f.at[HEAD] + if f.body.four_legged() { Vec3::new(0.0, 0.02, -0.24) } else { Vec3::Y * 0.19 } * long;
    for s in 0..2 {
        let (elbow, wrist) = (f.at[ARM[s] + 1], f.at[ARM[s] + 2]);
        p[HAND[s]] = wrist + (wrist - elbow).normalize_or(Vec3::NEG_Y) * 0.13 * long;
        p[TOE[s]] = f.at[LEG[s] + 2] + Vec3::new(0.0, -0.03, -0.13) * long;
    }
    p
}

/// The point a joint's bone runs to.
fn runs_to(f: &Frame, j: usize) -> Option<usize> {
    let to = match j {
        HIPS => CHEST,
        WAIST => CHEST,
        CHEST => NECK,
        NECK => HEAD,
        HEAD => CROWN,
        HEM => HEM2,
        TAIL => TAIL2,
        _ if j == ARM[0] || j == ARM[0] + 1 || j == ARM[1] || j == ARM[1] + 1 => j + 1,
        _ if j == ARM[0] + 2 => HAND[0],
        _ if j == ARM[1] + 2 => HAND[1],
        _ if f.body == Body::Crab => return None,
        _ if j == LEG[0] || j == LEG[0] + 1 || j == LEG[1] || j == LEG[1] + 1 => j + 1,
        _ if j == LEG[0] + 2 => TOE[0],
        _ if j == LEG[1] + 2 => TOE[1],
        _ => return None,
    };
    let r = rest(f);
    (r[to].distance(r[j]) > SHORT).then_some(to)
}

/// Which way a run of the body goes, and which way is its right.
fn frame_of(along: Vec3, right: Vec3) -> Quat {
    let y = along.normalize_or(Vec3::Y);
    let x = (right - y * right.dot(y)).normalize_or(y.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)))
}

impl Fallen {
    /// Lets go of a body as it stands. `pace` is how it was moving and `blow` what it was given on
    /// top, both in metres a second as the body sees them (turned with it); `ground` is how far
    /// below its feet the floor is, and `size` how much larger the world sees it than it was made.
    pub fn new(doll: &Puppet, manner: Manner, pace: Vec3, blow: Vec3, ground: f32, size: f32, seed: u32) -> Self {
        let f = doll.frame;
        let (mut spot, mut turn) = doll.stands();
        let lean = doll.lean();
        for j in 0..JOINTS {
            (spot[j], turn[j]) = (lean * spot[j], lean * turn[j]);
        }
        let r = rest(&f);
        let mut at = [Vec3::ZERO; POINTS];
        at[..JOINTS].copy_from_slice(&spot);
        for (p, j) in [(CROWN, HEAD), (HAND[0], ARM[0] + 2), (HAND[1], ARM[1] + 2), (TOE[0], LEG[0] + 2), (TOE[1], LEG[1] + 2)] {
            at[p] = spot[j] + turn[j] * (r[p] - f.at[j]);
        }
        let small = 1.0 / size.max(0.05);
        let mut it = Self { frame: f, manner, at, was: at, turn, twist: [Quat::IDENTITY; JOINTS], ties: Vec::new(), pieces: Vec::new(), age: 0.0, owed: 0.0, told: -1.0, seed: seed as i32, small, ground: -ground * small };
        let (pace, blow) = (pace * small, blow * small);
        match manner {
            Manner::Limp => it.ties(&r, pace, blow),
            Manner::Apart => it.pieces(&r, pace, blow),
            Manner::Drawn | Manner::Still => {}
        }
        it
    }

    /// The seconds since it was let go.
    pub fn age(&self) -> f32 {
        self.age
    }

    /// Where its middle is now, in the space of the body.
    pub fn middle(&self) -> Vec3 {
        self.at[CHEST].lerp(self.at[HIPS], 0.5)
    }

    fn chance(&self, n: usize) -> f32 {
        hash3(self.seed, n as i32, 911)
    }

    /// Whether a joint has a place of its own, and is not merely where another is.
    fn own(&self, j: usize) -> bool {
        j != JAW && (j == 0 || self.frame.at[j].distance(self.frame.at[parent(self.frame.body, j)]) > SHORT)
    }

    fn ties(&mut self, r: &[Vec3; POINTS], pace: Vec3, blow: Vec3) {
        let f = self.frame;
        let mut tie = |a: usize, b: usize, least: f32, most: f32, later: f32| {
            let long = r[a].distance(r[b]);
            if long > SHORT {
                self.ties.push(Tie { a, b, least: long * least, most: long * most, later: long * later });
            }
        };
        for j in 1..JOINTS {
            if j != JAW {
                // Cloth holds nothing up.
                let least = if matches!(j, HEM | HEM2) { 0.1 } else { 1.0 };
                tie(parent(f.body, j), j, least, 1.0, least);
            }
        }
        for (a, b) in [(HEAD, CROWN), (ARM[0] + 2, HAND[0]), (ARM[1] + 2, HAND[1]), (LEG[0] + 2, TOE[0]), (LEG[1] + 2, TOE[1])] {
            tie(a, b, 1.0, 1.0, 1.0);
        }
        // The trunk gives a little; it does not fold.
        let trunk = [HIPS, CHEST, ARM[0], ARM[1], LEG[0], LEG[1]];
        for (n, a) in trunk.into_iter().enumerate() {
            for b in trunk.into_iter().skip(n + 1) {
                tie(a, b, 0.90, 1.03, 0.90);
            }
        }
        tie(HIPS, NECK, 0.84, 1.02, 0.84);
        for s in 0..2 {
            tie(NECK, ARM[s], 0.85, 1.15, 0.85);
            tie(CROWN, ARM[s], 0.62, 1.30, 0.62);
            // Elbows and knees bend only so far; the knees give in their own time.
            tie(ARM[s], ARM[s] + 2, 0.45, 1.0, 0.45);
            tie(ARM[s] + 1, HAND[s], 0.70, 1.0, 0.70);
            tie(LEG[s], LEG[s] + 2, 0.93, 1.0, 0.42);
            tie(LEG[s] + 1, TOE[s], 0.80, 1.05, 0.80);
        }
        tie(CHEST, HEAD, 0.80, 1.02, 0.80);
        tie(NECK, CROWN, 0.88, 1.02, 0.88);
        tie(LEG[0] + 1, LEG[1] + 1, 0.55, 3.0, 0.55);
        tie(LEG[0] + 2, LEG[1] + 2, 0.40, 3.8, 0.40);
        // What was nearer the blow, higher up, is thrown by it; the feet are not.
        let tall = r[CROWN].y.max(0.3);
        for p in 0..POINTS {
            let high = (r[p].y / tall).clamp(0.0, 1.1);
            let odd = Vec3::new(self.chance(p) - 0.5, self.chance(p + 40) - 0.5, self.chance(p + 80) - 0.5) * blow.length() * 0.28;
            self.was[p] = self.at[p] - (pace * (0.4 + 0.6 * high) + (blow + odd) * high * high) * STEP;
        }
        // How each joint is turned besides pointing along its bone stays as it is.
        let real = self.turn;
        self.point();
        for (j, real) in real.into_iter().enumerate() {
            self.twist[j] = (self.turn[j].inverse() * real).normalize();
        }
    }

    fn pieces(&mut self, r: &[Vec3; POINTS], pace: Vec3, blow: Vec3) {
        let f = self.frame;
        let heart = self.at[CHEST].lerp(self.at[HIPS], 0.4);
        let scale = r[CROWN].y.max(0.5) / 1.7;
        for j in 0..JOINTS {
            let to = runs_to(&f, j).map_or(Vec3::NEG_Y * 0.05, |to| r[to] - f.at[j]);
            // A leg of something with eight of them goes out from under it.
            let to = if f.body == Body::Crab && (12..20).contains(&j) { Vec3::new((f.at[j].x).signum() * 0.42, -0.30, 0.0) } else { to };
            let thick = if j <= CHEST { 0.115 } else if j == HEAD { 0.085 } else { 0.040 } * scale;
            let middle = to * 0.5;
            let at = self.at[j] + self.turn[j] * middle;
            let out = (at - heart).normalize_or(Vec3::Y);
            let r = |n: usize| self.chance(j * 7 + n) * 2.0 - 1.0;
            let throw = blow * (0.55 + 0.45 * r(1)) + out * blow.length() * 0.45 * (0.6 + 0.4 * r(2)) + Vec3::new(r(3), r(4).abs() * 1.2, r(5)) * 0.7 * self.small;
            self.pieces.push(Piece { middle, ends: [-middle, middle], thick, at, pace: pace + throw, turn: self.turn[j], spin: Vec3::new(r(5), r(6), r(3)) * (2.5 + blow.length() * 1.6), holds: (0.5 + 0.5 * r(6)) * 0.10 });
        }
    }

    /// Goes on for `dt` seconds. `open` says whether a place, in the space of the body, is not
    /// inside a wall. What landed hard is put into `thuds`.
    pub fn go(&mut self, dt: f32, open: impl Fn(Vec3) -> bool, thuds: &mut Vec<Thud>) {
        self.owed += dt.min(0.1);
        while self.owed >= STEP {
            self.owed -= STEP;
            self.age += STEP;
            match self.manner {
                Manner::Limp => self.flop(&open, thuds),
                Manner::Apart => self.scatter(&open, thuds),
                Manner::Drawn | Manner::Still => {}
            }
        }
        match self.manner {
            Manner::Limp => self.point(),
            Manner::Apart => {
                for j in 0..JOINTS {
                    let p = self.pieces[j];
                    (self.at[j], self.turn[j]) = (p.at - p.turn * p.middle, p.turn);
                }
            }
            _ => {}
        }
    }

    fn flop(&mut self, open: &impl Fn(Vec3) -> bool, thuds: &mut Vec<Thud>) {
        let tall = self.frame.at[HEAD].y.max(0.4) / 1.6;
        let calm = 1.0 - 0.006 - 0.10 * smooth((self.age - 1.0) / 0.6);
        let fall = Vec3::NEG_Y * GRAVITY * self.small * STEP * STEP;
        let mut down = [0.0f32; POINTS];
        for p in 0..POINTS {
            if p < JOINTS && !self.own(p) {
                continue;
            }
            let pace = (self.at[p] - self.was[p]) * calm;
            self.was[p] = self.at[p];
            down[p] = -pace.y / STEP / self.small;
            self.at[p] += pace.clamp_length_max(14.0 * self.small * STEP) + fall;
        }
        // It has not all been told yet.
        if (0.65..1.15).contains(&self.age) {
            for (n, p) in [HAND[0], HAND[1], TOE[0], TOE[1]].into_iter().enumerate() {
                if hash3((self.age * 14.0) as i32, self.seed, n as i32) > 0.86 {
                    self.was[p].y -= 0.0035 * tall;
                }
            }
        }
        let give = smooth(self.age / KNEES_GIVE);
        for _ in 0..PULLS {
            for t in &self.ties {
                let way = self.at[t.b] - self.at[t.a];
                let far = way.length().max(1e-4);
                let want = far.clamp(t.least + (t.later - t.least) * give, t.most);
                let by = way / far * (far - want) * 0.5;
                self.at[t.a] += by;
                self.at[t.b] -= by;
            }
            self.hinges();
            for p in 0..POINTS {
                if p < JOINTS && !self.own(p) {
                    continue;
                }
                let low = self.ground + thick(p) * tall;
                if self.at[p].y < low {
                    self.at[p].y = low;
                }
            }
        }
        for p in 0..POINTS {
            if p < JOINTS && !self.own(p) {
                continue;
            }
            let low = self.ground + thick(p) * tall;
            if self.at[p].y <= low + 1e-4 {
                let hard = down[p];
                if hard > HARD && self.age > self.told + APART && (matches!(p, HIPS | CHEST | CROWN) || p == ARM[0] || p == ARM[1] || p == LEG[0] || p == LEG[1]) {
                    self.told = self.age;
                    thuds.push((self.at[p], hard));
                }
                let slide = (self.at[p] - self.was[p]) * Vec3::new(1.0, 0.0, 1.0);
                self.was[p] = self.at[p] - slide * (1.0 - RUB);
            }
            if !open(self.at[p]) {
                // A wall: no farther.
                let y = self.at[p].y;
                self.at[p] = self.was[p].with_y(y);
                self.was[p] = self.at[p];
            }
        }
    }

    /// Knees go forward and elbows back, on those who walk upright.
    fn hinges(&mut self) {
        if !self.frame.body.upright() {
            return;
        }
        let up = (self.at[CHEST] - self.at[HIPS]).normalize_or(Vec3::Y);
        for (limbs, ahead) in [(LEG, 1.0), (ARM, -1.0)] {
            let right = self.at[limbs[1]] - self.at[limbs[0]];
            // Ahead is where the face was: -Z, with X to the right.
            let front = up.cross(right).normalize_or(Vec3::NEG_Z) * ahead;
            for l in limbs {
                let off = (self.at[l + 1] - self.at[l].lerp(self.at[l + 2], 0.5)).dot(front);
                if off < 0.0 {
                    self.at[l + 1] -= front * off * 0.6;
                    self.at[l] += front * off * 0.2;
                    self.at[l + 2] += front * off * 0.2;
                }
            }
        }
    }

    /// Turns every joint so that its bone runs to where the next one is.
    fn point(&mut self) {
        let f = self.frame;
        let r = rest(&f);
        let wide = |p: &[Vec3], l: [usize; 2]| p[l[1]] - p[l[0]];
        let legs = if r[LEG[0]].distance(r[LEG[1]]) > SHORT { LEG } else { ARM };
        let (up, up0) = (self.at[CHEST] - self.at[HIPS], r[CHEST] - r[HIPS]);
        let low = frame_of(up, wide(&self.at, legs)) * frame_of(up0, wide(&r, legs)).inverse();
        let high = frame_of(up, wide(&self.at, ARM)) * frame_of(up0, wide(&r, ARM)).inverse();
        let mut bare = [Quat::IDENTITY; JOINTS];
        for j in 0..JOINTS {
            let up = parent(f.body, j);
            bare[j] = match j {
                HIPS => low,
                WAIST => low.slerp(high, 0.5),
                CHEST => high,
                _ => match runs_to(&f, j) {
                    Some(to) if self.own(j) || self.own(to.min(JOINTS - 1)) => {
                        let (was, is) = ((bare[up] * (r[to] - r[j])).normalize_or(Vec3::Y), (self.at[to] - self.at[j]).normalize_or(Vec3::Y));
                        Quat::from_rotation_arc(was, is) * bare[up]
                    }
                    _ => bare[up],
                },
            };
            self.turn[j] = (bare[j] * self.twist[j]).normalize();
            if j > 0 && !self.own(j) {
                self.at[j] = self.at[up] + self.turn[up] * (r[j] - r[up]);
                self.was[j] = self.at[j];
            }
        }
    }

    fn scatter(&mut self, open: &impl Fn(Vec3) -> bool, thuds: &mut Vec<Thud>) {
        for (j, p) in self.pieces.iter_mut().enumerate() {
            if self.age < p.holds {
                continue;
            }
            p.pace.y -= GRAVITY * self.small * STEP;
            let to = p.at + p.pace * STEP;
            if open(to) {
                p.at = to;
            } else {
                p.pace *= Vec3::new(-0.3, 1.0, -0.3);
                p.at.y = to.y;
            }
            p.turn = (Quat::from_scaled_axis(p.spin * STEP) * p.turn).normalize();
            // How hard it is to turn: as a stick of its length is.
            let heavy = p.middle.length_squared() / 3.0 + p.thick * p.thick * 0.4 + 1e-4;
            let mut hit = 0.0f32;
            for e in p.ends {
                let arm = p.turn * e;
                let deep = self.ground + p.thick - (p.at.y + arm.y);
                if deep <= 0.0 {
                    continue;
                }
                p.at.y += deep * 0.6;
                let arm = arm - Vec3::Y * p.thick;
                let there = p.pace + p.spin.cross(arm);
                if there.y < 0.0 {
                    let bounce = if there.y < -1.2 * self.small { 0.38 } else { 0.0 };
                    let lever = arm.cross(Vec3::Y);
                    let push = -(1.0 + bounce) * there.y / (1.0 + lever.length_squared() / heavy);
                    p.pace.y += push;
                    p.spin += lever * push / heavy;
                    // And the floor holds on to it.
                    let along = there.with_y(0.0);
                    let speed = along.length();
                    if speed > 1e-4 {
                        let way = -along / speed;
                        let lever = arm.cross(way);
                        let rub = (speed / (1.0 + lever.length_squared() / heavy)).min(push * 0.55);
                        p.pace += way * rub;
                        p.spin += lever * rub / heavy;
                    }
                    hit = hit.max(-there.y / self.small);
                }
                p.spin *= 0.985;
            }
            p.spin = p.spin.clamp_length_max(26.0);
            if self.age > 1.1 {
                p.spin *= 0.97;
                p.pace *= Vec3::new(0.97, 1.0, 0.97);
            }
            if hit > HARD && self.age > self.told + APART && matches!(j, HIPS | CHEST | HEAD | WAIST) {
                self.told = self.age;
                thuds.push((p.at.with_y(self.ground), hit));
            }
        }
    }

    /// Puts the joints where they are. `worn` from 0 to 1 is how much of it is no longer there: the
    /// ends of it go first. Where it is going just now is put into `edges`.
    pub fn put(&self, doll: &Puppet, worn: f32, edges: &mut Vec<Vec3>, mut put: impl FnMut(Entity, Transform)) {
        let f = &self.frame;
        let (mut at, mut size) = (self.at, [1.0f32; JOINTS]);
        if self.manner == Manner::Drawn {
            let k = (self.age / DRAWN_IN).clamp(0.0, 1.0);
            let heart = self.at[CHEST] + Vec3::Y * 0.25 * k;
            for j in 0..JOINTS {
                // The ends of it hold out longest, and go in with a turn.
                let far = (self.at[j].distance(self.at[CHEST]) * 0.5).min(0.5);
                let k = smooth((k * 1.5 - far).clamp(0.0, 1.0));
                let way = Quat::from_rotation_y(k * k * 3.4) * (self.at[j] - heart);
                at[j] = heart + way * Vec3::new(1.0 - k, 1.0 - k * k * k, 1.0 - k);
                size[j] = 1.0 - k * k;
                if (0.15..0.95).contains(&k) {
                    edges.push(at[j]);
                }
            }
        }
        if worn > 0.0 {
            for (j, size) in size.iter_mut().enumerate() {
                // Counted from the ends inward.
                let deep = match j {
                    HIPS | WAIST | CHEST => 0.55,
                    NECK | HEAD | JAW => 0.40,
                    HEM | TAIL => 0.35,
                    HEM2 | TAIL2 => 0.10,
                    _ => [0.36, 0.20, 0.0, 0.0][if j < LEG[0] { (j - ARM[0]) % 3 } else { (j - LEG[0]) % 4 }],
                } + self.chance(j) * 0.10;
                let k = smooth((worn - deep) / 0.35);
                *size *= 1.0 - k;
                if (0.02..0.98).contains(&k) {
                    edges.push(at[j]);
                }
            }
        }
        for j in 0..JOINTS {
            let own = size[j].max(0.002);
            let t = if j == 0 {
                Transform { translation: at[0], rotation: self.turn[0], scale: Vec3::splat(own) }
            } else {
                let up = parent(f.body, j);
                let (back, large) = (self.turn[up].inverse(), size[up].max(0.002));
                Transform { translation: back * (at[j] - at[up]) / large, rotation: back * self.turn[j], scale: Vec3::splat(own / large) }
            };
            put(doll.joints[j], t);
        }
    }
}

/// How thick it is about a point, on somebody of ordinary height, in metres.
fn thick(p: usize) -> f32 {
    match p {
        HIPS | WAIST | CHEST => 0.105,
        HEAD | CROWN | NECK => 0.075,
        _ if p == ARM[0] || p == ARM[1] || p == LEG[0] || p == LEG[1] => 0.065,
        _ => 0.040,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rig::{Limb, Rig};

    fn somebody() -> Puppet {
        let v = Vec3::new;
        let at = [Vec3::ZERO, v(0.0, 1.56, 0.0), v(-0.2, 1.42, 0.0), v(0.2, 1.42, 0.0), v(-0.1, 0.88, 0.0), v(0.1, 0.88, 0.0)];
        let rig = Rig { parts: at.map(|at| Limb { at, ..Limb::default() }), scale: 1.0 };
        Puppet::unseen(super::super::frame(Body::Man, &rig))
    }

    fn falls(manner: Manner, blow: Vec3) -> (Fallen, usize) {
        let mut it = Fallen::new(&somebody(), manner, Vec3::ZERO, blow, 0.0, 1.0, 3);
        let mut thuds = Vec::new();
        for _ in 0..75 {
            it.go(1.0 / 30.0, |_| true, &mut thuds);
            assert!(it.at.iter().all(|p| p.is_finite() && p.y > -0.12 && p.length() < 9.0), "{manner:?}: {:?}", it.at);
        }
        (it, thuds.len())
    }

    #[test]
    fn the_limp_lie_down_with_all_their_bones_and_are_heard() {
        for blow in [Vec3::Z * 4.0, Vec3::NEG_Z * 4.0, Vec3::X * 2.5, Vec3::ZERO] {
            let (it, thuds) = falls(Manner::Limp, blow);
            assert!(it.at[CHEST].y < 0.4 && it.at[HEAD].y < 0.5, "{blow}: still up at {}", it.at[CHEST]);
            assert!(thuds > 0, "{blow}: nothing was heard of it");
            for t in it.ties.iter().filter(|t| t.least == t.most) {
                let far = it.at[t.a].distance(it.at[t.b]);
                assert!((far - t.most).abs() < 0.05, "{} to {}: {far} and not {}", t.a, t.b, t.most);
            }
            // And lie still.
            let still = it.at.iter().zip(&it.was).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max) / STEP;
            assert!(still < 0.35, "{blow}: still going at {still} m/s");
        }
    }

    #[test]
    fn a_blow_throws_them_the_way_it_went() {
        assert!(falls(Manner::Limp, Vec3::Z * 5.0).0.at[HEAD].z > 0.5);
        assert!(falls(Manner::Limp, Vec3::NEG_Z * 5.0).0.at[HEAD].z < -0.5);
    }

    #[test]
    fn what_comes_apart_ends_in_pieces_on_the_floor() {
        let (it, _) = falls(Manner::Apart, Vec3::Z * 3.0);
        assert!(it.pieces.iter().all(|p| p.at.y < 0.35), "something hangs in the air");
        assert!(it.at[HEAD].distance(it.at[CHEST]) > 0.3 || it.at[LEG[0]].distance(it.at[HIPS]) > 0.3);
    }

    #[test]
    fn it_begins_where_it_stood_and_wears_away_whole() {
        for manner in [Manner::Limp, Manner::Apart, Manner::Drawn, Manner::Still] {
            let doll = somebody();
            let mut it = Fallen::new(&doll, manner, Vec3::ZERO, Vec3::ZERO, 0.0, 1.0, 3);
            it.go(0.0, |_| true, &mut Vec::new());
            let (spot, turn) = doll.stands();
            for j in 0..JOINTS {
                assert!(it.at[j].distance(spot[j]) < 1e-3 && it.turn[j].angle_between(turn[j]) < 1e-2, "{manner:?}: joint {j} jumps");
            }
            let mut all = Vec::new();
            it.put(&Puppet { joints: vec![Entity::PLACEHOLDER; JOINTS], ..doll }, 1.0, &mut Vec::new(), |_, t| all.push(t));
            assert!(all[0].scale.x < 0.01, "{manner:?}: some of it is left");
        }
    }
}
