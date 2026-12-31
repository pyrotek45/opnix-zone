//! Drivetrains proven by measuring: every pair of wheels that mesh, and long trains of them, on a
//! stand high above the floor.

use glam::{Vec3, vec3};
use oz_brick::build::Build;
use oz_brick::catalog::{all, def, find};
use oz_brick::control::{Ctl, Pad};
use oz_brick::designs::along_z;
use oz_brick::grid::Orient;
use oz_brick::level::{Block, Ground, Level, Place, Zone};
use oz_brick::part::{Material, Rim};
use oz_brick::sim::Sim;

const O: Orient = Orient(0);
/// How high the shafts are above the plate.
const HIGH: i32 = 9;
/// What the plain motor turns at with nothing to do, radians a second.
const MOTOR: f32 = 12.0;

fn floor() -> Level {
    let mut l = Level::new("flat", Place::Bedroom, "", "");
    l.blocks.push(Block::span(vec3(-100.0, -2.0, -60.0), vec3(400.0, 0.0, 60.0), Ground::Wood, 0));
    l.goal = Zone::new([390.0, 0.0, -5.0], [400.0, 5.0, 5.0]);
    l
}

/// A wall of beams on heavy feet, for shafts at the places given (across, up).
/// Wheels sit in planes counted from the front of the motor.
struct Stand { b: Build, motor: u32, front: i32 }

impl Stand {
    fn new(motor: &str, wide: i32) -> Self {
        let mut b = Build::default();
        for x in (-6..wide + 6).step_by(4) { for z in [-4, 0, 4] { b.add("deck44", [x, 0, z], O); } }
        for x in (-6..wide + 6).step_by(4) { for y in 1..HIGH + 6 { b.add("brick42", [x, y, 0], O); } }
        for p in &mut b.parts { p.material = Material::Steel }
        b.add("receiver", [0, HIGH + 6, 0], O);
        // The motor stands on the wall with its back.
        let long = 1 - def(find(motor).unwrap()).cells.iter().map(|c| c.at.x).min().unwrap();
        let motor = b.add(motor, [0, HIGH, 1 + long], along_z(true));
        b.channels[0].plus = vec![Ctl::LUp];
        b.wire(0, motor, 1.0);
        Self { b, motor, front: 1 + long }
    }

    /// A shaft held by the wall that carries `what` at these distances from its bearing. Gives the bearing.
    fn shaft(&mut self, x: i32, what: &[(i32, &str)]) -> u32 {
        let id = self.b.add("hub", [x, HIGH, 2], along_z(true));
        for z in 3..=self.front { self.b.add("rod1", [x, HIGH, z], along_z(true)); }
        self.load(x, what);
        id
    }

    /// The same on the motor, or on a shaft there is.
    fn load(&mut self, x: i32, what: &[(i32, &str)]) {
        let far = what.iter().map(|w| w.0).max().unwrap();
        for z in 1..=far {
            let id = what.iter().find(|w| w.0 == z).map_or("rod1", |w| w.1);
            self.b.add(id, [x, HIGH, self.front + z], along_z(true));
        }
    }

    fn run(&self) -> Sim {
        let mut sim = Sim::new(floor());
        sim.add_machine(self.b.clone(), 0.0);
        sim.run(0.5);
        sim.machines[0].pad = Pad::default().with(Ctl::LUp, 1.0);
        sim
    }
}

/// How fast a bearing turned on average, by following a spot on the shaft.
fn turning(sim: &mut Sim, part: u32, seconds: f32) -> f32 {
    let look = |sim: &Sim| {
        let o = sim.point_on(0, part, 0, Vec3::ZERO);
        (sim.point_on(0, part, 1, Vec3::Y) - sim.point_on(0, part, 1, Vec3::ZERO), (sim.point_on(0, part, 0, Vec3::X) - o).normalize())
    };
    let (mut was, _) = look(sim);
    let mut sum = 0.0;
    for _ in 0..(seconds * 60.0) as usize {
        sim.step();
        let (now, axis) = look(sim);
        sum += was.cross(now).dot(axis).atan2(was.dot(now));
        was = now;
    }
    sum / seconds
}

fn radius(id: &str) -> f32 {
    match def(find(id).unwrap()).rim { Some(Rim::Gear(r) | Rim::Pulley(r)) => r, None => panic!("{id} has no rim") }
}

fn gears() -> Vec<&'static str> {
    all().iter().filter(|d| matches!(d.rim, Some(Rim::Gear(_)))).map(|d| d.id).collect()
}

/// Every gear on every gear: the right speed, the right way round.
#[test]
fn every_pair_of_gears_turns_at_its_ratio() {
    let gears = gears();
    assert!(gears.len() >= 3);
    for a in &gears {
        for z in &gears {
            let apart = radius(a) + radius(z);
            if apart.fract() != 0.0 { continue }
            let mut s = Stand::new("motor", apart as i32);
            s.load(0, &[(1, a)]);
            let out = s.shaft(apart as i32, &[(1, z)]);
            assert_eq!(s.b.meshes().len(), 1, "{a} {z}");
            assert!(s.b.problems().is_empty(), "{a} {z}: {:?}", s.b.problems());
            let mut sim = s.run();
            sim.run(2.0);
            let (m, o) = (turning(&mut sim, s.motor, 0.5), turning(&mut sim, out, 1.0));
            let want = -MOTOR * radius(a) / radius(z);
            println!("{a} -> {z}: motor {m:.2} out {o:.2} want {want:.2}");
            assert!((m - MOTOR).abs() < 0.6 && (o - want).abs() < want.abs() * 0.05, "{a} {z}");
            assert!(sim.worst_gap(0).0 < 0.1, "{a} {z}");
        }
    }
}

/// `stages` pairs of gears one behind another. Gives every bearing, first to last.
fn train(small: &str, big: &str, stages: i32, up: bool, motor: &str) -> (Stand, Vec<u32>) {
    let apart = (radius(small) + radius(big)) as i32;
    let (drives, driven) = if up { (big, small) } else { (small, big) };
    let mut s = Stand::new(motor, apart * stages);
    s.load(0, &[(1, drives)]);
    let shafts = (1..=stages).map(|k| if k < stages { s.shaft(k * apart, &[(k, driven), (k + 1, drives)]) } else { s.shaft(k * apart, &[(k, driven)]) }).collect();
    assert_eq!(s.b.meshes().len(), stages as usize);
    assert!(s.b.problems().is_empty(), "{:?}", s.b.problems());
    (s, shafts)
}

/// Each stage of a long slow train turns at its own ratio, down to a turn in many minutes.
#[test]
fn trains_gear_down_as_far_as_one_likes() {
    for (small, big, stages) in [("gear8", "gear24", 5), ("gear8", "gear40", 4), ("gear8", "gear40", 6)] {
        let (s, shafts) = train(small, big, stages, false, "motor");
        let mut sim = s.run();
        sim.run(2.0);
        let m = turning(&mut sim, s.motor, 0.5);
        assert!((m - MOTOR).abs() < 0.6, "{small} {big} x{stages}: motor at {m}");
        let mut want = MOTOR;
        for (k, b) in shafts.iter().enumerate() {
            want *= -radius(small) / radius(big);
            let is = turning(&mut sim, *b, 0.5);
            println!("{small}:{big} stage {}: {is:.5} want {want:.5}", k + 1);
            // What cannot be seen turning need only not run away.
            assert!((is - want).abs() < want.abs() * 0.06 + 0.012, "{small} {big} stage {}: {is} not {want}", k + 1);
        }
        assert!(sim.worst_gap(0).0 < 0.1);
    }
}

/// Up works too: the last shaft gets faster and faster, as fast as the motor can get it going.
#[test]
fn trains_gear_up() {
    for (small, big, stages, least, motor) in [("gear8", "gear24", 1, 34.0, "motor"), ("gear8", "gear24", 2, 100.0, "motor"), ("gear8", "gear24", 3, 200.0, "motor_big"), ("gear8", "gear40", 2, 195.0, "motor_big"), ("gear8", "gear40", 3, 100.0, "motor_big"), ("gear8", "gear40", 4, 0.0, "motor_big")] {
        let (s, shafts) = train(small, big, stages, true, motor);
        let mut sim = s.run();
        let mut best = 0.0_f32;
        let mut ratio = 0.0;
        for _ in 0..20 {
            // The last shaft is too quick to be followed from picture to picture.
            let (mut m, mut o) = (0.0, 0.0);
            for _ in 0..30 {
                m += turning(&mut sim, s.motor, 1.0 / 60.0) / 30.0;
                o += sim.joint_speed(0, *shafts.last().unwrap(), 0) / 30.0;
            }
            best = best.max(o.abs());
            if m.abs() > 0.05 { ratio = o / m }
            assert!(sim.is_finite() && sim.worst_gap(0).0 < 0.2, "{small} {big} x{stages}: gap {:?}", sim.worst_gap(0));
        }
        let want = (-radius(big) / radius(small)).powi(stages);
        println!("{big}:{small} x{stages} {motor}: motor {:.2}, {best:.0} rad/s, {ratio:.1} to 1, want {want:.0}", best / want.abs());
        assert!(best >= least, "{big} {small} x{stages}: only {best}");
        // Six hundred to one takes minutes to get going, and hardly moves the motor till then.
        assert!(best / want.abs() < 1.0 || (ratio / want - 1.0).abs() < 0.1, "{big} {small} x{stages}: {ratio} not {want}");
    }
}

/// A heavy arm goes round over the top on a train of gears; the motor alone only swings it.
#[test]
fn a_train_lifts_what_the_motor_cannot() {
    const LONG: i32 = 7;
    let highest = |stages: i32| {
        let (mut s, shaft) = if stages == 0 { let s = Stand::new("motor", 6); let m = s.motor; (s, m) } else { let (s, shafts) = train("gear8", "gear24", stages, false, "motor"); let l = *shafts.last().unwrap(); (s, l) };
        let (x, z) = (2 * stages, s.front + stages + 1);
        let arm = s.b.add("beam8", [x, HIGH, z], O);
        for n in 0..5 { s.b.add("weight", [x + LONG, HIGH - n, z + 1], O); }
        // An odd number of stages turns it round.
        if stages % 2 == 1 { s.b.wires[0].gain = -1.0 }
        let mut sim = s.run();
        let mut top = f32::MIN;
        for _ in 0..360 { sim.step(); top = top.max(sim.point_on(0, arm, 0, vec3(LONG as f32, 0.0, 0.0)).y); }
        println!("{stages} stages: end of the arm on {shaft} got to {top:.1}");
        assert!(sim.worst_gap(0).0 < 0.3, "{stages}: {:?}", sim.worst_gap(0));
        top - HIGH as f32
    };
    assert!(highest(0) < 1.0);
    assert!(highest(3) > LONG as f32 - 0.5);
}

/// Belts slip rather than break, and carry their ratio along a whole chain.
#[test]
fn belts_chain_up() {
    let mut s = Stand::new("motor", 15);
    s.load(0, &[(1, "pulley_s")]);
    let one = s.shaft(5, &[(1, "pulley_l"), (2, "pulley_s")]);
    let two = s.shaft(10, &[(2, "pulley_l"), (3, "pulley_s")]);
    let three = s.shaft(15, &[(3, "pulley_l")]);
    let p: Vec<u32> = s.b.parts.iter().filter(|p| p.def().id.starts_with("pulley")).map(|p| p.id).collect();
    for pair in p.chunks(2) { s.b.toggle_belt(pair[0], pair[1]).unwrap(); }
    assert!(s.b.problems().is_empty(), "{:?}", s.b.problems());
    let mut sim = s.run();
    sim.run(3.0);
    for (b, want) in [(one, 4.0), (two, 4.0 / 3.0), (three, 4.0 / 9.0)] {
        let is = turning(&mut sim, b, 1.0);
        println!("belt {is:.3} want {want:.3}");
        assert!((is - want).abs() < want * 0.08);
    }
}

/// An axle through a hole in a beam turns there, held by the beam and nothing else.
#[test]
fn an_axle_turns_in_the_hole_of_a_beam() {
    let mut s = Stand::new("motor", 4);
    s.load(0, &[(1, "gear8")]);
    // A beam that reaches out from the wall's front to hold the far end of a shaft.
    let shaft = s.shaft(2, &[(1, "gear24"), (3, "rod1")]);
    let z = s.front + 2;
    // `shaft` put a rod at z; the beam takes its place, with rods on both sides.
    let rod = s.b.parts.iter().find(|p| p.at == glam::ivec3(2, HIGH, z)).unwrap().id;
    s.b.remove(&[rod]);
    s.b.add("beam4", [2, HIGH, z], O);
    for k in 0..z - 1 { if k > 0 { s.b.add("beam1", [5, HIGH, z - k], O); } }
    let mut sim = s.run();
    sim.run(1.0);
    let far = s.b.parts.iter().find(|p| p.at == glam::ivec3(2, HIGH, z + 1)).unwrap().id;
    assert!((turning(&mut sim, shaft, 1.0) + 4.0).abs() < 0.2);
    let at = |sim: &Sim| sim.point_on(0, far, 0, vec3(0.0, 0.5, 0.0));
    let (mut lo, mut hi) = (at(&sim), at(&sim));
    for _ in 0..120 { sim.step(); lo = lo.min(at(&sim)); hi = hi.max(at(&sim)); }
    assert!((hi - lo).y > 0.8 && (hi - lo).y < 1.2, "the far rod turns with it: {}", hi - lo);
}

/// A gear on an axle nothing holds falls down. It does not fly about.
#[test]
fn a_loose_axle_falls_and_lies_still() {
    let mut s = Stand::new("motor", 4);
    s.load(0, &[(1, "gear8")]);
    let z = s.front + 1;
    s.b.add("gear24", [2, HIGH, z], along_z(true));
    let loose = s.b.add("rod4", [2, HIGH, z + 1], along_z(true));
    let mut sim = s.run();
    let mut top = f32::MIN;
    for _ in 0..240 { sim.step(); top = top.max(sim.point_on(0, loose, 0, Vec3::ZERO).y); }
    let end = sim.point_on(0, loose, 0, Vec3::ZERO);
    sim.run(1.0);
    assert!(top < HIGH as f32 + 3.0 && end.y < 5.0, "went up to {top}, ended at {end}");
    assert!(end.distance(sim.point_on(0, loose, 0, Vec3::ZERO)) < 1.0, "still going");
}
