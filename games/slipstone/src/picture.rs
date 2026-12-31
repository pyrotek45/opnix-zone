//! How much gets drawn. The settings say how it should look, and it goes on looking like that: when
//! the machine cannot keep up, the world gets fewer pixels until it can (`oz_engine::small`). Also welds scenery together, so that a garden is
//! a few dozen things to draw and not a thousand.

use crate::{
    marbles::{OwnLight, Whirl},
    race::{Phase, Rig, Run, Scene, Source},
    save::Settings,
    stage::{Alive, Backdrop, Bumped, Kit, Part, SceneRoot},
};
use bevy::{
    anti_alias::fxaa::Fxaa,
    asset::RenderAssetUsages,
    camera::{Hdr, visibility::RenderLayers},
    core_pipeline::prepass::DepthPrepass,
    light::{CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap, NotShadowCaster, NotShadowReceiver, ShadowFilteringMethod},
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    platform::collections::HashMap,
    post_process::bloom::Bloom,
    prelude::*,
};
use oz_engine::{frugal::FrugalPlugin, small::{Share, SmallPlugin, keep_pace}, swift::{Light, SwiftPlugin}};

/// What is drawn right now.
#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub struct Picture {
    /// Of the window's size; the numbers and menus are always sharp.
    pub scale: f32,
    /// Fewer pixels than that while the machine cannot keep up.
    pub follow: bool,
    /// Smoothed edges.
    pub smooth: bool,
    pub bloom: f32,
    /// 0 none, 1 near and plain, 2 far and fine.
    pub shadows: u8,
    /// Smoothed shadow edges: nine looks at the shadow map for every pixel, instead of one.
    pub soft: bool,
    pub hdr: bool,
    /// Light worked out by shorter sums.
    pub lite: bool,
    /// Lamps along the course.
    pub lamps: bool,
    /// Grain in the surfaces.
    pub grain: bool,
    pub flecks: usize,
    pub sparks: f32,
}

impl Picture {
    pub fn new(s: &Settings) -> Self {
        let q = s.quality.min(3) as usize;
        Self {
            scale: s.sharpness.clamp(0.3, 1.0),
            follow: s.auto_detail,
            smooth: q > 1,
            bloom: if q > 1 { s.bloom } else { 0.0 },
            shadows: if s.shadows { [0, 1, 1, 2][q] } else { 0 },
            soft: q >= 2,
            hdr: q > 0,
            lite: q == 0,
            lamps: q > 0,
            grain: q > 0,
            flecks: if s.weather { [12, 40, 100, 220][q] } else { 0 },
            sparks: s.particles * [0.3, 0.6, 1.0, 1.0][q],
        }
    }
}

/// Frames are only judged while the clock runs, and never when a script plays.
fn racing(scene: Res<Scene>, run: Res<Run>, script: Option<Res<crate::shots::Script>>) -> bool {
    *scene == Scene::Race && run.phase == Phase::Going && !run.paused && run.source != Source::Demo && (script.is_none() || std::env::var_os("SLIPSTONE_AUTO").is_some())
}

fn decide(settings: Res<Settings>, mut picture: ResMut<Picture>) {
    picture.set_if_neq(Picture::new(&settings));
}

fn draw_with(
    mut commands: Commands,
    picture: Res<Picture>,
    mut kit: ResMut<Kit>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    cameras: Query<(Entity, Ref<Rig>)>,
    mut suns: Query<(Ref<DirectionalLight>, &mut CascadeShadowConfig)>,
    mut lamps: Query<(Ref<PointLight>, &mut Visibility), Without<OwnLight>>,
    mut map: ResMut<DirectionalLightShadowMap>,
) {
    let fresh = picture.is_changed();
    for (e, rig) in &cameras {
        if !fresh && !rig.is_added() {
            continue;
        }
        let mut camera = commands.entity(e);
        camera.insert((DepthPrepass, Msaa::Off, Fxaa { enabled: picture.smooth, ..default() }, if picture.soft { ShadowFilteringMethod::Gaussian } else { ShadowFilteringMethod::Hardware2x2 }));
        if picture.bloom > 0.0 {
            camera.insert(oz_engine::swift::glow(0.16 * picture.bloom));
        } else {
            camera.remove::<Bloom>();
        }
        if picture.hdr {
            camera.insert(Hdr);
        } else {
            camera.remove::<Hdr>();
        }
    }
    for (sun, mut cascades) in &mut suns {
        if fresh || sun.is_added() {
            *cascades = match picture.shadows {
                2 => CascadeShadowConfigBuilder { num_cascades: 3, minimum_distance: 0.1, maximum_distance: 130.0, first_cascade_far_bound: 16.0, overlap_proportion: 0.2 },
                _ => CascadeShadowConfigBuilder { num_cascades: 1, minimum_distance: 0.1, maximum_distance: 45.0, first_cascade_far_bound: 45.0, overlap_proportion: 0.1 },
            }
            .build();
        }
    }
    for (lamp, mut seen) in &mut lamps {
        if fresh || lamp.is_added() {
            seen.set_if_neq(if picture.lamps { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
    if fresh {
        let size = if picture.shadows == 2 { 2048 } else { 1024 };
        if map.size != size {
            map.size = size;
        }
        kit.set_grain(&mut materials, picture.grain);
    }
}

fn sun(picture: Res<Picture>, mut suns: Query<&mut DirectionalLight>) {
    for mut sun in &mut suns {
        if sun.shadow_maps_enabled != (picture.shadows > 0) {
            sun.shadow_maps_enabled = picture.shadows > 0;
        }
    }
}

/// How many pixels, and how much light, the cameras draw with.
fn spare(picture: Res<Picture>, mut share: ResMut<Share>, mut light: ResMut<Light>) {
    share.set_if_neq(Share { chosen: picture.scale, auto: picture.follow });
    light.set_if_neq(if picture.lite { Light::Short } else { Light::Swift });
}

// ---- Welding ------------------------------------------------------------------------------

#[derive(Default)]
struct Weld {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
    from: Vec<Entity>,
}

impl Weld {
    fn add(&mut self, mesh: &Mesh, at: &Transform, grained: bool) -> bool {
        let floats = |id| match mesh.attribute(id) {
            Some(VertexAttributeValues::Float32x3(v)) => Some(v),
            _ => None,
        };
        let (Some(positions), Some(normals)) = (floats(Mesh::ATTRIBUTE_POSITION), floats(Mesh::ATTRIBUTE_NORMAL)) else { return false };
        // Surfaces with grain have more to them than this; they are one mesh each already.
        if grained || mesh.attribute(Mesh::ATTRIBUTE_COLOR).is_some() || mesh.primitive_topology() != PrimitiveTopology::TriangleList {
            return false;
        }
        let first = self.positions.len() as u32;
        self.positions.extend(positions.iter().map(|p| at.transform_point(Vec3::from(*p)).to_array()));
        let thin = at.scale.recip();
        self.normals.extend(normals.iter().map(|n| (at.rotation * (Vec3::from(*n) * thin)).normalize_or(Vec3::Y).to_array()));
        match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
            Some(VertexAttributeValues::Float32x2(v)) => self.uvs.extend(v),
            _ => self.uvs.resize(self.positions.len(), [0.0; 2]),
        }
        let flip = at.scale.x * at.scale.y * at.scale.z < 0.0;
        let start = self.indices.len();
        match mesh.indices() {
            Some(i) => self.indices.extend(i.iter().map(|i| i as u32 + first)),
            None => self.indices.extend(first..first + positions.len() as u32),
        }
        if flip {
            self.indices[start..].chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
        }
        true
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
            .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// Things that never move apart become one: same parent, same paint, same neighborhood.
fn weld(
    mut commands: Commands,
    scene: Res<Scene>,
    roots: Query<(Entity, Has<Backdrop>), Or<(Added<SceneRoot>, Added<Backdrop>)>>,
    children: Query<&Children>,
    still: Query<
        (&Mesh3d, &MeshMaterial3d<StandardMaterial>, &Transform, &ChildOf, Has<NotShadowCaster>, Has<NotShadowReceiver>, Option<&RenderLayers>),
        (Without<Alive>, Without<Part>, Without<Bumped>, Without<Whirl>, Without<Children>),
    >,
    mut meshes: ResMut<Assets<Mesh>>,
    materials: Res<Assets<StandardMaterial>>,
    kit: Res<crate::stage::Kit>,
) {
    for (root, far) in &roots {
        // (While building, the course is made anew with every change: not worth it.)
        if !far && *scene == Scene::Edit {
            continue;
        }
        let side = if far { 110.0 } else { 40.0 };
        let mut welds: HashMap<_, Weld> = HashMap::default();
        for e in children.iter_descendants(root) {
            let Ok((mesh, paint, at, parent, dark, flat, layers)) = still.get(e) else { continue };
            // Glass is sorted by distance, one by one.
            if materials.get(&paint.0).is_none_or(|m| matches!(m.alpha_mode, AlphaMode::Blend)) {
                continue;
            }
            let Some(mesh) = meshes.get(&mesh.0) else { continue };
            // What is under a turning hub goes round with it, wherever it is.
            let near = if parent.parent() == root { (at.translation / side).round().as_ivec3() * IVec3::new(1, 0, 1) } else { IVec3::ZERO };
            let weld = welds.entry((parent.parent(), paint.0.id(), dark, flat, layers.map(|l| l.iter().collect::<Vec<_>>()), near)).or_default();
            if weld.add(mesh, at, kit.grained(&paint.0)) {
                weld.from.push(e);
            }
        }
        for ((parent, _, dark, flat, layers, _), mut weld) in welds {
            if weld.from.len() < 2 {
                continue;
            }
            let from = std::mem::take(&mut weld.from);
            let Ok((_, paint, ..)) = still.get(from[0]) else { continue };
            let mut one = commands.spawn((Mesh3d(meshes.add(weld.mesh())), paint.clone(), Transform::default(), ChildOf(parent)));
            if dark {
                one.insert(NotShadowCaster);
            }
            if flat {
                one.insert(NotShadowReceiver);
            }
            if let Some(layers) = layers {
                one.insert(RenderLayers::from_layers(&layers));
            }
            for e in from {
                commands.entity(e).despawn();
            }
        }
    }
}

pub struct PicturePlugin;

impl Plugin for PicturePlugin {
    fn build(&self, app: &mut App) {
        let settings = app.world().resource::<Settings>();
        let picture = Picture::new(settings);
        app.insert_resource(picture)
            .add_plugins((SwiftPlugin, SmallPlugin, FrugalPlugin))
            .add_systems(PreUpdate, (decide, spare, keep_pace.run_if(racing)).chain())
            .add_systems(PostUpdate, (weld.after(crate::stage::rebuild), draw_with, sun).before(TransformSystems::Propagate).before(bevy::asset::AssetEventSystems));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn welded_things_keep_their_shape() {
        let cube = Mesh::from(Cuboid::from_length(1.0));
        let mut w = Weld::default();
        assert!(w.add(&cube, &Transform::from_xyz(3.0, 0.0, 0.0).with_scale(Vec3::new(2.0, 1.0, 1.0)), false));
        assert!(w.add(&cube, &Transform::from_xyz(-3.0, 0.0, 0.0).with_scale(Vec3::new(-1.0, 1.0, 1.0)), false));
        for t in w.indices.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(w.positions[i as usize]));
            assert!((b - a).cross(c - a).dot(Vec3::from(w.normals[t[0] as usize])) > 0.0);
        }
        assert_eq!(w.mesh().count_vertices(), 48);
    }
}
