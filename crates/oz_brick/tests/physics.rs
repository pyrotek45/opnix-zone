//! Does it behave like the real thing?

use glam::{IVec3, Vec3, vec3};
use oz_brick::{
    build::{Build, Part, RopeKind},
    catalog::kind,
    control::{Ctl, Pad},
    designs::{Rover, along_z, chassis, facing, pilot},
    grid::Orient,
    level::{Block, Ground, Level, Place, Zone},
    part::Material,
    sim::Sim,
};

const O: Orient = Orient(0);

fn flat() -> Level {
    let mut l = Level::new("flat", Place::Bedroom, "", "");
    l.blocks.push(Block::span(vec3(-100.0, -2.0, -60.0), vec3(400.0, 0.0, 60.0), Ground::Wood, 0));
    l.goal = Zone::new([390.0, 0.0, -5.0], [400.0, 5.0, 5.0]);
    l
}

fn slope(degrees: f32, ground: Ground) -> Level {
    let mut l = Level::new("slope", Place::Bedroom, "", "");
    let rot = glam::Quat::from_rotation_z(degrees.to_radians());
    l.blocks.push(Block::span(vec3(-150.0, -2.0, -20.0), vec3(150.0, 0.0, 20.0), ground, 0).turned(rot));
    l.blocks.push(Block::span(vec3(-20.0, -1.0, -20.0), vec3(6.0, 0.0, 20.0), Ground::Wood, 0));
    l.start = vec3(-6.0, 0.0, 0.0);
    l.goal = Zone::new([390.0, 0.0, -5.0], [400.0, 500.0, 5.0]);
    l
}

fn rover(wheel: &'static str, motor: &'static str) -> Build {
    Rover { len: 8, axles: vec![(1, wheel, Some(motor)), (6, wheel, Some(motor))], receiver: 3, weights: vec![], batteries: 0 }.build(1)
}

fn drive(level: Level, build: Build, seconds: f32) -> Sim {
    let mut sim = Sim::new(level);
    let m = sim.add_machine(build, 0.0);
    sim.run(0.5);
    for _ in 0..(seconds * 60.0) as usize {
        sim.machines[m].pad = pilot(&sim, m, 1.0);
        sim.step();
    }
    assert!(sim.is_finite());
    sim
}

#[test]
fn a_machine_left_alone_sits_still() {
    let mut sim = Sim::new(flat());
    let m = sim.add_machine(rover("wheel_m", "motor"), 0.0);
    sim.run(1.0);
    let a = sim.receiver_at(m).unwrap();
    sim.run(3.0);
    let b = sim.receiver_at(m).unwrap();
    assert!(a.distance(b) < 0.3, "drifted {a} {b}");
}

#[test]
fn a_rover_drives_straight_at_about_wheel_speed_and_stops() {
    let mut sim = drive(flat(), rover("wheel_m", "motor"), 4.0);
    let (at, v) = (sim.receiver_at(0).unwrap(), sim.velocity(0));
    println!("at {at} v {v}");
    assert!(v.x > 14.0 && v.x < 19.0, "12 rad/s on a 1.5 wheel is 18: {v}");
    assert!(at.z.abs() < 1.5);
    sim.machines[0].pad = Pad::default();
    sim.run(1.5);
    assert!(sim.velocity(0).length() < 0.3, "motors brake: {}", sim.velocity(0));
}

#[test]
fn bigger_wheels_go_faster_and_steering_turns() {
    let small = drive(flat(), rover("wheel_s", "motor"), 3.0).velocity(0).x;
    let large = { let mut b = rover("wheel_m", "motor"); b.name.clear(); drive(flat(), b, 3.0).velocity(0).x };
    assert!(large > small * 1.3, "{small} {large}");
    let mut sim = Sim::new(flat());
    sim.add_machine(rover("wheel_m", "motor"), 0.0);
    sim.machines[0].pad = Pad::default().with(Ctl::LRight, 1.0);
    sim.run(1.5);
    let nose = sim.body_poses(0).next().unwrap().rot * Vec3::X;
    println!("nose {nose}");
    assert!(nose.x < 0.8, "turned on the spot: {nose}");
}

#[test]
fn grip_decides_what_can_be_climbed() {
    let climb = |deg, ground, wheel| { let s = drive(slope(deg, ground), rover(wheel, "motor"), 4.0); println!("{deg} {ground:?} {wheel}: {}", s.receiver_at(0).unwrap()); s.receiver_at(0).unwrap().x > 12.0 };
    assert!(climb(25.0, Ground::Wood, "wheel_m"));
    assert!(!climb(62.0, Ground::Wood, "wheel_m"));
    assert!(!climb(25.0, Ground::Slippery, "wheel_m"));
    assert!(climb(25.0, Ground::Slippery, "spiked"));
}

/// Motor driving a wheel through two gears, on a stand: 8 teeth to 24.
fn geared(first: &str, second: &str, apart: i32) -> (Build, u32, u32) {
    let mut b = chassis("gears", 12, 40);
    b.add("receiver", [10, 1, 0], O);
    b.add("brick42", [6, 1, 0], O);
    let m = b.add("motor", [0, 1, 1], along_z(true));
    b.add(first, [0, 1, 2], along_z(true));
    let post = b.add("beam1", [apart, 1, 0], O);
    let bearing = b.place(Part::new(kind("hub"), IVec3::new(apart, 1, 1), along_z(true)), Some(post)).unwrap();
    b.add(second, [apart, 1, 2], along_z(true));
    b.wire(0, m, 1.0);
    (b, m, bearing)
}

/// How fast a shaft on a standing machine turned on average, from where a spot on it went. (Its
/// speed at any one moment also holds the little pull that keeps teeth together.)
fn turning(sim: &mut Sim, part: u32, seconds: f32) -> f32 {
    let angle = |sim: &Sim| { let d = sim.point_on(0, part, 1, Vec3::Y) - sim.point_on(0, part, 1, Vec3::ZERO); let axis = (sim.point_on(0, part, 0, Vec3::X) - sim.point_on(0, part, 0, Vec3::ZERO)).normalize(); (d, axis) };
    let mut sum = 0.0;
    let (mut was, _) = angle(sim);
    for _ in 0..(seconds * 60.0) as usize {
        sim.step();
        let (now, axis) = angle(sim);
        sum += was.cross(now).dot(axis).atan2(was.dot(now));
        was = now;
    }
    sum / seconds
}

#[test]
fn gears_trade_speed_for_turns_and_reverse() {
    let (b, m, out) = geared("gear8", "gear24", 2);
    assert_eq!(b.problems().iter().filter(|p| p.serious).count(), 0, "{:?}", b.problems());
    let mut sim = Sim::new(flat());
    sim.add_machine(b, 0.0);
    sim.machines[0].pad = Pad::default().with(Ctl::LUp, 1.0);
    sim.run(3.0);
    let (a, z) = (sim.joint_speed(0, m, 0), turning(&mut sim, out, 2.0));
    println!("motor {a} out {z}");
    assert!((turning(&mut sim, m, 2.0) - 12.0).abs() < 1.0);
    assert!((z + 4.0).abs() < 0.15, "3:1 the other way");
}

#[test]
fn belts_keep_direction() {
    let (mut b, m, out) = geared("pulley_s", "pulley_l", 4);
    let (p, q) = (b.parts.iter().find(|p| p.def().id == "pulley_s").unwrap().id, b.parts.iter().find(|p| p.def().id == "pulley_l").unwrap().id);
    b.toggle_belt(p, q).unwrap();
    let mut sim = Sim::new(flat());
    sim.add_machine(b, 0.0);
    sim.machines[0].pad = Pad::default().with(Ctl::LUp, 1.0);
    sim.run(3.0);
    let (a, z) = (sim.joint_speed(0, m, 0), sim.joint_speed(0, out, 0));
    assert!((z - a / 3.0).abs() < 0.3, "{a} {z}");
}

/// A winch arm: how heavy a load can this shaft lift straight up on a drum-like lever?
fn lifts(gear: bool) -> f32 {
    // A lever 6 long with a weight on it, turned by the motor directly or through 1:3.
    let (mut b, m, out) = geared("gear8", "gear24", 2);
    if !gear {
        b.remove(&b.parts.iter().filter(|p| p.def().id.starts_with("gear")).map(|p| p.id).collect::<Vec<_>>());
    }
    b.parts.iter_mut().for_each(|p| if p.def().id.starts_with("brick") { p.material = Material::Steel });
    let x = if gear { 2 } else { 0 };
    let arm = b.add("beam6", [x, 1, 3], O);
    if !gear { b.add("rod1", [0, 1, 2], along_z(true)); }
    b.add("weight", [x + 5, 2, 3], O);
    for bx in [0, 3, 6, 9] { b.add("weight_big", [bx, 0, -2], O); }
    let _ = (m, out);
    let mut l = flat();
    l.blocks.clear();
    l.blocks.push(Block::span(vec3(-50.0, -20.0, -50.0), vec3(50.0, 0.0, -0.5), Ground::Wood, 0));
    let mut sim = Sim::new(l);
    sim.add_machine(b, -1.9);
    let y0 = sim.point_on(0, arm, 0, vec3(5.0, 0.0, 0.0)).y;
    sim.machines[0].pad = Pad::default().with(if gear { Ctl::LDown } else { Ctl::LUp }, 1.0);
    let mut best = 0.0_f32;
    for _ in 0..120 { sim.step(); best = best.max(sim.point_on(0, arm, 0, vec3(5.0, 0.0, 0.0)).y - y0); }
    best
}

#[test]
fn gearing_down_lifts_what_the_bare_motor_cannot() {
    let (bare, geared) = (lifts(false), lifts(true));
    println!("bare {bare} geared {geared}");
    assert!(bare < 1.5 && geared > 3.0);
}

#[test]
fn ropes_hold_and_winches_lift() {
    let mut b = chassis("crane", 8, 40);
    b.add("receiver", [0, 1, 0], O);
    for x in [2, 3] { b.add("weight", [x - 2, 2, 0], O); }
    b.add("beam8", [6, 1, 0], facing(IVec3::Y));
    b.add("beam6", [6, 9, 0], O);
    let w = b.add("winch", [11, 8, 0], facing(IVec3::NEG_Y));
    let hook = b.place(Part::new(kind("eye"), IVec3::new(11, 3, 0), facing(IVec3::Y)), None).unwrap();
    b.add("weight", [11, 2, 0], O);
    assert_eq!(b.toggle_rope(w, hook, RopeKind::Rope), Some(true));
    b.wire(0, w, 1.0);
    let mut sim = Sim::new(flat());
    sim.add_machine(b, 0.0);
    let gap = |sim: &Sim| sim.rope_views(0).next().map(|r| r.a.distance(r.b)).unwrap();
    sim.run(1.0);
    let before = gap(&sim);
    assert!((before - 4.0).abs() < 0.4, "the rope holds its length: {before}");
    sim.machines[0].pad = Pad::default().with(Ctl::LUp, 1.0);
    sim.run(1.0);
    assert!(gap(&sim) < 1.2, "wound in: {}", gap(&sim));
}

#[test]
fn foam_floats_and_steel_sinks() {
    let mut l = flat();
    l.blocks[0] = Block::span(vec3(-50.0, -30.0, -50.0), vec3(50.0, -28.0, 50.0), Ground::Sand, 0);
    l.water.push(Zone::new([-50.0, -28.0, -50.0], [50.0, -4.0, 50.0]));
    let settle = |m: Material| {
        let mut b = Build::default();
        b.add("receiver", [0, 1, 0], O);
        b.add("brick62", [0, 0, 0], O);
        b.parts.iter_mut().for_each(|p| p.material = m);
        let mut sim = Sim::new(l.clone());
        sim.add_machine(b, 0.0);
        sim.run(6.0);
        sim.receiver_at(0).unwrap().y
    };
    let (foam, steel) = (settle(Material::Foam), settle(Material::Steel));
    println!("{foam} {steel}");
    assert!(foam > -5.0 && steel < -25.0);
}

#[test]
fn a_track_moves_the_right_way() {
    let mut b = chassis("tank", 6, 40);
    b.add("beam2", [2, 1, 0], O);
    b.add("receiver", [2, 2, 0], O);
    let ids = [b.add("tread6", [0, 0, 1], O), b.add("tread6", [0, 0, -1], O)];
    for i in ids { b.wire(0, i, 1.0); }
    let mut sim = Sim::new(flat());
    sim.add_machine(b, 0.0);
    sim.machines[0].pad = Pad::default().with(Ctl::LUp, 1.0);
    sim.run(3.0);
    println!("{} {}", sim.receiver_at(0).unwrap(), sim.velocity(0));
    assert!(sim.velocity(0).x > 6.0 && sim.velocity(0).x < 10.0);
}

#[test]
fn servos_pistons_and_worms_hold_their_ground() {
    let mut b = chassis("arm", 8, 40);
    b.add("receiver", [0, 1, 0], O);
    b.add("weight", [0, 2, 0], O);
    let s = b.add("servo_arm", [8, 0, 0], O);
    let tip = b.add("beam6", [10, 0, 0], O);
    b.wire(0, s, 1.0);
    let mut sim = Sim::new(flat());
    sim.add_machine(b, 0.0);
    sim.machines[0].pad = Pad::default().with(Ctl::LUp, 1.0);
    sim.run(2.0);
    let end = sim.point_on(0, tip, 0, vec3(5.0, 0.0, 0.0));
    let hinge = sim.point_on(0, s, 0, vec3(0.5, 0.0, 0.0));
    let angle = (end - hinge).y.atan2((end - hinge).x).to_degrees();
    println!("servo at {angle}");
    assert!((angle - 60.0).abs() < 6.0);

    let mut b = chassis("jack", 8, 40);
    b.add("receiver", [3, 1, 0], O);
    let legs = [1, 6].map(|x| b.add("piston2", [x, -1, 0], facing(IVec3::NEG_Y)));
    for l in legs { b.wire(0, l, 1.0); }
    let mut sim = Sim::new(flat());
    sim.add_machine(b, 0.0);
    let y = sim.receiver_at(0).unwrap().y;
    sim.machines[0].pad = Pad::default().with(Ctl::LUp, 1.0);
    sim.run(0.9);
    let up = sim.receiver_at(0).unwrap().y - y;
    assert!((up - 2.0).abs() < 0.3, "jacked up {up}");
}

#[test]
fn the_same_run_twice_is_the_same_run() {
    let go = || { let s = drive(flat(), rover("wheel_m", "motor"), 2.0); s.receiver_at(0).unwrap().to_array().map(f32::to_bits) };
    assert_eq!(go(), go());
}

#[test]
fn too_many_motors_sag_until_a_battery_is_added() {
    let base = |batteries| Rover { len: 16, axles: (0..5).map(|i| (1 + 3 * i, "wheel_s", Some("motor"))).collect(), receiver: 3, weights: vec![], batteries }.build(10);
    assert!(base(0).problems().iter().any(|p| p.text.contains("Not enough power")));
    let (slow, fast) = (drive(flat(), base(0), 3.0).velocity(0).x, drive(flat(), base(1), 3.0).velocity(0).x);
    assert!(fast > slow * 1.1, "{slow} {fast}");
}

/// Heavy wide wheels on a light frame once tore themselves off the ground.
#[test]
fn nothing_ever_explodes() {
    for (len, n, wheel, motor, half) in [(24, 4, "wheel_lw", "motor_fast", 2), (24, 3, "wheel_xl", "motor_fast", 3), (32, 5, "wheel_lw", "motor", 2), (32, 4, "wheel_xl", "motor_big", 3), (16, 2, "spiked_l", "motor_big", 2)] {
        for rear in [true, false] {
            let axles = (0..n).map(|i| (half + (len - 1 - 2 * half) * i / (n - 1), wheel, Some(motor))).collect();
            let b = Rover { len, axles, receiver: if rear { half + 2 } else { len - 4 - half }, weights: vec![], batteries: 1 }.build(40);
            let mut sim = Sim::new(flat());
            sim.add_machine(b, 0.0);
            for t in 0..360 {
                sim.machines[0].pad = if t < 60 { Pad::default() } else { pilot(&sim, 0, if t % 120 < 60 { 1.0 } else { -1.0 }) };
                sim.step();
                assert!(sim.velocity(0).y.abs() < 20.0, "{wheel} {motor} thrown at tick {t}: {}", sim.velocity(0));
            }
            assert!(sim.receiver_at(0).unwrap().y < 8.0);
        }
    }
}

/// A motor on a stand turning a box right behind it. Speeds of the motor and of the box's joints.
fn boxed(id: &str) -> [f32; 3] {
    let mut b = chassis("box", 12, 40);
    b.add("receiver", [10, 1, 0], O);
    let m = b.add("motor", [0, 1, 1], along_z(true));
    let g = b.add(id, [0, 1, 2], along_z(true));
    b.wire(0, m, 1.0);
    b.add("beam3", [0, 2, 0], along_z(true));
    let mut sim = Sim::new(flat());
    sim.add_machine(b, 0.0);
    sim.machines[0].pad = Pad::default().with(Ctl::LUp, 1.0);
    sim.run(3.0);
    [sim.joint_speed(0, m, 0), sim.joint_speed(0, g, 0), sim.joint_speed(0, g, 1)]
}

#[test]
fn gearboxes_do_what_they_say() {
    for (id, ratio) in [("reducer", 1.0 / 3.0), ("reducer5", 0.2), ("reverser", -1.0), ("tee_box", 1.0)] {
        let [m, a, z] = boxed(id);
        println!("{id}: motor {m} in {a} out {z}");
        assert!(m > 10.0 && (a - m).abs() < 0.4, "{id} is not turned by the motor: {m} {a}");
        assert!((z - a * ratio).abs() < 0.3, "{id} turns {a} into {z}");
    }
}

#[test]
fn legs_climb_a_step_that_stops_the_same_size_of_wheel_bare() {
    let run = |wheel| {
        let mut l = flat();
        l.blocks.push(Block::span(vec3(14.0, 0.0, -30.0), vec3(200.0, 2.2, 30.0), Ground::Wood, 0));
        let b = Rover { len: 12, axles: vec![(2, wheel, Some("motor_big")), (9, wheel, Some("motor_big"))], receiver: 5, weights: vec![], batteries: 1 }.build(70);
        drive(l, b, 6.0).receiver_at(0).unwrap().x
    };
    assert!(run("tri_leg") > 25.0, "three legs: {}", run("tri_leg"));
    assert!(run("star_wheel") > 25.0, "star: {}", run("star_wheel"));
}

#[test]
fn fans_blow_and_parachutes_brake_a_fall() {
    let mut b = Rover { len: 10, axles: vec![(1, "wheel_m", None), (8, "wheel_m", None)], receiver: 5, weights: vec![], batteries: 0 }.build(1);
    let fan = b.add("fan_big", [1, 2, 0], O);
    b.wire(0, fan, 1.0);
    let mut sim = Sim::new(flat());
    sim.add_machine(b, 0.0);
    sim.machines[0].pad = Pad::default().with(Ctl::LUp, 1.0);
    sim.run(3.0);
    println!("fan {}", sim.velocity(0));
    assert!(sim.velocity(0).x > 3.0 && sim.velocity(0).x < 46.0, "{}", sim.velocity(0));

    let fall = |chute: bool| {
        let mut b = chassis("drop", 4, 40);
        b.add("receiver", [1, 1, 0], O);
        if chute { b.add("parachute", [0, 1, 0], O); }
        let mut l = flat();
        l.start.y = 60.0;
        let mut sim = Sim::new(l);
        sim.add_machine(b, 0.0);
        sim.run(1.2);
        -sim.velocity(0).y
    };
    assert!(fall(true) < fall(false) * 0.6, "{} {}", fall(true), fall(false));
}

/// Every part, by itself, dropped on the floor either way up: it lands, and it stays put.
#[test]
fn every_part_survives_being_dropped() {
    for (k, d) in oz_brick::catalog::all().iter().enumerate().filter(|(_, d)| d.lift == 0.0) {
        for rot in [Orient(0), Orient(7)] {
            let mut b = Build::default();
            b.place(Part::new(k as u16, IVec3::ZERO, rot), None);
            let id = b.parts[0].id;
            let mut sim = Sim::new(flat());
            sim.add_machine(b, 0.0);
            sim.run(1.5);
            for node in 0..d.nodes {
                let at = sim.point_on(0, id, node, Vec3::ZERO);
                assert!(sim.is_finite() && at.length() < 45.0 && (at.y > -1.0), "{} ended at {at}", d.id);
            }
        }
    }
}
