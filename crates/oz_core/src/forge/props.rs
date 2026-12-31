//! The prop catalogue: everything that can be placed in Forge, made from primitives.
//!
//! One line of [`all`] is one prop. A prop's place in the list is what travels over the
//! network and may change between versions; saved maps use its `id`, which must not.
//! Models stand on y = 0, point toward -Z and are drawn exactly where they collide.

use super::{Category as C, Fixture, Lamp, Prop, Role, Slope};
use crate::{
    collide::Aabb,
    lighting::Flicker,
    model::{Anim, BlockModel, Paint as P},
    worldgen::{ClutterKind, battlefield::VehicleKind},
};
use glam::{Vec2, Vec3};
use std::{collections::HashMap, f32::consts::TAU, sync::OnceLock};

/// Every prop there is, in menu order.
pub fn catalogue() -> &'static [Prop] {
    static ALL: OnceLock<Vec<Prop>> = OnceLock::new();
    ALL.get_or_init(all)
}

/// The place of the prop called `id` in [`catalogue`].
pub fn prop(id: &str) -> Option<u16> {
    static INDEX: OnceLock<HashMap<&'static str, u16>> = OnceLock::new();
    INDEX.get_or_init(|| catalogue().iter().enumerate().map(|(i, p)| (p.id, i as u16)).collect()).get(id).copied()
}

type V = [f32; 3];

/// A prop being put together.
struct Make(Prop);

fn make(id: &'static str, name: &'static str, category: C, cost: u8, main: P) -> Make {
    Make(Prop { id, name, category, cost, role: Role::Scenery, model: BlockModel::new(), boxes: Vec::new(), slopes: Vec::new(), lamps: Vec::new(), fixtures: Vec::new(), main, square: false })
}

impl Make {
    /// A solid box: seen and bumped into. `at` is its middle.
    fn solid(self, paint: P, at: V, size: V) -> Self {
        self.cube(paint, at, size).hit(paint, at, size)
    }

    /// A box that is only seen.
    fn cube(self, paint: P, at: V, size: V) -> Self {
        self.draw(|m| m.cube(paint, at, size))
    }

    /// A box that is only bumped into, under something drawn another way.
    fn hit(mut self, paint: P, at: V, size: V) -> Self {
        self.0.boxes.push((Aabb::new(at.into(), Vec3::from(size) * 0.5), paint));
        self
    }

    fn draw(mut self, f: impl FnOnce(BlockModel) -> BlockModel) -> Self {
        self.0.model = f(self.0.model);
        self
    }

    fn drum(self, paint: P, at: V, size: V) -> Self {
        let w = 0.86;
        self.draw(|m| m.cylinder(paint, at, size)).hit(paint, at, [size[0] * w, size[1], size[2] * w])
    }

    fn ball(self, paint: P, at: V, size: V) -> Self {
        self.draw(|m| m.shard(paint, at, size))
    }

    fn bar(self, paint: P, from: V, to: V, thick: f32) -> Self {
        self.draw(|m| m.segment(paint, from, to, thick))
    }

    fn cone(self, paint: P, at: V, size: V) -> Self {
        self.draw(|m| m.cone(paint, at, size))
    }

    /// A walkable slope across `width`, starting at `z0` (low) and rising toward -Z over
    /// `run` metres. Drawn as one wedge.
    fn ramp(mut self, paint: P, x: f32, z0: f32, width: f32, run: f32, low: f32, high: f32) -> Self {
        self.0.square = true;
        let (l, r) = (x - width * 0.5, x + width * 0.5);
        let z1 = z0 - run;
        self.0.slopes.push(Slope { min: Vec2::new(l, z1), max: Vec2::new(r, z0), low, high, up: 0 });
        self.draw(|m| m.hull_points(paint, &[[l, 0.0, z0], [r, 0.0, z0], [l, low + 0.01, z0], [r, low + 0.01, z0], [l, 0.0, z1], [r, 0.0, z1], [l, high, z1], [r, high, z1]]))
    }

    fn stairs(mut self, tread: P, side: P, width: f32, run: f32, high: f32) -> Self {
        self.0.square = true;
        let steps = (high / 0.2).round().max(1.0) as usize;
        let (rise, going) = (high / steps as f32, run / steps as f32);
        self.0.slopes.push(Slope { min: Vec2::new(-width * 0.5, -run * 0.5), max: Vec2::new(width * 0.5, run * 0.5), low: rise * 0.5, high, up: 0 });
        for i in 0..steps {
            let (y, z) = (rise * (i + 1) as f32, run * 0.5 - going * (i as f32 + 0.5));
            self = self.cube(tread, [0.0, y - 0.05, z], [width, 0.1, going + 0.02]).cube(side, [0.0, (y - 0.1) * 0.5, z], [width - 0.08, (y - 0.1).max(0.02), going]);
        }
        self
    }

    fn lamp(mut self, at: V, paint: Option<P>, intensity: f32, range: f32, flicker: Flicker) -> Self {
        self.0.lamps.push(Lamp { at: at.into(), paint, intensity, range, flicker, flame: false });
        self
    }

    fn fire(mut self, at: V, intensity: f32, range: f32) -> Self {
        self.0.lamps.push(Lamp { at: at.into(), paint: Some(P::Glow), intensity, range, flicker: Flicker::Fire, flame: true });
        self
    }

    fn fixture(mut self, fixture: Fixture) -> Self {
        self.0.square = true;
        self.0.fixtures.push(fixture);
        self
    }

    fn role(mut self, role: Role) -> Self {
        self.0.role = role;
        self
    }

    fn anim(self, anim: Anim) -> Self {
        self.draw(|m| m.anim(anim))
    }

    fn turn(self, degrees: V) -> Self {
        self.draw(|m| m.rotated(degrees))
    }

    fn done(self) -> Prop {
        self.0
    }
}

/// A plain block with a thin darker edge at the foot, so big ones do not look like paper.
fn block(id: &'static str, name: &'static str, cost: u8, [x, y, z]: V) -> Prop {
    make(id, name, C::Blocks, cost, P::Concrete)
        .solid(P::Concrete, [0.0, y * 0.5, 0.0], [x, y, z])
        .cube(P::Slate, [0.0, 0.05, 0.0], [x + 0.03, 0.1, z + 0.03])
        .cube(P::Slate, [0.0, y - 0.03, 0.0], [x + 0.03, 0.07, z + 0.03])
        .done()
}

fn floor(id: &'static str, name: &'static str, cost: u8, x: f32, z: f32) -> Prop {
    make(id, name, C::Floors, cost, P::Steel)
        .solid(P::Steel, [0.0, 0.1, 0.0], [x, 0.2, z])
        .cube(P::Dark, [0.0, 0.08, 0.0], [x + 0.04, 0.12, z + 0.04])
        .done()
}

/// A pane or a run of posts along X, `n` gaps wide.
fn posts(mut m: Make, paint: P, width: f32, height: f32, n: usize, thick: f32) -> Make {
    for i in 0..=n {
        let x = -width * 0.5 + width * i as f32 / n as f32;
        m = m.cube(paint, [x, height * 0.5, 0.0], [thick, height, thick]);
    }
    m
}

/// Leaves round a crown.
fn crown(mut m: Make, y: f32, r: f32, n: usize, a: P, b: P) -> Make {
    for i in 0..n {
        let angle = i as f32 * 2.399_96;
        let out = if i == 0 { 0.0 } else { r * 0.62 };
        let size = r * (1.0 - 0.08 * (i % 3) as f32);
        m = m.ball(if i % 3 == 0 { a } else { b }, [angle.cos() * out, y + r * 0.25 * (i % 3) as f32, angle.sin() * out], [size, size * 0.8, size]);
    }
    m
}

/// The round base every pad with a job stands on: a plate, a ring and a glow in its colour.
fn pad(id: &'static str, name: &'static str, cost: u8, role: Role, glow: P) -> Make {
    let mut m = make(id, name, C::Gameplay, cost, glow).role(role).draw(|m| m.cylinder(P::Dark, [0.0, 0.04, 0.0], [1.7, 0.08, 1.7]).cylinder(P::Metal, [0.0, 0.07, 0.0], [1.45, 0.06, 1.45]).cylinder(P::Dark, [0.0, 0.08, 0.0], [1.15, 0.06, 1.15]));
    for i in 0..8 {
        let a = i as f32 * TAU / 8.0;
        m = m.cube(glow, [a.cos() * 0.66, 0.11, a.sin() * 0.66], [0.16, 0.03, 0.16]);
    }
    m
}

/// A flat arrow on the ground pointing toward -Z.
fn arrow(m: Make, paint: P, z: f32, s: f32) -> Make {
    m.cube(paint, [-0.18 * s, 0.13, z], [0.5 * s, 0.03, 0.12 * s]).turn([0.0, 45.0, 0.0]).cube(paint, [0.18 * s, 0.13, z], [0.5 * s, 0.03, 0.12 * s]).turn([0.0, -45.0, 0.0])
}

fn clutter(id: &'static str, name: &'static str, cost: u8, kind: ClutterKind) -> Make {
    let half = kind.half();
    make(id, name, C::Cover, cost, P::Teal).fixture(Fixture::Clutter(kind)).hit(P::Metal, [0.0, half.y, 0.0], (half * 2.0).to_array())
}

fn all() -> Vec<Prop> {
    let mut v = Vec::with_capacity(200);
    blocks(&mut v);
    floors(&mut v);
    walls(&mut v);
    cover(&mut v);
    nature(&mut v);
    industry(&mut v);
    town(&mut v);
    alien(&mut v);
    lights(&mut v);
    wilds(&mut v);
    villages(&mut v);
    landmarks(&mut v);
    vehicles(&mut v);
    gameplay(&mut v);
    v
}

fn blocks(v: &mut Vec<Prop>) {
    v.extend([
        block("block_1x1x1", "BLOCK 1 X 1 X 1", 1, [1.0, 1.0, 1.0]),
        block("block_2x1x1", "BLOCK 2 X 1 X 1", 1, [2.0, 1.0, 1.0]),
        block("block_2x2x2", "BLOCK 2 X 2 X 2", 2, [2.0, 2.0, 2.0]),
        block("block_4x1x2", "BLOCK 4 X 1 X 2", 2, [4.0, 1.0, 2.0]),
        block("block_4x2x2", "BLOCK 4 X 2 X 2", 2, [4.0, 2.0, 2.0]),
        block("block_4x4x2", "BLOCK 4 X 4 X 2", 3, [4.0, 4.0, 2.0]),
        block("block_4x1x4", "BLOCK 4 X 1 X 4", 3, [4.0, 1.0, 4.0]),
        block("block_4x2x4", "BLOCK 4 X 2 X 4", 3, [4.0, 2.0, 4.0]),
        block("block_4x4x4", "BLOCK 4 X 4 X 4", 4, [4.0, 4.0, 4.0]),
        block("block_8x1x4", "BLOCK 8 X 1 X 4", 4, [8.0, 1.0, 4.0]),
        block("block_8x4x4", "BLOCK 8 X 4 X 4", 5, [8.0, 4.0, 4.0]),
        block("block_8x1x8", "BLOCK 8 X 1 X 8", 5, [8.0, 1.0, 8.0]),
        block("block_8x4x8", "BLOCK 8 X 4 X 8", 6, [8.0, 4.0, 8.0]),
        block("block_8x8x8", "BLOCK 8 X 8 X 8", 8, [8.0, 8.0, 8.0]),
        block("beam_4", "BEAM 4 M", 1, [4.0, 0.4, 0.4]),
        block("beam_8", "BEAM 8 M", 2, [8.0, 0.5, 0.5]),
        block("pillar_4", "SQUARE PILLAR 4 M", 2, [0.8, 4.0, 0.8]),
        block("pillar_8", "SQUARE PILLAR 8 M", 3, [1.2, 8.0, 1.2]),
    ]);
    let round = |id, name, cost, d: f32, h: f32| {
        make(id, name, C::Blocks, cost, P::Concrete).drum(P::Concrete, [0.0, h * 0.5, 0.0], [d, h, d]).draw(|m| m.cylinder(P::Slate, [0.0, 0.08, 0.0], [d + 0.12, 0.16, d + 0.12]).cylinder(P::Slate, [0.0, h - 0.08, 0.0], [d + 0.12, 0.16, d + 0.12])).done()
    };
    v.extend([
        round("column_4", "ROUND COLUMN 4 M", 2, 0.9, 4.0),
        round("column_8", "ROUND COLUMN 8 M", 3, 1.4, 8.0),
        round("drum_2", "DRUM 2 X 1", 2, 2.0, 1.0),
        round("drum_4", "DRUM 4 X 2", 3, 4.0, 2.0),
        make("wedge_2", "WEDGE 2 X 1", C::Blocks, 2, P::Concrete).ramp(P::Concrete, 0.0, 1.0, 2.0, 2.0, 0.0, 1.0).done(),
        make("wedge_4", "WEDGE 4 X 2", C::Blocks, 3, P::Concrete).ramp(P::Concrete, 0.0, 2.0, 4.0, 4.0, 0.0, 2.0).done(),
        make("pyramid", "PYRAMID", C::Blocks, 4, P::Sandstone)
            .draw(|m| m.hull_points(P::Sandstone, &[[-2.0, 0.0, -2.0], [2.0, 0.0, -2.0], [2.0, 0.0, 2.0], [-2.0, 0.0, 2.0], [0.0, 3.0, 0.0]]))
            .hit(P::Sandstone, [0.0, 0.3, 0.0], [3.6, 0.6, 3.6]).hit(P::Sandstone, [0.0, 0.9, 0.0], [2.8, 0.6, 2.8]).hit(P::Sandstone, [0.0, 1.5, 0.0], [2.0, 0.6, 2.0]).hit(P::Sandstone, [0.0, 2.2, 0.0], [1.0, 0.8, 1.0])
            .done(),
        make("arch", "ARCH", C::Blocks, 4, P::Sandstone)
            .solid(P::Sandstone, [-2.4, 1.75, 0.0], [1.0, 3.5, 1.2]).solid(P::Sandstone, [2.4, 1.75, 0.0], [1.0, 3.5, 1.2]).solid(P::Sandstone, [0.0, 4.0, 0.0], [5.8, 1.0, 1.2])
            .bar(P::Sandstone, [-2.0, 2.7, 0.0], [-1.1, 3.6, 0.0], 0.6).bar(P::Sandstone, [2.0, 2.7, 0.0], [1.1, 3.6, 0.0], 0.6).cube(P::Glyph, [0.0, 4.0, 0.0], [1.0, 1.1, 1.3])
            .done(),
    ]);
}

fn floors(v: &mut Vec<Prop>) {
    v.extend([
        floor("floor_2", "FLOOR 2 X 2", 1, 2.0, 2.0),
        floor("floor_4x2", "FLOOR 4 X 2", 1, 4.0, 2.0),
        floor("floor_4", "FLOOR 4 X 4", 2, 4.0, 4.0),
        floor("floor_8x4", "FLOOR 8 X 4", 3, 8.0, 4.0),
        floor("floor_8", "FLOOR 8 X 8", 4, 8.0, 8.0),
        floor("floor_16", "FLOOR 16 X 16", 8, 16.0, 16.0),
    ]);
    let mut grate = make("grate", "GRATING 4 X 4", C::Floors, 2, P::Iron).hit(P::Iron, [0.0, 0.1, 0.0], [4.0, 0.2, 4.0]);
    for i in 0..9 {
        grate = grate.cube(P::Iron, [-1.95 + i as f32 * 0.4875, 0.12, 0.0], [0.09, 0.14, 4.0]).cube(P::Dark, [0.0, 0.08, -1.95 + i as f32 * 0.4875], [4.0, 0.06, 0.09]);
    }
    v.push(grate.done());
    let mut glass = make("glass_floor", "GLOWING FLOOR 4 X 4", C::Floors, 3, P::Aether).solid(P::Dark, [0.0, 0.08, 0.0], [4.0, 0.16, 4.0]);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        glass = glass.cube(P::Aether, [x, 0.17, z], [1.84, 0.04, 1.84]);
    }
    v.push(glass.lamp([0.0, 0.8, 0.0], None, 18_000.0, 6.0, Flicker::Steady).done());
    v.push(
        make("round_deck", "ROUND DECK", C::Floors, 4, P::Steel)
            .draw(|m| m.cylinder(P::Steel, [0.0, 0.1, 0.0], [8.0, 0.2, 8.0]).cylinder(P::Dark, [0.0, 0.06, 0.0], [8.16, 0.12, 8.16]))
            .hit(P::Steel, [0.0, 0.1, 0.0], [7.2, 0.2, 3.0]).hit(P::Steel, [0.0, 0.1, 0.0], [3.0, 0.2, 7.2]).hit(P::Steel, [0.0, 0.1, 0.0], [5.5, 0.2, 5.5])
            .done(),
    );
    // Walkways with rails to lean on.
    let rails = |mut m: Make, length: f32| {
        for x in [-1.05, 1.05] {
            m = m.hit(P::Iron, [x, 0.7, 0.0], [0.1, 1.0, length]).cube(P::Mustard, [x, 1.17, 0.0], [0.09, 0.08, length]).cube(P::Iron, [x, 0.7, 0.0], [0.05, 0.05, length]);
            let n = (length / 2.0) as usize;
            for i in 0..=n {
                m = m.cube(P::Iron, [x, 0.65, -length * 0.5 + 0.05 + (length - 0.1) * i as f32 / n as f32], [0.08, 1.0, 0.08]);
            }
        }
        m
    };
    v.extend([
        rails(make("walkway_4", "WALKWAY 4 M", C::Floors, 3, P::Steel).solid(P::Steel, [0.0, 0.1, 0.0], [2.2, 0.2, 4.0]), 4.0).done(),
        rails(make("walkway_8", "WALKWAY 8 M", C::Floors, 4, P::Steel).solid(P::Steel, [0.0, 0.1, 0.0], [2.2, 0.2, 8.0]), 8.0).done(),
        rails(make("bridge", "BRIDGE 12 M", C::Floors, 5, P::Wood).solid(P::Wood, [0.0, 0.1, 0.0], [2.2, 0.2, 12.0]).cube(P::Dark, [-0.8, -0.1, 0.0], [0.25, 0.25, 12.0]).cube(P::Dark, [0.8, -0.1, 0.0], [0.25, 0.25, 12.0]), 12.0).done(),
    ]);
    let table = |id, name, cost, w: f32, h: f32| {
        let mut m = make(id, name, C::Floors, cost, P::Steel).solid(P::Steel, [0.0, h - 0.12, 0.0], [w, 0.24, w]).cube(P::Mustard, [0.0, h - 0.13, 0.0], [w + 0.04, 0.12, w + 0.04]);
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let (x, z) = (x * (w * 0.5 - 0.25), z * (w * 0.5 - 0.25));
            m = m.solid(P::Iron, [x, (h - 0.24) * 0.5, z], [0.3, h - 0.24, 0.3]);
        }
        m.done()
    };
    v.extend([table("platform_low", "PLATFORM 1.6 M", 3, 4.0, 1.6), table("platform_mid", "PLATFORM 3.2 M", 4, 4.0, 3.2), table("platform_high", "PLATFORM 6.4 M", 5, 6.0, 6.4)]);
    let slope = |id, name, cost, w, run: f32, h| make(id, name, C::Floors, cost, P::Steel).ramp(P::Steel, 0.0, run * 0.5, w, run, 0.0, h).cube(P::Mustard, [0.0, h - 0.04, -run * 0.5], [w + 0.03, 0.12, 0.1]).done();
    v.extend([
        slope("ramp_small", "RAMP 2 X 3, 1 M UP", 2, 2.0, 3.0, 1.0),
        slope("ramp_medium", "RAMP 3 X 6, 3.2 M UP", 3, 3.0, 6.0, 3.2),
        slope("ramp_large", "RAMP 4 X 8, 4 M UP", 4, 4.0, 8.0, 4.0),
        slope("ramp_wide", "RAMP 8 X 8, 4 M UP", 5, 8.0, 8.0, 4.0),
        slope("ramp_long", "RAMP 4 X 14, 4 M UP", 5, 4.0, 14.0, 4.0),
        make("stairs_low", "STEPS 1 M UP", C::Floors, 2, P::Concrete).stairs(P::Slate, P::Concrete, 2.4, 1.8, 1.0).done(),
        make("stairs", "STAIRS 3.2 M UP", C::Floors, 4, P::Concrete).stairs(P::Slate, P::Concrete, 2.4, 5.0, 3.2).done(),
        make("stairs_wide", "WIDE STAIRS 3.2 M UP", C::Floors, 5, P::Concrete).stairs(P::Slate, P::Concrete, 6.0, 5.0, 3.2).done(),
        make("gable", "PITCHED ROOF 8 X 8", C::Floors, 5, P::Coral).ramp(P::Coral, 0.0, 4.0, 8.0, 4.0, 0.2, 2.6).done(),
    ]);
    // The second half of the pitched roof rises the other way.
    if let Some(roof) = v.last_mut() {
        roof.slopes.push(Slope { min: Vec2::new(-4.0, -4.0), max: Vec2::new(4.0, 0.0), low: 0.2, high: 2.6, up: 2 });
        roof.model = std::mem::take(&mut roof.model).hull_points(P::Coral, &[[-4.0, 0.0, -4.0], [4.0, 0.0, -4.0], [-4.0, 0.2, -4.0], [4.0, 0.2, -4.0], [-4.0, 0.0, 0.0], [4.0, 0.0, 0.0], [-4.0, 2.6, 0.0], [4.0, 2.6, 0.0]]);
    }
    let ladder = |id, name, cost, h: f32| {
        let mut m = make(id, name, C::Floors, cost, P::Iron).cube(P::Iron, [-0.3, h * 0.5 + 0.2, 0.0], [0.07, h + 0.4, 0.07]).cube(P::Iron, [0.3, h * 0.5 + 0.2, 0.0], [0.07, h + 0.4, 0.07]);
        for i in 0..(h / 0.35) as usize {
            m = m.cube(P::Metal, [0.0, 0.25 + i as f32 * 0.35, 0.0], [0.56, 0.05, 0.05]);
        }
        m.fixture(Fixture::Ladder(Vec3::new(0.0, 0.0, 0.0), h, Vec2::new(0.0, 1.0))).done()
    };
    v.extend([ladder("ladder_4", "LADDER 4 M", 2, 4.0), ladder("ladder_8", "LADDER 8 M", 3, 8.0)]);
}

fn walls(v: &mut Vec<Prop>) {
    let wall = |id, name, cost, w: f32, h: f32| {
        make(id, name, C::Walls, cost, P::Bone).solid(P::Bone, [0.0, h * 0.5, 0.0], [w, h, 0.3]).cube(P::Slate, [0.0, 0.1, 0.0], [w + 0.01, 0.2, 0.36]).cube(P::Slate, [0.0, h - 0.05, 0.0], [w + 0.01, 0.12, 0.36]).done()
    };
    v.extend([wall("wall_2", "WALL 2 M", 1, 2.0, 3.2), wall("wall_4", "WALL 4 M", 2, 4.0, 3.2), wall("wall_8", "WALL 8 M", 3, 8.0, 3.2), wall("wall_tall", "TALL WALL 8 X 6.4", 4, 8.0, 6.4), wall("half_wall", "LOW WALL 4 M", 1, 4.0, 1.2)]);
    // A 4 m wall round an opening, `w` wide, from `lo` to `hi`.
    let holed = |id, name, cost, w: f32, lo: f32, hi: f32| {
        let side = (4.0 - w) * 0.5;
        let mut m = make(id, name, C::Walls, cost, P::Bone);
        for s in [-1.0, 1.0] {
            m = m.solid(P::Bone, [s * (w * 0.5 + side * 0.5), 1.6, 0.0], [side, 3.2, 0.3]).cube(P::Slate, [s * (w * 0.5 + side * 0.5), 0.1, 0.0], [side, 0.2, 0.36]).cube(P::Wood, [s * (w * 0.5 - 0.02), (lo + hi) * 0.5, 0.0], [0.1, hi - lo, 0.38]);
        }
        m = m.solid(P::Bone, [0.0, (3.2 + hi) * 0.5, 0.0], [w, 3.2 - hi, 0.3]).cube(P::Wood, [0.0, hi, 0.0], [w + 0.1, 0.1, 0.38]);
        if lo > 0.0 { m.solid(P::Bone, [0.0, lo * 0.5, 0.0], [w, lo, 0.3]).cube(P::Wood, [0.0, lo, 0.0], [w + 0.1, 0.08, 0.44]) } else { m }
    };
    v.extend([
        holed("wall_gap", "WALL WITH DOORWAY", 2, 1.7, 0.0, 2.35).done(),
        holed("wall_door", "WALL WITH DOOR", 3, 1.7, 0.0, 2.35).fixture(Fixture::Door(Vec3::ZERO, 1.7, 2.35)).done(),
        holed("wall_wide_gap", "WALL WITH WIDE OPENING", 2, 3.2, 0.0, 2.7).done(),
        holed("wall_window", "WALL WITH WINDOW", 3, 1.6, 1.15, 2.3).fixture(Fixture::Window(Vec3::new(0.0, 1.15, 0.0), 1.6, 1.15)).done(),
        holed("wall_open_window", "WALL WITH OPENING", 2, 1.6, 1.15, 2.3).done(),
        holed("wall_slit", "WALL WITH FIRING SLIT", 2, 2.8, 1.3, 1.75).done(),
    ]);
    v.push(make("corner", "CORNER WALL", C::Walls, 3, P::Bone).solid(P::Bone, [0.0, 1.6, -1.85], [4.0, 3.2, 0.3]).solid(P::Bone, [-1.85, 1.6, 0.15], [0.3, 3.2, 3.7]).cube(P::Slate, [0.0, 0.1, -1.85], [4.0, 0.2, 0.36]).cube(P::Slate, [-1.85, 0.1, 0.15], [0.36, 0.2, 3.7]).done());
    let mut brick = make("brick_wall", "RUINED BRICK WALL", C::Walls, 3, P::Brick);
    for (i, h) in [3.0, 2.2, 2.6, 1.3, 0.7].into_iter().enumerate() {
        brick = brick.solid(P::Brick, [-1.6 + i as f32 * 0.8, h * 0.5, 0.0], [0.8, h, 0.4]);
    }
    v.push(brick.done());
    v.push(posts(make("fence", "WOODEN FENCE 4 M", C::Walls, 2, P::Wood).hit(P::Wood, [0.0, 0.75, 0.0], [4.0, 1.5, 0.1]).cube(P::Wood, [0.0, 0.45, 0.06], [4.0, 0.12, 0.05]).cube(P::Wood, [0.0, 1.15, 0.06], [4.0, 0.12, 0.05]), P::Wood, 3.9, 1.5, 13, 0.16).done());
    v.push(posts(make("bars", "IRON BARS 4 M", C::Walls, 2, P::Iron).hit(P::Iron, [0.0, 1.6, 0.0], [4.0, 3.2, 0.12]).cube(P::Iron, [0.0, 0.3, 0.0], [4.0, 0.1, 0.1]).cube(P::Iron, [0.0, 3.0, 0.0], [4.0, 0.1, 0.1]), P::Iron, 3.9, 3.2, 12, 0.07).done());
    v.push(posts(make("railing", "RAILING 4 M", C::Walls, 1, P::Iron).hit(P::Iron, [0.0, 0.52, 0.0], [4.0, 1.05, 0.08]).cube(P::Mustard, [0.0, 1.05, 0.0], [4.0, 0.08, 0.1]), P::Iron, 3.9, 1.0, 6, 0.06).done());
    let mut mesh = posts(make("chain_fence", "MESH FENCE 4 M", C::Walls, 2, P::Metal).hit(P::Metal, [0.0, 1.4, 0.0], [4.0, 2.8, 0.06]), P::Metal, 3.9, 2.8, 2, 0.1);
    for i in 0..10 {
        let x = -1.9 + i as f32 * 0.42;
        mesh = mesh.bar(P::Iron, [(x - 0.6).max(-1.95), 0.1, 0.0], [(x + 0.6).min(1.95), 2.7, 0.0], 0.025).bar(P::Iron, [(x + 0.6).min(1.95), 0.1, 0.0], [(x - 0.6).max(-1.95), 2.7, 0.0], 0.025);
    }
    v.push(mesh.done());
    v.push(make("energy_wall", "ENERGY WALL 4 M", C::Walls, 3, P::Blue).solid(P::Dark, [-1.9, 1.6, 0.0], [0.25, 3.2, 0.4]).solid(P::Dark, [1.9, 1.6, 0.0], [0.25, 3.2, 0.4]).hit(P::Metal, [0.0, 1.6, 0.0], [3.6, 3.0, 0.1])
        .cube(P::Blue, [0.0, 0.4, 0.0], [3.6, 0.06, 0.06]).cube(P::Blue, [0.0, 1.0, 0.0], [3.6, 0.06, 0.06]).cube(P::Blue, [0.0, 1.6, 0.0], [3.6, 0.06, 0.06]).cube(P::Blue, [0.0, 2.2, 0.0], [3.6, 0.06, 0.06]).cube(P::Blue, [0.0, 2.8, 0.0], [3.6, 0.06, 0.06])
        .lamp([0.0, 1.6, 0.6], None, 26_000.0, 6.0, Flicker::Buzz).done());
    // Whole little buildings.
    v.push(make("hut", "HUT", C::Walls, 6, P::Planks)
        .solid(P::Planks, [0.0, 1.4, -1.9], [4.0, 2.8, 0.2]).solid(P::Planks, [-1.9, 1.4, 0.0], [0.2, 2.8, 3.6]).solid(P::Planks, [1.9, 1.4, 0.0], [0.2, 2.8, 3.6]).solid(P::Planks, [-1.4, 1.4, 1.9], [1.2, 2.8, 0.2]).solid(P::Planks, [1.4, 1.4, 1.9], [1.2, 2.8, 0.2]).solid(P::Planks, [0.0, 2.6, 1.9], [1.6, 0.4, 0.2])
        .solid(P::Rust, [0.0, 2.9, 0.0], [4.5, 0.2, 4.5]).done());
    v.push(make("bunker", "BUNKER", C::Walls, 7, P::Concrete)
        .solid(P::Concrete, [0.0, 0.65, -2.3], [6.0, 1.3, 0.6]).solid(P::Concrete, [0.0, 2.35, -2.3], [6.0, 0.7, 0.6]).solid(P::Concrete, [-2.7, 1.35, 0.0], [0.6, 2.7, 4.0]).solid(P::Concrete, [2.7, 1.35, 0.0], [0.6, 2.7, 4.0]).solid(P::Concrete, [-1.8, 1.35, 2.3], [2.4, 2.7, 0.6]).solid(P::Concrete, [1.8, 1.35, 2.3], [2.4, 2.7, 0.6])
        .solid(P::Concrete, [0.0, 2.9, 0.0], [6.6, 0.4, 5.8]).cube(P::Rust, [0.0, 1.68, -2.62], [5.2, 0.08, 0.06]).done());
    v.push(make("watchtower", "WATCHTOWER", C::Walls, 8, P::Wood)
        .solid(P::Wood, [-1.6, 2.4, -1.6], [0.3, 4.8, 0.3]).solid(P::Wood, [1.6, 2.4, -1.6], [0.3, 4.8, 0.3]).solid(P::Wood, [-1.6, 2.4, 1.6], [0.3, 4.8, 0.3]).solid(P::Wood, [1.6, 2.4, 1.6], [0.3, 4.8, 0.3])
        .solid(P::Planks, [0.0, 4.9, 0.0], [4.0, 0.2, 4.0]).solid(P::Wood, [0.0, 5.55, -1.9], [4.0, 1.1, 0.15]).solid(P::Wood, [-1.9, 5.55, 0.0], [0.15, 1.1, 4.0]).solid(P::Wood, [1.9, 5.55, 0.0], [0.15, 1.1, 4.0]).solid(P::Wood, [-1.3, 5.55, 1.9], [1.4, 1.1, 0.15]).solid(P::Wood, [1.3, 5.55, 1.9], [1.4, 1.1, 0.15])
        .solid(P::Coral, [0.0, 7.7, 0.0], [4.6, 0.2, 4.6]).cube(P::Wood, [-1.8, 6.4, -1.8], [0.15, 2.6, 0.15]).cube(P::Wood, [1.8, 6.4, -1.8], [0.15, 2.6, 0.15]).cube(P::Wood, [-1.8, 6.4, 1.8], [0.15, 2.6, 0.15]).cube(P::Wood, [1.8, 6.4, 1.8], [0.15, 2.6, 0.15])
        .cube(P::Iron, [-0.3, 2.5, 2.05], [0.07, 5.0, 0.07]).cube(P::Iron, [0.3, 2.5, 2.05], [0.07, 5.0, 0.07]).cube(P::Iron, [0.0, 1.0, 2.05], [0.56, 0.05, 0.05]).cube(P::Iron, [0.0, 2.0, 2.05], [0.56, 0.05, 0.05]).cube(P::Iron, [0.0, 3.0, 2.05], [0.56, 0.05, 0.05]).cube(P::Iron, [0.0, 4.0, 2.05], [0.56, 0.05, 0.05])
        .fixture(Fixture::Ladder(Vec3::new(0.0, 0.0, 2.05), 5.0, Vec2::new(0.0, 1.0))).done());
    v.push(make("tent", "FIELD TENT", C::Walls, 4, P::Shell)
        .draw(|m| m.hull_points(P::Shell, &[[-1.8, 0.0, -2.0], [-1.7, 0.0, -2.0], [0.0, 2.6, -2.0], [-1.8, 0.0, 2.0], [-1.7, 0.0, 2.0], [0.0, 2.6, 2.0], [0.0, 2.45, -2.0], [0.0, 2.45, 2.0]]).hull_points(P::Shell, &[[1.8, 0.0, -2.0], [1.7, 0.0, -2.0], [0.0, 2.6, -2.0], [1.8, 0.0, 2.0], [1.7, 0.0, 2.0], [0.0, 2.6, 2.0], [0.0, 2.45, -2.0], [0.0, 2.45, 2.0]]))
        .hit(P::Leaf, [-1.55, 0.35, 0.0], [0.3, 0.7, 4.0]).hit(P::Leaf, [1.55, 0.35, 0.0], [0.3, 0.7, 4.0]).hit(P::Leaf, [-1.1, 1.05, 0.0], [0.3, 0.7, 4.0]).hit(P::Leaf, [1.1, 1.05, 0.0], [0.3, 0.7, 4.0]).cube(P::Wood, [0.0, 1.3, -1.9], [0.1, 2.6, 0.1]).cube(P::Wood, [0.0, 1.3, 1.9], [0.1, 2.6, 0.1]).done());
}

fn cover(v: &mut Vec<Prop>) {
    let crate_ = |id, name, cost, s: f32, body: P, trim: P| {
        make(id, name, C::Cover, cost, body).solid(body, [0.0, s * 0.5, 0.0], [s, s, s])
            .cube(trim, [0.0, s * 0.06, 0.0], [s + 0.05, s * 0.12, s + 0.05]).cube(trim, [0.0, s * 0.94, 0.0], [s + 0.05, s * 0.12, s + 0.05])
            .bar(trim, [-s * 0.45, s * 0.12, s * 0.51], [s * 0.45, s * 0.88, s * 0.51], s * 0.08).bar(trim, [-s * 0.45, s * 0.12, -s * 0.51], [s * 0.45, s * 0.88, -s * 0.51], s * 0.08).done()
    };
    v.extend([crate_("crate_small", "SMALL CRATE", 1, 0.8, P::Planks, P::Wood), crate_("crate", "CRATE", 1, 1.2, P::Planks, P::Wood), crate_("crate_big", "BIG CRATE", 2, 2.0, P::Planks, P::Wood), crate_("crate_steel", "STEEL CASE", 2, 1.4, P::Teal, P::Steel)]);
    v.push(make("crate_stack", "CRATE STACK", C::Cover, 3, P::Planks).solid(P::Planks, [-0.65, 0.6, 0.1], [1.2, 1.2, 1.2]).solid(P::Planks, [0.65, 0.6, -0.1], [1.2, 1.2, 1.2]).solid(P::Planks, [0.05, 1.7, 0.0], [1.0, 1.0, 1.0]).cube(P::Wood, [-0.65, 1.12, 0.1], [1.25, 0.14, 1.25]).cube(P::Wood, [0.65, 1.12, -0.1], [1.25, 0.14, 1.25]).cube(P::Wood, [0.05, 2.14, 0.0], [1.05, 0.12, 1.05]).done());
    let mut container = make("container", "SHIPPING CONTAINER", C::Cover, 4, P::Rust).solid(P::Rust, [0.0, 1.3, 0.0], [2.4, 2.6, 6.0]).cube(P::Dark, [0.0, 0.08, 0.0], [2.46, 0.16, 6.06]).cube(P::Dark, [0.0, 2.55, 0.0], [2.46, 0.12, 6.06]);
    let mut open = make("container_open", "OPEN CONTAINER", C::Cover, 5, P::Coral).solid(P::Coral, [-1.15, 1.3, 0.0], [0.1, 2.6, 6.0]).solid(P::Coral, [1.15, 1.3, 0.0], [0.1, 2.6, 6.0]).solid(P::Coral, [0.0, 2.55, 0.0], [2.4, 0.1, 6.0]).solid(P::Planks, [0.0, 0.06, 0.0], [2.4, 0.12, 6.0]);
    for i in 0..10 {
        let z = -2.7 + i as f32 * 0.6;
        for x in [-1.22, 1.22] {
            container = container.cube(P::Rust, [x, 1.3, z], [0.06, 2.3, 0.22]);
            open = open.cube(P::Coral, [x, 1.3, z], [0.06, 2.3, 0.22]);
        }
    }
    v.extend([container.done(), open.done()]);
    let mut bags = make("sandbags", "SANDBAGS", C::Cover, 2, P::Sand).hit(P::Sand, [0.0, 0.55, 0.0], [3.0, 1.1, 0.6]);
    let mut nest = make("sandbag_nest", "SANDBAG NEST", C::Cover, 4, P::Sand).hit(P::Sand, [0.0, 0.55, -1.4], [3.2, 1.1, 0.6]).hit(P::Sand, [-1.4, 0.55, 0.1], [0.6, 1.1, 2.4]).hit(P::Sand, [1.4, 0.55, 0.1], [0.6, 1.1, 2.4]);
    for row in 0..4 {
        let y = 0.14 + row as f32 * 0.27;
        for i in 0..5 {
            let shift = if row % 2 == 0 { 0.0 } else { 0.15 };
            let x = -1.25 + i as f32 * 0.6 + shift;
            bags = bags.ball(P::Sand, [x, y, 0.0], [0.42, 0.2, 0.36]);
            nest = nest.ball(P::Sand, [x, y, -1.4], [0.42, 0.2, 0.36]);
            if i < 4 {
                nest = nest.ball(P::Sand, [-1.4, y, -0.9 + i as f32 * 0.6 + shift], [0.36, 0.2, 0.42]).ball(P::Sand, [1.4, y, -0.9 + i as f32 * 0.6 + shift], [0.36, 0.2, 0.42]);
            }
        }
    }
    v.extend([bags.done(), nest.done()]);
    v.extend([
        make("barrier", "CONCRETE BARRIER", C::Cover, 1, P::Concrete).draw(|m| m.hull_points(P::Concrete, &[[-1.4, 0.0, -0.35], [1.4, 0.0, -0.35], [1.4, 0.0, 0.35], [-1.4, 0.0, 0.35], [-1.4, 0.35, -0.32], [1.4, 0.35, -0.32], [1.4, 0.35, 0.32], [-1.4, 0.35, 0.32], [-1.4, 1.1, -0.13], [1.4, 1.1, -0.13], [1.4, 1.1, 0.13], [-1.4, 1.1, 0.13]])).hit(P::Concrete, [0.0, 0.55, 0.0], [2.8, 1.1, 0.5]).cube(P::Mustard, [-0.8, 0.8, 0.0], [0.4, 0.14, 0.5]).cube(P::Mustard, [0.8, 0.8, 0.0], [0.4, 0.14, 0.5]).done(),
        make("shield_plate", "SHIELD PLATE", C::Cover, 1, P::Steel).solid(P::Steel, [0.0, 0.8, 0.0], [1.6, 1.6, 0.12]).bar(P::Iron, [-0.6, 1.2, 0.06], [-0.6, 0.0, 0.7], 0.08).bar(P::Iron, [0.6, 1.2, 0.06], [0.6, 0.0, 0.7], 0.08).cube(P::Mustard, [0.0, 1.4, -0.07], [1.5, 0.12, 0.02]).done(),
        make("tank_trap", "TANK TRAP", C::Cover, 1, P::Rust).bar(P::Rust, [-0.8, 0.0, -0.6], [0.8, 1.5, 0.6], 0.2).bar(P::Rust, [0.8, 0.0, -0.6], [-0.8, 1.5, 0.6], 0.2).bar(P::Rust, [0.0, 0.1, 0.9], [0.0, 1.3, -0.9], 0.2).hit(P::Rust, [0.0, 0.6, 0.0], [0.9, 1.2, 0.9]).done(),
        make("drums", "OIL DRUMS", C::Cover, 2, P::Navy).drum(P::Navy, [-0.35, 0.5, 0.0], [0.65, 1.0, 0.65]).drum(P::Navy, [0.38, 0.5, 0.15], [0.65, 1.0, 0.65]).drum(P::Rust, [0.05, 0.5, -0.55], [0.65, 1.0, 0.65]).draw(|m| m.cylinder(P::Iron, [-0.35, 0.68, 0.0], [0.69, 0.05, 0.69]).cylinder(P::Iron, [0.38, 0.68, 0.15], [0.69, 0.05, 0.69]).cylinder(P::Iron, [0.05, 0.3, -0.55], [0.69, 0.05, 0.69])).done(),
        make("hay", "HAY BALE", C::Cover, 1, P::Mustard).solid(P::Mustard, [0.0, 0.5, 0.0], [1.8, 1.0, 1.0]).cube(P::Wood, [-0.5, 0.5, 0.0], [0.05, 1.03, 1.03]).cube(P::Wood, [0.5, 0.5, 0.0], [0.05, 1.03, 1.03]).done(),
        make("hay_round", "ROUND HAY BALE", C::Cover, 2, P::Mustard).draw(|m| m.cylinder(P::Mustard, [0.0, 0.8, 0.0], [1.6, 1.4, 1.6]).rotated([0.0, 0.0, 90.0]).cylinder(P::Wood, [0.0, 0.8, 0.0], [0.5, 1.44, 0.5]).rotated([0.0, 0.0, 90.0])).hit(P::Wood, [0.0, 0.75, 0.0], [1.4, 1.5, 1.3]).done(),
        make("tyres", "TYRE STACK", C::Cover, 1, P::Dark).drum(P::Dark, [0.0, 0.13, 0.0], [1.0, 0.24, 1.0]).drum(P::Dark, [0.05, 0.39, 0.03], [1.0, 0.24, 1.0]).drum(P::Dark, [-0.03, 0.65, 0.0], [1.0, 0.24, 1.0]).drum(P::Dark, [0.02, 0.91, 0.04], [1.0, 0.24, 1.0]).draw(|m| m.cylinder(P::Steel, [0.02, 1.02, 0.04], [0.5, 0.05, 0.5])).done(),
        make("spool", "CABLE SPOOL", C::Cover, 2, P::Wood).draw(|m| m.cylinder(P::Wood, [0.0, 0.08, 0.0], [1.6, 0.14, 1.6]).cylinder(P::Wood, [0.0, 1.12, 0.0], [1.6, 0.14, 1.6]).cylinder(P::Dark, [0.0, 0.6, 0.0], [1.0, 0.9, 1.0])).hit(P::Wood, [0.0, 0.6, 0.0], [1.35, 1.2, 1.35]).done(),
        make("pallets", "PALLETS", C::Cover, 1, P::Wood).solid(P::Wood, [0.0, 0.08, 0.0], [1.3, 0.14, 1.1]).solid(P::Wood, [0.03, 0.26, 0.02], [1.3, 0.14, 1.1]).solid(P::Wood, [-0.02, 0.44, 0.0], [1.3, 0.14, 1.1]).solid(P::Wood, [0.0, 0.62, -0.03], [1.3, 0.14, 1.1]).done(),
    ]);
    // A dead truck, and the hull of something bigger.
    let mut truck = make("truck", "WRECKED TRUCK", C::Cover, 5, P::Teal).solid(P::Teal, [0.0, 1.5, -2.3], [2.2, 1.8, 1.7]).solid(P::Rust, [0.0, 1.0, 1.0], [2.3, 0.5, 4.6]).solid(P::Rust, [-1.1, 1.65, 1.0], [0.1, 0.9, 4.6]).solid(P::Rust, [1.1, 1.65, 1.0], [0.1, 0.9, 4.6]).cube(P::Screen, [0.0, 1.95, -3.17], [1.9, 0.7, 0.05]).cube(P::Dark, [0.0, 0.7, -2.3], [2.0, 0.4, 1.8]);
    for (x, z) in [(-1.0, -2.3), (1.0, -2.3), (-1.0, 0.6), (1.0, 0.6), (-1.0, 2.3), (1.0, 2.3)] {
        truck = truck.draw(|m| m.cylinder(P::Dark, [x, 0.48, z], [0.96, 0.34, 0.96]).rotated([0.0, 0.0, 90.0]));
    }
    v.push(truck.hit(P::Rust, [0.0, 0.45, 0.0], [2.0, 0.7, 6.0]).done());
    let mut tank = make("tank_hull", "TANK WRECK", C::Cover, 6, P::Shell).solid(P::Shell, [0.0, 1.05, 0.0], [2.4, 0.8, 5.0]).solid(P::Shell, [0.0, 1.8, 0.3], [1.9, 0.7, 2.2]).draw(|m| m.cylinder(P::Steel, [0.0, 1.85, -2.2], [0.24, 3.2, 0.24]).rotated([84.0, 0.0, 0.0]));
    for x in [-1.45, 1.45] {
        tank = tank.solid(P::Dark, [x, 0.55, 0.0], [0.6, 1.1, 5.2]);
        for i in 0..5 {
            tank = tank.draw(|m| m.cylinder(P::Iron, [x * 1.02, 0.5, -2.0 + i as f32], [0.75, 0.64, 0.75]).rotated([0.0, 0.0, 90.0]));
        }
    }
    v.push(tank.done());
    v.extend([
        clutter("exploding_barrel", "EXPLODING BARREL", 2, ClutterKind::Barrel).draw(|m| m.cylinder(P::Coral, [0.0, 0.5, 0.0], [0.62, 1.0, 0.62]).cylinder(P::Mustard, [0.0, 0.5, 0.0], [0.65, 0.2, 0.65])).done(),
        clutter("car", "CAR (EXPLODES)", 4, ClutterKind::Car).cube(P::Teal, [0.0, 0.65, 0.0], [1.9, 0.6, 4.1]).cube(P::Screen, [0.0, 1.15, 0.2], [1.6, 0.5, 2.2]).done(),
        clutter("break_crates", "BREAKABLE CRATES", 1, ClutterKind::Crates).cube(P::Wood, [0.0, 0.6, 0.0], [1.15, 1.2, 1.15]).done(),
        clutter("bench", "PARK BENCH", 1, ClutterKind::Bench).cube(P::Wood, [0.0, 0.45, 0.0], [1.8, 0.1, 0.5]).cube(P::Wood, [0.0, 0.75, 0.25], [1.8, 0.4, 0.08]).cube(P::Dark, [-0.7, 0.2, 0.0], [0.1, 0.4, 0.5]).cube(P::Dark, [0.7, 0.2, 0.0], [0.1, 0.4, 0.5]).done(),
        clutter("bin", "RUBBISH BIN", 1, ClutterKind::Bin).cube(P::Lino, [0.0, 0.5, 0.0], [0.75, 1.0, 0.65]).done(),
        clutter("mailbox", "MAILBOX", 1, ClutterKind::Mailbox).cube(P::Coral, [0.0, 0.8, 0.0], [0.5, 0.8, 0.5]).cube(P::Dark, [0.0, 0.2, 0.0], [0.2, 0.4, 0.2]).done(),
    ]);
}

fn nature(v: &mut Vec<Prop>) {
    let trunk = |id, name, cost, bark: P, h: f32, w: f32| make(id, name, C::Nature, cost, bark).draw(|m| m.cylinder(bark, [0.0, h * 0.5, 0.0], [w, h, w]).cone(bark, [0.0, w * 0.6, 0.0], [w * 2.4, w * 1.3, w * 2.4])).hit(P::Wood, [0.0, h * 0.5, 0.0], [w * 0.9, h, w * 0.9]);
    v.push(crown(trunk("tree", "BROADLEAF TREE", 2, P::Wood, 3.4, 0.4), 3.9, 1.5, 7, P::LeafLight, P::Leaf).done());
    v.push(crown(trunk("tree_big", "OLD OAK", 4, P::Wood, 5.5, 0.9), 6.2, 2.8, 9, P::Leaf, P::LeafLight).done());
    v.push(crown(trunk("birch", "BIRCH", 2, P::Cream, 4.0, 0.28), 4.4, 1.2, 6, P::LeafLight, P::Lino).cube(P::Dark, [0.0, 1.0, 0.0], [0.3, 0.06, 0.2]).cube(P::Dark, [0.0, 1.8, 0.0], [0.2, 0.06, 0.3]).cube(P::Dark, [0.0, 2.5, 0.0], [0.3, 0.05, 0.22]).done());
    v.push(crown(trunk("autumn_tree", "AUTUMN TREE", 2, P::Wood, 3.2, 0.4), 3.7, 1.4, 7, P::Mustard, P::Coral).done());
    v.push(trunk("blossom_tree", "BLOSSOM TREE", 2, P::Wood, 2.8, 0.36).bar(P::Wood, [0.0, 2.0, 0.0], [0.9, 3.2, 0.3], 0.16).bar(P::Wood, [0.0, 1.8, 0.0], [-0.8, 3.0, -0.3], 0.16).ball(P::Coral, [0.9, 3.4, 0.3], [0.9, 0.7, 0.9]).ball(P::Cream, [-0.8, 3.2, -0.3], [0.9, 0.7, 0.9]).ball(P::Coral, [0.0, 3.6, 0.0], [1.1, 0.8, 1.1]).done());
    let mut pine = trunk("pine", "PINE", 2, P::Wood, 2.0, 0.36);
    for i in 0..5 {
        let r = 2.8 - i as f32 * 0.5;
        pine = pine.cone(if i % 2 == 0 { P::Leaf } else { P::Shell }, [0.0, 1.9 + i as f32 * 0.95, 0.0], [r, 1.6, r]);
    }
    v.push(pine.done());
    let mut palm = trunk("palm", "PALM", 2, P::Wood, 4.6, 0.3);
    for n in 0..7 {
        let a = n as f32 * TAU / 7.0;
        palm = palm.bar(if n % 2 == 0 { P::Leaf } else { P::LeafLight }, [0.0, 4.6, 0.0], [a.cos() * 1.0, 4.95, a.sin() * 1.0], 0.28).bar(P::Leaf, [a.cos() * 1.0, 4.95, a.sin() * 1.0], [a.cos() * 2.0, 4.2, a.sin() * 2.0], 0.2);
    }
    v.push(palm.ball(P::Wood, [0.2, 4.4, 0.1], [0.18, 0.18, 0.18]).ball(P::Wood, [-0.15, 4.4, 0.15], [0.18, 0.18, 0.18]).done());
    v.push(trunk("dead_tree", "DEAD TREE", 2, P::Dark, 3.6, 0.4).bar(P::Dark, [0.0, 2.2, 0.0], [1.3, 3.8, 0.4], 0.16).bar(P::Dark, [0.0, 2.8, 0.0], [-1.1, 4.4, -0.3], 0.14).bar(P::Dark, [0.8, 3.2, 0.25], [1.1, 4.4, -0.5], 0.09).bar(P::Dark, [0.0, 3.4, 0.0], [0.2, 4.9, 0.5], 0.12).done());
    v.push(make("bush", "BUSH", C::Undergrowth, 1, P::Leaf).ball(P::Leaf, [0.0, 0.45, 0.0], [0.8, 0.6, 0.75]).ball(P::LeafLight, [0.4, 0.55, 0.2], [0.5, 0.42, 0.5]).ball(P::Lino, [-0.35, 0.4, -0.3], [0.5, 0.4, 0.45]).done());
    v.push(make("hedge", "HEDGE 4 M", C::Undergrowth, 2, P::Leaf).solid(P::Leaf, [0.0, 0.65, 0.0], [4.0, 1.3, 0.8]).ball(P::LeafLight, [-1.4, 1.25, 0.1], [0.5, 0.18, 0.35]).ball(P::LeafLight, [0.2, 1.28, -0.1], [0.6, 0.18, 0.35]).ball(P::LeafLight, [1.4, 1.25, 0.05], [0.45, 0.16, 0.35]).done());
    let mut flowers = make("flowers", "FLOWER BED", C::Undergrowth, 1, P::Coral).solid(P::Wood, [0.0, 0.12, 0.0], [2.0, 0.24, 1.0]);
    for i in 0..14 {
        let (x, z) = (-0.85 + (i % 7) as f32 * 0.28, if i < 7 { -0.25 } else { 0.25 });
        flowers = flowers.cube(P::Leaf, [x, 0.38, z], [0.04, 0.3, 0.04]).ball([P::Coral, P::Mustard, P::Cream][i % 3], [x, 0.56, z], [0.1, 0.08, 0.1]);
    }
    v.push(flowers.done());
    let rock = |id, name, cost, s: f32, paint: P| {
        make(id, name, C::Nature, cost, paint).ball(paint, [0.0, s * 0.28, 0.0], [s * 0.54, s * 0.42, s * 0.48]).ball(P::Slate, [s * 0.22, s * 0.4, -s * 0.1], [s * 0.32, s * 0.28, s * 0.3]).ball(paint, [-s * 0.3, s * 0.15, s * 0.2], [s * 0.28, s * 0.22, s * 0.26])
            .hit(paint, [0.0, s * 0.33, 0.0], [s * 0.95, s * 0.66, s * 0.82]).done()
    };
    v.extend([rock("rock_small", "SMALL ROCK", 1, 1.0, P::Rock), rock("rock", "ROCK", 1, 2.0, P::Rock), rock("boulder", "BOULDER", 2, 3.6, P::Rock), rock("rock_sand", "SANDSTONE ROCK", 2, 3.0, P::Sandstone), rock("ice_rock", "ICE BOULDER", 2, 2.6, P::Tile)]);
    v.push(make("cliff", "CLIFF 8 X 6", C::Nature, 5, P::Rock).draw(|m| m.hull_points(P::Rock, &[[-4.0, 0.0, -1.6], [4.0, 0.0, -1.4], [4.0, 0.0, 1.5], [-4.0, 0.0, 1.7], [-3.8, 6.0, -1.2], [3.6, 5.8, -1.1], [3.7, 5.9, 1.2], [-3.6, 6.0, 1.3], [0.4, 3.2, 1.9], [-1.5, 2.4, -1.9]]).cube(P::Leaf, [0.0, 5.98, 0.0], [7.0, 0.1, 2.3]))
        .hit(P::Rock, [0.0, 2.98, 0.0], [7.8, 5.96, 2.9]).done());
    v.push(make("rock_arch", "ROCK ARCH", C::Nature, 6, P::Sandstone).draw(|m| m.hull_points(P::Sandstone, &[[-4.2, 0.0, -1.2], [-2.0, 0.0, -1.0], [-2.0, 0.0, 1.1], [-4.0, 0.0, 1.2], [-3.4, 4.0, -0.9], [-1.8, 3.6, -0.8], [-1.8, 3.6, 0.8], [-3.4, 4.0, 0.9]]).hull_points(P::Sandstone, &[[4.2, 0.0, -1.2], [2.2, 0.0, -1.0], [2.2, 0.0, 1.1], [4.0, 0.0, 1.2], [3.3, 4.0, -0.9], [1.7, 3.6, -0.8], [1.7, 3.6, 0.8], [3.4, 4.0, 0.9]]).hull_points(P::Sandstone, &[[-3.5, 3.4, -0.95], [3.5, 3.4, -0.95], [3.5, 3.4, 0.95], [-3.5, 3.4, 0.95], [-2.6, 5.0, -0.7], [2.4, 5.2, -0.7], [2.4, 5.2, 0.7], [-2.6, 5.0, 0.7]]))
        .hit(P::Sandstone, [-3.0, 1.8, 0.0], [2.0, 3.6, 2.0]).hit(P::Sandstone, [3.1, 1.8, 0.0], [2.0, 3.6, 2.0]).hit(P::Sandstone, [0.0, 4.25, 0.0], [6.6, 1.6, 1.7]).done());
    v.push(make("log", "FALLEN LOG", C::Undergrowth, 1, P::Wood).draw(|m| m.cylinder(P::Wood, [0.0, 0.42, 0.0], [0.85, 4.0, 0.85]).rotated([0.0, 0.0, 90.0]).cylinder(P::Planks, [0.0, 0.42, 0.0], [0.7, 4.04, 0.7]).rotated([0.0, 0.0, 90.0])).ball(P::LeafLight, [0.6, 0.8, 0.0], [0.6, 0.1, 0.3]).hit(P::Wood, [0.0, 0.42, 0.0], [4.0, 0.84, 0.75]).done());
    v.push(make("stump", "TREE STUMP", C::Undergrowth, 1, P::Wood).drum(P::Wood, [0.0, 0.35, 0.0], [1.0, 0.7, 1.0]).draw(|m| m.cylinder(P::Planks, [0.0, 0.7, 0.0], [0.85, 0.04, 0.85]).cone(P::Wood, [0.0, 0.2, 0.0], [1.7, 0.5, 1.7])).done());
    v.push(make("cactus", "CACTUS", C::Nature, 1, P::Lino).drum(P::Lino, [0.0, 1.3, 0.0], [0.55, 2.6, 0.55]).bar(P::Lino, [0.0, 1.0, 0.0], [0.8, 1.1, 0.0], 0.3).bar(P::Lino, [0.75, 1.0, 0.0], [0.8, 1.9, 0.0], 0.3).bar(P::Lino, [0.0, 1.5, 0.0], [-0.7, 1.55, 0.0], 0.26).bar(P::Lino, [-0.65, 1.5, 0.0], [-0.7, 2.2, 0.0], 0.26).ball(P::Coral, [0.0, 2.65, 0.0], [0.16, 0.12, 0.16]).done());
    let mushroom = |id, name, cost, s: f32, cap: P| {
        make(id, name, C::Nature, cost, cap).draw(|m| m.cylinder(P::Cream, [0.0, s * 0.5, 0.0], [s * 0.35, s, s * 0.35]).cylinder(cap, [0.0, s, 0.0], [s * 1.7, s * 0.2, s * 1.7]).cone(cap, [0.0, s * 1.25, 0.0], [s * 1.6, s * 0.4, s * 1.6]).cube(P::Cream, [s * 0.4, s * 1.22, s * 0.2], [s * 0.2, s * 0.08, s * 0.2]).cube(P::Cream, [-s * 0.3, s * 1.24, -s * 0.3], [s * 0.18, s * 0.08, s * 0.18]))
            .hit(P::Wood, [0.0, s * 0.5, 0.0], [s * 0.3, s, s * 0.3]).hit(P::Wood, [0.0, s * 1.05, 0.0], [s * 1.35, s * 0.3, s * 1.35]).done()
    };
    v.extend([mushroom("mushroom", "GIANT MUSHROOM", 2, 2.2, P::Coral), mushroom("mushroom_tall", "TOWERING MUSHROOM", 4, 5.0, P::Purple)]);
    let mut crystals = make("crystals", "CRYSTALS", C::Nature, 2, P::Violet).hit(P::Tile, [0.0, 0.7, 0.0], [1.1, 1.4, 1.0]).ball(P::Slate, [0.0, 0.1, 0.0], [0.9, 0.3, 0.8]);
    for (x, z, h, w) in [(0.0, 0.0, 2.2, 0.5), (0.45, 0.2, 1.4, 0.36), (-0.4, 0.25, 1.2, 0.34), (0.1, -0.45, 1.0, 0.3), (-0.3, -0.3, 0.8, 0.26)] {
        crystals = crystals.ball(P::Violet, [x, h * 0.5, z], [w, h * 0.55, w]).turn([z * 30.0, 0.0, -x * 30.0]);
    }
    v.push(crystals.lamp([0.0, 1.6, 0.8], None, 30_000.0, 8.0, Flicker::Pulse).done());
    let mut reeds = make("reeds", "REEDS", C::Undergrowth, 1, P::LeafLight);
    for i in 0..12 {
        let a = i as f32 * 2.4;
        let r = 0.12 * (i as f32).sqrt() * 1.6;
        reeds = reeds.bar(if i % 2 == 0 { P::LeafLight } else { P::Leaf }, [a.cos() * r, 0.0, a.sin() * r], [a.cos() * r * 1.5, 1.2 + 0.1 * (i % 5) as f32, a.sin() * r * 1.5], 0.05);
    }
    v.push(reeds.done());
    v.push(make("snowman", "SNOWMAN", C::Nature, 1, P::Cream).ball(P::Cream, [0.0, 0.5, 0.0], [0.62, 0.56, 0.62]).ball(P::Cream, [0.0, 1.25, 0.0], [0.45, 0.42, 0.45]).ball(P::Cream, [0.0, 1.85, 0.0], [0.32, 0.3, 0.32]).cone(P::Mustard, [0.0, 1.85, -0.42], [0.1, 0.4, 0.1]).turn([-90.0, 0.0, 0.0]).cube(P::Dark, [0.0, 2.12, 0.0], [0.6, 0.06, 0.6]).cube(P::Dark, [0.0, 2.32, 0.0], [0.38, 0.4, 0.38]).hit(P::Leaf, [0.0, 1.0, 0.0], [0.8, 2.0, 0.8]).done());
}

fn industry(v: &mut Vec<Prop>) {
    v.extend([
        make("generator", "GENERATOR", C::Industry, 3, P::Mustard).solid(P::Mustard, [0.0, 0.85, 0.0], [2.4, 1.5, 1.3]).cube(P::Dark, [0.0, 0.08, 0.0], [2.6, 0.16, 1.5]).cube(P::Dark, [-0.6, 0.9, -0.67], [0.9, 0.9, 0.05]).cube(P::Iron, [0.6, 1.0, -0.67], [0.7, 0.5, 0.04]).cube(P::Green, [0.45, 1.05, -0.7], [0.08, 0.08, 0.02]).cube(P::Red, [0.65, 1.05, -0.7], [0.08, 0.08, 0.02]).draw(|m| m.cylinder(P::Iron, [0.8, 1.9, 0.2], [0.2, 0.7, 0.2])).done(),
        make("tank", "STORAGE TANK", C::Industry, 5, P::Bone).drum(P::Bone, [0.0, 2.0, 0.0], [4.0, 4.0, 4.0]).draw(|m| m.cylinder(P::Steel, [0.0, 0.2, 0.0], [4.2, 0.4, 4.2]).cylinder(P::Coral, [0.0, 3.0, 0.0], [4.06, 0.4, 4.06]).cone(P::Bone, [0.0, 4.3, 0.0], [4.0, 0.6, 4.0])).done(),
        make("tank_flat", "GAS TANK", C::Industry, 4, P::Cream).draw(|m| m.cylinder(P::Cream, [0.0, 1.3, 0.0], [1.7, 4.4, 1.7]).rotated([0.0, 0.0, 90.0]).cylinder(P::Coral, [0.0, 1.3, 0.0], [1.74, 0.4, 1.74]).rotated([0.0, 0.0, 90.0])).cube(P::Iron, [-1.5, 0.3, 0.0], [0.3, 0.6, 1.4]).cube(P::Iron, [1.5, 0.3, 0.0], [0.3, 0.6, 1.4]).hit(P::Iron, [0.0, 1.1, 0.0], [4.4, 2.1, 1.5]).done(),
        make("silo", "SILO", C::Industry, 6, P::Metal).drum(P::Metal, [0.0, 4.5, 0.0], [3.6, 9.0, 3.6]).draw(|m| m.cone(P::Rust, [0.0, 9.7, 0.0], [3.9, 1.5, 3.9]).cylinder(P::Iron, [0.0, 3.0, 0.0], [3.68, 0.15, 3.68]).cylinder(P::Iron, [0.0, 6.0, 0.0], [3.68, 0.15, 3.68])).done(),
        make("pipe", "BIG PIPE (WALK THROUGH)", C::Industry, 4, P::Rust).solid(P::Rust, [0.0, 0.06, 0.0], [1.6, 0.12, 6.0]).solid(P::Rust, [0.0, 2.7, 0.0], [1.6, 0.2, 6.0]).hit(P::Rust, [-1.3, 1.4, 0.0], [0.2, 2.6, 6.0]).hit(P::Rust, [1.3, 1.4, 0.0], [0.2, 2.6, 6.0]).cube(P::Rust, [-1.3, 1.4, 0.0], [0.2, 1.4, 6.0]).cube(P::Rust, [1.3, 1.4, 0.0], [0.2, 1.4, 6.0]).cube(P::Rust, [-1.04, 0.4, 0.0], [0.2, 0.95, 6.0]).turn([0.0, 0.0, 40.0]).cube(P::Rust, [1.04, 0.4, 0.0], [0.2, 0.95, 6.0]).turn([0.0, 0.0, -40.0]).cube(P::Rust, [-1.04, 2.4, 0.0], [0.2, 0.95, 6.0]).turn([0.0, 0.0, -40.0]).cube(P::Rust, [1.04, 2.4, 0.0], [0.2, 0.95, 6.0]).turn([0.0, 0.0, 40.0]).done(),
        make("pipes", "PIPE RUN 4 M", C::Industry, 2, P::Copper).draw(|m| m.cylinder(P::Copper, [0.0, 0.7, -0.2], [0.36, 4.0, 0.36]).rotated([0.0, 0.0, 90.0]).cylinder(P::Iron, [0.0, 1.15, 0.1], [0.24, 4.0, 0.24]).rotated([0.0, 0.0, 90.0]).cylinder(P::Copper, [0.0, 0.3, 0.1], [0.28, 4.0, 0.28]).rotated([0.0, 0.0, 90.0])).cube(P::Dark, [-1.5, 0.65, 0.0], [0.14, 1.3, 0.7]).cube(P::Dark, [1.5, 0.65, 0.0], [0.14, 1.3, 0.7]).hit(P::Copper, [0.0, 0.65, 0.0], [4.0, 1.3, 0.6]).done(),
        make("valve", "VALVE", C::Industry, 1, P::Coral).drum(P::Iron, [0.0, 0.5, 0.0], [0.4, 1.0, 0.4]).cube(P::Coral, [0.0, 1.2, 0.0], [1.0, 0.1, 0.12]).cube(P::Coral, [0.0, 1.2, 0.0], [0.12, 0.1, 1.0]).draw(|m| m.cylinder(P::Dark, [0.0, 1.1, 0.0], [0.12, 0.3, 0.12])).done(),
        make("chimney", "CHIMNEY", C::Industry, 6, P::Brick).drum(P::Brick, [0.0, 6.0, 0.0], [2.2, 12.0, 2.2]).draw(|m| m.cylinder(P::Slate, [0.0, 0.6, 0.0], [2.8, 1.2, 2.8]).cylinder(P::Coral, [0.0, 10.5, 0.0], [2.26, 0.6, 2.26]).cylinder(P::Slate, [0.0, 12.0, 0.0], [2.5, 0.4, 2.5])).done(),
        make("control_panel", "CONTROL DESK", C::Industry, 2, P::Steel).solid(P::Steel, [0.0, 0.5, 0.1], [2.2, 1.0, 0.8]).cube(P::Dark, [0.0, 1.04, 0.0], [2.2, 0.1, 0.9]).turn([14.0, 0.0, 0.0]).cube(P::Screen, [0.0, 1.5, 0.42], [2.0, 0.8, 0.1]).cube(P::Blue, [-0.5, 1.55, 0.36], [0.6, 0.4, 0.02]).cube(P::Green, [0.5, 1.6, 0.36], [0.5, 0.1, 0.02]).cube(P::Red, [0.3, 1.13, -0.1], [0.1, 0.06, 0.1]).cube(P::Glow, [-0.3, 1.13, -0.1], [0.1, 0.06, 0.1]).lamp([0.0, 1.6, -0.5], Some(P::Blue), 14_000.0, 4.0, Flicker::Buzz).done(),
        make("transformer", "TRANSFORMER", C::Industry, 3, P::Steel).solid(P::Steel, [0.0, 1.0, 0.0], [1.8, 2.0, 1.4]).cube(P::Iron, [-1.05, 1.0, 0.0], [0.2, 1.5, 1.2]).cube(P::Iron, [1.05, 1.0, 0.0], [0.2, 1.5, 1.2]).cone(P::Cream, [-0.5, 2.4, 0.0], [0.3, 0.9, 0.3]).cone(P::Cream, [0.0, 2.4, 0.0], [0.3, 0.9, 0.3]).cone(P::Cream, [0.5, 2.4, 0.0], [0.3, 0.9, 0.3]).cube(P::Mustard, [0.0, 1.2, -0.72], [0.5, 0.5, 0.03]).done(),
        make("fan", "BIG FAN", C::Industry, 3, P::Iron).solid(P::Iron, [0.0, 0.15, 0.0], [3.2, 0.3, 0.6]).solid(P::Iron, [-1.5, 1.6, 0.0], [0.2, 3.0, 0.5]).solid(P::Iron, [1.5, 1.6, 0.0], [0.2, 3.0, 0.5]).solid(P::Iron, [0.0, 3.05, 0.0], [3.2, 0.2, 0.5]).cube(P::Mustard, [0.0, 1.6, 0.0], [2.6, 0.08, 0.35]).turn([90.0, 0.0, 0.0]).anim(Anim::Spin { speed: 5.0 }).cube(P::Mustard, [0.0, 1.6, 0.0], [0.35, 0.08, 2.6]).turn([90.0, 0.0, 0.0]).anim(Anim::Spin { speed: 5.0 }).done(),
        make("conveyor", "CONVEYOR", C::Industry, 2, P::Dark).solid(P::Dark, [0.0, 0.8, 0.0], [1.1, 0.16, 5.0]).cube(P::Mustard, [-0.6, 0.82, 0.0], [0.1, 0.24, 5.0]).cube(P::Mustard, [0.6, 0.82, 0.0], [0.1, 0.24, 5.0]).cube(P::Iron, [0.0, 0.36, -2.0], [1.0, 0.72, 0.12]).cube(P::Iron, [0.0, 0.36, 0.0], [1.0, 0.72, 0.12]).cube(P::Iron, [0.0, 0.36, 2.0], [1.0, 0.72, 0.12]).cube(P::Planks, [0.0, 1.1, 1.0], [0.6, 0.45, 0.6]).cube(P::Planks, [0.1, 1.05, -1.2], [0.5, 0.35, 0.5]).done(),
        make("dish", "RADAR DISH", C::Industry, 4, P::Cream).drum(P::Steel, [0.0, 0.9, 0.0], [0.9, 1.8, 0.9]).cone(P::Cream, [0.0, 2.7, -0.4], [3.4, 1.1, 3.4]).turn([120.0, 0.0, 0.0]).bar(P::Iron, [0.0, 2.7, -0.4], [0.0, 3.5, -1.8], 0.08).ball(P::Red, [0.0, 3.55, -1.85], [0.14, 0.14, 0.14]).done(),
        make("antenna", "RADIO MAST", C::Industry, 3, P::Coral).solid(P::Steel, [0.0, 0.2, 0.0], [1.2, 0.4, 1.2]).bar(P::Coral, [-0.4, 0.4, -0.4], [0.0, 9.0, 0.0], 0.1).bar(P::Cream, [0.4, 0.4, -0.4], [0.0, 9.0, 0.0], 0.1).bar(P::Coral, [0.4, 0.4, 0.4], [0.0, 9.0, 0.0], 0.1).bar(P::Cream, [-0.4, 0.4, 0.4], [0.0, 9.0, 0.0], 0.1).cube(P::Iron, [0.0, 3.0, 0.0], [0.6, 0.06, 0.6]).cube(P::Iron, [0.0, 6.0, 0.0], [0.3, 0.06, 0.3]).ball(P::Red, [0.0, 9.1, 0.0], [0.16, 0.16, 0.16]).lamp([0.0, 9.1, 0.0], Some(P::Red), 22_000.0, 12.0, Flicker::Pulse).done(),
        make("crane", "GANTRY CRANE", C::Industry, 8, P::Mustard).solid(P::Mustard, [-4.5, 3.5, 0.0], [0.6, 7.0, 0.6]).solid(P::Mustard, [4.5, 3.5, 0.0], [0.6, 7.0, 0.6]).solid(P::Dark, [-4.5, 0.2, 0.0], [0.9, 0.4, 3.0]).solid(P::Dark, [4.5, 0.2, 0.0], [0.9, 0.4, 3.0]).solid(P::Mustard, [0.0, 7.2, 0.0], [10.4, 0.6, 1.0]).cube(P::Dark, [1.2, 6.7, 0.0], [1.2, 0.5, 1.2]).cube(P::Iron, [1.2, 5.3, 0.0], [0.05, 2.6, 0.05]).cube(P::Iron, [1.2, 3.9, 0.0], [0.5, 0.4, 0.3]).done(),
        make("scaffold", "SCAFFOLD", C::Industry, 4, P::Iron).solid(P::Planks, [0.0, 2.1, 0.0], [4.0, 0.12, 1.6]).solid(P::Planks, [0.0, 4.2, 0.0], [4.0, 0.12, 1.6]).solid(P::Iron, [-1.95, 2.6, -0.75], [0.1, 5.2, 0.1]).solid(P::Iron, [1.95, 2.6, -0.75], [0.1, 5.2, 0.1]).solid(P::Iron, [-1.95, 2.6, 0.75], [0.1, 5.2, 0.1]).solid(P::Iron, [1.95, 2.6, 0.75], [0.1, 5.2, 0.1]).bar(P::Iron, [-1.95, 0.0, -0.75], [1.95, 2.1, -0.75], 0.06).bar(P::Iron, [1.95, 2.1, -0.75], [-1.95, 4.2, -0.75], 0.06).cube(P::Iron, [0.0, 5.1, -0.75], [4.0, 0.07, 0.07]).done(),
    ]);
}

fn town(v: &mut Vec<Prop>) {
    let legs = |mut m: Make, paint: P, x: f32, z: f32, h: f32| {
        for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            m = m.cube(paint, [sx * x, h * 0.5, sz * z], [0.08, h, 0.08]);
        }
        m
    };
    v.extend([
        legs(make("table", "TABLE", C::Town, 1, P::Wood).solid(P::Wood, [0.0, 0.76, 0.0], [1.8, 0.08, 0.95]), P::Wood, 0.8, 0.4, 0.72).done(),
        legs(make("chair", "CHAIR", C::Town, 1, P::Wood).solid(P::Wood, [0.0, 0.45, 0.0], [0.5, 0.07, 0.5]).solid(P::Wood, [0.0, 0.8, 0.22], [0.5, 0.65, 0.06]), P::Wood, 0.2, 0.2, 0.42).done(),
        make("sofa", "SOFA", C::Town, 1, P::Navy).solid(P::Navy, [0.0, 0.25, 0.0], [2.2, 0.5, 0.95]).solid(P::Navy, [0.0, 0.65, 0.38], [2.2, 0.6, 0.22]).cube(P::Navy, [-1.0, 0.5, -0.05], [0.22, 0.35, 0.85]).cube(P::Navy, [1.0, 0.5, -0.05], [0.22, 0.35, 0.85]).cube(P::Mustard, [-0.5, 0.62, 0.15], [0.4, 0.32, 0.14]).turn([18.0, 0.0, 0.0]).done(),
        make("bed", "BED", C::Town, 1, P::Carpet).solid(P::Wood, [0.0, 0.2, 0.0], [1.6, 0.4, 2.2]).cube(P::Cream, [0.0, 0.48, 0.0], [1.5, 0.2, 2.1]).cube(P::Carpet, [0.0, 0.52, -0.35], [1.54, 0.18, 1.4]).cube(P::Cream, [0.0, 0.64, 0.8], [1.1, 0.14, 0.4]).solid(P::Wood, [0.0, 0.6, 1.1], [1.6, 1.1, 0.1]).done(),
        make("shelf", "BOOKSHELF", C::Town, 1, P::Wood).solid(P::Wood, [0.0, 1.1, 0.12], [1.6, 2.2, 0.16]).solid(P::Wood, [0.0, 1.1, -0.1], [1.6, 0.06, 0.4]).solid(P::Wood, [0.0, 0.05, -0.1], [1.6, 0.1, 0.4]).solid(P::Wood, [0.0, 2.15, -0.1], [1.6, 0.08, 0.4]).cube(P::Wood, [-0.78, 1.1, -0.1], [0.06, 2.2, 0.4]).cube(P::Wood, [0.78, 1.1, -0.1], [0.06, 2.2, 0.4]).cube(P::Coral, [-0.45, 1.36, -0.08], [0.4, 0.42, 0.3]).cube(P::Teal, [0.1, 1.33, -0.08], [0.5, 0.36, 0.3]).cube(P::Mustard, [-0.2, 0.34, -0.08], [0.8, 0.42, 0.3]).cube(P::Navy, [0.5, 0.36, -0.08], [0.3, 0.46, 0.3]).done(),
        make("desk", "OFFICE DESK", C::Town, 1, P::Planks).solid(P::Planks, [0.0, 0.74, 0.0], [1.7, 0.07, 0.85]).solid(P::Steel, [0.6, 0.36, 0.0], [0.42, 0.7, 0.75]).cube(P::Steel, [-0.78, 0.36, 0.0], [0.07, 0.7, 0.75]).cube(P::Dark, [0.0, 1.1, 0.15], [0.7, 0.45, 0.05]).cube(P::Blue, [0.0, 1.1, 0.115], [0.62, 0.37, 0.02]).cube(P::Dark, [0.0, 0.83, 0.18], [0.1, 0.12, 0.1]).cube(P::Dark, [0.0, 0.79, -0.18], [0.5, 0.03, 0.18]).done(),
        make("counter", "SHOP COUNTER", C::Town, 2, P::Teal).solid(P::Teal, [0.0, 0.55, 0.0], [3.0, 1.1, 0.7]).cube(P::Cream, [0.0, 1.12, 0.0], [3.1, 0.07, 0.8]).cube(P::Dark, [0.9, 1.3, 0.0], [0.4, 0.3, 0.35]).done(),
        make("fridge", "FRIDGE", C::Town, 1, P::Cream).solid(P::Cream, [0.0, 0.95, 0.0], [0.85, 1.9, 0.75]).cube(P::Dark, [0.0, 1.25, -0.38], [0.84, 0.02, 0.01]).cube(P::Iron, [-0.34, 1.5, -0.4], [0.04, 0.35, 0.05]).cube(P::Iron, [-0.34, 0.9, -0.4], [0.04, 0.5, 0.05]).done(),
        make("vending", "VENDING MACHINE", C::Town, 2, P::Coral).solid(P::Coral, [0.0, 1.0, 0.0], [1.1, 2.0, 0.8]).cube(P::Screen, [-0.12, 1.15, -0.41], [0.72, 1.3, 0.03]).cube(P::Aether, [-0.12, 1.86, -0.41], [0.74, 0.12, 0.03]).cube(P::Mustard, [-0.12, 1.4, -0.43], [0.6, 0.12, 0.02]).cube(P::Green, [-0.12, 1.1, -0.43], [0.6, 0.12, 0.02]).cube(P::Coral, [-0.12, 0.8, -0.43], [0.6, 0.12, 0.02]).cube(P::Dark, [0.4, 1.1, -0.41], [0.16, 0.4, 0.03]).lamp([0.0, 1.5, -0.9], Some(P::Aether), 20_000.0, 5.0, Flicker::Buzz).done(),
        make("arcade", "ARCADE CABINET", C::Town, 2, P::Purple).solid(P::Purple, [0.0, 0.5, 0.0], [0.8, 1.0, 0.9]).solid(P::Purple, [0.0, 1.4, 0.2], [0.8, 0.9, 0.5]).cube(P::Screen, [0.0, 1.35, -0.07], [0.64, 0.55, 0.05]).turn([-12.0, 0.0, 0.0]).cube(P::Violet, [0.0, 1.38, -0.11], [0.4, 0.3, 0.02]).turn([-12.0, 0.0, 0.0]).cube(P::Glow, [0.0, 1.92, -0.05], [0.8, 0.2, 0.14]).cube(P::Red, [-0.2, 1.05, -0.3], [0.08, 0.1, 0.08]).cube(P::Blue, [0.15, 1.03, -0.3], [0.08, 0.05, 0.08]).lamp([0.0, 1.5, -0.7], Some(P::Violet), 16_000.0, 4.0, Flicker::Buzz).done(),
        make("pool_table", "POOL TABLE", C::Town, 2, P::Lino).solid(P::Wood, [0.0, 0.65, 0.0], [1.6, 0.4, 2.8]).cube(P::Lino, [0.0, 0.86, 0.0], [1.4, 0.04, 2.6]).cube(P::Wood, [-0.65, 0.23, -1.2], [0.16, 0.46, 0.16]).cube(P::Wood, [0.65, 0.23, -1.2], [0.16, 0.46, 0.16]).cube(P::Wood, [-0.65, 0.23, 1.2], [0.16, 0.46, 0.16]).cube(P::Wood, [0.65, 0.23, 1.2], [0.16, 0.46, 0.16]).ball(P::Cream, [0.1, 0.92, 0.8], [0.05, 0.05, 0.05]).ball(P::Coral, [0.0, 0.92, -0.6], [0.05, 0.05, 0.05]).ball(P::Mustard, [0.1, 0.92, -0.7], [0.05, 0.05, 0.05]).done(),
        make("piano", "PIANO", C::Town, 2, P::Dark).solid(P::Dark, [0.0, 0.65, 0.15], [1.6, 1.3, 0.55]).solid(P::Dark, [0.0, 0.7, -0.25], [1.6, 0.14, 0.35]).cube(P::Cream, [0.0, 0.79, -0.28], [1.4, 0.04, 0.22]).cube(P::Dark, [0.0, 0.82, -0.22], [1.3, 0.03, 0.1]).done(),
        make("phone_booth", "PHONE BOOTH", C::Town, 2, P::Coral).solid(P::Coral, [0.0, 1.2, 0.5], [1.1, 2.4, 0.1]).solid(P::Coral, [-0.5, 1.2, 0.0], [0.1, 2.4, 1.0]).solid(P::Coral, [0.5, 1.2, 0.0], [0.1, 2.4, 1.0]).solid(P::Coral, [0.0, 2.45, 0.0], [1.2, 0.16, 1.2]).cube(P::Glow, [0.0, 2.3, -0.56], [0.9, 0.16, 0.04]).cube(P::Dark, [0.0, 1.35, 0.38], [0.35, 0.5, 0.14]).lamp([0.0, 2.1, 0.0], Some(P::Glow), 18_000.0, 4.0, Flicker::Failing).done(),
        make("fountain", "FOUNTAIN", C::Town, 5, P::Sandstone).draw(|m| m.cylinder(P::Sandstone, [0.0, 0.25, 0.0], [4.4, 0.5, 4.4]).cylinder(P::Aether, [0.0, 0.46, 0.0], [3.9, 0.1, 3.9]).cylinder(P::Sandstone, [0.0, 0.9, 0.0], [0.6, 1.6, 0.6]).cylinder(P::Sandstone, [0.0, 1.6, 0.0], [1.8, 0.18, 1.8]).cylinder(P::Aether, [0.0, 1.68, 0.0], [1.5, 0.08, 1.5]).cone(P::Aether, [0.0, 2.1, 0.0], [0.3, 0.8, 0.3])).hit(P::Sandstone, [0.0, 0.25, 0.0], [3.8, 0.5, 3.8]).hit(P::Sandstone, [0.0, 0.9, 0.0], [0.6, 1.8, 0.6]).done(),
        make("statue", "HERO STATUE", C::Town, 4, P::Sandstone).solid(P::Slate, [0.0, 0.6, 0.0], [1.6, 1.2, 1.6]).solid(P::Sandstone, [0.0, 2.35, 0.0], [0.8, 1.1, 0.5]).cube(P::Sandstone, [-0.2, 1.5, 0.0], [0.28, 0.7, 0.32]).cube(P::Sandstone, [0.2, 1.5, 0.0], [0.28, 0.7, 0.32]).cube(P::Sandstone, [0.0, 3.2, 0.0], [0.46, 0.46, 0.46]).bar(P::Sandstone, [0.45, 2.7, 0.0], [0.8, 3.8, -0.1], 0.22).bar(P::Sandstone, [-0.45, 2.7, 0.0], [-0.65, 1.9, -0.2], 0.22).cube(P::Glyph, [0.0, 0.6, -0.81], [1.0, 0.4, 0.03]).done(),
        make("billboard", "BILLBOARD", C::Town, 4, P::Mustard).solid(P::Iron, [-1.6, 1.4, 0.0], [0.2, 2.8, 0.2]).solid(P::Iron, [1.6, 1.4, 0.0], [0.2, 2.8, 0.2]).solid(P::Dark, [0.0, 4.0, 0.0], [5.0, 2.5, 0.2]).cube(P::Mustard, [0.0, 4.0, -0.12], [4.7, 2.2, 0.05]).cube(P::Navy, [-1.2, 4.0, -0.16], [1.4, 1.4, 0.04]).turn([0.0, 0.0, 45.0]).cube(P::Navy, [1.0, 4.4, -0.16], [2.0, 0.3, 0.04]).cube(P::Navy, [0.8, 3.8, -0.16], [1.6, 0.2, 0.04]).lamp([0.0, 5.0, -1.4], Some(P::Spark), 40_000.0, 9.0, Flicker::Steady).done(),
        make("road_sign", "ROAD SIGN", C::Town, 1, P::Coral).solid(P::Iron, [0.0, 1.2, 0.0], [0.1, 2.4, 0.1]).cube(P::Coral, [0.0, 2.3, -0.07], [0.75, 0.75, 0.05]).turn([0.0, 0.0, 45.0]).cube(P::Cream, [0.0, 2.3, -0.11], [0.5, 0.14, 0.02]).done(),
        make("arrow_sign", "ARROW SIGN", C::Town, 1, P::Mustard).solid(P::Iron, [0.0, 0.9, 0.0], [0.1, 1.8, 0.1]).cube(P::Mustard, [0.0, 1.7, 0.0], [0.1, 0.3, 1.2]).cube(P::Mustard, [0.0, 1.85, -0.6], [0.1, 0.2, 0.6]).turn([-45.0, 0.0, 0.0]).cube(P::Mustard, [0.0, 1.55, -0.6], [0.1, 0.2, 0.6]).turn([45.0, 0.0, 0.0]).done(),
        make("cone", "TRAFFIC CONE", C::Town, 1, P::Coral).cube(P::Dark, [0.0, 0.03, 0.0], [0.5, 0.06, 0.5]).cone(P::Coral, [0.0, 0.4, 0.0], [0.4, 0.75, 0.4]).draw(|m| m.cylinder(P::Cream, [0.0, 0.38, 0.0], [0.25, 0.12, 0.25])).done(),
        make("umbrella", "PARASOL TABLE", C::Town, 2, P::Coral).drum(P::Cream, [0.0, 0.72, 0.0], [1.2, 0.08, 1.2]).draw(|m| m.cylinder(P::Wood, [0.0, 1.3, 0.0], [0.08, 2.6, 0.08]).cone(P::Coral, [0.0, 2.6, 0.0], [2.8, 0.6, 2.8]).cone(P::Cream, [0.0, 2.68, 0.0], [1.6, 0.5, 1.6])).done(),
        make("market_stall", "MARKET STALL", C::Town, 3, P::Coral).solid(P::Wood, [0.0, 0.5, 0.0], [2.6, 1.0, 0.9]).solid(P::Coral, [0.0, 2.5, 0.1], [3.0, 0.12, 1.9]).cube(P::Cream, [-0.75, 2.52, 0.1], [0.5, 0.13, 1.92]).cube(P::Cream, [0.75, 2.52, 0.1], [0.5, 0.13, 1.92]).cube(P::Wood, [-1.3, 1.25, 0.0], [0.1, 2.5, 0.1]).cube(P::Wood, [1.3, 1.25, 0.0], [0.1, 2.5, 0.1]).ball(P::Mustard, [-0.7, 1.08, 0.0], [0.2, 0.18, 0.2]).ball(P::Coral, [0.0, 1.08, 0.1], [0.2, 0.18, 0.2]).ball(P::LeafLight, [0.7, 1.08, 0.0], [0.2, 0.18, 0.2]).done(),
        make("trophy", "GOLDEN TROPHY", C::Town, 2, P::Gold).solid(P::Slate, [0.0, 0.5, 0.0], [0.9, 1.0, 0.9]).draw(|m| m.cylinder(P::Gold, [0.0, 1.1, 0.0], [0.5, 0.16, 0.5]).cylinder(P::Gold, [0.0, 1.35, 0.0], [0.14, 0.4, 0.14]).cylinder(P::Gold, [0.0, 1.8, 0.0], [0.6, 0.6, 0.6])).bar(P::Gold, [0.3, 2.0, 0.0], [0.5, 1.65, 0.0], 0.07).bar(P::Gold, [-0.3, 2.0, 0.0], [-0.5, 1.65, 0.0], 0.07).done(),
        make("goal", "GOAL", C::Town, 2, P::Cream).solid(P::Cream, [-3.0, 1.2, 0.0], [0.14, 2.4, 0.14]).solid(P::Cream, [3.0, 1.2, 0.0], [0.14, 2.4, 0.14]).solid(P::Cream, [0.0, 2.45, 0.0], [6.14, 0.14, 0.14]).hit(P::Leaf, [0.0, 1.2, 1.5], [6.0, 2.4, 0.06]).cube(P::Iron, [0.0, 0.6, 1.5], [6.0, 0.03, 0.03]).cube(P::Iron, [0.0, 1.2, 1.5], [6.0, 0.03, 0.03]).cube(P::Iron, [0.0, 1.8, 1.5], [6.0, 0.03, 0.03]).cube(P::Iron, [-1.5, 1.2, 1.5], [0.03, 2.4, 0.03]).cube(P::Iron, [0.0, 1.2, 1.5], [0.03, 2.4, 0.03]).cube(P::Iron, [1.5, 1.2, 1.5], [0.03, 2.4, 0.03]).bar(P::Iron, [-3.0, 2.4, 0.0], [-3.0, 0.0, 1.5], 0.06).bar(P::Iron, [3.0, 2.4, 0.0], [3.0, 0.0, 1.5], 0.06).done(),
    ]);
}

fn alien(v: &mut Vec<Prop>) {
    v.extend([
        make("obelisk", "OBELISK", C::Alien, 4, P::Slate).solid(P::Slate, [0.0, 0.2, 0.0], [2.2, 0.4, 2.2]).draw(|m| m.hull_points(P::Slate, &[[-0.7, 0.4, -0.7], [0.7, 0.4, -0.7], [0.7, 0.4, 0.7], [-0.7, 0.4, 0.7], [-0.4, 6.2, -0.4], [0.4, 6.2, -0.4], [0.4, 6.2, 0.4], [-0.4, 6.2, 0.4], [0.0, 7.0, 0.0]])).hit(P::Slate, [0.0, 3.3, 0.0], [1.1, 6.0, 1.1]).cube(P::Aether, [0.0, 2.2, -0.62], [0.12, 1.4, 0.06]).cube(P::Aether, [0.0, 4.2, -0.53], [0.12, 1.2, 0.06]).cube(P::Aether, [0.0, 3.2, -0.57], [0.6, 0.12, 0.06]).lamp([0.0, 3.2, -1.2], Some(P::Aether), 34_000.0, 8.0, Flicker::Pulse).done(),
        make("monolith", "MONOLITH", C::Alien, 3, P::Dark).solid(P::Dark, [0.0, 2.5, 0.0], [2.2, 5.0, 0.6]).cube(P::Violet, [0.0, 2.5, -0.31], [0.06, 4.4, 0.02]).lamp([0.0, 2.0, -0.9], Some(P::Violet), 24_000.0, 6.0, Flicker::Pulse).done(),
        make("energy_pillar", "ENERGY PILLAR", C::Alien, 3, P::Aether).drum(P::Dark, [0.0, 0.3, 0.0], [1.4, 0.6, 1.4]).drum(P::Dark, [0.0, 4.3, 0.0], [1.4, 0.6, 1.4]).draw(|m| m.cylinder(P::Aether, [0.0, 2.3, 0.0], [0.5, 3.5, 0.5])).hit(P::Metal, [0.0, 2.3, 0.0], [0.6, 3.5, 0.6]).lamp([0.0, 2.3, 1.0], None, 60_000.0, 11.0, Flicker::Buzz).done(),
        make("reactor", "REACTOR CORE", C::Alien, 7, P::Green).drum(P::Steel, [0.0, 0.4, 0.0], [4.0, 0.8, 4.0]).drum(P::Steel, [0.0, 4.6, 0.0], [4.0, 0.8, 4.0]).ball(P::Green, [0.0, 2.5, 0.0], [0.95, 0.95, 0.95]).anim(Anim::Pulse).hit(P::Metal, [0.0, 2.5, 0.0], [1.4, 3.4, 1.4]).solid(P::Iron, [-1.6, 2.5, 0.0], [0.3, 3.4, 0.3]).solid(P::Iron, [1.6, 2.5, 0.0], [0.3, 3.4, 0.3]).solid(P::Iron, [0.0, 2.5, -1.6], [0.3, 3.4, 0.3]).solid(P::Iron, [0.0, 2.5, 1.6], [0.3, 3.4, 0.3]).lamp([0.0, 2.5, 0.0], None, 110_000.0, 14.0, Flicker::Pulse).done(),
        make("ring_gate", "RING GATE", C::Alien, 5, P::Metal).solid(P::Metal, [-2.2, 2.0, 0.0], [0.5, 2.2, 0.8]).solid(P::Metal, [2.2, 2.0, 0.0], [0.5, 2.2, 0.8]).solid(P::Metal, [0.0, 4.2, 0.0], [2.4, 0.5, 0.8]).bar(P::Metal, [-2.2, 3.0, 0.0], [-1.1, 4.2, 0.0], 0.5).bar(P::Metal, [2.2, 3.0, 0.0], [1.1, 4.2, 0.0], 0.5).bar(P::Metal, [-2.2, 1.0, 0.0], [-1.3, 0.0, 0.0], 0.5).bar(P::Metal, [2.2, 1.0, 0.0], [1.3, 0.0, 0.0], 0.5).cube(P::Blue, [-1.93, 2.0, 0.0], [0.05, 2.0, 0.3]).cube(P::Blue, [1.93, 2.0, 0.0], [0.05, 2.0, 0.3]).cube(P::Blue, [0.0, 3.93, 0.0], [2.2, 0.05, 0.3]).lamp([0.0, 2.2, 0.0], Some(P::Blue), 40_000.0, 8.0, Flicker::Buzz).done(),
        make("holo_globe", "HOLO GLOBE", C::Alien, 2, P::Blue).drum(P::Dark, [0.0, 0.45, 0.0], [1.4, 0.9, 1.4]).draw(|m| m.cylinder(P::Blue, [0.0, 0.92, 0.0], [1.1, 0.04, 1.1])).ball(P::Blue, [0.0, 1.8, 0.0], [0.6, 0.6, 0.6]).anim(Anim::Bob).lamp([0.0, 1.8, 0.0], None, 26_000.0, 7.0, Flicker::Buzz).done(),
        make("server", "SERVER RACK", C::Alien, 2, P::Dark).solid(P::Dark, [0.0, 1.1, 0.0], [0.9, 2.2, 1.0]).cube(P::Green, [-0.25, 1.8, -0.51], [0.2, 0.04, 0.02]).cube(P::Blue, [0.15, 1.5, -0.51], [0.35, 0.04, 0.02]).cube(P::Green, [-0.1, 1.2, -0.51], [0.45, 0.04, 0.02]).cube(P::Red, [0.3, 0.9, -0.51], [0.06, 0.06, 0.02]).cube(P::Blue, [-0.2, 0.6, -0.51], [0.3, 0.04, 0.02]).done(),
        make("pod", "STASIS POD", C::Alien, 3, P::Cream).solid(P::Cream, [0.0, 0.2, 0.0], [1.4, 0.4, 1.4]).draw(|m| m.cylinder(P::Aether, [0.0, 1.5, 0.0], [0.95, 2.2, 0.95]).cylinder(P::Cream, [0.0, 2.7, 0.0], [1.3, 0.3, 1.3])).cube(P::Cream, [0.0, 1.5, 0.52], [0.7, 2.2, 0.2]).hit(P::Metal, [0.0, 1.6, 0.0], [1.0, 2.4, 1.0]).lamp([0.0, 1.5, -0.9], Some(P::Aether), 28_000.0, 6.0, Flicker::Pulse).done(),
        make("landing_pad", "LANDING PAD", C::Alien, 5, P::Steel).draw(|m| m.cylinder(P::Steel, [0.0, 0.2, 0.0], [9.0, 0.4, 9.0]).cylinder(P::Mustard, [0.0, 0.41, 0.0], [6.0, 0.02, 6.0]).cylinder(P::Dark, [0.0, 0.42, 0.0], [5.4, 0.02, 5.4])).cube(P::Mustard, [-0.9, 0.44, 0.0], [0.5, 0.02, 3.0]).cube(P::Mustard, [0.9, 0.44, 0.0], [0.5, 0.02, 3.0]).cube(P::Mustard, [0.0, 0.44, 0.0], [1.6, 0.02, 0.5]).hit(P::Steel, [0.0, 0.2, 0.0], [8.1, 0.4, 3.6]).hit(P::Steel, [0.0, 0.2, 0.0], [3.6, 0.4, 8.1]).hit(P::Steel, [0.0, 0.2, 0.0], [6.3, 0.4, 6.3]).cube(P::Green, [4.0, 0.46, 0.0], [0.2, 0.1, 0.2]).cube(P::Green, [-4.0, 0.46, 0.0], [0.2, 0.1, 0.2]).cube(P::Green, [0.0, 0.46, 4.0], [0.2, 0.1, 0.2]).cube(P::Green, [0.0, 0.46, -4.0], [0.2, 0.1, 0.2]).lamp([0.0, 1.0, 0.0], Some(P::Green), 20_000.0, 8.0, Flicker::Pulse).done(),
        make("hover_rock", "FLOATING ROCK", C::Alien, 4, P::Rock).draw(|m| m.hull_points(P::Rock, &[[-2.4, 1.0, -1.8], [2.2, 1.0, -2.0], [2.5, 1.0, 1.7], [-2.1, 1.0, 2.2], [0.3, -1.6, 0.2], [-1.2, -0.4, 0.8], [1.3, -0.3, -0.9]]).cube(P::LeafLight, [0.0, 1.02, 0.0], [4.0, 0.08, 3.4])).hit(P::Rock, [0.0, 0.62, 0.0], [4.2, 0.88, 3.6]).hit(P::Rock, [0.0, -0.4, 0.0], [2.0, 1.2, 1.8]).done(),
        make("telescope", "TELESCOPE", C::Alien, 3, P::Navy).drum(P::Steel, [0.0, 0.7, 0.0], [0.6, 1.4, 0.6]).draw(|m| m.cylinder(P::Navy, [0.0, 1.9, -0.3], [0.7, 2.8, 0.7]).rotated([-50.0, 0.0, 0.0]).cylinder(P::Gold, [0.0, 2.75, -1.32], [0.78, 0.2, 0.78]).rotated([-50.0, 0.0, 0.0])).done(),
        make("saucer", "CRASHED SAUCER", C::Alien, 7, P::Metal).draw(|m| m.cylinder(P::Metal, [0.0, 0.9, 0.0], [7.0, 0.7, 7.0]).rotated([0.0, 0.0, 9.0]).cone(P::Metal, [0.15, 1.6, 0.0], [5.0, 0.9, 5.0]).rotated([0.0, 0.0, 9.0]).shard(P::Aether, [0.25, 1.9, 0.0], [1.0, 0.9, 1.0])).hit(P::Metal, [0.0, 0.8, 0.0], [6.2, 1.4, 2.8]).hit(P::Metal, [0.0, 0.8, 0.0], [2.8, 1.4, 6.2]).hit(P::Metal, [0.0, 0.8, 0.0], [4.8, 1.4, 4.8]).hit(P::Metal, [0.2, 1.9, 0.0], [2.2, 1.2, 2.2]).lamp([0.2, 2.9, 0.0], Some(P::Aether), 36_000.0, 9.0, Flicker::Failing).done(),
    ]);
}

fn lights(v: &mut Vec<Prop>) {
    v.extend([
        make("lamp_post", "STREET LAMP", C::Lights, 2, P::Glow).solid(P::Dark, [0.0, 2.0, 0.0], [0.16, 4.0, 0.16]).draw(|m| m.cylinder(P::Dark, [0.0, 0.25, 0.0], [0.36, 0.5, 0.36])).bar(P::Dark, [0.0, 3.8, 0.0], [0.0, 4.0, -0.7], 0.08).cube(P::Dark, [0.0, 3.98, -0.8], [0.3, 0.12, 0.5]).cube(P::Glow, [0.0, 3.9, -0.8], [0.22, 0.05, 0.4]).lamp([0.0, 3.6, -0.8], None, 80_000.0, 13.0, Flicker::Steady).done(),
        make("floodlight", "FLOODLIGHT TOWER", C::Lights, 4, P::White).solid(P::Iron, [0.0, 3.5, 0.0], [0.3, 7.0, 0.3]).solid(P::Dark, [0.0, 0.2, 0.0], [1.4, 0.4, 1.4]).cube(P::Dark, [0.0, 7.0, 0.0], [2.2, 1.0, 0.3]).cube(P::White, [-0.7, 7.0, -0.17], [0.55, 0.75, 0.05]).cube(P::White, [0.0, 7.0, -0.17], [0.55, 0.75, 0.05]).cube(P::White, [0.7, 7.0, -0.17], [0.55, 0.75, 0.05]).lamp([0.0, 6.4, -1.6], None, 190_000.0, 24.0, Flicker::Steady).done(),
        make("work_light", "WORK LIGHT", C::Lights, 2, P::Spark).bar(P::Mustard, [-0.4, 0.0, 0.3], [0.0, 1.4, 0.0], 0.06).bar(P::Mustard, [0.4, 0.0, 0.3], [0.0, 1.4, 0.0], 0.06).bar(P::Mustard, [0.0, 0.0, -0.4], [0.0, 1.4, 0.0], 0.06).cube(P::Dark, [0.0, 1.6, 0.0], [0.6, 0.4, 0.2]).cube(P::Spark, [0.0, 1.6, -0.11], [0.5, 0.3, 0.03]).lamp([0.0, 1.6, -0.6], None, 60_000.0, 11.0, Flicker::Steady).done(),
        make("neon_tube", "NEON TUBE", C::Lights, 1, P::Violet).cube(P::Dark, [0.0, 0.06, 0.0], [2.1, 0.08, 0.14]).cube(P::Violet, [0.0, 0.13, 0.0], [2.0, 0.08, 0.08]).lamp([0.0, 0.5, 0.0], None, 26_000.0, 7.0, Flicker::Buzz).done(),
        make("neon_post", "NEON POST", C::Lights, 2, P::Blue).solid(P::Dark, [0.0, 0.15, 0.0], [0.5, 0.3, 0.5]).solid(P::Blue, [0.0, 1.6, 0.0], [0.14, 2.6, 0.14]).cube(P::Dark, [0.0, 2.95, 0.0], [0.3, 0.12, 0.3]).lamp([0.0, 1.6, 0.4], None, 42_000.0, 8.0, Flicker::Buzz).done(),
        make("floor_strip", "FLOOR LIGHT 4 M", C::Lights, 1, P::Aether).cube(P::Dark, [0.0, 0.02, 0.0], [4.0, 0.04, 0.2]).cube(P::Aether, [0.0, 0.045, 0.0], [3.9, 0.03, 0.1]).lamp([0.0, 0.5, 0.0], None, 22_000.0, 6.0, Flicker::Steady).done(),
        make("ceiling_light", "CEILING LIGHT", C::Lights, 1, P::White).cube(P::Dark, [0.0, -0.04, 0.0], [1.6, 0.08, 0.5]).cube(P::White, [0.0, -0.1, 0.0], [1.5, 0.05, 0.4]).lamp([0.0, -0.5, 0.0], None, 70_000.0, 11.0, Flicker::Steady).done(),
        make("lantern", "LANTERN", C::Lights, 1, P::Glow).cube(P::Iron, [0.0, 0.04, 0.0], [0.34, 0.08, 0.34]).cube(P::Glow, [0.0, 0.25, 0.0], [0.22, 0.3, 0.22]).cube(P::Iron, [0.0, 0.44, 0.0], [0.34, 0.07, 0.34]).lamp([0.0, 0.7, 0.0], None, 30_000.0, 7.0, Flicker::Gutter).done(),
        make("torch", "TORCH", C::Lights, 1, P::Wood).solid(P::Wood, [0.0, 0.8, 0.0], [0.12, 1.6, 0.12]).draw(|m| m.cylinder(P::Iron, [0.0, 1.6, 0.0], [0.26, 0.2, 0.26])).ball(P::Glow, [0.0, 1.78, 0.0], [0.12, 0.2, 0.12]).fire([0.0, 1.85, 0.0], 46_000.0, 9.0).done(),
        make("brazier", "BRAZIER", C::Lights, 2, P::Iron).draw(|m| m.cylinder(P::Iron, [0.0, 0.8, 0.0], [1.1, 0.35, 1.1]).cylinder(P::Glow, [0.0, 0.97, 0.0], [0.85, 0.06, 0.85])).bar(P::Iron, [-0.4, 0.0, -0.4], [-0.2, 0.8, -0.2], 0.09).bar(P::Iron, [0.4, 0.0, -0.4], [0.2, 0.8, -0.2], 0.09).bar(P::Iron, [0.0, 0.0, 0.5], [0.0, 0.8, 0.25], 0.09).hit(P::Iron, [0.0, 0.5, 0.0], [0.9, 1.0, 0.9]).fire([0.0, 1.05, 0.0], 90_000.0, 13.0).done(),
        make("campfire", "CAMPFIRE", C::Lights, 1, P::Wood).bar(P::Wood, [-0.5, 0.05, 0.0], [0.4, 0.3, 0.1], 0.14).bar(P::Wood, [0.5, 0.05, 0.1], [-0.3, 0.3, -0.1], 0.14).bar(P::Wood, [0.0, 0.05, 0.5], [0.0, 0.3, -0.3], 0.14).ball(P::Rock, [0.6, 0.1, 0.3], [0.2, 0.15, 0.2]).ball(P::Rock, [-0.6, 0.1, 0.3], [0.2, 0.15, 0.2]).ball(P::Rock, [0.0, 0.1, -0.7], [0.2, 0.15, 0.2]).ball(P::Glow, [0.0, 0.25, 0.0], [0.2, 0.2, 0.2]).fire([0.0, 0.3, 0.0], 70_000.0, 11.0).done(),
        make("beacon", "WARNING BEACON", C::Lights, 1, P::Red).solid(P::Dark, [0.0, 0.15, 0.0], [0.4, 0.3, 0.4]).draw(|m| m.cylinder(P::Red, [0.0, 0.45, 0.0], [0.28, 0.3, 0.28])).lamp([0.0, 0.8, 0.0], None, 46_000.0, 10.0, Flicker::Pulse).done(),
        make("glow_orb", "GLOWING ORB", C::Lights, 2, P::Aether).ball(P::Aether, [0.0, 0.5, 0.0], [0.4, 0.4, 0.4]).anim(Anim::Bob).lamp([0.0, 0.5, 0.0], None, 60_000.0, 11.0, Flicker::Pulse).done(),
        make("sun_lamp", "BIG WHITE ORB", C::Lights, 4, P::White).ball(P::White, [0.0, 0.0, 0.0], [1.2, 1.2, 1.2]).lamp([0.0, -1.6, 0.0], None, 260_000.0, 30.0, Flicker::Steady).done(),
        make("string_lights", "STRING LIGHTS 6 M", C::Lights, 2, P::Glow).bar(P::Dark, [-3.0, 0.0, 0.0], [-1.0, -0.45, 0.0], 0.03).bar(P::Dark, [-1.0, -0.45, 0.0], [1.0, -0.45, 0.0], 0.03).bar(P::Dark, [1.0, -0.45, 0.0], [3.0, 0.0, 0.0], 0.03).ball(P::Glow, [-2.2, -0.28, 0.0], [0.09, 0.11, 0.09]).ball(P::Coral, [-1.2, -0.5, 0.0], [0.09, 0.11, 0.09]).ball(P::Glow, [0.0, -0.55, 0.0], [0.09, 0.11, 0.09]).ball(P::Aether, [1.2, -0.5, 0.0], [0.09, 0.11, 0.09]).ball(P::Glow, [2.2, -0.28, 0.0], [0.09, 0.11, 0.09]).lamp([0.0, -0.9, 0.0], None, 34_000.0, 9.0, Flicker::Steady).done(),
    ]);
}

fn gameplay(v: &mut Vec<Prop>) {
    v.push(arrow(pad("spawn", "SPAWN POINT", 1, Role::Spawn, P::White), P::White, -0.3, 1.0).done());
    v.push(make("flag_stand", "FLAG STAND", C::Gameplay, 2, P::White).role(Role::Flag).draw(|m| m.cylinder(P::Dark, [0.0, 0.08, 0.0], [2.4, 0.16, 2.4]).cylinder(P::White, [0.0, 0.17, 0.0], [2.0, 0.04, 2.0]).cylinder(P::Metal, [0.0, 0.2, 0.0], [1.6, 0.06, 1.6]).cylinder(P::Dark, [0.0, 0.3, 0.0], [0.4, 0.3, 0.4])).lamp([0.0, 1.2, 0.0], None, 26_000.0, 7.0, Flicker::Pulse).done());
    v.push(make("hill", "HILL MARKER", C::Gameplay, 2, P::Glow).role(Role::Hill).draw(|m| m.cylinder(P::Glow, [0.0, 0.03, 0.0], [1.6, 0.06, 1.6]).cylinder(P::Dark, [0.0, 0.05, 0.0], [1.2, 0.06, 1.2])).cube(P::Glow, [0.0, 0.1, 0.0], [0.5, 0.05, 0.5]).turn([0.0, 45.0, 0.0]).done());
    v.push(pad("core_stand", "HOT CORE STAND", 2, Role::Core, P::Aether).ball(P::Aether, [0.0, 0.8, 0.0], [0.3, 0.3, 0.3]).anim(Anim::Bob).done());
    v.push(make("race_gate", "RACE GATE", C::Gameplay, 2, P::Glow).role(Role::Checkpoint).solid(P::Dark, [-3.0, 2.0, 0.0], [0.4, 4.0, 0.4]).solid(P::Dark, [3.0, 2.0, 0.0], [0.4, 4.0, 0.4]).cube(P::Dark, [0.0, 4.1, 0.0], [6.6, 0.5, 0.4]).cube(P::Glow, [-2.76, 2.0, 0.0], [0.06, 3.8, 0.2]).cube(P::Glow, [2.76, 2.0, 0.0], [0.06, 3.8, 0.2]).cube(P::Glow, [0.0, 3.82, 0.0], [5.4, 0.06, 0.2]).lamp([0.0, 3.2, 0.0], None, 36_000.0, 9.0, Flicker::Steady).done());
    v.push(make("bomb_site", "BOMB SITE", C::Gameplay, 2, P::Red).role(Role::BombSite).cube(P::Red, [0.0, 0.03, -3.0], [6.0, 0.04, 0.2]).cube(P::Red, [0.0, 0.03, 3.0], [6.0, 0.04, 0.2]).cube(P::Red, [-3.0, 0.03, 0.0], [0.2, 0.04, 6.0]).cube(P::Red, [3.0, 0.03, 0.0], [0.2, 0.04, 6.0]).cube(P::Red, [0.0, 0.03, 0.0], [2.4, 0.04, 0.3]).turn([0.0, 45.0, 0.0]).cube(P::Red, [0.0, 0.03, 0.0], [2.4, 0.04, 0.3]).turn([0.0, -45.0, 0.0]).done());
    v.push(pad("weapon_pad", "WEAPON PAD", 3, Role::Weapon, P::Glow).done());
    v.push(pad("ammo_pad", "AMMO PAD", 2, Role::Ammo, P::Spark).done());
    v.push(pad("health_pad", "REPAIR PAD", 2, Role::Health, P::Green).done());
    v.push(pad("shield_pad", "ARMOUR PAD", 3, Role::Shield, P::Blue).done());
    v.push(pad("power_pad", "DOUBLE DAMAGE PAD", 4, Role::Power, P::Red).done());
    v.push(pad("haste_pad", "SPEED PAD", 3, Role::Haste, P::Violet).done());
    v.push(pad("gear_pad", "GRENADE PAD", 2, Role::Gear, P::Coral).done());
    v.push(pad("jump_pad", "JUMP PAD", 2, Role::JumpPad, P::Aether).draw(|m| m.cylinder(P::Aether, [0.0, 0.16, 0.0], [0.8, 0.05, 0.8])).cone(P::Dark, [0.0, 0.24, 0.0], [0.5, 0.16, 0.5]).lamp([0.0, 0.8, 0.0], None, 26_000.0, 6.0, Flicker::Pulse).done());
    v.push(arrow(arrow(pad("cannon", "MAN CANNON", 3, Role::Cannon, P::Mustard).cube(P::Metal, [0.0, 0.4, 0.62], [1.2, 0.7, 0.14]).turn([-25.0, 0.0, 0.0]), P::Glow, -0.35, 1.0), P::Glow, 0.05, 1.0).lamp([0.0, 0.8, 0.0], Some(P::Glow), 26_000.0, 6.0, Flicker::Pulse).done());
    v.push(pad("lift", "GRAVITY LIFT", 3, Role::Lift, P::Blue).cube(P::Blue, [0.6, 1.6, 0.0], [0.04, 2.8, 0.04]).cube(P::Blue, [-0.6, 1.6, 0.0], [0.04, 2.8, 0.04]).cube(P::Blue, [0.0, 1.6, 0.6], [0.04, 2.8, 0.04]).cube(P::Blue, [0.0, 1.6, -0.6], [0.04, 2.8, 0.04]).lamp([0.0, 1.6, 0.0], None, 40_000.0, 8.0, Flicker::Buzz).done());
    v.push(arrow(arrow(arrow(make("booster", "BOOST STRIP", C::Gameplay, 2, P::Violet).role(Role::Booster).cube(P::Dark, [0.0, 0.04, 0.0], [2.0, 0.08, 4.0]), P::Violet, -1.2, 1.8), P::Violet, 0.0, 1.8), P::Violet, 1.2, 1.8).lamp([0.0, 0.6, 0.0], None, 22_000.0, 6.0, Flicker::Buzz).done());
    v.push(pad("teleporter", "TELEPORTER", 3, Role::Teleporter, P::Violet).cube(P::Dark, [-0.75, 1.3, 0.0], [0.16, 2.6, 0.3]).cube(P::Dark, [0.75, 1.3, 0.0], [0.16, 2.6, 0.3]).cube(P::Dark, [0.0, 2.65, 0.0], [1.7, 0.16, 0.3]).cube(P::Violet, [-0.65, 1.3, 0.0], [0.05, 2.5, 0.14]).cube(P::Violet, [0.65, 1.3, 0.0], [0.05, 2.5, 0.14]).cube(P::Violet, [0.0, 2.55, 0.0], [1.3, 0.05, 0.14]).lamp([0.0, 1.4, 0.0], None, 46_000.0, 8.0, Flicker::Buzz).done());
    v.push(make("kill_field", "KILL FIELD 4 X 4", C::Gameplay, 3, P::Red).role(Role::Kill).cube(P::Dark, [0.0, 0.03, 0.0], [4.0, 0.06, 4.0]).cube(P::Red, [0.0, 0.07, -1.5], [3.8, 0.03, 0.12]).cube(P::Red, [0.0, 0.07, -0.5], [3.8, 0.03, 0.12]).cube(P::Red, [0.0, 0.07, 0.5], [3.8, 0.03, 0.12]).cube(P::Red, [0.0, 0.07, 1.5], [3.8, 0.03, 0.12]).lamp([0.0, 0.8, 0.0], None, 34_000.0, 7.0, Flicker::Pulse).done());
}

/// A marked place for one kind of vehicle: `size` is the ground it needs.
fn parking(id: &'static str, name: &'static str, cost: u8, kind: VehicleKind, size: [f32; 2]) -> Prop {
    let (x, z) = (size[0] * 0.5, size[1] * 0.5);
    let flies = matches!(kind, VehicleKind::Scout | VehicleKind::Gunship | VehicleKind::Transport | VehicleKind::Jet);
    let mut pad = make(id, name, C::Vehicles, cost, P::Mustard)
        .role(Role::Vehicle(kind))
        .cube(P::Dark, [0.0, 0.03, 0.0], [size[0], 0.06, size[1]])
        .cube(P::Mustard, [-x + 0.12, 0.07, 0.0], [0.14, 0.03, size[1] - 0.3])
        .cube(P::Mustard, [x - 0.12, 0.07, 0.0], [0.14, 0.03, size[1] - 0.3])
        .cube(P::Mustard, [0.0, 0.07, z - 0.12], [size[0] - 0.3, 0.03, 0.14]);
    if flies {
        // A ring with an H in it, and lights to find it by from above.
        let w = size[0] * 0.17;
        pad = pad
            .cube(P::Mustard, [0.0, 0.07, -z + 0.12], [size[0] - 0.3, 0.03, 0.14])
            .cube(P::Ivory, [-w, 0.075, 0.0], [w * 0.36, 0.03, w * 3.2])
            .cube(P::Ivory, [w, 0.075, 0.0], [w * 0.36, 0.03, w * 3.2])
            .cube(P::Ivory, [0.0, 0.075, 0.0], [w * 2.0, 0.03, w * 0.36]);
        for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            pad = pad.cube(P::Green, [sx * (x - 0.25), 0.12, sz * (z - 0.25)], [0.18, 0.12, 0.18]);
        }
        pad.lamp([0.0, 1.0, -z + 0.4], Some(P::Green), 20_000.0, 7.0, Flicker::Pulse).done()
    } else {
        // Open at the front, with an arrow the way it will drive off, and stops at the back.
        arrow(pad, P::Mustard, -z + 0.9, size[0] * 0.5)
            .cube(P::Ivory, [-x * 0.45, 0.13, z - 0.5], [size[0] * 0.24, 0.16, 0.2])
            .cube(P::Ivory, [x * 0.45, 0.13, z - 0.5], [size[0] * 0.24, 0.16, 0.2])
            .done()
    }
}

fn vehicles(v: &mut Vec<Prop>) {
    v.extend([
        parking("park_jeep", "JEEP", 6, VehicleKind::Jeep, [3.6, 5.6]),
        parking("park_tank", "TANK", 9, VehicleKind::Tank, [5.0, 8.0]),
        parking("park_carrier", "TROOP CARRIER", 9, VehicleKind::Carrier, [4.6, 7.8]),
        parking("park_scout", "SCOUT HELICOPTER", 9, VehicleKind::Scout, [7.0, 7.0]),
        parking("park_gunship", "ATTACK HELICOPTER", 10, VehicleKind::Gunship, [10.0, 10.0]),
        parking("park_transport", "TRANSPORT HELICOPTER", 10, VehicleKind::Transport, [12.0, 14.0]),
        parking("park_jet", "JET", 10, VehicleKind::Jet, [10.0, 13.0]),
    ]);
}

/// More that grows: undergrowth and trees for places the first ones do not suit.
fn wilds(v: &mut Vec<Prop>) {
    let n = C::Nature;
    let spin = |i: usize| i as f32 * 2.399_96;
    let mut willow = make("willow", "WILLOW", n, 3, P::Moss).draw(|m| m.cylinder(P::Wood, [0.0, 1.6, 0.0], [0.6, 3.2, 0.6]).cone(P::Wood, [0.0, 0.35, 0.0], [1.4, 0.8, 1.4])).hit(P::Wood, [0.0, 1.6, 0.0], [0.5, 3.2, 0.5]).ball(P::Moss, [0.0, 4.3, 0.0], [2.1, 1.1, 2.1]);
    for i in 0..16 {
        let (a, r) = (i as f32 * TAU / 16.0, 1.9 + 0.35 * (i % 2) as f32);
        willow = willow.bar(if i % 3 == 0 { P::LeafLight } else { P::Moss }, [a.cos() * r * 0.8, 4.2, a.sin() * r * 0.8], [a.cos() * r, 1.0 + 0.35 * (i % 4) as f32, a.sin() * r], 0.24);
    }
    v.push(willow.done());
    let mut cypress = make("cypress", "CYPRESS", n, 2, P::Leaf).hit(P::Wood, [0.0, 2.5, 0.0], [0.7, 5.0, 0.7]).draw(|m| m.cylinder(P::Wood, [0.0, 0.4, 0.0], [0.24, 0.8, 0.24]));
    for i in 0..5 {
        let y = 1.2 + i as f32 * 1.05;
        let r = [0.52, 0.66, 0.6, 0.45, 0.26][i];
        cypress = cypress.ball(if i % 2 == 0 { P::Leaf } else { P::Shell }, [0.0, y, 0.0], [r, 0.95, r]);
    }
    v.push(cypress.done());
    let mut spruce = make("snow_spruce", "SNOWY SPRUCE", n, 3, P::Leaf).draw(|m| m.cylinder(P::Wood, [0.0, 1.0, 0.0], [0.42, 2.0, 0.42])).hit(P::Wood, [0.0, 1.5, 0.0], [0.4, 3.0, 0.4]);
    for i in 0..6 {
        let (r, y) = (3.2 - i as f32 * 0.5, 1.7 + i as f32 * 0.95);
        spruce = spruce.cone(P::Leaf, [0.0, y, 0.0], [r, 1.5, r]).cone(P::Frost, [0.0, y + 0.22, 0.0], [r * 0.72, 1.2, r * 0.72]);
    }
    v.push(spruce.done());
    let mut fern = make("fern", "FERNS", C::Undergrowth, 1, P::Leaf);
    for i in 0..11 {
        let (a, r) = (spin(i), 0.5 + 0.06 * (i % 4) as f32);
        let paint = if i % 3 == 0 { P::LeafLight } else { P::Leaf };
        fern = fern.bar(paint, [0.0, 0.05, 0.0], [a.cos() * r * 0.6, 0.62, a.sin() * r * 0.6], 0.09).bar(paint, [a.cos() * r * 0.6, 0.62, a.sin() * r * 0.6], [a.cos() * r * 1.35, 0.36, a.sin() * r * 1.35], 0.12);
    }
    v.push(fern.done());
    let mut grass = make("tall_grass", "TALL GRASS", C::Undergrowth, 1, P::LeafLight);
    for i in 0..26 {
        let (a, r) = (spin(i), 0.16 * (i as f32).sqrt());
        let tip = 0.55 + 0.09 * (i % 5) as f32;
        grass = grass.bar([P::LeafLight, P::Moss, P::Leaf][i % 3], [a.cos() * r, 0.0, a.sin() * r], [a.cos() * (r + 0.14), tip, a.sin() * (r + 0.14)], 0.045);
    }
    v.push(grass.done());
    let mut bamboo = make("bamboo", "BAMBOO", C::Undergrowth, 2, P::LeafLight).hit(P::Wood, [0.0, 1.6, 0.0], [0.9, 3.2, 0.9]);
    for i in 0..9 {
        let (a, r, h) = (spin(i), 0.19 * (i as f32).sqrt(), 4.2 + 0.45 * (i % 4) as f32);
        let (x, z) = (a.cos() * r, a.sin() * r);
        let top = [x * 1.9, h, z * 1.9];
        bamboo = bamboo.bar(if i % 2 == 0 { P::LeafLight } else { P::Moss }, [x, 0.0, z], top, 0.11).ball(P::Leaf, top, [0.5, 0.24, 0.5]).ball(P::LeafLight, [x * 1.6, h * 0.72, z * 1.6], [0.38, 0.16, 0.38]);
    }
    v.push(bamboo.done());
    let mut lilies = make("lily_pads", "LILY PADS", C::Undergrowth, 1, P::Moss);
    for i in 0..8 {
        let (a, r) = (spin(i), 0.6 * (i as f32).sqrt());
        let (x, z, w) = (a.cos() * r, a.sin() * r, 0.7 + 0.12 * (i % 3) as f32);
        lilies = lilies.draw(|m| m.cylinder(if i % 2 == 0 { P::Moss } else { P::Leaf }, [x, 0.03, z], [w, 0.04, w]));
        if i % 3 == 1 {
            lilies = lilies.ball(P::Rose, [x, 0.14, z], [0.14, 0.1, 0.14]).ball(P::Mustard, [x, 0.2, z], [0.05, 0.05, 0.05]);
        }
    }
    v.push(lilies.done());
    let mut brush = make("dry_brush", "DRY BRUSH", C::Undergrowth, 1, P::Tan);
    for i in 0..14 {
        let (a, up) = (spin(i), 0.35 + 0.12 * (i % 4) as f32);
        brush = brush.bar(if i % 3 == 0 { P::Wood } else { P::Tan }, [0.0, 0.03, 0.0], [a.cos() * 0.6, up, a.sin() * 0.6], 0.04).bar(P::Tan, [a.cos() * 0.4, up * 0.7, a.sin() * 0.4], [a.cos() * 0.5 + 0.15, up + 0.12, a.sin() * 0.5 - 0.1], 0.03);
    }
    v.push(brush.done());
    let mut basalt = make("basalt_columns", "BASALT COLUMNS", n, 3, P::Basalt);
    for i in 0..9 {
        let (a, r) = (spin(i), 0.6 * (i as f32).sqrt());
        let h = 3.4 - 0.28 * i as f32;
        basalt = basalt.drum(P::Basalt, [a.cos() * r, h * 0.5, a.sin() * r], [1.1, h, 1.1]);
    }
    v.push(basalt.done());
}

/// Houses and walls of straw, logs, mud and stone.
fn villages(v: &mut Vec<Prop>) {
    /// Four walls with a doorway in the front (-Z), a size wide and deep, `h` high.
    fn room(m: Make, wall: P, frame: P, w: f32, d: f32, h: f32) -> Make {
        const THICK: f32 = 0.3;
        const DOOR: f32 = 1.4;
        const DOOR_HIGH: f32 = 2.2;
        let side = (w - DOOR) * 0.5;
        let front = -d * 0.5 + THICK * 0.5;
        m.solid(wall, [0.0, h * 0.5, -front], [w, h, THICK])
            .solid(wall, [-w * 0.5 + THICK * 0.5, h * 0.5, 0.0], [THICK, h, d - THICK * 2.0])
            .solid(wall, [w * 0.5 - THICK * 0.5, h * 0.5, 0.0], [THICK, h, d - THICK * 2.0])
            .solid(wall, [-(DOOR + side) * 0.5, h * 0.5, front], [side, h, THICK])
            .solid(wall, [(DOOR + side) * 0.5, h * 0.5, front], [side, h, THICK])
            .solid(wall, [0.0, (h + DOOR_HIGH) * 0.5, front], [DOOR, h - DOOR_HIGH, THICK])
            .cube(frame, [-DOOR * 0.5, DOOR_HIGH * 0.5, front], [0.12, DOOR_HIGH, THICK + 0.1])
            .cube(frame, [DOOR * 0.5, DOOR_HIGH * 0.5, front], [0.12, DOOR_HIGH, THICK + 0.1])
            .cube(frame, [0.0, DOOR_HIGH, front], [DOOR + 0.4, 0.16, THICK + 0.1])
    }
    /// A pitched roof along X over it; what is walked on is a slope each side.
    fn pitched(m: Make, paint: P, w: f32, d: f32, y: f32, rise: f32) -> Make {
        let (x, z) = (w * 0.5 + 0.4, d * 0.5 + 0.5);
        m.draw(|m| m.hull_points(paint, &[[-x, y - 0.1, -z], [x, y - 0.1, -z], [-x, y - 0.1, z], [x, y - 0.1, z], [-x, y + 0.2, -z], [x, y + 0.2, -z], [-x, y + 0.2, z], [x, y + 0.2, z], [-x + 0.3, y + rise, 0.0], [x - 0.3, y + rise, 0.0]]))
            .hit(paint, [0.0, y + 0.1, 0.0], [w + 0.6, 0.3, d + 0.8])
            .hit(paint, [0.0, y + rise * 0.45, 0.0], [w, rise * 0.6, d * 0.5])
    }
    let w = C::Walls;
    v.push(pitched(room(make("cottage", "THATCHED COTTAGE", w, 8, P::Ivory), P::Ivory, P::Walnut, 7.0, 6.0, 2.8), P::Thatch, 7.0, 6.0, 2.8, 2.4).cube(P::Walnut, [-2.2, 1.5, -3.02], [0.9, 0.9, 0.08]).cube(P::Glow, [-2.2, 1.5, -3.05], [0.7, 0.7, 0.06]).cube(P::Walnut, [2.2, 1.5, -3.02], [0.9, 0.9, 0.08]).cube(P::Glow, [2.2, 1.5, -3.05], [0.7, 0.7, 0.06]).solid(P::Cobble, [2.6, 4.2, 1.2], [0.8, 3.0, 0.8]).lamp([0.0, 2.3, 0.0], Some(P::Glow), 40_000.0, 8.0, Flicker::Gutter).done());
    v.push(pitched(room(make("log_cabin", "LOG CABIN", w, 8, P::Logs), P::Logs, P::Oak, 6.4, 6.0, 2.7), P::Slate, 6.4, 6.0, 2.7, 1.9).solid(P::Planks, [0.0, 0.08, -3.8], [6.4, 0.16, 1.6]).solid(P::Oak, [-2.9, 1.35, -4.4], [0.2, 2.7, 0.2]).solid(P::Oak, [2.9, 1.35, -4.4], [0.2, 2.7, 0.2]).cube(P::Shell, [0.0, 2.75, -4.0], [6.8, 0.12, 1.5]).lamp([0.0, 2.2, 0.0], Some(P::Glow), 40_000.0, 8.0, Flicker::Gutter).done());
    let mut adobe = room(make("adobe_house", "MUD-WALLED HOUSE", w, 8, P::Adobe), P::Adobe, P::Wood, 6.6, 6.0, 3.0).solid(P::Adobe, [0.0, 3.1, 0.0], [6.6, 0.24, 6.0]);
    for (at, size) in [([0.0, 3.5, 2.85], [6.6, 0.6, 0.3]), ([0.0, 3.5, -2.85], [6.6, 0.6, 0.3]), ([-3.15, 3.5, 0.0], [0.3, 0.6, 5.4]), ([3.15, 3.5, 0.0], [0.3, 0.6, 5.4])] {
        adobe = adobe.solid(P::Adobe, at, size);
    }
    for i in 0..6 {
        adobe = adobe.bar(P::Wood, [-2.75 + i as f32 * 1.1, 2.75, -3.4], [-2.75 + i as f32 * 1.1, 2.75, 3.4], 0.16);
    }
    v.push(adobe.cube(P::Awning, [0.0, 2.45, -3.7], [2.4, 0.06, 1.4]).turn([14.0, 0.0, 0.0]).lamp([0.0, 2.4, 0.0], Some(P::Glow), 36_000.0, 8.0, Flicker::Steady).done());
    let wall = |id, name, paint: P, cap: P, h: f32, t: f32| make(id, name, C::Walls, 2, paint).solid(paint, [0.0, h * 0.5, 0.0], [4.0, h, t]).cube(cap, [0.0, h, 0.0], [4.06, 0.14, t + 0.14]).cube(cap, [0.0, 0.08, 0.0], [4.04, 0.16, t + 0.08]);
    v.push(wall("stone_wall", "FIELDSTONE WALL 4 M", P::Cobble, P::Moss, 1.1, 0.6).ball(P::Moss, [1.2, 1.08, 0.1], [0.6, 0.12, 0.3]).ball(P::Moss, [-1.4, 0.2, -0.3], [0.5, 0.25, 0.16]).done());
    v.push(wall("marble_wall", "MARBLE WALL 4 M", P::Marble, P::Ivory, 3.0, 0.4).done());
    v.push(wall("mud_wall", "MUD WALL 4 M", P::Adobe, P::Tan, 2.4, 0.5).done());
    let mut palisade = make("palisade", "PALISADE 4 M", w, 2, P::Wood).hit(P::Wood, [0.0, 1.6, 0.0], [4.0, 3.2, 0.34]);
    for i in 0..11 {
        let (x, h) = (-1.82 + i as f32 * 0.364, 2.9 + 0.12 * (i % 3) as f32);
        palisade = palisade.draw(|m| m.cylinder(P::Wood, [x, h * 0.5, 0.0], [0.36, h, 0.36]).cone(P::Planks, [x, h + 0.2, 0.0], [0.36, 0.42, 0.36]));
    }
    v.push(palisade.cube(P::Walnut, [0.0, 0.9, 0.2], [4.0, 0.14, 0.1]).cube(P::Walnut, [0.0, 2.2, 0.2], [4.0, 0.14, 0.1]).done());
    let t = C::Town;
    let mut well = make("well", "VILLAGE WELL", t, 2, P::Cobble);
    for i in 0..8 {
        let a = i as f32 * TAU / 8.0;
        well = well.cube(P::Cobble, [a.cos() * 0.8, 0.45, a.sin() * 0.8], [0.62, 0.9, 0.62]);
    }
    v.push(well.hit(P::Cobble, [0.0, 0.45, 0.0], [2.0, 0.9, 2.0]).draw(|m| m.cylinder(P::Dark, [0.0, 0.7, 0.0], [1.3, 0.05, 1.3])).solid(P::Oak, [-0.95, 1.4, 0.0], [0.16, 2.8, 0.16]).solid(P::Oak, [0.95, 1.4, 0.0], [0.16, 2.8, 0.16]).bar(P::Wood, [-0.9, 1.9, 0.0], [0.9, 1.9, 0.0], 0.18).bar(P::Tan, [0.0, 1.9, 0.0], [0.0, 1.2, 0.0], 0.05).draw(|m| m.cylinder(P::Oak, [0.0, 1.05, 0.0], [0.36, 0.36, 0.36]).hull_points(P::Thatch, &[[-1.3, 2.7, -0.9], [1.3, 2.7, -0.9], [-1.3, 2.7, 0.9], [1.3, 2.7, 0.9], [-1.1, 3.5, 0.0], [1.1, 3.5, 0.0]])).done());
    v.push(make("stone_lantern", "STONE LANTERN", C::Lights, 2, P::Cobble).solid(P::Cobble, [0.0, 0.12, 0.0], [0.9, 0.24, 0.9]).drum(P::Cobble, [0.0, 0.7, 0.0], [0.34, 1.0, 0.34]).cube(P::Cobble, [0.0, 1.25, 0.0], [0.8, 0.14, 0.8]).cube(P::Glow, [0.0, 1.5, 0.0], [0.4, 0.36, 0.4]).cube(P::Cobble, [-0.24, 1.5, -0.24], [0.1, 0.4, 0.1]).cube(P::Cobble, [0.24, 1.5, -0.24], [0.1, 0.4, 0.1]).cube(P::Cobble, [-0.24, 1.5, 0.24], [0.1, 0.4, 0.1]).cube(P::Cobble, [0.24, 1.5, 0.24], [0.1, 0.4, 0.1]).cone(P::Slate, [0.0, 1.95, 0.0], [1.3, 0.55, 1.3]).lamp([0.0, 1.5, 0.0], None, 34_000.0, 9.0, Flicker::Gutter).done());
    let mut column = make("marble_column", "MARBLE COLUMN", t, 2, P::Marble).solid(P::Marble, [0.0, 0.15, 0.0], [1.3, 0.3, 1.3]).drum(P::Marble, [0.0, 2.2, 0.0], [0.8, 3.8, 0.8]).solid(P::Marble, [0.0, 4.3, 0.0], [1.3, 0.35, 1.3]);
    for i in 0..10 {
        let a = i as f32 * TAU / 10.0;
        column = column.bar(P::Ivory, [a.cos() * 0.4, 0.32, a.sin() * 0.4], [a.cos() * 0.4, 4.1, a.sin() * 0.4], 0.07);
    }
    v.push(column.done());
    v.push(make("broken_column", "BROKEN COLUMN", t, 2, P::Marble).solid(P::Marble, [0.0, 0.15, 0.0], [1.3, 0.3, 1.3]).drum(P::Marble, [0.0, 0.9, 0.0], [0.8, 1.3, 0.8]).ball(P::Marble, [0.1, 1.55, 0.0], [0.34, 0.24, 0.34]).draw(|m| m.cylinder(P::Marble, [1.7, 0.42, 0.4], [0.8, 1.6, 0.8]).rotated([0.0, 25.0, 90.0])).hit(P::Marble, [1.7, 0.4, 0.4], [1.6, 0.8, 0.9]).ball(P::Moss, [0.5, 0.3, -0.5], [0.4, 0.14, 0.3]).done());
    v.push(make("rowing_boat", "ROWING BOAT", t, 2, P::Oak).draw(|m| m.hull_points(P::Oak, &[[-0.5, 0.0, -1.2], [0.5, 0.0, -1.2], [-0.5, 0.0, 1.3], [0.5, 0.0, 1.3], [-0.8, 0.5, -1.0], [0.8, 0.5, -1.0], [-0.75, 0.5, 1.6], [0.75, 0.5, 1.6], [0.0, 0.62, -2.2]])).cube(P::Walnut, [0.0, 0.52, 0.3], [1.3, 0.04, 2.3]).cube(P::Planks, [0.0, 0.58, -0.4], [1.5, 0.08, 0.32]).cube(P::Planks, [0.0, 0.58, 0.8], [1.5, 0.08, 0.32]).bar(P::Planks, [-1.6, 0.4, 0.2], [0.7, 0.75, 0.4], 0.07).bar(P::Planks, [1.6, 0.4, 0.5], [-0.7, 0.75, 0.3], 0.07).hit(P::Wood, [0.0, 0.3, 0.0], [1.4, 0.6, 3.4]).done());
    let mut jetty = make("jetty", "JETTY 8 M", C::Floors, 2, P::Planks).hit(P::Planks, [0.0, 0.1, 0.0], [2.4, 0.2, 8.0]);
    for i in 0..14 {
        jetty = jetty.cube(if i % 4 == 1 { P::Oak } else { P::Planks }, [0.0, 0.14, -3.72 + i as f32 * 0.572], [2.4, 0.1, 0.5]);
    }
    for z in [-3.6, 0.0, 3.6] {
        jetty = jetty.solid(P::Wood, [-1.2, -0.4, z], [0.24, 2.2, 0.24]).solid(P::Wood, [1.2, -0.4, z], [0.24, 2.2, 0.24]);
    }
    v.push(jetty.cube(P::Wood, [-0.9, 0.02, 0.0], [0.16, 0.16, 8.0]).cube(P::Wood, [0.9, 0.02, 0.0], [0.16, 0.16, 8.0]).done());
}

/// Things tall or odd enough to find your way by.
fn landmarks(v: &mut Vec<Prop>) {
    let d = C::Industry;
    let mut mill = make("windmill", "WINDMILL", C::Town, 10, P::Ivory).draw(|m| m.hull_points(P::Ivory, &ring_points(8, 2.8, 0.0, 1.9, 8.0)).cone(P::Thatch, [0.0, 9.0, 0.0], [4.6, 2.2, 4.6]))
        .hit(P::Concrete, [0.0, 4.0, 0.0], [4.2, 8.0, 4.2]).cube(P::Walnut, [0.0, 1.1, -2.6], [1.2, 2.2, 0.3]).cube(P::Glow, [0.0, 4.6, -2.15], [0.7, 0.8, 0.2]).bar(P::Walnut, [0.0, 7.6, -1.6], [0.0, 7.6, -2.9], 0.34);
    for i in 0..4 {
        let a = i as f32 * TAU / 4.0 + 0.4;
        let (c, s) = (a.cos(), a.sin());
        mill = mill.bar(P::Oak, [0.0, 7.6, -2.8], [c * 5.4, 7.6 + s * 5.4, -2.8], 0.16);
        for k in 0..6 {
            let (r, w) = (1.4 + k as f32 * 0.75, 0.95);
            mill = mill.bar(P::Linen, [c * r, 7.6 + s * r, -2.78], [c * r - s * w, 7.6 + s * r + c * w, -2.78], 0.3);
        }
    }
    v.push(mill.lamp([0.0, 3.0, -3.4], Some(P::Glow), 40_000.0, 10.0, Flicker::Steady).done());
    let mut turbine = make("wind_turbine", "WIND TURBINE", d, 8, P::Ivory).draw(|m| m.hull_points(P::Ivory, &ring_points(10, 1.1, 0.0, 0.55, 24.0))).hit(P::Metal, [0.0, 12.0, 0.0], [1.5, 24.0, 1.5]).solid(P::Concrete, [0.0, 0.15, 0.0], [4.0, 0.3, 4.0]).cube(P::Ivory, [0.0, 24.4, 0.3], [1.2, 1.2, 3.2]).ball(P::Ivory, [0.0, 24.4, -1.6], [0.6, 0.6, 0.7]).cube(P::Red, [0.0, 25.1, 1.4], [0.2, 0.25, 0.2]);
    for i in 0..3 {
        let a = i as f32 * TAU / 3.0 + 0.5;
        turbine = turbine.bar(P::Ivory, [0.0, 24.4, -1.7], [a.cos() * 4.0, 24.4 + a.sin() * 4.0, -1.7], 0.5).bar(P::Ivory, [a.cos() * 3.9, 24.4 + a.sin() * 3.9, -1.7], [a.cos() * 10.0, 24.4 + a.sin() * 10.0, -1.7], 0.28);
    }
    v.push(turbine.lamp([0.0, 25.8, 1.4], Some(P::Red), 60_000.0, 12.0, Flicker::Pulse).done());
    v.push(make("pump_jack", "PUMP JACK", d, 5, P::Rust).solid(P::Concrete, [0.0, 0.15, 0.0], [2.4, 0.3, 7.0]).bar(P::Rust, [-0.8, 0.3, 0.8], [0.0, 4.0, 0.0], 0.26).bar(P::Rust, [0.8, 0.3, 0.8], [0.0, 4.0, 0.0], 0.26).bar(P::Rust, [-0.8, 0.3, -0.8], [0.0, 4.0, 0.0], 0.26).bar(P::Rust, [0.8, 0.3, -0.8], [0.0, 4.0, 0.0], 0.26).bar(P::Mustard, [0.0, 3.6, 2.9], [0.0, 4.7, -3.0], 0.44).draw(|m| m.hull_points(P::Mustard, &[[-0.25, 5.4, -3.1], [0.25, 5.4, -3.1], [-0.25, 3.4, -3.3], [0.25, 3.4, -3.3], [-0.25, 4.5, -3.8], [0.25, 4.5, -3.8]]).cylinder(P::Metal, [0.0, 0.7, -3.4], [0.5, 1.2, 0.5])).bar(P::Dark, [0.0, 3.6, -3.55], [0.0, 1.2, -3.4], 0.07).solid(P::Teal, [0.0, 1.0, 2.6], [1.3, 1.5, 1.5]).cube(P::Iron, [-0.85, 1.6, 2.6], [0.3, 2.2, 0.9]).cube(P::Iron, [0.85, 1.6, 2.6], [0.3, 2.2, 0.9]).hit(P::Metal, [0.0, 1.6, 0.0], [1.5, 2.6, 1.5]).done());
    let mut light = make("lighthouse", "LIGHTHOUSE", C::Town, 10, P::Ivory).hit(P::Concrete, [0.0, 7.0, 0.0], [4.0, 14.0, 4.0]);
    for i in 0..5 {
        let (y, r) = (i as f32 * 2.7, 2.7 - 0.2 * i as f32);
        light = light.draw(|m| m.hull_points(if i % 2 == 0 { P::Ivory } else { P::Coral }, &ring_points(12, r, y, r - 0.2, y + 2.7)));
    }
    light = light.draw(|m| m.cylinder(P::Dark, [0.0, 13.6, 0.0], [4.6, 0.25, 4.6]).cylinder(P::Glow, [0.0, 14.6, 0.0], [1.5, 1.6, 1.5]).cone(P::Coral, [0.0, 16.1, 0.0], [3.2, 1.4, 3.2])).cube(P::Walnut, [0.0, 1.1, -2.62], [1.2, 2.2, 0.25]);
    for i in 0..10 {
        let a = i as f32 * TAU / 10.0;
        light = light.bar(P::Iron, [a.cos() * 2.15, 13.7, a.sin() * 2.15], [a.cos() * 2.15, 14.6, a.sin() * 2.15], 0.07);
    }
    v.push(light.lamp([0.0, 14.6, -2.2], Some(P::Glow), 400_000.0, 40.0, Flicker::Steady).done());
    let mut hangar = make("hangar", "OPEN HANGAR 16 X 14", C::Walls, 10, P::Steel).hit(P::Metal, [-7.7, 2.0, 0.0], [0.6, 4.0, 14.0]).hit(P::Metal, [7.7, 2.0, 0.0], [0.6, 4.0, 14.0]).solid(P::Steel, [0.0, 2.2, 6.9], [15.4, 4.4, 0.2]);
    const RIBS: usize = 10;
    let rib = |i: usize| {
        let a = TAU * 0.5 * i as f32 / RIBS as f32;
        (-a.cos() * 7.8, a.sin() * 7.2)
    };
    for i in 0..RIBS {
        let ((ax, ay), (bx, by)) = (rib(i), rib(i + 1));
        hangar = hangar.draw(|m| m.hull_points(if i % 2 == 0 { P::Steel } else { P::Olive }, &[[ax, ay, -7.0], [bx, by, -7.0], [ax, ay, 7.0], [bx, by, 7.0], [ax * 1.03, ay + 0.2, -7.0], [bx * 1.03, by + 0.2, -7.0], [ax * 1.03, ay + 0.2, 7.0], [bx * 1.03, by + 0.2, 7.0]]));
        // (Boxes under the vault, one a rib: enough to stop shots and to stand on.)
        if (1..RIBS - 1).contains(&i) {
            hangar = hangar.hit(P::Metal, [(ax + bx) * 0.5, (ay + by) * 0.5 + 0.1, 0.0], [(bx - ax).abs(), (by - ay).abs().max(0.3), 14.0]);
        }
    }
    v.push(hangar.cube(P::Glow, [-3.0, 6.0, 0.0], [0.3, 0.1, 6.0]).cube(P::Glow, [3.0, 6.0, 0.0], [0.3, 0.1, 6.0]).lamp([0.0, 5.6, 0.0], Some(P::Glow), 160_000.0, 18.0, Flicker::Steady).done());
    v.push(make("fuel_pump", "FUEL PUMP", d, 2, P::Coral).solid(P::Concrete, [0.0, 0.1, 0.0], [1.6, 0.2, 1.0]).solid(P::Coral, [0.0, 1.0, 0.0], [0.9, 1.6, 0.6]).cube(P::Screen, [0.0, 1.4, -0.31], [0.6, 0.4, 0.04]).cube(P::White, [0.0, 1.95, 0.0], [1.0, 0.3, 0.5]).bar(P::Rubber, [0.5, 1.3, 0.0], [0.75, 0.5, 0.1], 0.07).bar(P::Rubber, [0.75, 0.5, 0.1], [0.5, 0.9, -0.2], 0.07).lamp([0.0, 2.3, 0.0], Some(P::White), 24_000.0, 7.0, Flicker::Steady).done());
}

/// The corners of a tapering round body: `n` sided, from radius `r0` at `y0` to `r1` at `y1`.
fn ring_points(n: usize, r0: f32, y0: f32, r1: f32, y1: f32) -> Vec<V> {
    (0..n * 2).map(|i| {
        let a = (i % n) as f32 * TAU / n as f32;
        let (r, y) = if i < n { (r0, y0) } else { (r1, y1) };
        [a.cos() * r, y, a.sin() * r]
    }).collect()
}
