//! Whoever is told to build does all they can to get it built.

use faultline::{
    data::{Kind, People, Study, TICKS},
    land::{Land, heart},
    rules::Mode,
    world::{Cmd, Event, Seat, Want, World},
};
use glam::Vec2;
use std::sync::Arc;

const HOUSE: Kind = Kind::Hab;

/// Anvil on the left with a worker, nobody of the enemy near, and ore for as much as is told.
fn field(ore: u32) -> (World, u32) {
    let mut land = Land::blank(96, 64);
    land.starts = vec![(9, 32), (87, 32)];
    let seat = |people, n: u8| Some(Seat { people, team: n, start: n, bot: None });
    let mut w = World::new(Arc::new(land), &[seat(People::Anvil, 0), seat(People::Lattice, 1)], 3, Mode::Battle);
    w.players[0].ore = ore;
    Study::ALL.iter().for_each(|s| w.players[0].studies[*s as usize] = 0);
    let hand = w.add(Kind::Rivet, 0, Vec2::new(16.0, 40.0)).id;
    w.step(Vec::new());
    (w, hand)
}

fn build(hand: u32, at: (u16, u16)) -> Vec<(u8, Cmd)> {
    vec![(0, Cmd::Build { units: vec![hand], kind: HOUSE, at, queue: false })]
}

/// Goes on until such a house stands, at most so long; where it is then.
fn until(w: &mut World, seconds: u32) -> Option<Vec2> {
    for _ in 0..seconds * TICKS {
        w.step(Vec::new());
        if let Some(b) = w.bodies.iter().find(|b| b.kind == HOUSE && b.owner == 0) {
            return Some(b.at);
        }
    }
    None
}

#[test]
fn they_go_into_the_dark_to_build() {
    let (mut w, hand) = field(500);
    let spot = (60, 40);
    assert!(w.seen_at(0, Vec2::new(60.0, 40.0)) < 2);
    w.step(build(hand, spot));
    assert_eq!(until(&mut w, 40), Some(heart(spot, HOUSE.def().size)));
}

#[test]
fn they_wait_at_the_place_for_the_ore() {
    let (mut w, hand) = field(0);
    w.step(build(hand, (24, 44)));
    // (Those who dig are sent away, so that none comes in by itself.)
    let diggers: Vec<u32> = w.bodies.iter().filter(|b| b.owner == 0 && b.kind.is_worker() && b.id != hand).map(|b| b.id).collect();
    w.step(vec![(0, Cmd::Order { units: diggers, want: Want::Hold, queue: false })]);
    assert_eq!(until(&mut w, 12), None);
    w.players[0].ore = 400;
    assert!(until(&mut w, 2).is_some());
}

#[test]
fn they_wait_for_whoever_stands_there_to_go() {
    let (mut w, hand) = field(500);
    let guard = w.add(Kind::Mote, 1, Vec2::new(26.0, 44.0)).id;
    w.step(vec![(1, Cmd::Order { units: vec![guard], want: Want::Hold, queue: false })]);
    w.step(vec![(0, Cmd::Order { units: vec![hand], want: Want::Move(Vec2::new(24.0, 41.0)), queue: false })]);
    (0..20).for_each(|_| w.step(Vec::new()));
    w.get_mut(guard).unwrap().at = Vec2::new(40.0, 44.0);
    w.step(build(hand, (26, 44)));
    w.get_mut(guard).unwrap().at = Vec2::new(26.0, 44.0);
    assert_eq!(until(&mut w, 6), None);
    w.get_mut(guard).unwrap().at = Vec2::new(40.0, 44.0);
    assert!(until(&mut w, 3).is_some());
}

#[test]
fn they_build_beside_what_could_not_be_seen() {
    let (mut w, hand) = field(500);
    let spot = (60, 40);
    w.add(Kind::Node, 1, heart(spot, Kind::Node.def().size)).built = 1.0;
    // (As far as the player can tell there is nothing.)
    assert_eq!(w.obstacle(0, HOUSE, spot), None);
    w.step(build(hand, spot));
    let at = until(&mut w, 45).expect("nothing was built");
    assert!(at.distance(heart(spot, HOUSE.def().size)) < 4.0, "{at}");
}

#[test]
fn whoever_gives_up_says_so() {
    let (mut w, hand) = field(0);
    let diggers: Vec<u32> = w.bodies.iter().filter(|b| b.owner == 0 && b.kind.is_worker() && b.id != hand).map(|b| b.id).collect();
    w.step(vec![(0, Cmd::Order { units: diggers, want: Want::Hold, queue: false })]);
    w.step(build(hand, (24, 44)));
    let mut said = 0;
    for _ in 0..70 * TICKS {
        w.step(Vec::new());
        said += w.events.iter().filter(|e| matches!(e, Event::Cannot { player: 0, .. })).count();
    }
    assert_eq!(said, 1);
    assert!(w.get(hand).unwrap().idle());
}
