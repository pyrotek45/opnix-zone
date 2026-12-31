//! What you see: keeps the room, everything in it, every knob, light, screen and cable looking
//! like the studio is.

use crate::{
    cords,
    build::{self, Motion},
    ink::{Canvas, Side, hash, hex},
    panel::{self, Module, Part, Plates},
    reach::{self, Reach},
    room::{self, Air, Shell},
    session::Session,
    shape::*,
    sound::Sound,
    studio::{Cable, Id, Room},
    things::{COLORS, DECK_CELL, GLOWS, Item, What, find},
};
use oz_engine::lod::AsItIs;
use std::f32::consts::PI;
use bevy::{light::NotShadowCaster, platform::collections::HashMap, prelude::*};
use oz_rack::{Ctl, face::Spot, modules};

/// How good it should look: 0 light work, 1 good, 2 everything.
#[derive(Resource, Clone, Copy, PartialEq)]
pub struct Quality(pub crate::save::Picture);

/// A thing standing in the room.
#[derive(Component)]
pub struct Body {
    pub id: Id,
}

/// Its light.
#[derive(Component)]
pub struct Lamp(pub f32, pub Id);

/// How much light a lamp of this colour gives, in lumens.
pub fn lumens(item: &Item, glow: Vec3) -> f32 {
    item.light * 26_000.0 / glow.element_sum().max(0.35)
}

#[derive(Component)]
pub struct Moves(pub Motion, pub Id);

struct Shown {
    entity: Entity,
    at: Transform,
    /// What it is, and in which color: if either changes, another is put up.
    is: (String, u8),
    on: bool,
}

struct Line {
    entity: Entity,
    cable: Cable,
    ends: [Vec3; 2],
    glow: u8,
    points: Vec<Vec3>,
}

#[derive(Resource, Default)]
pub struct Stage {
    version: Option<u32>,
    /// Which studio all this is of: see [`Session::visit`].
    visit: u32,
    room: Option<Room>,
    things: HashMap<Id, Shown>,
    cables: HashMap<(Id, u8), Line>,
    made: HashMap<(&'static str, u8), Baked>,
    cords: HashMap<(u8, u8), Handle<StandardMaterial>>,
    pictures: HashMap<&'static str, (Handle<Mesh>, Handle<StandardMaterial>)>,
    /// Being carried: shown somewhere else than the studio says.
    pub carried: Vec<(Id, Transform)>,
    lifted: Vec<Id>,
    /// Lit up: what these cables join is being looked for.
    pub bright: Vec<(Id, u8)>,
    /// Turning round, each from where it was, and how far it has got.
    turning: Vec<(Id, Transform, f32)>,
    /// 1: tied up along the edges; 2: only the cables of this thing are shown; 3: none.
    pub thin: (u8, Option<Id>),
    thinned: Option<(u8, Option<Id>)>,
    tidied: bool,
    last_screen: f32,
    turn: u32,
}

impl Stage {
    /// Takes everything down. The things of another studio have the same numbers, and would be
    /// taken for these, only moved.
    fn clear(&mut self, commands: &mut Commands) {
        for e in self.things.drain().map(|t| t.1.entity).chain(self.cables.drain().map(|l| l.1.entity)) {
            commands.entity(e).despawn();
        }
        self.carried.clear();
        self.lifted.clear();
        self.bright.clear();
        self.turning.clear();
        self.version = None;
    }

    /// Shows the cables that are wanted, and lets those be pointed at.
    fn show_cables(&mut self, commands: &mut Commands, reach: &mut Reach) {
        self.thinned = Some(self.thin);
        reach.cords.clear();
        for (to, l) in &self.cables {
            let still = !self.turning.iter().any(|t| t.0 == to.0 || t.0 == l.cable.from.0);
            let show = still && match self.thin { (0 | 1, _) => true, (2, id) => id == Some(to.0) || id == Some(l.cable.from.0), _ => false };
            commands.entity(l.entity).try_insert(if show { Visibility::Inherited } else { Visibility::Hidden });
            if show {
                reach.cords.push((*to, l.points.clone()));
            }
        }
    }

    pub fn entity(&self, id: Id) -> Option<Entity> {
        self.things.get(&id).map(|s| s.entity)
    }

    /// A thing's shape, made once for each colour.
    pub fn body(&mut self, item: &'static Item, color: u8, meshes: &mut Assets<Mesh>) -> Baked {
        self.made
            .entry((item.key, color))
            .or_insert_with(|| {
                let (c, g) = tones(item, color);
                build::build(item, c, g).meshes(meshes)
            })
            .clone()
    }
    /// What has been got ready elsewhere.
    pub fn keep(&mut self, ready: Ready, plates: &mut Plates, stores: panel::Stores) {
        let (meshes, materials, images) = stores;
        if let Some(body) = ready.body {
            self.made.entry((ready.item.key, ready.color)).or_insert_with(|| Baked::of(body, meshes));
        }
        for (m, color, cell, drawn) in ready.plates {
            plates.keep(m, color, cell, drawn, (&mut *meshes, &mut *materials, &mut *images));
        }
    }

    pub fn cord(&mut self, color: u8, glow: u8, materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
        self.cords
            .entry((color, glow))
            .or_insert_with(|| {
                let e = hex(panel::CABLES[color as usize % panel::CABLES.len()]) * (glow as f32 / 7.0).powf(1.4) * 1.5;
                materials.add(StandardMaterial { perceptual_roughness: 0.45, reflectance: 0.4, emissive: LinearRgba::rgb(e.x, e.y, e.z), ..default() })
            })
            .clone()
    }
}

/// The slow part of putting a thing in the room for the first time: its shapes and its print.
pub struct Ready {
    item: &'static Item,
    color: u8,
    body: Option<Vec<(crate::shape::Finish, Mesh)>>,
    plates: Vec<(usize, u8, f32, panel::Drawn)>,
}

/// Works that out: on whatever thread this is called.
pub fn ready(item: &'static Item, color: u8) -> Ready {
    let plates = match item.what {
        What::Module(m) => vec![(m, color, crate::things::CELL)],
        What::Unit(m) => std::iter::once((m, color, DECK_CELL)).chain(reach::backs()[m].is_some().then_some((m | panel::BEHIND, color, DECK_CELL))).collect(),
        What::Gear(m) => vec![(m, 0, DECK_CELL)],
        _ => vec![],
    };
    let body = (!matches!(item.what, What::Module(_) | What::Unit(_))).then(|| { let (c, g) = tones(item, color); build::build(item, c, g).loose() });
    Ready { item, color, body, plates: plates.into_iter().map(|(m, c, cell)| (m, c, cell, panel::draw(m, c, cell))).collect() }
}

/// The colour a thing is made in and the colour it shines in.
pub fn tones(item: &Item, color: u8) -> (Vec3, Vec3) {
    let n = color as usize % COLORS.len();
    if item.glows() {
        let base = match item.key { "fireplace" => 9, "disco" => 2, _ => 0 };
        (hex(COLORS[base].1), hex(GLOWS[n].1))
    } else {
        (hex(COLORS[n].1), hex(GLOWS[1].1))
    }
}

type Shops<'w> = (ResMut<'w, Assets<Mesh>>, ResMut<'w, Assets<StandardMaterial>>, ResMut<'w, Assets<Image>>);

/// Puts up what is new, takes down what is gone, moves what has moved.
#[allow(clippy::too_many_arguments)]
pub fn follow(time: Res<Time>, mut commands: Commands, session: Res<Session>, mut stage: ResMut<Stage>, mut plates: ResMut<Plates>, looks: Res<Looks>, mut reach: ResMut<Reach>, mut air: ResMut<Air>, quality: Res<Quality>, shells: Query<Entity, With<Shell>>, mut shops: Shops) {
    let (meshes, materials, images) = (&mut *shops.0, &mut *shops.1, &mut *shops.2);
    let stage = &mut *stage;
    let studio = &session.studio;
    if stage.visit != session.visit {
        stage.visit = session.visit;
        stage.clear(&mut commands);
    }
    if stage.room.as_ref() != Some(&studio.room) || quality.is_changed() {
        shells.iter().for_each(|e| commands.entity(e).despawn());
        room::raise(&mut commands, &studio.room, &looks, meshes, materials, images, &mut air, quality.0 as u8);
        plates.relight(0.12 + studio.room.panel_light * 1.5, materials);
        stage.room = Some(studio.room.clone());
    }
    for id in std::mem::take(&mut stage.lifted) {
        if !stage.carried.iter().any(|c| c.0 == id) && let Some(s) = stage.things.get(&id) {
            commands.entity(s.entity).try_insert(s.at);
        }
    }
    for (id, at) in &stage.carried {
        if let Some(s) = stage.things.get(id) {
            commands.entity(s.entity).try_insert(*at);
            stage.lifted.push(*id);
        }
    }
    // Halfway round is as far away as it gets: gear that was turned swings about its middle.
    let turned = !stage.turning.is_empty();
    for (id, from, t) in &mut stage.turning {
        *t = (*t + time.delta_secs() / 0.42).min(1.0);
        let Some(s) = stage.things.get(id) else { continue };
        let ease = *t * *t * (3.0 - 2.0 * *t);
        let turn = Quat::from_rotation_y(std::f32::consts::PI * ease);
        let mid = (from.translation + s.at.translation) * 0.5;
        let at = if *t >= 1.0 { s.at } else { Transform { translation: mid + turn * (from.translation - mid), rotation: turn * from.rotation, ..*from } };
        commands.entity(s.entity).try_insert(at);
    }
    stage.turning.retain(|t| t.2 < 1.0);
    let tidy = stage.thin.0 == 1;
    let again = stage.tidied != tidy;
    if stage.version == Some(session.version) && !again {
        if stage.thinned != Some(stage.thin) || turned {
            stage.show_cables(&mut commands, &mut reach);
        }
        return;
    }
    stage.tidied = tidy;
    stage.version = Some(session.version);
    reach.update(studio);
    // Things.
    let gone: Vec<Id> = stage.things.iter().filter(|(id, s)| studio.things.get(id).is_none_or(|t| (&t.key, t.color) != (&s.is.0, s.is.1))).map(|(id, _)| *id).collect();
    for id in gone {
        if let Some(s) = stage.things.remove(&id) {
            commands.entity(s.entity).despawn();
        }
    }
    for (id, thing) in &studio.things {
        let (Some(item), Some(at)) = (find(&thing.key), reach::place(studio, *id)) else { continue };
        if let Some(s) = stage.things.get_mut(id) {
            if s.at != at {
                let half = (at.rotation * s.at.rotation.inverse()).to_axis_angle();
                if half.0.y.abs() > 0.99 && (half.1 - PI).abs() < 0.02 {
                    stage.turning.retain(|t| t.0 != *id);
                    stage.turning.push((*id, s.at, 0.0));
                } else {
                    commands.entity(s.entity).try_insert(at);
                }
                s.at = at;
            }
            if s.on != thing.on {
                s.on = thing.on;
                commands.entity(s.entity).try_insert(Switched(thing.on));
            }
            continue;
        }
        let entity = spawn(&mut commands, stage, &mut plates, &looks, (meshes, materials, images), *id, item, thing.color, at);
        commands.entity(entity).insert(Switched(thing.on));
        stage.things.insert(*id, Shown { entity, at, is: (thing.key.clone(), thing.color), on: thing.on });
    }
    // Cables.
    let ends = |to: (Id, u8), c: &Cable| Some([reach::jack(studio, c.from.0, Spot::Out(c.from.1 as usize))?, reach::jack(studio, to.0, Spot::In(to.1 as usize))?]);
    let gone: Vec<(Id, u8)> = stage.cables.iter().filter(|(to, l)| again || studio.cables.get(*to) != Some(&l.cable) || ends(**to, &l.cable).is_none_or(|e| [e[0].0, e[1].0] != l.ends)).map(|(to, _)| *to).collect();
    for to in gone {
        if let Some(l) = stage.cables.remove(&to) {
            commands.entity(l.entity).despawn();
        }
    }
    for (number, (to, cable)) in studio.cables.iter().enumerate() {
        if stage.cables.contains_key(to) {
            continue;
        }
        let Some([a, b]) = ends(*to, cable) else { continue };
        let swing = (hash(to.0 as i32, to.1 as i32 + cable.from.1 as i32 * 40) - 0.5) * 0.12;
        let line = if tidy { cords::end(studio, cable.from.0, Spot::Out(cable.from.1 as usize)).zip(cords::end(studio, to.0, Spot::In(to.1 as usize))) } else { None };
        let (points, ties) = line.map_or_else(|| (cords::hang(a, b, swing), vec![]), |(a, b)| cords::tidy(&a, &b, number));
        let mesh = panel::cable(a, b, &points, &ties, hex(panel::CABLES[cable.color as usize % panel::CABLES.len()]));
        // (As it is from afar as well: a cable is thinner than what is left out there, and would come apart.)
        let cord = stage.cord(cable.color, 0, materials);
        let entity = commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(cord), Transform::IDENTITY, AsItIs)).id();
        stage.cables.insert(*to, Line { entity, cable: *cable, ends: [a.0, b.0], glow: 0, points });
    }
    stage.show_cables(&mut commands, &mut reach);
}

/// Whether a thing is on, for its lights to follow.
#[derive(Component)]
pub struct Switched(pub bool);

/// One thing, whole.
#[allow(clippy::too_many_arguments)]
pub fn spawn(commands: &mut Commands, stage: &mut Stage, plates: &mut Plates, looks: &Looks, stores: panel::Stores, id: Id, item: &'static Item, color: u8, at: Transform) -> Entity {
    let (meshes, materials, images) = stores;
    let root = commands.spawn((Body { id }, at, Visibility::Inherited)).id();
    if let What::Module(m) = item.what {
        panel::spawn(commands, plates, looks, (meshes, materials, images), root, id, m, color, crate::things::CELL);
        return root;
    }
    if let What::Unit(m) = item.what {
        panel::spawn(commands, plates, looks, (&mut *meshes, &mut *materials, &mut *images), root, id, m, color, DECK_CELL);
        if reach::backs()[m].is_some() {
            let back = commands.spawn((Transform::from_xyz(0.0, 0.0, -reach::DEEP).with_rotation(Quat::from_rotation_y(PI)), Visibility::Inherited, Back, ChildOf(root))).id();
            panel::spawn(commands, plates, looks, (meshes, materials, images), back, id, m | panel::BEHIND, color, DECK_CELL);
        }
        return root;
    }
    stage.body(item, color, meshes).spawn(commands, looks, root);
    if let What::Gear(m) = item.what {
        let f = &reach::faces()[m];
        let holder = commands.spawn((build::panel_of(item, f.w, f.h), Visibility::Inherited, ChildOf(root))).id();
        panel::spawn(commands, plates, looks, (meshes, materials, images), holder, id, m, 0, DECK_CELL);
    }
    let (c, g) = tones(item, color);
    for (shape, place, motion) in build::moving(item, c, g) {
        let e = commands.spawn((Moves(motion, id), place, Visibility::Inherited, ChildOf(root))).id();
        shape.meshes(meshes).spawn(commands, looks, e);
    }
    if item.light > 0.0 {
        let k = lumens(item, g);
        commands.spawn((Lamp(k, id), PointLight { color: LinearRgba::rgb(g.x, g.y, g.z).into(), intensity: k, range: 5.0 + item.light * 3.0, radius: 0.0, shadow_maps_enabled: false, ..default() }, Transform::from_translation(build::lamp_at(item)), ChildOf(root)));
    }
    crate::show::fit(commands, item, id, root, meshes, materials, images);
    if let Some((name, paint, size, at)) = match item.key {
        // Its name, lit from behind.
        "arcade" => Some(("NIGHT ARCADE", 0x2a1a6a, Vec2::new(item.size[0] - 0.1, 0.16), Vec3::new(0.0, 1.62, 0.269))),
        "arcade_duo" => Some(("DOUBLE TROUBLE", 0x0e4a5a, Vec2::new(item.size[0] - 0.1, 0.16), Vec3::new(0.0, 1.62, 0.269))),
        "pinball" => Some(("SILVER BALL", 0x3a1a6a, Vec2::new(item.size[0] - 0.07, 0.58), Vec3::new(0.0, 1.33, -item.size[2] * 0.5 + 0.234))),
        _ => None,
    } {
        let (mesh, material) = stage.pictures.entry(item.key).or_insert_with(|| {
            let mut c = Canvas::new(464, (464.0 * size.y / size.x) as usize, hex(paint));
            let mid = c.h as f32 * 0.5;
            if c.h > 200 {
                // A moon, and a ball that flies past it.
                c.disc(Vec2::new(232.0, mid), mid * 0.86, hex(0xffb84a), 1.0);
                c.disc(Vec2::new(300.0, mid - 26.0), mid * 0.74, hex(paint) * 0.8, 1.0);
                for k in 0..9 { c.disc(Vec2::new(60.0 + k as f32 * 38.0, mid + 120.0 - k as f32 * 22.0), 5.0 + k as f32 * 2.6, Vec3::splat(0.75), 0.12 + k as f32 * 0.09) }
            }
            if c.h < 200 { for k in 0..9 { c.line(Vec2::new(0.0, 14.0 + k as f32 * 13.0), Vec2::new(464.0, 14.0 + k as f32 * 13.0), 3.0, hex(0xff2a9a), 0.25 + 0.07 * k as f32) } }
            c.text(Vec2::new(236.0, mid + 4.0), name, 82.0, 420.0, Side::Middle, hex(0xff2a7a));
            c.text(Vec2::new(231.0, mid), name, 82.0, 420.0, Side::Middle, hex(0xf2fdff));
            (meshes.add(Rectangle::from_size(size)), materials.add(StandardMaterial { base_color_texture: Some(images.add(c.image(false))), base_color: LinearRgba::rgb(1.4, 1.4, 1.4).into(), unlit: true, ..default() }))
        }).clone();
        commands.spawn((Mesh3d(mesh), MeshMaterial3d(material), Transform::from_translation(at), NotShadowCaster, ChildOf(root)));
    }
    if item.key.starts_with("poster_") {
        let (mesh, material) = stage.pictures.entry(item.key).or_insert_with(|| (meshes.add(Rectangle::new(item.size[0] - 0.03, item.size[1] - 0.03)), materials.add(StandardMaterial { base_color_texture: Some(images.add(poster(item.key).image(false))), perceptual_roughness: 0.7, ..default() }))).clone();
        commands.spawn((Mesh3d(mesh), MeshMaterial3d(material), Transform::from_xyz(0.0, 0.0, 0.017), NotShadowCaster, ChildOf(root)));
    }
    root
}

fn poster(key: &str) -> Canvas {
    let (w, h) = (384.0, 544.0);
    let v = Vec2::new;
    match key {
        "poster_moon" => {
            let mut c = Canvas::new(384, 544, hex(0x10182c));
            c.paint(Vec2::ZERO, v(w, h), hex(0x3a4a78), |p| (p.y / h).powi(2));
            for k in 0..120 { c.disc(v(w * hash(k, 1), h * 0.75 * hash(k, 2)), 0.6 + 1.2 * hash(k, 3).powi(4), Vec3::ONE, 0.8) }
            c.disc(v(192.0, 190.0), 104.0, hex(0xf4ecd6), 1.0);
            for (x, y, r) in [(150.0, 160.0, 24.0), (225.0, 215.0, 34.0), (205.0, 135.0, 14.0), (165.0, 240.0, 17.0), (250.0, 160.0, 11.0)] { c.disc(v(x, y), r, hex(0xcfc4a8), 0.7) }
            for k in 0..4 {
                let y = 380.0 + k as f32 * 34.0;
                c.paint(v(0.0, y - 60.0), v(w, h), hex(0x24305a).lerp(hex(0x070a14), k as f32 / 3.0), |p| (p.y - y - ((p.x * (0.012 + k as f32 * 0.004) + k as f32 * 2.0).sin() * 24.0)).clamp(0.0, 1.0));
            }
            c.text(v(192.0, 508.0), "STAY UP LATE", 26.0, 330.0, Side::Middle, hex(0xf4ecd6));
            c
        }
        "poster_cat" => {
            let mut c = Canvas::new(384, 544, hex(0xf0a63a));
            let ink = hex(0x17131c);
            c.disc(v(192.0, 400.0), 150.0, ink, 1.0);
            c.disc(v(192.0, 236.0), 104.0, ink, 1.0);
            for s in [-1.0f32, 1.0] {
                c.paint(v(192.0 + s * 66.0 - 60.0, 80.0), v(192.0 + s * 66.0 + 60.0, 220.0), ink, |p| { let k = (p.y - 90.0) * 0.42; (k - (p.x - 192.0 - s * 78.0).abs()).clamp(0.0, 1.0) });
                c.disc(v(192.0 + s * 42.0, 228.0), 25.0, hex(0xe8f06a), 1.0);
                c.slab(v(192.0 + s * 42.0, 228.0), v(9.0, 40.0), 4.0, ink, 1.0);
                for k in 0..3 { c.line(v(192.0 + s * 30.0, 274.0 + k as f32 * 6.0), v(192.0 + s * 128.0, 258.0 + k as f32 * 18.0), 2.0, hex(0xf6efe0), 0.9) }
                // Headphones.
                c.slab(v(192.0 + s * 104.0, 232.0), v(34.0, 74.0), 15.0, hex(0xd8453a), 1.0);
            }
            c.paint(v(70.0, 100.0), v(314.0, 236.0), hex(0xd8453a), |p| (8.0 - (p.distance(v(192.0, 236.0)) - 118.0).abs()).clamp(0.0, 1.0));
            c.disc(v(192.0, 266.0), 7.0, hex(0xe88a8a), 1.0);
            c.text(v(192.0, 508.0), "LISTEN", 34.0, 300.0, Side::Middle, hex(0xf6efe0));
            c
        }
        "poster_keys" => {
            let mut c = Canvas::new(384, 544, hex(0x1f5f64));
            for k in 0..12 {
                let y = 44.0 + k as f32 * 34.0;
                let bend = (k as f32 * 0.55).sin() * 34.0;
                c.slab(v(192.0 + bend, y), v(236.0, 31.0), 3.0, hex(0xf3ead9), 1.0);
                if ![2, 6, 9].contains(&(k % 12)) { c.slab(v(192.0 + bend - 46.0, y + 17.0), v(142.0, 18.0), 3.0, hex(0x14181c), 1.0) }
            }
            c.text(v(192.0, 490.0), "88 WAYS OUT", 30.0, 330.0, Side::Middle, hex(0xf0a63a));
            c
        }
        "poster_grid" => {
            let mut c = Canvas::new(384, 544, hex(0xe9e2d2));
            let tones = [0xd8453a, 0xf0a63a, 0x1f5f64, 0x17131c, 0x5a86c0];
            for y in 0..8 { for x in 0..6 {
                let m = v(52.0 + x as f32 * 56.0, 56.0 + y as f32 * 56.0);
                let t = hex(tones[(hash(x, y) * 4.99) as usize]);
                match (hash(x + 9, y) * 4.0) as u8 {
                    0 => c.disc(m, 24.0, t, 1.0),
                    1 => c.slab(m, v(48.0, 48.0), 2.0, t, 1.0),
                    2 => c.paint(m - 24.0, m + 24.0, t, |p| (48.0 - p.distance(m - 24.0)).clamp(0.0, 1.0)),
                    _ => { c.ring(m, 17.0, 12.0, t, 1.0) }
                }
            } }
            c.text(v(192.0, 514.0), "FOUR BARS, AGAIN", 24.0, 330.0, Side::Middle, hex(0x17131c));
            c
        }
        "poster_sun" => {
            let mut c = Canvas::new(384, 544, hex(0x1c1838));
            c.paint(Vec2::ZERO, v(w, h), hex(0xe0566a), |p| (p.y / h).powi(2) * 0.8);
            for k in 0..11 {
                let y = 150.0 + k as f32 * 22.0;
                let thick = 20.0 - k as f32 * 1.7;
                c.paint(v(60.0, y), v(324.0, y + thick), hex(0xffc04a).lerp(hex(0xff5a6a), k as f32 / 10.0), |p| (131.0 - p.distance(v(192.0, 270.0))).clamp(0.0, 1.0));
            }
            for k in 0..9 {
                let y = 405.0 + (k * k) as f32 * 2.0;
                c.line(v(0.0, y), v(w, y), 1.6, hex(0x2fe6ff), 0.8);
            }
            for k in -12..=12 {
                c.line(v(192.0 + k as f32 * 14.0, 405.0), v(192.0 + k as f32 * 60.0, h), 1.6, hex(0x2fe6ff), 0.8);
            }
            c.text(v(192.0, 76.0), "SLOW SUNDAY", 34.0, 330.0, Side::Middle, hex(0xffe9c8));
            c
        }
        "poster_wave" => {
            let mut c = Canvas::new(384, 544, hex(0xe9dfc8));
            for r in 0..26 {
                let y = 96.0 + r as f32 * 14.0;
                let line: Vec<Vec2> = (0..=90).map(|k| { let x = k as f32 / 90.0; let hump = (-((x - 0.5) * 5.5).powi(2)).exp(); v(40.0 + x * 304.0, y - hump * 46.0 * hash((x * 24.0) as i32, r).max(0.2) * (0.6 + 0.4 * (x * 60.0 + r as f32).sin())) }).collect();
                c.path(&line, 2.2, hex(0x24262c), 1.0);
            }
            c.text(v(192.0, 500.0), "SIGNAL", 40.0, 300.0, Side::Middle, hex(0xa8452f));
            c
        }
        _ => {
            let mut c = Canvas::new(384, 544, hex(0x1f7a78));
            c.disc(v(192.0, 250.0), 150.0, hex(0xe9dfc8), 1.0);
            c.slab(v(192.0, 268.0), v(190.0, 150.0), 24.0, hex(0x24262c), 1.0);
            c.slab(v(192.0, 268.0), v(160.0, 118.0), 16.0, hex(0x0c1a20), 1.0);
            for x in [152.0, 232.0] {
                c.slab(v(x, 256.0), v(20.0, 34.0), 4.0, hex(0x9df7e4), 1.0);
            }
            c.path(&[v(160.0, 296.0), v(176.0, 306.0), v(208.0, 306.0), v(224.0, 296.0)], 7.0, hex(0x9df7e4), 1.0);
            c.line(v(192.0, 192.0), v(170.0, 140.0), 5.0, hex(0x24262c), 1.0);
            c.line(v(192.0, 192.0), v(226.0, 132.0), 5.0, hex(0x24262c), 1.0);
            c.text(v(192.0, 474.0), "LOUDER", 52.0, 320.0, Side::Middle, hex(0xe9dfc8));
            c
        }
    }
}

/// Lamps go on and off.
pub fn switch(changed: Query<(Entity, &Switched, &Body), Changed<Switched>>, session: Res<Session>, looks: Res<Looks>, below: Query<&Children>, mut lamps: Query<(&Lamp, &mut PointLight)>, mut shines: Query<&mut MeshMaterial3d<StandardMaterial>, With<Shine>>) {
    for (e, on, body) in &changed {
        if !session.studio.things.get(&body.id).and_then(|t| find(&t.key)).is_some_and(|i| i.glows()) {
            continue;
        }
        for c in below.iter_descendants(e) {
            if let Ok((lamp, mut light)) = lamps.get_mut(c) {
                light.intensity = if on.0 { lamp.0 } else { 0.0 };
            }
            if let Ok(mut m) = shines.get_mut(c) {
                m.0 = if on.0 { looks.finish[Glow as usize].clone() } else { looks.glow[1].clone() };
            }
        }
    }
}

/// The back of a unit in a rack.
#[derive(Component)]
pub struct Back;

/// From the front nobody sees the backs, so nobody has to draw them.
pub fn backs(eyes: Query<&GlobalTransform, With<crate::app::Eye>>, mut all: Query<(&GlobalTransform, &mut Visibility), With<Back>>) {
    let Some(eye) = eyes.iter().next().map(|e| e.translation()) else { return };
    for (at, mut v) in &mut all {
        let seen = at.back().dot(eye - at.translation()) > -0.05;
        v.set_if_neq(if seen { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Gear further off than an arm's length or three is looked after once in this many frames.
const FAR_TURNS: u32 = 4;

/// Knobs, buttons, lights, keys: once a frame, only what changed.
#[allow(clippy::too_many_arguments)]
pub fn move_parts(mut commands: Commands, time: Res<Time>, session: Res<Session>, mut stage: ResMut<Stage>, sound: Res<Sound>, looks: Res<Looks>, mut plates: ResMut<Plates>, eyes: Query<&GlobalTransform, With<crate::app::Eye>>, mut modules_here: Query<(&mut Module, &GlobalTransform)>, mut places: Query<&mut Transform>, mut skins: Query<&mut MeshMaterial3d<StandardMaterial>>, mut shops: Shops) {
    let dt = time.delta_secs();
    let eases = [1.0, FAR_TURNS as f32].map(|k| 1.0 - (-dt * k * 26.0).exp());
    let bright = 0.55 + 0.45 * session.studio.room.panel_light;
    let Ok(view) = sound.view.lock() else { return };
    let eye = eyes.iter().next().map_or(Vec3::ZERO, |e| e.translation());
    // Screens are drawn a few at a time, and only near ones.
    let screens = time.elapsed_secs() - stage.last_screen > 0.045;
    if screens {
        stage.last_screen = time.elapsed_secs();
    }
    stage.turn = stage.turn.wrapping_add(1);
    let turn = stage.turn;
    let mut set = |e: Entity, m: &Handle<StandardMaterial>| {
        if let Ok(mut skin) = skins.get_mut(e) && skin.0 != *m {
            skin.0 = m.clone();
        }
    };
    for (mut m, here) in &mut modules_here {
        let m = &mut *m;
        let far = here.translation().distance(eye);
        // (Nobody sees whether a knob across the room is a frame late.)
        if far > 3.0 && !m.id.wrapping_add(turn).is_multiple_of(FAR_TURNS) {
            continue;
        }
        let ease = eases[usize::from(far > 3.0)];
        let Some(thing) = session.studio.things.get(&m.id) else { continue };
        let params = &thing.params;
        let def = &modules::all()[m.def];
        let info = &reach::counts()[m.def].params;
        let look = sound.patch.slot(m.id).and_then(|s| view.looks.get(s));
        for k in &mut m.knobs {
            let (Some(v), Some(p)) = (params.get(k.param), info.get(k.param)) else { continue };
            // (A song that moves a knob is seen moving it.)
            let t = look.and_then(|l| l.moved.iter().find(|m| m.0 as usize == k.param)).map_or(p.turn(*v), |m| m.1);
            if k.shown == t {
                continue;
            }
            k.shown = if k.shown.is_nan() || (k.shown - t).abs() < 0.002 || matches!(k.part, Part::Button | Part::Step) { t } else { k.shown + (t - k.shown) * ease };
            let Ok(mut place) = places.get_mut(k.entity) else { continue };
            match k.part {
                Part::Knob => place.rotation = Quat::from_rotation_z(panel::TURN * (1.0 - 2.0 * k.shown)) * k.rest.rotation,
                Part::Slider(long) => place.translation = k.rest.translation + Vec3::Y * long * (k.shown - 0.5),
                Part::Button | Part::Step => {
                    place.translation = k.rest.translation - Vec3::Z * if t > 0.5 && k.part == Part::Button { 0.06 * m.cell } else { 0.0 };
                    set(k.entity, looks.glow_at(if t > 0.5 { 0.62 * bright } else { 0.09 }));
                    // (A step that was lit by the running light is looked at again.)
                    k.lit = false;
                }
            }
        }
        for (n, e, opts) in &m.words {
            if let Some(word) = params.get(*n).and_then(|v| opts.get(v.round().max(0.0) as usize)) {
                set(*e, &plates.word(word, &mut shops.1, &mut shops.2));
            }
        }
        if let Some(look) = look {
            // The step that plays now.
            let now = look.mem.get(40).map_or(0, |v| *v as usize);
            for k in m.knobs.iter_mut().filter(|k| k.part == Part::Step) {
                let lit = now > 0 && k.column + 1 == now;
                if lit != k.lit {
                    k.lit = lit;
                    let on = params.get(k.param).is_some_and(|v| *v > 0.5);
                    set(k.entity, looks.glow_at(match (lit, on) { (true, true) => 1.0, (true, false) => 0.3, (false, true) => 0.62 * bright, _ => 0.09 }));
                }
            }
            for (n, (e, shown)) in m.leds.iter_mut().enumerate() {
                let k = (look.leds.get(n).copied().unwrap_or(0.0).clamp(0.0, 1.0) * bright * (GLOW_STEPS - 1) as f32).round() as u8;
                if k != *shown {
                    *shown = k;
                    set(*e, &looks.glow[k as usize]);
                }
            }
            if screens && far < 3.4 && let Some(s) = &m.screen && let Some(mut image) = shops.2.get_mut(&s.image) && let Some(data) = image.data.as_mut() {
                let words = if def.key == "tuner" { note_words(look.screen[0], look.screen[1]) } else { format!("{:.1}", look.screen[0]) };
                panel::draw_screen(s, &look.screen, &words, data);
                // (The material has to notice that its picture is another one now.)
                shops.1.get_mut(&s.material).map(|m| m.into_inner());
            }
        }
        if !m.keys.is_empty() {
            let pads = def.ctls.iter().any(|c| matches!(c, Ctl::Pads { .. }));
            m.down = session.held.get(&m.id).copied().unwrap_or_default();
            for (note, e, rest) in &m.keys {
                let down = m.down[*note as usize / 64] >> (*note % 64) & 1 == 1;
                let Ok(mut place) = places.get_mut(*e) else { continue };
                let want = if pads {
                    let lit = look.and_then(|l| l.leds.get(*note as usize)).copied().unwrap_or(0.0).max(down as u8 as f32);
                    set(*e, looks.glow_at((0.22 + 0.5 * lit) * bright));
                    rest.with_translation(rest.translation - Vec3::Z * if down { 0.004 } else { 0.0 })
                } else if def.key == "marimba" {
                    rest.with_translation(rest.translation - Vec3::Z * if down { 0.004 } else { 0.0 })
                } else {
                    *rest * Transform::from_rotation(Quat::from_rotation_x(if down { 0.05 } else { 0.0 }))
                };
                let moved = Transform { translation: place.translation.lerp(want.translation, ease), rotation: place.rotation.slerp(want.rotation, ease), scale: want.scale };
                if place.translation.distance_squared(moved.translation) > 1e-12 || place.rotation.angle_between(moved.rotation) > 1e-4 {
                    *place = moved;
                }
            }
        }
    }
    // Cables glow with what is in them.
    let Stage { cables, bright: found, .. } = &mut *stage;
    let mut relit = Vec::new();
    for (to, l) in cables.iter_mut() {
        let v = sound.patch.slot(l.cable.from.0).and_then(|s| view.looks.get(s)).and_then(|k| k.outs.get(l.cable.from.1 as usize)).copied().unwrap_or(0.0);
        let glow = if found.contains(to) { 13 } else { ((v.abs().min(1.0) * 7.0 * bright).round() as u8).min(7) };
        if glow != l.glow {
            l.glow = glow;
            relit.push((*to, l.entity, l.cable.color, glow));
        }
    }
    for (_, e, color, glow) in relit {
        let cord = stage.cord(color, glow, &mut shops.1);
        commands.entity(e).try_insert(MeshMaterial3d(cord));
    }
}

/// What a tuner says.
fn note_words(volts: f32, cents: f32) -> String {
    const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    if !volts.is_finite() || volts <= 0.0 {
        return "-".into();
    }
    let n = volts.round() as i32;
    format!("{}{} {cents:+.0}", NAMES[n.rem_euclid(12) as usize], n.div_euclid(12) - 1)
}

/// What moves by itself.
pub fn wander(time: Res<Time>, session: Res<Session>, mut parts: Query<(&Moves, &mut Transform)>, mut rest: Local<HashMap<Entity, Transform>>, who: Query<Entity, With<Moves>>) {
    let t = time.elapsed_secs();
    for e in &who {
        let Ok((m, mut at)) = parts.get_mut(e) else { continue };
        let home = *rest.entry(e).or_insert(*at);
        let on = session.studio.things.get(&m.1).is_none_or(|t| t.on);
        match m.0 {
            Motion::Spin(axis, speed) => {
                if on {
                    at.rotation *= Quat::from_axis_angle(axis, speed * time.delta_secs());
                }
            }
            Motion::Hand(per) => {
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
                at.rotation = Quat::from_rotation_z(-((now / per as f64).fract() * std::f64::consts::TAU) as f32);
            }
            Motion::Swim(n) => {
                let speed = 0.25 + 0.08 * n;
                let a = t * speed + n * 2.0;
                at.translation = home.translation + Vec3::new(a.sin() * 0.34, (t * 0.7 + n).sin() * 0.02, (a * 2.0).cos() * 0.04);
                at.rotation = Quat::from_rotation_y(if a.cos() > 0.0 { 0.0 } else { std::f32::consts::PI });
            }
            Motion::Flame(n) => {
                let k = if on { 0.75 + 0.35 * (t * (7.0 + n) + n * 3.0).sin() * (t * 5.3 + n).cos() } else { 0.02 };
                at.scale = Vec3::new(0.9 + 0.2 * (t * 9.0 + n).sin(), k.max(0.02), 1.0);
                at.rotation = Quat::from_rotation_y(t * 0.8 + n) * Quat::from_rotation_x((t * 3.0 + n).sin() * 0.1);
            }
            Motion::Round(n) => {
                if on {
                    at.rotation = Quat::from_rotation_y(t * 0.9 - n);
                }
            }
            Motion::Rise(n) => {
                let a = t * 0.11 * (1.0 + n * 0.2) + n * 0.37;
                at.translation = home.translation + Vec3::Y * (0.095 - 0.095 * (a * std::f32::consts::TAU).cos());
            }
        }
    }
    rest.retain(|e, _| who.contains(*e));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{sound::Sound, starts};

    /// From every first studio into every other, without leaving the program in between: what stands
    /// there is what the studio says, where it says so, and nothing is left of the one before.
    #[test]
    fn another_studio_starts_from_nothing() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()));
        app.init_asset::<Mesh>().init_asset::<Image>().init_asset::<StandardMaterial>();
        app.init_resource::<Session>().init_resource::<Stage>().init_resource::<Plates>().init_resource::<Reach>().init_resource::<Air>().insert_resource(Quality(crate::save::Picture::Good));
        app.add_systems(Startup, crate::shape::setup).add_systems(Update, follow);
        let mut sound = Sound::open(256, true);
        let mut before: Vec<Entity> = vec![];
        for n in [0, 1, 2, 3, 4, 1, 0, 3, 1, 4, 2, 0] {
            let (name, make) = starts::ALL[n];
            app.world_mut().resource_mut::<Session>().enter(make(), 0, &mut sound);
            app.update();
            let world = app.world_mut();
            for e in before.drain(..) {
                assert!(world.get_entity(e).is_err(), "{name}: something is left of the studio before");
            }
            let mut bodies = world.query::<(Entity, &Body, &Transform)>();
            let bodies: Vec<_> = bodies.iter(world).map(|(e, b, t)| (e, b.id, *t)).collect();
            let (session, stage) = (world.resource::<Session>(), world.resource::<Stage>());
            assert_eq!(bodies.len(), session.studio.things.len(), "{name}");
            assert_eq!(stage.cables.len(), session.studio.cables.len(), "{name}");
            for (e, id, at) in bodies {
                assert_eq!(stage.things[&id].is.0, session.studio.things[&id].key, "{name}");
                assert_eq!(Some(at), reach::place(&session.studio, id), "{name}: {}", session.studio.things[&id].key);
                before.push(e);
            }
            before.extend(stage.cables.values().map(|l| l.entity));
        }
    }
}
