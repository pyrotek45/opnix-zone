//! Woods and undergrowth: tens of thousands of trees, and grass, ferns and crops wherever
//! somebody is.
//!
//! - **Trees** stand in tiles. A tile is drawn as a handful of plain shapes, a tree to each, until
//!   you come near; then its trees are built whole, and its bushes (see [`crate::bushes`]) with
//!   them. So a forest to the horizon costs a few thousand triangles.
//! - **Undergrowth** ([`oz_core::worldgen::World::undergrowth`]) is not kept anywhere: the tiles
//!   round the camera are grown on threads of their own and let go when it has moved on. A
//!   quarter of it, the biggest, is seen from further off than the rest.

use crate::{
    art::{Art, MeshBuilder},
    settings::Settings,
    view::WorldCamera,
};
use bevy::{
    camera::primitives::Aabb,
    light::NotShadowCaster,
    platform::collections::HashMap,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future},
};
use oz_core::{
    flush::settled,
    model::{BlockModel, Paint, Part},
    worldgen::{
        Prop, PropKind,
        battlefield::{Sprout, SproutKind},
    },
};
use oz_sim::prelude::*;
use std::sync::Arc;

/// How wide a tile of trees is, and one of undergrowth, in metres.
const WOOD_TILE: f32 = 40.0;
const FLOOR_TILE: f32 = 16.0;
/// From how near trees are drawn whole, and how much further off they are let go again.
const WHOLE_FROM: f32 = 95.0;
const LET_GO: f32 = 22.0;
/// How far off undergrowth is seen: the biggest of it, and all of it.
const SPARSE_FROM: f32 = 74.0;
const DENSE_FROM: f32 = 34.0;
/// Most tiles of undergrowth being grown at once, and of trees built in a frame.
const GROWING: usize = 6;
const PLANTED: usize = 2;

/// A tile of trees: what stands in it, and what is drawn of it now.
#[derive(Component)]
pub struct Wood {
    props: Vec<Prop>,
    middle: Vec2,
    /// The whole trees and the bushes, while they are there.
    whole: Vec<Entity>,
}

/// How a prop looks, and how a bush is planted: both `scene`'s own business.
#[derive(Resource, Clone)]
pub struct Nursery {
    /// The model of a tree in the leaves of this map.
    pub model: fn(&Prop, oz_core::worldgen::Layout) -> BlockModel,
    /// Shared shapes of bush, nearest first.
    pub bushes: Arc<Vec<crate::lod::Lod>>,
}

/// Is it a tree, or a bush in a wood?
pub fn grows(kind: PropKind) -> bool {
    matches!(kind, PropKind::Tree | PropKind::Pine | PropKind::Palm | PropKind::Bare | PropKind::Bush)
}

/// Sorts what grows on a big map into tiles and draws the plain version of each.
pub fn plant(commands: &mut Commands, art: &Art, meshes: &mut Assets<Mesh>, map: &oz_core::worldgen::World) {
    let layout = map.recipe.layout;
    let mut tiles: HashMap<(i32, i32), Vec<Prop>> = HashMap::default();
    for prop in map.props.iter().filter(|p| grows(p.kind)) {
        tiles.entry(((prop.pos.x / WOOD_TILE).floor() as i32, (prop.pos.z / WOOD_TILE).floor() as i32)).or_default().push(*prop);
    }
    let tiles: Vec<((i32, i32), Vec<Prop>)> = tiles.into_iter().collect();
    let plain = oz_core::spread::spread(tiles.len(), |i| {
        let mut mesh = MeshBuilder::default();
        tiles[i].1.iter().for_each(|prop| plain_tree(art, &mut mesh, prop, layout));
        mesh.build_fixed()
    });
    for (((x, z), props), plain) in tiles.into_iter().zip(plain) {
        let middle = (Vec2::new(x as f32, z as f32) + 0.5) * WOOD_TILE;
        let mut entity = commands.spawn((MatchEntity, Name::new("wood"), Wood { props, middle, whole: Vec::new() }, Transform::IDENTITY, Visibility::Inherited));
        if let Some((mesh, bounds)) = plain {
            entity.insert((Mesh3d(meshes.add(mesh)), bounds, MeshMaterial3d(art.lit.clone())));
        }
    }
}

/// A tree as a few triangles: a spindle of leaves on a stick.
fn plain_tree(art: &Art, mesh: &mut MeshBuilder, prop: &Prop, layout: oz_core::worldgen::Layout) {
    let (at, s) = (prop.pos, prop.scale);
    let [light, dark] = layout.leaves((prop.yaw * 311.0) as i32);
    // (Firs keep their needles whatever the season.)
    let [light, dark] = if prop.kind == PropKind::Pine { [Paint::Moss, Paint::Leaf] } else { [light, dark] };
    let mut stick = |art: &Art, top: f32, thick: f32, paint: Paint| {
        for k in 0..3 {
            let a = |k: i32| Quat::from_rotation_y(prop.yaw + k as f32 * std::f32::consts::TAU / 3.0) * Vec3::Z * thick;
            art.add_triangle(mesh, [at + a(k), at + a(k + 1), at + Vec3::Y * top], paint);
        }
    };
    // (Low, fat middle, high: heights as shares of its size.)
    let (low, fat, high, wide, sides) = match prop.kind {
        PropKind::Pine => (0.3, 0.36, 1.06, 0.24, 5),
        PropKind::Tree if ((prop.yaw * 1000.0) as i32).rem_euclid(3) == 2 => (0.42, 0.75, 1.15, 0.22, 5),
        PropKind::Tree => (0.5, 0.86, 1.3, 0.56, 6),
        PropKind::Palm => (0.96, 0.98, 1.1, 0.0, 0),
        PropKind::Bare => return stick(art, s, 0.26, Paint::Walnut),
        _ => (0.0, 0.4, 0.95, 0.55, 5),
    };
    if prop.kind != PropKind::Bush {
        stick(art, s * fat, 0.3, Paint::Wood);
    }
    if prop.kind == PropKind::Palm {
        for k in 0..5 {
            let turn = Quat::from_rotation_y(prop.yaw + k as f32 * std::f32::consts::TAU / 5.0);
            let (root, tip) = (at + Vec3::Y * s, at + Vec3::Y * (s - 0.7) + turn * Vec3::Z * 2.3);
            let side = turn * Vec3::X * 0.5;
            let paint = if k % 2 == 0 { light } else { dark };
            let ridge = root.lerp(tip, 0.45) + Vec3::Y * 0.5;
            art.add_triangle(mesh, [root, ridge + side, tip], paint);
            art.add_triangle(mesh, [root, tip, ridge - side], paint);
        }
        return;
    }
    let ring = |k: i32| at + Vec3::Y * s * fat + Quat::from_rotation_y(prop.yaw + k as f32 * std::f32::consts::TAU / sides as f32) * Vec3::Z * s * wide * if k.rem_euclid(sides) % 2 == 0 { 1.08 } else { 0.92 };
    let snowed = layout.floor() == oz_core::worldgen::Floor::Snow && prop.kind == PropKind::Pine;
    for k in 0..sides {
        let paint = if snowed && k % 2 == 0 { Paint::Frost } else if k % 3 == 0 { light } else { dark };
        art.add_triangle(mesh, [ring(k), ring(k + 1), at + Vec3::Y * s * high], paint);
        art.add_triangle(mesh, [ring(k + 1), ring(k), at + Vec3::Y * s * low], dark);
    }
}

/// Builds the trees that have come near whole, and lets the far ones go back to plain.
fn tend(mut commands: Commands, art: Res<Art>, map: Res<Map>, nursery: Option<Res<Nursery>>, mut meshes: ResMut<Assets<Mesh>>, cameras: Query<&Transform, With<WorldCamera>>, mut woods: Query<(Entity, &mut Wood, &mut Visibility)>) {
    let (Ok(eye), Some(nursery)) = (cameras.single(), nursery) else { return };
    let eye = eye.translation.xz();
    let mut near: Vec<(f32, Entity)> = Vec::new();
    for (entity, mut wood, mut visibility) in &mut woods {
        let far = ((eye - wood.middle).abs() - WOOD_TILE * 0.5).max(Vec2::ZERO).length();
        if wood.whole.is_empty() && far < WHOLE_FROM {
            near.push((far, entity));
        } else if !wood.whole.is_empty() && far > WHOLE_FROM + LET_GO {
            wood.whole.drain(..).for_each(|e| commands.entity(e).despawn());
            *visibility = Visibility::Inherited;
        }
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let layout = map.recipe.layout;
    for (_, entity) in near.into_iter().take(PLANTED) {
        let Ok((_, mut wood, mut visibility)) = woods.get_mut(entity) else { continue };
        let mut mesh = MeshBuilder::default();
        let mut whole = Vec::new();
        for prop in &wood.props {
            if prop.kind == PropKind::Bush {
                let shape = (prop.yaw * 100.0) as usize % nursery.bushes.len().max(1);
                let Some(lod) = nursery.bushes.get(shape) else { continue };
                let bush = commands
                    .spawn((
                        MatchEntity,
                        crate::bushes::Bush { yaw: prop.yaw, radius: 0.75 * prop.scale, shake: 0.0, heard: 0.0 },
                        Transform::from_translation(prop.pos).with_rotation(Quat::from_rotation_y(prop.yaw)).with_scale(Vec3::splat(prop.scale)),
                        Visibility::Inherited,
                    ))
                    .with_child((Mesh3d(lod.levels[0].1.clone()), lod.clone(), MeshMaterial3d(art.lit.clone())))
                    .id();
                whole.push(bush);
                continue;
            }
            // (Only palms are turned as a whole; the others are turned within.)
            let yaw = if prop.kind == PropKind::Palm { prop.yaw } else { 0.0 };
            let place = Transform::from_translation(prop.pos).with_rotation(Quat::from_rotation_y(yaw));
            settled(&(nursery.model)(prop, layout)).iter().for_each(|part: &Part| art.add_part(&mut mesh, part, place));
        }
        if let Some((mesh, bounds)) = mesh.build_fixed() {
            whole.push(commands.spawn((MatchEntity, Name::new("trees"), Mesh3d(meshes.add(mesh)), bounds, MeshMaterial3d(art.lit.clone()), Transform::IDENTITY, Visibility::Inherited)).id());
        }
        wood.whole = whole;
        *visibility = Visibility::Hidden;
    }
}

/// The undergrowth round the camera, by tiles.
#[derive(Resource, Default)]
struct Floor {
    tiles: HashMap<(i32, i32), Growing>,
}

enum Growing {
    /// On its way: the biggest of it, and the rest.
    Seed(Task<[Option<(Mesh, Aabb)>; 2]>),
    Up([Option<Entity>; 2]),
}

fn grow_floor(mut commands: Commands, art: Res<Art>, map: Res<Map>, settings: Res<Settings>, mut floor: ResMut<Floor>, mut meshes: ResMut<Assets<Mesh>>, cameras: Query<&Transform, With<WorldCamera>>, mut shown: Query<&mut Visibility>) {
    if !(map.recipe.layout.is_country() || map.soil().is_some()) || settings.undergrowth == 0 {
        if !floor.tiles.is_empty() {
            clear_floor(&mut commands, &mut floor);
        }
        return;
    }
    let Ok(eye) = cameras.single() else { return };
    // (Nobody sees grass from a helicopter.)
    let up = (eye.translation.y - map.height(eye.translation.x, eye.translation.z)).max(0.0);
    let eye = eye.translation.xz();
    let reach = if settings.undergrowth >= 2 { 1.0 } else { 0.55 };
    let far = |(x, z): (i32, i32)| ((eye - (Vec2::new(x as f32, z as f32) + 0.5) * FLOOR_TILE).abs() - FLOOR_TILE * 0.5).max(Vec2::ZERO).length().hypot(up);
    floor.tiles.retain(|key, tile| {
        if far(*key) < SPARSE_FROM * reach + FLOOR_TILE {
            return true;
        }
        if let Growing::Up(entities) = tile {
            entities.iter().flatten().for_each(|e| commands.entity(*e).despawn());
        }
        false
    });
    let mut growing = 0;
    for (key, tile) in &mut floor.tiles {
        match tile {
            Growing::Seed(task) => match block_on(future::poll_once(task)) {
                Some(grown) => {
                    *tile = Growing::Up(grown.map(|grown| {
                        let (mesh, bounds) = grown?;
                        Some(commands.spawn((MatchEntity, Name::new("undergrowth"), Mesh3d(meshes.add(mesh)), bounds, MeshMaterial3d(art.lit.clone()), Transform::IDENTITY, NotShadowCaster)).id())
                    }));
                }
                None => growing += 1,
            },
            Growing::Up([_, Some(dense)]) => {
                if let Ok(mut visibility) = shown.get_mut(*dense) {
                    visibility.set_if_neq(if far(*key) < DENSE_FROM * reach { Visibility::Inherited } else { Visibility::Hidden });
                }
            }
            Growing::Up(_) => {}
        }
    }
    let here = (eye / FLOOR_TILE).floor();
    let n = (SPARSE_FROM * reach / FLOOR_TILE).ceil() as i32;
    let mut wanted: Vec<(i32, i32)> = (-n..=n).flat_map(|z| (-n..=n).map(move |x| (here.x as i32 + x, here.y as i32 + z))).filter(|key| far(*key) < SPARSE_FROM * reach && !floor.tiles.contains_key(key)).collect();
    wanted.sort_by(|a, b| far(*a).total_cmp(&far(*b)));
    for key in wanted.into_iter().take(GROWING.saturating_sub(growing)) {
        let (map, art) = (map.0.clone(), art.clone());
        let task = AsyncComputeTaskPool::get().spawn(async move {
            let mut layers = [MeshBuilder::default(), MeshBuilder::default()];
            for (i, sprout) in map.undergrowth(Vec2::new(key.0 as f32, key.1 as f32) * FLOOR_TILE, FLOOR_TILE).iter().enumerate() {
                sprout_mesh(&art, &mut layers[usize::from(i % 4 != 0)], sprout, i as u32);
            }
            layers.map(MeshBuilder::build_fixed)
        });
        floor.tiles.insert(key, Growing::Seed(task));
    }
}

fn clear_floor(commands: &mut Commands, floor: &mut Floor) {
    for (_, tile) in floor.tiles.drain() {
        if let Growing::Up(entities) = tile {
            entities.iter().flatten().for_each(|e| commands.entity(*e).try_despawn());
        }
    }
}

/// A leaf or blade seen from both sides: from its foot, `lean` out and `tall` high.
fn blade(art: &Art, mesh: &mut MeshBuilder, foot: Vec3, turn: Quat, (lean, tall, wide): (f32, f32, f32), paint: Paint) {
    let side = turn * Vec3::X * wide * 0.5;
    let tip = foot + turn * Vec3::Z * lean + Vec3::Y * tall;
    art.add_triangle(mesh, [foot - side, foot + side, tip], paint);
    art.add_triangle(mesh, [foot + side, foot - side, tip], paint);
}

fn sprout_mesh(art: &Art, mesh: &mut MeshBuilder, sprout: &Sprout, salt: u32) {
    let Sprout { kind, at, yaw, scale: s, paints: [main, tip] } = *sprout;
    let foot = at - Vec3::Y * 0.03;
    // (No two alike: a number of its own for each leaf.)
    let odd = |k: u32| ((k.wrapping_mul(2654435761).wrapping_add(salt.wrapping_mul(40503)) >> 16) & 255) as f32 / 255.0;
    let round = |k: u32, n: u32| Quat::from_rotation_y(yaw + (k as f32 + 0.6 * odd(k)) * std::f32::consts::TAU / n as f32);
    match kind {
        SproutKind::Grass => (0..6).for_each(|k| {
            let turn = round(k, 6);
            blade(art, mesh, foot + turn * Vec3::Z * 0.1 * odd(k + 9), turn, (0.1 + 0.12 * odd(k + 20), (0.2 + 0.2 * odd(k + 3)) * s, 0.045), if k % 3 == 0 { tip } else { main });
        }),
        SproutKind::Tall => (0..7).for_each(|k| {
            let turn = round(k, 7);
            blade(art, mesh, foot + turn * Vec3::Z * 0.12 * odd(k + 9), turn, (0.12 + 0.3 * odd(k + 20), (0.5 + 0.4 * odd(k + 3)) * s, 0.05), if k % 2 == 0 { tip } else { main });
        }),
        SproutKind::Fern => (0..7).for_each(|k| {
            // Each frond rises, then arches over.
            let turn = round(k, 7);
            let (out, high) = (0.32 * s, (0.36 + 0.14 * odd(k)) * s);
            let elbow = foot + turn * Vec3::Z * out + Vec3::Y * high;
            let side = turn * Vec3::X * 0.09 * s;
            let end = foot + turn * Vec3::Z * out * 2.3 + Vec3::Y * high * 0.62;
            let (low, paint) = (foot, if k % 3 == 0 { tip } else { main });
            for t in [[low, elbow + side, elbow - side], [low, elbow - side, elbow + side], [elbow - side, elbow + side, end], [elbow + side, elbow - side, end]] {
                art.add_triangle(mesh, t, paint);
            }
        }),
        SproutKind::Reed => (0..6).for_each(|k| {
            let turn = round(k, 6);
            let root = foot + turn * Vec3::Z * 0.22 * odd(k + 5);
            let tall = (1.1 + 0.8 * odd(k + 3)) * s;
            blade(art, mesh, root, turn, (0.12, tall, 0.05), main);
            if k % 2 == 0 {
                art.add_part(mesh, &Part { shape: oz_core::model::Shape::Cylinder, paint: tip, pos: root + Vec3::Y * tall * 0.9, size: Vec3::new(0.055, 0.24, 0.055), rot: Quat::IDENTITY, anim: oz_core::model::Anim::None }, Transform::IDENTITY);
            }
        }),
        SproutKind::Flower => (0..4).for_each(|k| {
            let turn = round(k, 4);
            let tall = (0.26 + 0.2 * odd(k + 3)) * s;
            let root = foot + turn * Vec3::Z * 0.16 * odd(k + 5);
            blade(art, mesh, root, turn, (0.03, tall, 0.03), main);
            let head = root + turn * Vec3::Z * 0.03 + Vec3::Y * tall;
            for j in 0..3 {
                let petal = Quat::from_rotation_y(j as f32 * 2.1 + yaw);
                blade(art, mesh, head - Vec3::Y * 0.02, petal, (0.07, 0.045, 0.09), tip);
            }
        }),
        SproutKind::Stone => {
            let size = Vec3::new(0.2, 0.13, 0.16) * s;
            art.add_part(mesh, &Part { shape: oz_core::model::Shape::Shard, paint: main, pos: foot + Vec3::Y * size.y * 0.5, size, rot: Quat::from_rotation_y(yaw), anim: oz_core::model::Anim::None }, Transform::IDENTITY);
        }
        SproutKind::Cap => (0..4).for_each(|k| {
            let turn = round(k, 4);
            let tall = (0.14 + 0.24 * odd(k + 3)) * s;
            let root = foot + turn * Vec3::Z * 0.2 * odd(k + 5) * s;
            blade(art, mesh, root, turn, (0.0, tall, 0.05), main);
            let wide = (0.12 + 0.12 * odd(k + 8)) * s;
            art.add_part(mesh, &Part { shape: oz_core::model::Shape::Cone, paint: tip, pos: root + Vec3::Y * tall, size: Vec3::new(wide, wide * 0.55, wide), rot: Quat::IDENTITY, anim: oz_core::model::Anim::None }, Transform::IDENTITY);
        }),
        SproutKind::Twig => {
            let way = Quat::from_rotation_y(yaw);
            for (k, bend) in [(0u32, 0.0f32), (1, 0.7), (2, -0.6)] {
                let turn = way * Quat::from_rotation_y(bend);
                let from = foot + way * Vec3::Z * 0.22 * k as f32 * s + Vec3::Y * 0.06;
                blade(art, mesh, from, turn, (0.75 * s, 0.05 + 0.16 * k as f32, 0.09), main);
            }
        }
        SproutKind::Wheat => (0..5).for_each(|k| {
            let turn = round(k, 5);
            let root = foot + turn * Vec3::Z * 0.3 * odd(k + 5);
            let tall = (0.72 + 0.2 * odd(k + 3)) * s;
            blade(art, mesh, root, turn, (0.1, tall, 0.05), main);
            blade(art, mesh, root + turn * Vec3::Z * 0.07 + Vec3::Y * tall * 0.78, turn, (0.09, 0.24, 0.09), tip);
        }),
        SproutKind::Maize => {
            blade(art, mesh, foot, round(0, 1), (0.05, 1.7 * s, 0.09), main);
            (0..5).for_each(|k| blade(art, mesh, foot + Vec3::Y * (0.35 + 0.22 * k as f32) * s, round(k * 2, 5), (0.42, 0.22, 0.09), main));
            blade(art, mesh, foot + Vec3::Y * 1.0 * s, round(3, 4), (0.12, 0.26, 0.08), tip);
        }
    }
}

pub struct WoodsPlugin;

impl Plugin for WoodsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Floor>()
            .add_systems(Update, (tend, grow_floor).run_if(in_state(MatchPhase::Active)))
            .add_systems(OnExit(MatchPhase::Active), |mut commands: Commands, mut floor: ResMut<Floor>| clear_floor(&mut commands, &mut floor));
    }
}
