//! How long a step of the battle takes, over whole games between bots:
//! `cargo run --release -p faultline --example pace [players] [minutes]`.

use faultline::{
    data::{People, TICKS},
    maps,
    mind::Level,
    rules::Mode,
    world::{Seat, World},
};
use std::time::Instant;

fn main() {
    let mut said = std::env::args().skip(1).filter_map(|a| a.parse::<usize>().ok());
    let (players, minutes) = (said.next().unwrap_or(2), said.next().unwrap_or(14));
    let land = maps::all().iter().find(|m| m.mode == Mode::Battle && m.land.starts.len() >= players).expect("a map as large as that").land.clone();
    let seats: Vec<Option<Seat>> = (0..players).map(|n| Some(Seat { people: People::ALL[n % People::ALL.len()], team: (n % 2) as u8, start: n as u8, bot: Some((Level::Hard, n as u8 % 5)) })).collect();
    let mut w = World::new(land, &seats, 7, Mode::Battle);
    for minute in 1..=minutes {
        let mut times: Vec<f32> = (0..60 * TICKS)
            .map(|_| {
                let from = Instant::now();
                w.step(Vec::new());
                from.elapsed().as_secs_f32() * 1000.0
            })
            .collect();
        times.sort_by(f32::total_cmp);
        let at = |k: f32| times[((times.len() - 1) as f32 * k) as usize];
        println!("minute {minute:2}: {:4} bodies, half below {:5.2} ms, 99 of 100 below {:5.2}, longest {:5.2}", w.bodies.len(), at(0.5), at(0.99), at(1.0));
        if w.over.is_some() {
            break;
        }
    }
}
