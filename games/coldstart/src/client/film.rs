//! Filming the game for a trailer. `COLDSTART_FILM=<shot>` sets one of [`SHOTS`] up, plays it with hands
//! and eyes of its own, and writes every frame of it, and what is heard with it, into the folder
//! `COLDSTART_FILM_TO`. Each frame is a thirtieth of a second however long it takes to draw.
//! `trailer.sh` films them all and cuts them together.

use super::{Open, Play, scene::Shine};
use crate::{
    data::{foes::Kind, stuff::{Element, Heap, Rare, Stuff}},
    sim::{
        Game, Input, ball,
        bag::Item,
        body::{Hand, Life, flat, toward},
        car::Car,
        chunk::{CarKind, Holds, Station},
        arrive::Comes, ember, fairground,
        foe::Mood,
        game::{Ask, Blow, DANCES, EMOTES_FROM, FIVES, Mate, News, Page, Pose, WorldSave},
        loot::{self, Loot},
        pastime::{Sport, VAULT},
        trade::{Offer, Says},
        world::{CHUNK, HIGHWAY, chunk_of},
    },
};
use bevy::{prelude::*, render::view::screenshot::Screenshot, time::TimeUpdateStrategy};
use oz_core::rng::Rng;
use oz_engine::{canvas::{AMBER, Canvas, Ink, PALE, fade, width}, capture::save_ppm, warmup::Warmup};
use std::{f32::consts::{PI, TAU}, sync::OnceLock, time::Duration};

/// Pictures a second.
pub const RATE: u32 = 30;
/// Pictures that pass before the film runs, while the shaders, the meshes and the sounds come in.
const LEADS_IN: u32 = 44;
/// Pictures that are waited for once the last one has been asked for.
const LEADS_OUT: u32 = 10;
const WORLD: u64 = 1;
/// Embers, until the sun is up.
const ALL_OF_THEM: u16 = 55;
/// Seconds into a day: grey as it ever is, a while before the siren, and deep in the night.
const GREY: f64 = 240.0;
const DUSK: f64 = 727.0;
const NIGHT: f64 = 900.0;

/// Which shot is being filmed, if any.
pub fn shot() -> Option<&'static str> {
    static SHOT: OnceLock<Option<String>> = OnceLock::new();
    SHOT.get_or_init(|| std::env::var("COLDSTART_FILM").ok()).as_deref()
}
fn into() -> String {
    std::env::var("COLDSTART_FILM_TO").unwrap_or_else(|_| ".".into())
}

/// Seconds into the shot of the siren at which the street breaks open.
const BREAKS_OUT: f32 = 1.75;
/// Metres a second at which they come to the window that is being boarded up.
const TO_THE_WINDOW: f32 = 5.5;

impl View {
    /// Something is being filmed.
    pub fn plays(&self) -> bool {
        self.long > 0.0
    }
    /// Between its first picture and its last.
    pub fn runs(&self) -> bool { self.long > 0.0 && self.now >= 0.0 && self.now < self.long }
}
/// Written as it is, for two ears.
pub fn keep_sound(heard: &[i16]) {
    let bytes: Vec<u8> = heard.iter().flat_map(|s| s.to_le_bytes()).collect();
    if let Err(e) = std::fs::write(format!("{}/sound.raw", into()), bytes) { warn!("the sound was not kept: {e}") }
}

/// Where a shot is looked at from, if not out of somebody's eyes.
#[derive(Clone, Copy)]
pub struct Camera { pub at: Vec3, pub yaw: f32, pub pitch: f32, pub roll: f32, pub fov: f32 }

/// What a film changes about how the game is shown. Nothing, while nobody films.
#[derive(Default)]
pub struct View {
    pub camera: Option<Camera>,
    /// What the hands do instead of those of whoever sits there.
    pub hands: Option<Input>,
    /// How far from ready the gun in hand is shown, and how far it is thrown back, whatever was fired.
    pub fired: Option<(f32, f32)>,
    /// Without anything written over it.
    pub bare: bool,
    /// Only what is written in the middle: the cross, the numbers, what fell.
    pub spare: bool,
    /// Lamps that stand where the camera does not see them.
    pub lamps: Vec<Shine>,
    /// Whoever is played is seen from outside.
    pub shows_me: bool,
    words: Vec<(f32, f32, i32, &'static str)>,
    title: bool,
    now: f32,
    long: f32,
}

/// How long each shot is, in seconds, and where it begins: across, down, the way one looks, and when.
const SHOTS: [(&str, f32, [f32; 3], f64); 40] = [
    ("sun", 4.0, [262.0, -120.0, 0.0], GREY), ("street", 4.0, [256.0, -96.0, 0.0], GREY), ("face", 4.0, [64.0, -30.0, 0.0], NIGHT), ("siren", 4.0, [64.0, 20.0, 0.0], DUSK),
    ("title", 2.0, [32.0, 48.0, 0.0], NIGHT), ("fight", 4.0, [256.0, -96.0, 0.0], GREY), ("blade", 2.0, [256.0, -100.0, 0.0], GREY), ("loot", 2.0, [64.0, 30.0, 0.0], NIGHT),
    ("shells", 2.0, [64.0, -30.0, 0.0], GREY), ("strider", 2.0, [256.0, -100.0, 0.0], GREY), ("train", 2.0, [64.0, 40.0, 0.0], NIGHT),
    ("drive", 4.0, [0.0, -352.0, 0.0], GREY), ("bike", 2.0, [-610.0, 60.0, 1.2], GREY), ("garage", 2.0, [64.0, 40.0, 0.0], GREY), ("ram", 2.0, [0.0, -352.0, 0.0], GREY),
    ("hotel", 2.0, [-352.0, -70.0, 0.0], GREY), ("vault", 2.0, [-356.0, 166.0, 0.0], NIGHT), ("mast", 2.0, [-214.0, 110.0, 0.7], NIGHT),
    ("camp", 4.0, [150.0, 235.0, 0.0], NIGHT), ("build", 4.0, [80.6, 46.0, 0.0], NIGHT), ("gear", 2.0, [32.0, 52.0, 0.0], NIGHT), ("trade", 2.0, [32.0, 52.0, 0.0], NIGHT), ("map", 2.0, [64.0, 40.0, 0.0], NIGHT), ("revive", 2.0, [256.0, -100.0, 0.0], NIGHT), ("wheel", 4.0, [34.0, 172.0, 0.0], GREY), ("dance", 2.0, [41.0, 176.0, 0.0], NIGHT), ("goal", 2.0, [41.0, 171.0, 0.0], GREY),
    ("race", 2.0, [256.0, -70.0, 0.0], GREY), ("range", 2.0, [45.0, 157.4, 0.0], GREY), ("five", 2.0, [32.0, 172.0, 0.0], NIGHT), ("fireworks", 2.0, [32.0, 178.0, 0.5], NIGHT),
    ("horde", 2.0, [256.0, -100.0, 0.0], NIGHT), ("crier", 4.0, [256.0, -96.0, 0.0], GREY), ("great1", 1.0, [64.0, 40.0, 0.0], NIGHT), ("great2", 1.0, [64.0, -30.0, 0.0], NIGHT),
    ("great3", 1.0, [262.0, -120.0, 0.0], NIGHT), ("great4", 1.0, [64.0, 20.0, 0.0], NIGHT), ("blast", 2.0, [64.0, 40.0, 0.0], NIGHT), ("fire", 4.0, [32.0, 43.0, 0.0], GREY), ("end", 8.0, [32.0, 50.0, 0.0], GREY),
];

pub struct FilmPlugin;

impl Plugin for FilmPlugin {
    fn build(&self, app: &mut App) {
        if shot().is_none() { return }
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_nanos(1_000_000_000 / u64::from(RATE)))).add_systems(Last, roll);
    }
}

fn film(from: Vec3, to: Vec3, fov: f32) -> Option<Camera> {
    let d = to - from;
    Some(Camera { at: from, yaw: toward(Vec2::new(d.x, d.z)), pitch: d.y.atan2(d.x.hypot(d.z)), roll: 0.0, fov })
}
fn ease(t: f32) -> f32 { oz_core::noise::smooth(t.clamp(0.0, 1.0)) }
/// On the ground, or on whatever stands there.
fn lies(g: &Game, x: f32, z: f32) -> Vec3 {
    let y = g.places.ground(x, z);
    Vec3::new(x, g.places.support(Vec3::new(x, y + 1.0, z), 0.3, 2.0).max(y), z)
}
fn side(yaw: f32) -> Vec3 { let f = flat(yaw); Vec3::new(-f.y, 0.0, f.x) }
fn fore(yaw: f32) -> Vec3 { let f = flat(yaw); Vec3::new(f.x, 0.0, f.y) }

fn gun(seed: u64, least: Rare, wants: impl Fn(&crate::data::guns::Gun) -> bool) -> Item {
    let mut rng = Rng::new(seed);
    let mut last = loot::thing(&mut rng, 14, 1.0, least, Some(0));
    for _ in 0..600 {
        if let Item::Gun { seed, .. } = last && wants(&seed.build()) { break }
        last = loot::thing(&mut rng, 14, 1.0, least, Some(0));
    }
    if let Item::Gun { seed, .. } = last { Item::gun(seed) } else { last }
}

/// The friends, one after another, so far ahead and to the side.
fn friends(g: &mut Game, spots: &[(f32, f32)], doing: u8) {
    let (me, yaw) = (g.hero.at, g.hero.yaw);
    for (n, (ahead, right)) in spots.iter().enumerate() {
        let p = me + fore(yaw) * *ahead + side(yaw) * *right;
        let at = lies(g, p.x, p.z);
        let armed = gun(70 + n as u64 * 7, Rare::Great, |b| b.stats.pellets == 1);
        let (seed, blade) = (if let Item::Gun { seed, .. } = armed { Some(seed) } else { None }, if let Item::Blade { seed, .. } = g.hero.life.blade { Some(seed) } else { None });
        g.mates.push(Mate { id: n as u8 + 1, name: ["WREN", "MOSS", "TIN"][n % 3].into(), paint: n as u8 * 2 + 1, level: 14, at, down: false, stories: false, back_to_back: false, since: 0.0, pose: Pose { at, yaw, health: 95.0, gun: seed, blade, doing, t: 0.3 * n as f32, aim: 1.0, ..Pose::default() } });
    }
}
fn foe(g: &mut Game, kind: Kind, ahead: f32, right: f32, mood: Mood) -> u32 {
    let (me, yaw) = (g.hero.at, g.hero.yaw);
    let p = me + fore(yaw) * ahead + side(yaw) * right;
    let at = lies(g, p.x, p.z);
    let e = g.spawn(kind, 10, at);
    e.yaw = toward(Vec2::new(me.x - at.x, me.z - at.z));
    e.mood = mood;
    // Until it is their turn.
    (e.mind.calm, e.mind.wait) = (true, 1000.0);
    e.id
}
fn wakes(g: &mut Game) {
    let me = g.hero.at;
    for f in &mut g.foes { (f.mind.calm, f.mind.wait, f.mood, f.mind.goal, f.mind.hunter) = (false, 0.1, Mood::Hunt, Some(me), true) }
}
fn drives(g: &mut Game, kind: CarKind, pace: f32) -> u32 {
    let id = g.new_id();
    let mut c = Car::new(id, kind, g.hero.at + Vec3::Y * 0.2, g.hero.yaw, 1.0);
    (c.fuel, c.used, c.lamps) = (20.0, true, true);
    c.vel = flat(g.hero.yaw) * pace;
    g.cars.push(c);
    g.settle(g.me, Ask::Sit { car: id, seat: 0 });
    g.hero.board = None;
    id
}
/// The middle of the road that runs north and south here, so far along.
fn road(g: &Game, x: f32, z: f32) -> f32 {
    let line = (x / CHUNK).round() as i32;
    line as f32 * CHUNK + if line.rem_euclid(HIGHWAY) == 0 { g.places.world.wander(line, true, z) } else { 0.0 }
}
fn blasts(g: &mut Game, at: Vec3, reach: f32, element: Element) { g.news.push(News::Blast { at, reach, element }) }
fn falls(g: &mut Game, id: u32, by: f32, push: Vec2) {
    let Some(f) = g.foes.iter().find(|f| f.id == id && f.alive()) else { return };
    let blow = Blow { foe: id, harm: f.most * by, shake: 30.0, element: Element::None, takes: false, push, head: true, at: f.head().0, blade: false };
    g.settle(g.me, Ask::Blow(blow));
}
/// A friend shoots at the nearest of them.
fn shoots(g: &mut Game, n: usize, harm: f32) {
    let Some(m) = g.mates.get(n) else { return };
    let (who, at, seed) = (m.id, m.at, m.pose.gun);
    let Some((id, to)) = g.foes.iter().filter(|f| f.alive()).min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at))).map(|f| (f.id, f.middle())) else { return };
    let d = to - at - Vec3::Y * 1.45;
    if let Some(m) = g.mates.get_mut(n) { m.pose.yaw = toward(Vec2::new(d.x, d.z)); m.pose.pitch = d.y.atan2(d.x.hypot(d.z)) }
    if let Some(gun) = seed { g.news.push(News::Fired { who, from: at + Vec3::Y * 1.45 + d.normalize_or_zero() * 0.9, to, gun, silent: false }) }
    falls(g, id, harm, flat(toward(Vec2::new(d.x, d.z))) * 2.0);
}

/// Everything as it is before the film runs.
#[allow(clippy::too_many_lines)]
fn set_up(name: &str) -> (Game, View) {
    let (_, long, place, clock) = *SHOTS.iter().find(|s| s.0 == name).unwrap_or(&SHOTS[0]);
    let mut v = View { bare: true, long, now: -(LEADS_IN as f32) / RATE as f32, ..View::default() };
    let mut life = Life::new("ROWAN");
    (life.level, life.paint, life.tune) = (14, 2, 99_999.0);
    for s in [Stuff::Light, Stuff::Heavy, Stuff::Shell, Stuff::Rocket] { life.bag.put(crate::data::stuff::heap(s, 200)); }
    life.guns = [Some(gun(5, Rare::Storied, |b| b.stats.pellets == 1 && b.stats.interval < 0.13 && b.stats.zoom_steps.is_empty())), Some(gun(9, Rare::Great, |b| b.stats.pellets > 1 && b.element == Element::Fire))];
    let mut g = Game::open(WorldSave { seed: WORLD, clock, ..WorldSave::default() }, life);
    let stands = |g: &mut Game, [x, z, yaw]: [f32; 3]| { g.need_land(Vec3::new(x, 0.0, z)); let at = lies(g, x, z); g.move_to(at + Vec3::Y * 0.05); g.hero.yaw = yaw; g.foes.clear() };
    stands(&mut g, place);
    (g.first_fell, g.hero.life.hand, g.hero.lamp) = (true, Hand::Gun(0), false);
    let free = Vec3::ZERO;
    v.camera = film(g.hero.at + Vec3::Y * 2.0, g.hero.at + Vec3::Y * 2.0 - Vec3::Z, 60.0);
    match name {
        "sun" => v.words = vec![(0.7, 3.8, 3, "THE SUN WENT OUT.")],
        "street" => { v.words = vec![(0.5, 3.8, 3, "THE PEOPLE DID NOT LAST.")]; for (k, a, r) in [(Kind::Husk, 14.0, -1.6), (Kind::Lamphead, 22.0, 2.4), (Kind::Husk, 27.0, -3.4), (Kind::Crawler, 18.0, 3.0), (Kind::Husk, 33.0, 1.0)] { foe(&mut g, k, a, r, Mood::Walk); } }
        "face" => { v.words = vec![(0.5, 3.8, 3, "THEIR MEMORIES DID.")]; foe(&mut g, Kind::Husk, 6.0, 0.0, Mood::Idle); }
        "siren" => { v.words = vec![(0.6, 2.9, 3, "WHEN IT SOUNDS, GET INSIDE.")]; v.camera = None; (g.hero.lamp, g.hero.life.hand) = (true, Hand::Blade); foe(&mut g, Kind::Runner, 8.5, 0.1, Mood::Hunt); if let Some(f) = g.foes.first_mut() { f.comes = Comes::Ground } }
        "title" => { v.title = true; for n in 0..6 { let a = n as f32 * 0.9 - 2.2; foe(&mut g, Kind::Husk, 9.0 + (n % 2) as f32 * 2.0, a * 3.0, Mood::Walk); } }
        "fight" => { v.camera = None; for (n, (k, a, r)) in [(Kind::Husk, 5.4, 0.4), (Kind::Husk, 7.0, -1.8), (Kind::Lamphead, 8.6, 1.9), (Kind::Runner, 13.0, -1.0), (Kind::Usher, 10.6, 0.4), (Kind::Husk, 11.0, -3.2), (Kind::Runner, 18.0, 2.0), (Kind::Husk, 14.0, 3.0), (Kind::Nurse, 13.0, 1.0), (Kind::Runner, 21.0, -2.0), (Kind::Husk, 17.0, -0.6), (Kind::Runner, 25.0, 0.8), (Kind::Gasman, 19.0, 1.4), (Kind::Runner, 28.0, -1.4), (Kind::Husk, 20.0, 0.2)].into_iter().enumerate() { let id = foe(&mut g, k, a, r, Mood::Idle); if let Some(f) = g.foes.iter_mut().find(|f| f.id == id) { f.health *= 0.7; f.plate = 0.0; f.yaw += n as f32 * 0.1 } } friends(&mut g, &[(2.0, -4.2), (2.4, 4.4)], 0); }
        "blade" => { v.camera = None; g.hero.life.hand = Hand::Blade; for (a, r) in [(3.6, 0.0), (5.4, -0.9), (6.2, 0.8)] { let id = foe(&mut g, Kind::Husk, a, r, Mood::Idle); if let Some(f) = g.foes.iter_mut().find(|f| f.id == id) { f.health *= 0.2; f.plate = 0.0 } } }
        "loot" => { v.words = vec![(0.2, 2.0, 3, "NO TWO GUNS ALIKE.")]; foe(&mut g, Kind::PiggyBank, 5.0, 0.0, Mood::Idle); }
        "shells" => { v.camera = None; g.hero.life.hand = Hand::Gun(1); for (k, a, r) in [(Kind::Usher, 3.4, 0.0), (Kind::Husk, 4.4, 1.4), (Kind::Husk, 4.0, -1.5)] { let id = foe(&mut g, k, a, r, Mood::Idle); if let Some(f) = g.foes.iter_mut().find(|f| f.id == id) { f.health *= 0.3; f.plate = 0.0 } } }
        "strider" => { foe(&mut g, Kind::Strider, 13.0, 0.4, Mood::Walk); friends(&mut g, &[(4.0, -2.6), (5.5, 3.2), (3.4, 2.0)], 0); }
        "train" => { foe(&mut g, Kind::Locomotive, 34.0, 0.0, Mood::Walk); friends(&mut g, &[(8.0, -1.2), (7.0, 1.4)], 0); v.words = vec![(0.1, 2.0, 3, "SIXTY KINDS OF THEM.")]; }
        "drive" | "ram" => {
            let (x, z) = (road(&g, place[0], place[1]), place[1]);
            stands(&mut g, [x, z, 0.0]);
            let id = drives(&mut g, if name == "ram" { CarKind::Truck } else { CarKind::Pickup }, 21.0);
            if name == "drive" { v.words = vec![(0.5, 3.8, 3, "A WORLD WITHOUT AN END.")] }
            friends(&mut g, &[(0.0, 1.0), (0.0, 2.0), (0.0, 3.0)], 0);
            for (n, m) in g.mates.iter_mut().enumerate() { m.pose.seat = Some((id, n as u8 + 1)) }
            if let Some(c) = g.cars.iter_mut().find(|c| c.id == id) { for n in 1..4 { c.seats[n] = Some(n as u8) } }
            if name == "ram" {
                // They stand in the way.
                v.words = vec![(0.1, 2.0, 3, "DO NOT BRAKE.")];
                let mut rng = Rng::new(8);
                for n in 0..12 { let a = 26.0 + n as f32 * 2.6; let r = 1.6 + rng.range(-1.5, 1.5); let p = g.hero.at - Vec3::Z * a; let off = road(&g, p.x, p.z) - g.hero.at.x; let i = foe(&mut g, [Kind::Husk, Kind::Husk, Kind::Lamphead][n % 3], a, off + r, Mood::Walk); if let Some(f) = g.foes.iter_mut().find(|f| f.id == i) { f.mind.goal = Some(f.at) } }
            }
            v.shows_me = true;
        }
        "garage" => {
            v.words = vec![(0.1, 2.0, 3, "LOOT EVERY GARAGE.")];
            // The nearest one with a safe in it: one stands in its gate and looks in.
            let found = (0..28).flat_map(|r| (-r..=r).flat_map(move |x| [IVec2::new(x, r), IVec2::new(x, -r), IVec2::new(r, x), IVec2::new(-r, x)])).find_map(|c| {
                let k = g.places.chunk(c);
                k.holds.iter().filter(|h| h.kind == Holds::GunSafe).find_map(|h| k.holds.iter().find(|o| o.kind == Holds::PartsRack && o.at.distance(h.at) < 6.0).map(|o| (h.at, o.at)))
            });
            if let Some((safe, rack)) = found {
                let back = (rack.z - safe.z).signum();
                stands(&mut g, [(safe.x + rack.x) * 0.5, rack.z - back * 6.4, if back < 0.0 { 0.0 } else { PI }]);
                // On its floor, and not on its roof.
                let at = Vec3::new(g.hero.at.x, g.places.ground(g.hero.at.x, g.hero.at.z) + 0.1, g.hero.at.z);
                g.move_to(at);
            }
        }
        "crier" => { v.words = vec![(0.3, 3.8, 3, "DO NOT LET IT SEE YOU.")]; foe(&mut g, Kind::Crier, 34.0, 1.0, Mood::Walk); friends(&mut g, &[(5.0, -1.9), (6.4, 1.6)], 0); for m in &mut g.mates { (m.pose.lamp, m.pose.crouch) = (true, true) } }
        "bike" => { drives(&mut g, CarKind::Bike, 17.0); v.shows_me = true }
        "hotel" => v.words = vec![(0.1, 2.0, 3, "THE BEST OF IT IS ON THE ROOF.")],
        "vault" => { v.words = vec![(0.1, 2.0, 3, "LOOT EVERYTHING.")]; friends(&mut g, &[(3.0, -3.4), (3.0, 3.6), (0.5, 0.6)], 0); }
        "mast" => { let p = g.places.chunk(chunk_of(g.hero.at)).stations.iter().find(|s| s.0 == Station::Mast).map_or(free, |s| s.1); g.begins(Sport::Mast, p); if let Some(p) = &mut g.pastime { p.t = 70.0 } friends(&mut g, &[(3.0, -2.0), (4.0, 2.0)], 0); for (a, r) in [(16.0, -4.0), (18.0, 2.0), (21.0, 6.0), (15.0, 7.0)] { foe(&mut g, Kind::Runner, a, r, Mood::Walk); } }
        "camp" => {
            v.words = vec![(0.6, 3.8, 3, "WAIT OUT THE DARK.")];
            let p = lies(&g, place[0], place[1] - 5.0);
            g.settle(g.me, Ask::Place { what: crate::data::recipes::Works::Fire, at: p, turn: 0 });
            friends(&mut g, &[(6.8, -1.9), (3.2, -2.0), (5.2, 2.4)], 0);
            for (n, m) in g.mates.iter_mut().enumerate() { let d = p - m.at; m.pose.yaw = toward(Vec2::new(d.x, d.z)); m.pose.doing = EMOTES_FROM + [2, 2, 2][n]; }
        }
        "wheel" => { v.words = vec![(0.3, 3.8, 3, "BRING YOUR FRIENDS.")]; friends(&mut g, &[(6.0, -1.0), (6.4, 0.6), (5.6, 2.0)], EMOTES_FROM) }
        "dance" => { friends(&mut g, &[(3.0, -1.9), (3.6, 0.0), (3.0, 1.9)], EMOTES_FROM + DANCES); for m in &mut g.mates { m.pose.yaw = PI } }
        "goal" => { let at = ball::MIDDLE + Vec3::X * 3.5; g.need_land(at); g.ball.at = at + Vec3::Y * ball::ROUND; g.hero.yaw = -PI / 2.0; g.move_to(at - Vec3::X * 5.0); friends(&mut g, &[(3.4, 0.4), (7.0, 4.0), (8.0, -4.5)], 0); for m in &mut g.mates { m.pose.gun = None } }
        "race" => { drives(&mut g, CarKind::Bike, 16.0); v.shows_me = true; g.rings = [-102.0, -124.0, -150.0].map(|z| Vec3::new(road(&g, 256.0, z), 0.0, z)).to_vec(); for r in &mut g.rings { r.y = g.places.ground(r.x, r.z) } }
        "range" => { let p = g.places.chunk(fairground::AT).stations.iter().find(|s| s.0 == Station::Range).map_or(free, |s| s.1); g.begins(Sport::Range, p); if let Some(p) = &mut g.pastime { p.t = 9.6 - LEADS_IN as f32 / RATE as f32 } }
        "five" => { friends(&mut g, &[(3.0, -0.62), (3.0, 0.62)], EMOTES_FROM + FIVES); for (m, y) in g.mates.iter_mut().zip([-PI / 2.0, PI / 2.0]) { m.pose.yaw = y } }
        "fireworks" => friends(&mut g, &[(6.0, -1.6), (6.4, 0.0), (6.0, 1.6)], EMOTES_FROM + 7),
        "horde" => { v.words = vec![(0.1, 2.0, 3, "SURVIVE THE NIGHT.")]; let mut rng = Rng::new(3); for n in 0..26 { let k = [Kind::Husk, Kind::Runner, Kind::Husk, Kind::Lamphead, Kind::Hound, Kind::Usher][n % 6]; foe(&mut g, k, 9.5 + n as f32 * 0.6, rng.range(-3.8, 3.8), Mood::Walk); } }
        "build" => { v.words = vec![(0.5, 2.6, 3, "BOARD IT UP.")]; friends(&mut g, &[(3.4, 1.1), (2.6, -1.8)], 0); for m in &mut g.mates { m.pose.gun = None } for (n, r) in [0.6, -2.2, 3.4].into_iter().enumerate() { foe(&mut g, [Kind::Husk, Kind::Lamphead, Kind::Runner][n], 9.5 + n as f32, r, Mood::Walk); } }
        "gear" | "trade" | "map" => {
            for n in 0..7 { let i = gun(30 + n * 11, [Rare::Good, Rare::Fine, Rare::Great, Rare::Storied][n as usize % 4], |_| true); g.hero.life.bag.items.push(i) }
            for s in [Stuff::Scrap, Stuff::Wood, Stuff::Cloth, Stuff::Patch] { g.hero.life.bag.put(crate::data::stuff::heap(s, 60)); }
            friends(&mut g, &[(8.0, 26.0), (-30.0, -14.0), (44.0, 6.0)], 0);
            if name == "trade" {
                g.trade_with(1);
                let theirs = Offer { heaps: vec![Heap { what: Stuff::Shell, many: 24 }, Heap { what: Stuff::Patch, many: 2 }], items: vec![g.hero.life.bag.items[3]] };
                for says in [Says::Come(0), Says::Lay(theirs)] { g.settle(1, Ask::Table(says)); }
            }
            for x in -22_i32..=22 { for z in -20_i32..=20 { if x * x + z * z < 330 { g.seen.insert(IVec2::new(x, z)); } } }
        }
        "revive" => { v.words = vec![(0.1, 2.0, 3, "LEAVE NOBODY BEHIND.")]; friends(&mut g, &[(4.0, 0.2), (7.4, 2.6)], 0); if let Some(m) = g.mates.first_mut() { (m.down, m.pose.down, m.pose.yaw) = (true, Some(20.0), PI * 0.5) } }
        "great1" => { foe(&mut g, Kind::Matron, 6.5, 0.0, Mood::Hunt); }
        "great2" => { foe(&mut g, Kind::Conductor, 5.0, 0.0, Mood::Hunt); }
        "great3" => { foe(&mut g, Kind::Chandelier, 7.0, 0.0, Mood::Hunt); if let Some(f) = g.foes.first_mut() { (f.comes, f.age) = (Comes::Above, 0.0) } }
        "great4" => { foe(&mut g, Kind::Carousel, 6.0, 0.0, Mood::Hunt); }
        "blast" => { friends(&mut g, &[(3.0, -2.2), (3.0, 2.2), (2.0, 0.0)], 0); for n in 0..9 { foe(&mut g, Kind::Husk, 11.0 + (n % 3) as f32 * 2.0, (n as f32 - 4.0) * 1.1, Mood::Walk); } }
        "fire" => { v.words = vec![(0.4, 3.9, 3, "BRING BACK THE SUN.")]; friends(&mut g, &[(2.0, -3.4), (3.0, 0.0), (2.0, 3.4)], 0); for m in &mut g.mates { (m.pose.ember, m.pose.gun) = (true, None) } }
        "end" => { v.title = true; v.words = vec![(1.6, 7.8, 2, "ALONE, OR WITH UP TO THREE FRIENDS")]; g.embers = ALL_OF_THEM; friends(&mut g, &[(5.0, -2.2), (5.6, -0.7), (5.4, 0.8)], 0); for m in &mut g.mates { m.pose.gun = None } }
        _ => {}
    }
    // Out of somebody's eyes one sees what they hit; from outside, only what is there.
    v.spare = v.camera.is_none() && name != "siren";
    v.bare = !v.spare;
    (g, v)
}

const WARM: [f32; 3] = [1.0, 0.66, 0.36];
const COOL: [f32; 3] = [0.45, 0.68, 1.0];
const EMBER: [f32; 3] = [1.0, 0.36, 0.18];

/// Where the lamps of a shot stand: ahead, to the right and up, their color and how strong they are.
fn lamps(name: &str) -> &'static [(f32, f32, f32, [f32; 3], f32)] {
    match name {
        "street" => &[(15.0, -4.0, 4.0, WARM, 0.9), (30.0, 3.0, 5.0, COOL, 1.2)],
        "face" => &[(7.6, 2.4, 2.4, EMBER, 1.0), (4.0, 2.6, 2.6, COOL, 0.5)],
        "siren" => &[(12.0, -4.0, 3.0, EMBER, 0.8)],
        "title" => &[(12.0, 0.0, 4.0, WARM, 0.8)],
        "fight" => &[(7.0, -4.0, 4.0, WARM, 1.0), (18.0, 4.0, 5.0, COOL, 1.6)],
        "blade" | "shells" => &[(2.0, -2.4, 3.0, WARM, 0.9), (9.0, 3.0, 4.0, COOL, 1.4)],
        "loot" => &[(2.0, 2.0, 3.0, COOL, 0.6)],
        "strider" => &[(1.0, -3.0, 3.6, COOL, 0.7), (14.0, 4.0, 3.0, EMBER, 1.8)],
        "train" => &[(6.0, -5.0, 4.0, WARM, 0.8)],
        "mast" => &[(1.0, -3.0, 4.0, WARM, 0.9), (12.0, 4.0, 4.0, COOL, 1.4)],
        "dance" | "five" => &[(0.5, 2.0, 3.2, WARM, 0.7), (7.0, -3.0, 3.6, COOL, 1.0)],
        "revive" => &[(2.0, -2.6, 2.6, WARM, 0.8), (9.0, 3.0, 3.0, EMBER, 1.2)],
        "build" => &[(1.0, 0.6, 1.9, WARM, 0.4), (8.0, 0.0, 2.6, COOL, 1.3)],
        "horde" => &[(4.0, -3.4, 3.4, COOL, 0.8), (15.0, 2.0, 3.4, EMBER, 2.2)],
        "crier" => &[(8.0, -4.0, 3.0, WARM, 0.8)],
        "garage" => &[(4.0, 0.0, 2.4, WARM, 0.8), (-2.0, 2.0, 2.6, COOL, 0.6)],
        "blast" => &[(0.6, 0.0, 3.0, COOL, 0.6), (13.0, 0.0, 4.0, EMBER, 1.6)],
        "great4" => &[(2.0, -3.0, 3.6, WARM, 1.0), (10.0, 4.0, 4.0, COOL, 1.6)],
        "range" => &[(7.0, 0.0, 3.0, WARM, 1.2)],
        "fireworks" => &[(3.0, -3.0, 3.0, WARM, 0.8)],
        _ => &[],
    }
}

/// Somebody walks: so fast, the way they look.
fn walks(m: &mut Mate, yaw: f32, pace: f32, dt: f32) {
    let v = fore(yaw) * pace;
    m.at += v * dt;
    (m.pose.at, m.pose.vel, m.pose.yaw) = (m.at, v, yaw);
}

/// One picture of it.
#[allow(clippy::too_many_lines)]
fn plays(name: &str, play: &mut Play, dt: f32) {
    if t_is(&play.film, dt, -0.6) {
        play.open = match name { "gear" => Some(Open::Pack(0)), "map" => Some(Open::Pack(2)), "trade" => Some(Open::World(Page::Trade)), _ => None };
    }
    let view = &mut play.film;
    view.now += dt;
    let (t, long) = (view.now, view.long);
    let Some(g) = &mut play.game else { return };
    let once = |at: f32| t >= at && t - dt < at;
    let each = |from: f32, every: f32| t >= from && ((t - from) / every).floor() != ((t - dt - from) / every).floor();
    let k = (t / long).clamp(0.0, 1.0);
    let me = g.hero.at;
    let (yaw, ahead, right) = (g.hero.yaw, fore(g.hero.yaw), side(g.hero.yaw));
    g.hero.life.health = 100.0;
    (g.hero.life.charge, g.hero.life.warmth) = (100.0, 100.0);
    for m in &mut g.mates { m.since = 0.0; m.pose.t += dt; m.pose.vel = Vec3::ZERO }
    let mut hands = Input { yaw, ..Input::default() };
    let up = Vec3::Y;
    let world = g.places.world;
    view.lamps = lamps(name).iter().map(|(a, r, u, rgb, power)| Shine { at: me + ahead * *a + right * *r + up * *u, rgb: *rgb, power: *power, reach: 22.0 }).collect();
    match name {
        "sun" => view.camera = film(me + up * (2.0 + 9.0 * ease(k)), me + up * (7.0 + 9.0 * ease(k)) + Vec3::new(-3.0, 1.0, -30.0), 58.0),
        "street" => {
            if once(-1.0) { for f in &mut g.foes { f.mind.goal = Some(f.at + Vec3::new(0.4, 0.0, -9.0)); f.mood = Mood::Walk } }
            let at = me + right * -1.0 + ahead * (5.0 + 3.4 * k) + up * 0.75;
            view.camera = film(at, at + ahead * 10.0 + up * 0.9, 52.0);
        }
        "face" => if let Some(f) = g.foes.first_mut() {
            let (p, h) = (f.at, f.head().0);
            let a = 0.7 - 0.55 * ease(k);
            f.yaw += (0.35 * dt) * f32::from(u8::from(t > 1.6 && t < 3.0));
            view.camera = film(p + Vec3::new(a.sin() * 1.9, h.y - p.y - 0.15 + 0.1 * k, a.cos() * 1.9), h - up * 0.06, 34.0 - 6.0 * k);
        },
        "siren" => {
            // Down the street, with the lamp, until something is there.
            if once(0.1) { g.news.push(News::Siren) }
            hands.go = Vec2::new(0.0, if t > 0.0 && t < 2.6 { 0.45 } else { 0.0 });
            play.look = Vec2::new(0.28 * (t * 1.1).sin() * (1.0 - ease((t - 2.2) * 2.0)), -0.04);
            if t < BREAKS_OUT { for f in &mut g.foes { f.age = 0.0 } }
            if once(BREAKS_OUT) { g.news.push(News::CueAt(crate::data::cues::Cue::Dig, me + ahead * 5.0)); g.hero.shake = 0.35 }
            if once(BREAKS_OUT + 1.15) { wakes(g); g.news.push(News::CueAt(crate::data::cues::Cue::Shriek, me + ahead * 5.0)) }
            if t > BREAKS_OUT + 1.2 && let Some(f) = g.foes.first_mut() { let d = me - f.at; if d.length() > 1.25 { f.at += d.normalize_or_zero() * 9.5 * dt } f.yaw = toward(Vec2::new(d.x, d.z)); if once(BREAKS_OUT + 1.75) { f.mood = Mood::Act } }
        }
        "title" => {
            view.camera = film(me + Vec3::new(0.0, 1.3, 4.0 - 1.2 * k), me + ahead * 8.0 + up * 2.6, 56.0);
            if once(0.0) { blasts(g, me + ahead * 9.0 + up * 0.6, 6.0, Element::Fire); let all: Vec<u32> = g.foes.iter().map(|f| f.id).collect(); for i in all { falls(g, i, 3.0, flat(yaw) * 9.0) } g.hero.shake = 1.4 }
            if once(0.24) { blasts(g, me + ahead * 12.0 - right * 6.0, 5.0, Element::Fire) }
            if once(0.4) { blasts(g, me + ahead * 12.0 + right * 6.5, 5.0, Element::Fire) }
        }
        "fight" | "shells" | "range" => {
            if once(-0.25) && name != "range" { wakes(g) }
            let eye = g.hero.eye();
            let to = if name == "range" {
                g.pastime.as_ref().and_then(|p| (0..crate::sim::pastime::TARGETS).filter(|n| p.flat & 1 << n == 0).filter_map(|n| crate::sim::pastime::target(p.at, n, p.t)).find(|t| !t.2 && t.1 > 0.5)).map(|t| t.0)
            } else {
                g.foes.iter().filter(|f| f.alive()).map(|f| f.middle() * 0.45 + f.head().0 * 0.55).filter(|p| (*p - eye).normalize_or_zero().dot(ahead) > 0.86).min_by(|a, b| a.distance(eye).total_cmp(&b.distance(eye)))
            };
            if let Some(to) = to && t > -0.2 {
                let d = to - eye;
                let want = Vec2::new(toward(Vec2::new(d.x, d.z)), d.y.atan2(d.x.hypot(d.z)));
                let off = Vec2::new((want.x - play.look.x + PI).rem_euclid(TAU) - PI, want.y - play.look.y);
                play.look += off * (1.0 - (-dt * 15.0).exp());
                let shot = off.length() < 0.09;
                hands.fire_held = shot && t > 0.0;
                hands.fire = hands.fire_held && if name == "range" { each(0.3, 0.45) } else { each(0.0, 0.1) };
                if name == "range" { hands.fire_held = hands.fire }
            }
            hands.aim = name == "fight" && t > 1.4 && t < 2.6;
            hands.go = match name { "range" => Vec2::ZERO, "fight" => Vec2::new((t * 1.7).sin() * 0.8, -0.35), _ => Vec2::new((t * 3.0).sin() * 0.6, -0.2) };
            if name == "range" { view.camera = film(me + right * 0.5 + up * 1.62 + ahead * (0.4 + 0.8 * k), me + ahead * 10.0 + up * 1.4, 54.0) }
            if name == "fight" && each(0.35, 0.42) { let n = (t * 2.4) as usize % 2; shoots(g, n, 0.12) }
        }
        "blade" => {
            if once(-0.15) { wakes(g) }
            let eye = g.hero.eye();
            if let Some(to) = g.foes.iter().filter(|f| f.alive()).map(|f| f.head().0 - up * 0.2).min_by(|a, b| a.distance(eye).total_cmp(&b.distance(eye))) {
                let d = to - eye;
                let off = Vec2::new((toward(Vec2::new(d.x, d.z)) - play.look.x + PI).rem_euclid(TAU) - PI, d.y.atan2(d.x.hypot(d.z)) - play.look.y);
                play.look += off * (1.0 - (-dt * 12.0).exp());
                hands.go.y = if d.length() > 1.9 { 1.0 } else { 0.0 };
            }
            hands.melee = each(0.05, 0.34);
        }
        "loot" => {
            if once(0.0) {
                let p = g.foes.first().map_or(me, |f| f.at);
                blasts(g, p + up * 0.5, 2.0, Element::Shock);
                if let Some(i) = g.foes.first().map(|f| f.id) { falls(g, i, 9.0, Vec2::ZERO) }
                let mut rng = Rng::new(12);
                for n in 0..12_u8 { let i = loot::thing(&mut rng, 14, 1.0, [Rare::Good, Rare::Fine, Rare::Great, Rare::Storied][usize::from(n % 4)], if n % 3 == 2 { None } else { Some(0) }); g.throw(Loot::Item(i), p + up * 0.7, 2.8) }
            }
            let a = 0.5 * k - 0.2;
            view.camera = film(me + ahead * 1.6 + right * a * 3.0 + up * (1.5 - 0.3 * k), me + ahead * 5.0 + up * 0.35, 58.0);
        }
        "strider" => {
            if once(-0.6) { wakes(g) }
            if each(0.0, 0.13) { shoots(g, (t * 7.7) as usize % 3, 0.02) }
            let to = g.foes.first().map_or(me, |f| f.head().0);
            view.camera = film(me + right * (1.6 - 1.8 * k) + ahead * 0.6 + up * 0.8, to * 0.6 + (me + ahead * 7.0 + up * 1.6) * 0.4, 62.0);
        }
        "train" => {
            if t > -0.1 && let Some(f) = g.foes.first_mut() { f.at -= Vec3::new(ahead.x, 0.0, ahead.z) * 21.0 * dt }
            let p = g.foes.first().map_or(me, |f| f.at);
            for (n, s) in [(0, -1.0_f32), (1, 1.0)] { let run = t > 0.35 + 0.1 * n as f32; if let Some(m) = g.mates.get_mut(n) { walks(m, if run { yaw - s * PI / 2.0 } else { yaw }, if run && t < 1.4 { 6.0 } else { 0.0 }, dt) } }
            if each(-0.1, 0.12) { g.hero.shake = 0.3 + 0.5 * k; g.news.push(News::Flash { at: p + up * 2.0 + ahead * -2.0, blinds: false }) }
            view.camera = film(me + right * 2.6 + up * 0.6 - ahead * 1.0, me + ahead * 9.0 + up * 1.7, 66.0);
        }
        "drive" | "ram" | "bike" | "race" => {
            hands.gas = if name == "race" { 0.8 } else { 1.0 };
            let wet = name == "bike";
            if let Some(c) = g.cars.iter_mut().find(|c| c.used) {
                // Held by the road, or by where it was pointed.
                let z = c.at.z - 13.0;
                let want = if wet { yaw_of(name) } else { toward(Vec2::new(road_x(world, c.at.x, z) + 1.6 - c.at.x, -13.0)) };
                let off = (want - c.yaw + PI).rem_euclid(TAU) - PI;
                hands.go.x = (-off * 3.0).clamp(-1.0, 1.0);
                if t < 0.0 { c.yaw = want; c.vel = flat(c.yaw) * if name == "race" { 13.0 } else { 20.0 } }
                let (f, r) = (fore(c.yaw), side(c.yaw));
                let bob = 0.03 * (t * 17.0).sin();
                view.camera = match name {
                    "drive" if t > 2.0 => film(c.at + r * 3.6 + f * (6.0 - 1.5 * (t - 2.0)) + up * (0.7 + bob), c.at + up * 1.0, 60.0),
                    "drive" => film(c.at - f * (7.5 - t) + r * (1.8 - t) + up * (2.6 + bob), c.at + f * 7.0 + up * 1.2, 66.0),
                    "ram" => film(c.at + f * (7.0 - 5.0 * k) - r * 5.2 + up * (1.3 + bob), c.at + f * (2.6 + 1.5 * k) + up * 1.2, 70.0),
                    "race" => film(c.at - f * 5.2 + r * 0.9 + up * (1.6 + bob), c.at + f * 8.0 + up * 1.5, 74.0),
                    _ => film(c.at - f * (3.4 + 2.0 * k) + r * (3.4 - 2.4 * k) + up * (0.9 + 0.8 * k + bob), c.at + f * 3.0 + up * 0.9, 64.0),
                };
            }
            if name == "race" { for (n, r) in g.rings.clone().into_iter().enumerate() { if once(0.45 + n as f32 * 1.7) { g.news.push(News::Through(r + up * 2.0)) } } }
        }
        "hotel" => { let a = 0.5 + 0.45 * k; let mid = Vec3::new(-352.0, me.y, -96.0); view.camera = film(mid + Vec3::new(a.sin() * 42.0, 1.5 + 24.0 * ease(k), a.cos() * 42.0), mid + up * (12.0 + 8.0 * k), 64.0) }
        "vault" => {
            let c = chunk_of(me);
            if once(0.15) { let day = g.day(); g.places.changed.entry(c).or_default().opened.insert(VAULT, day); g.news.push(News::CueAt(crate::data::cues::Cue::Vault, me + ahead * 6.0)); g.hero.shake = 0.6 }
            if once(0.75) { let mut rng = Rng::new(4); for n in 0..9_u8 { let i = loot::thing(&mut rng, 14, 1.0, [Rare::Fine, Rare::Great, Rare::Storied][usize::from(n % 3)], None); g.throw(Loot::Item(i), me + ahead * 7.4 + right * 0.0 + up * 1.2, 3.4) } }
            view.camera = film(me - ahead * (3.4 - 3.0 * ease(k)) + right * 1.8 + up * 1.7, me + ahead * 8.0 + up * 1.7, 62.0);
        }
        "mast" => {
            if once(-0.7) { wakes(g) }
            if each(0.0, 0.17) { shoots(g, (t * 6.0) as usize % 2, 0.6) }
            let mid = Vec3::new(-224.0, me.y, 96.0);
            view.camera = film(me - ahead * 1.6 + right * (2.0 - 3.0 * k) + up * 0.8, mid.lerp(me + ahead * 6.0, 0.3) + up * (3.0 + 5.0 * ease(k)), 70.0);
        }
        "camp" => { let a = 0.2 + 0.5 * k; let mid = me + ahead * 5.0; view.camera = film(mid + Vec3::new(a.sin() * 6.4, 1.5 + 0.2 * k, a.cos() * 6.4), mid + up * 0.8, 50.0) }
        "build" => {
            let c = IVec2::new(1, 0);
            let window = g.places.chunk(c).gates[31].mid;
            if once(-1.0) { for (m, (a, r)) in g.mates.iter_mut().zip([(-0.85, 0.75), (-1.0, -1.0)]) { let p = window + ahead * a + right * r; m.at = Vec3::new(p.x, me.y, p.z); m.pose.at = m.at; let d = window - m.at; m.pose.yaw = toward(Vec2::new(d.x, d.z)) } }
            for n in 0..6_u8 { if n < 3 && once(0.3 + f32::from(n) * 0.5) { let gate = 31; g.settle(g.me, Ask::Board { chunk: c, gate, health: 400.0 }); let at = g.places.chunk(c).gates[usize::from(gate)].mid; g.news.push(News::Flash { at, blinds: false }); g.hero.shake = 0.35; if let Some(m) = g.mates.get_mut(usize::from(n % 2)) { (m.pose.doing, m.pose.t, m.pose.blow) = (1, 0.0, n) } } }
            for m in &mut g.mates { if m.pose.t > 0.32 { m.pose.doing = 0 } }
            // And then somebody wants to come in.
            if t > 0.9 { for (n, f) in g.foes.iter_mut().enumerate() { let to = Vec3::new(window.x + [0.1, -1.5, 1.4][n % 3], f.at.y, window.z - 0.9 - 0.2 * n as f32) - f.at; f.at += to.normalize_or_zero() * (TO_THE_WINDOW * dt).min(to.length()) } }
            if each(2.4, 0.36) && t > 2.4 { g.news.push(News::CueAt(crate::data::cues::Cue::Thud, window)); g.hero.shake = 0.7 }
            view.camera = film(window + right * (0.5 - 1.1 * k) - ahead * (3.9 - 0.9 * k) + up * (1.55 - window.y + me.y), window - right * 0.4 + up * (1.45 - window.y + me.y), 66.0);
        }
        // One after another, on the beat.
        "gear" => if each(0.0, 0.25) { g.hero.life.guns[0] = Some(gun(200 + (t * 4.0) as u64 * 17, [Rare::Great, Rare::Storied][(t * 4.0) as usize % 2], |_| true)); g.news.push(News::Cue(crate::data::cues::Cue::Swap)) },
        "trade" => {
            let i = g.hero.life.bag.items.first().copied();
            if once(0.4) && let Some(i) = i { g.lay_item(i) }
            if once(0.9) { g.lay_heap(Stuff::Light, 60) }
        }
        "map" => if once(0.5) { g.set_mark(me + Vec3::new(260.0, 0.0, 150.0)) },
        "revive" => {
            if let Some(m) = g.mates.get_mut(1) { let to = me + ahead * 4.7 + right * 0.7 - m.at; let far = to.length(); walks(m, toward(Vec2::new(to.x, to.z)), if far > 0.5 && t > -0.3 { 5.6 } else { 0.0 }, dt); m.pose.crouch = far < 0.6 }
            if once(1.15) && let Some(m) = g.mates.first_mut() { (m.down, m.pose.down, m.pose.doing, m.pose.t) = (false, None, EMOTES_FROM + 7, 0.0); let at = m.at; g.news.push(News::Five(at + up * 1.6)); if let Some(m) = g.mates.get_mut(1) { m.pose.doing = EMOTES_FROM } }
            view.camera = film(me + right * (1.6 - 1.4 * k) + ahead * 0.8 + up * 0.9, me + ahead * 4.3 + up * 0.9, 54.0);
        }
        "wheel" => view.camera = film(me + right * (2.0 - 1.0 * k) + up * (0.7 + 0.3 * k), fairground::HUB - up * (3.0 - 1.5 * k), 66.0),
        "dance" => view.camera = film(me + right * (1.6 - 3.2 * k) + up * 1.0, me + ahead * 3.2 + up * 1.05, 58.0),
        "goal" => {
            // One of them runs up and kicks; the ball is what the game makes of it.
            let kick = 0.42;
            if t > -0.1 && t < kick + 0.15 && let Some(m) = g.mates.first_mut() { walks(m, yaw, 5.0, dt) }
            if t < kick { g.ball.vel = Vec3::ZERO; if let Some(m) = g.mates.first() { g.ball.at = Vec3::new(m.at.x.max(ball::MIDDLE.x + 1.0), g.ball.at.y, ball::MIDDLE.z + 0.2) } }
            if once(kick) { g.settle(g.me, Ask::Kick { vel: Vec3::new(17.0, 3.4, -1.2) }) }
            if once(1.3) { for m in &mut g.mates { m.pose.doing = EMOTES_FROM + 7; m.pose.t = 0.0 } g.news.push(News::CueAt(crate::data::cues::Cue::Cheer, me)) }
            let b = g.ball.at;
            view.camera = film(ball::MIDDLE + Vec3::new(3.4 + 2.0 * k, 0.9, 3.2 - k), Vec3::new(if t < 0.9 { b.x + 0.8 } else { ball::MIDDLE.x + 24.0 }, 0.9, if t < 0.9 { b.z } else { ball::MIDDLE.z }), 62.0);
        }
        "five" => {
            if once(0.35) { let mid = me + ahead * 3.0 + up * 1.95; g.news.push(News::Five(mid)); g.hero.shake = 0.3 }
            view.camera = film(me + right * (1.0 - 1.4 * k) + up * 1.35, me + ahead * 3.0 + up * 1.35, 52.0 - 8.0 * k);
        }
        "fireworks" => { if each(-0.9, 0.2) { let n = ((t + 2.0) * 5.0) as i32; let r = |s: i32| oz_core::noise::hash3(n, s, 3) - 0.5; let at = fairground::HUB + Vec3::new(r(1) * 34.0, 9.0 + r(2) * 9.0, r(3) * 16.0); g.news.push(News::Firework(at)) } view.camera = film(me + right * (1.0 - 1.0 * k) + up * 0.9, fairground::HUB + up * (3.5 + k), 74.0) }
        "crier" => if let Some(f) = g.foes.first_mut() {
            // It comes up the street, and then it has heard something.
            let wakes = 1.9;
            f.at -= Vec3::new(ahead.x, 0.0, ahead.z) * if t < wakes { 3.0 } else { 0.0 } * dt;
            f.mind.goal = Some(f.at - ahead * 30.0);
            f.mood = if t < wakes { Mood::Walk } else { Mood::Hunt };
            (f.mind.calm, f.mind.wait) = (t < wakes, 1000.0);
            let (at, h) = (f.at, f.head().0);
            if once(wakes) { g.news.push(News::CueAt(crate::data::cues::Cue::Crier, h)); g.hero.shake = 1.0 }
            if t > wakes + 0.4 { g.hero.shake = 0.35; for (m, s) in g.mates.iter_mut().zip([-1.0_f32, 1.0]) { m.pose.crouch = false; walks(m, yaw + PI + s * 0.2, 5.6, dt) } }
            view.camera = film(me + right * (0.8 - 0.6 * k) + up * (0.7 + 0.2 * k), at.lerp(h, 0.42 + 0.22 * ease(t - wakes + 0.4)), 66.0);
        },
        "garage" => {
            let c = chunk_of(me + ahead * 3.0);
            let holds: Vec<(usize, Vec3)> = g.places.chunk(c).holds.iter().enumerate().filter(|(_, h)| h.at.distance(me) < 9.0).map(|(n, h)| (n, h.at)).collect();
            for (i, (n, at)) in holds.into_iter().enumerate() {
                if !once(0.25 + 0.3 * i as f32) { continue }
                let day = g.day();
                g.places.changed.entry(c).or_default().opened.insert(n as u16, day);
                let mut rng = Rng::new(20 + i as u64);
                g.news.push(News::CueAt(crate::data::cues::Cue::Chest, at));
                let out = (me + ahead * 3.2 - at).with_y(0.0).normalize_or_zero();
                for k in 0..3_u8 { let i = loot::thing(&mut rng, 14, 1.0, [Rare::Fine, Rare::Great, Rare::Storied][usize::from(k)], if k == 1 { None } else { Some(0) }); g.throw(Loot::Item(i), at + out * 0.5 + up * 0.3, 1.2) }
            }
            view.camera = film(me - ahead * (3.6 - 3.0 * ease(k)) + right * (0.9 - 0.7 * k) + up * 1.6, me + ahead * 6.0 + up * 1.0, 64.0);
        }
        "horde" => {
            if once(-1.1) { wakes(g) }
            // Row after row, each in a lane of its own, over the whole street.
            for (n, f) in g.foes.iter_mut().enumerate() {
                let odd = |s: i32| oz_core::noise::hash3(n as i32, s, 7) - 0.5;
                let (row, lane) = ((n / 5) as f32, (n % 5) as f32 - 2.0);
                let to = me + ahead * (9.0 + row * 2.5 + odd(1) * 1.4 - 2.6 * (t + 1.1).max(0.0)) + right * (lane * 1.9 + (row % 2.0 - 0.5) * 0.9 + odd(2) * 0.5);
                (f.mind.wait, f.yaw, f.at) = (5.0, yaw + PI, Vec3::new(to.x, g.places.ground(to.x, to.z), to.z));
            }
            view.camera = film(me - ahead * 8.5 * k + up * (0.7 + 0.4 * k), me + ahead * 12.0 + up * 1.9, 52.0);
            g.hero.shake = 0.25;
        }
        "blast" => {
            if once(-0.9) { wakes(g) }
            if each(-0.1, 0.075) { shoots(g, (t * 13.0 + 3.0) as usize % 3, 0.02) }
            for (n, (w, a, r)) in [(0.3, 11.0, -2.0), (0.62, 13.0, 2.4), (0.95, 15.0, 0.0)].into_iter().enumerate() { if once(w) { let p = me + ahead * a + right * r; blasts(g, p + up * 0.4, 5.0 + n as f32, [Element::Fire, Element::Shock, Element::Fire][n]); let all: Vec<u32> = g.foes.iter().filter(|f| f.at.distance(p) < 5.5).map(|f| f.id).collect(); for i in all { falls(g, i, 9.0, flat(yaw) * 8.0) } g.hero.shake = 1.2 } }
            view.camera = film(me - ahead * (1.0 + k) + up * 1.1, me + ahead * 10.0 + up * 1.8, 60.0);
        }
        // Down out of the dark, and it stops over your head.
        "great3" if t < 0.0 => for f in &mut g.foes { f.age = 0.85 },
        "great1" | "great2" | "great3" | "great4" => if let Some(f) = g.foes.first() {
            let (h, tall) = (f.head().0, f.kind.facts().tall);
            view.camera = film(f.at + (me - f.at).normalize_or(Vec3::Z) * (tall * 1.15 + 1.4 - 0.7 * k) + right * (0.5 - k) + up * (0.7 + tall * 0.12), Vec3::new(h.x, f.at.y + tall * 0.62, h.z), 58.0);
        },
        "fire" => {
            for (n, m) in g.mates.iter_mut().enumerate() { let d = ember::HEARTH - m.at; let far = Vec2::new(d.x, d.z).length(); let go = if far > 4.2 && t > -0.2 { 2.6 } else { 0.0 }; walks(m, toward(Vec2::new(d.x, d.z)), go, dt); if t > 2.0 { m.pose.ember = false; if t > 2.5 + 0.1 * n as f32 { m.pose.doing = EMOTES_FROM + 7 } } }
            // Dark until the last of them is put in.
            if once(2.0) { g.embers = ALL_OF_THEM - 1; g.settle(g.me, Ask::Kindle { many: 1 }); g.hero.shake = 0.9; for y in 0..5 { g.news.push(News::Rises { at: ember::HEARTH + up * y as f32 * 2.0, good: true }) } blasts(g, ember::HEARTH + up * 2.0, 5.0, Element::Fire) }
            view.camera = film(me + Vec3::new(2.4 - 1.4 * k, 0.9 + 1.6 * k, 2.0 + 1.5 * k), ember::HEARTH + up * (1.4 + 3.6 * ease((t - 1.6) * 0.6)), 62.0);
        }
        "end" => {
            for m in &mut g.mates { let d = ember::HEARTH - m.at; m.pose.yaw = toward(Vec2::new(d.x, d.z)) }
            view.camera = film(me + Vec3::new(0.0, 1.0 + 2.6 * k, -2.0 + 5.0 * k), ember::HEARTH + up * (4.2 + 0.8 * k), 54.0);
        }
        _ => {}
    }
    if matches!(name, "camp" | "dance" | "five") { g.foes.clear() }
    play.film.hands = Some(hands);
    play.black = 0.0;
}
fn yaw_of(name: &str) -> f32 { SHOTS.iter().find(|s| s.0 == name).map_or(0.0, |s| s.2[2]) }
/// Whether this is the picture in which that moment comes.
fn t_is(v: &View, dt: f32, at: f32) -> bool { v.now + dt >= at && v.now < at }
fn road_x(w: crate::sim::world::World, x: f32, z: f32) -> f32 {
    let line = (x / CHUNK).round() as i32;
    line as f32 * CHUNK + if line.rem_euclid(HIGHWAY) == 0 { w.wander(line, true, z) } else { 0.0 }
}

/// Sets the shot up, and then plays it, picture by picture.
pub fn drive(time: Res<Time>, mut play: ResMut<Play>, mut begun: Local<bool>) {
    let Some(name) = shot() else { return };
    if !*begun {
        *begun = true;
        let (g, v) = set_up(name);
        play.enter(g);
        play.film = v;
        play.look = Vec2::new(play.game.as_ref().map_or(0.0, |g| g.hero.yaw), 0.0);
        return;
    }
    plays(name, &mut play, time.delta_secs());
}

/// Takes the pictures.
fn roll(mut commands: Commands, warmup: Res<Warmup>, mut play: ResMut<Play>, mut n: Local<u32>, mut exit: MessageWriter<AppExit>) {
    // It begins when everything can be drawn; until then the shot stands at its beginning.
    if play.film.long == 0.0 { return }
    if *n == LEADS_IN && !warmup.is_done() { play.film.now -= 1.0 / RATE as f32; return }
    *n += 1;
    let last = LEADS_IN + (play.film.long * RATE as f32).round() as u32;
    if *n > LEADS_IN && *n <= last { commands.spawn(Screenshot::primary_window()).observe(save_ppm(format!("{}/{:05}.png", into(), *n - LEADS_IN - 1))); }
    if *n > last + LEADS_OUT { exit.write(AppExit::Success); }
}

/// What is written over it.
pub fn write(c: &mut Canvas, v: &View) {
    let (w, h, t) = (c.w, c.h, v.now);
    let shown = |from: f32, to: f32| ((t - from) * 5.0).clamp(0.0, 1.0) * ((to - t) * 6.0).clamp(0.0, 1.0);
    let ink = |i: Ink, k: f32| fade(i, k);
    let mut small = h * 3 / 4;
    for (from, to, size, words) in &v.words {
        let k = shown(*from, *to);
        // One letter after another, as somebody would type it.
        let many = (((t - from) * 34.0).max(0.0) as usize).min(words.len());
        let y = if *size > 1 { h * 4 / 5 } else { small += 14; small };
        if k <= 0.0 { continue }
        let wide = width(words) * size;
        if *size > 1 { c.rect(0, y - 9, w, 7 * size + 18, [4, 3, 8, (120.0 * k) as u8]); c.bold(w / 2 - wide / 2, y, *size, ink(PALE, k), &words[..many]) } else { c.bold(w / 2 - wide / 2, y, *size, ink(PALE, k), &words[..many]) }
    }
    if v.title {
        let k = shown(if v.long > 4.0 { 0.5 } else { 0.0 }, v.long);
        let size = 9;
        let y = h * 2 / 5 - 30;
        for (i, tint) in [(3, [120, 34, 18, 200]), (0, AMBER)] { c.bold(w / 2 - width("COLD START") * size / 2 + i, y + i, size, ink(tint, k), "COLD START") }
        c.rect(w / 2 - 180, y + 76, 360, 2, ink(AMBER, k));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Eight bars of two seconds to a part, and every cut on a beat: else the music runs away from the pictures.
    #[test]
    fn the_trailer_is_cut_to_its_music() {
        let script = include_str!("../../trailer.sh");
        let cut = script.split("cut=\"").nth(1).and_then(|s| s.split('"').next()).expect("the cut");
        let parts: Vec<f32> = cut.lines().map(|l| l.split_whitespace().map(|n| SHOTS.iter().find(|s| s.0 == n).unwrap_or_else(|| panic!("no shot {n}")).1).sum()).collect();
        assert_eq!(parts, [16.0, 16.0, 16.0, 16.0, 16.0, 16.0, 8.0]);
        assert!(SHOTS.iter().all(|s| cut.split_whitespace().any(|n| n == s.0)), "a shot nobody sees");
    }
}
