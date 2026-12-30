//! Whole games between bots of every people, looked at all the time: nobody stands in a wall, nobody is
//! stuck on their way, nothing piles up.

use faultline::{
    data::{People, TICKS},
    maps,
    mind::Level,
    rules::Mode,
    world::{Order, Seat, World},
};
use glam::Vec2;
use std::collections::HashMap;

/// Minutes of each battle that are looked at.
const MINUTES: u32 = 9;
/// Seconds somebody may stand still who is told to go somewhere.
const PATIENCE: u32 = 25;
/// Seconds somebody may be inside of something solid.
const SQUEEZE: u32 = 6;

#[test]
fn whole_games_leave_nobody_stuck_or_in_a_wall() {
    let fields: Vec<_> = maps::all().iter().filter(|m| m.land.starts.len() == 2 && m.mode == Mode::Battle).map(|m| m.land.clone()).collect();
    let mut wrong: Vec<String> = Vec::new();
    std::thread::scope(|s| {
        let games: Vec<_> = (0..10usize).map(|n| {
            let land = fields[n % fields.len()].clone();
            s.spawn(move || watch(land, People::ALL[n % 5], People::ALL[(n + 1 + n / 5) % 5], n as u64))
        }).collect();
        for g in games {
            wrong.extend(g.join().expect("a battle broke"));
        }
    });
    assert!(wrong.is_empty(), "{} things: {:#?}", wrong.len(), &wrong[..wrong.len().min(25)]);
}

fn watch(land: std::sync::Arc<faultline::land::Land>, a: People, b: People, seed: u64) -> Vec<String> {
    let seat = |people, n: u8| Some(Seat { people, team: n, start: n, bot: Some((Level::Brutal, seed as u8)) });
    let mut w = World::new(land, &[seat(a, 0), seat(b, 1)], seed, Mode::Battle);
    // Where somebody was last seen getting on, and since when; and since when they are in a wall.
    let mut stood: HashMap<u32, (Vec2, u32)> = HashMap::new();
    let mut inside: HashMap<u32, u32> = HashMap::new();
    let mut wrong = Vec::new();
    let names = (a, b);
    while w.over.is_none() && w.tick < MINUTES * 60 * TICKS {
        w.step(Vec::new());
        if !w.tick.is_multiple_of(TICKS) {
            continue;
        }
        let now = w.tick / TICKS;
        for b in w.bodies.iter().filter(|b| b.alive() && b.kind.is_unit() && b.owner < 2) {
            let who = || format!("{a:?} v {:?} at {}:{:02}: {} {} of {} at {}", names.1, now / 60, now % 60, b.kind.def().name, b.id, b.owner, b.at);
            assert!(b.at.is_finite() && b.hp.is_finite() && b.shield.is_finite() && b.energy.is_finite(), "{}", who());
            // (A bot may send somebody back to a place that is full, again and again.)
            let going = match b.orders.front() {
                Some(Order::Move(to, _) | Order::Fight(to, _)) => to.distance(b.at) > 3.5,
                Some(Order::Build(..) | Order::Gather(_)) => true,
                _ => false,
            };
            let busy = b.firing + TICKS * 3 > w.tick || b.hurt + TICKS * 3 > w.tick || b.work > 0 || b.load > 0 || b.dug();
            let old = stood.entry(b.id).or_insert((b.at, now));
            if !going || busy || old.0.distance(b.at) > 0.6 {
                *old = (b.at, now);
            } else if now - old.1 == PATIENCE {
                wrong.push(format!("{} does not get on: {:?}", who(), b.orders.front()));
            }
            if !b.flies() && !w.paths.0.free_at(b.at) && !b.kind.is_worker() {
                let since = *inside.entry(b.id).or_insert(now);
                if now - since == SQUEEZE {
                    wrong.push(format!("{} is in a wall, {:?} {:?}", who(), b.orders.front(), b.stance));
                }
            } else {
                inside.remove(&b.id);
            }
        }
        for p in 0..2u8 {
            let ore = w.players[p as usize].ore;
            if w.over.is_none() && ore > 4000 && now.is_multiple_of(30) && w.players[p as usize].used < 180 {
                wrong.push(format!("{a:?} at {}:{:02}: player {p} sits on {ore} ore, room {}/{}", now / 60, now % 60, w.players[p as usize].used, w.players[p as usize].room));
            }
        }
        assert!(w.zones.len() < 200 && w.shots.len() < 2000 && w.bodies.len() < 2500);
    }
    wrong
}
