//! That nothing takes much more work than it does today: a step of the rules, a piece of land, a picture on the
//! thread that draws. What is counted is work, and not time, so a busy machine does not fail it: how often memory is
//! asked for (whatever is made anew, copied or gathered does that), how many hard things are asked whether they are in
//! the way, how many models are made into meshes, how much goes to the graphics card.
//!
//! When one of these fails, `COLDSTART_GAUGE=drive,60` says what has become dear, and `docs/PERFORMANCE.md` how to read
//! it. A limit is about twice what there was when it was written. Raise one only for something that is worth it.

use coldstart::{client::gauge, sim::{Game, body::{Input, Life}, foe::Mood, game::WorldSave, make::make, world::{World, chunk_of}}, data::foes::Kind};
use glam::{IVec2, Vec3};
use oz_core::cost;
use std::{alloc::{GlobalAlloc, Layout, System}, cell::Cell, sync::Mutex};

/// Counts how often this thread asks for memory.
struct Counts;
thread_local! { static ASKED: Cell<u64> = const { Cell::new(0) }; }
fn asks() { let _ = ASKED.try_with(|a| a.set(a.get() + 1)); }
// SAFETY: all of it is done by the system's own; this only counts.
unsafe impl GlobalAlloc for Counts {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { asks(); unsafe { System.alloc(l) } }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 { asks(); unsafe { System.alloc_zeroed(l) } }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 { asks(); unsafe { System.realloc(p, l, n) } }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { unsafe { System.dealloc(p, l) } }
}
#[global_allocator]
static COUNTS: Counts = Counts;

/// Whoever counts is alone with it: watching is for all threads at once.
static ALONE: Mutex<()> = Mutex::new(());

/// What so many readings are on the whole, and at worst.
fn sums(all: &[u64]) -> (u64, u64) { (all.iter().sum::<u64>() / all.len().max(1) as u64, all.iter().copied().max().unwrap_or(0)) }
/// So much of one of the things that are counted.
fn of(counted: &[(&'static str, u64)], name: &str) -> u64 { counted.iter().find(|c| c.0 == name).map_or(0, |c| c.1) }

/// Fails when a thing takes more than it may, and says by how much.
#[track_caller]
fn holds(what: &str, (mean, worst): (u64, u64), (most, most_at_once): (u64, u64)) {
    println!("{what}: {mean} of {most}, at worst {worst} of {most_at_once}");
    assert!(mean <= most, "{what}: {mean} on the whole, and not more than {most} is meant to be");
    assert!(worst <= most_at_once, "{what}: {worst} at once, and not more than {most_at_once} is meant to be");
}

#[test]
fn a_step_of_a_fight_takes_no_more_work_than_it_did() {
    let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut g = Game::open(WorldSave { seed: 1, clock: 900.0, ..WorldSave::default() }, Life::new("ROWAN"));
    g.first_fell = true;
    let at = Vec3::new(384.0, 0.0, -96.0);
    for x in -3..=3 { for z in -3..=3 { g.places.chunk(chunk_of(at) + IVec2::new(x, z)); } }
    let at = Vec3::new(at.x, g.places.ground(at.x, at.z) + 0.05, at.z);
    g.move_to(at);
    // Five and twenty that hunt, all of them out of sight behind something, so that they look for ways.
    for n in 0..25 {
        let a = n as f32 * 2.4;
        let p = at + Vec3::new(a.sin(), 0.0, a.cos()) * (12.0 + n as f32 * 0.6);
        let p = Vec3::new(p.x, g.places.support(p + Vec3::Y, 0.3, 1.5), p.z);
        g.spawn([Kind::Husk, Kind::Runner, Kind::Usher, Kind::Hound, Kind::Lamphead][n % 5], 6, p).mood = Mood::Hunt;
    }
    let (mut memory, mut boxes, mut spots) = (Vec::new(), Vec::new(), Vec::new());
    cost::watch(true);
    for n in 0..900 {
        g.hero.life.health = g.hero.most();
        let input = Input { yaw: n as f32 * 0.006, ..Input::default() };
        cost::counted();
        let before = ASKED.get();
        g.step(&input);
        memory.push(ASKED.get() - before);
        let c = cost::counted();
        boxes.push(of(&c, "boxes"));
        spots.push(of(&c, "places looked at"));
        g.news.clear();
    }
    cost::watch(false);
    holds("times a step asks for memory", sums(&memory), MEMORY_A_STEP);
    holds("hard things a step asks about", sums(&boxes), BOXES_A_STEP);
    holds("places a step looks at for ways", sums(&spots), SPOTS_A_STEP);
}

#[test]
fn a_piece_of_land_takes_no_more_work_than_it_did() {
    let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
    let world = World::new(1);
    let mut memory = Vec::new();
    // Out of the city, over the edge of it, and into the country.
    for n in 0..40 {
        let c = world.downtown + IVec2::new(n % 4 - 1, n);
        let before = ASKED.get();
        std::hint::black_box(make(&world, c));
        memory.push(ASKED.get() - before);
    }
    holds("times a piece of land asks for memory", sums(&memory), MEMORY_A_PIECE);
}

#[test]
fn a_picture_of_a_drive_takes_no_more_work_than_it_did() {
    let _alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
    let (mut memory, mut models, mut before) = (Vec::new(), Vec::new(), 0);
    let given = gauge::watched("drive,20", &mut |begins| if begins { cost::counted(); before = ASKED.get() } else {
        memory.push(ASKED.get() - before);
        models.push(of(&cost::counted(), "models made"));
    });
    assert!(given.len() > 1000, "only {} pictures came of it", given.len());
    holds("times a picture asks for memory", sums(&memory), MEMORY_A_PICTURE);
    holds("models a picture makes", sums(&models), MODELS_A_PICTURE);
    holds("KB a picture gives to the graphics card", sums(&given), KB_A_PICTURE);
}

/// On the whole, and at worst: about twice what it was, and for ways what `LOOKS_A_STEP` allows.
type Most = (u64, u64);
const MEMORY_A_STEP: Most = (60, 600);
const BOXES_A_STEP: Most = (2_500, 12_000);
const SPOTS_A_STEP: Most = (10, 45);
const MEMORY_A_PIECE: Most = (5_000, 40_000);
const MEMORY_A_PICTURE: Most = (1_300, 11_000);
const MODELS_A_PICTURE: Most = (2, 100);
const KB_A_PICTURE: Most = (200, 2_000);
