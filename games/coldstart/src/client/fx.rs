//! Sparks, smoke, flames, tracers, dust in the lamp's beam and ash out of the sky: loose triangles in
//! two meshes, one that is light and one that is in the way of it.

use super::{Play, easel::{Easel, key}, sky::Eye};
use crate::data::stuff::Element;
use bevy::{light::NotShadowCaster, prelude::*};
use crate::sim::world::train;
use oz_core::{model::{BlockModel, Paint}, rng::Rng};
use oz_engine::{art::redraw, lod::AsItIs, pace::Worth};

/// In so many pieces a beam of light is drawn.
const BEAM_PIECES: u32 = 12;
/// The most of each sort there are at once, at each level of detail.
const MOST: [usize; 3] = [500, 1100, 2000];
/// How many flakes of ash there are, at each level.
const ASH: [usize; 3] = [90, 220, 420];
/// One in so many flakes is asked again at a time what is under it.
const ASH_ASKS: usize = 12;
/// The light of snow in the air.
const SNOW_DUST: [f32; 3] = [0.34, 0.36, 0.41];
/// The box round the eye they fall in, in metres.
const ASH_BOX: Vec3 = Vec3::new(22.0, 10.0, 22.0);
/// How wide a pixel is, about, for each metre off.
const PIXEL: f32 = 0.0011;

#[derive(Clone, Copy)]
struct Bit {
    at: Vec3,
    vel: Vec3,
    age: f32,
    long: f32,
    size: f32,
    grows: f32,
    falls: f32,
    rgb: [f32; 3],
    /// It is drawn out along the way it goes, by so many seconds of it.
    streak: f32,
    glows: bool,
}

/// A line of light that is gone at once.
#[derive(Clone, Copy)]
struct Line {
    a: Vec3,
    b: Vec3,
    age: f32,
    long: f32,
    wide: f32,
    rgb: [f32; 3],
}

/// A ring that runs outward.
#[derive(Clone, Copy)]
struct Hoop {
    at: Vec3,
    /// Two ways across it.
    across: [Vec3; 2],
    age: f32,
    long: f32,
    reach: f32,
    rgb: [f32; 3],
}

/// Something solid that flies, bounces and comes to rest.
struct Piece {
    at: Vec3,
    vel: Vec3,
    turn: Quat,
    spin: Vec3,
    size: Vec3,
    round: bool,
    paint: Paint,
    age: f32,
    long: f32,
    /// Smoke comes from it while it is in the air.
    smokes: bool,
}

/// The most of those there are, at each level of detail, and how many holes are left in walls.
const PIECES: [usize; 3] = [24, 60, 110];
const HOLES: usize = 70;
/// Seconds the light of an edge stays in the air, and how far it may go between two places.
const EDGE_STAYS: f32 = 0.11;
const EDGE_BREAKS: f32 = 0.5;
/// Seconds a hole stays.
const HOLE_STAYS: f32 = 40.0;

#[derive(Component)]
pub struct Cloud {
    glows: bool,
}

#[derive(Resource)]
pub struct Fx {
    bits: Vec<Bit>,
    lines: Vec<Line>,
    /// Where an edge has been: its end, a place nearer the hand, how old, and in what light.
    edges: Vec<(Vec3, Vec3, f32, [f32; 3])>,
    /// The flakes, and how high what lies under each of them is.
    ash: Vec<(Vec3, f32)>,
    hoops: Vec<Hoop>,
    pieces: Vec<Piece>,
    /// Where a wall was hit, which way it looks, how large and how old.
    holes: Vec<(Vec3, Vec3, f32, f32)>,
    rng: Rng,
    owed: f32,
    /// Lights far off and beams, asked for anew every frame.
    stars: Vec<(Vec3, f32, [f32; 3])>,
    beams: Vec<(Vec3, Vec3, f32, [f32; 3])>,
    /// Flashes of light: where, what colour, how bright, and seconds left of how many.
    pub flashes: Vec<(Vec3, [f32; 3], f32, f32, f32)>,
}

impl Default for Fx {
    fn default() -> Self {
        Self { bits: Vec::new(), lines: Vec::new(), edges: Vec::new(), ash: Vec::new(), hoops: Vec::new(), pieces: Vec::new(), holes: Vec::new(), rng: Rng::new(77), owed: 0.0, stars: Vec::new(), beams: Vec::new(), flashes: Vec::new() }
    }
}

impl Fx {
    /// Whether to make one this frame, for something that makes `many` a frame on average.
    pub fn due(&mut self, many: f32) -> usize {
        let whole = many.floor();
        whole as usize + usize::from(self.rng.chance(many - whole))
    }
    fn round(&mut self) -> Vec3 {
        Vec3::new(self.rng.range(-1.0, 1.0), self.rng.range(-1.0, 1.0), self.rng.range(-1.0, 1.0))
    }
    /// A ring round a way: along the ground, if that is up.
    pub fn hoop(&mut self, at: Vec3, way: Vec3, reach: f32, long: f32, rgb: [f32; 3]) {
        let (a, b) = way.normalize_or(Vec3::Y).any_orthonormal_pair();
        self.hoops.push(Hoop { at, across: [a, b], age: 0.0, long, reach, rgb });
    }
    /// Pieces of something that came apart.
    pub fn pieces(&mut self, at: Vec3, way: Vec3, many: usize, big: f32, paints: &[Paint], smokes: bool) {
        for i in 0..many {
            let vel = way + self.round() * 2.8 + Vec3::Y * self.rng.range(1.0, 4.2);
            let size = Vec3::new(self.rng.range(0.05, 0.20), self.rng.range(0.03, 0.10), self.rng.range(0.06, 0.24)) * big;
            let (turn, spin) = (Quat::from_scaled_axis(self.round() * 3.0), self.round() * 13.0);
            let long = self.rng.range(4.0, 8.0);
            let at = at + self.round() * 0.25 * big;
            self.pieces.push(Piece { at, vel, turn, spin, size, round: false, paint: paints[i % paints.len().max(1)], age: 0.0, long, smokes: smokes && i % 3 == 0 });
        }
    }
    /// An empty case out of a gun.
    pub fn casing(&mut self, at: Vec3, vel: Vec3, turn: Quat, long: f32, paint: Paint) {
        let vel = vel + self.round() * 0.35;
        let spin = self.round() * 22.0;
        self.pieces.push(Piece { at, vel, turn, spin, size: Vec3::new(0.011, long, 0.011), round: true, paint, age: 0.0, long: 3.5, smokes: false });
    }
    pub fn hole(&mut self, at: Vec3, normal: Vec3, size: f32) {
        if self.holes.len() >= HOLES { self.holes.remove(0); }
        self.holes.push((at + normal * 0.012, normal, size, 0.0));
    }
    /// Something worth having has come to light: a burst of its colour.
    pub fn shows_up(&mut self, at: Vec3, rgb: [f32; 3], how: f32) {
        self.sparks(at, Vec3::Y * 1.5, (10.0 + 14.0 * how) as usize, rgb, 2.6 + how);
        self.hoop(at, Vec3::Y, 0.7 + 0.8 * how, 0.55, rgb.map(|c| c * 2.5));
        self.flash(at + Vec3::Y * 0.3, rgb, 0.5 + 0.5 * how, 0.3);
        self.mote(at, rgb, 6.0 + 10.0 * how);
    }
    /// A column of light round somebody who has grown.
    pub fn rises(&mut self, feet: Vec3, rgb: [f32; 3]) {
        for i in 0..4 { self.hoop(feet + Vec3::Y * (0.1 + i as f32 * 0.55), Vec3::Y, 1.6 - 0.25 * i as f32, 0.5 + 0.2 * i as f32, rgb.map(|c| c * 3.0)) }
        for _ in 0..46 {
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let (r, up, long) = (self.rng.range(0.6, 1.2), self.rng.range(1.2, 4.0), self.rng.range(0.6, 1.5));
            self.bits.push(Bit { at: feet + Vec3::new(a.sin() * r, 0.0, a.cos() * r), vel: Vec3::Y * up, age: 0.0, long, size: 0.018, grows: -0.4, falls: -0.6, rgb: rgb.map(|c| c * 4.0), streak: 0.06, glows: true });
        }
        self.flash(feet + Vec3::Y, rgb, 1.6, 0.7);
    }
    pub fn sparks(&mut self, at: Vec3, way: Vec3, many: usize, rgb: [f32; 3], fast: f32) {
        for _ in 0..many {
            let vel = (way * 0.8 + self.round()) * fast * self.rng.range(0.3, 1.0);
            let long = self.rng.range(0.15, 0.55);
            self.bits.push(Bit { at, vel, age: 0.0, long, size: 0.018, grows: -0.5, falls: 9.0, rgb: rgb.map(|c| c * 5.0), streak: 0.03, glows: true });
        }
    }
    pub fn smoke(&mut self, at: Vec3, size: f32, dark: f32, many: f32) {
        for _ in 0..self.due(many) {
            let vel = Vec3::Y * self.rng.range(0.4, 1.0) + self.round() * 0.22;
            let long = self.rng.range(0.9, 2.2);
            let g = 0.09 * (1.0 - dark) + 0.02;
            self.bits.push(Bit { at, vel, age: 0.0, long, size, grows: 1.8, falls: -0.12, rgb: [g, g, g * 1.1], streak: 0.0, glows: false });
        }
    }
    pub fn dust(&mut self, at: Vec3, size: f32, many: f32) {
        for _ in 0..self.due(many) {
            let vel = Vec3::Y * self.rng.range(0.2, 0.8) + self.round() * 0.8;
            let long = self.rng.range(0.5, 1.3);
            self.bits.push(Bit { at, vel, age: 0.0, long, size, grows: 2.6, falls: 0.3, rgb: [0.11, 0.09, 0.075], streak: 0.0, glows: false });
        }
    }
    /// What feet and wheels throw up: white from snow, brown from earth, and from a road nothing, unless
    /// something slides over it.
    pub fn thrown_up(&mut self, from: Paint, at: Vec3, size: f32, many: f32, slides: bool) {
        match from {
            Paint::White | Paint::Snow | Paint::Haze => { let first = self.bits.len(); self.dust(at, size, many); for b in &mut self.bits[first..] { b.rgb = SNOW_DUST } }
            Paint::Slate | Paint::Concrete | Paint::Planks | Paint::Tile | Paint::Carpet | Paint::Lino | Paint::Oak | Paint::Metal | Paint::Steel | Paint::Glass | Paint::Aether => if slides { self.smoke(at, size, 0.3, many * 0.5) },
            _ => self.dust(at, size, many),
        }
    }
    /// The wind that runs before the black, from the north: dust low over the ground, scraps of paper, and sparks out of every
    /// fire it has put out. `hard` goes from 0 to 1.
    pub fn gale(&mut self, eye: Vec3, hard: f32, dt: f32) {
        /// So many bits a second at its hardest, metres round the eye they come from, and metres a second they go.
        const MANY: f32 = 260.0;
        const ROUND: f32 = 13.0;
        const FAST: (f32, f32) = (7.0, 27.0);
        for _ in 0..self.due(dt * MANY * hard * hard) {
            let at = eye + Vec3::new(self.rng.range(-ROUND, ROUND), self.rng.range(-1.6, 3.2), self.rng.range(-ROUND * 1.6, 2.0));
            let vel = Vec3::new(self.rng.range(-1.6, 1.6), self.rng.range(-0.5, 1.3), (FAST.0 + (FAST.1 - FAST.0) * hard) * self.rng.range(0.7, 1.1));
            let long = self.rng.range(0.5, 1.1);
            self.bits.push(match self.rng.below(12) {
                0 | 1 => Bit { at, vel, age: 0.0, long, size: self.rng.range(0.03, 0.07), grows: 0.0, falls: 0.6, rgb: [0.30, 0.27, 0.22], streak: 0.0, glows: false },
                2 => Bit { at, vel, age: 0.0, long, size: 0.013, grows: -0.2, falls: 0.2, rgb: [5.0, 1.3, 0.35], streak: 0.03, glows: true },
                _ => Bit { at, vel, age: 0.0, long, size: self.rng.range(0.02, 0.10), grows: 1.2, falls: 0.3, rgb: [0.085, 0.068, 0.062], streak: 0.02, glows: false },
            });
        }
    }
    pub fn flame(&mut self, at: Vec3, wide: f32, dt: f32) {
        for _ in 0..self.due(dt * 46.0) {
            let off = self.round() * wide * Vec3::new(1.0, 0.1, 1.0) * 0.6;
            let long = self.rng.range(0.25, 0.75);
            let hot = self.rng.range(0.5, 1.0);
            self.bits.push(Bit { at: at + off, vel: Vec3::new(-off.x * 1.2, self.rng.range(0.9, 2.2), -off.z * 1.2), age: 0.0, long, size: wide * self.rng.range(0.2, 0.42), grows: -0.8, falls: -0.6, rgb: [2.8 * hot, 0.85 * hot * hot, 0.13 * hot], streak: 0.04, glows: true });
        }
        if self.rng.chance(dt * 7.0) {
            let vel = Vec3::new(self.rng.range(-0.4, 0.4), self.rng.range(1.2, 2.6), self.rng.range(-0.4, 0.4));
            self.bits.push(Bit { at: at + Vec3::Y * 0.3, vel, age: 0.0, long: self.rng.range(1.0, 2.6), size: 0.014, grows: 0.0, falls: -0.3, rgb: [5.0, 1.8, 0.4], streak: 0.02, glows: true });
        }
        for _ in 0..self.due(dt * 3.0) { self.smoke(at + Vec3::Y * 0.9, wide * 0.5, 0.6, 1.0) }
    }
    pub fn mote(&mut self, at: Vec3, rgb: [f32; 3], many: f32) {
        for _ in 0..self.due(many) {
            let off = self.round() * 0.3;
            self.bits.push(Bit { at: at + off, vel: Vec3::Y * 0.25, age: 0.0, long: 1.6, size: 0.011, grows: 0.0, falls: 0.0, rgb: rgb.map(|c| c * 1.6), streak: 0.0, glows: true });
        }
    }
    pub fn ill(&mut self, mid: Vec3, wide: f32, tall: f32, e: Element, dt: f32) {
        let off = self.round() * Vec3::new(wide, tall * 0.4, wide);
        match e {
            Element::Fire => self.flame(mid + off, 0.22, dt * 1.4),
            Element::Shock => for _ in 0..self.due(dt * 22.0) { let a = mid + off; let b = a + self.round() * 0.45; self.lines.push(Line { a, b, age: 0.0, long: 0.07, wide: 0.012, rgb: [1.6, 3.2, 6.0] }) },
            Element::Acid => for _ in 0..self.due(dt * 14.0) { self.bits.push(Bit { at: mid + off, vel: Vec3::ZERO, age: 0.0, long: 0.7, size: 0.035, grows: -0.3, falls: 5.0, rgb: [0.5, 2.2, 0.3], streak: 0.02, glows: true }) },
            Element::Frost => for _ in 0..self.due(dt * 14.0) { self.bits.push(Bit { at: mid + off, vel: Vec3::Y * 0.3, age: 0.0, long: 0.9, size: 0.03, grows: 0.0, falls: 0.4, rgb: [0.8, 1.6, 2.2], streak: 0.0, glows: true }) },
            Element::None => {}
        }
    }
    /// A light that no fog hides, so large, for this frame.
    pub fn star(&mut self, at: Vec3, size: f32, rgb: [f32; 3]) {
        self.stars.push((at, size, rgb));
    }
    /// A beam of light, so wide at its far end, for this frame.
    pub fn beam(&mut self, a: Vec3, b: Vec3, wide: f32, rgb: [f32; 3]) {
        self.beams.push((a, b, wide, rgb));
    }
    pub fn flash(&mut self, at: Vec3, rgb: [f32; 3], power: f32, long: f32) {
        if self.flashes.len() < 12 { self.flashes.push((at, rgb, power, long, long)) }
    }
    /// A rocket goes up from under there, and opens.
    pub fn firework(&mut self, at: Vec3, bright: f32) {
        const INKS: [[f32; 3]; 6] = [[1.0, 0.62, 0.22], [1.0, 0.25, 0.42], [0.35, 0.9, 1.0], [0.6, 1.0, 0.4], [0.85, 0.5, 1.0], [1.0, 0.92, 0.7]];
        let n = self.rng.below(INKS.len());
        let (a, b) = (INKS[n], INKS[(n + 1 + self.rng.below(INKS.len() - 1)) % INKS.len()]);
        self.lines.push(Line { a: at - Vec3::Y * 13.0, b: at, age: 0.0, long: 0.35, wide: 0.05, rgb: [3.0, 2.2, 1.2] });
        for (rgb, many, fast) in [(a, 130, 9.0), (b, 70, 5.0)] {
            for _ in 0..many {
                let way = self.round().normalize_or(Vec3::Y);
                let vel = way * fast * self.rng.range(0.85, 1.05);
                let long = self.rng.range(1.1, 2.1);
                self.bits.push(Bit { at, vel, age: 0.0, long, size: 0.07, grows: -0.5, falls: 3.2, rgb: rgb.map(|c| c * 6.0), streak: 0.09, glows: true });
            }
        }
        self.flash(at, a, 6.0 * bright, 0.7);
    }
    pub fn tracer(&mut self, a: Vec3, b: Vec3, e: Element, thick: f32) {
        let rgb = if e == Element::None { [3.6, 2.3, 1.0] } else { e.rgb().map(|c| c * 3.6) };
        self.lines.push(Line { a, b, age: 0.0, long: 0.09, wide: 0.011 * thick, rgb });
    }
    /// A blade is there now: between this place and the last one it leaves a sheet of light.
    pub fn edge(&mut self, end: Vec3, near: Vec3, e: Element, bright: f32) {
        let rgb = if e == Element::None { [0.55, 0.62, 0.72] } else { e.rgb() };
        self.edges.push((end, near, 0.0, rgb.map(|c| c * bright)));
    }
    /// The blow is over: the next one leaves a sheet of its own.
    pub fn edge_ends(&mut self) {
        if let Some(e) = self.edges.last_mut() { e.2 = e.2.max(EDGE_STAYS * 0.999) }
    }
    /// `soft` is wood and cloth, `metal` rings and throws more sparks, and keeps no hole: it may drive off.
    pub fn struck(&mut self, at: Vec3, normal: Vec3, soft: bool, metal: bool) {
        if metal { self.sparks(at, normal, 14, [1.0, 0.82, 0.5], 6.0); self.flash(at + normal * 0.15, [1.0, 0.8, 0.5], 0.3, 0.05); return }
        if !soft { self.sparks(at, normal, 7, [1.0, 0.7, 0.35], 4.5); self.flash(at + normal * 0.15, [1.0, 0.7, 0.4], 0.18, 0.05) }
        self.hole(at, normal, if soft { 0.028 } else { 0.036 });
        self.pieces(at + normal * 0.05, normal * 1.6, 2, 0.22, &[if soft { Paint::Oak } else { Paint::Concrete }], false);
        self.dust(at + normal * 0.05, 0.05, 3.0);
    }
    pub fn blast(&mut self, at: Vec3, reach: f32, e: Element) {
        let rgb = if e == Element::None { Element::Fire.rgb() } else { e.rgb() };
        let many = (reach * 9.0) as usize;
        self.sparks(at, Vec3::Y, many, rgb, reach * 3.4);
        for _ in 0..many / 2 {
            let vel = self.round() * reach * 1.6;
            let long = self.rng.range(0.15, 0.4);
            self.bits.push(Bit { at: at + vel * 0.05, vel, age: 0.0, long, size: reach * 0.16, grows: -0.6, falls: -1.0, rgb: rgb.map(|c| c * 3.4), streak: 0.0, glows: true });
        }
        for _ in 0..many / 3 { let p = at + self.round() * reach * 0.4; self.smoke(p, reach * 0.16, 0.7, 1.0) }
        self.flash(at + Vec3::Y * 0.5, rgb, 4.0, 0.35);
        self.hoop(at + Vec3::Y * 0.15, Vec3::Y, reach * 1.5, 0.32, rgb.map(|c| c * 3.0));
        self.hoop(at + Vec3::Y * 0.3, Vec3::Y, reach * 0.9, 0.5, rgb.map(|c| c * 1.4));
        self.pieces(at + Vec3::Y * 0.3, Vec3::Y * 3.0, (reach * 3.0) as usize, 1.0, &[Paint::Burnt, Paint::Rock, Paint::Rust], true);
    }
    /// One of them comes apart: plates, sparks and what was in it.
    pub fn falls_apart(&mut self, at: Vec3, way: Vec3, big: f32, paints: &[Paint]) {
        self.sparks(at, Vec3::Y, (22.0 * big) as usize, [1.0, 0.62, 0.25], 5.5);
        self.pieces(at, way, (9.0 * big) as usize, big.sqrt(), paints, true);
        self.hoop(at, (way + Vec3::Y).normalize_or(Vec3::Y), 1.1 * big, 0.22, [3.0, 1.7, 0.7]);
        for _ in 0..(6.0 * big) as usize {
            let vel = self.round() * 2.6 + Vec3::Y * 2.2;
            self.bits.push(Bit { at, vel, age: 0.0, long: 1.0, size: 0.045, grows: 0.0, falls: 11.0, rgb: [0.12, 0.10, 0.09], streak: 0.0, glows: false });
        }
        self.smoke(at, 0.2 * big, 0.8, 3.0);
        self.flash(at, [1.0, 0.62, 0.3], 0.9, 0.16);
    }
}

pub fn set_up(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    for glows in [true, false] {
        let mut mesh = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, oz_engine::art::KEEP_FOR_BOUNDS);
        redraw(&mut mesh, Vec::new(), Vec::new());
        let m = materials.add(StandardMaterial { base_color: Color::WHITE, unlit: true, fog_enabled: !glows, cull_mode: None, alpha_mode: if glows { AlphaMode::Add } else { AlphaMode::Blend }, depth_bias: if glows { 2000.0 } else { 1000.0 }, ..default() });
        commands.spawn((Cloud { glows }, Mesh3d(meshes.add(mesh)), MeshMaterial3d(m), AsItIs, NotShadowCaster, bevy::camera::visibility::NoFrustumCulling, Transform::default()));
    }
}

pub fn draw(time: Res<Time>, play: Res<Play>, eye: Res<Eye>, worth: Res<Worth>, mut fx: ResMut<Fx>, clouds: Query<(&Cloud, &Mesh3d)>, mut meshes: ResMut<Assets<Mesh>>) {
    let fx = &mut *fx;
    let dt = time.delta_secs().min(0.05);
    let level = worth.level.min(2);
    fx.owed += dt;
    for b in &mut fx.bits {
        b.age += dt;
        b.vel.y -= b.falls * dt;
        b.vel *= 1.0 - 0.9 * dt;
        b.at += b.vel * dt;
    }
    fx.bits.retain(|b| b.age < b.long);
    let over = fx.bits.len().saturating_sub(MOST[level]);
    if over > 0 { fx.bits.drain(..over); }
    for l in &mut fx.lines { l.age += dt }
    fx.lines.retain(|l| l.age < l.long);
    for e in &mut fx.edges { e.2 += dt }
    fx.edges.retain(|e| e.2 < EDGE_STAYS);
    for h in &mut fx.hoops { h.age += dt }
    fx.hoops.retain(|h| h.age < h.long);
    for h in &mut fx.holes { h.3 += dt }
    fx.holes.retain(|h| h.3 < HOLE_STAYS);
    for f in &mut fx.flashes { f.3 -= dt }
    fx.flashes.retain(|f| f.3 > 0.0);
    // Ash comes down for ever, and only where there is no roof over it.
    let ash = if play.game.is_some() { ASH[level] } else { 0 };
    while fx.ash.len() < ash { let p = fx.round() * ASH_BOX + eye.at; fx.ash.push((p, f32::NEG_INFINITY)) }
    let turn = time.elapsed().as_millis() as usize / 8;
    fx.ash.truncate(ash);
    let now = time.elapsed_secs();
    for (i, (p, dry)) in fx.ash.iter_mut().enumerate() {
        let f = i as f32;
        *p += Vec3::new(0.35 + 0.3 * (now * 0.7 + f).sin(), -0.38 - 0.2 * (f * 0.7).sin().abs(), 0.3 * (now * 0.9 + f * 1.3).cos()) * dt;
        let d = *p - eye.at;
        let there = eye.at + (d + ASH_BOX).rem_euclid(ASH_BOX * 2.0) - ASH_BOX;
        let new = there.distance_squared(*p) > 1.0;
        *p = there;
        // They drift slowly: what is under them is looked up when they come, and now and then.
        if (new || *dry == f32::NEG_INFINITY || (i + turn).is_multiple_of(ASH_ASKS)) && let Some(g) = &play.game { *dry = g.places.dry_below(p.x, p.z) }
    }
    let (right, up) = (eye.turn * Vec3::X, eye.turn * Vec3::Y);
    // What has a roof of its own and moves about.
    let shells: Vec<(Vec3, Quat, Vec3)> = play.game.as_ref().map(|g| {
        let near = |at: Vec3| at.distance_squared(eye.at) < ASH_BOX.length_squared();
        let cars = g.cars.iter().filter(|c| near(c.at)).map(|c| { let half = c.half() * Vec3::new(1.0, 1.3, 1.0); (c.at + Vec3::Y * half.y, c.lies().turned(), half) });
        cars.chain(train::near(eye.at, g.clock).filter(|w| near(w.0)).map(|w| (w.0, Quat::IDENTITY, train::WAGON))).collect()
    }).unwrap_or_default();
    for (cloud, mesh) in &clouds {
        let Some(mut mesh) = meshes.get_mut(&mesh.0) else { continue };
        let (mut at, mut ink) = (Vec::new(), Vec::new());
        let drawn = std::cell::RefCell::new((&mut at, &mut ink));
        let corner = |p: Vec3, c: [f32; 4]| { let mut d = drawn.borrow_mut(); d.0.push(p.to_array()); d.1.push(c) };
        let quad = |p: [Vec3; 4], c: [f32; 4]| for i in [0, 1, 2, 0, 2, 3] { corner(p[i], c) };
        for b in fx.bits.iter().filter(|b| b.glows == cloud.glows) {
            let k = b.age / b.long;
            let s = b.size * (1.0 + b.grows * k).max(0.05);
            let fade = if b.glows { 1.0 - k * k } else { (1.0 - k) * (k * 8.0).min(1.0) * 0.34 };
            let c = if b.glows { [b.rgb[0] * fade, b.rgb[1] * fade, b.rgb[2] * fade, 1.0] } else { [b.rgb[0], b.rgb[1], b.rgb[2], fade] };
            if b.streak > 0.0 {
                let long = b.vel * b.streak;
                let side = long.cross(b.at - eye.at).normalize_or(right) * s;
                quad([b.at - side, b.at + side, b.at + side * 0.3 + long, b.at - side * 0.3 + long], c);
                // Something short is still as high as it is wide.
                let up = up * s;
                quad([b.at - up, b.at + right * s, b.at + up, b.at - right * s], c);
            } else {
                // Six corners rather than four: smoke is not square.
                let (r, u) = (right * s, up * s);
                quad([b.at - r, b.at - r * 0.5 - u * 0.87, b.at + r * 0.5 - u * 0.87, b.at + r], c);
                quad([b.at + r, b.at + r * 0.5 + u * 0.87, b.at - r * 0.5 + u * 0.87, b.at - r], c);
            }
        }
        if cloud.glows {
            for h in &fx.hoops {
                let k = h.age / h.long;
                let (r, wide) = (h.reach * (1.0 - (1.0 - k).powi(3)), 0.16 * h.reach * (1.0 - k));
                let c = h.rgb.map(|c| c * (1.0 - k).powi(2) * 0.5);
                let on = |i: usize, r: f32| { let a = i as f32 / 28.0 * std::f32::consts::TAU; h.at + (h.across[0] * a.sin() + h.across[1] * a.cos()) * r };
                for i in 0..28 { quad([on(i, r), on(i + 1, r), on(i + 1, (r - wide).max(0.0)), on(i, (r - wide).max(0.0))], [c[0], c[1], c[2], 1.0]) }
            }
            let mut sheet: Vec<(Vec3, [f32; 4])> = Vec::new();
            for two in fx.edges.windows(2) {
                let (a, b) = (two[0], two[1]);
                if a.0.distance(b.0) > EDGE_BREAKS { continue }
                let k = (1.0 - b.2 / EDGE_STAYS).max(0.0).powi(2);
                // Bright along the edge, and nothing toward the hand.
                let (ka, kb) = ((1.0 - a.2 / EDGE_STAYS).max(0.0).powi(2), k);
                let lit = |k: f32| [b.3[0] * k, b.3[1] * k, b.3[2] * k, 1.0];
                sheet.extend([(a.0, lit(ka)), (a.1, lit(0.0)), (b.1, lit(0.0)), (a.0, lit(ka)), (b.1, lit(0.0)), (b.0, lit(kb))]);
            }
            for (p, c) in sheet { corner(p, c) }
            for l in &fx.lines {
                let k = 1.0 - l.age / l.long;
                let side = (l.b - l.a).cross(l.a - eye.at).normalize_or(right) * l.wide * k;
                let c = [l.rgb[0] * k, l.rgb[1] * k, l.rgb[2] * k, 1.0];
                quad([l.a - side * 0.3, l.a + side * 0.3, l.b + side, l.b - side], c);
            }
            for (at, size, c) in fx.stars.drain(..) {
                let (r, u, c) = (right * size, up * size, [c[0], c[1], c[2], 1.0]);
                quad([at - r, at - r * 0.5 - u * 0.87, at + r * 0.5 - u * 0.87, at + r], c);
                quad([at + r, at + r * 0.5 + u * 0.87, at - r * 0.5 + u * 0.87, at - r], c);
            }
            for (a, b, wide, c) in fx.beams.drain(..) {
                let side = (b - a).cross(a - eye.at).normalize_or(right) * wide;
                // Fainter the further it goes, a piece at a time.
                let to = |n: u32| { let t = n as f32 / BEAM_PIECES as f32; (a + (b - a) * t, side * (0.1 + 0.9 * t)) };
                for n in 0..BEAM_PIECES {
                    let ((p, s), (q, r), k) = (to(n), to(n + 1), (1.0 - n as f32 / BEAM_PIECES as f32).powf(1.4));
                    quad([p - s, p + s, q + r, q - r], [c[0] * k, c[1] * k, c[2] * k, 1.0]);
                }
            }
        } else {
            for (at, normal, size, age) in &fx.holes {
                let (r, u) = normal.any_orthonormal_pair();
                let (r, u) = (r * *size, u * *size);
                quad([*at - r, *at - u, *at + r, *at + u], [0.008, 0.007, 0.008, 0.9 * (HOLE_STAYS - age).min(1.0)]);
            }
            for (i, (p, dry)) in fx.ash.iter().enumerate() {
                if p.y < *dry || shells.iter().any(|(mid, turn, half)| (turn.inverse() * (*p - *mid)).abs().cmplt(*half).all()) { continue }
                let d = p.distance(eye.at);
                let s = 0.009 + 0.006 * ((i * 7) % 5) as f32 / 5.0;
                // Never thinner than a pixel, or it twinkles: paler instead.
                let wide = s.max(d * PIXEL);
                let ink = 0.8 * (s / wide).powi(2) * ((ASH_BOX.x - 1.0 - d) / 5.0).clamp(0.0, 1.0) * ((ASH_BOX.y - (p.y - eye.at.y).abs()) / 2.0).clamp(0.0, 1.0);
                if ink < 0.01 { continue }
                let a = now * (1.0 + (i % 3) as f32) + i as f32;
                let (r, u) = ((right * a.cos() + up * a.sin()) * wide, (up * a.cos() - right * a.sin()) * wide);
                let g = 0.05 + 0.10 * play.grey;
                quad([*p - r, *p - u, *p + r, *p + u], [g, g * 0.95, g, ink]);
            }
        }
        redraw(&mut mesh, at, ink);
    }
}

/// What flies about, where it is now.
pub fn scatter(time: Res<Time>, play: Res<Play>, worth: Res<Worth>, eye: Res<Eye>, mut fx: ResMut<Fx>, mut easel: ResMut<Easel>, mut meshes: ResMut<Assets<Mesh>>) {
    let Some(game) = &play.game else { return };
    let dt = time.delta_secs().min(0.05);
    let mut all = std::mem::take(&mut fx.pieces);
    let over = all.len().saturating_sub(PIECES[worth.level.min(2)]);
    all.drain(..over);
    all.retain_mut(|p| {
        p.age += dt;
        let still = p.vel == Vec3::ZERO;
        if !still {
            p.vel.y -= 15.0 * dt;
            p.at += p.vel * dt;
            p.turn = Quat::from_scaled_axis(p.spin * dt) * p.turn;
            let floor = game.places.support(p.at + Vec3::Y * 0.3, 0.02, 0.4) + p.size.min_element() * 0.5;
            if p.at.y < floor {
                p.at.y = floor;
                if p.vel.y < -1.2 { p.vel = Vec3::new(p.vel.x * 0.55, -p.vel.y * 0.36, p.vel.z * 0.55); p.spin *= 0.6 } else { p.vel = Vec3::ZERO }
            }
        }
        p.age < p.long
    });
    for (i, p) in all.iter().enumerate() {
        if p.at.distance(eye.at) > 45.0 { continue }
        if p.smokes && p.vel != Vec3::ZERO { fx.smoke(p.at, 0.05, 0.6, dt * 26.0) }
        // At the end it sinks away rather than being gone at once.
        let left = ((p.long - p.age) * 2.0).min(1.0);
        let (paint, round) = (p.paint, p.round);
        easel.light(&mut meshes, key(("piece", i)), key(("piece", paint, round)), Transform { translation: p.at, rotation: p.turn, scale: p.size * left }, || if round { BlockModel::new().cylinder(paint, [0.0; 3], [1.0; 3]) } else { BlockModel::new().cube(paint, [0.0; 3], [1.0; 3]) });
    }
    fx.pieces = all;
}
