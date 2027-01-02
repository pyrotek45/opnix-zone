//! Cars, trucks and dirt bikes: how they go, slide, jump, drink, wear out and run things over. Driven
//! on the machine of whoever sits behind the wheel.

use super::{
    bag::Item,
    body::{Input, flat, xz},
    chunk::CarKind,
    foe::turn,
    game::{Ask, Blow, Game, News, Tell, Who},
    places::{Places, STEP as UP, What},
};
use crate::data::{cues::Cue, skills::{Boost, Perk, Skill}, stuff::{Element, Heap}};
use glam::{IVec2, Vec2, Vec3};
use oz_core::model::Paint;
pub use crate::data::cabins::{Board, Door, Hinge, Panel, Part, Space, Way};
use serde::{Deserialize, Serialize};

/// All there is to know of a kind.
pub struct Facts {
    pub name: &'static str,
    pub half: Vec3,
    /// Metres a second, every second, and the most it does.
    pub power: f32,
    pub top: f32,
    /// How well it holds the road, and how well it does without one.
    pub grip: f32,
    pub rough: f32,
    pub turn: f32,
    /// Litres.
    pub tank: f32,
    /// How much harder it hits than a small car.
    pub weight: f32,
    /// Where the hips of those who sit in it are: to the right, up, and back from the middle. The first one
    /// drives. More of each seat is in [`crate::data::cabins`].
    pub seats: &'static [Vec3],
    /// Kilograms that go in the back.
    pub boot: f32,
}

static FACTS: [Facts; 5] = [
    Facts { name: "HATCHBACK", half: Vec3::new(0.86, 0.86, 1.95), power: 8.5, top: 26.0, grip: 7.5, rough: 0.5, turn: 1.9, tank: 32.0, weight: 1.0, boot: 90.0, seats: &[Vec3::new(-0.385, 0.575, -0.10), Vec3::new(0.385, 0.575, -0.10), Vec3::new(-0.385, 0.62, 0.84), Vec3::new(0.385, 0.62, 0.84)] },
    Facts { name: "PICKUP", half: Vec3::new(0.98, 1.03, 2.45), power: 9.0, top: 25.0, grip: 6.6, rough: 0.82, turn: 1.6, tank: 50.0, weight: 1.5, boot: 220.0, seats: &[Vec3::new(-0.43, 0.895, -0.42), Vec3::new(0.43, 0.895, -0.42), Vec3::new(-0.665, 1.155, 0.72), Vec3::new(0.665, 1.155, 1.28)] },
    Facts { name: "VAN", half: Vec3::new(1.0, 1.1, 2.55), power: 6.8, top: 22.0, grip: 5.8, rough: 0.55, turn: 1.4, tank: 55.0, weight: 1.8, boot: 380.0, seats: &[Vec3::new(-0.47, 0.955, -1.0), Vec3::new(0.47, 0.955, -1.0), Vec3::new(-0.50, 0.93, 0.36), Vec3::new(0.50, 0.93, 0.36)] },
    Facts { name: "TRUCK", half: Vec3::new(1.2, 1.26, 3.7), power: 5.6, top: 20.0, grip: 5.4, rough: 0.75, turn: 1.1, tank: 110.0, weight: 3.4, boot: 900.0, seats: &[Vec3::new(-0.55, 1.345, -1.55), Vec3::new(0.55, 1.345, -1.55), Vec3::new(-0.86, 1.45, 0.30), Vec3::new(0.86, 1.45, 0.60)] },
    Facts { name: "DIRT BIKE", half: Vec3::new(0.4, 0.6, 1.1), power: 13.0, top: 29.0, grip: 7.0, rough: 1.0, turn: 2.5, tank: 11.0, weight: 0.4, boot: 15.0, seats: &[Vec3::new(0.0, 0.93, 0.20), Vec3::new(0.0, 0.98, 0.66)] },
];

impl CarKind {
    pub fn facts(self) -> &'static Facts {
        &FACTS[self as usize]
    }
}
/// Steps in which a train that has hit somebody's car does not hurt whoever sits in it again.
const TRAIN_AGAIN: u64 = 180;

/// Steps between two sounds of a horn that is held down: about as long as one lasts.
const HONK_STEPS: u64 = 36;
/// Metres a car's horn carries.
const HONK_CARRIES: f32 = 120.0;
/// Metres from which the train warns whoever is ahead of it, and steps from one warning to the next.
const TRAIN_WARNS: f32 = 130.0;
/// From how fast on (m/s) it warns, and how hard it hits at the most.
const TRAIN_MOVES: f32 = 4.0;
const TRAIN_HITS: f32 = 18.0;
const TRAIN_BLOWS: u64 = 60 * 8;
/// What can be worn out, in the order it is kept.
pub const PARTS: [&str; 4] = ["ENGINE", "TYRES", "BATTERY", "BODY"];
const ENGINE: usize = 0;
pub(super) const TYRES: usize = 1;
pub(super) const BATTERY: usize = 2;
pub(super) const BODY: usize = 3;
/// Below this it does not start.
pub(super) const DEAD: f32 = 0.08;
const DRINKS: f32 = 0.018;
const GRAVITY: f32 = 15.0;
/// The most that a full back takes of its pull, and a body that is in pieces of its top.
const LOAD_SLOWS: f32 = 0.30;
const DRAGS: f32 = 0.18;
/// How good a part is at which it is felt to be bad; how long an engine misses, and how long it runs between (s), at its worst and
/// just before it is well again; and how much of a turn of the wheel bad tyres pull aside.
pub const COUGHS_BELOW: f32 = 0.35;
const COUGH_SECONDS: f32 = 0.28;
const RUNS_BETWEEN: (f32, f32) = (0.7, 4.0);
const PULLS_ASIDE: f32 = 0.16;
/// What a body in pieces lets through to those inside, over what a whole one does.
const BODY_LETS_THROUGH: f32 = 0.9;
/// How stiff the springs are, how soon they come to rest, and how far they give.
const SPRING: f32 = 130.0;
const DAMPS: f32 = 19.0;
const SAGS: f32 = 0.34;
/// Metres over the ground at which the wheels are still on it.
const TOUCHES: f32 = 0.16;
/// The fastest a slope carries it up or down, in metres a second.
const CLIMBS: f32 = 11.0;
/// How soon it lies as the ground does.
const TILTS: f32 = 7.0;
/// How soon the wheel is over, and back.
const WHEEL_OVER: f32 = 4.5;
const WHEEL_BACK: f32 = 7.5;
/// Of its grip, what it bears sideways in a bend, in metres a second, every second.
const BEARS: f32 = 1.9;
/// How much of its speed something it hits gives back, and how soon it comes round along that.
const BOUNCES: f32 = 0.12;
const SCRAPES: f32 = 3.5;
/// Metres a second at which it comes out of what it is stuck in.
const COMES_OUT: f32 = 1.5;
/// Seconds the ice holds a small car; heavier ones less. A bike it holds for as long as that is quick.
const ICE_HOLDS: f32 = 1.7;
const ICE_LIGHT: f32 = 0.5;
const ICE_QUICK: f32 = 7.0;
/// Metres a second at which something sinks, and how deep it is when nobody stays in it.
const SINKS: f32 = 0.85;
const TOO_DEEP: f32 = 0.7;
/// Of life and of warmth, what a bath costs.
const BATH_HARM: f32 = 14.0;
const BATH_COLD: f32 = 45.0;
/// Metres a second from which a bump moves a car that stands there.
const PUSHES: f32 = 0.8;
/// Metres a second from which something in the way is run over.
const RAMS: f32 = 3.0;
/// Poise from which somebody is not run over but run into, and the most that counts of anybody's.
const STANDS_FAST: f32 = 12.0;
const HEAVIEST: f32 = 4.0;
/// From the hips of somebody who sits to their neck, along their back, and from there to their eyes.
const NECK: f32 = 0.66;
const EYES_FROM_NECK: Vec3 = Vec3::new(0.0, 0.155, -0.11);
/// How far in somebody is when the door falls shut, and how far out; and from where on they can drive or shoot.
const DOOR_FALLS_IN: f32 = 0.96;
const DOOR_FALLS_OUT: f32 = 0.12;
const HANDS_FREE: f32 = 0.93;
/// Metres over the ground at which somebody is put down beside it.
const STANDS_OVER: f32 = 0.05;
/// Radians a bike leans over in the tightest bend its tyres bear, and a car the other way.
const LEANS_IN: f32 = 0.5;
const LEANS_OUT: f32 = 0.05;
/// Metres a step at most that it is put back from who stands in its way.
const COMES_BACK: f32 = 0.5;
/// Metres to spare when a wall pushes the tail out.
const CLEARS: f32 = 0.01;
/// Metres a second below which a brake holds a car that nobody drives, on any hill.
const HOLDS: f32 = 0.3;

/// Where a car is and how it lies: at a step of the rules, or as it is drawn between two of them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lies { pub at: Vec3, pub yaw: f32, pub pitch: f32, pub roll: f32 }

impl Lies {
    /// How it is turned.
    pub fn turned(&self) -> glam::Quat {
        glam::Quat::from_euler(glam::EulerRot::YXZ, self.yaw, self.pitch, self.roll)
    }
    /// A place of the car's own, in the world.
    pub fn out(&self, p: Vec3) -> Vec3 {
        self.at + self.turned() * p
    }
    /// Part of the way from here to there.
    pub fn toward(&self, o: &Lies, k: f32) -> Lies {
        Lies { at: self.at.lerp(o.at, k), yaw: self.yaw + turn(self.yaw, o.yaw) * k, pitch: self.pitch + (o.pitch - self.pitch) * k, roll: self.roll + (o.roll - self.roll) * k }
    }
}

/// What whoever drives and what lies in the back make of how it goes: shares more, and the share of its load. Every machine
/// works it out for the car it drives.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Feel {
    pub power: f32,
    pub grip: f32,
    /// How much less a crash costs it.
    pub spared: f32,
    pub load: f32,
}

/// One car.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Car {
    pub id: u32,
    pub kind: CarKind,
    pub at: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    /// Where it is going, whatever way it points.
    pub vel: Vec2,
    pub rise: f32,
    pub fuel: f32,
    /// How good each of [`PARTS`] is, from 0 to 1.
    pub parts: [f32; 4],
    pub seats: [Option<Who>; 4],
    pub steer: f32,
    pub lamps: bool,
    pub honks: bool,
    pub skids: f32,
    pub paint: Paint2,
    pub heaps: Vec<u16>,
    pub items: Vec<Item>,
    /// Somebody has driven or mended it: it is kept.
    pub used: bool,
    /// Where it was found.
    pub spot: Option<(IVec2, u16)>,
    #[serde(skip)]
    pub feel: Feel,
    /// Seconds an engine that is nearly gone has coughed for, or runs until it does again.
    #[serde(skip)]
    pub coughs: f32,
}

/// The color of a car, as a number into [`Paint2::all`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Paint2(pub u8);
impl Paint2 {
    pub fn paint(self) -> Paint {
        [Paint::Rust, Paint::Mustard, Paint::Teal, Paint::Shell, Paint::Purple, Paint::Olive, Paint::Coral][usize::from(self.0) % 7]
    }
    /// The color in a word.
    pub fn name(self) -> &'static str {
        ["BROWN", "YELLOW", "TEAL", "WHITE", "PURPLE", "GREEN", "RED"][usize::from(self.0) % 7]
    }
}

impl Car {
    /// Which one it is, for whoever sees several: its color and its kind.
    pub fn called(&self) -> String {
        format!("{} {}", self.paint.name(), self.kind.facts().name)
    }
    /// How full its tank is, in hundredths.
    pub fn percent(&self) -> u32 {
        (self.fuel / self.kind.facts().tank * 100.0).clamp(0.0, 100.0) as u32
    }
    pub fn new(id: u32, kind: CarKind, at: Vec3, yaw: f32, state: f32) -> Self {
        let n = (at.x * 3.1 + at.z * 7.7) as i32;
        let r = |k: i32| oz_core::noise::hash3(n, k, id as i32);
        let part = |k: i32| (state * (0.45 + 0.75 * r(k))).clamp(0.0, 1.0);
        Self {
            id, kind, at, yaw, pitch: 0.0, roll: 0.0, vel: Vec2::ZERO, rise: 0.0, fuel: kind.facts().tank * (0.35 + 0.5 * r(1)), parts: [part(2), part(3), part(4), part(5).max(0.3)], seats: [None; 4], steer: 0.0, lamps: false, honks: false, skids: 0.0, paint: Paint2((r(6) * 7.0) as u8), heaps: Vec::new(), items: Vec::new(),
            used: false, spot: None, feel: Feel::default(), coughs: 0.0,
        }
    }
    pub fn half(&self) -> Vec3 {
        self.kind.facts().half
    }
    pub fn runs(&self) -> bool {
        self.parts[..3].iter().all(|p| *p > DEAD) && self.fuel > 0.0
    }
    /// Why it does not.
    pub fn wrong(&self) -> Option<&'static str> {
        if self.fuel <= 0.0 { Some("NO FUEL") } else { (0..3).find(|i| self.parts[*i] <= DEAD).map(|i| ["THE ENGINE IS GONE", "THE TYRES ARE GONE", "THE BATTERY IS FLAT"][i]) }
    }
    /// Kilograms in the back of it.
    pub fn carries(&self) -> f32 {
        crate::data::stuff::Stuff::ALL.iter().zip(&self.heaps).map(|(s, n)| s.facts().kilograms * f32::from(*n)).sum::<f32>() + self.items.iter().map(Item::kilograms).sum::<f32>()
    }
    /// How its parts and its load have it go now, each a share of what it does as new: its pull, its top, its hold on the road.
    pub fn drives(&self) -> [f32; 3] {
        let (engine, tyres, body) = (self.parts[ENGINE], self.parts[TYRES], self.parts[BODY]);
        let load = self.feel.load.clamp(0.0, 1.0);
        [
            (0.38 + 0.62 * engine) * (1.0 - LOAD_SLOWS * load) * (1.0 + self.feel.power),
            (0.55 + 0.45 * engine) * (1.0 - DRAGS * (1.0 - body)) * (1.0 + 0.4 * self.feel.power),
            (0.35 + 0.65 * tyres) * (1.0 - 0.4 * LOAD_SLOWS * load) * (1.0 + self.feel.grip),
        ]
    }
    /// What is felt of what is wrong with it, the worst first: for whoever sits in it.
    pub fn feels(&self) -> Option<&'static str> {
        self.wrong().or_else(|| {
            let bad = |n: usize| self.parts[n] < COUGHS_BELOW;
            if bad(ENGINE) { Some("THE ENGINE COUGHS") } else if bad(TYRES) { Some("IT PULLS TO ONE SIDE") } else if bad(BODY) { Some("IT IS FALLING APART") } else if self.parts[BATTERY] < COUGHS_BELOW { Some("THE LAMPS ARE WEAK") } else if self.feel.load > 0.8 { Some("IT IS HEAVY WITH WHAT IS IN THE BACK") } else { None }
        })
    }
    /// Whether the engine has a gap just now.
    pub fn is_coughing(&self) -> bool { self.coughs < 0.0 }
    /// Metres a second, ahead.
    pub fn pace(&self) -> f32 {
        self.vel.dot(flat(self.yaw))
    }
    /// A place of the car's own, in the world.
    pub fn out(&self, p: Vec3) -> Vec3 {
        self.lies().out(p)
    }
    /// Whether something so broad has room there, beside it or over it.
    pub fn is_clear_of(&self, p: Vec3, broad: f32) -> bool {
        let (o, h) = (self.within(p), self.half());
        o.x.abs() > h.x + broad || o.z.abs() > h.z + broad || o.y > h.y * 2.0
    }
    /// A place in the world, as the car sees it.
    pub fn within(&self, p: Vec3) -> Vec3 {
        let l = self.lies();
        l.turned().inverse() * (p - l.at)
    }
    pub fn seat_at(&self, n: u8) -> Vec3 {
        self.out(self.kind.facts().seats.get(usize::from(n)).copied().unwrap_or(Vec3::Y))
    }

    /// Where the feet are of whoever sits there.
    pub fn sits_at(&self, n: u8) -> Vec3 {
        self.out(self.eyes(n)) - Vec3::Y * super::body::EYE
    }
    /// The same for somebody who may still be on the way in through its door: then they are on the way there.
    pub fn rides_at(&self, n: u8, board: Option<Board>) -> Vec3 {
        let seat = self.sits_at(n);
        match board { Some(b) if matches!(b.way, Way::Door(_)) => self.out(b.spot).lerp(seat, b.k * b.k * (3.0 - 2.0 * b.k)), _ => seat }
    }
    /// Where it is and how it lies.
    pub fn lies(&self) -> Lies {
        Lies { at: self.at, yaw: self.yaw, pitch: self.pitch, roll: self.roll }
    }
    /// The first thing that is in the way of either end of it or its middle, were it moved by so much. `floor`
    /// is how high its wheels stand: down on its springs it does not catch on what it drives over.
    fn meets(&self, places: &Places, floor: f32, by: Vec2) -> Option<What> {
        let half = self.half();
        let ahead = flat(self.yaw) * (half.z - half.x);
        [ahead, Vec2::ZERO, -ahead].iter().find_map(|e| {
            let p = Vec3::new(self.at.x + e.x + by.x, self.at.y.max(floor) + UP, self.at.z + e.y + by.y);
            places.blocked(p, half.x * 0.92, (half.y * 2.0 - UP).max(0.5))
        })
    }

    /// Whether it can stand there: nothing sticks into it.
    pub fn fits(&self, places: &Places) -> bool {
        self.meets(places, self.at.y, Vec2::ZERO).is_none()
    }

    /// Where the eyes of whoever sits there are, as the car sees it.
    pub fn eyes(&self, seat: u8) -> Vec3 {
        let p = self.kind.place(seat);
        p.hips + glam::Quat::from_rotation_y(p.faces) * (glam::Quat::from_rotation_x(p.leans) * Vec3::Y * NECK + EYES_FROM_NECK)
    }

    /// One step of driving. Returns how hard it hit something, and what.
    #[allow(clippy::too_many_arguments)]
    pub fn drive(&mut self, places: &Places, gas: f32, brake: f32, steer: f32, slide: bool, ground: Paint, dt: f32) -> (f32, Option<What>) {
        let f = self.kind.facts();
        let ahead = flat(self.yaw);
        let floor = self.floor(places);
        let on = self.at.y <= floor.0 + TOUCHES;
        let rough = match ground { Paint::Slate | Paint::Metal | Paint::Planks => 1.0, Paint::Haze | Paint::White => f.rough * 0.62, _ => f.rough };
        let [pulls, reaches, holds] = self.drives();
        // An engine that is nearly gone misses now and then, the more the worse it is.
        if self.parts[ENGINE] < COUGHS_BELOW && gas > 0.0 {
            self.coughs -= dt;
            if self.coughs < -COUGH_SECONDS { self.coughs = RUNS_BETWEEN.0 + (RUNS_BETWEEN.1 - RUNS_BETWEEN.0) * self.parts[ENGINE] / COUGHS_BELOW }
        } else { self.coughs = self.coughs.max(0.0) }
        let gas = if self.is_coughing() { gas * 0.15 } else { gas };
        // On bad tyres it does not go quite where it is pointed. Which side is its own.
        let worn = ((COUGHS_BELOW - self.parts[TYRES]) / COUGHS_BELOW).max(0.0);
        let steer = (steer + PULLS_ASIDE * worn * if self.id.is_multiple_of(2) { 1.0 } else { -1.0 } * (self.vel.length() / 12.0).min(1.0)).clamp(-1.0, 1.0);
        let runs = self.runs() && self.seats[0].is_some();
        let mut pace = self.vel.dot(ahead);
        let mut side = self.vel - ahead * pace;
        if on {
            let power = if runs { f.power * pulls * (0.55 + 0.45 * rough) } else { 0.0 };
            let top = f.top * reaches * (0.62 + 0.38 * rough);
            pace += gas * power * (1.0 - (pace / top).clamp(0.0, 1.0).powi(2)) * dt;
            let stops = brake * 15.0 * (0.5 + 0.5 * rough) * dt;
            if !runs {
                // Without an engine a brake only holds, whichever way it rolls.
                pace -= pace.clamp(-stops, stops);
            } else if brake > 0.0 {
                // First it stops, then it goes back.
                if pace > 0.4 { pace = (pace - stops).max(0.0) } else { pace -= brake * power * 0.6 * (1.0 + pace / 8.0).max(0.0) * dt }
            }
            pace -= pace * (0.10 + 0.32 * (1.0 - rough)) * dt;
            if gas == 0.0 && brake == 0.0 { pace -= pace.clamp(-1.0, 1.0) * 1.5 * dt }
            // Downhill it goes by itself.
            pace -= self.pitch.sin() * 9.0 * dt * f32::from(u8::from((pace.abs() > 0.3 || self.pitch.abs() > 0.12) && !(!runs && brake > 0.0 && pace.abs() < HOLDS)));
        }
        // A key is all or nothing; a wheel is not. It goes back faster than it goes over.
        let hands = if steer.abs() < self.steer.abs() || steer * self.steer < 0.0 { WHEEL_BACK } else { WHEEL_OVER };
        self.steer += (steer - self.steer) * (1.0 - (-hands * dt).exp());
        // Slow, it turns as tight as its wheels do; fast, as tight as its tyres bear.
        let tight = f.turn * (pace / 5.0).clamp(-1.0, 1.0);
        let bears = f.grip * BEARS * (0.55 + 0.45 * holds) / pace.abs().max(1.0);
        let bites = tight.clamp(-bears, bears);
        let by = -self.steer * bites * if on { 1.0 } else { 0.25 } * if slide { 1.35 } else { 1.0 };
        let was_yaw = self.yaw;
        self.yaw += by * dt;
        // Its tail swings out as it turns. Beside a wall that pushes all of it away from there.
        let half = f.half;
        let swings = Vec2::new(-ahead.y, ahead.x) * ((half.z - half.x) * (self.yaw - was_yaw).abs() + CLEARS);
        let mut stuck = self.meets(places, floor.0, Vec2::ZERO).is_some();
        if stuck && let Some(by) = [swings, -swings].into_iter().find(|by| self.meets(places, floor.0, *by).is_none()) {
            self.at.x += by.x;
            self.at.z += by.y;
            stuck = false;
        } else if stuck {
            // No room to turn, or something was put where it stands: back, or a little out of it.
            self.yaw = was_yaw;
            stuck = self.meets(places, floor.0, Vec2::ZERO).is_some();
            if stuck {
                let out = (1..=12).flat_map(|r| (0..8).map(move |i| Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4) * r as f32 * 0.12)).find(|by| self.meets(places, floor.0, *by).is_none());
                if let Some(by) = out { let by = by.clamp_length_max(COMES_OUT * dt); self.at.x += by.x; self.at.z += by.y }
            }
        }
        self.vel = ahead * pace + side;
        // Only so much of it follows round a bend; the rest slides.
        let ahead = flat(self.yaw);
        pace = self.vel.dot(ahead);
        side = self.vel - ahead * pace;
        let grip = f.grip * holds * rough * if slide { 0.16 } else { 1.0 } * if on { 1.0 } else { 0.05 };
        let was = side.length();
        side *= (-grip * dt).exp();
        self.skids = if on { was } else { 0.0 };
        self.vel = ahead * pace + side;
        self.parts[TYRES] = (self.parts[TYRES] - was * was * 0.000_008 * dt - pace.abs() * (1.0 - rough) * 0.000_004).max(0.0);

        // Where the front and the back of it get to.
        let mut hit = None;
        let mut hard = 0.0;
        // In something it only creeps: whoever is pushed into a wall does not drive out on the other side.
        if stuck { self.vel = self.vel.clamp_length_max(COMES_OUT) }
        let step = self.vel * dt;
        let mut go = step;
        if !stuck && let Some(what) = self.meets(places, floor.0, step) {
            hit = Some(what);
            let (x, z) = (Vec2::new(step.x, 0.0), Vec2::new(0.0, step.y));
            let before = self.vel;
            // It goes on along whatever it scrapes, and comes round to that.
            if self.meets(places, floor.0, x).is_none() { go = x; self.vel.y *= -BOUNCES } else if self.meets(places, floor.0, z).is_none() { go = z; self.vel.x *= -BOUNCES } else { go = Vec2::ZERO; self.vel *= -BOUNCES }
            hard = (before - self.vel).length() * 0.8;
            if go != Vec2::ZERO && pace > 2.0 { self.yaw += turn(self.yaw, super::body::toward(go)) * (1.0 - (-SCRAPES * dt).exp()) }
        }
        if hard > 4.5 { self.parts[BODY] = (self.parts[BODY] - (hard - 4.0) * 0.012 * (1.0 - self.feel.spared).max(0.2) / f.weight.sqrt()).max(0.0); self.parts[ENGINE] = (self.parts[ENGINE] - (hard - 4.0) * 0.004 * (1.0 - self.feel.spared).max(0.2)).max(0.0) }
        self.at.x += go.x;
        self.at.z += go.y;
        // Up and down, on springs: a kerb is felt and not flown over, a ramp is.
        let (height, pitch, roll) = self.floor(places);
        let was_over = self.at.y > height;
        let climbs = (pitch.tan() * self.pace()).clamp(-CLIMBS, CLIMBS);
        let falls = self.rise - climbs;
        let pushed = SPRING * (height - self.at.y) - DAMPS * falls;
        self.rise += pushed.max(-GRAVITY) * dt;
        self.at.y += self.rise * dt;
        let low = height - SAGS;
        if self.at.y < low { self.at.y = low; self.rise = self.rise.max(climbs) }
        if was_over && self.at.y <= height && falls < -7.5 { hard = hard.max(-falls * 0.45); self.parts[BODY] = (self.parts[BODY] + falls * 0.003).max(0.0) }
        if self.at.y <= height + TOUCHES {
            let k = 1.0 - (-TILTS * dt).exp();
            self.pitch += (pitch - self.pitch) * k;
            let leans = self.steer * (pace * bites / (f.grip * BEARS)).clamp(-1.0, 1.0) * if self.kind == CarKind::Bike { -LEANS_IN } else { LEANS_OUT };
            self.roll += (roll + leans - self.roll) * k;
        } else {
            self.pitch += (-0.12 - self.pitch) * (1.0 - (-0.8 * dt).exp());
        }
        if self.seats[0].is_some() && runs { self.parts[BATTERY] = (self.parts[BATTERY] + 0.002 * dt).min(1.0) }
        (hard, hit)
    }

    /// Through the ice, nose first.
    fn sinks(&mut self, places: &Places, dt: f32) {
        self.vel *= (-2.2 * dt).exp();
        // Under the shore there is no water.
        if !places.ice(self.at + Vec3::new(self.vel.x, 0.0, self.vel.y) * dt) { self.vel = Vec2::ZERO }
        self.at.x += self.vel.x * dt;
        self.at.z += self.vel.y * dt;
        self.rise += (-SINKS - self.rise) * (1.0 - (-3.0 * dt).exp());
        self.at.y += self.rise * dt;
        self.pitch += (-0.30 - self.pitch) * (1.0 - (-0.9 * dt).exp());
        self.roll += (0.10 - self.roll) * (1.0 - (-0.6 * dt).exp());
        self.parts[ENGINE] = 0.0;
    }

    /// Two that run into each other: both give way, the lighter one more. Returns how hard it was.
    fn bumps(&mut self, o: &mut Car, both: bool) -> f32 {
        if self.at.distance_squared(o.at) > 64.0 || (self.at.y - o.at.y).abs() > 1.6 { return 0.0 }
        // Each is three rounds in a row.
        let rounds = |c: &Car| { let h = c.half(); let along = flat(c.yaw) * (h.z - h.x); ([xz(c.at) - along, xz(c.at), xz(c.at) + along], h.x) };
        let ((a, wide), (b, theirs)) = (rounds(self), rounds(o));
        let deepest = a.iter().flat_map(|p| b.iter().zip([-1.0, 0.0, 1.0]).map(move |(q, end)| (*p - *q, end))).map(|(d, end)| (d, wide + theirs - d.length(), end)).max_by(|x, y| x.1.total_cmp(&y.1));
        let Some((d, deep, end)) = deepest.filter(|d| d.1 > 0.0) else { return 0.0 };
        let way = d.normalize_or(Vec2::X);
        let (mine, other) = (self.kind.facts().weight, o.kind.facts().weight);
        let share = if both { other / (mine + other) } else { 1.0 };
        self.at.x += way.x * deep * share;
        self.at.z += way.y * deep * share;
        let meet = (self.vel - o.vel).dot(way);
        if both { o.at.x -= way.x * deep * (1.0 - share); o.at.z -= way.y * deep * (1.0 - share) }
        if meet >= 0.0 { return 0.0 }
        let push = -meet * 1.2;
        self.vel += way * push * share;
        if both {
            o.vel -= way * push * (1.0 - share);
            // Hit at an end, it is turned.
            let ahead = flat(o.yaw);
            o.yaw += (ahead.x * way.y - ahead.y * way.x) * end * push * 0.012;
        }
        -meet * share
    }

    /// The ground under it: how high, how steep along, and across.
    fn floor(&self, places: &Places) -> (f32, f32, f32) {
        let f = self.kind.facts();
        let ahead = flat(self.yaw);
        let right = Vec2::new(-ahead.y, ahead.x);
        let (l, w) = (f.half.z * 0.72, f.half.x * 0.8);
        let h = |a: f32, b: f32| { let p = ahead * a + right * b; places.support(self.at + Vec3::new(p.x, 0.2, p.y), 0.15, UP) };
        let [fl, fr, bl, br] = [h(l, -w), h(l, w), h(-l, -w), h(-l, w)];
        let (front, back) = ((fl + fr) / 2.0, (bl + br) / 2.0);
        ((front + back) / 2.0, ((front - back) / (2.0 * l)).atan().clamp(-0.7, 0.7), (((fr + br) - (fl + bl)) / (4.0 * w)).atan().clamp(-0.5, 0.5))
    }
}

impl super::foe::Foe {
    /// It is too heavy to be moved by a car.
    pub(super) fn stands_fast(&self) -> bool {
        self.alive() && self.wild() && self.kind.aloft() == 0.0 && self.kind.facts().poise > STANDS_FAST
    }
}

impl Game {
    pub fn my_car(&self) -> Option<&Car> {
        let (id, _) = self.hero.seat?;
        self.cars.iter().find(|c| c.id == id)
    }

    /// Whether it went through the ice of a lake, and is on its way down.
    pub fn is_sinking(&self, c: &Car) -> bool {
        self.places.ice(c.at) && (c.at.y < self.places.ground(c.at.x, c.at.z) - 0.12 - SAGS || self.director.ice.get(&c.id).is_some_and(|k| *k >= 1.0))
    }

    /// Where whoever sits in one is.
    pub(super) fn ride(&mut self) {
        let Some((id, seat)) = self.hero.seat else { return };
        let Some(c) = self.cars.iter().find(|c| c.id == id) else { self.hero.seat = None; self.hero.at.y = self.hero.at.y.max(self.places.ground(self.hero.at.x, self.hero.at.z)); return };
        let (vel, deep) = (c.vel, self.places.ground(c.at.x, c.at.z) - c.at.y);
        if deep > TOO_DEEP && self.places.ice(c.at) { self.bathes(); return }
        self.hero.at = c.rides_at(seat, self.hero.board);
        self.hero.vel = Vec3::new(vel.x, 0.0, vel.y);
        self.hero.on_ground = true;
        self.hero.run = false;
        self.hero.crouch = false;
    }

    pub(crate) fn drive_step(&mut self, input: &Input, dt: f32) {
        self.gets_in_and_out(dt);
        let driving = self.hero.seat.filter(|s| s.1 == 0).map(|s| s.0);
        let hands = self.sits_still();
        let (engines, roadie) = (self.hero.skill(Skill::Engines), self.hero.perk(Perk::Roadie) + self.mates.iter().filter(|m| m.pose.roadie && driving.is_some() && m.pose.seat.map(|s| s.0) == driving).count() as f32);
        let (power, grip, spared) = (self.hero.boost(Boost::Power), self.hero.boost(Boost::Grip), self.hero.boost(Boost::Doors));
        let (drinks, crash) = (self.hero.spared(Boost::Fuel), self.hero.spared(Boost::Crash));
        let mut cars = std::mem::take(&mut self.cars);
        let me = self.me;
        let (mut gone, mut pushed, mut shoves) = (Vec::new(), Vec::new(), Vec::new());
        let mut knock = None;
        for n in 0..cars.len() {
            let (before, rest) = cars.split_at_mut(n);
            let Some((c, after)) = rest.split_first_mut() else { continue };
            let mine = driving == Some(c.id);
            // Another's is where they say it is.
            if !mine && (!self.keeps || c.seats[0].is_some_and(|s| s != me)) {
                continue;
            }
            // Through the ice: whoever keeps it says how deep it is.
            let level = self.places.ground(c.at.x, c.at.z);
            let ice = self.places.ice(c.at);
            if self.is_sinking(c) {
                c.sinks(&self.places, dt);
                if self.steps.is_multiple_of(9) { self.news.push(News::Sinks { at: Vec3::new(c.at.x, level, c.at.z) }) }
                if self.keeps && c.at.y < level - c.half().y * 2.0 - 0.5 { gone.push(c.id) }
                continue;
            }
            // Nor does the train stop for one that only stands there, and ice does not hold it for being empty.
            if !mine && self.by_train(c) > 0.0 { pushed.push(c.id) }
            if !mine && !ice && c.vel.length() < 0.05 && c.rise.abs() < 0.3 && c.used { c.honks = false; continue }
            if !mine && !c.used { continue }
            let ground = self.surface(c.at);
            let (gas, brake, steer, slide) = if mine && hands { (input.gas, input.brake, input.go.x, input.jump || input.dodge) } else { (0.0, 0.35, 0.0, false) };
            // Until somebody has sat down the engine does nothing: with it, what only holds the car would drive it back.
            let still_getting_in = if mine && !hands { c.seats[0].take() } else { None };
            if mine { c.feel = Feel { power: power + 0.006 * engines, grip, spared, load: c.carries() / c.kind.facts().boot } }
            let coughed = c.is_coughing();
            let (mut hard, what) = c.drive(&self.places, gas, brake, steer, slide, ground, dt);
            if mine && c.is_coughing() && !coughed { self.news.push(News::Cue(Cue::Cough)) }
            if still_getting_in.is_some() { c.seats[0] = still_getting_in }
            if mine || c.vel.length() > 0.5 {
                for o in before.iter_mut().chain(after) {
                    let theirs = o.seats[0].is_some_and(|s| s != me);
                    let k = c.bumps(o, !theirs);
                    // Where it goes from there is for whoever keeps the world to say.
                    if !theirs { if self.keeps { if k > 0.0 { pushed.push(o.id) } } else if k > PUSHES { shoves.push((o.id, o.vel)) } }
                    hard = hard.max(k);
                }
                // It is hit once, and has a moment to get clear: every wagon after it is the same blow.
                let struck = self.by_train(c);
                if struck > 0.0 && self.steps >= self.train_struck { hard = hard.max(struck); self.train_struck = self.steps + TRAIN_AGAIN }
            }
            if ice { self.on_ice(c, mine, dt) } else { self.director.ice.remove(&c.id); }
            if mine {
                let pace = c.pace().abs();
                c.honks = input.horn && hands && c.parts[BATTERY] > DEAD;
                if input.horn && !c.honks && !self.honked.contains_key(&c.id) {
                    self.honked.insert(c.id, self.steps + HONK_STEPS * 3);
                    self.news.push(News::Toast("THE BATTERY IS FLAT".into()));
                    self.news.push(News::Cue(Cue::Click));
                }
                if input.lamp && hands { c.lamps = !c.lamps; self.news.push(News::Cue(Cue::Click)) }
                c.lamps &= c.parts[BATTERY] > DEAD;
                if c.runs() {
                    let less = (1.0 - 0.022 * engines) * (1.0 - 0.35 * roadie.min(1.0));
                    c.fuel = (c.fuel - (0.12 + gas) * DRINKS * c.kind.facts().tank / 40.0 * less * drinks * (1.0 + 0.4 * c.feel.load.min(1.0)) * dt).max(0.0);
                    c.parts[ENGINE] = (c.parts[ENGINE] - 0.00012 * gas * less * dt).max(0.0);
                    if c.fuel <= 0.0 { self.news.push(News::Toast("OUT OF FUEL".into())); self.news.push(News::Cue(Cue::Stall)) }
                }
                self.hero.life.driven += pace * dt;
                if self.steps.is_multiple_of(60) && pace > 3.0 { self.learn(Skill::Engines, pace * 0.012) }
                self.make_noise(if c.runs() { 24.0 + pace * 0.9 + gas * 8.0 } else { 4.0 } + if c.honks { 45.0 } else { 0.0 });
                if hard > 4.5 {
                    self.news.push(News::Crash(hard));
                    self.hero.shake = self.hero.shake.max((hard * 0.05).min(0.9));
                    if hard > 11.0 { knock = Some(((hard - 11.0) * 2.4 * crash * (1.0 + BODY_LETS_THROUGH * (1.0 - c.parts[BODY])), c.at)) }
                    match what { Some(What::Placed(k, id)) => self.ask(Ask::Damage { chunk: k, id, harm: hard * 22.0 }), Some(What::Gate(k, n)) => self.ask(Ask::Batter { chunk: k, gate: n, harm: hard * 20.0 }), _ => {} }
                }
                self.runs_over(c, dt);
            }
        }
        // What was pushed is where it was pushed to from now on.
        for c in cars.iter_mut().filter(|c| pushed.contains(&c.id) && !c.used) {
            c.used = true;
            if let Some((chunk, n)) = c.spot.take() { self.change(chunk, |k| if !k.driven.contains(&n) { k.driven.push(n) }) }
        }
        cars.append(&mut self.cars);
        self.cars = cars;
        // Only now: whoever goes down of it gets out, and for that there have to be cars.
        if let Some((harm, at)) = knock { self.hurt(harm, at) }
        if self.steps.is_multiple_of(super::cover::LAMPS_EVERY) { self.lamps_drink() }
        for id in gone { self.is_lost(id) }
        for (car, vel) in shoves { self.ask(Ask::Shove { car, vel }) }
        if self.hero.seat.is_some() { self.ride() }
        self.mates_ride();
    }

    /// The horns of everybody's cars, and of the train to whoever is ahead of it. Every machine hears for itself.
    pub(super) fn horns_step(&mut self) {
        let (now, ears) = (self.steps, self.hero.at);
        self.honked.retain(|_, next| *next > now);
        for c in self.cars.iter().filter(|c| c.honks && c.seats[0].is_some() && c.at.distance(ears) < HONK_CARRIES) {
            if self.honked.contains_key(&c.id) { continue }
            self.honked.insert(c.id, now + HONK_STEPS);
            self.news.push(if self.hero.seat.is_some_and(|s| s.0 == c.id) { News::Cue(Cue::CarHorn) } else { News::CueAt(Cue::CarHorn, c.at + Vec3::Y) });
        }
        if now < self.train_blew { return }
        use super::world::train;
        let comes = train::near(ears, self.clock).enumerate().filter(|(i, _)| i % train::WAGONS == 0).map(|(_, w)| w).find(|(front, pace)| pace.abs() > TRAIN_MOVES && front.distance(ears) < TRAIN_WARNS && (ears.z - front.z) * pace.signum() > -train::WAGON.z);
        if let Some((front, _)) = comes {
            self.train_blew = now + TRAIN_BLOWS;
            self.news.push(News::CueAt(Cue::TrainHorn, front));
        }
    }

    /// Somebody else has run into it.
    pub(super) fn shoved(&mut self, id: u32, vel: Vec2) {
        let Some(c) = self.cars.iter_mut().find(|c| c.id == id && c.seats[0].is_none()) else { return };
        c.vel = vel;
        let first = !std::mem::replace(&mut c.used, true);
        if let Some((chunk, n)) = c.spot.take() { self.change(chunk, |k| if !k.driven.contains(&n) { k.driven.push(n) }) }
        if first { self.show_car(id) }
    }

    /// What the ice says to that. A bike it bears, for as long as nobody stops.
    fn on_ice(&mut self, c: &Car, mine: bool, dt: f32) {
        let weight = c.kind.facts().weight;
        if weight < ICE_LIGHT && c.vel.length() > ICE_QUICK { return }
        let k = self.director.ice.entry(c.id).or_insert(0.0);
        let was = *k;
        *k += weight.sqrt() / ICE_HOLDS * dt;
        let now = *k;
        let at = Vec3::new(c.at.x, self.places.ground(c.at.x, c.at.z), c.at.z);
        if (was * 4.0).floor() < (now * 4.0).floor() || was == 0.0 { self.news.push(News::Ice { at, how: now }) }
        if mine && was == 0.0 { self.toast(if weight < ICE_LIGHT { "THE ICE CRACKS. KEEP MOVING." } else { "THE ICE CRACKS. GET OFF IT." }) }
        if mine && was < 1.0 && now >= 1.0 { self.toast("THROUGH THE ICE. GET OUT."); self.hero.shake = self.hero.shake.max(0.7) }
    }

    /// Out of a car that is under water, cold and wet.
    fn bathes(&mut self) {
        self.out_at_once();
        let at = self.hero.at;
        self.hero.at.y = self.places.ground(at.x, at.z).max(at.y);
        self.hero.life.warmth = (self.hero.life.warmth - BATH_COLD).max(0.0);
        self.news.push(News::Cue(Cue::Splash));
        self.toast("SOAKED. FIND A FIRE.");
        self.hurt(BATH_HARM, at);
    }

    /// It is at the bottom of the lake. What was in the back comes up.
    fn is_lost(&mut self, id: u32) {
        let Some(n) = self.cars.iter().position(|c| c.id == id) else { return };
        let c = self.cars.remove(n);
        self.director.ice.remove(&id);
        let at = Vec3::new(c.at.x, self.places.ground(c.at.x, c.at.z) + 0.3, c.at.z);
        let heaps: Vec<Heap> = crate::data::stuff::Stuff::ALL.into_iter().zip(&c.heaps).filter(|(_, n)| **n > 0).map(|(s, n)| crate::data::stuff::heap(s, *n)).collect();
        if !heaps.is_empty() { self.ask(Ask::Leave { at, heaps }) }
        for (i, item) in c.items.into_iter().enumerate() { let a = i as f32 * 2.4; self.ask(Ask::Toss { at, vel: Vec3::new(a.sin() * 2.2, 3.0, a.cos() * 2.2), item }) }
        self.news.push(News::Sinks { at });
    }

    /// The train does not stop for a car.
    fn by_train(&self, c: &mut Car) -> f32 {
        use super::world::train;
        for (mid, pace) in train::near(c.at, self.clock) {
            let (half, s, k) = (c.half(), c.yaw.sin().abs(), c.yaw.cos().abs());
            let (d, wide) = (c.at - mid, train::WAGON + Vec3::new(half.x * k + half.z * s, 0.0, half.x * s + half.z * k));
            if d.x.abs() < wide.x && d.z.abs() < wide.z && c.at.y < mid.y {
                let out = if d.x < 0.0 { -1.0 } else { 1.0 };
                c.at.x = mid.x + out * (wide.x + 0.05);
                c.vel = Vec2::new(out * 7.0, pace * 0.8);
                c.yaw += out * 0.02 * pace;
                return (pace.abs() * 1.1).min(TRAIN_HITS);
            }
        }
        0.0
    }

    /// Whoever is in the way of it.
    fn runs_over(&mut self, c: &mut Car, _dt: f32) {
        let speed = c.vel.length();
        if speed < RAMS { self.runs_into(c); return }
        let f = c.kind.facts();
        let ahead = flat(c.yaw);
        let right = Vec2::new(-ahead.y, ahead.x);
        let hit: Vec<Blow> = self.foes.iter().filter(|e| e.alive() && e.wild() && e.kind.aloft() == 0.0).filter_map(|e| {
            let d = xz(e.at - c.at);
            let wide = e.kind.facts().wide;
            let (a, b) = (d.dot(ahead), d.dot(right));
            if a.abs() > f.half.z + wide || b.abs() > f.half.x + wide || (e.at.y - c.at.y).abs() > 1.6 || d.dot(c.vel) < 0.0 { return None }
            let harm = (1.0 + self.hero.boost(Boost::Ram)) * speed * speed * 0.9 * f.weight * super::foe::Foe::strength(e.level).powi(2);
            Some(Blow { foe: e.id, harm, shake: speed * f.weight, element: Element::None, takes: false, push: c.vel * 1.15 + right * b.signum() * speed * 0.4, head: false, at: e.middle(), blade: false })
        }).collect();
        for b in hit {
            // Once for each time: it is thrown clear.
            if self.director.run_over.iter().any(|(id, t)| *id == b.foe && self.steps < t + 24) { continue }
            self.director.run_over.retain(|(id, t)| *id != b.foe && self.steps < t + 60);
            self.director.run_over.push((b.foe, self.steps));
            let heavy = self.foes.iter().find(|e| e.id == b.foe).map_or(1.0, |e| (e.kind.facts().poise * 0.09).min(HEAVIEST));
            c.vel *= (1.0 - heavy * 0.35 / f.weight).clamp(0.15, 0.97);
            c.parts[BODY] = (c.parts[BODY] - 0.006 * heavy).max(0.0);
            self.hero.shake = self.hero.shake.max((0.16 + speed * 0.014 + heavy * 0.05).min(0.6));
            self.news.push(News::Ram { at: b.at, way: Vec3::new(c.vel.x, 2.0, c.vel.y), hard: (speed / 18.0).min(1.0) });
            self.news.push(News::Harm { at: b.at, amount: b.harm, head: false, element: Element::None, foe: b.foe });
            self.cue(Cue::Crunch);
            self.ask(Ask::Blow(b));
        }
        self.runs_into(c);
    }

    /// The great ones do not go down for a car: it stops at them.
    fn runs_into(&self, c: &mut Car) {
        let half = c.half();
        let ahead = flat(c.yaw);
        let right = Vec2::new(-ahead.y, ahead.x);
        for e in self.foes.iter().filter(|e| e.stands_fast()) {
            let d = xz(e.at - c.at);
            let wide = e.kind.facts().wide;
            let (a, b) = (d.dot(ahead), d.dot(right));
            let deep = half.z + wide - a.abs();
            if deep <= 0.0 || b.abs() > half.x + wide || (e.at.y - c.at.y).abs() > 1.6 { continue }
            let to = ahead * a.signum();
            let into = c.vel.dot(to);
            if into <= 0.0 { continue }
            c.vel -= to * into;
            let back = to * deep.min(COMES_BACK);
            c.at.x -= back.x;
            c.at.z -= back.y;
        }
    }

    // ---- In and out ----

    pub(super) fn sit(&mut self, who: Who, car: u32, seat: u8) {
        // Nobody lies down in one, and nobody sits in two.
        if self.is_down(who) || !self.cars.iter().any(|c| c.id == car) { return }
        for id in self.cars.iter_mut().filter(|c| c.id != car).filter_map(|c| { let s = c.seats.iter_mut().find(|s| **s == Some(who))?; *s = None; Some(c.id) }).collect::<Vec<_>>() { self.show_car(id) }
        let Some(c) = self.cars.iter_mut().find(|c| c.id == car) else { return };
        let many = c.kind.facts().seats.len() as u8;
        let free = |n: u8| n < many && c.seats[usize::from(n)].is_none_or(|w| w == who);
        // The seat that was asked for and no other: whoever opens a door gets in by it.
        let wanted = if seat == ANY_SEAT { (1..many).find(|n| free(*n)) } else { Some(seat).filter(|n| free(*n)) };
        // From the bed into the cab one has to get out.
        let from = c.seats.iter().position(|s| *s == Some(who)).map(|n| n as u8);
        let Some(free) = wanted.filter(|n| from.is_none_or(|f| f == *n || c.kind.beside(f).any(|b| b == *n))).map(usize::from) else { self.tell_one(who, Tell::Toast(if seat == ANY_SEAT { "NO SEAT IS FREE" } else { "SOMEBODY SITS THERE" }.into())); return };
        for s in &mut c.seats { if *s == Some(who) { *s = None } }
        c.seats[free] = Some(who);
        c.used = true;
        let spot = c.spot.take();
        if let Some((chunk, n)) = spot { self.change(chunk, |k| if !k.driven.contains(&n) { k.driven.push(n) }) }
        self.tell_one(who, Tell::Seat(Some((car, free as u8))));
        self.show_car(car);
    }

    pub(super) fn rise(&mut self, who: Who) {
        let ids: Vec<u32> = self.cars.iter_mut().filter_map(|c| { let n = c.seats.iter().position(|s| *s == Some(who))?; c.seats[n] = None; Some(c.id) }).collect();
        for id in ids { self.show_car(id) }
    }

    pub(super) fn show_car(&mut self, id: u32) {
        if self.mates.is_empty() { return }
        if let Some(c) = self.cars.iter().find(|c| c.id == id).cloned() { self.told.push((None, Tell::Car(Box::new(c)))) }
    }

    /// Whoever got out just as they were given another seat is out, as the keeper has it: they would drive a car nobody sits in.
    pub(super) fn keeps_its_seat(&mut self) {
        let Some((id, seat)) = self.hero.seat.filter(|_| !self.keeps) else { return };
        if self.cars.iter().any(|c| c.id == id && c.seats.get(usize::from(seat)).is_some_and(|s| *s != Some(self.me))) { self.out_at_once() }
    }

    /// They have a seat now, and are on their way to it, or none.
    pub(super) fn seated(&mut self, s: Option<(u32, u8)>) {
        let was = std::mem::replace(&mut self.hero.seat, s);
        self.hero.arms.reload = None;
        let Some((id, seat)) = s else { self.hero.board = None; return };
        if was == s { return }
        let Some(c) = self.cars.iter().find(|c| c.id == id) else { return };
        let same = was.filter(|w| w.0 == id && w.1 != seat);
        self.hero.board = Some(match same {
            Some((_, from)) => Board { k: 0.0, out: false, way: Way::Across(from), spot: Vec3::ZERO, yaw: 0.0 },
            None => Board::into(c.kind, seat, c.within(self.hero.at), turn(c.yaw, self.hero.yaw)),
        });
        self.cue(if same.is_some() { Cue::Thud } else { Cue::CarDoor });
        if seat == 0 { self.hero.starts = true }
    }

    /// In or out, a step further. Whatever happens to the car meanwhile happens to them: the way is the car's own.
    fn gets_in_and_out(&mut self, dt: f32) {
        let (Some((id, seat)), Some(mut b)) = (self.hero.seat, self.hero.board) else { self.hero.board = None; return };
        let Some(c) = self.cars.iter().find(|c| c.id == id) else { return };
        let door = matches!(b.way, Way::Door(_)) && c.kind.place(seat).space.is_closed();
        let was = b.k;
        let all = b.goes(c.kind, dt);
        // A door falls shut behind whoever sits, and behind whoever stands beside it.
        let shuts = door && if b.out { was > DOOR_FALLS_OUT && b.k <= DOOR_FALLS_OUT } else { was < DOOR_FALLS_IN && b.k >= DOOR_FALLS_IN };
        let (runs, wrong) = (c.runs(), c.wrong());
        self.hero.board = (!all).then_some(b);
        if shuts { self.cue(Cue::CarDoor) }
        if all && b.out { self.stands_beside(id, b.spot); return }
        // Only over here to get out by this door.
        if all && matches!(b.way, Way::Across(_)) && std::mem::take(&mut self.hero.leaves) { self.leave_car(); return }
        if all && seat == 0 && std::mem::take(&mut self.hero.starts) {
            self.cue(if runs { Cue::Start } else { Cue::Stall });
            if let Some(w) = wrong { self.toast(w) }
            if let Some(c) = self.cars.iter_mut().find(|c| c.id == id) { c.lamps = c.parts[BATTERY] > DEAD }
        }
    }

    /// Whether whoever has a seat sits in it by now, and can do with their hands what one does there.
    pub fn sits_still(&self) -> bool { self.hero.seat.is_some() && self.hero.board.is_none_or(|b| !b.out && b.k > HANDS_FREE) }

    /// Room to stand there, and nothing between that and the car.
    fn is_free(&self, c: &Car, own: Vec3) -> bool {
        let (p, from) = (c.out(own + Vec3::Y * STANDS_OVER), c.at + Vec3::Y);
        let d = p + Vec3::Y * 0.7 - from;
        self.cars.iter().all(|o| o.id == c.id || o.is_clear_of(p, 0.3)) && self.places.blocked(p, 0.3, 1.75).is_none() && self.places.ray(from, d.normalize_or(Vec3::Y), d.length()).is_none()
    }

    /// Gets out: by the door of the own seat, or over the one beside if something stands before it.
    pub fn leave_car(&mut self) {
        let Some((id, seat)) = self.hero.seat else { return };
        let Some(c) = self.cars.iter().find(|c| c.id == id) else { self.out_at_once(); return };
        // Half in already: out again the way they came.
        if let Some(b) = self.hero.board.as_mut().filter(|b| matches!(b.way, Way::Door(_))) { b.out = true; return }
        let sides: &[f32] = if c.kind == CarKind::Bike { &[-1.0, 1.0] } else { &[-1.0] };
        let Some(spot) = sides.iter().map(|s| c.kind.stands(seat, *s)).find(|w| self.is_free(c, *w)) else {
            // Over to the seat beside, and out from there.
            let over = c.kind.beside(seat).filter(|_| c.kind != CarKind::Bike).find(|n| c.seats[usize::from(*n)].is_none() && self.is_free(c, c.kind.stands(*n, -1.0)));
            let Some(seat) = over else { self.out_at_once(); return };
            self.ask(Ask::Sit { car: id, seat });
            self.hero.leaves = true;
            return;
        };
        let yaw = turn(c.yaw, self.hero.yaw);
        self.hero.board = Some(Board { k: 1.0, out: true, way: Way::Door(seat), spot, yaw });
        (self.hero.starts, self.hero.leaves) = (false, false);
        self.cue(if c_closed(c.kind, seat) { Cue::CarDoor } else { Cue::Thud });
    }

    /// Out of it from one moment to the next: whoever falls, or bathes.
    pub(super) fn out_at_once(&mut self) {
        let Some((id, seat)) = self.hero.seat else { return };
        let own = self.cars.iter().find(|c| c.id == id).map_or(Vec3::ZERO, |c| c.kind.stands(seat, -1.0));
        self.stands_beside(id, own);
    }

    /// Beside it, there or on another side where there is room.
    fn stands_beside(&mut self, id: u32, own: Vec3) {
        (self.hero.seat, self.hero.board, self.hero.starts, self.hero.leaves) = (None, None, false, false);
        self.ask(Ask::Rise);
        let Some(c) = self.cars.iter().find(|c| c.id == id) else { return };
        let (h, over) = (c.half(), Vec3::Y * STANDS_OVER);
        let ways = [own, own * Vec3::new(-1.0, 1.0, 1.0), Vec3::Z * (h.z + 0.6), Vec3::NEG_Z * (h.z + 0.6)];
        // Not through the wall it stands at; and on its roof if there is no other place.
        let to = ways.into_iter().find(|w| self.is_free(c, *w)).unwrap_or(Vec3::Y * (h.y * 2.0));
        self.hero.at = c.out(to + over);
        // The ground beside it may lie higher than it does itself.
        let ground = self.places.support(self.hero.at, 0.3, UP);
        self.hero.at.y = self.hero.at.y.max(ground);
        self.hero.vel = Vec3::ZERO;
        self.hero.on_ground = false;
    }

    /// The next seat that is free in the same space: nobody climbs from the bed into the cab.
    pub fn next_seat(&self) -> Option<u8> {
        let (id, seat) = self.hero.seat?;
        let c = self.cars.iter().find(|c| c.id == id)?;
        let many = c.kind.facts().seats.len() as u8;
        (1..many).map(|k| (seat + k) % many).find(|n| c.seats[usize::from(*n)].is_none() && c.kind.beside(seat).any(|b| b == *n))
    }
    pub fn change_seat(&mut self) {
        let Some((car, _)) = self.hero.seat else { return };
        if self.hero.board.is_some() { return }
        match self.next_seat() { Some(seat) => self.ask(Ask::Sit { car, seat }), None => { self.toast("NO OTHER SEAT IS FREE"); self.cue(Cue::Deny) } }
    }

    /// Everything in the back of one.
    pub fn boot(&self, id: u32) -> Option<(&[u16], &[Item])> {
        self.cars.iter().find(|c| c.id == id).map(|c| (c.heaps.as_slice(), c.items.as_slice()))
    }
}

/// Asked for as a seat: any that is free but the driver's.
pub const ANY_SEAT: u8 = u8::MAX;

/// Whether that seat has walls about it.
fn c_closed(kind: CarKind, seat: u8) -> bool { kind.place(seat).space.is_closed() }

/// What it takes to mend a part, and how much better that makes it.
pub fn fix_price(part: usize) -> Heap {
    use crate::data::stuff::{Stuff, heap};
    match part { ENGINE => heap(Stuff::Parts, 2), TYRES => heap(Stuff::Parts, 1), BATTERY => heap(Stuff::Battery, 1), _ => heap(Stuff::Scrap, 6) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_road() -> (Places, Car) {
        let mut p = Places::new(5);
        // Nothing but flat ground.
        for x in -2..=9 { for z in -2..=2 { let at = IVec2::new(x, z); let mut k = crate::sim::chunk::Chunk::new(at, crate::sim::world::Land::Farms, 1); k.sort(); p.made.insert(at, std::sync::Arc::new(k)); } }
        let mut c = Car::new(1, CarKind::Hatch, Vec3::new(80.0, 0.3, 0.0), -std::f32::consts::FRAC_PI_2, 1.0);
        c.parts = [1.0; 4];
        c.fuel = 30.0;
        c.seats[0] = Some(0);
        (p, c)
    }

    #[test]
    fn the_seats_are_where_the_cabins_have_them() {
        for kind in KINDS { for (a, b) in kind.facts().seats.iter().zip(kind.cabin().places) { assert_eq!(*a, b.hips, "{kind:?}") } }
    }

    #[test]
    fn a_car_goes_stops_and_turns() {
        let (p, mut c) = open_road();
        for _ in 0..60 * 5 { c.drive(&p, 1.0, 0.0, 0.0, false, Paint::Slate, 1.0 / 60.0); }
        assert!(c.pace() > 12.0, "{}", c.pace());
        assert!(c.at.x > 100.0 && c.at.is_finite());
        let yaw = c.yaw;
        for _ in 0..30 { c.drive(&p, 0.3, 0.0, 1.0, false, Paint::Slate, 1.0 / 60.0); }
        assert!(c.yaw < yaw - 0.2, "right is right");
        for _ in 0..60 * 4 { c.drive(&p, 0.0, if c.pace() > 0.3 { 1.0 } else { 0.0 }, 0.0, false, Paint::Slate, 1.0 / 60.0); }
        assert!(c.pace().abs() < 0.6);
    }

    #[test]
    fn nobody_gets_out_through_a_wall() {
        let mut g = Game::open(crate::sim::game::WorldSave::default(), crate::sim::body::Life::new("X"));
        g.places = open_road().0;
        let at = IVec2::new(1, 0);
        let mut k = crate::sim::chunk::Chunk::new(at, crate::sim::world::Land::Farms, 1);
        let (mid, wide) = (Vec3::new(90.0, 0.0, 30.0), CarKind::Hatch.facts().half.x);
        // A thin wall right along its left side.
        k.solid(Vec3::new(mid.x - wide - 0.24, 0.0, 10.0), Vec3::new(mid.x - wide, 3.0, 50.0), 0);
        k.sort();
        g.places.made.insert(at, std::sync::Arc::new(k));
        g.cars = vec![Car::new(7, CarKind::Hatch, mid, 0.0, 1.0)];
        g.hero.seat = Some((7, 0));
        g.leave_car();
        // Over to the seat beside first, and then out.
        for _ in 0..150 { g.drive_step(&Input::default(), DT) }
        assert!(g.hero.seat.is_none() && g.hero.at.x > mid.x + wide, "{}", g.hero.at);
    }

    #[test]
    fn without_fuel_it_does_not() {
        let (p, mut c) = open_road();
        c.fuel = 0.0;
        for _ in 0..60 { c.drive(&p, 1.0, 0.0, 0.0, false, Paint::Slate, 1.0 / 60.0); }
        assert!(c.pace().abs() < 0.5);
        assert_eq!(c.wrong(), Some("NO FUEL"));
    }

    /// Flat ground everywhere near, somebody at the wheel of one of these going west to east, and what else is there.
    fn with(kind: CarKind, blocks: &[(Vec3, Vec3)]) -> (Places, Car) {
        let (mut p, mut c) = open_road();
        for (min, max) in blocks {
            let (lo, hi) = (super::super::world::chunk_of(*min), super::super::world::chunk_of(*max));
            for (at, k) in &mut p.made { if at.cmpge(lo).all() && at.cmple(hi).all() { std::sync::Arc::make_mut(k).solid(*min, *max, 0) } }
        }
        for k in p.made.values_mut() { let k = std::sync::Arc::make_mut(k); k.sort() }
        c = Car { kind, fuel: 9.0, ..c };
        c.at.y = 0.0;
        (p, c)
    }
    const DT: f32 = 1.0 / 60.0;
    const KINDS: [CarKind; 5] = [CarKind::Hatch, CarKind::Pickup, CarKind::Van, CarKind::Truck, CarKind::Bike];

    #[test]
    fn a_kerb_is_felt_and_not_flown_over() {
        for kind in KINDS {
            for high in [0.12, 0.2] {
                let (p, mut c) = with(kind, &[(Vec3::new(100.0, 0.0, -20.0), Vec3::new(112.0, high, 20.0))]);
                c.vel = Vec2::new(15.0, 0.0);
                let (mut top, mut hard) = (0.0_f32, 0.0_f32);
                for _ in 0..60 * 4 { hard = hard.max(c.drive(&p, 0.3, 0.0, 0.0, false, Paint::Slate, DT).0); top = top.max(c.at.y); }
                assert!(top > high * 0.7 && top < high + 0.14, "{kind:?}: over a kerb of {high} it is {top} up");
                assert!(hard < 4.5 && c.at.x > 125.0 && c.at.y.abs() < 0.03, "{kind:?} {hard} {}", c.at);
            }
        }
    }

    #[test]
    fn one_steers_away_from_a_wall() {
        for kind in KINDS {
            let (p, mut c) = with(kind, &[(Vec3::new(70.0, 0.0, 6.0), Vec3::new(127.0, 3.0, 6.5))]);
            // Beside it, as close as it gets, and with the wall on the right.
            c.at.z = 6.0 - c.half().x * 0.92 - 0.002;
            c.vel = Vec2::new(3.0, 0.0);
            for _ in 0..90 { c.drive(&p, 0.4, 0.0, -1.0, false, Paint::Slate, DT); }
            assert!(c.at.z < 4.6 - c.half().x * 0.92, "{kind:?} {}", c.at);
        }
    }

    #[test]
    fn nothing_gets_into_the_middle_of_one_and_nothing_is_driven_through() {
        for kind in KINDS {
            // A post in the middle of it, from the side.
            let (p, c) = with(kind, &[(Vec3::new(81.0, 0.0, 2.9), Vec3::new(81.2, 5.0, 3.1))]);
            let at = |x: f32| Car { at: Vec3::new(x, 0.0, 3.0), ..c.clone() };
            for n in 0..40 { let x = 81.1 - c.half().z * 0.9 + n as f32 / 40.0 * c.half().z * 1.8; assert!(at(x).meets(&p, 0.0, Vec2::ZERO).is_some() || kind == CarKind::Truck && (x - 81.1).abs() > 1.0 && (x - 81.1).abs() < 1.5, "{kind:?} {x}") }
            // Pushed a little into a wall, with all it has.
            let (p, mut c) = with(kind, &[(Vec3::new(90.0, 0.0, -20.0), Vec3::new(90.4, 3.0, 20.0))]);
            c.at.x = 90.0 - c.half().z + 0.1;
            c.vel = Vec2::new(15.0, 0.0);
            for _ in 0..240 { c.drive(&p, 1.0, 0.0, 0.0, false, Paint::Slate, DT); assert!(c.at.x < 90.4, "{kind:?} {}", c.at) }
        }
    }

    #[test]
    fn a_car_that_is_left_stands_still_soon() {
        for vel in [-8.0, 12.0] {
            let (p, mut c) = with(CarKind::Hatch, &[]);
            c.seats[0] = None;
            c.vel = Vec2::new(vel, 0.0);
            let from = c.at.x;
            for _ in 0..60 * 6 { c.drive(&p, 0.0, 0.35, 0.0, false, Paint::Slate, DT); }
            assert!(c.vel.length() < 0.05 && (c.at.x - from).abs() < 20.0, "{vel}: {} {}", c.vel, c.at.x - from);
        }
    }

    /// Somebody at the wheel of one of these, on the road out of where all begins.
    fn driving(kind: CarKind) -> Game {
        let mut g = Game::open(super::super::game::WorldSave::default(), super::super::body::Life::new("X"));
        let (p, c) = with(kind, &[]);
        (g.places.made, g.places.world) = (p.made, p.world);
        g.hero.at = c.at;
        g.foes.clear();
        g.cars = vec![Car { seats: [None; 4], used: true, ..c }];
        g.settle(0, Ask::Sit { car: 1, seat: 0 });
        assert_eq!(g.hero.seat, Some((1, 0)));
        // They have sat down.
        g.hero.board = None;
        g
    }

    fn steps(g: &mut Game, seconds: f32) { for _ in 0..(seconds / DT) as u32 { g.drive_step(&Input::default(), DT) } }

    /// Every door gives its own seat, one gets in and out by it in about a second, and stands beside it after.
    #[test]
    fn a_door_gives_its_own_seat_and_one_gets_out_by_it() {
        for kind in KINDS {
            for seat in 0..kind.doors().len() as u8 {
                let mut g = driving(kind);
                g.out_at_once();
                let stands = g.cars[0].out(kind.stands(seat, -1.0));
                g.hero.at = stands;
                g.settle(0, Ask::Sit { car: 1, seat });
                assert_eq!(g.hero.seat, Some((1, seat)), "{kind:?}");
                assert!(g.hero.board.is_some_and(|b| b.way == Way::Door(seat) && b.k == 0.0) && !g.sits_still());
                let (mut last, mut worst, mut n) = (g.hero.at, 0.0_f32, 0);
                while g.hero.board.is_some() && n < 200 { g.drive_step(&Input::default(), DT); worst = worst.max(g.hero.at.distance(last) / DT); last = g.hero.at; n += 1 }
                assert!((30..90).contains(&n) && worst < 6.0, "{kind:?} {seat}: {n} steps, {worst} m/s");
                assert!((g.hero.at + Vec3::Y * super::super::body::EYE).distance(g.cars[0].out(g.cars[0].eyes(seat))) < 0.01);
                g.leave_car();
                assert!(g.hero.seat.is_some(), "not at once");
                steps(&mut g, 1.4);
                assert!(g.hero.seat.is_none() && g.hero.board.is_none() && g.cars[0].seats.iter().all(Option::is_none));
                assert!(xz(g.hero.at - stands).length() < 0.05, "{kind:?} {seat}: beside its own door: {} {stands}", g.hero.at);
            }
        }
    }

    /// One that is taken is taken, and nobody climbs from the bed into the cab.
    #[test]
    fn no_other_seat_is_given() {
        for kind in KINDS {
            let many = kind.doors().len() as u8;
            for seat in 0..many {
                let mut g = driving(kind);
                g.out_at_once();
                g.cars[0].seats[usize::from(seat)] = Some(3);
                g.settle(0, Ask::Sit { car: 1, seat });
                assert_eq!(g.hero.seat, None, "{kind:?} {seat}");
                g.cars[0].seats[usize::from(seat)] = None;
                g.settle(0, Ask::Sit { car: 1, seat });
                steps(&mut g, 1.4);
                for to in 0..many {
                    let was = g.hero.seat;
                    g.settle(0, Ask::Sit { car: 1, seat: to });
                    steps(&mut g, 1.4);
                    let from = was.unwrap().1;
                    assert_eq!(g.hero.seat.unwrap().1, if kind.beside(from).any(|n| n == to) { to } else { from }, "{kind:?}: from {from} to {to}");
                }
            }
        }
    }

    /// One changes one's mind, the car rolls away, and one is hurt: none of it leaves anybody in between.
    #[test]
    fn nothing_breaks_getting_in() {
        let mut g = driving(CarKind::Pickup);
        g.out_at_once();
        g.hero.at = g.cars[0].out(CarKind::Pickup.stands(1, 1.0));
        g.settle(0, Ask::Sit { car: 1, seat: 1 });
        steps(&mut g, 0.4);
        g.leave_car();
        steps(&mut g, 0.6);
        assert!(g.hero.seat.is_none() && g.cars[0].seats[1].is_none());
        g.settle(0, Ask::Sit { car: 1, seat: 1 });
        g.cars[0].vel = Vec2::new(14.0, 0.0);
        let from = g.cars[0].at;
        steps(&mut g, 0.4);
        g.hurt(5.0, from);
        steps(&mut g, 0.8);
        assert!(g.sits_still() && g.hero.board.is_none() && g.cars[0].at.distance(from) > 3.0 && g.hero.at.distance(g.cars[0].at) < 2.0);
    }

    #[test]
    fn whoever_goes_down_in_a_crash_is_out_of_the_car() {
        let mut g = driving(CarKind::Hatch);
        let k = std::sync::Arc::make_mut(g.places.made.get_mut(&IVec2::new(1, 0)).unwrap());
        k.solid(Vec3::new(90.0, 0.0, 0.0), Vec3::new(91.0, 4.0, 20.0), 0);
        k.sort();
        g.cars[0].at.z = 5.0;
        g.cars[0].vel = Vec2::new(24.0, 0.0);
        (g.hero.life.health, g.hero.guard) = (1.0, 0.0);
        for _ in 0..60 { g.drive_step(&Input::default(), DT); }
        assert!(g.hero.down.is_some() && g.hero.seat.is_none());
        assert_eq!(g.cars[0].seats[0], None, "nobody is left at the wheel");
        assert!(xz(g.hero.at - g.cars[0].at).length() > 0.9, "and nobody lies in it");
    }

    #[test]
    fn a_ram_fells_or_throws_a_common_foe_and_a_great_one_stops_a_car() {
        use crate::data::foes::Kind;
        for car in KINDS {
            for kind in [Kind::Husk, Kind::Tick, Kind::Hound, Kind::Runner] {
                let mut g = driving(car);
                let at = g.cars[0].at + Vec3::new(g.cars[0].half().z + 1.5, 0.0, 0.1);
                let (id, was) = { let f = g.spawn(kind, 1, at); f.mind.calm = true; (f.id, f.health) };
                g.cars[0].vel = Vec2::new(10.0, 0.0);
                let mut rams = 0;
                for _ in 0..40 { g.drive_step(&Input { gas: 0.3, ..Input::default() }, DT); g.foes_step(DT); rams += g.news.drain(..).filter(|n| matches!(n, News::Ram { .. })).count() }
                let f = g.foes.iter().find(|f| f.id == id);
                assert!(rams >= 1, "{car:?} {kind:?} is not felt");
                assert!(f.is_none_or(|f| !f.alive() || f.health < was * 0.8 && f.at.distance(at) > 1.2), "{car:?} {kind:?} {:?}", f.map(|f| (f.health, f.at - at)));
                assert!(g.cars[0].pace() > 5.0, "and it goes on");
            }
            let mut g = driving(car);
            let at = g.cars[0].at + Vec3::new(g.cars[0].half().z + 3.0, 0.0, 0.0);
            let id = { let f = g.spawn(Kind::Foreman, 20, at); f.mind.calm = true; f.id };
            g.cars[0].vel = Vec2::new(12.0, 0.0);
            for _ in 0..90 { g.drive_step(&Input { gas: 1.0, ..Input::default() }, DT); }
            let f = g.foes.iter().find(|f| f.id == id).unwrap();
            assert!(f.alive() && g.cars[0].at.x < f.at.x - g.cars[0].half().z * 0.8, "{car:?} is through it: {} {}", g.cars[0].at, f.at);
        }
    }

    #[test]
    fn nobody_walks_through_a_car() {
        let mut g = driving(CarKind::Van);
        g.out_at_once();
        let c = g.cars[0].clone();
        let id = { let f = g.spawn(crate::data::foes::Kind::Husk, 1, c.at + Vec3::new(0.3, 0.0, 3.0)); f.mood = super::super::foe::Mood::Walk; f.mind.goal = Some(c.at - Vec3::Z * 9.0); f.id };
        g.hero.at = c.at + Vec3::new(0.0, 0.0, -30.0);
        for _ in 0..60 * 8 {
            g.foes_step(DT);
            let f = g.foes.iter().find(|f| f.id == id).unwrap();
            let d = (f.at - c.at).abs();
            assert!(d.x > c.half().z - 0.05 || d.z > c.half().x - 0.05, "{d}");
        }
    }

    #[test]
    fn the_train_takes_a_parked_car_with_it() {
        use super::super::world::train;
        let g = driving(CarKind::Truck);
        let mut g = g;
        g.clock += 30.0;
        let (mid, _) = train::near(Vec3::new(4.5 * 64.0, 0.0, 0.0), g.clock).next().unwrap();
        for yaw in [0.0, 1.57] {
            let mut c = Car { at: Vec3::new(mid.x + 1.0, 0.0, mid.z), yaw, vel: Vec2::ZERO, ..g.cars[0].clone() };
            let wide = if yaw == 0.0 { c.half().x } else { c.half().z };
            assert!(g.by_train(&mut c) > 5.0);
            assert!(c.at.x - mid.x > train::WAGON.x + wide * 0.98, "it lies beside it, not in it");
        }
    }

    #[test]
    fn a_lake_takes_a_car_and_gives_its_people_back() {
        let mut g = Game::open(super::super::game::WorldSave { seed: 1, ..Default::default() }, super::super::body::Life::new("X"));
        // The nearest lake that is wide enough.
        let deep = |g: &Game, p: Vec2| { let c = super::super::world::chunk_of(Vec3::new(p.x, 0.0, p.y)); g.places.world.height(&g.places.world.corners(c), c, p) < -2.55 };
        let lake = (1..60).flat_map(|r: i32| (-r..=r).flat_map(move |x| [(x, -r), (x, r), (-r, x), (r, x)])).map(|(x, z)| Vec2::new(x as f32, z as f32) * 40.0)
            .find(|p| (-3..=3).all(|x| (-3..=3).all(|z| deep(&g, *p + Vec2::new(x as f32, z as f32) * 7.0))) && { let at = Vec3::new(p.x, 0.0, p.y); g.need_land(at); g.places.ice(at) }).expect("a lake");
        println!("a lake at {lake}");
        let at = Vec3::new(lake.x, g.places.ground(lake.x, lake.y), lake.y);
        for drives in [true, false] {
            g.foes.clear();
            g.hero.at = at + Vec3::X * 3.0;
            g.hero.life.health = 90.0;
            let mut c = Car::new(9, CarKind::Pickup, at, 0.0, 1.0);
            (c.used, c.heaps) = (true, vec![3]);
            g.cars = vec![c];
            if drives { g.settle(0, Ask::Sit { car: 9, seat: 0 }); }
            let (mut cracks, mut lowest, mut offered) = (0, 0.0_f32, false);
            for _ in 0..60 * 12 {
                g.drive_step(&Input::default(), DT);
                cracks += g.news.drain(..).filter(|n| matches!(n, News::Ice { .. })).count();
                if let Some(c) = g.cars.first() { lowest = lowest.min(c.at.y - at.y); offered |= g.is_sinking(c) && g.hero.seat.is_none() && matches!(g.prompt().map(|p| p.what), Some(super::super::deeds::Thing::Car(..) | super::super::deeds::Thing::Hood(_) | super::super::deeds::Thing::Boot(_))) }
            }
            assert!(g.cars.is_empty() && lowest < -1.5 && cracks > 2, "it went down: {lowest} {cracks}");
            assert!(!offered, "nobody is asked to get into a car that sinks");
            assert!(g.hero.seat.is_none() && g.hero.down.is_none() && g.hero.life.health > 40.0);
            assert!(g.hero.at.y > at.y - 0.05 && xz(g.hero.at - at).length() > 0.9, "{} {at}", g.hero.at);
        }
    }
}
