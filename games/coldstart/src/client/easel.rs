//! Everything that moves is asked for anew every frame: what it is, and where. Whatever was there the
//! frame before is moved, whatever is new is made, and what nobody asked for is gone.

use super::{scene::Stage, shapes::Built};
use bevy::{light::NotShadowCaster, prelude::*};
use oz_core::model::BlockModel;
use oz_engine::{lod::{AsItIs, AtMost}, surfaces::Surfaces};
use std::{collections::HashMap, hash::{Hash, Hasher}};

/// A number for anything that can tell itself from others.
pub fn key(of: impl Hash) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    of.hash(&mut h);
    h.finish()
}

/// The two meshes of a shape: what light falls on, and what glows.
pub type Skins = [Option<Handle<Mesh>>; 2];
/// How many shapes are kept that nobody has asked for lately.
const KEPT: usize = 1400;

struct Shown {
    shape: u64,
    entity: Entity,
    now: bool,
    rim: Option<Entity>,
}

struct Ask {
    id: u64,
    shape: u64,
    at: Transform,
    shadow: bool,
    whole: bool,
}

/// Bytes of new shapes after which the rest waits for the next picture: a film puts up a whole stage at once.
const GIVES_A_PICTURE: usize = 700_000;

#[derive(Resource, Default)]
pub struct Easel {
    /// Bytes of new shapes in this picture so far.
    given: usize,
    shapes: HashMap<u64, (Skins, u64)>,
    shown: HashMap<u64, Shown>,
    asks: Vec<Ask>,
    frame: u64,
    /// Which of them have a line of light round them just now, what that is made of, and the shapes of such lines.
    pub outlined: std::collections::HashSet<u64>,
    pub rim: Handle<StandardMaterial>,
    rims: HashMap<u64, Handle<Mesh>>,
}

impl Easel {
    /// Asks for something: `id` is the one it is, `shape` what it looks like, drawn once.
    pub fn put(&mut self, meshes: &mut Assets<Mesh>, id: u64, shape: u64, at: Transform, model: impl FnOnce() -> BlockModel) {
        self.lay(meshes, id, shape, at, (true, false), model);
    }
    /// The same for what throws no shadow: hands, and small things.
    pub fn light(&mut self, meshes: &mut Assets<Mesh>, id: u64, shape: u64, at: Transform, model: impl FnOnce() -> BlockModel) {
        self.lay(meshes, id, shape, at, (false, false), model);
    }
    /// What is looked at closely: no shadow, and never drawn any coarser than it was made.
    pub fn whole(&mut self, meshes: &mut Assets<Mesh>, id: u64, shape: u64, at: Transform, model: impl FnOnce() -> BlockModel) {
        self.lay(meshes, id, shape, at, (false, true), model);
    }
    /// Takes in a shape that was made somewhere else, before anybody asks for it.
    pub fn has(&mut self, shape: u64, skins: Skins) { self.shapes.insert(shape, (skins, self.frame)); }
    #[cfg(test)]
    pub fn knows(&self, shape: u64) -> bool { self.shapes.contains_key(&shape) }
    fn lay(&mut self, meshes: &mut Assets<Mesh>, id: u64, shape: u64, at: Transform, (shadow, whole): (bool, bool), model: impl FnOnce() -> BlockModel) {
        if !at.translation.is_finite() { return }
        let frame = self.frame;
        // What is new waits for the next picture when this one has given enough, and what stood there stays until then.
        if self.given > GIVES_A_PICTURE && !self.shapes.contains_key(&shape) {
            if let Some(shape) = self.shown.get(&id).map(|s| s.shape) { self.asks.push(Ask { id, shape, at, shadow, whole }) }
            return;
        }
        let rimmed = self.outlined.contains(&id) && !self.rims.contains_key(&shape);
        if rimmed || !self.shapes.contains_key(&shape) {
            let model = model();
            if rimmed && let Some(m) = super::outline::shell(&model) { self.rims.insert(shape, meshes.add(m)); }
            let mut given = 0;
            self.shapes.entry(shape).or_insert_with(|| {
                let mut b = Built::default();
                b.model(&model);
                (b.meshes().map(|m| m.map(|m| { given += oz_engine::lod::bytes(&m); meshes.add(m) })), frame)
            });
            self.given += given;
        }
        if let Some(s) = self.shapes.get_mut(&shape) { s.1 = frame }
        self.asks.push(Ask { id, shape, at, shadow, whole });
    }
}

/// Makes it so.
pub fn hang(mut commands: Commands, mut easel: ResMut<Easel>, stage: Res<Stage>, surfaces: Res<Surfaces>, mut places: Query<&mut Transform>) {
    let e = &mut *easel;
    e.given = 0;
    for a in std::mem::take(&mut e.asks) {
        if let Some(s) = e.shown.get_mut(&a.id) && s.shape == a.shape {
            s.now = true;
            if let Ok(mut t) = places.get_mut(s.entity) && *t != a.at { *t = a.at }
            let lit = e.outlined.contains(&a.id);
            if lit && s.rim.is_none() { s.rim = ring(&mut commands, &e.rims, &e.rim, &a, s.entity) } else if !lit && let Some(r) = s.rim.take() { commands.entity(r).despawn() }
            continue;
        }
        let Some((skins, _)) = e.shapes.get(&a.shape) else { continue };
        let root = commands.spawn((a.at, Visibility::Inherited)).id();
        for (i, m) in skins.iter().enumerate() {
            let Some(m) = m else { continue };
            let mut c = commands.spawn((Mesh3d(m.clone()), ChildOf(root), AtMost(2)));
            if i == 0 { c.insert(MeshMaterial3d(surfaces.moving.clone())); } else { c.insert((MeshMaterial3d(stage.glow.clone()), AsItIs)); }
            if a.whole { c.insert(AsItIs); }
            if i == 1 || !a.shadow { c.insert(NotShadowCaster); }
        }
        let rim = if e.outlined.contains(&a.id) { ring(&mut commands, &e.rims, &e.rim, &a, root) } else { None };
        if let Some(old) = e.shown.insert(a.id, Shown { shape: a.shape, entity: root, now: true, rim }) { commands.entity(old.entity).despawn() }
    }
    e.shown.retain(|_, s| {
        let keep = std::mem::take(&mut s.now);
        if !keep { commands.entity(s.entity).despawn() }
        keep
    });
    e.frame += 1;
    if e.shapes.len() > KEPT && e.frame.is_multiple_of(600) {
        let old = e.frame - 600;
        let shown: std::collections::HashSet<u64> = e.shown.values().map(|s| s.shape).collect();
        e.shapes.retain(|k, s| s.1 > old || shown.contains(k));
        let shapes = &e.shapes;
        e.rims.retain(|k, _| shapes.contains_key(k));
    }
}

/// The line of light round one of them.
fn ring(commands: &mut Commands, rims: &HashMap<u64, Handle<Mesh>>, of: &Handle<StandardMaterial>, a: &Ask, root: Entity) -> Option<Entity> {
    let m = rims.get(&a.shape)?;
    Some(commands.spawn((Mesh3d(m.clone()), MeshMaterial3d(of.clone()), ChildOf(root), NotShadowCaster, AsItIs)).id())
}
