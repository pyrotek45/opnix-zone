//! The static world as drawn: thousands of small pieces merged into meshes the GPU can
//! skip. What is behind you, too far away to cover a pixel, or buried inside a wall costs
//! nothing.
//!
//! Four savings, none of them visible:
//! - pieces are merged per [`TILE`] rather than all together, so frustum culling works;
//! - pieces are sorted by how thick they are ([`Tier`]), and a tile of thin ones (grass,
//!   cables, trims) is hidden once it is narrower than a pixel. Zooming in brings it back;
//! - on the great battlefields, tiles of thin pieces are only built when somebody comes near
//!   ([`Stored`]): all of them at once would fill a graphics card;
//! - the faces of a block that lie inside another block or under the ground are never built.

use crate::{
    art::{Art, MeshBuilder},
    view::WorldCamera,
};
use bevy::{light::NotShadowCaster, platform::collections::HashMap, prelude::*};
use oz_core::{
    collide::Aabb,
    model::{Hull, Part},
    worldgen::Block,
};
use oz_sim::prelude::*;

/// Side of a tile, metres.
const TILE: f32 = 32.0;
/// Pieces longer than this would stretch their tile's bounds: they are tiled among themselves.
const LONG: f32 = 24.0;
/// How thick a piece is (its second longest side: a cable is as thin as it is wide).
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tier {
    /// Walls, floors, furniture: always there.
    Solid,
    /// The same, but too long for a tile.
    Long,
    /// Posts, beams, sandbags; crates and kerbs: gone when very far away.
    Medium,
    Stout,
    /// Doors, barrels, tables, chimneys.
    Large,
    /// Frames, rails, bottles: gone when far away.
    Small,
    /// Cables, trims, blades of grass: gone sooner, and too thin to cast a shadow.
    Tiny,
}

impl Tier {
    fn of(size: Vec3) -> (Self, f32) {
        let thickness = size.x + size.y + size.z - size.max_element() - size.min_element();
        let tier = match thickness {
            t if t < 0.08 => Tier::Tiny,
            t if t < 0.2 => Tier::Small,
            _ if size.max_element() > LONG => Tier::Long,
            t if t < 0.4 => Tier::Medium,
            t if t < 0.75 => Tier::Stout,
            t if t < 1.5 => Tier::Large,
            _ => Tier::Solid,
        };
        (tier, thickness)
    }

    fn side(self) -> f32 {
        match self {
            Tier::Long => TILE * 4.0,
            Tier::Tiny => TILE * 0.5,
            _ => TILE,
        }
    }
}

#[derive(Default)]
struct Tile {
    pieces: Vec<Piece>,
    /// Thickness of the thickest piece in it.
    thickness: f32,
}

/// Collects the pieces of the static world, then spawns them.
#[derive(Default)]
pub struct Statics {
    tiles: HashMap<(Tier, bool, i32, i32), Tile>,
}

/// Something to be merged into a tile. (Sorted into tiles first, then built a tile to a core.)
enum Piece {
    Part(Part, Transform),
    Roof(Hull),
    Flat([Vec3; 3], Paint),
    Box(Vec3, Vec3, Paint, u8),
}

impl Piece {
    fn build(&self, art: &Art, mesh: &mut MeshBuilder) {
        match self {
            Self::Part(part, at) => art.add_part(mesh, part, *at),
            Self::Roof(hull) => art.add_hull(mesh, hull, Transform::IDENTITY),
            Self::Flat(corners, paint) => art.add_triangle(mesh, *corners, *paint),
            Self::Box(center, half, paint, skip) => art.add_box(mesh, *center, *half, *paint, *skip),
        }
    }
}

impl Piece {
    /// A box (low, high corner) it surely fits in.
    fn bounds(&self) -> (Vec3, Vec3) {
        match self {
            Self::Part(part, at) => {
                let (c, r) = (at.transform_point(part.pos), Vec3::splat(part.size.length() * 0.5));
                (c - r, c + r)
            }
            Self::Roof(hull) => hull.points.iter().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), p| (low.min(*p), high.max(*p))),
            Self::Flat([a, b, c], _) => (a.min(*b).min(*c), a.max(*b).max(*c)),
            Self::Box(center, half, ..) => (*center - *half, *center + *half),
        }
    }
}

impl Statics {
    fn tile(&mut self, at: Vec3, size: Vec3, unlit: bool) -> &mut Vec<Piece> {
        let (tier, thickness) = Tier::of(size);
        let side = tier.side();
        let tile = self.tiles.entry((tier, unlit, (at.x / side).floor() as i32, (at.z / side).floor() as i32)).or_default();
        tile.thickness = tile.thickness.max(thickness);
        &mut tile.pieces
    }

    pub fn part(&mut self, part: &Part, transform: Transform) {
        self.tile(transform.transform_point(part.pos), part.size, part.paint.unlit()).push(Piece::Part(*part, transform));
    }

    pub fn model(&mut self, model: &BlockModel, transform: Transform) {
        for part in &model.parts {
            self.part(part, transform);
        }
    }

    pub fn roof(&mut self, roof: &Hull) {
        let (low, high) = roof.points.iter().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), p| (low.min(*p), high.max(*p)));
        self.tile((low + high) * 0.5, high - low, roof.paint.unlit()).push(Piece::Roof(roof.clone()));
    }

    /// Road and painted ground: flat, so its thickness is its narrow side.
    pub fn paving(&mut self, triangle: [Vec3; 3], paint: Paint) {
        let at = (triangle[0] + triangle[1] + triangle[2]) / 3.0;
        // (What glows, a river of lava say, is seen from as far as its light would be.)
        // Roads and yards of some width likewise count as what they are part of.
        let size = if paint.unlit() { (triangle[1] - triangle[0]).length() } else if paint == Paint::Bone { 1.0 } else { ROAD_WIDTH };
        self.tile(at, Vec3::new(size, 0.0, size), paint.unlit()).push(Piece::Flat(triangle, paint));
    }

    /// A blade of grass: three narrow sides leaning to a point. Blades come in tufts, which are
    /// seen from further than one blade would be.
    pub fn blade(&mut self, foot: Vec3, lean: Quat, height: f32, paint: Paint) {
        const WIDTH: f32 = 0.034;
        const TUFT: f32 = 0.07;
        let tip = foot + lean * Vec3::Y * height;
        let corner = |n: i32| {
            let (sin, cos) = (n as f32 * std::f32::consts::TAU / 3.0).sin_cos();
            foot + lean * Vec3::new(sin * WIDTH, 0.0, cos * WIDTH)
        };
        let tile = self.tile(foot, Vec3::new(TUFT, height, TUFT), false);
        for n in 0..3 {
            tile.push(Piece::Flat([corner(n), corner(n + 1), tip], paint));
        }
    }

    /// Every block of the map (as `drawn`: see `World::drawn_blocks`), minus the faces nobody
    /// can see.
    pub fn blocks(&mut self, map: &Map, drawn: &[Part]) {
        let (blocks, boxes): (Vec<&Block>, Vec<Aabb>) =
            map.blocks.iter().zip(drawn).filter(|(b, _)| !b.hidden).map(|(b, part)| (b, Aabb::new(part.pos, part.size * 0.5))).unzip();
        // (Turned ones are drawn as parts; for the rest they hide nothing.)
        let (turned, square): (Vec<_>, Vec<_>) = blocks.iter().copied().zip(boxes).zip(map.blocks.iter().zip(drawn).filter(|(b, _)| !b.hidden).map(|(_, p)| p)).partition(|((b, _), _)| b.aabb.yaw != 0.0);
        for (_, part) in turned {
            self.part(part, Transform::IDENTITY);
        }
        let (blocks, boxes): (Vec<&Block>, Vec<Aabb>) = square.into_iter().map(|(pair, _)| pair).unzip();
        let hidden = hidden_faces(&boxes, |x, z| map.height(x, z));
        for ((block, drawn), skip) in blocks.iter().zip(&boxes).zip(hidden) {
            if skip != 0b11_1111 {
                self.tile(drawn.center, drawn.half * 2.0, block.paint.unlit()).push(Piece::Box(drawn.center, drawn.half, block.paint, skip));
            }
        }
    }

    pub fn spawn<M: Material>(self, art: &Art, commands: &mut Commands, meshes: &mut Assets<Mesh>, lit: &Handle<M>, unlit: &Handle<StandardMaterial>, vast: bool) {
        let (later, tiles): (Vec<_>, Vec<_>) = self.tiles.into_iter().partition(|((tier, ..), _)| vast && matches!(tier, Tier::Tiny | Tier::Small | Tier::Medium | Tier::Stout));
        for ((tier, glows, ..), tile) in later {
            let (low, high) = tile.pieces.iter().map(Piece::bounds).fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |a, b| (a.0.min(b.0), a.1.max(b.1)));
            let mut entity = commands.spawn((MatchEntity, tier, bevy::camera::primitives::Aabb::from_min_max(low, high), Transform::IDENTITY, Visibility::Hidden, Detail { thickness: tile.thickness }, Stored(tile.pieces)));
            if glows {
                entity.insert(MeshMaterial3d(unlit.clone()));
            } else {
                entity.insert(MeshMaterial3d(lit.clone()));
            }
            if glows || tier == Tier::Tiny {
                entity.insert(NotShadowCaster);
            }
        }
        let built = oz_core::spread::spread(tiles.len(), |i| {
            let mut mesh = MeshBuilder::default();
            tiles[i].1.pieces.iter().for_each(|piece| piece.build(art, &mut mesh));
            mesh.build_fixed()
        });
        for (((tier, glows, ..), tile), built) in tiles.into_iter().zip(built) {
            let Some((mesh, bounds)) = built else { continue };
            let mut entity = commands.spawn((MatchEntity, tier, Mesh3d(meshes.add(mesh)), bounds, Transform::IDENTITY));
            if glows {
                entity.insert(MeshMaterial3d(unlit.clone()));
            } else {
                entity.insert(MeshMaterial3d(lit.clone()));
            }
            if glows || tier == Tier::Tiny {
                entity.insert(NotShadowCaster);
            }
            if !matches!(tier, Tier::Solid | Tier::Long) {
                entity.insert(Detail { thickness: tile.thickness });
            }
        }
    }
}

/// For each box, the faces (bits as in [`Art::add_box`]) that lie wholly inside another box
/// or, for undersides, below the ground.
fn hidden_faces(boxes: &[Aabb], ground: impl Fn(f32, f32) -> f32) -> Vec<u8> {
    /// A face must be this deep inside to go; blocks that only touch keep theirs.
    const INSIDE: f32 = 1e-4;
    const CELL: f32 = 4.0;
    let cells = |b: &Aabb| {
        let low = ((b.center - b.half) / CELL).floor().as_ivec3();
        let high = ((b.center + b.half) / CELL).floor().as_ivec3();
        (low.x..=high.x).flat_map(move |x| (low.z..=high.z).map(move |z| (x, z)))
    };
    let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::default();
    for (i, b) in boxes.iter().enumerate() {
        for cell in cells(b) {
            grid.entry(cell).or_default().push(i);
        }
    }
    boxes
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let (low, high) = (b.center - b.half, b.center + b.half);
            let mut skip = 0u8;
            // Whatever covers a face covers its middle: look only where that is.
            for face in 0..6 {
                let (axis, up) = (face / 2, face % 2 == 0);
                let plane = if up { high[axis] } else { low[axis] };
                let mut middle = b.center;
                middle[axis] = plane;
                let near = grid.get(&((middle.x / CELL).floor() as i32, (middle.z / CELL).floor() as i32));
                let buried = near.into_iter().flatten().filter(|&&j| j != i).any(|&j| {
                    let (l, h) = (boxes[j].center - boxes[j].half, boxes[j].center + boxes[j].half);
                    l[axis] < plane - INSIDE && h[axis] > plane + INSIDE && (0..3).filter(|a| *a != axis).all(|a| l[a] <= low[a] && h[a] >= high[a])
                });
                if buried {
                    skip |= 1 << face;
                }
            }
            let under = [(low.x, low.z), (high.x, low.z), (low.x, high.z), (high.x, high.z), (b.center.x, b.center.z)];
            if under.into_iter().all(|(x, z)| ground(x, z) > low.y) {
                skip |= 1 << 3;
            }
            skip
        })
        .collect()
}

/// A tile of thin pieces, drawn only while it is close enough to make out.
#[derive(Component)]
pub struct Detail {
    thickness: f32,
}

/// The pieces of a tile that is built when it comes into view and let go when it is well out of it.
#[derive(Component)]
pub struct Stored(Vec<Piece>);

/// How wide the ground a piece of paving belongs to is taken to be.
const ROAD_WIDTH: f32 = 3.0;
/// How long a frame may be spent on building stored tiles, once there is something to see.
const BUILDING_SECONDS: f32 = 0.0025;
/// How much further off than it can be seen a tile is kept.
const KEEP: f32 = 1.35;

/// Builds the stored tiles that have come near, the nearest first, and lets the far ones go.
fn unpack(
    mut commands: Commands,
    art: Res<Art>,
    mut meshes: ResMut<Assets<Mesh>>,
    cameras: Query<(&Camera, &Transform, &Projection), With<WorldCamera>>,
    tiles: Query<(Entity, &Detail, &Stored, &bevy::camera::primitives::Aabb, Has<Mesh3d>)>,
) {
    if tiles.is_empty() {
        return;
    }
    let Ok((camera, eye, Projection::Perspective(lens))) = cameras.single() else { return };
    let height = camera.physical_target_size().map_or(720.0, |s| s.y as f32);
    // (As from the hip: a glance through a scope must not have half the map built.)
    let (fov, least) = (lens.fov.max(0.7), crate::lod::leniency() * 0.7);
    let mut wanted: Vec<(f32, Entity, &Stored)> = Vec::new();
    for (entity, detail, stored, bounds, built) in &tiles {
        let gap = (Vec3::from(bounds.center) - eye.translation).abs() - Vec3::from(bounds.half_extents);
        let (far, range) = (gap.max(Vec3::ZERO).length(), detail_range(detail.thickness, fov, height, least));
        if !built && far < range * 1.1 {
            wanted.push((far, entity, stored));
        } else if built && far > range * KEEP + 10.0 {
            commands.entity(entity).remove::<Mesh3d>();
        }
    }
    wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
    let from = std::time::Instant::now();
    for (_, entity, stored) in wanted {
        let mut mesh = MeshBuilder::default();
        stored.0.iter().for_each(|piece| piece.build(&art, &mut mesh));
        if let Some((mesh, _)) = mesh.build_fixed() {
            commands.entity(entity).insert(Mesh3d(meshes.add(mesh)));
        }
        if from.elapsed().as_secs_f32() > BUILDING_SECONDS {
            break;
        }
    }
}

pub struct StaticsPlugin;

impl Plugin for StaticsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, unpack.run_if(in_state(MatchPhase::Active)));
        app.add_systems(PostUpdate, cull_detail.before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate).run_if(in_state(MatchPhase::Active)));
    }
}

/// How far away something `thickness` metres thick still covers `least` pixels.
fn detail_range(thickness: f32, fov: f32, height: f32, least: f32) -> f32 {
    thickness * height / (2.0 * (fov * 0.5).tan() * least)
}

pub(crate) fn cull_detail(cameras: Query<(&Camera, &Transform, &Projection), With<WorldCamera>>, mut tiles: Query<(&Detail, &bevy::camera::primitives::Aabb, &mut Visibility)>) {
    let Ok((camera, eye, Projection::Perspective(lens))) = cameras.single() else { return };
    let height = camera.physical_target_size().map_or(720.0, |s| s.y as f32);
    let least = crate::lod::leniency() * 0.7;
    for (detail, bounds, mut visibility) in &mut tiles {
        let gap = (Vec3::from(bounds.center) - eye.translation).abs() - Vec3::from(bounds.half_extents);
        let distance = gap.max(Vec3::ZERO).length();
        // A little slack, so a tile at the edge does not flicker as you sway.
        let slack = if *visibility == Visibility::Hidden { 1.0 } else { 1.05 };
        let wanted = if distance < detail_range(detail.thickness, lens.fov, height, least) * slack { Visibility::Inherited } else { Visibility::Hidden };
        visibility.set_if_neq(wanted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube(center: [f32; 3], half: [f32; 3]) -> Aabb {
        Aabb::new(center.into(), half.into())
    }

    #[test]
    fn only_buried_faces_go() {
        let flat = |_: f32, _: f32| -10.0;
        // A slab with a post standing in it: the post's foot is inside the slab.
        let slab = cube([0.0, 0.0, 0.0], [5.0, 0.1, 5.0]);
        let post = cube([0.0, 1.0, 0.0], [0.1, 1.0, 0.1]);
        assert_eq!(hidden_faces(&[slab, post], flat), [0, 1 << 3]);
        // Two halves of a wall that only touch keep both faces, and twins keep all of theirs.
        let (left, right) = (cube([-1.0, 0.0, 0.0], [1.0, 1.0, 0.1]), cube([1.0, 0.0, 0.0], [1.0, 1.0, 0.1]));
        assert_eq!(hidden_faces(&[left, right], flat), [0, 0]);
        assert_eq!(hidden_faces(&[left, left], flat), [0, 0]);
        // A face partly outside stays; the underside of what sinks into the ground goes.
        assert_eq!(hidden_faces(&[left], |_, _| 0.0), [1 << 3]);
        assert_eq!(hidden_faces(&[left], |x, _| if x < -0.5 { 0.0 } else { -2.0 }), [0]);
    }

    #[test]
    fn detail_shows_through_a_scope() {
        let (hip, scope) = (detail_range(0.035, 75f32.to_radians(), 1080.0, 0.35), detail_range(0.035, 15f32.to_radians(), 1080.0, 0.35));
        assert!(hip > 25.0 && scope > hip * 4.0, "{hip} {scope}");
    }

    #[test]
    fn a_long_thin_cable_is_tiny_and_a_long_wall_is_long() {
        assert_eq!(Tier::of(Vec3::new(30.0, 0.03, 0.03)).0, Tier::Tiny);
        assert_eq!(Tier::of(Vec3::new(30.0, 3.0, 0.3)).0, Tier::Long);
        assert_eq!(Tier::of(Vec3::new(2.0, 3.0, 0.1)).0, Tier::Solid);
    }
}
