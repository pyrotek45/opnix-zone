//! The horde machines in detail: perk dispensers, the reforge, the gun and mod benches, the
//! salvage crate, the generator, arc-grate fuse boxes and relay towers.
//!
//! Each is built from plain primitives (`piece`) round the dark collision box the map puts
//! there (`x` within 0.6, `z` within 0.42 of the centre, its front at `-z`), and only adds
//! looks: nothing here collides. A few cheap animations bring them to life - lamps that need
//! power, fans and flywheels that spin up, gauges that twitch, steam and sparks.

use super::*;
use oz_core::particles::{Blend, Emitter, preset};

/// When something is switched on.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Gate {
    Always,
    Power,
    /// A perk machine (Patch-Up runs without power).
    Perk(u8),
    /// The reforge is at work.
    Forging,
    /// The crate is open (rolling or offering).
    CrateOpen,
    /// An arc grate is live.
    Trap(usize),
}

impl Gate {
    fn open(self, h: &zombies::HordeState) -> bool {
        match self {
            Gate::Always => true,
            Gate::Power => h.power,
            Gate::Perk(kind) => h.power || kind == perk::PATCH_UP,
            Gate::Forging => h.power && h.forge_phase == forge_phase::WORKING,
            Gate::CrateOpen => matches!(h.crate_phase, crate_phase::ROLLING | crate_phase::OFFER),
            Gate::Trap(i) => h.trap(i).0,
        }
    }
}

/// A lit part: `on` while its gate is open (blinking `blink` times a second if non-zero, lit
/// for `duty` of each blink), else `off`.
#[derive(Component)]
pub(super) struct Lamp {
    on: Paint,
    off: Paint,
    gate: Gate,
    blink: f32,
    phase: f32,
    duty: f32,
}

/// Turns about `axis` (fans, flywheels, grinder wheels, dishes), spinning up and down with its gate.
#[derive(Component)]
pub(super) struct Spin {
    base: Quat,
    axis: Vec3,
    speed: f32,
    gate: Gate,
    rate: f32,
    angle: f32,
}

/// Rocks back and forth about `axis` (gauge needles).
#[derive(Component)]
pub(super) struct Swing {
    base: Quat,
    axis: Vec3,
    amp: f32,
    speed: f32,
    phase: f32,
}

/// Drifts up and down (the reforge press, floating emblems).
#[derive(Component)]
pub(super) struct Bob {
    base: Vec3,
    lift: f32,
    speed: f32,
}

/// The crate's lid, hinged at the back.
#[derive(Component, Default)]
pub(super) struct CrateLid(f32);

/// Throws a little particle effect every so often while its gate is open.
#[derive(Component)]
pub(super) struct Puff {
    kind: PuffKind,
    every: (f32, f32),
    wait: f32,
    gate: Gate,
    /// Direction in the part's own frame.
    dir: Vec3,
}

#[derive(Clone, Copy)]
pub(super) enum PuffKind {
    Steam,
    Smoke,
    Sparks,
    Zap,
    Motes,
}

const STEAM: Emitter = Emitter {
    count: (1, 2),
    speed: (0.3, 0.8),
    cone: 0.35,
    spread: 0.03,
    life: (0.9, 1.6),
    size: (0.12, 0.7),
    color: ([0.75, 0.75, 0.78, 0.22], [0.6, 0.6, 0.62, 0.0]),
    gravity: 0.5,
    drag: 1.0,
    bounce: false,
    blend: Blend::Plain,
    fade_in: 0.15,
};

const SMOKE: Emitter = Emitter { count: (1, 1), speed: (0.4, 0.9), cone: 0.3, spread: 0.02, life: (1.2, 2.0), size: (0.1, 0.6), color: ([0.12, 0.11, 0.1, 0.35], [0.08, 0.08, 0.08, 0.0]), ..STEAM };

/// A perk machine's colours: its lit body paint and its glow.
fn perk_look(kind: u8) -> (Paint, Paint) {
    match kind {
        0 => (Paint::Brick, Paint::Red),
        1 => (Paint::Leaf, Paint::Green),
        2 => (Paint::Mustard, Paint::Glow),
        3 => (Paint::Navy, Paint::Blue),
        4 => (Paint::Coral, Paint::Spark),
        5 => (Paint::Purple, Paint::Violet),
        _ => (Paint::Teal, Paint::Aether),
    }
}

/// Each perk's logo as a 3x3 block pattern (top row first, bit 2 on the left).
const LOGOS: [[u8; 3]; 7] = [
    [0b111, 0b111, 0b010], // Iron Hide: a shield
    [0b010, 0b111, 0b010], // Quickfix: a cross
    [0b011, 0b010, 0b110], // Hair Trigger: a bolt
    [0b101, 0b111, 0b010], // Patch-Up: a heart
    [0b110, 0b011, 0b110], // Fleetfoot: a chevron
    [0b111, 0b101, 0b111], // Spare Socket: a socket
    [0b101, 0b101, 0b111], // Scrap Magnet: a magnet
];

/// A glowing version of a paint (lit paints swapped for their nearest glow).
fn bright(paint: Paint) -> Paint {
    match paint {
        Paint::Gold | Paint::Mustard => Paint::Glow,
        Paint::Coral => Paint::Spark,
        Paint::Teal => Paint::Aether,
        other => other,
    }
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Builds one machine's parts under `root`.
pub(super) struct Kit<'a, 'w, 's> {
    pub c: &'a mut Commands<'w, 's>,
    pub art: &'a Art,
    pub root: Entity,
}

impl<'a, 'w, 's> Kit<'a, 'w, 's> {
    /// A new machine root (a match entity) at `at`, turned by `rot`.
    pub fn new(c: &'a mut Commands<'w, 's>, art: &'a Art, at: Vec3, rot: Quat) -> Self {
        let root = c.spawn((MatchEntity, Transform::from_translation(at).with_rotation(rot), Visibility::Inherited)).id();
        Kit { c, art, root }
    }

    /// A child group (to move or turn several parts together).
    pub fn group(&mut self, at: Vec3, rot: Quat) -> Kit<'_, 'w, 's> {
        let root = self.c.spawn((Transform::from_translation(at).with_rotation(rot), Visibility::Inherited, ChildOf(self.root))).id();
        Kit { c: self.c, art: self.art, root }
    }

    fn put(&mut self, shape: Shape, paint: Paint, at: Vec3, size: Vec3, rot: Quat) -> Entity {
        piece(self.c, self.art, self.root, shape, paint, at, size, rot)
    }

    pub fn cube(&mut self, paint: Paint, at: Vec3, size: Vec3) -> Entity {
        self.put(Shape::Cube, paint, at, size, Quat::IDENTITY)
    }

    pub fn cube_r(&mut self, paint: Paint, at: Vec3, size: Vec3, rot: Quat) -> Entity {
        self.put(Shape::Cube, paint, at, size, rot)
    }

    /// An upright cylinder, `dia` across and `len` tall.
    pub fn cyl(&mut self, paint: Paint, at: Vec3, dia: f32, len: f32) -> Entity {
        self.put(Shape::Cylinder, paint, at, v(dia, len, dia), Quat::IDENTITY)
    }

    /// A cylinder lying along X.
    pub fn cyl_x(&mut self, paint: Paint, at: Vec3, dia: f32, len: f32) -> Entity {
        self.put(Shape::Cylinder, paint, at, v(dia, len, dia), Quat::from_rotation_z(FRAC_PI_2))
    }

    /// A cylinder lying along Z (a dial or a knob on a front face).
    pub fn cyl_z(&mut self, paint: Paint, at: Vec3, dia: f32, len: f32) -> Entity {
        self.put(Shape::Cylinder, paint, at, v(dia, len, dia), Quat::from_rotation_x(FRAC_PI_2))
    }

    pub fn other(&mut self, shape: Shape, paint: Paint, at: Vec3, size: Vec3, rot: Quat) -> Entity {
        self.put(shape, paint, at, size, rot)
    }

    /// A round pipe or cable from `a` to `b`.
    pub fn pipe(&mut self, paint: Paint, a: Vec3, b: Vec3, dia: f32) -> Entity {
        let d = b - a;
        let rot = Quat::from_rotation_arc(Vec3::Y, d.normalize_or(Vec3::Y));
        self.put(Shape::Cylinder, paint, (a + b) * 0.5, v(dia, d.length(), dia), rot)
    }

    /// Hazard stripes: `n` alternating yellow and black blocks across a band centred `at`.
    pub fn stripes(&mut self, at: Vec3, width: f32, height: f32, n: usize) {
        let w = width / n as f32;
        for k in 0..n {
            let x = at.x - width * 0.5 + (k as f32 + 0.5) * w;
            self.cube(if k % 2 == 0 { Paint::Mustard } else { Paint::Dark }, v(x, at.y, at.z), v(w, height, 0.02));
        }
    }

    /// `n` vent slats stacked up a face, `w` wide, centred `at` (on a front face).
    pub fn slats(&mut self, at: Vec3, w: f32, n: usize, gap: f32) {
        for k in 0..n {
            self.cube(Paint::Dark, at + Vec3::Y * (k as f32 - (n as f32 - 1.0) * 0.5) * gap, v(w, gap * 0.45, 0.02));
        }
    }

    /// The same on a side face (running along Z).
    pub fn side_slats(&mut self, at: Vec3, d: f32, n: usize, gap: f32) {
        for k in 0..n {
            self.cube(Paint::Dark, at + Vec3::Y * (k as f32 - (n as f32 - 1.0) * 0.5) * gap, v(0.02, gap * 0.45, d));
        }
    }

    /// A lamp part.
    pub fn lamp(&mut self, shape: Shape, on: Paint, off: Paint, gate: Gate, at: Vec3, size: Vec3) -> Entity {
        let e = self.put(shape, off, at, size, Quat::IDENTITY);
        self.c.entity(e).insert(Lamp { on, off, gate, blink: 0.0, phase: 0.0, duty: 1.0 });
        e
    }

    /// A blinking lamp part.
    #[allow(clippy::too_many_arguments)]
    pub fn blinker(&mut self, on: Paint, off: Paint, gate: Gate, at: Vec3, size: Vec3, blink: f32, phase: f32, duty: f32) -> Entity {
        let e = self.put(Shape::Cube, off, at, size, Quat::IDENTITY);
        self.c.entity(e).insert(Lamp { on, off, gate, blink, phase, duty });
        e
    }

    /// A round gauge on a front face (facing -Z) with a twitching needle.
    pub fn gauge(&mut self, at: Vec3, dia: f32, phase: f32) {
        self.cyl_z(Paint::Iron, at, dia, 0.04);
        self.cyl_z(Paint::Bone, at - Vec3::Z * 0.022, dia * 0.8, 0.01);
        let base = Quat::from_rotation_z(0.6);
        let pivot = self.c.spawn((Transform::from_translation(at - Vec3::Z * 0.03).with_rotation(base), Visibility::Inherited, ChildOf(self.root), Swing { base, axis: Vec3::Z, amp: 0.25, speed: 2.3 + phase, phase })).id();
        piece(self.c, self.art, pivot, Shape::Cube, Paint::Red, v(0.0, dia * 0.18, 0.0), v(0.014, dia * 0.36, 0.006), Quat::IDENTITY);
    }

    pub fn spin(&mut self, e: Entity, base: Quat, axis: Vec3, speed: f32, gate: Gate) {
        self.c.entity(e).insert(Spin { base, axis, speed, gate, rate: 0.0, angle: 0.0 });
    }

    /// An empty marker point that puffs particles.
    pub fn puff(&mut self, at: Vec3, dir: Vec3, kind: PuffKind, every: (f32, f32), gate: Gate) {
        self.c.spawn((Transform::from_translation(at), Visibility::Inherited, ChildOf(self.root), Puff { kind, every, wait: every.0, gate, dir }));
    }
}

/// A perk machine: a colour-coded vending cabinet with a lit window of bottles, the perk's logo
/// in lit blocks, a control column, a dispensing tray and a marquee sign with chasing bulbs.
pub(super) fn perk_machine(k: &mut Kit, kind: u8) {
    let (body, lit) = perk_look(kind);
    let gate = Gate::Perk(kind);
    // Plinth, kick plate and the cabinet round the collision box.
    k.cube(Paint::Dark, v(0.0, 0.06, -0.02), v(1.36, 0.12, 0.96));
    k.cube(Paint::Iron, v(0.0, 0.17, -0.47), v(1.28, 0.1, 0.03));
    for sx in [-1.0, 1.0] {
        k.cube(body, v(sx * 0.635, 1.2, 0.0), v(0.07, 2.1, 0.9));
        k.lamp(Shape::Cube, lit, Paint::Dark, gate, v(sx * 0.675, 1.25, -0.3), v(0.015, 1.6, 0.05));
        k.side_slats(v(sx * 0.675, 0.55, 0.12), 0.45, 3, 0.1);
        // Chrome edge trim down the front corners.
        k.cube(Paint::Iron, v(sx * 0.62, 1.2, -0.47), v(0.05, 2.08, 0.05));
    }
    k.cube(Paint::Steel, v(0.0, 2.29, -0.01), v(1.38, 0.1, 0.96));
    k.cube(body, v(0.0, 1.2, -0.445), v(1.2, 2.1, 0.03));
    // The lit window, framed in chrome, with two shelves of bottles in front of it.
    k.lamp(Shape::Cube, lit, Paint::Screen, gate, v(-0.12, 1.6, -0.465), v(0.78, 0.8, 0.02));
    k.cube(Paint::Iron, v(-0.12, 2.02, -0.475), v(0.86, 0.05, 0.04));
    k.cube(Paint::Iron, v(-0.12, 1.18, -0.475), v(0.86, 0.05, 0.04));
    k.cube(Paint::Iron, v(-0.53, 1.6, -0.475), v(0.05, 0.88, 0.04));
    k.cube(Paint::Iron, v(0.29, 1.6, -0.475), v(0.05, 0.88, 0.04));
    for row in 0..2 {
        let y = 1.27 + row as f32 * 0.38;
        k.cube(Paint::Steel, v(-0.12, y, -0.49), v(0.74, 0.03, 0.06));
        for b in 0..3 {
            let x = -0.36 + b as f32 * 0.24;
            k.cyl(body, v(x, y + 0.13, -0.49), 0.1, 0.22);
            k.cyl(Paint::Steel, v(x, y + 0.27, -0.49), 0.05, 0.06);
        }
    }
    // The control column: a price screen, three buttons and a coin slot.
    k.cube(Paint::Dark, v(0.45, 1.6, -0.465), v(0.24, 0.8, 0.02));
    k.cube(Paint::Screen, v(0.45, 1.86, -0.478), v(0.18, 0.13, 0.01));
    k.blinker(lit, Paint::Screen, gate, v(0.45, 1.86, -0.485), v(0.13, 0.035, 0.005), 0.7, kind as f32 * 0.13, 0.75);
    for (b, paint) in [Paint::Red, Paint::Glow, Paint::Green].into_iter().enumerate() {
        k.blinker(paint, Paint::Dark, gate, v(0.45, 1.68 - b as f32 * 0.1, -0.485), v(0.1, 0.06, 0.03), 0.4 + b as f32 * 0.17, b as f32 * 0.3, 0.6);
    }
    k.cube(Paint::Iron, v(0.45, 1.32, -0.48), v(0.11, 0.13, 0.02));
    k.cube(Paint::Dark, v(0.45, 1.32, -0.492), v(0.02, 0.08, 0.01));
    // The logo: a 3x3 block pattern lit in the perk's glow, on a dark plaque.
    k.cube(Paint::Steel, v(0.0, 0.83, -0.465), v(0.56, 0.46, 0.02));
    k.cube(Paint::Dark, v(0.0, 0.83, -0.475), v(0.46, 0.38, 0.01));
    for (r, bits) in LOGOS[kind as usize % LOGOS.len()].iter().enumerate() {
        for c in 0..3 {
            if bits & (0b100 >> c) != 0 {
                k.lamp(Shape::Cube, lit, Paint::Steel, gate, v(-0.115 + c as f32 * 0.115, 0.945 - r as f32 * 0.115, -0.485), v(0.1, 0.1, 0.015));
            }
        }
    }
    // The tray a can drops into.
    k.cube(Paint::Dark, v(0.0, 0.4, -0.46), v(0.62, 0.22, 0.03));
    k.cube_r(Paint::Iron, v(0.0, 0.34, -0.49), v(0.56, 0.1, 0.02), Quat::from_rotation_x(0.35));
    // The marquee sign on top: a lightbox in a steel frame, dark lettering, chasing bulbs.
    k.lamp(Shape::Cube, lit, Paint::Dark, gate, v(0.0, 2.56, -0.1), v(1.2, 0.3, 0.32));
    k.cube(Paint::Steel, v(0.0, 2.73, -0.1), v(1.28, 0.05, 0.36));
    k.cube(Paint::Steel, v(0.0, 2.38, -0.1), v(1.28, 0.06, 0.36));
    for (i, h) in [0.16, 0.12, 0.16, 0.1].into_iter().enumerate() {
        k.cube(Paint::Dark, v(-0.36 + i as f32 * 0.24, 2.56, -0.265), v(0.14, h, 0.01));
    }
    for i in 0..5 {
        k.blinker(Paint::White, Paint::Dark, gate, v(-0.5 + i as f32 * 0.25, 2.38, -0.29), v(0.05, 0.05, 0.03), 1.6, i as f32 * 0.2, 0.5);
    }
    // The perk's emblem turning slowly over the sign.
    let emblem = [Shape::Shard, Shape::Cylinder, Shape::Cone, Shape::Cube, Shape::Cone, Shape::Cylinder, Shape::Shard][kind as usize % 7];
    let size = if emblem == Shape::Shard { Vec3::splat(0.13) } else { Vec3::splat(0.24) };
    let e = k.lamp(emblem, lit, Paint::Dark, gate, v(0.0, 2.95, -0.1), size);
    k.spin(e, Quat::IDENTITY, Vec3::Y, 1.2, gate);
    k.c.entity(e).insert(Bob { base: v(0.0, 2.95, -0.1), lift: 0.05, speed: 1.6 + kind as f32 * 0.1 });
    // A power cable from the side down to a floor plug.
    k.pipe(Paint::Dark, v(0.66, 0.45, 0.3), v(0.88, 0.04, 0.15), 0.05);
    k.cube(Paint::Steel, v(0.9, 0.05, 0.14), v(0.12, 0.1, 0.1));
}

/// The reforge: a furnace with a glowing mouth on a striped plinth, between two tesla towers of
/// copper coils, under a crossbeam with a hydraulic press. The core (`ForgeCore`) is the caller's.
pub(super) fn forge_machine(k: &mut Kit) {
    // Plinth.
    k.cube(Paint::Iron, v(0.0, 0.12, -0.05), v(1.76, 0.24, 1.0));
    k.cube(Paint::Dark, v(0.0, 0.25, -0.05), v(1.3, 0.02, 0.96));
    // The furnace housing round the mouth.
    k.cube(Paint::Steel, v(0.0, 1.45, -0.45), v(1.3, 0.3, 0.06));
    k.cube(Paint::Steel, v(0.0, 0.45, -0.45), v(1.3, 0.42, 0.06));
    for sx in [-1.0, 1.0] {
        k.cube(Paint::Steel, v(sx * 0.475, 0.95, -0.45), v(0.35, 0.6, 0.06));
        k.cube(Paint::Steel, v(sx * 0.66, 0.92, 0.0), v(0.08, 1.36, 0.88));
        k.side_slats(v(sx * 0.705, 0.9, -0.05), 0.55, 3, 0.14);
        k.cube(Paint::Copper, v(sx * 0.33, 0.99, -0.49), v(0.06, 0.66, 0.06));
        k.gauge(v(sx * 0.42, 0.45, -0.49), 0.2, 0.4 + sx * 0.3);
    }
    k.cube(Paint::Copper, v(0.0, 1.31, -0.49), v(0.72, 0.06, 0.06));
    k.cube(Paint::Copper, v(0.0, 0.67, -0.49), v(0.72, 0.06, 0.06));
    k.cube(Paint::Screen, v(0.0, 0.99, -0.43), v(0.58, 0.58, 0.02));
    for y in [0.74, 1.24] {
        k.lamp(Shape::Cube, Paint::Spark, Paint::Dark, Gate::Power, v(0.0, y, -0.47), v(0.56, 0.035, 0.03));
    }
    k.puff(v(0.0, 0.8, -0.55), v(0.0, 0.4, -1.0), PuffKind::Sparks, (0.25, 0.6), Gate::Forging);
    // The anvil the gun rests over.
    k.cube(Paint::Iron, v(0.0, 1.75, 0.0), v(1.3, 0.3, 0.95));
    k.cube(Paint::Dark, v(0.0, 1.91, 0.0), v(1.36, 0.04, 1.0));
    k.other(Shape::Cone, Paint::Iron, v(-0.82, 1.8, 0.0), v(0.26, 0.4, 0.26), Quat::from_rotation_z(FRAC_PI_2));
    // Tesla towers: an iron pillar, a glowing tube wound with copper rings, a sparking ball.
    for sx in [-1.0, 1.0] {
        let x = sx * 0.85;
        k.cube(Paint::Iron, v(x, 1.75, 0.08), v(0.3, 3.0, 0.5));
        k.cube(Paint::Mustard, v(x, 0.4, -0.175), v(0.32, 0.12, 0.02));
        k.cube(Paint::Dark, v(x, 1.15, -0.2), v(0.18, 0.5, 0.04));
        let tube = k.lamp(Shape::Cylinder, Paint::Violet, Paint::Screen, Gate::Power, v(x, 2.25, -0.3), v(0.1, 1.3, 0.1));
        k.c.entity(tube).insert(Lamp { on: Paint::Violet, off: Paint::Screen, gate: Gate::Power, blink: 3.0, phase: sx * 0.25, duty: 0.85 });
        for r in 0..4 {
            k.cyl(Paint::Copper, v(x, 1.8 + r as f32 * 0.26, -0.3), 0.26, 0.06);
        }
        k.lamp(Shape::Shard, Paint::Spark, Paint::Iron, Gate::Power, v(x, 2.98, -0.3), Vec3::splat(0.1));
        k.puff(v(x, 3.0, -0.3), Vec3::Y, PuffKind::Zap, (0.8, 3.0), Gate::Power);
        // A copper pipe up the back and a fat cable to the floor.
        k.pipe(Paint::Copper, v(sx * 0.45, 0.24, 0.34), v(sx * 0.45, 3.2, 0.34), 0.1);
        k.pipe(Paint::Dark, v(x + sx * 0.15, 2.5, 0.15), v(x + sx * 0.35, 0.0, -0.25), 0.08);
    }
    // The crossbeam: stripes, a violet strip light, beacons at each end, and a vent of steam.
    k.cube(Paint::Dark, v(0.0, 3.38, 0.0), v(2.1, 0.3, 0.7));
    k.stripes(v(0.0, 3.38, -0.36), 1.6, 0.16, 8);
    k.lamp(Shape::Cube, Paint::Violet, Paint::Dark, Gate::Power, v(0.0, 3.2, -0.3), v(1.3, 0.05, 0.06));
    for sx in [-1.0, 1.0] {
        k.blinker(Paint::Red, Paint::Dark, Gate::Always, v(sx * 0.98, 3.6, -0.1), v(0.12, 0.14, 0.12), 0.8, if sx < 0.0 { 0.0 } else { 0.5 }, 0.5);
        k.puff(v(sx * 0.45, 3.25, 0.34), Vec3::Y, PuffKind::Steam, (0.6, 1.8), Gate::Power);
    }
    // The press: a hydraulic ram that drifts on its stroke.
    k.cyl(Paint::Steel, v(0.0, 2.95, -0.05), 0.34, 0.6);
    k.cyl(Paint::Copper, v(0.0, 2.72, -0.05), 0.38, 0.06);
    let mut ram = k.group(Vec3::ZERO, Quat::IDENTITY);
    ram.cyl(Paint::Iron, v(0.0, 2.55, -0.05), 0.12, 0.4);
    ram.cube(Paint::Iron, v(0.0, 2.38, -0.05), v(0.7, 0.12, 0.5));
    ram.lamp(Shape::Cube, Paint::Violet, Paint::Dark, Gate::Power, v(0.0, 2.315, -0.05), v(0.5, 0.01, 0.3));
    let ram = ram.root;
    k.c.entity(ram).insert(Bob { base: Vec3::ZERO, lift: 0.06, speed: 0.9 });
}

/// The gun bench: a workbench with drawers, a pegboard of tools, a vice, a bench grinder that
/// throws sparks, a toolbox and a hanging strip light.
pub(super) fn gun_bench(k: &mut Kit) {
    k.cube(Paint::Wood, v(0.0, 1.04, -0.02), v(1.42, 0.08, 0.96));
    k.cube(Paint::Iron, v(0.0, 1.04, -0.505), v(1.44, 0.06, 0.02));
    for sx in [-1.0, 1.0] {
        k.cube(Paint::Iron, v(sx * 0.66, 0.5, -0.44), v(0.08, 1.0, 0.08));
        k.cube(Paint::Dark, v(sx * 0.66, 0.02, -0.44), v(0.14, 0.04, 0.14));
    }
    k.cube(Paint::Steel, v(0.0, 0.55, -0.44), v(1.2, 0.8, 0.03));
    k.cube(Paint::Iron, v(0.0, 0.12, -0.46), v(1.3, 0.06, 0.04));
    for d in 0..3 {
        let y = 0.3 + d as f32 * 0.25;
        k.cube(Paint::Iron, v(-0.3, y, -0.465), v(0.52, 0.21, 0.03));
        k.cube(Paint::Bone, v(-0.3, y + 0.04, -0.485), v(0.18, 0.03, 0.03));
    }
    k.stripes(v(0.3, 0.86, -0.46), 0.5, 0.1, 5);
    k.slats(v(0.3, 0.45, -0.46), 0.4, 3, 0.1);
    // The pegboard and its tools.
    k.cube(Paint::Planks, v(0.0, 1.85, 0.42), v(1.42, 1.5, 0.04));
    k.cube(Paint::Iron, v(0.0, 2.61, 0.42), v(1.46, 0.05, 0.06));
    for sx in [-1.0, 1.0] {
        k.cube(Paint::Iron, v(sx * 0.72, 1.85, 0.42), v(0.04, 1.52, 0.06));
    }
    // Wrench, hammer, saw, two screwdrivers, pliers.
    k.cube(Paint::Iron, v(-0.52, 1.75, 0.39), v(0.05, 0.4, 0.02));
    k.cube(Paint::Iron, v(-0.52, 1.98, 0.39), v(0.13, 0.08, 0.02));
    k.cube(Paint::Wood, v(-0.28, 1.7, 0.39), v(0.05, 0.42, 0.03));
    k.cube(Paint::Dark, v(-0.28, 1.93, 0.38), v(0.2, 0.08, 0.06));
    k.cube(Paint::Metal, v(0.06, 1.85, 0.395), v(0.42, 0.15, 0.01));
    k.cube(Paint::Brick, v(0.31, 1.85, 0.39), v(0.1, 0.15, 0.03));
    for (x, paint) in [(0.47, Paint::Coral), (0.56, Paint::Mustard)] {
        k.cube(paint, v(x, 1.66, 0.39), v(0.045, 0.13, 0.045));
        k.cube(Paint::Iron, v(x, 1.51, 0.39), v(0.015, 0.17, 0.015));
    }
    for s in [-1.0, 1.0] {
        k.cube_r(Paint::Iron, v(0.16, 2.25, 0.39), v(0.035, 0.32, 0.02), Quat::from_rotation_z(s * 0.18));
    }
    // A strip light hung from the pegboard.
    for sx in [-0.4, 0.4] {
        k.cube(Paint::Iron, v(sx, 2.6, 0.24), v(0.03, 0.03, 0.34));
    }
    k.cube(Paint::Steel, v(0.0, 2.55, 0.08), v(1.0, 0.08, 0.22));
    k.cube(Paint::Glow, v(0.0, 2.505, 0.08), v(0.86, 0.02, 0.12));
    // The vice on the front left corner.
    k.cube(Paint::Steel, v(-0.48, 1.13, -0.32), v(0.22, 0.1, 0.2));
    k.cube(Paint::Teal, v(-0.48, 1.25, -0.24), v(0.26, 0.15, 0.07));
    k.cube(Paint::Teal, v(-0.48, 1.25, -0.4), v(0.26, 0.15, 0.07));
    k.cyl_z(Paint::Iron, v(-0.48, 1.22, -0.5), 0.04, 0.2);
    k.cyl_x(Paint::Iron, v(-0.48, 1.22, -0.6), 0.03, 0.26);
    // The grinder at the back right, its wheels turning and throwing sparks now and then.
    k.cube(Paint::Dark, v(0.48, 1.12, 0.18), v(0.14, 0.08, 0.12));
    k.cyl_x(Paint::Teal, v(0.48, 1.24, 0.18), 0.17, 0.22);
    for x in [0.33, 0.63] {
        let tilt = Quat::from_rotation_z(FRAC_PI_2);
        let wheel = k.other(Shape::Cylinder, Paint::Rock, v(x, 1.24, 0.18), v(0.24, 0.04, 0.24), tilt);
        k.spin(wheel, tilt, Vec3::Y, 9.0, Gate::Always);
        k.cube(Paint::Iron, v(x, 1.24, 0.18), v(0.05, 0.05, 0.05));
    }
    k.puff(v(0.33, 1.15, 0.06), v(0.0, -0.3, -1.0), PuffKind::Sparks, (2.5, 6.0), Gate::Always);
    // A toolbox, a couple of loose nuts and the carbine (the caller's).
    k.cube(Paint::Coral, v(-0.12, 1.16, 0.26), v(0.38, 0.16, 0.18));
    k.cube(Paint::Iron, v(-0.12, 1.27, 0.26), v(0.22, 0.03, 0.03));
    k.cyl(Paint::Iron, v(-0.25, 1.09, -0.36), 0.05, 0.03);
    k.cyl(Paint::Iron, v(-0.18, 1.09, -0.42), 0.04, 0.03);
}

/// The mod bench: a tinkerer's station - a rack of glowing mod cells, a CRT terminal, a
/// circuit board, a soldering iron and a magnifier lamp, cables everywhere.
pub(super) fn mod_bench(k: &mut Kit) {
    k.cube(Paint::Slate, v(0.0, 1.04, -0.02), v(1.42, 0.08, 0.96));
    k.lamp(Shape::Cube, Paint::Aether, Paint::Dark, Gate::Power, v(0.0, 1.0, -0.505), v(1.44, 0.025, 0.02));
    for sx in [-1.0, 1.0] {
        k.cube(Paint::Iron, v(sx * 0.66, 0.5, -0.44), v(0.08, 1.0, 0.08));
    }
    k.cube(Paint::Steel, v(0.0, 0.55, -0.44), v(1.2, 0.8, 0.03));
    for sx in [-0.29, 0.29] {
        k.cube(Paint::Iron, v(sx, 0.55, -0.46), v(0.52, 0.66, 0.02));
        k.cube(Paint::Bone, v(sx * 0.2, 0.62, -0.475), v(0.03, 0.16, 0.03));
    }
    k.stripes(v(0.29, 0.75, -0.475), 0.4, 0.07, 5);
    k.cube(Paint::Mustard, v(-0.29, 0.75, -0.475), v(0.16, 0.12, 0.01));
    // The rack of mod cells: three shelves, each cell a glowing tube with a steel cap.
    k.cube(Paint::Iron, v(0.0, 1.95, 0.35), v(1.3, 1.6, 0.2));
    k.cube(Paint::Dark, v(0.0, 1.95, 0.245), v(1.2, 1.5, 0.01));
    for (i, kind) in oz_sim::zombies::HORDE_MODS.iter().enumerate() {
        let (x, y) = (-0.42 + (i % 3) as f32 * 0.42, 1.38 + (i / 3) as f32 * 0.45);
        if i % 3 == 0 {
            k.cube(Paint::Steel, v(0.0, y - 0.17, 0.2), v(1.22, 0.04, 0.12));
        }
        let paint = bright(kind.paint());
        k.lamp(Shape::Cylinder, paint, Paint::Screen, Gate::Always, v(x, y, 0.2), v(0.13, 0.28, 0.13));
        k.cyl(Paint::Steel, v(x, y + 0.16, 0.2), 0.16, 0.05);
    }
    k.lamp(Shape::Cube, Paint::Violet, Paint::Dark, Gate::Always, v(0.0, 2.85, 0.3), v(1.0, 0.14, 0.25));
    k.cube(Paint::Iron, v(0.0, 2.95, 0.3), v(1.1, 0.05, 0.3));
    // An antenna on the rack with a blinking tip.
    k.cyl(Paint::Iron, v(0.55, 3.2, 0.35), 0.025, 0.5);
    k.blinker(Paint::Red, Paint::Dark, Gate::Always, v(0.55, 3.46, 0.35), Vec3::splat(0.06), 1.1, 0.0, 0.4);
    // The CRT terminal.
    k.cube(Paint::Cream, v(-0.43, 1.32, -0.02), v(0.42, 0.34, 0.38));
    k.cube(Paint::Cream, v(-0.43, 1.12, -0.02), v(0.2, 0.06, 0.2));
    k.cube(Paint::Screen, v(-0.43, 1.33, -0.215), v(0.33, 0.25, 0.01));
    for (r, w) in [0.22, 0.14, 0.18].into_iter().enumerate() {
        k.blinker(Paint::Green, Paint::Screen, Gate::Always, v(-0.47 + (0.22 - w) * 0.5, 1.4 - r as f32 * 0.06, -0.222), v(w, 0.025, 0.005), 0.5, r as f32 * 0.31, 0.8);
    }
    // A circuit board with chips, and a spool of wire.
    k.cube(Paint::Leaf, v(0.08, 1.09, -0.26), v(0.38, 0.015, 0.26));
    for (x, z) in [(-0.02, -0.3), (0.12, -0.2), (0.18, -0.33)] {
        k.cube(Paint::Dark, v(x, 1.105, z), v(0.08, 0.02, 0.06));
    }
    k.blinker(Paint::Red, Paint::Dark, Gate::Always, v(0.22, 1.105, -0.18), Vec3::splat(0.025), 2.0, 0.0, 0.3);
    k.cyl_x(Paint::Copper, v(-0.1, 1.15, 0.15), 0.14, 0.12);
    // The soldering iron in its stand, a wisp of smoke from the tip.
    k.cube(Paint::Iron, v(0.42, 1.1, -0.32), v(0.12, 0.04, 0.1));
    k.pipe(Paint::Dark, v(0.48, 1.12, -0.36), v(0.38, 1.24, -0.3), 0.035);
    k.pipe(Paint::Iron, v(0.38, 1.24, -0.3), v(0.33, 1.3, -0.27), 0.012);
    k.puff(v(0.33, 1.3, -0.27), Vec3::Y, PuffKind::Steam, (1.2, 2.4), Gate::Always);
    // The magnifier lamp on its arm, a glowing ring.
    k.pipe(Paint::Iron, v(0.6, 1.08, 0.1), v(0.62, 1.55, 0.05), 0.03);
    k.pipe(Paint::Iron, v(0.62, 1.55, 0.05), v(0.42, 1.62, -0.15), 0.03);
    k.other(Shape::Cylinder, Paint::Steel, v(0.38, 1.56, -0.2), v(0.24, 0.04, 0.24), Quat::from_rotation_x(0.35));
    k.lamp(Shape::Cylinder, Paint::Aether, Paint::Screen, Gate::Always, v(0.38, 1.548, -0.204), v(0.19, 0.04, 0.19));
    // Cables from the rack down to the desk and the floor.
    k.pipe(Paint::Dark, v(-0.6, 1.3, 0.25), v(-0.48, 1.08, 0.05), 0.04);
    k.pipe(Paint::Dark, v(0.62, 1.25, 0.28), v(0.78, 0.02, 0.1), 0.05);
}

/// The salvage crate: a heavy, banded chest on skids, its lid hinged at the back (it opens
/// while rolling), glowing inside, with a padlock and stencils.
pub(super) fn crate_chest(k: &mut Kit) {
    for sx in [-1.0, 1.0] {
        k.cube(Paint::Dark, v(sx * 0.55, 0.05, 0.0), v(0.16, 0.1, 0.86));
        k.cube(Paint::Iron, v(sx * 0.82, 0.6, 0.0), v(0.04, 0.06, 0.38));
        k.cube(Paint::Steel, v(sx * 0.77, 0.6, 0.0), v(0.04, 0.16, 0.5));
    }
    k.cube(Paint::Wood, v(0.0, 0.5, 0.0), v(1.5, 0.8, 0.8));
    for y in [0.37, 0.63] {
        k.cube(Paint::Dark, v(0.0, y, -0.402), v(1.4, 0.015, 0.01));
    }
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        k.cube(Paint::Iron, v(sx * 0.735, 0.5, sz * 0.385), v(0.08, 0.82, 0.08));
    }
    for x in [-0.42, 0.42] {
        k.cube(Paint::Steel, v(x, 0.5, -0.41), v(0.13, 0.82, 0.02));
        k.cube(Paint::Steel, v(x, 0.5, 0.41), v(0.13, 0.82, 0.02));
        for y in [0.2, 0.5, 0.8] {
            k.cube(Paint::Iron, v(x, y, -0.425), v(0.04, 0.04, 0.02));
        }
    }
    k.stripes(v(0.0, 0.18, -0.405), 0.68, 0.1, 7);
    k.cube(Paint::Dark, v(0.0, 0.47, -0.41), v(0.36, 0.3, 0.02));
    k.other(Shape::Shard, Paint::Glow, v(0.0, 0.47, -0.42), v(0.11, 0.11, 0.02), Quat::IDENTITY);
    k.cube(Paint::Iron, v(0.0, 0.8, -0.42), v(0.18, 0.16, 0.04));
    k.cube(Paint::Gold, v(0.0, 0.7, -0.44), v(0.12, 0.12, 0.05));
    k.cube(Paint::Mustard, v(-0.6, 0.72, -0.405), v(0.14, 0.1, 0.01));
    k.cube(Paint::Mustard, v(0.6, 0.72, -0.405), v(0.14, 0.1, 0.01));
    // The glow inside, seen when the lid lifts.
    k.cube(Paint::Glow, v(0.0, 0.905, 0.0), v(1.4, 0.02, 0.7));
    k.puff(v(0.0, 0.95, 0.0), Vec3::Y, PuffKind::Motes, (0.08, 0.2), Gate::CrateOpen);
    // The lid, hinged along the back edge.
    let mut lid = k.group(v(0.0, 0.9, 0.42), Quat::IDENTITY);
    lid.cube(Paint::Wood, v(0.0, 0.09, -0.42), v(1.56, 0.16, 0.86));
    lid.cube(Paint::Iron, v(0.0, 0.01, -0.42), v(1.58, 0.03, 0.88));
    for x in [-0.42, 0.42] {
        lid.cube(Paint::Steel, v(x, 0.1, -0.42), v(0.14, 0.18, 0.88));
    }
    for sx in [-1.0, 1.0] {
        lid.cube(Paint::Iron, v(sx * 0.74, 0.1, -0.83), v(0.1, 0.2, 0.08));
    }
    lid.cube(Paint::Glow, v(0.0, 0.1, -0.865), v(0.3, 0.04, 0.01));
    let lid = lid.root;
    k.c.entity(lid).insert(CrateLid::default());
    // Its beam of light, for finding it across the map.
    k.cyl(Paint::Aether, v(0.0, 6.0, 0.0), 0.12, 10.0);
}

/// The generator: an engine block with cooling fins and a fuel tank on a striped skid, a big
/// flywheel on a belt, an exhaust stack, and the switch box on the wall. The lever is the caller's.
pub(super) fn generator(k: &mut Kit, lever_at: Vec3) {
    k.cube(Paint::Dark, v(0.1, 0.06, -0.38), v(2.1, 0.12, 0.82));
    k.stripes(v(0.1, 0.06, -0.795), 2.0, 0.08, 11);
    // Engine, fins, head, tank.
    k.cube(Paint::Iron, v(-0.35, 0.5, -0.35), v(0.85, 0.76, 0.6));
    for f in 0..4 {
        k.cube(Paint::Steel, v(-0.35, 0.3 + f as f32 * 0.15, -0.66), v(0.8, 0.05, 0.04));
    }
    k.cube(Paint::Steel, v(-0.35, 0.95, -0.35), v(0.7, 0.14, 0.45));
    k.cyl_x(Paint::Rust, v(-0.35, 1.18, -0.35), 0.32, 0.72);
    for x in [-0.6, -0.1] {
        k.cyl_x(Paint::Dark, v(x, 1.18, -0.35), 0.34, 0.05);
    }
    k.cyl(Paint::Iron, v(-0.08, 1.36, -0.35), 0.08, 0.06);
    // The flywheel facing out, driven off the engine by a shaft; it spins up with the power.
    k.cyl_x(Paint::Steel, v(0.32, 0.6, -0.35), 0.12, 0.5);
    k.cube(Paint::Steel, v(0.6, 0.34, -0.3), v(0.16, 0.48, 0.1));
    k.cyl_z(Paint::Iron, v(0.6, 0.6, -0.38), 0.2, 0.2);
    let base = Quat::from_rotation_x(FRAC_PI_2);
    let mut wheel = k.group(v(0.6, 0.6, -0.55), Quat::IDENTITY);
    wheel.other(Shape::Cylinder, Paint::Dark, Vec3::ZERO, v(0.92, 0.1, 0.92), base);
    wheel.other(Shape::Cylinder, Paint::Iron, v(0.0, 0.0, -0.005), v(0.72, 0.1, 0.72), base);
    wheel.other(Shape::Cylinder, Paint::Steel, v(0.0, 0.0, -0.03), v(0.22, 0.12, 0.22), base);
    for s in 0..3 {
        wheel.cube_r(Paint::Dark, v(0.0, 0.0, -0.06), v(0.07, 0.72, 0.03), Quat::from_rotation_z(s as f32 * PI / 3.0));
    }
    wheel.cube(Paint::Mustard, v(0.0, 0.4, -0.06), v(0.1, 0.07, 0.03));
    wheel.cube(Paint::Red, v(0.0, 0.0, -0.1), Vec3::splat(0.06));
    let wheel = wheel.root;
    k.spin(wheel, Quat::IDENTITY, Vec3::Z, 5.0, Gate::Power);
    // The exhaust: a stack with a muffler and a rain cap, smoking while it runs.
    k.pipe(Paint::Copper, v(-0.6, 1.0, -0.22), v(-0.6, 2.7, -0.1), 0.1);
    k.cyl(Paint::Iron, v(-0.6, 1.75, -0.17), 0.18, 0.5);
    k.cyl(Paint::Dark, v(-0.6, 2.74, -0.1), 0.2, 0.04);
    k.puff(v(-0.6, 2.75, -0.1), Vec3::Y, PuffKind::Smoke, (0.25, 0.5), Gate::Power);
    // The switch box: a status lamp, a gauge, the lever's slot, a warning plate, conduits.
    let c = lever_at;
    k.cube(Paint::Steel, v(c.x, c.y, 0.0), v(0.8, 1.0, 0.25));
    k.cube(Paint::Dark, v(c.x, c.y, -0.13), v(0.68, 0.88, 0.02));
    k.cube(Paint::Gold, v(c.x, c.y, -0.145), v(0.12, 0.62, 0.02));
    k.lamp(Shape::Cube, Paint::Green, Paint::Red, Gate::Power, v(c.x, c.y + 0.58, -0.02), v(0.16, 0.14, 0.16));
    k.cube(Paint::Iron, v(c.x, c.y + 0.5, 0.0), v(0.22, 0.04, 0.22));
    k.gauge(v(c.x + 0.24, c.y + 0.3, -0.15), 0.16, 0.2);
    k.gauge(v(c.x - 0.24, c.y + 0.3, -0.15), 0.16, 0.9);
    k.cube(Paint::Mustard, v(c.x, c.y - 0.34, -0.15), v(0.36, 0.12, 0.02));
    k.cube_r(Paint::Dark, v(c.x, c.y - 0.34, -0.162), v(0.03, 0.1, 0.01), Quat::from_rotation_z(0.5));
    k.pipe(Paint::Dark, v(c.x - 0.2, c.y - 0.5, -0.05), v(-0.1, 0.98, -0.3), 0.06);
    k.pipe(Paint::Dark, v(c.x + 0.25, c.y + 0.5, 0.0), v(c.x + 0.25, c.y + 2.0, 0.0), 0.08);
}

/// An arc grate's switch: a fuse box with a hinged door frame, ceramic fuses, a knife switch,
/// a lightning-bolt sign, conduits up and down. The status lamp is the caller's.
pub(super) fn fuse_box(k: &mut Kit, trap: usize) {
    k.cube(Paint::Steel, v(0.0, 1.38, 0.05), v(0.88, 1.2, 0.04));
    for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        k.cube(Paint::Iron, v(sx * 0.4, 1.38 + sy * 0.55, 0.02), v(0.04, 0.04, 0.03));
    }
    k.cube(Paint::Dark, v(0.0, 1.35, 0.0), v(0.7, 0.9, 0.22));
    k.cube(Paint::Iron, v(0.0, 1.79, -0.12), v(0.72, 0.04, 0.04));
    k.cube(Paint::Iron, v(0.0, 0.91, -0.12), v(0.72, 0.04, 0.04));
    k.cube(Paint::Iron, v(-0.34, 1.35, -0.12), v(0.04, 0.9, 0.04));
    k.cube(Paint::Iron, v(0.34, 1.35, -0.12), v(0.04, 0.9, 0.04));
    for y in [1.12, 1.6] {
        k.cyl(Paint::Iron, v(-0.37, y, -0.12), 0.05, 0.12);
    }
    k.stripes(v(0.0, 1.71, -0.12), 0.6, 0.08, 7);
    // The lightning bolt.
    k.cube_r(Paint::Gold, v(-0.03, 1.57, -0.125), v(0.05, 0.13, 0.02), Quat::from_rotation_z(-0.5));
    k.cube_r(Paint::Gold, v(0.0, 1.5, -0.125), v(0.12, 0.04, 0.02), Quat::IDENTITY);
    k.cube_r(Paint::Gold, v(0.03, 1.43, -0.125), v(0.05, 0.13, 0.02), Quat::from_rotation_z(-0.5));
    // Three fuses in their clips.
    for f in 0..3 {
        let x = -0.2 + f as f32 * 0.14;
        k.cyl(Paint::Bone, v(x, 1.27, -0.14), 0.06, 0.18);
        k.cyl(Paint::Copper, v(x, 1.27, -0.14), 0.07, 0.05);
        k.lamp(Shape::Cube, Paint::Aether, Paint::Dark, Gate::Trap(trap), v(x, 1.39, -0.14), v(0.04, 0.03, 0.03));
    }
    // The knife switch.
    k.cube(Paint::Iron, v(0.22, 1.27, -0.12), v(0.08, 0.2, 0.03));
    k.cube_r(Paint::Iron, v(0.22, 1.36, -0.17), v(0.03, 0.22, 0.03), Quat::from_rotation_x(-0.5));
    k.cube(Paint::Brick, v(0.22, 1.45, -0.23), v(0.1, 0.05, 0.05));
    k.puff(v(-0.06, 1.3, -0.17), v(0.0, 0.2, -1.0), PuffKind::Zap, (0.15, 0.5), Gate::Trap(trap));
    // A warning plate and the conduits.
    k.cube(Paint::Mustard, v(0.0, 0.72, 0.06), v(0.36, 0.2, 0.02));
    k.cube(Paint::Dark, v(0.0, 0.72, 0.048), v(0.24, 0.035, 0.01));
    k.pipe(Paint::Dark, v(0.2, 1.8, 0.0), v(0.2, 3.3, 0.0), 0.07);
    k.pipe(Paint::Dark, v(-0.22, 0.9, 0.0), v(-0.22, 0.12, 0.0), 0.07);
    k.cube(Paint::Steel, v(-0.22, 0.08, -0.04), v(0.22, 0.16, 0.16));
}

/// A relay beacon: a transmitter cabinet with a screen and meters under a lattice antenna
/// tower, with a turning dish, insulated crossarms and a whip on top. The top lamp is the caller's
/// (at the returned height).
pub(super) fn relay_tower(k: &mut Kit) -> Vec3 {
    k.cube(Paint::Dark, v(0.0, 0.05, -0.02), v(1.32, 0.1, 0.96));
    k.stripes(v(0.0, 0.05, -0.505), 1.28, 0.06, 9);
    for sx in [-1.0, 1.0] {
        k.cube(Paint::Steel, v(sx * 0.635, 0.65, 0.0), v(0.07, 1.1, 0.9));
        k.side_slats(v(sx * 0.675, 0.7, 0.0), 0.5, 4, 0.12);
    }
    k.cube(Paint::Iron, v(0.0, 1.24, 0.0), v(1.32, 0.08, 0.94));
    k.cube(Paint::Steel, v(0.0, 0.65, -0.445), v(1.2, 1.1, 0.03));
    // Screen with a trace, two meters, a row of lamps, vents.
    k.cube(Paint::Iron, v(-0.22, 0.9, -0.46), v(0.5, 0.34, 0.02));
    k.cube(Paint::Screen, v(-0.22, 0.9, -0.47), v(0.42, 0.26, 0.01));
    for (i, (y, w)) in [(0.95, 0.3), (0.88, 0.2), (0.83, 0.26)].into_iter().enumerate() {
        k.blinker(Paint::Aether, Paint::Screen, Gate::Always, v(-0.22, y, -0.477), v(w, 0.02, 0.005), 0.8, i as f32 * 0.27, 0.7);
    }
    k.gauge(v(0.3, 0.95, -0.46), 0.17, 0.5);
    k.gauge(v(0.3, 0.7, -0.46), 0.17, 1.3);
    for (i, paint) in [Paint::Red, Paint::Glow, Paint::Green].into_iter().enumerate() {
        k.blinker(paint, Paint::Dark, Gate::Always, v(-0.36 + i as f32 * 0.14, 0.62, -0.465), v(0.07, 0.05, 0.03), 0.9 + i as f32 * 0.4, i as f32 * 0.2, 0.5);
    }
    k.slats(v(0.0, 0.3, -0.465), 1.0, 3, 0.09);
    k.lamp(Shape::Cube, Paint::Aether, Paint::Dark, Gate::Power, v(0.0, 1.16, -0.47), v(1.1, 0.04, 0.02));
    // The lattice tower: three legs leaning in, cross braces between them.
    let legs = [v(-0.25, 1.28, 0.28), v(0.25, 1.28, 0.28), v(0.0, 1.28, -0.12)];
    let top = v(0.0, 3.0, 0.15);
    let at = |leg: Vec3, f: f32| leg.lerp(top, f);
    for leg in legs {
        k.pipe(Paint::Iron, leg, at(leg, 0.95), 0.055);
    }
    for (a, b) in [(0, 1), (1, 2), (2, 0)] {
        k.pipe(Paint::Iron, at(legs[a], 0.0), at(legs[b], 0.45), 0.035);
        k.pipe(Paint::Iron, at(legs[b], 0.45), at(legs[a], 0.8), 0.035);
    }
    // A crossarm with insulators.
    k.cube(Paint::Iron, v(0.0, 2.6, 0.15), v(0.7, 0.04, 0.04));
    for sx in [-1.0, 1.0] {
        k.cyl(Paint::Bone, v(sx * 0.32, 2.66, 0.15), 0.06, 0.1);
    }
    // The dish, turning slowly while there's power.
    let mut dish = k.group(v(0.0, 2.05, 0.1), Quat::IDENTITY);
    dish.cube(Paint::Iron, v(0.0, 0.0, -0.08), v(0.05, 0.05, 0.16));
    dish.other(Shape::Cylinder, Paint::Bone, v(0.0, 0.0, -0.2), v(0.5, 0.05, 0.5), Quat::from_rotation_x(FRAC_PI_2));
    dish.other(Shape::Cone, Paint::Iron, v(0.0, 0.0, -0.32), v(0.32, 0.16, 0.32), Quat::from_rotation_x(-FRAC_PI_2));
    dish.pipe(Paint::Iron, v(0.0, 0.0, -0.22), v(0.0, 0.0, -0.45), 0.02);
    dish.cube(Paint::Dark, v(0.0, 0.0, -0.46), Vec3::splat(0.05));
    let dish = dish.root;
    k.spin(dish, Quat::IDENTITY, Vec3::Y, 0.8, Gate::Power);
    // The whip on top, and a cable down the back.
    k.cyl(Paint::Iron, v(0.0, 3.35, 0.15), 0.02, 0.5);
    k.pipe(Paint::Dark, v(0.25, 1.28, 0.32), v(0.75, 0.02, 0.35), 0.05);
    top + Vec3::Y * 0.05
}

/// Lamps, spinning parts, gauges, the press, the crate lid, and the puffs of steam and sparks.
#[allow(clippy::type_complexity)]
pub(super) fn animate_machines(
    time: Res<Time>,
    state: Res<MatchState>,
    art: Res<Art>,
    mut lamps: Query<(&Lamp, &mut MeshMaterial3d<StandardMaterial>)>,
    mut moving: Query<(&mut Transform, Option<&mut Spin>, Option<&Swing>, Option<&Bob>, Option<&mut CrateLid>), Or<(With<Spin>, With<Swing>, With<Bob>, With<CrateLid>)>>,
    mut puffs: Query<(&mut Puff, &GlobalTransform)>,
    camera: Query<&GlobalTransform, With<WorldCamera>>,
    sparks: Option<ResMut<crate::particles::Sparks>>,
) {
    let h = &state.horde;
    let t = time.elapsed_secs();
    let dt = time.delta_secs();
    for (lamp, mut material) in &mut lamps {
        let lit = lamp.gate.open(h) && (lamp.blink <= 0.0 || (t * lamp.blink + lamp.phase).fract() < lamp.duty);
        let want = art.paint(if lit { lamp.on } else { lamp.off });
        if material.0 != want {
            material.0 = want;
        }
    }
    for (mut transform, spin, swing, bob, lid) in &mut moving {
        if let Some(mut spin) = spin {
            let target = if spin.gate.open(h) { spin.speed } else { 0.0 };
            spin.rate += (target - spin.rate) * (dt * 0.8).min(1.0);
            spin.angle = (spin.angle + spin.rate * dt) % TAU;
            transform.rotation = spin.base * Quat::from_axis_angle(spin.axis, spin.angle);
        }
        if let Some(swing) = swing {
            let jitter = (t * swing.speed + swing.phase).sin() + 0.4 * (t * swing.speed * 3.7 + swing.phase * 2.0).sin();
            transform.rotation = swing.base * Quat::from_axis_angle(swing.axis, swing.amp * jitter);
        }
        if let Some(bob) = bob {
            transform.translation = bob.base + Vec3::Y * bob.lift * (t * bob.speed).sin();
        }
        if let Some(mut lid) = lid {
            let target = if Gate::CrateOpen.open(h) { 1.25 } else { 0.0 };
            lid.0 += (target - lid.0) * (dt * 4.0).min(1.0);
            transform.rotation = Quat::from_rotation_x(lid.0);
        }
    }
    let Some(mut sparks) = sparks else { return };
    let eye = camera.single().map_or(Vec3::ZERO, |c| c.translation());
    for (mut puff, at) in &mut puffs {
        puff.wait -= dt;
        if puff.wait > 0.0 {
            continue;
        }
        let gap = (t * 12.9898 + at.translation().x * 78.233).sin().abs();
        puff.wait = puff.every.0 + (puff.every.1 - puff.every.0) * gap;
        let pos = at.translation();
        if !puff.gate.open(h) || pos.distance(eye) > 30.0 {
            continue;
        }
        let dir = at.affine().transform_vector3(puff.dir).normalize_or(Vec3::Y);
        let floor = Some(pos.y - 1.5);
        match puff.kind {
            PuffKind::Steam => sparks.0.burst(&STEAM, pos, dir, 1.0, None),
            PuffKind::Smoke => sparks.0.burst(&SMOKE, pos, dir, 1.0, None),
            PuffKind::Sparks => sparks.0.burst(&preset::SPARKS, pos, dir, 0.35, floor),
            PuffKind::Zap => sparks.0.burst(&preset::ZAP, pos, dir, 0.35, None),
            PuffKind::Motes => sparks.0.burst(&Emitter { count: (1, 2), speed: (0.3, 1.2), cone: 0.5, gravity: 0.6, bounce: false, ..preset::EMBERS }, pos, dir, 0.3, None),
        }
    }
}
