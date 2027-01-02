//! The thin line of light round whatever the button would use: a door of a car, a drawer, a television,
//! somebody. It is the thing's own shape, made a little larger and seen from behind, so that only its rim
//! shows, and nothing of it through a wall; what is only a side of something larger has a frame.

use super::{Play, easel::{Easel, key}, shapes::Built};
use crate::sim::{Game, contact::{Lying, Section}, deeds::{Prompt, Thing}};
use bevy::{light::NotShadowCaster, prelude::*};
use oz_core::model::{BlockModel, Paint};
use oz_engine::lod::AsItIs;

/// How far the line stands out round a shape, and how thick the bars of a frame are (m).
const RIM: f32 = 0.011;
const BAR: f32 = 0.014;
/// A box that is thinner than this is one side of something: its frame is drawn on the side one stands on (m).
const SIDE: f32 = 0.15;
/// Nobody has more limbs than this.
const LIMBS: usize = 24;
/// How bright it is. Bright enough to glow a little in the dark, and to be seen by day.
const LIGHT: [f32; 3] = [2.1, 1.45, 0.62];

/// What the line is made of, and the one that is no thing of the easel's own.
#[derive(Resource, Default)]
pub struct Rim {
    pub material: Handle<StandardMaterial>,
    /// Which shape is shown, and the entity that shows it.
    shown: Option<(u64, Entity)>,
}

pub fn set_up(mut rim: ResMut<Rim>, mut materials: ResMut<Assets<StandardMaterial>>) {
    rim.material = materials.add(StandardMaterial { base_color: Color::linear_rgb(LIGHT[0], LIGHT[1], LIGHT[2]), unlit: true, fog_enabled: false, cull_mode: Some(bevy::render::render_resource::Face::Front), ..default() });
}

/// The same shape, larger by the width of the line, in one paint.
pub fn shell(model: &BlockModel) -> Option<Mesh> {
    let mut m = model.clone();
    for p in &mut m.parts { p.size += RIM * 2.0; p.paint = Paint::White }
    for h in &mut m.hulls {
        let mid = h.points.iter().sum::<Vec3>() / h.points.len().max(1) as f32;
        for p in &mut h.points { *p += (*p - mid).normalize_or_zero() * RIM }
        h.paint = Paint::White;
    }
    one_mesh(&m)
}
fn one_mesh(m: &BlockModel) -> Option<Mesh> {
    let mut b = Built::default();
    b.model(m);
    let m = if b.glow.is_empty() { b.lit } else { b.glow };
    (!m.is_empty()).then(|| m.build())
}

/// Bars along the edges of a box; of a thin one only round the side that is looked at (`near`: 1 or -1 on its thin axis).
fn frame(half: Vec3, near: f32) -> BlockModel {
    let mut m = BlockModel::new();
    let thin = (0..3).min_by(|a, b| half[*a].total_cmp(&half[*b])).unwrap_or(0);
    let flat = half[thin] * 2.0 < SIDE;
    for along in 0..3 {
        if flat && along == thin { continue }
        let (a, b) = ((along + 1) % 3, (along + 2) % 3);
        for (s, t) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
            let mut at = Vec3::ZERO;
            (at[a], at[b]) = (half[a] * s, half[b] * t);
            if flat { if at[thin] * near < 0.0 { continue } at[thin] = half[thin] * near }
            let mut size = Vec3::splat(BAR);
            size[along] = half[along] * 2.0 + BAR;
            m = m.cube(Paint::White, at.to_array(), size.to_array());
        }
    }
    m
}

/// What is to be outlined: things of the easel by their numbers, or something of its own.
enum Of { Shown(Vec<u64>), Own { key: u64, at: Transform, model: BlockModel, bars: bool }, Nothing }

fn framed(s: &Section, eye: Vec3) -> Of {
    let own = s.turn.inverse() * (eye - s.at);
    let thin = (0..3).min_by(|a, b| s.half[*a].total_cmp(&s.half[*b])).unwrap_or(0);
    let near = if own[thin] < 0.0 { -1.0 } else { 1.0 };
    let size = s.half.to_array().map(|v| (v * 1000.0) as i32);
    Of::Own { key: key(("frame", size, near as i32)), at: Transform::from_translation(s.at).with_rotation(s.turn), model: frame(s.half, near), bars: true }
}

/// The parts of the land that are that thing.
fn of_land(g: &Game, c: IVec2, l: Option<&Lying>, what: Thing, p: &Prompt, eye: Vec3) -> Of {
    let (Some(l), Some(chunk)) = (l.filter(|l| !l.parts.is_empty()), g.places.made.get(&c)) else { return framed(&p.section, eye) };
    let Some(layer) = chunk.layers.get(l.layer as usize) else { return framed(&p.section, eye) };
    let model = BlockModel { parts: l.parts.iter().filter_map(|n| layer.model.parts.get(*n as usize).copied()).collect(), hulls: Vec::new() };
    let n = match what { Thing::Hold(_, n) => (0, u32::from(n)), Thing::Touch(_, n) => (1, u32::from(n)), Thing::Station(_, at) => (2, key((at.x.to_bits(), at.y.to_bits(), at.z.to_bits())) as u32), Thing::Lamp(_, n) => (3, u32::from(n)), _ => (4, 0) };
    // Round its own middle, or far out in a chunk the line would shiver.
    let mut model = model;
    let mid = p.section.at - chunk.corner();
    for q in &mut model.parts { q.pos -= mid }
    Of::Own { key: key(("land", c, n)), at: Transform::from_translation(p.section.at), model, bars: false }
}

fn find(g: &Game, p: &Prompt, eye: Vec3) -> Of {
    let limbs = |who: u64| Of::Shown((0..LIMBS).map(|i| key((who, i))).collect());
    match p.what {
        Thing::Raise(id) | Thing::Mate(id) | Thing::Five(id) => limbs(key(("mate", id))),
        Thing::Friend(id) => limbs(key(("foe", id))),
        Thing::Person(c, n) => limbs(key(("person", c, usize::from(n)))),
        Thing::Drop(id) => Of::Shown(vec![key(("drop", id))]),
        Thing::Event(id) => Of::Shown(vec![key(("event", id))]),
        Thing::Page(c, n) => Of::Shown(vec![key(("page", c, usize::from(n)))]),
        Thing::Mess(c, n) => Of::Shown(vec![key(("mess", c, usize::from(n)))]),
        Thing::Placed(c, id) => Of::Shown(vec![key(("placed", c, id))]),
        Thing::Gate(c, n) => {
            let s = g.places.shut(c, n);
            let who = key(("gate", c, usize::from(n)));
            if s.boards > 0 { Of::Shown(vec![key((who, "boards"))]) } else if s.broken { framed(&p.section, eye) } else if !g.places.made.get(&c).and_then(|k| k.gates.get(usize::from(n))).is_some_and(|g| g.door) {
                // The bars of a window lie deep in its hole, where a rim would not show: the hole has a frame.
                framed(&Section { half: (p.section.half - BAR).max(Vec3::splat(BAR)), ..p.section }, eye)
            } else { Of::Shown(vec![who]) }
        }
        Thing::Car(..) | Thing::Hood(_) | Thing::Boot(_) | Thing::Cap(_) => framed(&p.section, eye),
        // At a pump the car it would fill has the line, for that is what one has to know.
        Thing::Hold(c, n) if let Some(car) = g.pump_at(c, n).and_then(|at| g.thirsty_by(at)) => framed(&car.whole(), eye),
        Thing::Hold(c, n) => of_land(g, c, g.lies_there(c, |l| l.holds.get(usize::from(n))), p.what, p, eye),
        Thing::Lamp(c, n) => of_land(g, c, g.lies_there(c, |l| l.lamps.get(usize::from(n))), p.what, p, eye),
        Thing::Station(_, at) => {
            let c = crate::sim::world::chunk_of(at);
            let n = g.places.made.get(&c).and_then(|k| k.stations.iter().position(|s| s.1 == at));
            of_land(g, c, n.and_then(|n| g.lies_there(c, |l| l.stations.get(n))), p.what, p, eye)
        }
        Thing::Touch(c, n) => match g.touch((c, n)) {
            Some(t) if t.what.row().drawn == crate::data::touch::Drawn::Live => Of::Shown(["touch", "left", "right"].map(|w| key((w, c.x, c.y, usize::from(n)))).to_vec()),
            Some(_) => of_land(g, c, g.lies_there(c, |l| l.touches.get(usize::from(n))), p.what, p, eye),
            None => Of::Nothing,
        },
        Thing::Lift(..) | Thing::Seat(..) => framed(&p.section, eye),
        Thing::Meet(..) | Thing::Hoard(_) => Of::Nothing,
    }
}

/// Looks up what is looked at, once for the whole picture, and has its line drawn.
pub fn mark(mut commands: Commands, mut play: ResMut<Play>, eye: Res<super::sky::Eye>, mut easel: ResMut<Easel>, mut rim: ResMut<Rim>, mut meshes: ResMut<Assets<Mesh>>, mut places: Query<&mut Transform>) {
    let shows = play.on && !play.pages_open() && play.build.is_none() && play.shout.is_none() && play.quick.is_none();
    play.prompt = play.game.as_ref().filter(|g| shows && g.my_car().is_none_or(|c| c.pace().abs() < super::GETS_OUT_BELOW)).and_then(Game::prompt);
    easel.rim = rim.material.clone();
    easel.outlined.clear();
    let of = match (&play.game, &play.prompt) { (Some(g), Some(p)) if g.hero.seat.is_none() && !g.hero.sits() && g.hero.rides.is_none() => find(g, p, eye.at), _ => Of::Nothing };
    let mut own = None;
    match of { Of::Shown(ids) => easel.outlined.extend(ids), Of::Own { key, at, model, bars } => own = Some((key, at, model, bars)), Of::Nothing => {} }
    let Some((key, at, model, bars)) = own else { if let Some((_, e)) = rim.shown.take() { commands.entity(e).despawn() } return };
    if let Some((was, e)) = rim.shown {
        if was == key { if let Ok(mut t) = places.get_mut(e) { *t = at } return }
        commands.entity(e).despawn();
        rim.shown = None;
    }
    let Some(mesh) = (if bars { one_mesh(&model) } else { shell(&model) }) else { return };
    let e = commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(rim.material.clone()), at, NotShadowCaster, AsItIs)).id();
    rim.shown = Some((key, e));
}
