//! Everything around the picture: what there is to spend, the small map, who is chosen, what they
//! can be told, what is being made, and what just happened.

use crate::{
    actors::Actors,
    advice::Need,
    data::{Kind, People, TICKS, tag},
    desk::{self, Aiming, Book, Desk, HERDS, PLACES, Slot},
    land::Land,
    models, odds,
    plans::{self, Step},
    round::Round,
    rules::{Mode, WAVES},
    stage::Stage,
    table::ANY,
    world::{Body, Event, Job, NOBODY, Task, World as Battle},
};
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use oz_arcade::{controls::Menu, prelude::*};
use std::{collections::HashMap, sync::Arc};

/// What of all this the pointer is over.
#[derive(Clone, PartialEq, Debug)]
pub enum Under {
    /// The small map; where that is on the ground.
    Map(Vec2),
    Place(usize),
    One(u32),
    Kind(usize),
    Job(u32, u8),
    Herd(usize),
    Idle,
    Army,
    /// Nothing that can be pressed.
    Plate,
}

const INK: Vec3 = Vec3::new(0.92, 0.93, 0.95);
const DIM: Vec3 = Vec3::new(0.56, 0.6, 0.66);
const BACK: Vec3 = Vec3::new(0.012, 0.016, 0.024);
const EDGE: Vec3 = Vec3::new(0.16, 0.2, 0.26);
pub const ORE: Vec3 = Vec3::new(0.45, 0.75, 1.0);
pub const FLUX: Vec3 = Vec3::new(0.4, 0.95, 0.5);
const WARN: Vec3 = Vec3::new(1.0, 0.42, 0.25);
const GOLD: Vec3 = Vec3::new(1.0, 0.82, 0.35);
const GO: Vec3 = Vec3::new(0.45, 0.95, 0.5);

/// Along each side of the small map, and of a place on the card, and between them.
pub const MAP: f32 = 156.0;
pub const PLACE: f32 = 48.0;
pub const HIGH: f32 = 148.0;
pub const RIM: f32 = 8.0;
pub const CARD: f32 = PLACE * 5.0 + RIM * 2.0;
const KIND: f32 = 40.0;
const ONE: f32 = 29.0;
const HERD: f32 = 38.0;
/// How wide the panel in the middle is, how large the picture in it, and where the words beside it begin.
const WIDE: f32 = 450.0;
/// How tall it is: no more than what is in it.
const MID: f32 = 114.0;
const FACE: f32 = 80.0;
const BESIDE: f32 = FACE + RIM * 2.0 + 4.0;

/// Pictures of units and buildings in the players' colors, drawn when first needed.
#[derive(Resource, Default)]
pub struct Portraits {
    done: HashMap<(Kind, u8), Handle<Image>>,
    wanted: Vec<(Kind, u8)>,
}

impl Portraits {
    pub fn get(&mut self, k: Kind, color: u8) -> Option<Handle<Image>> {
        let got = self.done.get(&(k, color)).cloned();
        if got.is_none() && !self.wanted.contains(&(k, color)) {
            self.wanted.push((k, color));
        }
        got
    }
    pub fn seen(&self, k: Kind, color: u8) -> Option<Handle<Image>> {
        self.done.get(&(k, color)).cloned()
    }
    /// Asks for one, without waiting.
    pub fn want(&mut self, k: Kind, color: u8) {
        let _ = self.get(k, color);
    }
}

pub fn paint(mut p: ResMut<Portraits>, mut images: ResMut<Assets<Image>>) {
    // (Two in a frame: a whole card is there after a moment, and nothing stutters.)
    for _ in 0..2 {
        let Some((k, c)) = p.wanted.pop() else { return };
        let colors = crate::GAME.colors;
        let image = images.add(models::portrait(k, 128, colors[c as usize % colors.len()]));
        p.done.insert((k, c), image);
    }
}

/// The small map, and what is remembered between frames.
#[derive(Resource, Default)]
pub struct Panel {
    map: Option<Handle<Image>>,
    of: Option<Arc<Land>>,
    base: Vec<[u8; 3]>,
    next: f32,
    /// Seconds, mined, drawn: to tell what comes in.
    came: Vec<(f32, u32, u32)>,
    said: Vec<(String, Vec3, f32)>,
    why: (String, f32),
    step: usize,
    /// What is missing, for how many seconds already, and seconds until it is looked at again.
    need: Option<Need>,
    needed: f32,
    look: f32,
    round: u32,
    clock: f32,
    swell: [f32; 2],
    likes: HashMap<Kind, (Vec<Kind>, Vec<Kind>)>,
    blink: Vec<(Vec2, f32, Vec3)>,
    /// For onlookers: who had gathered how much ore and flux, and when.
    told: Vec<(u8, f32, u32, u32)>,
    /// How the scales stand between two sides.
    scale: f32,
}

fn map_box(w: &Battle) -> Vec2 {
    let s = Vec2::new(w.lay.wide as f32, w.lay.tall as f32);
    s * MAP / s.max_element()
}
fn map_at(w: &Battle) -> Vec2 {
    let s = map_box(w);
    Vec2::new(RIM + (MAP - s.x) * 0.5, -RIM - MAP + (MAP - s.y) * 0.5)
}
pub fn place_at(i: usize) -> Vec2 {
    Vec2::new(-CARD + RIM + (i % 5) as f32 * PLACE, -HIGH - RIM * 0.5 + RIM + (i / 5) as f32 * PLACE)
}
/// The panel in the middle: where it begins, and how wide it is.
fn middle(hud: &Hud) -> (f32, f32) {
    let from = MAP + RIM * 3.0;
    let wide = hud.area.x / hud.grown().max(0.1) - from - CARD - RIM * 2.0;
    (from + (wide - wide.min(WIDE)) * 0.5, wide.clamp(200.0, WIDE))
}
fn kind_at(hud: &Hud, i: usize) -> Vec2 {
    Vec2::new(middle(hud).0 + RIM + i as f32 * (KIND + 4.0), -MID + 4.0)
}
fn ones_in_row(hud: &Hud) -> usize {
    ((middle(hud).1 - RIM * 2.0) / ONE) as usize
}
fn one_at(hud: &Hud, i: usize) -> Vec2 {
    let n = ones_in_row(hud).max(1);
    Vec2::new(middle(hud).0 + RIM + (i % n) as f32 * ONE, -MID + KIND + 9.0 + (i / n) as f32 * (ONE + 2.0))
}
const JOB: f32 = 31.0;
fn job_at(hud: &Hud, i: usize, single: bool) -> Vec2 {
    let (x, y) = if single { (BESIDE, -58.0) } else { (RIM, -38.0) };
    Vec2::new(middle(hud).0 + x + i as f32 * (JOB + 4.0), y)
}
fn herd_at(hud: &Hud, i: usize) -> Vec2 {
    Vec2::new(middle(hud).0 + RIM + i as f32 * (HERD + 3.0), -MID - 31.0)
}
const IDLE_AT: Vec2 = Vec2::new(RIM, -MAP - RIM * 2.0 - 25.0);
const ARMY_AT: Vec2 = Vec2::new(RIM + 82.0, -MAP - RIM * 2.0 - 25.0);
const TAB: Vec2 = Vec2::new(78.0, 23.0);

/// What those the card is about are making.
fn jobs<'a>(d: &Desk, w: &'a Battle) -> Vec<(u32, u8, &'a Job)> {
    let kinds = d.kinds(w);
    let Some((_, all)) = kinds.get(d.lead) else { return Vec::new() };
    let mut out: Vec<(u32, u8, &Job)> = all.iter().filter(|b| d.me.is_none_or(|m| !w.hostile(m, b.owner))).flat_map(|b| b.queue.iter().enumerate().map(|(n, j)| (b.id, n as u8, j))).collect();
    out.sort_by_key(|j| j.1);
    out.truncate(11);
    out
}

fn my_herds(d: &Desk) -> impl Iterator<Item = usize> {
    (0..HERDS).filter(|h| !d.herds[*h].is_empty())
}

pub fn under(hud: &Hud, d: &Desk, w: &Battle, at: Vec2) -> Option<Under> {
    let g = hud.grown();
    let hit = |hang: At, off: Vec2, size: Vec2| {
        let p = hud.spot(hang, off);
        at.cmpge(p).all() && at.cmple(p + size * g).all()
    };
    if hit(At::BottomLeft, Vec2::new(0.0, -MAP - RIM * 2.0), Vec2::splat(MAP + RIM * 2.0)) {
        let (from, size) = (hud.spot(At::BottomLeft, map_at(w)), map_box(w) * g);
        let k = (at - from) / size;
        return Some(if k.cmpge(Vec2::ZERO).all() && k.cmple(Vec2::ONE).all() { Under::Map(k * Vec2::new(w.lay.wide as f32, w.lay.tall as f32)) } else { Under::Plate });
    }
    for i in (0..PLACES).filter(|i| d.card[*i].is_some()) {
        if hit(At::BottomRight, place_at(i), Vec2::splat(PLACE)) {
            return Some(Under::Place(i));
        }
    }
    if hit(At::BottomLeft, IDLE_AT, TAB) {
        return Some(Under::Idle);
    }
    if hit(At::BottomLeft, ARMY_AT, TAB) {
        return Some(Under::Army);
    }
    for (i, h) in my_herds(d).enumerate() {
        if hit(At::BottomLeft, herd_at(hud, i), Vec2::new(HERD, 23.0)) {
            return Some(Under::Herd(h));
        }
    }
    if hit(At::BottomRight, Vec2::new(-CARD, -HIGH - RIM), Vec2::new(CARD, HIGH + RIM)) {
        return Some(Under::Plate);
    }
    if d.chosen.is_empty() {
        return None;
    }
    for (i, (id, n, _)) in jobs(d, w).iter().enumerate() {
        if hit(At::BottomLeft, job_at(hud, i, d.chosen.len() == 1), Vec2::splat(JOB)) {
            return Some(Under::Job(*id, *n));
        }
    }
    if d.chosen.len() > 1 {
        let kinds = d.kinds(w);
        for i in 0..kinds.len() {
            if hit(At::BottomLeft, kind_at(hud, i), Vec2::splat(KIND)) {
                return Some(Under::Kind(i));
            }
        }
        for (i, b) in kinds.iter().flat_map(|k| &k.1).enumerate().take(ones(hud, d, w)) {
            if hit(At::BottomLeft, one_at(hud, i), Vec2::splat(ONE - 2.0)) {
                return Some(Under::One(b.id));
            }
        }
    }
    let (from, wide) = middle(hud);
    hit(At::BottomLeft, Vec2::new(from, -MID - RIM), Vec2::new(wide, MID + RIM)).then_some(Under::Plate)
}

/// How many small pictures fit.
fn ones(hud: &Hud, d: &Desk, w: &Battle) -> usize {
    ones_in_row(hud) * if jobs(d, w).is_empty() { 2 } else { 1 }
}

/// Words in lines no longer than so many letters.
fn wrap(text: &str, most: usize) -> Vec<String> {
    let mut out = vec![String::new()];
    for word in text.split(' ') {
        let last = out.last_mut().unwrap();
        if !last.is_empty() && last.chars().count() + word.chars().count() >= most {
            out.push(word.into());
        } else {
            if !last.is_empty() {
                last.push(' ');
            }
            last.push_str(word);
        }
    }
    out
}

pub fn board(hud: &mut Hud, at: At, off: Vec2, size: Vec2) {
    hud.plate(at, off, size, BACK, 0.86, 7.0);
    hud.frame(at, off, size, EDGE, 0.9, 7.0, 1.5);
}

pub fn clock(seconds: f32) -> String {
    format!("{}:{:02}", seconds as u32 / 60, seconds as u32 % 60)
}

/// The land from above, in colors for the small map; also shown when choosing one.
pub fn chart(land: &Land) -> Vec<[u8; 3]> {
    use crate::land::Mood;
    let ground = match land.mood {
        Mood::Dusk => Vec3::new(0.42, 0.31, 0.24),
        Mood::Jungle => Vec3::new(0.18, 0.32, 0.24),
        Mood::Frost => Vec3::new(0.48, 0.55, 0.64),
        Mood::Ember => Vec3::new(0.30, 0.25, 0.25),
    };
    let deep = match land.mood {
        Mood::Dusk | Mood::Ember => Vec3::new(0.35, 0.08, 0.02),
        Mood::Jungle => Vec3::new(0.02, 0.20, 0.17),
        Mood::Frost => Vec3::new(0.04, 0.13, 0.30),
    };
    let wide = land.wide as usize;
    let mut out: Vec<Vec3> = (0..land.level.len()).map(|i| match land.level[i] {
        0 => deep,
        l => ground * (0.55 + l as f32 * 0.28) * if land.ramp[i] { 1.25 } else { 1.0 },
    }).collect();
    // Edges of cliffs, dark on the side away from the light.
    for i in wide..land.level.len() {
        if land.level[i] != land.level[i - wide] && !land.ramp[i] && !land.ramp[i - wide] {
            out[i] *= 0.5;
        }
    }
    for (p, at) in &land.props {
        for y in at.1..at.1 + p.size() {
            for x in at.0..at.0 + p.size() {
                if let Some(i) = land.index(x as i32, y as i32) {
                    out[i] *= 0.6;
                }
            }
        }
    }
    out.iter().map(|c| [(c.x * 255.0) as u8, (c.y * 255.0) as u8, (c.z * 255.0) as u8]).collect()
}

/// A picture of a map with its starts, ore and vents marked.
pub fn picture(land: &Land) -> Image {
    let (w, h) = (land.wide as usize, land.tall as usize);
    let base = chart(land);
    let mut data = vec![255u8; w * 2 * h * 2 * 4];
    for y in 0..h * 2 {
        for x in 0..w * 2 {
            data[(y * w * 2 + x) * 4..][..3].copy_from_slice(&base[(y / 2) * w + x / 2]);
        }
    }
    let mut dot = |x: f32, y: f32, r: i32, c: [u8; 3]| {
        for dy in -r..=r {
            for dx in -r..=r {
                let (px, py) = ((x * 2.0) as i32 + dx, (y * 2.0) as i32 + dy);
                if px >= 0 && py >= 0 && px < w as i32 * 2 && py < h as i32 * 2 {
                    data[(py as usize * w * 2 + px as usize) * 4..][..3].copy_from_slice(&c);
                }
            }
        }
    };
    for (at, _) in &land.ores {
        dot(at.0 as f32 + 0.5, at.1 as f32 + 0.5, 1, [110, 190, 255]);
    }
    for at in &land.vents {
        dot(at.0 as f32 + 0.5, at.1 as f32 + 0.5, 2, [90, 240, 120]);
    }
    for (i, at) in land.starts.iter().enumerate() {
        let c = crate::GAME.colors[i % crate::GAME.colors.len()];
        dot(at.0 as f32 + 0.5, at.1 as f32 + 0.5, 6, [10, 10, 12]);
        dot(at.0 as f32 + 0.5, at.1 as f32 + 0.5, 4, [(c.x * 255.0) as u8, (c.y * 255.0) as u8, (c.z * 255.0) as u8]);
    }
    let mut image = Image::new(Extent3d { width: w as u32 * 2, height: h as u32 * 2, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    image.sampler = ImageSampler::linear();
    image
}

fn draw_map(p: &mut Panel, images: &mut Assets<Image>, w: &Battle, r: &Round, d: &Desk, actors: &Actors, stage: &Stage, easel: &Easel, area: Vec2) {
    let (wide, tall) = (w.lay.wide, w.lay.tall);
    if p.of.as_ref().is_none_or(|l| !Arc::ptr_eq(l, &w.land)) {
        p.of = Some(w.land.clone());
        p.base = chart(&w.land);
        let mut image = Image::new_fill(Extent3d { width: wide as u32 * 2, height: tall as u32 * 2, depth_or_array_layers: 1 }, TextureDimension::D2, &[0, 0, 0, 255], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
        image.sampler = ImageSampler::linear();
        p.map = Some(images.add(image));
        p.next = 0.0;
    }
    if p.next > 0.0 {
        return;
    }
    p.next = 0.12;
    let Some(mut image) = p.map.as_ref().and_then(|m| images.get_mut(m)) else { return };
    let Some(data) = &mut image.data else { return };
    let team = r.eyes().map(|m| w.team(m));
    for y in 0..tall {
        for x in 0..wide {
            let i = y * wide + x;
            let seen = team.map_or(2, |t| if w.open { 2 } else { w.sight[t as usize][i] });
            let k = match seen { 0 => 0.16, 1 => 0.5, _ => 1.0 };
            let mut c = Vec3::new(p.base[i][0] as f32, p.base[i][1] as f32, p.base[i][2] as f32);
            if team.map_or(w.growth[i] > 0, |t| w.knows_growth(t, i)) && seen > 0 {
                c = c.lerp(Vec3::new(120.0, 50.0, 120.0), 0.55);
            }
            let c = c * k;
            let px = [c.x as u8, c.y as u8, c.z as u8, 255];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                data[((y * 2 + dy) * wide * 2 + x * 2 + dx) * 4..][..4].copy_from_slice(&px);
            }
        }
    }
    let (pw, ph) = (wide as i32 * 2, tall as i32 * 2);
    let mut spot = |at: Vec2, r: i32, c: Vec3| {
        let (x, y) = ((at.x * 2.0) as i32, (at.y * 2.0) as i32);
        for py in (y - r).max(0)..(y + r + 1).min(ph) {
            for px in (x - r).max(0)..(x + r + 1).min(pw) {
                data[((py * pw + px) * 4) as usize..][..3].copy_from_slice(&[(c.x.min(1.0) * 255.0) as u8, (c.y.min(1.0) * 255.0) as u8, (c.z.min(1.0) * 255.0) as u8]);
            }
        }
    };
    let fine = (wide / 80) as i32;
    for (k, owner, at) in actors.remembered() {
        spot(at, k.def().size as i32 - 1 + fine, r.color(owner) * 0.6);
    }
    for b in w.bodies.iter().filter(|b| b.alive()) {
        match b.kind {
            Kind::Ore if team.is_none_or(|t| w.seen_at(t, b.at) > 0) => spot(b.at, fine, Vec3::new(0.42, 0.75, 1.0)),
            Kind::Vent if team.is_none_or(|t| w.seen_at(t, b.at) > 0) => spot(b.at, 1 + fine, Vec3::new(0.35, 0.9, 0.45)),
            _ if b.kind.is_land() || team.is_some_and(|t| !w.sees(t, b)) => {}
            _ => {
                let size = if b.kind.is_building() { b.size() as i32 - 1 } else if b.radius() > 0.8 { 2 } else { 1 };
                spot(b.at, size + fine, if d.chosen.contains(&b.id) { Vec3::ONE } else { r.color(b.owner) * 1.1 });
            }
        }
    }
    // What the picture shows.
    let t = (easel.fov * 0.5).tan();
    let ratio = area.x / area.y.max(1.0);
    let corner = |x: f32, y: f32| {
        let way = easel.eye.rotation * Vec3::new(x * t * ratio, y * t, -1.0);
        let k = (easel.eye.translation.y - 3.0) / (-way.y).max(0.05);
        let p = easel.eye.translation + way * k;
        Vec2::new(p.x, p.z)
    };
    let all = [corner(-1.0, 1.0), corner(1.0, 1.0), corner(1.0, -1.0), corner(-1.0, -1.0)];
    let _ = stage;
    for i in 0..4 {
        let (a, b) = (all[i], all[(i + 1) % 4]);
        let n = (a.distance(b) * 2.0) as usize + 1;
        for j in 0..=n {
            spot(a.lerp(b, j as f32 / n as f32), 0, Vec3::splat(0.95));
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    mut hud: ResMut<Hud>,
    mut p: ResMut<Panel>,
    mut portraits: ResMut<Portraits>,
    mut images: ResMut<Assets<Image>>,
    r: Res<Round>,
    d: Res<Desk>,
    world: (Res<Actors>, Res<Stage>, Res<Easel>, Res<Room>),
    (menu, editor): (Res<Menu>, Res<crate::editor::Editor>),
    settings: Res<Settings>,
    time: Res<Time>,
) {
    let (actors, stage, easel, room) = world;
    let p = &mut *p;
    if !room.playing() {
        p.round = 0;
        return;
    }
    let Some(w) = r.world.as_deref() else {
        if !editor.open() {
            hud.loud(At::Middle, Vec2::ZERO, 30.0, INK, "SETTING THE FIELD...");
        }
        return;
    };
    let dt = time.delta_secs();
    if p.round != r.no {
        let likes = std::mem::take(&mut p.likes);
        *p = Panel { round: r.no, likes, ..default() };
        // Those that will be needed first.
        let color = |o: u8| r.deal.as_ref().and_then(|d| d.places.get(o as usize)).and_then(|p| p.as_ref()).map_or(0, |p| p.color);
        if let Some(m) = r.me {
            let people = w.players[m as usize].people();
            for k in Kind::ALL.iter().filter(|k| k.def().people == people) {
                portraits.want(*k, color(m));
            }
        }
    }
    p.clock += dt;
    p.next -= dt;
    if d.bare {
        return;
    }
    let area = hud.area;
    draw_map(p, &mut images, w, &r, &d, &actors, &stage, &easel, area);
    let mut look = Look { hud: &mut hud, portraits: &mut portraits, r: &r, w, d: &d, menu: &menu, settings: &settings };
    news(p, &mut look, dt);
    look.top(p, dt);
    look.small_map(p);
    look.herds();
    look.grouping();
    look.chosen();
    look.card(p);
    look.coach(p);
    look.advise(p, dt);
    look.box_and_pointer(p.need.is_some() && p.needed > SETTLES);
}

/// Something a book of the onlookers tells of.
#[derive(Clone, Copy, PartialEq)]
enum Told {
    Kind(Kind),
    Study(crate::data::Study),
}

struct Look<'a> {
    hud: &'a mut Hud,
    portraits: &'a mut Portraits,
    r: &'a Round,
    w: &'a Battle,
    d: &'a Desk,
    menu: &'a Menu,
    settings: &'a Settings,
}

/// What happened that the player should hear of.
fn news(p: &mut Panel, l: &mut Look, dt: f32) {
    let (r, w) = (l.r, l.w);
    for e in &r.events {
        match e {
            Event::Cannot { player, why } if Some(*player) == r.me => p.why = (why.to_string(), 2.2),
            Event::Said(s) => p.said.push((s.clone(), INK, 8.0)),
            Event::Learned { player, study, level } if Some(*player) == r.me => {
                let q = study.def();
                p.said.push((format!("LEARNED: {}{}", q.name, if q.levels > 1 { format!(" {level}") } else { String::new() }), GOLD, 4.0));
            }
            Event::Attacked { player, at, base } if Some(*player) == r.me => {
                p.blink.push((*at, 5.0, WARN));
                let near = l.d.focus.distance(*at) < 14.0;
                let text = if *base { "YOUR BASE IS UNDER ATTACK" } else { "YOUR FORCES ARE UNDER ATTACK" };
                if !near && !p.said.iter().any(|s| s.0 == text) {
                    p.said.push((text.into(), WARN, 4.0));
                }
            }
            Event::Attacked { player, at, base } if r.me.is_none() => {
                p.blink.push((*at, 5.0, r.color(*player)));
                let text = format!("{}: {} UNDER ATTACK", r.name(*player), if *base { "BASE" } else { "FORCES" });
                if l.d.focus.distance(*at) > 14.0 && !p.said.iter().any(|s| s.0 == text) {
                    p.said.push((text, r.color(*player), 3.5));
                }
            }
            Event::Learned { player, study, .. } if r.me.is_none() => p.said.push((format!("{} LEARNED {}", r.name(*player), study.def().name), r.color(*player), 4.0)),
            Event::Attacked { player, at, .. } if r.me.is_some_and(|m| w.team(m) == w.team(*player)) => p.blink.push((*at, 4.0, GOLD)),
            Event::Ping { player, at } if r.me.is_none_or(|m| w.team(m) == w.team(*player)) => p.blink.push((*at, 4.0, r.color(*player))),
            Event::Out(who) => p.said.push((format!("{} IS OUT", r.name(*who)), r.color(*who), 6.0)),
            Event::Shown(at) => p.blink.push((*at, 5.0, GOLD)),
            _ => {}
        }
    }
    p.said.iter_mut().for_each(|s| s.2 -= dt);
    p.said.retain(|s| s.2 > 0.0);
    let many = p.said.len().saturating_sub(4);
    p.said.drain(..many);
    p.blink.iter_mut().for_each(|b| b.1 -= dt);
    p.blink.retain(|b| b.1 > 0.0);
    p.why.1 -= dt;
    // (Below the table of those who look on.)
    let high = if r.me.is_some() { 84.0 } else { 60.0 + w.players.iter().filter(|p| p.people.is_some()).count() as f32 * 66.0 };
    for (i, (text, color, left)) in p.said.iter().enumerate() {
        l.hud.write(At::Top, Vec2::new(0.0, high + i as f32 * 25.0), 20.0, *color, left.min(1.0), text.clone(), true);
    }
    // (With something in the hand the pointer already says it.)
    if p.why.1 > 0.0 && !matches!(l.d.aim, Some(Aiming::Build(_) | Aiming::Project(_))) {
        l.hud.write(At::Bottom, Vec2::new(0.0, -HIGH - 62.0), 21.0, WARN, p.why.1.min(1.0), p.why.0.clone(), true);
    }
    if r.over > 0.0 {
        let (text, color) = match r.last.as_ref().and_then(|l| l.won) {
            Some(true) => ("VICTORY", GOLD),
            Some(false) => ("DEFEAT", WARN),
            None if r.last.as_ref().is_some_and(|l| l.winner == crate::rules::DRAW) => ("A DRAW", INK),
            None => ("IT IS OVER", INK),
        };
        let k = (r.over * 2.5).min(1.0);
        l.hud.plate(At::Left, Vec2::new(0.0, -80.0), Vec2::new(4000.0, 120.0), BACK, 0.7 * k, 0.0);
        l.hud.write(At::Middle, Vec2::new(0.0, -20.0), 84.0 + 30.0 * (1.0 - k), color, k, text, true);
    }
}

impl Look<'_> {
    fn color(&self, owner: u8) -> u8 {
        self.r.deal.as_ref().and_then(|d| d.places.get(owner as usize)).and_then(|p| p.as_ref()).map_or(0, |p| p.color)
    }
    fn face(&mut self, k: Kind, owner: u8, at: At, off: Vec2, size: f32, ink: Vec3) {
        let c = self.color(owner);
        self.hud.plate(at, off, Vec2::splat(size), Vec3::new(0.05, 0.065, 0.09), 0.95, 5.0);
        if let Some(i) = self.portraits.get(k, c) {
            self.hud.picture(at, off + 1.0, Vec2::splat(size - 2.0), &i, ink, 1.0);
        }
    }
    fn prompt(&self, action: Do) -> String {
        match self.menu.prompt(self.settings, action) {
            left if left == "MOUSE1" => "LEFT CLICK".into(),
            right if right == "MOUSE2" => "RIGHT CLICK".into(),
            shift if shift == "LSHIFT" => "SHIFT".into(),
            other => other,
        }
    }

    /// What there is to spend, how long it has gone on, what it is about.
    fn top(&mut self, p: &mut Panel, dt: f32) {
        let w = self.w;
        self.hud.word(At::TopRight, Vec2::new(-14.0, if self.settings.on("show_fps") { 36.0 } else { 18.0 }), 17.0, DIM, clock(w.seconds()));
        let d = &w.director;
        if d.mode == Mode::Holdout {
            let left = d.next_wave.saturating_sub(w.tick) / TICKS;
            let text = if d.wave >= WAVES { "THE LAST WAVE: LEAVE NONE STANDING".into() } else { format!("WAVE {} OF {WAVES}   NEXT IN {}", d.wave, clock(left as f32)) };
            self.hud.loud(At::Top, Vec2::new(0.0, 60.0), 19.0, if left < 10 { WARN } else { GOLD }, text);
        }
        let Some(m) = self.r.me else { return self.table(p) };
        let q = &w.players[m as usize];
        // What came in over the last while, for a minute.
        let now = w.seconds();
        if p.came.last().is_none_or(|c| now - c.0 >= 1.0) {
            p.came.push((now, q.tale.mined, q.tale.drawn));
            p.came.retain(|c| now - c.0 < 25.0);
        }
        let (first, last) = (p.came[0], p.came[p.came.len() - 1]);
        let long = (last.0 - first.0).max(1.0) / 60.0;
        let rate = [(last.1 - first.1) as f32 / long, (last.2 - first.2) as f32 / long];
        for (s, v) in p.swell.iter_mut().zip([q.ore, q.flux]) {
            *s += (v as f32 - *s) * (dt * 12.0).min(1.0);
        }
        let full = q.used + 4 > q.room && q.room < crate::world::CROWD;
        let workers = w.mine(m).filter(|b| b.kind.is_worker()).count();
        let army = w.mine(m).filter(|b| b.kind.is_army()).map(|b| b.kind.def().supply as u32).sum::<u32>() / 2;
        board(self.hud, At::Top, Vec2::new(-232.0, -8.0), Vec2::new(464.0, 47.0));
        let cells: [(&str, Vec3, String, String, Vec3); 4] = [
            ("ORE", ORE, format!("{:.0}", p.swell[0]), format!("+{:.0} A MINUTE", rate[0]), INK),
            ("FLUX", FLUX, format!("{:.0}", p.swell[1]), format!("+{:.0} A MINUTE", rate[1]), INK),
            ("ROOM", if full { WARN } else { GOLD }, format!("{}/{}", q.used.div_ceil(2), q.room / 2), if full { format!("MORE {}S", q.people().feeder().def().name) } else { String::new() }, if full { WARN } else { INK }),
            ("WORK / ARMS", DIM, format!("{workers} / {army}"), String::new(), INK),
        ];
        for (i, (name, tint, big, small, ink)) in cells.into_iter().enumerate() {
            let x = -224.0 + i as f32 * 115.0;
            let mark = At::Top;
            self.hud.diamond(mark, Vec2::new(x + 8.0, 15.0), 6.0, tint, 1.0);
            // (Hung from the middle, words are centered; so these are laid out by their middles.)
            self.hud.loud(mark, Vec2::new(x + 60.0, 14.0), 18.0, ink, big);
            self.hud.word(mark, Vec2::new(x + 60.0, 30.0), 11.0, if small.is_empty() { DIM } else { tint }, if small.is_empty() { name.into() } else { small });
        }
    }

    /// Looking on: a line for everyone, and under it what the open book tells of them.
    fn table(&mut self, p: &mut Panel) {
        const LINE: f32 = 25.0;
        const PICTURE: f32 = 36.0;
        const WIDE: f32 = 640.0;
        const MOST: usize = 15;
        let w = self.w;
        let on: Vec<u8> = (0..NOBODY.min(6)).filter(|i| w.players.get(*i as usize).is_some_and(|p| p.people.is_some())).collect();
        self.scales(p, &on);
        let book = self.d.book;
        let row = LINE + if book == Book::Shut { 0.0 } else { PICTURE + 5.0 };
        board(self.hud, At::TopLeft, Vec2::new(8.0, 8.0), Vec2::new(WIDE, 30.0 + on.len() as f32 * row));
        for (x, t) in [(20.0, if book == Book::Shut { "" } else { book.name() }), (230.0, "ORE"), (320.0, "FLUX"), (405.0, "ROOM"), (480.0, "WORK"), (545.0, "ARMY")] {
            self.hud.word(At::TopLeft, Vec2::new(x, 22.0), 12.0, if x < 30.0 { GOLD } else { DIM }, t);
        }
        for (i, o) in on.into_iter().enumerate() {
            let q = &w.players[o as usize];
            let y = 45.0 + i as f32 * row;
            let color = self.r.color(o);
            let ink = if q.out { DIM } else { color };
            self.hud.plate(At::TopLeft, Vec2::new(12.0, y - 11.0), Vec2::new(4.0, row - 5.0), color, 1.0, 2.0);
            self.hud.word(At::TopLeft, Vec2::new(24.0, y), 16.0, ink, self.r.name(o));
            self.hud.word(At::TopLeft, Vec2::new(158.0, y), 11.0, Vec3::from_array(q.people().color()), q.people().short());
            // (What came in over the last minute stands small beside what is there.)
            let (then, mined, drawn) = p.told.iter().find(|t| t.0 == o).map_or((0.0, 0, 0), |t| (t.1, t.2, t.3));
            let rate = |now: u32, was: u32| (now.saturating_sub(was) as f32 / (w.seconds() - then).max(1.0) * 60.0) as u32;
            let (ore, flux) = (rate(q.tale.mined, mined), rate(q.tale.drawn, drawn));
            let workers = w.mine(o).filter(|b| b.kind.is_worker()).count();
            for (x, t, c) in [(230.0, q.ore.to_string(), INK), (275.0, format!("+{ore}"), ORE), (320.0, q.flux.to_string(), INK), (362.0, format!("+{flux}"), FLUX), (405.0, format!("{}/{}", q.used.div_ceil(2), q.room / 2), INK), (480.0, workers.to_string(), INK), (545.0, w.army(o).to_string(), GOLD)] {
                let small = t.starts_with('+');
                self.hud.word(At::TopLeft, Vec2::new(x, y), if small { 11.0 } else { 15.0 }, if q.out { DIM } else { c }, t);
            }
            if book == Book::Shut {
                continue;
            }
            let line = Vec2::new(24.0, y + LINE * 0.5);
            for (n, (k, text, share)) in self.told(book, o).into_iter().take(MOST).enumerate() {
                let off = line + Vec2::new(n as f32 * (PICTURE + 4.0), 0.0);
                match k {
                    Told::Kind(k) => self.face(k, o, At::TopLeft, off, PICTURE, Vec3::ONE),
                    Told::Study(s) => {
                        self.hud.plate(At::TopLeft, off, Vec2::splat(PICTURE), Vec3::new(0.07, 0.08, 0.05), 0.95, 5.0);
                        for (i, word) in s.def().name.split(' ').take(2).enumerate() {
                            self.hud.write(At::TopLeft, off + Vec2::new(3.0, 9.0 + i as f32 * 9.0), 8.0, GOLD, 1.0, word.chars().take(6).collect::<String>(), false);
                        }
                    }
                }
                self.hud.frame(At::TopLeft, off, Vec2::splat(PICTURE), EDGE, 1.0, 5.0, 1.2);
                if let Some(share) = share {
                    self.hud.plate(At::TopLeft, off + Vec2::new(2.0, PICTURE - 6.0), Vec2::new(PICTURE - 4.0, 4.0), Vec3::ZERO, 0.8, 1.0);
                    self.hud.plate(At::TopLeft, off + Vec2::new(2.0, PICTURE - 6.0), Vec2::new((PICTURE - 4.0) * share, 4.0), GO, 1.0, 1.0);
                }
                if !text.is_empty() {
                    self.hud.write(At::TopLeft, off + Vec2::new(PICTURE - 1.0 - text.len() as f32 * 8.0, if share.is_some() { PICTURE - 14.0 } else { PICTURE - 8.0 }), 14.0, INK, 1.0, text, true);
                }
            }
        }
        if let Some(quick) = self.r.watching {
            let next = self.prompt(desk::NEXT);
            self.hud.loud(At::TopRight, Vec2::new(-14.0, 60.0), 17.0, GOLD, format!("LAST GAME   x{quick}   {next}: FASTER"));
        } else {
            self.hud.word(At::TopRight, Vec2::new(-14.0, 60.0), 14.0, DIM, "LOOKING ON");
        }
    }

    /// Both sides' armies, weighed against each other.
    fn scales(&mut self, p: &mut Panel, on: &[u8]) {
        const LONG: f32 = 360.0;
        let w = self.w;
        // (Where each stood a while ago, for what came in since.)
        let now = w.seconds();
        if p.told.last().is_none_or(|t| now - t.1 >= 2.0) {
            p.told.extend(on.iter().map(|o| (*o, now, w.players[*o as usize].tale.mined, w.players[*o as usize].tale.drawn)));
            p.told.retain(|t| now - t.1 < 40.0);
        }
        let mut sides: Vec<(u8, Vec3, f32)> = Vec::new();
        for o in on {
            let (team, worth) = (w.team(*o), w.army(*o) as f32);
            match sides.iter_mut().find(|s| s.0 == team) {
                Some(s) => s.2 += worth,
                None => sides.push((team, self.r.color(*o), worth)),
            }
        }
        let [a, b] = sides[..] else { return };
        let all = a.2 + b.2;
        if all < 1.0 {
            return;
        }
        let share = a.2 / all;
        p.scale += (share - p.scale) * 0.06;
        let from = Vec2::new(40.0, 20.0);
        self.hud.plate(At::Top, from - 3.0, Vec2::new(LONG + 6.0, 22.0), BACK, 0.9, 5.0);
        self.hud.plate(At::Top, from, Vec2::new(LONG * p.scale, 16.0), a.1, 0.85, 3.0);
        self.hud.plate(At::Top, from + Vec2::new(LONG * p.scale, 0.0), Vec2::new(LONG * (1.0 - p.scale), 16.0), b.1, 0.85, 3.0);
        self.hud.plate(At::Top, from + Vec2::new(LONG * p.scale - 1.5, -4.0), Vec2::new(3.0, 24.0), INK, 1.0, 1.0);
        for (x, worth) in [(30.0, a.2), (LONG - 30.0, b.2)] {
            self.hud.write(At::Top, from + Vec2::new(x, 8.0), 14.0, INK, 1.0, format!("{worth:.0}"), true);
        }
    }

    /// What a book has to say of one player: whom or what, how many, and how far it is.
    fn told(&self, book: Book, o: u8) -> Vec<(Told, String, Option<f32>)> {
        let w = self.w;
        let many = |n: usize| if n > 1 { n.to_string() } else { String::new() };
        match book {
            Book::Armies => {
                let mut all: Vec<(Kind, usize)> = Vec::new();
                for b in w.mine(o).filter(|b| b.alive() && b.kind.is_army()) {
                    match all.iter_mut().find(|a| a.0 == b.kind) {
                        Some(a) => a.1 += 1,
                        None => all.push((b.kind, 1)),
                    }
                }
                all.sort_by(|a, b| (b.0.def().worth() * b.1 as f32).total_cmp(&(a.0.def().worth() * a.1 as f32)).then((a.0 as usize).cmp(&(b.0 as usize))));
                all.into_iter().map(|(k, n)| (Told::Kind(k), n.to_string(), None)).collect()
            }
            Book::Works => {
                let mut all: Vec<(Told, usize, f32)> = Vec::new();
                let mut add = |t: Told, share: f32| match all.iter_mut().find(|a| a.0 == t) {
                    Some(a) => (a.1, a.2) = (a.1 + 1, a.2.max(share)),
                    None => all.push((t, 1, share)),
                };
                for b in w.mine(o).filter(|b| b.alive()) {
                    if !b.done() {
                        add(Told::Kind(b.kind), b.built);
                    }
                    if let Some(j) = b.queue.first() {
                        let share = 1.0 - j.left / j.all.max(0.01);
                        match j.task {
                            Task::Make(k) => add(Told::Kind(k), share),
                            Task::Learn(s) => add(Told::Study(s), share),
                        }
                    }
                }
                all.into_iter().map(|(t, n, share)| (t, many(n), Some(share.clamp(0.0, 1.0)))).collect()
            }
            Book::Lost => {
                let mut all: Vec<(Kind, u16)> = w.players[o as usize].tale.dead.iter().filter(|d| !d.0.is_brief() && !d.0.is_pod()).copied().collect();
                all.sort_by(|a, b| (b.0.def().worth() * b.1 as f32).total_cmp(&(a.0.def().worth() * a.1 as f32)).then((a.0 as usize).cmp(&(b.0 as usize))));
                all.into_iter().map(|(k, n)| (Told::Kind(k), n.to_string(), None)).collect()
            }
            Book::Learned => crate::data::Study::ALL.into_iter().filter(|s| w.players[o as usize].knows(*s)).map(|s| (Told::Study(s), if s.def().levels > 1 { w.players[o as usize].level(s).to_string() } else { String::new() }, None)).collect(),
            Book::Shut => Vec::new(),
        }
    }

    fn small_map(&mut self, p: &Panel) {
        let w = self.w;
        board(self.hud, At::BottomLeft, Vec2::new(0.0, -MAP - RIM * 2.0), Vec2::splat(MAP + RIM * 2.0));
        let (at, size) = (map_at(w), map_box(w));
        if let Some(m) = &p.map {
            self.hud.picture(At::BottomLeft, at, size, m, Vec3::ONE, 1.0);
        }
        for (q, left, color) in &p.blink {
            let k = (left * 1.7).fract();
            self.hud.disc(At::BottomLeft, at + *q / Vec2::new(w.lay.wide as f32, w.lay.tall as f32) * size, 3.0 + (1.0 - k) * 13.0, *color, k, 2.0);
        }
        let Some(m) = self.r.me else { return };
        let idle = w.mine(m).filter(|b| b.kind.is_worker() && b.idle()).count();
        let over = |u: Under| self.d.under == Some(u);
        for (off, text, lit, hot) in [(IDLE_AT, format!("{idle} IDLE"), idle > 0, over(Under::Idle)), (ARMY_AT, "ARMY".into(), false, over(Under::Army))] {
            self.hud.plate(At::BottomLeft, off, TAB, if hot { EDGE } else { BACK }, 0.86, 6.0);
            self.hud.frame(At::BottomLeft, off, TAB, if lit { GOLD } else { EDGE }, 0.9, 6.0, 1.5);
            self.hud.word(At::BottomLeft, off + Vec2::new(31.0, 12.0), 12.0, if lit { GOLD } else { DIM }, text);
        }
        for (off, act) in [(IDLE_AT, desk::WORKER), (ARMY_AT, desk::ARMY)] {
            let key = self.prompt(act);
            // (There is room for three letters: the D-pad shows which way.)
            let short = match key.as_str() {
                "D-PAD LEFT" => "D<".to_string(),
                "D-PAD RIGHT" => "D>".to_string(),
                "D-PAD UP" => "D^".to_string(),
                "D-PAD DOWN" => "DV".to_string(),
                _ => key.chars().take(3).collect(),
            };
            self.hud.word(At::BottomLeft, off + Vec2::new(6.0, 12.0), 11.0, INK, short);
        }
    }

    fn herds(&mut self) {
        let all: Vec<usize> = my_herds(self.d).collect();
        for (i, h) in all.into_iter().enumerate() {
            let off = herd_at(self.hud, i);
            let on = self.d.herds[h] == self.d.chosen;
            self.hud.plate(At::BottomLeft, off, Vec2::new(HERD, 23.0), if on || self.d.under == Some(Under::Herd(h)) { EDGE } else { BACK }, 0.88, 5.0);
            self.hud.loud(At::BottomLeft, off + Vec2::new(5.0, 12.0), 14.0, GOLD, ((h + 1) % 10).to_string());
            self.hud.word(At::BottomLeft, off + Vec2::new(19.0, 12.0), 12.0, DIM, self.d.herds[h].len().to_string());
        }
    }

    /// While a pad's button for groups is held: which button is which group.
    fn grouping(&mut self) {
        const ROW: f32 = 34.0;
        const WIDE: f32 = 520.0;
        if !self.d.grouping {
            return;
        }
        let rows = desk::GROUP_KEYS.len().div_ceil(2);
        let high = rows as f32 * ROW + 62.0;
        let from = Vec2::new(-WIDE * 0.5, -high * 0.5);
        board(self.hud, At::Middle, from, Vec2::new(WIDE, high));
        self.hud.loud(At::Middle, from + Vec2::new(WIDE * 0.5, 20.0), 17.0, GOLD, "GROUPS: PRESS TO CALL, HOLD TO KEEP");
        for (n, act) in desk::GROUP_KEYS.into_iter().enumerate() {
            let at = from + Vec2::new(8.0 + (n % 2) as f32 * WIDE * 0.5, 38.0 + (n / 2) as f32 * ROW);
            let size = Vec2::new(WIDE * 0.5 - 16.0, ROW - 5.0);
            let many = self.d.herds[n].len();
            self.hud.plate(At::Middle, at, size, EDGE, if many > 0 { 0.5 } else { 0.18 }, 5.0);
            // How long it has to be held yet.
            let kept = (self.d.held[n] / desk::KEEP).min(1.0);
            self.hud.plate(At::Middle, at, Vec2::new(size.x * kept, size.y), GOLD, 0.45, 5.0);
            let key = self.prompt(act);
            let text = if many > 0 { format!("{key}: {many} IN GROUP {}", n + 1) } else { format!("{key}: EMPTY") };
            self.hud.word(At::Middle, at + size * 0.5, 15.0, if many > 0 { INK } else { DIM }, text);
        }
        self.hud.word(At::Middle, from + Vec2::new(WIDE * 0.5, high - 13.0), 13.0, DIM, "RIGHT STICK: NEARER AND FARTHER");
    }

    fn chosen(&mut self) {
        let (d, w) = (self.d, self.w);
        let kinds = d.kinds(w);
        if kinds.is_empty() {
            return;
        }
        let (from, wide) = middle(self.hud);
        board(self.hud, At::BottomLeft, Vec2::new(from, -MID - RIM), Vec2::new(wide, MID + RIM));
        let work = jobs(d, w);
        if d.chosen.len() == 1 {
            let b = kinds[0].1[0];
            self.one(b, from, wide, !work.is_empty());
        } else {
            for (i, (k, all)) in kinds.iter().enumerate() {
                let off = kind_at(self.hud, i);
                if off.x + KIND > from + wide {
                    break;
                }
                self.face(*k, all[0].owner, At::BottomLeft, off, KIND, Vec3::ONE);
                self.hud.frame(At::BottomLeft, off, Vec2::splat(KIND), if i == d.lead { GOLD } else { EDGE }, 1.0, 5.0, 2.0);
                self.hud.loud(At::BottomLeft, off + Vec2::new(5.0, KIND - 9.0), 15.0, INK, all.len().to_string());
            }
            for (i, b) in kinds.iter().flat_map(|k| &k.1).enumerate().take(ones(self.hud, d, w)) {
                let off = one_at(self.hud, i);
                let k = b.hp / w.full(b.kind).max(1.0);
                let health = Vec3::new(1.0 - (k - 0.4).clamp(0.0, 0.5) * 1.6, 0.3 + k * 0.6, 0.25);
                self.face(b.kind, b.owner, At::BottomLeft, off, ONE - 2.0, Vec3::ONE);
                self.hud.plate(At::BottomLeft, off + Vec2::new(2.0, ONE - 7.0), Vec2::new((ONE - 6.0) * k, 3.0), health, 1.0, 1.0);
                if b.kind.def().shield > 0.0 {
                    self.hud.plate(At::BottomLeft, off + Vec2::new(2.0, ONE - 11.0), Vec2::new((ONE - 6.0) * b.shield / b.kind.def().shield, 2.0), Vec3::new(0.3, 0.7, 1.0), 1.0, 1.0);
                }
            }
        }
        for (i, (id, n, j)) in work.iter().enumerate() {
            let off = job_at(self.hud, i, d.chosen.len() == 1);
            let owner = w.get(*id).map_or(0, |b| b.owner);
            match j.task {
                Task::Make(k) => self.face(k, owner, At::BottomLeft, off, JOB, Vec3::ONE),
                Task::Learn(s) => {
                    self.hud.plate(At::BottomLeft, off, Vec2::splat(JOB), Vec3::new(0.05, 0.065, 0.09), 0.95, 5.0);
                    for (n, word) in s.def().name.split(' ').take(2).enumerate() {
                        self.hud.word(At::BottomLeft, off + Vec2::new(3.0, 13.0 + n as f32 * 13.0), 11.0, GOLD, word.chars().take(6).collect::<String>());
                    }
                }
            }
            if j.on || *n == 0 {
                let k = 1.0 - j.left / j.all.max(1.0);
                self.hud.plate(At::BottomLeft, off + Vec2::new(0.0, JOB + 2.0), Vec2::new(JOB, 5.0), Vec3::splat(0.03), 1.0, 2.0);
                self.hud.plate(At::BottomLeft, off + Vec2::new(0.0, JOB + 2.0), Vec2::new(JOB * k, 5.0), if j.on { GOLD } else { WARN }, 1.0, 2.0);
            }
            if d.under == Some(Under::Job(*id, *n)) {
                self.hud.frame(At::BottomLeft, off, Vec2::splat(JOB), WARN, 1.0, 5.0, 2.0);
                self.hud.loud(At::BottomLeft, off + Vec2::new(JOB * 0.5 - 6.0, JOB * 0.5), 22.0, WARN, "X");
            }
        }
    }

    /// One of them, with all there is to know.
    fn one(&mut self, b: &Body, from: f32, wide: f32, works: bool) {
        let (w, def) = (self.w, b.kind.def());
        let (hang, y) = (At::BottomLeft, -MID);
        self.face(b.kind, b.owner, hang, Vec2::new(from + RIM, y + 2.0), FACE, Vec3::ONE);
        let full = w.full(b.kind);
        let k = b.hp / full.max(1.0);
        if !b.kind.is_land() {
            self.hud.word(hang, Vec2::new(from + RIM + 4.0, y + 89.0), 12.0, Vec3::new(1.0 - (k - 0.4).clamp(0.0, 0.5) * 1.6, 0.35 + k * 0.6, 0.35), format!("{:.0}/{:.0}", b.hp.max(1.0), full));
            if def.shield > 0.0 {
                self.hud.word(hang, Vec2::new(from + RIM + 4.0, y + 101.0), 11.0, Vec3::new(0.4, 0.75, 1.0), format!("SHIELD {:.0}/{:.0}", b.shield, def.shield));
            } else if def.energy > 0.0 {
                self.hud.word(hang, Vec2::new(from + RIM + 4.0, y + 101.0), 11.0, Vec3::new(0.78, 0.5, 1.0), format!("ENERGY {:.0}", b.energy));
            }
            if def.shield > 0.0 && def.energy > 0.0 {
                self.hud.word(hang, Vec2::new(from + RIM + 4.0, y + 112.0), 11.0, Vec3::new(0.78, 0.5, 1.0), format!("ENERGY {:.0}", b.energy));
            }
        }
        let x = from + BESIDE;
        self.hud.loud(hang, Vec2::new(x, y + 11.0), 19.0, INK, def.name);
        let whose = if b.owner == NOBODY { String::new() } else { self.r.name(b.owner) };
        self.hud.word(hang, Vec2::new(x, y + 29.0), 12.0, self.r.color(b.owner), whose);
        let letters = ((wide - BESIDE - RIM) / 7.6) as usize;
        let mut line = y + 46.0;
        if b.kind.is_land() {
            let left = w.left_in(self.r.eyes().map(|m| w.team(m)), b);
            if left > 0 {
                self.hud.word(hang, Vec2::new(x, line), 15.0, INK, format!("{left} LEFT"));
                line += 20.0;
            }
        } else if !works {
            let tags: Vec<&str> = (0..7).map(|i| 1u8 << i).filter(|t| def.tags & t != 0 && *t != tag::BUILDING).map(tag::name).collect();
            if !tags.is_empty() {
                self.hud.word(hang, Vec2::new(x, line), 13.0, DIM, format!("{}   ARMOR {:.0}{}", tags.join(", "), w.armor(b), if b.kills > 0 { format!("   {} KILLS", b.kills) } else { String::new() }));
                line += 16.0;
            }
            for (i, a) in def.arms.iter().enumerate() {
                let extra = if a.versus != 0 { format!(", {:.0} TO {}", a.damage + a.bonus, tag::name(a.versus)) } else { String::new() };
                let level = w.players.get(b.owner as usize).map_or(1.0, |p| 1.0 + 0.1 * p.level(crate::data::Study::Arms) as f32);
                self.hud.word(hang, Vec2::new(x, line), 13.0, INK, format!("{}: {:.0}{}{extra}   REACH {:.1}", a.name, a.damage * level, if a.hits > 1 { format!(" x{}", a.hits) } else { String::new() }, w.range(b, i)));
                line += 16.0;
            }
        }
        // (What someone else is making is their secret.)
        if b.kind == Kind::Hive && self.r.me.is_none_or(|m| !w.hostile(m, b.owner)) {
            self.hud.word(hang, Vec2::new(x + 200.0, y + 29.0), 13.0, FLUX, format!("{} EGGS", b.eggs));
        }
        if !works {
            for t in wrap(def.about, letters.max(20)).into_iter().take(3) {
                if line > -RIM {
                    break;
                }
                self.hud.word(hang, Vec2::new(x, line), 13.0, DIM, t);
                line += 16.0;
            }
        }
        if b.kind.is_building() && !w.works(b) && b.done() {
            self.hud.loud(hang, Vec2::new(x, y + 46.0), 15.0, WARN, "DARK: A NODE IS NEEDED NEAR IT");
        }
    }

    fn card(&mut self, p: &mut Panel) {
        let d = self.d;
        if d.card.iter().all(Option::is_none) {
            return;
        }
        board(self.hud, At::BottomRight, Vec2::new(-CARD, -HIGH - RIM), Vec2::new(CARD, HIGH + RIM));
        let pad = self.menu.device.is_pad();
        let me = self.r.me.unwrap_or(0);
        for (i, s) in d.card.iter().enumerate() {
            let off = place_at(i);
            let size = Vec2::splat(PLACE - 4.0);
            let Some(s) = s else {
                self.hud.plate(At::BottomRight, off, size, Vec3::new(0.02, 0.026, 0.036), 0.5, 5.0);
                continue;
            };
            let hot = if d.in_card { d.mark == i } else { d.under == Some(Under::Place(i)) };
            let gone = s.locked.is_some();
            let ink = if gone { Vec3::splat(0.25) } else if s.poor { Vec3::new(0.62, 0.42, 0.42) } else { Vec3::ONE };
            let lit = d.flash(i);
            if let Some(k) = s.icon {
                self.face(k, me, At::BottomRight, off, PLACE - 4.0, ink);
            } else {
                self.hud.plate(At::BottomRight, off, size, Vec3::new(0.05, 0.065, 0.09), 0.95, 5.0);
                let words: Vec<&str> = s.name.split([' ', '/']).filter(|w| !w.is_empty()).take(3).collect();
                let tone = if s.energy > 0.0 { Vec3::new(0.82, 0.6, 1.0) } else if matches!(s.press, desk::Press::Learn(_)) { GOLD } else { INK } * if gone { 0.4 } else { 1.0 };
                for (n, word) in words.iter().enumerate() {
                    // (A long name is written smaller, to stay inside.)
                    let size = 10.0 * (7.0 / word.chars().count().clamp(7, 10) as f32);
                    self.hud.word(At::BottomRight, off + Vec2::new(PLACE - 7.0, PLACE * 0.5 + (n as f32 - (words.len() - 1) as f32 * 0.5) * 11.0 + 5.0), size, tone, word.chars().take(10).collect::<String>());
                }
            }
            if lit > 0.0 {
                self.hud.plate(At::BottomRight, off, size, Vec3::ONE, lit * 0.35, 5.0);
            }
            // What is missing beats on the card until it is seen to.
            let missed = p.needed > SETTLES && !gone && p.need.is_some_and(|n| wants(n, s));
            let beat = if missed { 0.55 + 0.45 * (p.clock * 5.0).sin() } else { 0.0 };
            let edge = if hot { INK } else if s.on { GOLD } else { EDGE.lerp(GOLD * 1.4, beat) };
            self.hud.frame(At::BottomRight, off, size, edge, 1.0, 5.0, if hot || s.on || missed { 2.5 } else { 1.2 });
            if !pad {
                let key = self.key(i);
                self.cap(At::BottomRight, off + 2.0, &key, if gone { DIM } else { GOLD });
            }
        }
        if pad && !d.in_card {
            let key = self.prompt(desk::CARD);
            self.hud.word(At::BottomRight, Vec2::new(-RIM, -HIGH - 22.0), 15.0, INK, format!("HOLD {key}: ORDERS"));
        }
        // What the one under the pointer is.
        let at = if d.in_card { Some(d.mark) } else if let Some(Under::Place(i)) = d.under { Some(i) } else { None };
        if let Some((i, s)) = at.and_then(|i| d.card[i].as_ref().map(|s| (i, s))) {
            self.tip(p, s, i);
        }
    }

    /// The key of a place on the card, as it is set.
    fn key(&self, place: usize) -> String {
        self.settings.controls.key(desk::slot(place as u8), 0).map_or_else(String::new, oz_input::bind::Bind::name)
    }
    /// A key as it is on the keyboard, and how wide it came out.
    fn cap(&mut self, hang: At, off: Vec2, key: &str, ink: Vec3) -> f32 {
        let wide = 11.0 + key.chars().count() as f32 * 8.0;
        self.hud.plate(hang, off + Vec2::new(0.0, 1.5), Vec2::new(wide, 18.0), Vec3::ZERO, 0.9, 4.0);
        self.hud.plate(hang, off, Vec2::new(wide, 17.0), Vec3::new(0.09, 0.11, 0.14), 0.97, 4.0);
        self.hud.frame(hang, off, Vec2::new(wide, 17.0), ink * 0.7, 0.9, 4.0, 1.0);
        // (Words hang by the side of the screen they are on.)
        let x = if matches!(hang, At::TopRight | At::Right | At::BottomRight) { wide - 5.0 } else { 5.0 };
        self.hud.word(hang, off + Vec2::new(x, 10.5), 14.0, ink, key.to_string());
        wide
    }

    fn tip(&mut self, p: &mut Panel, s: &Slot, place: usize) {
        let about = wrap(&s.about, 44);
        let likes = s.icon.filter(|k| k.is_army()).map(|k| p.likes.entry(k).or_insert_with(|| odds::likes(k)).clone());
        let mut high = 40.0 + about.len() as f32 * 17.0;
        let cost = s.ore + s.flux > 0 || s.energy > 0.0;
        high += if cost { 24.0 } else { 0.0 } + if s.locked.is_some() { 20.0 } else { 0.0 } + if likes.is_some() { 48.0 } else { 0.0 };
        let wide = 372.0;
        let top = -HIGH - RIM * 2.0 - high;
        let left = |x: f32| -wide - RIM * 0.5 + x;
        board(self.hud, At::BottomRight, Vec2::new(-wide - RIM * 0.5, top), Vec2::new(wide, high));
        // (Hung on the right, words end at their place; from the bottom left they begin there.)
        let begin = self.hud.area.x / self.hud.grown().max(0.1);
        let at = |x: f32, y: f32| Vec2::new(begin + left(x), y);
        let hang = At::BottomLeft;
        let mut y = top + 20.0;
        let key = self.key(place);
        let mut x = 12.0;
        if !self.menu.device.is_pad() && !key.is_empty() {
            x += self.cap(hang, at(12.0, y - 9.0), &key, GOLD) + 9.0;
        }
        self.hud.loud(hang, at(x, y), 20.0, INK, s.name.clone());
        y += 24.0;
        if cost {
            let mut x = 12.0;
            let mut put = |l: &mut Self, t: String, c: Vec3| {
                l.hud.word(hang, at(x, y), 15.0, c, t.clone());
                x += t.len() as f32 * 9.0 + 14.0;
            };
            if s.ore > 0 {
                put(self, format!("{} ORE", s.ore), if self.r.me.is_some_and(|m| self.w.players[m as usize].ore < s.ore) { WARN } else { ORE });
            }
            if s.flux > 0 {
                put(self, format!("{} FLUX", s.flux), if self.r.me.is_some_and(|m| self.w.players[m as usize].flux < s.flux) { WARN } else { FLUX });
            }
            if s.supply > 0 {
                put(self, format!("{} ROOM", if s.supply % 2 == 1 { format!("{}.5", s.supply / 2) } else { (s.supply / 2).to_string() }), GOLD);
            }
            if s.energy > 0.0 {
                put(self, format!("{:.0} ENERGY", s.energy), Vec3::new(0.82, 0.6, 1.0));
            }
            if s.seconds > 0.0 {
                put(self, format!("{:.0} S", s.seconds), DIM);
            }
            y += 24.0;
        }
        for t in about {
            self.hud.word(hang, at(12.0, y), 14.0, Vec3::splat(0.76), t);
            y += 17.0;
        }
        if let Some(why) = &s.locked {
            self.hud.word(hang, at(12.0, y + 2.0), 15.0, WARN, why.clone());
            y += 20.0;
        }
        if let Some((good, bad)) = likes {
            for (x, title, all, c) in [(12.0, "GOOD AGAINST", good, FLUX), (192.0, "WEAK AGAINST", bad, WARN)] {
                self.hud.word(hang, at(x, y + 2.0), 12.0, c, title);
                for (i, k) in all.iter().take(5).enumerate() {
                    let foe = theirs(k.def().people);
                    self.hud.plate(hang, at(x + i as f32 * 33.0, y + 10.0), Vec2::splat(31.0), Vec3::new(0.05, 0.065, 0.09), 1.0, 4.0);
                    if let Some(pic) = self.portraits.get(*k, foe) {
                        self.hud.picture(hang, at(x + i as f32 * 33.0, y + 10.0), Vec2::splat(31.0), &pic, Vec3::ONE, 1.0);
                    }
                }
            }
        }
    }

    /// The build order, step by step, for who chose one.
    fn coach(&mut self, p: &mut Panel) {
        let Some(m) = self.r.me else { return };
        let Some(Some(dealt)) = self.r.deal.as_ref().and_then(|d| d.places.get(m as usize)) else { return };
        if dealt.plan == ANY || dealt.person.is_none() || !self.r.deal.as_ref().is_some_and(|d| d.practice) {
            return;
        }
        let Some(plan) = plans::of(dealt.people).nth(dealt.plan as usize) else { return };
        let w = self.w;
        while p.step < plan.steps.len() && done(w, m, plan, p.step) {
            p.step += 1;
        }
        let left: Vec<&(u8, Step)> = plan.steps.iter().skip(p.step).take(5).collect();
        let high = 40.0 + left.len().max(1) as f32 * 22.0;
        board(self.hud, At::TopLeft, Vec2::new(8.0, 8.0), Vec2::new(236.0, high));
        self.hud.loud(At::TopLeft, Vec2::new(20.0, 24.0), 16.0, GOLD, plan.name);
        if left.is_empty() {
            self.hud.word(At::TopLeft, Vec2::new(20.0, 48.0), 13.0, DIM, "THE REST IS UP TO YOU");
        }
        let now = w.players[m as usize].used / 2;
        for (i, (at, s)) in left.into_iter().enumerate() {
            let due = now >= *at as u32;
            let y = 48.0 + i as f32 * 22.0;
            self.hud.word(At::TopLeft, Vec2::new(20.0, y), 15.0, if due { GOLD } else { DIM }, at.to_string());
            self.hud.word(At::TopLeft, Vec2::new(50.0, y), 15.0, if i == 0 && due { INK } else { DIM }, s.name());
        }
    }

    /// What is missing right now, for beginners.
    fn advise(&mut self, p: &mut Panel, dt: f32) {
        /// Seconds between two looks.
        const EVERY: f32 = 0.5;
        let Some(m) = self.r.me.filter(|m| self.settings.on("advice") && crate::advice::wanted(self.w, *m)) else {
            p.need = None;
            return;
        };
        p.look -= dt;
        p.needed += dt;
        if p.look <= 0.0 {
            p.look = EVERY;
            let now = crate::advice::advise(self.w, m);
            // (One idle worker more is still the same thing.)
            if now.map(|n| std::mem::discriminant(&n)) != p.need.map(|n| std::mem::discriminant(&n)) {
                p.needed = 0.0;
            }
            p.need = now;
        }
        let Some(need) = p.need.filter(|_| p.needed > SETTLES && self.r.over <= 0.0) else { return };
        let name = |k: Kind| k.def().name;
        // Whoever has done the first half is told the second.
        let next = |k: Kind| -> Option<String> {
            let vent = if k.is_tap() { " ON A GREEN VENT" } else { "" };
            if self.d.aim == Some(Aiming::Build(k)) {
                return Some(format!("{}: PUT THE {} DOWN{vent}, IN THE DARK TOO IF YOU LIKE", self.prompt(desk::CHOOSE), name(k)));
            }
            let at = |f: &dyn Fn(&Slot) -> bool| self.d.card.iter().position(|s| s.as_ref().is_some_and(|s| s.locked.is_none() && f(s)));
            let (i, what) = at(&|s| s.icon == Some(k)).map(|i| (i, name(k))).or_else(|| at(&|s| s.press == desk::Press::Pages(true)).map(|i| (i, "BUILD")))?;
            Some(if self.menu.device.is_pad() { format!("HOLD {} AND PICK {what}", self.prompt(desk::CARD)) } else { format!("{}: {what}", self.key(i)) })
        };
        let build = format!("{}: CHOOSE A WORKER, THEN BUILD, THEN {}", self.prompt(desk::WORKER), if let Need::Room(k) | Need::Yard(k) | Need::Tap(k) = need { name(k) } else { "" });
        let (what, how) = match need {
            Need::Room(k) => ("NO ROOM FOR MORE UNITS".to_string(), next(k).unwrap_or(build)),
            Need::Idle(n) => (if n == 1 { "A WORKER HAS NOTHING TO DO".into() } else { format!("{n} WORKERS HAVE NOTHING TO DO") }, format!("{}: CHOOSE ONE   {} ON ORE: GATHER", self.prompt(desk::WORKER), self.prompt(desk::ACT))),
            Need::Workers(hq, k) => ("MORE WORKERS, MORE ORE".into(), next(k).unwrap_or_else(|| format!("CHOOSE YOUR {}, THEN {}", name(hq), name(k)))),
            Need::Yard(k) => ("YOU NEED SOMETHING THAT MAKES FIGHTERS".into(), next(k).unwrap_or(build)),
            Need::Tap(k) => ("BETTER UNITS COST FLUX".into(), next(k).unwrap_or_else(|| format!("{build}, ON A GREEN VENT"))),
            Need::Still(k) => (format!("YOUR {} STANDS STILL", name(k)), "CHOOSE IT AND MAKE FIGHTERS, SEVERAL IN A ROW IF YOU LIKE".into()),
            Need::Spend => ("MUCH ORE LIES UNUSED".into(), "BUILD MORE THAT MAKES FIGHTERS, OR A SECOND BASE AT FRESH ORE".into()),
            Need::Attack => ("YOUR ARMY IS READY".into(), format!("{}: CHOOSE THEM ALL   {}: ATTACK WHERE YOU POINT", self.prompt(desk::ARMY), self.prompt(desk::CHARGE))),
        };
        let k = ((p.needed - SETTLES) * 3.0).min(1.0);
        let y = -HIGH - 116.0;
        // (Rings and glowing vents lie under it.)
        let wide = (what.chars().count() as f32 * 13.0).max(how.chars().count() as f32 * 8.6) + 28.0;
        self.hud.plate(At::Bottom, Vec2::new(-wide * 0.5, y - 15.0), Vec2::new(wide, 50.0), Vec3::ZERO, 0.5 * k, 8.0);
        self.hud.write(At::Bottom, Vec2::new(0.0, y), 19.0, GOLD, k, what, true);
        self.hud.write(At::Bottom, Vec2::new(0.0, y + 22.0), 14.0, INK, k, how, false);
    }

    fn box_and_pointer(&mut self, hinted: bool) {
        let d = self.d;
        if let Some(from) = d.boxed {
            let (lo, hi) = (from.min(d.pointer) * self.hud.area, from.max(d.pointer) * self.hud.area);
            let size = (hi - lo) / self.hud.grown().max(0.1);
            if size.max_element() > 6.0 {
                let at = At::Share(lo / self.hud.area);
                self.hud.plate(at, Vec2::ZERO, size, Vec3::new(0.3, 1.0, 0.45), 0.09, 0.0);
                self.hud.frame(at, Vec2::ZERO, size, Vec3::new(0.4, 1.0, 0.5), 0.9, 0.0, 1.5);
            }
        }
        let at = At::Share(d.pointer);
        if (self.menu.device.is_pad() || d.hand) && !d.in_card {
            let foe = d.over.and_then(|i| self.w.get(i)).is_some_and(|b| b.owner != NOBODY && self.r.me.is_some_and(|m| self.w.hostile(m, b.owner)));
            let c = if foe || d.aim == Some(Aiming::Fight) { WARN } else if d.over.is_some() { Vec3::new(0.4, 1.0, 0.5) } else { INK };
            self.hud.disc(at, Vec2::ZERO, 13.0, Vec3::ZERO, 0.6, 4.5);
            self.hud.disc(at, Vec2::ZERO, 12.0, c, 1.0, 2.0);
            self.hud.disc(at, Vec2::ZERO, 2.2, c, 1.0, 0.0);
        }
        if let Some(a) = d.aim {
            let text = match a {
                Aiming::Fight => "ATTACK WHERE?".into(),
                Aiming::Walk => "MOVE WHERE?".into(),
                Aiming::Patrol => "PATROL TO WHERE?".into(),
                Aiming::Cast(s) => format!("{} WHERE?", s.def().name),
                Aiming::Build(k) => {
                    let why = self.r.me.and_then(|m| self.w.obstacle(m, k, desk::settled(k, self.w, m, d.on_ground)));
                    why.map_or_else(|| k.def().name.into(), Into::into)
                }
                Aiming::Project(k) => {
                    let why = self.r.me.and_then(|m| self.w.can_project(m, k, d.on_ground));
                    why.map_or_else(|| k.def().name.into(), Into::into)
                }
                Aiming::Ping => "POINT AT WHAT?".into(),
            };
            self.hud.loud(at, Vec2::new(0.0, 32.0), 16.0, GOLD, text);
        }
        if !hinted && self.settings.on("show_tips") && self.w.seconds() < 40.0 && self.r.me.is_some() && d.aim.is_none() {
            let pad = self.menu.device.is_pad();
            let (choose, act, queue) = (self.prompt(desk::CHOOSE), self.prompt(desk::ACT), self.prompt(desk::QUEUE));
            if d.grouping {
                return;
            }
            let text = if pad { format!("{choose}: CHOOSE, HOLD FOR A BOX   {act}: GO, GATHER, STRIKE   {}: ATTACK THERE", self.prompt(desk::CHARGE)) } else { format!("{choose}: CHOOSE   {act}: GO, GATHER, STRIKE   {queue}: ONE AFTER ANOTHER   WHEEL: NEARER") };
            self.hud.word(At::Bottom, Vec2::new(0.0, -HIGH - 92.0), 14.0, Vec3::splat(0.8), text);
        }
    }
}

/// Seconds something has to be missing before it is said.
const SETTLES: f32 = 3.0;

/// Whether this place on the card is what somebody was told to press.
fn wants(need: Need, s: &Slot) -> bool {
    match need {
        Need::Room(k) | Need::Yard(k) | Need::Tap(k) => s.press == desk::Press::Pages(true) || s.icon == Some(k),
        Need::Workers(_, k) => s.icon == Some(k),
        _ => false,
    }
}

/// A color to show each people in when they are not anybody's.
pub fn theirs(p: People) -> u8 {
    match p {
        People::Anvil => 1,
        People::Bloom => 3,
        People::Lattice => 0,
        People::Wild => 2,
        People::Toll => 5,
        People::Gale => 4,
    }
}

fn done(w: &Battle, me: u8, plan: &plans::Plan, i: usize) -> bool {
    let same = |s: &Step| plan.steps[..=i].iter().filter(|x| x.1 == *s).count();
    match plan.steps[i].1 {
        s @ Step::Put(k) => {
            // (The first of each may stand at the start: only a headquarters does.)
            w.count(me, k) >= same(&s)
        }
        Step::Have(k, n) => w.count(me, k) >= n as usize,
        Step::Learn(s) => w.players[me as usize].knows(s) || w.mine(me).any(|b| b.queue.iter().any(|j| j.task == Task::Learn(s))),
        s @ Step::Expand => w.mine(me).filter(|b| b.kind.is_hq()).count() > same(&s),
    }
}
