//! The land as it is drawn: made on other threads as it comes near, let go of when it is far.

use super::{Play, shapes::{self, Built}, sky::Eye};
use crate::sim::{chunk::Chunk, make::make, world::{CHUNK, chunk_of}};
use bevy::{camera::{primitives::Aabb, visibility::{NoAutoAabb, RenderLayers}}, prelude::*, tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future::poll_once}};
use oz_core::noise::smooth;
use oz_engine::{art::Art, lod::{GIVES, Gives, Reach, Waits}, pace::Worth, surfaces::{Surfaces, Textured}};
use std::{collections::HashMap, sync::Arc};

/// How far out land is kept in memory for whoever is not here: a little further than it is drawn.
const KEEPS: f32 = CHUNK * 4.5;
/// Metres to which land is drawn, at each level of detail.
pub const DRAWS: [f32; 3] = [105.0, 140.0, 175.0];
/// Seconds ahead of whoever drives at which land is made as if they were there already.
const AHEAD: f32 = 2.0;
/// How near small things have to be.
const SMALL: f32 = 46.0;
/// How many chunks are worked on at once.
const HANDS: usize = 4;
/// And while nobody sees anything yet.
const HANDS_IN_THE_DARK: usize = 8;
/// Metres round one's eyes the land has to be there before one sees any of it: further off the haze has it.
const FIRST_SIGHT: f32 = 80.0;

/// A piece of a chunk, ready to be shown.
struct Piece {
    /// All it is ever drawn as, from near and from far, and the box round it.
    versions: (Waits, Aabb),
    glow: bool,
    reach: f32,
}
/// How many coarser versions of the land there are.
const COARSER: usize = 3;

/// What came back from another thread.
pub struct Painted {
    chunk: Arc<Chunk>,
    pieces: Vec<Piece>,
}

/// Everything about the land that is on the screen.
#[derive(Resource, Default)]
pub struct Stage {
    /// Whose land it is. There is another world behind the title, and each life has its own.
    seed: Option<u64>,
    shown: HashMap<IVec2, Entity>,
    making: HashMap<IVec2, Task<Painted>>,
    /// What is a light itself.
    pub glow: Handle<StandardMaterial>,
    /// The last is kept for shots and blasts, so that none of them puts a lamp out.
    pub lights: Vec<Entity>,
}

impl Stage {
    /// Metres from a place to the nearest land that is not there to be seen.
    pub fn hole(&self, at: Vec3) -> f32 {
        let here = chunk_of(at);
        let p = Vec2::new(at.x, at.z);
        (-4..=4).flat_map(|x| (-4..=4).map(move |z| here + IVec2::new(x, z))).filter(|c| !self.shown.contains_key(c)).map(|c| { let lo = c.as_vec2() * CHUNK; p.distance(p.clamp(lo, lo + CHUNK)) }).fold(f32::MAX, f32::min)
    }
    /// Takes everything down: another world is coming.
    pub fn clear(&mut self, commands: &mut Commands) {
        for (_, e) in self.shown.drain() {
            commands.entity(e).despawn();
        }
        self.making.clear();
    }
}

fn paint(chunk: Arc<Chunk>) -> Painted {
    let mut pieces = Vec::new();
    let mut add = |b: Built, reach: f32| {
        for (m, glow) in [(b.lit, false), (b.glow, true)] {
            if !m.is_empty() {
                pieces.extend(m.build_parts().into_iter().filter_map(|mesh| Waits::new(mesh, if glow { 0 } else { COARSER })).map(|versions| Piece { versions, glow, reach }));
            }
        }
    };
    add(shapes::ground(&chunk), 0.0);
    let (large, small) = shapes::scenery(&chunk);
    add(large, 0.0);
    add(small, SMALL);
    for l in &chunk.layers {
        let mut b = Built::default();
        b.model(&l.model);
        add(b, l.reach);
    }
    Painted { chunk, pieces }
}

/// The part of the city that is not of the city: what is one with its material.
pub fn set_up(mut commands: Commands, mut stage: ResMut<Stage>, mut materials: ResMut<Assets<StandardMaterial>>) {
    stage.glow = materials.add(StandardMaterial { base_color: Color::linear_rgb(3.4, 3.4, 3.4), unlit: true, ..default() });
    stage.lights = (0..=6).map(|_| commands.spawn((PointLight { intensity: 0.0, range: 12.0, radius: 0.1, ..default() }, Transform::default())).id()).collect();
}

/// Brings land in and lets it go.
pub fn build(mut commands: Commands, mut play: ResMut<Play>, eye: Res<Eye>, worth: Res<Worth>, mut stage: ResMut<Stage>, surfaces: Res<Surfaces>, mut gives: ResMut<Gives>) {
    let play = &mut *play;
    let Some(game) = &mut play.game else {
        if !stage.shown.is_empty() {
            stage.clear(&mut commands);
        }
        return;
    };
    // The land of one world is never left standing in another: it would be walked through.
    let seed = game.places.world.seed;
    if stage.seed.replace(seed) != Some(seed) { stage.clear(&mut commands) }
    let far = DRAWS[worth.level.min(2)];
    let off = |c: &IVec2| {
        let lo = c.as_vec2() * CHUNK;
        let p = Vec2::new(eye.at.x, eye.at.z);
        p.distance(p.clamp(lo, lo + CHUNK))
    };
    let stage = &mut *stage;
    // What has come back. While somebody looks, one at a time: each is a hundred pieces.
    let dark = play.black > 0.9;
    gives.bytes = if dark { usize::MAX / 4 } else { GIVES };
    let done: Vec<(IVec2, Painted)> = stage.making.iter_mut().filter_map(|(c, t)| block_on(poll_once(t)).map(|p| (*c, p))).take(if dark { usize::MAX } else { 1 }).collect();
    for (c, painted) in done {
        stage.making.remove(&c);
        game.places.made.entry(c).or_insert_with(|| painted.chunk.clone());
        // Where it is is said at once: how finely it is drawn depends on it.
        let at = Transform::from_translation(painted.chunk.corner());
        let root = commands.spawn((at, Visibility::Inherited)).id();
        for p in painted.pieces {
            let mut e = commands.spawn((p.versions, NoAutoAabb, Transform::IDENTITY, GlobalTransform::from(at), Visibility::Inherited, RenderLayers::none(), ChildOf(root)));
            if p.glow {
                e.insert((MeshMaterial3d(stage.glow.clone()), bevy::light::NotShadowCaster));
            } else {
                e.insert(MeshMaterial3d(surfaces.material.clone()));
            }
            if p.reach > 0.0 {
                e.insert(Reach(p.reach));
            }
        }
        stage.shown.insert(c, root);
    }
    // What is too far off now.
    let gone: Vec<IVec2> = stage.shown.keys().filter(|c| off(c) > far + CHUNK * 0.7).copied().collect();
    for c in gone {
        if let Some(e) = stage.shown.remove(&c) {
            commands.entity(e).despawn();
        }
    }
    let homes: Vec<Vec3> = game.everybody().collect();
    game.places.made.retain(|c, _| off(c) < KEEPS || homes.iter().any(|h| (c.as_vec2() * CHUNK + CHUNK / 2.0).distance(Vec2::new(h.x, h.z)) < KEEPS));
    // What is wanted, nearest first.
    let here = chunk_of(eye.at);
    let r = (far / CHUNK).ceil() as i32 + 1;
    // What one drives toward counts as nearer than it is: it has to be there first.
    let ahead = game.hero.vel * AHEAD;
    let ahead = Vec2::new(eye.at.x + ahead.x, eye.at.z + ahead.z);
    let soon = |c: &IVec2| { let lo = c.as_vec2() * CHUNK; ahead.distance(ahead.clamp(lo, lo + CHUNK)).min(off(c)) };
    let mut want: Vec<(f32, IVec2)> = (-r..=r).flat_map(|x| (-r..=r).map(move |z| here + IVec2::new(x, z))).map(|c| (off(&c), c)).filter(|(d, c)| *d < far && !stage.shown.contains_key(c) && !stage.making.contains_key(c)).collect();
    want.sort_by(|a, b| soon(&a.1).total_cmp(&soon(&b.1)));
    // In the order they are seen: with nothing left to do near by, the place is there.
    let first = want.iter().all(|w| w.0 > FIRST_SIGHT) && stage.making.keys().all(|c| off(c) > FIRST_SIGHT);
    play.land = first;
    let hands = if dark { HANDS_IN_THE_DARK } else { HANDS };
    for (_, c) in want.into_iter().take(hands.saturating_sub(stage.making.len())) {
        let world = game.places.world;
        let have = game.places.made.get(&c).cloned();
        stage.making.insert(c, AsyncComputeTaskPool::get().spawn(async move { paint(have.unwrap_or_else(|| Arc::new(make(&world, c)))) }));
    }
    // Nobody opens their eyes on a world that is not there yet.
    let ready = (-1..=1).all(|x| (-1..=1).all(|z| stage.shown.contains_key(&(here + IVec2::new(x, z)))));
    if !ready && play.black > 0.0 { play.black = 1.0 }
}

/// How large a lamp is to what stands right beside it, in metres.
const LAMP_WIDE: f32 = 1.6;

/// How much one lamp of power 1 gives, in lumens.
const LUMENS: f32 = 1_500_000.0;

/// How far a shot or a blast lights things up, in metres.
const FLASH_REACH: f32 = 16.0;
/// How much of its light an old lamp loses when it dips.
const DIPS: f32 = 0.35;

/// A light that wants to be seen this frame.
#[derive(Clone, Copy)]
pub struct Shine {
    pub at: Vec3,
    pub rgb: [f32; 3],
    pub power: f32,
    pub reach: f32,
}

/// The light of one lamp of a car, thrown ahead.
#[derive(Clone, Copy)]
pub struct Beam {
    pub at: Vec3,
    pub turn: Quat,
    /// It is on what whoever plays sits in, and comes before all others.
    pub mine: bool,
}

/// One of the lights that are there for that.
#[derive(Component)]
pub struct Headlight;
/// How many there are: for two cars.
const HEADLIGHTS: usize = 4;
/// Lumens of each, metres it reaches, and radians within which it is whole and beyond which it is nothing. The road
/// near a car is near the edge of it, and so no brighter than what is far.
const HEADLIGHT_LUMENS: f32 = 55_000_000.0;
const HEADLIGHT_REACHES: f32 = 95.0;
const HEADLIGHT_WIDE: (f32, f32) = (0.05, 0.44);

pub fn set_up_headlights(mut commands: Commands) {
    for _ in 0..HEADLIGHTS {
        commands.spawn((Headlight, SpotLight { intensity: 0.0, range: HEADLIGHT_REACHES, radius: 0.0, inner_angle: HEADLIGHT_WIDE.0, outer_angle: HEADLIGHT_WIDE.1, color: Color::srgb(1.0, 0.92, 0.76), shadow_maps_enabled: false, ..default() }, Transform::default(), Visibility::Hidden));
    }
}

/// Puts them where the lamps are.
pub fn headlights(play: Res<Play>, eye: Res<Eye>, mut lights: Query<(&mut SpotLight, &mut Transform, &mut Visibility), With<Headlight>>) {
    let mut all = play.beams.clone();
    all.sort_by(|a, b| b.mine.cmp(&a.mine).then(a.at.distance(eye.at).total_cmp(&b.at.distance(eye.at))));
    let mut all = all.into_iter();
    for (mut light, mut at, mut seen) in &mut lights {
        let Some(b) = all.next() else { *seen = Visibility::Hidden; light.intensity = 0.0; continue };
        (at.translation, at.rotation) = (b.at, b.turn);
        light.intensity = HEADLIGHT_LUMENS;
        *seen = Visibility::Inherited;
    }
}

/// A lamp that reaches no further is for what is held up to the eye, and gets its light before all others.
pub const CLOSE: f32 = 0.8;

/// There are more lamps than any machine can light by: the nearest ones get the lights there are.
pub fn shine(time: Res<Time>, play: Res<Play>, eye: Res<Eye>, worth: Res<Worth>, stage: Res<Stage>, fx: Res<super::fx::Fx>, mut lights: Query<(&mut PointLight, &mut Transform)>) {
    let mut all: Vec<Shine> = play.shines.clone();
    let now = time.elapsed_secs();
    if let Some(game) = &play.game {
        let here = chunk_of(eye.at);
        for x in -1..=1 {
            for z in -1..=1 {
                let c = here + IVec2::new(x, z);
                let Some(chunk) = game.places.made.get(&c) else { continue };
                let dark = game.places.changed.get(&c).map(|k| &k.dark);
                for (n, l) in chunk.lamps.iter().enumerate() {
                    if dark.is_some_and(|d| d.contains(&(n as u16))) || game.lamp_broken(c, l.at) {
                        continue;
                    }
                    // Old lamps dip, slowly enough not to be a strobe; fires breathe.
                    let k = if !l.flickers { 1.0 } else if l.rgb[2] < 0.2 { 0.86 + 0.14 * (now * 11.0 + n as f32).sin() * (now * 7.3).sin() } else { let s = (now * 1.1 + n as f32 * 3.7).sin() * (now * 0.4 + l.at.x).sin(); 1.0 - DIPS * smooth(((s - 0.45) / 0.45).clamp(0.0, 1.0)) };
                    // And all of them know when the black goes over them.
                    let k = k * super::dread::lamp(game.clock, l.at, now);
                    if k > 0.0 { all.push(Shine { at: l.at, rgb: l.rgb, power: l.power * k, reach: l.reach }) }
                }
            }
        }
    }
    // What is ahead counts as nearer, and by no jump: a lamp must not go out because of a turn of the head.
    let weight = |s: &Shine| if s.reach <= CLOSE { f32::MIN } else { let to = s.at - eye.at; to.length() - s.reach * 0.7 - 2.0 * (1.0 + to.normalize_or_zero().dot(eye.dir())) };
    all.sort_by(|a, b| weight(a).total_cmp(&weight(b)));
    let most = worth.lights();
    let edge = all.get(most).map_or(f32::MAX, weight);
    let Some((blast, lamps)) = stage.lights.split_last() else { return };
    if let Ok((mut light, mut at)) = lights.get_mut(*blast) {
        // The brightest of the flashes has a light of its own.
        light.intensity = 0.0;
        if let Some((f, power)) = fx.flashes.iter().map(|f| (f, f.2 * (f.3 / f.4).powi(2))).max_by(|a, b| a.1.total_cmp(&b.1)) {
            at.translation = f.0;
            light.color = Color::linear_rgb(f.1[0], f.1[1], f.1[2]);
            light.intensity = LUMENS * power;
            light.range = FLASH_REACH;
        }
    }
    for (n, e) in lamps.iter().enumerate() {
        let Ok((mut light, mut at)) = lights.get_mut(*e) else { continue };
        match all.get(n).filter(|_| n < most) {
            Some(s) => {
                // One that is about to give its light to another goes out slowly first.
                let k = ((edge - weight(s)) / 3.0).clamp(0.0, 1.0);
                at.translation = s.at;
                light.color = Color::linear_rgb(s.rgb[0], s.rgb[1], s.rgb[2]);
                light.intensity = LUMENS * s.power * k;
                light.range = s.reach;
                // One that is held is close to what it lights; any other must not burn it out.
                light.radius = if s.reach <= CLOSE { 0.1 } else { LAMP_WIDE };
            }
            None => light.intensity = 0.0,
        }
    }
}

/// The engine's surfaces, older: harder grain, and wet enough to take the light.
pub fn age(mut done: Local<bool>, surfaces: Res<Surfaces>, art: Res<Art>, mut materials: ResMut<Assets<Textured>>) {
    if *done {
        return;
    }
    let _ = &art;
    for it in surfaces.both() {
        let Some(mut m) = materials.get_mut(it) else { return };
        *done = true;
        m.extension.strength = Vec4::new(0.95, 0.55, 46.0, 0.35);
        m.base.base_color = Color::srgb(0.86, 0.85, 0.86);
    }
}

/// Fires that are part of the land near a chunk, and whether they are large ones.
pub fn fires(game: &crate::sim::Game, here: IVec2) -> Vec<(Vec3, bool)> {
    let mut all = Vec::new();
    for x in -1..=1 {
        for z in -1..=1 {
            let Some(k) = game.places.made.get(&(here + IVec2::new(x, z))) else { continue };
            all.extend(k.stations.iter().filter(|s| s.0 == crate::sim::chunk::Station::Fire).map(|s| (s.1 - Vec3::Y * 0.05, x == 0 && z == 0 && here == IVec2::ZERO)));
        }
    }
    all
}
