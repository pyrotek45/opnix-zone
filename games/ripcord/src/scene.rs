//! What the city and its battles look like: people, tops, dishes, light, and where one looks from.

use crate::{
    arenas::{ARENAS, Feature, planet},
    battle::{Battle, End, Stage, Stuff, Top, What, Who},
    below,
    city::{self, CITY, DISH_Y},
    doings,
    folk::{self, FOLK, HOMES},
    kit::{Build, RADIUS},
    life::{self, Body, Holds, Life, Wear},
    build,
    models::{self, put_part, put_top, rim},
    pages::{self, Pages},
    parts::Slot,
    pilot::Mind,
    purse,
    rules::{Rare, Twist},
    story,
    town::{Event, Town, stand},
    walker::Does,
};
use bevy::math::Vec3Swizzles;
use oz_arcade::{
    easel::{Air, facing},
    prelude::*,
    robot::{self, Stance},
    sky::{fbm, stars, step},
    sparks::Spark,
};
use oz_core::robot::face;
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

/// Where single things are looked at, out of the town's way.
const STAGE: Vec3 = Vec3::new(0.0, 150.0, 60.0);
/// Robots drawn with all their joints; the rest are one shape each.
const FULL: usize = 22;
/// Nobody beyond this is drawn at all.
const SIGHT: f32 = 75.0;
/// How fast a top with all its spin turns, radians a second. (Faster would look slower.)
const WHIRL: f32 = 26.0;

/// The color of what Pip lost.
pub const SPRING: Vec3 = Vec3::new(0.45, 1.0, 0.85);

const SUN: Vec3 = Vec3::new(-0.62, 0.30, -0.72);

fn evening(d: Vec3) -> Vec3 {
    let low = Vec3::new(0.95, 0.34, 0.24).lerp(Vec3::new(0.26, 0.13, 0.34), step(-0.6, 0.9, -d.dot(SUN.normalize())));
    let high = Vec3::new(0.035, 0.05, 0.17);
    let below = Vec3::new(0.10, 0.07, 0.14);
    let c = if d.y >= 0.0 { low.lerp(high, d.y.powf(0.45)) } else { low.lerp(below, step(0.0, 0.25, -d.y)) };
    let cloud = if d.y > 0.02 { step(0.45, 0.8, fbm(Vec3::new(d.x, 0.0, d.z) / (d.y + 0.16) * Vec3::new(1.0, 1.0, 2.0), 17, 5)) * step(0.02, 0.2, d.y) } else { 0.0 };
    let k = d.dot(SUN.normalize()).max(0.0);
    c.lerp(Vec3::new(0.75, 0.25, 0.32), cloud * 0.45) + stars(d, 0.02) * step(0.25, 0.7, d.y) * 0.8 + Vec3::new(1.0, 0.5, 0.25) * (step(0.9976, 0.9982, k) * 7.0 + k.powf(24.0) * 0.45)
}

fn air() -> Air {
    Air { name: "whirl city".into(), sky: evening, sun_from: SUN, sun: Vec3::new(1.0, 0.52, 0.34), lux: 4_200.0, fill: 4.2, fog: Vec3::new(0.21, 0.11, 0.20), fog_far: 190.0, shadow_far: 60.0 }
}

/// A piece of a burst top on its way.
struct Bit {
    part: crate::parts::Id,
    at: Vec3,
    vel: Vec3,
    turn: Vec3,
    age: f32,
}

#[derive(Resource, Default)]
pub struct Scene {
    made: bool,
    pub time: f32,
    /// How far each top has turned, by battle and seat.
    spins: HashMap<(u32, usize), f32>,
    bits: Vec<Bit>,
    cam: Option<Transform>,
    shake: f32,
    /// How a script looks at things instead of a player; see [`filmed`].
    pub film: Vec<f32>,
    /// When it began to.
    pub film_from: f32,
    /// A battle for the title to look at.
    pub demo: Option<(Battle, Vec<Mind>)>,
    /// Bolts that are still seen: from, to, left.
    bolts: Vec<(Vec3, Vec3, f32, Vec3)>,
    /// Numbers in the air: where, what, color, age.
    pub pops: Vec<(Vec3, String, Vec3, f32)>,
    pub life: Life,
    /// How far the last blows threw the camera, and how they drew it nearer.
    kick: Vec3,
    punch: f32,
    /// Scratches that still glow in a dish: where, along what, how long.
    marks: Vec<(Vec3, Quat, f32)>,
    /// How much every top had left a moment ago, for the numbers.
    had: HashMap<(u32, usize), f32>,
    /// Lost since the last number was shown, and how long ago it began.
    lost: HashMap<(u32, usize), (f32, f32)>,
    /// How long it still rains paper, and where.
    party: (f32, Vec3),
    /// Whether the numbers that fly off are wanted.
    numbers: bool,
    /// The view widens for whoever runs.
    hurry: f32,
}

/// Where a battle's floor plane is in the world, leaning if it leans.
pub fn ground(b: &Battle) -> Transform {
    let c = CITY.dishes[b.site as usize % CITY.dishes.len()];
    let tilt = b.arena().features.iter().any(|f| matches!(f, Feature::Tilt { .. }));
    let lean = if tilt { b.arena().lean(b.clock) * 0.035 } else { Vec2::ZERO };
    Transform::from_xyz(c.x, DISH_Y, c.y).with_rotation(Quat::from_euler(EulerRot::XYZ, lean.y, 0.0, -lean.x))
}
/// A place in a dish, so high over its floor.
fn on(b: &Battle, p: Vec2, up: f32) -> Vec3 {
    let a = b.arena();
    let r = p.length();
    // Beyond the rim it falls onto the apron.
    let y = if r <= a.radius { a.floor(r) } else { (rim(a) - (r - a.radius) * 1.1).max(0.13 - DISH_Y) };
    ground(b).transform_point(Vec3::new(p.x, y + up, p.y))
}

/// The page the camera leaves the town for.
fn staged(shell: &Shell, s: &Pages) -> bool {
    match shell.page() {
        Some(Page::Game(pages::START | pages::PICK | pages::REVEAL | pages::TALE)) => true,
        Some(Page::Game(pages::BAG)) => s.tab == 0,
        Some(Page::Game(pages::RESULT)) => false,
        _ => false,
    }
}

pub fn draw(mut s: ResMut<Scene>, r: Res<Town>, mut p: ResMut<Pages>, room: Res<Room>, shell: Res<Shell>, profile: Res<Profile>, mut easel: ResMut<Easel>, mut sparks: ResMut<Sparks>, mut hud: ResMut<Hud>, settings: Res<Settings>, time: Res<Time>, mut me: Local<Option<crate::walker::Walker>>) {
    let s = &mut *s;
    let easel = &mut *easel;
    let sparks = &mut *sparks;
    let dt = time.delta_secs().min(0.1);
    if !s.made {
        s.made = true;
        robot::shapes(easel);
        models::shapes(easel);
        build::shapes(easel);
        life::shapes(easel);
        build::town(easel);
        easel.corners = true;
        easel.air = Some(air());
    }
    s.time += dt;
    s.numbers = settings.on("numbers");
    s.shake = (s.shake - dt * 2.6).max(0.0);
    s.kick *= (-dt * 11.0).exp();
    s.punch *= (-dt * 6.0).exp();
    for m in &mut s.marks {
        m.2 -= dt;
    }
    s.marks.retain(|m| m.2 > 0.0);
    p.age += dt;
    let shaking = settings.get("shake");
    let playing = room.playing();
    // ---- The title's own battle -----------------------------------------------------------------
    if playing {
        s.demo = None;
    } else {
        let over = s.demo.as_ref().is_none_or(|d| d.0.over() && d.0.t > 3.0);
        if over {
            let n = (s.time * 7.0) as u64 + 3;
            let card = |k: u64| folk::card_like(26, HOMES[((n + k * 3) % 8) as usize], n * 7 + k, true);
            s.demo = Some((Battle::new(0, crate::arenas::GRAND, crate::battle::Kind::Open, (0..4).map(|k| (Who::Bot((n % 40) as u8 + k), card(k as u64), k)).collect(), n), (0..4).map(|k| Mind::new(0.8, n + k)).collect()));
            s.spins.clear();
        }
        if let Some((b, minds)) = &mut s.demo {
            for (i, m) in minds.iter_mut().enumerate() {
                let (h, press) = m.hands(b, i, dt);
                b.tops[i].hands = h;
                if let Some(x) = press { b.press(i, x) }
            }
            let was = b.log.last().map_or(0, |l| l.0);
            b.step(dt);
            let fresh: Vec<_> = b.log.iter().filter(|l| l.0 > was).map(|l| l.1).collect();
            let b = b.clone();
            for fx in fresh {
                happen(s, &b, 0, fx, sparks, None);
            }
        }
    }
    let demo = s.demo.as_ref().map(|d| (0u32, d.0.clone()));
    let battles: Vec<(u32, &Battle)> = if let Some((id, b)) = &demo { vec![(*id, b)] } else { r.all.battles.iter().map(|(id, b)| (*id, b)).collect() };
    let mine = if playing { r.mine(room.me) } else { None };
    if playing {
        for (n, fx) in &r.fx {
            if let Some((id, b)) = r.all.battles.get(*n) {
                happen(s, b, *id, *fx, sparks, mine.filter(|m| m.0 == *n).map(|m| m.1));
            }
        }
    }
    // ---- Where one looks from ---------------------------------------------------------------------
    let stage = staged(&shell, &p);
    let watched = mine.map(|(b, i)| (b, Some(i))).or_else(|| r.watch.and_then(|site| r.at(site)).map(|b| (b, None)));
    let mut wide = 0.0;
    let want = if stage {
        wide = -30.0;
        on_stage(s, easel, &p, &profile, &shell, sparks)
    } else if !playing {
        // Round the great dish, low, the town behind it.
        let a = s.time * 0.09 + 2.2;
        let from = Vec3::new(a.sin() * 9.5, 5.2 + (s.time * 0.17).sin() * 0.8, a.cos() * 9.5);
        let look = Vec3::new(0.0, 0.9, 0.0);
        let aside = (look - from).normalize().cross(Vec3::Y) * -2.6;
        Transform::from_translation(from).looking_at(look + aside, Vec3::Y)
    } else if let Some((b, i)) = watched {
        let b = &r.all.battles[b].1;
        dish_view(b, i, &r, b.arena().radius, &mut wide)
    } else {
        let w = me.get_or_insert_with(|| r.me.clone());
        let back = w.back;
        *w = r.me.clone();
        w.back = back;
        w.eye(dt)
    };
    let filmed = if s.film.is_empty() { None } else { filmed(s, easel, &battles, &mut wide) };
    let want = filmed.unwrap_or(want);
    let smooth = watched.is_some() && !stage && filmed.is_none();
    let eye = match s.cam {
        Some(was) if smooth && was.translation.distance(want.translation) < 40.0 => {
            let k = 1.0 - (-dt * 7.0).exp();
            Transform::from_translation(was.translation.lerp(want.translation, k)).with_rotation(was.rotation.slerp(want.rotation, k))
        }
        _ => want,
    };
    s.cam = Some(eye);
    let jolt = s.shake * s.shake * shaking * 0.05;
    let kick = s.kick * shaking;
    let wobble = Vec3::new((s.time * 61.0).sin(), (s.time * 53.0 + 1.0).sin(), (s.time * 47.0 + 2.0).sin()) * jolt;
    easel.eye = eye * Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, wobble.x * 0.4, wobble.y * 0.4, wobble.z * 0.3)).with_translation(wobble);
    easel.eye.translation += kick;
    // (Sideways it rolls a little too.)
    easel.eye.rotate_local_z(kick.dot(*easel.eye.right()) * 0.10);
    let hurry = if playing && watched.is_none() && !stage { ((r.me.vel.xz().length() - 6.0) * 2.4).clamp(0.0, 9.0) } else { 0.0 };
    s.hurry += (hurry - s.hurry) * (1.0 - (-dt * 5.0).exp());
    easel.wider = wide - s.punch * 7.0 * shaking.min(1.0) + s.hurry;
    easel.dim = if mine.is_some() { (r.since * 3.0).clamp(0.05, 1.0) } else { 1.0 };
    // ---- Dishes and what goes on in them -------------------------------------------------------------
    let from = easel.eye.translation;
    let deep = below::is(from.xz());
    let air = if deep { below::air() } else { air() };
    if easel.air.as_ref().is_none_or(|a| a.name != air.name) {
        easel.air = Some(air);
    }
    let profile = &*profile;
    if playing {
        easel.dim *= 1.0 - (r.dark * 1.6).min(1.0);
        glad(s, &r, sparks);
        finds(easel, sparks, &r, profile, s.time, from, dt);
    }
    below::draw(easel, sparks, s.time, from, dt, playing && story::choice(profile) == Some(story::Fate::Wakes));
    for (n, c) in CITY.dishes.iter().enumerate() {
        if battles.iter().any(|b| b.1.site as usize == n) {
            continue;
        }
        if below::is(*c) != deep {
            continue;
        }
        let kind = r.queue(n as u8).map_or(if n == 0 { crate::arenas::GRAND as usize } else { (n * 3 + 1) % 8 }, |q| q.arena as usize);
        easel.put(&format!("dish{kind}"), Transform::from_xyz(c.x, DISH_Y, c.y), Paint::Own);
        let hue = if (1..7).contains(&n) { HOMES[n - 1].color() } else { Vec3::new(1.0, 0.7, 0.35) };
        easel.lamp(Vec3::new(c.x, 3.2, c.y), hue.lerp(Vec3::ONE, 0.35), 700.0, 14.0);
        if r.queue(n as u8).is_some() {
            let off = sparks.way() * 1.5;
            sparks.add(Spark { at: Vec3::new(c.x, 0.8, c.y) + off, vel: Vec3::Y * 1.4, color: Vec3::new(1.0, 0.7, 0.2), size: 0.05, life: 1.0, ..default() });
        }
    }
    for (id, b) in &battles {
        battle(s, easel, sparks, *id, b, &r, from, dt);
    }
    bits(s, easel, sparks, dt);
    for (at, turn, left) in &s.marks {
        let k = (left / MARK_SECONDS).powi(2);
        easel.put_light("cube", Transform::from_translation(*at).with_rotation(*turn).with_scale(Vec3::new(0.018, 0.004, 0.22 + 0.1 * k)), Paint::Haze(Vec3::new(1.0, 0.30 + 0.4 * k, 0.08 + 0.3 * k) * k * 1.6));
    }
    party(s, sparks, dt);
    if playing && watched.is_none() {
        // Dust under whoever runs or comes down.
        let fast = r.me.vel.xz().length();
        let foot = r.me.at + Vec3::Y * 0.06;
        if r.me.landed {
            sparks.puff(foot, Vec3::splat(0.10), 9, 0.22);
            s.shake = s.shake.max(0.25);
        } else if fast > 7.5 && r.me.at.y <= 0.0 && sparks.rng.chance(dt * 22.0) {
            sparks.puff(foot - r.me.vel * 0.04, Vec3::splat(0.07), 1, 0.16);
        }
    }
    for (a, b, left, hue) in &mut s.bolts {
        *left -= dt;
        sparks.bolt(*a, *b, *hue, 0.07 * (*left * 6.0).min(1.0));
    }
    s.bolts.retain(|b| b.2 > 0.0);
    for x in &mut s.pops {
        x.3 += dt;
        x.0.y += dt * 0.7;
    }
    s.pops.retain(|x| x.3 < 1.1);
    for (at, words, ink, age) in &s.pops {
        if let Some(q) = hud.find(&easel.eye, easel.fov, *at) {
            hud.write(At::Share(q), Vec2::ZERO, 21.0 + (0.15 - age).max(0.0) * 80.0, *ink, (1.1 - age).min(0.5) * 2.0, words.clone(), true);
        }
    }
    if stage || s.film.first() == Some(&3.0) {
        return;
    }
    // ---- People -------------------------------------------------------------------------------------
    let mut all: Vec<Body> = Vec::new();
    let plain = |at, yaw, pose, hue| Body { at, yaw, pose, hue, wear: Wear::Nothing, holds: Holds::Nothing };
    for n in 0..FOLK {
        let f = if playing { r.folk[n] } else { continue };
        let at = Vec3::new(f.at.x, 0.0, f.at.y);
        if at.distance(from) < SIGHT {
            all.push(Body { wear: life::dress(n as u8), ..plain(at, f.yaw, stance(f.does.unwrap_or(Does::Walks), f.stride, f.pace, s.time + n as f32), folk::coat(n as u8)) });
        }
    }
    if playing {
        for (id, q) in &r.others {
            all.push(plain(q.at, q.yaw, stance(q.does, q.stride, q.pace, s.time), room.color(*id)));
        }
        let own = r.me.pose(mine.map(|(b, i)| does(&r.all.battles[b].1, i)), 1);
        all.push(plain(own.at, own.yaw, stance(own.does, own.stride, own.pace, s.time), room.color(room.me)));
    } else if let Some((_, b)) = &demo {
        for i in 0..b.tops.len() {
            let at = stand(b, i);
            let c = CITY.dishes[0];
            all.push(plain(Vec3::new(at.x, 0.0, at.y), (at.x - c.x).atan2(at.y - c.y), stance(does(b, i), 0.0, 0.0, s.time + i as f32), if i == 0 { room.color(room.me) } else { HOMES[i * 3 % 8].color() }));
        }
        for k in 0..12 {
            let a = k as f32 / 12.0 * TAU + 0.35;
            let at = Vec2::from_angle(a) * (7.4 + (k % 3) as f32 * 0.6);
            all.push(Body { wear: life::dress(k * 5), ..plain(Vec3::new(at.x, 0.0, at.y), at.x.atan2(at.y), stance(if k % 3 == 0 { Does::Cheers } else { Does::Walks }, 0.0, 0.0, s.time + k as f32), folk::coat(k * 5)) });
        }
    }
    let near: Vec<Vec3> = all.iter().map(|b| b.at).collect();
    let town = if playing { r.t } else { s.time + 40.0 };
    life::people(&mut all, town, s.time, from, SIGHT);
    if !deep {
        s.life.draw(easel, sparks, town, s.time, from, &near, dt);
    } else {
        s.life.sounds.clear();
    }
    // (Nobody stands in the lens.)
    all.retain(|b| b.at.xz().distance(from.xz()) > 0.7 || (b.at.y + 1.0 - from.y).abs() > 1.4);
    // Those in view and near are drawn whole.
    let ahead = easel.eye.forward();
    let worth = |b: &Body| b.at.distance(from) + if (b.at + Vec3::Y - from).dot(*ahead) < 0.0 { 100.0 } else { 0.0 };
    all.sort_by(|a, b| worth(a).total_cmp(&worth(b)));
    for (i, b) in all.iter().enumerate() {
        let Body { at, yaw, pose, hue, .. } = b;
        let place = Transform::from_translation(*at).with_rotation(Quat::from_rotation_y(*yaw));
        if i < FULL && at.distance(from) < 34.0 {
            let hands = robot::draw(easel, place, pose, *hue);
            life::put(easel, b, robot::crown(place, pose), hands);
        } else {
            // (A little up and down, or they would seem to slide.)
            let place = place * Transform::from_xyz(0.0, (pose.hip - oz_core::robot::HIP) * 1.6, 0.0).with_rotation(Quat::from_rotation_z(pose.legs[0].0 * 0.06));
            easel.put("far one", place, Paint::Tint(*hue * 0.8 + 0.06));
            easel.put_light("far face", place, Paint::Light(hue.lerp(Vec3::ONE, 0.3) * 1.3));
        }
    }
    // ---- The street -----------------------------------------------------------------------------------
    for (at, arm) in &CITY.lamps {
        let p = (*at + *arm * 1.3).extend(4.0).xzy();
        if p.distance(from) < 45.0 {
            let hidden = CITY.dishes[city::HIDDEN..city::TOWN].iter().enumerate().any(|(n, d)| d.distance(*at) < city::room(city::HIDDEN + n) + 9.0);
            if hidden {
                easel.lamp((*at + *arm * 0.7).extend(2.4).xzy(), build::GREEN, 230.0, 9.0);
            } else {
                easel.lamp(p, Vec3::new(1.0, 0.66, 0.34), 620.0, 16.0);
            }
        }
    }
    for shop in &CITY.shops {
        let p = Vec3::new(shop.door.x, 2.6, shop.door.y);
        easel.lamp(p, shop.kind.color().lerp(Vec3::ONE, 0.2), 800.0, 15.0);
    }
    for (_, at, open) in &r.crates {
        let p = Vec3::new(at.x, 0.0, at.y);
        if playing && p.distance(from) < SIGHT {
            easel.put(if *open { "empty crate" } else { "crate" }, Transform::from_translation(p).with_rotation(Quat::from_rotation_y(at.x)), Paint::Own);
            if !open {
                easel.lamp(p + Vec3::Y * 1.2, Vec3::new(1.0, 0.7, 0.25), 180.0, 6.0);
                if sparks.rng.chance(0.15) {
                    let off = sparks.way() * 0.5;
                    sparks.add(Spark { at: p + Vec3::Y * 0.7 + off, vel: Vec3::Y * 0.7, color: Vec3::new(1.0, 0.75, 0.3), size: 0.035, life: 1.1, ..default() });
                }
            }
        }
    }
}

/// How long a scratch glows.
const MARK_SECONDS: f32 = 2.6;

/// It rains colored paper on whoever won.
/// Good news is thrown into the air around whoever got it.
fn glad(s: &mut Scene, r: &Town, sparks: &mut Sparks) {
    let at = r.me.at;
    for e in &r.events {
        match e {
            Event::Spring(..) => {
                sparks.burst(at + Vec3::Y * 0.9, SPRING, 26, 3.4);
                sparks.hoop(at + Vec3::Y * 0.1, Vec3::Y, SPRING, 1.8, 0.5);
                s.punch = s.punch.max(0.3);
            }
            Event::Found(_) | Event::Watched(_) | Event::Brought(_) | Event::Thanked(_) | Event::Paid(_) => {
                // Coins, as a fountain.
                for _ in 0..34 {
                    let side = sparks.way() * 1.7;
                    let up = sparks.rng.range(3.2, 5.6);
                    sparks.add(Spark { at: at + Vec3::Y * 1.2, vel: Vec3::new(side.x, up, side.z), color: Vec3::new(1.0, 0.72, 0.2) * 1.3, size: 0.06, life: 1.1, fall: 9.0, ..default() });
                }
                s.shake = s.shake.max(0.2);
                if !matches!(e, Event::Found(_) | Event::Watched(_)) {
                    s.party = (2.4, at);
                }
            }
            Event::Rank(_) | Event::Court(_) => {
                sparks.hoop(at + Vec3::Y * 0.1, Vec3::Y, Vec3::new(0.7, 0.55, 1.0), 4.0, 0.9);
                s.party = (3.2, at);
            }
            _ => {}
        }
    }
}

/// Lost springs, the cord in the canal, and where a parcel has to go.
fn finds(easel: &mut Easel, sparks: &mut Sparks, r: &Town, p: &Profile, t: f32, from: Vec3, dt: f32) {
    let mut lamps = 0;
    for (n, (at, high)) in CITY.springs.iter().enumerate() {
        let c = Vec3::new(at.x, high + 0.55 + (t * 2.2 + n as f32).sin() * 0.08, at.y);
        let far = c.distance(from);
        if far > 48.0 || doings::sprung(p, n) {
            continue;
        }
        easel.put_light("spring", Transform::from_translation(c).with_rotation(Quat::from_rotation_y(t * 2.6 + n as f32) * Quat::from_rotation_z(0.3)), Paint::Light(SPRING * 0.9));
        if far < 20.0 && lamps < 2 {
            lamps += 1;
            easel.lamp(c, SPRING, 160.0, 5.0);
        }
        if sparks.rng.chance((dt * 4.0).min(1.0)) {
            let off = sparks.way() * 0.3;
            sparks.add(Spark { at: c + off, vel: Vec3::Y * 0.5, color: SPRING * 0.9, size: 0.03, life: 0.9, ..default() });
        }
    }
    if let Some(job) = &r.job {
        // A pillar of blue light over whoever waits: to be seen over the roofs.
        let c = Vec3::new(job.to.x, 0.0, job.to.y);
        let far = c.distance(from).max(1.0);
        easel.put_light("pillar", Transform::from_translation(c).with_scale(Vec3::new(0.5 + far * 0.006, 1.0, 0.5 + far * 0.006)), Paint::Haze(Vec3::new(0.25, 0.6, 1.0) * 0.35));
        if far < 40.0 && t.fract() < dt {
            sparks.hoop(c + Vec3::Y * 0.1, Vec3::Y, Vec3::new(0.25, 0.6, 1.0), doings::JOB_REACH, 1.0);
        }
    }
    if let Some(line) = &r.line {
        let c = &CITY.canal.points;
        let mid = c.iter().copied().min_by(|a, b| a.distance(line.at).total_cmp(&b.distance(line.at))).unwrap_or(line.at);
        let to = line.at.lerp(mid, 0.62);
        let tug = if line.bites { (t * 23.0).sin() * 0.06 } else { 0.0 };
        let end = Vec3::new(to.x + tug, city::WATER + 0.02, to.y + tug);
        let hand = r.me.at + Vec3::Y * 1.0 + (end - r.me.at).with_y(0.0).normalize_or_zero() * 0.5;
        let mut was = hand;
        for k in 1..=8 {
            let q = k as f32 / 8.0;
            // (It hangs until something pulls at it.)
            let p = hand.lerp(end, q) - Vec3::Y * (q * (1.0 - q)) * if line.bites { 0.1 } else { 1.0 };
            let d = p - was;
            easel.put("cube", Transform::from_translation((p + was) * 0.5).looking_to(d.normalize_or(Vec3::X), Vec3::Y).with_scale(Vec3::new(0.02, 0.02, d.length())), Paint::Tint(Vec3::splat(0.5)));
            was = p;
        }
        if sparks.rng.chance((dt * if line.bites { 30.0 } else { 3.0 }).min(1.0)) {
            let off = sparks.way() * 0.25;
            let up = if line.bites { 1.8 } else { 0.2 };
            sparks.add(Spark { at: end + off.with_y(0.0), vel: Vec3::new(off.x, up, off.z), color: Vec3::new(0.5, 0.8, 1.0) * 0.7, size: 0.05, life: 0.5, fall: 6.0, ..default() });
        }
    }
}

fn party(s: &mut Scene, sparks: &mut Sparks, dt: f32) {
    s.party.0 -= dt;
    if s.party.0 <= 0.0 {
        return;
    }
    const INKS: [Vec3; 5] = [Vec3::new(1.0, 0.75, 0.2), Vec3::new(1.0, 0.3, 0.4), Vec3::new(0.3, 0.7, 1.0), Vec3::new(0.4, 1.0, 0.5), Vec3::new(0.9, 0.4, 1.0)];
    for _ in 0..2 {
        let (a, far) = (sparks.rng.range(0.0, TAU), sparks.rng.range(0.3, 3.6));
        let ink = INKS[sparks.rng.below(INKS.len())];
        let side = sparks.way() * 0.8;
        let at = s.party.1 + Vec3::new(a.cos() * far, 3.4, a.sin() * far);
        sparks.add(Spark { at, vel: Vec3::new(side.x, -0.7, side.z), color: ink * 0.9, size: 0.045, life: 2.8, fall: 0.5, drag: 0.8, ..default() });
    }
}

fn does(b: &Battle, i: usize) -> Does {
    match b.stage {
        Stage::Over(t) | Stage::Fall(t, _) => if t == b.tops[i].team { Does::Cheers } else { Does::Sulks },
        _ => Does::Plays,
    }
}

fn stance(does: Does, stride: f32, pace: f32, t: f32) -> Stance {
    let mut s = match does {
        Does::Leaps => Stance::leap(stride % 2.0 < 1.0),
        Does::Waves => Stance::wave(t),
        // Leaning in, both hands up at the cord.
        Does::Plays => Stance { lean: -0.16 + (t * 2.3).sin() * 0.03, legs: [(0.25, -0.2), (-0.2, -0.15)], arms: [(1.1 + (t * 3.1).sin() * 0.06, 0.05, 0.9), (1.25, 0.05, 0.7)], nod: 0.3, face: face::ANGRY, ..default() },
        Does::Cheers => Stance { hip: oz_core::robot::HIP + (t * 9.0).sin().max(0.0) * 0.14, arms: [(2.8, 0.35 + (t * 9.0).sin() * 0.2, 0.2), (2.8, 0.35 - (t * 9.0).sin() * 0.2, 0.2)], ..default() },
        Does::Sulks => Stance { lean: -0.2, nod: 0.55, arms: [(0.1, 0.05, 0.1); 2], face: face::HURT, ..default() },
        Does::Walks => Stance::run(stride, (pace / 7.0).clamp(0.0, 1.15)),
    };
    if s.face == face::SMILE && (t * 0.31).fract() < 0.03 {
        s.face = face::BLINK;
    }
    s
}

/// From above and behind one's own side of the dish, nearer when the tops are.
fn dish_view(b: &Battle, i: Option<usize>, r: &Town, radius: f32, wide: &mut f32) -> Transform {
    let c = ground(b).translation;
    let side = i.map_or(Vec2::new(0.0, 1.0), |i| b.place(i));
    let yaw = side.x.atan2(side.y) + r.orbit.x;
    let up: Vec<Vec2> = b.tops.iter().filter(|t| t.up()).map(|t| t.pos.clamp_length_max(radius)).collect();
    let mid = up.iter().sum::<Vec2>() / up.len().max(1) as f32;
    let own = i.map(|i| b.tops[i].pos.clamp_length_max(radius)).unwrap_or(mid);
    let spread = up.iter().map(|p| p.distance(mid)).fold(0.0f32, f32::max);
    let look = mid * 0.45 + own * 0.25;
    let far = 4.5 + radius * 0.38 + spread * 0.8;
    let pitch = 0.76 - r.orbit.y * 0.8;
    let off = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos()) * far;
    // (A little towards the other side, whose top would hide under the score.)
    let at = c + Vec3::new(look.x - side.x * 0.5, 0.35, look.y - side.y * 0.5);
    *wide = -28.0;
    Transform::from_translation(at + off).looking_at(at, Vec3::Y)
}

/// A camera for films. `1 angle height far turn fov site`: around the tops at a dish. `2 from(3) to(3)
/// look(3) then(3) seconds fov`: a flight through the town. `3 tribe`: a row of tops, one after
/// the other, high over it.
fn filmed(s: &Scene, easel: &mut Easel, battles: &[(u32, &Battle)], wide: &mut f32) -> Option<Transform> {
    let t = s.time - s.film_from;
    match *s.film.as_slice() {
        [1.0, angle, up, far, turn, fov, site] => {
            let (_, b) = battles.iter().find(|b| b.1.site as f32 == site)?;
            let live: Vec<Vec2> = b.tops.iter().filter(|t| t.up()).map(|t| t.pos).collect();
            let mid = if live.is_empty() { Vec2::ZERO } else { live.iter().sum::<Vec2>() / live.len() as f32 };
            let c = on(b, mid.clamp_length_max(b.arena().radius) * 0.75, 0.25);
            let a = angle + turn * t;
            *wide = fov - 85.0;
            Some(Transform::from_translation(c + Vec3::new(a.sin() * far, up, a.cos() * far)).looking_at(c, Vec3::Y))
        }
        [2.0, ax, ay, az, bx, by, bz, lx, ly, lz, mx, my, mz, secs, fov] => {
            let k = (t / secs).clamp(0.0, 1.0);
            *wide = fov - 85.0;
            Some(Transform::from_translation(Vec3::new(ax, ay, az).lerp(Vec3::new(bx, by, bz), k)).looking_at(Vec3::new(lx, ly, lz).lerp(Vec3::new(mx, my, mz), k), Vec3::Y))
        }
        [3.0, seed] => {
            let c = STAGE + Vec3::X * 60.0;
            for i in 0..14 {
                let tribe = HOMES[(i + seed as usize) % 8];
                let b = folk::card_like(40, tribe, seed as u64 * 31 + i as u64 * 7, true).build;
                let x = i as f32 * 1.7;
                put_top(easel, &b, Transform::from_translation(c + Vec3::new(x, 0.0, 0.0)).with_rotation(Quat::from_rotation_x(0.35)).with_scale(Vec3::splat(2.0)), s.time * 1.6 + i as f32, 0.12 + 0.12 * (s.time * 2.0 + i as f32).sin());
                if (x - t * 5.0 - 1.0).abs() < 5.0 {
                    easel.lamp(c + Vec3::new(x, 1.7, 1.6), Vec3::new(1.0, 0.9, 0.8), 420.0, 6.0);
                    easel.lamp(c + Vec3::new(x, 0.4, -1.3), tribe.color(), 500.0, 5.0);
                }
            }
            *wide = -35.0;
            let x = 1.0 + t * 5.0;
            Some(Transform::from_translation(c + Vec3::new(x - 0.7, 1.35, 2.7)).looking_at(c + Vec3::new(x + 0.2, 0.3, 0.0), Vec3::Y))
        }
        _ => None,
    }
}

// ---- A battle ----------------------------------------------------------------------------------------

fn battle(s: &mut Scene, easel: &mut Easel, sparks: &mut Sparks, id: u32, b: &Battle, r: &Town, from: Vec3, dt: f32) {
    let g = ground(b);
    let a = b.arena();
    let n = ARENAS.iter().position(|x| x.name == a.name).unwrap_or(0);
    easel.put(&format!("dish{n}"), g, Paint::Own);
    if g.translation.distance(from) > SIGHT {
        return;
    }
    let ink = Vec3::from(a.ink[1]);
    easel.spot(g.translation + Vec3::new(2.2, 6.4, 1.6), g.translation, Vec3::new(1.0, 0.92, 0.82), 4_200.0, 15.0, 0.62);
    easel.lamp(g.translation + Vec3::Y * 4.6, Vec3::new(1.0, 0.93, 0.84), 420.0, 15.0);
    easel.lamp(g.translation + Vec3::new(3.4, 2.4, -3.0), ink, 700.0, 10.0);
    easel.lamp(g.translation + Vec3::new(-3.4, 2.4, 3.0), Vec3::new(0.35, 0.55, 1.0), 800.0, 10.0);
    for f in a.features {
        match *f {
            Feature::Planet { far, r, speed, start } => {
                let p = planet(far, speed, start, b.clock);
                easel.put("planet", Transform::from_translation(on(b, p, r * 0.8)).with_scale(Vec3::splat(r)), Paint::Own);
            }
            Feature::Arm { long, speed } => {
                let hub = on(b, Vec2::ZERO, 0.0);
                let turned = Transform::from_translation(hub.with_y(hub.y.max(on(b, Vec2::X * long * 0.6, 0.0).y))).with_rotation(g.rotation * Quat::from_rotation_y(-b.clock * speed)).with_scale(Vec3::new(long, 1.0, 1.0));
                easel.put("arm", turned, Paint::Own);
            }
            Feature::Wind { power } => {
                let k = a.lean(b.clock).x / power;
                if sparks.rng.chance(k.abs() * 0.8) {
                    let p = Vec2::new(-k.signum() * a.radius * 0.9, sparks.rng.range(-0.9, 0.9) * a.radius * 0.8);
                    sparks.add(Spark { at: on(b, p, 0.3), vel: Vec3::X * k * 7.0, color: Vec3::new(0.5, 0.9, 0.85) * 0.5, size: 0.03, life: 0.7, tail: 0.12, ..default() });
                }
            }
            Feature::Closing => {
                // The wall burns away from the gates on.
                for (at, half) in a.gates {
                    let now = a.gate(*half, b.clock);
                    for side in [-1.0, 1.0] {
                        let p = Vec2::from_angle(at + side * now) * (a.radius + 0.05);
                        easel.put_light("gem", Transform::from_translation(on(b, p, 0.3)).with_scale(Vec3::new(0.05, 0.3, 0.05)), Paint::Light(Vec3::new(2.5, 0.5, 0.15)));
                    }
                }
            }
            _ => {}
        }
    }
    // What lies about.
    for t in &b.things {
        let hue = b.tops.get(t.owner as usize).map_or(Vec3::ONE, |o| o.card.build.main_tribe().color());
        let fade = (t.left * 2.0).min(1.0);
        match t.what {
            Stuff::Pickup(gift) => {
                let hue = gift_color(gift);
                let at = Transform::from_translation(on(b, t.at, 0.18 + (s.time * 3.0).sin() * 0.04)).with_rotation(Quat::from_rotation_y(s.time * 2.0) * Quat::from_rotation_x(0.5));
                easel.put_light("cog", at, Paint::Light(hue * 1.6));
                easel.put_light("ring", Transform::from_translation(on(b, t.at, 0.02)).with_scale(Vec3::splat(t.r)), Paint::Haze(hue * 0.4));
            }
            Stuff::Fire => {
                for _ in 0..2 {
                    let off = Vec2::from_angle(sparks.rng.range(0.0, TAU)) * sparks.rng.range(0.0, t.r);
                    let up = sparks.rng.range(0.6, 1.6);
                    sparks.add(Spark { at: on(b, t.at + off, 0.05), vel: Vec3::Y * up, color: Vec3::new(1.0, 0.35, 0.06) * 1.5, size: 0.09, life: 0.45, ..default() });
                }
                easel.put_light("ball", Transform::from_translation(on(b, t.at, 0.0)).with_scale(Vec3::new(t.r, 0.03, t.r)), Paint::Haze(Vec3::new(1.0, 0.25, 0.04) * 0.5 * fade));
            }
            Stuff::Ice => easel.put_light("ice", Transform::from_translation(on(b, t.at, 0.012)).with_scale(Vec3::new(t.r, 1.0, t.r)), Paint::Own),
            Stuff::Mine => easel.put("mine", Transform::from_translation(on(b, t.at, 0.0)), Paint::Own),
            Stuff::Shard(_) => easel.put_light("shard", Transform::from_translation(on(b, t.at, 0.2)).with_rotation(Quat::from_rotation_y(s.time * 5.0)), Paint::Light(hue * 1.8)),
            Stuff::Saw(_) => {
                easel.put("saw", Transform::from_translation(on(b, t.at, 0.05)).with_rotation(Quat::from_rotation_y(s.time * 22.0)), Paint::Own);
                let way = Vec3::new(-t.at.y, 0.6, t.at.x).normalize_or(Vec3::Y);
                sparks.spray(on(b, t.at, 0.1), way, Vec3::new(1.0, 0.6, 0.2), 1, 3.0, 0.5);
            }
            Stuff::Well => {
                for k in 0..3 {
                    let k = (-(s.time * 0.9 + k as f32 / 3.0).fract() + 1.0) * t.r;
                    easel.put_light("ring", Transform::from_translation(on(b, t.at, 0.06)).with_scale(Vec3::splat(k.max(0.05))), Paint::Haze(Vec3::new(0.5, 0.2, 1.0) * 0.16 * fade));
                }
                easel.put_light("ball", Transform::from_translation(on(b, t.at, 0.1)).with_scale(Vec3::splat(0.14)), Paint::Light(Vec3::new(0.35, 0.1, 0.8)));
            }
            Stuff::Decoy => {
                if let Some(o) = b.tops.get(t.owner as usize) {
                    put_top(easel, &o.card.build, Transform::from_translation(on(b, t.at, 0.0)), s.time * 14.0, 0.0);
                    easel.put_light("shell", Transform::from_translation(on(b, t.at, 0.17)).with_scale(Vec3::splat(0.36)), Paint::Haze(Vec3::new(0.35, 0.15, 0.6) * 0.35 * fade));
                }
            }
            Stuff::Wave => {
                let way = Vec3::new(t.vel.x, 0.0, t.vel.y);
                for k in -2..=2 {
                    let off = t.vel.normalize_or(Vec2::X).perp() * k as f32 * 0.13;
                    let bend = -t.vel.normalize_or(Vec2::X) * (k * k) as f32 * 0.045;
                    easel.put_light("gem", facing(on(b, t.at + off + bend, 0.2), way).with_scale(Vec3::new(0.09, 0.12, 0.05)), Paint::Haze(hue * 1.6));
                }
            }
            Stuff::Echo => {
                easel.put_light("hoop", Transform::from_translation(on(b, t.at, 0.04)).with_scale(Vec3::splat(t.r * (0.4 + t.left))), Paint::Haze(hue * 0.9));
            }
            Stuff::Bolt => {}
            Stuff::Bloom => {
                let open = ((8.0 - t.left) * 2.0).clamp(0.2, 1.0).min(fade.max(0.2));
                easel.put("flower", Transform::from_translation(on(b, t.at, 0.0)).with_rotation(Quat::from_rotation_y(t.at.x * 9.0 + s.time * 0.6)).with_scale(Vec3::splat(open)), Paint::Own);
                easel.put_light("flower light", Transform::from_translation(on(b, t.at, 0.0)).with_rotation(Quat::from_rotation_y(t.at.x * 9.0 + s.time * 0.6)).with_scale(Vec3::splat(open)), Paint::Light(Vec3::new(1.0, 0.45, 0.75) * 1.6));
                easel.put_light("ring", Transform::from_translation(on(b, t.at, 0.02)).with_scale(Vec3::splat(t.r)), Paint::Haze(Vec3::new(1.0, 0.35, 0.7) * 0.4));
                if sparks.rng.chance(0.15) {
                    sparks.add(Spark { at: on(b, t.at, 0.15), vel: sparks_up(s.time), color: Vec3::new(1.0, 0.7, 0.4), size: 0.03, life: 0.9, ..default() });
                }
            }
            Stuff::Turret => {
                let foe = b.tops.iter().filter(|o| o.up() && b.tops.get(t.owner as usize).is_some_and(|w| w.team != o.team)).min_by(|x, y| x.pos.distance(t.at).total_cmp(&y.pos.distance(t.at)));
                let way = foe.map_or(Vec2::X, |f| f.pos - t.at);
                let puff = 1.0 + (t.left * TAU * 1.1).sin().max(0.0) * 0.18;
                easel.put("pod", facing(on(b, t.at, 0.0), way.extend(0.0).xzy()).with_scale(Vec3::new(1.0, puff, 1.0) * fade), Paint::Own);
                easel.put_light("pod light", facing(on(b, t.at, 0.0), way.extend(0.0).xzy()).with_scale(Vec3::new(1.0, puff, 1.0) * fade), Paint::Light(hue * 1.8));
            }
            Stuff::Seed => {
                easel.put_light("gem", facing(on(b, t.at, 0.17), t.vel.extend(0.0).xzy()).with_scale(Vec3::new(0.05, 0.05, 0.10)), Paint::Light(Vec3::new(1.0, 0.8, 0.3) * 2.0));
                sparks.add(Spark { at: on(b, t.at, 0.17), color: hue, size: 0.04, life: 0.25, ..default() });
            }
            Stuff::Hedge => {
                let k = fade.min(1.0);
                easel.put("hedge", Transform::from_translation(on(b, t.at, 0.0)).with_rotation(Quat::from_rotation_y(t.at.y * 7.0)).with_scale(Vec3::new(t.r, k * 0.42, t.r)), Paint::Own);
            }
            Stuff::Toll => {
                let k = (t.left / 0.75).clamp(0.0, 1.0);
                for back in 0..3 {
                    let r = t.r - back as f32 * 0.16;
                    if r > 0.0 {
                        easel.put_light(if back == 0 { "hoop" } else { "ring" }, Transform::from_translation(on(b, t.at, 0.12)).with_scale(Vec3::splat(r)), Paint::Haze(hue * k * (1.8 - back as f32 * 0.6)));
                    }
                }
            }
        }
    }
    for (i, t) in b.tops.iter().enumerate() {
        top(s, easel, sparks, id, b, i, t, r.slip.get(&(id, i)).copied().unwrap_or_default(), dt);
    }
}

/// Straight up, a little to one side.
fn sparks_up(t: f32) -> Vec3 {
    Vec3::new((t * 7.0).sin() * 0.2, 0.6, (t * 5.0).cos() * 0.2)
}

pub fn gift_color(g: crate::battle::Gift) -> Vec3 {
    use crate::battle::Gift;
    match g {
        Gift::Spin => Vec3::new(0.3, 1.0, 0.45),
        Gift::Charge => Vec3::new(1.0, 0.75, 0.2),
        Gift::Might => Vec3::new(1.0, 0.25, 0.15),
        Gift::Shield => Vec3::new(0.35, 0.65, 1.0),
        Gift::Haste => Vec3::new(0.95, 0.4, 1.0),
    }
}

/// The color a top is known by: gold is one's own, then one for each side.
pub fn side_color(b: &Battle, i: usize, me: Option<usize>) -> Vec3 {
    const SIDES: [Vec3; 4] = [Vec3::new(1.0, 0.3, 0.2), Vec3::new(0.25, 0.6, 1.0), Vec3::new(0.9, 0.35, 1.0), Vec3::new(0.35, 1.0, 0.5)];
    match me {
        // (Gold, blue, red: told apart by whoever cannot tell red from green, too.)
        Some(m) if m == i => Vec3::new(1.0, 0.8, 0.25),
        Some(m) if b.tops[m].team == b.tops[i].team => Vec3::new(0.35, 0.8, 1.0),
        Some(_) if b.tops.iter().all(|t| t.team < 2) => SIDES[0],
        _ => SIDES[b.tops[i].team as usize % 4],
    }
}

fn top(s: &mut Scene, easel: &mut Easel, sparks: &mut Sparks, id: u32, b: &Battle, i: usize, t: &Top, slip: Vec2, dt: f32) {
    let kit = b.kit(i);
    let share = t.share(kit);
    let size = b.radius(i) / RADIUS;
    let p = t.pos + slip;
    let hue = t.card.build.main_tribe().color();
    if t.end == Some(End::Burst) {
        return;
    }
    let held = b.stage == Stage::Rip && !t.ripped;
    // What it loses, as numbers that fly off; small losses are gathered first.
    let had = s.had.insert((id, i), t.spin).unwrap_or(t.spin);
    let near = s.cam.is_none_or(|c| c.translation.distance(ground(b).translation) < 16.0);
    let lost = s.lost.entry((id, i)).or_default();
    if b.stage == Stage::Fight && had - t.spin > 0.4 {
        lost.0 += had - t.spin;
    }
    lost.1 += dt;
    if lost.1 > 0.12 {
        let n = std::mem::take(&mut lost.0);
        lost.1 = 0.0;
        if n >= 2.0 && near && s.numbers {
            let off = sparks.way() * 0.22;
            s.pops.push((on(b, p, 0.42) + off, format!("{n:.0}"), if n > 9.0 { Vec3::new(1.0, 0.35, 0.2) } else { Vec3::new(1.0, 0.85, 0.6) }, 0.25));
        }
    }
    let spin = s.spins.entry((id, i)).or_default();
    let left = if kit.has(Twist::LeftSpin) { -1.0 } else { 1.0 };
    if b.still <= 0.0 && t.end.is_none() && !held {
        *spin = (*spin + left * dt * WHIRL * (0.25 + 0.75 * share)).rem_euclid(TAU * 8.0);
    }
    let spin = *spin;
    // It leans into its way, and tumbles about when it tires.
    let tired = if held { 0.0 } else { ((0.42 - share) / 0.42).clamp(0.0, 1.0) };
    let tip = match t.end {
        Some(End::Stopped) => 1.12,
        Some(_) => 0.5,
        None => tired * tired * 0.42 + if t.stun > 0.0 { 0.16 } else { 0.0 },
    };
    let round = s.time * (4.0 + share * 5.0);
    let lean = Vec3::new(t.vel.x, 0.0, t.vel.y) * 0.035;
    let axis = (Vec3::Y + Vec3::new(round.cos(), 0.0, round.sin()) * tip + lean).normalize();
    let slope = b.arena();
    let r = p.length();
    let down = if r < slope.radius { (slope.floor(r + 0.1) - slope.floor((r - 0.1).max(0.0))) / 0.2 } else { 0.0 };
    let axis = (axis - Vec3::new(p.x, 0.0, p.y).normalize_or_zero() * down * 0.7).normalize();
    let at = Transform::from_translation(on(b, p, t.y + if t.end == Some(End::Stopped) { 0.05 } else { 0.0 })).with_rotation(ground(b).rotation * Quat::from_rotation_arc(Vec3::Y, axis)).with_scale(Vec3::splat(size));
    let ghost = t.ghost > 0.0;
    if !ghost || (s.time * 24.0).sin() > 0.2 {
        put_top(easel, &t.card.build, at, spin, 0.0);
    }
    if t.end.is_some() {
        return;
    }
    let body = at.translation + axis * 0.2 * size;
    if held {
        easel.put_light("ring", Transform::from_translation(body - axis * 0.15).with_scale(Vec3::splat(0.4)), Paint::Haze(hue * 0.8));
        return;
    }
    // Speed one can see.
    let k = share * (0.35 + (t.vel.length() * 0.05).min(0.4));
    easel.put_light("swirl", at * Transform::from_xyz(0.0, 0.22, 0.0).with_rotation(Quat::from_rotation_y(spin * 0.37)).with_scale(Vec3::splat(RADIUS * 1.2)), Paint::Haze(hue * k * 1.5));
    if kit.has(Twist::Metronome) && b.stage == Stage::Fight && crate::battle::on_beat(b.clock) {
        easel.put_light("ring", Transform::from_translation(on(b, p, 0.03)).with_scale(Vec3::splat(0.6 * size)), Paint::Haze(Vec3::new(0.9, 1.0, 0.7) * 2.0));
    }
    if t.rust > 0.0 && sparks.rng.chance(0.4) {
        let off = sparks.way() * 0.25;
        sparks.add(Spark { at: body + off, vel: Vec3::Y * -0.5, color: Vec3::new(0.8, 0.3, 0.08), size: 0.04, life: 0.5, ..default() });
    }
    // Whoever is on a run glows for it.
    if t.combo >= 2 {
        let k = t.combo.min(6) as f32 / 6.0;
        easel.put_light("hoop", Transform::from_translation(body).with_rotation(at.rotation).with_scale(Vec3::splat(RADIUS * size * 1.25)), Paint::Haze(Vec3::new(1.0, 0.5, 0.15) * (0.5 + k) * (0.7 + 0.3 * (s.time * 18.0).sin())));
    }
    if t.dash > 0.0 || t.haste > 0.0 {
        let back = Vec3::new(t.vel.x, 0.0, t.vel.y).normalize_or_zero();
        for _ in 0..3 {
            let off = sparks.way() * 0.2;
            sparks.add(Spark { at: body + off, vel: -back * 1.5, color: hue * 1.4, size: 0.10, life: 0.25, tail: 0.10, ..default() });
        }
    }
    if t.guard > 0.0 {
        // A bright ring at once, dimmer when the moment to parry has gone.
        let fresh = if t.guard < kit.parry { 2.0 } else { 0.7 };
        easel.put_light("hoop", Transform::from_translation(body).with_rotation(at.rotation).with_scale(Vec3::splat(RADIUS * size * 1.35)), Paint::Haze(Vec3::new(0.4, 0.75, 1.0) * fresh));
        easel.put_light("shell", Transform::from_translation(body).with_scale(Vec3::splat(RADIUS * size * 1.3)), Paint::Haze(Vec3::new(0.2, 0.45, 1.0) * 0.12 * fresh));
    }
    for k in 0..t.plates {
        let a = s.time * 2.4 + k as f32 / t.plates as f32 * TAU;
        easel.put_light("cube", Transform::from_translation(body + Vec3::new(a.cos(), 0.0, a.sin()) * RADIUS * size * 1.35).with_rotation(Quat::from_rotation_y(-a)).with_scale(Vec3::new(0.03, 0.18, 0.2)), Paint::Haze(Vec3::new(0.4, 0.7, 1.0) * 1.3));
    }
    if t.anchor > 0.0 || t.heavy > 0.0 {
        easel.put_light("hoop", Transform::from_translation(on(b, p, 0.03)).with_scale(Vec3::splat(0.5 * size)), Paint::Haze(Vec3::new(0.8, 0.55, 0.25)));
    }
    if t.might > 0.0 && sparks.rng.chance(0.5) {
        let off = sparks.way() * 0.3;
        sparks.add(Spark { at: body + off, vel: Vec3::Y * 0.9, color: Vec3::new(1.0, 0.25, 0.1) * 1.4, size: 0.05, life: 0.4, ..default() });
    }
    if t.burn > 0.0 {
        let off = sparks.way() * 0.25;
        sparks.add(Spark { at: body + off, vel: Vec3::Y * 1.3, color: Vec3::new(1.0, 0.4, 0.08) * 1.5, size: 0.09, life: 0.4, ..default() });
    }
    if t.chill > 0.0 && sparks.rng.chance(0.4) {
        let off = sparks.way() * 0.3;
        sparks.add(Spark { at: body + off, vel: Vec3::Y * -0.3, color: Vec3::new(0.5, 0.8, 1.0), size: 0.05, life: 0.6, ..default() });
    }
    if t.stun > 0.0 {
        for k in 0..3 {
            let a = s.time * 6.0 + k as f32 * TAU / 3.0;
            easel.put_light("gem", Transform::from_translation(body + Vec3::new(a.cos() * 0.26, 0.28, a.sin() * 0.26)).with_scale(Vec3::splat(0.045)), Paint::Light(Vec3::new(2.0, 1.6, 0.4)));
        }
    }
    if t.charge >= kit.full - 0.01 {
        let k = 1.0 + (s.time * 6.0).sin() * 0.12;
        easel.put_light("ring", Transform::from_translation(on(b, p, 0.03)).with_scale(Vec3::splat(0.52 * size * k)), Paint::Haze(Vec3::new(1.0, 0.75, 0.2) * 1.6));
    }
    // Grinding along.
    if t.y <= 0.0 && t.vel.length() > 2.2 && sparks.rng.chance(0.35) {
        sparks.spray(at.translation, Vec3::new(-t.vel.x, 1.2, -t.vel.y).normalize_or(Vec3::Y), Vec3::new(1.0, 0.65, 0.3), 1, 1.6, 0.5);
    }
}

/// Sparks, shakes and pieces for what just happened.
fn happen(s: &mut Scene, b: &Battle, id: u32, fx: crate::battle::Fx, sparks: &mut Sparks, me: Option<usize>) {
    let at = on(b, fx.at, 0.2);
    let n = Vec3::new(fx.to.x, 0.25, fx.to.y).normalize_or(Vec3::Y);
    let who = b.tops.get(fx.who as usize);
    let hue = who.map_or(Vec3::ONE, |t| t.card.build.main_tribe().color());
    let mine = me == Some(fx.who as usize);
    let near = me.is_some();
    // (Words from a battle across the town would hang over the houses.)
    let seen = s.cam.is_none_or(|c| c.translation.distance(at) < 22.0);
    let pop = |s: &mut Scene, words: &str, ink: Vec3| if seen { s.pops.push((at + Vec3::Y * 0.5, words.into(), ink, 0.0)) };
    // (Towards the eye, or the floor cuts them in half.)
    let eye = s.cam.map_or(at + Vec3::Y, |c| c.translation);
    let glare = |p: Vec3, size: f32| p + (eye - p).normalize_or(Vec3::Y) * (size * 0.8).min(eye.distance(p) * 0.5);
    let gold = Vec3::new(1.0, 0.8, 0.3);
    let spark = Vec3::new(1.0, 0.75, 0.4);
    let mut shake = 0.0;
    match fx.what {
        What::Rip => sparks.hoop(at, Vec3::Y, hue, 0.8, 0.3),
        What::Perfect => {
            sparks.hoop(at, Vec3::Y, gold * 1.6, 1.4, 0.45);
            sparks.burst(at, gold, 26, 3.0);
            pop(s, "PERFECT RIP", gold);
            shake = 0.4;
        }
        What::Touch => sparks.spray(at, n.cross(Vec3::Y).normalize_or(Vec3::X), spark, 5, 2.6, 0.7),
        What::Smash => {
            sparks.flash(glare(at, 0.5 + fx.k * 0.3), spark * 1.6, 0.5 + fx.k * 0.3, 0.12);
            sparks.spray(at, n, spark * 1.3, 18 + (fx.k * 10.0) as usize, 5.0, 0.8);
            sparks.hoop(at, n, hue * 1.4, 0.7 + fx.k * 0.4, 0.25);
            // Hot chips that bounce away, and a scratch where it happened.
            for _ in 0..(4 + (fx.k * 4.0) as usize) {
                let way = (n + sparks.way() * 0.7) * (2.0 + fx.k * 1.6);
                sparks.add(Spark { at, vel: way + Vec3::Y * 1.6, color: Vec3::new(1.0, 0.5, 0.15) * 1.8, size: 0.035, life: 0.8, fall: 7.0, tail: 0.08, ..default() });
            }
            if s.marks.len() < 60 {
                let turn = ground(b).rotation * Quat::from_rotation_y(fx.to.x.atan2(fx.to.y) + 0.4);
                s.marks.push((on(b, fx.at, 0.012), turn, MARK_SECONDS));
            }
            if near {
                s.kick += Vec3::new(fx.to.x, 0.0, fx.to.y).normalize_or_zero() * (0.10 + fx.k * 0.07).min(0.3);
                s.punch = (s.punch + 0.35 + fx.k * 0.2).min(1.6);
            }
            shake = 0.5 + fx.k * 0.25;
        }
        What::Block => {
            sparks.spray(at, -n, Vec3::new(0.4, 0.7, 1.0), 10, 3.0, 0.9);
            if near { pop(s, "BLOCK", Vec3::new(0.5, 0.75, 1.0)) }
        }
        What::Parry => {
            sparks.flash(glare(at, 0.9), Vec3::new(0.7, 0.9, 1.0) * 2.0, 0.9, 0.16);
            sparks.hoop(at, Vec3::Y, Vec3::new(0.5, 0.85, 1.0) * 2.0, 1.7, 0.4);
            sparks.burst(at, Vec3::new(0.7, 0.9, 1.0), 30, 4.5);
            pop(s, "PARRY", Vec3::new(0.6, 0.9, 1.0));
            if near { s.punch = 1.4 }
            shake = 0.9;
        }
        What::Plate => sparks.burst(at, Vec3::new(0.4, 0.7, 1.0), 14, 2.5),
        What::Jump => sparks.hoop(on(b, fx.at, 0.03), Vec3::Y, hue, 0.6, 0.25),
        What::Land => sparks.puff(on(b, fx.at, 0.05), Vec3::splat(0.12), 5, 0.12),
        What::Slam => {
            sparks.flash(glare(at, 0.9), hue * 1.6, 0.9, 0.14);
            sparks.hoop(on(b, fx.at, 0.05), Vec3::Y, hue * 1.8, 1.5, 0.35);
            sparks.burst(at, spark, 26, 4.0);
            pop(s, if fx.k > 1.2 { "GUARD BROKEN" } else { "SLAM" }, Vec3::new(1.0, 0.5, 0.2));
            if near {
                s.punch = 1.3;
                s.kick.y -= 0.25;
            }
            shake = 1.0;
        }
        What::Wall => sparks.spray(at, n, spark, 4 + (fx.k * 8.0) as usize, 2.8, 0.8),
        What::Bumper => {
            sparks.hoop(at, Vec3::Y, Vec3::from(b.arena().ink[1]) * 1.8, 0.8, 0.25);
            sparks.spray(at, n, spark, 10, 3.5, 0.8);
        }
        What::Dash => sparks.hoop(at, n, hue, 0.55, 0.2),
        What::Dodge => {
            if mine { pop(s, "DODGED", Vec3::new(0.5, 1.0, 0.6)) }
        }
        What::Nova => {
            sparks.hoop(on(b, fx.at, 0.08), Vec3::Y, hue * 1.8, Battle::reach(fx.k) + RADIUS, 0.4);
            sparks.flash(glare(at, 0.9), hue * 1.4, 0.9, 0.18);
            sparks.burst(at, hue, 34, 5.0);
            shake = 0.6;
        }
        What::Bolt => {
            let to = on(b, fx.to, 0.2);
            s.bolts.push((at + Vec3::Y * 0.3, to, 0.22, Vec3::new(1.0, 0.9, 0.4) * 2.0));
            sparks.flash(glare(to, 0.9), Vec3::new(1.0, 0.9, 0.5) * 1.5, 0.45, 0.12);
            sparks.burst(to, Vec3::new(1.0, 0.9, 0.5), 10, 3.0);
        }
        What::Boom => {
            sparks.blast(at, Vec3::new(1.0, 0.5, 0.15), 0.8);
            shake = 0.7;
        }
        What::Wave => {}
        What::Burst => {
            sparks.blast(at, hue, 1.3);
            sparks.burst(at, spark, 60, 7.0);
            sparks.hoop(at, Vec3::Y, Vec3::ONE * 1.6, 2.6, 0.5);
            pop(s, "BURST", Vec3::new(1.0, 0.4, 0.2));
            shake = 1.6;
            if let Some(t) = who {
                for part in t.card.build.parts.iter().filter(|p| p.slot() != Slot::Cord) {
                    let way = sparks.way();
                    s.bits.push(Bit { part: *part, at, vel: Vec3::new(way.x * 2.6, 2.6 + way.y.abs() * 2.4, way.z * 2.6) + n * 1.5, turn: sparks.way() * 9.0, age: 0.0 });
                }
            }
        }
        What::Rise => {
            sparks.blast(at, Vec3::new(1.0, 0.6, 0.15), 1.0);
            pop(s, "NOT YET", gold);
            shake = 0.8;
        }
        What::Out => {
            sparks.burst(at, Vec3::new(1.0, 0.3, 0.1), 40, 5.0);
            sparks.hoop(at, n, Vec3::new(1.0, 0.3, 0.1) * 1.6, 1.8, 0.4);
            pop(s, "RING OUT", Vec3::new(1.0, 0.4, 0.2));
            shake = 1.3;
        }
        What::Stopped => {
            sparks.puff(at, Vec3::splat(0.2), 10, 0.25);
            pop(s, "SPUN OUT", Vec3::splat(0.8));
        }
        What::Power => {
            sparks.flash(glare(at, 1.3), hue * 2.4, 1.3, 0.25);
            for k in 0..3 {
                sparks.hoop(at + Vec3::Y * 0.12 * k as f32, Vec3::Y, hue * 2.0, 0.9 + k as f32 * 0.35, 0.4);
            }
            sparks.burst(at, hue * 1.5, 40, 4.0);
            if let Some(t) = who { pop(s, t.card.build.part(Slot::Core).part().name, hue.lerp(Vec3::ONE, 0.3)) }
            shake = 0.9;
        }
        What::Trick => {
            sparks.hoop(at, Vec3::Y, Vec3::ONE, 0.9, 0.3);
            if let Some(t) = who { pop(s, t.card.trick().name, Vec3::ONE) }
        }
        What::Pickup => sparks.burst(at, gold, 16, 2.4),
        What::Leech => {
            let to = on(b, fx.to, 0.2);
            for k in 0..8 {
                sparks.add(Spark { at: at.lerp(to, k as f32 / 16.0), vel: (to - at) * 2.2, color: Vec3::new(0.6, 0.2, 1.0) * 1.5, size: 0.05, life: 0.4, ..default() });
            }
        }
        What::Blink => {
            sparks.burst(at, Vec3::new(0.6, 0.3, 1.0), 14, 2.0);
            sparks.burst(on(b, fx.to, 0.2), Vec3::new(0.6, 0.3, 1.0), 14, 2.0);
        }
        What::Stop => {
            let to = on(b, fx.to, 0.25);
            sparks.hoop(to, Vec3::Y, Vec3::new(0.9, 1.0, 0.8) * 1.8, 0.8, 0.5);
            sparks.hoop(to, Vec3::X, Vec3::new(0.9, 1.0, 0.8) * 1.2, 0.6, 0.5);
            if near { pop(s, "STOP", Vec3::new(0.9, 1.0, 0.8)) }
            shake = 0.3;
        }
        What::Hook => {
            let to = on(b, fx.to, 0.2);
            s.bolts.push((at, to, 0.28, hue * 1.6));
            sparks.burst(to, hue, 12, 2.5);
            shake = 0.4;
        }
        What::Toll => sparks.flash(glare(at, 0.6), hue * 1.4, 0.6, 0.15),
        What::Bloom => sparks.burst(on(b, fx.at, 0.1), Vec3::new(1.0, 0.45, 0.75), 12, 1.8),
        What::Pulse => {
            sparks.hoop(on(b, fx.at, 0.05), Vec3::Y, Vec3::new(1.0, 0.7, 0.3) * 1.8, 2.4, 0.5);
            shake = 0.5;
        }
        What::Combo => {
            let n = fx.k as usize;
            let ink = [Vec3::new(1.0, 0.85, 0.5), Vec3::new(1.0, 0.6, 0.2), Vec3::new(1.0, 0.3, 0.2), Vec3::new(1.0, 0.3, 0.9)][(n.max(2) - 2).min(3)];
            let words = match n { 2 => "DOUBLE".to_string(), 3 => "TRIPLE".into(), 4 => "RAMPAGE".into(), n => format!("X{n}") };
            pop(s, &words, ink);
            if n >= 3 {
                sparks.hoop(at, Vec3::Y, ink * 1.8, 1.6, 0.4);
                sparks.burst(at, ink * 1.3, 20 + n * 4, 5.0);
                shake = 0.35 + n as f32 * 0.08;
            }
        }
        What::Won => {
            // (Cameras go off all round the dish.)
            for k in 0..7 {
                let a = k as f32 * 0.9 + s.time;
                let c = ground(b).translation + Vec3::new(a.cos() * 5.6, 1.1 + (k % 3) as f32 * 0.2, a.sin() * 5.6);
                sparks.flash(c, Vec3::ONE * 1.6, 0.35, 0.10 + k as f32 * 0.05);
            }
            if near { s.punch = 2.2 }
            if matches!(b.stage, Stage::Over(_)) {
                s.party = (3.2, ground(b).translation);
            }
        }
        What::Go => {
            sparks.hoop(on(b, Vec2::ZERO, 0.1), Vec3::Y, Vec3::from(b.arena().ink[1]) * 1.6, b.arena().radius, 0.5);
            if near { s.punch = 1.2 }
        }
    }
    let _ = id;
    let there = s.cam.map_or(1.0, |c| (1.4 - c.translation.distance(at) / 14.0).clamp(0.0, 1.0));
    s.shake = (s.shake + shake * there).min(1.8);
}

fn bits(s: &mut Scene, easel: &mut Easel, sparks: &mut Sparks, dt: f32) {
    for b in &mut s.bits {
        b.age += dt;
        b.vel.y -= 9.0 * dt;
        b.at += b.vel * dt;
        if b.at.y < 0.6 && b.vel.y < 0.0 {
            // (Somewhere in the dish or on its apron.)
            b.vel = Vec3::new(b.vel.x * 0.6, -b.vel.y * 0.4, b.vel.z * 0.6);
            b.turn *= 0.6;
            b.at.y = 0.6;
        }
        let k = ((3.2 - b.age) * 2.0).clamp(0.0, 1.0);
        put_part(easel, b.part, Transform::from_translation(b.at).with_rotation(Quat::from_scaled_axis(b.turn * b.age)).with_scale(Vec3::splat(k.max(0.01))));
        if b.age < 0.6 && sparks.rng.chance(0.6) {
            sparks.add(Spark { at: b.at, color: Vec3::new(1.0, 0.5, 0.2), size: 0.06, life: 0.4, ..default() });
        }
    }
    s.bits.retain(|b| b.age < 3.2);
}

// ---- Close by -------------------------------------------------------------------------------------------

/// The top in hand, a part, or a pack, on a stand high over the town.
fn on_stage(s: &mut Scene, easel: &mut Easel, p: &Pages, profile: &Profile, shell: &Shell, sparks: &mut Sparks) -> Transform {
    let c = STAGE;
    easel.put("stage", Transform::from_translation(c), Paint::Own);
    easel.lamp(c + Vec3::new(-1.6, 2.4, 2.0), Vec3::new(1.0, 0.86, 0.7), 700.0, 9.0);
    easel.lamp(c + Vec3::new(2.0, 1.2, -1.6), Vec3::new(0.35, 0.55, 1.0), 600.0, 9.0);
    let turn = s.time * 0.9;
    let show = |easel: &mut Easel, b: &Build, apart: f32| {
        let hue = b.main_tribe().color();
        put_top(easel, b, Transform::from_translation(c + Vec3::Y * 0.12).with_rotation(Quat::from_rotation_x(0.12)).with_scale(Vec3::splat(2.0)), turn, apart);
        let hand = Transform::from_translation(c + Vec3::new(1.0, 0.95, 0.1)).with_rotation(Quat::from_rotation_y(turn * 0.5) * Quat::from_rotation_z(0.2)).with_scale(Vec3::splat(1.5));
        put_part(easel, b.part(Slot::Cord), hand);
        easel.lamp(c + Vec3::Y * 1.6, hue, 160.0, 5.0);
    };
    match shell.page() {
        Some(Page::Game(pages::REVEAL)) => {
            if let Some(id) = p.on_show() {
                let rare = id.part().rare;
                let hue = rare.color();
                let k = p.age;
                if k < 1.0 {
                    // It shakes, light comes out of it, it tears.
                    let w = (k * 38.0).sin() * k * 0.10;
                    let at = Transform::from_translation(c + Vec3::new(w * 0.4, 0.85 + (1.0 - k) * (1.0 - k) * 1.2, 0.0)).with_rotation(Quat::from_rotation_y((1.0 - k).powi(2) * 6.0) * Quat::from_rotation_z(w)).with_scale(Vec3::splat(1.0 + k * 0.15));
                    let foil = [Vec3::new(0.6, 0.65, 0.75), Vec3::new(0.3, 0.7, 0.5), Vec3::new(0.9, 0.9, 1.0), Vec3::new(1.0, 0.65, 0.2), Vec3::new(0.7, 0.15, 0.4)][p.of % 5];
                    easel.put("pack", at, Paint::Metal(foil));
                    // (Its light says what is coming, a moment before.)
                    let tell = if k > 0.45 { hue } else { Vec3::splat(0.6) };
                    easel.put_light("pack light", at, Paint::Light(tell * (1.0 + k * 2.0)));
                    easel.lamp(c + Vec3::new(0.0, 1.0, 0.8), tell, 400.0 * k, 6.0);
                    if k > 0.45 && sparks.rng.chance(0.7) {
                        let way = sparks.way();
                        sparks.add(Spark { at: c + Vec3::Y * 0.85 + way * 0.4, vel: way * 1.5, color: hue * 1.4, size: 0.04, life: 0.5, ..default() });
                    }
                } else {
                    if k < 1.0 + 0.05 {
                        sparks.flash(c + Vec3::Y * 0.85, hue * 2.0, 1.2 + rare as usize as f32 * 0.3, 0.25);
                        sparks.burst(c + Vec3::Y * 0.85, hue * 1.5, 12 + rare as usize * 14, 3.5);
                        sparks.hoop(c + Vec3::Y * 0.85, Vec3::Z, hue * 1.6, 2.0, 0.5);
                    }
                    let grow = ((k - 1.0) * 5.0).min(1.0);
                    let scale = 2.3 * (grow * (2.0 - grow));
                    let lift = match id.slot() { Slot::Tip => 0.06, Slot::Disc => 0.13, Slot::Blade => 0.21, Slot::Crest => 0.29, Slot::Core => 0.22, Slot::Cord => -0.2 };
                    let at = Transform::from_translation(c + Vec3::Y * (0.85 + (s.time * 1.6).sin() * 0.03)).with_rotation(Quat::from_rotation_x(if id.slot() == Slot::Tip { -0.7 } else { 0.55 }) * Quat::from_rotation_y(turn)).with_scale(Vec3::splat(scale.max(0.01))) * Transform::from_xyz(0.0, -lift, 0.0);
                    put_part(easel, id, at);
                    easel.lamp(c + Vec3::new(0.0, 1.2, 0.9), hue.lerp(Vec3::ONE, 0.4), 260.0, 5.0);
                    // Rays behind what is rare.
                    if rare >= Rare::Rare {
                        for i in 0..(4 + rare as usize * 3) {
                            let a = i as f32 / (4 + rare as usize * 3) as f32 * TAU + s.time * 0.25;
                            let d = Vec3::new(a.cos(), a.sin(), 0.0);
                            easel.beam(c + Vec3::new(0.0, 0.85, -0.7) + d * 0.55, c + Vec3::new(0.0, 0.85, -0.7) + d * (1.1 + 0.25 * (a * 3.0 + s.time * 2.0).sin()), 0.012, Paint::Haze(hue * 0.8));
                        }
                    }
                }
            }
        }
        Some(Page::Game(pages::TALE)) => {
            // Whoever tells it, from the waist up.
            let who = story::CHAPTERS[story::now(profile)].who;
            let place = Transform::from_translation(c + Vec3::new(0.0, 0.05, 0.0)).with_rotation(Quat::from_rotation_y(PI + 0.25 + (s.time * 0.4).sin() * 0.08));
            let k = s.time * 1.5;
            let pose = Stance { arms: [(0.5 + (k * 1.3).sin() * 0.35, 0.18, 1.0 + (k * 1.9).sin() * 0.35), (0.35 + (k * 0.9).sin() * 0.3, 0.18, 0.9)], nod: (k * 1.7).sin() * 0.07, twist: (k * 0.6).sin() * 0.12, face: if (s.time * 0.31).fract() < 0.03 { face::BLINK } else { face::SMILE }, ..default() };
            let hue = folk::coat(who);
            let hands = robot::draw(easel, place, &pose, hue);
            life::put(easel, &Body { at: c, yaw: PI, pose, hue, wear: life::dress(who), holds: Holds::Nothing }, robot::crown(place, &pose), hands);
            easel.lamp(c + Vec3::new(0.5, 2.0, 1.5), Vec3::new(1.0, 0.8, 0.6), 260.0, 7.0);
            easel.lamp(c + Vec3::new(1.2, 1.9, -1.0), folk::tribe(who).color(), 500.0, 6.0);
            let aim = c + Vec3::new(-0.75, 1.10, 0.0);
            return Transform::from_translation(aim + Vec3::new(0.0, 0.35, 3.9)).looking_at(aim, Vec3::Y);
        }
        Some(Page::Game(pages::START)) => show(easel, &Build::of(purse::STARTERS[shell.cursor().min(2)].2), 0.0),
        Some(Page::Game(pages::PICK)) => {
            let mut b = purse::build(profile);
            if let Some(id) = p.under(profile, shell.cursor()) {
                b.parts[id.slot() as usize] = id;
            }
            show(easel, &b, 1.0);
        }
        _ => show(easel, &purse::build(profile), 0.35 + (s.time * 0.7).sin() * 0.35),
    }
    // Beside the list, where the page leaves room: under its words or over them.
    let up = if matches!(shell.page(), Some(Page::Game(pages::START | pages::REVEAL))) { -0.2 } else { 0.62 };
    let aim = c + Vec3::new(-0.95, 0.62 + up, 0.0);
    Transform::from_translation(aim + Vec3::new(0.0, 1.05, 4.0)).looking_at(aim, Vec3::Y)
}

/// Where a player sees the names of others: over their heads.
pub fn head(at: Vec3) -> Vec3 {
    at.xz().extend(at.y + 2.25).xzy()
}

// ---- For the shelf --------------------------------------------------------------------------------------

/// A dish at dusk with two at it, for the shelf of all games.
pub fn portrait(easel: &mut Easel) {
    robot::shapes(easel);
    models::shapes(easel);
    life::shapes(easel);
    easel.put("dish2", Transform::from_xyz(0.0, DISH_Y, 0.0), Paint::Own);
    for (k, (hue, wear)) in [(Vec3::new(1.0, 0.45, 0.15), Wear::Nothing), (folk::coat(47), Wear::Crown)].into_iter().enumerate() {
        let d = Vec2::from_angle(PI * k as f32 + 0.35);
        let place = Transform::from_xyz(d.x * 4.3, 0.12, d.y * 4.3).with_rotation(Quat::from_rotation_y(city::heading(-d))).with_scale(Vec3::splat(1.35));
        let pose = stance(Does::Plays, 0.0, 0.0, k as f32);
        let hands = robot::draw(easel, place, &pose, hue);
        life::put(easel, &Body { at: place.translation, yaw: 0.0, pose, hue, wear, holds: Holds::Nothing }, robot::crown(place, &pose), hands);
    }
}
/// One of its tops, to be turned.
pub fn top_portrait(easel: &mut Easel) {
    put_top(easel, &folk::card_like(40, HOMES[4], 7, true).build, Transform::default(), 0.0, 0.0);
}
/// And the one it meets.
pub fn foe_portrait(easel: &mut Easel) {
    put_top(easel, &folk::card_like(40, HOMES[2], 11, true).build, Transform::default(), 0.0, 0.0);
}
