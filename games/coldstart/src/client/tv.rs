//! What is on the televisions: each programme is one small picture, drawn anew a few times a second and shown on
//! every set that is on that channel. It goes by the clock of the world, so whoever looks at it sees the same.

use super::{Play, sky::Eye};
use crate::{data::{shows::{LINE, Show}, touch::Touchy}, sim::{Game, touch::Spot, world::chunk_of}};
use bevy::{light::NotShadowCaster, prelude::*};
use oz_engine::{canvas::{Canvas, Ink, fade}, lod::AsItIs, present::target_image};
use std::collections::HashMap;

/// Pixels of a picture, across and down.
const ACROSS: i32 = 104;
const DOWN: i32 = 80;
/// How large the glass is, and where: seen from the foot of the set (m).
const GLASS: Vec2 = Vec2::new(0.56, 0.425);
const AT: Vec3 = Vec3::new(-0.06, 0.72, 0.2285);
/// Metres from which a screen is only its light.
const SEEN: f32 = 18.0;
/// Pictures a second.
const RATE: f32 = 12.0;
/// How bright it is beside what is lit by a lamp.
const BRIGHT: f32 = 1.7;

struct Face { image: Handle<Image>, material: Handle<StandardMaterial> }

#[derive(Resource, Default)]
pub struct Sets {
    glass: Handle<Mesh>,
    faces: HashMap<Show, Face>,
    shown: HashMap<Spot, (Show, Entity)>,
    since: f32,
    paper: Canvas,
}

/// Puts a picture on every set near that is on, and draws those that are seen.
#[allow(clippy::too_many_arguments)]
pub fn tune(mut commands: Commands, time: Res<Time>, play: Res<Play>, eye: Res<Eye>, mut sets: ResMut<Sets>, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<StandardMaterial>>, mut meshes: ResMut<Assets<Mesh>>) {
    let sets = &mut *sets;
    let mut on: HashMap<Spot, (Show, Transform)> = HashMap::new();
    if let Some(g) = &play.game {
        let here = chunk_of(eye.at);
        for (spot, s) in g.touches.iter().filter(|(k, s)| s.on && !s.broken && (k.0 - here).abs().max_element() < 2) {
            let Some(t) = g.touch(*spot).filter(|t| t.what == Touchy::Television && t.foot.distance(eye.at) < SEEN) else { continue };
            on.insert(*spot, (Show::on(s.turn), Transform::from_translation(t.out(AT)).with_rotation(Quat::from_rotation_y(t.yaw))));
        }
    }
    sets.shown.retain(|k, (show, e)| { let stays = on.get(k).is_some_and(|o| o.0 == *show); if !stays { commands.entity(*e).despawn() } stays });
    if on.is_empty() { return }
    if sets.glass == Handle::default() { sets.glass = meshes.add(Rectangle::new(GLASS.x, GLASS.y)) }
    for (spot, (show, at)) in &on {
        if sets.shown.contains_key(spot) { continue }
        let face = sets.faces.entry(*show).or_insert_with(|| {
            let image = images.add(target_image(ACROSS as u32, DOWN as u32));
            let material = materials.add(StandardMaterial { base_color: Color::linear_rgb(BRIGHT, BRIGHT, BRIGHT), base_color_texture: Some(image.clone()), unlit: true, ..default() });
            sets.since = 1.0;
            Face { image, material }
        });
        let e = commands.spawn((Mesh3d(sets.glass.clone()), MeshMaterial3d(face.material.clone()), *at, NotShadowCaster, AsItIs)).id();
        sets.shown.insert(*spot, (*show, e));
    }
    sets.since += time.delta_secs();
    if sets.since < 1.0 / RATE { return }
    sets.since = 0.0;
    let Some(g) = &play.game else { return };
    let mut seen: Vec<Show> = Vec::new();
    for (show, _) in on.values() { if !seen.contains(show) { seen.push(*show) } }
    for show in seen {
        let Some(face) = sets.faces.get(&show) else { continue };
        sets.paper.fit(ACROSS, DOWN);
        picture(&mut sets.paper, show, g.clock, g);
        if let Some(mut image) = images.get_mut(&face.image) { image.data = Some(sets.paper.data.clone()) }
        // The picture is new: the material has to be told.
        let _ = materials.get_mut(&face.material);
    }
}

/// The same number for the same place and moment, from 0 to 1.
fn chance(x: i32, y: i32, t: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca6b) ^ (t as u32).wrapping_mul(0xc2b2_ae35);
    n = (n ^ n >> 15).wrapping_mul(0x2c1b_3c6d);
    (n >> 8) as f32 / 16_777_216.0
}
/// Snow over all of it, so thick.
fn snow(c: &mut Canvas, share: f32, tick: i32) {
    for y in 0..DOWN / 2 { for x in 0..ACROSS / 2 { let k = chance(x, y, tick); if k < share { let v = (chance(y, x, tick + 7) * 220.0) as u8; c.rect(x * 2, y * 2, 2, 2, [v, v, v.saturating_add(12), 235]) } } }
}
/// A head and shoulders, with a mouth that moves while they speak.
fn host(c: &mut Canvas, x: i32, y: i32, coat: Ink, skin: Ink, speaks: bool, t: f32) {
    c.rect(x - 13, y + 11, 26, 30, coat);
    c.rect(x - 2, y + 11, 4, 14, [226, 220, 204, 255]);
    c.rect(x - 8, y - 9, 16, 19, skin);
    c.rect(x - 9, y - 12, 18, 6, [58, 40, 34, 255]);
    let shut = (t * 0.37).fract() > 0.95;
    for e in [-4, 3] { c.rect(x + e, y - 3, 2, if shut { 1 } else { 3 }, [22, 18, 26, 255]) }
    let open = if speaks { ((t * 9.0).sin().abs() * 4.0) as i32 } else { 0 };
    c.rect(x - 3, y + 4, 6, 1 + open, [92, 32, 34, 255]);
}

/// One programme, as it is at that moment.
pub fn picture(c: &mut Canvas, show: Show, clock: f64, g: &Game) {
    // Not the whole of the clock: a small number goes on smoothly.
    let t = (clock % 3600.0) as f32;
    let tick = (clock * f64::from(RATE)) as i64 as i32;
    let into = (clock % LINE) as f32;
    let n = (clock / LINE) as usize;
    let words = show.lines()[n % show.lines().len()];
    let speaks = !words.is_empty() && words != "..." && into < words.len() as f32 * 0.055;
    let mid = ACROSS / 2;
    match show {
        Show::Weather => {
            c.rect(0, 0, ACROSS, DOWN, [38, 74, 116, 255]);
            // A country, and what lies over it.
            for (x, y, w, h) in [(12, 14, 40, 20), (20, 8, 22, 40), (8, 26, 34, 22), (24, 44, 18, 14)] { c.rect(x, y, w, h, [76, 128, 84, 255]) }
            for (i, (x, y)) in [(20, 22), (38, 34), (24, 46)].into_iter().enumerate() {
                let x = x + ((t * 0.5 + i as f32 * 2.0).sin() * 4.0) as i32;
                c.disc(x, y, 6, [26, 26, 40, 255]);
                c.disc(x + 6, y + 1, 5, [26, 26, 40, 255]);
                c.rect(x - 5, y + 2, 16, 5, [26, 26, 40, 255]);
                for k in 0..3 { let f = (t * 1.6 + k as f32 * 0.33).fract(); c.rect(x - 2 + k * 5, y + 9 + (f * 7.0) as i32, 1, 3, fade([150, 190, 230, 255], 1.0 - f)) }
            }
            host(c, 80, 32, [150, 62, 52, 255], [222, 176, 140, 255], speaks, t);
            // The pointer goes from one dark place to the next.
            let to = [(26, 24), (42, 38), (28, 48)][n % 3];
            c.line((70, 50), to, [236, 226, 196, 255]);
            c.rect(0, 66, ACROSS, 14, [180, 42, 40, 255]);
            c.centred(mid, 69, 1, [250, 240, 220, 255], "DARK   -9");
        }
        Show::Quiz => {
            for i in 0..8 { let on = (i + (t * 2.0) as i32) % 2 == 0; c.rect(i * 13, 0, 13, DOWN, if on { [112, 40, 120, 255] } else { [84, 28, 98, 255] }) }
            for i in 0..13 { let on = (i + (t * 5.0) as i32) % 3 == 0; c.rect(3 + i * 8, 2, 3, 3, if on { [255, 226, 120, 255] } else { [120, 84, 52, 255] }) }
            host(c, 22, 36, [210, 176, 60, 255], [206, 160, 126, 255], speaks, t);
            for (i, x) in [60, 86].into_iter().enumerate() {
                let up = if n % 3 == 1 { 0 } else { ((t * 3.0 + i as f32).sin().abs() * 2.0) as i32 };
                c.rect(x - 7, 32 - up, 14, 14, if i == 0 { [178, 196, 178, 255] } else { [198, 160, 150, 255] });
                for e in [-3, 2] { c.rect(x + e, 37 - up, 2, 2, [24, 20, 28, 255]) }
                c.rect(x - 11, 48, 22, 32, [44, 62, 128, 255]);
                c.centred(x + 1, 58, 1, [250, 236, 200, 255], "0");
            }
            if into > 1.4 { c.bold(mid + 16, 10, 2, [255, 236, 140, 255], "?") }
        }
        Show::Shop => {
            c.rect(0, 0, ACROSS, DOWN, [204, 158, 96, 255]);
            c.rect(0, 52, ACROSS, 28, [136, 84, 54, 255]);
            host(c, 26, 30, [68, 92, 78, 255], [216, 172, 138, 255], speaks, t);
            // The lamp: it glows as if it had never been told.
            let k = 0.85 + 0.15 * (t * 2.0).sin();
            c.disc(74, 26, 20, fade([255, 236, 160, 255], 0.35 * k));
            c.disc(74, 26, 14, fade([255, 240, 180, 255], 0.5 * k));
            for i in 0..12 { c.rect(66 - i / 2, 18 + i, 16 + i, 1, [250, 226, 150, 255]) }
            c.rect(73, 30, 3, 18, [90, 66, 40, 255]);
            c.rect(66, 48, 17, 4, [90, 66, 40, 255]);
            let price = 9 - (n % 4) as i32;
            if (t * 1.5).fract() < 0.7 { c.rect(48, 58, 52, 17, [196, 36, 36, 255]); c.centred(74, 63, 1, [255, 246, 210, 255], &format!("ONLY {price}!")) }
        }
        Show::Moth => {
            c.rect(0, 0, ACROSS, DOWN, [34, 40, 78, 255]);
            for i in 0..14 { let (x, y) = ((chance(i, 1, 1) * 104.0) as i32, (chance(i, 2, 1) * 44.0) as i32); c.dot(x, y, [190, 196, 226, 255]) }
            c.rect(0, 66, ACROSS, 14, [46, 74, 62, 255]);
            c.rect(75, 26, 3, 42, [70, 62, 74, 255]);
            // Round and round, and then into it.
            let k = into / LINE as f32;
            let hits = k > 0.72 && k < 0.8;
            c.disc(76, 22, 12, fade([255, 226, 130, 255], if hits { 0.8 } else { 0.35 }));
            c.disc(76, 22, 6, [255, 236, 166, 255]);
            let a = t * 2.6;
            let (x, y) = if k < 0.6 { (46.0 + a.sin() * 26.0, 32.0 + (a * 1.7).cos() * 13.0) } else if k < 0.75 { let f = (k - 0.6) / 0.15; (30.0 + 38.0 * f * f, 36.0 - 12.0 * f) } else { let f = (k - 0.75) / 0.25; (68.0 - 18.0 * f, 24.0 + 42.0 * f * f) };
            let (x, y) = (x as i32, y as i32);
            let flap = if k < 0.76 && (t * 11.0).fract() < 0.5 { 4 } else { 1 };
            for s in [-1, 1] { c.rect(x + s * 5 - 3, y - flap, 6, 2 + flap, [214, 196, 160, 255]) }
            c.rect(x - 1, y - 3, 3, 8, [120, 92, 70, 255]);
            if hits { c.bold(38, 6, 2, [255, 240, 190, 255], "BONK") }
        }
        Show::Live => {
            // A room from above its door: whoever stands near a set stands in it. All of them, and one more.
            c.rect(0, 0, ACROSS, DOWN, [30, 44, 40, 255]);
            c.rect(0, 0, ACROSS, 34, [44, 62, 56, 255]);
            c.line((0, 0), (24, 34), [22, 32, 30, 255]);
            c.line((103, 0), (80, 34), [22, 32, 30, 255]);
            c.rect(42, 14, 18, 20, [20, 28, 26, 255]);
            let near = g.everybody().filter(|p| g.touches.iter().any(|(k, s)| s.on && g.touch(*k).is_some_and(|t| t.what == Touchy::Television && t.foot.distance(*p) < 8.0))).count().max(1) as i32;
            let who = |c: &mut Canvas, x: i32, y: i32, tall: i32, ink: Ink| { c.rect(x - 4, y - tall, 8, tall, ink); c.disc(x, y - tall - 3, 4, ink) };
            for i in 0..near.min(6) { let x = mid + (i * 2 - near + 1) * 8; who(c, x, 72, 18, [118, 160, 142, 255]) }
            // It is not in the room. It is only in the picture.
            let shows = n % 4 == 2 || n % 4 == 3 && into < 1.0;
            if shows { let y = 38 + (into * 2.0) as i32; who(c, 51, y, 20, [8, 12, 12, 255]); for e in [-2, 1] { c.rect(51 + e, y - 24, 1, 2, [220, 236, 210, 255]) } }
            if (t * 1.2).fract() < 0.6 { c.disc(9, 9, 3, [220, 44, 40, 255]) }
            c.text(16, 6, 1, [216, 232, 214, 255], "LIVE");
            snow(c, 0.05, tick);
        }
        Show::Snow => {
            c.rect(0, 0, ACROSS, DOWN, [24, 24, 30, 255]);
            snow(c, 0.82, tick);
            // For a moment there is somebody in it.
            if !words.is_empty() { host(c, mid, 34, fade([40, 40, 52, 255], 0.8), fade([170, 170, 184, 255], 0.75), speaks, t); snow(c, 0.3, tick + 3) }
        }
    }
    // The glass: lines across it, a bar that wanders down, and dark corners.
    for y in (0..DOWN).step_by(2) { c.rect(0, y, ACROSS, 1, [0, 0, 0, 46]) }
    let bar = ((t * 0.21).fract() * 120.0) as i32 - 20;
    c.rect(0, bar, ACROSS, 12, [255, 255, 255, 14]);
    for i in 0..5 { let w = [6, 4, 2, 1, 1][i as usize]; for (x, y) in [(0, i), (ACROSS - w, i), (0, DOWN - 1 - i), (ACROSS - w, DOWN - 1 - i)] { c.rect(x, y, w, 1, [4, 4, 6, 255]) } }
}

/// What its light does to a room: how strong, and of what colour, from moment to moment.
pub fn light(show: Show, clock: f64) -> ([f32; 3], f32) {
    let t = (clock % 3600.0) as f32;
    let cut = 0.82 + 0.18 * chance((clock * 1.7) as i32, 5, 5);
    match show {
        Show::Weather => ([0.5, 0.75, 1.0], cut), Show::Quiz => ([0.95, 0.5, 1.0], if (t * 2.0) as i32 % 2 == 0 { 1.0 } else { 0.78 }), Show::Shop => ([1.0, 0.8, 0.45], 0.95 + 0.05 * (t * 2.0).sin()),
        Show::Moth => ([0.5, 0.6, 1.0], if (clock % LINE) / LINE > 0.72 && (clock % LINE) / LINE < 0.8 { 1.5 } else { 0.8 }), Show::Live => ([0.55, 1.0, 0.8], 0.6 * cut), Show::Snow => ([0.8, 0.86, 1.0], 0.8 + 0.2 * chance((clock * 9.0) as i32, 3, 3)),
    }
}
