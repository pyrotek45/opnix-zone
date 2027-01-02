//! Everything done with the hands that is not fighting: opening, boarding up, mending, making,
//! trading, building, playing the guitar. And what there is to do where one stands ([`Prompt`]).

use super::{
    bag::Item,
    body::{Do, Hand, Input, xz},
    car::{Car, PARTS, fix_price},
    chunk::{CarKind, Chunk, Holds, Job, Station},
    contact::{CarPart, LOW_MISS, Looks, Lying, Meant, NEAR_MISS, Section, about, car_parts},
    foe::Side,
    game::{Ask, Game, Keep, News, Page, SIREN_SECONDS, Tell, Who},
    loot::{Came, Loot, thing},
    places::{BOARD_HEALTH, BOARDS, Placed},
    touch::Touch,
    world::{chunk_of, chunk_seed, level_at},
};
use crate::data::{
    cues::Cue,
    fits::Fit,
    guns::GunSeed,
    lore::{CHATTER, RADIO},
    recipes::{Made, Place, RECIPES, Works, BOARD_PRICE},
    skills::{Boost, Perk, Skill},
    stuff::{Heap, Rare, Stuff, heap},
    touch::Touchy,
};
use glam::{IVec2, Vec3};
use oz_core::rng::Rng;

/// How near something has to be to do anything with it.
const REACH: f32 = 2.6;
/// How much what is only there to be touched counts against what is of use, and things that lie about for it.
const TOUCHES: f32 = -0.12;
const LIES: f32 = 0.12;
/// How far beside a button of an elevator one may look: they are close together.
const KNOB_MISS: f32 = 0.03;
/// Where something is buried: what lies on top of it can be picked up afterwards.
const DUG: f32 = 0.4;
/// Whoever is down comes before all else, and so does a hand held up.
const FIRST: f32 = 1.5;

/// What is in front of the hero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Thing {
    Raise(Who),
    Mate(Who),
    Car(u32, u8),
    Hood(u32),
    Boot(u32),
    /// Where fuel goes in.
    Cap(u32),
    Hold(IVec2, u16),
    Gate(IVec2, u16),
    Station(Station, Vec3),
    Person(IVec2, u16),
    Friend(u32),
    Event(u32),
    /// Something of a meeting.
    Meet(u32, u8),
    Drop(u32),
    Page(IVec2, u16),
    Mess(IVec2, u16),
    Placed(IVec2, u32),
    Lamp(IVec2, u16),
    /// Something is buried there.
    Hoard(Vec3),
    /// A hand that is held up.
    Five(Who),
    /// One of the many things a hand can be laid on.
    Touch(IVec2, u16),
    /// A button of an elevator: of which, and for what floor.
    Lift(IVec2, u8, u8),
    /// A seat in a train: in which of the wagons near by, and which.
    Seat(u8, u8),
}

/// What can be done with it: the obvious thing, and with a second button another one, where there is one.
/// Either is done as soon as its button is pressed.
#[derive(Clone, Debug, PartialEq)]
pub struct Prompt {
    pub what: Thing,
    pub at: Vec3,
    pub tap: String,
    pub other: Option<String>,
    /// The box of what is looked at, to be outlined.
    pub section: Section,
}

/// What takes a steady hand: a needle goes to and fro, and is to be stopped where the light is. Nothing is
/// ever lost by it: a miss costs a moment.
#[derive(Clone, Debug)]
pub struct Task {
    pub job: Doing,
    /// Where the needle is, from 0 to 1, and which way it goes.
    pub needle: f32,
    way: f32,
    pub pace: f32,
    /// The middle of where it should be, and how wide that is.
    pub spot: f32,
    pub room: f32,
    pub hits: u8,
    pub need: u8,
    pub misses: u8,
    /// How long ago the last one was, and whether it was good.
    pub since: f32,
    pub good: bool,
    /// Where the needle was in the steps before this one, the last first. Whoever presses saw it there.
    trail: [f32; SEEN_STEPS],
    /// Whose arm it is: with a needle that is not theirs nobody hits by looking.
    pub rests: f32,
}

/// So many steps a picture may be old when somebody answers it: the time a slow machine needs to
/// draw it, a screen to show it, and a button to be heard. What was on the mark then is a hit.
const SEEN_STEPS: usize = 13;
/// Seconds the needle stands still after a hit, and after a miss.
const RESTS_HIT: f32 = 0.30;
const RESTS_MISS: f32 = 0.45;
/// How much of the way across the needle goes in a second, and how far from it the next mark is at least.
const NEEDLE_PACE: f32 = 0.62;
const NEXT_FAR: f32 = 0.28;

/// Something that takes a while and goes on by itself, once begun: getting somebody up, boarding up, filling a tank.
#[derive(Clone, Copy, Debug)]
pub struct Work {
    pub job: Doing,
    /// Which thing it is about, when it is one: it may be put elsewhere meanwhile, or given away.
    thing: Option<u64>,
    /// Seconds it has gone on, and how many it takes.
    pub t: f32,
    pub long: f32,
    /// Where it was begun: whoever walks off stops it.
    from: Vec3,
    beat: f32,
}
impl Work {
    /// How much of it is done, from 0 to 1.
    pub fn part(&self) -> f32 { (self.t / self.long).clamp(0.0, 1.0) }
}

/// Metres one can go from where work was begun until it stops.
const WALKS_OFF: f32 = 1.0;
/// Seconds after the beginning in which a second press does not stop it: it was meant to begin it.
const BEGUN: f32 = 0.7;
/// Seconds between two sounds of work.
const BEATS: f32 = 0.42;
/// The middle of what can be climbed into from outside is lower than this over the floor of a house (m).
const GROUND_FLOOR: f32 = 2.6;
/// How far from a pump a car may stand to be filled up there (m).
pub const HOSE: f32 = 8.0;
/// Slower than this a car stands at a pump (m/s), and after so many seconds of that it is filled.
const STANDS: f32 = 0.4;
const FILLS_AFTER: f32 = 1.0;

/// How many different things a trader has: guns, a blade, a plate and parts for guns.
const THINGS: u16 = 10;
/// How often a part is made over in one's head until it goes on a gun one has.
const FIT_TRIES: usize = 30;

/// What it is for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Doing {
    Lock(IVec2, u16),
    Fix(u32, u8),
    Make(usize),
    Mend(Slot),
    Tune,
    /// Boarding up a door or a window, and filling a tank: out of cans, or at the pump that is that hold.
    Board(IVec2, u16),
    Pour(u32),
    Pump(u32, (IVec2, u16)),
    /// Something that was put up is taken down again: never by an accident, so it takes a moment.
    TakeDown(IVec2, u32),
    /// What hangs on the magnet, and what is under the cross.
    Fish(Vec3),
    Dig(Vec3),
    /// Three darts, and one stroke.
    Darts((IVec2, u16)),
    Pool((IVec2, u16)),
}

impl Doing {
    pub fn name(self) -> String {
        match self {
            Doing::Lock(..) => "PICKING THE LOCK".into(),
            Doing::Fix(_, p) => format!("MENDING THE {}", PARTS[usize::from(p)]),
            Doing::Make(n) => format!("MAKING: {}", RECIPES[n].name),
            Doing::Mend(_) => "CLEANING AND MENDING".into(),
            Doing::Tune => "PLAYING".into(),
            Doing::Board(..) => "BOARDING IT UP".into(),
            Doing::Pour(_) | Doing::Pump(..) => "FILLING THE TANK".into(),
            Doing::TakeDown(..) => "TAKING IT DOWN".into(),
            Doing::Fish(_) => "SOMETHING PULLS".into(),
            Doing::Dig(_) => "DIGGING".into(),
            Doing::Darts(_) => "THREE DARTS".into(),
            Doing::Pool(_) => "ONE STROKE".into(),
        }
    }
    /// How often the needle has to be stopped for it, and how wide the mark is; none for what is only work.
    fn needle(self, level: u8) -> Option<(u8, f32)> {
        match self {
            Doing::Lock(..) => Some((if level >= HARD_LOCKS { 3 } else { 2 }, 0.26)),
            Doing::Fish(_) => Some((2, 0.30)),
            Doing::Darts(_) => Some((3, 0.24)),
            Doing::Pool(_) => Some((1, 0.24)),
            _ => None,
        }
    }
    /// Seconds it takes when it goes on by itself.
    fn seconds(self) -> f32 {
        match self {
            Doing::Lock(..) | Doing::Fish(_) => 2.6, Doing::Fix(..) => 2.2, Doing::Make(_) => 1.1, Doing::Mend(_) => 1.6, Doing::Tune => 7.0, Doing::Dig(_) => 2.4,
            Doing::Board(..) => 0.65, Doing::TakeDown(..) => 1.2, Doing::Pour(_) => 1.4, Doing::Pump(..) => 1.8, Doing::Darts(_) => 1.8, Doing::Pool(_) => 0.9,
        }
    }
    /// What is heard of it while it goes on.
    fn sound(self) -> Cue {
        match self {
            Doing::Tune => Cue::Pluck, Doing::Lock(..) => Cue::Click, Doing::Fix(..) => Cue::Rack, Doing::Fish(_) => Cue::Reel, Doing::Dig(_) => Cue::Dig, Doing::Darts(_) => Cue::Thunk, Doing::Pool(_) => Cue::Ding,
            Doing::Pour(_) | Doing::Pump(..) => Cue::Splash, _ => Cue::Hammer,
        }
    }
}

/// From this level on, locks have one pin more.
const HARD_LOCKS: u8 = 12;

/// Where something is worn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Gun(u8),
    Blade,
    Plate,
    Core,
    Bag(usize),
}

/// Metres from the eye to what somebody one meets has to offer.
const MEETS_FROM: f32 = 3.2;
/// Half of somebody who stands there (m).
const BODY: Vec3 = Vec3::new(0.32, 0.9, 0.32);
/// Metres from the middle of a counter within which whoever stands there is the one behind it.
const BEHIND_A_COUNTER: f32 = 1.6;
/// Who stands behind that counter.
fn behind(chunk: &Chunk, counter: &Touch) -> Option<u16> {
    let far = |at: Vec3| xz(at - counter.foot).length();
    chunk.people.iter().enumerate().filter(|(_, p)| far(p.at) < BEHIND_A_COUNTER).min_by(|a, b| far(a.1.at).total_cmp(&far(b.1.at))).map(|(n, _)| n as u16)
}
/// Metres from the eye to a part of a car.
const CAR_REACH: f32 = 2.7;
/// What has not been moved and is further off than this is not even looked at (m).
const NOT_NEAR: f32 = 7.0;
/// Radians a door swings open.
pub const DOOR_SWINGS: f32 = 1.75;
/// Every so many steps what is looked at is looked up, for it to stick.
const LOOKS_EVERY: u64 = 3;

/// What is said to whoever can carry no more things.
pub const BAG_FULL: &str = "YOUR BAG IS FULL. SELL OR STORE SOMETHING.";

/// The most a trader asks for one thing: as many tokens as anybody can carry.
pub const ASKS_MOST: u32 = 9999;
/// What somebody wants for coming along.
pub const HIRE: u16 = 60;
/// Litres missing below which a tank counts as full.
const TANK_FULL: f32 = 0.5;
/// How good a part, or a tool, has to be for nothing to be left to mend.
const AS_NEW: f32 = 0.995;

/// What a trader gives for so much of something. Less than it costs to make it again from what they sell:
/// nobody gets rich between two counters.
pub fn heap_fetches(what: Stuff, many: u16) -> u16 {
    use crate::data::stuff::Sort;
    let of = match what.facts().sort { Sort::Ammo => 7, Sort::Thrown => 4, Sort::Meal => 5, _ => 2 };
    (u32::from(many) * what.facts().worth / of).min(9999) as u16
}
/// The same for one thing. A third of what they would ask for it is still in the price, two are not.
pub fn item_fetches(i: &Item) -> u16 {
    (i.worth() / 2).clamp(1, 9999) as u16
}

/// Metres from a bench or a fire within which things are made at it.
const WORKS_WITHIN: f32 = 6.0;
/// Seconds the simplest thing takes to make, for each thing that goes into it, and for a gun or armor besides; and to mend something.
const MAKES_FROM: f32 = 1.2;
const MAKES_EACH: f32 = 0.14;
const MAKES_GEAR: f32 = 3.0;
const MENDS_FOR: f32 = 3.5;
/// How much quicker each level of the skill makes one.
const QUICKER: f32 = 0.12;
/// How many of one thing are made in one go at the most, and how many sorts of things wait for their turn.
pub const MADE_AT_ONCE: u16 = 99;
const MAKES_LINED_UP: usize = 6;
/// How well it is done without any skill, with each level of it, and by luck.
const WELL_FROM: f32 = 0.45;
const WELL_EACH: f32 = 0.04;
const WELL_LUCK: f32 = 0.25;

/// So many of something that are being made, one after the other.
#[derive(Clone, Debug)]
pub struct Making {
    pub job: Doing,
    thing: Option<u64>,
    /// How many there are still to come, the one in hand as well.
    pub left: u16,
    /// Seconds into that one, and how many it takes.
    pub t: f32,
    pub long: f32,
    beat: f32,
}

impl Game {
    // ---- What is in front ----

    /// The one thing the button would do something with: what the middle of the view is on.
    pub fn prompt(&self) -> Option<Prompt> {
        let h = &self.hero;
        if h.down.is_some() || h.resting || self.task.is_some() || self.work.is_some() || self.helper(self.me).is_some() { return None }
        let here = |what: Thing, tap: &str, other: Option<String>| Some(Prompt { what, at: h.at, tap: tap.into(), other, section: about(h.at) });
        if let Some((id, seat)) = h.seat {
            let other = self.next_seat().map(|_| "CHANGE SEATS".into());
            return here(Thing::Car(id, seat), "GET OUT", other);
        }
        if let Some(p) = h.perch {
            let r = p.what.row();
            return here(Thing::Touch(p.spot.0, p.spot.1), "GET UP", (!r.other.is_empty()).then(|| r.other.into()));
        }
        if h.bench.is_some() { return here(Thing::Seat(0, 0), "GET UP", None) }
        if let Some(r) = h.rides { return here(Thing::Station(Station::Ride, h.at), if r.0 == super::finds::ROPE { "LET GO" } else { "GET OUT" }, None) }
        let mut all = self.meant();
        all.sort_by(|a, b| a.worth.total_cmp(&b.worth));
        let eye = h.eye();
        all.iter().find_map(|m| {
            // What it says is asked last: most of what there is has nothing to say.
            let (tap, other) = self.words_for(m.thing).filter(|_| self.is_open_to(eye, m))?;
            Some(Prompt { what: m.thing, at: m.section.at, tap, other, section: m.section })
        })
    }

    /// Everything that might be meant by where one looks.
    fn meant(&self) -> Vec<Meant> {
        let h = &self.hero;
        let eye = h.eye();
        let mut l = Looks::new(eye, h.dir(), self.looked);
        for m in self.mates.iter().filter(|m| m.pose.seat.is_none()) {
            if m.down { l.offer(Thing::Raise(m.id), Section::square(m.at + Vec3::Y * 0.3, Vec3::new(0.8, 0.35, 0.8)), 3.0, LOW_MISS, FIRST); continue }
            let body = Section::square(m.at + Vec3::Y * 0.9, BODY);
            if self.offers_five(m.id) { l.offer(Thing::Five(m.id), body, 3.0, LOW_MISS, FIRST) }
            l.offer(Thing::Mate(m.id), body, 2.4, 0.0, -0.1);
        }
        for (w, n, at) in self.seats_near(eye, REACH) { l.offer(Thing::Seat(w, n), Section::square(at, Vec3::new(0.34, 0.16, 0.48)), REACH, NEAR_MISS, 0.0) }
        for e in self.events.iter().filter(|e| e.waits()) { l.offer(Thing::Event(e.id), Section::square(e.at + Vec3::Y * 0.9, Vec3::new(0.7, 0.9, 0.7)), 3.0, NEAR_MISS, LIES) }
        // Cups on a table stand close together: each is only as wide as leaves the next one free, from the side as well.
        const OF_THE_GAP: f32 = 0.12;
        let meets = self.meet_prompts();
        for (id, h) in &meets {
            let next = meets.iter().filter(|(i, o)| i == id && o.n != h.n).map(|(_, o)| o.at.distance(h.at)).fold(f32::MAX, f32::min);
            let mut around = about(h.at);
            around.half = around.half.min(Vec3::splat((next * OF_THE_GAP).max(0.04)));
            l.offer(Thing::Meet(*id, h.n), around, MEETS_FROM, 0.3, LIES);
        }
        for f in self.foes.iter().filter(|f| f.side == Side::Friend && f.alive()) {
            let facts = f.kind.facts();
            l.offer(Thing::Friend(f.id), Section::square(f.at + Vec3::Y * facts.tall / 2.0, Vec3::new(facts.wide, facts.tall / 2.0, facts.wide)), 2.2, 0.0, -0.1);
        }
        for d in self.drops.iter().filter(|d| d.age > 0.3 && d.age < 1.0e6 && matches!(d.what, Loot::Item(_))) { l.offer(Thing::Drop(d.id), Section::square(d.at + Vec3::Y * 0.28, Vec3::new(0.3, 0.2, 0.3)), REACH + 0.4, LOW_MISS, LIES) }
        for c in &self.cars {
            // Nobody is asked into one that goes down.
            if c.at.distance(eye) > 7.0 || self.is_sinking(c) { continue }
            self.car_meant(c, &mut l);
        }
        let leisure = self.at_leisure();
        for at in &self.hoards { l.offer(Thing::Hoard(*at), Section::square(*at + Vec3::Y * 0.1, Vec3::new(0.6, 0.2, 0.6)), REACH + 0.6, LOW_MISS, DUG) }
        let here = chunk_of(eye);
        for x in -1..=1 {
            for z in -1..=1 {
                let c = here + IVec2::new(x, z);
                let lo = c.as_vec2() * 64.0;
                let p = xz(eye);
                if (p - p.clamp(lo, lo + 64.0)).length() > REACH + 0.5 { continue }
                let Some(chunk) = self.places.made.get(&c) else { continue };
                let k = self.places.changed.get(&c);
                let boxed = |all: &[Lying], n: usize, at: Vec3| all.get(n).map_or_else(|| about(at), |l| l.section);
                for (n, s) in chunk.holds.iter().enumerate() { l.offer(Thing::Hold(c, n as u16), boxed(&chunk.lies.holds, n, s.at), REACH, NEAR_MISS, 0.0) }
                for n in 0..chunk.gates.len() { if let Some(s) = self.gate_box(c, n as u16) { l.offer(Thing::Gate(c, n as u16), s, 2.3, NEAR_MISS / 2.0, -0.05) } }
                for (n, (s, at)) in chunk.stations.iter().enumerate() { l.offer(Thing::Station(*s, *at), boxed(&chunk.lies.stations, n, *at), REACH, NEAR_MISS, 0.03) }
                for (n, p) in chunk.people.iter().enumerate() { l.offer(Thing::Person(c, n as u16), Section::square(p.at + Vec3::Y * 0.9, BODY), REACH + 0.4, NEAR_MISS, LIES) }
                for (n, (at, _)) in chunk.pages.iter().enumerate() { l.offer(Thing::Page(c, n as u16), Section::square(*at + Vec3::Y * 0.14, Vec3::new(0.18, 0.14, 0.18)), REACH, LOW_MISS, LIES) }
                for (n, at) in chunk.mess.iter().enumerate() { l.offer(Thing::Mess(c, n as u16), Section::square(*at + Vec3::Y * 0.12, Vec3::new(0.4, 0.14, 0.4)), 2.4, NEAR_MISS, 0.0) }
                for (n, lamp) in chunk.lamps.iter().enumerate() {
                    // A light with nothing to be seen of it there (over a string of bulbs, or far up) has no switch.
                    if chunk.lies.lamps.get(n).is_none_or(|l| l.parts.is_empty()) { continue }
                    if chunk.home(lamp.at).is_some() || c == IVec2::ZERO { l.offer(Thing::Lamp(c, n as u16), boxed(&chunk.lies.lamps, n, lamp.at), 2.9, NEAR_MISS / 2.0, -0.2) }
                }
                for n in 0..chunk.shafts.len() as u8 {
                    let Some((s, cab)) = self.places.lift(c, n) else { continue };
                    if s.is_in(h.at, cab.up) { for f in 0..s.floors { l.offer(Thing::Lift(c, n, f), s.knob_box(f, cab.up), REACH, KNOB_MISS, LIES) } } else { let f = s.floor_at(h.at.y); l.offer(Thing::Lift(c, n, f), s.call_box(f), REACH, NEAR_MISS, LIES) }
                }
                // Last of all, and never when something is after one: it is in nobody's way.
                for (n, t) in chunk.touches.iter().enumerate().filter(|(_, t)| leisure || t.find.is_some() || t.what == Touchy::Stall) {
                    // Whoever looks at a counter means the one behind it. The bell is for the second button.
                    if t.what == Touchy::Stall && let Some(keeper) = behind(chunk, t) {
                        l.offer(Thing::Person(c, keeper), self.touch_box((c, n as u16), t), REACH + 0.4, NEAR_MISS, LIES);
                        continue;
                    }
                    if t.foot.distance_squared(eye) > NOT_NEAR * NOT_NEAR && !self.touches.contains_key(&(c, n as u16)) { continue }
                    l.offer(Thing::Touch(c, n as u16), self.touch_box((c, n as u16), t), REACH, NEAR_MISS, if t.find.is_some() { 0.05 } else { TOUCHES });
                }
                for p in k.iter().flat_map(|k| &k.placed) {
                    let half = Vec3::from(p.what.facts().half);
                    l.offer(Thing::Placed(c, p.id), Section::new(p.at + Vec3::Y * half.y, glam::Quat::from_rotation_y(f32::from(p.turn) * std::f32::consts::FRAC_PI_2), half), REACH, NEAR_MISS, 0.02);
                }
            }
        }
        l.all
    }

    /// What of a car is on the side one stands on: its doors with a seat that is free, the back, the cap,
    /// and the bonnet for whoever stands before it.
    fn car_meant(&self, c: &Car, l: &mut Looks) {
        let own = c.lies().turned().inverse() * (l.eye - c.at);
        let half = c.half();
        for (part, s) in car_parts(c.kind) {
            let beside = |at: f32, eye: f32| c.kind == CarKind::Bike || at * eye > 0.0 && eye.abs() > at.abs();
            let there = match part {
                CarPart::Door(n) => c.seats[usize::from(n)].is_none() && beside(s.at.x, own.x),
                CarPart::Cap => beside(s.at.x, own.x),
                CarPart::Back => own.z > half.z * 0.8,
                CarPart::Bonnet => own.z < -half.z * 0.75 || c.kind == CarKind::Bike,
            };
            if !there { continue }
            let thing = match part { CarPart::Door(n) => Thing::Car(c.id, n), CarPart::Back => Thing::Boot(c.id), CarPart::Cap => Thing::Cap(c.id), CarPart::Bonnet => Thing::Hood(c.id) };
            // What is small and lies in the middle of something large is meant when it is looked at.
            let (miss, matters) = match part {
                CarPart::Cap => (NEAR_MISS / 2.0, 0.1),
                // The engine of a bike lies in the middle of what one sits on: the more so when that is what is wrong with it.
                CarPart::Bonnet if c.kind == CarKind::Bike => (NEAR_MISS * if c.wrong().is_some() { 2.0 } else { 1.0 }, if c.wrong().is_some() { 0.3 } else { 0.12 }),
                _ => (NEAR_MISS, 0.05),
            };
            if let Some(s) = c.part(part) { l.offer(thing, s, CAR_REACH, miss, matters) }
        }
    }

    /// Where a door or a window is looked at: the whole of it, or its leaf where that stands open.
    pub fn gate_box(&self, c: IVec2, n: u16) -> Option<Section> {
        let g = self.places.made.get(&c)?.gates.get(usize::from(n))?;
        let s = self.places.shut(c, n);
        if !s.open || s.broken || s.boards > 0 || !g.door { return Some(Section::square(g.mid, g.half)) }
        let edge = if g.half.x > g.half.z { Vec3::X * g.half.x } else { Vec3::Z * g.half.z };
        let swing = glam::Quat::from_rotation_y(DOOR_SWINGS);
        Some(Section::new(g.mid - edge + swing * edge, swing, g.half))
    }

    /// What the buttons would do with it, in words: nothing, when there is nothing to be done.
    fn words_for(&self, what: Thing) -> Option<(String, Option<String>)> {
        let mate = |id: Who| self.mates.iter().find(|m| m.id == id);
        let name = |id: Who| mate(id).map_or(String::new(), |m| m.name.clone());
        let one = |words: &str| Some((words.to_string(), None));
        match what {
            Thing::Raise(id) => Some((format!("GET {} UP", name(id)), None)),
            Thing::Five(id) => Some((format!("HIGH FIVE, {}!", name(id)), None)),
            Thing::Mate(id) => Some((format!("{} {}", if self.wants_to_trade() == Some(id) { "YES, TRADE WITH" } else { "TRADE WITH" }, name(id)), Some("SHARE ROUNDS".into()))),
            Thing::Event(id) => { let f = self.events.iter().find(|e| e.id == id)?.facts(); Some((format!("{}{}", f.verb, f.asks.map_or(String::new(), |h| format!(" ({} {})", h.many, h.what.name()))), None)) }
            Thing::Meet(id, n) => self.meet_prompts().into_iter().find(|(i, h)| *i == id && h.n == n).map(|(_, h)| (h.verb, None)),
            Thing::Friend(id) => { let f = self.foes.iter().find(|f| f.id == id)?; Some((f.asks_of(), None)) }
            Thing::Drop(id) => {
                let Loot::Item(i) = self.drops.iter().find(|d| d.id == id)?.what else { return None };
                Some((format!("TAKE {}", i.name()), self.place_of(&i).and_then(|s| self.worn(s)).map(|o| format!("SWAP IT FOR {}", o.name()))))
            }
            Thing::Car(id, 0) => Some((format!("DRIVE THE {}", self.car_kind(id)?.facts().name), None)),
            Thing::Car(..) => one("GET IN"),
            Thing::Hood(id) => one(if self.car_kind(id)? == CarKind::Bike { "LOOK AT THE ENGINE" } else { "OPEN THE BONNET" }),
            Thing::Boot(id) => one(if self.car_kind(id)? == CarKind::Bike { "OPEN THE BAGS" } else { "OPEN THE BACK" }),
            Thing::Cap(id) => {
                let c = self.cars.iter().find(|c| c.id == id)?;
                if c.kind.facts().tank - c.fuel < TANK_FULL { return None }
                if self.pump_by(c.at).is_some() { return Some((format!("FILL UP THE {} ({}% FULL)", c.called(), c.percent()), None)) }
                let has = self.hero.life.bag.has(Stuff::Fuel);
                if has == 0 { None } else { Some((format!("POUR IN {} OF YOUR FUEL", has.min((c.kind.facts().tank - c.fuel).ceil() as u16)), None)) }
            }
            Thing::Hoard(_) => one("DIG"),
            Thing::Hold(c, n) => {
                let s = self.places.made.get(&c)?.holds.get(usize::from(n))?;
                if s.kind == Holds::Pump && let Some(car) = self.thirsty_by(s.at) { return Some((format!("FILL UP THE {} ({}% FULL)", car.called(), car.percent()), self.thirsty_after(s.at).map(|c| format!("THE {} INSTEAD", c.called())))) }
                self.can_open(c, n).then(|| (format!("{} THE {}", if s.locked { "PICK" } else { "SEARCH" }, s.kind.name()), None))
            }
            Thing::Gate(c, n) => {
                let g = self.places.made.get(&c)?.gates.get(usize::from(n))?;
                let s = self.places.shut(c, n);
                let name = if g.door { "DOOR" } else { "WINDOW" };
                let board = (s.boards < BOARDS).then(|| format!("BOARD IT UP (TAKES {}, YOU HAVE {})", BOARDS - s.boards, self.to_hand(BOARD_PRICE.what)));
                // Where nothing is left to open, boards are the one thing to do.
                if s.broken && s.boards == 0 { return board.map(|b| (b, None)) }
                Some((if s.boards > 0 { "TAKE A BOARD OFF".into() } else { format!("{} THE {name}", if s.open { "SHUT" } else { "OPEN" }) }, board))
            }
            Thing::Station(s, at) => self.station_words(s, at).map(|w| (w, None)),
            Thing::Person(c, n) => Some((format!("TALK TO {}", self.places.made.get(&c)?.people.get(usize::from(n))?.name), self.counter_of(c, n).map(|_| Touchy::Stall.row().tap.into()))),
            Thing::Page(c, n) => if self.places.changed.get(&c).is_some_and(|k| k.taken.contains(&n)) { None } else { one("READ IT") },
            Thing::Mess(c, n) => if self.places.changed.get(&c).is_some_and(|k| k.cleared.contains(&n)) { None } else { one("CLEAR IT AWAY") },
            Thing::Lift(c, n, floor) => self.lift_words(c, n, floor).map(|w| (w, None)),
            Thing::Seat(w, n) => if self.seat_is_free(w, n) { one("SIT BY THE WINDOW") } else { None },
            Thing::Lamp(c, n) => one(if self.places.changed.get(&c).is_some_and(|k| k.dark.contains(&n)) { "LIGHT IT" } else { "PUT IT OUT" }),
            Thing::Touch(c, n) => self.touch((c, n)).and_then(|t| self.touch_words((c, n), &t)),
            Thing::Placed(c, id) => { let p = self.places.changed.get(&c)?.placed.iter().find(|p| p.id == id)?; Some((self.placed_words(p)?, Some(if burns(p) { "PUT IT OUT" } else { "TAKE IT DOWN" }.into()))) }
        }
    }
    /// The counter somebody stands behind, if they do.
    fn counter_of(&self, c: IVec2, person: u16) -> Option<(IVec2, u16)> {
        let chunk = self.places.made.get(&c)?;
        chunk.touches.iter().position(|t| t.what == Touchy::Stall && behind(chunk, t) == Some(person)).map(|n| (c, n as u16))
    }
    fn car_kind(&self, id: u32) -> Option<CarKind> { self.cars.iter().find(|c| c.id == id).map(|c| c.kind) }

    // ---- Fuel ----

    /// A pump near enough for its hose.
    pub fn pump_by(&self, at: Vec3) -> Option<(IVec2, u16)> {
        let (lo, hi) = (chunk_of(at - HOSE), chunk_of(at + HOSE));
        let chunks = (lo.x..=hi.x).flat_map(move |x| (lo.y..=hi.y).map(move |z| IVec2::new(x, z)));
        chunks.filter_map(|c| Some((c, self.places.made.get(&c)?))).flat_map(|(c, k)| k.holds.iter().enumerate().filter(|(_, h)| h.kind == Holds::Pump).map(move |(n, h)| ((c, n as u16), h.at.distance(at)))).filter(|p| p.1 < HOSE).min_by(|a, b| a.1.total_cmp(&b.1)).map(|p| p.0)
    }
    /// All cars at a pump that have room in their tanks, by their numbers: so they stay in order.
    fn thirsty(&self, pump: Vec3) -> Vec<&Car> {
        let mut all: Vec<&Car> = self.cars.iter().filter(|c| c.at.distance(pump) < HOSE && c.kind.facts().tank - c.fuel >= TANK_FULL).collect();
        all.sort_by_key(|c| c.id);
        all
    }
    /// The one a pump would fill: the one chosen or last sat in, or else the nearest.
    pub fn thirsty_by(&self, pump: Vec3) -> Option<&Car> {
        let all = self.thirsty(pump);
        all.iter().find(|c| self.fuels == Some(c.id)).or_else(|| all.iter().min_by(|a, b| a.at.distance(pump).total_cmp(&b.at.distance(pump)))).copied()
    }
    /// The one after that, where there are several.
    fn thirsty_after(&self, pump: Vec3) -> Option<&Car> {
        let (all, now) = (self.thirsty(pump), self.thirsty_by(pump)?.id);
        let n = all.iter().position(|c| c.id == now)?;
        all.get((n + 1) % all.len()).filter(|c| c.id != now).copied()
    }
    /// The pump that hold is, if it is one.
    pub fn pump_at(&self, chunk: IVec2, hold: u16) -> Option<Vec3> {
        self.places.made.get(&chunk)?.holds.get(usize::from(hold)).filter(|h| h.kind == Holds::Pump).map(|h| h.at)
    }
    /// Whoever stops beside a pump is filled up there, at the wheel, with nothing to press.
    fn pump_step(&mut self, dt: f32) {
        if let Some((id, _)) = self.hero.seat { self.fuels = Some(id) }
        let Some(c) = self.my_car().filter(|c| c.pace().abs() < STANDS && matches!(self.hero.seat, Some((_, 0)))) else { self.at_pump = 0.0; return };
        if self.at_pump < 0.0 { return }
        if c.kind.facts().tank - c.fuel < TANK_FULL || self.pump_by(c.at).is_none() { self.at_pump = 0.0; return }
        let (car, name) = (c.id, c.called());
        self.at_pump += dt;
        if self.at_pump < FILLS_AFTER { return }
        self.at_pump = -1.0;
        self.ask(Ask::Pump { car });
        self.toast(format!("THE {name} HAS A FULL TANK"));
        self.cue(Cue::Splash);
    }
    /// At a pump, on the machine that keeps the world: to the brim, whoever it is.
    pub(super) fn pumped(&mut self, car: u32) {
        let Some(at) = self.cars.iter().find(|c| c.id == car).map(|c| c.at).filter(|at| self.pump_by(*at).is_some()) else { return };
        if let Some(c) = self.cars.iter_mut().find(|c| c.id == car) { (c.fuel, c.used) = (c.kind.facts().tank, true) }
        self.tell(Tell::Cue { cue: Cue::Ding, at });
        self.show_car(car);
    }

    fn station_words(&self, s: Station, at: Vec3) -> Option<String> {
        let words = match s {
            Station::Bench => "USE THE BENCH", Station::Stove | Station::Fire => "COOK SOMETHING", Station::Bed => "SLEEP, AND WAKE UP HERE FROM NOW ON", Station::Stash => "OPEN THE STASH", Station::Radio => "LISTEN", Station::Quests => "READ THE BOARD", Station::Guitar => "PLAY THE GUITAR",
            Station::Piano => "PLAY THE PIANO", Station::Tap => "DRINK", Station::Window => "LOOK OUT", Station::Dummy => return None,
            Station::Slots => return Some(format!("PULL IT. {} TOKENS", super::pit::PULL)),
            Station::Race | Station::Range | Station::Mast | Station::Magnet | Station::Wheel | Station::Dice | Station::Ride | Station::Firework | Station::Speaker | Station::Halt => return self.pastime_words(s, at),
            Station::Bell => match self.bout { None => "RING THE BELL", Some(_) => return None },
        };
        Some(words.into())
    }

    fn placed_words(&self, p: &Placed) -> Option<String> {
        Some(match p.what {
            Works::Doorway => if p.on { "SHUT IT" } else { "OPEN IT" }, Works::Fire => if p.on { "COOK SOMETHING" } else { "LIGHT IT" }, Works::Lamp => if p.on { "PUT IT OUT" } else { "LIGHT IT" }, Works::Generator => if p.on { "STOP IT" } else { "START IT" },
            Works::Bench => "USE THE BENCH", Works::Cot => "SLEEP, AND WAKE UP HERE FROM NOW ON", Works::Chest => "OPEN IT", Works::Guitar => "PLAY THE GUITAR", Works::Radio => "ASK WHO IS OUT THERE", Works::Planter => "PICK WHAT IS RIPE", Works::Stall => "EMPTY THE TIN", Works::Speaker => "CALL THEM: HOLD THE LINE", Works::Turret => "IT EATS LIGHT ROUNDS FROM A CHEST NEAR IT",
            // A wall is only looked at: there is nothing to press for.
            _ => "",
        }.into())
    }

    // ---- The button ----

    pub(super) fn use_step(&mut self, input: &Input, dt: f32) {
        self.pump_step(dt);
        self.making_step(dt);
        if self.task.is_some() { self.task_step(input, dt); return }
        if self.work.is_some() { self.work_step(input, dt); return }
        // One press gets out of a cabin or lets go of a rope, and does nothing else where one lands.
        if self.hero.rides.is_some() && input.tap { self.rides_wheel(true, 0.0); return }
        let h = &mut self.hero;
        if h.resting && (input.tap || input.jump) { h.resting = false; return }
        if h.seat.is_none() && input.lamp { h.lamp = !h.lamp; self.cue(Cue::Lamp) }
        if input.ping { self.ping() }
        let looks = self.steps.is_multiple_of(LOOKS_EVERY);
        if !input.tap && !input.other && !looks { return }
        let p = self.prompt();
        self.looked = p.as_ref().map(|p| p.what);
        let Some(p) = p else { return };
        if input.tap { self.act(&p) } else if input.other && p.other.is_some() { self.does_other(&p) }
    }

    /// Points something out to everybody.
    pub fn ping(&mut self) {
        let (eye, dir) = (self.hero.eye(), self.hero.dir());
        let wall = self.places.ray(eye, dir, 160.0).map_or(160.0, |w| w.far);
        let far = self.mark(eye, dir, wall).map_or(wall, |m| m.far);
        let at = eye + dir * (far - 0.1).max(0.5);
        let what = self.points_at(at);
        self.ask(Ask::Ping { at, what });
    }

    /// What the second button does.
    fn does_other(&mut self, p: &Prompt) {
        match p.what {
            Thing::Car(..) => self.change_seat(),
            Thing::Mate(who) => self.share_rounds(who),
            Thing::Gate(chunk, gate) => self.begin(Doing::Board(chunk, gate)),
            Thing::Placed(chunk, id) if self.places.changed.get(&chunk).and_then(|k| k.placed.iter().find(|p| p.id == id)).is_some_and(burns) => { self.ask(Ask::Toggle { chunk, id }); self.cue(Cue::Sizzle) }
            Thing::Placed(chunk, id) => self.begin(Doing::TakeDown(chunk, id)),
            Thing::Drop(id) => self.swap_for(id),
            Thing::Touch(c, n) => self.touch_other((c, n)),
            Thing::Hold(c, n) => if let Some(next) = self.pump_at(c, n).and_then(|at| self.thirsty_after(at)).map(|c| c.id) { self.fuels = Some(next); self.cue(Cue::Tick) },
            Thing::Person(c, n) => if let Some(bell) = self.counter_of(c, n) { self.touch_tap(bell) },
            _ => {}
        }
    }

    /// Says how much more it takes than they carry.
    pub(super) fn lack(&mut self, cost: &[Heap]) {
        self.lacks(cost, |g, s| g.hero.life.bag.has(s));
    }
    /// The same for what is also paid out of the chests beside.
    pub(super) fn lack_beside(&mut self, cost: &[Heap]) {
        self.lacks(cost, Self::to_hand);
    }
    fn lacks(&mut self, cost: &[Heap], has: impl Fn(&Self, Stuff) -> u16) {
        let short: Vec<String> = cost.iter().filter_map(|h| { let more = h.many.saturating_sub(has(self, h.what)); (more > 0).then(|| format!("{more} {}", h.what.name())) }).collect();
        self.toast(format!("YOU NEED {} MORE", short.join(", ")));
        self.cue(Cue::Deny);
    }

    fn act(&mut self, p: &Prompt) {
        match p.what {
            Thing::Raise(who) => self.helps_up(who),
            Thing::Cap(car) => self.refuel(car),
            Thing::Touch(c, n) => if self.hero.perch.is_some() { self.stands_up() } else { self.touch_tap((c, n)) },
            Thing::Mate(who) => { self.trade_with(who); self.opens(Page::Trade) }
            Thing::Car(car, seat) => if self.hero.seat.is_some() { self.leave_car() } else { self.ask(Ask::Sit { car, seat }) },
            Thing::Hood(car) => self.opens(Page::Car(car)),
            Thing::Boot(car) => self.opens(Page::Chest(Keep::Boot(car))),
            Thing::Hold(chunk, hold) if let Some(car) = self.places.made.get(&chunk).map(|k| k.holds[usize::from(hold)]).filter(|h| h.kind == Holds::Pump).and_then(|h| self.thirsty_by(h.at)).map(|c| c.id) => self.begin(Doing::Pump(car, (chunk, hold))),
            Thing::Hold(chunk, hold) => {
                let locked = self.places.made.get(&chunk).is_some_and(|k| k.holds[usize::from(hold)].locked);
                if locked { self.begin(Doing::Lock(chunk, hold)) } else { self.search(chunk, hold) }
            }
            Thing::Gate(chunk, gate) => {
                let s = self.places.shut(chunk, gate);
                if s.boards > 0 { self.ask(Ask::Unboard { chunk, gate }) } else if s.broken { self.begin(Doing::Board(chunk, gate)) } else { self.ask(Ask::Gate { chunk, gate }) }
            }
            Thing::Station(s, at) => self.at_station(s, at),
            Thing::Person(chunk, n) => self.talk(chunk, n),
            Thing::Friend(id) => {
                self.ask(Ask::Friend { id });
            }
            Thing::Event(event) => {
                let asks = self.events.iter().find(|e| e.id == event).and_then(|e| e.facts().asks);
                if let Some(h) = asks && !self.hero.life.bag.pay(&[h]) { self.lack(&[h]); return }
                self.ask(Ask::Answer { event });
            }
            Thing::Meet(id, n) => self.uses_meeting(id, n),
            // With a full bag there is still an empty hand, or no coat yet.
            Thing::Drop(id) if self.hero.life.bag.is_full() && self.drops.iter().find(|d| d.id == id).is_some_and(|d| if let Loot::Item(i) = d.what { self.place_of(&i).is_some_and(|s| self.worn(s).is_none()) } else { false }) => self.swap_for(id),
            Thing::Drop(id) => if self.hero.life.bag.is_full() { self.toast(BAG_FULL); self.cue(Cue::Deny) } else { self.ask(Ask::Grab { id }) },
            Thing::Page(chunk, page) => self.ask(Ask::Page { chunk, page }),
            Thing::Mess(chunk, mess) => {
                self.ask(Ask::Clear { chunk, mess });
                self.learn(Skill::Homes, 6.0);
                self.cue(Cue::StepWood);
                let what = [Stuff::Scrap, Stuff::Cloth, Stuff::Wood][self.rng.below(3)];
                self.pockets(&[heap(what, 1)]);
                self.news.push(News::Got(Loot::Heap(heap(what, 1))));
                let left = self.places.made.get(&chunk).map_or(0, |k| k.mess.len()) - self.places.changed.get(&chunk).map_or(0, |k| k.cleared.len());
                if left == 0 { self.toast("SPOTLESS. IT LOOKS LIKE SOMEBODY LIVES HERE."); self.grow(60.0); self.cue(Cue::Good) }
            }
            Thing::Placed(chunk, id) => self.at_placed(chunk, id),
            Thing::Hoard(at) => { self.cue(Cue::Dig); self.begin(Doing::Dig(at)) }
            Thing::Five(_) => self.emote(super::game::FIVES),
            Thing::Lift(chunk, n, floor) => self.presses_floor(chunk, n, floor),
            Thing::Seat(w, n) => if self.hero.bench.is_some() { self.leaves_seat() } else { self.takes_seat(w, n) },
            Thing::Lamp(chunk, lamp) => { self.ask(Ask::Lamp { chunk, lamp }); self.cue(Cue::Click) }
        }
    }

    fn search(&mut self, chunk: IVec2, hold: u16) {
        let luck = 1.0 + 0.06 * self.hero.skill(Skill::Scavenging) + self.hero.boost(Boost::Luck);
        let first = self.can_open(chunk, hold);
        self.ask(Ask::Open { chunk, hold, luck });
        if first && self.rng.chance(self.hero.boost(Boost::Deep)) { self.finds_more(); self.toast("THERE IS A FALSE BOTTOM IN IT") }
        self.learn(Skill::Scavenging, 5.0);
        self.make_noise(6.0);
    }

    /// Something small more, straight into the pockets: rounds for what they carry, or what things are made of.
    pub(super) fn finds_more(&mut self) {
        const MORE: [(Stuff, u16); 7] = [(Stuff::Light, 14), (Stuff::Shell, 6), (Stuff::Heavy, 9), (Stuff::Scrap, 4), (Stuff::Token, 9), (Stuff::Cloth, 2), (Stuff::Parts, 1)];
        let (what, many) = MORE[self.rng.below(MORE.len())];
        self.pockets(&[heap(what, many)]);
        self.news.push(News::Got(Loot::Heap(heap(what, many))));
    }

    fn opens(&mut self, page: Page) {
        self.news.push(News::Opens(page));
        self.cue(Cue::Accept);
    }

    fn at_station(&mut self, s: Station, at: Vec3) {
        match s {
            Station::Bench => self.opens(Page::Bench),
            Station::Stove | Station::Fire => { if s == Station::Stove { self.stove = Some((at, self.steps + STOVE_STAYS)) } self.opens(Page::Cook) }
            Station::Bed => self.rest(at),
            Station::Stash => self.opens(Page::Chest(Keep::Stash)),
            Station::Quests => self.opens(Page::Quests(at)),
            Station::Radio => { let words = self.on_the_air().to_string(); self.news.push(News::Speech { at: at + Vec3::Y * 0.5, words }); self.opens(Page::Quests(at)) }
            Station::Guitar | Station::Piano => self.begin(Doing::Tune),
            Station::Tap if self.drank == self.day() + 1 => { self.cue(Cue::Splash); self.toast("THAT IS ENOUGH OF THAT FOR ONE DAY") }
            Station::Tap => { self.drank = self.day() + 1; self.hero.life.charge = (self.hero.life.charge + 3.0).min(100.0); self.cue(Cue::Splash); self.toast("COLD, AND IT TASTES OF PIPES") }
            Station::Window => {
                let eye = self.hero.eye();
                let many = self.foes.iter().filter(|f| f.alive() && f.wild() && f.awake() && f.at.distance(eye) < WINDOW_SHOWS && self.sees(eye, f.middle())).count();
                self.toast(match many { 0 => "NOTHING MOVES. THAT YOU CAN SEE.", 1 => "SOMETHING IS OUT THERE. IT HAS NOT SEEN YOU YET.", _ => "THERE ARE SOME OF THEM OUT THERE. KEEP DOWN." });
            }
            Station::Dummy => {}
            Station::Slots => self.pull(),
            Station::Bell => self.ask(Ask::Ring),
            Station::Race | Station::Range | Station::Mast | Station::Magnet | Station::Wheel | Station::Dice | Station::Ride | Station::Firework | Station::Speaker | Station::Halt => self.at_pastime(s, at),
        }
    }

    /// What is said on the radio, of all that is still true.
    fn on_the_air(&mut self) -> &'static str {
        let (found, sun) = (self.chapter >= super::story::WALKED, self.fire_step() == super::ember::SUNRISE);
        let true_yet: Vec<&'static str> = RADIO.iter().copied().filter(|w| !(found && w.contains("STILL WALKING") || sun && w.contains("TOMORROW: DARK"))).collect();
        self.rng.pick(&true_yet).copied().unwrap_or(RADIO[0])
    }

    /// Lies down until something happens.
    fn rest(&mut self, bed: Vec3) {
        let mut near = self.foes.iter().filter(|f| f.wild() && f.alive() && f.hunts());
        let at = self.hero.at;
        if near.any(|f| f.at.distance(at) < 16.0) { self.toast("NOT WITH THAT SO NEAR"); self.cue(Cue::Deny); return }
        self.hero.resting = true;
        self.hero.vel = Vec3::ZERO;
        self.cue(Cue::Sleep);
        // From now on this is theirs.
        if self.wakes.is_none_or(|w| w.distance(bed) > 1.0) { self.wakes = Some(bed); self.toast("THIS IS YOUR BED NOW. IF YOU FALL, YOU WAKE UP HERE.") }
        let late = self.phase().curfew() || self.until() < SIREN_SECONDS * 4.0;
        self.toast(if !late { "A SHORT REST. IT IS TOO EARLY TO SLEEP." } else if self.mates.is_empty() { "SLEEPING UNTIL THE BLACK HAS GONE BY" } else { "IT PASSES QUICKLY ONCE EVERYBODY LIES DOWN" });
    }

    fn at_placed(&mut self, chunk: IVec2, id: u32) {
        let Some(p) = self.places.changed.get(&chunk).and_then(|k| k.placed.iter().find(|p| p.id == id)).cloned() else { return };
        match p.what {
            Works::Fire if p.on => self.opens(Page::Cook),
            Works::Generator if !p.on && !p.heaps.iter().any(|h| h.what == Stuff::Fuel) => {
                if !self.hero.life.bag.pay(&[heap(Stuff::Fuel, 2)]) { self.lack(&[heap(Stuff::Fuel, 2)]); return }
                self.ask(Ask::Store { chest: Keep::Chest(chunk, id), heap: Some(heap(Stuff::Fuel, 2)), item: None });
                self.ask(Ask::Toggle { chunk, id });
                self.cue(Cue::Start);
            }
            Works::Doorway | Works::Fire | Works::Lamp | Works::Generator => { self.ask(Ask::Toggle { chunk, id }); self.cue(if p.what == Works::Doorway { if p.on { Cue::DoorShut } else { Cue::DoorOpen } } else { Cue::Click }) }
            Works::Bench => self.opens(Page::Bench),
            Works::Cot => self.rest(p.at),
            Works::Chest => self.opens(Page::Chest(Keep::Chest(chunk, id))),
            Works::Guitar => self.begin(Doing::Tune),
            Works::Radio => self.opens(Page::Quests(p.at)),
            Works::Planter => {
                let ripe = p.heaps.iter().filter(|h| h.what == Stuff::Shroom).map(|h| h.many).sum::<u16>();
                if ripe == 0 { self.toast("NOTHING IS RIPE. COME BACK ONCE THE BLACK HAS GONE BY.") } else { self.ask(Ask::Fetch { chest: Keep::Chest(chunk, id), heap: Some(heap(Stuff::Shroom, ripe)), item: None }); self.learn(Skill::Cooking, 3.0) }
            }
            Works::Stall => match p.heaps.iter().find(|h| h.what == Stuff::Token).copied() {
                None => self.toast(format!("THE TIN IS EMPTY. IT SELLS BY NIGHT: {} TOKENS, WITH THE HOME THERE IS HERE.", self.sells(p.at))),
                Some(h) => { self.ask(Ask::Fetch { chest: Keep::Chest(chunk, id), heap: Some(h), item: None }); self.cue(Cue::Coin) }
            },
            Works::Speaker => self.ask(Ask::Begin { what: super::pastime::Sport::Siege, at: p.at }),
            _ => {}
        }
    }

    // ---- A steady hand ----

    pub fn begin(&mut self, job: Doing) {
        // Nobody works for nothing: what stands in the way is said before, and not after.
        let price = match job {
            Doing::Fix(_, part) => Some(fix_price(usize::from(part))),
            Doing::Mend(_) => Some(MENDS_WITH),
            Doing::Board(c, n) => self.places.made.get(&c).and_then(|k| k.gates.get(usize::from(n))).map(|_| BOARD_PRICE),
            _ => None,
        };
        if let Some(why) = self.is_whole_already(job) { self.toast(why); self.cue(Cue::Deny); return }
        if let Some(p) = price && !self.affords(&[p]) { self.lack_beside(&[p]); return }
        let level = if let Doing::Lock(c, _) = job { self.places.made.get(&c).map_or(0, |k| k.level) } else { 0 };
        self.hero.vel = Vec3::ZERO;
        self.cue(Cue::Click);
        let Some((need, room)) = job.needle(level).filter(|_| self.hero.needles) else {
            let thing = if let Doing::Mend(s) = job { self.worn(s).map(Item::tag) } else { None };
            self.work = Some(Work { job, thing, t: 0.0, long: job.seconds(), from: self.hero.at, beat: BEATS });
            return;
        };
        let h = &self.hero;
        let skill = match job { Doing::Lock(..) => 1.0 + h.perk(Perk::Locksmith) + 0.03 * h.skill(Skill::Scavenging), Doing::Fish(_) => 1.0 + 0.03 * h.skill(Skill::Scavenging), _ => 1.0 };
        let spot = self.rng.range(0.45, 0.8);
        self.task = Some(Task { job, needle: 0.0, way: 1.0, pace: NEEDLE_PACE, spot, room: (room * skill).min(0.45), hits: 0, need, misses: 0, since: 9.0, good: false, trail: [0.0; SEEN_STEPS], rests: 0.0 });
    }

    /// Why there is nothing to mend there, if there is not.
    fn is_whole_already(&self, job: Doing) -> Option<&'static str> {
        match job {
            Doing::Fix(car, part) => match self.cars.iter().find(|c| c.id == car) { None => Some("IT IS NOT HERE ANY MORE"), Some(c) => c.parts.get(usize::from(part)).is_none_or(|p| *p >= AS_NEW).then_some("NOTHING IS WRONG WITH THAT") },
            Doing::Mend(s) => match self.worn(s) { None => Some("IT IS NOT HERE ANY MORE"), Some(i) => (i.wear() <= 1.0 - AS_NEW).then_some("IT IS AS GOOD AS NEW") },
            _ => None,
        }
    }
    /// Where that thing is now: in its place, or somewhere else on them.
    fn slot_of(&self, was: Slot, tag: u64) -> Option<Slot> {
        let is = |s: &Slot| self.worn(*s).is_some_and(|i| i.tag() == tag);
        [was, Slot::Gun(0), Slot::Gun(1), Slot::Blade, Slot::Plate].into_iter().chain((0..self.hero.life.bag.items.len()).map(Slot::Bag)).find(is)
    }

    fn task_step(&mut self, input: &Input, dt: f32) {
        let Some(mut t) = self.task.take() else { return };
        // Stepping away ends it, and so does being hit.
        if input.dodge || input.go.length() > 0.7 || self.hero.since_hurt < 0.1 || self.hero.down.is_some() { return }
        t.since += dt;
        // What is pressed answers what was seen, and that is what was drawn some steps ago. So it is asked before the
        // needle goes on, and of all the places it was drawn at a moment ago.
        let pressed = input.tap || input.fire || input.jump;
        if pressed { self.hero.asked = [9.0; 5] }
        if t.rests > 0.0 {
            t.rests -= dt;
            if t.rests <= 0.0 {
                if t.hits >= t.need { self.done(t.job, None, f32::from(t.hits) / f32::from(t.hits + t.misses).max(1.0)); return }
                if t.good {
                    // The next mark, somewhere else than the needle is.
                    let half = t.room / 2.0;
                    let far = |s: f32| (s - t.needle).abs();
                    t.spot = (0..8).map(|_| self.rng.range(half, 1.0 - half)).max_by(|a, b| far(*a).min(NEXT_FAR).total_cmp(&far(*b).min(NEXT_FAR))).unwrap_or(0.5);
                }
                t.trail = [t.needle; SEEN_STEPS];
            }
        } else if pressed {
            t.good = t.trail.iter().chain([&t.needle]).any(|n| (n - t.spot).abs() <= t.room / 2.0);
            t.since = 0.0;
            if t.good {
                (t.hits, t.rests) = (t.hits + 1, RESTS_HIT);
                self.cue(t.job.sound());
            } else {
                (t.misses, t.rests) = (t.misses.saturating_add(1), RESTS_MISS);
                self.cue(Cue::Miss);
                self.make_noise(8.0);
            }
        } else {
            t.trail.rotate_right(1);
            t.trail[0] = t.needle;
            t.needle += t.way * t.pace * dt;
            if t.needle > 1.0 { t.needle = 2.0 - t.needle; t.way = -1.0 }
            if t.needle < 0.0 { t.needle = -t.needle; t.way = 1.0 }
        }
        self.task = Some(t);
    }

    // ---- Work that goes on by itself ----

    fn work_step(&mut self, input: &Input, dt: f32) {
        let Some(mut w) = self.work.take() else { return };
        let h = &self.hero;
        let again = (input.tap || input.other) && w.t > BEGUN;
        let busy = input.fire || input.melee || input.dodge || input.throw || input.jump;
        let stops = again || busy || h.down.is_some() || h.seat.is_some() || h.at.distance(w.from) > WALKS_OFF;
        // A song that is broken off was a song all the same.
        if stops { if w.job == Doing::Tune && w.part() > 0.4 { let part = w.part(); self.done(w.job, None, part) } else { self.cue(Cue::Back) } return }
        w.t += dt;
        w.beat += dt;
        if w.beat >= BEATS {
            w.beat -= BEATS;
            self.cue(w.job.sound());
            if w.job == Doing::Tune { self.make_noise(20.0) }
        }
        if w.t < w.long { self.work = Some(w); return }
        self.done(w.job, w.thing, 1.0);
    }

    /// How a door or a window is, in a word or two.
    pub fn gate_state(&self, c: IVec2, n: u16) -> String {
        let s = self.places.shut(c, n);
        if s.boards > 0 { format!("{} OF {BOARDS} BOARDS", s.boards) } else if s.broken { "BROKEN: ANYTHING GETS IN".into() } else if s.open { "OPEN".into() } else { "SHUT".into() }
    }
    /// Says how many ways into that house still have no board on them, now that this one has.
    fn says_what_is_open(&mut self, c: IVec2, n: u16) {
        let Some(k) = self.places.made.get(&c) else { return };
        let Some(g) = k.gates.get(usize::from(n)) else { return };
        let Some(home) = k.homes.get(usize::from(g.home)) else { return };
        let left = k.gates.iter().enumerate().filter(|(i, o)| *i != usize::from(n) && o.home == g.home && o.out != Vec3::ZERO && o.mid.y - home.min.y < GROUND_FLOOR && self.places.shut(c, *i as u16).boards == 0).count();
        self.toast(match left { 0 => "EVERY WAY IN IS BOARDED. NOTHING GETS IN QUIETLY.".into(), 1 => "ONE WAY IN STILL HAS NO BOARDS".into(), n => format!("{n} WAYS IN STILL HAVE NO BOARDS") });
    }

    /// One board more. Whether there is something to go on with.
    fn boards_up(&mut self, chunk: IVec2, gate: u16) -> bool {
        if self.places.made.get(&chunk).is_none_or(|k| usize::from(gate) >= k.gates.len()) { return false }
        let price = [BOARD_PRICE];
        if !self.pay(&price) { self.toast("NO BOARDS LEFT. HIT A TREE WITH YOUR BLADE: AN AXE IS BEST."); self.cue(Cue::Deny); return false }
        let health = BOARD_HEALTH * (1.0 + self.hero.perk(Perk::Carpenter)) * (1.0 + 0.05 * self.hero.skill(Skill::Homes));
        self.ask(Ask::Board { chunk, gate, health });
        // Taking a board off and putting it up again teaches nothing new.
        let taught = self.nailed.entry((chunk, gate)).or_default();
        if *taught < BOARDS { *taught += 1; self.learn(Skill::Homes, 4.0) }
        self.make_noise(14.0);
        // What was asked a moment ago may not be back yet: this many are up then, counting it.
        self.affords(&price)
    }

    fn done(&mut self, job: Doing, thing: Option<u64>, well: f32) {
        match job {
            Doing::Lock(c, n) => { self.learn(Skill::Scavenging, 16.0); self.search(c, n) }
            Doing::Fix(car, part) => {
                let cost = fix_price(usize::from(part));
                if let Some(why) = self.is_whole_already(job) { self.toast(why); self.cue(Cue::Deny); return }
                if !self.pay(&[cost]) { self.lack_beside(&[cost]); return }
                self.learn(Skill::Engines, 18.0);
                let by = (0.3 + 0.03 * self.hero.skill(Skill::Engines)) * (0.7 + 0.5 * well) * (1.0 + self.hero.boost(Boost::Fixes));
                self.ask(Ask::Fix { car, part, by });
                self.cue(Cue::Good);
            }
            Doing::Make(n) => self.make_it(n, well),
            Doing::Mend(slot) => {
                let Some(slot) = thing.and_then(|tag| self.slot_of(slot, tag)) else { self.toast("IT IS NOT HERE ANY MORE"); self.cue(Cue::Deny); return };
                if !self.pay(&[MENDS_WITH]) { self.lack_beside(&[MENDS_WITH]); return }
                let by = 0.35 + 0.35 * well + 0.02 * self.hero.skill(Skill::Craft);
                if let Some(w) = self.worn_mut(slot).and_then(Item::wear_mut) { *w = (*w - by).max(0.0) }
                self.learn(Skill::Craft, 9.0);
                self.cue(Cue::Good);
                self.hero.dress();
            }
            Doing::Tune => {
                let longer = self.hero.perk(Perk::Anthem) > 0.0;
                self.ask(Ask::Tune { good: well, longer });
                self.grow(8.0 * well);
            }
            Doing::Board(chunk, gate) => {
                let had = self.places.shut(chunk, gate).boards;
                if self.boards_up(chunk, gate) && had + 1 < BOARDS { self.work = Some(Work { job, thing, t: 0.0, long: job.seconds(), from: self.hero.at, beat: 0.0 }) } else { self.says_what_is_open(chunk, gate) }
            }
            Doing::TakeDown(chunk, id) => { self.ask(Ask::TakeDown { chunk, id }); self.cue(Cue::WoodBreak) }
            Doing::Pour(car) => self.pour(car),
            Doing::Pump(car, _) => { self.ask(Ask::Pump { car }); self.toast("A FULL TANK. GO ANYWHERE YOU LIKE."); self.cue(Cue::Good) }
            Doing::Fish(_) | Doing::Dig(_) => self.pastime_done(job, well),
            Doing::Darts(s) | Doing::Pool(s) => self.scored(s, well),
        }
    }

    // ---- The bench and the fire ----

    /// Seconds one of them takes in these hands: the more goes into it the longer, and the better one is the quicker.
    pub fn making_seconds(&self, job: Doing) -> f32 {
        let (skill, whole) = match job {
            Doing::Make(n) => { let r = &RECIPES[n]; (r.skill, MAKES_FROM + MAKES_EACH * f32::from(r.takes.iter().map(|h| h.many).sum::<u16>()) + if matches!(r.gives, Made::Heap(_)) { 0.0 } else { MAKES_GEAR }) }
            _ => (Skill::Craft, MENDS_FOR),
        };
        whole / self.making_haste(skill)
    }
    /// How many times as quick somebody is who is that good at it.
    pub fn making_haste(&self, skill: Skill) -> f32 { 1.0 + QUICKER * self.hero.skill(skill) }
    /// How many of something there is enough for, here and now.
    pub fn can_make(&self, n: usize) -> u16 {
        if self.cannot_make(n).is_some() { return 0 }
        RECIPES[n].takes.iter().map(|h| self.to_hand(h.what) / h.many.max(1)).min().unwrap_or(1).clamp(1, MADE_AT_ONCE)
    }
    /// Puts so many of something behind what is being made already. It is made while one stands there, whatever one looks at.
    pub fn makes(&mut self, job: Doing, many: u16) {
        let thing = match job {
            Doing::Mend(s) => {
                if let Some(why) = self.is_whole_already(job) { self.toast(why); self.cue(Cue::Deny); return }
                if !self.affords(&[MENDS_WITH]) { self.lack_beside(&[MENDS_WITH]); return }
                self.worn(s).map(Item::tag)
            }
            Doing::Make(n) => { if let Some(why) = self.cannot_make(n) { self.toast(why); self.cue(Cue::Deny); return } None }
            _ => return,
        };
        self.cue(Cue::Click);
        let same = self.making.iter_mut().find(|m| m.job == job);
        if let (Some(m), Doing::Make(_)) = (same, job) { m.left = (m.left + many).min(MADE_AT_ONCE); return }
        if self.making.len() >= MAKES_LINED_UP || self.making.iter().any(|m| m.job == job) { self.toast("ONE THING AFTER THE OTHER"); return }
        self.making.push(Making { job, thing, left: many.clamp(1, MADE_AT_ONCE), t: 0.0, long: self.making_seconds(job), beat: 0.0 });
    }
    /// Goes on with what is being made. Nothing of it is paid before it is done.
    pub(super) fn making_step(&mut self, dt: f32) {
        let Some(mut m) = self.making.first().cloned() else { return };
        if self.hero.down.is_some() || self.hero.seat.is_some() { self.making.clear(); return }
        let why = match m.job {
            Doing::Make(n) => self.cannot_make(n),
            _ => (!self.near_work().0).then(|| "AT A BENCH".into()),
        };
        if let Some(why) = why { self.making.remove(0); self.toast(why); self.cue(Cue::Deny); return }
        m.t += dt;
        m.beat += dt;
        if m.beat > BEATS { m.beat = 0.0; self.cue(m.job.sound()) }
        if m.t < m.long { self.making[0] = m; return }
        (m.t, m.left) = (0.0, m.left - 1);
        // So well as somebody does it who is that good at it, with luck.
        let skill = self.hero.skill(match m.job { Doing::Make(n) => RECIPES[n].skill, _ => Skill::Craft });
        let well = (WELL_FROM + WELL_EACH * skill + self.rng.range(0.0, WELL_LUCK)).min(1.0);
        m.long = self.making_seconds(m.job);
        let (job, thing) = (m.job, m.thing);
        if m.left == 0 { self.making.remove(0); } else { self.making[0] = m }
        self.done(job, thing, well);
    }

    /// Why something cannot be made, if it cannot.
    pub fn cannot_make(&self, n: usize) -> Option<String> {
        let r = &RECIPES[n];
        if self.hero.skill(r.skill) < f32::from(r.level) { return Some(format!("NEEDS {} {}", r.skill.name(), r.level)) }
        let (bench, fire) = self.near_work();
        if (r.place == Place::Bench && !bench) || (r.place == Place::Fire && !fire) { return Some(if r.place == Place::Bench { "AT A BENCH" } else { "OVER A FIRE" }.into()) }
        (!self.affords(r.takes)).then(|| "NOT ENOUGH FOR IT".into())
    }

    /// There is a bench near, and a fire.
    pub fn near_work(&self) -> (bool, bool) {
        let at = self.hero.at;
        let mut out = (false, false);
        for (c, k) in self.places.made.iter().filter(|(c, _)| (c.as_vec2() * 64.0 + 32.0).distance(xz(at)) < 60.0) {
            for (s, p) in &k.stations { if p.distance(at) < WORKS_WITHIN { match s { Station::Bench => out.0 = true, Station::Fire | Station::Stove => out.1 = true, _ => {} } } }
            for p in self.places.changed.get(c).iter().flat_map(|k| &k.placed) { if p.at.distance(at) < WORKS_WITHIN { match p.what { Works::Bench => out.0 = true, Works::Fire if p.on => out.1 = true, _ => {} } } }
        }
        out
    }

    fn make_it(&mut self, n: usize, well: f32) {
        if let Some(why) = self.cannot_make(n) { self.toast(why); self.cue(Cue::Deny); return }
        let r = &RECIPES[n];
        self.pay(r.takes);
        let skill = self.hero.skill(r.skill);
        let level = self.hero.life.level.max(1);
        let luck = 1.0 + 0.22 * skill + 1.4 * well;
        match r.gives {
            Made::Heap(h) => {
                // A steady hand gets more out of the same.
                let more = 1.0 + if h.many > 1 { 0.02 * skill + if well > 0.95 { 0.2 } else { 0.0 } } else { 0.0 };
                let extra = u16::from(h.many == 1 && well > 0.95 && self.rng.chance(0.12 + 0.02 * skill));
                self.got(Loot::Heap(heap(h.what, (f32::from(h.many) * more) as u16 + extra)), Came::Made);
            }
            Made::Gun => { let mut rng = self.rng.fork(); let s = GunSeed::roll(&mut rng, level, luck); self.got(Loot::Item(Item::gun(s)), Came::Made) }
            Made::Fit => {
                // One that goes on something they have, if there is such a one.
                let mut rng = self.rng.fork();
                let mut fit = Fit::roll(&mut rng, luck);
                for _ in 0..FIT_TRIES { if self.gun_for(fit).is_some() { break } fit = Fit::roll(&mut rng, luck) }
                self.got(Loot::Item(Item::Fit { fit, id: rng.next_u64() as u32 }), Came::Made);
            }
            Made::Blade => { let mut rng = self.rng.fork(); let t = thing(&mut rng, level, luck, Rare::Plain, Some(1)); self.got(Loot::Item(t), Came::Made) }
            Made::Plate => { let mut rng = self.rng.fork(); let t = thing(&mut rng, level, luck, Rare::Plain, Some(2)); self.got(Loot::Item(t), Came::Made) }
        }
        let cost: u16 = r.takes.iter().map(|h| h.many).sum();
        self.learn(r.skill, 7.0 + f32::from(cost) * 1.2);
        self.cue(if r.place == Place::Fire { Cue::Sizzle } else { Cue::Craft });
    }

    // ---- What is worn and carried ----

    pub fn worn(&self, s: Slot) -> Option<&Item> {
        let l = &self.hero.life;
        match s { Slot::Gun(n) => l.guns.get(usize::from(n))?.as_ref(), Slot::Blade => Some(&l.blade), Slot::Plate => l.plate.as_ref(), Slot::Core => l.core.as_ref(), Slot::Bag(n) => l.bag.items.get(n) }
    }
    pub(super) fn worn_mut(&mut self, s: Slot) -> Option<&mut Item> {
        let l = &mut self.hero.life;
        match s { Slot::Gun(n) => l.guns.get_mut(usize::from(n))?.as_mut(), Slot::Blade => Some(&mut l.blade), Slot::Plate => l.plate.as_mut(), Slot::Core => l.core.as_mut(), Slot::Bag(n) => l.bag.items.get_mut(n) }
    }

    /// Puts something from the bag where it belongs. What was there goes into the bag.
    pub fn wear(&mut self, n: usize, hand: u8) {
        let l = &mut self.hero.life;
        if n >= l.bag.items.len() { return }
        // A part is hung on the gun it goes on.
        if let Item::Fit { fit, .. } = l.bag.items[n] {
            if let Some(s) = self.gun_for(fit) { self.hang(s, n); } else { self.toast("IT GOES ON NEITHER OF YOUR GUNS"); self.cue(Cue::Deny) }
            return;
        }
        let i = l.bag.items.remove(n);
        // A blow is struck with what it was begun with, or not at all.
        if matches!(i, Item::Gun { .. } | Item::Blade { .. }) && matches!(self.hero.now, Do::Strike { .. }) { self.hero.begin(Do::Stand) }
        let l = &mut self.hero.life;
        let old = match i {
            Item::Gun { .. } => l.guns[usize::from(hand.min(1))].replace(i),
            Item::Blade { .. } => Some(std::mem::replace(&mut l.blade, i)),
            Item::Plate { .. } => l.plate.replace(i),
            Item::Core { .. } => l.core.replace(i),
            Item::Fit { .. } => None,
        };
        if let Some(o) = old { l.bag.items.insert(n.min(l.bag.items.len()), o) }
        if matches!(i, Item::Gun { .. }) { l.hand = Hand::Gun(hand.min(1)); self.hero.arms.other_gun() }
        self.hero.dress();
        self.cue(Cue::Swap);
    }

    /// Takes something out of the bag.
    pub fn take_out(&mut self, n: usize) -> Option<Item> {
        let b = &mut self.hero.life.bag;
        (n < b.items.len()).then(|| b.items.remove(n))
    }
    /// Throws something down for somebody else to pick up.
    pub fn toss(&mut self, n: usize) {
        let Some(item) = self.take_out(n) else { return };
        let vel = self.hero.dir() * 4.0 + Vec3::Y * 2.0;
        let at = self.before_a_wall(self.hero.eye() + self.hero.dir() * 0.4);
        self.ask(Ask::Toss { at, vel, item });
        self.cue(Cue::Whoosh);
    }
    /// The same for part of a heap.
    pub fn toss_heap(&mut self, what: Stuff, many: u16) {
        let many = many.min(self.hero.life.bag.has(what));
        if many == 0 { self.cue(Cue::Deny); return }
        self.hero.life.bag.pay(&[heap(what, many)]);
        let at = self.hero.eye() + self.hero.dir() * 2.6;
        let at = self.before_a_wall(at);
        self.ask(Ask::Leave { at, heaps: vec![heap(what, many)] });
        self.cue(Cue::Whoosh);
    }
    /// Takes something apart.
    pub fn scrap(&mut self, n: usize) {
        if self.is_to_stay(n) { return }
        // What hangs on a gun is worth keeping, and so are the rounds in it.
        self.strip(Slot::Bag(n));
        let Some(item) = self.take_out(n) else { return };
        let more = 1.0 + 0.5 * self.hero.perk(Perk::Tinkerer);
        let mut left: Vec<Heap> = item.scrap().into_iter().map(|h| heap(h.what, (f32::from(h.many) * more) as u16)).collect();
        if let Item::Gun { seed, loaded, .. } = item { left.push(heap(seed.build().ammo, loaded)) }
        self.pockets(&left);
        self.learn(Skill::Craft, 6.0);
        self.cue(Cue::Break);
    }
    /// Whether that is marked to be kept, which is said.
    fn is_to_stay(&mut self, n: usize) -> bool {
        let b = &self.hero.life.bag;
        let stays = b.items.get(n).is_some_and(|i| b.is_kept(i));
        if stays { self.toast("YOU MARKED THAT TO KEEP"); self.cue(Cue::Deny) }
        stays
    }
    /// Learns one of the perks, if there is a point to spend.
    pub fn choose_perk(&mut self, p: Perk) -> bool {
        let l = &mut self.hero.life;
        if l.points == 0 || l.perks.contains(&p) || !p.is_open(&l.perks) { self.cue(Cue::Deny); return false }
        l.points -= 1;
        l.perks.push(p);
        self.cue(Cue::Perk);
        true
    }

    // ---- People ----

    fn talk(&mut self, chunk: IVec2, n: u16) {
        let Some(p) = self.places.made.get(&chunk).and_then(|k| k.people.get(usize::from(n))).cloned() else { return };
        let say = (self.steps / 90 + u64::from(p.seed)) as usize % CHATTER.len();
        self.news.push(News::Speech { at: p.at + Vec3::Y * 2.1, words: CHATTER[say].into() });
        match p.job {
            Job::Trader | Job::Cook => self.opens(Page::Shop { chunk, person: n }),
            Job::Mechanic => {
                let at = p.at;
                let car = self.cars.iter().filter(|c| c.at.distance(at) < 45.0).min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at))).map(|c| c.id);
                if let Some(c) = car { self.opens(Page::Car(c)) } else { self.toast("BRING ME SOMETHING WITH WHEELS") }
            }
            Job::Teacher => self.opens(Page::Teacher),
            Job::Keeper => self.opens(Page::Quests(p.at)),
            Job::Friend => {
                let friends = self.foes.iter().filter(|f| f.side == Side::Friend).count();
                if friends >= super::fair::FRIENDS { self.toast("YOU HAVE ALL THE COMPANY YOU CAN LOOK AFTER"); return }
                let cost = [heap(Stuff::Token, HIRE)];
                if !self.hero.life.bag.pay(&cost) { self.lack(&cost); return }
                self.ask(Ask::Hire { at: p.at, name: p.name });
            }
            Job::Resident => {}
        }
    }

    /// What a trader has today: things, parts for guns, and heaps, each with what it costs.
    pub fn stock(&self, chunk: IVec2, person: u16) -> Vec<(Loot, u32)> {
        let Some(k) = self.places.made.get(&chunk) else { return Vec::new() };
        let Some(p) = k.people.get(usize::from(person)) else { return Vec::new() };
        let mut rng = Rng::new(chunk_seed(u64::from(p.seed) ^ u64::from(self.day()) << 20, chunk));
        let level = level_at(xz(p.at)).max(self.hero.life.level.saturating_sub(1)).max(1);
        let heaps: &[(Stuff, u16)] = if p.job == Job::Cook { &[(Stuff::Stew, 1), (Stuff::Cocoa, 1), (Stuff::Bread, 1), (Stuff::Skewer, 1), (Stuff::Thermos, 1), (Stuff::Tin, 2), (Stuff::Grain, 3)] } else { &[(Stuff::Light, 30), (Stuff::Heavy, 20), (Stuff::Shell, 10), (Stuff::Cell, 24), (Stuff::Patch, 1), (Stuff::Wood, 10), (Stuff::Fuel, 5), (Stuff::Parts, 2), (Stuff::Flare, 2), (Stuff::Battery, 1), (Stuff::Ticket, 1), (Stuff::Fuse, 1)] };
        let mut out: Vec<(Loot, u32)> = heaps.iter().map(|(s, n)| (Loot::Heap(heap(*s, *n)), (s.facts().worth * u32::from(*n) * 3).div_ceil(2))).collect();
        let asks = self.hero.spared(Boost::Buys);
        for s in &mut out { s.1 = ((s.1 as f32 * asks).ceil() as u32).max(1) }
        if p.job != Job::Cook {
            for i in 0..THINGS {
                let t = thing(&mut rng, level, 1.6 + 0.2 * f32::from(self.fire_step()), if i == 0 { Rare::Fine } else { Rare::Plain }, match i { 0..=3 => Some(0), 4 => Some(1), 5 => Some(2), _ => Some(4) });
                let sold = self.bought.get(&(chunk.x, chunk.y, person * 16 + i)) == Some(&self.day());
                if !sold { out.push((Loot::Item(t), ((t.worth() * 3).min(ASKS_MOST) as f32 * asks) as u32)) }
            }
        }
        out
    }

    pub fn buy(&mut self, chunk: IVec2, person: u16, n: usize) {
        let stock = self.stock(chunk, person);
        let Some((l, cost)) = stock.get(n).copied() else { return };
        // Before anything is paid: it would only lie on the floor.
        let bag = &self.hero.life.bag;
        let full = match l { Loot::Item(_) => bag.is_full().then(|| BAG_FULL.into()), Loot::Heap(h) => (bag.room(h.what) < h.many).then(|| format!("YOU CANNOT CARRY MORE {}", h.what.name())) };
        if let Some(why) = full { self.toast(why); self.cue(Cue::Deny); return }
        let cost = [heap(Stuff::Token, cost.min(ASKS_MOST) as u16)];
        if !self.hero.life.bag.pay(&cost) { self.lack(&cost); return }
        if let Loot::Item(_) = l {
            // Which of them it was: the same list, with what is gone left in.
            let day = self.day();
            let heaps = stock.iter().filter(|s| matches!(s.0, Loot::Heap(_))).count();
            let mut left = n - heaps;
            for i in 0..THINGS {
                let key = (chunk.x, chunk.y, person * 16 + i);
                if self.bought.get(&key) == Some(&day) { continue }
                if left == 0 { self.bought.insert(key, day); break }
                left -= 1;
            }
        }
        self.cue(Cue::Coin);
        self.got(l, Came::Made);
    }
    /// What a shop gives this one for a thing, and for a heap: whoever talks well gets more.
    pub fn item_pays(&self, i: &Item) -> u16 { self.talked_up(item_fetches(i)) }
    /// The same for a heap.
    pub fn heap_pays(&self, what: Stuff, many: u16) -> u16 { self.talked_up(heap_fetches(what, many)) }
    fn talked_up(&self, pays: u16) -> u16 { (f32::from(pays) * (1.0 + self.hero.boost(Boost::Sells))).min(9999.0) as u16 }

    /// Sells a thing, and says whether it did.
    pub fn sell(&mut self, n: usize) -> bool {
        let Some(pays) = self.hero.life.bag.items.get(n).map(|i| self.item_pays(i)) else { return false };
        if self.is_to_stay(n) || !self.can_take_pay(pays) { return false }
        self.hero.life.bag.items.remove(n);
        self.hero.life.bag.put(heap(Stuff::Token, pays));
        self.cue(Cue::Coin);
        true
    }
    /// Nobody sells anything for tokens they cannot carry.
    fn can_take_pay(&mut self, pays: u16) -> bool {
        let can = self.hero.life.bag.room(Stuff::Token) >= pays;
        if !can { self.toast("YOU CANNOT CARRY MORE TOKENS"); self.cue(Cue::Deny) }
        can
    }
    pub fn sell_heap(&mut self, what: Stuff, many: u16) {
        let many = many.min(self.hero.life.bag.has(what));
        if many == 0 || what == Stuff::Token { self.cue(Cue::Deny); return }
        let pays = self.heap_pays(what, many);
        if pays == 0 { self.toast(if what.facts().worth == 0 { "NOBODY HERE WOULD TOUCH IT" } else { "NOT WORTH A TOKEN. BRING MORE OF IT." }); self.cue(Cue::Deny); return }
        if !self.can_take_pay(pays) { return }
        self.hero.life.bag.pay(&[heap(what, many)]);
        self.hero.life.bag.put(heap(Stuff::Token, pays));
        self.cue(Cue::Coin);
    }
    /// What a lesson costs today, if there is still one to be had.
    pub fn lesson(&self) -> Option<u16> {
        (self.taught != self.day() + 1).then(|| 30 + 10 * u16::from(self.hero.life.level))
    }
    pub fn take_lesson(&mut self, s: Skill) {
        let Some(cost) = self.lesson() else { self.toast("ENOUGH FOR ONE DAY"); self.cue(Cue::Deny); return };
        if self.hero.life.skills[s as usize].0 >= crate::data::skills::SKILL_MOST { self.toast("THERE IS NOTHING LEFT TO TEACH YOU ABOUT THAT"); self.cue(Cue::Deny); return }
        if !self.hero.life.bag.pay(&[heap(Stuff::Token, cost)]) { self.lack(&[heap(Stuff::Token, cost)]); return }
        self.taught = self.day() + 1;
        let by = crate::data::skills::skill_next(self.hero.life.skills[s as usize].0) * 0.8;
        self.learn(s, by);
        self.cue(Cue::Good);
    }
    /// What the mechanic wants for all of it.
    pub fn service_price(&self, car: u32) -> Option<u16> {
        let c = self.cars.iter().find(|c| c.id == car)?;
        let near = self.places.made.values().flat_map(|k| &k.people).any(|p| p.job == Job::Mechanic && p.at.distance(c.at) < 45.0);
        near.then(|| (20.0 + c.parts.iter().map(|p| (1.0 - p) * 45.0).sum::<f32>() + (c.kind.facts().tank - c.fuel)) as u16)
    }
    pub fn service(&mut self, car: u32) {
        let Some(cost) = self.service_price(car) else { return };
        if self.cars.iter().any(|c| c.id == car && c.parts.iter().all(|p| *p >= AS_NEW) && c.kind.facts().tank - c.fuel < TANK_FULL) { self.toast("NOTHING IS WRONG WITH IT"); self.cue(Cue::Deny); return }
        if !self.hero.life.bag.pay(&[heap(Stuff::Token, cost)]) { self.lack(&[heap(Stuff::Token, cost)]); return }
        self.ask(Ask::Service { car });
        self.cue(Cue::Good);
    }
    /// Begins to fill it up: at a pump that is near, or out of one's own cans.
    pub fn refuel(&mut self, car: u32) {
        let Some(c) = self.cars.iter().find(|c| c.id == car) else { return };
        if c.kind.facts().tank - c.fuel < TANK_FULL { self.toast("THE TANK IS FULL"); self.cue(Cue::Deny); return }
        if let Some(pump) = self.pump_by(c.at) { self.begin(Doing::Pump(car, pump)) }
        else if self.hero.life.bag.has(Stuff::Fuel) == 0 { self.lack(&[heap(Stuff::Fuel, 1)]) }
        else { self.begin(Doing::Pour(car)) }
    }
    /// All of one's fuel that fits.
    fn pour(&mut self, car: u32) {
        let Some(room) = self.cars.iter().find(|c| c.id == car).map(|c| c.kind.facts().tank - c.fuel) else { return };
        let have = self.hero.life.bag.has(Stuff::Fuel).min((room - TANK_FULL).ceil().max(0.0) as u16);
        if have == 0 { return }
        self.hero.life.bag.pay(&[heap(Stuff::Fuel, have)]);
        self.ask(Ask::Refuel { car, litres: f32::from(have) });
        self.toast(format!("{have} LITRES GO IN"));
        self.cue(Cue::Good);
    }

    /// Mends a part. Whoever was too late has what it took back.
    pub(super) fn fixed(&mut self, who: Who, car: u32, part: u8, by: f32) {
        let part = usize::from(part);
        let broken = self.cars.iter_mut().find(|c| c.id == car).and_then(|c| { c.used = true; c.parts.get_mut(part) }).filter(|p| **p < 1.0);
        if let Some(p) = broken { *p = (*p + by).min(1.0) } else { self.tell_one(who, Tell::Refund(vec![fix_price(part)])) }
        self.show_car(car);
    }
    /// Fills it up. Cans that are not needed any more go back unopened.
    pub(super) fn filled(&mut self, who: Who, car: u32, litres: f32) {
        let mut left = litres;
        if let Some(c) = self.cars.iter_mut().find(|c| c.id == car) {
            c.used = true;
            let goes_in = litres.min(c.kind.facts().tank - c.fuel).max(0.0);
            c.fuel += goes_in;
            left -= goes_in;
        }
        if left >= 1.0 { self.tell_one(who, Tell::Refund(vec![heap(Stuff::Fuel, left as u16)])) }
        self.show_car(car);
    }

    // ---- Doors, boards and what is put up. On the machine that keeps the world ----

    pub(super) fn swing_gate(&mut self, c: IVec2, n: u16) {
        let mut s = self.places.shut(c, n);
        if s.broken || s.boards > 0 { return }
        s.open = !s.open;
        let at = super::path::gate_at(&self.places, c, n).unwrap_or(self.hero.at);
        self.change(c, |k| { k.gates.insert(n, s); });
        self.tell(Tell::Cue { cue: if s.open { Cue::DoorOpen } else { Cue::DoorShut }, at });
    }
    pub(super) fn board(&mut self, who: Who, c: IVec2, n: u16, health: f32) {
        let mut s = self.places.shut(c, n);
        let Some(g) = self.places.made.get(&c).map(|k| k.gates[usize::from(n)]) else { return };
        if s.boards >= BOARDS { self.tell_one(who, Tell::Refund(vec![BOARD_PRICE])); return }
        // What was outermost until now is kept for when it is that again.
        if s.boards > 0 {
            let below = self.boarded.entry((c.x, c.y, n)).or_default();
            below.resize(usize::from(s.boards) - 1, BOARD_HEALTH);
            below.push(s.health);
        }
        s.boards += 1;
        s.open = false;
        s.health = health.clamp(1.0, BOARD_HEALTH * 6.0);
        self.change(c, |k| { k.gates.insert(n, s); });
        self.tell(Tell::Cue { cue: Cue::Hammer, at: g.mid });
        self.did_deed(super::pastime::Deed::Board, 1);
    }
    /// How much the board holds that is outermost now, when so many are left.
    fn board_below(&mut self, c: IVec2, n: u16, left: u8) -> f32 {
        let Some(below) = self.boarded.get_mut(&(c.x, c.y, n)) else { return BOARD_HEALTH };
        below.truncate(usize::from(left));
        let holds = if below.len() == usize::from(left) { below.pop() } else { None };
        if below.is_empty() { self.boarded.remove(&(c.x, c.y, n)); }
        holds.unwrap_or(BOARD_HEALTH)
    }
    pub(super) fn unboard(&mut self, who: Who, c: IVec2, n: u16) {
        let mut s = self.places.shut(c, n);
        let Some(g) = self.places.made.get(&c).map(|k| k.gates[usize::from(n)]) else { return };
        if s.boards == 0 { return }
        s.boards -= 1;
        s.health = self.board_below(c, n, s.boards);
        self.change(c, |k| { k.gates.insert(n, s); });
        self.tell(Tell::Cue { cue: Cue::WoodBreak, at: g.mid });
        self.tell_one(who, Tell::Refund(vec![heap(Stuff::Wood, 1)]));
    }
    /// Somebody beats on it.
    pub(super) fn batter(&mut self, c: IVec2, n: u16, harm: f32, ours: bool) {
        let mut s = self.places.shut(c, n);
        let Some(g) = self.places.made.get(&c).and_then(|k| k.gates.get(usize::from(n))).copied() else { return };
        if !s.shut() || !harm.is_finite() { return }
        s.health -= harm;
        let mut cue = Cue::WoodHit;
        if s.health <= 0.0 {
            if s.boards > 0 { s.boards -= 1; s.health = if s.boards > 0 { self.board_below(c, n, s.boards) } else { 20.0 }; cue = Cue::WoodBreak; if s.boards == 0 && !g.door { s.broken = true } } else { s.broken = true; s.health = 0.0; cue = if g.door { Cue::WoodBreak } else { Cue::Glass } }
        } else if !g.door && s.boards == 0 { cue = Cue::Glass }
        self.change(c, |k| { k.gates.insert(n, s); });
        self.tell(Tell::Cue { cue, at: g.mid });
        if ours { self.heard(g.mid, 16.0) }
    }

    /// Where something would stand: in front, on a grid of its own, and whether there is room.
    pub fn would_stand(&self, what: Works, turn: u8) -> (Vec3, bool) {
        let h = &self.hero;
        let f = what.facts();
        let ahead = super::body::flat(h.yaw) * (1.7 + f.half[2].max(f.half[0]) * 0.6);
        let to = h.eye() + Vec3::new(ahead.x, 0.0, ahead.y);
        let grid = |v: f32, s: f32| (v / s).round() * s;
        let structural = matches!(what, Works::Wall | Works::Doorway | Works::Window | Works::Floor | Works::Steps | Works::Roof);
        let mut at = if structural {
            // Walls stand on the edges of squares of two metres, floors in the middle of them.
            let edge = matches!(what, Works::Wall | Works::Doorway | Works::Window);
            let (ox, oz) = if edge { if turn.is_multiple_of(2) { (0.0, 1.0) } else { (1.0, 0.0) } } else { (0.0, 0.0) };
            Vec3::new(grid(to.x - ox, 2.0) + ox, 0.0, grid(to.z - oz, 2.0) + oz)
        } else { Vec3::new(grid(to.x, 0.25), 0.0, grid(to.z, 0.25)) };
        let floor = self.places.support(Vec3::new(at.x, h.at.y + 0.5, at.z), 0.3, 0.9);
        at.y = match what {
            Works::Roof | Works::Floor if h.pitch > 0.12 => h.at.y + 2.8 + 2.0 * f.half[1],
            Works::Floor => floor + 0.12,
            _ => floor,
        };
        let taken = self.places.changed.values().flat_map(|k| &k.placed).filter(|p| p.at.distance(at) < 3.0).any(|p| same_place(p, what, at, turn) || (!structural && !matches!(p.what, Works::Floor | Works::Roof | Works::Rug) && p.at.distance(at) < 0.6));
        let half = if turn.is_multiple_of(2) { (f.half[0], f.half[2]) } else { (f.half[2], f.half[0]) };
        let (dx, dz) = (h.at.x - at.x, h.at.z - at.z);
        let on_me = f.solid && dx.abs() < half.0 + 0.3 && dz.abs() < half.1 + 0.3 && !matches!(what, Works::Floor | Works::Roof);
        // Nor on somebody else, nor through a car.
        let stands_up = f.solid && !matches!(what, Works::Floor | Works::Roof);
        let over = |p: Vec3, wide: f32, high: f32| stands_up && (p.x - at.x).abs() < half.0 + wide && (p.z - at.z).abs() < half.1 + wide && p.y < at.y + 2.0 * f.half[1] && p.y + high > at.y + STEPS_OVER;
        let on_them = self.mates.iter().any(|m| over(m.at, BODY_WIDE, BODY_HIGH)) || self.places.at(at).is_some_and(|k| k.people.iter().any(|p| over(p.at, BODY_WIDE, BODY_HIGH)));
        let on_car = stands_up && self.cars.iter().any(|c| {
            let (to, c_half) = (at + Vec3::Y * f.half[1] - c.at, c.half());
            // How far it is from the middle of the car, along it and across.
            let (ahead, d) = (super::body::flat(c.yaw), xz(to));
            let (along, across) = (d.dot(ahead).abs(), d.dot(glam::Vec2::new(-ahead.y, ahead.x)).abs());
            let reach = |way: glam::Vec2| way.x.abs() * half.0 + way.y.abs() * half.1;
            along < c_half.z + reach(ahead) && across < c_half.x + reach(glam::Vec2::new(-ahead.y, ahead.x)) && to.y.abs() < c_half.y * 2.0 + f.half[1]
        });
        // What is put down by hand is put where one can reach, and not behind a wall.
        let eye = h.eye();
        let in_reach = structural || [STEPS_OVER, 2.0 * f.half[1]].iter().any(|y| self.places.sees(eye, at + Vec3::Y * y.max(STEPS_OVER)));
        let room = structural || self.places.blocked(at + Vec3::Y * 0.35, half.0.min(half.1).min(0.4), 0.5).is_none();
        (at, !taken && !on_me && !on_them && !on_car && in_reach && room && (at.y - h.at.y).abs() < 3.4)
    }

    /// Puts it up.
    pub fn put_up(&mut self, what: Works, turn: u8) -> bool {
        let (at, room) = self.would_stand(what, turn);
        if self.hero.down.is_some() || self.hero.seat.is_some() { self.toast(if self.hero.seat.is_some() { "GET OUT FIRST" } else { "NOT WHILE YOU ARE DOWN" }); self.cue(Cue::Deny); return false }
        if !room { self.toast("NO ROOM FOR IT THERE"); self.cue(Cue::Deny); return false }
        if !self.pay(what.facts().takes) { self.lack_beside(what.facts().takes); return false }
        self.ask(Ask::Place { what, at, turn });
        self.learn(Skill::Homes, 5.0 + what.facts().takes.iter().map(|h| f32::from(h.many)).sum::<f32>() * 0.6);
        true
    }

    pub(super) fn place(&mut self, who: Who, what: Works, at: Vec3, turn: u8) {
        let c = chunk_of(at);
        let f = what.facts();
        let full = self.places.changed.get(&c).is_some_and(|k| k.placed.len() >= 400);
        // Two can put up the same in the same place at the same moment: one of them has it back.
        let there = self.places.changed.get(&c).is_some_and(|k| k.placed.iter().any(|p| same_place(p, what, at, turn)));
        if full || there || !at.is_finite() {
            self.tell_one(who, Tell::Refund(f.takes.to_vec()));
            self.tell_one(who, Tell::Toast(if there { "IT STANDS THERE ALREADY. YOU HAVE YOURS BACK." } else { "TOO MUCH STANDS HERE. YOU HAVE IT BACK." }.into()));
            return;
        }
        let id = self.new_id();
        let on = matches!(what, Works::Fire | Works::Lamp);
        let builds = 1.0 + if who == self.me { self.hero.boost(Boost::Builds) } else { self.mates.iter().find(|m| m.id == who).map_or(0.0, |m| m.pose.builds.clamp(0.0, 2.0)) };
        self.change(c, |k| k.placed.push(Placed { id, what, at, turn: turn % 4, health: f.health * builds, on, heaps: Vec::new(), items: Vec::new() }));
        self.tell(Tell::Cue { cue: Cue::Hammer, at });
    }
    pub(super) fn take_down(&mut self, who: Who, c: IVec2, id: u32) {
        let Some(p) = self.places.changed.get(&c).and_then(|k| k.placed.iter().find(|p| p.id == id)).cloned() else { return };
        self.change(c, |k| k.placed.retain(|p| p.id != id));
        self.tell_one(who, Tell::Refund(p.what.facts().takes.iter().map(|h| heap(h.what, h.many * 3 / 4)).filter(|h| h.many > 0).collect()));
        self.spill(&p);
    }
    fn spill(&mut self, p: &Placed) {
        for h in &p.heaps { self.throw_back(Loot::Heap(*h), p.at + Vec3::Y * 0.5, 1.0) }
        for i in &p.items { self.throw_back(Loot::Item(*i), p.at + Vec3::Y * 0.5, 1.0) }
    }
    pub(super) fn damage(&mut self, c: IVec2, id: u32, harm: f32) {
        let Some(p) = self.places.changed.get(&c).and_then(|k| k.placed.iter().find(|p| p.id == id)).cloned() else { return };
        if harm <= 0.0 || !harm.is_finite() { return }
        let gone = p.health <= harm;
        self.change(c, |k| if gone { k.placed.retain(|p| p.id != id) } else if let Some(p) = k.placed.iter_mut().find(|p| p.id == id) { p.health -= harm });
        self.tell(Tell::Cue { cue: if gone { Cue::WoodBreak } else { Cue::WoodHit }, at: p.at });
        if gone { self.spill(&p) }
    }

    /// Turrets shoot, spikes bite, engines drink.
    pub(super) fn works_step(&mut self, _dt: f32) {
        if !self.steps.is_multiple_of(24) { return }
        let near: Vec<IVec2> = self.places.changed.iter().filter(|(c, k)| !k.placed.is_empty() && self.everybody().any(|p| xz(p).distance(c.as_vec2() * 64.0 + 32.0) < 110.0)).map(|(c, _)| *c).collect();
        for c in near {
            let placed = self.places.changed[&c].placed.clone();
            for p in &placed {
                match p.what {
                    Works::Spikes => {
                        let hit: Vec<u32> = self.foes.iter().filter(|f| f.alive() && f.wild() && f.kind.aloft() == 0.0 && (f.at - p.at).abs().cmplt(Vec3::new(1.1, 0.8, 1.1)).all()).map(|f| f.id).collect();
                        for id in &hit { self.hits_foe(0, *id, 26.0 * super::foe::Foe::strength(self.party_level()).powf(1.4)) }
                        if !hit.is_empty() { self.damage(c, p.id, 4.0 * hit.len() as f32) }
                    }
                    Works::Turret => {
                        let from = p.at + Vec3::Y * 1.15;
                        let Some((id, at)) = self.foes.iter().filter(|f| f.alive() && f.wild() && f.awake() && f.at.distance(p.at) < 19.0).filter(|f| self.places.sees(from + (f.middle() - from).normalize_or_zero() * 0.6, f.middle())).min_by(|a, b| a.at.distance(p.at).total_cmp(&b.at.distance(p.at))).map(|f| (f.id, f.middle())) else { continue };
                        let Some((c, chest)) = self.fed_from(p.at) else { continue };
                        // One in four is written down: the chunk is told about each time.
                        if self.rng.chance(0.25) { self.change(c, |k| if let Some(h) = k.placed.iter_mut().find(|k| k.id == chest).and_then(|k| k.heaps.iter_mut().find(|h| h.what == Stuff::Light)) { h.many = h.many.saturating_sub(4) }) }
                        self.tell(Tell::Fired { who: 200, from, to: at, gun: TURRET });
                        self.heard(from, 40.0);
                        let harm = 15.0 * crate::data::guns::PER_LEVEL.powi(i32::from(self.party_level()) - 1) * (1.0 + self.turrets_near(p.at));
                        self.hits_foe(0, id, harm);
                    }
                    Works::Generator if p.on => {
                        if self.steps.is_multiple_of(480) { self.heard(p.at, 34.0) }
                        if self.rng.chance(0.4 / 75.0) {
                            let id = p.id;
                            self.change(c, |k| if let Some(p) = k.placed.iter_mut().find(|p| p.id == id) {
                                if let Some(h) = p.heaps.iter_mut().find(|h| h.what == Stuff::Fuel && h.many > 0) { h.many -= 1 }
                                if !p.heaps.iter().any(|h| h.what == Stuff::Fuel && h.many > 0) { p.on = false; p.heaps.clear() }
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// How much harder turrets there hit, for who is near them.
    fn turrets_near(&self, at: Vec3) -> f32 {
        const LIKED_WITHIN: f32 = 40.0;
        let others = self.mates.iter().filter(|m| m.at.distance(at) < LIKED_WITHIN).map(|m| m.pose.turrets.clamp(0.0, 1.0));
        others.chain((self.hero.at.distance(at) < LIKED_WITHIN).then(|| self.hero.boost(Boost::Turrets))).fold(0.0, f32::max)
    }

    /// The nearest chest with light rounds in it, on either side of where one piece of the land ends.
    pub fn fed_from(&self, at: Vec3) -> Option<(IVec2, u32)> {
        let here = chunk_of(at);
        let near = (-1..=1).flat_map(|x| (-1..=1).map(move |z| here + IVec2::new(x, z))).filter_map(|c| Some((c, self.places.changed.get(&c)?)));
        near.flat_map(|(c, k)| k.placed.iter().map(move |p| (c, p)))
            .filter(|(_, p)| p.what == Works::Chest && p.at.distance(at) < FEEDS && p.heaps.iter().any(|h| h.what == Stuff::Light && h.many > 0))
            .min_by(|a, b| a.1.at.distance(at).total_cmp(&b.1.at.distance(at)))
            .map(|(c, p)| (c, p.id))
    }

    /// How many kinds of things that make a home stand around a place.
    pub fn home_at(&self, at: Vec3) -> u8 {
        let c = chunk_of(at);
        let near = (-1..=1).flat_map(|x| (-1..=1).map(move |z| c + IVec2::new(x, z))).filter_map(|c| self.places.changed.get(&c)).flat_map(|k| &k.placed);
        near.filter(|p| p.what.cosy() && p.at.distance(at) < super::game::HOME_REACHES).fold(0_u32, |all, p| all | 1 << p.what as u32).count_ones() as u8
    }
    /// Tokens a stall there takes in over one night. Several side by side have the same customers.
    pub fn sells(&self, at: Vec3) -> u16 {
        let c = chunk_of(at);
        let near = (-1..=1).flat_map(|x| (-1..=1).map(move |z| c + IVec2::new(x, z))).filter_map(|c| self.places.changed.get(&c)).flat_map(|k| &k.placed);
        let many = near.filter(|p| p.what == Works::Stall && p.at.distance(at) < STALLS_APART).count().max(1) as u16;
        (STALL_SELLS.0 + STALL_SELLS.1 * u16::from(self.home_at(at))) / many
    }
    /// A loudspeaker somebody put up themselves, right there.
    pub fn own_speaker(&self, at: Vec3) -> Option<Vec3> {
        self.places.changed.get(&chunk_of(at))?.placed.iter().find(|p| p.what == Works::Speaker && p.at.distance(at) < 4.0).map(|p| p.at)
    }

    /// What grows, grows in the night, and what sells is sold.
    pub(super) fn ripen(&mut self) {
        let stalls: Vec<(IVec2, u32, Vec3)> = self.places.changed.iter().flat_map(|(c, k)| k.placed.iter().filter(|p| p.what == Works::Stall).map(|p| (*c, p.id, p.at))).collect();
        for (c, id, at) in stalls {
            let sells = self.sells(at);
            self.change(c, |k| if let Some(p) = k.placed.iter_mut().find(|p| p.id == id) { let have: u16 = p.heaps.iter().map(|h| h.many).sum(); p.heaps = vec![heap(Stuff::Token, (have + sells).min(sells * STALL_NIGHTS))] });
        }
        let all: Vec<IVec2> = self.places.changed.iter().filter(|(_, k)| k.placed.iter().any(|p| p.what == Works::Planter)).map(|(c, _)| *c).collect();
        for c in all { self.change(c, |k| for p in k.placed.iter_mut().filter(|p| p.what == Works::Planter) { let have: u16 = p.heaps.iter().map(|h| h.many).sum(); p.heaps = vec![heap(Stuff::Shroom, (have + 3).min(9))] }) }
    }
}

/// Tokens a stall takes in by night: on its own, and more for each thing of a home round it; how many nights of that go into its
/// tin; and metres within which two of them have the same customers.
const STALL_SELLS: (u16, u16) = (12, 9);
const STALL_NIGHTS: u16 = 3;
const STALLS_APART: f32 = 40.0;

/// The same already stands there, and the same way round.
fn same_place(p: &Placed, what: Works, at: Vec3, turn: u8) -> bool {
    p.what == what && p.at.distance(at) < 0.3 && p.turn % 2 == turn % 2
}
/// Metres somebody is wide, to one side, and high; and how high above the floor something may be to be
/// stepped over.
const BODY_WIDE: f32 = 0.3;
const BODY_HIGH: f32 = 1.75;
const STEPS_OVER: f32 = 0.35;
/// What it takes to clean and mend one thing.
pub const MENDS_WITH: Heap = Heap { what: Stuff::Scrap, many: 2 };
/// Metres from a turret in which a chest feeds it.
const FEEDS: f32 = 12.0;
/// Metres one sees out of a window.
const WINDOW_SHOWS: f32 = 40.0;
/// Steps a stove stays warm after somebody cooked on it.
const STOVE_STAYS: u64 = 60 * 90;

/// A fire that somebody put up, and that is lit: it is put out before it is taken down.
fn burns(p: &Placed) -> bool {
    p.what == Works::Fire && p.on
}

/// What a turret shoots with.
const TURRET: GunSeed = GunSeed { seed: 77, maker: crate::data::guns::Maker::Junction, kind: crate::data::guns::GunKind::Smg, rare: Rare::Plain, level: 1, worked: crate::data::fits::Worked::NOT };
