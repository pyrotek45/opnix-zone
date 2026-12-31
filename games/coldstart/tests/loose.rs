//! Nobody is ever stuck.

use coldstart::sim::{Game, Input, body::{Life, TALL, WIDE}, places::Shut};
use glam::{IVec2, Vec2, Vec3};

const WORLDS: u64 = 200;

fn begins(seed: u64) -> Game {
    Game::new(seed, Life::new("ONE"))
}

/// How far one gets in a second, whichever way is best.
fn gets(g: &mut Game) -> f32 {
    let from = g.hero.at;
    let mut best: f32 = 0.0;
    for n in 0..8_u8 {
        (g.hero.at, g.hero.vel) = (from, Vec3::ZERO);
        for _ in 0..60 { g.step(&Input { go: Vec2::Y, yaw: f32::from(n) * std::f32::consts::FRAC_PI_4, ..Input::default() }) }
        best = best.max(g.hero.at.distance(from));
    }
    g.hero.at = from;
    best
}

#[test]
fn every_world_begins_with_room_to_move_and_a_way_out() {
    let bad: Vec<String> = (0..WORLDS).filter_map(|seed| {
        let mut g = begins(seed);
        let far = gets(&mut g);
        if g.places.blocked(g.hero.at, WIDE, TALL).is_some() || far < 1.0 { return Some(format!("world {seed}: {far:.1} m from {}", g.hero.at)) }
        // Out of the house too, once its doors are open.
        let many = g.places.chunk(IVec2::ZERO).gates.len() as u16;
        let changed = g.places.changed.entry(IVec2::ZERO).or_default();
        for n in 0..many { changed.gates.insert(n, Shut { open: true, broken: true, boards: 0, health: 0.0 }); }
        (!g.places.gets_away(g.hero.at, WIDE, TALL, 18.0, 30_000)).then(|| format!("world {seed}: no way out from {}", g.hero.at))
    }).collect();
    assert!(bad.is_empty(), "{} of {WORLDS}: {bad:#?}", bad.len());
}

#[test]
fn whoever_is_inside_something_gets_out_again() {
    let mut tried = 0;
    for seed in 0..12 {
        let mut g = begins(seed);
        let c = g.places.chunk(IVec2::ZERO);
        // In the middle of everything hard that stands about, and half in and half out of its edge.
        for s in c.solids.iter().filter(|s| s.min.y < 0.6 && s.max.y > 0.7 && s.max.y < 2.6 && (s.max - s.min).max_element() < 2.6).step_by(5) {
            let mid = (s.min + s.max) / 2.0;
            for x in [mid.x, s.max.x + WIDE - 0.03] {
                g.hero.at = Vec3::new(x, s.min.y.max(0.05), mid.z);
                g.hero.vel = Vec3::ZERO;
                g.step(&Input::default());
                assert!(gets(&mut g) > 0.8, "world {seed}: stuck in {} to {}, now at {}", s.min, s.max, g.hero.at);
                tried += 1;
            }
        }
    }
    assert!(tried > 100, "{tried}");
}

#[test]
fn what_is_hard_is_seen_and_what_is_seen_is_hard() {
    use coldstart::{data::{touch::Drawn, touch_shapes::{pivot, shape}}, sim::{make::make, world::World}};
    let (mut ghosts, mut unseen, mut many) = (std::collections::BTreeMap::<String, usize>::new(), std::collections::BTreeMap::<String, usize>::new(), 0);
    for seed in 0..3 {
        let world = World::new(seed);
        let d = world.downtown;
        for c in (-6..6).flat_map(|x| (-6..6).map(move |z| IVec2::new(x, z))).chain((-1..=1).flat_map(|x| (-1..=1).map(move |z| d + IVec2::new(x, z)))) {
            let k = make(&world, c);
            let corner = k.corner();
            let parts: Vec<(Vec3, Vec3, String, bool)> = k.layers.iter().flat_map(|l| &l.model.parts).map(|p| {
                let h = p.size / 2.0;
                let m = glam::Mat3::from_quat(p.rot);
                let straight = p.rot.is_near_identity();
                let half = m.x_axis.abs() * h.x + m.y_axis.abs() * h.y + m.z_axis.abs() * h.z;
                (p.pos + corner - half, p.pos + corner + half, format!("{:?} {:?}", p.paint, k.land), straight)
            }).collect();
            // What moves is drawn by whoever moves it, and is seen as well.
            let live: Vec<(Vec3, Vec3)> = k.touches.iter().filter(|t| t.what.row().drawn == Drawn::Live && !t.twin).flat_map(|t| shape(t.what, t.look).parts.into_iter().map(|p| {
                let m = glam::Mat3::from_rotation_y(t.yaw) * glam::Mat3::from_quat(p.rot);
                let half = (m.x_axis.abs() * p.size.x + m.y_axis.abs() * p.size.y + m.z_axis.abs() * p.size.z) / 2.0;
                let at = t.out(p.pos + Vec3::from(pivot(t.what)));
                (at - half, at + half)
            })).collect();
            for s in &k.solids {
                many += 1;
                // Openings are drawn by whoever draws doors.
                if s.gate > 0 { continue }
                let mid = (s.min + s.max) / 2.0;
                let seen = parts.iter().any(|(a, b, ..)| a.cmple(s.max).all() && b.cmpge(s.min).all()) || live.iter().any(|(a, b)| a.cmple(s.max).all() && b.cmpge(s.min).all()) || k.scenery.iter().any(|t| Vec2::new(t.at.x - mid.x, t.at.z - mid.z).length() < 1.5) ;
                if !seen { *unseen.entry(format!("{:?} {:.1}", k.land, s.max - s.min)).or_default() += 1 }
            }
            for (a, b, what, _) in parts.iter() {
                let (size, mid) = (*b - *a, (*a + *b) / 2.0);
                let ground = k.height(mid.x, mid.z);
                // Knee-high or more, and where a body would walk into it. Doors that stand open are let be.
                if size.y < 0.6 || size.x.max(size.z) < 0.4 || size.x.min(size.z) < 0.25 || a.y > ground + 0.5 || b.y < ground + 0.8 { continue }
                if k.solids.iter().any(|s| s.gate > 0 && s.min.cmple(*b + 0.9).all() && s.max.cmpge(*a - 0.9).all()) { continue }
                if !k.solids.iter().any(|s| s.min.cmple(mid + 0.4).all() && s.max.cmpge(mid - 0.4).all() || s.min.cmple(*b - 0.1).all() && s.max.cmpge(*a + 0.1).all()) { *ghosts.entry(format!("{what} {size:.1}")).or_default() += 1 }
            }
        }
    }
    assert!(many > 100_000 && unseen.is_empty(), "walls nobody sees: {unseen:#?}");
    assert!(ghosts.is_empty(), "walls one walks through: {ghosts:#?}");
}

/// Goes about as somebody does who has never played: runs into things, jumps, crouches, dodges, opens and
/// shuts doors, and turns when nothing is gained by going on. Says where they got stuck.
fn wanders(seed: u64, seconds: u32) -> Result<f32, String> {
    let mut g = begins(seed);
    let mut dice = oz_core::rng::Rng::new(seed);
    let (mut yaw, mut far, mut from, mut stood) = (0.0, 0.0_f32, g.hero.at, 0);
    let start = g.hero.at;
    for n in 0..seconds * 60 {
        g.hero.life.health = 100.0;
        g.hero.life.charge = 100.0;
        if n % 40 == 0 { yaw += dice.range(-1.3, 1.3) }
        let input = Input {
            go: Vec2::Y, yaw, run: n % 300 < 150, jump: dice.chance(0.02), crouch: n % 700 > 620, dodge: dice.chance(0.004),
            tap: n % 50 == 0, ..Input::default()
        };
        g.step(&input);
        let inside = g.places.blocked(g.hero.at + Vec3::Y * 0.5, WIDE - 0.02, g.hero.tall() - 0.52);
        // Whoever goes down a slide or sits on something is in it, and that is where they belong.
        if inside.is_some() && g.hero.seat.is_none() && g.hero.perch.is_none() { stood += 1 } else { stood = 0 }
        if stood > 20 { return Err(format!("world {seed}, {} s: inside {inside:?} at {}", n / 60, g.hero.at)) }
        far = far.max(g.hero.at.distance(start));
        // Every ten seconds: is there still a way to go?
        if n % 600 == 599 {
            if g.hero.at.distance(from) < 0.5 && g.hero.down.is_none() && g.hero.seat.is_none() && gets(&mut g) < 0.5 { return Err(format!("world {seed}, {} s: stuck at {}", n / 60, g.hero.at)) }
            from = g.hero.at;
        }
    }
    Ok(far)
}

#[test]
fn somebody_who_runs_into_everything_is_never_stuck() {
    let all: Vec<_> = std::thread::scope(|s| {
        let hands: Vec<_> = (0..4_u64).map(|h| s.spawn(move || (0..12).map(|n| wanders(100 + h * 12 + n, 60)).collect::<Vec<_>>())).collect();
        hands.into_iter().flat_map(|h| h.join().expect("a wanderer fell over")).collect()
    });
    let stuck: Vec<_> = all.iter().filter_map(|r| r.as_ref().err()).collect();
    assert!(stuck.is_empty(), "{stuck:#?}");
    let far = all.iter().flatten().filter(|f| **f > 25.0).count();
    println!("{far} of {} got well away: {all:?}", all.len());
    assert!(far > all.len() / 2, "nobody gets anywhere: {all:?}");
}
