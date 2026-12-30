//! One line that says what is missing right now, for whoever is new to it: not a build order, but
//! what somebody looking over the shoulder would say.

use crate::{
    data::{Kind, People, TICKS},
    mind::Level,
    rules::Mode,
    world::{Order, World},
};

/// What somebody should see to next.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Need {
    /// Nothing more fits: this makes room.
    Room(Kind),
    /// So many workers have nothing to do.
    Idle(usize),
    /// The headquarters stands still and there are few workers: the one that makes them, and what.
    Workers(Kind, Kind),
    /// Nothing makes fighters yet: this would.
    Yard(Kind),
    /// Nobody draws flux yet: this does, on a vent.
    Tap(Kind),
    /// This stands still, and there is money for what it makes.
    Still(Kind),
    /// More lies about than what stands can use up.
    Spend,
    /// There are enough of them to go and win.
    Attack,
}

/// Seconds before anything is said: everyone looks around first.
const LOOKS_AROUND: f32 = 6.0;
/// Workers up to which more are always right.
const HANDS: usize = 18;
/// Halves of room kept free, and the share of all that is used from which on more is needed.
const SPARE: u32 = 3;
/// Workers there should be before the first house for fighters, and before flux.
const HANDS_FOR_YARD: usize = 13;
const HANDS_FOR_TAP: usize = 14;
/// Ore nobody uses.
const TOO_MUCH: u32 = 700;
/// Fighters that are enough for an attack, in halves of the room they take.
const ENOUGH: u32 = 44;
/// The most room there can be, in halves.
const ROOM_MOST: u32 = 400;

/// Whether somebody is told these things at all: against bots that are for learning.
pub fn wanted(w: &World, me: u8) -> bool {
    let mut foes = w.players.iter().enumerate().filter(|(i, p)| p.people.is_some() && w.hostile(me, *i as u8)).peekable();
    w.director.mode != Mode::Story && foes.peek().is_some() && foes.all(|(_, p)| p.bot.as_ref().is_some_and(|b| b.level <= Level::Medium))
}

/// What is missing most.
pub fn advise(w: &World, me: u8) -> Option<Need> {
    if w.seconds() < LOOKS_AROUND || w.over.is_some() {
        return None;
    }
    let p = &w.players[me as usize];
    let people = p.people();
    let mine = || w.mine(me);
    let (hq, worker, feeder, tap) = (people.hq(), people.worker(), people.feeder(), people.tap());
    // (What somebody is on the way to build counts as if it stood.)
    let coming = |k: Kind| mine().any(|b| b.kind == k && !b.done() || b.orders.iter().any(|o| matches!(o, Order::Build(x, _) if *x == k)));
    let there = |k: Kind| w.count(me, k) > 0 || coming(k);
    let hands = w.count(me, worker) + mine().flat_map(|b| &b.queue).filter(|j| j.task == crate::world::Task::Make(worker)).count();
    let pays = |k: Kind| w.can_pay(me, w.cost(k));
    if p.room < ROOM_MOST && p.used + SPARE.max(p.room / 10) >= p.room && !coming(feeder) && hands + 2 >= HANDS_FOR_YARD.min(p.room as usize / 2) && w.open_to(me, feeder) {
        return Some(Need::Room(feeder));
    }
    let idle = mine().filter(|b| b.kind.is_worker() && b.idle()).count();
    if idle > 0 {
        return Some(Need::Idle(idle));
    }
    let fits = |k: Kind| p.used + k.def().supply as u32 * k.def().brood.max(1) as u32 <= p.room;
    let still = |k: Kind| mine().any(|b| b.kind == k && b.done() && b.queue.is_empty() && w.works(b));
    if hands < HANDS && still(hq) && pays(worker) && fits(worker) {
        return Some(Need::Workers(hq, worker));
    }
    // (The Bloom hatches its fighters where its workers come from, once it has this.)
    let yard = people.yard().unwrap_or(Kind::Den);
    if !there(yard) && hands >= HANDS_FOR_YARD && w.open_to(me, yard) && pays(yard) {
        return Some(Need::Yard(yard));
    }
    if !there(tap) && there(yard) && hands >= HANDS_FOR_TAP && w.open_to(me, tap) && pays(tap) {
        return Some(Need::Tap(tap));
    }
    let makers = mine().filter(|b| b.kind.is_building() && b.done() && b.queue.is_empty() && w.works(b) && (!b.kind.is_hq() || people == People::Bloom && hands >= HANDS));
    if let Some(b) = makers.into_iter().find(|b| b.kind.def().makes.iter().any(|k| k.is_army() && pays(*k) && fits(*k) && w.open_to(me, *k))) {
        return Some(Need::Still(b.kind));
    }
    let army = || mine().filter(|b| b.kind.is_army() && b.done());
    if army().map(|b| b.kind.def().supply as u32).sum::<u32>() >= ENOUGH && army().all(|b| b.idle() && b.firing + 20 * TICKS < w.tick) {
        return Some(Need::Attack);
    }
    (p.ore > TOO_MUCH).then_some(Need::Spend)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        maps,
        world::{Cmd, Seat, Want},
    };

    fn alone(people: People) -> World {
        let land = maps::all().iter().find(|m| m.mode == Mode::Battle).unwrap().land.clone();
        let foe = Some(Seat { people: People::Anvil, team: 1, start: 1, bot: Some((Level::Easy, 0)) });
        World::new(land, &[Some(Seat { people, team: 0, start: 0, bot: None }), foe], 3, Mode::Battle)
    }
    fn wait(w: &mut World, seconds: u32) {
        (0..seconds * TICKS).for_each(|_| w.step(Vec::new()));
    }

    #[test]
    fn a_beginner_is_told_what_is_missing() {
        for people in People::ALL {
            let mut w = alone(people);
            assert!(wanted(&w, 0));
            assert_eq!(advise(&w, 0), None, "nothing at once");
            wait(&mut w, 8);
            assert_eq!(advise(&w, 0), Some(Need::Workers(people.hq(), people.worker())), "{people:?}");
            let hands: Vec<u32> = w.mine(0).filter(|b| b.kind.is_worker()).map(|b| b.id).collect();
            w.step(vec![(0, Cmd::Order { units: hands[..2].to_vec(), want: Want::Stop, queue: false })]);
            w.step(Vec::new());
            assert_eq!(advise(&w, 0), Some(Need::Idle(2)), "{people:?}");
        }
    }

    #[test]
    fn whoever_is_full_is_told_what_makes_room() {
        for people in People::ALL {
            let mut w = alone(people);
            wait(&mut w, 7);
            w.players[0].used = w.players[0].room;
            assert_eq!(advise(&w, 0), Some(Need::Room(people.feeder())), "{people:?}");
        }
    }
}
