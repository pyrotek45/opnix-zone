//! No part is in the box for nothing: each is put to work and what it does is measured, on every
//! part there is. A new part that no check here covers makes the last test fail.

use glam::{IVec3, Vec3, vec3};
use oz_brick::{
    build::{Build, Part, RopeKind, Source, Wire},
    catalog::{all, def, find},
    control::{Ctl, Pad},
    designs::{Rover, along_z, chassis, facing, pilot},
    grid::Orient,
    level::{Block, Ground, Level, Place, Zone},
    part::{Device, Family, Material, PartDef},
    sim::{GRAVITY, Sim},
};

const O: Orient = Orient(0);

fn flat() -> Level {
    let mut l = Level::new("flat", Place::Bedroom, "", "");
    l.blocks.push(Block::span(vec3(-200.0, -2.0, -60.0), vec3(400.0, 0.0, 60.0), Ground::Wood, 0));
    l.goal = Zone::new([390.0, 0.0, -5.0], [400.0, 5.0, 5.0]);
    l
}

fn on() -> Pad { Pad::default().with(Ctl::LUp, 1.0) }

/// A machine on `level` with its first channel held for some seconds.
fn held(level: Level, b: &Build, seconds: f32) -> Sim {
    let mut sim = Sim::new(level);
    sim.add_machine(b.clone(), 0.0);
    if seconds > 0.0 {
        // Nobody presses anything in the very first moment.
        sim.run(0.1);
        sim.machines[0].pad = on();
        sim.run(seconds);
    }
    assert!(sim.is_finite());
    sim
}

/// A tower of steel that nothing in the box moves, with a receiver on top.
fn tower() -> Build {
    let mut b = Build::default();
    for x in [-8, -4, 0, 4, 8] { for z in [-8, -4, 0, 4, 8] { b.add("deck44", [x, 0, z], O); } }
    for y in 1..12 { for z in [0, 2] { b.add("brick42", [0, y, z], O); } }
    for p in &mut b.parts { p.material = Material::Steel }
    b.add("receiver", [0, 12, 0], O);
    b.channels[0].plus = vec![Ctl::LUp];
    b.channels[0].minus = vec![Ctl::LDown];
    b
}

/// Ways to fix `id` by its first half to the side of the tower, so that the other can move.
fn mounts(id: &str) -> Vec<(Build, u32)> {
    let kind = find(id).unwrap();
    let mut out = Vec::new();
    for turn in 0..24 {
        for at in [IVec3::new(4, 8, 1), IVec3::new(1, 8, 4)] {
            let into = if at.x == 4 { IVec3::NEG_X } else { IVec3::NEG_Z };
            let rot = Orient(turn);
            let Some(mine) = Part::new(kind, IVec3::ZERO, rot).sockets().find(|s| s.1 == into && s.2 == 0) else { continue };
            let mut b = tower();
            let part = Part::new(kind, at - mine.0, rot);
            let Some(on) = b.occupied().get(&(at + into)).map(|o| b.parts[o.0].id) else { continue };
            let Some(part) = b.place(part, Some(on)) else { continue };
            let s = b.skeleton();
            let i = b.index(part).unwrap();
            let base = s.body[b.index(on).unwrap()][0];
            if def(kind).nodes > 1 && s.body[i].iter().skip(1).any(|n| *n == base) { continue }
            if def(kind).device.is_some_and(Device::has_input) { b.wire(0, part, 1.0) }
            out.push((b, part));
        }
    }
    assert!(!out.is_empty(), "{id} cannot be put on a wall");
    out
}

/// The most that a measurement gives over the ways to mount a part; stops when it is `enough`.
fn best(id: &str, enough: f32, look: impl Fn(&Build, u32) -> f32) -> f32 {
    let mut most = f32::MIN;
    for (b, part) in mounts(id) {
        most = most.max(look(&b, part));
        if most >= enough { break }
    }
    most
}

/// Puts `id` on top of what is there, its middle over (`x`, 0).
fn on_top(b: &mut Build, id: &str, x: f32) -> u32 {
    let part = Part::new(find(id).unwrap(), IVec3::ZERO, O);
    let (mut lo, mut hi) = (IVec3::MAX, IVec3::MIN);
    for (c, _) in part.cells() { (lo, hi) = (lo.min(c), hi.max(c)) }
    let mid = (lo + hi).as_vec3() * 0.5;
    let at = IVec3::new((x - mid.x).round() as i32, 1 - lo.y, -mid.z.floor() as i32);
    let id = (0..4).find_map(|up| b.place(Part { at: at + IVec3::Y * up, ..part.clone() }, None)).unwrap_or_else(|| panic!("no room for {id}"));
    let s = b.skeleton();
    let whole = b.assemblies(&s);
    assert_eq!(whole[s.body[b.index(id).unwrap()][0]], whole[s.body[0][0]], "{} is not attached", part.def().id);
    id
}

/// A light cart that rolls freely, with `id` on top pointing ahead and wired.
fn cart(id: &str) -> Build {
    let mut b = Rover { len: 12, axles: vec![(1, "wheel_m", None), (10, "wheel_m", None)], receiver: 5, weights: vec![], batteries: 0 }.build(100);
    let part = on_top(&mut b, id, 9.0);
    if b.get(part).unwrap().def().device.is_some_and(Device::has_input) { b.wire(0, part, 1.0) }
    b
}

/// How fast a light frame with `id` on top falls after a second, compared with one without.
fn falls(id: &str, wired: bool) -> f32 {
    let drop = |id: Option<&str>| {
        let mut b = chassis("drop", 8, 100);
        b.add("receiver", [3, -1, -1], O);
        if let Some(id) = id {
            let part = on_top(&mut b, id, 3.5);
            if wired { b.wire(0, part, 1.0) }
        }
        let mut l = flat();
        l.start.y = 90.0;
        -held(l, &b, 1.0).velocity(0).y
    };
    drop(Some(id)) / drop(None)
}

/// Damage done in two seconds to a wall of bricks right in front.
fn shoots(id: &str) -> (f32, f32) {
    let mut l = flat();
    l.ring = 12.0;
    let mut sim = Sim::new(l);
    sim.allow_battle();
    let mut b = tower();
    let kind = find(id).unwrap();
    let back = Part::new(kind, IVec3::ZERO, O).cells().map(|c| c.0.x).min().unwrap();
    let part = b.place(Part::new(kind, IVec3::new(4 - back, 3, 1), O), None).unwrap();
    b.wire(0, part, 1.0);
    sim.add_fighter(b, 0, 2);
    let mut target = chassis("target", 6, 100);
    target.add("receiver", [2, 1, 0], O);
    for y in 1..6 { target.add("wall413", [6, 3 * y - 3, 0], along_z(true)); }
    sim.add_fighter(target, 1, 2);
    // Right in front of the muzzle, whatever its length.
    let long = sim.machines[0].build.get(part).unwrap().cells().map(|c| c.0.x).max().unwrap() as f32;
    let gap = sim.body_poses(1).next().unwrap().at.x - sim.body_poses(0).next().unwrap().at.x;
    sim.teleport(1, vec3(long + 7.5 - gap, 0.0, 0.0));
    sim.run(0.1);
    sim.machines[0].pad = on();
    let mut stun = 0.0_f32;
    for _ in 0..120 { sim.step(); stun = stun.max(sim.machines[1].wounds.stun) }
    (sim.machines[0].wounds.dealt, stun)
}

/// Damage a rover does with `id` on its nose by driving into a parked machine (blades are spun).
fn rams(id: Option<&str>) -> f32 {
    let mut l = flat();
    l.ring = 14.0;
    let mut sim = Sim::new(l);
    sim.allow_battle();
    let mut b = Rover { len: 12, axles: vec![(2, "wheel_l", Some("motor_battle")), (8, "wheel_l", Some("motor_battle"))], receiver: 3, weights: vec![], batteries: 1 }.build(100);
    let nose = id.map(|id| {
        let kind = find(id).unwrap();
        // The way it reaches furthest ahead.
        (0..24).filter_map(|turn| {
            let rot = Orient(turn);
            let mine = Part::new(kind, IVec3::ZERO, rot).sockets().find(|s| s.1 == IVec3::NEG_X)?;
            let mut b = b.clone();
            let part = b.place(Part::new(kind, IVec3::new(12, 0, 0) - mine.0, rot), None)?;
            let far = b.get(part)?.cells().map(|c| c.0.x).max()?;
            Some((far + if turn == 0 { 1 } else { 0 }, b, part))
        }).max_by_key(|x| x.0)
    });
    if let Some(id) = id {
        if let Some(Some((_, better, part))) = nose {
            b = better;
            if b.get(part).unwrap().def().device.is_some_and(Device::has_input) { b.wire(0, part, 1.0) }
        } else {
            // It hangs on a shaft: spun ahead of the nose.
            let kind = find(id).unwrap();
            b.add("beam3", [12, 0, 0], O);
            b.add("beam4", [14, 1, 0], facing(IVec3::Y));
            let motor = b.add("motor_weapon", [14, 2, 1], along_z(true));
            b.wire(0, motor, 1.0);
            let front = b.get(motor).unwrap().cells().map(|c| c.0.z).max().unwrap();
            let mine = Part::new(kind, IVec3::ZERO, along_z(true)).sockets().find(|s| s.1 == IVec3::NEG_Z).unwrap();
            b.place(Part::new(kind, IVec3::new(14, 2, front + 1) - mine.0, along_z(true)), Some(motor)).unwrap_or_else(|| panic!("no room for {id}"));
        }
    }
    sim.add_fighter(b, 0, 2);
    let mut target = chassis("target", 8, 100);
    target.add("receiver", [2, 1, 0], O);
    for z in [-1, 1] { target.add("beam8", [0, 0, z], O); }
    target.add("wall413", [8, 0, 0], along_z(true));
    target.add("wall413", [8, 3, 0], along_z(true));
    sim.add_fighter(target, 1, 2);
    // It takes everything and stays whole, so that what it took can be compared.
    sim.machines[1].wounds.left.fill(1e6);
    for _ in 0..180 { sim.machines[0].pad = on(); sim.step() }
    sim.machines[0].wounds.dealt
}

/// What is wrong with a part, or how it was checked.
fn check(d: &PartDef) -> Result<&'static str, String> {
    let id = d.id;
    let want = |ok: bool, what: String| if ok { Ok(()) } else { Err(format!("{id}: {what}")) };
    if let Some(device) = d.device {
        match device {
            Device::Motor { speed, .. } => {
                let got = best(id, speed * 0.85, |b, p| held(flat(), b, 3.0).joint_speed(0, p, 0).abs());
                want((speed * 0.85..speed * 1.1).contains(&got), format!("turns at {got:.1} of {speed}"))?;
                return Ok("turns at its speed");
            }
            Device::Servo { range, .. } => {
                let got = best(id, range * 0.88, |b, p| {
                    let dir = |s: &Sim| s.point_on(0, p, 1, Vec3::X) - s.point_on(0, p, 1, Vec3::ZERO);
                    let (rest, full) = (held(flat(), b, 0.0), held(flat(), b, 2.5));
                    dir(&rest).angle_between(dir(&full))
                });
                // About its own x axis a servo turns something that must be seen from the side.
                let got = if got > 0.1 { got } else { best(id, range * 0.88, |b, p| {
                    let dir = |s: &Sim| s.point_on(0, p, 1, Vec3::Y) - s.point_on(0, p, 1, Vec3::ZERO);
                    dir(&held(flat(), b, 0.0)).angle_between(dir(&held(flat(), b, 2.5)))
                }) };
                want((got - range).abs() < range * 0.12, format!("swings {got:.2} of {range}"))?;
                return Ok("swings to its angle and holds");
            }
            Device::Piston { travel, .. } => {
                let got = best(id, travel * 0.9, |b, p| held(flat(), b, 2.0).point_on(0, p, 1, Vec3::ZERO).distance(held(flat(), b, 0.0).point_on(0, p, 1, Vec3::ZERO)));
                want((got - travel).abs() < 0.3, format!("goes out {got:.2} of {travel}"))?;
                return Ok("pushes out all the way");
            }
            Device::Winch { force, .. } => {
                // Half of what it says it can lift, up by three studs.
                let mut b = tower();
                b.add("beam8", [4, 8, 1], O);
                let low = Part::new(find(id).unwrap(), IVec3::ZERO, facing(IVec3::NEG_Y));
                let top = low.cells().map(|c| c.0.y).max().unwrap();
                let winch = b.place(Part { at: IVec3::new(9, 7 - top, 1), ..low }, None).ok_or("no room")?;
                let hook = b.place(Part::new(find("eye").unwrap(), IVec3::new(9, 3, 1), facing(IVec3::Y)), None).ok_or("no room")?;
                let mut left = force * 0.4 / GRAVITY - 3.0;
                b.add("weight", [9, 2, 1], O);
                for x in [7, 6, 11, 12] { if left > 12.0 && x % 2 == 1 { b.add("weight_big", [if x == 7 { 7 } else { 10 }, 2, 1], O); left -= 12.0 } }
                b.toggle_rope(winch, hook, RopeKind::Rope);
                b.wire(0, winch, 1.0);
                let y = |s: f32| held(flat(), &b, s).point_on(0, hook, 0, Vec3::ZERO).y;
                let up = y(2.0) - y(0.0);
                want(up > 2.0, format!("lifts by {up:.1}"))?;
                return Ok("lifts");
            }
            Device::Fan { water: false, .. } | Device::Rocket { .. } => {
                let mut b = cart(id);
                // The big one would only throw a light cart on its nose.
                if id == "rocket_big" { for x in 0..5 { b.add("weight", [2 + x, -1, 0], O); } }
                let got = held(flat(), &b, 1.5).receiver_at(0).unwrap().x;
                want(got > 5.0, format!("pushes a cart {got:.1} along"))?;
                return Ok("pushes a cart");
            }
            Device::Fan { water: true, .. } => {
                let mut b = chassis("raft", 16, 100);
                for x in [0, 4, 8, 12] { for z in [-1, 1] { b.add("float", [x, 0, if z < 0 { -2 } else { 1 }], O); } }
                b.add("receiver", [7, 1, 0], O);
                let part = Part::new(find(id).unwrap(), IVec3::ZERO, O);
                let part = if id == "outboard" {
                    b.add("beam3", [-1, 1, 0], O);
                    b.place(Part { at: IVec3::new(-1, -2, 0), ..part }, None)
                } else { b.place(Part { at: IVec3::new(1, -1, 0), ..part }, None) }.ok_or("no room")?;
                b.wire(0, part, 1.0);
                let mut l = flat();
                l.blocks[0] = Block::span(vec3(-90.0, -30.0, -50.0), vec3(200.0, -28.0, 50.0), Ground::Sand, 0);
                l.water.push(Zone::new([-90.0, -28.0, -50.0], [200.0, 0.0, 50.0]));
                let (wet, dry) = (held(l, &b, 3.0).velocity(0).x, held(flat(), &b, 2.0).velocity(0).x);
                want(wet > 4.0 && dry.abs() < 0.5, format!("drives a raft at {wet:.1}, a cart on land at {dry:.1}"))?;
                return Ok("drives a boat");
            }
            Device::Tread { speed, .. } => {
                let mut b = chassis("tank", d.cells.iter().map(|c| c.at.x).max().unwrap() + 1, 100);
                b.add("beam2", [2, 1, 0], O);
                b.add("receiver", [2, 2, 0], O);
                let ids = [b.add(id, [0, 0, 1], O), b.add(id, [0, 0, -1], O)];
                for i in ids { b.wire(0, i, 1.0) }
                let got = held(flat(), &b, 3.0).velocity(0).x;
                want(got > speed * 0.7, format!("drives at {got:.1} of {speed}"))?;
                return Ok("drives");
            }
            Device::Magnet { .. } | Device::Sticky { .. } => {
                let hang = |wired: bool| {
                    let mut b = Build::default();
                    let kind = find(id).unwrap();
                    let up = facing(IVec3::Y);
                    let part = b.place(Part::new(kind, IVec3::ZERO, up), None).unwrap();
                    b.add("receiver", [0, -1, 0], O);
                    b.channels[0].plus = vec![Ctl::LUp];
                    if wired { b.wire(0, part, 1.0) }
                    let mut l = flat();
                    l.start.y = 30.0;
                    let top = b.bounds().unwrap().1.y as f32 + 0.5 - b.floor() + 30.0;
                    l.blocks.push(Block::span(vec3(-40.0, top + 0.12, -40.0), vec3(40.0, top + 4.0, 40.0), Ground::Metal, 0));
                    let mut sim = Sim::new(l);
                    sim.add_machine(b, 0.0);
                    sim.machines[0].pad = on();
                    sim.run(2.0);
                    sim.receiver_at(0).unwrap().y
                };
                let (with, without) = (hang(true), hang(false));
                want(with > 25.0 && without < 5.0, format!("hangs at {with:.1}, off at {without:.1}"))?;
                return Ok("holds a machine on the ceiling");
            }
            Device::Grapple { .. } => {
                let mut l = flat();
                l.blocks.push(Block::span(vec3(30.0, 0.0, -20.0), vec3(34.0, 30.0, 20.0), Ground::Wood, 0));
                let mut sim = held(l, &cart(id), 0.0);
                sim.run(0.1);
                sim.machines[0].pad = on();
                let from = sim.receiver_at(0).unwrap().x;
                sim.run(3.0);
                let got = sim.receiver_at(0).unwrap().x - from;
                want(got > 8.0, format!("pulls itself {got:.1} along"))?;
                return Ok("pulls itself along");
            }
            Device::Gyro { .. } => {
                let stands = |id: Option<&str>| {
                    let mut b = Build::default();
                    b.add("beam8", [0, 0, 0], facing(IVec3::Y));
                    b.add("receiver", [1, 0, 0], O);
                    if let Some(id) = id { b.add(id, [0, 8, 0], O); }
                    // Too steep for it, sideways.
                    let mut l = flat();
                    l.blocks[0] = Block::span(vec3(-20.0, -2.0, -60.0), vec3(20.0, 0.0, 60.0), Ground::Rubber, 0).turned(glam::Quat::from_rotation_x(0.42));
                    l.start.y = 0.4;
                    let sim = held(l, &b, 1.5);
                    sim.body_poses(0).next().unwrap().rot * Vec3::Y
                };
                let (with, without) = (stands(Some(id)).y, stands(None).y);
                want(with > 0.8 && without < 0.5, format!("upright {with:.2}, without {without:.2}"))?;
                return Ok("keeps a tower upright");
            }
            Device::Repel { .. } => {
                let hover = |on: bool| {
                    // One at each end, so that it does not roll over.
                    let mut b = Build::default();
                    b.add("deck124", [0, 0, 0], O);
                    b.add("receiver", [5, 1, 1], O);
                    b.channels[0].plus = vec![Ctl::LUp];
                    let (far, side) = if id == "repel" { (11, 3) } else { (10, 2) };
                    for x in [0, far] { for z in [0, side] {
                        let down = Part::new(find(id).unwrap(), IVec3::ZERO, facing(IVec3::NEG_Y));
                        let top = down.cells().map(|c| c.0).max_by_key(|c| (c.y, -c.x.abs() - c.z.abs())).unwrap();
                        let down = Part { at: IVec3::new(x, -1, z) - top, ..down };
                        let part = b.place(down, None).unwrap();
                        if on { b.wire(0, part, 1.0) }
                    } }
                    held(flat(), &b, 1.5).receiver_at(0).unwrap().y
                };
                let up = hover(true) - hover(false);
                want(up > 1.0, format!("hovers {up:.1} up"))?;
                return Ok("hovers");
            }
            Device::Lifter { .. } => {
                let got = falls(id, true) / falls(id, false);
                want(got < 0.75, format!("falls at {got:.2} of the speed"))?;
                return Ok("lightens");
            }
            Device::Flywheel { .. } => {
                let mut l = flat();
                (l.gravity, l.start.y) = (0.0, 30.0);
                let sim = held(l, &cart(id), 1.0);
                let ahead = sim.body_poses(0).next().unwrap().rot * Vec3::X;
                want(ahead.x < 0.8, format!("tips to {ahead}"))?;
                return Ok("turns a machine in the air");
            }
            Device::Popper { .. } => {
                let got = best(id, 2.0, |b, p| { let s = held(flat(), b, 1.0); s.point_on(0, p, 1, Vec3::ZERO).distance(s.point_on(0, p, 0, Vec3::ZERO)) });
                want(got > 2.0, format!("throws its halves {got:.1} apart"))?;
                return Ok("lets go");
            }
            Device::Ratchet { .. } => {
                let roll = |id: &str, down: f32| {
                    let mut b = chassis("sledge", 8, 100);
                    b.add("receiver", [3, 1, 0], O);
                    for x in [1, 6] { for side in [1, -1] {
                        // Shafts run right through: both sides must agree about which way is on.
                        let rot = along_z(true);
                        if id == "ratchet" && side < 0 { b.add("hub", [x, 0, -1], along_z(false)); b.add("wheel_m", [x, 0, -2], along_z(false)); continue }
                        b.add(id, [x, 0, side], if side > 0 { rot } else { along_z(false) });
                        b.add("wheel_m", [x, 0, side * 2], if side > 0 { rot } else { along_z(false) });
                    } }
                    let mut l = flat();
                    let rot = glam::Quat::from_rotation_z(down.to_radians());
                    l.blocks[0] = Block::span(vec3(-150.0, -2.0, -20.0), vec3(150.0, 0.0, 20.0), Ground::Rubber, 0).turned(rot);
                    l.start = vec3(0.0, 1.5, 0.0);
                    let s = held(l.clone(), &b, 0.6);
                    let t = held(l, &b, 2.5);
                    (t.receiver_at(0).unwrap().x - s.receiver_at(0).unwrap().x).abs()
                };
                let (a, z, free) = (roll(id, 8.0), roll(id, -8.0), roll("hub", 8.0));
                let (stuck, moves) = (a.min(z), a.max(z));
                want(stuck < 1.0 && moves > 6.0 && free > 6.0, format!("rolls {a:.1} one way, {z:.1} the other, free wheels {free:.1}"))?;
                return Ok("rolls one way only");
            }
            Device::Torch { .. } | Device::Cannon { .. } => {
                let got = shoots(id).0;
                want(got > 4.0, format!("does {got:.1} damage in two seconds"))?;
                return Ok("does damage from a distance");
            }
            Device::Jammer { .. } => {
                let got = shoots(id).1;
                want(got > 1.0, format!("stuns for {got:.1}"))?;
                return Ok("switches power off");
            }
            Device::Mender { .. } => {
                let mend = |on: bool| {
                    let mut sim = Sim::new(flat());
                    sim.allow_battle();
                    let mut b = cart(id);
                    if !on { b.wires.clear() }
                    sim.add_machine(b, 0.0);
                    sim.machines[0].wounds.left[0] *= 0.3;
                    sim.machines[0].pad = Pad::default().with(Ctl::LUp, 1.0);
                    sim.run(2.0);
                    sim.machines[0].wounds.left[0]
                };
                let up = mend(true) - mend(false);
                want(up > 10.0, format!("mends {up:.1}"))?;
                return Ok("mends");
            }
            Device::Light | Device::Horn => {
                let s = held(flat(), &cart(id), 0.2);
                let i = s.machines[0].build.parts.iter().position(|p| p.def().id == id).unwrap();
                want(s.machines[0].states[i].input > 0.9, "no signal reaches it".into())?;
                return Ok("switched on by its wire");
            }
            Device::Receiver => {
                let mut b = Rover { len: 8, axles: vec![(1, "wheel_m", Some("motor")), (6, "wheel_m", Some("motor"))], receiver: 3, weights: vec![], batteries: 0 }.build(100);
                let old = b.receiver().unwrap().id;
                b.remove(&[old]);
                b.add(id, [2, 1, 0], O);
                let wires: Vec<_> = b.parts.iter().filter(|p| p.def().id == "motor").map(|p| (p.id, p.orient().apply(IVec3::X).z)).collect();
                b.wires.clear();
                for (m, side) in wires { b.wire(0, m, -side as f32) }
                b.channels[0].plus = vec![Ctl::LUp];
                let got = held(flat(), &b, 2.0).velocity(0).x;
                want(got > 10.0, format!("drives at {got:.1}"))?;
                return Ok("passes on what you press");
            }
            Device::Battery { .. } => {
                // On an ordinary car up a hill, and on one with more motors than the receiver can feed.
                let run = |n: i32, battery: bool| {
                    let mut b = Rover { len: 16, axles: (0..n).map(|i| (1 + 13 * i / (n - 1), "wheel_m", Some("motor"))).collect(), receiver: 7, weights: vec![6, 6, 9, 9], batteries: 0 }.build(100);
                    let part = Part::new(find(id).unwrap(), IVec3::new(2, 1, 0), O);
                    if battery { b.place(part, None).unwrap(); }
                    let mut l = flat();
                    l.blocks[0] = Block::span(vec3(-150.0, -2.0, -20.0), vec3(250.0, 0.0, 20.0), Ground::Rubber, 0).turned(glam::Quat::from_rotation_z(0.26));
                    l.blocks.push(Block::span(vec3(-20.0, -4.0, -20.0), vec3(3.0, 0.0, 20.0), Ground::Rubber, 0));
                    let mut sim = Sim::new(l);
                    sim.add_machine(b, 0.0);
                    for _ in 0..180 { sim.machines[0].pad = pilot(&sim, 0, 1.0); sim.step() }
                    sim.receiver_at(0).unwrap().x
                };
                // The armoured kind and the pack are for heavy machines: weight counts too.
                for n in [2, 4] {
                    let (with, without) = (run(n, true), run(n, false));
                    want(with > without * 1.04, format!("{n} axles uphill: {with:.1} with it, {without:.1} without"))?;
                }
                return Ok("gives more power than its weight costs");
            }
            Device::Bumper | Device::Eye { .. } | Device::Tilt | Device::Timer | Device::Wobble | Device::Toggle | Device::Dice | Device::Speedo | Device::And | Device::Or | Device::Not => return signals(d),
        }
    }
    if d.lift > 0.0 || d.sail > 0.0 || d.drag > 0.0 {
        if id == "spoiler" {
            let grip = |wing: bool| {
                let mut b = Rover { len: 12, axles: vec![(1, "wheel_m", None), (10, "wheel_m", None)], receiver: 5, weights: vec![], batteries: 0 }.build(100);
                if wing { on_top(&mut b, id, 3.0); }
                let mut l = flat();
                (l.gravity, l.start.y) = (0.0, 40.0);
                let mut sim = Sim::new(l);
                sim.add_machine(b, 0.0);
                sim.run(0.1);
                sim.nudge(0, vec3(25.0, 0.0, 0.0));
                sim.run(0.3);
                sim.velocity(0).y
            };
            let (with, without) = (grip(true), grip(false));
            want(with < without - 0.8, format!("at speed it goes down at {with:.2}, without {without:.2}"))?;
            return Ok("presses down at speed");
        }
        if id == "whale_tail" {
            // Swung up and down behind a boat, it pushes that along.
            let swim = |tail: bool| {
                let mut b = chassis("whale", 12, 100);
                for x in [0, 4, 8] { for z in [-2, 1] { b.add("float", [x, 0, z], O); } }
                b.add("receiver", [7, 1, 0], O);
                b.add("beam3", [-1, 0, 0], facing(IVec3::NEG_Y));
                let servo = b.add("servo_arm", [-2, -2, 0], back());
                if tail { b.place(Part::new(find(id).unwrap(), IVec3::new(-4, -2, 0), O), None).unwrap(); }
                let beat = b.add("wobble", [3, 1, 0], O);
                b.wires.push(Wire { from: Source::Part(beat), to: servo, gain: 0.6 });
                let mut l = flat();
                l.blocks[0] = Block::span(vec3(-90.0, -30.0, -50.0), vec3(200.0, -28.0, 50.0), Ground::Sand, 0);
                l.water.push(Zone::new([-90.0, -28.0, -50.0], [200.0, 0.0, 50.0]));
                held(l, &b, 6.0).receiver_at(0).unwrap().x
            };
            let (with, without) = (swim(true), swim(false));
            want(with > without + 5.0 && with > 6.0, format!("swims {with:.1}, without it {without:.1}"))?;
            return Ok("swims");
        }
        let got = falls(id, false);
        want(got < 0.93, format!("falls at {got:.2} of the speed"))?;
        return Ok("slows a fall");
    }
    if matches!(id, "float" | "barrel" | "pontoon" | "ring_float") {
        let depth = |extra: bool| {
            let mut b = chassis("raft", 8, 100);
            b.add("receiver", [3, 1, 0], O);
            b.add("weight", [0, 1, 0], O);
            if extra { let p = Part::new(find(id).unwrap(), IVec3::ZERO, O); let top = p.cells().map(|c| c.0.y).max().unwrap(); b.place(Part { at: IVec3::new(2, -1 - top, 0), ..p }, None).unwrap(); }
            let mut l = flat();
            l.blocks[0] = Block::span(vec3(-50.0, -30.0, -50.0), vec3(50.0, -28.0, 50.0), Ground::Sand, 0);
            l.water.push(Zone::new([-50.0, -28.0, -50.0], [50.0, 0.0, 50.0]));
            held(l, &b, 5.0).receiver_at(0).unwrap().y
        };
        let (with, without) = (depth(true), depth(false));
        want(with > without + 0.5, format!("floats at {with:.1}, without at {without:.1}"))?;
        return Ok("floats");
    }
    if d.family == Family::Wheels {
        if matches!(id, "caster" | "ski" | "bowling_ball") {
            // Under the nose, in place of wheels: the machine still goes.
            let mut b = Rover { len: 12, axles: vec![(2, "wheel_l", Some("motor"))], receiver: 1, weights: vec![0, 0], batteries: 0 }.build(100);
            let p = Part::new(find(id).unwrap(), IVec3::ZERO, O);
            let top = p.cells().map(|c| c.0.y).max().unwrap();
            if b.place(Part { at: IVec3::new(9, -1 - top, 0), ..p }, None).is_some() {
                let got = held(flat(), &b, 3.0).velocity(0).x;
                want(got > 6.0, format!("goes at {got:.1} with it under the nose"))?;
                return Ok("slides along");
            }
        }
        want(rolls(id), "does not get a car along".into())?;
        return Ok("rolls");
    }
    if !d.gearing.is_empty() || d.rim.is_some() || d.id.starts_with("rod") {
        return Ok("measured in gears.rs and physics.rs");
    }
    if !d.joints.is_empty() {
        // A weight on the far half moves it; springs give and hold.
        let last = d.nodes - 1;
        let got = best(id, 0.25, |b, p| {
            let mut b = b.clone();
            let part = b.get(p).unwrap().clone();
            let faces: Vec<_> = part.sockets().filter(|s| s.2 == last).collect();
            for (cell, dir, _) in faces {
                for turn in [IVec3::X, IVec3::Z, IVec3::Y] {
                    let c = cell + dir;
                    if let Some(w) = b.place(Part::new(find("beam4").unwrap(), c, facing(turn)), Some(p)) {
                        b.get_mut(w).unwrap().material = Material::Steel;
                        let s = b.skeleton();
                        let i = b.index(w).unwrap();
                        if s.body[i][0] == s.body[0][0] { b.remove(&[w]); continue }
                        let sim = held(flat(), &b, 1.0);
                        let end = |s: &Sim| s.point_on(0, w, 0, vec3(3.0, 0.0, 0.0));
                        return end(&sim).distance(end(&held(flat(), &b, 0.0)));
                    }
                }
            }
            0.0
        });
        want(got > 0.1, format!("moves by {got:.2}"))?;
        return Ok("moves");
    }
    if matches!(d.family, Family::Weapons) {
        let (with, without) = (rams(Some(id)), rams(None));
        want(with > without * 1.15 + 1.0, format!("does {with:.1} damage, a bare nose {without:.1}"))?;
        return Ok("hurts more than a bare nose");
    }
    if d.family == Family::Armour {
        want(d.tough > 1.0 || d.bounce > 0.0, "no tougher than a brick".into())?;
        return Ok("tougher than a brick");
    }
    if d.family == Family::Weights {
        let m = oz_brick::build::part_mass(&Part::new(find(id).unwrap(), IVec3::ZERO, O)) / d.cells.len() as f32;
        want(m > 1.5, format!("{m:.1} a stud"))?;
        return Ok("heavy");
    }
    if d.tie.is_some() { return Ok("ropes: physics.rs") }
    match d.family {
        Family::Beams | Family::Plates => Ok("holds together: stress.rs"),
        Family::Drive if id == "flywheel" => Ok("heavy and round: spun up in stress.rs"),
        Family::Show => Ok("to look at, and says so"),
        _ => Err(format!("{id}: nobody checks what it is for")),
    }
}

/// Does a car with four of these get along, driven by strong motors?
fn rolls(id: &str) -> bool {
    let r = def(find(id).unwrap()).cells.iter().map(|c| c.at.y).max().unwrap().max(1);
    let run = |motor| {
        let b = Rover { len: 4 * r + 8, axles: vec![(r, id_of(id), Some(motor)), (3 * r + 7, id_of(id), Some(motor))], receiver: 2 * r + 3, weights: vec![], batteries: 1 }.build(100);
        let mut l = flat();
        l.start.y = 1.0;
        let from = l.start.x;
        let mut sim = Sim::new(l);
        sim.add_machine(b, 0.0);
        for t in 0..240 { sim.machines[0].pad = if t < 30 { Pad::default() } else { pilot(&sim, 0, 1.0) }; sim.step() }
        sim.receiver_at(0).unwrap().x - from
    };
    run("motor_big") > 8.0
}

/// Turned round to face backwards with its up side down: hinges then fold up and down.
fn back() -> Orient { (0..24).map(Orient).find(|o| o.apply(IVec3::X) == IVec3::NEG_X && o.apply(IVec3::Y) == IVec3::NEG_Y).unwrap() }

fn id_of(id: &str) -> &'static str { def(find(id).unwrap()).id }

/// Sensors and gates: what goes in, what comes out.
fn signals(d: &PartDef) -> Result<&'static str, String> {
    let id = d.id;
    let mut b = tower();
    let kind = find(id).unwrap();
    let part = b.place(Part::new(kind, IVec3::new(4, 6, 1), O), None).ok_or("no room")?;
    let said = |b: &Build, level: Level, pads: &[Pad], each: f32| {
        let i = b.index(part).unwrap();
        let mut sim = Sim::new(level);
        sim.add_machine(b.clone(), 0.0);
        let mut out = Vec::new();
        for p in pads {
            sim.machines[0].pad = *p;
            sim.run(each);
            out.push(sim.machines[0].states[i].output);
        }
        out
    };
    let (off, a, both) = (Pad::default(), Pad::default().with(Ctl::LUp, 1.0), Pad::default().with(Ctl::LUp, 1.0).with(Ctl::A, 1.0));
    let ok = |good: bool, got: &dyn std::fmt::Debug| if good { Ok("says what it should") } else { Err(format!("{id} says {got:?}")) };
    match d.device.unwrap() {
        Device::And | Device::Or | Device::Not => {
            b.channels[1].plus = vec![Ctl::A];
            b.wires.push(Wire { from: Source::Channel(0), to: part, gain: 1.0 });
            if d.device != Some(Device::Not) { b.wires.push(Wire { from: Source::Channel(1), to: part, gain: 1.0 }) }
            let got: Vec<u8> = said(&b, flat(), &[off, a, both], 0.2).iter().map(|v| (*v > 0.5) as u8).collect();
            let want = match d.device { Some(Device::And) => [0, 0, 1], Some(Device::Or) => [0, 1, 1], _ => [1, 0, 0] };
            ok(got == want, &got)
        }
        Device::Toggle => { b.wire(0, part, 1.0); let got = said(&b, flat(), &[off, a, off, a, off], 0.2); ok(got == [0.0, 1.0, 1.0, 0.0, 0.0], &got) }
        Device::Dice => { b.wire(0, part, 1.0); let got = said(&b, flat(), &[a, off, a, off, a], 0.2); ok(got[0] != got[2] && got[2] != got[4] && got[0] == got[1], &got) }
        Device::Timer | Device::Wobble => { let got = said(&b, flat(), &[off; 40], 0.1); let turns = got.windows(2).filter(|w| (w[0] > 0.01) != (w[1] > 0.01)).count(); ok((6..=9).contains(&turns), &turns) }
        Device::Bumper | Device::Eye { .. } => {
            let far = Sim::spawn_pose(&flat(), &b, 0.0).point(b.get(part).unwrap().point(vec3(0.5, 0.0, 0.0))).x;
            let wall = |gap: f32| { let mut l = flat(); l.blocks.push(Block::span(vec3(far + gap, 0.0, -9.0), vec3(far + gap + 1.0, 20.0, 9.0), Ground::Wood, 0)); l };
            let got = [0.05, 12.0].map(|gap| said(&b, wall(gap), &[off], 0.5)[0]);
            ok(got[0] > 0.5 && got[1] < 0.5, &got)
        }
        Device::Tilt | Device::Speedo => {
            let mut b = cart(id);
            b.wires.clear();
            let i = b.parts.iter().position(|p| p.def().id == id).unwrap();
            let mut sim = Sim::new(flat());
            sim.add_machine(b.clone(), 0.0);
            sim.run(0.5);
            let still = sim.machines[0].states[i].output;
            if d.device == Some(Device::Speedo) { sim.nudge(0, vec3(20.0, 0.0, 0.0)); sim.run(0.1) } else {
                let mut l = flat();
                l.blocks[0] = Block::span(vec3(-150.0, -2.0, -20.0), vec3(150.0, 0.0, 20.0), Ground::Rubber, 0).turned(glam::Quat::from_rotation_z(0.35));
                l.start.y = 3.0;
                sim = Sim::new(l);
                sim.add_machine(b, 0.0);
                sim.run(0.7);
            }
            let now = sim.machines[0].states[i].output;
            ok(still.abs() < 0.1 && now > 0.25, &(still, now))
        }
        other => Err(format!("{id}: {other:?} is no signal")),
    }
}

#[test]
fn every_part_is_good_for_something() {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let bad = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| for _ in 0..4 { s.spawn(|| while let Some(d) = all().get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
        let t = std::time::Instant::now();
        let r = std::panic::catch_unwind(|| check(d)).unwrap_or_else(|_| Err(format!("{}: panicked", d.id)));
        println!("{:16} {:5.1} s  {}", d.id, t.elapsed().as_secs_f32(), match &r { Ok(s) => s.to_string(), Err(e) => format!("BAD {e}") });
        if let Err(e) = r { bad.lock().unwrap().push(e) }
    }); });
    let mut bad = bad.into_inner().unwrap();
    bad.sort();
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}
