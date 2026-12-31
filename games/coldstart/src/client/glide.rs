//! What moves, drawn between two steps of the rules: the picture comes round at other times than the
//! rules do, and whatever is drawn where the last step left it shivers against all that is not.

use super::{STEP, ride::How, vehicles::Stands};
use crate::sim::{Game, game::{Pose, Who}, car::{Board, Car, Lies}, foe::Foe};
use bevy::prelude::*;
use oz_core::spring::Spring;
use std::collections::HashMap;

/// Metres in one step that are a leap, and are not drawn as a way.
const LEAPS: f32 = 3.5;

/// Where someone was at the last two steps.
#[derive(Clone, Copy, Default)]
pub struct Glide { before: Vec3, after: Vec3 }
impl Glide {
    pub fn to(&mut self, now: Vec3, steps: u32, between: f32) -> Vec3 {
        if steps > 0 {
            self.before = if steps == 1 { self.after } else { self.after.lerp(now, 1.0 - 1.0 / steps as f32) };
            self.after = now;
            if self.before.distance(now) > LEAPS { self.before = now }
        }
        self.before.lerp(self.after, between.clamp(0.0, 1.0))
    }
}

/// Radians somebody is thrown about for each metre a second, every second, and at most; how a body comes to
/// rest again; and how much of a bump goes into it.
const THROWS: f32 = 0.013;
const THROWN_MOST: f32 = 0.13;
const COMES_TO_REST: (f32, f32) = (70.0, 0.55);
const BUMPS: f32 = 0.05;
/// How fast it goes faster with the gas all down, and slower with the brake, in metres a second every second; what the
/// air takes; and how soon a foot is there.
const GAS_GIVES: f32 = 3.0;
const BRAKE_TAKES: f32 = 9.0;
const AIR_TAKES: f32 = 0.08;
const FOOT_QUICK: f32 = 9.0;
/// How soon a lid is up, and a gun.
const LIFTS: f32 = 6.0;
const RAISES: f32 = 9.0;
/// How much of the way to what somebody else says of themself one goes in a step.
const AGREES: f32 = 0.15;

/// What a car does to those in it, and what they do to it.
#[derive(Clone, Copy, Default)]
struct Feels { vel: Vec2, rise: f32, forward: Spring, right: Spring, gas: f32, brake: f32, steer: f32, spin: f32, panels: [f32; 4] }

/// Somebody in one: how far they are in, and how far they have a gun up.
#[derive(Clone, Copy, Default)]
struct Rider { seat: (u32, u8), board: Option<Board>, up: f32 }

/// How every car lies at the last two steps, where everybody else is, how those in it are, and how much of the
/// way between them it is now.
#[derive(Default)]
pub struct Rolling { cars: HashMap<u32, (Lies, Lies)>, feels: HashMap<u32, (Feels, Feels)>, riders: HashMap<Who, (Rider, Rider)>, foes: HashMap<u32, Glide>, k: f32 }

impl Feels {
    /// A step further, with what the car did in it.
    fn step(&mut self, c: &Car, lids: [bool; 4], dt: f32) {
        let (ahead, right) = { let a = crate::sim::body::flat(c.yaw); (a, Vec2::new(-a.y, a.x)) };
        let went = (c.vel - self.vel) / dt;
        let (on, aside) = (went.dot(ahead), went.dot(right));
        let bump = (c.rise - self.rise).clamp(-3.0, 3.0) * BUMPS;
        (self.vel, self.rise) = (c.vel, c.rise);
        let to = |a: f32| (-a * THROWS).clamp(-THROWN_MOST, THROWN_MOST);
        self.forward.update(to(on), COMES_TO_REST.0, COMES_TO_REST.1, dt);
        self.right.update(to(aside), COMES_TO_REST.0, COMES_TO_REST.1, dt);
        self.forward.velocity += bump;
        // Which pedal it is shows in what the car does, and so everybody sees the same foot.
        let pace = c.pace();
        let k = 1.0 - (-FOOT_QUICK * dt).exp();
        let driven = c.seats[0].is_some() && c.runs();
        let (gas, brake) = if !driven { (0.0, 0.0) } else { (((on + pace.abs() * AIR_TAKES) / GAS_GIVES).clamp(0.0, 1.0), ((-on * pace.signum() - 1.0) / BRAKE_TAKES).clamp(0.0, 1.0)) };
        self.gas += (gas - self.gas) * k;
        self.brake += (brake - self.brake) * k;
        self.steer += (c.steer - self.steer) * k.max(0.35);
        self.spin -= pace * dt / super::vehicles::wheels(c.kind).1;
        let k = 1.0 - (-LIFTS * dt).exp();
        for (p, open) in self.panels.iter_mut().zip(lids) { *p += (f32::from(u8::from(open)) - *p) * k; if !open && *p < 0.004 { *p = 0.0 } }
    }
}

impl Rider {
    /// A step further on their way. What they say themself comes a little late, and not every step.
    fn step(&mut self, c: &Car, p: &Pose, dt: f32) {
        self.board = match (self.board, p.board) {
            (Some(b), Some(t)) if b.way == t.way && b.out == t.out => { let mut b = Board { spot: t.spot, yaw: t.yaw, ..b }; b.goes(c.kind, dt); b.k += (t.k.clamp(0.0, 1.0) - b.k) * AGREES; Some(b) }
            // They have turned round on the way: from where they are seen.
            (Some(b), Some(t)) if b.way == t.way => Some(Board { k: b.k, ..t }),
            (_, Some(t)) => Some(t),
            // They sit by now; here that takes a moment longer.
            (Some(mut b), None) if !b.out => (!b.goes(c.kind, dt)).then_some(b),
            (_, None) => None,
        };
        self.up += (p.aim - self.up) * (1.0 - (-RAISES * dt).exp());
    }
}

impl Rolling {
    /// Looks at them all, after so many steps.
    pub fn look(&mut self, game: &Game, steps: u32, between: f32) {
        self.k = between.clamp(0.0, 1.0);
        if steps > 0 {
            self.foes.retain(|id, _| game.foes.iter().any(|f| f.id == *id));
            for f in &game.foes { self.foes.entry(f.id).or_insert(Glide { before: f.at, after: f.at }).to(f.at, steps, between); }
        }
        if steps == 0 { return }
        let all = |id: &u32| game.cars.iter().any(|c| c.id == *id);
        self.cars.retain(|id, _| all(id));
        self.feels.retain(|id, _| all(id));
        let dt = steps as f32 * STEP;
        let me = game.pose();
        let opens: Vec<_> = std::iter::once(me.opens).chain(game.mates.iter().map(|m| m.pose.opens)).flatten().collect();
        for c in &game.cars {
            let now = c.lies();
            let (before, after) = self.cars.entry(c.id).or_insert((now, now));
            // What others drive is as even as one's own by now: see [`crate::sim::far`].
            let to = now;
            *before = if steps == 1 { *after } else { after.toward(&to, 1.0 - 1.0 / steps as f32) };
            *after = to;
            if before.at.distance(now.at) > LEAPS { (*before, *after) = (now, now) }
            // What stands about with nobody in it and nothing open feels nothing.
            let lids = std::array::from_fn(|n| c.kind.panels().get(n).is_some_and(|p| opens.contains(&(c.id, p.part))));
            let f = self.feels.entry(c.id).or_insert_with(|| { let f = Feels { vel: c.vel, rise: c.rise, steer: c.steer, ..Feels::default() }; (f, f) });
            f.0 = f.1;
            f.1.step(c, lids, dt);
        }
        let people: Vec<(Who, &Pose)> = std::iter::once((game.me, &me)).chain(game.mates.iter().map(|m| (m.id, &m.pose))).collect();
        self.riders.retain(|w, _| people.iter().any(|(who, p)| who == w && p.seat.is_some()));
        for (who, p) in people {
            let Some(seat) = p.seat else { continue };
            let Some(c) = game.cars.iter().find(|c| c.id == seat.0) else { continue };
            let fresh = Rider { seat, board: p.board, up: 0.0 };
            let r = self.riders.entry(who).or_insert((fresh, fresh));
            if r.1.seat != seat { *r = (fresh, fresh); continue }
            r.0 = r.1;
            // One's own way is just as the rules have it.
            if who == game.me { r.1.board = p.board; r.1.up += (p.aim - r.1.up) * (1.0 - (-RAISES * dt).exp()) } else { r.1.step(c, p, dt) }
        }
    }

    /// How far somebody is on their way in or out, in this picture.
    pub fn board(&self, who: Who) -> Option<Board> {
        let (a, b) = self.riders.get(&who)?;
        match (a.board, b.board) {
            (Some(a), Some(b)) if a.way == b.way => Some(Board { k: a.k + (b.k - a.k) * self.k, ..b }),
            (Some(a), None) if !a.out => Some(Board { k: a.k + (1.0 - a.k) * self.k, ..a }),
            (_, b) => b,
        }
    }

    /// What somebody in it does and what is done to them; where they look is the world's.
    pub fn how(&self, c: &Car, who: Who, look: Vec2) -> How {
        let l = self.lies(c);
        let mix = |a: f32, b: f32| a + (b - a) * self.k;
        let (a, b) = self.feels.get(&c.id).copied().unwrap_or_default();
        let up = self.riders.get(&who).map_or(0.0, |(a, b)| mix(a.up, b.up));
        // Which way that is for somebody whom the car tips with it, uphill and in a bend.
        let to = l.turned().inverse() * crate::sim::body::look(look.x, look.y);
        How {
            steer: mix(a.steer, b.steer), gas: mix(a.gas, b.gas), brake: mix(a.brake, b.brake), sway: Vec2::new(mix(a.forward.value, b.forward.value), mix(a.right.value, b.right.value)),
            look: Vec2::new((-to.x).atan2(-to.z), to.y.clamp(-1.0, 1.0).asin()), raise: up, board: self.board(who), ..How::default()
        }
    }

    /// How everything that moves on one stands. A door is open for whoever goes through it, and for nobody else.
    pub fn stands(&self, c: &Car) -> Stands {
        let (a, b) = self.feels.get(&c.id).copied().unwrap_or_default();
        let mut s = Stands { how: self.how(c, Who::MAX, Vec2::ZERO), spin: a.spin + (b.spin - a.spin) * self.k, panels: std::array::from_fn(|n| a.panels[n] + (b.panels[n] - a.panels[n]) * self.k), ..Stands::default() };
        for who in self.riders.iter().filter(|(_, r)| r.1.seat.0 == c.id).map(|(w, _)| *w) {
            if let Some(b) = self.board(who) { for (n, d) in s.doors.iter_mut().enumerate() { *d = d.max(b.opens(c.kind, n as u8)) } }
        }
        s
    }

    /// Where one of them is in this picture.
    pub fn foe(&self, f: &Foe) -> Vec3 {
        self.foes.get(&f.id).map_or(f.at, |g| g.before.lerp(g.after, self.k))
    }

    /// How one lies in this picture.
    pub fn lies(&self, c: &Car) -> Lies {
        self.cars.get(&c.id).map_or_else(|| c.lies(), |(a, b)| a.toward(b, self.k))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_goes_evenly_is_seen_to_whatever_the_clock_says() {
        // A screen shows pictures at an even pace; the time measured between two of them is not even, and now and then
        // one is missed. All that moves goes by the same clock: one's own feet, foes, cars, and the eye with them.
        const PACE: f32 = 6.0;
        for screen in [60.0_f32, 75.0, 90.0, 120.0, 144.0, 165.0, 240.0] {
            let mut rng = oz_core::rng::Rng::new(screen as u64);
            let (mut even, mut glide) = (super::super::Even::default(), Glide::default());
            let (mut owed, mut at, mut last) = (0.0_f32, Vec3::ZERO, None::<f32>);
            let (mut worst, mut far, mut slip) = (0.0_f32, 0.0_f32, 0.0_f32);
            for n in 0..(20.0 * screen) as u32 {
                // As late as a busy machine is: a tenth of a picture, or a millisecond, either way.
                let off = rng.range(-1.0, 1.0) * (0.1 / screen).max(0.001);
                slip = off - slip;
                let dt = even.tick(1.0 / screen + slip);
                slip = off;
                owed += dt;
                let steps = (owed / crate::sim::game::STEP) as u32;
                owed -= steps as f32 * crate::sim::game::STEP;
                at.x += PACE * crate::sim::game::STEP * steps as f32;
                let seen = glide.to(at, steps, owed / crate::sim::game::STEP).x;
                if let Some(l) = last && n > screen as u32 {
                    // Against how far it goes in one picture.
                    worst = worst.max(((seen - l) / (PACE / screen) - 1.0).abs());
                    far += seen - l;
                }
                last = Some(seen);
            }
            println!("at {screen}: {:.1} % off at worst, {:.2} m/s", worst * 100.0, far / 19.0);
            assert!(worst < 0.05, "at {screen} pictures a second a step on the screen is {} % off", worst * 100.0);
            assert!((far / 19.0 - PACE).abs() < 0.05, "at {screen}: {} m/s", far / 19.0);
        }
    }

    #[test]
    fn a_car_is_drawn_evenly_whatever_the_screen_does() {
        let mut g = Game::open(crate::sim::game::WorldSave::default(), crate::sim::body::Life::new("X"));
        let mut c = Car::new(77, crate::sim::chunk::CarKind::Hatch, Vec3::ZERO, 0.0, 1.0);
        c.used = true;
        g.cars.push(c);
        let mut r = Rolling::default();
        // Pictures at 144 a second, rules at 60: as far from one picture to the next every time.
        let (mut owed, mut last, mut went) = (0.0_f32, None, Vec::new());
        for _ in 0..200 {
            owed += 60.0 / 144.0;
            let steps = owed as u32;
            owed -= steps as f32;
            if let Some(c) = g.cars.iter_mut().find(|c| c.id == 77) { c.at.x += 0.3 * steps as f32 }
            r.look(&g, steps, owed);
            let at = r.lies(g.cars.iter().find(|c| c.id == 77).unwrap()).at.x;
            if let Some(l) = last { went.push(at - l) }
            last = Some(at);
        }
        for w in &went[8..] { assert!((w - 0.125).abs() < 0.01, "{w}") }
    }

    /// Two who play the same: one gets in, looks round, is driven round a bend and gets out, and the other, who is
    /// told of it late and only now and then, sees the same body do the same with the same door.
    #[test]
    fn a_friend_sees_what_one_does_oneself() {
        use crate::{client::riders::shown, sim::{Input, chunk::{CarKind, Chunk}, game::{Ask, Mate}, world::Land}};
        /// Steps until a word is there, and between two of them.
        const LATE: usize = 5;
        const EVERY: usize = 3;
        let world = || { let mut g = Game::open(crate::sim::game::WorldSave::default(), crate::sim::body::Life::new("X")); for x in -9..=9 { for z in -9..=9 { let at = IVec2::new(x, z); let mut k = Chunk::new(at, Land::Farms, 1); k.sort(); g.places.made.insert(at, std::sync::Arc::new(k)); } } g.foes.clear(); g };
        for kind in CarKind::ALL { for seat in 0..kind.facts().seats.len() as u8 {
            let (mut mine, mut theirs) = (world(), world());
            let mut c = Car::new(77, kind, Vec3::new(20.0, 0.0, 20.0), 0.0, 1.0);
            (c.used, c.fuel, c.parts) = (true, 20.0, [1.0; 4]);
            mine.hero.at = c.out(kind.stands(seat, 1.0) * Vec3::new(1.2, 1.0, 1.0));
            (mine.cars, theirs.cars, theirs.me) = (vec![c.clone()], vec![c], 1);
            mine.settle(0, Ask::Sit { car: 77, seat });
            theirs.mates = vec![Mate { id: 0, name: "X".into(), paint: 1, level: 1, at: mine.hero.at, down: false, stories: false, back_to_back: false, since: 0.0, pose: mine.pose() }];
            let (mut a, mut b, mut told) = (Rolling::default(), Rolling::default(), std::collections::VecDeque::new());
            let (mut open, mut seen_open, mut saw) = (0.0_f32, 0.0_f32, 0);
            for n in 0..60 * 7 {
                if n == 60 * 4 { mine.leave_car() }
                mine.hero.yaw = 0.7 * (n as f32 * 0.01).sin();
                mine.drive_step(&Input { gas: f32::from(u8::from((120..180).contains(&n))), brake: f32::from(u8::from((180..230).contains(&n))), go: Vec2::new(if n < 230 { 0.8 } else { 0.0 }, 0.0), ..Input::default() }, STEP);
                told.push_back((mine.pose(), mine.cars[0].clone()));
                if told.len() > LATE { let (pose, car) = told.pop_front().unwrap(); if n % EVERY == 0 { theirs.posed(0, pose); theirs.cars[0] = car } }
                a.look(&mine, 1, 0.0);
                b.look(&theirs, 1, 0.0);
                let (x, y) = (a.stands(&mine.cars[0]).doors, b.stands(&theirs.cars[0]).doors);
                open = open.max(x[usize::from(seat)]);
                seen_open = seen_open.max(y[usize::from(seat)]);
                let (Some(_), Some(_)) = (mine.hero.seat, theirs.mates[0].pose.seat) else { continue };
                let look = |g: &Game, p: &crate::sim::game::Pose| { let _ = g; Vec2::new(p.yaw, p.pitch) };
                let (s, t) = (shown(&a, &mine.cars[0], 0, seat, look(&mine, &mine.pose()), None), shown(&b, &theirs.cars[0], 0, seat, look(&theirs, &theirs.mates[0].pose), None));
                // As the car sees them: where that is may be a little behind as well.
                let off = s.rides.eyes.distance(t.rides.eyes).max(s.rides.at.distance(t.rides.at));
                let still = mine.hero.board.is_none() && n > 90;
                assert!(off < if still { 0.10 } else { 0.55 }, "{kind:?} seat {seat}, step {n}: {off} m from what a friend sees, {:?} and {:?}", mine.hero.board, theirs.mates[0].pose.board);
                saw += 1;
            }
            assert!(saw > 200 && mine.hero.seat.is_none(), "{kind:?} seat {seat}: {saw}");
            let has_door = kind.doors()[usize::from(seat)].inside;
            assert_eq!((open > 0.95, seen_open > 0.9), (has_door, has_door), "{kind:?} seat {seat}: a door opens {open}, and to a friend {seen_open}");
        } }
    }

    #[test]
    fn a_long_drive_is_drawn_without_a_shiver() {
        use crate::sim::{Input, chunk::Chunk, game::Ask, world::Land};
        for (kind, screen) in [(crate::sim::chunk::CarKind::Hatch, 144.0), (crate::sim::chunk::CarKind::Bike, 144.0), (crate::sim::chunk::CarKind::Truck, 50.0)] {
            let mut g = Game::open(crate::sim::game::WorldSave::default(), crate::sim::body::Life::new("X"));
            for x in -14..=14 { for z in -14..=14 { let at = IVec2::new(x, z); let mut k = Chunk::new(at, Land::Farms, 1); k.sort(); g.places.made.insert(at, std::sync::Arc::new(k)); } }
            let mut c = Car::new(77, kind, Vec3::new(20.0, 0.0, 20.0), 0.0, 1.0);
            (c.used, c.fuel, c.parts) = (true, 20.0, [1.0; 4]);
            (g.cars, g.hero.at) = (vec![c], Vec3::new(21.0, 0.0, 20.0));
            g.foes.clear();
            g.settle(0, Ask::Sit { car: 77, seat: 0 });
            let (mut r, mut owed, mut last, mut went) = (Rolling::default(), 0.0_f32, None::<Lies>, None::<Vec3>);
            let (mut top, mut worst, mut turned) = (0.0_f32, 0.0_f32, 0.0_f32);
            for n in 0..(40.0 * screen) as u32 {
                owed += 60.0 / screen;
                let steps = owed as u32;
                owed -= steps as f32;
                let t = n as f32 / screen;
                let input = Input { gas: if t % 9.0 < 7.0 { 1.0 } else { 0.0 }, go: Vec2::new(if t % 5.0 > 3.6 { 1.0 } else if t % 5.0 < 0.8 { -0.6 } else { 0.0 }, 0.0), ..Input::default() };
                for _ in 0..steps { g.drive_step(&input, 1.0 / 60.0) }
                r.look(&g, steps, owed);
                let l = r.lies(&g.cars[0]);
                if let Some(was) = last {
                    let by = (l.at - was.at) * screen;
                    // How much faster or slower from one picture to the next, in metres a second.
                    if let Some(w) = went { worst = worst.max((by - w).length()) }
                    turned = turned.max((crate::sim::foe::turn(was.yaw, l.yaw) * screen).abs());
                    top = top.max(by.length());
                    went = Some(by);
                }
                last = Some(l);
            }
            println!("{kind:?} at {screen}: {top} m/s, {worst} m/s from one picture to the next, {turned} rad/s");
            assert!(top > 12.0 && worst < 0.9 && turned < 3.0, "{kind:?}: {top} {worst} {turned}");
        }
    }
}
