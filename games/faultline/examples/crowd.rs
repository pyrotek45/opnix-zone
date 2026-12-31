//! How long a step takes when far more fight at once than any game has:
//! `cargo run --release -p faultline --example crowd [fighters]`.

use faultline::{
    data::{Kind, People},
    maps,
    rules::Mode,
    world::{Cmd, Seat, Want, World},
};
use oz_arcade::prelude::Vec2;
use std::time::Instant;

/// Who fights, over and over.
const ARMY: [Kind; 8] = [Kind::Rivet, Kind::Pike, Kind::Bulwark, Kind::Spitter, Kind::Glint, Kind::Howitzer, Kind::Wasp, Kind::Skitter];
/// Steps looked at.
const STEPS: usize = 600;

fn main() {
    let many: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(1000);
    let land = maps::all().iter().find(|m| m.mode == Mode::Battle).expect("a map").land.clone();
    let seat = |n: u8| Some(Seat { people: People::Anvil, team: n, start: n, bot: None });
    let starts: Vec<Vec2> = land.starts.iter().take(2).map(|s| Vec2::new(s.0 as f32, s.1 as f32)).collect();
    let mut w = World::new(land, &[seat(0), seat(1)], 7, Mode::Battle);
    let mut sides = [Vec::new(), Vec::new()];
    for i in 0..many {
        let (side, no) = (i % 2, i / 2);
        let to = (starts[1 - side] - starts[side]).normalize();
        let at = starts[side] + to * (5.0 + (no / 24) as f32 * 0.8) + to.perp() * ((no % 24) as f32 - 12.0) * 0.8;
        sides[side].push(w.add(ARMY[no % ARMY.len()], side as u8, at).id);
    }
    let orders = (0..2).map(|s| (s as u8, Cmd::Order { units: sides[s].clone(), want: Want::Fight(starts[1 - s]), queue: false })).collect();
    let mut times = Vec::new();
    let mut next = Some(orders);
    for _ in 0..STEPS {
        let from = Instant::now();
        w.step(next.take().unwrap_or_default());
        times.push(from.elapsed().as_secs_f32() * 1000.0);
    }
    times.sort_by(f32::total_cmp);
    let at = |k: f32| times[((times.len() - 1) as f32 * k) as usize];
    println!("{many} fighters, {} left: half below {:.2} ms, 99 of 100 below {:.2}, longest {:.2} (a step has 50)", w.bodies.iter().filter(|b| b.kind.is_army()).count(), at(0.5), at(0.99), at(1.0));
}
