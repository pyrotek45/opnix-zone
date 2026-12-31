//! Goes through made land like somebody who shakes their head at it: what floats, what stands in the
//! road, what nobody can get to. `cargo test --test sane -- --ignored --nocapture` measures much of the
//! world and tells what it found where; the small one always runs. With `SANE_MAP=MOTEL` it draws the
//! first few storeys of motels that have a room without a way in.

use coldstart::sim::{
    build::Sort,
    finds,
    chunk::{CarKind, Chunk, Ribbon, Scenery, Station},
    make::hearsay,
    places::{Places, STEP, Shut},
    world::{CHUNK, Land, ROAD_HALF, World, chunk_of},
};
use glam::{IVec2, Mat3, Vec2, Vec3};
use oz_core::model::Paint;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

const WIDE: f32 = 0.3;
const TALL: f32 = 1.75;
/// Metres one can reach from the eyes, and how high those are.
const REACH: f32 = 2.6;
const EYES: f32 = 1.6;
/// Metres two parts may be apart and still hold each other.
const TOUCHES: f32 = 0.07;
/// Examples of each oddity that are told.
const TOLD: usize = 6;

/// What was looked at, how often it was wrong, and where.
#[derive(Default)]
struct Found(BTreeMap<&'static str, (usize, usize, Vec<String>)>, HashMap<String, usize>);

impl Found {
    fn look(&mut self, what: &'static str, wrong: bool, say: impl FnOnce() -> String) {
        let e = self.0.entry(what).or_default();
        e.0 += 1;
        if wrong {
            e.1 += 1;
            if e.2.len() < TOLD { e.2.push(say()) }
        }
    }
    fn tell(&self) {
        for (what, (all, bad, where_)) in &self.0 {
            println!("{bad:6} of {all:7}  {what}");
            for w in where_ { println!("                    {w}") }
        }
    }
    /// The commonest of a kind.
    fn tally(&self) {
        let mut all: Vec<_> = self.1.iter().collect();
        all.sort_by_key(|a| std::cmp::Reverse(a.1));
        for (what, n) in all.into_iter().take(200) { println!("{n:6}  {what}") }
    }
    fn share(&self, what: &str) -> f32 {
        self.0.get(what).map_or(0.0, |e| e.1 as f32 / e.0.max(1) as f32)
    }
}

/// A part as a box in the world.
#[derive(Clone, Copy)]
struct Seen { min: Vec3, max: Vec3, paint: Paint, size: Vec3, layer: usize }

fn seen(c: &Chunk) -> Vec<Seen> {
    let corner = c.corner();
    // Balls and eggs are hulls, not parts: what hangs on one hangs on something.
    let round = c.layers.iter().enumerate().flat_map(|(layer, l)| l.model.hulls.iter().map(move |h| {
        let (min, max) = h.points.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
        Seen { min: min + corner, max: max + corner, paint: h.paint, size: max - min, layer }
    }));
    c.layers.iter().enumerate().flat_map(|(layer, l)| l.model.parts.iter().map(move |p| {
        let m = Mat3::from_quat(p.rot);
        let half = (m.x_axis.abs() * p.size.x + m.y_axis.abs() * p.size.y + m.z_axis.abs() * p.size.z) / 2.0;
        let at = p.pos + corner;
        Seen { min: at - half, max: at + half, paint: p.paint, size: p.size, layer }
    })).chain(round).collect()
}

/// Which parts hang together, by the number of one of them.
fn clusters(all: &[Seen]) -> Vec<usize> {
    fn root(of: &mut [usize], mut i: usize) -> usize {
        while of[i] != i { of[i] = of[of[i]]; i = of[i] }
        i
    }
    const SQUARE: f32 = 2.0;
    let mut of: Vec<usize> = (0..all.len()).collect();
    let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (n, s) in all.iter().enumerate() {
        let k = |v: f32| (v / SQUARE).floor() as i32;
        for x in k(s.min.x - TOUCHES)..=k(s.max.x + TOUCHES) { for z in k(s.min.z - TOUCHES)..=k(s.max.z + TOUCHES) {
            let cell = grid.entry((x, z)).or_default();
            for o in cell.iter() {
                let t = &all[*o];
                if s.min.cmple(t.max + TOUCHES).all() && s.max.cmpge(t.min - TOUCHES).all() {
                    let (a, b) = (root(&mut of, n), root(&mut of, *o));
                    of[a] = b;
                }
            }
            cell.push(n);
        } }
    }
    (0..all.len()).map(|n| root(&mut of, n)).collect()
}

/// How far a place is from the middle of a strip along the ground.
fn off(r: &Ribbon, p: Vec2) -> f32 {
    r.points.windows(2).map(|w| {
        let (a, b) = (Vec2::new(w[0].x, w[0].z), Vec2::new(w[1].x, w[1].z));
        let t = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-4)).clamp(0.0, 1.0);
        a.lerp(b, t).distance(p)
    }).fold(f32::MAX, f32::min)
}

fn half_of(k: CarKind) -> Vec3 {
    k.facts().half
}

/// Everywhere one gets to on foot in a chunk, doors taken as open, in half metres.
fn walked(places: &Places, starts: &[Vec3], c: IVec2) -> Vec<Vec3> {
    let key = |p: Vec3| ((p.x * 2.0).round() as i32, (p.y * 2.0).round() as i32, (p.z * 2.0).round() as i32);
    let lo = c.as_vec2() * CHUNK;
    let (mut seen, mut left, mut all) = (HashSet::new(), VecDeque::new(), Vec::new());
    for s in starts {
        let p = Vec3::new((s.x * 2.0).round() / 2.0, s.y, (s.z * 2.0).round() / 2.0);
        let p = Vec3::new(p.x, places.support(p, WIDE, STEP), p.z);
        if places.blocked(p, WIDE, TALL).is_none() && seen.insert(key(p)) { left.push_back(p) }
    }
    while let Some(p) = left.pop_front() {
        all.push(p);
        for d in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
            let (mut q, _) = places.walk(p, d * 0.5, WIDE, TALL, STEP);
            if Vec2::new(q.x - p.x - d.x * 0.5, q.z - p.z - d.y * 0.5).length() > 0.05 { continue }
            q.y = places.support(q, WIDE, STEP);
            if q.x < lo.x || q.z < lo.y || q.x > lo.x + CHUNK || q.z > lo.y + CHUNK || p.y - q.y > 1.2 { continue }
            if seen.insert(key(q)) { left.push_back(q) }
        }
    }
    all
}

/// Everything about one chunk. `walks` as well, which takes longest.
fn look(f: &mut Found, places: &mut Places, at: IVec2, walks: bool) {
    let world = places.world;
    for x in -1..=1 { for z in -1..=1 { places.chunk(at + IVec2::new(x, z)); } }
    let c = places.chunk(at);
    let seed = world.seed;
    let kind = hearsay(&world, at).map_or_else(|| c.land.name().to_string(), |h| h.0);
    let say = |what: &str, p: Vec3| format!("seed {seed} chunk {} {} ({kind}): {what} at {:.1} {:.1} {:.1}, in it {:.1} {:.1}", at.x, at.y, p.x, p.y, p.z, p.x - c.corner().x, p.z - c.corner().z);
    let all = seen(&c);
    // The place to come across that it is part of, if it is.
    let beside = |p: Vec3| c.finds.iter().filter(|a| Vec2::new(p.x - a.at.x, p.z - a.at.z).length() < a.room + 2.0).map(|a| format!("{:?}", a.what)).collect::<String>();

    // What floats, and what is under the ground.
    let of = clusters(&all);
    let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
    for (n, r) in of.iter().enumerate() { groups.entry(*r).or_default().push(n) }
    let ground = |p: Vec3| places.ground(p.x, p.z);
    for g in groups.values() {
        let low = |s: &Seen| [(s.min.x, s.min.z), (s.max.x, s.min.z), (s.min.x, s.max.z), (s.max.x, s.max.z), ((s.min.x + s.max.x) / 2.0, (s.min.z + s.max.z) / 2.0)].iter().any(|(x, z)| s.min.y < places.ground(*x, *z) + 0.09);
        let held = g.iter().any(|n| low(&all[*n]) || c.scenery.iter().any(|t| Vec2::new(t.at.x, t.at.z).distance(Vec2::new(all[*n].min.x, all[*n].min.z)) < 0.5));
        let first = g.iter().map(|n| all[*n]).min_by(|a, b| a.min.y.total_cmp(&b.min.y)).expect("not empty");
        let mid = (first.min + first.max) / 2.0;
        if !held { *f.1.entry(format!("floats: layer {} {:?} {:.2?} of {} {}", if first.layer == 0 { 0 } else if c.layers[first.layer].reach > 50.0 { 74 } else { 26 }, first.paint, first.size.to_array(), g.len(), beside(mid))).or_default() += 1 }
        f.look("something floats", !held, || say(&format!("{} parts, {:?} {:.2?}, layer {}, {:.2} over the ground", g.len(), first.paint, first.size.to_array(), first.layer, first.min.y - ground(mid)), mid));
        let top = g.iter().map(|n| all[*n].max.y).fold(f32::MIN, f32::max);
        let wide = g.iter().map(|n| all[*n].max.x - all[*n].min.x).fold(0.0, f32::max);
        f.look("something is under the ground", top < ground(mid) - 0.0 && wide < 20.0, || say(&format!("{} parts, {:?}", g.len(), first.paint), mid));
    }

    // Roads, trails and rails.
    let around: Vec<(IVec2, std::sync::Arc<Chunk>)> = (-1..=1).flat_map(|x| (-1..=1).map(move |z| at + IVec2::new(x, z))).map(|n| (n, places.made[&n].clone())).collect();
    for r in &c.ribbons {
        for p in &r.points {
            let g = places.ground(p.x, p.z);
            let road = if r.half > 3.0 { "a road is not on the ground" } else if r.paint == Paint::Sand { "a trail is not on the ground" } else { "a rail is not on the ground" };
            f.look(road, (p.y - g).abs() > 0.25 && chunk_of(*p) == at, || say(&format!("{:.2} off", p.y - g), *p));
        }
        if r.paint == Paint::Sand {
            for (end, before) in [(r.points[0], r.points[1]), (r.points[r.points.len() - 1], r.points[r.points.len() - 2])] {
                let p = Vec2::new(end.x, end.z);
                let goes_on = around.iter().flat_map(|(_, k)| &k.ribbons).filter(|o| !std::ptr::eq(*o, r) && o.points[0] != r.points[0]).any(|o| if o.half > 3.0 { off(o, p) < ROAD_HALF + 1.5 } else { o.half > 1.0 && off(o, p) < 1.3 });
                let gate = around.iter().any(|(n, k)| (k.land == Land::Settlement || hearsay(&world, *n).is_some()) && (Vec2::new(k.corner().x, k.corner().z) + CHUNK / 2.0 - p).abs().max_element() < 21.0);
                f.look("a trail ends in nothing", !goes_on && !gate, || say("an end", end + (end - before) * 0.01));
            }
        }
    }
    for h in &c.homes {
        let (lo, hi) = (Vec2::new(h.min.x, h.min.z), Vec2::new(h.max.x, h.max.z));
        for (_, k) in &around { for r in &k.ribbons {
            let hit = r.points.iter().map(|p| Vec2::new(p.x, p.z)).any(|p| p.distance(p.clamp(lo, hi)) < r.half + 0.3);
            f.look("a way goes through a house", hit && r.half > 1.0, || say(&format!("{} on {:?}", h.name, r.paint), h.min));
        } }
    }
    for s in &c.solids {
        // Kerbs, floors and what hangs are not in the way.
        let mid = (s.min + s.max) / 2.0;
        let g = ground(mid);
        if s.max.y < g + 0.4 || s.min.y > g + 2.2 { continue }
        let near = around.iter().flat_map(|(_, k)| &k.ribbons).filter(|r| r.half > 1.0).any(|r| off(r, Vec2::new(mid.x, mid.z)) < r.half - 0.3);
        let wreck = s.max.y < g + 1.5 && c.land != Land::Settlement;
        f.look("something hard stands on a way", near && !wreck, || say(&format!("{:.1?}", (s.max - s.min).to_array()), mid));
    }

    // What grows.
    for t in &c.scenery {
        let p = Vec2::new(t.at.x, t.at.z);
        f.look("a plant is in a house", c.homes.iter().any(|h| t.at.x > h.min.x - 0.2 && t.at.x < h.max.x + 0.2 && t.at.z > h.min.z - 0.2 && t.at.z < h.max.z + 0.2), || say(&format!("{:?}", t.what), t.at));
        f.look("a plant is on a way", around.iter().flat_map(|(_, k)| &k.ribbons).any(|r| off(r, p) < r.half), || say(&format!("{:?}", t.what), t.at));
        f.look("a plant is in something", c.solids.iter().any(|s| s.min.x < p.x && s.max.x > p.x && s.min.z < p.y && s.max.z > p.y && s.max.y > t.at.y + 0.5 && s.min.y < t.at.y + 1.5 && ((s.min + s.max) / 2.0 - t.at).with_y(0.0).length() > 0.02), || say(&format!("{:?}", t.what), t.at));
        f.look("a plant is not on the ground", (t.at.y - ground(t.at)).abs() > 0.2, || say(&format!("{:?}", t.what), t.at));
    }

    // Cars.
    let line = world.rail(at).then(|| c.corner().x + CHUNK / 2.0);
    for (n, k) in c.cars.iter().enumerate() {
        let (half, turn) = (half_of(k.kind), glam::Quat::from_rotation_y(k.yaw));
        let mut hit = None;
        for i in 0..5 { for j in 0..9 {
            let p = k.at + turn * Vec3::new((i as f32 / 2.0 - 1.0) * half.x * 0.9, 0.0, (j as f32 / 4.0 - 1.0) * half.z * 0.95);
            for (_, o) in &around { if let Some(s) = o.near(Vec2::new(p.x, p.z), Vec2::new(p.x, p.z)).find(|s| s.min.x < p.x && s.max.x > p.x && s.min.z < p.z && s.max.z > p.z && s.max.y > p.y + 0.45 && s.min.y < p.y + 1.2) { hit = Some(*s) } }
        } }
        f.look("a car is in something", hit.is_some(), || say(&format!("{:?} in {:.1?}", k.kind, hit.map(|s| (s.max - s.min).to_array())), k.at));
        f.look("a car is in another", c.cars[..n].iter().any(|o| o.at.distance(k.at) < half.x + half_of(o.kind).x + 0.1), || say(&format!("{:?}", k.kind), k.at));
        f.look("a car is on the rails", line.is_some_and(|x| (k.at.x - x).abs() < 3.2), || say("it", k.at));
        f.look("a car is not on the ground", (k.at.y - places.support(k.at + Vec3::Y * 0.3, 0.3, 0.3)).abs() > 0.3, || say(&format!("{:?}", k.kind), k.at));
    }

    // Houses: something over every bit of floor, except where the stairs come up to the roof.
    for h in &c.homes {
        let hall = !matches!(h.sort, Sort::House | Sort::Cabin | Sort::Barn | Sort::Home | Sort::Garage | Sort::Warehouse | Sort::Diner);
        let (mut open, mut cells) = (0, 0);
        let mut where_ = Vec3::ZERO;
        let over: Vec<&Seen> = all.iter().filter(|s| s.size.min_element() > 0.05 && s.min.y > h.min.y + 2.5 && s.max.x > h.min.x && s.min.x < h.max.x && s.max.z > h.min.z && s.min.z < h.max.z && (s.max.x - s.min.x).min(s.max.z - s.min.z) > 0.3).collect();
        let mut x = h.min.x + 0.5;
        while x < h.max.x - 0.4 {
            let mut z = h.min.z + 0.5;
            while z < h.max.z - 0.4 {
                let p = Vec3::new(x, h.min.y + 0.3 + 0.14 + 0.5, z);
                let covered = over.iter().any(|s| s.min.x <= x && s.max.x >= x && s.min.z <= z && s.max.z >= z);
                cells += 1;
                if !covered { open += 1; where_ = p }
                z += 1.0;
            }
            x += 1.0;
        }
        f.look("a house without all of a roof", open as f32 > if hall { cells as f32 * 0.2 } else { 0.0 }, || say(&format!("{} {:?}, {open} of {cells}", h.name, h.sort), where_));
        for o in c.homes.iter().filter(|o| o.min != h.min) {
            f.look("a house is in another", h.min.cmplt(o.max).all() && h.max.cmpgt(o.min).all(), || say(&h.name, h.min));
        }
        // What a home has.
        let holds_it = |p: Vec3| p.cmpge(h.min).all() && p.cmple(h.max).all();
        let has = |s: Station| c.stations.iter().any(|k| k.0 == s && holds_it(k.1));
        let tub = all.iter().any(|s| s.paint == Paint::Porcelain && s.size.distance(Vec3::new(0.8, 0.6, 1.7)) < 0.01 && holds_it(s.min));
        if h.sort == Sort::House {
            f.look("a house without a bed", !has(Station::Bed), || say(&format!("{} floors", h.floors), h.min));
            f.look("a house without a stove", !has(Station::Stove), || say(&format!("{} floors", h.floors), h.min));
            f.look("a house without a bath", !tub, || say(&format!("{} floors", h.floors), h.min));
        }
        if h.sort == Sort::Clinic { f.look("a clinic without beds or medicine", !has(Station::Bed) || !c.holds.iter().any(|k| k.kind == coldstart::sim::chunk::Holds::Cabinet && holds_it(k.at)), || say(&h.name, h.min)) }
        if h.sort == Sort::Hotel { f.look("a hotel without a bath", !tub, || say(&h.name, h.min)) }
        if h.sort == Sort::Diner { f.look("a diner without a stove", !has(Station::Stove), || say(&h.name, h.min)) }
    }
    use coldstart::sim::chunk::Holds;
    for (n, a) in c.holds.iter().enumerate() {
        if !matches!(a.kind, Holds::Fridge | Holds::Register | Holds::Toolbox | Holds::Safe) || c.home(a.at).is_none() { continue }
        f.look("two of what a room has one of", c.holds[..n].iter().any(|b| b.kind == a.kind && a.at.distance(b.at) < 3.5 && (a.at.y - b.at.y).abs() < 1.0), || say(a.kind.name(), a.at));
    }

    // Doors: free on both sides, and no drop behind them.
    for g in &c.gates {
        let foot = g.mid - Vec3::Y * g.half.y;
        if g.door {
            let mut why = None;
            for (side, d) in [("outside", g.out * 0.85), ("inside", g.out * -0.85)] {
                let p = foot + d;
                let y = places.support(p + Vec3::Y * 0.1, WIDE, STEP);
                if (y - foot.y).abs() > 0.6 { why = Some(format!("{side} it is {:.1} down", foot.y - y)) }
                if let Some(w) = places.blocked(Vec3::new(p.x, y, p.z), WIDE * 0.8, TALL) { why = Some(format!("{side} is {w:?} {:.1?}", c.solids.iter().filter(|s| s.min.x < p.x + 0.24 && s.max.x > p.x - 0.24 && s.min.z < p.z + 0.24 && s.max.z > p.z - 0.24 && s.max.y > p.y + 0.1 && s.min.y < p.y + 1.7).map(|s| (s.max - s.min).to_array()).collect::<Vec<_>>())) }
            }
            f.look("a door opens on a wall or a drop", why.is_some(), || say(&why.unwrap_or_default(), foot));
        } else {
            let p = g.mid + g.out * 1.0;
            let mut into = c.homes.iter().enumerate().any(|(n, h)| n != usize::from(g.home) && p.cmpge(h.min).all() && p.cmple(h.max).all());
            into |= c.solids.iter().any(|s| s.gate == 0 && s.min.cmplt(p).all() && s.max.cmpgt(p).all() && (s.max - s.min).max_element() > 2.0);
            f.look("a window looks at a wall", into, || say("it", g.mid));
        }
    }

    // Lamps shine from something.
    let glass = |p: Vec3| c.scenery.iter().any(|t| t.what == Scenery::Shard && t.at.distance(p) < 3.0);
    for l in &c.lamps {
        const NEAR: f32 = 1.3;
        let source = all.iter().any(|s| (s.paint.unlit() || s.paint == Paint::Spark) && l.at.distance(l.at.clamp(s.min, s.max)) < NEAR) || c.stations.iter().any(|s| s.0 == Station::Fire && s.1.distance(l.at) < 1.6) || glass(l.at) || c.land == Land::Glass;
        if !source { *f.1.entry(format!("light {:?} power {} reach {} {}", l.rgb, l.power, l.reach, beside(l.at))).or_default() += 1 }
        f.look("light from nothing", !source, || say(&format!("{:?}", l.rgb), l.at));
        f.look("a lamp is in a wall", !glass(l.at) && c.solids.iter().any(|s| s.min.cmplt(l.at).all() && s.max.cmpgt(l.at).all() && (s.max - s.min).max_element() > 1.6), || say(&format!("{:?}", l.rgb), l.at));
    }

    // What lies and stands about.
    let inside = |p: Vec3| c.solids.iter().any(|s| s.gate == 0 && s.min.cmplt(p).all() && s.max.cmpgt(p).all());
    for p in &c.mess { f.look("rubbish is inside of something", inside(*p + Vec3::Y * 0.1), || say("a heap", *p)) }
    for (p, _) in &c.pages {
        f.look("a page is inside of something", inside(*p + Vec3::Y * 0.03), || say("it", *p));
        let y = places.support(*p + Vec3::Y * 0.1, 0.02, 0.1);
        let on = p.y - y < 0.2 || all.iter().any(|s| s.min.x < p.x && s.max.x > p.x && s.min.z < p.z && s.max.z > p.z && s.max.y < p.y + 0.05 && s.max.y > p.y - 0.2);
        f.look("a page floats", !on, || say(&format!("{:.2} over", p.y - y), *p));
    }
    for p in &c.people {
        let y = places.support(p.at + Vec3::Y * 0.1, 0.2, 0.2);
        f.look("somebody stands in something or in the air", (p.at.y - y).abs() > 0.15 || places.blocked(p.at + Vec3::Y * 0.1, 0.2, 1.6).is_some(), || say(&p.name, p.at));
    }
    for (s, p) in &c.stations { f.look("something to do is on the ice", places.ice(*p), || say(&format!("{s:?}"), *p)) }
    // Two pieces of furniture in the same place.
    let furniture: Vec<_> = c.solids.iter().filter(|s| { let d = s.max - s.min; s.gate == 0 && d.y > 0.4 && d.y < 2.1 && d.x > 0.38 && d.z > 0.38 && d.x < 2.3 && d.z < 2.3 && c.home((s.min + s.max) / 2.0).is_some() }).collect();
    for (n, a) in furniture.iter().enumerate() {
        let hit = furniture[..n].iter().find(|b| { let d = a.max.min(b.max) - a.min.max(b.min); d.min_element() > 0.08 });
        f.look("furniture is in other furniture", hit.is_some(), || say(&format!("{:.1?} and {:.1?}", (a.max - a.min).to_array(), hit.map(|b| (b.max - b.min).to_array())), (a.min + a.max) / 2.0));
    }

    // What there is to come across: each has its place to itself.
    for (n, a) in c.finds.iter().enumerate() {
        let what = format!("{:?}", a.what);
        *f.1.entry(format!("find {what}")).or_default() += 1;
        f.look("two places are in one another", c.finds[..n].iter().any(|b| b.at.distance(a.at) < a.room + b.room), || say(&what, a.at));
        f.look("a house is in a place", c.homes.iter().any(|h| { let p = a.at.clamp(h.min, h.max); Vec2::new(p.x - a.at.x, p.z - a.at.z).length() < a.room * 0.7 }), || say(&what, a.at));
    }

    // Scenes: not half on the kerb or in the street.
    if c.land.urban() {
        for l in c.layers.iter().filter(|l| l.reach > 50.0) {
            let edge = l.middle.x.min(l.middle.z).min(CHUNK - l.middle.x).min(CHUNK - l.middle.z);
            f.look("a scene is half in the street", (3.0..5.2).contains(&edge), || say(&format!("{} parts, {edge:.1} from the edge", l.model.parts.len()), l.middle + c.corner()));
        }
    }

    // The same name twice, side by side.
    let plain = ["FLATS", "HOUSE", "WAREHOUSE", "WORKSHOP", "SOMEBODY'S HOUSE", "FARMHOUSE", "BARN", "CABIN"];
    for (i, h) in c.homes.iter().enumerate() {
        if plain.contains(&h.name.as_str()) { continue }
        let twice = around.iter().flat_map(|(n, k)| k.homes.iter().enumerate().map(move |(j, o)| (*n, j, o))).any(|(n, j, o)| (n, j) != (at, i) && o.name == h.name);
        f.look("two of the same name side by side", twice, || say(&h.name, h.min));
    }

    if !walks { return }
    let many = c.gates.len() as u16;
    let changed = places.changed.entry(at).or_default();
    for n in 0..many { changed.gates.insert(n, Shut { open: true, broken: true, boards: 0, health: 0.0 }); }
    let corner = c.corner();
    let starts: Vec<Vec3> = [(1.0, 1.0), (63.0, 1.0), (1.0, 63.0), (63.0, 63.0), (32.0, 1.0), (1.0, 32.0)].into_iter().map(|(x, z)| { let p = corner + Vec3::new(x, 0.0, z); Vec3::new(p.x, places.ground(p.x, p.z) + 0.2, p.z) }).collect();
    let been = walked(places, &starts, at);
    let mut cells: HashMap<(i32, i32), Vec<Vec3>> = HashMap::new();
    for p in &been { cells.entry(((p.x / 3.0).floor() as i32, (p.z / 3.0).floor() as i32)).or_default().push(*p) }
    let gets = |to: Vec3| {
        let (x, z) = ((to.x / 3.0).floor() as i32, (to.z / 3.0).floor() as i32);
        (-1..=1).flat_map(|i| (-1..=1).map(move |k| (x + i, z + k))).filter_map(|k| cells.get(&k)).flatten().any(|p| (*p + Vec3::Y * EYES).distance(to) < REACH && places.ray(*p + Vec3::Y * EYES, (to - *p - Vec3::Y * EYES).normalize(), (*p + Vec3::Y * EYES).distance(to) - 0.7).is_none())
    };
    for h in &c.holds { f.look("nobody can reach what is in it", !gets(h.at), || say(h.kind.name(), h.at)) }
    for (s, p) in &c.stations { f.look("nobody can reach what there is to do", !gets(*p), || say(&format!("{s:?}"), *p)) }
    for (p, _) in &c.pages { f.look("nobody can reach the page", !gets(*p), || say("it", *p)) }
    for p in &c.lairs {
        let gets = been.iter().any(|b| b.distance(*p) < 1.6);
        if !gets && f.1.get("maps").is_none_or(|n| *n < 5) && std::env::var("SANE_MAP").is_ok_and(|m| say("", *p).contains(&m)) {
            // The storey from above: what stands in the way, and where one has been.
            *f.1.entry("maps".into()).or_default() += 1;
            println!("{}", say("this room", *p));
            for z in -24..=24 { println!("{}", (-24..=24).map(|x| {
                let q = *p + Vec3::new(x as f32 * 0.4, 0.05, z as f32 * 0.4);
                if x == 0 && z == 0 { '@' } else if been.iter().any(|b| (b.y - p.y).abs() < 0.8 && (b.x - q.x).abs() < 0.26 && (b.z - q.z).abs() < 0.26) { '.' }
                else if places.blocked(q, 0.05, TALL).is_some() { '#' } else if places.support(q, 0.05, 0.3) < p.y - 0.5 { ' ' } else { '-' }
            }).collect::<String>()) }
        }
        *f.1.entry(format!("room {} {gets}", c.home(*p).map_or("?".into(), |h| format!("{:?}, storey {}", h.1.sort, ((p.y - h.1.min.y) / 3.2) as i32)))).or_default() += 1;
        f.look("no way into a room", !gets, || say(c.home(*p).map_or("?", |h| h.1.name.as_str()), *p));
    }
    places.changed.remove(&at);
}

/// Chunks to look at: of every land and every lonely place, near and far, so many of each.
fn chosen(world: &World, each: usize, bands: &[(i32, i32)]) -> Vec<IVec2> {
    let mut have: HashMap<(String, usize), usize> = HashMap::new();
    let mut all = Vec::new();
    for (b, (from, to)) in bands.iter().enumerate() {
        let mut spots: Vec<IVec2> = (-to..=*to).flat_map(|x| (-to..=*to).map(move |z| IVec2::new(x, z))).filter(|c| c.abs().max_element() >= *from).collect();
        // Not all from the same corner.
        spots.sort_by_key(|c| coldstart::sim::world::chunk_seed(world.seed ^ 9, *c));
        for c in spots.into_iter().take(9000) {
            let mut name = hearsay(world, c).map_or_else(|| world.land(c).name().to_string(), |h| h.0);
            if world.land(c) == Land::Settlement { name = "SETTLEMENT".into() }
            if world.rail(c) { name += " RAIL" }
            if c.x.rem_euclid(8) % 7 == 0 || c.y.rem_euclid(8) % 7 == 0 { name += " ROAD" }
            // The small places to come across as well, each of them.
            let names: Vec<String> = finds::plan(world, c, world.land(c)).into_iter().map(|s| format!("{:?}", s.what)).chain([name]).collect();
            if names.iter().any(|n| have.get(&(n.clone(), b)).is_none_or(|n| *n < each)) {
                for n in names { *have.entry((n, b)).or_default() += 1 }
                all.push(c);
            }
        }
    }
    all
}

#[test]
#[ignore = "a listing, for whoever works on the land"]
fn what_makes_no_sense() {
    let (seeds, each): (u64, usize) = (std::env::var("SANE_SEEDS").ok().and_then(|v| v.parse().ok()).unwrap_or(4), std::env::var("SANE_EACH").ok().and_then(|v| v.parse().ok()).unwrap_or(3));
    let mut f = Found::default();
    let mut many = 0;
    for seed in 0..seeds {
        let world = World::new(seed * 11 + 1);
        for (n, c) in chosen(&world, each, &[(0, 12), (13, 40), (70, 110)]).into_iter().chain((-3..=3).flat_map(|x| (-3..=3).map(move |z| IVec2::new(x, z)))).enumerate() {
            let mut places = Places::new(world.seed);
            look(&mut f, &mut places, c, n % 2 == 0);
            many += 1;
        }
    }
    println!("{many} chunks");
    f.tell();
    f.tally();
}

/// How much of what was looked at may be wrong, at most. Made land is never without a few oddities:
/// this keeps them few.
const MOST: [(&str, f32); 22] = [
    ("a car is in something", 0.0),
    ("a car is on the rails", 0.0),
    ("a clinic without beds or medicine", 0.0),
    ("a diner without a stove", 0.1),
    ("a door opens on a wall or a drop", 0.01),
    ("a hotel without a bath", 0.2),
    ("a house is in another", 0.0),
    ("a house without a bed", 0.1),
    ("a house without all of a roof", 0.0),
    ("a lamp is in a wall", 0.01),
    ("a page floats", 0.0),
    ("a plant is in a house", 0.0),
    ("a plant is on a way", 0.01),
    ("a rail is not on the ground", 0.0),
    ("a road is not on the ground", 0.0),
    ("a trail is not on the ground", 0.0),
    ("a way goes through a house", 0.0),
    ("light from nothing", 0.02),
    ("no way into a room", 0.03),
    ("nobody can reach what is in it", 0.02),
    ("something floats", 0.03),
    ("something to do is on the ice", 0.0),
];

#[test]
fn the_land_makes_sense() {
    let mut f = Found::default();
    for seed in [5, 77] {
        let world = World::new(seed);
        for (n, c) in chosen(&world, 1, &[(0, 14)]).into_iter().enumerate() { look(&mut f, &mut Places::new(world.seed), c, n % 4 == 0) }
    }
    let wrong: Vec<_> = MOST.iter().filter(|(what, most)| f.share(what) > *most).map(|(what, _)| (what, f.0.get(what))).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}
