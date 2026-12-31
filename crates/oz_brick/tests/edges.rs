//! The odd ends of the workshop: machines nobody would build, machines somebody has tampered
//! with, levels made of nothing but trouble, and hands that never rest. Nothing may crash, and
//! nothing may fly off into numbers that are none.

use glam::{IVec3, Vec3, vec3};
use oz_brick::{
    build::{Belt, Build, MOST_PARTS, Part, Rope, RopeKind, Source, Sticker, Wire},
    catalog::{all, kind},
    control::{CHANNELS, Channel, Ctl, Pad},
    grid::Orient,
    level::{Level, Place},
    levels::{self, custom::{ASIDE, FAR, Kind, Piece, Plan}},
    part::Device,
    proven,
    sim::Sim,
};
use std::panic::{AssertUnwindSafe, catch_unwind};

struct Luck(u64);
impl Luck {
    fn roll(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize % n.max(1)
    }
    fn of<T: Copy>(&mut self, all: &[T]) -> T { all[self.roll(all.len())] }
    /// Numbers that have broken programs before.
    fn number(&mut self) -> f32 {
        let plain = self.roll(2000) as f32 / 100.0 - 10.0;
        self.of(&[f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MAX, f32::MIN_POSITIVE, -0.0, 1e20, -1e20, plain, plain, plain, plain])
    }
}

fn car() -> Build { proven::all()[0].1.build(1) }

/// Drives with everything pressed, let go and pressed again. Says what went wrong.
fn shake(level: &Level, builds: &[Build], seconds: f32) -> Result<Sim, String> {
    let mut sim = Sim::new(level.clone());
    for (i, b) in builds.iter().enumerate() { sim.add_machine(b.clone(), i as f32 * 8.0); }
    for t in 0..(seconds * 60.0) as usize {
        let pad = match t / 7 % 4 { 0 => Pad([1.0; 20]), 1 => Pad::default(), 2 => Pad::default().with(Ctl::LUp, 1.0).with(Ctl::A, 1.0), _ => Pad::default().with(Ctl::LDown, 1.0).with(Ctl::RT, 1.0) };
        for m in &mut sim.machines { m.pad = pad }
        sim.step();
        sim.events.clear();
        if !sim.is_finite() { return Err(format!("numbers that are none after {t} ticks")) }
    }
    Ok(sim)
}

/// Runs many in parallel and tells which of them went wrong.
fn tries(most: u64, run: impl Fn(u64) -> Result<(), String> + Sync) {
    let most = std::env::var("TRIES").ok().and_then(|s| s.parse().ok()).unwrap_or(most);
    let next = std::sync::atomic::AtomicU64::new(1);
    let bad = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| for _ in 0..4 {
        s.spawn(|| loop {
            let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if seed > most { break }
            if std::env::var("ONLY").is_ok_and(|o| !o.split(',').any(|o| o == seed.to_string())) { continue }
            let why = match catch_unwind(AssertUnwindSafe(|| run(seed))) { Ok(Ok(())) => continue, Ok(Err(e)) => e, Err(p) => p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default() };
            bad.lock().unwrap().push(format!("{seed}: {why}"));
        });
    });
    let bad = bad.into_inner().unwrap();
    for b in bad.iter().take(15) { println!("  {b}") }
    assert!(bad.is_empty(), "{} of {most} went wrong", bad.len());
}

#[test]
fn machines_nobody_would_build() {
    let flat = levels::number(0);
    let o = Orient(0);
    let mut odd: Vec<(&str, Build)> = vec![("nothing at all", Build::default())];
    let mut b = Build::default();
    b.add("receiver", [0, 0, 0], o);
    odd.push(("a brain alone", b));
    let mut b = Build::default();
    b.add("motor", [0, 0, 0], o);
    odd.push(("a motor alone", b));
    let mut b = Build::default();
    b.add("receiver", [0, 0, 0], o);
    b.add("beam8", [-100, 90, 100], o);
    b.add("wheel_l", [100, 0, -100], o);
    odd.push(("parts far apart", b));
    // Gates that ask each other, and one that denies itself through another.
    let mut b = Build::default();
    b.add("receiver", [0, 0, 0], o);
    let gates: Vec<_> = ["gate_not", "gate_and", "gate_or", "gate_not"].iter().filter(|id| oz_brick::catalog::find(id).is_some()).enumerate().map(|(i, id)| b.add(id, [0, 0, 4 + i as i32 * 3], o)).collect();
    for i in 0..gates.len() { b.toggle_wire(Source::Part(gates[i]), gates[(i + 1) % gates.len()]); }
    let m = b.add("motor", [0, 4, 0], o);
    b.toggle_wire(Source::Part(gates[0]), m);
    odd.push(("a ring of gates", b));
    // As many parts as there can be, all loose; and all stuck together.
    let mut heap = Build::default();
    let mut slab = Build::default();
    for i in 0..MOST_PARTS as i32 {
        for (b, gap) in [(&mut heap, 2), (&mut slab, 1)] {
            let mut p = Part::new(kind(if i == 0 { "receiver" } else { "brick22" }), IVec3::new(i % 10 * gap * 2, i / 100 * gap, i / 10 % 10 * gap * 2), o);
            p.id = b.next;
            if b.fits(&p, &[]) { b.next += 1; b.parts.push(p) }
        }
    }
    odd.push(("a heap", heap));
    odd.push(("a slab", slab));
    std::thread::scope(|s| for (name, b) in &odd { s.spawn(move || {
        b.problems();
        b.mirrored(b.parts.first().unwrap_or(&Part::new(0, IVec3::ZERO, o)), 1);
        let long = if b.parts.len() > 100 { 1.0 } else { 6.0 };
        let mut sim = shake(flat, std::slice::from_ref(b), long).unwrap_or_else(|e| panic!("{name}: {e}"));
        // Things done to it from outside, whether they make sense or not.
        sim.rescue(0);
        sim.skip_to(0, 99);
        sim.nudge(0, Vec3::ONE);
        sim.worst_gap(0);
        sim.run(0.2);
        assert!(sim.is_finite(), "{name}");
    }); });
}

#[test]
fn falling_for_ever_does_no_harm() {
    let mut l = Level::new("", Place::Bedroom, "", "");
    (l.start, l.floor) = (vec3(0.0, 5.0, 0.0), -20.0);
    let mut sim = Sim::new(l);
    sim.add_machine(car(), 0.0);
    sim.run(90.0);
    assert!(sim.is_finite() && sim.machines[0].fell && sim.machines[0].finished.is_none());
}

#[test]
fn every_place_takes_a_machine_that_only_makes_trouble() {
    let mut places: Vec<usize> = (0..=255).filter(|n| *n == 0 || !std::ptr::eq(levels::number(*n), levels::number(0))).collect();
    places.dedup();
    tries(places.len() as u64, |i| {
        let Some(n) = places.get(i as usize - 1) else { return Ok(()) };
        shake(levels::number(*n), &[car()], 2.0).map(|_| ()).map_err(|e| format!("level {n}: {e}"))
    });
}

/// One change of the kind a broken file, a meddler or another version would make.
fn spoil(b: &mut Build, l: &mut Luck) {
    let n = b.parts.len().max(1);
    let id = l.of(&[0, 1, 2, 3, 4, 5, 6, 7, 77, u32::MAX]);
    let to = 1 + l.roll(n + 1) as u32;
    let i = l.roll(n);
    let x = l.number();
    match l.roll(22) {
        0 => if let Some(p) = b.parts.get_mut(i) { p.tune = x }
        1 => if let Some(p) = b.parts.get_mut(i) { p.rot = l.roll(256) as u8 }
        2 => if let Some(p) = b.parts.get_mut(i) { p.at += IVec3::new(l.roll(9) as i32 - 4, 0, 0) }
        3 => if let Some(p) = b.parts.get_mut(i) { p.at.y = l.of(&[i32::MAX, i32::MIN, 199, -199, 3]) }
        4 => if let Some(p) = b.parts.get_mut(i) { p.kind = l.roll(all().len()) as u16 }
        5 => if let Some(p) = b.parts.get_mut(i) { p.id = id }
        6 => if let Some(p) = b.parts.get_mut(i) { p.stickers.extend((0..l.roll(90)).map(|k| Sticker { cell: IVec3::splat(k as i32 % 3), dir: IVec3::new(1, k as i32 % 2, 0), picture: (k as u8).wrapping_mul(3), turn: k as u8 })) }
        7 => b.next = l.of(&[0, 1, u32::MAX, 5]),
        8 => b.channels.truncate(l.roll(9)),
        9 => b.channels.extend((0..l.roll(40)).map(|_| Channel::new("x", &[Ctl::A; 50], &[Ctl::A; 50]))),
        10 => if let Some(c) = b.channels.get_mut(l.roll(8)) { c.snap = x }
        11 => if let Some(c) = b.channels.get_mut(l.roll(8)) { c.name = "\u{202e}日本\n".repeat(l.roll(100)) }
        12 | 13 => b.wires.push(Wire { from: if l.roll(2) == 0 { Source::Part(id) } else { Source::Channel(id as u8) }, to, gain: x }),
        14 | 15 => b.ropes.push(Rope { a: id, b: to, kind: l.of(&[RopeKind::Rope, RopeKind::Bungee]), slack: x }),
        16 | 17 => b.belts.push(Belt { a: id, b: to }),
        18 => b.cuts.push((id, to)),
        19 => { b.parts.remove(i.min(n - 1)); if b.parts.is_empty() { *b = car() } }
        20 => if let Some(w) = b.wires.first().copied() { b.wires.extend(std::iter::repeat_n(w, 50)) },
        _ => b.name = "\0".repeat(l.roll(500)),
    }
}

#[test]
fn machines_somebody_has_tampered_with() {
    // Machines with ropes, belts, sensors and weapons, not only cars.
    let makes: Vec<Build> = levels::puzzles::answers().iter().map(|a| (a.build)()).chain(oz_brick::fighters::ALL.iter().map(|f| f.build())).chain([car()]).collect();
    for b in &makes { let mut t = b.clone(); assert!(t.tidy()); assert_eq!(t, *b, "a sound machine is left as it is") }
    let let_in = std::sync::atomic::AtomicUsize::new(0);
    tries(400, |seed| {
        let mut l = Luck(seed * 7919);
        let mut b = makes[l.roll(makes.len())].clone();
        for _ in 0..=l.roll(4) { spoil(&mut b, &mut l) }
        if !b.tidy() { return Ok(()) }
        let_in.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mut twice = b.clone();
        if !twice.tidy() || twice != b { return Err("putting it right twice makes a difference".into()) }
        if b.channels.len() != CHANNELS || b.next == u32::MAX { return Err("still odd".into()) }
        b.problems();
        let mut again = b.clone();
        again.place(Part::new(kind("beam1"), IVec3::new(0, 150, 0), Orient(0)), None).ok_or("nothing more can be built on it")?;
        shake(levels::number(0), &[b], 1.0).map(|_| ())
    });
    assert!(let_in.into_inner() > 50, "most of it can be put right");
}

#[test]
fn levels_made_of_nothing_but_trouble() {
    tries(160, |seed| {
        let mut l = Luck(seed * 104_729);
        let mut p = Plan { gravity: l.of(&[0, 1, 100, u16::MAX]), par_time: l.number(), par_parts: l.of(&[0, usize::MAX]), place: l.of(&Place::ALL), ..Plan::default() };
        if l.roll(5) == 0 { p.pieces.clear() }
        for _ in 0..l.roll(if seed % 20 == 0 { 700 } else { 25 }) {
            let k = l.of(&Kind::ALL);
            // Half of them right where the machine drives, on top of each other and of the mat.
            let at = if l.roll(2) == 0 { vec3(l.roll(60) as f32 - 30.0, l.roll(4) as f32, 0.0) } else { vec3(l.number(), l.number(), l.number()) };
            let mut q = Piece::new(k, at);
            match l.roll(4) { 0 => q.size = [l.number(), l.number(), l.number()], 1 => q.dial = l.number(), 2 => q.turn = l.of(&[i16::MAX as _, i16::MIN as _, 45, 180]), _ => {} }
            p.pieces.push(q);
        }
        p.tidy();
        let mut twice = p.clone();
        twice.tidy();
        if twice != p { return Err("putting it right twice makes a difference".into()) }
        if p.pieces.iter().filter(|q| q.kind == Kind::Finish).count() != 1 { return Err("one flag there must be".into()) }
        if p.pieces.iter().any(|q| q.at[0].abs() > FAR || q.at[2].abs() > ASIDE) { return Err("out of bounds".into()) }
        p.problem();
        shake(&p.level(), &[car()], 1.0).map(|_| ())
    });
}

#[test]
fn a_crowd_in_one_place() {
    // More machines than there are groups to tell them apart by.
    let crowd = vec![car(); 30];
    for bump in [true, false] {
        let mut sim = Sim::new(levels::number(0).clone());
        sim.set_bump(bump);
        for b in &crowd { sim.add_machine(b.clone(), 0.0); }
        sim.run(1.5);
        assert!(sim.is_finite(), "bump {bump}");
        sim.remove_all_machines();
        sim.add_machine(car(), 0.0);
        sim.run(0.5);
        assert!(sim.is_finite());
    }
}

#[test]
fn every_setting_of_every_device_at_both_ends() {
    let set: Vec<u16> = (0..all().len() as u16).filter(|k| all()[*k as usize].device.and_then(Device::tuning).is_some()).collect();
    tries(set.len() as u64 * 2, |i| {
        let k = set[(i as usize - 1) / 2 % set.len()];
        let mut b = Build::default();
        b.add("receiver", [0, 0, 0], Orient(0));
        b.add("deck44", [0, -1, 0], Orient(0));
        let (_, lo, hi, _) = all()[k as usize].device.and_then(Device::tuning).unwrap();
        // Wherever there is room on top.
        let id = (2..12).find_map(|y| b.place(Part::new(k, IVec3::new(0, y, 0), Orient(0)), None)).ok_or("no room")?;
        b.get_mut(id).unwrap().tune = if i % 2 == 0 { lo } else { hi };
        if all()[k as usize].device.is_some_and(Device::has_input) { b.wire(0, id, -1.0) }
        b.channels[0].plus = vec![Ctl::LUp];
        shake(levels::number(0), &[b], 2.0).map(|_| ()).map_err(|e| format!("{}: {e}", all()[k as usize].id))
    });
}
