//! The eye, and the dark it looks into: an ember where the sun was, fog, and what little light there
//! is of either.

use super::Play;
use crate::sim::body::look;
use bevy::{light::{CascadeShadowConfigBuilder, NotShadowCaster}, post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter}, prelude::*};
use oz_core::{noise::{fbm, hash3}, rng::Rng};
use oz_engine::{art::MeshBuilder, eye::WorldEye, lod::AsItIs, pace::Worth, retro::Retro};
use std::f32::consts::TAU;

/// Where the world is looked at from.
#[derive(Resource)]
pub struct Eye {
    pub at: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
    /// How far one sees before the fog has everything.
    pub far: f32,
    pub turn: Quat,
}

impl Default for Eye {
    fn default() -> Self {
        Self { at: Vec3::Y * 2.0, yaw: 0.0, pitch: 0.0, roll: 0.0, fov: 72.0, far: 120.0, turn: Quat::IDENTITY }
    }
}

impl Eye {
    pub fn dir(&self) -> Vec3 {
        look(self.yaw, self.pitch)
    }
    /// Where a place is in the picture, from 0 to 1 across and down, if it is ahead.
    pub fn on_screen(&self, at: Vec3, aspect: f32) -> Option<Vec2> {
        let p = self.turn.inverse() * (at - self.at);
        if p.z > -0.1 {
            return None;
        }
        let t = (self.fov.to_radians() / 2.0).tan();
        Some(Vec2::new(p.x / -p.z / (t * aspect) * 0.5 + 0.5, 0.5 - p.y / -p.z / t * 0.5))
    }
}

/// What was the sun.
#[derive(Component)]
pub struct Ember;
/// The lamp on somebody's head.
#[derive(Component)]
pub struct HeadLamp;
/// The dome everything is under.
#[derive(Component)]
pub struct Dome;

/// The ember as it is seen.
#[derive(Component)]
pub struct Sun;
/// The green that hangs there on some nights.
#[derive(Component)]
pub struct Curtains;
/// The morning that comes back, a little more with each step of the great fire.
#[derive(Component)]
pub struct Morning;
/// The face of the ember itself.
#[derive(Component)]
pub struct Disc;
/// Haze in front of the sky: along the edge of the world always, over all of it when there is fog.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Veil { Edge, Whole }

/// Where the ember hangs: low, and it does not move.
pub const EMBER: Vec3 = Vec3::new(-0.62, 0.20, -0.76);
/// How grey it is once the day is there.
const BY_DAY: f32 = 0.9;
/// The far away on the morning it is all for, and how fast a morning comes, in shares a second.
const MORNING: [f32; 3] = [0.46, 0.33, 0.30];
const DAWNS: f32 = 0.35;
/// How much faster it comes in a film, where nobody has the time.
const HURRIED: f32 = 5.0;
/// How much of it there is at most until the last step is taken: that one has to be seen.
const BEFORE_IT: f32 = 0.5;
/// Sorted by this and not by where their middle happens to be: the sky first, smoke, then sparks.
const SKY_FIRST: f32 = -1000.0;
/// Before the lights in the sky, and over the stars.
const VEIL_FIRST: f32 = SKY_FIRST - 10.0;
/// Metres to the dome.
const DOME: f32 = 300.0;
/// The haze over the edge of the world has the sky altogether up to the first, and none of it from the
/// second on (sines of the height): a hill or a tower far off ends in it and not in front of the stars.
const VEIL: (f32, f32) = (0.26, 0.72);
/// Metres of land there are at the least behind where the fog has everything.
const LAND_BEYOND: f32 = 12.0;
/// How much of the ember comes through where it is as thick as fog.
const THROUGH_FOG: f32 = 0.10;
/// How much of the straight up fog has.
const FOG_ABOVE: f32 = 0.98;

pub fn set_up(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    commands.insert_resource(GlobalAmbientLight { color: Color::srgb(0.5, 0.6, 0.9), brightness: 40.0, ..default() });
    commands.spawn((
        Ember, DirectionalLight { color: Color::srgb(1.0, 0.50, 0.26), illuminance: 0.0, shadow_maps_enabled: false, ..default() },
        CascadeShadowConfigBuilder { num_cascades: 2, maximum_distance: 70.0, first_cascade_far_bound: 16.0, ..default() }.build(), Transform::from_translation(EMBER + Vec3::Y * 0.42).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        WorldEye { rows: 0, detail: None }, bevy::camera::Hdr, Projection::Perspective(PerspectiveProjection { fov: 1.2, near: 0.03, far: 380.0, ..default() }),
        Bloom { intensity: 0.24, low_frequency_boost: 0.5, high_pass_frequency: 0.8, prefilter: BloomPrefilter { threshold: 1.1, threshold_softness: 0.4 }, composite_mode: BloomCompositeMode::Additive, ..Bloom::NATURAL },
        Retro { levels: 255.0, strength: 0.0, grain: 0.018, ..default() }, DistanceFog { color: Color::BLACK, falloff: FogFalloff::Linear { start: 4.0, end: 120.0 }, ..default() }, Transform::default(),
    )).with_children(|eye| {
        // Not ahead of the eye, or it is inside whatever one leans on. Its size keeps what is near from burning out.
        eye.spawn((HeadLamp, SpotLight { intensity: 0.0, range: 46.0, radius: LAMP_SIZE, inner_angle: 0.05, outer_angle: 0.62, color: Color::srgb(1.0, 0.9, 0.72), shadow_maps_enabled: false, shadow_depth_bias: 0.05, ..default() }, LAMP_SITS.looking_at(LAMP_SITS.translation + Vec3::new(0.0, -LAMP_NODS, -1.0), Vec3::Y)));
    });
    let sky = materials.add(StandardMaterial { base_color: Color::WHITE, unlit: true, fog_enabled: false, cull_mode: None, ..default() });
    commands.spawn((Dome, Mesh3d(meshes.add(dome())), MeshMaterial3d(sky), AsItIs, NotShadowCaster, Transform::default()));
    for it in [Veil::Edge, Veil::Whole] {
        let haze = materials.add(StandardMaterial { base_color: Color::NONE, unlit: true, fog_enabled: false, cull_mode: None, alpha_mode: AlphaMode::Blend, depth_bias: VEIL_FIRST, ..default() });
        commands.spawn((Dome, Sun, it, Mesh3d(meshes.add(veil(it))), MeshMaterial3d(haze), AsItIs, NotShadowCaster, Transform::default()));
    }
    let curtain = materials.add(StandardMaterial { base_color: Color::BLACK, unlit: true, fog_enabled: false, cull_mode: None, alpha_mode: AlphaMode::Add, depth_bias: SKY_FIRST, ..default() });
    commands.spawn((Dome, Sun, Curtains, Mesh3d(meshes.add(curtains())), MeshMaterial3d(curtain), AsItIs, NotShadowCaster, Transform::default()));
    let morning_light = materials.add(StandardMaterial { base_color: Color::BLACK, unlit: true, fog_enabled: false, cull_mode: None, alpha_mode: AlphaMode::Add, depth_bias: SKY_FIRST, ..default() });
    commands.spawn((Dome, Sun, Morning, Mesh3d(meshes.add(morning())), MeshMaterial3d(morning_light), AsItIs, NotShadowCaster, Transform::default()));
    let red = materials.add(StandardMaterial { base_color: Color::linear_rgb(1.9, 3.9, 0.8), unlit: true, fog_enabled: false, cull_mode: None, alpha_mode: AlphaMode::Add, depth_bias: SKY_FIRST, ..default() });
    commands.spawn((Dome, Sun, Disc, Mesh3d(meshes.add(ember())), MeshMaterial3d(red), AsItIs, NotShadowCaster, Transform::default()));
}

/// The colour of the far away, and of the sky over it, for how much of the grey there is (0 at
/// night, 1 in the grey hours).
pub fn haze(grey: f32) -> LinearRgba {
    let (night, day) = (Vec3::new(0.0075, 0.011, 0.020), Vec3::new(0.058, 0.053, 0.073));
    let c = night.lerp(day, grey);
    LinearRgba::rgb(c.x, c.y, c.z)
}

/// Stars, the ember in its haze, and cloud across it. In white: the material dims it.
fn dome() -> Mesh {
    let mut m = MeshBuilder::default();
    let mut face = |a: Vec3, b: Vec3, c: Vec3, tint: &dyn Fn(Vec3) -> (oz_core::model::Paint, f32)| {
        for p in [a, b, c] {
            let (paint, t) = tint(p);
            m.corner(p * DOME, -p, paint, t);
        }
    };
    use oz_core::model::Paint as P;
    let ember = EMBER.normalize();
    let (across, up) = (48, 14);
    let at = |i: usize, k: usize| { let (a, e) = (i as f32 / across as f32 * TAU, (k as f32 / up as f32).powf(1.4) * 1.5 - 0.06); Vec3::new(a.cos() * e.cos(), e.sin(), a.sin() * e.cos()) };
    let sky = |p: Vec3| {
        let near = p.dot(ember).max(0.0);
        let cloud = 0.65 + 0.35 * fbm(3, p.x / (p.y + 0.35) * 1.6, p.z / (p.y + 0.35) * 1.6, 4);
        (P::White, (0.030 * (1.0 - p.y).max(0.0).powi(5) + 0.0035 + 0.05 * near.powi(24)) * cloud)
    };
    for k in 0..up {
        for i in 0..across {
            let (a, b, c, d) = (at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k + 1));
            face(a, b, c, &sky);
            face(a, c, d, &sky);
        }
    }
    let mut rng = Rng::new(41);
    for i in 0..520 {
        let p = Vec3::new(rng.range(-1.0, 1.0), rng.range(0.10, 1.0), rng.range(-1.0, 1.0)).normalize();
        if p.dot(ember) > 0.93 {
            continue;
        }
        let s = 0.0016 + 0.0022 * hash3(i, 1, 1).powi(4);
        let (u, v) = (p.any_orthonormal_vector() * s, p.cross(p.any_orthonormal_vector()) * s);
        let tint = |_: Vec3| (if i % 5 == 0 { P::Aether } else { P::White }, 0.15 + 0.9 * hash3(i, 2, 2).powi(3));
        let q = p * 0.98;
        face(q - u, q + v, q + u, &tint);
        face(q - u, q + u, q - v, &tint);
    }
    m.build()
}

/// The haze in front of the sky, in white: how much of it there is, is in its alpha.
fn veil(it: Veil) -> Mesh {
    use bevy::mesh::PrimitiveTopology;
    const ACROSS: usize = 40;
    const UP: usize = 16;
    let ember = EMBER.normalize();
    let (mut at, mut colors) = (Vec::new(), Vec::new());
    let ring = |i: usize, k: usize| {
        let (a, e) = (i as f32 / ACROSS as f32 * TAU, (k as f32 / UP as f32).powf(1.3) * 1.63 - 0.12);
        let p = Vec3::new(a.cos() * e.cos(), e.sin(), a.sin() * e.cos());
        let thick = match it { Veil::Edge => 1.0 - oz_core::noise::smooth(((p.y - VEIL.0) / (VEIL.1 - VEIL.0)).clamp(0.0, 1.0)), Veil::Whole => 1.0 + (FOG_ABOVE - 1.0) * p.y.max(0.0) };
        // Round the ember the haze glows, and what glows is in the dome.
        let glow = if it == Veil::Edge { p.normalize().dot(ember).max(0.0).powi(16) } else { 0.0 };
        (p * DOME * 0.975, thick * (1.0 - glow))
    };
    for k in 0..UP {
        for i in 0..ACROSS {
            let (a, b, c, d) = (ring(i, k), ring(i + 1, k), ring(i + 1, k + 1), ring(i, k + 1));
            for (p, thick) in [a, b, c, a, c, d] { at.push(p.to_array()); colors.push([1.0, 1.0, 1.0, thick]) }
        }
    }
    let many = at.len();
    Mesh::new(PrimitiveTopology::TriangleList, oz_engine::art::KEEP_FOR_BOUNDS)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; many])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; many])
}

/// The ember, and the red round it: laid over the sky as light.
fn ember() -> Mesh {
    use oz_core::model::Paint;
    let mut m = MeshBuilder::default();
    let ember = EMBER.normalize();
    let side = ember.cross(Vec3::Y).normalize();
    let high = side.cross(ember);
    /// Rings from the middle out: how wide, and how bright on that edge.
    const RINGS: [(f32, f32); 10] = [(0.0, 0.40), (0.015, 0.40), (0.030, 0.38), (0.045, 0.36), (0.058, 0.33), (0.066, 0.26), (0.070, 0.055), (0.12, 0.026), (0.22, 0.009), (0.42, 0.0)];
    const SIDES: usize = 48;
    for w in RINGS.windows(2) {
        for i in 0..SIDES {
            let at = |(r, t): (f32, f32), i: usize| {
                let a = i as f32 / SIDES as f32 * TAU;
                let p = (ember + (side * a.cos() + high * a.sin()) * r).normalize();
                // Its face is crusted over: darker lands on what still glows.
                let crust = if r < 0.069 { 0.55 + 0.9 * fbm(9, a.cos() * r * 40.0, a.sin() * r * 40.0, 3) } else { 1.0 };
                (p * DOME * 0.97, t * crust)
            };
            let (a, b, c, d) = (at(w[0], i), at(w[1], i), at(w[1], i + 1), at(w[0], i + 1));
            for (p, t) in [a, b, c, a, c, d] {
                m.corner(p, -p.normalize(), Paint::Red, t * 1.9);
            }
        }
    }
    m.build()
}

/// Gold low down about where the sun is, rose along the rest of the edge, and blue over all of it.
fn morning() -> Mesh {
    use oz_core::model::Paint;
    let mut m = MeshBuilder::default();
    let sun = EMBER.normalize();
    const ACROSS: usize = 48;
    const UP: usize = 16;
    let at = |i: usize, k: usize| { let (a, e) = (i as f32 / ACROSS as f32 * TAU, (k as f32 / UP as f32).powf(1.5) * 1.57 - 0.08); Vec3::new(a.cos() * e.cos(), e.sin(), a.sin() * e.cos()) };
    let gold = |p: Vec3| (1.0 - p.y.max(0.0)).powi(6) * 0.30 + p.dot(sun).max(0.0).powi(8) * 0.62 + p.dot(sun).max(0.0).powi(50) * 1.3;
    let rose = |p: Vec3| (1.0 - p.y.max(0.0)).powi(5) * 0.34;
    // Streaks of thin cloud take the light as well.
    let blue = |p: Vec3| 0.17 + 0.22 * fbm(12, p.x / (p.y + 0.3) * 1.2, p.z / (p.y + 0.3) * 3.4, 4) * (1.0 - p.y.max(0.0));
    let lights: [(Paint, &dyn Fn(Vec3) -> f32); 3] = [(Paint::Mustard, &gold), (Paint::Coral, &rose), (Paint::Blue, &blue)];
    for (n, (paint, light)) in lights.into_iter().enumerate() {
        for k in 0..UP {
            for i in 0..ACROSS {
                let (a, b, c, d) = (at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k + 1));
                for p in [a, b, c, a, c, d] { m.corner(p * DOME * (0.99 - 0.002 * n as f32), -p, paint, light(p)) }
            }
        }
    }
    m.build()
}

/// Green light hung out over half the sky in folds, for the nights that have it.
fn curtains() -> Mesh {
    use oz_core::model::Paint;
    let mut m = MeshBuilder::default();
    /// How high each hangs over the edge of the world, how far round it begins, and how tall it is.
    const HUNG: [(f32, f32, f32); 4] = [(0.22, 0.2, 0.34), (0.38, 1.9, 0.42), (0.58, 3.4, 0.36), (0.30, 4.6, 0.30)];
    const FOLDS: usize = 90;
    const HIGH: usize = 6;
    for (n, (low, from, tall)) in HUNG.into_iter().enumerate() {
        let at = |i: usize, k: usize| {
            let (s, v) = (i as f32 / FOLDS as f32, k as f32 / HIGH as f32);
            let fold = fbm(20 + n as u64, s * 6.0, 0.5, 3) - 0.5;
            let a = from + s * 2.1 + fold * 0.34;
            let e = low + 0.10 * (s * 5.0 + n as f32).sin() + v * tall * (0.7 + 0.6 * fbm(31, s * 8.0, n as f32, 2));
            let p = Vec3::new(a.cos() * e.cos(), e.sin(), a.sin() * e.cos());
            // Bright along its hem, gone further up, and out toward both ends.
            let t = (1.0 - v).powf(1.7) * (v * 9.0).min(1.0) * (s * std::f32::consts::PI).sin().max(0.0).powf(0.6) * (0.35 + 0.9 * fbm(40, s * 13.0, n as f32, 2));
            (p * DOME * 0.96, t, v)
        };
        for i in 0..FOLDS {
            for k in 0..HIGH {
                let (a, b, c, d) = (at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k + 1));
                for (p, t, v) in [a, b, c, a, c, d] { m.corner(p, -p.normalize(), if v > 0.6 { Paint::Violet } else { Paint::Green }, t) }
            }
        }
    }
    m.build()
}

/// Where the lamp is from the eye: up on the helmet, so that the gun in one's hands is out of its light and
/// what it lights has a shadow one can see.
const LAMP_SITS: Transform = Transform::from_xyz(0.05, 0.32, 0.02);
/// And how much it looks down, in metres on one metre.
const LAMP_NODS: f32 = 0.05;

/// How large the lamp on one's head is, in metres: that near to it nothing gets brighter any more.
pub const LAMP_SIZE: f32 = 0.9;

/// How bright the lamp may burn for something this near to have the light it would have from `whole` metres,
/// and up to `more` times as much of it the nearer it is.
pub fn lamp_for(far: f32, whole: f32, more: f32) -> f32 {
    let (far, near) = (far.clamp(0.0, whole), LAMP_SIZE * LAMP_SIZE);
    ((far * far + near) / (whole * whole + near) * (1.0 + (more - 1.0) * (1.0 - far / whole))).min(1.0)
}

/// The least difference of a colour that is worth making a material anew for.
const TELLS_APART: f32 = 0.0002;
/// Gives a layer of the sky its colour. A material that is written to is made anew on the graphics card, so what stays
/// as it is is left alone.
fn paint(materials: &mut Assets<StandardMaterial>, of: &MeshMaterial3d<StandardMaterial>, color: Color) {
    let (now, to) = (materials.get(&of.0).map(|m| m.base_color.to_linear().to_vec4()), color.to_linear().to_vec4());
    let rests = |c: Vec4| c.w < TELLS_APART || c.truncate().max_element() < TELLS_APART;
    if now.is_some_and(|n| (n - to).abs().max_element() < TELLS_APART && rests(n) == rests(to)) { return }
    if let Some(mut m) = materials.get_mut(&of.0) { m.base_color = color }
}
/// A layer of the sky that nothing is seen of is not drawn: each covers every pixel there is.
#[allow(clippy::type_complexity)]
pub fn rest(materials: Res<Assets<StandardMaterial>>, mut all: Query<(&MeshMaterial3d<StandardMaterial>, &mut Visibility), (With<Dome>, Without<super::wall::Part>)>) {
    for (m, mut seen) in &mut all {
        let Some(m) = materials.get(&m.0) else { continue };
        let c = m.base_color.to_linear();
        let gone = match m.alpha_mode { AlphaMode::Add => c.red.max(c.green).max(c.blue) < TELLS_APART, AlphaMode::Blend => c.alpha < TELLS_APART, _ => false };
        let want = if gone { Visibility::Hidden } else { Visibility::Inherited };
        if *seen != want { *seen = want }
    }
}

/// Puts the camera where the eye is, and the weather round it.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn see(
    play: Res<Play>, worth: Res<Worth>, mut eye: ResMut<Eye>, mut ambient: ResMut<GlobalAmbientLight>,
    mut cameras: Query<(&mut Transform, &mut Projection, &mut DistanceFog, &mut Camera), With<WorldEye>>,
    mut ember: Query<&mut DirectionalLight, With<Ember>>, mut lamp: Query<&mut SpotLight, With<HeadLamp>>, mut dome: Query<&mut Transform, (With<Dome>, Without<WorldEye>)>,
    (mut dawn, mut seen, mut held): (Local<f32>, Local<bool>, Local<(bool, bool)>), morning: Query<&MeshMaterial3d<StandardMaterial>, With<Morning>>, disc: Query<&MeshMaterial3d<StandardMaterial>, With<Disc>>, curtains: Query<&MeshMaterial3d<StandardMaterial>, With<Curtains>>, time: Res<Time>, skies: Query<&MeshMaterial3d<StandardMaterial>, (With<Dome>, Without<Sun>)>, veils: Query<(&Veil, &MeshMaterial3d<StandardMaterial>)>, mut materials: ResMut<Assets<StandardMaterial>>,
) {
    eye.turn = Quat::from_euler(EulerRot::YXZ, eye.yaw, eye.pitch, eye.roll);
    let grey = play.grey;
    let omen = play.omen.0.facts();
    let how = play.omen.1 * omen.tint;
    let foggy = if play.omen.0 == crate::data::nights::Night::Fog { play.omen.1 } else { 0.0 };
    let base = { let (a, b) = (haze(grey), omen.haze); LinearRgba::rgb(a.red + (b[0] - a.red) * how, a.green + (b[1] - a.green) * how, a.blue + (b[2] - a.blue) * how) };
    let left = play.game.as_ref().filter(|_| play.on).map_or(1.0, super::wall::dims);
    let base = LinearRgba::rgb(base.red * left, base.green * left, base.blue * left);
    // How far the morning is. It is let in slowly: whoever just fed the fire can watch it come.
    let goal = play.game.as_ref().map_or(0.0, |g| match g.fire_step() { crate::sim::ember::SUNRISE => 1.0, step => (f32::from(step) / f32::from(crate::sim::ember::SUNRISE)).powf(1.2) * BEFORE_IT }) * grey.min(1.0) * (1.0 - how * 0.7);
    // Kindled in the night, it comes at once, and stays until the day does.
    let sun = play.game.as_ref().is_some_and(|g| g.fire_step() == crate::sim::ember::SUNRISE);
    if sun && !held.0 && *seen && play.game.is_some() { held.1 = true }
    if !sun || grey > BY_DAY { held.1 = false }
    held.0 = sun;
    let goal = if held.1 { 1.0 } else { goal };
    // Whoever comes in finds it as it is.
    if play.game.is_none() || !*seen { *dawn = goal }
    *seen = play.game.is_some() && grey > 0.0;
    *dawn += (goal - *dawn) * (1.0 - (-DAWNS * if play.film.runs() { HURRIED } else { 1.0 } * time.delta_secs()).exp());
    let dawn = *dawn;
    let base = LinearRgba::rgb(base.red + (MORNING[0] - base.red) * dawn, base.green + (MORNING[1] - base.green) * dawn, base.blue + (MORNING[2] - base.blue) * dawn);
    if let Ok(m) = morning.single() { paint(&mut materials, m, Color::linear_rgb(dawn, dawn, dawn)) }
    if let Ok(m) = disc.single() { let k = 1.0 - foggy * (1.0 - THROUGH_FOG); paint(&mut materials, m, Color::linear_rgb((1.9 + 2.0 * dawn) * k, (3.9 + 11.0 * dawn) * k, (0.8 + 5.0 * dawn) * k)) }
    for (it, m) in &veils {
        paint(&mut materials, m, Color::LinearRgba(base.with_alpha(match it { Veil::Edge => 1.0 - dawn, Veil::Whole => foggy })));
    }
    let far = eye.far * (1.0 + 0.25 * dawn);
    if let Ok((mut at, mut lens, mut fog, mut camera)) = cameras.single_mut() {
        *at = Transform::from_translation(eye.at).with_rotation(eye.turn);
        if let Projection::Perspective(p) = &mut *lens {
            p.fov = eye.fov.to_radians();
        }
        fog.color = Color::LinearRgba(base);
        // Never further than there is land, or its edge is seen coming.
        fog.falloff = FogFalloff::Linear { start: 3.0, end: far.min(super::scene::DRAWS[worth.level.min(2)] - LAND_BEYOND) };
        fog.directional_light_color = Color::srgba(1.0, 0.3, 0.12, 0.35 * grey);
        fog.directional_light_exponent = 14.0;
        camera.clear_color = ClearColorConfig::Custom(Color::LinearRgba(base));
    }
    ambient.color = Color::srgb(0.62, 0.68, 1.0);
    // The sky's own colour lies on everything a little.
    if how > 0.0 { let most = omen.haze.iter().copied().fold(0.001, f32::max); let t = |i: usize, c: f32| c + (omen.haze[i] / most - c) * how * 0.6; ambient.color = Color::srgb(t(0, 0.62), t(1, 0.68), t(2, 1.0)) }
    ambient.brightness = (34.0 + 230.0 * grey * left.sqrt()) * (1.0 + (omen.glow - 1.0) * play.omen.1) + play.night_eyes * 30.0 + 260.0 * dawn;
    if let Ok(mut light) = ember.single_mut() {
        light.illuminance = 2600.0 * grey * left * (1.0 + 3.4 * dawn);
        light.color = Color::srgb(1.0, 0.50 + 0.30 * dawn, 0.26 + 0.34 * dawn);
        light.shadow_maps_enabled = worth.moon_shadows() && grey > 0.05;
    }
    if let Ok(mut l) = lamp.single_mut() {
        l.intensity = 1_500_000.0 * play.head_lamp;
        l.shadow_maps_enabled = worth.lamp_shadows() && play.head_lamp > 0.002;
    }
    if let Ok(m) = curtains.single() {
        // It breathes, slowly.
        let k = if play.omen.0 == crate::data::nights::Night::Aurora { play.omen.1 } else { 0.0 } * (0.75 + 0.25 * (time.elapsed_secs() * 0.5).sin());
        paint(&mut materials, m, Color::linear_rgb(0.55 * k, 0.75 * k, 0.6 * k));
    }
    for mut d in &mut dome {
        d.translation = eye.at;
    }
    if let Ok(m) = skies.single() {
        let k = 0.35 + 0.65 * grey;
        let (glow, most) = (1.0 + (omen.glow - 1.0) * play.omen.1, omen.haze.iter().copied().fold(0.001, f32::max));
        let t = |i: usize, c: f32| k * glow * (c + (omen.haze[i] / most * 1.9 - c) * how * 0.75);
        paint(&mut materials, m, Color::linear_rgb(t(0, 1.5), t(1, 1.35), t(2, 1.6)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_burns_out_in_the_light_of_the_lamp() {
        let (whole, more) = (9.0, 3.0);
        let light = |far: f32| lamp_for(far, whole, more) / (far * far + LAMP_SIZE * LAMP_SIZE);
        for n in 0..=90 {
            let far = n as f32 * 0.1;
            let k = light(far) / light(whole);
            assert!((0.99..=more + 0.01).contains(&k), "{far} m: {k} times the light of {whole} m");
        }
        assert_eq!(lamp_for(50.0, whole, more), 1.0);
    }
}
