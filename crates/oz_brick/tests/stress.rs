//! Every part, every pair of parts and piles of random ones, all switched on: nothing may fly
//! apart, sink into the ground or come alive by itself.

use glam::{IVec3, vec3};
use oz_brick::{
    build::{Build, Part, RopeKind, Source},
    catalog::{all, find},
    control::Ctl,
    grid::{DIRS, Orient},
    level::{Block, Ground, Level, Place, Zone},
    part::*,
    sim::Sim,
};

fn flat() -> Level {
    let mut l = Level::new("flat", Place::Bedroom, "", "");
    l.blocks.push(Block::span(vec3(-300.0, -4.0, -300.0), vec3(300.0, 0.0, 300.0), Ground::Wood, 0));
    l.goal = Zone::new([390.0, 0.0, -5.0], [400.0, 5.0, 5.0]);
    l
}

/// Small, quick and the same every time.
struct Dice(u64);
impl Dice {
    fn next(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n.max(1)
    }
}

/// Joins `id` to part `on` somewhere, trying places in a random order.
fn join(b: &mut Build, on: u32, id: &str, dice: &mut Dice) -> Option<u32> {
    let kind = find(id)?;
    let faces: Vec<_> = b.get(on)?.sockets().map(|(c, d, _)| (c, d)).collect();
    for _ in 0..40 {
        let (cell, dir) = faces[dice.next(faces.len())];
        let rot = Orient(dice.next(24) as u8);
        let mut p = Part::new(kind, IVec3::ZERO, rot);
        let mine: Vec<_> = p.sockets().filter(|s| s.1 == -dir).map(|s| s.0).collect();
        if mine.is_empty() { continue }
        p.at = cell + dir - mine[dice.next(mine.len())];
        if let Some(id) = b.place(p, Some(on)) { return Some(id) }
    }
    None
}

/// A receiver with batteries on a plate, to hang things on.
fn base() -> (Build, u32) {
    let mut b = Build::default();
    let deck = b.add("deck44", [0, 0, 0], Orient(0));
    b.add("receiver", [0, 1, 0], Orient(0));
    b.add("battery_big", [0, 1, 2], Orient(0));
    b.channels[0].plus = vec![Ctl::A];
    b.channels[0].minus = vec![Ctl::B];
    (b, deck)
}

fn wire_all(b: &mut Build) {
    let to: Vec<u32> = b.parts.iter().filter(|p| p.def().device.is_some_and(Device::has_input)).map(|p| p.id).collect();
    for id in to { b.wires.push(oz_brick::build::Wire { from: Source::Channel(0), to: id, gain: 1.0 }) }
}

/// How far (studs) a joint may give while something very strong is jammed against it, and what may
/// be left of that once the power has been off for a moment. A light part with the weight of the
/// whole machine on it, against the floor, sags that much. Of all pairs (PAIR_STEP=1) none does
/// worse; of 1500 mad machines (MAD=1500) one does, a spine under two battery packs (0.86).
const BENT: f32 = 1.1;
const CLOSED: f32 = 0.35;
const REST: f32 = 1.0;

/// Runs a machine: rest, full on, full back, and off again. Says what went wrong.
fn trial(b: &Build, seconds: f32) -> Option<String> {
    let mut sim = Sim::new(flat());
    sim.add_machine(b.clone(), 0.0);
    let mut worst = (0.0_f32, None);
    let mut fast = 0.0_f32;
    let rockets = b.has(|d| matches!(d, Device::Rocket { .. } | Device::Popper { .. }));
    for (on, back) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (0.0, 0.0)] {
        sim.machines[0].pad.set(Ctl::A, on);
        sim.machines[0].pad.set(Ctl::B, back);
        // What was pressed together gets a moment to let go in.
        let seconds = if fast > 0.0 && on + back == 0.0 { seconds.max(REST) } else { seconds };
        for _ in 0..(seconds * 60.0) as usize {
            sim.step();
            if !sim.is_finite() { return Some("not a number".into()) }
            let gap = sim.worst_gap(0);
            if gap.0 > worst.0 { worst = gap }
            fast = fast.max(sim.velocity(0).length());
            if let Some(low) = sim.body_poses(0).map(|p| p.at.y).reduce(f32::min) && low < -60.0 { return Some(format!("fell to {low}")) }
        }
    }
    let name = |id: Option<u32>| id.and_then(|i| b.get(i)).map_or("?", |p| p.def().id);
    if worst.0 > BENT { return Some(format!("joint of {} apart by {:.2}", name(worst.1), worst.0)) }
    let left = sim.worst_gap(0);
    if left.0 > CLOSED { return Some(format!("joint of {} still apart by {:.2}", name(left.1), left.0)) }
    if fast > if rockets { 400.0 } else { 90.0 } { return Some(format!("went {fast:.0} studs a second")) }
    None
}

fn list(b: &Build) -> String {
    b.parts.iter().map(|p| p.def().id).collect::<Vec<_>>().join(" ")
}

/// Shares out work over the processor's cores.
fn spread<T: Sync>(work: &[T], job: impl Fn(&T) -> Option<String> + Sync) -> Vec<String> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            s.spawn(|| while let Some(w) = work.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                if let Some(bad) = job(w) { out.lock().unwrap().push(bad) }
            });
        }
    });
    out.into_inner().unwrap()
}

fn report(bad: &[String]) {
    for b in bad.iter().take(400) { println!("  {b}") }
    assert!(bad.is_empty(), "{} went wrong", bad.len());
}

/// Each face that says it connects does so, whichever way the part is turned.
#[test]
fn every_face_of_every_part_connects() {
    let beam = find("beam1").unwrap();
    for (k, d) in all().iter().enumerate() {
        for rot in 0..24 {
            let mut b = Build::default();
            let id = b.place(Part::new(k as u16, IVec3::ZERO, Orient(rot)), None).unwrap();
            let faces: Vec<_> = b.get(id).unwrap().sockets().collect();
            for (cell, dir, node) in faces {
                let mut c = b.clone();
                let q = c.place(Part::new(beam, cell + dir, Orient(0)), Some(id)).unwrap_or_else(|| panic!("{}: a face points into itself", d.id));
                let s = c.skeleton();
                assert_eq!(s.body[c.index(q).unwrap()][0], s.body[0][node as usize], "{} turned {rot}, face {cell} {dir}", d.id);
            }
        }
    }
    assert_eq!(DIRS.len(), 6);
}

#[test]
fn every_part_runs_alone() {
    let kinds: Vec<usize> = (0..all().len()).collect();
    report(&spread(&kinds, |k| {
        let d = &all()[*k];
        (0..4).find_map(|n| {
            let (mut b, deck) = base();
            let mut dice = Dice(0x9E37_79B9 + *k as u64 * 77 + n * 7919);
            join(&mut b, deck, d.id, &mut dice)?;
            wire_all(&mut b);
            trial(&b, 1.0).map(|e| format!("{}: {e}", d.id))
        })
    }));
}

/// Every part on every other part. Two hundred and more parts make tens of thousands of pairs.
#[test]
fn every_pair_of_parts_holds_together() {
    let n = all().len();
    let step = std::env::var("PAIR_STEP").map_or(7, |s| s.parse().unwrap());
    let pairs: Vec<(usize, usize)> = (0..n * n).step_by(step).map(|i| (i / n, i % n)).collect();
    report(&spread(&pairs, |(x, y)| {
        let (a, c) = (&all()[*x], &all()[*y]);
        let (mut b, deck) = base();
        let mut dice = Dice(0x1234_5677 + (*x * 1009 + *y) as u64 * 31);
        let on = join(&mut b, deck, a.id, &mut dice)?;
        join(&mut b, on, c.id, &mut dice)?;
        wire_all(&mut b);
        trial(&b, 0.4).map(|e| format!("{} + {}: {e}", a.id, c.id))
    }));
}

/// Machines nobody would build: long chains and heaps of anything at all, everything switched on.
#[test]
fn mad_machines_hold_together() {
    let seeds: Vec<u64> = (1..=std::env::var("MAD").map_or(160, |s| s.parse().unwrap())).collect();
    report(&spread(&seeds, |seed| {
        let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let (mut b, deck) = base();
        let mut last = deck;
        let count = 6 + dice.next(40);
        // Some are one long chain, some a bush.
        let chain = seed % 2 == 0;
        for _ in 0..count {
            let id = all()[dice.next(all().len())].id;
            if id == "receiver" { continue }
            let on = if chain { last } else { b.parts[dice.next(b.parts.len())].id };
            if let Some(p) = join(&mut b, on, id, &mut dice) { last = p }
        }
        let ties: Vec<u32> = b.parts.iter().filter(|p| p.def().tie.is_some()).map(|p| p.id).collect();
        for t in ties.windows(2) { b.toggle_rope(t[0], t[1], if dice.next(2) == 0 { RopeKind::Rope } else { RopeKind::Bungee }); }
        wire_all(&mut b);
        trial(&b, 1.5).map(|e| format!("seed {seed}: {e}: {}", list(&b)))
    }));
}
