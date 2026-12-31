//! The level editor without its looks: what is picked, what the pointer means, undo, and asking
//! the reference machines whether a level can be won.

use bevy::math::{Quat, Vec3, vec3};
use oz_brick::{level::{Ground, Place}, levels::custom::{Check, FAR, Kind, MOST, Piece, Plan, Win}};
use oz_core::history::History;
use std::sync::{Arc, atomic::Ordering};

/// The number of a level that is not one of the story's.
pub const OWN: usize = 1000;

/// What the editor's buttons do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Make {
    New,
    Open(usize),
    Play(usize),
    Erase(usize),
    Share(usize),
    Import,
    Save,
    /// Take a piece from the drawer; None puts it back.
    Take(Option<Kind>),
    Undo,
    Redo,
    Delete,
    Duplicate,
    /// Which of length, height and width, and how many steps.
    Size(usize, i32),
    Move(usize, i32),
    Turn(i32),
    Dial(i32),
    Ground(Ground),
    Colour(u32),
    Drop,
    Place(i32),
    Gravity(i32),
    Parts(i32),
    Time(i32),
    Check,
    Stop,
    Test,
    /// From the last checkpoint before what is picked, or before where one is looking.
    TestHere,
    Bench,
    /// Moves a piece and everything behind it.
    Push(i32),
    /// Puts another stretch of road in front of the flag.
    Extend,
    /// A whole new course of this size.
    Roll(usize),
    Hard(i32),
    /// Looks at the start (0), a checkpoint, or the flag (the last).
    Visit(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Grip {
    piece: usize,
    /// Where on the piece it was taken, and how high that was.
    from: Vec3,
    was: [f32; 3],
    moved: bool,
}

/// The game may be left for the shelf while the autopilots are still trying.
impl Drop for Maker {
    fn drop(&mut self) {
        self.halt();
    }
}

pub struct Maker {
    pub plan: Plan,
    pub picked: Option<usize>,
    /// The kind of piece in hand.
    pub hand: Option<Kind>,
    /// Where the piece in hand would go.
    pub ghost: Option<Piece>,
    pub hover: Option<usize>,
    /// Height that new pieces to drive on are given.
    pub level: f32,
    grip: Option<Grip>,
    /// Every level this one has been.
    pub past: History<Plan>,
    pub version: u64,
    pub check: Option<Arc<Check>>,
    pub report: Option<Vec<Win>>,
    /// How far the best of them came when nobody won.
    pub reach: f32,
    pub saved: bool,
    /// How hard made-up stretches are, 0 to 4.
    pub hard: u8,
    /// Where the camera should go.
    pub visit: Option<f32>,
    /// Where it looks.
    pub looking: f32,
    dice: u64,
}

impl Default for Maker {
    fn default() -> Self {
        Self { plan: Plan::default(), picked: None, hand: None, ghost: None, hover: None, level: 0.0, grip: None, past: History::new(Plan::default()), version: 1, check: None, report: None, reach: 0.0, saved: true, hard: 1, visit: None, looking: 0.0, dice: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_millis() as u64) }
    }
}

/// Distance along the ray to a box turned about the upright, if it is hit from outside.
fn strike(p: &Piece, from: Vec3, dir: Vec3) -> Option<f32> {
    let turn = if p.kind == Kind::Fan { Quat::IDENTITY } else { p.rot().inverse() };
    let (o, d) = (turn * (from - p.middle()), turn * dir);
    let (lo, hi) = p.reach();
    let (mut near, mut far) = (0.0_f32, f32::MAX);
    for i in 0..3 {
        if d[i].abs() < 1e-6 { if o[i] < lo[i] || o[i] > hi[i] { return None } else { continue } }
        let (a, b) = ((lo[i] - o[i]) / d[i], (hi[i] - o[i]) / d[i]);
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    (near <= far && near > 0.0).then_some(near)
}

fn on_plane(from: Vec3, dir: Vec3, y: f32) -> Option<Vec3> {
    let t = (y - from.y) / dir.y;
    (dir.y.abs() > 1e-4 && t > 0.0 && t < 2000.0).then(|| from + dir * t)
}

/// What was done from one level to the next, for the history.
pub fn told(was: Option<&Plan>, now: &Plan) -> String {
    let Some(was) = was else { return "The beginning".into() };
    let (a, b) = (&was.pieces, &now.pieces);
    if b.len() != a.len() {
        let (few, many, sign) = if b.len() > a.len() { (a, b, "+") } else { (b, a, "-") };
        let n = many.len() - few.len();
        return if n == 1 { let i = few.iter().zip(many).position(|(p, q)| p != q).unwrap_or(few.len()); format!("{sign} {}", many[i].kind.spec().name) } else { format!("{sign} {n} pieces") };
    }
    let other: Vec<(&Piece, &Piece)> = a.iter().zip(b).filter(|(p, q)| p != q).collect();
    match other[..] {
        [] => if was.name != now.name { format!("Named {}", now.name) } else { "Settings".into() },
        [(p, q)] => format!("{} {}", if p.kind != q.kind { "Swapped" } else if p.at != q.at { "Moved" } else if p.size != q.size { "Resized" } else { "Changed" }, q.kind.spec().name),
        _ => format!("Moved {} pieces", other.len()),
    }
}

impl Maker {
    pub fn open(&mut self, mut plan: Plan) {
        self.halt();
        plan.tidy();
        let mut fresh = Self::default();
        fresh.past = History::new(plan.clone());
        (fresh.plan, fresh.version, fresh.hard) = (plan, self.version + 1, self.hard);
        *self = fresh;
    }

    pub fn piece(&self) -> Option<&Piece> {
        self.plan.pieces.get(self.picked?)
    }

    pub fn can_undo(&self) -> bool { self.past.can_undo() }
    pub fn can_redo(&self) -> bool { self.past.can_redo() }

    fn note(&mut self) {
        self.past.begin(&self.plan);
        self.touched();
    }

    /// Whatever was known about the level is not true any more.
    fn touched(&mut self) {
        self.halt();
        (self.report, self.reach) = (None, 0.0);
        (self.plan.won, self.plan.winner, self.saved) = (false, None, false);
        self.version += 1;
    }

    pub fn change(&mut self, f: impl FnOnce(&mut Plan)) {
        self.note();
        f(&mut self.plan);
        self.plan.tidy();
    }

    /// Changes the picked piece.
    pub fn edit(&mut self, f: impl FnOnce(&mut Piece)) -> bool {
        let Some(i) = self.picked.filter(|i| *i < self.plan.pieces.len()) else { return false };
        let mut p = self.plan.pieces[i];
        f(&mut p);
        p.tidy();
        if p == self.plan.pieces[i] { return false }
        self.note();
        self.plan.pieces[i] = p;
        true
    }

    fn become_(&mut self, to: Option<Plan>) -> bool {
        let Some(p) = to else { return false };
        self.plan = p;
        let (won, winner) = (self.plan.won, self.plan.winner);
        self.touched();
        (self.plan.won, self.plan.winner) = (won, winner);
        self.picked = self.picked.filter(|i| *i < self.plan.pieces.len());
        (self.grip, self.ghost, self.hover) = (None, None, None);
        true
    }

    pub fn undo(&mut self) -> bool { let to = self.past.undo(&self.plan); self.become_(to) }
    pub fn redo(&mut self) -> bool { let to = self.past.redo(&self.plan); self.become_(to) }
    /// To a step of the history, on whatever branch.
    pub fn go_back_to(&mut self, step: u64) -> bool { let to = self.past.go(&self.plan, step); self.become_(to) }

    pub fn delete(&mut self) -> Result<(), &'static str> {
        let Some(i) = self.picked.filter(|i| *i < self.plan.pieces.len()) else { return Err("Click a piece first") };
        if self.plan.pieces[i].kind == Kind::Finish { return Err("Every level needs its flag") }
        self.note();
        self.plan.pieces.remove(i);
        // It may go while it is still being dragged.
        (self.picked, self.hover, self.grip) = (None, None, None);
        Ok(())
    }

    /// The piece under the pointer goes. With one in hand, that is put back instead.
    pub fn remove_here(&mut self) -> Result<(), &'static str> {
        if self.hand.is_some() { self.take(None); return Ok(()) }
        let Some(i) = self.hover else { self.cancel(); return Ok(()) };
        self.picked = Some(i);
        self.delete()
    }

    pub fn duplicate(&mut self) -> Result<(), &'static str> {
        let Some(p) = self.piece().copied() else { return Err("Click a piece first") };
        if p.kind == Kind::Finish { return Err("One flag is enough") }
        if self.plan.pieces.len() >= MOST { return Err("That is as many pieces as fit") }
        self.note();
        let mut q = p;
        q.at[0] += p.size[0].max(1.0);
        q.tidy();
        self.plan.pieces.push(q);
        self.picked = Some(self.plan.pieces.len() - 1);
        Ok(())
    }

    /// Lets go of what is in hand, or of what is picked. False if there was nothing.
    pub fn cancel(&mut self) -> bool {
        let had = self.hand.is_some() || self.picked.is_some();
        (self.hand, self.ghost, self.picked, self.grip) = (None, None, None, None);
        if had { self.version += 1 }
        had
    }

    pub fn take(&mut self, k: Option<Kind>) {
        (self.hand, self.ghost, self.picked) = (k, None, None);
        self.version += 1;
    }

    /// The nearest piece under the pointer and where it was hit.
    fn under(&self, from: Vec3, dir: Vec3) -> Option<(usize, Vec3)> {
        // Wind is mostly air: anything inside it goes first.
        let hits = |fans: bool| self.plan.pieces.iter().enumerate().filter(move |(_, p)| p.airy() == fans).filter_map(|(i, p)| Some((i, strike(p, from, dir)?))).min_by(|a, b| a.1.total_cmp(&b.1));
        hits(false).or_else(|| hits(true)).map(|(i, t)| (i, from + dir * t))
    }

    /// Sides on whole studs, against the end of a neighbour when there is one close by, and in
    /// the middle of the lane when nearly there.
    fn snap(&self, p: &mut Piece, but: Option<usize>) {
        let half = p.size[0] * 0.5;
        let mut left = (p.at[0] - half).round();
        if p.kind.spec().top || p.kind == Kind::Ramp {
            let mut best = 1.6;
            let ends = std::iter::once(0.0).chain(self.plan.pieces.iter().enumerate().filter(|(i, q)| Some(*i) != but && (q.kind.spec().top || q.kind == Kind::Ramp)).flat_map(|(_, q)| [q.at[0] - q.size[0] * 0.5, q.at[0] + q.size[0] * 0.5]));
            for e in ends {
                for to in [e, e - p.size[0]] {
                    let d = (p.at[0] - half - to).abs();
                    if d < best { (best, left) = (d, to) }
                }
            }
        }
        p.at[0] = left + half;
        p.at[2] = if p.at[2].abs() < 1.5 || p.size[2] > 24.0 { 0.0 } else { p.at[2].round() };
    }

    /// The pointer is here; `held` while the main button is down.
    pub fn point(&mut self, ray: Option<(Vec3, Vec3)>, held: bool) {
        let Some((from, dir)) = ray else {
            if self.ghost.take().is_some() || self.hover.take().is_some() { self.version += 1 }
            return;
        };
        if let Some(mut g) = self.grip {
            if !held { self.grip = None; return }
            let Some(at) = on_plane(from, dir, g.from.y) else { return };
            let mut p = self.plan.pieces[g.piece];
            let by = at - g.from;
            // A click with a shaky hand is not a drag.
            if !g.moved && by.length() < 0.7 { return }
            p.at = [g.was[0] + by.x, g.was[1], g.was[2] + by.z];
            self.snap(&mut p, Some(g.piece));
            p.tidy();
            if p != self.plan.pieces[g.piece] {
                if g.moved { self.touched() } else { self.note() }
                g.moved = true;
                self.plan.pieces[g.piece] = p;
            }
            self.grip = Some(g);
            return;
        }
        let under = self.under(from, dir);
        if let Some(k) = self.hand {
            let s = k.spec();
            // Things that stand go on top of what is there; ways to drive on keep their height.
            let at = if s.top { on_plane(from, dir, self.level) } else {
                let on = under.filter(|(i, _)| self.plan.pieces[*i].kind.spec().top).map(|(i, at)| vec3(at.x, self.plan.pieces[i].at[1], at.z));
                on.or_else(|| on_plane(from, dir, self.level))
            };
            let ghost = at.map(|at| {
                let mut p = Piece::new(k, at);
                p.tidy();
                self.snap(&mut p, None);
                p.tidy();
                p
            });
            if ghost != self.ghost { self.ghost = ghost; self.version += 1 }
            return;
        }
        let now = under.map(|u| u.0);
        if now != self.hover { self.hover = now; self.version += 1 }
    }

    /// The main button went down. `more` keeps the piece in hand after placing.
    pub fn press(&mut self, ray: Option<(Vec3, Vec3)>, more: bool) -> Result<bool, &'static str> {
        let Some((from, dir)) = ray else { return Ok(false) };
        if let Some(p) = self.ghost {
            if self.plan.pieces.len() >= MOST { return Err("That is as many pieces as fit") }
            self.note();
            if p.kind == Kind::Finish {
                // There is only ever one: it moves.
                self.plan.pieces[0] = Piece { size: self.plan.pieces[0].size, ..p };
                self.picked = Some(0);
            } else {
                self.plan.pieces.push(p);
                // The flag makes way for a new stretch of road in front of it.
                let end = p.at[0] + p.size[0] * 0.5;
                let flag = &mut self.plan.pieces[0];
                let half = flag.size[0] * 0.5;
                if (p.kind.spec().top || p.kind == Kind::Ramp) && p.at[0] < flag.at[0] + half && end > flag.at[0] - half && (p.at[1] - flag.at[1]).abs() < 12.0 { flag.at[0] = end + half }
                self.picked = Some(self.plan.pieces.len() - 1);
            }
            self.ghost = None;
            if !more { self.hand = None } else { self.picked = None }
            return Ok(true);
        }
        let hit = self.under(from, dir);
        self.picked = hit.map(|h| h.0);
        self.grip = hit.map(|(piece, from)| Grip { piece, from, was: self.plan.pieces[piece].at, moved: false });
        if let Some(p) = self.piece() && p.kind.spec().top { self.level = p.at[1] }
        self.version += 1;
        Ok(false)
    }

    pub fn holding(&self) -> bool {
        self.grip.is_some_and(|g| g.moved)
    }

    /// Moves the picked piece and all that comes after it along the course.
    pub fn push(&mut self, by: f32) -> bool {
        let Some(from) = self.piece().map(|p| p.at[0] - 0.01) else { return false };
        let last = self.plan.pieces.iter().map(|p| p.at[0]).fold(0.0, f32::max);
        if last + by > FAR { return false }
        self.change(|p| for q in p.pieces.iter_mut().filter(|q| q.at[0] >= from) { q.at[0] += by });
        true
    }

    fn roll(&mut self) -> u64 {
        self.dice = self.dice.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.dice >> 20
    }

    /// One more stretch before the flag; every third ends with a checkpoint.
    pub fn extend(&mut self) -> bool {
        let (seed, hard) = (self.roll(), self.hard as f32 / 4.0);
        let since = self.plan.pieces.iter().filter(|p| p.kind == Kind::Check).map(|p| p.at[0]).fold(0.0, f32::max);
        let mut plan = self.plan.clone();
        if !plan.extend(hard, seed, self.plan.pieces[0].at[0] - since > 130.0) { return false }
        self.change(|p| *p = plan);
        self.picked = None;
        self.visit = Some(self.plan.pieces[0].at[0] - 40.0);
        true
    }

    pub fn invent(&mut self, size: usize) {
        let (seed, hard, was) = (self.roll(), self.hard as f32 / 4.0, self.plan.clone());
        self.change(|p| *p = Plan { name: was.name, by: was.by, ..Plan::rolled(size, hard, was.place, seed) });
        (self.picked, self.hover, self.ghost, self.hand, self.grip) = (None, None, None, None, None);
        self.visit = Some(8.0);
    }

    /// Places worth going to: the start, every checkpoint, the flag.
    pub fn stops(&self) -> Vec<f32> {
        let mut all: Vec<f32> = self.plan.pieces.iter().filter(|p| p.kind == Kind::Check).map(|p| p.at[0]).collect();
        all.sort_by(f32::total_cmp);
        all.insert(0, 0.0);
        all.push(self.plan.pieces[0].at[0]);
        all
    }

    /// How many checkpoints are behind what is picked, or behind where the camera looks.
    pub fn behind(&self) -> usize {
        let x = self.piece().map_or(self.looking, |p| p.at[0]) + 1.0;
        self.plan.pieces.iter().filter(|p| p.kind == Kind::Check && p.at[0] <= x).count()
    }

    /// Down (or up) onto whatever is below the picked piece.
    pub fn drop(&mut self) -> bool {
        let Some(i) = self.picked else { return false };
        let me = self.plan.pieces[i];
        let below = self.plan.pieces.iter().enumerate().filter(|(k, q)| {
            let d = (q.middle() - me.middle()).abs();
            *k != i && q.kind.spec().top && d.x < q.size[0] * 0.5 && d.z < q.size[2] * 0.5
        }).map(|(_, q)| q.at[1]).chain((me.at[0] < 0.0).then_some(0.0)).fold(f32::MIN, f32::max);
        let y = if below == f32::MIN { 0.0 } else { below };
        self.edit(|p| p.at[1] = y)
    }

    /// The plan as it looks with the piece in hand put down.
    pub fn shown(&self) -> Plan {
        let mut p = self.plan.clone();
        if let Some(g) = self.ghost {
            if g.kind == Kind::Finish { p.pieces[0] = g } else { p.pieces.push(g) }
        }
        p
    }

    // ------------------------------------------------------------------ can it be won?

    pub fn ask(&mut self) {
        self.halt();
        (self.report, self.reach) = (None, 0.0);
        let check = Arc::new(Check::default());
        self.check = Some(check.clone());
        self.version += 1;
        let level = self.plan.level();
        std::thread::spawn(move || {
            let set = crate::scenery::around(&level, OWN as u32);
            check.run(&level, |sim| set.solidify(sim));
            // Everybody is back: this is how the editor knows.
            check.stop.store(true, Ordering::Release);
        });
    }

    pub fn halt(&mut self) {
        if let Some(c) = self.check.take() { c.stop.store(true, Ordering::Release); self.version += 1 }
    }

    /// Looks whether the machines are back.
    pub fn listen(&mut self) {
        let Some(c) = self.check.clone().filter(|c| c.stop.load(Ordering::Acquire)) else { return };
        self.check = None;
        let mut wins = c.won();
        wins.sort_by(|a, b| a.time.total_cmp(&b.time));
        self.reach = c.reach();
        if let Some(best) = wins.first() {
            self.plan.winner = Some(best.index);
            self.plan.won = true;
            // Stars that can be had, and are worth having.
            self.plan.par_parts = wins.iter().map(|w| w.parts).min().unwrap_or(20) + 2;
            self.plan.par_time = (best.time * 1.15).ceil();
            self.saved = false;
        }
        self.report = Some(wins);
        self.version += 1;
    }
}

pub fn next_place(p: Place, by: i32) -> Place {
    let i = Place::ALL.iter().position(|q| *q == p).unwrap_or(0) as i32;
    Place::ALL[(i + by).rem_euclid(Place::ALL.len() as i32) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOWN: Vec3 = Vec3::NEG_Y;

    fn over(x: f32, z: f32) -> Option<(Vec3, Vec3)> {
        Some((vec3(x, 50.0, z), DOWN))
    }

    /// The flag well out of the way.
    fn away() -> Maker {
        let mut m = Maker::default();
        m.plan.pieces[0].at[0] = 150.0;
        m
    }

    fn put(m: &mut Maker, k: Kind, x: f32, z: f32) {
        m.take(Some(k));
        m.point(over(x, z), false);
        m.press(over(x, z), false).unwrap();
        m.point(over(x, z), false);
    }

    #[test]
    fn placing_dragging_and_undoing() {
        let mut m = away();
        put(&mut m, Kind::Table, 13.0, 0.6);
        assert_eq!(m.plan.pieces.len(), 2);
        assert_eq!((m.plan.pieces[1].at, m.picked, m.hand), ([12.0, 0.0, 0.0], Some(1), None), "it closes up with the mat");
        m.press(over(5.0, 0.0), false).unwrap();
        m.point(over(5.3, 0.0), true);
        assert!(!m.holding(), "a wobble is not a drag");
        m.point(over(13.0, 0.0), true);
        m.point(over(18.0, 0.0), true);
        assert!(m.holding());
        m.point(over(18.0, 0.0), false);
        let there = m.plan.pieces[1].at[0];
        assert!((there - 25.0).abs() < 1.6, "{there}");
        assert!(m.undo());
        assert_eq!(m.plan.pieces[1].at[0], 12.0, "one drag is one step");
        assert!(m.redo() && m.undo() && m.undo());
        assert_eq!(m.plan.pieces.len(), 1);
        assert!(!m.undo());
    }

    #[test]
    fn small_things_stand_on_what_is_under_them() {
        let mut m = away();
        put(&mut m, Kind::Table, 12.0, 0.0);
        m.edit(|p| p.at[1] = 4.0);
        put(&mut m, Kind::Crate, 7.4, 5.0);
        assert_eq!(m.plan.pieces[2].at, [7.5, 4.0, 5.0]);
        m.edit(|p| p.at[1] = 9.0);
        assert!(m.drop());
        assert_eq!(m.plan.pieces[2].at[1], 4.0);
        // It is picked ahead of the table it stands on.
        m.press(over(7.4, 5.0), false).unwrap();
        assert_eq!(m.picked, Some(2));
    }

    #[test]
    fn the_flag_makes_way() {
        let mut m = Maker::default();
        put(&mut m, Kind::Table, 12.0, 0.0);
        assert_eq!(m.plan.pieces[0].at[0] - m.plan.pieces[0].size[0] * 0.5, 24.0);
        m.undo();
        assert_eq!(m.plan, Plan::default());
    }

    #[test]
    fn long_courses_are_easy_to_make() {
        let mut m = Maker::default();
        for _ in 0..12 { assert!(m.extend()) }
        assert!(m.plan.problem().is_none() && m.stops().len() >= 5, "{:?} {:?}", m.plan.problem(), m.stops());
        assert!(m.plan.pieces[0].at[0] > 300.0);
        // Room in the middle: what is before stays, what is after goes along.
        let at = |m: &Maker| m.plan.pieces.iter().map(|p| p.at[0]).collect::<Vec<_>>();
        m.picked = Some(m.plan.pieces.len() / 2);
        let (was, from) = (at(&m), m.piece().unwrap().at[0]);
        assert!(m.push(10.0));
        assert!(was.iter().zip(at(&m)).all(|(a, b)| (b - a - if *a >= from - 0.01 { 10.0 } else { 0.0 }).abs() < 0.01));
        assert!(m.undo() && at(&m) == was);
        (m.picked, m.looking) = (None, m.stops()[2] + 5.0);
        assert_eq!(m.behind(), 2);
        m.invent(3);
        assert!(m.plan.pieces[0].at[0] > 700.0 && m.plan.name == "My Level");
        assert!(m.undo() && at(&m) == was, "a surprise can be taken back");
    }

    #[test]
    fn the_flag_stays() {
        let mut m = away();
        put(&mut m, Kind::Finish, 90.0, 0.0);
        assert_eq!(m.plan.pieces.len(), 1);
        assert!((m.plan.pieces[0].at[0] - 90.0).abs() < 2.0);
        assert!(m.delete().is_err() && m.duplicate().is_err());
    }

    #[test]
    fn asking_finds_a_winner_and_sets_the_stars() {
        let mut m = Maker::default();
        m.ask();
        for _ in 0..600 {
            if m.report.is_some() { break }
            std::thread::sleep(std::time::Duration::from_millis(50));
            m.listen();
        }
        let r = m.report.clone().unwrap();
        assert!(!r.is_empty() && m.plan.won);
        assert!(r.iter().any(|w| w.parts <= m.plan.par_parts) && r[0].time <= m.plan.par_time);
        assert!(oz_brick::proven::all().get(m.plan.winner.unwrap()).is_some());
        // Any change and nobody knows any more.
        m.picked = Some(0);
        m.edit(|p| p.at[0] += 5.0);
        assert!(!m.plan.won && m.report.is_none() && m.plan.winner.is_none());
    }
}
