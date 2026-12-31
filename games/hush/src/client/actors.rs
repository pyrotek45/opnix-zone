//! Everything that moves of itself: foes and how they draw back, what flies, what lies to
//! be picked up, and the bits, rings and smoke of it all.

use super::{
    Play, eye::Eye,
    beings, ends,
    manner::{self, Mind, Seen},
    models, steel,
    scene::{Lamp, v3},
};
use crate::{
    data::{
        arms::Element,
        foes::{Body, Kind, Missile},
        gear::What,
        lords::{self, Air, Entrance},
        regions::{Layout, REGIONS},
    },
    sim::{Fx, Snd, feat::{self, Peril, Shape as Mark}, game::Loot, foe::{Act, Foe, State}, map::turn},
    sound::cues::{Stuff, stuff},
};
use bevy::{
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::skinning::SkinnedMeshInverseBindposes,
    prelude::*,
};
use oz_engine::art::{Art, Baked, MeshBuilder, redraw};
use oz_core::{model::{BlockModel, Paint as P}, worldgen::srgb_to_linear, rng::Rng};
use std::{collections::HashMap, f32::consts::{PI, TAU}};
use oz_engine::sculpt::{Clay, Shape, Stain, v};
use oz_engine::skeleton::{hide, Fallen, Hide, Manner, Puppet};
use oz_core::noise::{hash3, smooth};

/// Where the door in the air is kept among what lies about.
const DOOR: usize = usize::MAX;

/// Lights that come and go: burning floors, shots, a great blow.
#[derive(Resource, Default)]
pub struct Shines(pub Vec<Lamp>);

/// While this is there, those met below are being sculpted in the background.
#[derive(Resource)]
struct Sculpting(#[allow(dead_code)] std::sync::Arc<()>);

/// What everyone is made of: it takes the light with a dull, damp sheen.
#[derive(Resource)]
pub struct Flesh(pub Handle<StandardMaterial>, pub Rims, [Handle<StandardMaterial>; ends::CHARS.len()]);

/// How wide the line round a thing that can be had is, in metres.
pub const RIM: f32 = 0.018;

/// The colours of the lines round what can be had, one that takes no light for each.
pub struct Rims([Handle<StandardMaterial>; 7]);

/// Which of them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rim {
    /// As rare as it is: 0 to 4.
    Rare(u8),
    /// Gold, keys and chests.
    Gold,
    /// What the story wants, and what has to be pulled.
    Wanted,
}

impl Rims {
    fn new(materials: &mut Assets<StandardMaterial>) -> Self {
        const GOLD: [f32; 3] = [1.0, 0.62, 0.12];
        const WANTED: [f32; 3] = [0.30, 1.0, 0.42];
        let all = [RARE[0], RARE[1], RARE[2], RARE[3], RARE[4], GOLD, WANTED];
        // They are wound inside out: only what stands out past the thing itself is seen of them.
        Self(all.map(|c| materials.add(StandardMaterial { base_color: Color::linear_rgb(c[0], c[1], c[2]), unlit: true, ..default() })))
    }

    /// Draws the line round something, as a part of `root`.
    pub fn spawn(&self, commands: &mut Commands, root: Entity, rim: &Handle<Mesh>, which: Rim) -> Entity {
        let i = match which {
            Rim::Rare(r) => usize::from(r.min(4)),
            Rim::Gold => 5,
            Rim::Wanted => 6,
        };
        let e = commands.spawn((Mesh3d(rim.clone()), MeshMaterial3d(self.0[i].clone()), NotShadowCaster, NotShadowReceiver)).id();
        commands.entity(root).add_child(e);
        e
    }
}

impl Flesh {
    pub fn spawn(&self, commands: &mut Commands, root: Entity, baked: &Baked, art: &Art) {
        commands.entity(root).insert(Visibility::Inherited).with_children(|p| {
            if let Some(m) = &baked.lit {
                p.spawn((Mesh3d(m.clone()), MeshMaterial3d(self.0.clone())));
            }
            if let Some(m) = &baked.unlit {
                p.spawn((Mesh3d(m.clone()), MeshMaterial3d(art.unlit.clone()), NotShadowCaster));
            }
        });
    }
}

struct Actor {
    doll: Puppet,
    mind: Mind,
    white: bool,
    glide: super::Glide,
    at: Vec2,
    yaw: f32,
    glow: f32,
    /// How much larger it has become, part by part.
    grown: f32,
    /// Seconds until it is all the way out of the ground, for one that was sent for.
    comes: f32,
    /// How it comes down, once it has ended, and how dark it has gone.
    end: Option<Fallen>,
    charred: usize,
    /// How it was moving, in metres a second.
    pace: Vec2,
}

/// Seconds one that was sent for takes to climb out of the ground, and from how near that is looked at.
const COMES: f32 = 0.75;
const COMES_SEEN: f32 = 20.0;
/// Seconds after coming to a place in which everybody there has always been there.
const SETTLES: f32 = 0.6;

#[derive(Resource, Default)]
pub struct Cast {
    /// What was put down: on which floor, and which of them.
    left: HashMap<([u32; 2], usize), Entity>,
    foes: HashMap<u32, Actor>,
    /// The place all of them are in, and for how many seconds one has been there.
    place: ([u32; 2], f32),
    shots: HashMap<u32, Entity>,
    drops: HashMap<u32, Entity>,
    friend: Option<Entity>,
    hides: HashMap<Kind, Hide>,
    baked: HashMap<String, Baked>,
    /// The line round each of what can be picked up, by the same names.
    rims: HashMap<String, Option<Handle<Mesh>>>,
    white: Option<Handle<StandardMaterial>>,
}

pub fn rgb(element: Element) -> [f32; 3] {
    match element {
        Element::None => [0.95, 0.90, 0.80],
        Element::Fire => [1.0, 0.50, 0.16],
        Element::Frost => [0.45, 0.80, 1.0],
        Element::Toll => [1.0, 0.78, 0.34],
        Element::Blood => [0.86, 0.12, 0.12],
        Element::Light => [1.0, 0.98, 0.74],
    }
}

const RARE: [[f32; 3]; 5] = [[0.75, 0.72, 0.66], [0.40, 0.85, 0.42], [0.36, 0.62, 1.0], [0.72, 0.42, 1.0], [1.0, 0.68, 0.22]];

/// Metres from which the light on a key can be seen.
const FOUND_FROM: f32 = 28.0;

#[allow(clippy::too_many_arguments)]
pub fn act(
    mut commands: Commands, time: Res<Time>, (play, o): (Res<Play>, Res<super::options::Options>), mut cast: ResMut<Cast>, art: Res<Art>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>,
    (skin, eye): (Res<Flesh>, Res<Eye>), mut shines: ResMut<Shines>, mut bits: ResMut<Bits>, mut at: Query<&mut Transform>, mut seen: Query<&mut Visibility>, mut skins: Query<&mut MeshMaterial3d<StandardMaterial>>, mut bones: ResMut<Assets<SkinnedMeshInverseBindposes>>,
) {
    let cast = &mut *cast;
    shines.0.clear();
    let Some(game) = &play.game else {
        for a in cast.foes.drain() {
            commands.entity(a.1.doll.root).despawn();
        }
        for e in cast.shots.drain().chain(cast.drops.drain()).map(|(_, e)| e).chain(cast.friend.take()).chain(cast.left.drain().map(|(_, e)| e)) {
            commands.entity(e).despawn();
        }
        return;
    };
    let white = cast.white.get_or_insert_with(|| materials.add(StandardMaterial { base_color: Color::srgb(1.0, 0.96, 0.88), unlit: true, ..default() })).clone();
    let (dt, now) = (time.delta_secs(), time.elapsed_secs());
    let hero = game.body.at;
    let still = game.hitstop > 0.0;

    let floor = game.floor.start.to_array().map(f32::to_bits);
    // Whoever comes to a place finds them there; who is new after that has come.
    cast.place = if cast.place.0 == floor { (floor, cast.place.1 + dt) } else { (floor, 0.0) };

    // Those who are here have bodies; those who are gone do not.
    cast.foes.retain(|id, a| {
        let here = game.foes.iter().any(|f| f.id == *id);
        if !here {
            commands.entity(a.doll.root).despawn();
        }
        here
    });
    for foe in &game.foes {
        if !cast.foes.contains_key(&foe.id) {
            if foe.at.distance(hero) > 46.0 {
                continue;
            }
            let hide = cast.hides.entry(foe.kind).or_insert_with(|| {
                let (rig, body) = (beings::made(foe.kind), foe.kind.facts().body);
                let hide = hide(&rig, body, &mut meshes, &mut bones);
                if ends::manner(foe.kind) == Manner::Apart { hide.cut(&rig, &mut meshes) } else { hide }
            });
            let doll = Puppet::new(&mut commands, hide, &skin.0, &art);
            cast.foes.insert(foe.id, Actor { doll, mind: Mind::default(), white: false, glide: super::Glide::at(foe.at), at: foe.at, yaw: foe.yaw, glow: 0.0, grown: 1.0, end: None, charred: 0, pace: Vec2::ZERO, comes: if cast.place.1 > SETTLES && foe.alive() && !foe.hidden && !foe.stone && foe.at.distance(hero) < COMES_SEEN { COMES } else { 0.0 } });
            continue;
        }
        let a = cast.foes.get_mut(&foe.id).expect("it was just looked for");
        let under = matches!(foe.state, State::Under { .. });
        let far = foe.at.distance(hero) > 52.0;
        if let Ok(mut v) = seen.get_mut(a.doll.root) {
            v.set_if_neq(if under || far || foe.aloft() > UP_THERE { Visibility::Hidden } else { Visibility::Inherited });
        }
        if far {
            a.at = foe.at;
            a.glide = super::Glide::at(foe.at);
            continue;
        }
        let jump = foe.at.distance(a.at) > 2.5;
        let k = if jump { 1.0 } else { 1.0 - (-70.0 * dt).exp() };
        let before = a.at;
        let to = a.glide.to(foe.at, play.steps, play.between);
        a.at = a.at.lerp(if jump { foe.at } else { to }, k);
        let speed = if jump || dt == 0.0 { 0.0 } else { a.at.distance(before) / dt };
        let gone = if jump { 0.0 } else { a.at.distance(before) };
        a.yaw += turn(a.yaw, foe.yaw) * (1.0 - (-18.0 * dt).exp());
        if jump && !under && !matches!(foe.state, State::Feat { .. }) {
            bits.puff(v3(before, 0.8), [0.1, 0.08, 0.16], 14);
            bits.puff(v3(foe.at, 0.8), [0.1, 0.08, 0.16], 14);
        }
        if a.comes > 0.0 {
            a.comes = (a.comes - dt).max(0.0);
            for _ in 0..ticks(now, dt, 26.0) {
                let round = Vec2::from_angle(hash3((now * 1000.0) as i32, foe.id as i32, 21) * TAU) * foe.wide().max(0.4);
                bits.puff(v3(a.at + round, 0.12), [0.17, 0.14, 0.115], 2);
                bits.push(Bit { at: v3(a.at + round * 0.6, 0.1), pace: v3(round * 1.4, 2.6), life: 0.7, size: 0.05, color: [0.20, 0.16, 0.12], fall: 9.0, ..Bit::default() });
            }
        }
        // Each time it changes there is more of it.
        let grown = if foe.kind.is_lord() { 1.0 + GROWS * foe.part as f32 } else { 1.0 };
        if !matches!(foe.state, State::Show { act: Act::Turn, t, .. } if t < lords::TURN_BREAKS) {
            a.grown += (grown - a.grown) * (1.0 - (-6.0 * dt).exp());
        }
        // Hit, it is knocked where it stands, and the world waits a moment for it.
        let jolt = if still { (now * 90.0 + foe.id as f32).sin() * 0.05 * (1.0 - foe.struck * 8.0).max(0.0) } else { 0.0 };
        let seen = Seen { at: a.at, yaw: a.yaw, gone, speed, hero, won: game.dying.is_some() || game.down.is_some(), now, dt };
        if let Some(t) = ends::over(foe) {
            let size = a.doll.scale * foe.size() * a.grown;
            let fresh = a.end.is_none();
            // Whoever stands nearest is taken to have done it.
            let by = game.others.iter().map(|o| o.body.at).fold(hero, |n, o| if o.distance(foe.at) < n.distance(foe.at) { o } else { n });
            let end = a.end.get_or_insert_with(|| ends::begin(foe, &a.doll, a.yaw, a.pace, by, size));
            if fresh {
                // From here on it is made of pieces.
                let parts = cast.hides.get(&foe.kind).and_then(|h| h.parts.as_ref());
                for (e, lit) in &a.doll.skins {
                    if let Some(m) = parts.and_then(|p| p[usize::from(!lit)].clone()) {
                        commands.entity(*e).insert(Mesh3d(m));
                    }
                }
            }
            let charred = ends::charred(t);
            if a.white || charred != a.charred {
                (a.white, a.charred) = (false, charred);
                for (e, lit) in &a.doll.skins {
                    if let Ok(mut m) = skins.get_mut(*e) {
                        m.0 = if *lit { if charred == 0 { skin.0.clone() } else { skin.2[charred - 1].clone() } } else { art.unlit.clone() };
                    }
                }
            }
            let going = ends::Going { foe, floor: &game.floor, at: a.at, yaw: a.yaw, size, t, now, dt: if still { 0.0 } else { dt * (game.flowing / crate::sim::game::STEP).clamp(0.0, 1.0) } };
            ends::go(&going, end, &a.doll, &mut bits, &mut shines, |e, to| {
                if let Ok(mut t) = at.get_mut(e) {
                    *t = to;
                }
            });
            if let Ok(mut t) = at.get_mut(a.doll.root) {
                *t = Transform { translation: v3(a.at, foe.aloft()), rotation: Quat::from_rotation_y(a.yaw), scale: Vec3::splat(size) };
            }
            continue;
        }
        if dt > 0.0 && !still && !jump {
            a.pace = a.pace.lerp((a.at - before) / dt, 1.0 - (-10.0 * dt).exp());
        }
        let want = manner::want(foe, &mut a.mind, &mut a.doll, &seen);
        a.doll.drive(&want, dt, |e, to, turn| {
            if let Ok(mut t) = at.get_mut(e) {
                *t = Transform::from_translation(to).with_rotation(turn);
            }
        });
        if let Ok(mut t) = at.get_mut(a.doll.root) {
            // Nobody is simply there: up it comes, and the floor with it.
            let deep = foe.tall() * foe.size() * (1.0 - smooth(1.0 - a.comes / COMES));
            t.translation = v3(a.at, foe.aloft() - deep) + Vec3::new(jolt, 0.0, -jolt);
            t.rotation = Quat::from_rotation_y(a.yaw) * a.doll.lean();
            t.scale = Vec3::splat(a.doll.scale * foe.size() * a.grown);
        }
        let flash = foe.struck < 0.07 && foe.alive() && o.on(super::options::Set::Flash);
        if flash != a.white {
            a.white = flash;
            for (e, lit) in &a.doll.skins {
                if let Ok(mut m) = skins.get_mut(*e) {
                    m.0 = if flash { white.clone() } else if *lit { skin.0.clone() } else { art.unlit.clone() };
                }
            }
        }
        // What ails it is seen on it.
        a.glow += dt;
        if a.glow > 0.09 && foe.alive() && !under {
            a.glow = 0.0;
            let high = hash3((now * 100.0) as i32, foe.id as i32, 1) * foe.tall();
            let around = v3(a.at, high) + Vec3::new(hash3((now * 90.0) as i32, 5, 2) - 0.5, 0.0, hash3((now * 80.0) as i32, 6, 3) - 0.5) * foe.wide() * 1.6;
            if foe.burn > 0.0 {
                bits.ember(around);
            }
            if foe.chill > 0.0 {
                bits.push(Bit { at: around, pace: Vec3::Y * -0.3, life: 0.6, size: 0.05, color: [0.6, 0.85, 1.0], fall: 0.2, ..Bit::default() });
            }
            if foe.bleed > 0.0 {
                bits.push(Bit { at: around, pace: Vec3::ZERO, life: 0.6, size: 0.05, color: [0.6, 0.03, 0.04], fall: 6.0, ..Bit::default() });
            }
            if foe.kind == Kind::LateShadow || foe.kind.facts().body == Body::Hole {
                bits.push(Bit { at: around, pace: Vec3::Y * 0.7, life: 0.7, size: 0.10, color: [0.008, 0.008, 0.02], fall: -0.4, ..Bit::default() });
            }
        }
        if let Some(e) = lords::entrance(foe.kind).filter(|_| foe.awake() || foe.at.distance(hero) < AURA_SEEN) {
            aura(&mut bits, &mut shines, foe, e, a.at, &super::hall::Moment { now, dt, eye: eye.at });
        }
        if foe.great && foe.alive() && !foe.hidden {
            // The old ones carry a little of somebody else's light.
            shines.0.push(Lamp { at: v3(a.at, foe.tall() * 0.75), color: [1.0, 0.16, 0.10], power: 0.34, reach: 4.5 });
        }
        if foe.burn > 0.0 {
            shines.0.push(Lamp { at: v3(a.at, 1.4), color: [1.0, 0.5, 0.2], power: 0.5, reach: 6.0 });
        }
        if foe.kind == Kind::LanternStag || matches!(foe.kind, Kind::Bellfounder | Kind::SlagHulk | Kind::Candlewight | Kind::EelWisp) {
            let color = if matches!(foe.kind, Kind::LanternStag) { [0.5, 1.0, 0.5] } else if foe.kind == Kind::EelWisp { [0.4, 0.9, 1.0] } else { [1.0, 0.5, 0.2] };
            shines.0.push(Lamp { at: v3(a.at, foe.tall() * 0.9), color, power: if foe.kind.is_lord() { 1.0 } else { 0.35 }, reach: if foe.kind.is_lord() { 12.0 } else { 5.0 } });
        }
    }

    // What flies.
    cast.shots.retain(|id, e| {
        let here = game.shots.iter().any(|s| s.id == *id);
        if !here {
            commands.entity(*e).despawn();
        }
        here
    });
    for s in &game.shots {
        // On past where the last step left it, as fast as the world went then.
        let over = play.between * game.flowing;
        let spot = v3(s.at + s.way * over, s.high + s.rise * over);
        if let Some(e) = cast.shots.get(&s.id) {
            if let Ok(mut t) = at.get_mut(*e) {
                t.translation = spot;
                if s.missile != Missile::Arrow {
                    t.rotate_local_z(dt * 9.0);
                }
            }
            let hot = rgb(if s.missile == Missile::Coal { Element::Fire } else { s.element });
            if s.missile != Missile::Arrow || s.element != Element::None {
                shines.0.push(Lamp { at: spot, color: hot, power: 0.35, reach: 5.5 });
                for _ in 0..ticks(now, dt, 60.0) {
                    bits.push_air(Bit { at: spot, pace: Vec3::ZERO, life: 0.28, size: 0.07, color: hot, ..Bit::default() });
                }
            }
        } else {
            let baked = cast.baked.entry(format!("{:?}{:?}", s.missile, s.element)).or_insert_with(|| {
                let tip = match s.element {
                    Element::Fire => P::Glow,
                    Element::Frost => P::Blue,
                    Element::Light | Element::Toll => P::Spark,
                    Element::Blood => P::Red,
                    Element::None => P::Iron,
                };
                let m = if s.missile == Missile::Spark || s.missile == Missile::Wisp && !s.theirs { BlockModel::new().shard(tip, [0.0; 3], [0.10, 0.10, 0.20]).shard(P::White, [0.0; 3], [0.05, 0.05, 0.13]) } else { models::shot(s.missile) };
                art.bake(&m, &mut meshes)
            });
            let e = commands.spawn(Transform::from_translation(spot).looking_to(v3(s.way, s.rise), Vec3::Y)).id();
            art.spawn(&mut commands, e, baked);
            cast.shots.insert(s.id, e);
        }
    }

    // What lies there.
    cast.drops.retain(|id, e| {
        let here = game.drops.iter().any(|d| d.id == *id);
        if !here {
            commands.entity(*e).despawn();
        }
        here
    });
    for d in &game.drops {
        let hop = if d.age < 0.4 { (d.age / 0.4 * PI).sin() * 0.7 } else { 0.0 };
        let rare = rarity(&d.loot);
        if let Some(r) = rare {
            let c = RARE[usize::from(r.min(4))];
            let tall = 1.3 + f32::from(r) * 0.5;
            bits.beam(v3(d.at, 0.0), tall, c, 0.10 + 0.05 * f32::from(r));
            if r >= 2 {
                shines.0.push(Lamp { at: v3(d.at, 0.7), color: c, power: 0.3, reach: 4.0 });
            }
        }
        if let Some(e) = cast.drops.get(&d.id) {
            if let Ok(mut t) = at.get_mut(*e) {
                t.translation = v3(d.at, 0.42 + hop + (now * 2.0 + d.id as f32).sin() * 0.05);
                t.rotate_y(dt * 1.6);
            }
        } else {
            let (key, model) = looks(&d.loot);
            let rim = cast.rims.entry(key.clone()).or_insert_with(|| model.rim(RIM, &mut meshes)).clone();
            let baked = cast.baked.entry(key).or_insert_with(|| model.bake(&mut meshes));
            let e = commands.spawn(Transform::from_translation(v3(d.at, 0.4))).id();
            skin.spawn(&mut commands, e, baked, &art);
            if let Some(rim) = rim {
                skin.1.spawn(&mut commands, e, &rim, rare.map_or(Rim::Gold, Rim::Rare));
            }
            cast.drops.insert(d.id, e);
        }
    }

    // What somebody has put down.
    let lies = |n: usize| game.floor.props.iter().find(|p| matches!(p.prop, crate::sim::map::Prop::Left(k) if usize::from(k) == n) && !p.used);
    let door = game.floor.props.iter().find(|p| p.prop == crate::sim::map::Prop::Portal);
    cast.left.retain(|(on, n), e| {
        let here = *on == floor && if *n == DOOR { door.is_some() } else { lies(*n).is_some() };
        if !here {
            commands.entity(*e).despawn();
        }
        here
    });
    for (n, left) in game.floor.left.iter().enumerate() {
        let Some(p) = lies(n) else { continue };
        let loot = match left {
            crate::sim::held::Left::Thing(t) => Loot::Thing(t.what, t.tier, t.traits.clone(), t.named, t.plus),
            crate::sim::held::Left::Use(u) => Loot::Use(*u),
        };
        bits.beam(v3(p.at, 0.0), 0.8, [0.80, 0.74, 0.60], 0.07);
        if !cast.left.contains_key(&(floor, n)) {
            let (key, model) = looks(&loot);
            let rim = cast.rims.entry(key.clone()).or_insert_with(|| model.rim(RIM, &mut meshes)).clone();
            let baked = cast.baked.entry(key).or_insert_with(|| model.bake(&mut meshes));
            // It lies there: nothing about it floats.
            let e = commands.spawn(Transform::from_translation(v3(p.at, if matches!(loot, Loot::Thing(What::Arm(_), ..)) { 0.06 } else { 0.24 })).with_rotation(Quat::from_rotation_y(p.yaw + n as f32) * Quat::from_rotation_z(if matches!(loot, Loot::Thing(What::Arm(_), ..)) { 1.4 } else { 0.0 }))).id();
            skin.spawn(&mut commands, e, baked, &art);
            if let Some(rim) = rim {
                skin.1.spawn(&mut commands, e, &rim, rarity(&loot).map_or(Rim::Gold, Rim::Rare));
            }
            cast.left.insert((floor, n), e);
        }
    }

    if let Some(p) = door {
        // A door with nothing round it, and light from the other side.
        let swell = 0.85 + (now * 2.1).sin() * 0.10 + (now * 5.3).sin() * 0.05;
        shines.0.push(Lamp { at: v3(p.at + crate::sim::map::ahead(p.yaw) * 0.5, 1.3), color: [0.45, 0.65, 1.0], power: 0.8 * swell, reach: 9.0 });
        bits.ring(v3(p.at, 0.04), 0.95, 0.07, [0.45, 0.65, 1.0], 0.5 * swell);
        let side = crate::sim::map::ahead(p.yaw).perp();
        let r = |k: f32| ((now * k).sin() * 43.7).fract();
        bits.push(Bit { at: v3(p.at + side * r(31.0) * 0.6, 1.15 + r(47.0) * 1.05), pace: v3(crate::sim::map::ahead(p.yaw), 0.0) * (0.3 + r(13.0).abs() * 0.5) + Vec3::Y * 0.25, life: 0.9, size: 0.022, color: [0.55, 0.72, 1.0], ..Bit::default() });
        if let Some(e) = cast.left.get(&(floor, DOOR)) {
            if let Ok(mut t) = at.get_mut(*e) {
                // It opens from a line.
                t.scale.x += (1.0 - t.scale.x) * (1.0 - (-4.0 * dt).exp());
            }
        } else {
            let mut m = BlockModel::new();
            // Chalk, gone over more than once.
            for (i, off) in [0.0f32, 0.035, -0.03].into_iter().enumerate() {
                let (w, h) = (0.66 + off, 2.28 + off);
                let t = [0.050, 0.022, 0.018][i];
                m = m.cube(P::White, [-w, h / 2.0, off * 0.4], [t, h, t]).cube(P::White, [w, h / 2.0, -off * 0.4], [t, h, t]).cube(P::White, [0.0, h, 0.0], [w * 2.0 + 0.12, t, t]);
            }
            // Within, the same door again, and again, smaller and farther off.
            m = m.cube(P::Screen, [0.0, 1.13, 0.0], [1.30, 2.24, 0.010]);
            for (i, side) in (1..7).flat_map(|i| [(i, 1.0f32), (i, -1.0)]) {
                let k = 0.74f32.powi(i);
                let (w, h, t) = (0.64 * k, 2.20 * k, 0.020 * k + 0.004);
                let (low, z, ink) = (0.95 * (1.0 - k), side * (0.006 + i as f32 * 0.002), if i < 3 { P::Blue } else { P::White });
                m = m.cube(ink, [-w, low + h / 2.0, z], [t, h, 0.004]).cube(ink, [w, low + h / 2.0, z], [t, h, 0.004]).cube(ink, [0.0, low + h, z], [w * 2.0 + t, t, 0.004]);
            }
            m = m.cube(P::Spark, [0.0, 1.14, 0.0], [0.09, 0.26, 0.05]);
            let baked = cast.baked.entry("portal".into()).or_insert_with(|| art.bake(&m, &mut meshes));
            let e = commands.spawn(Transform::from_translation(v3(p.at, 0.0)).with_rotation(Quat::from_rotation_y(p.yaw)).with_scale(Vec3::new(0.05, 1.0, 1.0))).id();
            art.spawn(&mut commands, e, baked);
            cast.left.insert((floor, DOOR), e);
        }
    }

    match (&game.friend, cast.friend) {
        (Some(f), Some(e)) => {
            let spot = v3(f.at, 1.7 + (now * 3.0).sin() * 0.15);
            if let Ok(mut t) = at.get_mut(e) {
                let way = spot - t.translation;
                if way.length() > 0.02 {
                    t.rotation = Quat::from_rotation_y(f32::atan2(-way.x, -way.z));
                }
                t.translation = spot;
                t.scale = Vec3::new(0.6 + (now * 20.0).sin() * 0.25, 0.6, 0.6);
            }
            shines.0.push(Lamp { at: spot, color: [1.0, 0.95, 0.7], power: 0.5, reach: 8.0 });
        }
        (Some(f), None) => {
            let m = BlockModel::new().shard(P::Spark, [0.0; 3], [0.10, 0.10, 0.24]).cube(P::White, [-0.32, 0.05, 0.0], [0.5, 0.02, 0.32]).cube(P::White, [0.32, 0.05, 0.0], [0.5, 0.02, 0.32]);
            let e = commands.spawn(Transform::from_translation(v3(f.at, 1.7))).id();
            art.spawn(&mut commands, e, &art.bake(&m, &mut meshes));
            cast.friend = Some(e);
        }
        (None, Some(e)) => {
            commands.entity(e).despawn();
            cast.friend = None;
        }
        _ => {}
    }

    for p in &game.perils {
        if let Some(e) = lords::entrance(p.kind) {
            peril(&mut bits, &mut shines, p, e, eye.at);
        }
    }
    super::hall::lit(&mut bits, &mut shines, game, now, dt, eye.at);
    // What has to be found stands in a light of its own, to be seen from the door.
    for p in game.floor.props.iter().filter(|p| !p.used && p.at.distance(hero) < FOUND_FROM) {
        match p.prop {
            crate::sim::map::Prop::Key => bits.beam(v3(p.at, 0.0), 2.4, [1.0, 0.66, 0.20], 0.12),
            crate::sim::map::Prop::Quest(_) => bits.beam(v3(p.at, 0.0), 3.0, [0.36, 1.0, 0.46], 0.14),
            _ => {}
        }
    }

    // A place somebody has marked can be seen from afar, in their own colour.
    for flag in &game.flags {
        let c = super::screen::SEATS[usize::from(flag.by) % 4];
        let c = [c[0], c[1], c[2]].map(|v| (f32::from(v) / 255.0).powf(2.2) * 1.4);
        bits.beam(v3(flag.at, 0.0), 3.4, c, 0.10);
        bits.ring(v3(flag.at, 0.06), 0.55 + 0.08 * (now * 3.0).sin(), 0.05, c, 0.8);
    }

    // Places that burn, or worse.
    for (i, f) in game.fields.iter().enumerate() {
        let c = rgb(f.element);
        let k = f.left.min(1.0);
        bits.disc(v3(f.at, 0.05), f.radius, c, 0.16 * k);
        bits.ring(v3(f.at, 0.06), f.radius, 0.10, c, 0.6 * k);
        shines.0.push(Lamp { at: v3(f.at, 0.9), color: c, power: 0.7 * k, reach: f.radius * 2.6 + 2.0 });
        let n = (now * 60.0) as i32;
        for j in 0..ticks(now, dt, 120.0) as i32 {
            let (a, r) = (hash3(n, i as i32, j) * TAU, hash3(n, i as i32, j + 7).sqrt() * f.radius);
            let spot = v3(f.at + Vec2::from_angle(a) * r, 0.1);
            if f.element == Element::Fire {
                bits.ember(spot);
            } else {
                bits.push_air(Bit { at: spot, pace: Vec3::Y * 0.8, life: 0.9, size: 0.06, color: c, fall: -0.3, ..Bit::default() });
            }
        }
    }
}

/// How much larger a guardian is with each change.
const GROWS: f32 = 0.09;
/// Metres off the floor from which one that has leapt is out of the light.
const UP_THERE: f32 = 13.0;

/// A place a guardian is about to strike, in its own light: how large it is, how long there is
/// left, and what comes down on it.
fn peril(bits: &mut Bits, shines: &mut Shines, p: &Peril, e: &Entrance, eye: Vec3) {
    const FLOOR: f32 = 0.07;
    /// How high the light stands that comes down on a mark.
    const COLUMN: f32 = 11.0;
    /// How wide a mark is to have all of its light, in metres.
    const FULL: f32 = 2.1;
    let c = e.light;
    let hot = c.map(|c| 0.45 + c * 0.55);
    let at = v3(p.at, FLOOR);
    // Where there are many of them, each is less.
    let large = if let Mark::Circle { radius, .. } = p.shape { (radius / FULL).min(1.0) } else { 1.0 };
    match p.shape {
        Mark::Circle { radius, wait } if p.t < wait => {
            let k = (p.t / wait).clamp(0.0, 1.0);
            // The edge is there at once; what fills it says when.
            bits.ring(at, radius, 0.09 + 0.05 * k, hot, 0.95);
            bits.disc(at, radius, c, 0.10 + 0.16 * k);
            bits.disc(at + Vec3::Y * 0.01, radius * k, c, 0.28 + 0.25 * k);
            let turn = p.t * 1.6;
            for i in 0..6 {
                let a = turn + i as f32 * TAU / 6.0;
                let spot = |a: f32, r: f32, ink: f32| (at + Vec3::Y * 0.02 + v3(Vec2::from_angle(a) * r, 0.0), [hot[0], hot[1], hot[2], ink]);
                bits.quad([spot(a - 0.10, radius * 0.93, 0.8), spot(a + 0.10, radius * 0.93, 0.8), spot(a, radius * 0.66, 0.0), spot(a, radius * 0.66, 0.0)]);
            }
            // It stands up from its edge, for whoever is in it and looking ahead.
            let within = v3(p.at, eye.y).distance(eye) < radius + 0.4;
            let (tall, ink, a) = if within { (1.0 + 0.5 * k, hot, 0.55 + 0.4 * k) } else { (0.25 + 0.45 * k, c, (0.25 + 0.35 * k) * large) };
            bits.wall(at, radius, tall, ink, a);
            // A thread of it is there already.
            bits.column(at, COLUMN, 0.03 + 0.10 * k * k, c, (0.25 + 0.4 * k) * large * large, eye);
        }
        Mark::Circle { radius, wait } => {
            let left = (1.0 - (p.t - wait) / feat::LINGERS).clamp(0.0, 1.0) * (0.3 + 0.7 * bits.bright) * large;
            bits.column(at, COLUMN, radius * (0.35 + 0.65 * left), c, 0.75 * left * left, eye);
            bits.column(at, COLUMN, radius * 0.45 * left, hot, 0.9 * left, eye);
            bits.disc(at, radius, hot, 0.8 * left);
            shines.0.push(Lamp { at: at + Vec3::Y * 1.4, color: c, power: 1.6 * left, reach: radius * 3.0 + 2.0 });
        }
        Mark::Slice { way, half, reach, wait } => {
            let coming = p.t < wait;
            let k = (p.t / wait).clamp(0.0, 1.0);
            let left = (1.0 - (p.t - wait) / feat::LINGERS).clamp(0.0, 1.0);
            const PARTS: i32 = 6;
            let spot = |i: i32, r: f32, up: f32, c: [f32; 3], a: f32| (at + v3(Vec2::from_angle(way - half + 2.0 * half * i as f32 / PARTS as f32) * r, up), [c[0], c[1], c[2], a]);
            // What fills it goes out from its point, and says when.
            let (a, full) = if coming { (0.10 + 0.12 * k, reach * k) } else { (0.75 * left * left * (0.35 + 0.65 * bits.bright), reach) };
            for i in 0..PARTS {
                bits.quad([spot(i, 0.4, 0.0, c, a), spot(i + 1, 0.4, 0.0, c, a), spot(i + 1, reach, 0.0, c, a), spot(i, reach, 0.0, c, a)]);
                if coming {
                    bits.quad([spot(i, 0.4, 0.01, c, 0.10), spot(i + 1, 0.4, 0.01, c, 0.10), spot(i + 1, full, 0.01, hot, 0.30 + 0.25 * k), spot(i, full, 0.01, hot, 0.30 + 0.25 * k)]);
                } else {
                    // Everything over it stands up in light.
                    for r in [reach * 0.35, reach * 0.65, reach * 0.95] {
                        bits.quad([spot(i, r, 0.0, hot, 0.55 * left), spot(i + 1, r, 0.0, hot, 0.55 * left), spot(i + 1, r, 5.0 * left, c, 0.0), spot(i, r, 5.0 * left, c, 0.0)]);
                    }
                }
            }
            // Its edges stand up a little: one sees where it stops from inside it.
            for i in [0, PARTS] {
                let (tall, a) = if coming { (0.35 + 0.5 * k, 0.5 + 0.4 * k) } else { (1.5 * left, 0.8 * left) };
                bits.quad([spot(i, 0.6, 0.0, hot, a), spot(i, reach, 0.0, hot, a), spot(i, reach, tall, c, 0.0), spot(i, 0.6, tall, c, 0.0)]);
            }
            if !coming {
                let mid = p.at + Vec2::from_angle(way) * reach * 0.5;
                shines.0.push(Lamp { at: v3(mid, 1.6), color: c, power: 1.5 * left, reach: 11.0 });
            }
        }
        Mark::Beam { reach, lasts, .. } => {
            let on = p.t - feat::BEAM_WAITS;
            let k = if on < 0.0 { 0.22 * smooth(p.t / 0.4) } else { smooth(on / 0.12) * (1.0 - smooth((on - lasts + 0.2) / 0.2)) };
            let ray = Vec2::from_angle(p.beam_at(p.t));
            let side = ray.perp();
            let spot = |r: f32, x: f32, up: f32, c: [f32; 3], a: f32| (at + v3(ray * r + side * x, up), [c[0], c[1], c[2], a]);
            // A wall of it, brightest at the floor; and where it runs along the floor.
            let (tall, wide) = (if on < 0.0 { 0.9 } else { 2.6 }, if on < 0.0 { 0.06 } else { 0.32 });
            for x in [-wide * 0.5, 0.0, wide * 0.5] {
                bits.quad([spot(0.7, x, 0.0, hot, 0.8 * k), spot(reach, x, 0.0, hot, 0.8 * k), spot(reach, x, tall, c, 0.0), spot(0.7, x, tall, c, 0.12 * k)]);
            }
            bits.quad([spot(0.7, -wide, 0.01, hot, 0.95 * k), spot(0.7, wide, 0.01, hot, 0.95 * k), spot(reach, wide, 0.01, hot, 0.95 * k), spot(reach, -wide, 0.01, hot, 0.95 * k)]);
            bits.quad([spot(0.7, -wide * 4.0, 0.0, c, 0.0), spot(0.7, 0.0, 0.0, c, 0.4 * k), spot(reach, 0.0, 0.0, c, 0.4 * k), spot(reach, -wide * 4.0, 0.0, c, 0.0)]);
            bits.quad([spot(0.7, wide * 4.0, 0.0, c, 0.0), spot(0.7, 0.0, 0.0, c, 0.4 * k), spot(reach, 0.0, 0.0, c, 0.4 * k), spot(reach, wide * 4.0, 0.0, c, 0.0)]);
            if on > 0.0 {
                for r in [3.0, 8.0, 13.0] {
                    shines.0.push(Lamp { at: v3(p.at + ray * r, 1.0), color: c, power: 0.9 * k, reach: 6.5 });
                }
            }
        }
        Mark::Ring { reach } => {
            let front = p.front();
            if front >= reach {
                return;
            }
            let k = 1.0 - (front / reach).powi(3);
            bits.ring(at, front, 0.40, hot, 0.95 * k);
            bits.ring(at, (front - 0.40).max(0.0), 1.1, c, 0.30 * k);
            bits.wall(at, front, 0.95, c, 0.75 * k);
            for i in 0..4 {
                let spot = p.at + Vec2::from_angle(i as f32 * TAU / 4.0 + 0.6) * front;
                shines.0.push(Lamp { at: v3(spot, 0.6), color: c, power: 0.55 * k, reach: 5.5 });
            }
        }
    }
}

/// Metres from which one that is still waiting has anything in the air about it.
const AURA_SEEN: f32 = 26.0;

/// How much of what a guardian is there is to see in the air round it: 0 to about 2.
fn swell(foe: &Foe) -> f32 {
    match foe.state {
        State::Idle => 0.35,
        State::Show { act: Act::Entrance, t, long } => {
            let shout = long - lords::SHOUT;
            0.35 + 1.3 * smooth((t / shout - 0.15) / 0.8) + if t > shout { 0.6 } else { 0.0 }
        }
        State::Show { act: Act::Turn, t, .. } => 0.8 + 1.4 * smooth(t / lords::TURN_BREAKS),
        State::Feat { .. } => 1.7,
        State::Show { act: Act::Taunt, .. } => 1.2,
        State::Dead { t } if t < lords::BURST => 0.5 + 1.8 * smooth((t - 0.8) / 1.6),
        State::Dead { .. } => 0.0,
        _ => 0.55 + 0.35 * foe.part as f32,
    }
}

fn aura(bits: &mut Bits, shines: &mut Shines, foe: &Foe, e: &Entrance, at: Vec2, air: &super::hall::Moment) {
    let (now, dt) = (air.now, air.dt);
    let k = if foe.airborne() { 0.0 } else { swell(foe) };
    if k <= 0.0 {
        return;
    }
    let (tall, wide) = (foe.tall(), foe.wide().clamp(0.6, 2.2));
    let flick = 1.0 + 0.08 * (now * 13.0).sin() + 0.05 * (now * 31.0).sin();
    shines.0.push(Lamp { at: v3(at, tall * 0.6), color: e.light, power: 0.75 * k * flick, reach: 6.0 + 5.0 * k });
    super::hall::burns(bits, foe, e, at, k, air);
    let showing = matches!(foe.state, State::Show { .. } | State::Dead { .. } | State::Feat { .. });
    if showing {
        // Something is written round its feet, and turns.
        let r = wide + 0.7 + 0.5 * k;
        bits.ring(v3(at, 0.05), r, 0.05, e.light, 0.32 * k);
        bits.ring(v3(at, 0.05), r * 0.82, 0.025, e.light, 0.26 * k);
        for i in 0..9 {
            let (a, b) = (now * 0.5 + i as f32 * TAU / 9.0, now * 0.5 + (i as f32 + 0.45) * TAU / 9.0);
            let ink = [e.light[0], e.light[1], e.light[2], 0.30 * k];
            let p = |a: f32, r: f32| (v3(at + Vec2::from_angle(a) * r, 0.055), ink);
            bits.quad([p(a, r * 0.84), p(b, r * 0.84), p(b, r * 0.96), p(a, r * 0.96)]);
        }
    }
    if let State::Dead { t } = foe.state {
        // Light gets out where it can.
        for i in 0..((t - 0.8).max(0.0) * 5.0) as i32 {
            let a = hash3(i, foe.id as i32, 11) * TAU + now * 0.25;
            let from = v3(at, tall * (0.45 + hash3(i, 3, 12) * 0.4) + 0.5);
            let way = Vec3::new(a.cos(), hash3(i, 5, 13) * 1.4 - 0.2, a.sin()) * (2.0 + 3.0 * hash3(i, 7, 14));
            let side = way.cross(Vec3::Y).normalize_or_zero() * 0.30;
            let (hot, cold) = ([e.light[0], e.light[1], e.light[2], 0.45], [e.light[0], e.light[1], e.light[2], 0.0]);
            bits.quad([(from, hot), (from, hot), (from + way + side, cold), (from + way - side, cold)]);
        }
    }
    bits.owed += dt * 26.0 * k;
    while bits.owed > 1.0 {
        bits.owed -= 1.0;
        let (turn, out, up) = (bits.rng.range(0.0, TAU), bits.rng.range(0.4, 1.0), bits.rng.range(0.0, 1.0));
        let round = Vec2::from_angle(turn);
        let from = at + round * (wide + 1.1 * k) * out;
        let c = e.light.map(|c| c * bits.rng.range(0.45, 1.0));
        let bit = match e.air {
            Air::Embers => Bit { at: v3(from, up * 0.4), pace: Vec3::new(0.0, 1.0 + up * 1.8, 0.0) + v3(-round * 0.5, 0.0), life: 1.3, size: 0.05, color: c, fall: -0.5, ..Bit::default() },
            Air::Motes => Bit { at: v3(from, up * tall), pace: v3(round.perp() * 0.35, 0.35), life: 1.8, size: 0.035, color: c, fall: -0.1, ..Bit::default() },
            Air::Snow => Bit { at: v3(from, 0.4 + up * tall), pace: v3(round.perp() * 1.4, -0.25), life: 1.5, size: 0.035, color: c, fall: 0.15, ..Bit::default() },
            // Up out of the floor, and only then remembering which way water goes.
            Air::Drops => Bit { at: v3(from, 0.05), pace: Vec3::Y * (1.2 + up * 2.6), life: 1.3, size: 0.040, color: c, fall: 2.4, ..Bit::default() },
            Air::Chaff => Bit { at: v3(from, up * tall), pace: v3(round.perp() * 2.6 - round * 0.6, 0.3), life: 1.1, size: 0.035, color: c, fall: 0.1, ..Bit::default() },
            Air::Dark => Bit { at: v3(from, up * tall * 0.9), pace: v3(-round * 0.7, 0.45), life: 1.2, size: 0.13, color: [0.010, 0.008, 0.018], fall: -0.3, ..Bit::default() },
        };
        bits.push(bit);
    }
}

fn rarity(loot: &Loot) -> Option<u8> {
    match loot {
        Loot::Gold(_) | Loot::Use(_) => None,
        Loot::Book(_) => Some(2),
        Loot::Thing(_, _, traits, named, _) => Some(if named.is_some() { 4 } else { traits.len().min(3) as u8 }),
    }
}

fn looks(loot: &Loot) -> (String, Shape) {
    let mut s = Shape::default();
    let mut c = Clay::new(0.008, 0.002);
    let key = match loot {
        Loot::Gold(_) => {
            // Coins, thumbed smooth.
            for i in 0..9 {
                let a = i as f32 * 2.4;
                let p = v(a.cos() * 0.07 * (i as f32 / 4.0).min(1.5), -0.27 + (i % 3) as f32 * 0.016, a.sin() * 0.07 * (i as f32 / 4.0).min(1.5));
                s.tube(&[(p, 0.045), (p + v(0.004, 0.012, 0.003), 0.045)], 8, Stain(0x9a_70_26, 0.30));
            }
            "gold".to_string()
        }
        Loot::Use(u) => {
            use crate::data::gear::Use;
            let ink = match u {
                Use::Tonic => 0x6e_16_14,
                Use::Cordial => 0x24_48_62,
                Use::Oil | Use::Firepot => 0x7a_48_14,
                Use::Bread => 0x6e_50_2e,
                Use::Bellcord => 0x5a_1a_1a,
                Use::Saltbag => 0x86_82_78,
                Use::Whistle => 0x56_58_5e,
                Use::Portal => 0x74_66_44,
            };
            c.lathe(v(0.0, -0.12, 0.0), &[(0.0, 0.060), (0.04, 0.085), (0.13, 0.078), (0.17, 0.030), (0.22, 0.028)], 1.0, Stain(ink, 0.25)).lathe(v(0.0, 0.10, 0.0), &[(0.0, 0.022), (0.045, 0.026)], 1.0, steel::HAFT);
            c.fire(0.0105, &mut s);
            s.tube(&[(v(-0.03, 0.055, 0.0), 0.034), (v(0.03, 0.055, 0.0), 0.034)], 6, steel::ROPE);
            format!("{u:?}")
        }
        Loot::Book(_) => {
            c.slab(Vec3::ZERO, v(0.15, 0.20, 0.045), 0.012, Quat::IDENTITY, Stain(0x30_1c_2c, 0.44)).slab(v(0.16, 0.0, 0.0), v(0.05, 0.18, 0.030), 0.004, Quat::IDENTITY, Stain(0x6e_64_50, 0.4));
            c.fire(0.0125, &mut s);
            s.chain(v(-0.15, 0.10, -0.05), v(0.17, 0.10, -0.05), 0.0, steel::IRON).chain(v(-0.15, -0.10, -0.05), v(0.17, -0.10, -0.05), 0.0, steel::IRON);
            s.ember(v(0.0, 0.0, -0.055), 0.016, 0x9a_60_c0);
            "book".into()
        }
        Loot::Thing(What::Arm(w), tier, traits, named, _) => {
            let does = crate::data::gear::Thing { id: 0, what: What::Arm(*w), tier: *tier, traits: traits.clone(), named: *named, plus: 0, kept: false, fresh: false }.element();
            s = steel::weapon(*w);
            super::garb::touched(&mut s, does);
            s = s.moved(Transform::from_scale(Vec3::splat(0.8)));
            format!("{w:?}{does:?}")
        }
        Loot::Thing(What::Held(h), ..) => {
            s = steel::held(*h);
            format!("{h:?}")
        }
        Loot::Thing(What::Worn(slot), ..) => {
            if *slot as usize == 0 {
                s = steel::shield();
            } else {
                // Folded, and tied with string.
                let ink = [0x2c_1d_15, 0x22_22_2e, 0x3a_3a_42, 0x2c_1d_15, 0x34_28_1e][*slot as usize % 5];
                c.slab(Vec3::ZERO, v(0.17, 0.055, 0.12), 0.04, Quat::IDENTITY, Stain(ink, 0.4)).slab(v(0.01, 0.07, 0.0), v(0.15, 0.035, 0.105), 0.03, Quat::from_rotation_y(0.2), Stain(ink, 0.5));
                c.fire(0.014, &mut s);
                s.tube(&[(v(-0.02, 0.10, -0.125), 0.009), (v(-0.02, 0.112, 0.125), 0.009)], 4, steel::ROPE);
            }
            format!("{slot:?}")
        }
        Loot::Thing(what @ What::Piece(suit, slot), tier, traits, named, _) => {
            let quality = crate::data::gear::Thing { id: 0, what: *what, tier: *tier, traits: traits.clone(), named: *named, plus: 0, kept: false, fresh: false }.quality();
            s = super::armour::lying(*suit, *slot, quality);
            format!("{suit:?}{slot:?}{quality:?}")
        }
        Loot::Thing(What::Charm(_), ..) => {
            let ring: Vec<_> = (0..=10).map(|i| { let a = i as f32 / 10.0 * TAU; (v(a.cos() * 0.085, a.sin() * 0.085, 0.0), 0.015) }).collect();
            s.tube(&ring, 5, steel::BRONZE);
            s.tube(&[(v(0.0, 0.05, 0.0), 0.012), (v(0.0, -0.02, 0.0), 0.030), (v(0.0, -0.05, 0.0), 0.006)], 6, steel::BONE);
            s.chain(v(0.0, 0.09, 0.0), v(0.0, 0.28, 0.0), 0.0, steel::IRON);
            "charm".into()
        }
    };
    (key, s)
}

// ---- bits --------------------------------------------------------------------------------

/// Bits in the air at once, at most.
const MOST_BITS: usize = 900;

/// How many times something that happens so many times a second fell in this frame.
pub fn ticks(now: f32, dt: f32, a_second: f32) -> u32 {
    ((now * a_second).floor() - ((now - dt) * a_second).floor()).clamp(0.0, 20.0) as u32
}

#[derive(Clone, Copy)]
pub struct Bit {
    pub at: Vec3,
    pub pace: Vec3,
    pub age: f32,
    pub life: f32,
    pub size: f32,
    pub color: [f32; 3],
    /// Metres a second, each second: down.
    pub fall: f32,
    pub grow: f32,
    /// Leaves a mark where it comes down.
    pub wet: bool,
}

impl Default for Bit {
    fn default() -> Self {
        Self { at: Vec3::ZERO, pace: Vec3::ZERO, age: 0.0, life: 1.0, size: 0.05, color: [1.0; 3], fall: 0.0, grow: 0.0, wet: false }
    }
}

struct Wave {
    at: Vec3,
    radius: f32,
    color: [f32; 3],
    age: f32,
}

type Corner = (Vec3, [f32; 4]);

/// Where a blow landed, for a blink.
struct Star {
    at: Vec3,
    along: Vec3,
    size: f32,
    color: [f32; 3],
    age: f32,
}

/// Everything small and brief, drawn as two meshes made again each frame: one of solid
/// bits and one of light laid over the world.
#[derive(Resource)]
pub struct Bits {
    stars: Vec<Star>,
    all: Vec<Bit>,
    /// What has been spilt here: where, how wide, its colour. The oldest goes first.
    stains: std::collections::VecDeque<(Vec3, f32, [f32; 3])>,
    waves: Vec<Wave>,
    light: Vec<Corner>,
    /// How bright what comes down may be: less for those who have turned flashes off.
    bright: f32,
    rng: Rng,
    /// Points of a blade's way through the air, as pairs, with their ages.
    pub trail: Vec<(Vec3, Vec3, f32)>,
    pub trail_color: [f32; 3],
    /// What came down hard since somebody last listened.
    pub landed: Vec<ends::Landed>,
    /// How much of the dust in the air is still to be made, and of what hangs about a guardian.
    dust: f32,
    owed: f32,
}

impl Default for Bits {
    fn default() -> Self {
        Self { all: Vec::new(), stains: std::collections::VecDeque::new(), waves: Vec::new(), stars: Vec::new(), light: Vec::new(), bright: 1.0, rng: Rng::new(7), trail: Vec::new(), trail_color: [1.0; 3], landed: Vec::new(), dust: 0.0, owed: 0.0 }
    }
}

impl Bits {
    /// What comes off a weapon that does more than cut, wherever a piece of it is.
    pub fn touch(&mut self, what: Element, at: Vec3, small: f32) {
        let r = |b: &mut Self, k: f32| b.rng.range(-k, k);
        let color = rgb(what);
        let bit = match what {
            Element::None => return,
            Element::Fire => Bit { at, pace: Vec3::new(r(self, 0.12), 0.50 + r(self, 0.2), r(self, 0.12)), life: 0.45, size: 0.045 * small, color: [1.0, 0.45 + r(self, 0.2), 0.10], fall: -0.6, ..Bit::default() },
            Element::Frost => Bit { at, pace: Vec3::new(r(self, 0.10), -0.22, r(self, 0.10)), life: 0.90, size: 0.050 * small, color: [0.35, 0.62, 0.80], fall: 0.05, grow: 0.04 * small, ..Bit::default() },
            Element::Blood => Bit { at, pace: Vec3::new(r(self, 0.05), -0.2, r(self, 0.05)), life: 0.60, size: 0.026 * small, color: [0.62, 0.02, 0.03], fall: 3.0, ..Bit::default() },
            Element::Toll => Bit { at, pace: Vec3::new(r(self, 0.25), r(self, 0.25), r(self, 0.25)), life: 0.35, size: 0.026 * small, color, ..Bit::default() },
            Element::Light => Bit { at, pace: Vec3::new(r(self, 0.15), 0.12, r(self, 0.15)), life: 0.8, size: 0.028 * small, color, fall: -0.1, ..Bit::default() },
        };
        self.push(bit);
    }

    pub fn push(&mut self, bit: Bit) {
        if self.all.len() < MOST_BITS {
            self.all.push(bit);
        }
    }
    /// One that only hangs about: there is always room left for what a blow throws off.
    pub fn push_air(&mut self, bit: Bit) {
        if self.all.len() < MOST_BITS - 300 {
            self.all.push(bit);
        }
    }
    fn way(&mut self) -> Vec3 {
        Vec3::new(self.rng.range(-1.0, 1.0), self.rng.range(-1.0, 1.0), self.rng.range(-1.0, 1.0)).normalize_or(Vec3::Y)
    }
    pub fn ember(&mut self, at: Vec3) {
        let k = self.rng.range(0.0, 1.0);
        let pace = Vec3::new(self.rng.range(-0.4, 0.4), self.rng.range(0.8, 2.2), self.rng.range(-0.4, 0.4));
        self.push(Bit { at, pace, life: 0.35 + k * 0.5, size: 0.05 + k * 0.08, color: [1.0, 0.35 + k * 0.4, 0.08], fall: -1.2, ..Bit::default() });
    }
    pub fn puff(&mut self, at: Vec3, color: [f32; 3], many: u32) {
        for _ in 0..many {
            let way = self.way();
            let life = self.rng.range(0.3, 0.8);
            self.push(Bit { at: at + way * 0.3, pace: way * 1.6, life, size: 0.12, color, fall: -0.4, grow: 0.1, ..Bit::default() });
        }
    }
    /// Dust thrown out along the floor by something heavy, as wide as `wide` and coming down at `hard`
    /// metres a second.
    pub fn dust_ring(&mut self, at: Vec3, hard: f32, wide: f32) {
        let many = (hard * 4.0).min(18.0) as u32;
        for i in 0..many {
            let way = v3(Vec2::from_angle((i as f32 + self.rng.range(0.0, 1.0)) / many as f32 * TAU), 0.0);
            let k = self.rng.range(0.6, 1.3);
            self.push(Bit { at: at.with_y(at.y.max(0.05) * 0.5) + way * wide * 0.6, pace: (way * 0.55 + Vec3::Y * 0.22) * k * hard.min(5.0) * 0.6, life: 0.55 * k, size: 0.05 * k, color: [0.13, 0.12, 0.115], fall: 0.5, grow: 0.16, ..Bit::default() });
        }
    }
    /// What an edge that is burning away gives off: a little of it each frame.
    pub fn cinder(&mut self, at: Vec3, color: [f32; 3], dark: bool, now: f32, n: usize) {
        if hash3((now * 60.0) as i32, n as i32, 17) > 0.45 {
            return;
        }
        let way = self.way();
        let k = self.rng.range(0.0, 1.0);
        let hot = k > 0.35 || dark;
        let color = if hot { color.map(|c| c * (0.6 + k * 0.6)) } else { [0.05, 0.045, 0.045] };
        self.push(Bit { at: at + way * 0.09, pace: way * 0.35 + Vec3::Y * (0.5 + k * 1.3), life: 0.5 + k * 0.8, size: if hot { 0.018 + k * 0.030 } else { 0.05 }, color, fall: -0.5, ..Bit::default() });
    }
    /// What comes out of them, along the cut.
    fn spill(&mut self, at: Vec3, along: Vec3, stuff: Stuff, many: u32, blood: bool) {
        for i in 0..many {
            let way = self.way();
            let pace = (along * self.rng.range(0.4, 1.5) + way * 0.55 + Vec3::Y * 0.35) * self.rng.range(1.2, 4.6);
            let (color, wet, size, life, fall) = match stuff {
                Stuff::Flesh if blood => ([self.rng.range(0.40, 0.62), 0.03, 0.04], true, self.rng.range(0.012, 0.045), 1.6, 9.5),
                Stuff::Metal => ([1.0, self.rng.range(0.55, 0.9), 0.30], false, self.rng.range(0.012, 0.030), self.rng.range(0.15, 0.5), 7.0),
                Stuff::Bone => ([0.50, 0.46, 0.38], false, self.rng.range(0.02, 0.07), self.rng.range(0.5, 1.3), 9.5),
                Stuff::Stone => ([0.26, 0.25, 0.25], false, self.rng.range(0.03, 0.09), self.rng.range(0.4, 1.1), 9.5),
                Stuff::Straw => ([0.42, 0.33, 0.14], false, self.rng.range(0.015, 0.05), self.rng.range(0.6, 1.4), 2.2),
                Stuff::Nothing => ([0.02, 0.02, 0.03], false, self.rng.range(0.06, 0.18), self.rng.range(0.3, 0.8), -0.6),
                _ => ([0.10, 0.09, 0.09], i % 3 == 0 && blood, self.rng.range(0.02, 0.07), self.rng.range(0.5, 1.2), 3.0),
            };
            let quick = if stuff == Stuff::Metal { 1.7 } else { 1.0 };
            self.push(Bit { at: at + way * 0.10, pace: pace * quick, life, size, color, fall, wet, ..Bit::default() });
        }
    }
    fn chips(&mut self, at: Vec3, from: Vec2, element: Element, many: u8) {
        for i in 0..many {
            let way = self.way();
            let pace = (way + v3(from, 0.0) * 0.8 + Vec3::Y * 0.5) * self.rng.range(1.5, 5.0);
            let c = rgb(element);
            let color = if element == Element::None && i % 3 != 0 { [0.42, 0.38, 0.34] } else { c };
            let life = self.rng.range(0.25, 0.75);
            let size = self.rng.range(0.025, 0.075);
            self.push(Bit { at: at + way * 0.12, pace, life, size, color, fall: if element == Element::Fire { 2.0 } else { 9.0 }, ..Bit::default() });
        }
    }
    pub fn quad(&mut self, p: [Corner; 4]) {
        for i in [0, 1, 2, 0, 2, 3] {
            self.light.push(p[i]);
        }
    }
    pub fn ring(&mut self, at: Vec3, radius: f32, thick: f32, c: [f32; 3], a: f32) {
        let n = 28;
        let ink = [c[0], c[1], c[2], a];
        for i in 0..n {
            let (u, v) = (Vec2::from_angle(i as f32 / n as f32 * TAU), Vec2::from_angle((i + 1) as f32 / n as f32 * TAU));
            let (r0, r1) = ((radius - thick).max(0.0), radius);
            self.quad([(at + v3(u * r0, 0.0), ink), (at + v3(v * r0, 0.0), ink), (at + v3(v * r1, 0.0), ink), (at + v3(u * r1, 0.0), ink)]);
        }
    }
    pub fn disc(&mut self, at: Vec3, radius: f32, c: [f32; 3], a: f32) {
        let n = 20;
        for i in 0..n {
            let (u, v) = (Vec2::from_angle(i as f32 / n as f32 * TAU), Vec2::from_angle((i + 1) as f32 / n as f32 * TAU));
            for p in [Vec2::ZERO, v, u] {
                self.light.push((at + v3(p * radius, 0.0), [c[0], c[1], c[2], a]));
            }
        }
    }
    /// Light standing on the floor, turned to whoever looks: brightest down its middle.
    pub fn column(&mut self, at: Vec3, tall: f32, wide: f32, c: [f32; 3], a: f32, eye: Vec3) {
        let way = Vec3::new(eye.x - at.x, 0.0, eye.z - at.z);
        // From inside there is nothing to be seen of it but white.
        let a = a * ((way.length() - wide * 0.5) / (wide + 0.6)).clamp(0.0, 1.0);
        let side = way.normalize_or(Vec3::Z).cross(Vec3::Y) * wide;
        let ink = |a: f32| [c[0], c[1], c[2], a];
        for m in [-1.0, 1.0] {
            let (low, high) = (at, at + Vec3::Y * tall);
            self.quad([(low, ink(a)), (low + side * m, ink(0.0)), (high + side * m, ink(0.0)), (high, ink(a * 0.25))]);
        }
    }
    /// A low wall of it, all the way round.
    pub fn wall(&mut self, at: Vec3, radius: f32, tall: f32, c: [f32; 3], a: f32) {
        const SIDES: usize = 36;
        let ink = |a: f32| [c[0], c[1], c[2], a];
        for i in 0..SIDES {
            let p = |i: usize| at + v3(Vec2::from_angle(i as f32 / SIDES as f32 * TAU) * radius, 0.0);
            let (u, w, up) = (p(i), p(i + 1), Vec3::Y * tall);
            self.quad([(u, ink(a)), (w, ink(a)), (w + up, ink(0.0)), (u + up, ink(0.0))]);
        }
    }
    fn beam(&mut self, at: Vec3, tall: f32, c: [f32; 3], wide: f32) {
        for turn in [0.0f32, PI / 2.0] {
            let side = Vec3::new(turn.cos(), 0.0, turn.sin()) * wide;
            let (low, high) = ([c[0], c[1], c[2], 0.55], [c[0], c[1], c[2], 0.0]);
            self.quad([(at - side, low), (at + side, low), (at + side + Vec3::Y * tall, high), (at - side + Vec3::Y * tall, high)]);
        }
    }
}

#[derive(Component)]
pub struct BitMesh(bool);

pub fn set_up(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    commands.insert_resource(Sculpting(beings::begin()));
    let made = StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.62, reflectance: 0.28, ..default() };
    // And of those who have ended: burnt, darker and darker, with a little of the fire still in it.
    let burnt = ends::CHARS.map(|(_, k)| materials.add(StandardMaterial { base_color: Color::linear_rgb(k, k, k), emissive: LinearRgba::rgb(0.05, 0.012, 0.0) * (1.0 - k), ..made.clone() }));
    commands.insert_resource(Flesh(materials.add(made), Rims::new(&mut materials), burnt));
    for light in [false, true] {
        let material = materials.add(StandardMaterial { base_color: Color::WHITE, unlit: true, alpha_mode: if light { AlphaMode::Add } else { AlphaMode::Opaque }, cull_mode: None, double_sided: true, ..default() });
        commands.spawn((BitMesh(light), super::lod::AsItIs, Mesh3d(meshes.add(MeshBuilder::default().build())), MeshMaterial3d(material), Transform::IDENTITY, NoFrustumCulling, NotShadowCaster, NotShadowReceiver));
    }
}

#[allow(clippy::too_many_arguments)]
pub fn bits(time: Res<Time>, play: Res<Play>, eye: Res<Eye>, mut bits: ResMut<Bits>, mut shines: ResMut<Shines>, o: Res<super::options::Options>, holders: Query<(&BitMesh, &Mesh3d)>, mut meshes: ResMut<Assets<Mesh>>) {
    let b = &mut *bits;
    let dt = time.delta_secs();
    let (blood, bright) = (o.on(super::options::Set::Blood), if o.on(super::options::Set::Flash) { 1.0 } else { 0.15 });
    b.bright = bright;
    let here = |at: Vec2| play.game.as_ref().and_then(|g| g.foes.iter().filter(|f| f.at.distance_squared(at) < 1.0).min_by(|a, b| a.at.distance_squared(at).total_cmp(&b.at.distance_squared(at)))).map(|f| (stuff(f.kind), f.tall()));
    let cut = eye.turn * eye.slash.extend(-0.5);
    for fx in &play.fx {
        match fx {
            Fx::Sound(Snd::Kill | Snd::LordDie, Some(at)) => if let Some((stuff, tall)) = here(*at) {
                b.spill(v3(*at, tall * 0.6), cut * 1.3, stuff, 34, blood);
                b.spill(v3(*at, tall * 0.4), Vec3::Y * 0.4, stuff, 14, blood);
            },
            Fx::Sound(s @ (Snd::Block | Snd::Perfect), at) => {
                // Where the two of them met.
                let spot = at.map_or(eye.at + eye.turn * Vec3::new(-0.05, -0.12, -0.75), |at| v3(at, 1.3));
                b.spill(spot, eye.turn * Vec3::new(0.0, 0.3, 0.6), Stuff::Metal, if *s == Snd::Perfect { 30 } else { 12 }, false);
                shines.0.push(Lamp { at: spot, color: [1.0, 0.75, 0.4], power: bright * if *s == Snd::Perfect { 1.8 } else { 0.7 }, reach: 5.0 });
            }
            Fx::Chips { at, high, element, many, from } => b.chips(v3(*at, *high), *from, *element, *many),
            Fx::Harm { at, high, great, element, .. } => {
                shines.0.push(Lamp { at: v3(*at, high * 0.7), color: rgb(*element), power: bright * if *great { 1.6 } else { 0.7 }, reach: 5.0 });
                let c = rgb(*element);
                let spot = v3(*at, high * 0.62);
                let to = (eye.at - spot).normalize_or_zero();
                if let Some((stuff, _)) = here(*at) {
                    b.spill(spot, cut, stuff, if *great { 22 } else { 11 }, blood);
                }
                // Bright along the edge of it, for as long as a blink.
                for i in 0..if *great { 14 } else { 6 } {
                    let k = b.rng.range(-1.0, 1.0);
                    let way = b.way();
                    let bit = Bit { at: spot + to * 0.35 + cut * k * 0.45, pace: cut * k.signum() * b.rng.range(3.0, 8.0) + way * 0.5, life: b.rng.range(0.07, 0.17), size: if *great { 0.05 } else { 0.032 } * (1.4 - i as f32 * 0.05), color: [1.0, 0.92, 0.78], ..Bit::default() };
                    b.push(bit);
                }
                // A star where it landed.
                let size = if *great { 0.95 } else { 0.55 };
                // And whatever else it does, all over what it hit.
                let does = play.game.as_ref().filter(|g| at.distance(g.body.at) < 4.5 && *element == Element::None).and_then(|g| g.save.arm()).map_or(*element, crate::data::gear::Thing::element);
                for i in 0..if does == Element::None { 0 } else if *great { 26 } else { 14 } {
                    let a = i as f32 * 2.4;
                    b.touch(does, spot + Vec3::new(a.cos() * 0.28, (a * 1.7).sin() * 0.34, a.sin() * 0.28), 1.3);
                }
                if bright >= 1.0 {
                    b.stars.push(Star { at: spot + to * 0.45, along: cut.normalize_or(Vec3::X), size, color: c, age: 0.0 });
                }
            }
            Fx::Wave { at, radius, element } => b.waves.push(Wave { at: v3(*at, 0.08), radius: *radius, color: rgb(*element), age: 0.0 }),
            Fx::Enter => {
                b.all.clear();
                b.stains.clear();
                b.waves.clear();
                b.trail.clear();
            }
            _ => {}
        }
    }
    // The air of the place: dust in the lamp, ash, snow of salt.
    if let Some(floor) = play.floor() {
        b.dust += dt * if floor.number != 0 && REGIONS[floor.region].layout == Layout::Snow { 95.0 } else { 22.0 };
        while b.dust > 1.0 {
            b.dust -= 1.0;
            let at = eye.at + Vec3::new(b.rng.range(-7.0, 7.0), b.rng.range(-1.6, 2.6), b.rng.range(-7.0, 7.0));
            let (color, fall, size) = if floor.number == 0 { ([0.75, 0.62, 0.35], 0.02, 0.016) } else {
                match REGIONS[floor.region].layout {
                    Layout::Foundry => ([1.0, 0.42, 0.12], -0.25, 0.022),
                    Layout::Naves => ([0.9, 0.92, 1.0], 0.12, 0.022),
                    Layout::Snow => ([0.72, 0.80, 0.92], 0.55, 0.020),
                    Layout::Flesh => ([0.75, 0.22, 0.16], -0.06, 0.020),
                    Layout::Stacks => ([0.80, 0.66, 0.40], 0.02, 0.014),
                    Layout::Fair => ([0.95, 0.45, 0.25], -0.03, 0.020),
                    Layout::Wood => ([0.4, 0.95, 0.7], -0.02, 0.022),
                    Layout::Halls => ([0.25, 0.5, 0.5], 0.3, 0.018),
                    Layout::Islands => ([0.5, 0.5, 0.75], -0.10, 0.03),
                    _ => ([0.42, 0.36, 0.28], 0.03, 0.014),
                }
            };
            let pace = Vec3::new(b.rng.range(-0.2, 0.2), b.rng.range(-0.15, 0.1), b.rng.range(-0.2, 0.2));
            let life = b.rng.range(2.0, 4.5);
            b.push(Bit { at, pace, life, size, color, fall, ..Bit::default() });
        }
    }
    let slow = if play.game.as_ref().is_some_and(|g| g.hitstop > 0.0) { 0.15 } else { 1.0 };
    let dt = dt * slow;
    for bit in &mut b.all {
        bit.age += dt;
        bit.pace.y -= bit.fall * dt;
        bit.at += bit.pace * dt;
        if bit.wet && bit.at.y < 0.02 {
            bit.age = bit.life;
            b.stains.push_back((Vec3::new(bit.at.x, 0.012, bit.at.z), bit.size * 3.4, bit.color.map(|c| c * 0.72)));
        } else if bit.at.y < 0.02 && bit.fall > 1.0 {
            (bit.at.y, bit.pace) = (0.02, bit.pace * 0.4);
            bit.pace.y = bit.pace.y.abs() * 0.4;
        }
    }
    b.all.retain(|bit| bit.age < bit.life);
    while b.stains.len() > 160 {
        b.stains.pop_front();
    }
    let mut waves = std::mem::take(&mut b.waves);
    for w in &mut waves {
        w.age += dt;
        let t = w.age / 0.5;
        let out = 1.0 - (1.0 - t).powi(2);
        b.ring(w.at, w.radius * out, 0.35 + 0.5 * (1.0 - t), w.color, 0.75 * (1.0 - t));
        b.ring(w.at + Vec3::Y * 0.3, w.radius * out * 0.94, 0.12, w.color, 0.4 * (1.0 - t));
    }
    waves.retain(|w| w.age < 0.5);
    b.waves = waves;
    let mut stars = std::mem::take(&mut b.stars);
    for s in &mut stars {
        // It goes on burning while everything else is held.
        s.age += time.delta_secs();
        let left = (1.0 - s.age / 0.11).max(0.0);
        let (to, c) = ((eye.at - s.at).normalize_or(Vec3::Z), s.color);
        let along = s.along.reject_from_normalized(to).normalize_or(eye.turn * Vec3::X);
        let up = along.cross(to);
        for (way, long) in [(along, 1.0), (-along, 1.0), (up, 0.38), (-up, 0.38)] {
            let (tip, wide) = (way * s.size * long * (0.6 + 0.4 * left), way.cross(to) * s.size * 0.055 * left);
            let (hot, cold) = ([1.0, 0.96, 0.88, left], [c[0], c[1], c[2], 0.0]);
            b.quad([(s.at - wide, hot), (s.at + tip, cold), (s.at + tip, cold), (s.at + wide, hot)]);
        }
    }
    stars.retain(|s| s.age < 0.11);
    b.stars = stars;
    // The way a blade went.
    let c = b.trail_color;
    for p in &mut b.trail {
        p.2 += dt;
    }
    b.trail.retain(|p| p.2 < 0.13);
    let trail = b.trail.clone();
    for w in trail.windows(2) {
        let a = |age: f32| ((1.0 - age / 0.13) * 0.62).max(0.0);
        let (p, q) = (w[0], w[1]);
        if p.0.distance(q.0) > 0.6 {
            continue;
        }
        b.quad([(p.1, [c[0], c[1], c[2], 0.0]), (q.1, [c[0], c[1], c[2], 0.0]), (q.0, [c[0], c[1], c[2], a(q.2)]), (p.0, [c[0], c[1], c[2], a(p.2)])]);
    }

    let (right, up) = (eye.turn * Vec3::X, eye.turn * Vec3::Y);
    for (kind, mesh) in &holders {
        let Some(mut mesh) = meshes.get_mut(&mesh.0) else { continue };
        let (mut positions, mut colors) = (Vec::new(), Vec::new());
        if kind.0 {
            for (p, c) in &b.light {
                positions.push(p.to_array());
                colors.push([srgb_to_linear(c[0]), srgb_to_linear(c[1]), srgb_to_linear(c[2]), c[3]]);
            }
        } else {
            for (at, wide, c) in &b.stains {
                // No two the same shape.
                let r = |i: i32| 0.6 + 0.4 * ((at.x * 37.0 + at.z * 91.0 + i as f32 * 2.3).sin());
                let c = [srgb_to_linear(c[0]), srgb_to_linear(c[1]), srgb_to_linear(c[2]), 1.0];
                let p = |i: i32| *at + v3(Vec2::from_angle(i as f32 * TAU / 6.0) * *wide * r(i % 6), 0.0);
                for i in 0..6 {
                    for p in [*at, p(i + 1), p(i)] {
                        positions.push(p.to_array());
                        colors.push(c);
                    }
                }
            }
            for bit in &b.all {
                let left = 1.0 - bit.age / bit.life;
                let half = (bit.size + bit.grow * bit.age) * left.sqrt() * 0.5;
                // What flies is drawn out along its way, and is thinner for it.
                let way = bit.pace - (eye.turn * Vec3::Z) * bit.pace.dot(eye.turn * Vec3::Z);
                let speed = way.length();
                let long = if bit.grow > 0.0 || bit.fall < 1.0 && bit.life > 0.2 { 0.0 } else { (speed * 0.32).min(2.6) };
                let (r, u) = if long > 0.15 {
                    let u = way / speed;
                    (u.cross(eye.turn * Vec3::Z) * half / (1.0 + long * 0.45), u * half * (1.0 + long))
                } else {
                    (right * half, up * half)
                };
                let c = [srgb_to_linear(bit.color[0]), srgb_to_linear(bit.color[1]), srgb_to_linear(bit.color[2]), 1.0];
                // Six corners, not four: a thing that small is never square.
                let (n, m) = (u * 0.45, r);
                for p in [-u, m - n, m + n, -u, m + n, u, -u, u, n - m, -u, n - m, -m - n] {
                    positions.push((bit.at + p).to_array());
                    colors.push(c);
                }
            }
        }
        redraw(&mut mesh, positions, colors);
    }
    b.light.clear();
}
