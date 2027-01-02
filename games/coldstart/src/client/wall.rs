//! The black as one sees it from outside: a wall along the whole edge of the world, that grows as it comes,
//! with dull red going on inside it. Once it has gone by one sees it go, from behind.
//!
//! It hangs with the sky and is drawn after it, before any land: hills far off stand in front of it.

use super::{Play, sky::{Dome, Sun}};
use crate::sim::{black, game::Phase};
use bevy::{light::NotShadowCaster, mesh::PrimitiveTopology, prelude::*};
use oz_core::noise::{fbm, smooth};
use oz_engine::lod::AsItIs;

/// One of its two parts: the dark itself, and what glows in it.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Part { Dark, Glow }

/// Metres from the eye it is drawn at, whatever it really is away.
const HUNG: f32 = 240.0;
/// How much of the way up the sky it goes at the most, as height on distance.
const STEEPEST: f32 = 1.15;
/// Metres off from which there is anything of it to see.
const FIRST_SEEN: f32 = 9000.0;
/// Columns across and rows up.
const ACROSS: usize = 180;
const UP: usize = 40;
/// Drawn after all else in the sky (see `sky::SKY_FIRST`) and before what is in the world. What is drawn when goes
/// by the middle of a mesh, and that of this one is far before the eye or behind it: hence so much room.
const AFTER_SKY: f32 = -600.0;
/// Seconds from one flash in it to the next, about.
const FLASHES: f32 = 5.5;

pub fn set_up(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    for part in [Part::Dark, Part::Glow] {
        let (alpha_mode, on_top) = match part { Part::Dark => (AlphaMode::Blend, 0.0), Part::Glow => (AlphaMode::Add, 5.0) };
        let look = materials.add(StandardMaterial { base_color: Color::NONE, unlit: true, fog_enabled: false, cull_mode: None, alpha_mode, depth_bias: AFTER_SKY + on_top, ..default() });
        commands.spawn((Dome, Sun, part, Mesh3d(meshes.add(shape(part))), MeshMaterial3d(look), AsItIs, NotShadowCaster, Visibility::Hidden, Transform::default()));
    }
}

/// Half a drum about the eye. A wall that stands off as far as it is wide looks lower to both sides, by the
/// cosine: so it is made that way, and only stretched upward as it comes.
fn shape(part: Part) -> Mesh {
    let (mut at, mut colors) = (Vec::new(), Vec::new());
    let corner = |i: usize, k: usize| {
        let (s, v) = (i as f32 / ACROSS as f32, k as f32 / UP as f32);
        let a = (s - 0.5) * std::f32::consts::PI * 0.985;
        let y = (v * 1.06 - 0.06) * a.cos();
        // Its top billows, large and small, and smoke hangs before it.
        let top = 0.62 + 0.34 * fbm(61, s * 7.0, 0.0, 3) + 0.16 * fbm(63, s * 30.0, v * 7.0, 4);
        let thick = 1.0 - smooth(((v - top + 0.10) / 0.16).clamp(0.0, 1.0));
        let rolls = 0.5 + 0.5 * fbm(67, s * 22.0 + 0.8 * fbm(68, s * 9.0, v * 4.0, 2), v * 9.0, 4);
        let ink = match part {
            Part::Dark => { let k = 0.0012 + 0.020 * (rolls - 0.35).max(0.0) * (0.4 + 0.6 * v); [k * 1.25, k, k * 1.2, thick] }
            Part::Glow => {
                let t = ((rolls - 0.53).max(0.0) * 2.6).powi(2) * (1.0 - v / 0.6).max(0.0).powf(1.3) * thick;
                [t, t * 0.075, t * 0.03, 1.0]
            }
        };
        let far = if part == Part::Glow { 0.99 } else { 1.0 };
        ([a.sin() * HUNG * far, y * HUNG * far, -a.cos() * HUNG * far], ink)
    };
    for k in 0..UP { for i in 0..ACROSS {
        let (a, b, c, d) = (corner(i, k), corner(i + 1, k), corner(i + 1, k + 1), corner(i, k + 1));
        for (p, ink) in [a, b, c, a, c, d] { at.push(p); colors.push(ink) }
    } }
    let many = at.len();
    Mesh::new(PrimitiveTopology::TriangleList, oz_engine::art::KEEP_FOR_BOUNDS)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; many])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; many])
}

/// How bright it is in there just now: a dull red that breathes, and now and then something goes off.
fn glows(now: f32) -> f32 {
    let n = (now / FLASHES).floor();
    let into = now - n * FLASHES - oz_core::noise::hash3(n as i32, 3, 9) * (FLASHES - 1.0);
    let flash = if into > 0.0 { (-into * 6.0).exp() * (0.6 + 0.4 * (into * 60.0).sin()) } else { 0.0 };
    0.5 + 0.15 * (now * 0.7).sin() + flash * 3.0
}

/// How much of the light in the air is left where somebody stands before it: what is near it is dim long
/// before it is dark.
pub fn dims(g: &crate::sim::Game) -> f32 {
    /// Metres from which it begins to, and how much it takes in the end.
    const DIMS_FROM: f32 = 2800.0;
    const DIMS: f32 = 0.88;
    let (comes, went) = black::off(g.clock, g.hero.at);
    1.0 - DIMS * smooth((1.0 - comes.min(went) as f32 / DIMS_FROM).clamp(0.0, 1.0))
}

pub fn stands(time: Res<Time>, play: Res<Play>, mut parts: Query<(&Part, &mut Transform, &mut Visibility, &MeshMaterial3d<StandardMaterial>)>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let Some(g) = &play.game else { for (_, _, mut v, _) in &mut parts { v.set_if_neq(Visibility::Hidden); } return };
    let (comes, went) = black::off(g.clock, g.hero.at);
    // Of the two the nearer one: the one that comes, or the one that goes.
    let ahead = comes <= went;
    let far = if ahead { comes } else { went } as f32;
    let seen = !g.phase().curfew() && far < FIRST_SEEN;
    let thick = smooth(((FIRST_SEEN - far) / (FIRST_SEEN * 0.35)).clamp(0.0, 1.0));
    let steep = (black::HIGH / far.max(1.0)).min(STEEPEST);
    for (part, mut at, mut v, m) in &mut parts {
        v.set_if_neq(if seen { Visibility::Visible } else { Visibility::Hidden });
        if !seen { continue }
        at.scale = Vec3::new(1.0, steep, 1.0);
        at.rotation = if ahead { Quat::IDENTITY } else { Quat::from_rotation_y(std::f32::consts::PI) };
        let Some(mut m) = materials.get_mut(&m.0) else { continue };
        m.base_color = match part {
            Part::Dark => Color::linear_rgba(1.0, 1.0, 1.0, thick),
            Part::Glow => { let k = glows(time.elapsed_secs()) * thick * if g.phase() == Phase::Siren { 1.8 + 1.6 * super::dread::near(g) } else { 1.0 }; Color::linear_rgb(k, k, k) }
        };
    }
}
