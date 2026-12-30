//! A host and a guest fight the same battle over real sockets.

use bevy::prelude::*;
use faultline::{
    GAME,
    data::People,
    editor::Editor,
    mind::Level,
    round::{self, Round},
    table::{Place, Table, Who},
    world::{Cmd, Want, World},
};
use oz_arcade::{
    pair::{Pair, once},
    room::Room,
};

/// Frames until something must have happened.
const LONG: u32 = 1500;

fn sat(guest_is_a_friend: bool) -> Pair {
    Pair::new(&GAME, |w| {
        let place = |who, people: People, team| Place { who, people: people as u8, team, plan: 0 };
        let mut table = Table::default();
        table.places[0] = place(Who::Person(0), People::Anvil, 0);
        table.places[1] = place(Who::Person(1), People::Bloom, if guest_is_a_friend { 0 } else { 1 });
        if guest_is_a_friend {
            // (Two together against bots, on the first map for four.)
            table.map = (0..table.maps()).find(|m| table.land(*m).0.starts.len() == 4).unwrap();
            table.places[2] = place(Who::Bot(Level::Hard), People::Lattice, 1);
            table.places[3] = place(Who::Bot(Level::Hard), People::Bloom, 1);
        }
        w.insert_resource(table);
        w.init_resource::<Round>();
        w.init_resource::<Editor>();
    })
}
fn tick(w: &bevy::prelude::World) -> u32 {
    w.resource::<Round>().world.as_ref().map_or(0, |b| b.tick)
}
fn go(pair: &mut Pair, done: impl Fn(&Pair) -> bool) {
    pair.until(LONG, |w| once(w, round::run), done);
}
/// Both at the same step (the host runs ahead by what is on its way).
fn same(host: &World, guest: &World) -> bool {
    let mut late = guest.clone();
    let mut early = host.clone();
    let (a, b) = (early.tick, late.tick);
    // Nothing was ordered in between, so whoever is behind can be run on.
    while early.tick < b {
        early.step(Vec::new());
    }
    while late.tick < a {
        late.step(Vec::new());
    }
    early.sum() == late.sum()
}
fn both_same(p: &Pair) -> bool {
    let (Some(h), Some(g)) = (&p.host.resource::<Round>().world, &p.guest.resource::<Round>().world) else { return false };
    same(h, g)
}

#[test]
fn orders_of_both_are_carried_out_alike() {
    let mut pair = sat(false);
    go(&mut pair, |p| tick(&p.host) > 10 && tick(&p.guest) > 10);
    // Each sends a worker somewhere; the guest also tries to order one of the host's about.
    let (mut goals, mut sent) = (Vec::new(), Vec::new());
    for (n, w) in [&mut pair.host, &mut pair.guest].into_iter().enumerate() {
        let mut r = w.resource_mut::<Round>();
        let world = r.world.as_ref().unwrap();
        let mine = world.mine(n as u8).find(|b| b.kind.is_worker()).unwrap();
        let theirs = world.mine(1 - n as u8).find(|b| b.kind.is_worker()).unwrap();
        let goal = mine.at + (world.players[1 - n].start - mine.at).normalize() * 4.0;
        let (id, other) = (mine.id, theirs.id);
        goals.push(goal);
        sent.push(id);
        r.cmds.push(Cmd::Order { units: vec![id], want: Want::Move(goal), queue: false });
        if n == 1 {
            r.cmds.push(Cmd::Order { units: vec![other], want: Want::Stop, queue: false });
        }
    }
    let from = tick(&pair.host);
    go(&mut pair, |p| tick(&p.guest) > from + 120);
    assert!(both_same(&pair));
    let r = pair.host.resource::<Round>();
    for (id, goal) in sent.iter().zip(&goals) {
        assert!(r.world.as_ref().unwrap().get(*id).unwrap().at.distance(*goal) < 1.5, "it went where it was sent");
    }
}

#[test]
fn whoever_drifts_apart_is_put_right_and_whoever_leaves_is_stood_in_for() {
    let mut pair = sat(true);
    go(&mut pair, |p| tick(&p.guest) > 40);
    pair.guest.resource_mut::<Round>().world.as_mut().unwrap().players[0].ore += 777;
    assert!(!both_same(&pair));
    go(&mut pair, both_same);
    // The guest goes; a bot takes over what is theirs.
    pair.guest.resource_mut::<Room>().leave();
    go(&mut pair, |p| p.host.resource::<Round>().world.as_ref().unwrap().players[1].bot.is_some());
}

#[test]
fn whoever_looks_on_sees_the_same_battle_and_has_no_say_in_it() {
    let mut pair = Pair::new(&GAME, |w| {
        let mut table = Table::default();
        table.places[0] = Place { who: Who::Person(0), people: People::Toll as u8, team: 0, plan: 0 };
        table.places[1] = Place { who: Who::Bot(Level::Medium), people: People::Gale as u8, team: 1, plan: 0 };
        table.watchers = vec![1];
        w.insert_resource(table);
        w.init_resource::<Round>();
        w.init_resource::<Editor>();
    });
    go(&mut pair, |p| tick(&p.host) > 20 && tick(&p.guest) > 20);
    let mut r = pair.guest.resource_mut::<Round>();
    assert!(r.me.is_none() && r.looks_on());
    // It orders somebody about all the same.
    let units: Vec<u32> = r.world.as_ref().unwrap().mine(0).map(|b| b.id).collect();
    let before = units.len();
    r.cmds.push(Cmd::Order { units: units.clone(), want: Want::Stop, queue: false });
    r.cmds.push(Cmd::Cancel { id: units[0], job: None });
    let from = tick(&pair.host);
    go(&mut pair, |p| tick(&p.guest) > from + 80);
    assert!(both_same(&pair));
    assert_eq!(pair.host.resource::<Round>().world.as_ref().unwrap().mine(0).count(), before);
}
