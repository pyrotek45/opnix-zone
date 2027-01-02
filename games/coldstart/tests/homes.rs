//! What one builds is good for something: a stall earns, more in a real home, and a loudspeaker of one's own calls them to one's
//! own walls.

use coldstart::{
    data::{recipes::Works, stuff::Stuff},
    sim::{Game, Input, body::Life, game::Ask, pastime::Sport, world::chunk_of},
};
use glam::Vec3;

/// Somebody out in the open with room round them.
fn out_there() -> (Game, Vec3) {
    let mut g = Game::new(5, Life::new("TEST"));
    let at = Vec3::new(40.0, 0.0, 420.0);
    g.move_to(at);
    let at = at.with_y(g.places.ground(at.x, at.z));
    // A first look round, so that it is known which day it is.
    for _ in 0..40 { g.step(&Input::default()) }
    (g, at)
}
fn put(g: &mut Game, what: Works, at: Vec3) { g.settle(0, Ask::Place { what, at, turn: 0 }) }
fn in_the_tin(g: &Game, at: Vec3) -> u16 {
    g.places.changed[&chunk_of(at)].placed.iter().filter(|p| p.what == Works::Stall).flat_map(|p| &p.heaps).filter(|h| h.what == Stuff::Token).map(|h| h.many).sum()
}
fn night(g: &mut Game) {
    let day = g.day();
    while g.day() == day { g.clock += 30.0 }
    for _ in 0..240 { g.step(&Input::default()); g.hero.life.health = g.hero.most(); g.news.clear() }
}

#[test]
fn a_stall_earns_by_night_and_more_in_a_home() {
    let (mut g, at) = out_there();
    put(&mut g, Works::Stall, at + Vec3::X * 2.0);
    let alone = g.sells(at);
    night(&mut g);
    assert_eq!(in_the_tin(&g, at), alone);
    for (n, what) in [Works::Fire, Works::Bench, Works::Cot, Works::Rug, Works::Lamp].into_iter().enumerate() { put(&mut g, what, at + Vec3::new(n as f32 - 2.0, 0.0, 3.0)) }
    assert_eq!(g.home_at(at), 5);
    assert!(g.sells(at) > alone * 3, "a home is worth it");
    for _ in 0..8 { night(&mut g) }
    let full = in_the_tin(&g, at);
    assert!(full >= g.sells(at) && full <= g.sells(at) * 3, "{full}");
    // Two have the same customers.
    let one = g.sells(at);
    put(&mut g, Works::Stall, at - Vec3::X * 4.0);
    assert_eq!(g.sells(at), one / 2);
}

#[test]
fn ones_own_loudspeaker_calls_them_to_ones_own_walls() {
    let (mut g, at) = out_there();
    put(&mut g, Works::Speaker, at + Vec3::X * 1.5);
    let speaker = at + Vec3::X * 1.5;
    assert_eq!(g.asks(speaker), Sport::Siege);
    g.ask(Ask::Begin { what: Sport::Hill, at: speaker });
    assert!(g.pastime.is_none(), "it asks for that and nothing else");
    g.ask(Ask::Begin { what: Sport::Siege, at: speaker });
    assert!(g.pastime.as_ref().is_some_and(|p| p.what == Sport::Siege && p.at.distance(speaker) < 0.1));
    // They come.
    let mut came = std::collections::BTreeSet::new();
    for _ in 0..60 * 30 { g.step(&Input::default()); g.hero.life.health = g.hero.most(); g.news.clear(); came.extend(g.foes.iter().filter(|f| f.alive() && f.hunts() && f.at.distance(at) < 60.0).map(|f| f.id)) }
    assert!(!came.is_empty() && g.pastime.as_ref().is_some_and(|p| p.round.n > 0), "{came:?}");
    // And once it is played it can be played again.
    g.was_played(speaker);
    assert_eq!(g.asks(speaker), Sport::Siege);
}
