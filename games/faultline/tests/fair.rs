//! The battle comes out the same everywhere, can be sent whole, and is fair.

use faultline::{
    data::{Kind, People},
    maps,
    mind::Level,
    odds,
    proving::{self, Trial, battle, bought, fighters},
    rules::Mode,
    world::{Seat, World},
};

/// What each side of a trial brings, in ore.
const WORTH: f32 = 1500.0;
/// From here on a fight counts as won.
const WON: f32 = 0.2;

fn begun(seed: u64) -> World {
    let seat = |people, n: u8| Some(Seat { people, team: n, start: n, bot: Some((Level::Hard, n)) });
    World::new(maps::all()[0].land.clone(), &[seat(People::Bloom, 0), seat(People::Lattice, 1)], seed, Mode::Battle)
}

#[test]
fn it_comes_out_the_same_twice_and_goes_on_when_sent() {
    let (mut one, mut two) = (begun(5), begun(5));
    for tick in 0..20 * 240 {
        one.step(Vec::new());
        two.step(Vec::new());
        assert_eq!(one.sum(), two.sum(), "tick {tick}");
        if tick == 20 * 130 {
            // From here on `two` is what a machine has that joined late.
            let whole = bincode::serialize(&two).unwrap();
            let land = two.land.clone();
            two = bincode::deserialize(&whole).unwrap();
            two.revive(land);
        }
    }
    assert!(one.mine(0).count() > 20 && one.mine(1).count() > 20);
}

#[test]
fn everyone_is_good_for_something_and_nobody_for_everything() {
    for a in fighters() {
        let (mut wins, mut loses) = (0, 0);
        for b in fighters().into_iter().filter(|b| *b != a) {
            let s: f32 = [3, 11].map(|seed| battle(&[(a, bought(a, WORTH))], &[(b, bought(b, WORTH))], Trial { seed, ..Default::default() }).score()).iter().sum::<f32>() / 2.0;
            wins += (s > WON) as u32;
            loses += (s < -WON) as u32;
        }
        // (A shade fights here where all can see it, which is not what it is for.)
        assert!(wins >= if a == Kind::Shade { 1 } else { 2 }, "{} wins against {wins}", a.def().name);
        assert!(loses >= 4, "{} loses against {loses} only", a.def().name);
    }
}

#[test]
fn every_people_has_an_answer_to_everything() {
    for a in fighters() {
        for p in People::ALL {
            let best = fighters().into_iter().filter(|b| b.def().people == p && *b != a).map(|b| odds::odds(b, a)).fold(0.0, f32::max);
            assert!(best > 1.1, "{} has nothing for {}: {best}", p.name(), a.def().name);
        }
    }
}

#[test]
fn bots_play_a_game_to_its_end() {
    let (won, seconds, w) = proving::game(maps::all()[1].land.clone(), &[(People::Anvil, Level::Brutal, 1), (People::Bloom, Level::Easy, 0)], false, 3, 25);
    assert_eq!(won, 0, "after {seconds} seconds: {} against {}", w.army(0), w.army(1));
}
