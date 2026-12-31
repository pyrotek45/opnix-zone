//! Twelve puzzles. Each has a rule or an obstacle that an ordinary car does not get past, and
//! at least two quite different answers, which stand at the end of this file and are driven by
//! the tests.

use super::*;
use crate::{
    build::Build,
    control::{Ctl, Pad},
    designs::*,
    grid::Orient,
    level::Limit,
    part::Family,
    sim::Sim,
};
use glam::IVec3;

/// The number of the first one.
pub const FIRST: usize = 111;

static ALL: LazyLock<Vec<Level>> = LazyLock::new(make);

pub fn all() -> &'static [Level] {
    &ALL
}

const NIGHT: u32 = 0x2b2f38;
const GOLD: u32 = 0xe8b83a;

impl Make {
    fn rule(mut self, limit: Limit) -> Self {
        self.0.limit = limit;
        self
    }

    /// A ceiling or a shelf that hangs from above.
    fn hang(mut self, b: Block) -> Self {
        self.0.hung.push(self.0.blocks.len());
        self.block(b)
    }

    fn room(mut self, x: f32, y: f32, z: f32) -> Self {
        self.0.room = vec3(x, y, z);
        self
    }

    fn start(mut self, x: f32) -> Self {
        self.0.start.x = x;
        self
    }

    fn button(mut self, b: Button) -> Self {
        self.0.buttons.push(b);
        self
    }

    /// A block that moves by `by` once button `on` is on.
    fn door(mut self, block: Block, by: Vec3, time: f32, on: usize) -> Self {
        self.0.movers.push(Mover { block, by, time, button: Some(on), spin: Vec3::ZERO, swing: Vec3::ZERO });
        self
    }

    /// A wall across the whole lane with a doorway from -half to half, `high` studs tall.
    fn wall(self, x: f32, half: f32, high: f32, ground: Ground, colour: u32) -> Self {
        self.block(Block::span(vec3(x, 0.0, -WIDE), vec3(x + 1.6, high, -half), ground, colour)).block(Block::span(vec3(x, 0.0, half), vec3(x + 1.6, high, WIDE), ground, colour))
    }
}

fn make() -> Vec<Level> {
    use Ground as G;
    use Place as P;
    let desk = |name, place, blurb, tip| Make::new(name, place, blurb, tip).table(-37.0, 0.0, 0.0, G::Wood, OAK);
    let block = |lo: [f32; 3], hi: [f32; 3], g, c| Block::span(Vec3::from_array(lo), Vec3::from_array(hi), g, c);
    vec![
        // ---------------------------------------------------------------- 111 no wheels
        desk("On Foot", P::Bedroom, "The wheels are in the wash.", "What else is round and turns? Gears. Or do not touch the ground at all: hover plates and a fan.")
            .rule(Limit { families: &[Family::Wheels], parts: &[], most: 0, say: "No wheels, no tracks." })
            .table(3.0, 44.0, 0.0, G::Wood, PINE).goal(20.0, 42.0, 0.0).par(16, 8.0),
        // ---------------------------------------------------------------- 112 few parts
        Make::new("Pocket Money", P::Kitchen, "Six parts. Choose well.", "A track is a wheel, a motor and half a car in one part. The receiver has to sit on something.").cabinet(-37.0, 0.0, 0.0, G::Tile, WHITE, 0x6f8f8a)
            .rule(Limit { families: &[], parts: &[], most: 6, say: "At most six parts." })
            .cabinet(4.0, 44.0, 0.0, G::Tile, WHITE, 0x6f8f8a).goal(16.0, 42.0, 0.0).par(5, 6.0),
        // ---------------------------------------------------------------- 113 a bell up high
        Make::new("Ring the Bell", P::LivingRoom, "Under the shelf, then ring the bell. It hangs high.", "Low for the shelf, tall for the bell. An arm on a servo hinge is both.").cabinet(-37.0, 0.0, 0.0, G::Carpet, 0x8a5a66, WALNUT)
            .slab(0.0, 84.0, 0.0, 1.6, G::Carpet, 0x8a5a66)
            .hang(block([2.0, 6.0, -WIDE], [14.0, 8.0, WIDE], G::Wood, WALNUT))
            .block(block([38.0, 7.0, -3.4], [40.0, 17.0, 3.4], G::Wood, WALNUT)).block(block([38.0, 0.0, -WIDE], [40.0, 17.0, -9.0], G::Wood, WALNUT)).block(block([38.0, 0.0, 9.0], [40.0, 17.0, WIDE], G::Wood, WALNUT)).block(block([38.0, 17.0, -WIDE], [40.0, 19.0, WIDE], G::Wood, WALNUT))
            .button(Button { at: vec3(37.9, 10.5, 0.0), size: 5.0, way: Vec3::NEG_X, ..Button::PLATE })
            .door(block([44.0, 0.05, -WIDE], [45.0, 12.0, WIDE], G::Wood, RED), vec3(0.0, 13.0, 0.0), 1.6, 0)
            .goal(56.0, 82.0, 0.0).par(20, 12.0),
        // ---------------------------------------------------------------- 114 two plates
        Make::new("Two at Once", P::Classroom, "Two plates, far apart. A door that is not.", "Reach out to both sides and still fit through the door. Something that bends and swings back.").cabinet(-37.0, 0.0, 0.0, G::Wood, PINE, 0x6b7f8a)
            .slab(0.0, 84.0, 0.0, 1.6, G::Wood, PINE).wall(34.0, 7.0, 14.0, G::Plaster, WHITE)
            .button(Button { at: vec3(14.0, 0.2, -10.5), size: 4.0, with: Some(1), ..Button::PLATE }).button(Button { at: vec3(14.0, 0.2, 10.5), size: 4.0, with: Some(0), ..Button::PLATE })
            .door(block([34.3, 0.05, -7.0], [35.3, 12.0, 7.0], G::Wood, BLUE), vec3(0.0, 13.0, 0.0), 1.4, 0)
            .goal(52.0, 82.0, 0.0).par(20, 10.0),
        // ---------------------------------------------------------------- 115 targets
        Make::new("Target Practice", P::Garage, "The bridge comes up when both targets are hit.", "Guns shoot straight ahead. One target is low on the left, one high on the right. Stand at the edge: it is a long way.").table(-37.0, 0.0, 0.0, G::Metal, STEEL)
            .door(block([0.4, -14.0, -9.0], [21.6, -12.4, 9.0], G::Metal, YELLOW), vec3(0.0, 12.4, 0.0), 2.0, 0)
            .table(22.0, 56.0, 0.0, G::Metal, STEEL).block(block([54.0, 0.0, -WIDE], [55.6, 12.0, WIDE], G::Wood, DARK))
            .button(Button { at: vec3(53.9, 3.0, -5.0), size: 3.4, way: Vec3::NEG_X, shot: true, with: Some(1), ..Button::PLATE })
            .button(Button { at: vec3(53.9, 7.0, 5.0), size: 3.4, way: Vec3::NEG_X, shot: true, with: Some(0), ..Button::PLATE })
            .goal(38.0, 53.0, 0.0).par(24, 12.0),
        // ---------------------------------------------------------------- 116 bring a bridge
        Make::new("Bring Your Own Bridge", P::Site, "The gap is longer than you may be. There is a board.", "Push the board across, all the way to the stop. Then let go of it, lift your nose and drive over.").cabinet(-56.0, 0.0, 0.0, G::Concrete, STONE, DARK)
            .rule(Limit { families: &[Family::Ropes], parts: &["rocket", "rocket_big", "wing", "wing_big", "balloon", "kicker", "popper_big"], most: 0, say: "No flying, no ropes." }).room(14.0, 12.0, 14.0).start(-36.0)
            .prop(block([-26.0, 0.05, -5.0], [0.0, 0.75, 5.0], G::Wood, PINE), 0.05, false)
            .cabinet(12.0, 62.0, -0.4, G::Concrete, STONE, DARK)
            .block(block([17.0, -0.4, -7.0], [18.0, 0.2, 7.0], G::Metal, YELLOW))
            .goal(34.0, 60.0, -0.4).par(20, 14.0),
        // ---------------------------------------------------------------- 117 carry
        Make::new("The Safe", P::Museum, "Take the safe along. It is steel, and it does not swim.", "Pushing drops it into the gap. Hold it: magnets, sticky pads, or lift it off the ground.").cabinet(-37.0, 0.0, 0.0, G::Tile, 0xd8d3c8, 0x8e8a83)
            .prop(block([-4.6, 0.05, -1.5], [-1.6, 3.05, 1.5], G::Metal, NIGHT), 0.1, true)
            .cabinet(5.0, 56.0, 0.0, G::Tile, 0xd8d3c8, 0x8e8a83).goal(24.0, 54.0, 0.0).par(26, 9.0),
        // ---------------------------------------------------------------- 118 no motors
        Make::new("Dead Calm", P::Beach, "No motors. There is a breeze.", "The more there is of you, the harder the wind pushes. Or throw a hook ahead and reel yourself in.").cabinet(-37.0, 0.0, 0.0, G::Stone, STONE, SAND)
            .rule(Limit { families: &[Family::Motors], parts: &["tread6", "tread10", "tread14", "outboard"], most: 0, say: "No motors, no tracks." })
            .cabinet(4.0, 30.0, 0.0, G::Stone, STONE, SAND).ramp(29.9, 0.0, 16.0, 2.4, G::Stone, STONE).cabinet(45.8, 84.0, 2.4, G::Stone, STONE, SAND)
            .block(block([82.0, 2.4, -WIDE], [84.0, 12.0, WIDE], G::Wood, OAK))
            .wind(-37.0, 60.0, 0.0, vec3(24.0, 0.0, 0.0)).goal(56.0, 81.0, 2.4).par(16, 12.0),
        // ---------------------------------------------------------------- 119 rails
        Make::new("Mind the Rails", P::Mall, "Two rails, and nothing between them.", "Measure first: the rails are ten studs apart, middle to middle. Wide wheels forgive.").cabinet(-37.0, 0.0, 0.0, G::Metal, STEEL, 0x8e8a83)
            .block(block([-0.5, -1.0, -6.0], [40.5, 0.0, -4.0], G::Metal, CHROME)).block(block([-0.5, -1.0, 4.0], [40.5, 0.0, 6.0], G::Metal, CHROME))
            .cabinet(40.0, 82.0, 0.0, G::Tile, 0xd8d3c8, 0x8e8a83).goal(54.0, 80.0, 0.0).par(16, 9.0),
        // ---------------------------------------------------------------- 120 ceiling
        Make::new("The Ceiling", P::Workshop, "There is no floor. The ceiling is steel.", "Wheels on top as well, magnets facing up. Upside down the wheels have to turn the other way.").table(-37.0, 0.0, 0.0, G::Wood, WALNUT)
            .hang(block([-10.0, 9.0, -WIDE], [52.0, 10.6, WIDE], G::Metal, CHROME))
            .table(42.0, 84.0, 0.0, G::Wood, WALNUT).goal(60.0, 82.0, 0.0).par(28, 14.0),
        // ---------------------------------------------------------------- 121 steel wall
        Make::new("Up the Wall", P::Attic, "It only looks like a ramp for the first yard.", "Magnets facing down hold you on steel when gravity does not. Big wheels get round the corners.").table(-37.0, 0.0, 0.0, G::Wood, 0x6e5138)
            .slab(0.0, 10.0, 0.0, 1.6, G::Metal, STEEL).ramp(10.0, 0.0, 9.0, 4.5, G::Metal, CHROME).ramp(19.0, 4.5, 5.0, 7.0, G::Metal, CHROME).ramp(24.0, 11.5, 4.4, 11.0, G::Metal, CHROME).ramp(28.4, 22.5, 5.0, 6.0, G::Metal, CHROME).ramp(33.4, 28.5, 9.0, 3.6, G::Metal, CHROME)
            .cabinet(42.2, 80.0, 32.1, G::Wood, 0x8b7a63, 0x6e5138).goal(52.0, 78.0, 32.1).par(24, 12.0),
        // ---------------------------------------------------------------- 122 everything
        Make::new("The Heist", P::Museum, "Shoot the lock, fetch the gold, jump the gap.", "One thing after the other: a gun for the lock, something that holds steel for the gold, and a long tail for the gap.").cabinet(-37.0, 0.0, 0.0, G::Tile, 0xd8d3c8, 0x8e8a83)
            .slab(0.0, 34.0, 0.0, 1.6, G::Tile, 0xd8d3c8).wall(12.0, 6.0, 15.0, G::Stone, STONE).block(block([12.0, 9.0, -6.0], [13.6, 15.0, 6.0], G::Stone, STONE))
            .button(Button { at: vec3(11.9, 11.5, 0.0), size: 4.6, way: Vec3::NEG_X, shot: true, ..Button::PLATE })
            .door(block([12.4, 0.05, -6.0], [13.2, 8.9, 6.0], G::Wood, WALNUT), vec3(0.0, -9.2, 0.0), 1.5, 0)
            .prop(block([24.0, 0.05, -1.5], [27.0, 3.05, 1.5], G::Metal, GOLD), 0.1, true)
            .cabinet(39.0, 104.0, -1.0, G::Tile, 0xd8d3c8, 0x8e8a83).goal(58.0, 102.0, -1.0).par(34, 14.0),
    ]
}

/// A machine that solves a puzzle, and how it is driven.
pub struct Answer {
    /// Which of [`all`], from 0.
    pub puzzle: usize,
    pub name: &'static str,
    pub build: fn() -> Build,
    pub drive: fn(&Sim, usize) -> Pad,
}

fn steady(sim: &Sim, m: usize) -> Pad {
    pilot(sim, m, 1.0)
}

fn holding(sim: &Sim, m: usize) -> Pad {
    let mut p = pilot(sim, m, 1.0);
    p.set(Ctl::A, 1.0);
    p
}

fn rover(len: i32, axles: &[i32], wheel: &'static str, motor: &'static str, receiver: i32, weights: &[i32], batteries: i32) -> Build {
    Rover { len, axles: axles.iter().map(|x| (*x, wheel, Some(motor))).collect(), receiver, weights: weights.to_vec(), batteries }.build(u8::MAX)
}

/// The orientation that takes x along `x` and y along `y`.
fn turned(x: IVec3, y: IVec3) -> Orient {
    (0..Orient::COUNT).map(Orient).find(|o| o.apply(IVec3::X) == x && o.apply(IVec3::Y) == y).expect("at right angles")
}

const O: Orient = Orient(0);

/// Drives on, from `x` on with the arm up, until the bell has rung.
fn raise_after(sim: &Sim, m: usize, x: f32) -> Pad {
    if sim.pressed[0] { let p = wait_for_door(sim, m, 9.0); if p == Pad::default() { pilot(sim, m, -0.5) } else { p } } else if sim.receiver_at(m).is_some_and(|p| p.x > x) { holding(sim, m) } else { steady(sim, m) }
}

/// Two guns, one low on the left and one high on the right.
fn gunner(gun: &str) -> Build {
    let mut b = rover(12, &[2, 9], "wheel_m", "motor", 5, &[], 2);
    b.add("beam12", [11, 1, -6], along_z(true));
    b.add("pillar", [11, 2, 5], O);
    for at in [[11, 2, -5], [11, 5, 5]] { let g = b.add(gun, at, O); b.wire(AUX, g, 1.0); }
    b
}

/// A car with a second floor: ordinary wheels below, magnets on top.
fn under_the_ceiling() -> Build {
    let mut b = chassis("Ceiling Car", 14, u8::MAX);
    for x in [2, 11] { driven_axle(&mut b, x, 0, "motor", "wheel_m"); }
    b.add("receiver", [6, 1, 0], O);
    b.add("battery", [9, 1, 0], O);
    b.add("battery", [3, 1, 0], O);
    for x in [1, 12] { b.add("pillar", [x, 1, 0], O); }
    for x in [0, 8] { b.add(if x == 0 { "beam8" } else { "beam6" }, [x, 4, 0], O); }
    for x in [5, 8] { let g = b.add("magnet_big", [x, 5, 0], turned(IVec3::Y, IVec3::X)); b.wire(AUX, g, 1.0); }
    b
}

/// To the edge, fire until the bridge is there, and over.
fn shoot_first(sim: &Sim, m: usize) -> Pad {
    let at = sim.receiver_at(m).unwrap_or_default();
    let up = sim.mover_poses().next().is_none_or(|p| p.at.y > -0.9);
    if at.x < -10.0 || up { return steady(sim, m) }
    let mut p = Pad::default();
    p.set(Ctl::A, 1.0);
    p
}

/// A blade on a powered hinge, low enough for a board on the floor.
fn blade(b: &mut Build, x: i32, y: i32) {
    let s = b.add("servo_arm", [x, 0, 0], O);
    for up in y + 1..1 { b.add("beam1", [x + 2, up, 0], O); }
    b.add("beam6", [x + 2, y, -3], along_z(true));
    b.wire(AUX, s, 1.0);
}

/// Stops while door 0 has risen less than `far`.
fn wait_for_door(sim: &Sim, m: usize, far: f32) -> Pad {
    if sim.mover_poses().next().is_some_and(|p| p.at.y < 6.0 + far) { Pad::default() } else { steady(sim, m) }
}

/// Holds on to what is in front and stops once that is well inside.
fn deliver(sim: &Sim, m: usize) -> Pad {
    if sim.prop_poses().next().is_none_or(|p| p.at.x < 42.0) { return holding(sim, m) }
    let mut p = Pad::default();
    p.set(Ctl::A, 1.0);
    p
}

/// Magnets on until the top.
fn cling(sim: &Sim, m: usize) -> Pad {
    if sim.receiver_at(m).is_some_and(|p| p.x > 32.0) { steady(sim, m) } else { holding(sim, m) }
}

/// Push; when the board lies at the stop back off, lift the nose, and over.
fn push_then_cross(sim: &Sim, m: usize) -> Pad {
    let board = sim.prop_poses().next().map_or(0.0, |p| p.at.x) - 13.0;
    let nose = sim.body_poses(m).next().map_or(0.0, |p| p.at.x) + sim.machines[m].build.bounds().map_or(0.0, |b| b.1.x as f32);
    let arm = sim.machines[m].build.parts.iter().position(|p| p.def().id == "servo_arm").map_or(0.0, |i| sim.machines[m].states[i].at);
    if board < -9.4 { return pilot(sim, m, 0.7) }
    let mut p = pilot(sim, m, if arm > 0.9 { 1.0 } else if board - nose < 3.0 { -0.5 } else { 0.0 });
    if arm > 0.02 || board - nose > 3.0 { p.set(Ctl::A, 1.0) }
    p
}

fn hang(sim: &Sim, m: usize) -> Pad {
    let mut p = steady(sim, m);
    if sim.receiver_at(m).is_some_and(|p| p.x < 46.0) { p.set(Ctl::A, 1.0) }
    p
}

/// Aims at the lock and shoots it off, then holds on to the gold.
fn burgle(sim: &Sim, m: usize) -> Pad {
    let nose = sim.body_poses(m).next().map_or(0.0, |p| p.at.x) + sim.machines[m].build.bounds().map_or(0.0, |b| b.1.x as f32);
    let gold = sim.prop_poses().next().map_or(0.0, |p| p.at.x);
    let mut p = pilot(sim, m, if (0.0..14.0).contains(&(gold - nose)) && gold < 25.8 { 0.6 } else { 1.0 });
    if !sim.pressed[0] {
        p = Pad::default();
        p.set(Ctl::X, 1.0);
        p.set(Ctl::A, 0.24);
        return p;
    }
    let opening = sim.mover_poses().next().is_some_and(|p| p.at.y > -4.5);
    if opening || sim.prop_poses().next().is_some_and(|p| p.at.x > 72.0) { p = Pad::default() }
    p.set(Ctl::Y, 1.0);
    p
}

pub fn answers() -> Vec<Answer> {
    vec![
        Answer { puzzle: 0, name: "gear car", build: || {
            let mut b = chassis("Gear Car", 16, u8::MAX);
            for x in [2, 13] { driven_axle(&mut b, x, 0, "motor", "gear40"); }
            b.add("receiver", [7, 1, 0], O);
            b.add("battery", [9, 1, 0], O);
            b
        }, drive: steady },
        Answer { puzzle: 0, name: "hovercraft", build: || {
            let mut b = chassis("Hovercraft", 16, u8::MAX);
            for x in [0, 14] { b.add("beam8", [x, 1, -4], along_z(true)); for z in [-4, 2] {
                let id = b.add("repel_big", [x, 0, z], turned(IVec3::NEG_Y, IVec3::X));
                b.wire(AUX, id, 1.0);
            } }
            for z in [-3, 3] { let f = b.add("fan", [0, 2, z], O); b.wire(DRIVE, f, 1.0); b.wire(STEER, f, -z.signum() as f32); }
            b.add("receiver", [7, 1, 0], O);
            b.add("battery", [9, 1, 0], O);
            b.add("battery", [4, 1, 0], O);
            b
        }, drive: holding },
        Answer { puzzle: 1, name: "tank track", build: || {
            let mut b = chassis("Tank", 12, u8::MAX);
            for side in [1, -1] { let t = b.add("tread14", [-1, 0, side], O); b.wire(DRIVE, t, 1.0); b.wire(STEER, t, -(side as f32)); }
            b.add("beam2", [5, 1, 0], O);
            b.add("receiver", [5, 2, 0], O);
            b
        }, drive: steady },
        Answer { puzzle: 1, name: "long track", build: || {
            let mut b = chassis("Track", 12, u8::MAX);
            for side in [1, -1] { let t = b.add("tread10", [0, 0, side], O); b.wire(DRIVE, t, 1.0); b.wire(STEER, t, -(side as f32)); }
            b.add("beam2", [0, 1, 0], O);
            b.add("receiver", [0, 2, 0], O);
            b
        }, drive: steady },
        Answer { puzzle: 2, name: "servo arm", build: || {
            let mut b = rover(12, &[2, 9], "wheel_m", "motor", 7, &[], 1);
            for y in [1, 2] { b.add("beam1", [2, y, 0], O); }
            let arm = b.add("servo_arm", [2, 3, 0], O);
            b.add("beam8", [4, 3, 0], O);
            b.wire(AUX, arm, 1.0);
            b
        }, drive: |s, m| raise_after(s, m, 18.0) },
        Answer { puzzle: 2, name: "hammer", build: || {
            let mut b = rover(12, &[2, 9], "wheel_m", "motor", 6, &[], 1);
            b.add("beam1", [8, 1, 0], O);
            let h = b.add("hammer", [8, 2, 0], turned(IVec3::NEG_X, IVec3::Y));
            b.wire(AUX, h, 1.0);
            b
        }, drive: |s, m| raise_after(s, m, 18.0) },
        Answer { puzzle: 3, name: "pistons", build: || {
            let mut b = rover(16, &[2, 13], "wheel_m", "motor", 3, &[], 1);
            for z in [1, -1] { let p = b.add("piston4", [9, 0, z], turned(IVec3::Z * z, IVec3::Y)); b.wire(AUX, p, 1.0); }
            b
        }, drive: |s, m| if s.pressed[0] { wait_for_door(s, m, 6.0) } else { holding(s, m) } },
        Answer { puzzle: 3, name: "folding arms", build: || {
            let mut b = rover(16, &[2, 13], "wheel_m", "motor", 3, &[], 1);
            b.add("beam1", [8, 1, 0], O);
            b.add("beam3", [8, 2, -1], along_z(true));
            for z in [1, -1] {
                let s = b.add("servo_arm", [8, 2, z * 2], turned(IVec3::Z * z, IVec3::X * z));
                b.add("beam8", [8, 2, if z > 0 { 4 } else { -11 }], along_z(true));
                b.wire(AUX, s, z as f32);
                b.parts.iter_mut().filter(|p| p.id == s).for_each(|p| p.tune = 80.0);
            }
            b
        }, drive: |s, m| if s.pressed[0] { let mut p = wait_for_door(s, m, 6.0); p.set(Ctl::A, 1.0); p } else { steady(s, m) } },
        Answer { puzzle: 4, name: "pea cannons", build: || gunner("cannon"), drive: shoot_first },
        Answer { puzzle: 4, name: "marble cannons", build: || gunner("cannon_big"), drive: shoot_first },
        Answer { puzzle: 5, name: "dozer", build: || {
            let mut b = rover(10, &[1, 8], "wheel_m", "motor", 4, &[], 1);
            blade(&mut b, 10, -1);
            b
        }, drive: push_then_cross },
        Answer { puzzle: 5, name: "big-wheeled dozer", build: || {
            let mut b = rover(11, &[2, 8], "wheel_l", "motor", 0, &[], 2);
            blade(&mut b, 11, -2);
            b
        }, drive: push_then_cross },
        Answer { puzzle: 6, name: "magnet nose", build: || {
            let mut b = rover(18, &[2, 9, 15], "wheel_l", "motor", 1, &[0, 0], 1);
            let g = b.add("magnet_big", [18, 0, 0], O);
            b.wire(AUX, g, 1.0);
            b
        }, drive: deliver },
        Answer { puzzle: 6, name: "sticky nose", build: || {
            // Low: a safe held at the top digs its feet in.
            let mut b = rover(18, &[2, 9, 15], "wheel_m", "motor", 1, &[0, 0], 2);
            b.add("beam3", [18, 0, -1], along_z(true));
            for z in [-1, 1] { let g = b.add("sticky", [19, 0, z], O); b.wire(AUX, g, 1.0); }
            b
        }, drive: deliver },
        Answer { puzzle: 7, name: "land yacht", build: || {
            let mut b = chassis("Land Yacht", 16, u8::MAX);
            for x in [2, 8, 13] { free_axle(&mut b, x, 0, "wheel_l"); }
            b.add("receiver", [1, 1, 0], O);
            b.add("pillar", [8, 1, 0], O);
            for y in 0..3 { b.add("brick62", [8, 4 + y, -3], turned(IVec3::Z, IVec3::Y)); }
            b
        }, drive: |_, _| Pad::default() },
        Answer { puzzle: 7, name: "tumbleweed", build: || {
            let mut b = chassis("Tumbleweed", 14, u8::MAX);
            for x in [3, 11] { free_axle(&mut b, x, 0, "wheel_xl"); }
            b.add("receiver", [5, 1, 0], O);
            b
        }, drive: |_, _| Pad::default() },
        Answer { puzzle: 8, name: "wide car", build: || rover(14, &[2, 11], "wheel_lw", "motor_big", 6, &[], 2), drive: steady },
        Answer { puzzle: 8, name: "wide tank", build: || {
            let mut b = chassis("Wide Tank", 10, u8::MAX);
            for x in [2, 7] { for z in [-5, 1] { b.add("beam4", [x, 0, z + (z < 0) as i32], along_z(true)); } }
            for z in [-5, 5] { let t = b.add("tread10", [0, 0, z], O); b.wire(DRIVE, t, 1.0); b.wire(STEER, t, -(z.signum() as f32)); }
            b.add("receiver", [4, 1, 0], O);
            b.add("battery", [6, 1, 0], O);
            b
        }, drive: steady },
        Answer { puzzle: 9, name: "ceiling car", build: || {
            let mut b = under_the_ceiling();
            for x in [2, 11] { for side in [1, -1] {
                let m = b.add("motor", [x, 4, side * 2], along_z(side > 0));
                b.add("wheel_l", [x, 4, side * 3], along_z(side > 0));
                b.wire(DRIVE, m, side as f32);
                b.wire(STEER, m, -1.0);
            } }
            b
        }, drive: hang },
        Answer { puzzle: 9, name: "ceiling tank", build: || {
            let mut b = under_the_ceiling();
            for side in [1, -1] { for x in [4, 10] { for y in [4, 5] { b.add("beam1", [x, y, side], O); } } let t = b.add("tread10", [2, 5, side * 2], O); b.wire(DRIVE, t, -1.0); b.wire(STEER, t, side as f32); }
            b
        }, drive: hang },
        Answer { puzzle: 10, name: "magnet car", build: || {
            let mut b = rover(12, &[2, 9], "wheel_l", "motor", 5, &[], 1);
            for x in [4, 6] { let g = b.add("magnet_big", [x, -1, 0], turned(IVec3::NEG_Y, IVec3::X)); b.wire(AUX, g, 1.0); }
            b
        }, drive: cling },
        Answer { puzzle: 10, name: "rocket car", build: || {
            let mut b = rover(16, &[2, 13], "wheel_l", "motor", 9, &[], 1);
            let r = b.add("rocket", [6, 1, 0], O);
            b.wire(AUX, r, 1.0);
            b
        }, drive: cling },
        Answer { puzzle: 11, name: "sticky fingers", build: || {
            let mut b = rover(22, &[2, 11, 19], "wheel_lw", "motor", 1, &[0, 0, 0], 2);
            b.add("beam3", [22, 0, -1], along_z(true));
            for z in -1..2 { let g = b.add("sticky", [23, 0, z], O); b.wire(AUX2, g, -1.0); }
            for y in [1, 2] { b.add("beam1", [13, y, 0], O); }
            let s = b.add("servo_arm", [13, 3, 0], O);
            let c = b.add("cannon_big", [15, 3, 0], O);
            b.wire(AUX, s, 1.0);
            b.wire(AUX2, c, 1.0);
            b
        }, drive: burgle },
        Answer { puzzle: 11, name: "burglar", build: || {
            let mut b = rover(20, &[2, 10, 17], "wheel_l", "motor", 1, &[0, 0], 2);
            let g = b.add("magnet_big", [20, 0, 0], O);
            b.wire(AUX2, g, -1.0);
            b.add("beam1", [12, 1, 0], O);
            let s = b.add("servo_arm", [12, 2, 0], O);
            let c = b.add("cannon", [14, 2, 0], O);
            b.wire(AUX, s, 1.0);
            b.wire(AUX2, c, 1.0);
            b
        }, drive: burgle },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every puzzle is solved by two different machines that keep to its rule.
    #[test]
    fn every_puzzle_has_two_answers() {
        let answers = answers();
        let mut wrong = Vec::new();
        for (k, l) in all().iter().enumerate() {
            assert_eq!(number(FIRST + k).name, l.name);
            let mine: Vec<_> = answers.iter().filter(|a| a.puzzle == k).collect();
            assert!(mine.len() >= 2, "{} has {} answers", l.name, mine.len());
            let mut best = (usize::MAX, f32::MAX);
            for a in mine {
                let b = (a.build)();
                assert!(l.limit.refuses(&b).is_none(), "{}: {}", a.name, l.limit.refuses(&b).unwrap());
                let (lo, hi) = b.bounds().unwrap();
                assert!((hi - lo + 1).as_vec3().cmple(l.room).all(), "{} is too big", a.name);
                let out = attempt(l, &b, 70.0, |s| (a.drive)(s, 0));
                let Some(time) = out.time else { wrong.push(format!("{}: {} gets to {}", l.name, a.name, out.reach)); continue };
                best = (best.0.min(b.parts.len()), best.1.min(time));
            }
            if best.0 > l.par_parts || best.1 > l.par_time { wrong.push(format!("{}: {best:?} against {} and {}", l.name, l.par_parts, l.par_time)) }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// The rule or the obstacle is a real one: what crosses the story's gaps fails here.
    #[test]
    fn an_ordinary_car_solves_none() {
        let mut easy = Vec::new();
        for l in all() {
            for (i, b) in [rover(12, &[2, 9], "wheel_l", "motor", 5, &[], 1), rover(16, &[2, 13], "wheel_m", "motor", 7, &[0, 0], 1)].iter().enumerate() {
                if l.limit.refuses(b).is_none() && let Some(t) = attempt(l, b, 25.0, |s| steady(s, 0)).time { easy.push((l.name.clone(), i, t)) }
            }
        }
        assert!(easy.is_empty(), "no puzzles: {easy:?}");
    }
}
