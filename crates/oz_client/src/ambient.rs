//! The living parts of a map that are only for the eyes: grass, the fountain's spray, flags
//! rippling on the rooftops, and the weather - rain streaking past the camera, grey light for
//! overcast days, thick fog. (The clouds are in `sky`.)

use crate::{
    ClientSet,
    art::Art,
    statics::Statics,
    view::WorldCamera,
};
use bevy::{light::{NotShadowCaster, NotShadowReceiver}, prelude::*};
use oz_core::worldgen::Weather;
use oz_sim::prelude::*;

const RAIN_DROPS: usize = 700;
const SPRAY: usize = 70;

#[derive(Component)]
struct Droplet {
    velocity: Vec3,
    life: f32,
}

#[derive(Component)]
struct Flag {
    phase: f32,
}

#[derive(Component)]
struct RainDrop {
    /// Seconds its splash still shows; 0 while it falls.
    splash: f32,
}

pub struct AmbientPlugin;

impl Plugin for AmbientPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(MatchPhase::Active), dress_world.after(crate::scene::BuildScene))
            .add_systems(Update, (fountain, flags, rain).in_set(ClientSet::Present).run_if(in_state(MatchPhase::Active)));
    }
}

fn dress_world(mut commands: Commands, map: Res<Map>, rules: Res<Rules>, art: Res<Art>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mut rng = Rng::new(rules.recipe.seed ^ 0x9a55);
    // Grass: a few tilted blades per tuft, tiled so the far ones cost nothing (see `statics`).
    let mut grass = Statics::default();
    for tuft in &map.grass {
        for _ in 0..3 {
            let lean = Quat::from_euler(EulerRot::YXZ, rng.range(0.0, std::f32::consts::TAU), rng.range(-0.35, 0.35), rng.range(-0.35, 0.35));
            let height = rng.range(0.18, 0.42);
            let at = *tuft + Vec3::new(rng.range(-0.2, 0.2), -0.02, rng.range(-0.2, 0.2));
            let paint = if rng.chance(0.5) { Paint::Leaf } else { Paint::LeafLight };
            grass.blade(at, lean, height, paint);
        }
    }
    grass.spawn(&art, &mut commands, &mut meshes, &art.lit, &art.unlit, map.recipe.layout.is_great());

    // Flags on their poles.
    for (i, top) in map.flags.iter().enumerate() {
        let paint = [Paint::Red, Paint::Gold, Paint::Teal, Paint::Coral][i % 4];
        commands
            .spawn((MatchEntity, Flag { phase: i as f32 * 1.7 }, Transform::from_translation(*top), Visibility::Inherited))
            .with_children(|pivot| {
                pivot.spawn((Mesh3d(art.primitive(Shape::Cube)), MeshMaterial3d(art.paint(paint)), Transform::from_xyz(0.5, -0.25, 0.0).with_scale(Vec3::new(1.0, 0.55, 0.03)), NotShadowCaster));
            });
    }

    // Rain: a cloud of streaks that follows the camera around (hidden until it rains).
    commands.insert_resource(Shelter::over(&map));
    let water = materials.add(StandardMaterial { base_color: Color::srgba(0.72, 0.82, 0.9, 0.42), unlit: true, alpha_mode: AlphaMode::Blend, ..default() });
    for _ in 0..RAIN_DROPS {
        let at = Vec3::new(rng.range(-18.0, 18.0), rng.range(0.0, 22.0), rng.range(-18.0, 18.0));
        commands.spawn((MatchEntity, RainDrop { splash: 0.0 }, Mesh3d(art.primitive(Shape::Cube)), MeshMaterial3d(water.clone()), Transform::from_translation(at).with_scale(STREAK), NotShadowCaster, NotShadowReceiver, Visibility::Hidden));
    }
}

/// What stands between the sky and the ground: the height of the highest thing over each square
/// metre, so rain stops on roofs and never falls indoors.
#[derive(Resource)]
struct Shelter {
    half: f32,
    side: usize,
    tops: Vec<f32>,
}

impl Shelter {
    fn over(map: &oz_core::worldgen::World) -> Self {
        let half = map.blocks.iter().fold(20.0f32, |h, b| h.max(b.aabb.min().x.abs()).max(b.aabb.max().x.abs()).max(b.aabb.min().z.abs()).max(b.aabb.max().z.abs())).min(760.0) + 1.0;
        let side = (half * 2.0).ceil() as usize;
        let rows = oz_core::spread::spread(side, |z| (0..side).map(|x| map.height(x as f32 + 0.5 - half, z as f32 + 0.5 - half).max(map.water)).collect::<Vec<_>>());
        let mut shelter = Self { half, side, tops: rows.concat() };
        for block in &map.blocks {
            shelter.cover(block.aabb.min(), block.aabb.max());
        }
        for roof in &map.roofs {
            let lo = roof.points.iter().copied().fold(Vec3::MAX, Vec3::min);
            let hi = roof.points.iter().copied().fold(Vec3::MIN, Vec3::max);
            // A slope sheds water at about half its height.
            shelter.cover(lo, Vec3::new(hi.x, (lo.y + hi.y) * 0.5, hi.z));
        }
        shelter
    }

    /// Something from `lo` to `hi`: covers every square metre it reaches the middle of.
    fn cover(&mut self, lo: Vec3, hi: Vec3) {
        let cell = |v: f32| (v + self.half).clamp(0.0, self.side as f32 - 1.0);
        let (x0, x1) = (cell(lo.x - 0.4).ceil() as usize, cell(hi.x + 0.4).floor() as usize);
        let (z0, z1) = (cell(lo.z - 0.4).ceil() as usize, cell(hi.z + 0.4).floor() as usize);
        for z in z0..z1 {
            for x in x0..x1 {
                let top = &mut self.tops[z * self.side + x];
                *top = top.max(hi.y);
            }
        }
    }

    /// The height rain lands at.
    fn top(&self, x: f32, z: f32) -> f32 {
        let (x, z) = (x + self.half, z + self.half);
        if x < 0.0 || z < 0.0 || x as usize >= self.side || z as usize >= self.side { f32::MIN } else { self.tops[z as usize * self.side + x as usize] }
    }
}

/// The fountain throws up water that falls back into the bowl.
fn fountain(time: Res<Time>, map: Res<Map>, art: Res<Art>, mut commands: Commands, mut drops: Query<(Entity, &mut Transform, &mut Droplet)>, mut seed: Local<u32>, mut timer: Local<f32>) {
    let Some(top) = map.fountain else { return };
    let dt = time.delta_secs().min(0.05);
    let mut alive = 0;
    for (entity, mut transform, mut drop) in &mut drops {
        drop.life -= dt;
        drop.velocity.y -= 9.8 * dt;
        transform.translation += drop.velocity * dt;
        if drop.life <= 0.0 || transform.translation.y < top.y - 2.6 {
            commands.entity(entity).despawn();
        } else {
            alive += 1;
        }
    }
    *timer -= dt;
    while *timer <= 0.0 && alive < SPRAY {
        *timer += 0.025;
        *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let angle = (*seed >> 8) as f32 / (1u32 << 24) as f32 * std::f32::consts::TAU;
        let out = 0.6 + ((*seed >> 4) & 0xff) as f32 / 255.0 * 0.8;
        let velocity = Vec3::new(angle.cos() * out, 3.4, angle.sin() * out);
        let paint = if (*seed).is_multiple_of(3) { Paint::White } else { Paint::Aether };
        commands.spawn((MatchEntity, Droplet { velocity, life: 1.6 }, Mesh3d(art.primitive(Shape::Shard)), MeshMaterial3d(art.paint(paint)), Transform::from_translation(top).with_scale(Vec3::splat(0.07)), NotShadowCaster));
        alive += 1;
    }
}

/// Flags flap: a swinging heading and a rippling width.
fn flags(time: Res<Time>, mut flags: Query<(&mut Transform, &Flag)>) {
    let t = time.elapsed_secs();
    for (mut transform, flag) in &mut flags {
        let p = t * 3.1 + flag.phase;
        transform.rotation = Quat::from_rotation_y(0.6 + 0.25 * p.sin() + 0.1 * (p * 2.3).sin());
        transform.scale = Vec3::new(1.0 - 0.12 * (p * 1.7).sin().abs(), 1.0, 1.0);
    }
}

const STREAK: Vec3 = Vec3::new(0.014, 0.75, 0.014);
/// How long a splash shows, seconds.
const SPLASH: f32 = 0.11;

/// Rain streaks fall round the camera, splash on whatever is highest under them - the ground, a
/// roof - and start again from the top.
fn rain(time: Res<Time>, state: Res<MatchState>, shelter: Res<Shelter>, camera: Query<&Transform, (With<WorldCamera>, Without<RainDrop>)>, mut drops: Query<(&mut Transform, &mut Visibility, &mut RainDrop)>, mut was: Local<bool>) {
    let Ok(camera) = camera.single() else { return };
    let dt = time.delta_secs().min(0.05);
    let wind = Vec3::new(1.5, -19.0, 0.6);
    let raining = state.weather == Weather::Rain;
    if !raining && !*was {
        return;
    }
    *was = raining;
    let eye = camera.translation;
    for (mut transform, mut visibility, mut drop) in &mut drops {
        if !raining {
            *visibility = Visibility::Hidden;
            continue;
        }
        let mut at = transform.translation;
        let falling = drop.splash <= 0.0;
        if falling {
            at += wind * dt;
        } else {
            drop.splash -= dt;
        }
        // Keep every drop inside a box around the camera.
        for axis in [0usize, 2] {
            at[axis] = eye[axis] + (at[axis] - eye[axis] + 18.0).rem_euclid(36.0) - 18.0;
        }
        let floor = shelter.top(at.x, at.z);
        // Landed (or carried under a roof by the wind): splash, or go back up if out of sight.
        if falling && at.y - STREAK.y * 0.5 < floor {
            if at.y > floor - 1.5 {
                at.y = floor + 0.03;
                drop.splash = SPLASH;
            } else {
                at.y += 22.0;
            }
        } else if at.y < eye.y - 6.0 || (!falling && drop.splash <= 0.0) {
            at.y = eye.y + 14.0 + (at.x * 7.3 + at.z * 3.1).rem_euclid(4.0);
        } else if at.y > eye.y + 22.0 {
            at.y = eye.y + 16.0;
        }
        transform.translation = at;
        transform.scale = if drop.splash > 0.0 { Vec3::new(0.05, 0.02, 0.05) + Vec3::new(0.12, 0.05, 0.12) * (1.0 - drop.splash / SPLASH) } else { STREAK };
        let wanted = if at.y < floor { Visibility::Hidden } else { Visibility::Inherited };
        if *visibility != wanted {
            *visibility = wanted;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oz_core::worldgen::{Biome, World as GameMap, WorldRecipe};

    #[test]
    fn rain_lands_on_roofs_not_in_rooms() {
        let map = GameMap::generate(WorldRecipe::town(5, Biome::IronShoals));
        let shelter = Shelter::over(&map);
        let mut rooms = 0;
        for door in &map.doors {
            // Just inside or outside every door: whichever side is under a ceiling is dry.
            for side in [-1.5f32, 1.5] {
                let at = door.center + door.ways().1 * side;
                let roofed = map.blocks.iter().any(|b| b.aabb.min().y > at.y + 2.0 && b.aabb.min().x < at.x - 0.6 && b.aabb.max().x > at.x + 0.6 && b.aabb.min().z < at.z - 0.6 && b.aabb.max().z > at.z + 0.6);
                if roofed {
                    rooms += 1;
                    assert!(shelter.top(at.x, at.z) > at.y + 1.9, "rain falls indoors at {at}");
                }
            }
        }
        assert!(rooms > 5, "found rooms to check: {rooms}");
    }
}
