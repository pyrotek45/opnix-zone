//! Draws `oz_core::particles` and feeds it from the game.
//!
//! Every live particle becomes one camera-facing quad; all of them go into two meshes rebuilt
//! each frame (glowing ones added on top, plain ones blended), so a screen full of sparks is
//! two draw calls. The effects come from [`FxEvent`]s (explosions, husks coming apart, bullet
//! impacts, beams, arcs), from projectiles in flight (trails) and from the map itself (fire
//! licking up off every brazier).

use crate::{ClientSet, view::WorldCamera};
use bevy::{
    asset::RenderAssetUsages,
    pbr::NotShadowCaster,
    prelude::*,
    render::{
        mesh::{Indices, PrimitiveTopology},
        render_resource::{Extent3d, TextureDimension, TextureFormat},
        view::NoFrustumCulling,
    },
};
use oz_core::{
    content::ShotLook,
    model::Paint,
    particles::{Blend, Emitter, Particles, preset},
};
use oz_sim::{combat::Projectile, prelude::*};

/// Most particles alive at once.
const CAPACITY: usize = 6000;
/// Flames further than this from the camera are left alone.
const FLAME_REACH: f32 = 40.0;

/// The particle pool, for anything in the client that wants to throw some.
#[derive(Resource)]
pub struct Sparks(pub Particles);

impl Default for Sparks {
    fn default() -> Self {
        Self(Particles::new(CAPACITY))
    }
}

#[derive(Component)]
struct Batch(Blend);

pub struct ParticlesPlugin;

impl Plugin for ParticlesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Sparks>()
            .add_systems(Startup, setup)
            .add_systems(Update, (from_events, trails, flames).in_set(ClientSet::Present).run_if(in_state(MatchPhase::Active)))
            .add_systems(PostUpdate, draw.before(TransformSystem::TransformPropagate))
            .add_systems(OnExit(MatchPhase::Active), |mut sparks: ResMut<Sparks>| sparks.0.live.clear());
    }
}

/// A soft round dot, white, fading to clear at the rim.
fn dot_image() -> Image {
    let size = 32u32;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let d = Vec2::new(x as f32 + 0.5 - 16.0, y as f32 + 0.5 - 16.0).length() / 16.0;
            let a = (1.0 - d).clamp(0.0, 1.0);
            let a = a * a * (3.0 - 2.0 * a);
            data.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
        }
    }
    Image::new(Extent3d { width: size, height: size, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

fn empty_mesh() -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, Vec::<[f32; 3]>::new())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, Vec::<[f32; 2]>::new())
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, Vec::<[f32; 4]>::new())
        .with_inserted_indices(Indices::U32(Vec::new()))
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let dot = images.add(dot_image());
    for blend in [Blend::Plain, Blend::Glow] {
        let material = materials.add(StandardMaterial {
            base_color_texture: Some(dot.clone()),
            unlit: true,
            alpha_mode: if blend == Blend::Glow { AlphaMode::Add } else { AlphaMode::Blend },
            cull_mode: None,
            fog_enabled: blend == Blend::Plain,
            ..default()
        });
        commands.spawn((Batch(blend), Mesh3d(meshes.add(empty_mesh())), MeshMaterial3d(material), Transform::IDENTITY, Visibility::Visible, NoFrustumCulling, NotShadowCaster));
    }
}

/// Moves the pool on and rebuilds both meshes facing the camera.
fn draw(
    time: Res<Time>,
    mut sparks: ResMut<Sparks>,
    camera: Query<&Transform, With<WorldCamera>>,
    batches: Query<(&Batch, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut was_empty: Local<[bool; 2]>,
) {
    let dt = time.delta_secs().min(0.1);
    sparks.0.step(dt);
    let Ok(camera) = camera.single() else { return };
    let (right, up) = (camera.right().as_vec3(), camera.up().as_vec3());
    for (batch, mesh) in &batches {
        let count = sparks.0.live.iter().filter(|p| p.blend == batch.0).count();
        // An empty batch that was already empty needs no new mesh (and no upload).
        let slot = usize::from(batch.0 == Blend::Glow);
        if count == 0 && was_empty[slot] {
            continue;
        }
        was_empty[slot] = count == 0;
        let Some(mesh) = meshes.get_mut(&mesh.0) else { continue };
        let mut positions = Vec::with_capacity(count * 4);
        let mut uvs = Vec::with_capacity(count * 4);
        let mut colors = Vec::with_capacity(count * 4);
        let mut indices = Vec::with_capacity(count * 6);
        for p in sparks.0.live.iter().filter(|p| p.blend == batch.0) {
            let half = p.size_now() * 0.5;
            // A little spin so a cloud of dots never lines up.
            let (s, c) = (p.seed * std::f32::consts::TAU + p.age * (p.seed - 0.5) * 3.0).sin_cos();
            let (r, u) = ((right * c + up * s) * half, (up * c - right * s) * half);
            let mut color = p.color_now();
            if batch.0 == Blend::Glow {
                // Additive: premultiply, and let hot colours burn towards white.
                let a = color[3].max(0.0);
                color = [color[0] * a, color[1] * a, color[2] * a, 1.0];
            }
            let base = positions.len() as u32;
            for (corner, uv) in [(-r - u, [0.0, 1.0]), (r - u, [1.0, 1.0]), (r + u, [1.0, 0.0]), (-r + u, [0.0, 0.0])] {
                positions.push((p.pos + corner).to_array());
                uvs.push(uv);
                colors.push(color);
            }
            indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        mesh.insert_indices(Indices::U32(indices));
    }
}

/// The emitter that suits a tracer colour (for impacts and beams).
pub(crate) fn tinted(base: Emitter, paint: Paint) -> Emitter {
    let tint = match paint {
        Paint::Red | Paint::Coral => [6.0, 0.9, 0.5],
        Paint::Green | Paint::LeafLight => [1.0, 5.0, 0.8],
        Paint::Blue | Paint::Teal | Paint::Aether => [1.0, 3.0, 6.0],
        Paint::Violet | Paint::Purple => [3.5, 1.0, 6.0],
        Paint::Gold | Paint::Glow | Paint::Spark => [6.0, 4.0, 1.2],
        Paint::White => [5.0, 5.0, 5.5],
        _ => return base,
    };
    let (mut born, mut dies) = base.color;
    born[..3].copy_from_slice(&tint);
    dies[..3].copy_from_slice(&[tint[0] * 0.3, tint[1] * 0.3, tint[2] * 0.3]);
    Emitter { color: (born, dies), ..base }
}

fn from_events(mut events: EventReader<FxEvent>, mut sparks: ResMut<Sparks>, map: Res<Map>, camera: Query<&Transform, With<WorldCamera>>, recent: Res<crate::actors::RecentBolts>) {
    let eye = camera.single().map_or(Vec3::ZERO, |c| c.translation);
    let floor = |at: Vec3| Some(map.height(at.x, at.z).max(map.horde.as_ref().map_or(f32::MIN, |l| l.ground)).min(at.y));
    let p = &mut sparks.0;
    for event in events.read() {
        match event {
            FxEvent::Explosion { at, radius } => {
                let scale = (radius / 4.0).clamp(0.4, 2.5);
                if let Some(tint) = recent.tint_at(*at) {
                    // A plasma bolt's burst: a spray of sparks and motes in its colour. No fireball:
                    // its big sprites wash out to a pale globe in the fog.
                    let dim = |e: Emitter, k: f32, count: (u16, u16)| {
                        let e = tinted(e, tint);
                        let f = |c: [f32; 4]| [c[0] * k, c[1] * k, c[2] * k, c[3]];
                        Emitter { count, color: (f(e.color.0), f(e.color.1)), ..e }
                    };
                    p.burst(&dim(preset::SPARKS, 0.9, (16, 24)), *at, Vec3::Y, scale * 1.3, floor(*at));
                    p.burst(&dim(preset::PLASMA, 0.4, (8, 12)), *at, Vec3::Y, scale * 1.6, None);
                    continue;
                }
                p.burst(&preset::FIREBALL, *at, Vec3::Y, scale, None);
                p.burst(&preset::EMBERS, *at, Vec3::Y, scale, floor(*at));
                p.burst(&preset::SMOKE, *at + Vec3::Y * 0.5, Vec3::Y, scale, None);
                p.burst(&preset::SPARKS, *at, Vec3::Y, scale, floor(*at));
            }
            FxEvent::EnemyDied { at, .. } => {
                p.burst(&preset::SCRAP, *at, Vec3::Y, 1.0, floor(*at));
                p.burst(&preset::SPARKS, *at, Vec3::Y, 0.8, floor(*at));
                p.burst(&preset::DUST, *at - Vec3::Y * 0.5, Vec3::Y, 0.8, None);
            }
            FxEvent::Shot { from, to, beam, tracer, .. } => {
                if eye.distance(*to) > 70.0 {
                    continue;
                }
                let back = (*from - *to).normalize_or(Vec3::Y);
                if *beam {
                    p.line(&tinted(preset::BEAM, *tracer), *from, *to, 3.0);
                    p.burst(&tinted(preset::IMPACT, *tracer), *to, back, 0.6, floor(*to));
                } else if from.distance(*to) < 199.0 {
                    p.burst(&tinted(preset::IMPACT, *tracer), *to, back, 1.0, floor(*to));
                }
            }
            FxEvent::Arc { from, to } => {
                p.line(&preset::ZAP, *from, *to, 2.0);
                p.burst(&preset::ZAP, *to, Vec3::Y, 1.0, None);
            }
            // Acid splashes and husks landing from a pounce.
            FxEvent::Sound { sfx: oz_core::synth::Sfx::Spit, at: Some(at) } => {
                p.burst(&preset::ACID, *at, Vec3::Y, 1.2, floor(*at));
            }
            FxEvent::Sound { sfx: oz_core::synth::Sfx::Land, at: Some(at) } => {
                p.burst(&preset::DUST, *at, Vec3::Y, 1.0, None);
            }
            _ => {}
        }
    }
}

/// Trails behind things in flight: rockets smoke, acid drips, bolts and plasma glow.
fn trails(time: Res<Time>, mut sparks: ResMut<Sparks>, shots: Query<(&Transform, &Projectile, Option<&crate::actors::BoltTint>)>, mut carry: Local<f32>) {
    *carry += time.delta_secs();
    if *carry < 1.0 / 40.0 {
        return;
    }
    *carry = 0.0;
    for (transform, shot, tint) in &shots {
        let at = transform.translation;
        let back = -shot.velocity.normalize_or(Vec3::NEG_Z);
        match shot.look {
            ShotLook::Rocket => {
                sparks.0.burst(&Emitter { count: (1, 2), ..preset::FLAME }, at, back, 0.7, None);
                sparks.0.burst(&Emitter { count: (1, 1), life: (0.6, 1.2), ..preset::SMOKE }, at, back, 0.35, None);
            }
            ShotLook::Acid => sparks.0.burst(&Emitter { count: (1, 2), ..preset::ACID }, at, back, 0.5, None),
            ShotLook::Bolt => match tint {
                // A tinted bolt leaves a thicker comet tail in its gun's colour.
                Some(tint) => sparks.0.burst(&Emitter { count: (2, 3), ..tinted(preset::PLASMA, tint.0) }, at, back, 0.5, None),
                None => sparks.0.burst(&Emitter { count: (1, 2), ..preset::PLASMA }, at, back, 0.4, None),
            },
            _ => {}
        }
    }
}

/// Fire on every brazier near the camera.
fn flames(time: Res<Time>, map: Res<Map>, mut sparks: ResMut<Sparks>, camera: Query<&Transform, With<WorldCamera>>, mut carry: Local<f32>) {
    *carry += time.delta_secs();
    if *carry < 1.0 / 20.0 || map.flames.is_empty() {
        return;
    }
    *carry = 0.0;
    let eye = camera.single().map_or(Vec3::ZERO, |c| c.translation);
    for at in map.flames.iter().filter(|at| at.distance(eye) < FLAME_REACH) {
        sparks.0.burst(&preset::FLAME, *at, Vec3::Y, 1.0, None);
        sparks.0.burst(&Emitter { count: (0, 1), life: (0.8, 1.6), ..preset::EMBERS }, *at + Vec3::Y * 0.2, Vec3::Y, 0.15, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tints_keep_alpha_and_change_hue() {
        let red = tinted(preset::IMPACT, Paint::Red);
        assert_eq!(red.color.0[3], preset::IMPACT.color.0[3]);
        assert!(red.color.0[0] > red.color.0[1] * 3.0);
        let plain = tinted(preset::IMPACT, Paint::Steel);
        assert_eq!(plain.color.0, preset::IMPACT.color.0);
    }

    #[test]
    fn the_dot_is_round_and_soft() {
        let image = dot_image();
        let data = image.data.unwrap();
        let alpha = |x: usize, y: usize| data[(y * 32 + x) * 4 + 3];
        assert!(alpha(16, 16) > 240 && alpha(0, 0) == 0 && alpha(0, 16) < 20);
    }
}
