//! Elevators: every tall house has one, and it takes whoever steps in to every floor and lets them out there.

use coldstart::sim::{
    Game, Input,
    body::Life,
    game::Ask,
    lift::{DEEP, FRONT, Shaft, WALKS_UP},
    places::Places,
};
use glam::{IVec2, Vec2, Vec3};
use std::collections::HashMap;

/// All chunks round the middle of a town and its downtown.
fn town(places: &Places) -> Vec<IVec2> {
    let d = places.world.downtown;
    (-4..=4).flat_map(|x| (-4..=4).flat_map(move |z| [d + IVec2::new(x, z), IVec2::new(x, z)])).collect()
}

#[test]
fn every_house_with_more_than_three_floors_has_one() {
    let (mut with, mut without) = (0, HashMap::<String, usize>::new());
    for seed in 0..3 {
        let mut places = Places::new(seed);
        for c in town(&places) {
            let k = places.chunk(c);
            for h in k.homes.iter() {
                let has = k.shafts.iter().any(|s| s.mid.cmpge(h.min - Vec3::Y).all() && s.mid.cmple(h.max).all());
                if h.floors > WALKS_UP { if has { with += 1 } else { *without.entry(format!("{:?}, {:.0} by {:.0}", h.sort, h.max.x - h.min.x, h.max.z - h.min.z)).or_default() += 1 } } else { assert!(!has, "{} has {} floors", h.name, h.floors) }
            }
        }
    }
    assert!(with > 30 && without.is_empty(), "{with} have one, and these do not: {without:?}");
}

/// Somebody before the doors of a shaft on the ground floor, with nobody about.
fn before(seed: u64, skip: usize) -> (Game, IVec2, u8, Shaft) {
    let mut g = Game::new(seed, Life::new("TEST"));
    (g.clock, g.first_fell, g.met) = (200.0, true, u128::MAX);
    let all = town(&g.places);
    let (c, n, s) = all.into_iter().flat_map(|c| { let k = g.places.chunk(c); k.shafts.iter().enumerate().map(|(n, s)| (c, n as u8, *s)).collect::<Vec<_>>() }).nth(skip).expect("a tall house");
    // Nobody holds it any more: what one has not cleared is no use to this.
    g.places.climbs.insert(c, coldstart::sim::garrison::Climb { held: u8::MAX, left: 0 });
    g.move_to(s.place(Vec3::new(0.0, 0.1, DEEP + FRONT + 0.7)));
    (g, c, n, s)
}

/// Goes toward a place in a straight line for so many steps, or until they are there.
fn walks(g: &mut Game, to: Vec3, steps: usize) -> bool {
    for _ in 0..steps {
        g.foes.clear();
        let way = Vec2::new(to.x - g.hero.at.x, to.z - g.hero.at.z);
        if way.length() < 0.15 { return true }
        let yaw = (-way.x).atan2(-way.y);
        let ahead = coldstart::sim::body::flat(yaw);
        assert!(ahead.dot(way.normalize()) > 0.9);
        g.step(&Input { go: Vec2::Y, yaw, ..Input::default() });
    }
    false
}

#[test]
fn it_takes_one_to_every_floor_and_lets_one_out() {
    for skip in [0, 3, 7, 11] {
        let (mut g, c, n, s) = before(1, skip);
        g.ask(Ask::Lift { chunk: c, n, floor: 0 });
        let wait = |g: &mut Game, floor: u8| {
            for _ in 0..60 * 60 { g.foes.clear(); g.step(&Input::default()); if g.places.lift(c, n).unwrap().1.lets_in(floor) { return } }
            panic!("{}: it never came to floor {floor}: {:?}", s.mid, g.places.lift(c, n));
        };
        wait(&mut g, 0);
        for floor in (0..s.floors).rev().chain([0]) {
            assert!(walks(&mut g, s.place(Vec3::ZERO), 150), "{}: one cannot get in, at {} of {}", s.mid, g.hero.at, s.place(Vec3::ZERO));
            assert!(g.lift_about(g.hero.at).is_some());
            g.ask(Ask::Lift { chunk: c, n, floor });
            wait(&mut g, floor);
            let up = s.mid.y + f32::from(floor) * s.tall;
            assert!((g.hero.at.y - up).abs() < 0.1, "floor {floor}: they are at {} and it is at {up}", g.hero.at.y);
            let out = s.place(Vec3::new(0.0, f32::from(floor) * s.tall, DEEP + FRONT + 0.6));
            assert!(walks(&mut g, out, 150), "{}: one cannot get out on floor {floor}, at {} of {out}", s.mid, g.hero.at);
            assert!((g.hero.at.y - up).abs() < 0.1, "floor {floor}: they fell to {}", g.hero.at.y);
        }
        assert!(g.hero.life.health > 90.0);
    }
}

#[test]
fn it_waits_for_whoever_is_between_its_doors() {
    let (mut g, c, n, s) = before(1, 0);
    g.ask(Ask::Lift { chunk: c, n, floor: 0 });
    while !g.places.lift(c, n).unwrap().1.lets_in(0) { g.foes.clear(); g.step(&Input::default()) }
    walks(&mut g, s.place(Vec3::new(0.0, 0.0, DEEP + 0.05)), 90);
    g.ask(Ask::Lift { chunk: c, n, floor: s.floors - 1 });
    for _ in 0..60 * 20 { g.foes.clear(); g.step(&Input::default()); assert!(g.places.lift(c, n).unwrap().1.lets_in(0), "it shut on somebody") }
}

/// As long as somebody holds a tower its elevator takes nobody past the floors they have won.
#[test]
fn it_goes_no_higher_than_one_has_cleared() {
    let (mut g, c, n, s) = before(1, 0);
    let Some(throne) = g.places.chunk(c).throne else { return };
    assert!(throne.y > s.mid.y);
    for (held, most) in [(0, 0), (3, 2)] {
        g.places.climbs.insert(c, coldstart::sim::garrison::Climb { held, left: 1 });
        assert_eq!(g.places.lift_goes_to(c), most);
        g.places.lifts.remove(&(c, n));
        g.settle(g.me, Ask::Lift { chunk: c, n, floor: 0 });
        let was = g.places.lift(c, n).expect("it").1;
        g.settle(g.me, Ask::Lift { chunk: c, n, floor: s.floors - 1 });
        assert_eq!(g.places.lift(c, n).expect("it").1.calls, was.calls, "held {held}");
    }
}
