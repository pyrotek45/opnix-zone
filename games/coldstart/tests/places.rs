//! Everything there is to come across can be got to, touched, looted and left again.

use coldstart::{
    data::{finds::{Find, Gives}, stuff::{Stuff, heap}},
    sim::{Game, Input, body::{Life, TALL, WIDE}, deeds::Thing, finds::Found, make::make, places::STEP, world::{World, chunk_of}},
};
use glam::{IVec2, Quat, Vec2, Vec3};
use oz_core::model::{Paint, Shape};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

/// How far off a place may be from the eye, for a hand to get to it.
const HAND: f32 = 2.4;
const EYE: f32 = 1.62;

/// Where the first few of each are, in the worlds from the first on.
fn some_of_each(each: usize) -> Vec<(u64, IVec2, usize, Found)> {
    let mut all: BTreeMap<Find, Vec<(u64, IVec2, usize, Found)>> = BTreeMap::new();
    for seed in 1..60 {
        let world = World::new(seed);
        for c in (-22..22).flat_map(|x| (-22..22).map(move |z| IVec2::new(x, z))) {
            if all.len() == Find::ALL.len() && all.values().all(|v| v.len() >= each) { break }
            for (n, f) in make(&world, c).finds.iter().enumerate() { let v = all.entry(f.what).or_default(); if v.len() < each { v.push((seed, c, n, f.clone())) } }
        }
        if all.len() == Find::ALL.len() && all.values().all(|v| v.len() >= each) { break }
    }
    let missing: Vec<_> = Find::ALL.into_iter().filter(|f| !all.contains_key(f)).collect();
    assert!(missing.is_empty(), "nobody will ever come across {missing:?}");
    all.into_values().flatten().collect()
}

/// Everywhere a body gets to on foot from outside of one, and which of those there is no way back from.
fn walks_round(g: &Game, f: &Found) -> Option<(Vec<Vec3>, Vec<Vec3>)> {
    const STRIDE: f32 = 0.34;
    // In town one may have to go round a house.
    let far = f.room + if g.places.world.land(chunk_of(f.at)).urban() { 16.0 } else { 6.0 };
    let spot = |p: Vec3| ((p.x / STRIDE).round() as i32, (p.y / 0.3).round() as i32, (p.z / STRIDE).round() as i32);
    let from = (0..24).map(|n| f.at + Quat::from_rotation_y(n as f32 * 0.262) * Vec3::Z * (f.room + 1.6)).map(|p| Vec3::new(p.x, g.places.support(p + Vec3::Y, WIDE, 1.0), p.z)).find(|p| g.places.blocked(*p, WIDE, TALL).is_none() && g.places.gets_away(*p, WIDE, TALL, 9.0, 4000))?;
    let mut seen = HashMap::from([(spot(from), (0_usize, from))]);
    let mut left = VecDeque::from([from]);
    let mut back: Vec<Vec<usize>> = vec![Vec::new()];
    let mut out: HashSet<usize> = HashSet::from([0]);
    while let Some(p) = left.pop_front() {
        let me = seen[&spot(p)].0;
        for by in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
            let (mut q, _) = g.places.walk(p, by * STRIDE, WIDE, TALL, STEP);
            if (q - p).length() < 0.05 { continue }
            q.y = g.places.support(q, WIDE, STEP);
            if Vec2::new(q.x - f.at.x, q.z - f.at.z).length() > far { out.insert(me); continue }
            let next = seen.len();
            let n = seen.entry(spot(q)).or_insert_with(|| { left.push_back(q); back.push(Vec::new()); (next, q) }).0;
            back[n].push(me);
        }
    }
    let mut free = out.clone();
    let mut left: VecDeque<usize> = out.into_iter().collect();
    while let Some(n) = left.pop_front() { for m in &back[n] { if free.insert(*m) { left.push_back(*m) } } }
    Some((seen.values().map(|s| s.1).collect(), seen.values().filter(|s| !free.contains(&s.0)).map(|s| s.1).collect()))
}

fn new_game(seed: u64) -> Game {
    let mut g = Game::new(seed, Life::new("TEST"));
    g.hero.life.tune = 99_999.0;
    for what in [Stuff::Token, Stuff::Scrap] { g.hero.life.bag.put(heap(what, 90)); }
    g
}

/// A hand goes to it from where one can stand, and what there is to be had is there afterwards.
fn is_touched(g: &mut Game, c: IVec2, n: usize, f: &Found, stands: &[Vec3]) -> Result<(), String> {
    let at = g.handle(c, n).map(|h| h.1).ok_or("nothing to touch")?;
    let mut from: Vec<Vec3> = stands.iter().copied().filter(|p| (*p + Vec3::Y * EYE).distance(at) < HAND).collect();
    if from.is_empty() { return Err(format!("nobody gets near its touch, {}", Quat::from_rotation_y(-f.yaw) * (at - f.at))) }
    from.sort_by(|a, b| a.distance(at).total_cmp(&b.distance(at)));
    let t = f.what.facts().touch.expect("a touch");
    for p in from.iter().step_by(1 + from.len() / 12) {
        g.foes.clear();
        g.hero.at = *p;
        g.hero.vel = Vec3::ZERO;
        g.hero.life.health = 100.0;
        let d = at - (*p + Vec3::Y * EYE);
        let look = Input { yaw: (-d.x).atan2(-d.z), pitch: d.y.atan2(Vec2::new(d.x, d.z).length()), ..Input::default() };
        for _ in 0..10 { g.step(&look) }
        let Some(says) = g.prompt() else { continue };
        if !matches!(says.what, Thing::Touch(..)) { continue }
        // Two of them may stand side by side: from here one looks at the other.
        if says.tap != t.verb { continue }
        let (drops, seen, hoards, cheer) = (g.drops.len(), g.seen.len(), g.hoards.len(), g.hero.life.cheer);
        g.step(&Input { tap: true, ..look });
        if !g.touched(c, n) { return Err("it was pressed, and nothing came of it".into()) }
        for what in t.gives {
            let came = match what { Gives::Thing(_) | Gives::Heap(..) => g.drops.len() > drops, Gives::Places => g.seen.len() > seen, Gives::Treasure => g.hoards.len() > hoards || g.hoards.len() >= 3, Gives::Cheer(_) => g.hero.life.cheer > cheer.min(100.0), Gives::Rope => g.hero.rides.is_some(), _ => true };
            if !came { return Err(format!("{what:?} did not come")) }
        }
        // Once is once.
        for _ in 0..20 { g.step(&look) }
        if !t.again && matches!(g.prompt(), Some(p) if matches!(p.what, Thing::Touch(a, b) if g.handle(c, n).is_some_and(|h| h.0 == (a, b)))) { return Err("it can be done again".into()) }
        return Ok(());
    }
    Err(format!("the button never offers it: {:?}", g.prompt().map(|p| p.tap)))
}

/// Whether somebody who stands there gets out as a player would: by going and jumping one way or another.
/// Over a bench one jumps, and along a wall one slides; [`walks_round`] only takes steps.
fn gets_out(seed: u64, from: Vec3) -> bool {
    const WAYS: u32 = 12;
    const TICKS: u32 = 150;
    const OUT: f32 = 4.0;
    (0..WAYS).any(|way| {
        let mut g = new_game(seed);
        g.move_to(from);
        (g.hero.at, g.hero.vel) = (from, Vec3::ZERO);
        let yaw = way as f32 * std::f32::consts::TAU / WAYS as f32;
        for n in 0..TICKS { g.foes.clear(); g.step(&Input { go: Vec2::Y, yaw, jump: n % 40 < 3, ..Input::default() }) }
        g.hero.at.distance(from) > OUT
    })
}

#[test]
fn everything_to_come_across_is_got_to_and_left_again() {
    let mut bad = BTreeMap::<String, String>::new();
    for (seed, c, n, f) in some_of_each(3) {
        let mut g = new_game(seed);
        g.move_to(f.at);
        let here = format!("{:?} world {seed} at {:.0},{:.0}", f.what, f.at.x, f.at.z);
        let Some((stands, mut stuck)) = walks_round(&g, &f) else { bad.insert(here, "nobody gets there".into()); continue };
        stuck.retain(|p| !gets_out(seed, *p));
        if !stuck.is_empty() { bad.insert(format!("{here} trap"), format!("{} spots with no way out: {:?}", stuck.len(), stuck.iter().take(4).map(|p| (Quat::from_rotation_y(-f.yaw) * (*p - f.at)).to_string()).collect::<Vec<_>>())); }
        let k = g.places.chunk(c);
        let mine = |p: Vec3| Vec2::new(p.x - f.at.x, p.z - f.at.z).length() < f.room;
        for p in k.holds.iter().map(|h| h.at).chain(k.pages.iter().map(|p| p.0)).filter(|p| mine(*p)) {
            if !stands.iter().any(|s| (*s + Vec3::Y * EYE).distance(p) < HAND) { bad.insert(format!("{here} loot"), format!("out of reach {}", Quat::from_rotation_y(-f.yaw) * (p - f.at))); }
        }
        if let Err(e) = is_touched(&mut g, c, n, &f, &stands) { bad.insert(format!("{here} touch"), e); }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// Goes up by pushing ahead and nothing else. Says what became of it, if it did not work.
fn walks_up(g: &mut Game, foot: Vec3, yaw: f32, tall: f32, flights: usize) -> Result<(), String> {
    let way: Vec<Vec3> = coldstart::sim::winding::way_up(tall, flights).into_iter().map(|p| foot + Quat::from_rotation_y(yaw) * p).collect();
    g.move_to(way[0] + Vec3::Y * 0.1);
    let mut steps = 0;
    for (n, to) in way.iter().enumerate().skip(1) {
        let from = steps;
        loop {
            let off = Vec2::new(to.x - g.hero.at.x, to.z - g.hero.at.z);
            if off.length() < 0.3 { break }
            g.foes.clear();
            let was = g.hero.at;
            g.step(&Input { go: Vec2::Y, yaw: (-off.x).atan2(-off.y), ..Input::default() });
            steps += 1;
            if (g.hero.at.y - was.y).abs() > 0.25 { return Err(format!("a jolt of {} m at {}", g.hero.at.y - was.y, was - foot)) }
            if steps - from > 300 { return Err(format!("stuck on the way to {n}, {}: at {}", *to - foot, g.hero.at - foot)) }
        }
        if (g.hero.at.y - to.y).abs() > 0.35 { return Err(format!("at landing {n} they are {} m up and it is {}", g.hero.at.y - foot.y, to.y - foot.y)) }
    }
    Ok(())
}

#[test]
fn a_tower_is_climbed_by_walking() {
    let mut bad = Vec::new();
    for (seed, c, _, f) in some_of_each(1) {
        let (tall, flights) = match f.what { Find::Lighthouse => (58.0 * 0.34, 10), Find::Lookout => (35.0 * 0.34, 6), _ => continue };
        let mut g = new_game(seed);
        g.places.chunk(c);
        if let Err(e) = walks_up(&mut g, f.at, f.yaw, tall, flights) { bad.push(format!("{:?}: {e}", f.what)) }
    }
    // And a radio mast in the hills.
    use coldstart::sim::chunk::Station;
    let mut masts = 0;
    for seed in 0..3 {
        let mut g = new_game(seed);
        let found = (-20..20).flat_map(|x| (-20..20).map(move |z| IVec2::new(x, z))).filter_map(|c| g.places.chunk(c).stations.iter().find(|s| s.0 == Station::Mast).map(|s| (c, s.1))).next();
        let Some((_, at)) = found else { continue };
        masts += 1;
        let foot = at - Vec3::new(5.4 - 0.55, 0.9, 1.0 - 0.4);
        if let Err(e) = walks_up(&mut g, foot, 0.0, 22.0 - 0.24, 10) { bad.push(format!("the mast at {at}: {e}")) }
    }
    assert!(bad.is_empty() && masts > 0, "{masts} masts, {bad:#?}");
}

#[test]
fn one_goes_down_the_rope_and_stands_on_the_ground() {
    let (seed, c, n, f) = some_of_each(1).into_iter().find(|f| f.3.what == Find::Lookout).expect("a lookout");
    let mut g = new_game(seed);
    g.move_to(f.at);
    let (stands, _) = walks_round(&g, &f).expect("a way there");
    is_touched(&mut g, c, n, &f, &stands).expect("a rope");
    for _ in 0..8 * 60 { g.foes.clear(); g.step(&Input::default()) }
    assert!(g.hero.rides.is_none() && g.hero.at.distance(f.at) > 12.0, "{} from {}", g.hero.at, f.at);
    assert!(g.places.blocked(g.hero.at, WIDE, TALL).is_none() && g.places.gets_away(g.hero.at, WIDE, TALL, 10.0, 6000));
}

#[test]
fn no_two_paints_lie_in_one_plane() {
    /// Closer than this, two faces flicker; smaller than this, nobody sees it.
    const APART: f32 = 0.004;
    const SEEN: f32 = 0.07;
    let mut bad = BTreeMap::<String, usize>::new();
    for (seed, c, _, f) in some_of_each(1) {
        let k = make(&World::new(seed), c);
        let w = k.corner();
        // Only what stands square with the world, as it was put there; what is turned hardly ever lies in one plane with it.
        let boxes: Vec<(Vec3, Vec3, Paint)> = k.layers.iter().flat_map(|l| &l.model.parts).filter(|p| p.shape == Shape::Cube).filter_map(|p| {
            let m = glam::Mat3::from_quat(p.rot);
            let square = [m.x_axis, m.y_axis, m.z_axis].iter().all(|a| a.abs().max_element() > 0.999_999);
            let half = (m.x_axis.abs() * p.size.x + m.y_axis.abs() * p.size.y + m.z_axis.abs() * p.size.z) / 2.0;
            let at = p.pos + w;
            (square && Vec2::new(at.x - f.at.x, at.z - f.at.z).length() < f.room).then_some((at - half, at + half, p.paint))
        }).collect();
        for (i, a) in boxes.iter().enumerate() { for b in &boxes[..i] {
            // What people wear lies close to them, and is not of this place.
            if a.2 == b.2 || (a.1 - a.0).max_element() < 0.5 && (b.1 - b.0).max_element() < 0.5 { continue }
            for axis in 0..3 { for up in [false, true] {
                if axis == 1 && !up { continue }
                let (fa, fb) = if up { (a.1[axis], b.1[axis]) } else { (a.0[axis], b.0[axis]) };
                if (fa - fb).abs() > APART { continue }
                let over: Vec<f32> = (0..3).filter(|x| *x != axis).map(|x| a.1[x].min(b.1[x]) - a.0[x].max(b.0[x])).collect();
                if over.iter().any(|o| *o < SEEN) { continue }
                // Under the ground, or inside of something else, it is not seen.
                let mid = (a.0.max(b.0) + a.1.min(b.1)) / 2.0;
                let face = Vec3::from_array(std::array::from_fn(|x| if x == axis { fa + if up { 0.02 } else { -0.02 } } else { mid[x] }));
                if face.y < f.at.y || boxes.iter().any(|o| o.0.cmplt(face).all() && o.1.cmpgt(face).all()) { continue }
                *bad.entry(format!("{:?}: {:?} and {:?} at {:.2}", f.what, a.2, b.2, Quat::from_rotation_y(-f.yaw) * (face - f.at))).or_default() += 1;
            } }
        } }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn they_stand_where_they_stand() {
    for seed in [3, 44] {
        let world = World::new(seed);
        for c in (-8..8).flat_map(|x| (-8..8).map(move |z| IVec2::new(x, z))) {
            let (a, b) = (make(&world, c), make(&world, c));
            assert_eq!(a.finds.iter().map(|f| (f.what, f.at)).collect::<Vec<_>>(), b.finds.iter().map(|f| (f.what, f.at)).collect::<Vec<_>>());
            // And what a mast tells of is there.
            if let Some(f) = coldstart::sim::make::large_at(&world, c) { assert_eq!(a.finds.first().map(|f| f.what), Some(f), "{c}") }
            for f in &a.finds { assert_eq!(chunk_of(f.at), c) }
        }
    }
}

/// Where one of each is in the world the pictures are taken in, for whoever wants to look at them.
#[test]
#[ignore = "it only lists them"]
fn where_they_are() {
    for (seed, c, n, f) in some_of_each(1) {
        let mut g = Game::new(seed, Life::new("TEST"));
        g.need_land(f.at);
        let hand = g.handle(c, n).map_or(f.at + Vec3::Y, |h| h.1);
        // From the front if one sees it from there, and else from a little to the side.
        let all: Vec<Vec3> = [0.3_f32, -0.3, 0.0, 0.7, -0.7, 1.1, -1.1, 2.0, -2.0, 3.0].into_iter().flat_map(|a| [1.3, 1.0, 0.8].map(|k| (a, k))).map(|(a, k)| f.to([a.sin() * (f.room * k + 1.2), 0.0, a.cos() * (f.room * k + 1.2)])).map(|p| Vec3::new(p.x, g.places.support(p + Vec3::Y, WIDE, 1.0), p.z)).collect();
        let clear = |p: &&Vec3| g.places.blocked(**p, WIDE, TALL).is_none() && [1.62, 1.2].iter().all(|y| { let eye = **p + Vec3::Y * *y; let to = f.at + Vec3::Y * 1.5 - eye; g.places.ray(eye, to.normalize(), (to.length() - f.room * 0.6).max(0.5)).is_none() });
        let from = all.iter().filter(clear).find(|p| f.what.large() || g.places.sees(**p + Vec3::Y * 1.62, hand)).or_else(|| all.iter().find(clear)).copied().unwrap_or(all[0]);
        let d = f.at - from;
        println!("SCENE {:?} {seed} at:{:.1},{:.1},{:.2},0.05", f.what, from.x, from.z, (-d.x).atan2(-d.z));
    }
}
