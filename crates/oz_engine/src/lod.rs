//! Drawing no more than can be seen.
//!
//! Things are sculpted as finely as they look from arm's length, and most of them are never
//! that near. So each mesh gets coarser versions of itself, made on other threads the first
//! time it is used; every few frames each thing takes the one that suits how many pixels it
//! covers, and what the fog has or what is smaller than a pixel is not drawn at all.
//!
//! Add [`LodPlugin`], and run [`make`] and then [`choose`] each frame, after everything has been
//! put in its place. [`crate::pace`] says how generous to be.

use bevy::{
    camera::{primitives::Aabb, visibility::RenderLayers},
    mesh::{Indices, VertexAttributeValues as V, skinning::SkinnedMesh},
    platform::collections::{HashMap, HashSet},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use std::sync::Arc;

pub struct LodPlugin;

impl Plugin for LodPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Works>().init_resource::<Gives>().init_resource::<Looked>().add_plugins(crate::frugal::FrugalPlugin);
    }
}

/// The width of a cell in each version after the first, in metres.
const CELLS: [f32; 5] = [0.011, 0.026, 0.065, 0.150, 0.340];

/// Not drawn at all from further off than this.
#[derive(Component, Clone, Copy)]
pub struct Reach(pub f32);

/// The versions of one thing, finest first.
#[derive(Component, Clone)]
pub struct Fine {
    all: Arc<Vec<Handle<Mesh>>>,
    now: usize,
}

/// The versions of one thing that nobody else wears, finest first. They stay here, and are given to the graphics card
/// one at a time, when they are first wanted: what comes into sight far off is a few triangles, and what is never gone
/// near to costs nothing but its place in memory. Spawn it with an [`Aabb`], and without a [`Mesh3d`].
#[derive(Component)]
pub struct Waits {
    all: Vec<Version>,
    now: Option<usize>,
}

enum Version {
    Waits(Box<Mesh>),
    Given(Handle<Mesh>),
    /// It would save nothing over the one before.
    Same,
}

impl Waits {
    /// For a mesh, with its box and up to `most` coarser versions of it. Takes a while: it is for other threads.
    pub fn new(mesh: Mesh, most: usize) -> Option<(Self, Aabb)> {
        use bevy::camera::primitives::MeshAabb;
        let bounds = mesh.get_aabb()?;
        let coarser = if mesh.count_vertices() < WORTH_COARSENING { Vec::new() } else { versions(&mesh, most) };
        let once = |m: Mesh| { let mut m = m; m.asset_usage = bevy::asset::RenderAssetUsages::RENDER_WORLD; Version::Waits(Box::new(m)) };
        let all = std::iter::once(once(mesh)).chain(coarser.into_iter().map(|m| m.map_or(Version::Same, once))).collect();
        Some((Self { all, now: None }, bounds))
    }
    /// The one to show for a level: that, or the nearest finer one that is not the same again.
    fn real(&self, level: usize) -> usize {
        (0..=level.min(self.all.len() - 1)).rev().find(|n| !matches!(self.all[*n], Version::Same)).unwrap_or(0)
    }
}

/// How many bytes of [`Waits`] are given to the graphics card in one picture: a little at a time, so that no picture
/// waits for land that is still far off. The nearest goes first.
#[derive(Resource)]
pub struct Gives {
    pub bytes: usize,
    /// How many wanted a version and had to wait, when it was last asked.
    pub waiting: usize,
}
/// A sixtieth of what a slow machine's bus carries in a second is a hundred times this.
pub const GIVES: usize = 1_000_000;
impl Default for Gives {
    fn default() -> Self { Self { bytes: GIVES, waiting: 0 } }
}

/// What a mesh takes on the graphics card, in bytes.
pub fn bytes(mesh: &Mesh) -> usize {
    mesh.get_vertex_buffer_size() + mesh.get_index_buffer_bytes().map_or(0, <[u8]>::len)
}

/// Gives each of those that [`Waits`] the version it needs from here, as far as there is room for it in this picture.
pub fn give(
    mut commands: Commands, eye: Res<Looked>, mut gives: ResMut<Gives>, mut meshes: ResMut<Assets<Mesh>>, mut turn: Local<u32>, mut asks: Local<Vec<(f32, Entity, usize)>>,
    mut all: Query<(Entity, &GlobalTransform, &Aabb, &mut RenderLayers, &mut Waits, Option<&Reach>, Option<&AtMost>), Without<Elsewhere>>,
) {
    *turn += 1;
    asks.clear();
    let hurries = gives.bytes > GIVES;
    for (e, at, aabb, mut layers, w, reach, most) in &mut all {
        // As in `choose`; but whoever cannot see anything yet waits for all of it.
        if !hurries && w.now.is_some() && !(e.index_u32() + *turn).is_multiple_of(3) { continue }
        let (near, gone) = seen(&eye, at, aabb, &layers, reach);
        let want = if gone { RenderLayers::none() } else { RenderLayers::layer(0) };
        if *layers != want { *layers = want }
        if gone { continue }
        let level = version(w.now.unwrap_or(0), near.max(0.22) * eye.pixel * 2.2 / largest(at), (w.all.len() - 1).min(most.map_or(usize::MAX, |m| m.0)));
        let level = w.real(level);
        if w.now != Some(level) { asks.push((near + if w.now.is_some() { eye.end } else { 0.0 }, e, level)) }
    }
    // What is not there at all goes before what could be finer.
    asks.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let mut left = gives.bytes as isize;
    gives.waiting = 0;
    for (_, e, level) in asks.drain(..) {
        let Ok((.., mut w, _, _)) = all.get_mut(e) else { continue };
        let handle = match &w.all[level] {
            Version::Given(h) => h.clone(),
            // One is always given, however large it is.
            Version::Waits(m) if left > 0 => {
                left -= bytes(m) as isize;
                let Version::Waits(m) = std::mem::replace(&mut w.all[level], Version::Same) else { continue };
                let h = meshes.add(*m);
                w.all[level] = Version::Given(h.clone());
                h
            }
            _ => { gives.waiting += 1; continue }
        };
        w.now = Some(level);
        commands.entity(e).insert(Mesh3d(handle));
    }
}

/// How large a thing is drawn, against how it was made.
fn largest(at: &GlobalTransform) -> f32 {
    let m = at.affine().matrix3;
    m.x_axis.length().max(m.y_axis.length()).max(m.z_axis.length())
}

/// How far off a thing is (m), and whether it is too far or too small to be drawn at all.
fn seen(eye: &Looked, at: &GlobalTransform, aabb: &Aabb, layers: &RenderLayers, reach: Option<&Reach>) -> (f32, bool) {
    let m = at.affine();
    // Not everything is as large in one direction as in another.
    let scales = Vec3::new(m.matrix3.x_axis.length(), m.matrix3.y_axis.length(), m.matrix3.z_axis.length());
    let half = Vec3::from(aabb.half_extents);
    let near = away(m.inverse().transform_point3(eye.at) - Vec3::from(aabb.center), half, scales);
    // What is seen stays a little longer than it would come: nothing blinks at the edge.
    let slack = if *layers == RenderLayers::none() { 1.0 } else { STAYS };
    let small = (half * scales).length() < near * eye.pixel * 0.7 / slack;
    (near, near > eye.end * slack || small || reach.is_some_and(|r| near > r.0 * eye.reach * slack))
}

/// No coarser than this one of its versions, however far off.
#[derive(Component, Clone, Copy)]
pub struct AtMost(pub usize);

/// Looked at this many times more closely than the rest: for what is made of thin pieces, which
/// come apart sooner than round things do.
#[derive(Component, Clone, Copy)]
pub struct Closely(pub f32);

/// Leaves things as they are.
#[derive(Component)]
pub struct AsItIs;

/// From where, and how closely, everything is looked at. The game says so each frame.
#[derive(Resource)]
pub struct Looked {
    pub at: Vec3,
    /// How wide one pixel is, a metre away.
    pub pixel: f32,
    /// Nothing is seen beyond this.
    pub end: f32,
    /// How much of its [`Reach`] each thing is given.
    pub reach: f32,
    /// What is further off than this is on some other stage, and is left alone.
    pub other: f32,
}
impl Default for Looked {
    fn default() -> Self {
        Self { at: Vec3::ZERO, pixel: 0.003, end: 340.0, reach: 1.0, other: f32::MAX }
    }
}

/// Of what is not looked at from [`Looked`], and is no business of this.
#[derive(Component)]
pub struct Elsewhere;

#[derive(Resource, Default)]
pub struct Works {
    ready: HashMap<AssetId<Mesh>, Arc<Vec<Handle<Mesh>>>>,
    making: HashMap<AssetId<Mesh>, Task<Vec<Option<Mesh>>>>,
    /// Those whose versions were made by hand, and are not let go.
    kept: HashSet<AssetId<Mesh>>,
    /// There are some that have not even been begun.
    waiting: bool,
}

impl Works {
    pub fn busy(&self) -> bool {
        self.waiting || !self.making.is_empty()
    }

    /// Versions made by hand, finest first: one of them for each of [`CELLS`], and one before.
    pub fn keep(&mut self, all: [&Handle<Mesh>; CELLS.len() + 1]) {
        self.kept.insert(all[0].id());
        self.ready.insert(all[0].id(), Arc::new(all.map(Clone::clone).to_vec()));
    }
}

/// A mesh with fewer corners than this costs next to nothing as it is.
const WORTH_COARSENING: usize = 240;
/// So many are made at once. The shaders are made in the same queue, which has a single worker on
/// a small processor: with a thousand meshes before them, nothing would be seen for half a minute.
const AT_ONCE: usize = 8;

/// Whatever has appeared gets its coarser versions, as soon as there are any.
pub fn make(
    mut commands: Commands, mut works: ResMut<Works>, mut meshes: ResMut<Assets<Mesh>>, fresh: Query<(Entity, &Mesh3d, Option<&AtMost>), (Without<Fine>, Without<AsItIs>, Without<Waits>)>, all: Query<&Fine>, mut since: Local<u32>,
) {
    let Works { ready, making, kept, waiting } = &mut *works;
    let mut wait = 0;
    *waiting = false;
    for (e, m, most) in &fresh {
        let id = m.0.id();
        if let Some(all) = ready.get(&id) {
            commands.entity(e).insert((Fine { all: all.clone(), now: 0 }, RenderLayers::layer(0)));
            continue;
        }
        wait += 1;
        if making.contains_key(&id) {
            continue;
        }
        let Some(mesh) = meshes.get(&m.0) else { continue };
        // What is on the graphics card and nowhere else cannot be read, and stays as it is.
        if mesh.try_attribute(Mesh::ATTRIBUTE_POSITION).is_err() || mesh.count_vertices() < WORTH_COARSENING {
            commands.entity(e).insert((AsItIs, RenderLayers::layer(0)));
            continue;
        }
        if making.len() >= AT_ONCE {
            *waiting = true;
            continue;
        }
        let (mesh, most) = (mesh.clone(), most.map_or(CELLS.len(), |m| m.0));
        making.insert(id, AsyncComputeTaskPool::get().spawn(async move { versions(&mesh, most) }));
    }
    let done: Vec<_> = making.iter_mut().filter_map(|(id, t)| block_on(poll_once(t)).map(|m| (*id, m))).collect();
    for (id, made) in done {
        making.remove(&id);
        if let Some(first) = meshes.get_strong_handle(id) {
            let mut all = vec![first];
            // One that saves nothing is the last again, and not another of the same.
            for m in made { let h = m.map_or_else(|| all[all.len() - 1].clone(), |m| meshes.add(m)); all.push(h) }
            ready.insert(id, Arc::new(all));
        }
    }
    // What nobody uses any more is let go: only this table still holds it.
    *since += 1;
    if *since > 600 && wait == 0 {
        *since = 0;
        let used: HashSet<_> = all.iter().map(|f| Arc::as_ptr(&f.all)).collect();
        ready.retain(|id, v| kept.contains(id) || used.contains(&Arc::as_ptr(v)));
    }
}

/// How many metres it is from a place, told in a box's own measure from its middle, to the box.
fn away(from: Vec3, half: Vec3, scales: Vec3) -> f32 {
    ((from - from.clamp(-half, half)) * scales).length()
}

/// How much further off than it comes a thing goes again.
const STAYS: f32 = 1.1;
/// How much more or less of a difference than its own a version is kept for.
const KEPT_FOR: f32 = 0.15;

/// Which version of a thing to show where a difference of `seen` metres can be seen, of those up to
/// `most`. The one it has is kept until another is clearly better, or it would go to and fro.
fn version(now: usize, seen: f32, most: usize) -> usize {
    let at = |k: f32| CELLS.iter().take(most).filter(|c| seen * k > **c).count();
    now.clamp(at(1.0 - KEPT_FOR), at(1.0 + KEPT_FOR))
}

/// Each thing as fine as it needs to be from here.
#[allow(clippy::type_complexity)]
pub fn choose(
    eye: Res<Looked>, mut turn: Local<u32>,
    mut all: Query<(Entity, &GlobalTransform, &Aabb, &mut RenderLayers, Option<(&mut Fine, &mut Mesh3d)>, Option<&Reach>, Has<SkinnedMesh>, Option<&AtMost>, Option<&Closely>), (Without<Camera>, Without<Elsewhere>, Without<Waits>)>,
) {
    *turn += 1;
    let pixel = eye.pixel;
    for (e, at, aabb, mut layers, fine, reach, skinned, most, closely) in &mut all {
        // A third of them each frame is often enough.
        if !(e.index_u32() + *turn).is_multiple_of(3) {
            continue;
        }
        let (near, gone) = seen(&eye, at, aabb, &layers, reach);
        let scale = largest(at);
        if near > eye.other {
            if *layers != RenderLayers::layer(0) {
                *layers = RenderLayers::layer(0);
            }
            continue;
        }
        let want = if gone { RenderLayers::none() } else { RenderLayers::layer(0) };
        if *layers != want {
            *layers = want;
        }
        if let (false, Some((mut f, mut mesh))) = (gone, fine) {
            // What is in the hand has the eye inside its box, and is still not nearer than this.
            let far = if skinned { (near - 0.4).max(0.0) } else { near.max(0.22) };
            let far = far / closely.map_or(1.0, |c| c.0);
            let level = version(f.now, far * pixel * 2.2 / scale, (f.all.len() - 1).min(most.map_or(usize::MAX, |m| m.0)));
            if level != f.now {
                f.now = level;
                if mesh.0 != f.all[level] { mesh.0 = f.all[level].clone() }
            }
        }
    }
}

/// Up to `most` coarser versions of a mesh. One that saves nothing over the last is none.
fn versions(mesh: &Mesh, most: usize) -> Vec<Option<Mesh>> {
    let mut out: Vec<Option<Mesh>> = Vec::new();
    for cell in CELLS.into_iter().take(most) {
        let made = coarser(out.iter().flatten().last().unwrap_or(mesh), cell);
        out.push(made);
    }
    out
}

/// The mesh of these corners of another, every three a triangle, with no corner said twice: what
/// is shared is worked out once by the graphics card, not once for each triangle around it.
fn pick(mesh: &Mesh, corners: &[u32]) -> Mesh {
    let words = |v: &V, i: usize, key: &mut Vec<u32>| match v {
        V::Float32x2(a) => key.extend(a[i].map(f32::to_bits)),
        V::Float32x3(a) => key.extend(a[i].map(f32::to_bits)),
        V::Float32x4(a) => key.extend(a[i].map(f32::to_bits)),
        V::Uint16x4(a) => key.extend(a[i].map(u32::from)),
        // Nothing here is made of anything else; if it were, it is told apart and stays whole.
        _ => key.push(i as u32),
    };
    let mut find: HashMap<u64, u32> = HashMap::default();
    let mut from: Vec<u32> = Vec::with_capacity(corners.len() / 2);
    let (mut key, mut other) = (Vec::new(), Vec::new());
    let index = corners.iter().map(|&c| {
        key.clear();
        mesh.attributes().for_each(|(_, v)| words(v, c as usize, &mut key));
        let hash = std::hash::BuildHasher::hash_one(find.hasher(), &key);
        match find.get(&hash) {
            Some(&n) => {
                other.clear();
                mesh.attributes().for_each(|(_, v)| words(v, from[n as usize] as usize, &mut other));
                if key == other {
                    return n;
                }
            }
            None => {
                find.insert(hash, from.len() as u32);
            }
        }
        from.push(c);
        from.len() as u32 - 1
    }).collect();
    let mut out = Mesh::new(mesh.primitive_topology(), mesh.asset_usage);
    for (kind, v) in mesh.attributes() {
        let some = from.iter().map(|i| *i as usize);
        let v = match v {
            V::Float32x2(a) => V::Float32x2(some.map(|i| a[i]).collect()),
            V::Float32x3(a) => V::Float32x3(some.map(|i| a[i]).collect()),
            V::Float32x4(a) => V::Float32x4(some.map(|i| a[i]).collect()),
            V::Uint16x4(a) => V::Uint16x4(some.map(|i| a[i]).collect()),
            _ => continue,
        };
        out.insert_attribute(*kind, v);
    }
    out.insert_indices(Indices::U32(index));
    out
}

fn corners(mesh: &Mesh) -> Vec<u32> {
    mesh.indices().map_or_else(|| (0..mesh.count_vertices() as u32).collect(), |i| i.iter().map(|i| i as u32).collect())
}

/// The same mesh with no corner in it twice.
pub fn joined(mesh: &Mesh) -> Mesh {
    pick(mesh, &corners(mesh))
}

/// One big mesh as several, each of no more than so many triangles or no more than `least` metres
/// long: what is behind one's back is then not drawn, and what is far off is drawn coarser, which
/// it never is while the eye stands inside the box around all of it.
pub fn split(mesh: &Mesh, most: usize, least: f32) -> Vec<Mesh> {
    let Some(V::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { return vec![mesh.clone()] };
    let all = corners(mesh);
    let mut heaps: Vec<Vec<([u32; 3], Vec3)>> = vec![all.as_chunks::<3>().0.iter().map(|t| {
        let t = [t[0], t[1], t[2]];
        (t, t.iter().map(|i| Vec3::from(at[*i as usize])).sum::<Vec3>() / 3.0)
    }).collect()];
    let mut out = Vec::new();
    while let Some(mut heap) = heaps.pop() {
        let (low, high) = heap.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), (_, p)| (a.min(*p), b.max(*p)));
        let size = high - low;
        if heap.len() <= most || size.max_element() <= least {
            out.push(pick(mesh, &heap.iter().flat_map(|(t, _)| *t).collect::<Vec<_>>()));
            continue;
        }
        let way = if size.x >= size.y && size.x >= size.z { 0 } else if size.y >= size.z { 1 } else { 2 };
        let middle = heap.len() / 2;
        heap.select_nth_unstable_by(middle, |a, b| a.1[way].total_cmp(&b.1[way]));
        heaps.push(heap.split_off(middle));
        heaps.push(heap);
    }
    out
}

/// Corners that share a cell and face the same way become one.
pub fn coarser(mesh: &Mesh, cell: f32) -> Option<Mesh> {
    let Some(V::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { return None };
    let Some(V::Float32x3(normal)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL) else { return None };
    let color = match mesh.attribute(Mesh::ATTRIBUTE_COLOR) { Some(V::Float32x4(c)) => Some(c), _ => None };
    let uv = match mesh.attribute(Mesh::ATTRIBUTE_UV_0) { Some(V::Float32x2(c)) => Some(c), _ => None };
    let joint = match mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX) { Some(V::Uint16x4(c)) => Some(c), _ => None };
    let weight = match mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT) { Some(V::Float32x4(c)) => Some(c), _ => None };
    let index: Vec<u32> = match mesh.indices() {
        Some(i) => i.iter().map(|i| i as u32).collect(),
        None => (0..at.len() as u32).collect(),
    };
    #[derive(Default)]
    struct Heap {
        at: Vec3,
        n: Vec3,
        c: Vec4,
        many: f32,
        like: usize,
    }
    // Made of separate flat pieces, its corners must still meet, so all in a cell share a place.
    let flat = uv.is_some();
    let mut meet: HashMap<[i32; 3], (Vec3, f32)> = HashMap::default();
    let mut find: HashMap<([i32; 3], u8, u32), u32> = HashMap::default();
    let mut heaps: Vec<Heap> = Vec::new();
    let mut to = Vec::with_capacity(at.len());
    for i in 0..at.len() {
        let (p, n) = (Vec3::from(at[i]), Vec3::from(normal[i]));
        let c = (p / cell).floor().as_ivec3().to_array();
        let a = n.abs();
        let way = if a.x > a.y && a.x > a.z { u8::from(n.x > 0.0) } else if a.y > a.z { 2 + u8::from(n.y > 0.0) } else { 4 + u8::from(n.z > 0.0) };
        let kind = uv.map_or(0, |u| u[i][0].to_bits() ^ u[i][1].to_bits().rotate_left(13));
        let k = *find.entry((c, way, kind)).or_insert_with(|| {
            heaps.push(Heap { like: i, ..Heap::default() });
            heaps.len() as u32 - 1
        });
        let h = &mut heaps[k as usize];
        h.at += p;
        h.n += n;
        h.c += color.map_or(Vec4::ONE, |c| Vec4::from(c[i]));
        h.many += 1.0;
        to.push(k);
        if flat {
            let m = meet.entry(c).or_default();
            m.0 += p;
            m.1 += 1.0;
        }
    }
    let mut kept: Vec<u32> = Vec::with_capacity(index.len() / 2);
    let mut seen: HashSet<[u32; 3]> = HashSet::default();
    let place: Vec<Vec3> = heaps.iter().map(|h| {
        let own = h.at / h.many;
        if !flat { return own }
        let mut p = meet.get(&(Vec3::from(at[h.like]) / cell).floor().as_ivec3().to_array()).map_or(own, |m| m.0 / m.1);
        // A face stays in its own plane, or what is laid on a wall sinks into it and fights with it.
        let n = h.n.normalize_or_zero().abs();
        for i in 0..3 {
            if n[i] > 0.95 { p[i] = own[i] }
        }
        p
    }).collect();
    for t in index.as_chunks::<3>().0 {
        let [a, b, c] = [to[t[0] as usize], to[t[1] as usize], to[t[2] as usize]];
        if a == b || b == c || a == c {
            continue;
        }
        let area = (place[b as usize] - place[a as usize]).cross(place[c as usize] - place[a as usize]).length();
        let mut key = [a, b, c];
        key.sort_unstable();
        if area > cell * cell * 0.02 && seen.insert(key) {
            kept.extend([a, b, c]);
        }
    }
    if kept.len() * 5 > index.len() * 4 && mesh.indices().is_some() || kept.is_empty() {
        return None;
    }
    let mut out = Mesh::new(mesh.primitive_topology(), mesh.asset_usage)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, place.iter().map(|p| p.to_array()).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, heaps.iter().map(|h| h.n.normalize_or(Vec3::from(normal[h.like])).to_array()).collect::<Vec<_>>());
    if color.is_some() {
        out.insert_attribute(Mesh::ATTRIBUTE_COLOR, heaps.iter().map(|h| (h.c / h.many).to_array()).collect::<Vec<_>>());
    }
    if let Some(u) = uv {
        out.insert_attribute(Mesh::ATTRIBUTE_UV_0, heaps.iter().map(|h| u[h.like]).collect::<Vec<_>>());
    }
    if let (Some(j), Some(w)) = (joint, weight) {
        out.insert_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, V::Uint16x4(heaps.iter().map(|h| j[h.like]).collect()));
        out.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, heaps.iter().map(|h| w[h.like]).collect::<Vec<_>>());
    }
    out.insert_indices(Indices::U32(kept));
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flat_thing_is_as_near_as_it_is() {
        // A cloth two millimetres thick, a third of a metre off.
        let scales = Vec3::new(0.4, 0.2, 0.002);
        assert!((away(Vec3::new(0.0, 0.0, 0.3) / scales, Vec3::splat(0.5), scales) - 0.299).abs() < 1e-4);
    }

    #[test]
    fn a_split_box_is_all_there() {
        let whole = Cuboid::new(8.0, 1.0, 8.0).mesh().build();
        let many = |m: &Mesh| m.indices().map_or(m.count_vertices(), |i| i.len()) / 3;
        let mut loose = whole.clone();
        loose.duplicate_vertices();
        assert_eq!((loose.count_vertices(), joined(&loose).count_vertices()), (36, 24));
        let parts = split(&loose, 4, 0.5);
        assert!(parts.len() > 2 && parts.iter().all(|p| many(p) <= 4));
        assert_eq!(parts.iter().map(many).sum::<usize>(), 12);
        assert_eq!(split(&loose, 4, 100.0).len(), 1);
    }

    #[test]
    fn a_thing_at_the_edge_does_not_go_to_and_fro() {
        // A head that bobs a little about where the first version gives way.
        let mut now = 0;
        let mut changes = 0;
        for i in 0..200 {
            let next = version(now, CELLS[0] * (1.0 + 0.08 * (i as f32 * 0.9).sin()), 3);
            changes += usize::from(next != now);
            now = next;
        }
        assert!(changes <= 1, "{changes}");
        assert_eq!((version(0, 1.0, 5), version(5, 0.0, 5), version(0, 1.0, 3)), (5, 0, 3));
    }

    #[test]
    fn what_is_laid_on_a_wall_stays_on_it() {
        // A sign a centimetre thick, and beside it a ball that gives a coarser version something to save.
        let mut sign = Cuboid::new(0.4, 0.3, 0.01).mesh().build().translated_by(Vec3::new(0.01, 0.02, 0.013));
        sign.merge(&Sphere::new(0.2).mesh().uv(96, 64).translated_by(Vec3::X * 5.0)).expect("two of a kind");
        let mut tried = 0;
        for cell in CELLS {
            let Some(m) = coarser(&sign, cell) else { continue };
            let front = m.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3()).map_or(0.0, |p| p.iter().filter(|p| p[0] < 1.0).map(|p| p[2]).fold(f32::MIN, f32::max));
            // Coarse enough, it is gone altogether.
            if front == f32::MIN { continue }
            tried += 1;
            assert!((front - 0.018).abs() < 1e-5, "{cell}: {front}");
        }
        assert!(tried > 0);
    }

    #[test]
    fn a_coarser_ball_is_still_a_ball() {
        let ball = Sphere::new(0.2).mesh().uv(96, 64).with_removed_attribute(Mesh::ATTRIBUTE_UV_0);
        let many = |m: &Mesh| m.indices().map_or(0, |i| i.len()) / 3;
        let all: Vec<Mesh> = versions(&ball, CELLS.len()).into_iter().map(|m| m.expect("each saves something")).collect();
        assert!(many(&all[2]) * 8 < many(&ball), "{} of {}", many(&all[2]), many(&ball));
        let Some(V::Float32x3(at)) = all[2].attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
        assert!(at.iter().all(|p| (Vec3::from(*p).length() - 0.2).abs() < 0.03));
    }
}
