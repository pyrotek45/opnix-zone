//! Pictures taken by script, for whoever works on the game. `COLDSTART_SHOW=<scene>` sets one up,
//! `OPNIX_SHOT=<file>` is where its picture goes; the game then closes. Set `COLDSTART_HOME` as well, so
//! that nobody's lives are touched. `COLDSTART_CLOCK=720` begins that many seconds into the world: the black is
//! at the first fire at 780.

use super::{Play, pages::{Front, Open}};
use crate::{
    data::{bodies, foes::Kind, happenings::HAPPENINGS, skills::Skill, stuff::{Heap, Rare, Stuff}},
    sim::{Game, bag::Item, body::{Life, toward}, chunk::CarKind, foe::Mood, game::{Mate, Page, Pose, WorldSave}, loot},
};
use bevy::prelude::*;
use oz_core::rng::Rng;
use oz_input::hands::Devices;

/// Someone who has been out there for a while.
pub(super) fn veteran() -> Life {
    let mut l = Life::new("ROWAN");
    let mut rng = Rng::new(41);
    (l.level, l.points, l.paint) = (14, 2, 2);
    for (n, s) in l.skills.iter_mut().enumerate() { *s = (3 + (n as u8 * 5) % 6, 40.0) }
    for n in 0..13 { l.bag.items.push(loot::thing(&mut rng, 10 + n % 6, 1.0, Rare::ALL[usize::from(n) % 8], None)) }
    for s in Stuff::ALL.into_iter().filter(|s| *s != Stuff::Ember) { l.bag.put(Heap { what: s, many: 6 }); }
    for n in 0..400 { if l.guns[1].is_some() { break } let i = loot::thing(&mut rng, 14, 1.0, if n % 2 == 0 { Rare::Great } else { Rare::Storied }, Some(0)); if let Item::Gun { .. } = i { if l.guns[0].is_some_and(|g| g.level() == 1) { l.guns[0] = Some(i) } else { l.guns[1] = Some(i) } } }
    l.pages = vec![0, 3, 7, 12, 20];
    (l.felled, l.nights, l.walked, l.driven) = (212, 9, 18_400.0, 41_000.0);
    let _ = Skill::ALL;
    l
}

#[derive(Default)]
pub struct Script { frames: u32, typed: u32, done: bool, bot: Option<super::bot::Bot>, asked: bool }

/// `COLDSTART_STANDS=x,y,z`: goes on from where `tests/whole.rs` wrote a life down (it prints this); a life
/// that is opened otherwise wakes in its bed.
fn resumes(play: &mut Play) {
    let Ok(stands) = std::env::var("COLDSTART_STANDS") else { return };
    let at: Vec<f32> = stands.split(',').filter_map(|p| p.parse().ok()).collect();
    if let (Some(g), &[x, y, z]) = (&mut play.game, &at[..]) { g.need_land(Vec3::new(x, y, z)); g.move_to(Vec3::new(x, y, z)) }
}

pub fn drive(time: Res<Time>, mut d: ResMut<Devices>, mut play: ResMut<Play>, mut s: Local<Script>, warmup: Res<oz_engine::warmup::Warmup>) {
    let Ok(scene) = std::env::var("COLDSTART_SHOW") else { return };
    let mut parts = scene.split(':');
    let name = parts.next().unwrap_or_default().to_string();
    let more: Vec<f32> = parts.next().unwrap_or_default().split(',').filter_map(|p| p.parse().ok()).collect();
    let at = |n: usize, usual: f32| more.get(n).copied().unwrap_or(usual);
    s.frames += 1;
    if s.frames < 3 { return }
    let _ = &time;
    if s.done {
        hold(&name, &mut play);
        if name == "guns" && s.typed > 0 { all_guns(&mut play, s.typed - 1, &more) }
        if s.typed == 0 && !warmup.is_done() { return }
        s.typed += 1;
        tours(&mut play, s.typed);
        if name == "outlines" { outlines(&mut play, s.typed, &more) }
        if name == "event" { happens(&mut play, &mut d, s.typed, &more) }
        if !types(&mut d, s.typed) { return }
        if !std::mem::replace(&mut s.asked, true) { s.bot = super::bot::Bot::called(); play.player = crate::player::Player::called().map(Box::new); resumes(&mut play) }
        if let Some(b) = &mut s.bot { b.plays(&mut d, &play) }
        return;
    }
    s.done = true;
    let life = veteran();
    match &*name {
        "title" => { s.done = true; return }
        "lives" => { play.desk.lives[0] = Some(super::new_kept(&life)); play.desk.front = Front::Lives { join: false }; return }
        "new" => { play.desk.front = Front::New { slot: 0, join: false }; return }
        "join" => { play.desk.lives[0] = Some(super::new_kept(&life)); play.desk.front = Front::Join { slot: 0 }; play.desk.code = "K7Q4".into(); return }
        // `guide:chapter,page`.
        "guide" => { (play.desk.guide, play.desk.guide_at) = (true, (at(0, 0.0) as usize, at(1, 0.0) as usize)); return }
        "settings" => { play.desk.settings = true; return }
        _ => {}
    }
    let fresh = matches!(&*name, "first");
    let mut g = Game::open(WorldSave { seed: std::env::var("COLDSTART_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(1), clock: std::env::var("COLDSTART_CLOCK").ok().and_then(|s| s.parse().ok()).unwrap_or(if matches!(&*name, "night" | "camp") { 900.0 } else { 240.0 }), ..WorldSave::default() }, if fresh { Life::new("ROWAN") } else { life });
    // `at:x,z,yaw`: somewhere in particular.
    let place = |g: &mut Game, x: f32, z: f32, yaw: f32| { g.need_land(Vec3::new(x, 0.0, z)); let y = g.places.support(Vec3::new(x, g.places.ground(x, z) + 1.0, z), 0.3, 2.0); g.move_to(Vec3::new(x, y + 0.05, z)); g.hero.yaw = yaw };
    match &*name {
        "at" | "road" | "meet" | "aimed" | "guns" | "range" | "crier" | "tale" | "play" | "more" | "fire" | "pit" | "zoo" | "zoo2" | "omen" | "fight" | "juice" | "night" | "friends" | "car" | "aboard" | "build" | "camp" => place(&mut g, at(0, 32.0), at(1, 50.0), at(2, 0.0)),
        "event" => { g.first_fell = true; if at(7, -1.0) >= 0.0 { g.clock = f64::from(at(7, 0.0)) } place(&mut g, at(3, 220.0), at(4, -70.0), at(6, 0.0)) }
        _ => {}
    }
    if let Some(n) = name.strip_prefix("omen").map(|_| at(4, 1.0) as u32) {
        // The first day that ends in such a night, at midnight.
        let day = (0..400).find(|d| crate::data::nights::Night::of(g.places.world.seed, *d) as u32 == n).unwrap_or(0);
        g.clock = f64::from(day) * crate::sim::game::DAY_SECONDS + crate::sim::game::GREY_SECONDS + 60.0;
    }
    // `lift:n,inside,floor`: before the n-th elevator of the town, or in it, with its doors open there.
    if &*name == "lift" {
        use crate::sim::lift::{DEEP, FRONT, Lift};
        let d = g.places.world.downtown;
        let found = (-4..=4).flat_map(|x| (-4..=4).map(move |z| d + IVec2::new(x, z))).flat_map(|c| (0..g.places.chunk(c).shafts.len()).map(|n| (c, n as u8)).collect::<Vec<_>>()).nth(at(0, 0.0) as usize);
        if let Some((c, n)) = found {
            let (s, _) = g.places.lift(c, n).expect("it was just there");
            let (inside, floor) = (at(1, 0.0) > 0.0, at(2, 0.0) as u8);
            g.places.lifts.insert((c, n), Lift { up: f32::from(floor), pace: 0.0, goal: floor, open: 1.0, wait: 1.0e6, calls: 0, tune: 0.0 });
            let spot = s.place(Vec3::new(if inside { -0.3 } else { 0.0 }, f32::from(floor) * s.tall + 0.05, if inside { -0.35 } else { DEEP + FRONT + 1.1 }));
            g.need_land(spot);
            g.move_to(spot);
            g.hero.yaw = crate::sim::body::toward(crate::sim::body::xz(s.place(if inside { Vec3::new(0.8, 0.0, 0.3) } else { Vec3::ZERO }) - spot));
            g.hero.pitch = at(3, 0.0);
        }
    }
    // `held:n`: before the stairs of the n-th held tower of the town, where they are shut.
    // At a halt: which row of them, south or north of the line (0, 1), how far from the platform's middle, whether inside, seconds into the wait.
    if &*name == "halt" {
        use crate::sim::train;
        let (row, south) = (at(0, 0.0) as i32, at(1, 0.0) < 0.5);
        let c = IVec2::new(crate::sim::world::RAIL_AT, row * train::HALTS);
        let wait = train::due(c, south, g.clock).unwrap_or(0.0);
        g.clock += f64::from(wait) + f64::from(at(5, 2.0));
        let p = train::platform(c, south);
        let inside = at(3, 0.0) > 0.5;
        let x = if inside { crate::sim::world::middle_of(c).x + train::TRACK * if south { -1.0 } else { 1.0 } } else { p.x };
        g.move_to(Vec3::new(x, train::FLOOR + 0.05, p.z - 3.0 + at(2, 0.0)));
        g.hero.at.y = train::FLOOR + 0.05;
        g.hero.yaw = at(4, 0.0);
        if at(6, 0.0) > 0.5 { g.hero.bench = Some(train::Seated { south, side: if at(6, 0.0) > 1.5 { 1.0 } else { -1.0 }, off: at(2, 0.0), t: 0.0 }); }
    }
    if &*name == "held" {
        let d = g.places.world.downtown;
        let all: Vec<IVec2> = (-4..=4).flat_map(|x| (-4..=4).map(move |z| d + IVec2::new(x, z))).filter(|c| g.places.chunk(*c).throne.is_some()).collect();
        if let Some(c) = all.get(at(0, 0.0) as usize) {
            g.places.climbs.insert(*c, crate::sim::garrison::Climb { held: 0, left: 5 });
            if let Some(f) = (0..30).find_map(|n| g.places.shut_stairs(*c).find(|f| f.floor == n).copied()) {
                g.places.climbs.insert(*c, crate::sim::garrison::Climb { held: f.floor, left: 5 });
                let mid = ((f.min + f.max) / 2.0).with_y(f.min.y + 0.05);
                let home = g.places.chunk(*c).homes.iter().filter(|h| h.tower && mid.cmpge(h.min).all() && mid.cmple(h.max).all()).map(|h| (h.min + Vec3::new(0.6, -0.5, 0.6), h.max - Vec3::new(0.6, 0.0, 0.6))).next().unwrap_or((Vec3::MIN, Vec3::MAX));
                let side = (0..16).map(|n| { let a = n as f32 * 0.3927; mid + Vec3::new(a.sin(), 0.0, a.cos()) * 3.6 }).find(|p| p.cmpge(home.0).all() && p.cmple(home.1).all() && g.places.blocked(*p + Vec3::Y * 0.1, 0.3, 1.7).is_none() && g.places.sees(*p + Vec3::Y * 1.5, mid + Vec3::Y * 1.5 + (*p - mid).with_y(0.0).normalize() * 1.9)).unwrap_or(mid);
                g.need_land(side);
                g.move_to(side);
                g.hero.yaw = crate::sim::body::toward(crate::sim::body::xz(mid - side));
            }
        }
    }
    // `climbs:what,up`: a lighthouse (0), a lookout (1) or a radio mast (2), from its foot or so many metres up.
    if &*name == "climbs" {
        use crate::{data::finds::Find, sim::chunk::Station};
        let what = at(0, 0.0) as u8;
        let spot = (-22..22).flat_map(|x| (-22..22).map(move |z| IVec2::new(x, z))).find_map(|c| {
            let k = crate::sim::make::make(&g.places.world, c);
            match what { 2 => k.stations.iter().find(|s| s.0 == Station::Mast).map(|s| s.1 - Vec3::new(4.85, 0.9, 0.6)), w => k.finds.iter().find(|f| f.what == if w == 0 { Find::Lighthouse } else { Find::Lookout }).map(|f| f.at) }
        });
        if let Some(spot) = spot { let from = spot + Vec3::new(at(1, 9.0), 0.0, at(2, -9.0)); place(&mut g, from.x, from.z, crate::sim::body::toward(crate::sim::body::xz(spot - from))); g.hero.at.y += at(3, 0.0); g.hero.pitch = at(4, 0.3) }
    }
    let face = |g: &Game| crate::sim::body::flat(g.hero.yaw);
    // `wreck:n,metres,aside,opened`: behind the boot of the n-th old car of the town, shut or looted.
    if &*name == "wreck" {
        let boots: Vec<(IVec2, u16, crate::sim::contact::Section)> = (-4..8).flat_map(|x| (-8..4).map(move |z| IVec2::new(x, z))).flat_map(|c| {
            let k = g.places.chunk(c);
            k.holds.iter().enumerate().filter(|(_, h)| h.kind == crate::sim::chunk::Holds::Trunk).map(|(n, _)| (c, n as u16, k.lies.holds[n].section)).collect::<Vec<_>>()
        }).filter(|(_, _, s)| s.half.y < 0.1 && (s.half.x - 0.75).abs() < 0.01).collect();
        if let Some((c, n, s)) = boots.get(at(0, 0.0) as usize % boots.len().max(1)).copied() {
            let (out, side) = (s.turn * Vec3::Z, s.turn * Vec3::X);
            let p = s.at + out * at(1, 1.8) + side * at(2, 0.5);
            g.move_to(Vec3::new(p.x, g.places.ground(p.x, p.z) + 0.05, p.z));
            let to = s.at - g.hero.eye();
            (g.hero.yaw, g.hero.pitch) = ((-to.x).atan2(-to.z), (to.y / to.xz().length().max(0.1)).atan());
            if at(3, 0.0) > 0.0 { let day = g.day(); g.places.changed.entry(c).or_default().opened.insert(n, day); }
        }
    }
    // `aimed:x,z,yaw,pitch,sight,charm,coat,aim`: a rifle in hand, with this on it.
    if &*name == "aimed" {
        use crate::{data::guns::{GunKind, GunSeed, Maker}, sim::body::Hand};
        let mut s = GunSeed { seed: 5, maker: Maker::Hollis, kind: GunKind::Rifle, rare: Rare::Fine, level: 10, worked: crate::data::fits::Worked::NOT }.with(oz_core::arsenal::slot::OPTIC, at(4, 1.0) as u8);
        (s.worked.charm, s.worked.coat) = (at(5, 0.0) as u8, at(6, 0.0) as u8);
        g.hero.life.guns[0] = Some(Item::gun(s));
        g.hero.life.hand = Hand::Gun(0);
        g.hero.arms.drawn = 9.0;
        g.hero.dress();
    }
    // `road:x,z,yaw,pitch,n,metres`: the n-th thing that can happen by the road, so many metres ahead.
    if &*name == "road" {
        g.first_fell = true;
        let f = face(&g);
        let p = g.hero.at + Vec3::new(f.x, 0.0, f.y) * at(5, 4.0);
        let p = Vec3::new(p.x, g.places.ground(p.x, p.z), p.z);
        g.begin_event(at(4, 0.0) as usize % crate::data::happenings::HAPPENINGS.len(), p, None);
        if let Some(e) = g.events.last_mut() { e.yaw = g.hero.yaw + std::f32::consts::PI - 0.4 }
    }
    // `more:x,z,yaw,pitch,n`: the later kinds, six at a time.
    if &*name == "more" {
        g.first_fell = true;
        g.hero.life.hand = crate::sim::body::Hand::Blade;
        let n = at(4, 0.0) as usize;
        let f = face(&g);
        let side = Vec2::new(-f.y, f.x);
        for (i, k) in Kind::ALL.into_iter().skip(Kind::Bellhop as usize + n * 6).take(6).enumerate() {
            let s = i as f32 * 1.5 - 3.75;
            let d = if k.facts().great || k.facts().tall > 3.0 { 9.0 } else { 5.4 };
            let p = g.hero.at + Vec3::new(f.x, 0.0, f.y) * d + Vec3::new(side.x, 0.0, side.y) * s * d / 5.4;
            let p = Vec3::new(p.x, g.places.ground(p.x, p.z), p.z);
            let to = g.hero.at;
            let e = g.spawn(k, 6, p);
            e.yaw = toward(Vec2::new(to.x - p.x, to.z - p.z)) + 0.25;
            e.mind.calm = true;
            e.mind.wait = 1000.0;
        }
    }
    // `meet:x,z,yaw,pitch,n,fate,seconds,used,metres,hour,back`: the n-th of those that come one's way, so many
    // metres ahead, after so many seconds, when so many of its handles have been used, one a second.
    // What goes by begins so many metres back along its way.
    if &*name == "meet" {
        use crate::{data::encounters::Meeting, sim::{Input, game::Ask}};
        g.first_fell = true;
        g.chapter = 99;
        g.clock = f64::from(at(9, 240.0));
        g.hero.life.hand = crate::sim::body::Hand::Blade;
        g.hero.life.bag.put(Heap { what: Stuff::Token, many: 500 });
        let what = Meeting::ALL[at(4, 0.0) as usize % Meeting::MANY];
        let f = face(&g);
        let p = g.hero.at + Vec3::new(f.x, 0.0, f.y) * at(8, 6.0);
        let p = Vec3::new(p.x, g.places.ground(p.x, p.z), p.z);
        // What goes by goes across.
        let to = Vec2::new(p.x - f.y * 40.0 + f.x * 8.0, p.z + f.x * 40.0 + f.y * 8.0);
        let p = p - Vec3::new(to.x - p.x, 0.0, to.y - p.z).normalize_or_zero() * at(10, 0.0);
        let p = Vec3::new(p.x, g.places.ground(p.x, p.z), p.z);
        let id = g.begin_encounter(what, p, Some((to, Some(at(5, 0.0) as u8))));
        let (here, yaw, mut used) = (g.hero.at, g.hero.yaw, 0.0);
        for n in 0..(at(6, 1.0) * 60.0) as u32 {
            g.step(&Input { yaw, ..Input::default() });
            if used >= at(7, 0.0) { continue }
            g.hero.at = here;
            if n % 60 != 30 { continue }
            let Some(e) = g.encounters.iter().find(|e| e.id == id).cloned() else { break };
            let all = g.handles(&e);
            if all.is_empty() { continue }
            let h = &all[used as usize % all.len()];
            // One stands beside it for as long as that takes.
            g.hero.at = Vec3::new(h.at.x, here.y, h.at.z) - Vec3::new(f.x, 0.0, f.y);
            g.ask(Ask::Meet { id, n: h.n, paid: h.asks });
            g.hero.at = here;
            used += 1.0;
        }
    }
    // `cut:n,shot,share`: a film of the story, standing in one of its shots. 98 is the end of it all, and 99 how it begins.
    if &*name == "cut" {
        g.first_fell = true;
        let n = at(0, 0.0) as u8;
        let beat = match n { 98 => crate::sim::story::Beat::Ends, 99 => crate::sim::story::Beat::Begins, _ => crate::sim::story::Beat::Found([0; 3]) };
        let p = g.hero.at + Vec3::new(1.6, 0.0, -2.6);
        if let Some(c) = crate::data::lore::CHAPTERS.get(usize::from(n)) { g.chapter = n; g.quests.clear(); g.scene = Some((Vec3::new(p.x, g.places.support(p + Vec3::Y, 0.3, 2.0), p.z), c.scene)) }
        g.news.clear();
        play.reel.again(if n > 97 { 0 } else { n }, beat, p);
    }
    // `tale:x,z,yaw,pitch,n`: what stands where a chapter ends, and what is said of it.
    if &*name == "tale" {
        g.first_fell = true;
        g.hero.life.hand = crate::sim::body::Hand::Blade;
        let n = at(4, 0.0) as usize % crate::data::lore::CHAPTERS.len();
        let f = face(&g);
        let p = g.hero.at + Vec3::new(f.x, 0.0, f.y) * at(5, 3.6);
        let c = &crate::data::lore::CHAPTERS[n];
        g.chapter = n as u8;
        g.quests.clear();
        g.news.clear();
        g.scene = Some((Vec3::new(p.x, g.places.support(p + Vec3::Y, 0.3, 2.0), p.z), c.scene));
        g.news.push(if at(6, 0.0) > 0.0 { crate::sim::game::News::Tale { title: "MARROW, ON THE RADIO", words: c.calls[0], radio: true } } else { crate::sim::game::News::Tale { title: c.title, words: c.found, radio: false } });
    }
    // `touch:n,which,metres,how,aside,clock`: the so-many-th thing to touch of that line of the table (from 200
    // on: what belongs to that secret), seen from so far before it; tapped, held or struck if `how` is 1, 2 or 3.
    if &*name == "touch" { stands_at_touch(&mut g, at(0, 0.0) as usize, at(1, 0.0) as usize, at(2, 2.0), at(3, 0.0) as u8, at(4, 0.4), at(5, 240.0)) }
    // `fire:x,z,yaw,pitch,n`: with so many embers in the great fire.
    if &*name == "fire" { g.embers = at(4, 10.0) as u16; g.first_fell = true }
    // `play:x,z,yaw,pitch,n`: what is done together, one after another.
    if &*name == "play" {
        use crate::sim::{chunk::Station, game::{EMOTES_FROM, Emote}, pastime::{Pot, Rolled, Sport, VAULT, MAST}};
        g.first_fell = true;
        g.hero.life.hand = crate::sim::body::Hand::Blade;
        // To the nearest of what it takes, if there is none here.
        let wants = match at(4, 0.0) as u8 { 1 => Some(Station::Race), 20..=27 => Some(Station::Speaker), _ => None };
        if let Some(what) = wants {
            let from = crate::sim::world::chunk_of(g.hero.at);
            let mut all: Vec<IVec2> = (-12..=12).flat_map(|x| (-12..=12).map(move |z| from + IVec2::new(x, z))).collect();
            all.sort_by_key(|c| (*c - from).length_squared());
            if let Some(p) = all.into_iter().find_map(|c| g.places.chunk(c).stations.iter().find(|s| s.0 == what).map(|s| s.1)) && p.distance(g.hero.at) > 20.0 {
                g.move_to(p + Vec3::new(1.6, 0.0, 1.6));
                g.hero.at.y = g.places.support(g.hero.at + Vec3::Y, 0.3, 2.0);
            }
        }
        let here = g.hero.at;
        let c = crate::sim::world::chunk_of(here);
        let one = |g: &mut Game, what: Station| g.places.chunk(c).stations.iter().find(|s| s.0 == what).map_or(here, |s| s.1);
        match at(4, 0.0) as u8 {
            1 => { let p = one(&mut g, Station::Race); g.begins(Sport::Race, p); if let Some(p) = &mut g.pastime { p.t = 9.0; for e in &mut p.entrants { e.score = at(5, 0.0) as i16 } } }
            2 => { g.hero.life.hand = crate::sim::body::Hand::Gun(1); let p = one(&mut g, Station::Range); g.begins(Sport::Range, p); if let Some(p) = &mut g.pastime { p.t = at(5, 5.0) } }
            3 => { let p = one(&mut g, Station::Mast); g.begins(Sport::Mast, p); if let Some(p) = &mut g.pastime { p.t = 50.0 } }
            4 => { let day = g.day(); g.places.changed.entry(c).or_default().opened.insert(VAULT, day); g.wheels.clear() }
            5 => g.hero.emote = Some(Emote { what: at(5, 1.0) as u8, t: 1.0, yaw: g.hero.yaw + 3.6, met: false }),
            6 => { let p = one(&mut g, Station::Dice); g.rolled = Some((Rolled { at: p, throws: vec![(Some(0), [6, 5]), (Some(1), [2, 3]), (None, [4, 1])], winner: Some(0), pot: 30 }, 0.4)); g.pot = Some(Pot { at: p, left: 4.0, who: vec![0, 1] }) }
            7 => { let f = face(&g); g.hoards.push(here + Vec3::new(f.x, 0.0, f.y) * 5.0) }
            8 => g.hero.rides = Some((at(5, 3.0) as u8, 0.0)),
            // `…,20 + n,seconds`: one of the games at a loudspeaker, so far into it.
            n @ 20..=27 => {
                let what = crate::sim::speaker::SPOKEN[usize::from(n - 20)];
                let p = one(&mut g, Station::Speaker);
                g.did.clear();
                while g.asks(p) != what && g.did_today(p, 14) < 8 { g.was_played(p) }
                g.begins(what, p);
                let long = at(5, 6.0) + 5.0;
                for _ in 0..(long * 60.0) as u32 { g.step(&crate::sim::Input::default()); g.hero.life.health = g.hero.most(); g.news.clear() }
            }
            10 => for x in [-9.0, 0.0, 8.0] { g.news.push(crate::sim::game::News::Firework(here + Vec3::new(face(&g).x * 26.0 + x, 15.0 + x * 0.3, face(&g).y * 26.0))) },
            9 => { let day = g.day(); g.places.changed.entry(c).or_default().opened.insert(MAST, day); }
            _ => {}
        }
        if at(6, 0.0) > 0.0 {
            let f = face(&g);
            for n in 0..3_u8 {
                let p = here + Vec3::new(f.x, 0.0, f.y) * (4.2 + f32::from(n % 2)) + Vec3::new(-f.y, 0.0, f.x) * (f32::from(n) * 1.9 - 1.9);
                let p = Vec3::new(p.x, g.places.support(p + Vec3::Y, 0.3, 2.0), p.z);
                let what = [7, 1, 0, 3, 4, 5, 6, 2][(usize::from(n) + at(6, 0.0) as usize - 1) % 8];
                g.mates.push(Mate { id: n + 1, name: ["WREN", "MOSS", "TIN"][usize::from(n)].into(), paint: n * 2 + 1, level: 12, at: p, down: false, stories: false, back_to_back: false, since: 0.0, pose: Pose { at: p, yaw: g.hero.yaw + 3.0, health: 90.0, doing: EMOTES_FROM + what, t: 1.1 + 0.2 * f32::from(n), ..g.pose() } });
            }
        }
    }
    if &*name == "pit" {
        g.first_fell = true;
        g.hero.life.hand = crate::sim::body::Hand::Gun(1);
        g.bout = Some(crate::sim::pit::Bout { round: 4, left: 0, wait: 0.2 });
        (g.hero.heat, g.hero.hot) = (100.0, crate::sim::ember::HOT_SECONDS);
    }
    if let "zoo" | "zoo2" = &*name {
        let f = face(&g);
        let side = Vec2::new(-f.y, f.x);
        let who: &[(Kind, f32, f32)] = if &*name == "zoo" { &[(Kind::Magpie, 3.4, -1.7), (Kind::Nurse, 4.6, -0.6), (Kind::Postmaster, 4.8, 0.8), (Kind::Doorman, 4.6, 2.3), (Kind::Photographer, 5.0, -2.2), (Kind::Vendor, 6.4, -3.9)] } else { &[(Kind::Plough, 6.0, -2.8), (Kind::Champion, 5.4, 0.2), (Kind::Matron, 7.4, 3.6)] };
        for (k, d, s) in who {
            let p = g.hero.at + Vec3::new(f.x, 0.0, f.y) * *d + Vec3::new(side.x, 0.0, side.y) * *s;
            let p = Vec3::new(p.x, g.places.ground(p.x, p.z), p.z);
            let to = g.hero.at;
            let e = g.spawn(*k, 6, p);
            e.yaw = toward(Vec2::new(to.x - p.x, to.z - p.z)) + s * 0.06;
            e.mind.calm = true;
        }
    }
    if matches!(&*name, "fight" | "juice" | "night") {
        let f = face(&g);
        let side = Vec2::new(-f.y, f.x);
        for (n, k) in [Kind::Husk, Kind::Lamphead, Kind::Usher, Kind::Runner, Kind::Strider].into_iter().enumerate() {
            let p = g.hero.at + Vec3::new(f.x, 0.0, f.y) * (4.5 + n as f32 * 1.9) + Vec3::new(side.x, 0.0, side.y) * [0.6, -2.2, 2.8, -1.0, 4.0][n];
            let p = Vec3::new(p.x, g.places.ground(p.x, p.z), p.z);
            let level = 9 + n as u8;
            let to = g.hero.at;
            let e = g.spawn(k, level, p);
            e.yaw = toward(Vec2::new(to.x - p.x, to.z - p.z));
            e.mood = Mood::Hunt;
            if n == 0 { e.health *= 0.6; e.plate = 0.4 }
        }
    }
    if name == "crier" {
        // `crier:x,z,yaw,pitch,metres,broken,awake,which`: one as tall as a house, so far ahead.
        let f = face(&g);
        let (p, to) = (g.hero.at + Vec3::new(f.x, 0.0, f.y) * at(4, 30.0), g.hero.at);
        g.hero.pitch = at(3, 0.0);
        let e = g.spawn(Kind::GIANTS[at(7, 1.0) as usize % Kind::GIANTS.len()], 3, Vec3::new(p.x, g.places.ground(p.x, p.z), p.z));
        e.yaw = toward(Vec2::new(to.x - p.x, to.z - p.z));
        e.broken = at(5, 0.0) as u8;
        if at(6, 0.0) > 0.0 { e.mood = Mood::Hunt } else { e.mind.calm = true; e.mind.goal = Some(p + Vec3::new(f.x, 0.0, f.y) * -60.0); e.mood = Mood::Walk }
    }
    if name == "range" {
        // `range:x,z,yaw,pitch,kind`: three of a kind that stand still and are shot at: see `at_the_range`.
        let f = face(&g);
        for n in [-1.0, 0.0, 1.0_f32] {
            let p = g.hero.at + Vec3::new(f.x, 0.0, f.y) * 4.6 + Vec3::new(-f.y, 0.0, f.x) * (n * 1.5 - 0.9);
            let to = g.hero.at;
            let e = g.spawn(Kind::ALL[at(4, 0.0) as usize % Kind::ALL.len()], 1, Vec3::new(p.x, g.places.ground(p.x, p.z), p.z));
            e.yaw = toward(Vec2::new(to.x - p.x, to.z - p.z));
            e.mind.calm = true;
        }
    }
    if matches!(&*name, "friends" | "camp" | "party" | "shown" | "map" | "trade") {
        let f = face(&g);
        for (n, who) in ["WREN", "MOSS", "TIN"].into_iter().enumerate() {
            let p = g.hero.at + Vec3::new(f.x, 0.0, f.y) * (3.5 + n as f32) + Vec3::new(-f.y, 0.0, f.x) * (n as f32 * 1.7 - 1.7);
            let at = Vec3::new(p.x, g.places.ground(p.x, p.z), p.z);
            let gun = g.hero.life.guns[n % 2].and_then(|i| if let Item::Gun { seed, .. } = i { Some(seed) } else { None });
            let down = (n == 2).then_some(31.0);
            g.mates.push(Mate { id: n as u8 + 1, name: who.into(), paint: n as u8 * 2 + 1, level: 12, at, down: down.is_some(), stories: false, back_to_back: false, since: 0.0, pose: Pose { at, yaw: g.hero.yaw + 2.6, health: 0.8 - 20.0 * n as f32, gun, down, lamp: n == 0, ..Pose::default() } });
        }
        let at = g.hero.at + Vec3::new(f.x, 0.4, f.y) * 9.0;
        g.pings.push(crate::sim::together::Pinged { who: 1, at, what: crate::sim::together::Pointed::Chest, left: 99.0 });
        g.marks.push((2, g.hero.at + Vec3::new(120.0, 0.0, -90.0)));
    }
    if name == "map" { let at = g.hero.at; for (n, d) in [(-190.0, 60.0), (210.0, 130.0), (80.0, -170.0)].into_iter().enumerate() { let p = at + Vec3::new(d.0, 0.0, d.1); for _ in 0..=n { g.next_note(p) } } g.set_mark(at + Vec3::new(520.0, 0.0, 300.0)) }
    if name == "car" {
        // `car:x,z,yaw,pitch,kind,n`: on the road, on the way out; with n of them standing in the way.
        for n in 0..at(5, 0.0) as u32 {
            let f = face(&g);
            let p = g.hero.at + Vec3::new(f.x, 0.0, f.y) * (24.0 + n as f32 * 3.0) + Vec3::new(-f.y, 0.0, f.x) * (n as f32 * 1.3).sin();
            g.spawn([Kind::Husk, Kind::Runner, Kind::Hound][n as usize % 3], 2, p).mind.calm = true;
        }
        let kind = [CarKind::Hatch, CarKind::Pickup, CarKind::Van, CarKind::Truck, CarKind::Bike][at(4, 1.0) as usize % 5];
        let id = g.new_id();
        let mut c = crate::sim::car::Car::new(id, kind, g.hero.at + Vec3::Y * 0.2, g.hero.yaw, 1.0);
        (c.fuel, c.used, c.lamps) = (20.0, true, true);
        c.vel = face(&g) * 17.0;
        g.cars.push(c);
        g.settle(g.me, crate::sim::game::Ask::Sit { car: id, seat: 0 });
        g.hero.board = None;
    }
    if name == "aboard" { aboard(&mut g, &more) }
    // `shown`: a friend holds something up.
    if name == "shown" { let what = loot_of(3).into_iter().find(|i| matches!(i, Item::Gun { .. })).unwrap_or(g.hero.life.bag.items[0]); g.news.push(crate::sim::game::News::Shown { by: 1, what }) }
    if name == "smith" {
        use crate::data::fits::Fit;
        for (n, fit) in Fit::all().enumerate().filter(|(n, _)| n % 2 == 0) { g.hero.life.bag.items.push(Item::Fit { fit, id: n as u32 }) }
        play.desk.place = at(4, 0.0) as usize;
    }
    if name == "trade" {
        g.trade_with(1);
        let (a, b) = (g.hero.life.bag.items[0], g.hero.life.bag.items[4]);
        let theirs = crate::sim::trade::Offer { heaps: vec![Heap { what: Stuff::Shell, many: 24 }, Heap { what: Stuff::Patch, many: 2 }], items: vec![b] };
        g.settle(1, crate::sim::game::Ask::Table(crate::sim::trade::Says::Come(0)));
        g.settle(1, crate::sim::game::Ask::Table(crate::sim::trade::Says::Lay(theirs)));
        let theirs = crate::sim::trade::Offer { heaps: vec![Heap { what: Stuff::Shell, many: 60 }, Heap { what: Stuff::Rocket, many: 3 }], items: loot_of(9) };
        g.settle(1, crate::sim::game::Ask::Table(crate::sim::trade::Says::Carries(theirs)));
        let wants = vec![crate::sim::trade::Wish::Item(g.hero.life.bag.items[2].tag()), crate::sim::trade::Wish::Heap(Stuff::Patch)];
        g.settle(1, crate::sim::game::Ask::Table(crate::sim::trade::Says::Wants(wants)));
        g.lay_item(a);
        g.lay_heap(Stuff::Light, 30);
    }
    let _ = bodies::LOOKS;
    play.look = Vec2::new(g.hero.yaw, at(3, 0.0));
    play.enter(g);
    play.look = Vec2::new(play.game.as_ref().map_or(0.0, |g| g.hero.yaw), at(3, 0.0));
    play.open = match &*name {
        "gear" => Some(Open::Pack(0)), "smith" => Some(Open::Smith(crate::sim::deeds::Slot::Gun(0))), "map" => Some(Open::Pack(1)), "self" => Some(Open::Pack(2)), "party" => Some(Open::Pack(3)), "notes" => Some(Open::Pack(4)), "trade" => Some(Open::World(Page::Trade)),
        "pause" => Some(Open::Pause), "bench" => Some(Open::World(Page::Bench)), "cook" => Some(Open::World(Page::Cook)), "chest" => Some(Open::World(Page::Chest(crate::sim::game::Keep::Stash))), "teacher" => Some(Open::World(Page::Teacher)),
        "board" => { let at = play.game.as_ref().map_or(Vec3::ZERO, |g| g.hero.at); Some(Open::World(Page::Quests(at))) }
        _ => None,
    };
    if name == "build" { play.build = Some((at(4, 0.0) as usize, 0)) }
    // `known:shelf,scale`: the map after many nights, with everything found that is anywhere near.
    if name == "known" && let Some(g) = &mut play.game {
        let (chunks, found) = (-5..=5).flat_map(|x| (-5..=5).map(move |z| IVec2::new(x * 8, z * 8))).fold((Vec::new(), Vec::new()), |mut all, c| { let (a, b) = g.mast_shows(c); all.0.extend(a); all.1.extend(b); all });
        g.seen.extend(chunks);
        for k in found { if !g.known.iter().any(|o| o.at == k.at) { g.known.push(k) } }
        for n in 0..5 { let from = g.hero.at + Vec3::X * n as f32 * 120.0; if let Some(q) = g.offer_near(from) { g.quests.push(q) } }
        let mid = Vec2::new(g.hero.at.x, g.hero.at.z);
        play.desk.shelf = super::signs::Shelf::ALL[at(0, 0.0) as usize % 11];
        play.desk.only = at(3, 0.0) > 0.0;
        play.desk.map = Some((mid, at(1, 0.1)));
        play.open = if at(2, 1.0) > 0.0 { Some(Open::Pack(1)) } else { None };
    }
    // `story:chapter,line`: the page of the story, with so much of it behind one.
    if name == "story" && let Some(g) = &mut play.game { g.chapter = at(0, 5.0) as u8; g.quests.clear(); g.begin_story(); g.news.clear(); play.open = Some(Open::Pack(super::pages::STORY)); play.desk.note = at(1, 1.0) as usize }
    // `quests:line`: what there is to do, with a few taken from a board.
    if name == "quests" && let Some(g) = &mut play.game {
        for n in 0..4 { let from = g.hero.at + Vec3::X * 64.0 * n as f32; if let Some(q) = g.offers(from).into_iter().nth(n % 2) { g.takes_on(q) } }
        for q in &mut g.quests { if let Some((_, of)) = q.progress() { q.left = of - of / 3 } }
        play.desk.quest = at(0, 1.0) as usize;
        play.open = Some(Open::Pack(super::pages::QUESTS));
    }
    // `built:line`: the page of what can be put up, in a small home.
    if name == "built" && let Some(g) = &mut play.game {
        use crate::data::recipes::Works::{Bench, Cot, Lamp, Rug, Speaker, Stall};
        let (here, way) = (g.hero.at, crate::sim::body::flat(g.hero.yaw));
        let to = |a: f32, b: f32| here + Vec3::new(way.x * a - way.y * b, 0.0, way.y * a + way.x * b);
        for (what, at) in [(Stall, to(4.0, -1.6)), (Speaker, to(4.2, 1.2)), (Bench, to(5.5, 3.2)), (Cot, to(3.0, 3.0)), (Lamp, to(3.0, 0.0)), (Rug, to(2.4, -3.0))] { g.settle(g.me, crate::sim::game::Ask::Place { what, at, turn: 0 }) }
        play.desk.place = at(0, 0.0) as usize;
        if at(1, 1.0) > 0.0 { play.open = Some(Open::Pack(super::pages::BUILD)) }
    }
    // `comers`: some of them come from all sides.
    if name == "comers" && let Some(g) = &mut play.game {
        // Far enough out that they are not held off by the lights of a town.
        let out = Vec3::new(40.0, 0.0, 420.0);
        g.move_to(out);
        g.hero.at.y = g.places.ground(out.x, out.z);
        for n in 0..6 {
            let a = g.hero.yaw + 0.5 + n as f32 * 1.0;
            let p = g.hero.at + Vec3::new(a.sin(), 0.0, a.cos()) * (5.0 + 4.0 * n as f32);
            let f = g.comes_in(crate::data::foes::Kind::Husk, 3, p);
            (f.mood, f.mind.goal) = (crate::sim::foe::Mood::Hunt, None);
        }
    }
    if name == "map" && let Some(g) = &mut play.game { for x in -22_i32..=22 { for z in -20_i32..=20 { if x * x + z * z > 330 { continue } g.seen.insert(IVec2::new(x, z)); } } }
}

/// A few things somebody else might carry.
fn loot_of(seed: u64) -> Vec<Item> {
    let mut rng = Rng::new(seed);
    (0..7).map(|_| loot::thing(&mut rng, 14, 2.0, Rare::Plain, None)).collect()
}

/// Frames between one press and the next of `COLDSTART_KEYS`, and before the first of them.
const KEY_FRAMES: u32 = 4;
const FIRST_KEY: u32 = 14;
/// How far the mouse goes in a frame of looking round, in counts.
const LOOKS: f32 = 14.0;

/// Plays as a hand would: `COLDSTART_KEYS=DOWN,PAD_SOUTH,W*90,LOOK*40,WAIT*30`. Ways are the cross of a pad, all
/// else is what it is called in the settings file; the number says for how many frames. `LOOK` turns to the
/// right, `BACK` to the left. With `COLDSTART_SHOW=title` it begins where everybody does.
/// Says when it is through.
fn types(d: &mut Devices, frame: u32) -> bool {
    let Ok(keys) = std::env::var("COLDSTART_KEYS") else { return true };
    let Some(mut n) = frame.checked_sub(FIRST_KEY) else { return false };
    if keys.contains("PAD") { d.device = oz_input::hands::Device::Pad }
    let words: Vec<&str> = keys.split(',').collect();
    // `W+LSHIFT*30`: two at once; what is in the next word as well is not let go of between them.
    let binds = |i: usize| -> Vec<&str> { words.get(i).map_or(Vec::new(), |w| w.split('*').next().unwrap_or_default().split('+').collect()) };
    for (i, word) in words.iter().enumerate() {
        let (word, long) = word.split_once('*').map_or((*word, KEY_FRAMES), |(w, n)| (w, n.parse().unwrap_or(KEY_FRAMES)));
        // The last frame of each is for letting go.
        if n >= long { n -= long; continue }
        use oz_input::hands::Direction::*;
        let way = match word { "UP" => Some(Up), "DOWN" => Some(Down), "LEFT" => Some(Left), "RIGHT" => Some(Right), _ => None };
        if way.is_some() { if n == 0 { d.nav.step = way } return false }
        match word { "WAIT" => return false, "LOOK" => { d.mouse.x += LOOKS; return false } "BACK" => { d.mouse.x -= LOOKS; return false } _ => {} }
        for part in word.split('+') {
            // Looking about while something is held.
            if part == "LOOK" { d.mouse.x += LOOKS; continue }
            if part == "BACK" { d.mouse.x -= LOOKS; continue }
            let Some(bind) = oz_input::hands::Bind::parse(part) else { warn!("No such button: {part}"); continue };
            // Held, it is not pressed anew each frame.
            if n + 1 == long && !binds(i + 1).contains(&part) { d.release(bind) } else if n == 0 && !(i > 0 && binds(i - 1).contains(&part)) { d.press(bind) } else { d.hold(bind) }
        }
        return false;
    }
    true
}

/// Frames after which one of [`happens`] is answered.
const ANSWERED: u32 = 16;

/// `event:n,every,turn,x,z,far,yaw,clock`: the happenings from the so-many-th on, and after them the meetings, each
/// of them for so many frames, there and so far ahead. With a turn from 0 on they are answered, and that is what comes
/// of it: the so-many-th of its own.
/// The first frame of the first picture is the first of the first one, if it is asked for early enough.
fn happens(play: &mut Play, d: &mut Devices, frame: u32, more: &[f32]) {
    let at = |n: usize, usual: f32| more.get(n).copied().unwrap_or(usual);
    let every = at(1, 20.0).max(4.0) as u32;
    let (n, t) = ((frame - 1) / every, (frame - 1) % every);
    let Some(g) = &mut play.game else { return };
    g.hero.life.health = g.hero.most();
    let use_it = oz_input::hands::Bind::parse("E");
    if t == 0 {
        use crate::data::encounters::Meeting;
        let what = (at(0, 0.0) as usize + n as usize) % (HAPPENINGS.len() + Meeting::MANY);
        let turn = (at(2, -1.0) >= 0.0).then(|| at(2, 0.0) as usize);
        g.events.clear();
        g.encounters.clear();
        g.drops.clear();
        g.foes.retain(|f| !f.wild());
        g.hero.life.bag.put(Heap { what: Stuff::Token, many: 50 });
        let ahead = face_of(g);
        let p = g.hero.at + Vec3::new(ahead.x, 0.0, ahead.y) * at(5, 3.4);
        let p = Vec3::new(p.x, g.places.ground(p.x, p.z), p.z);
        let mut looks = p + Vec3::Y;
        if let Some(h) = HAPPENINGS.get(what) {
            let turn = turn.map(|t| h.turns[t % h.turns.len()]);
            g.begin_event(what, p, turn);
            info!("Shown: {} {:?}", h.name, turn);
        } else {
            let m = Meeting::ALL[what - HAPPENINGS.len()];
            // What goes by goes across; the rest stands there and looks at one.
            let goes = matches!(m.facts().place, crate::data::encounters::Where::Past | crate::data::encounters::Where::Over);
            let goal = if !goes { Vec2::NAN } else { Vec2::new(p.x - ahead.y * 40.0 + ahead.x * 8.0, p.z + ahead.x * 40.0 + ahead.y * 8.0) };
            let id = g.begin_encounter(m, p, Some((goal, Some(turn.unwrap_or(0) as u8))));
            info!("Shown: {} {:?}", m.facts().name, turn);
            if let Some(e) = g.encounters.iter().find(|e| e.id == id) { looks = g.handles(e).first().map_or(e.at + Vec3::Y, |h| h.at) }
        }
        // What is pressed is what is looked at.
        let to = looks - g.hero.eye();
        play.look = Vec2::new(g.hero.yaw, to.y.atan2(to.x.hypot(to.z)));
    }
    if at(2, -1.0) >= 0.0 && let Some(b) = use_it { if t == ANSWERED { d.press(b) } else if t == ANSWERED + 2 { d.release(b) } }
}

/// How many frames there are for each place of a tour.
const TOUR_FRAMES: u32 = 40;

/// From place to place in one go, for many pictures: `COLDSTART_TOUR=x,z,yaw,pitch,up,touched;...` with
/// `COLDSTART_SHOW=at:x,z`. Each has forty frames, so `OPNIX_FRAMES=2,38,78,118`; the first is of nothing.
/// Where `touched` is not 0, a hand has been on all there is to come across. `up` is how high above the ground.
fn tours(play: &mut Play, frame: u32) {
    let (Ok(tour), Some(g)) = (std::env::var("COLDSTART_TOUR"), &mut play.game) else { return };
    let Some(stop) = tour.split(';').nth((frame / TOUR_FRAMES) as usize) else { return };
    let v: Vec<f32> = stop.split(',').filter_map(|p| p.parse().ok()).collect();
    let v = |n: usize| v.get(n).copied().unwrap_or(0.0);
    let at = Vec3::new(v(0), 0.0, v(1));
    if frame % TOUR_FRAMES <= 1 { g.need_land(at); g.foes.clear(); let y = g.places.support(Vec3::new(at.x, g.places.ground(at.x, at.z) + v(4) + 1.0, at.z), 0.3, 2.0); g.move_to(Vec3::new(at.x, y + 0.05, at.z)); if v(5) != 0.0 { g.touches_all_near() } }
    g.hero.life.health = 100.0;
    play.look = Vec2::new(v(2), v(3));
    // What is new is made ready beside the frames, and they are not to outrun it.
    if frame % TOUR_FRAMES < TOUR_FRAMES / 2 { std::thread::sleep(std::time::Duration::from_millis(60)) }
}

/// Everybody in or on something that stands: `aboard:x,z,yaw,pitch,kind,view,steer,board,aim`. It is seen from the front,
/// the left, the right, behind and above (view 0 to 4), or out of the eyes of whoever sits in seat `view - 5`. With `board` somebody is so far on the way to the seat beside the driver, or to
/// theirs if they play; with `aim` guns are up, so far to the left.
fn aboard(g: &mut Game, more: &[f32]) {
    let at = |n: usize| more.get(n).copied().unwrap_or(0.0);
    let kind = CarKind::ALL[at(4) as usize % CarKind::ALL.len()];
    let own = own_seat(at(5)).min(kind.facts().seats.len() as u8 - 1);
    let (id, yaw) = (g.new_id(), g.hero.yaw);
    let mut c = crate::sim::car::Car::new(id, kind, g.hero.at + Vec3::Y * 0.2, yaw, 1.0);
    (c.fuel, c.used, c.lamps, c.steer) = (20.0, true, true, at(6));
    let way = |seat: u8| crate::sim::car::Board { k: at(7), ..crate::sim::car::Board::into(kind, seat, kind.stands(seat, -1.0), 1.57 * kind.stands(seat, -1.0).x.signum()) };
    let gun = g.hero.life.guns[0].and_then(|i| if let Item::Gun { seed, .. } = i { Some(seed) } else { None });
    for (n, seat) in (0..kind.facts().seats.len() as u8).filter(|s| *s != own).enumerate() {
        let who = n as u8 + 1;
        c.seats[usize::from(seat)] = Some(who);
        let pose = Pose { at: g.hero.at, yaw: yaw + kind.place(seat).faces + at(8), health: 0.8, gun: gun.filter(|_| at(8) != 0.0), aim: f32::from(u8::from(at(8) != 0.0)), seat: Some((id, seat)), board: (at(7) > 0.0 && seat == 1).then(|| way(seat)), ..Pose::default() };
        g.mates.push(Mate { id: who, name: ["WREN", "MOSS", "TIN"][n % 3].into(), paint: n as u8 * 2 + 1, level: 12, at: g.hero.at, down: false, stories: false, back_to_back: false, since: 0.0, pose });
    }
    g.cars.push(c);
    g.settle(g.me, crate::sim::game::Ask::Sit { car: id, seat: own });
    g.hero.board = (at(7) > 0.0 && at(5) >= 5.0).then(|| way(own));
    g.hero.yaw = yaw + kind.place(own).faces + at(8);
}
/// Whose eyes a view of `aboard` is out of.
fn own_seat(view: f32) -> u8 { if view >= 5.0 { view as u8 - 5 } else { 0 } }

/// Holds the wheel and everybody on their way where they are, and looks at them from where it was asked.
fn holds_aboard(play: &mut Play) {
    let Ok(scene) = std::env::var("COLDSTART_SHOW") else { return };
    let more: Vec<f32> = scene.split(':').nth(1).unwrap_or_default().split(',').filter_map(|p| p.parse().ok()).collect();
    let at = |n: usize| more.get(n).copied().unwrap_or(0.0);
    let Some(g) = &mut play.game else { return };
    let Some(c) = g.cars.iter_mut().find(|c| g.hero.seat.is_some_and(|s| s.0 == c.id)) else { return };
    c.steer = at(6);
    if at(7) > 0.0 && let Some(b) = &mut g.hero.board { b.k = at(7) }
    let half = c.half();
    let (way, to) = match at(5) as u32 {
        0 => (Vec3::new(-0.75, 0.42, -1.0), 0.0), 1 => (Vec3::new(-1.0, 0.16, 0.0), 0.0), 2 => (Vec3::new(1.0, 0.30, -0.35), 0.0), 3 => (Vec3::new(0.5, 0.5, 1.0), 0.0), 4 => (Vec3::new(-0.01, 1.0, 0.25), 0.0),
        _ => return,
    };
    let from = c.out(Vec3::Y * (half.y + to) + way.normalize() * (half.z * 1.55 + 1.9));
    let d = (c.out(Vec3::Y * half.y) - from).normalize();
    play.film.camera = Some(super::film::Camera { at: from, yaw: (-d.x).atan2(-d.z), pitch: d.y.asin(), roll: 0.0, fov: 52.0 });
    play.film.shows_me = true;
}

/// What has to stay as it is until the picture is taken.
fn hold(name: &str, play: &mut Play) {
    // Played from the title, it is seen as a player sees it.
    if name != "title" { play.black = 0.0 }
    if name == "aboard" { holds_aboard(play) }
    if !matches!(name, "cut" | "title") { play.reel.clear() }
    if name == "cut" { let more: Vec<f32> = std::env::var("COLDSTART_SHOW").unwrap_or_default().split(':').nth(1).unwrap_or_default().split(',').filter_map(|p| p.parse().ok()).collect(); play.reel.stays(more.get(1).map_or(0, |n| *n as usize), more.get(2).copied().unwrap_or(0.75)) }
    // `COLDSTART_BARE=1` leaves the words off.
    if let Ok(bare) = std::env::var("COLDSTART_BARE") {
        play.film.bare = bare != "0";
    }
    // `quick` and `quick2`: the wheel of weapons and that of things, as they are once they are open.
    if let Some(n) = name.strip_prefix("quick") {
        play.still = true;
        if let Some(g) = &play.game { let by = if n.is_empty() { super::options::Do::Swap } else { super::options::Do::ItemNext }; let mut q = super::quick::Quick::new(g, by, (g.hero.life.hand, g.hero.life.item)); q.turn(1); for _ in 0..3 { q.turn(1) } play.quick = Some(q) }
    }
    // The wheel of gestures, as it is once it is open.
    if name == "wheel" { (play.shout, play.gestures, play.still) = (Some(Vec2::new(0.7, 0.05)), true, true); if let Some(g) = &mut play.game { g.hero.emote = None } }
    if let Some(g) = &mut play.game && matches!(name, "fight" | "juice" | "night" | "friends") { g.hero.life.health = g.hero.life.health.max(60.0) }
    if name == "juice" && let Some(g) = &mut play.game {
        // One after the other is shot at, falls, and leaves something.
        let n = g.steps;
        if n % 7 == 0 && n > 30 && let Some(f) = g.foes.iter().filter(|f| f.alive() && f.wild()).min_by(|a, b| a.at.distance(g.hero.at).total_cmp(&b.at.distance(g.hero.at))) {
            let blow = crate::sim::game::Blow { foe: f.id, harm: f.most * 0.4, shake: 9.0, element: crate::data::stuff::Element::None, takes: false, push: Vec2::ZERO, head: n % 14 == 0, at: f.head().0, blade: false };
            g.settle(g.me, crate::sim::game::Ask::Blow(blow));
        }
        if n == 60 { let at = g.hero.at + Vec3::new(face_of(g).x, 0.6, face_of(g).y) * 3.0; for i in g.hero.life.bag.items.iter().take(4).copied().collect::<Vec<_>>() { g.settle(g.me, crate::sim::game::Ask::Toss { at, vel: Vec3::new(0.4, 2.0, 0.6), item: i }); g.news.push(crate::sim::game::News::Got(crate::sim::loot::Loot::Item(i))) } }
        if n == 75 { g.news.push(crate::sim::game::News::Level(9)) }
    }
    if name == "range" && let Some(g) = &mut play.game { at_the_range(g) }
    if name == "aimed" && std::env::var("COLDSTART_SHOW").is_ok_and(|s| s.split(',').nth(7) != Some("0")) { play.film.hands = Some(crate::sim::Input { aim: true, ..Default::default() }) }
    if matches!(name, "friends" | "play") && let Some(g) = &mut play.game { for m in &mut g.mates { m.since = 0.0 } }
}

/// The steps at which those at the range are hit: a little first, and then for good.
const RANGE_HITS: [u64; 2] = [140, 300];

/// One is hit in the head, one in a shoulder and one in a leg, by the rules that a real shot goes by.
fn at_the_range(g: &mut Game) {
    let (ahead, from) = (face_of(g), g.hero.at);
    let mut ids: Vec<u32> = g.foes.iter().map(|f| f.id).collect();
    ids.sort_unstable();
    for f in g.foes.iter_mut().filter(|f| f.alive()) {
        // They stand where they were put, whatever they would rather do.
        let n = ids.iter().position(|id| *id == f.id).unwrap_or(0) as f32;
        let p = from + Vec3::new(ahead.x, 0.0, ahead.y) * 4.6 + Vec3::new(-ahead.y, 0.0, ahead.x) * (n * 1.5 - 2.4);
        (f.at.x, f.at.z, f.yaw, f.mind.target) = (p.x, p.z, toward(Vec2::new(from.x - p.x, from.z - p.z)), None);
        if f.mood != Mood::Stagger { f.mood = Mood::Look }
    }
    let Some(round) = g.foes.iter().filter(|f| f.alive()).map(|f| usize::from(f.felt.count)).min().filter(|n| RANGE_HITS.get(*n).is_some_and(|at| g.steps >= *at)) else { return };
    let mut all: Vec<_> = g.foes.iter().filter(|f| f.alive()).map(|f| (f.id, f.at, f.most, f.head(), f.facing(), f.kind.facts())).collect();
    all.sort_by_key(|f| f.0);
    for (n, (foe, at, most, head, ahead, facts)) in all.into_iter().enumerate() {
        let right = Vec3::new(-ahead.y, 0.0, ahead.x);
        let hit = match n { 0 => head.0, 1 => at + Vec3::Y * facts.tall * 0.72 + right * facts.wide * 0.8, _ => at + Vec3::Y * facts.tall * 0.25 + right * facts.wide * 0.3 };
        let way = Vec2::new(hit.x - g.hero.at.x, hit.z - g.hero.at.z).normalize_or(Vec2::Y);
        g.settle(g.me, crate::sim::game::Ask::Blow(crate::sim::game::Blow { foe, harm: most * if round == 0 { 0.3 } else { 1.2 }, shake: 1.0, element: crate::data::stuff::Element::None, takes: false, push: way, head: n == 0, at: hit, blade: false }));
    }
}

fn face_of(g: &Game) -> Vec2 {
    crate::sim::body::flat(g.hero.yaw)
}

/// `guns:x,z,yaw,pitch,maker,aimed,do,moments,frames,rare,from`: one kind of gun after the other in one's own hands, each at
/// so many moments of what is done with it, for so many frames: 0 only held, 1 a reload with a round left in it,
/// 2 one of an empty gun, 3 worked after a shot, 4 run with.
fn all_guns(play: &mut Play, frame: u32, more: &[f32]) {
    use crate::{data::{guns::{GunKind, GunSeed, Maker}, stuff::Rare}, sim::body::Hand};
    let at = |n: usize, usual: f32| more.get(n).copied().unwrap_or(usual);
    let (moments, every) = (at(7, 1.0).max(1.0) as u32, at(8, 6.0).max(1.0) as u32);
    let n = frame / every;
    let k = (n % moments) as f32 / moments as f32;
    let kind = GunKind::ALL[((n / moments) as usize + at(10, 0.0) as usize) % GunKind::ALL.len()];
    let seed = GunSeed { seed: 5, maker: Maker::ALL[at(4, 0.0) as usize % Maker::ALL.len()], kind, rare: Rare::ALL[at(9, 0.0) as usize % 8], level: 10, worked: crate::data::fits::Worked::NOT };
    let (aim, what) = (at(5, 0.0) > 0.5, at(6, 0.0) as u8);
    let Some(g) = &mut play.game else { return };
    g.foes.clear();
    if g.hero.gun().is_none_or(|(g, _)| g.seed != seed) || g.hero.life.hand != Hand::Gun(0) {
        g.hero.life.guns[0] = Some(Item::gun(seed));
        g.hero.life.hand = Hand::Gun(0);
        g.hero.dress();
    }
    g.hero.arms.drawn = 9.0;
    let whole = g.hero.gun().map_or(1.0, |(g, _)| g.stats.reload);
    g.hero.arms.reload = matches!(what, 1 | 2).then_some(whole * k);
    g.hero.arms.empty = what == 2;
    play.film.fired = Some(if what == 3 { (1.0 - k, 2.2 * (1.0 - k * 3.0).max(0.0)) } else { (0.0, 0.0) });
    play.film.hands = Some(crate::sim::Input { aim, ..Default::default() });
    (play.aims, play.runs) = (f32::from(u8::from(aim)), f32::from(u8::from(what == 4)));
}

/// Stands before the so-many-th thing of that kind near home, and looks at it.
fn stands_at_touch(g: &mut Game, n: usize, which: usize, metres: f32, how: u8, aside: f32, clock: f32) {
    use crate::sim::{game::Ask, touch::How};
    /// Chunks round home that are looked through.
    const REACH: i32 = 16;
    let mut chunks: Vec<IVec2> = (-REACH..=REACH).flat_map(|x| (-REACH..=REACH).map(move |z| IVec2::new(x, z))).collect();
    chunks.sort_by_key(|c| c.length_squared());
    let is = |t: &crate::sim::touch::Touch| if n < 200 { t.what as usize == n && t.part.is_none() } else { t.part.is_some_and(|p| p.0 as usize == n - 200 && p.1 == 0) };
    let found = chunks.into_iter().flat_map(|c| g.places.chunk(c).touches.iter().enumerate().filter(|(_, t)| is(t)).map(|(i, t)| ((c, i as u16), *t)).collect::<Vec<_>>()).nth(which);
    let Some((spot, t)) = found else { return };
    let from = t.out(Vec3::new(aside, 0.0, metres.max(0.5) + t.what.row().ahead));
    g.need_land(from);
    let y = g.places.support(from + Vec3::Y * 0.6, 0.3, 1.6);
    g.move_to(Vec3::new(from.x, y + 0.02, from.z));
    g.first_fell = true;
    g.clock = f64::from(clock);
    let to = t.aim() - g.hero.eye();
    (g.hero.yaw, g.hero.pitch) = (toward(Vec2::new(to.x, to.z)), to.y.atan2(to.x.hypot(to.z)));
    // That it was moved is nothing to be told of: the view would be levelled.
    g.news.clear();
    info!("{:?} at {} {}", t.what, spot.0, t.foot);
    let how = match how { 1 => How::Tap, 2 => How::Other, 3 => How::Struck, _ => return };
    g.settle(0, Ask::Touch { chunk: spot.0, n: spot.1, how, way: crate::sim::body::flat(g.hero.yaw) });
}

/// Which things are gone through by [`outlines`] after the parts of the cars.
const OUTLINED: [crate::data::touch::Touchy; 16] = {
    use crate::data::touch::Touchy as T;
    [T::Television, T::Fridge, T::Drawers, T::Cabinet, T::Sofa, T::Radio, T::Jukebox, T::Telephone, T::Tub, T::Washer, T::Curtain, T::Chair, T::Till, T::Shelf, T::Vending, T::Bench]
};

/// `outlines:n,every,clock`: stands before one thing that can be used after another, from the so-many-th on, each for so many frames, at
/// that hour: first every part of every car, then some of what is in houses, then a door, a chest, a lamp, a tap and what lies about.
fn outlines(play: &mut Play, frame: u32, more: &[f32]) {
    use crate::sim::{Input, car::Car, contact::{CarPart, Section, car_parts}, deeds::Thing};
    const KINDS: [CarKind; 5] = [CarKind::Hatch, CarKind::Pickup, CarKind::Van, CarKind::Truck, CarKind::Bike];
    /// Chunks round home that are looked through.
    const REACH: i32 = 9;
    let at = |n: usize, usual: f32| more.get(n).copied().unwrap_or(usual);
    let every = at(1, 20.0).max(4.0) as u32;
    let Play { game: Some(g), look, .. } = play else { return };
    g.clock = f64::from(at(2, 240.0));
    g.foes.retain(|f| !f.wild());
    g.events.clear();
    g.hero.life.health = g.hero.most();
    if !(frame - 1).is_multiple_of(every) { return }
    let n = at(0, 0.0) as usize + ((frame - 1) / every) as usize;
    let parts: Vec<(CarKind, CarPart)> = KINDS.into_iter().flat_map(|k| car_parts(k).into_iter().map(move |p| (k, p.0))).collect();
    // Looks at the middle of a box from so far, from the side its front is on or else from any other; whether it is meant then.
    let mut looks = |g: &mut Game, b: Section, is: &dyn Fn(&Thing) -> bool, foot: f32| -> bool {
        for far in [1.5_f32, 1.1, 2.0] { for turn in [0.35_f32, 0.0, -0.4, 0.8, -0.8, 1.6, -1.6, 2.4, -2.4, 3.1] {
            let out = b.turn * Quat::from_rotation_y(turn) * Vec3::Z * (far + b.half.x.min(b.half.z));
            let p = Vec3::new(b.at.x + out.x, foot, b.at.z + out.z);
            let y = g.places.support(p + Vec3::Y * 0.6, 0.3, 1.6);
            let p = Vec3::new(p.x, y + 0.02, p.z);
            if g.places.blocked(p + Vec3::Y * 0.4, 0.3, 1.3).is_some() { continue }
            g.move_to(p);
            for _ in 0..3 {
                let to = b.at - g.hero.eye();
                g.step(&Input { yaw: toward(Vec2::new(to.x, to.z)), pitch: to.y.atan2(to.x.hypot(to.z)), ..Input::default() });
            }
            // That it was moved is nothing to be told of: it would get dark, and the view be levelled.
            g.news.clear();
            *look = Vec2::new(g.hero.yaw, g.hero.pitch);
            if g.prompt().is_some_and(|p| is(&p.what)) { return true }
        } }
        false
    };
    if let Some((kind, part)) = parts.get(n) {
        let spot = Vec3::new(560.0, 0.0, 300.0);
        g.need_land(spot);
        g.cars.clear();
        let id = g.new_id();
        let mut c = Car::new(id, *kind, spot, 0.7, 1.0);
        (c.fuel, c.used, c.parts[0]) = (4.0, true, 0.4);
        let foot = spot.y;
        let b = c.part(*part);
        g.cars.push(c);
        let Some(mut b) = b else { return };
        // Whoever looks at a side of it stands on that side.
        let out = b.at - spot;
        b.turn = Quat::from_rotation_y(out.x.atan2(out.z));
        let met = looks(g, b, &|t| matches!((t, part), (Thing::Car(..), CarPart::Door(_)) | (Thing::Boot(_), CarPart::Back) | (Thing::Cap(_), CarPart::Cap) | (Thing::Hood(_), CarPart::Bonnet)), foot);
        info!("{n}: {kind:?} {part:?}: {met}");
        return;
    }
    // Last of all what goes on after a press: the needle, and work with its ring.
    if n >= parts.len() + OUTLINED.len() + 4 {
        if n == parts.len() + OUTLINED.len() + 4 { g.hero.needles = true; g.begin(crate::sim::deeds::Doing::Lock(IVec2::ZERO, u16::MAX)) } else {
            g.task = None;
            let id = g.new_id();
            let mut c = Car::new(id, CarKind::Pickup, g.hero.at + Vec3::new(2.2, 0.0, 0.0), 0.0, 1.0);
            c.fuel = 1.0;
            g.cars.push(c);
            g.hero.life.bag.put(crate::data::stuff::heap(crate::data::stuff::Stuff::Fuel, 30));
            g.refuel(id);
        }
        return;
    }
    g.cars.clear();
    let n = n - parts.len();
    let mut chunks: Vec<IVec2> = (-REACH..=REACH).flat_map(|x| (-REACH..=REACH).map(move |z| IVec2::new(x, z))).collect();
    chunks.sort_by_key(|c| c.length_squared());
    for c in chunks {
        let k = g.places.chunk(c);
        let all: Vec<(Section, f32, Thing)> = if let Some(what) = OUTLINED.get(n) {
            k.touches.iter().zip(&k.lies.touches).enumerate().filter(|(_, (t, _))| t.what == *what && t.part.is_none()).map(|(i, (t, l))| (Section { turn: Quat::from_rotation_y(t.yaw), ..l.section }, t.foot.y, Thing::Touch(c, i as u16))).collect()
        } else {
            match n - OUTLINED.len() {
                0 => k.holds.iter().zip(&k.lies.holds).enumerate().map(|(i, (h, l))| (l.section, h.at.y - 0.6, Thing::Hold(c, i as u16))).collect(),
                1 => k.gates.iter().enumerate().map(|(i, h)| (crate::sim::contact::Section::square(h.mid, h.half), h.mid.y - h.half.y, Thing::Gate(c, i as u16))).collect(),
                2 => k.stations.iter().zip(&k.lies.stations).map(|(s, l)| (l.section, s.1.y - 0.6, Thing::Station(s.0, s.1))).collect(),
                3 => k.lamps.iter().zip(&k.lies.lamps).enumerate().map(|(i, (h, l))| (l.section, h.at.y - 1.0, Thing::Lamp(c, i as u16))).collect(),
                _ => return,
            }
        };
        for (b, foot, thing) in all.into_iter().take(6) {
            if !looks(g, b, &|t| *t == thing, foot) { continue }
            info!("{thing:?} at {}", b.at);
            // What goes on is on.
            if let (Thing::Touch(c, i), Some(what)) = (thing, OUTLINED.get(n)) && !matches!(what.row().does, crate::data::touch::Does::Sits) { g.settle(0, crate::sim::game::Ask::Touch { chunk: c, n: i, how: crate::sim::touch::How::Tap, way: Vec2::Y }) }
            return;
        }
    }
    warn!("nothing of the {n}th sort is in sight");
}
