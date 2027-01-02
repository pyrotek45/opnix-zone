//! How the films of the story are shown: when one begins, what the eye does in it, the small stages some of it is played
//! on, and what is written under it. Alone, the world waits meanwhile; with friends it goes on, and whoever is hit is back
//! in it at once.

use super::{
    Play,
    easel::{Easel, key},
    film::Camera,
    options::{Do, Options, Set, name_buttons},
    scene::Shine,
};
use crate::{
    data::{bodies::{self, Body, man::*}, cues::Cue, cuts::{Shot, Stage, film}, foes::Kind, lore::{CHAPTERS, Scene}},
    sim::{body::toward, game::News, story::Beat},
};
use bevy::prelude::*;
use oz_core::{model::{BlockModel, Paint as P}, noise::{hash3, smooth}};
use oz_engine::canvas::{self, AMBER, Canvas, DIM, PALE, fade, wrap};
use oz_input::hands::Devices;

/// Seconds the button is held for all of it to be over, and letters that are written in one.
const HELD: f32 = 0.7;
const LETTERS: f32 = 38.0;
/// Seconds it is waited at most for a fight to be over, alone and with others. Whoever plays with others finds it on the
/// page of the story if it never was.
const WAITS: (f32, f32) = (9.0, 60.0);
/// Nobody who hunts is so near when one begins (m).
const CALM: f32 = 24.0;
/// How high above somebody the small stages stand (m): over everything there is, so that nothing of it is seen.
const STAGES_UP: f32 = 620.0;
/// Seconds in which one shot goes over into the next, and how high the bars are, as a share of the picture.
const CROSSES: f32 = 0.35;
const BARS: f32 = 0.13;
/// Degrees a lens of theirs sees.
const LENS: f32 = 46.0;

/// What is being shown, and what waits for it.
#[derive(Default)]
pub struct Reel {
    waits: Option<(u8, Beat, Vec3, f32)>,
    runs: Option<Runs>,
    bodies: Option<Bodies>,
}
struct Runs {
    shots: Vec<Shot>,
    n: usize,
    t: f32,
    /// All of it since it began.
    now: f32,
    at: Vec3,
    yaw: f32,
    held: f32,
    health: f32,
    voiced: usize,
    stages: Vec3,
    /// It is seen again, somewhere else: what it was about is brought there.
    again: Option<u8>,
}
struct Bodies { marrow: Body, other: Body, collector: Body, folk: Vec<Body> }

impl Reel {
    pub fn runs(&self) -> bool { self.runs.is_some() }
    /// Shown again, from the page of the story: where whoever asks for it stands.
    pub fn again(&mut self, chapter: u8, beat: Beat, at: Vec3) { self.waits = Some((chapter, beat, at, f32::MAX)) }
    /// Stands still in the so-many-th shot of it, so far through: for pictures.
    pub(super) fn stays(&mut self, n: usize, share: f32) {
        if let Some(r) = &mut self.runs { r.n = n.min(r.shots.len() - 1); r.t = r.shots[r.n].seconds * share; r.now = 9.0 }
    }
    /// Nothing is shown, and nothing waits to be.
    pub(super) fn clear(&mut self) { (self.waits, self.runs) = (None, None) }
    fn begins(&mut self, play: &Play, chapter: u8, beat: Beat, at: Vec3, again: bool) {
        let Some(game) = &play.game else { return };
        let shots = film(chapter, beat);
        if shots.is_empty() { return }
        // From the side of whoever came, and where no wall stands before it.
        let to = game.hero.at - at;
        let first = if to.length() > 0.5 { toward(-Vec2::new(to.x, to.z)) + 0.55 } else { game.hero.yaw };
        let room = |yaw: f32| shots.iter().filter(|s| s.stage == Stage::Here).map(|s| free(game, at, yaw, s.from)).fold(1.0_f32, f32::min);
        let yaw = (0..12).map(|i| first + [0.0, 1.0, -1.0, 2.0, -2.0, 3.0, -3.0, 4.0, -4.0, 5.0, -5.0, 6.0][i] * 0.52).max_by(|a, b| (room(*a).min(0.9)).total_cmp(&room(*b).min(0.9)).then(std::cmp::Ordering::Greater)).unwrap_or(first);
        self.runs = Some(Runs { shots, n: 0, t: 0.0, now: 0.0, at, yaw, held: 0.0, health: game.hero.life.health, voiced: usize::MAX, stages: (game.hero.at + Vec3::Y * STAGES_UP).round(), again: (again && matches!(beat, Beat::Found(_))).then_some(chapter) });
    }
}

/// How much of the way from there out to where the eye would be is free.
fn free(game: &crate::sim::Game, at: Vec3, yaw: f32, to: [f32; 3]) -> f32 {
    let from = at + Vec3::Y * 1.2;
    let d = at + Quat::from_rotation_y(yaw) * Vec3::from(to) - from;
    let long = d.length().max(0.01);
    game.places.ray(from, d / long, long + 0.35).map_or(1.0, |r| ((r.far - 0.35) / long).clamp(0.05, 1.0))
}

/// Goes on with it. True while one is being shown: nothing the hands do reaches the body then.
pub(super) fn go_on(play: &mut Play, o: &Options, d: &Devices, dt: f32) -> bool {
    let mut reel = std::mem::take(&mut play.reel);
    let shown = go(&mut reel, play, o, d, dt);
    play.reel = reel;
    shown
}

fn go(reel: &mut Reel, play: &mut Play, o: &Options, d: &Devices, dt: f32) -> bool {
    let alone = play.alone();
    if reel.runs.is_none() {
        let Some((chapter, beat, at, waited)) = &mut reel.waits else { return false };
        if *waited < f32::MAX { *waited += dt }
        let Some(game) = &play.game else { return false };
        let (chapter, beat, at, waited) = (*chapter, *beat, *at, *waited);
        if play.pages_open() || play.black > 0.2 || !play.land { return false }
        let calm = game.hero.down.is_none() && game.hero.seat.is_none() && game.task.is_none() && !game.foes.iter().any(|f| f.alive() && f.hunts() && f.at.distance(game.hero.at) < CALM);
        if !calm && waited < if alone { WAITS.0 } else { WAITS.1 } { return false }
        reel.waits = None;
        if !calm && !alone || game.hero.down.is_some() { return false }
        reel.begins(play, chapter, beat, at, waited == f32::MAX);
    }
    let Some(r) = &mut reel.runs else { return false };
    let Some(game) = &play.game else { reel.runs = None; return false };
    let tap = [Do::Use, Do::Jump, Do::Fire].into_iter().any(|a| o.binds.hit(d, a));
    let holds = [Do::Use, Do::Jump, Do::Fire].into_iter().any(|a| o.binds.down(d, a));
    r.held = if holds { r.held + dt } else { 0.0 };
    r.t += dt;
    r.now += dt;
    let s = r.shots[r.n];
    // The first press writes all of the words, the next goes on.
    let written = s.words.len() as f32 / LETTERS;
    if tap && r.now > 0.3 { if r.t < written && s.stage != Stage::Card { r.t = written } else { r.t = s.seconds } }
    let hurt = game.hero.life.health < r.health - 0.5 || game.hero.down.is_some();
    r.health = game.hero.life.health;
    let over = r.held > HELD || o.binds.hit(d, Do::Pause) || o.binds.hit(d, Do::Dodge) || !alone && hurt;
    if r.t >= s.seconds { r.n += 1; r.t = 0.0 }
    if over || r.n >= r.shots.len() {
        reel.runs = None;
        play.film.camera = None;
        play.film.shows_me = false;
        play.film.bare = false;
        play.black = play.black.max(0.5);
        return true;
    }
    let s = r.shots[r.n];
    if r.voiced != r.n { r.voiced = r.n; if let Some(c) = s.cue { play.news.push(News::Cue(c)) } }
    // The voice, a tick for every few letters: what is said is heard to be said.
    let letters = |t: f32| (t * LETTERS / 5.0) as usize;
    if !s.who.is_empty() && s.stage != Stage::Card && r.t < s.words.len() as f32 / LETTERS && letters(r.t) != letters(r.t - dt) { play.news.push(News::Cue(Cue::Tick)) }
    let k = smooth((r.t / s.seconds).clamp(0.0, 1.0));
    let (eye, look) = (Vec3::from(s.from).lerp(s.to.into(), k), Vec3::from(s.look).lerp(s.and.into(), k));
    let (eye, look) = if s.stage == Stage::Here {
        let q = Quat::from_rotation_y(r.yaw);
        let way = free(game, r.at, r.yaw, eye.to_array());
        let from = r.at + Vec3::Y * 1.2;
        let mut eye = from + (r.at + q * eye - from) * way;
        eye.y = eye.y.max(game.places.support(eye, 0.2, 1.5) + 0.3);
        (eye, r.at + q * look)
    } else { (r.stages + eye, r.stages + look) };
    let d = (look - eye).normalize_or(Vec3::NEG_Z);
    play.film.camera = Some(Camera { at: eye, yaw: toward(Vec2::new(d.x, d.z)), pitch: d.y.clamp(-1.0, 1.0).asin(), roll: 0.0, fov: LENS });
    play.film.shows_me = s.stage == Stage::Here;
    play.film.bare = true;
    true
}

/// What is heard of this frame: a film, if there is one to it and they are wanted. True if its words are not to be told
/// beside it.
pub(super) fn hears(reel: &mut Reel, news: &[News], o: &Options) {
    if !o.on(Set::Films) { return }
    for n in news { if let News::Scene { chapter, beat, at } = n && reel.waits.is_none_or(|w| w.3 != f32::MAX) { reel.waits = Some((*chapter, *beat, *at, 0.0)) } }
}

/// What is written: two bars, who speaks and what they say, and how one gets on.
pub(super) fn writes(c: &mut Canvas, reel: &Reel, o: &Options, d: &Devices) {
    let Some(r) = &reel.runs else { return };
    let s = r.shots[r.n];
    let (w, h) = (c.w, c.h);
    let bar = (h as f32 * BARS * smooth((r.now * 2.5).min(1.0))) as i32;
    let dark = [3, 3, 5, 255];
    // From one shot to the next it goes dark for a moment.
    let cross = (1.0 - r.t / CROSSES).max(1.0 - (s.seconds - r.t) / CROSSES).clamp(0.0, 1.0);
    if s.stage == Stage::Card {
        c.rect(0, 0, w, h, dark);
        let k = smooth((r.t * 1.2).min(1.0)) * smooth(((s.seconds - r.t) * 2.0).clamp(0.0, 1.0));
        c.centred(w / 2, h / 2 - 34, 1, fade(AMBER, k), s.who);
        c.centred(w / 2, h / 2 - 14, 3, fade(PALE, k), s.words);
        let long = (canvas::width(s.words) as f32 * 3.0 * k) as i32;
        c.rect(w / 2 - long / 2, h / 2 + 18, long, 1, fade(AMBER, k * 0.8));
    } else {
        if cross > 0.0 { c.rect(0, 0, w, h, fade(dark, cross)) }
        c.rect(0, 0, w, bar, dark);
        let lines = wrap(s.words, (w - 80).min(520));
        let tall = bar.max(26 + lines.len() as i32 * 13);
        c.rect(0, h - tall, w, tall, dark);
        let mut y = h - tall + 7;
        if !s.who.is_empty() { c.centred(w / 2, y, 1, AMBER, s.who) }
        y += 13;
        let mut left = (r.t * LETTERS) as usize;
        for l in &lines { let part: String = l.chars().take(left).collect(); left = left.saturating_sub(l.len()); c.text(w / 2 - canvas::width(l) / 2, y, 1, PALE, &part); y += 13 }
    }
    let words = name_buttons("{use} GOES ON   HOLD IT: SKIP", o, d);
    let x = w - canvas::width(&words) - 12;
    c.text(x, 8, 1, fade(DIM, 0.9), &words);
    if r.held > 0.12 { c.rect(x, 19, (canvas::width(&words) as f32 * (r.held / HELD).min(1.0)) as i32, 2, AMBER) }
}

// ---- The small stages ----

fn b() -> BlockModel { BlockModel::new() }

/// How many houses the city has each way, metres from one to the next, and in how many goes its windows go out.
const HOUSES: i32 = 7;
const APART: f32 = 8.0;
const GOES_OUT: i32 = 10;
fn house(x: i32, z: i32) -> Option<(Vec3, f32)> {
    // A street runs through the middle of it, toward where the sun is.
    if x == 0 { return None }
    let tall = 5.0 + 11.0 * hash3(x, z, 4) + 5.0 * (z as f32 / -HOUSES as f32 + 0.5).max(0.0);
    Some((Vec3::new(x as f32 * APART - 0.0, 0.0, z as f32 * APART), (tall / 1.6).round() * 1.6))
}
fn houses() -> impl Iterator<Item = (i32, i32, Vec3, f32)> {
    (-HOUSES / 2..=HOUSES / 2).flat_map(|x| (-4..=2).filter_map(move |z| house(x, z).map(|(at, tall)| (x, z, at, tall))))
}
/// Half as wide as a house of it is.
const HALF: f32 = 2.7;

fn city() -> BlockModel {
    let mut m = b().cube(P::Slate, [0.0, -0.25, 0.0], [90.0, 0.5, 110.0]).cube(P::Concrete, [0.0, 0.02, 0.0], [7.6, 0.04, 80.0]);
    for i in 0..18 { m = m.cube(P::Cream, [0.0, 0.05, 36.0 - i as f32 * 4.0], [0.18, 0.02, 1.8]) }
    for (x, z, at, tall) in houses() {
        let paint = [P::Brick, P::Slate, P::Concrete, P::Sage, P::Navy][(hash3(x, z, 9) * 4.99) as usize];
        m = m.cube(paint, [at.x, tall / 2.0, at.z], [HALF * 2.0, tall, HALF * 2.0]).cube(P::Iron, [at.x, tall + 0.12, at.z], [HALF * 2.0 + 0.3, 0.24, HALF * 2.0 + 0.3]);
        if hash3(x, z, 12) > 0.5 { m = m.cylinder(P::Wood, [at.x + 0.8, tall + 1.3, at.z - 0.6], [1.3, 1.5, 1.3]).cone(P::Iron, [at.x + 0.8, tall + 2.4, at.z - 0.6], [1.5, 0.7, 1.5]) }
    }
    for (i, z) in [14.0, 4.0, -6.0, -16.0].into_iter().enumerate() {
        let x = if i % 2 == 0 { 4.4 } else { -4.4 };
        m = m.segment(P::Iron, [x, 0.0, z], [x, 4.2, z], 0.10).segment(P::Iron, [x, 4.2, z], [x * 0.72, 4.3, z], 0.08);
    }
    // A car that was left with its door open.
    m.cube(P::Coral, [2.2, 0.55, 3.0], [1.5, 0.6, 3.4]).cube(P::Dark, [2.2, 1.05, 3.2], [1.3, 0.5, 1.7]).cube(P::Dark, [1.35, 0.25, 1.9], [0.25, 0.5, 0.5]).cube(P::Dark, [1.35, 0.25, 4.1], [0.25, 0.5, 0.5]).cube(P::Coral, [1.1, 0.6, 2.2], [0.7, 0.5, 0.08])
}
/// The windows of it that go out together.
fn windows(go: i32) -> BlockModel {
    let mut m = b();
    for (x, z, at, tall) in houses() {
        for storey in 0..((tall - 1.0) / 1.6) as i32 { for w in 0..3 { for (face, side) in [(0, 1.0), (1, 1.0), (1, -1.0)] {
            if hash3(x * 31 + w, z * 17 + storey, face * 3 + side as i32) < 0.45 || (hash3(x * 7 + w, z * 5 + storey, 77) * GOES_OUT as f32) as i32 != go { continue }
            let (u, y) = ((w - 1) as f32 * 1.6, 1.5 + storey as f32 * 1.6);
            let paint = if hash3(x + w, z + storey, 3) > 0.8 { P::Spark } else { P::Glow };
            m = if face == 0 { m.cube(paint, [at.x + u, y, at.z + HALF + 0.03], [0.75, 0.9, 0.04]) } else { m.cube(paint, [at.x + side * (HALF + 0.03), y, at.z + u], [0.04, 0.9, 0.75]) };
        } } }
    }
    m
}

fn booth() -> BlockModel {
    let m = b().cube(P::Lino, [0.0, -0.1, 0.4], [4.4, 0.2, 5.6]).cube(P::Sage, [0.0, 1.4, -2.3], [4.4, 2.8, 0.2]).cube(P::Sage, [-2.3, 1.4, 0.4], [0.2, 2.8, 5.6]).cube(P::Sage, [2.3, 1.4, 0.4], [0.2, 2.8, 5.6]).cube(P::Ivory, [0.0, 2.9, 0.4], [4.8, 0.2, 5.8])
        .cube(P::Iron, [0.0, 1.4, 3.3], [4.8, 2.8, 0.2]);
    // A strip of hazard along the floor, pipes along the top, the plate the switch is on, and a clock that stopped.
    let m = (0..10).fold(m, |m, i| m.cube(if i % 2 == 0 { P::Mustard } else { P::Dark }, [-1.95 + i as f32 * 0.43, 0.01, -1.75], [0.43, 0.02, 0.22]));
    m.segment(P::Copper, [-2.1, 2.55, -2.05], [2.1, 2.55, -2.05], 0.12).segment(P::Steel, [-2.1, 2.36, -2.08], [2.1, 2.36, -2.08], 0.07).segment(P::Copper, [-0.1, 2.5, -2.05], [-0.1, 1.9, -2.12], 0.10)
        .cube(P::Steel, [-0.1, 1.35, -2.16], [0.7, 1.05, 0.08]).cube(P::Dark, [-0.1, 1.35, -2.11], [0.16, 0.8, 0.04]).cube(P::Red, [0.16, 1.72, -2.11], [0.09, 0.09, 0.04]).cube(P::Mustard, [-0.1, 1.95, -2.15], [0.62, 0.12, 0.05])
        .cylinder(P::Cream, [-1.2, 2.0, -2.17], [0.5, 0.06, 0.5]).rotated([90.0, 0.0, 0.0]).cube(P::Dark, [-1.2, 2.08, -2.12], [0.03, 0.18, 0.02]).cube(P::Dark, [-1.13, 2.0, -2.12], [0.14, 0.03, 0.02])
        // The thing that copies: a chair with arms, and a hood with too many wires.
        .cube(P::Iron, [1.1, 0.25, -1.3], [0.7, 0.5, 0.7]).cube(P::Gunmetal, [1.1, 0.9, -1.72], [0.7, 1.4, 0.14]).cube(P::Steel, [0.7, 0.72, -1.25], [0.1, 0.08, 0.6]).cube(P::Steel, [1.5, 0.72, -1.25], [0.1, 0.08, 0.6])
        .cylinder(P::Steel, [1.1, 2.0, -1.35], [0.62, 0.3, 0.62]).segment(P::Dark, [1.1, 2.1, -1.35], [0.5, 2.5, -2.05], 0.06).segment(P::Dark, [1.2, 2.1, -1.3], [1.6, 2.5, -2.05], 0.06).segment(P::Coral, [1.0, 2.1, -1.4], [1.0, 2.5, -2.05], 0.04)
        // A table, two mugs, and a cake with one candle.
        .cube(P::Oak, [-1.5, 0.72, 1.0], [0.9, 0.06, 1.2]).cube(P::Iron, [-1.5, 0.35, 1.0], [0.12, 0.7, 0.12]).cylinder(P::Coral, [-1.3, 0.81, 0.7], [0.12, 0.12, 0.12]).cylinder(P::Petrol, [-1.62, 0.81, 0.62], [0.12, 0.12, 0.12]).cylinder(P::Blush, [-1.5, 0.82, 1.2], [0.36, 0.14, 0.36]).cube(P::Glow, [-1.5, 0.95, 1.2], [0.02, 0.12, 0.02])
}
fn lever() -> BlockModel { b().cube(P::Iron, [0.0, 0.0, 0.14], [0.10, 0.10, 0.30]).cube(P::Red, [0.0, 0.0, 0.34], [0.34, 0.11, 0.11]) }

/// How long the hall is, and where the last core stands in it.
const HALL: f32 = 26.0;
const LAST: Vec3 = Vec3::new(0.0, 1.2, -18.0);
fn hall() -> BlockModel {
    let mut m = b().cube(P::Gunmetal, [0.0, -0.1, -4.0], [7.0, 0.2, HALL * 2.0]).cube(P::Dark, [0.0, 4.3, -4.0], [7.0, 0.2, HALL * 2.0]).cube(P::Iron, [0.0, 2.1, -4.0 - HALL], [7.0, 4.4, 0.3]).cube(P::Concrete, [0.0, 0.5, LAST.z], [0.8, 1.0, 0.8]);
    for side in [-1.0_f32, 1.0] {
        m = m.cube(P::Dark, [side * 3.3, 2.1, -4.0], [0.2, 4.4, HALL * 2.0]);
        for shelf in 0..5 {
            let y = 0.55 + shelf as f32 * 0.75;
            m = m.cube(P::Steel, [side * 2.75, y, -4.0], [0.8, 0.05, HALL * 2.0 - 0.4]);
            for i in 0..62 {
                let z = HALL - 4.9 - i as f32 * 0.82;
                let paint = match (hash3(i, shelf, side as i32) * 10.0) as i32 { 0 => P::Spark, 1 | 2 => P::Glow, 3 => P::Iron, _ => P::Aether };
                m = m.shard(paint, [side * 2.6, y + 0.21, z], [0.17, 0.34, 0.17]);
            }
        }
        for i in 0..9 { m = m.cube(P::Iron, [side * 2.34, 2.1, 20.0 - i as f32 * 6.0], [0.08, 4.2, 0.10]) }
    }
    m
}

fn road() -> BlockModel {
    let mut m = b().cube(P::Porcelain, [0.0, -0.3, -6.0], [70.0, 0.5, 90.0]).cube(P::Slate, [0.0, -0.03, -6.0], [5.0, 0.08, 90.0]);
    for i in 0..20 { m = m.cube(P::Cream, [0.0, 0.02, 30.0 - i as f32 * 4.2], [0.14, 0.02, 1.5]) }
    for i in 0..9 {
        let (z, side) = (22.0 - i as f32 * 8.0, if i % 2 == 0 { 1.0 } else { -1.0 });
        m = m.segment(P::Wood, [4.2, -0.1, z], [4.3, 6.0, z], 0.16).cube(P::Wood, [4.3, 5.5, z], [1.9, 0.12, 0.12]).segment(P::Dark, [3.5, 5.5, z], [3.5, 5.0, z - 4.0], 0.03).segment(P::Dark, [3.5, 5.0, z - 4.0], [3.5, 5.5, z - 8.0], 0.03);
        let (x, r) = (side * (7.0 + 5.0 * hash3(i, 2, 2)), hash3(i, 5, 5));
        m = m.segment(P::Walnut, [x, -0.1, z], [x + 0.3, 3.0 + r, z + 0.2], 0.28).segment(P::Walnut, [x + 0.25, 2.2, z], [x + 1.5, 3.9 + r, z + 0.5], 0.13).segment(P::Walnut, [x + 0.2, 1.8, z], [x - 1.1, 3.4 + r, z - 0.4], 0.12);
    }
    for i in 0..26 { let (x, z) = (hash3(i, 1, 8) * 40.0 - 20.0, hash3(i, 2, 8) * 70.0 - 42.0); if x.abs() > 4.5 { m = m.ball(P::Porcelain, [x, -0.15, z], [2.6, 0.7, 2.2]) } }
    m
}

fn throne() -> BlockModel {
    let mut m = b().cube(P::Dark, [0.0, -0.2, 0.0], [44.0, 0.4, 44.0]);
    for i in 0..190 {
        let (a, r) = (i as f32 * 2.4, 1.9 + 0.30 * (i as f32).sqrt() * 1.5);
        let big = 0.16 + 0.12 * hash3(i, 4, 1);
        m = m.shard(match i % 5 { 0 => P::Glow, 1 => P::Spark, _ => P::Aether }, [a.sin() * r, big * 0.9, a.cos() * r], [big, big * 1.8, big]);
    }
    // What it sits before: an arch of everything that ever had a lamp in it.
    for i in 0..13 {
        let a = i as f32 / 12.0 * std::f32::consts::PI;
        let (x, y) = (a.cos() * 3.6, a.sin() * 5.2);
        m = m.cube([P::Iron, P::Rust, P::Steel][i % 3], [x, y, -1.8], [0.9, 0.8, 0.7]).rotated([0.0, 0.0, a.to_degrees() + 11.0]).cube(if i % 2 == 0 { P::Coral } else { P::Mustard }, [x * 0.97, y * 0.97, -1.36], [0.35, 0.35, 0.12]);
    }
    m
}

/// Puts the stage of the shot that is on before the eye, and what moves on it.
pub fn show(time: Res<Time>, mut play: ResMut<Play>, mut easel: ResMut<Easel>, mut meshes: ResMut<Assets<Mesh>>, mut fx: ResMut<super::fx::Fx>) {
    let Play { reel, shines, .. } = &mut *play;
    let Reel { runs: Some(r), bodies, .. } = reel else { return };
    let (s, now, dt) = (r.shots[r.n], time.elapsed_secs(), time.delta_secs().min(0.05));
    let k = s.acts.0 + (s.acts.1 - s.acts.0) * (r.t / s.seconds).clamp(0.0, 1.0);
    let o = r.stages;
    let bodies = bodies.get_or_insert_with(|| Bodies { marrow: bodies::marrow(), other: bodies::person(3, 2), collector: bodies::of(Kind::Collector, 0), folk: (0..5).map(|i| bodies::person(i, u32::from(i) + 2)).collect() });
    let (easel, meshes) = (&mut *easel, &mut *meshes);
    let mut stands = |name: &str, m: fn() -> BlockModel| easel.put(meshes, key(("stage", name)), key(("stage", name)), Transform::from_translation(o), m);
    let mut shine = |at: [f32; 3], rgb: [f32; 3], power: f32, reach: f32| if power > 0.01 { shines.push(Shine { at: o + Vec3::from(at), rgb, power, reach }) };
    match s.stage {
        Stage::Card => {}
        Stage::Here => if let Some(what) = r.again.and_then(|n| CHAPTERS.get(usize::from(n))).map(|c| c.scene) {
            let at = Transform::from_translation(r.at).with_rotation(Quat::from_rotation_y(r.yaw + std::f32::consts::PI));
            if what == Scene::Marrow { easel.put(meshes, key("again"), key("marrow stands"), at, || bodies.marrow.still(&bodies::stands())) } else { easel.put(meshes, key("again"), key(("scene", what)), at, || super::props::scene(what)) }
            shines.push(Shine { at: r.at + Quat::from_rotation_y(r.yaw) * Vec3::new(0.5, 2.0, 1.2), rgb: [1.0, 0.74, 0.40], power: 0.7, reach: 12.0 });
        },
        Stage::City | Stage::Morning => {
            stands("city", city);
            // By day there is light everywhere; going, it goes from the sun, and coming it comes from there.
            let day = if s.stage == Stage::City { 1.0 - k } else { k };
            for go in 0..GOES_OUT { if (go as f32 + 0.5) / GOES_OUT as f32 <= day { easel.light(meshes, key(("window", go)), key(("window", go)), Transform::from_translation(o), || windows(go)) } }
            let sun = Vec3::new(0.0, if s.stage == Stage::City { 13.0 } else { -3.0 + 16.0 * k }, -46.0);
            let big = if s.stage == Stage::City { 13.0 * (0.12 + 0.88 * day) * f32::from(u8::from(day > 0.02)) } else { 15.0 };
            if big > 0.0 { easel.light(meshes, key("stage sun"), key("stage sun"), Transform::from_translation(o + sun).with_scale(Vec3::splat(big)), || (0..12).fold(b(), |m, i| m.cube(P::Glow, [0.0; 3], [0.9914, 0.1305, 0.03]).rotated([0.0, 0.0, i as f32 * 15.0]))) }
            shine([0.0, 20.0, -26.0], [1.0, 0.62, 0.30], 16.0 * day, 90.0);
            shine([0.0, 9.0, 4.0], [1.0, 0.72, 0.42], 5.0 * day, 50.0);
            shine([-14.0, 16.0, 24.0], [0.55, 0.62, 1.0], 2.4 + 3.0 * day, 70.0);
            // Those who stand in the street and look.
            for (i, f) in bodies.folk.iter().enumerate() {
                let at = Vec3::new([-1.3, 0.0, 1.2, -2.6, 2.4][i], 0.04, [7.4, 6.6, 7.2, 5.0, 8.6][i]);
                easel.put(meshes, key(("folk", i)), key(("folk", i)), Transform::from_translation(o + at).with_rotation(Quat::from_rotation_y([0.1, 0.0, -0.1, 0.2, -0.2][i])), || f.still(&bodies::looks_up()));
            }
        }
        Stage::Booth => {
            stands("booth", booth);
            // Up at nought, down at one; the hand goes with it.
            let down = smooth(((k - 0.45) / 0.35).clamp(0.0, 1.0));
            easel.put(meshes, key("lever"), key("lever"), Transform::from_translation(o + Vec3::new(-0.1, 1.35, -2.1)).with_rotation(Quat::from_rotation_x(-0.75 + 1.5 * down)), lever);
            let frame = (down * 8.0) as i32;
            let high = frame as f32 / 8.0;
            // In the photograph the one who pulls it looks into the camera.
            let posed = s.acts == (0.0, 0.0) && s.who.is_empty();
            if posed { easel.put(meshes, key("puller"), key("posed"), Transform::from_translation(o + Vec3::new(-0.78, 0.0, -1.72)).with_rotation(Quat::from_rotation_y(std::f32::consts::PI)), || bodies.marrow.still(&bodies::stands().set(ARM_L, 0.0, 0.0, -1.75).set(FORE_L, 0.0, 0.0, -0.1).set(HEAD, 0.05, 0.0, 0.10))) }
            else { easel.put(meshes, key("puller"), key(("puller", frame)), Transform::from_translation(o + Vec3::new(-0.28, 0.0, -1.35)), || bodies.marrow.still(&bodies::stands().set(ARM_R, 2.05 - 0.95 * high, 0.15, 0.0).set(FORE_R, 0.10 + 0.25 * high, 0.0, 0.0).set(HEAD, 0.1 - 0.3 * high, 0.25, 0.0))) }
            easel.put(meshes, key("copy"), key("copy"), Transform::from_translation(o + Vec3::new(1.1, 0.03, -1.22)).with_rotation(Quat::from_rotation_y(std::f32::consts::PI)), || bodies.other.still(&bodies::sits()));
            let burns = if down > 0.9 { 0.10 } else { 1.0 };
            shine([0.0, 2.5, 0.2], [1.0, 0.82, 0.55], 1.5 * burns, 9.0);
            shine([0.2, 1.75, -1.7], [1.0, 0.16, 0.10], 0.22 + 0.45 * (1.0 - burns), 4.0);
            shine([1.1, 1.75, -1.0], [0.4, 1.0, 0.9], 0.25, 3.0);
        }
        Stage::Hall => {
            stands("hall", hall);
            // The one too many: a little one, and not the colour of the others.
            if k > 0.05 { easel.light(meshes, key("new core"), key("new core"), Transform::from_translation(o + LAST + Vec3::Y * (0.12 * (now * 1.6).sin())).with_rotation(Quat::from_rotation_y(now * 0.8)).with_scale(Vec3::splat(0.2 + 0.8 * k)), || b().shard(P::Glow, [0.0; 3], [0.34, 0.62, 0.34]).shard(P::Coral, [0.0, -0.02, 0.0], [0.40, 0.3, 0.40])) }
            shine([0.0, 1.6, LAST.z + 1.0], [1.0, 0.72, 0.36], 1.8 * k, 12.0);
            for z in [12.0, 2.0, -8.0, -20.0] { shine([0.0, 2.2, z], [0.4, 0.95, 0.9], 0.62 + 0.10 * (now * 0.9 + z).sin(), 11.0) }
        }
        Stage::Road => {
            stands("road", road);
            // South is away from the eye, and a walk is made of eight pictures.
            let home = s.look[2] > -1.0 && s.from[2] > 5.0 && s.and[2] > -4.0;
            let z = -11.0 * k;
            let (frame, turn) = ((now * 7.0) as i32 % 8, if home { std::f32::consts::PI } else { 0.0 });
            let at = Vec3::new(0.0, 0.02, if home { z + 3.0 + 9.0 * k } else { z });
            easel.put(meshes, key("walker"), key(("walker", frame)), Transform::from_translation(o + at).with_rotation(Quat::from_rotation_y(turn)), || bodies.marrow.still(&super::actors::stride(frame as f32 / 8.0 * std::f32::consts::TAU, 1.7, bodies::stands().set(ARM_L, 0.9, 0.0, -0.1).set(FORE_L, 0.5, 0.0, 0.0), 0.6)));
            shine([0.35 * if home { -1.0 } else { 1.0 }, 1.3, at.z + if home { 0.6 } else { -0.6 }], [1.0, 0.72, 0.36], 1.5 + 0.1 * (now * 8.0).sin(), 13.0);
            shine([-8.0, 12.0, 6.0], [0.5, 0.6, 1.0], 2.6, 46.0);
            // It snows, if that is what it is.
            for i in 0..3 { fx.mote(o + Vec3::new(hash3((now * 90.0) as i32, i, 1) * 14.0 - 7.0, 4.0 - i as f32, hash3((now * 90.0) as i32, i, 2) * 20.0 - 14.0), [0.5, 0.55, 0.65], dt * 30.0) }
        }
        Stage::Throne => {
            stands("throne", throne);
            let high = 1.9 / Kind::Collector.facts().tall * 1.8;
            easel.put(meshes, key("collects"), key("collects"), Transform::from_translation(o).with_rotation(Quat::from_rotation_y(std::f32::consts::PI + 0.06 * (now * 0.5).sin())).with_scale(Vec3::splat(high.max(1.0))), || bodies.collector.still(&bodies::holds()));
            for i in 0..14 {
                let a = i as f32 / 14.0 * std::f32::consts::TAU + now * 0.35;
                let at = Vec3::new(a.sin() * 2.2, 2.3 + 0.5 * (a * 2.0 + now).sin() + k, a.cos() * 2.2);
                easel.light(meshes, key(("circles", i)), key("circles"), Transform::from_translation(o + at).with_rotation(Quat::from_rotation_y(-a)), || b().shard(P::Glow, [0.0; 3], [0.16, 0.30, 0.16]));
            }
            shine([0.0, 1.0, 2.6], [0.4, 1.0, 0.9], 1.5, 12.0);
            shine([0.0, 4.4, -0.6], [1.0, 0.6, 0.25], 1.3 + 0.9 * k, 12.0);
            shine([-5.0, 3.0, 6.0], [0.5, 0.45, 1.0], 1.0, 16.0);
        }
    }
}
