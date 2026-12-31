//! Forged objects on screen: those that move, glow or do something while a map is played, all
//! of them while it is being built, and what the builder holds, looks at and has marked.

use super::Editor;
use crate::{
    art::{Art, Baked},
    lighting::spawn_lamps,
    ui::{ACCENT, Focused, Act, Screen},
    view::WorldCamera,
};
use bevy::{light::NotShadowCaster, platform::collections::{HashMap, HashSet}, prelude::*};
use oz_core::{
    forge::{ForgeObject, Role, catalogue},
    model::{Paint, Shape},
};
use oz_sim::{custom::Game, forge::Forged, prelude::*};

/// Baked models by (prop, paint, team where it shows).
#[derive(Resource, Default)]
pub struct Looks(HashMap<(u16, u8, u8), Baked>);

impl Looks {
    pub fn get(&mut self, art: &Art, meshes: &mut Assets<Mesh>, object: &ForgeObject) -> Option<&Baked> {
        let prop = object.prop()?;
        let team = if prop.role.has_team() { object.team } else { 0 };
        Some(self.0.entry((object.kind, object.paint, team)).or_insert_with(|| {
            // What belongs to a team glows in its colour unless it is painted otherwise.
            let paint = if prop.role.has_team() && object.paint == 0 { paint_setting([Paint::Aether, Paint::Red, Paint::Glow][team.min(2) as usize]) } else { object.paint };
            art.bake(&prop.painted(paint), meshes)
        }))
    }
}

fn paint_setting(paint: Paint) -> u8 {
    Paint::ALL.iter().position(|p| *p == paint).map_or(0, |i| i as u8 + 1)
}

/// One object of the map as it is drawn.
#[derive(Component)]
pub struct Placed;

/// What is drawn for each object: its entity and how it was when drawn.
#[derive(Resource, Default)]
pub struct Drawn {
    of: HashMap<u16, (Entity, ForgeObject)>,
    version: u32,
    hidden: Vec<u16>,
}

fn pose(object: &ForgeObject) -> Transform {
    Transform { translation: object.position(), rotation: object.rotation(), scale: Vec3::splat(object.scale()) }
}

/// Is this object seen while the map is played? (Plain scenery is part of the world.)
fn seen_in(object: &ForgeObject, game: Option<Game>) -> bool {
    let Some(prop) = object.prop() else { return false };
    prop.lively()
        && match prop.role {
            Role::Spawn | Role::Hill | Role::BombSite => false,
            Role::Flag => game == Some(Game::Flag),
            Role::Core => game == Some(Game::Core),
            Role::Checkpoint => game == Some(Game::Race),
            _ => true,
        }
}

/// The start of a match on a forged map: what does not stand still gets its own model.
pub fn dress_map(mut commands: Commands, rules: Res<Rules>, art: Res<Art>, mut looks: ResMut<Looks>, mut meshes: ResMut<Assets<Mesh>>, mut drawn: ResMut<Drawn>) {
    *drawn = Drawn::default();
    let Some(map) = rules.forge.as_ref().filter(|_| !rules.forging) else { return };
    let game = rules.custom.as_ref().map(|v| v.game);
    for object in map.objects.iter().filter(|o| seen_in(o, game)) {
        if let Some(baked) = looks.get(&art, &mut meshes, object) {
            let root = commands.spawn((MatchEntity, Placed, pose(object))).id();
            art.spawn(&mut commands, root, baked);
        }
    }
}

/// A light of an object being built with.
#[derive(Component, Clone)]
pub struct BuiltLamp;

/// Draws the map being built: only what changed since the last time is made again.
#[allow(clippy::too_many_arguments)]
pub fn follow_map(
    mut commands: Commands,
    forged: Res<Forged>,
    editor: Res<Editor>,
    art: Res<Art>,
    mut looks: ResMut<Looks>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut drawn: ResMut<Drawn>,
    (surfaces, mut garage): (Res<crate::surfaces::Surfaces>, ResMut<crate::war::Garage>),
    lamps: Query<Entity, With<BuiltLamp>>,
    mut lit: Local<Vec<ForgeObject>>,
    mut shown: Query<&mut Visibility, With<Placed>>,
) {
    if drawn.version != forged.version || forged.is_added() {
        drawn.version = forged.version;
        let there: HashSet<u16> = forged.map.objects.iter().map(|o| o.id).collect();
        drawn.of.retain(|id, (entity, _)| {
            let keep = there.contains(id);
            if !keep {
                commands.entity(*entity).despawn();
            }
            keep
        });
        for object in &forged.map.objects {
            match drawn.of.get_mut(&object.id) {
                Some((_, old)) if *old == *object => continue,
                // Only moved: the same entity goes along.
                Some((entity, old)) if (old.kind, old.paint, old.team) == (object.kind, object.paint, object.team) => {
                    commands.entity(*entity).insert(pose(object));
                    *old = *object;
                    continue;
                }
                Some((entity, _)) => commands.entity(*entity).despawn(),
                None => {}
            }
            let Some(baked) = looks.get(&art, &mut meshes, object) else { continue };
            let root = commands.spawn((MatchEntity, Placed, pose(object))).id();
            art.spawn(&mut commands, root, baked);
            if let Some(Role::Vehicle(kind)) = object.prop().map(|p| p.role) {
                crate::war::assemble(&mut commands, &art, &surfaces, &mut meshes, &mut garage, root, kind.into(), object.team, false);
            }
            drawn.of.insert(object.id, (root, *object));
        }
        // Lights are few: when one changes, all are set out again.
        let lights: Vec<ForgeObject> = forged.map.objects.iter().filter(|o| o.prop().is_some_and(|p| !p.lamps.is_empty())).copied().collect();
        if *lit != lights || forged.is_added() {
            for lamp in &lamps {
                commands.entity(lamp).despawn();
            }
            let all: Vec<_> = lights.iter().flat_map(ForgeObject::lights).collect();
            spawn_lamps(&mut commands, &all, BuiltLamp);
            *lit = lights;
        }
        drawn.hidden.clear();
    }
    // What is being moved is drawn as it will be, not where it was.
    let away = editor.away();
    if drawn.hidden != away {
        for id in drawn.hidden.iter().chain(&away) {
            if let Some((entity, _)) = drawn.of.get(id)
                && let Ok(mut visibility) = shown.get_mut(*entity)
            {
                *visibility = if away.contains(id) { Visibility::Hidden } else { Visibility::Inherited };
            }
        }
        drawn.hidden = away;
    }
}

#[derive(Component)]
pub struct Ghost(usize);

#[derive(Component)]
pub struct Frame;

/// The see-through paints of what is held.
#[derive(Resource)]
pub struct Tints {
    fits: Handle<StandardMaterial>,
    no: Handle<StandardMaterial>,
    looked: Handle<StandardMaterial>,
    marked: Handle<StandardMaterial>,
}

pub fn mix_tints(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mut glass = |color: Color| materials.add(StandardMaterial { base_color: color, unlit: true, alpha_mode: AlphaMode::Blend, ..default() });
    commands.insert_resource(Tints {
        fits: glass(Color::srgba(0.75, 1.0, 0.95, 0.62)),
        no: glass(Color::srgba(1.0, 0.25, 0.2, 0.55)),
        looked: glass(ACCENT.with_alpha(0.9)),
        marked: glass(Color::srgba(1.0, 0.8, 0.3, 0.9)),
    });
}

/// What the builder holds, drawn see-through where it would go.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn ghosts(
    time: Res<Time>,
    mut commands: Commands,
    editor: Res<Editor>,
    art: Res<Art>,
    tints: Res<Tints>,
    mut looks: ResMut<Looks>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut roots: Query<(Entity, &Ghost, &mut Transform)>,
    mut shown: Local<Option<(Vec<(u16, u8, u8)>, bool)>>,
) {
    let held = editor.ghosts();
    let kinds = (held.iter().map(|o| (o.kind, o.paint, o.team)).collect::<Vec<_>>(), editor.fits);
    let empty = roots.is_empty();
    if shown.as_ref() != Some(&kinds) || (empty && !held.is_empty()) {
        for (root, ..) in &roots {
            commands.entity(root).despawn();
        }
        let tint = if editor.fits { &tints.fits } else { &tints.no };
        for (i, object) in held.iter().enumerate() {
            let Some(baked) = looks.get(&art, &mut meshes, object) else { continue };
            commands.spawn((MatchEntity, Ghost(i), pose(object), Visibility::Inherited)).with_children(|root| {
                for mesh in [&baked.lit, &baked.unlit].into_iter().flatten() {
                    root.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(tint.clone()), NotShadowCaster));
                }
                for part in &baked.extras {
                    root.spawn((Mesh3d(art.primitive(part.shape)), MeshMaterial3d(tint.clone()), Transform { translation: part.pos, rotation: part.rot, scale: part.size }, NotShadowCaster));
                }
            });
        }
        *shown = Some(kinds);
        return;
    }
    // Glides from step to step of the grid instead of jumping.
    let k = 1.0 - (-time.delta_secs() * 26.0).exp();
    for (_, ghost, mut transform) in &mut roots {
        let Some(object) = held.get(ghost.0) else { continue };
        let want = pose(object);
        let far = transform.translation.distance(want.translation) > 12.0;
        let k = if far { 1.0 } else { k };
        *transform = Transform { translation: transform.translation.lerp(want.translation, k), rotation: transform.rotation.slerp(want.rotation, k), scale: transform.scale.lerp(want.scale, k) };
    }
}

/// Bars round what is looked at and what is marked.
pub fn frames(mut commands: Commands, editor: Res<Editor>, forged: Res<Forged>, art: Res<Art>, tints: Res<Tints>, old: Query<Entity, With<Frame>>, mut shown: Local<Vec<(ForgeObject, bool)>>) {
    let object = |id: &u16| forged.map.get(*id).copied();
    let looked = editor.looked.filter(|id| editor.idle() && !editor.marked.contains(id));
    let marked = editor.marked.iter().filter(|_| editor.idle());
    let wanted: Vec<(ForgeObject, bool)> = looked.iter().filter_map(object).map(|o| (o, false)).chain(marked.filter_map(object).map(|o| (o, true))).collect();
    if *shown == wanted {
        return;
    }
    for entity in &old {
        commands.entity(entity).despawn();
    }
    for (object, marked) in &wanted {
        let Some(prop) = object.prop() else { continue };
        let (center, half) = prop.bounds();
        let half = half + Vec3::splat(0.04 / object.scale());
        let thick = 0.035 / object.scale();
        commands.spawn((MatchEntity, Frame, pose(object), Visibility::Inherited)).with_children(|root| {
            for axis in 0..3 {
                for corner in 0..4 {
                    let sign = [if corner & 1 == 0 { -1.0 } else { 1.0 }, if corner & 2 == 0 { -1.0 } else { 1.0 }];
                    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                    let (mut at, mut size) = (center, Vec3::splat(thick));
                    at[u] += half[u] * sign[0];
                    at[v] += half[v] * sign[1];
                    size[axis] = half[axis] * 2.0 + thick;
                    let paint = if *marked { &tints.marked } else { &tints.looked };
                    root.spawn((Mesh3d(art.primitive(Shape::Cube)), MeshMaterial3d(paint.clone()), Transform::from_translation(at).with_scale(size), NotShadowCaster));
                }
            }
        });
    }
    *shown = wanted;
}

#[derive(Component)]
pub struct Preview(u16);

/// The prop under the cursor in the prop menu, turning in front of the camera.
#[allow(clippy::too_many_arguments)]
pub fn preview(
    time: Res<Time>,
    screen: Res<Screen>,
    focused: Res<Focused>,
    editor: Res<Editor>,
    art: Res<Art>,
    mut commands: Commands,
    mut looks: ResMut<Looks>,
    mut meshes: ResMut<Assets<Mesh>>,
    camera: Query<&Transform, (With<WorldCamera>, Without<Preview>)>,
    mut shown: Query<(Entity, &Preview, &mut Transform)>,
) {
    let kind = match (&*screen, &focused.0) {
        (Screen::Props, Some(Act::Forge(super::ForgeAct::Pick(kind)))) => Some(*kind),
        (Screen::Props, _) => Some(editor.brush.kind),
        _ => None,
    };
    let there = shown.iter().next().map(|(_, p, _)| p.0);
    if there != kind {
        for (entity, ..) in &shown {
            commands.entity(entity).despawn();
        }
        if let Some(kind) = kind {
            let object = ForgeObject::new(kind, Vec3::ZERO);
            if let Some(baked) = looks.get(&art, &mut meshes, &object) {
                let root = commands.spawn((MatchEntity, Preview(kind), Transform::from_scale(Vec3::ZERO))).id();
                art.spawn(&mut commands, root, baked);
                commands.entity(root).with_child((PointLight { intensity: 30_000.0, range: 60.0, color: Color::srgb(1.0, 0.95, 0.85), ..default() }, Transform::from_xyz(3.0, 8.0, 6.0)));
            }
        }
        return;
    }
    let (Ok(eye), Some((_, preview, mut transform))) = (camera.single(), shown.iter_mut().next()) else { return };
    let Some(prop) = catalogue().get(preview.0 as usize) else { return };
    let (center, half) = prop.bounds();
    let scale = 0.42 / half.length().max(0.2);
    let spot = eye.translation + eye.rotation * Vec3::new(0.62, 0.02, -1.7);
    let spin = eye.rotation * Quat::from_rotation_x(0.35) * Quat::from_rotation_y(time.elapsed_secs() * 0.7);
    *transform = Transform { translation: spot - spin * (center * scale), rotation: spin, scale: Vec3::splat(scale) };
}
