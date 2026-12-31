//! Every unit in every situation somebody can bring it into: told things it cannot do, at targets
//! that die, hide, fly off or go aboard halfway. Nobody freezes, vanishes, or gets something for it.
//! What should happen is what StarCraft 2 players expect, except where our rules say otherwise.

use faultline::{
    data::{Aim, Kind, People, Skill, Study, TICKS},
    land::Land,
    rules::Mode,
    world::{Cmd, Event, NOBODY, Order, Seat, Stance, Want, World},
};
use glam::Vec2;
use std::sync::Arc;

/// Two peoples on an empty field, rich and learned.
fn field(a: People, b: People) -> World {
    let mut land = Land::blank(64, 48);
    land.starts = vec![(9, 24), (55, 24)];
    let seat = |people, n: u8| Some(Seat { people, team: n, start: n, bot: None });
    let mut w = World::new(Arc::new(land), &[seat(a, 0), seat(b, 1)], 3, Mode::Battle);
    for p in 0..2 {
        (w.players[p].ore, w.players[p].flux) = (2000, 2000);
        Study::ALL.iter().for_each(|s| w.players[p].studies[*s as usize] = 1);
    }
    w
}
fn put(w: &mut World, k: Kind, owner: u8, x: f32, y: f32) -> u32 {
    let b = w.add(k, owner, Vec2::new(x, y));
    b.energy = k.def().energy;
    b.id
}
fn run(w: &mut World, seconds: f32) {
    (0..(seconds * TICKS as f32) as u32).for_each(|_| w.step(Vec::new()));
}
/// Until everyone has looked round: that is done every few steps only.
fn wake(w: &mut World) {
    run(w, 0.3);
}
fn tell(w: &mut World, id: u32, want: Want) {
    w.step(vec![(0, Cmd::Order { units: vec![id], want, queue: false })]);
}
fn units() -> impl Iterator<Item = Kind> {
    Kind::ALL.iter().copied().filter(|k| k.is_unit() && k.def().people != People::Wild)
}
/// What said "no" since the last step.
fn refused(w: &World) -> Vec<&'static str> {
    w.events.iter().filter_map(|e| if let Event::Cannot { why, .. } = e { Some(*why) } else { None }).collect()
}

/// Nothing about anybody is impossible.
fn whole(w: &World, what: &dyn Fn() -> String) {
    for b in &w.bodies {
        let d = b.kind.def();
        assert!(b.at.is_finite() && b.hp.is_finite(), "{}: {} is nowhere", what(), d.name);
        assert!(b.energy >= -0.01 && b.energy <= d.energy + 0.01 || b.kind.is_pod(), "{}: {} has {} energy", what(), d.name, b.energy);
        assert!(b.shield >= 0.0 && b.shield <= d.shield + 0.01, "{}: {} has {} shield", what(), d.name, b.shield);
        assert!(b.hp <= w.whole(b) + 0.01 || b.kind.is_land() || b.kind.is_pod(), "{}: {} has {} health of {}", what(), d.name, b.hp, w.whole(b));
        assert!(!b.kind.is_unit() || b.flies() || w.paths.0.free_at(b.at), "{}: {} stands in a wall", what(), d.name);
    }
}

/// What can happen to whom an order is about, one second after it was given.
#[derive(Clone, Copy, Debug)]
enum Fate {
    Stays,
    Dies,
    Hides,
    Leaves,
    Changes,
}
const FATES: [Fate; 5] = [Fate::Stays, Fate::Dies, Fate::Hides, Fate::Leaves, Fate::Changes];

fn befall(w: &mut World, id: u32, fate: Fate) {
    let Some(b) = w.get_mut(id) else { return };
    match fate {
        Fate::Stays => {}
        Fate::Dies => b.hp = 0.0,
        Fate::Hides => b.stance = Stance::Dug,
        Fate::Leaves => (b.at, b.was) = (Vec2::new(58.0, 5.0), Vec2::new(58.0, 5.0)),
        Fate::Changes => b.owner = 1 - b.owner.min(1),
    }
}

#[test]
fn every_unit_takes_every_order_whatever_becomes_of_whom_it_is_about() {
    let orders: [(&str, &dyn Fn(u32) -> Want); 5] = [("smart", &Want::Smart), ("strike", &Want::Strike), ("fight", &|_| Want::Fight(Vec2::new(34.0, 24.0))), ("hold", &|_| Want::Hold), ("line", &|_| Want::Line(Vec2::new(30.0, 20.0), Vec2::new(30.0, 28.0), true))];
    for k in units() {
        for dug in [false, true] {
            for (name, want) in orders {
                for (about, owner) in [(Kind::Pike, 1), (Kind::Kestrel, 1), (Kind::Hab, 1), (Kind::Pike, 0), (Kind::Skyhook, 0), (Kind::Ore, 9)] {
                    for fate in FATES {
                        if about.is_building() && matches!(fate, Fate::Hides | Fate::Leaves) || about == Kind::Ore && !matches!(fate, Fate::Stays | Fate::Dies) {
                            continue;
                        }
                        let what = || format!("{} {} told to {name} {} of {owner} that {fate:?}", k.def().name, if dug { "dug in" } else { "up" }, about.def().name);
                        let mut w = field(k.def().people, People::Anvil);
                        let one = put(&mut w, k, 0, 27.0, 24.0);
                        if dug {
                            if !k.def().skills.contains(&Skill::Dig) {
                                continue;
                            }
                            w.get_mut(one).unwrap().stance = Stance::Dug;
                        }
                        let other = if about == Kind::Ore { let i = w.add(about, 255, Vec2::new(33.5, 24.5)); i.amount = 50; i.id } else { put(&mut w, about, owner, if about.is_building() { 34.0 } else { 33.5 }, 24.0) };
                        wake(&mut w);
                        tell(&mut w, one, want(other));
                        run(&mut w, 1.0);
                        befall(&mut w, other, fate);
                        // (Moved by hand they are where they are only from the next step on.)
                        w.step(Vec::new());
                        for _ in 0..7 {
                            run(&mut w, 1.0);
                            whole(&w, &what);
                        }
                        // Nobody stands there for good over somebody who is gone.
                        if matches!(fate, Fate::Dies) && let Some(b) = w.get(one) {
                            assert!(!b.orders.iter().any(|o| matches!(o, Order::Strike(x) | Order::Follow(x) | Order::Board(x) | Order::Help(x) if *x == other)), "{}: still at it: {:?}", what(), b.orders);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn every_skill_costs_once_and_only_when_it_is_done() {
    // (A test in which nobody ever does anything would pass as well.)
    let mut done: Vec<Skill> = Vec::new();
    let mut all: Vec<Skill> = Vec::new();
    for k in Kind::ALL.iter().copied().filter(|k| k.def().people != People::Wild) {
        for s in k.def().skills {
            for (about, owner) in [(Kind::Pike, 1), (Kind::Titan, 1), (Kind::Kestrel, 1), (Kind::Skitter, 0), (Kind::Hab, 0)] {
                for fate in FATES {
                    if about.is_building() && !matches!(fate, Fate::Stays | Fate::Dies) {
                        continue;
                    }
                    let d = s.def();
                    let what = || format!("{} does {} to {} of {owner} that {fate:?}", k.def().name, d.name, about.def().name);
                    let mut w = field(k.def().people, People::Anvil);
                    let one = put(&mut w, k, 0, 26.0, 24.0);
                    let other = put(&mut w, about, owner, if about.is_building() { 35.0 } else { 34.5 }, 24.0);
                    put(&mut w, Kind::Pike, 1, 34.5, 26.0);
                    w.get_mut(other).unwrap().hp *= 0.5;
                    wake(&mut w);
                    let before = w.get(one).map_or(0.0, |b| b.energy);
                    w.step(vec![(0, Cmd::Cast { units: vec![one], skill: *s, at: Vec2::new(34.0, 24.0), who: if d.aim == Aim::Unit { other } else { 0 }, queue: false })]);
                    let ours = |w: &World| w.events.iter().filter(|e| matches!(e, Event::Used { skill, owner: 0, .. } if skill == s)).count();
                    let mut used = ours(&w);
                    for t in 0..8 * TICKS {
                        if t == TICKS / 2 {
                            befall(&mut w, other, fate);
                        }
                        w.step(Vec::new());
                        used += ours(&w);
                        whole(&w, &what);
                    }
                    if used > 0 {
                        done.push(*s);
                    }
                    all.push(*s);
                    if let Some(b) = w.get(one) {
                        assert!(b.energy > before - d.energy - 1.0, "{}: paid more than once", what());
                        assert!(d.energy == 0.0 || used > 0 || b.energy >= before - 0.5 || matches!(s, Skill::Surge | Skill::Overdrive | Skill::Barter | Skill::Tithe | Skill::Quicken | Skill::Gust), "{}: paid for nothing", what());
                        assert!(!b.orders.iter().any(|o| matches!(o, Order::Cast(..))) || matches!(s, Skill::Settle), "{}: never comes to an end: {:?}", what(), b.orders);
                    }
                }
            }
        }
    }
    // (Those are seen by how somebody stands, and have tests of their own.)
    let quiet = [Skill::Dig, Skill::Load, Skill::Unload, Skill::Uproot, Skill::Settle, Skill::Detonate];
    let never: Vec<&str> = all.iter().filter(|s| !done.contains(s) && !quiet.contains(s)).map(|s| s.def().name).collect();
    assert!(never.is_empty(), "never seen to work: {never:?}");
}

#[test]
fn the_dead_are_not_sold() {
    let mut w = field(People::Toll, People::Anvil);
    let k = units().find(|k| k.def().rises > 0.0).unwrap();
    let id = put(&mut w, k, 0, 25.0, 24.0);
    w.get_mut(id).unwrap().hp = 0.0;
    w.step(Vec::new());
    let cinder = w.mine(0).find(|b| b.kind == Kind::Cinder).expect("a cinder").id;
    let before = w.players[0].ore;
    w.step(vec![(0, Cmd::Cancel { id: cinder, job: Some(0) }), (0, Cmd::Cancel { id: cinder, job: None })]);
    assert_eq!(w.players[0].ore, before);
    run(&mut w, k.def().rises + 1.0);
    assert_eq!(w.count(0, k), 1, "and it gets up all the same");
}

#[test]
fn a_gun_that_is_dug_in_stays_and_does_not_walk_off_later() {
    let mut w = field(People::Anvil, People::Bloom);
    let gun = put(&mut w, Kind::Howitzer, 0, 25.0, 24.0);
    w.get_mut(gun).unwrap().stance = Stance::Dug;
    wake(&mut w);
    tell(&mut w, gun, Want::Fight(Vec2::new(45.0, 24.0)));
    assert!(refused(&w).iter().any(|r| r.starts_with("DUG IN")));
    let from = w.get(gun).unwrap().at;
    w.step(vec![(0, Cmd::Cast { units: vec![gun], skill: Skill::Dig, at: from, who: 0, queue: false })]);
    run(&mut w, 6.0);
    assert!(w.get(gun).unwrap().at.distance(from) < 1.0);
}

#[test]
fn whoever_gets_out_of_sight_is_gone_after_to_where_they_were() {
    let mut w = field(People::Anvil, People::Anvil);
    let one = put(&mut w, Kind::Pike, 0, 25.0, 24.0);
    let prey = put(&mut w, Kind::Skitter, 1, 33.0, 24.0);
    wake(&mut w);
    tell(&mut w, one, Want::Strike(prey));
    for p in [Vec2::new(45.0, 24.0), Vec2::new(60.0, 4.0)] {
        let b = w.get_mut(prey).unwrap();
        (b.at, b.was, b.post) = (p, p, p);
        w.step(Vec::new());
    }
    let there = w.get(one).unwrap().at;
    run(&mut w, 3.0);
    assert!(w.get(one).unwrap().at.distance(there) > 2.0, "stopped where it stood: {:?} at {there}, seen {}", w.get(one).unwrap().orders, w.get(prey).is_some_and(|b| w.sees(0, b)));
}

#[test]
fn what_flies_after_somebody_who_goes_aboard_hits_nobody_in_there() {
    let mut w = field(People::Anvil, People::Lattice);
    let hook = put(&mut w, Kind::Skyhook, 0, 25.0, 24.0);
    let one = put(&mut w, Kind::Pike, 0, 25.5, 24.0);
    wake(&mut w);
    // A transport that is clicked onto somebody takes them aboard by itself.
    tell(&mut w, hook, Want::Smart(one));
    put(&mut w, Kind::Prism, 1, 30.0, 24.0);
    run(&mut w, 3.0);
    let hook = w.get(hook).expect("the hook");
    assert_eq!(hook.cargo.len(), 1);
    assert!(hook.cargo[0].hp > 0.0);
    assert_eq!(w.players[0].used, w.mine(0).map(|b| b.kind.def().supply as u32).sum::<u32>() + Kind::Pike.def().supply as u32, "who is on board still takes room");
}

#[test]
fn whoever_comes_down_can_be_told_apart_and_is_ready() {
    let mut w = field(People::Anvil, People::Bloom);
    let hook = put(&mut w, Kind::Skyhook, 0, 25.0, 24.0);
    let one = put(&mut w, Kind::Pike, 0, 25.5, 24.0);
    wake(&mut w);
    tell(&mut w, one, Want::Smart(hook));
    run(&mut w, 2.0);
    w.step(vec![(0, Cmd::Cast { units: vec![hook], skill: Skill::Unload, at: Vec2::new(30.0, 24.0), who: 0, queue: false })]);
    let mut down = None;
    for _ in 0..8 * TICKS {
        w.step(Vec::new());
        down = down.or(w.events.iter().find_map(|e| if let Event::Down { was, id } = e { Some((*was, *id)) } else { None }));
    }
    let (was, id) = down.expect("nobody came down");
    assert_eq!(was, one);
    assert!(w.get(id).is_some_and(|b| b.kind == Kind::Pike && b.orders.is_empty()));
}

#[test]
fn nothing_is_wasted_on_who_has_it_already() {
    let mut w = field(People::Bloom, People::Anvil);
    let hive = w.mine(0).find(|b| b.kind == Kind::Hive).unwrap().id;
    let at = Vec2::new(9.0, 24.0);
    for _ in 0..8 {
        w.get_mut(hive).unwrap().energy = 100.0;
        w.step(vec![(0, Cmd::Cast { units: vec![hive], skill: Skill::Surge, at, who: 0, queue: false })]);
        run(&mut w, 1.1);
    }
    w.get_mut(hive).unwrap().energy = 100.0;
    w.step(vec![(0, Cmd::Cast { units: vec![hive], skill: Skill::Surge, at, who: 0, queue: false })]);
    assert_eq!(refused(&w), ["THIS HIVE IS FULL OF EGGS"]);
    assert!(w.get(hive).unwrap().energy >= 100.0);
}

#[test]
fn a_site_whose_builder_falls_waits_for_the_next() {
    let mut w = field(People::Anvil, People::Bloom);
    let hands: Vec<u32> = w.mine(0).filter(|b| b.kind == Kind::Rivet).map(|b| b.id).collect();
    w.step(vec![(0, Cmd::Build { units: vec![hands[0]], kind: Kind::Hab, at: (20, 30), queue: false })]);
    while w.count(0, Kind::Hab) == 0 {
        w.step(Vec::new());
    }
    run(&mut w, 1.0);
    w.get_mut(hands[0]).unwrap().hp = 0.0;
    run(&mut w, 2.0);
    let site = w.mine(0).find(|b| b.kind == Kind::Hab).unwrap().id;
    let had = w.get(site).unwrap().built;
    run(&mut w, 2.0);
    assert_eq!(w.get(site).unwrap().built, had, "it does not build itself");
    tell(&mut w, hands[1], Want::Smart(site));
    run(&mut w, 30.0);
    assert!(w.get(site).unwrap().done());
}

#[test]
fn a_gun_that_digs_in_on_the_march_shoots() {
    for k in units().filter(|k| k.def().skills.contains(&Skill::Dig) && k.def().arms.iter().any(|a| a.dug == Some(true))) {
        let mut w = field(k.def().people, People::Bloom);
        let gun = put(&mut w, k, 0, 15.0, 24.0);
        wake(&mut w);
        tell(&mut w, gun, Want::Move(Vec2::new(50.0, 24.0)));
        while w.get(gun).unwrap().at.x < 28.0 {
            w.step(Vec::new());
        }
        let at = w.get(gun).unwrap().at;
        w.step(vec![(0, Cmd::Cast { units: vec![gun], skill: Skill::Dig, at, who: 0, queue: false })]);
        run(&mut w, 5.0);
        let prey = put(&mut w, Kind::Behemoth, 1, at.x + k.def().reach().min(6.0) - 0.5, 24.0);
        w.get_mut(prey).unwrap().orders.push_back(Order::Hold);
        let mut shot = false;
        for _ in 0..4 * TICKS {
            w.step(Vec::new());
            shot |= w.events.iter().any(|e| matches!(e, Event::Fired { id, .. } if *id == gun));
        }
        assert!(shot, "{} lies there and watches", k.def().name);
    }
}

/// The vent lies under what is built on it: a click may find either, and both mean the building.
#[test]
fn workers_sent_to_a_vent_that_is_built_on_draw_from_it() {
    for people in FIVE {
        let (tap, worker) = (people.tap(), people.worker());
        let mut w = field(people, People::Bloom);
        w.add(people.hq(), 0, Vec2::new(12.0, 24.0));
        w.add(people.feeder(), 0, Vec2::new(12.0, 34.0));
        let at = Vec2::new(20.5, 24.5);
        let vent = put(&mut w, Kind::Vent, NOBODY, at.x, at.y);
        w.bodies.iter_mut().find(|b| b.id == vent).unwrap().amount = 500;
        let who: Vec<u32> = (0..3).map(|i| put(&mut w, worker, 0, 17.0, 22.0 + i as f32)).collect();
        let send = |w: &mut World| w.step(vec![(0, Cmd::Order { units: who.clone(), want: Want::Smart(vent), queue: false })]);
        send(&mut w);
        assert_eq!(refused(&w), ["BUILD ON THE VENT FIRST, THEN SEND THREE WORKERS"]);
        put(&mut w, tap, 0, at.x, at.y);
        w.bodies.last_mut().unwrap().amount = 500;
        let before = w.players[0].flux;
        send(&mut w);
        run(&mut w, 25.0);
        assert!(w.players[0].flux > before + 20, "{:?} brought {}", people, w.players[0].flux - before);
    }
}

/// Places a building sends its people through are walked one after the other.
#[test]
fn a_building_sends_its_people_through_every_place() {
    let mut w = field(People::Anvil, People::Bloom);
    let hall = put(&mut w, Kind::Muster, 0, 14.0, 24.0);
    let places = [Vec2::new(24.0, 14.0), Vec2::new(36.0, 14.0), Vec2::new(36.0, 34.0)];
    for (i, at) in places.into_iter().enumerate() {
        w.step(vec![(0, Cmd::Rally { from: vec![hall], at, on: 0, queue: i > 0 })]);
    }
    put(&mut w, Kind::Hab, 0, 8.0, 12.0);
    run(&mut w, 1.0);
    w.step(vec![(0, Cmd::Make { from: vec![hall], kind: Kind::Pike })]);
    assert_eq!(refused(&w), [""; 0]);
    let mut next = 0;
    for _ in 0..90 * TICKS {
        w.step(Vec::new());
        if next < places.len() && w.bodies.iter().any(|b| b.kind == Kind::Pike && b.at.distance(places[next]) < 1.5) {
            next += 1;
        }
    }
    assert_eq!(next, places.len());
}

const FIVE: [People; 5] = [People::Anvil, People::Bloom, People::Lattice, People::Toll, People::Gale];

/// Workers of every people bring ore, and workers made with the rally on a vent go to draw flux.
#[test]
fn every_people_mines_and_its_new_workers_go_where_they_are_sent() {
    for people in FIVE {
        let mut w = field(people, People::Bloom);
        w.add(people.feeder(), 0, Vec2::new(12.0, 34.0));
        let hq = w.add(people.hq(), 0, Vec2::new(12.0, 24.0)).id;
        let rock = put(&mut w, Kind::Ore, NOBODY, 19.5, 20.5);
        w.bodies.last_mut().unwrap().amount = 500;
        let vent = put(&mut w, Kind::Vent, NOBODY, 20.5, 28.5);
        put(&mut w, people.tap(), 0, 20.5, 28.5);
        w.bodies.last_mut().unwrap().amount = 500;
        let digger = put(&mut w, people.worker(), 0, 17.0, 22.0);
        tell(&mut w, digger, Want::Smart(rock));
        let (ore, flux) = (w.players[0].tale.mined, w.players[0].tale.drawn);
        run(&mut w, 20.0);
        assert!(w.players[0].tale.mined > ore, "{people:?} digs");
        w.step(vec![(0, Cmd::Rally { from: vec![hq], at: Vec2::new(20.5, 28.5), on: vent, queue: false })]);
        w.step(vec![(0, Cmd::Make { from: vec![hq], kind: people.worker() })]);
        run(&mut w, 60.0);
        assert!(w.players[0].tale.drawn > flux, "{people:?} sends new workers to the vent");
    }
}

/// Three waypoints, one after the other, for everyone who moves: walking, fighting, and in a group.
#[test]
fn every_unit_goes_from_waypoint_to_waypoint() {
    let places = [Vec2::new(22.0, 14.0), Vec2::new(34.0, 16.0), Vec2::new(30.0, 34.0)];
    for k in units().filter(|k| k.def().speed > 0.0) {
        for fight in [false, true] {
            let mut w = field(k.def().people, People::Bloom);
            for n in 0..3 {
                w.add(k.def().people.feeder(), 0, Vec2::new(5.0 + 4.0 * n as f32, 42.0));
            }
            let who: Vec<u32> = (0..4).map(|i| put(&mut w, k, 0, 12.0 + (i % 2) as f32 * 2.0, 22.0 + (i / 2) as f32 * 2.0)).collect();
            for (i, at) in places.into_iter().enumerate() {
                w.step(vec![(0, Cmd::Order { units: who.clone(), want: if fight { Want::Fight(at) } else { Want::Move(at) }, queue: i > 0 })]);
            }
            // How far each of them has come.
            let mut next = [0; 4];
            for _ in 0..80 * TICKS {
                w.step(Vec::new());
                for (n, id) in next.iter_mut().zip(&who) {
                    if *n < places.len() && w.get(*id).is_some_and(|b| b.at.distance(places[*n]) < 4.5) {
                        *n += 1;
                    }
                }
                if next == [places.len(); 4] {
                    break;
                }
            }
            assert_eq!(next, [places.len(); 4], "{} on its way{}", k.def().name, if fight { ", fighting" } else { "" });
        }
    }
}

/// Everyone who is armed hurts whom they are sent at, and stops nowhere on the way.
#[test]
fn every_armed_unit_strikes_whom_it_is_told_to() {
    // (Those who strike only from under the ground have to dig in first: that is what they are.)
    for k in units().filter(|k| k.def().speed > 0.0 && k.def().arms.iter().any(|a| a.dug != Some(true))) {
        for (name, want) in [("right click", Want::Smart as fn(u32) -> Want), ("attack", Want::Strike)] {
            let mut w = field(k.def().people, People::Anvil);
            let ground = k.def().arms.iter().any(|a| a.ground);
            // (Some reach only what flies, and some of what flies only the ground.)
            let foe = put(&mut w, if ground { Kind::Hab } else { Kind::Kestrel }, 1, 30.0, 24.0);
            let us = put(&mut w, k, 0, 20.0, 24.0);
            put(&mut w, k.def().people.eyes(), 0, 26.0, 20.0);
            wake(&mut w);
            let full = w.get(foe).unwrap().hp;
            tell(&mut w, us, want(foe));
            let hurt = (0..40 * TICKS).any(|_| {
                w.step(Vec::new());
                w.get(foe).is_none_or(|b| b.hp < full)
            });
            assert!(hurt, "{} by {name}", k.def().name);
        }
    }
}

/// An order is heard the first time, however long somebody has stood about: walking, attacking, and
/// for those who have only just been made.
#[test]
fn who_has_rested_goes_at_the_first_word() {
    /// Longer than it takes to be seen as treading on the spot.
    const REST_SECONDS: f32 = 20.0;
    for k in units().filter(|k| k.def().speed > 0.0) {
        for fight in [false, true] {
            let mut w = field(k.def().people, People::Bloom);
            let one = put(&mut w, k, 0, 20.0, 24.0);
            run(&mut w, REST_SECONDS);
            let (from, to) = (w.get(one).unwrap().at, Vec2::new(38.0, 24.0));
            tell(&mut w, one, if fight { Want::Fight(to) } else { Want::Move(to) });
            run(&mut w, 3.0);
            assert!(w.get(one).unwrap().at.distance(from) > 2.0, "{} did not hear it", k.def().name);
        }
    }
}
