//! Plays by itself without a window and says what every picture took of the processor, and what of it took how
//! much: `COLDSTART_GAUGE=drive,60` for sixty seconds behind a wheel. `tools/bench.sh coldstart` asks for all
//! of them. Nothing is drawn, so what the graphics card would have to do is counted instead.
//!
//! * `stand`, `run`, `fight`, `drive`, `woods` - what is done, and where.
//! * `,60` - for so many seconds, at the pace of a clock, so that what is made on other threads has as long
//!   for it as when somebody plays.
//! * `,host` or `,guest` - with somebody else in the same world, over a real line to another thread: of
//!   these two, the one that is measured. With `,host4` there are three guests.

use super::{Play, dev::veteran, scene::Stage};
use crate::{
    data::foes::Kind,
    net::{Door, Visit},
    sim::{Game, body::{Input, Life, toward}, car::Car, chunk::CarKind, foe::Mood, game::{Ask, WorldSave}, world::{CHUNK, way}},
};
use bevy::{camera::visibility::{CascadesVisibleEntities, VisibleMeshEntities}, ecs::schedule::SingleThreadedExecutor, prelude::*, render::render_resource::PrimitiveTopology, time::TimeUpdateStrategy};
use oz_engine::cost::timed;
use oz_core::cost::{self, Ledger};
use oz_net::rendezvous::Boards;
use std::{collections::{HashMap, HashSet}, sync::{Arc, atomic::{AtomicBool, AtomicU64, Ordering}}, time::{Duration, Instant}};

/// Pictures a second.
const PICTURES: f64 = 60.0;
/// Pictures before anything is measured: the place is there by then, and everybody is where they should be.
const SETTLES: u32 = 240;
/// Seconds in which the far land may still come.
const OPENS: f64 = 4.0;
/// A picture that takes longer than this is felt, in milliseconds.
const FELT: f64 = 8.0;
/// How many of the pack there are all the while in a fight.
const PACK: usize = 25;
/// Metres to the end of the road that is driven.
const ROAD: f32 = 9000.0;
/// Metres ahead on the road the wheel is turned to, and metres off it from which the car is put back.
const LOOKS: f32 = 14.0;
const STRAYS: f32 = 9.0;
/// The car everybody sits in.
const CAR: u32 = 7_000_001;
/// The world it is in, and where a city, a wood and a road begin.
const SEED: u64 = 1;

/// What is done all the while.
#[derive(Clone, Copy, Debug, PartialEq)]
enum What { Stand, Run, Fight, Drive, Woods }

impl What {
    fn called(name: &str) -> Option<Self> {
        Some(match name { "stand" => Self::Stand, "run" => Self::Run, "fight" => Self::Fight, "drive" => Self::Drive, "woods" => Self::Woods, _ => return None })
    }
    fn drives(self) -> bool { matches!(self, Self::Drive | Self::Woods) }
}

/// Somebody who does it.
struct Pilot { what: What, road: Vec<Vec2>, next: usize, n: u32 }

impl Pilot {
    fn new(what: What) -> Self { Self { what, road: Vec::new(), next: 1, n: 0 } }

    /// Puts whoever it is where it begins.
    fn begins(&mut self, g: &mut Game) {
        g.first_fell = true;
        g.chapter = 99;
        let down = g.places.world.downtown.as_vec2() * CHUNK;
        let at = if self.what == What::Woods { Vec2::new(-1000.0, 1200.0) } else { down + CHUNK * Vec2::new(1.0, 1.5) };
        let stands = |g: &mut Game, p: Vec2| { g.need_land(Vec3::new(p.x, 0.0, p.y)); Vec3::new(p.x, g.places.support(Vec3::new(p.x, g.places.ground(p.x, p.y) + 1.0, p.y), 0.3, 2.0) + 0.05, p.y) };
        let p = stands(g, at);
        g.move_to(p);
        if !self.what.drives() { return }
        self.road = way(&g.places.world, at, if self.what == What::Woods { at + Vec2::new(-ROAD, 0.0) } else { at + Vec2::new(0.0, ROAD) });
        let p = stands(g, self.road[1]);
        g.move_to(p);
        let to = self.road[2] - self.road[1];
        let mut c = Car::new(CAR, CarKind::Hatch, p + Vec3::Y * 0.2, toward(to), 1.0);
        (c.used, c.lamps, c.parts) = (true, true, [1.0; 4]);
        g.cars.push(c);
        g.settle(g.me, Ask::Sit { car: CAR, seat: 0 });
    }

    /// What the hands do in one step, and the way they look.
    fn plays(&mut self, g: &mut Game) -> Input {
        self.n += 1;
        g.hero.life.health = g.hero.most();
        let mut input = Input { yaw: self.n as f32 / 60.0 * 0.35, ..Input::default() };
        match self.what {
            What::Stand => {}
            What::Run => {
                // Round the block, and over what is in the way.
                (input.go, input.run, input.jump) = (Vec2::Y, true, self.n.is_multiple_of(90));
                input.yaw = (self.n / 240) as f32 * 0.8;
            }
            What::Fight => {
                let at = g.hero.at;
                let awake = g.foes.iter().filter(|f| f.alive() && f.wild()).count();
                if awake < PACK {
                    let kinds = [Kind::Husk, Kind::Runner, Kind::Usher, Kind::Hound, Kind::Lamphead];
                    let a = self.n as f32 * 2.4;
                    let p = at + Vec3::new(a.sin(), 0.0, a.cos()) * (8.0 + (self.n % 13) as f32);
                    let p = Vec3::new(p.x, g.places.support(p + Vec3::Y, 0.3, 1.5), p.z);
                    g.spawn(kinds[self.n as usize % kinds.len()], 6, p).mood = Mood::Hunt;
                }
                let eye = g.hero.eye();
                if let Some(f) = g.foes.iter().filter(|f| f.alive() && f.wild()).min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at))) {
                    let to = f.middle() - eye;
                    (input.yaw, input.pitch) = (toward(Vec2::new(to.x, to.z)), to.y.atan2(to.x.hypot(to.z)));
                }
                let load = g.hero.loaded() == 0;
                (input.aim, input.reload) = (self.n % 200 > 60, load);
                (input.fire, input.fire_held) = (!load && self.n.is_multiple_of(8), !load && self.n % 8 < 5);
            }
            What::Drive | What::Woods => {
                let me = g.me;
                let Some(c) = g.cars.iter_mut().find(|c| c.id == CAR) else { return input };
                (c.fuel, c.parts, c.seats[0]) = (c.kind.facts().tank, [1.0; 4], Some(me));
                let at = Vec2::new(c.at.x, c.at.z);
                while self.next + 1 < self.road.len() && self.road[self.next].distance(at) < LOOKS { self.next += 1 }
                let (from, to) = (self.road[self.next - 1], self.road[self.next]);
                let along = (to - from).normalize_or(Vec2::Y);
                let off = (at - from).perp_dot(along);
                // Always as fast as it goes: what is in the way, it is lifted over.
                let slow = c.pace() < c.kind.facts().top * 0.5 && self.n > 200;
                if off.abs() > STRAYS || slow {
                    let on = from + along * (at - from).dot(along).max(0.0) + if slow { along * 3.0 } else { Vec2::ZERO };
                    c.at = Vec3::new(on.x, c.at.y.max(g.places.ground(on.x, on.y) + 0.3), on.y);
                    (c.yaw, c.vel) = (toward(along), along * c.kind.facts().top);
                }
                c.yaw += crate::sim::foe::turn(c.yaw, toward(to - at)) * 0.12;
                let pace = c.vel.length();
                c.vel = crate::sim::body::flat(c.yaw) * pace;
                (input.gas, input.yaw) = (1.0, c.yaw);
            }
        }
        input
    }
}

fn world(what: What) -> Game {
    let mut g = Game::open(WorldSave { seed: SEED, clock: if what == What::Fight { 900.0 } else { 240.0 }, ..WorldSave::default() }, veteran());
    g.first_fell = true;
    g
}

/// How much the others sent over the line, all of them together.
static SENT: AtomicU64 = AtomicU64::new(0);

/// The other one, on a thread of their own, at the pace of a clock.
fn friend(what: What, hosts: bool, port: Option<u16>) -> (u16, Arc<AtomicBool>) {
    let over = Arc::new(AtomicBool::new(false));
    let (tell, hear) = std::sync::mpsc::channel();
    let end = over.clone();
    std::thread::spawn(move || {
        let mut n = 0_u64;
        let begun = Instant::now();
        let mut paces = move || { n += 1; if let Some(left) = Duration::from_secs_f64(n as f64 / PICTURES).checked_sub(begun.elapsed()) { std::thread::sleep(left) } };
        if hosts {
            let (mut g, mut door, mut pilot) = (world(what), Door::open(None).expect("a door"), Pilot::new(what));
            pilot.begins(&mut g);
            let _ = tell.send(door.port());
            while !end.load(Ordering::Relaxed) { door.poll(&mut g); let i = pilot.plays(&mut g); door.step(&mut g, &i); door.flush(); SENT.store(door.carried(), Ordering::Relaxed); g.news.clear(); paces() }
        } else {
            let _ = tell.send(0);
            let mut visit = Visit::knock(&format!("127.0.0.1:{}", port.unwrap_or(0)), Life::new("WREN"), Boards(Vec::new())).expect("a knock");
            let mut game: Option<Game> = None;
            let mut told = 0;
            while !end.load(Ordering::Relaxed) {
                if let (_, Some(new)) = visit.poll() { game = Some(new) }
                if let Some(g) = &mut game { rides_along(g); visit.step(g, &Input::default()); g.news.clear() }
                visit.flush();
                SENT.fetch_add(visit.carried().saturating_sub(told), Ordering::Relaxed);
                told = visit.carried();
                paces();
            }
        }
    });
    (hear.recv().unwrap_or(0), over)
}

/// Whoever comes along sits beside them, if there is anything to sit in.
fn rides_along(g: &mut Game) {
    g.hero.life.health = g.hero.most();
    if g.hero.seat.is_none() && g.steps.is_multiple_of(30) && g.cars.iter().any(|c| c.id == CAR) { g.ask(Ask::Sit { car: CAR, seat: 1 }) }
}

/// What a graphics card would have to do for a picture.
#[derive(Clone, Copy, Default)]
struct Load { draws: usize, meshes: usize, triangles: usize, shadow_draws: usize, shadow_triangles: usize, sent: usize, new: usize, sheet: usize }

#[derive(Resource, Default)]
struct Loads {
    all: Vec<Load>,
    sent: usize,
    new: usize,
    /// How many triangles each has, taken when it was given: afterwards it may be on the graphics card and nowhere
    /// else, and asking it then is a panic.
    triangles: HashMap<AssetId<Mesh>, usize>,
}

/// Counts what is given to the graphics card, as it is given.
fn sends(mut said: MessageReader<AssetEvent<Mesh>>, meshes: Res<Assets<Mesh>>, mut loads: ResMut<Loads>) {
    for e in said.read() {
        let (AssetEvent::Added { id } | AssetEvent::Modified { id }) = e else { continue };
        let Some(m) = meshes.get(*id) else { continue };
        loads.sent += m.get_vertex_buffer_size() + m.try_indices().map_or(0, |i| i.len() * if i.len() < 65_536 { 2 } else { 4 });
        loads.new += 1;
        // (Whoever comes too late to read it keeps what was known.)
        if m.try_attribute(Mesh::ATTRIBUTE_POSITION).is_err() { continue }
        let many = if m.primitive_topology() == PrimitiveTopology::TriangleList { m.indices().map_or_else(|| m.count_vertices(), |i| i.len()) / 3 } else { 0 };
        loads.triangles.insert(*id, many);
    }
}

#[allow(clippy::type_complexity)]
fn counts(mut loads: ResMut<Loads>, sheet: Res<oz_engine::present::Picture>, seen: Query<(&Mesh3d, &ViewVisibility, Has<MeshMaterial3d<StandardMaterial>>)>, casts: Query<&Mesh3d>, moons: Query<(&DirectionalLight, &CascadesVisibleEntities)>, lamps: Query<(&SpotLight, &VisibleMeshEntities)>) {
    let mut l = Load { sent: std::mem::take(&mut loads.sent), new: std::mem::take(&mut loads.new), sheet: sheet.sends(), ..default() };
    let size = |m: &Mesh3d| loads.triangles.get(&m.0.id()).copied().unwrap_or(0);
    // The same shape in the same material is drawn in one go.
    let mut sorts = HashSet::new();
    for (m, _, own) in seen.iter().filter(|s| s.1.get()) {
        (l.meshes, l.triangles) = (l.meshes + 1, l.triangles + size(m));
        if own || sorts.insert(m.0.id()) { l.draws += 1 }
    }
    let shadows = moons.iter().filter(|m| m.0.shadow_maps_enabled).flat_map(|m| m.1.entities.values().flatten()).chain(lamps.iter().filter(|m| m.0.shadow_maps_enabled && m.0.intensity > 0.0).map(|m| m.1));
    for view in shadows {
        let mut sorts = HashSet::new();
        for m in view.entities.iter().filter_map(|e| casts.get(*e).ok()) {
            l.shadow_triangles += size(m);
            if sorts.insert(m.0.id()) { l.shadow_draws += 1 }
        }
    }
    loads.all.push(l);
}

/// Does one of them and calls `picture` before each picture that counts (true) and after it (false), on the thread that
/// makes them. For tests: they count work, and not time. How many KB each gave to the graphics card.
pub fn watched(ask: &str, picture: &mut dyn FnMut(bool)) -> Vec<u64> {
    measure(ask, picture).unwrap_or_default().all.iter().map(|l| l.sent as u64 / 1024).collect()
}

/// Does it, if somebody asked for it, and says so.
pub fn asked() -> bool {
    let Ok(ask) = std::env::var("COLDSTART_GAUGE") else { return false };
    for one in ask.split(';') { measure(one, &mut |_| ()); }
    true
}

fn measure(ask: &str, picture: &mut dyn FnMut(bool)) -> Option<Loads> {
    let words: Vec<&str> = ask.split(',').collect();
    let Some(what) = What::called(words[0]) else { println!("GAUGE there is no {}", words[0]); return None };
    let seconds: f64 = words.iter().find_map(|w| w.parse().ok()).unwrap_or(30.0);
    let guests = if words.contains(&"host4") { 3 } else { usize::from(words.contains(&"host")) };
    let visits = words.contains(&"guest");

    let mut app = super::app(true);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / PICTURES))).init_resource::<Loads>();
    app.add_systems(Last, (timed("counted", sends), timed("counted", counts)).chain().after(super::ended));
    // One after another on this thread, so that all of it is counted. Two systems at once would only hide it.
    app.finish();
    app.cleanup();
    app.world_mut().resource_mut::<Schedules>().iter_mut().for_each(|(_, s)| { s.set_executor(SingleThreadedExecutor::new()); });

    let mut pilot = Pilot::new(what);
    let mut others = Vec::new();
    SENT.store(0, Ordering::Relaxed);
    {
        let mut play = app.world_mut().resource_mut::<Play>();
        if visits {
            let (port, end) = friend(what, true, None);
            others.push(end);
            play.visit = Visit::knock(&format!("127.0.0.1:{port}"), veteran(), Boards(Vec::new())).ok();
        } else {
            let mut g = world(what);
            pilot.begins(&mut g);
            play.enter(g);
            if guests > 0 {
                let door = Door::open(None).expect("a door");
                others.extend((0..guests).map(|_| friend(what, false, Some(door.port())).1));
                play.door = Some(door);
            }
        }
    }
    let mut ledger = Ledger::default();
    let line = |app: &App| { let p = app.world().resource::<Play>(); (p.door.as_ref().map_or(0, Door::carried) + p.visit.as_ref().map_or(0, Visit::carried), SENT.load(Ordering::Relaxed)) };
    let mut carried = (0, 0);
    let begun = Instant::now();
    let (mut n, mut measured, mut late, mut from) = (0_u32, 0_u32, 0_u32, Vec3::ZERO);
    let (mut far, mut last, mut hole, mut first_hole) = (0.0_f32, None::<Vec3>, f32::MAX, f32::MAX);
    while f64::from(measured) < seconds * PICTURES {
        n += 1;
        {
            let mut play = app.world_mut().resource_mut::<Play>();
            let play = &mut *play;
            if let Some(g) = &mut play.game {
                let input = if visits { rides_along(g); Input { yaw: g.my_car().map_or(0.0, |c| c.yaw), ..Input::default() } } else { pilot.plays(g) };
                play.look = Vec2::new(input.yaw, input.pitch);
                play.film.hands = Some(input);
                if let Some(was) = last.replace(g.hero.at) && measured > 0 { far += was.distance(g.hero.at) }
                if measured == 0 { from = g.hero.at }
            }
        }
        let settled = n > SETTLES && app.world().resource::<Play>().land;
        if settled && measured == 0 { carried = line(&app); cost::watch(true); cost::take(); app.world_mut().resource_mut::<Loads>().all.clear() }
        let counts = settled || measured > 0;
        if counts { picture(true) }
        let began = cost::thread_ms();
        app.update();
        let whole = cost::thread_ms() - began;
        if counts { picture(false) }
        if counts {
            measured += 1;
            let mut parts = cost::take();
            // What the counting took is nobody's.
            let own: f64 = parts.iter().filter(|p| p.0 == "counted").map(|p| p.1).sum();
            parts.retain(|p| p.0 != "counted");
            ledger.picture(whole - own, parts);
            if let Some(g) = &app.world().resource::<Play>().game {
                let h = app.world().resource::<Stage>().hole(g.hero.at);
                // While one opens one's eyes the far land still comes in behind the haze.
                if f64::from(measured) < OPENS * PICTURES { (first_hole, hole) = (first_hole.min(h), h) } else { hole = hole.min(h) }
            }
        }
        match Duration::from_secs_f64(f64::from(n) / PICTURES).checked_sub(begun.elapsed()) { Some(left) => std::thread::sleep(left), None => late += 1 }
        if n > 60 * 60 && measured == 0 { println!("GAUGE {ask}: nothing to measure came of it"); return None }
    }
    cost::watch(false);
    if !others.is_empty() {
        let (now, seconds) = (line(&app), f64::from(measured) / PICTURES);
        println!("GAUGE   the line: {:.1} KB a second out, {:.1} in, with {} others", (now.0 - carried.0) as f64 / 1024.0 / seconds, (now.1 - carried.1) as f64 / 1024.0 / seconds, others.len());
    }
    for end in others { end.store(true, Ordering::Relaxed) }
    let loads = app.world_mut().remove_resource::<Loads>().unwrap_or_default();
    let all = &loads.all;
    let many = all.len().max(1);
    let mean = |of: fn(&Load) -> usize| all.iter().map(of).sum::<usize>() / many;
    let most = |of: fn(&Load) -> usize| all.iter().map(of).max().unwrap_or(0);
    let w = ledger.whole();
    println!("GAUGE {ask}: {measured} pictures from {from:.0}, {far:.0} m, {late} late in all; land missing from {hole:.0} m on at worst, and {first_hole:.0} m in the first {OPENS} s");
    println!("GAUGE   the main thread: {:.2} ms, one in a hundred {:.2}, worst {:.2}; {} over {FELT} ms, {} over 4 ms", w.mean, w.p99, w.worst, ledger.over(FELT), ledger.over(4.0));
    println!("GAUGE   the card: {} draws ({} at most) of {} things, {}k triangles ({}k); in shadows {} draws ({}), {}k triangles ({}k); given {} KB a picture ({} KB at most, {} meshes)", mean(|l| l.draws), most(|l| l.draws), mean(|l| l.meshes), mean(|l| l.triangles) / 1000, most(|l| l.triangles) / 1000, mean(|l| l.shadow_draws), most(|l| l.shadow_draws), mean(|l| l.shadow_triangles) / 1000, most(|l| l.shadow_triangles) / 1000, mean(|l| l.sent) / 1024, most(|l| l.sent) / 1024, most(|l| l.new));
    println!("GAUGE   the sheet of words: {} KB a picture ({} KB at most)", mean(|l| l.sheet) / 1024, most(|l| l.sheet) / 1024);
    for (name, s) in ledger.parts().into_iter().take(40) { println!("GAUGE   {:7.3} ms {:7.2} {:7.2}  {name}", s.mean, s.p99, s.worst) }
    for (n, ms, parts) in ledger.worst(12) { println!("GAUGE   picture {n}: {ms:.1} ms: {}", parts.iter().map(|(name, ms)| format!("{name} {ms:.1}")).collect::<Vec<_>>().join(", ")) }
    Some(loads)
}
