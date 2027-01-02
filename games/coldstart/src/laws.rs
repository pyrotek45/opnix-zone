//! The laws of the world: what must hold in every step of every game, whatever anybody does. No test has to
//! think of a mistake beforehand to find it: a [`Watch`] looks on while somebody plays, a hand at random, a
//! player made of code or a person, and says which law was broken, where and since when.
//!
//! Add a law here whenever somebody tells of something that must never be. `tests/laws.rs` then plays for
//! hours against all of them; with `COLDSTART_LAWS=1` the game itself writes them to its log.

use crate::data::foes::How;
use crate::sim::{Game, body::{TALL, WIDE}, car::Car, foe::{Foe, Mood}, game::{EMOTES_FROM, Pose, Who}};
use glam::{Quat, Vec3};
use std::collections::{BTreeMap, VecDeque};

/// What must hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Law {
    /// The dead lie on something.
    TheDeadLieDown,
    /// Whoever cannot fly stands on something.
    NobodyHangsInTheAir,
    /// Nobody is in a wall, or under the ground.
    NobodyIsInAWall,
    /// Two bodies are not in one place.
    NobodyIsInsideAnother,
    /// Whoever does not sit in a car is not in it.
    NobodyIsInsideACar,
    /// One seat, one body; and both the car and whoever sits in it know.
    ASeatIsForOne,
    /// From one step to the next somebody one can see goes as far as they can, and no further.
    NobodyJumps,
    /// Nobody goes after somebody for good without being asked.
    NobodyFollowsForEver,
    /// A place is a place: no number is broken.
    NumbersAreNumbers,
    /// What two machines show of the same thing is the same.
    EverybodySeesTheSame,
    /// What a machine shows of the others is, thing for thing, how it was there in the one moment it shows.
    ItIsOneMoment,
    /// Whoever gets somebody up, or is got up, is seen to be by everybody.
    HelpIsShared,
}

/// How long it may be so before it is a fault, in seconds: a moment is a stumble.
fn patience(law: Law) -> f32 {
    match law {
        Law::TheDeadLieDown => 2.0,
        Law::NobodyHangsInTheAir => 2.0,
        Law::NobodyIsInAWall => 1.0,
        Law::NobodyIsInsideAnother => 1.5,
        Law::NobodyIsInsideACar => 0.5,
        Law::ASeatIsForOne => 1.0,
        Law::NobodyFollowsForEver => 150.0,
        Law::EverybodySeesTheSame => 1.5,
        Law::ItIsOneMoment | Law::HelpIsShared => 0.5,
        Law::NobodyJumps | Law::NumbersAreNumbers => 0.0,
    }
}

/// One law, broken.
#[derive(Clone, Debug)]
pub struct Broken { pub law: Law, pub at: Vec3, pub step: u64, pub what: String }

/// Metres something may be over what it stands on.
const OFF_THE_GROUND: f32 = 0.45;
/// How much of its width and height has to be in something before it counts as in it.
const CORE: f32 = 0.45;
/// Metres from somebody who plays within which anything counts: beyond nobody looks.
const LOOKED_AT: f32 = 60.0;
/// Metres one step may take anybody, and those who sit in a car.
const A_STEP: f32 = 1.2;
/// Metres to whoever plays within which one goes after them.
const AT_ONES_HEELS: f32 = 14.0;
/// Metres two machines may differ by, and seconds of way on top of it: that long a word is under way.
const DIFFER: f32 = 1.2;
const UNDER_WAY: f32 = 0.45;
/// How much faster than it runs one may be that catches up with a friend, or is pushed.
const HURRIES: f32 = 1.6;
/// How high somebody is who lies there.
const LIES_TALL: f32 = 0.6;
/// Metres within which what two machines show is held against each other.
const COMPARED: f32 = 45.0;

/// Metres and turn by which what is shown may be off from the very moment it shows: what lies between two tellings
/// is drawn as a straight line. What is on wheels is faster.
const BETWEEN: f32 = 0.35;
const BETWEEN_WHEELS: f32 = 0.7;
/// Metres somebody who rides may be drawn from their seat.
const IN_THE_SEAT: f32 = 0.1;
const BETWEEN_TURNS: f32 = 0.5;
/// Steps by which a word may lie before or after what it belongs to: they are told of every third.
const SLACK: f64 = 4.0;
/// Metres at once by which somebody has gone elsewhere, and the seconds a word takes there and back with what is there.
const ARRIVES: f32 = 8.0;
const ARRIVED: f32 = 1.0;
/// Steps that are remembered: longer than any word is under way.
const REMEMBERED: usize = 400;

/// What there is to see on one machine in one step.
#[derive(Clone, Debug)]
pub struct Moment {
    step: u64,
    clock: f64,
    people: BTreeMap<Who, Pose>,
    foes: BTreeMap<u32, (Vec3, Mood, bool)>,
    /// Where they are, which way, whether their lamps burn, and who drives.
    cars: BTreeMap<u32, (Vec3, f32, bool, Option<Who>)>,
    helps: Vec<(Who, Who, f32)>,
}
impl Moment {
    pub fn of(g: &Game) -> Self {
        Self {
            step: g.steps,
            clock: g.clock,
            people: std::iter::once((g.me, Pose { at: g.hero.at, ..g.pose() })).chain(g.mates.iter().map(|m| (m.id, Pose { at: m.at, ..m.pose }))).collect(),
            foes: g.foes.iter().map(|f| (f.id, (f.at, f.mood, f.spurred > 0.0))).collect(),
            cars: g.cars.iter().map(|c| (c.id, (c.at, c.yaw, c.lamps, c.seats[0]))).collect(),
            helps: g.helps.iter().map(|h| (h.by, h.who, h.k)).collect(),
        }
    }
}

/// What one machine showed, step by step.
#[derive(Default)]
pub struct Past(VecDeque<Moment>);
impl Past {
    /// To be called after every step.
    pub fn goes_on(&mut self, g: &Game) {
        if self.0.len() >= REMEMBERED { self.0.pop_front(); }
        self.0.push_back(Moment::of(g));
    }
    fn round(&self, shown: f64) -> impl Iterator<Item = &Moment> + Clone {
        self.0.iter().filter(move |m| (m.step as f64 - shown).abs() <= SLACK)
    }
}

/// Whoever looks on.
#[derive(Default)]
pub struct Watch {
    /// Since how many seconds something is so, and whether it was so in the look just now.
    since: BTreeMap<(Law, u64), (f32, bool)>,
    /// Told once and not again.
    told: std::collections::BTreeSet<(Law, u64)>,
    last: BTreeMap<u32, Vec3>,
    /// Where the guest was in the last look, and how many seconds they have been about there.
    been: (Vec3, f32),
    pub broken: Vec<Broken>,
}

fn pair(a: u32, b: u32) -> u64 { u64::from(a.min(b)) << 32 | u64::from(a.max(b)) }

/// How far two are turned from each other, in radians.
fn turned(a: f32, b: f32) -> f32 {
    ((a - b + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI).abs()
}

/// Whether a body at that place has its middle in the car, in the car's own measures.
fn in_car(c: &Car, at: Vec3, tall: f32) -> bool {
    let to = Quat::from_rotation_y(-c.yaw) * (at - c.at);
    let h = c.half() - Vec3::splat(0.12);
    to.x.abs() < h.x && to.z.abs() < h.z && to.y + tall * 0.8 > 0.0 && to.y < h.y
}

fn says(f: &Foe) -> String { format!("{} {:?} (no {}, {:?}, {:?})", f.name.as_deref().unwrap_or("A"), f.kind, f.id, f.mood, f.side) }

impl Watch {
    fn is(&mut self, law: Law, who: u64, at: Vec3, step: u64, dt: f32, what: impl FnOnce() -> String) {
        let e = self.since.entry((law, who)).or_insert((0.0, false));
        e.1 = true;
        e.0 += dt;
        if e.0 >= patience(law) && self.told.insert((law, who)) { self.broken.push(Broken { law, at, step, what: what() }) }
    }
    /// What was not so in this look is over.
    fn forget(&mut self, mine: impl Fn(Law) -> bool) {
        self.since.retain(|(law, _), e| !mine(*law) || std::mem::take(&mut e.1));
    }

    /// Looks at the world of one machine. To be called after every so many seconds.
    pub fn looks(&mut self, g: &Game, dt: f32) {
        let step = g.steps;
        let near = |p: Vec3| g.everybody().any(|e| e.distance(p) < LOOKED_AT);
        let there = |p: Vec3| g.places.at(p).is_some();
        let h = &g.hero;
        if !h.at.is_finite() || !h.vel.is_finite() || !h.life.health.is_finite() { self.is(Law::NumbersAreNumbers, 0, h.at, step, dt, || "THE HERO".into()) }
        if h.seat.is_none() && there(h.at) {
            // Whoever sits on a bench is where the bench is.
            // Whoever crouches or lies down fits under what others do not.
            let tall = if h.resting || h.down.is_some() { LIES_TALL } else { h.tall() };
            let wall = if h.sits() { None } else { g.places.blocked(h.at + Vec3::Y * tall * 0.3, WIDE * CORE, tall * CORE) };
            if wall.is_some() || h.at.y < g.places.ground(h.at.x, h.at.z) - 0.6 { self.is(Law::NobodyIsInAWall, 0, h.at, step, dt, || format!("THE HERO, IN {wall:?}, DOWN {:?}, RESTS {}, ON THE GROUND {}", h.down.is_some(), h.resting, h.on_ground)) }
            for c in &g.cars { if in_car(c, h.at, TALL * 0.6) { self.is(Law::NobodyIsInsideACar, u64::from(c.id), h.at, step, dt, || format!("THE HERO {}, IN A {:?} WITH {:?} AT {:.1} M/S, DOWN {:?}", g.me, c.kind, c.seats, c.vel.length(), h.down)) } }
        }
        if g.keeps {
            for c in &g.cars {
                for (n, who) in c.seats.iter().enumerate() {
                    let Some(who) = *who else { continue };
                    let sits = if who == g.me { h.seat } else { g.mates.iter().find(|m| m.id == who).and_then(|m| m.pose.seat) };
                    if sits != Some((c.id, n as u8)) || c.seats.iter().filter(|s| **s == Some(who)).count() > 1 { self.is(Law::ASeatIsForOne, u64::from(c.id) << 8 | n as u64, c.at, step, dt, || format!("SEAT {n} OF A {:?} HAS {who}, WHO SITS IN {sits:?}", c.kind)) }
                }
            }
        }
        for m in g.mates.iter().filter(|m| m.pose.seat.is_some()) {
            if m.pose.seat == h.seat { self.is(Law::ASeatIsForOne, 1 << 40 | u64::from(m.id), m.at, step, dt, || format!("{} SITS ON THE HERO", m.name)) }
        }
        // Those who play, too. Whoever is down can be stepped over, and whoever sits or sleeps shares a bench or a bed.
        let me = (h.seat.is_none() && h.down.is_none() && !h.resting && !h.sits() && g.fiddle.is_none() && g.helper(g.me).is_none()).then_some((g.me, h.at));
        let up: Vec<(u8, Vec3)> = g.mates.iter().filter(|m| m.pose.seat.is_none() && !m.down && !m.pose.resting && m.pose.doing < EMOTES_FROM && g.helper(m.id).is_none()).map(|m| (m.id, m.at)).chain(me).collect();
        for (n, a) in up.iter().enumerate() { for b in &up[n + 1..] {
            if a.1.with_y(0.0).distance(b.1.with_y(0.0)) < WIDE * 2.0 * CORE && (a.1.y - b.1.y).abs() < TALL * CORE { self.is(Law::NobodyIsInsideAnother, 1 << 41 | u64::from(a.0) << 8 | u64::from(b.0), a.1, step, dt, || format!("PLAYERS {} AND {} ARE IN ONE PLACE, {:.2} AND {:.2}, SEEN BY {}, WHO IS AT {:?}, THEY DO {:?}", a.0, b.0, a.1, b.1, g.me, h.now, g.mates.iter().map(|m| (m.id, m.pose.doing, m.pose.vel)).collect::<Vec<_>>())) }
        } }
        for (n, f) in g.foes.iter().enumerate() {
            if !f.at.is_finite() || !f.health.is_finite() { self.is(Law::NumbersAreNumbers, u64::from(f.id), h.at, step, dt, || says(f)); continue }
            // Whoever sits in a car is where the car is.
            if !near(f.at) || !there(f.at) || f.rides.is_some() { continue }
            let facts = f.kind.facts();
            let id = u64::from(f.id);
            let stands = g.places.support(f.at, facts.wide * 0.8, 0.5);
            let drawn = f.at.y + if f.alive() { 0.0 } else { f.lift() };
            if !f.alive() {
                if drawn - stands > OFF_THE_GROUND { self.is(Law::TheDeadLieDown, id, f.at, step, dt, || format!("{} LIES {:.1} M UP", says(f), drawn - stands)) }
                continue;
            }
            if f.kind.aloft() == 0.0 && f.at.y - stands > OFF_THE_GROUND && !g.cars.iter().any(|c| c.at.distance(f.at) < 5.0) { self.is(Law::NobodyHangsInTheAir, id, f.at, step, dt, || format!("{} IS {:.1} M UP", says(f), f.at.y - stands)) }
            // The large ones step over things.
            let wall = if facts.wide < 0.8 && f.age > 3.0 { g.places.blocked(f.at + Vec3::Y * facts.tall * 0.35, facts.wide * CORE, facts.tall * 0.3) } else { None };
            if wall.is_some() { self.is(Law::NobodyIsInAWall, id, f.at, step, dt, || format!("{}, IN {wall:?}", says(f))) }
            // Between the three legs of one there is room for all the others.
            for o in g.foes[n + 1..].iter().filter(|o| o.alive() && o.rides.is_none() && o.kind.strides() == f.kind.strides()) {
                let of = o.kind.facts();
                let apart = f.at.with_y(0.0).distance(o.at.with_y(0.0));
                if apart < (facts.wide + of.wide) * CORE && f.at.y + f.lift() < o.at.y + o.lift() + of.tall && o.at.y + o.lift() < f.at.y + f.lift() + facts.tall { self.is(Law::NobodyIsInsideAnother, pair(f.id, o.id), f.at, step, dt, || format!("{} AND {}, {apart:.2} M APART", says(f), says(o))) }
            }
            if facts.wide < 0.8 { for c in &g.cars { if in_car(c, f.at, facts.tall) && f.kind.aloft() == 0.0 { self.is(Law::NobodyIsInsideACar, pair(f.id, c.id) | 1 << 63, f.at, step, dt, || format!("{} IN A {:?} WITH {:?} AT {:.1} M/S, {:.2} FROM ITS MIDDLE, SEEN BY {}, COMES {:?} FOR {:.1} S", says(f), c.kind, c.seats, c.vel.length(), f.at - c.at, g.me, f.comes, f.age)) } } }
            if !f.wild() && f.at.distance(h.at) < AT_ONES_HEELS && f.quest.is_none() && h.vel.length() > 1.0 { self.is(Law::NobodyFollowsForEver, id, f.at, step, dt, || says(f)) }
            else if let Some(e) = self.since.get_mut(&(Law::NobodyFollowsForEver, id)) { e.1 = f.at.distance(h.at) < AT_ONES_HEELS * 2.0 }
            if let Some(last) = self.last.get(&f.id) {
                let by = last.distance(f.at);
                let may = A_STEP + (facts.run * 4.0 + 24.0) * dt;
                // Some can be elsewhere all at once: that is what is bad about them.
                let blinks = facts.attacks.iter().any(|a| matches!(a.how, How::Blink(_)));
                if by > may && !blinks && f.at.distance(h.at) < LOOKED_AT * 0.7 && f.age > 1.0 { self.is(Law::NobodyJumps, id, f.at, step, dt, || format!("{} WENT {by:.1} M AT ONCE", says(f))) }
            }
        }
        self.last = g.foes.iter().map(|f| (f.id, f.at)).collect();
        self.forget(|l| !matches!(l, Law::EverybodySeesTheSame | Law::ItIsOneMoment | Law::HelpIsShared));
    }

    /// Holds what a guest shows against what the keeper of the world showed in the very step the guest shows, and
    /// what the keeper shows of the guest against what that one did. No lag is an excuse here.
    pub fn moments(&mut self, keeper: (&Game, &Past), guest: (&Game, &Past), dt: f32) {
        const ONE: Law = Law::ItIsOneMoment;
        let ((k, kept), (g, own)) = (keeper, guest);
        let (me, step, name) = (g.hero.at, k.steps, &g.hero.life.name);
        let tag = |kind: u64, id: u64| kind << 56 | u64::from(g.me) << 48 | id;
        let near = |a: Vec3, b: Vec3, by: f32| a.distance(b) < by;
        self.been = (me, if self.been.0.distance(me) > ARRIVES { 0.0 } else { self.been.1 + dt });
        let settled = self.been.1 > ARRIVED;
        let same = |a: &Pose, b: &Pose| near(a.at, b.at, if a.seat.is_some() { BETWEEN_WHEELS } else { BETWEEN }) && (a.seat.is_some() || a.yaw.is_nan() || turned(a.yaw, b.yaw) < BETWEEN_TURNS)
            && (a.doing, a.seat, a.down.is_some(), a.resting, a.crouch, a.lamp, a.gun.is_some(), a.blade.is_some()) == (b.doing, b.seat, b.down.is_some(), b.resting, b.crouch, b.lamp, b.gun.is_some(), b.blade.is_some());
        // Whoever whirls round faster than can be told is somewhere between two ways of looking.
        let whirls = |then: &mut dyn Iterator<Item = &Moment>, id: Who| { let yaws: Vec<f32> = then.filter_map(|t| t.people.get(&id)).map(|p| p.yaw).collect(); yaws.iter().any(|y| turned(*y, yaws[0]) > BETWEEN_TURNS) };
        let apart = |a: &Pose, b: Option<&Pose>| b.map_or("NOT THERE THEN".into(), |b| format!("{:.2} M OFF, DOES {} NOT {}, SITS {:?} NOT {:?}, LIES {} NOT {}, TURNED {:.2}, CROUCHES {} NOT {}, LAMP {} NOT {}, GUN {} NOT {}", a.at.distance(b.at), a.doing, b.doing, a.seat, b.seat, a.down.is_some(), b.down.is_some(), turned(a.yaw, b.yaw), a.crouch, b.crouch, a.lamp, b.lamp, a.gun.is_some(), b.gun.is_some()));
        if let Some(shown) = g.lines.shown() {
            let then = kept.round(shown);
            let last = then.clone().last();
            let wheel = g.hero.seat.filter(|s| s.1 == 0).map(|s| s.0);
            if last.is_some() {
                if !then.clone().any(|m| (m.clock - g.clock).abs() < 0.3) { self.is(ONE, tag(30, 0), me, step, dt, || format!("{name}: THE CLOCK IS OF ANOTHER MOMENT")) }
                for m in &g.mates {
                    let p = Pose { at: m.at, ..m.pose };
                    // Whoever rides is in that seat of the car as it is shown here, and nowhere else; the car is held against its own moment below.
                    let sits = m.pose.seat.and_then(|(id, n)| g.cars.iter().find(|c| c.id == id).map(|c| c.rides_at(n, m.pose.board)));
                    let p = if whirls(&mut then.clone(), m.id) { Pose { yaw: f32::NAN, ..p } } else { p };
                    let same = |p: &Pose, o: &Pose| match sits { Some(at) => near(p.at, at, IN_THE_SEAT) && same(&Pose { at: o.at, ..*p }, o), None => same(p, o) };
                    if wheel.is_some() && m.pose.seat.map(|s| s.0) == wheel { continue }
                    if !then.clone().any(|t| t.people.get(&m.id).is_some_and(|o| same(&p, o))) { self.is(ONE, tag(31, u64::from(m.id)), m.at, step, dt, || format!("{name} SEES {} {}", m.name, apart(&p, last.and_then(|t| t.people.get(&m.id))))) }
                }
                // Whoever would be in the car one drives, which is a moment ahead of all else, stands beside it.
                let mine = g.my_car().filter(|c| Some(c.id) == wheel).map(|c| (c.at, c.half().length() + 1.0));
                for f in g.foes.iter().filter(|f| f.at.distance(me) < COMPARED && mine.is_none_or(|m| m.0.distance(f.at) > m.1)) {
                    if !then.clone().any(|t| t.foes.get(&f.id).is_some_and(|o| near(o.0, f.at, BETWEEN) && (o.1, o.2) == (f.mood, f.spurred > 0.0))) { self.is(ONE, tag(32, u64::from(f.id)), f.at, step, dt, || format!("{name} SEES {}, WHO WAS {:?}", says(f), last.and_then(|t| t.foes.get(&f.id)))) }
                }
                // Whoever was there all that while and is not shown at all.
                for (id, o) in last.iter().flat_map(|t| &t.foes).filter(|(_, o)| o.1 != Mood::Dead && o.0.distance(me) < COMPARED) {
                    if settled && !g.foes.iter().any(|f| f.id == *id) && then.clone().all(|t| t.foes.contains_key(id)) { self.is(ONE, tag(36, u64::from(*id)), o.0, step, dt, || format!("{name} DOES NOT SEE NO {id}, WHO WAS {o:?}")) }
                }
                for c in g.cars.iter().filter(|c| c.used && Some(c.id) != wheel && !g.lines.settles(c.id) && c.at.distance(me) < COMPARED) {
                    if !then.clone().any(|t| t.cars.get(&c.id).is_some_and(|o| near(o.0, c.at, BETWEEN_WHEELS) && turned(o.1, c.yaw) < BETWEEN_TURNS && o.2 == c.lamps)) { self.is(ONE, tag(33, u64::from(c.id)), c.at, step, dt, || format!("{name} SEES A {:?} AT {:.1}, IT WAS {:?}", c.kind, c.at, last.and_then(|t| t.cars.get(&c.id)))) }
                }
                let helps: Vec<_> = g.helps.iter().map(|h| (h.by, h.who, h.k)).collect();
                if !then.clone().any(|t| t.helps.len() == helps.len() && t.helps.iter().zip(&helps).all(|(a, b)| (a.0, a.1) == (b.0, b.1) && (a.2 - b.2).abs() < 0.12)) { self.is(Law::HelpIsShared, tag(34, 0), me, step, dt, || format!("{name} SEES {helps:?}, IT WAS {:?}", last.map(|t| &t.helps))) }
            }
        }
        // And the other way round.
        if let (Some(shown), Some(m)) = (k.lines.shown_of(g.me), k.mates.iter().find(|m| m.id == g.me)) {
            let p = Pose { at: m.at, ..m.pose };
            let then = own.round(shown);
            let p = if whirls(&mut then.clone(), g.me) { Pose { yaw: f32::NAN, ..p } } else { p };
            // In their seat of the car as the keeper has it: that their own machine has the car a little further back is no fault.
            let sits = p.seat.and_then(|(id, n)| k.cars.iter().find(|c| c.id == id).map(|c| c.rides_at(n, p.board)));
            let wheel = k.hero.seat.filter(|s| s.1 == 0).map(|s| s.0);
            if then.clone().next().is_some() && (wheel.is_none() || m.pose.seat.map(|s| s.0) != wheel) && !then.clone().any(|t| t.people.get(&g.me).is_some_and(|o| same(&p, o) || p.seat.is_some() && o.seat == p.seat && sits.is_none_or(|at| near(p.at, at, IN_THE_SEAT)))) { self.is(ONE, tag(35, 0), m.at, step, dt, || format!("THE KEEPER SEES {name} {}", apart(&p, then.clone().last().and_then(|t| t.people.get(&g.me))))) }
        }
        let who = g.me;
        self.since.retain(|(law, id), e| !matches!(law, Law::ItIsOneMoment | Law::HelpIsShared) || (*id >> 48 & 0xff) != u64::from(who) || std::mem::take(&mut e.1));
    }

    /// Holds what one machine shows against what the one that keeps the world has.
    pub fn compares(&mut self, keeper: &Game, guest: &Game, dt: f32) {
        const SAME: Law = Law::EverybodySeesTheSame;
        let (me, step) = (guest.hero.at, keeper.steps);
        let tag = |kind: u64, id: u64| kind << 56 | u64::from(guest.me) << 48 | id;
        let name = &guest.hero.life.name;
        let off = (keeper.clock - guest.clock).abs();
        if off > 1.0 { self.is(SAME, tag(1, 0), me, step, dt, || format!("{name}: THE CLOCK IS {off:.1} S OFF")) }
        let far = |a: Vec3, b: Vec3, pace: f32| a.distance(b) > DIFFER + pace * UNDER_WAY;
        // Who is there, and what they are doing.
        for m in &guest.mates {
            let (at, vel, seat, down, resting, hand) = if m.id == keeper.me {
                let h = &keeper.hero;
                (h.at, h.vel, h.seat, h.down.is_some(), h.resting, h.gun().is_some())
            } else if let Some(k) = keeper.mates.iter().find(|k| k.id == m.id) {
                (k.at, k.pose.vel, k.pose.seat, k.pose.down.is_some(), k.pose.resting, k.pose.gun.is_some())
            } else { self.is(SAME, tag(2, u64::from(m.id)), m.at, step, dt, || format!("{name} SEES {}, WHO IS NOT THERE", m.name)); continue };
            let id = u64::from(m.id);
            // Whoever sits in a car, stands on one or is pushed by it goes as fast as that.
            let pace = keeper.cars.iter().filter(|c| seat.is_some_and(|s| s.0 == c.id) || c.at.distance(at) < 5.0).fold(vel.length(), |v, c| v.max(c.vel.length()));
            if far(at, m.at, pace) { self.is(SAME, tag(3, id), at, step, dt, || format!("{name} (IN {:?}) SEES {} {:.1} M FROM WHERE THEY ARE, IN {seat:?} OR {:?} AT {pace:.1} M/S, {at:.1} NOT {:.1}", guest.hero.seat, m.name, at.distance(m.at), m.pose.seat, m.at)) }
            if seat != m.pose.seat { self.is(SAME, tag(4, id), at, step, dt, || format!("{name} SEES {} IN SEAT {:?}, NOT {seat:?}", m.name, m.pose.seat)) }
            if down != m.pose.down.is_some() { self.is(SAME, tag(5, id), at, step, dt, || format!("{name} SEES {} {}", m.name, if down { "STAND, WHO LIES THERE" } else { "LIE THERE, WHO STANDS" })) }
            if resting != m.pose.resting { self.is(SAME, tag(6, id), at, step, dt, || format!("{name} SEES {} REST, OR NOT, AND IT IS THE OTHER WAY", m.name)) }
            if hand != m.pose.gun.is_some() { self.is(SAME, tag(7, id), at, step, dt, || format!("{name} SEES {} WITH THE WRONG THING IN HAND", m.name)) }
        }
        // Oneself, as the others have one.
        if let Some(k) = keeper.mates.iter().find(|k| k.id == guest.me) {
            let h = &guest.hero;
            if h.down.is_some() != k.pose.down.is_some() { self.is(SAME, tag(8, 0), me, step, dt, || format!("{name} LIES THERE FOR ONE AND STANDS FOR THE OTHER")) }
            if h.seat != k.pose.seat { self.is(SAME, tag(8, 1), me, step, dt, || format!("{name} SITS IN {:?}, FOR THE KEEPER IN {:?}", h.seat, k.pose.seat)) }
        }
        // Foes and friends, the living and the dead.
        for f in keeper.foes.iter().filter(|f| f.at.distance(me) < COMPARED) {
            let id = u64::from(f.id);
            match guest.foes.iter().find(|o| o.id == f.id) {
                None => if f.alive() { self.is(SAME, tag(9, id), f.at, step, dt, || format!("{name} DOES NOT SEE {}", says(f))) },
                Some(o) => {
                    if o.alive() != f.alive() { self.is(SAME, tag(10, id), f.at, step, dt, || format!("{name} SEES {}, WHO IS {}", says(o), if f.alive() { "ALIVE" } else { "DEAD" })) }
                    if f.alive() && far(f.at, o.at, f.kind.facts().run * HURRIES) { self.is(SAME, tag(11, id), f.at, step, dt, || format!("{name} SEES {} {:.1} M FROM WHERE IT IS", says(f), f.at.distance(o.at))) }
                }
            }
        }
        for o in guest.foes.iter().filter(|o| o.alive() && o.at.distance(me) < COMPARED && !keeper.foes.iter().any(|f| f.id == o.id)) { self.is(SAME, tag(12, u64::from(o.id)), o.at, step, dt, || format!("{name} SEES {}, WHO IS NOT THERE", says(o))) }
        // Cars.
        for c in keeper.cars.iter().filter(|c| c.at.distance(me) < COMPARED) {
            let id = u64::from(c.id);
            let Some(o) = guest.cars.iter().find(|o| o.id == c.id) else { self.is(SAME, tag(13, id), c.at, step, dt, || format!("{name} DOES NOT SEE THE {:?}", c.kind)); continue };
            if far(c.at, o.at, c.vel.length()) { self.is(SAME, tag(14, id), c.at, step, dt, || format!("{name} SEES THE {:?} {:.1} M FROM WHERE IT IS", c.kind, c.at.distance(o.at))) }
            if c.seats != o.seats { self.is(SAME, tag(15, id), c.at, step, dt, || format!("{name} SEES {:?} IN THE {:?}, NOT {:?}", o.seats, c.kind, c.seats)) }
            if c.lamps != o.lamps { self.is(SAME, tag(16, id), c.at, step, dt, || format!("{name} SEES THE LAMPS OF THE {:?} WRONG: {} FOR {}, IN IT {:?}, USED {}", c.kind, o.lamps, c.lamps, c.seats, c.used)) }
        }
        // Doors, boards, and what has been opened, put up or taken.
        for (k, ours) in keeper.places.changed.iter().filter(|(k, _)| (**k - crate::sim::world::chunk_of(me)).abs().max_element() <= 1) {
            let same = guest.places.changed.get(k).is_some_and(|t| t.gates.iter().all(|(n, s)| ours.gates.get(n) == Some(s)) && ours.gates.iter().all(|(n, s)| t.gates.get(n) == Some(s)) && t.placed.len() == ours.placed.len() && t.cleared == ours.cleared && t.taken == ours.taken);
            if !same && *ours != crate::sim::places::Changed::default() { self.is(SAME, tag(17, u64::from(k.x as u16) << 16 | u64::from(k.y as u16)), me, step, dt, || format!("{name} SEES OTHER DOORS, BOARDS OR THINGS IN {k}")) }
        }
        let who = guest.me;
        self.since.retain(|(law, id), e| *law != SAME || (*id >> 48 & 0xff) != u64::from(who) || std::mem::take(&mut e.1));
    }
}
