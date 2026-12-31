//! Bots fight thousands of rounds: battles end, are neither too short nor too long, every way to
//! win happens, no part and no dish breaks anything, and better hands beat worse ones.

use bevy::prelude::Vec2;
use oz_core::rng::Rng;
use ripcord::{
    arenas::OWNABLE,
    battle::{Battle, End, Kind, Press, Stage, Who},
    extras::{BOONS, CARRIED, STAMPS},
    folk,
    kit::{Build, Card, TALENTS},
    parts::{SLOTS, Slot, all, table},
    pilot::Mind,
    purse::STARTERS,
};

const STEP: f32 = 1.0 / 60.0;

fn plain(build: Build) -> Card {
    Card { build, level: 1, talents: [0; TALENTS], trick: 0, boons: [0; CARRIED] }
}

struct Told {
    winner: Option<u8>,
    seconds: f32,
    ends: Vec<(End, f32)>,
}

fn fight(arena: u8, cards: &[(Card, f32)], seed: u64) -> Told {
    let players = cards.iter().enumerate().map(|(i, (c, _))| (Who::Bot(i as u8), *c, i as u8)).collect();
    let mut b = Battle::new(0, arena, Kind::Open, players, seed * 7_919 + 11);
    let mut minds: Vec<Mind> = cards.iter().enumerate().map(|(i, (_, s))| Mind::new(*s, seed * 31 + i as u64)).collect();
    let mut ends = Vec::new();
    let mut t = 0.0;
    while !b.over() && t < 600.0 {
        t += STEP;
        for i in 0..b.tops.len() {
            let (hands, press) = minds[i].hands(&b, i, STEP);
            b.tops[i].hands = hands;
            if let Some(p) = press {
                b.press(i, p);
            }
        }
        let was = b.stage;
        b.step(STEP);
        if was == Stage::Fight && b.stage != Stage::Fight {
            ends.extend(b.tops.iter().filter_map(|t| t.end).map(|e| (e, b.clock)));
        }
        for t in &b.tops {
            assert!(t.pos.is_finite() && t.vel.is_finite() && t.spin.is_finite(), "{t:?}");
            assert!(!t.up() || t.pos.length() < b.arena().radius + 1.0, "{} lost its way at {} in {}", t.card.build.parts[1].part().name, t.pos, b.arena().name);
        }
    }
    Told { winner: if let Stage::Over(w) = b.stage { Some(w) } else { None }, seconds: t, ends }
}

fn starter(n: usize) -> Card {
    plain(Build::of(STARTERS[n].2))
}

#[test]
fn starters_are_even_and_battles_are_lively() {
    let (mut wins, mut seconds, mut kinds) = ([[0u32; 3]; 3], Vec::new(), [0usize; 3]);
    const GAMES: u64 = 60;
    for (a, b) in [(0, 1), (1, 2), (0, 2)] {
        for seed in 0..GAMES {
            let told = fight(0, &[(starter(a), 0.5), (starter(b), 0.5)], seed);
            let w = told.winner.expect("it ends");
            wins[a][b] += (w == 0) as u32;
            for (e, s) in told.ends {
                kinds[e as usize] += 1;
                seconds.push(s);
            }
        }
    }
    seconds.sort_by(f32::total_cmp);
    let mid = seconds[seconds.len() / 2];
    println!("wins {wins:?}\nstopped, out, burst {kinds:?}\nrounds: {:.1} {mid:.1} {:.1} s", seconds[seconds.len() / 10], seconds[seconds.len() * 9 / 10]);
    assert!((9.0..40.0).contains(&mid), "a round takes {mid} s");
    let all: usize = kinds.iter().sum();
    assert!(kinds.iter().all(|k| *k * 12 > all), "{kinds:?}");
    for (a, b) in [(0, 1), (1, 2), (0, 2)] {
        let share = wins[a][b] as f32 / GAMES as f32;
        assert!((0.2..0.8).contains(&share), "{} wins {share} of its games against {}", STARTERS[a].0, STARTERS[b].0);
    }
}

#[test]
fn better_hands_win_and_so_do_better_parts() {
    let count = |a: (Card, f32), b: (Card, f32)| (0..60).filter(|s| fight(0, &[a, b], *s).winner == Some(0)).count();
    let hands = count((starter(1), 1.0), (starter(1), 0.1));
    let good = |seed| Build { parts: folk::card_like(30, folk::HOMES[3], seed, true).build.parts, levels: [1; SLOTS], stamps: [0; SLOTS] };
    let parts = (0..6).map(|k| (0..10).filter(|s| fight(0, &[(plain(good(k)), 0.5), (starter(k as usize % 3), 0.5)], *s).winner == Some(0)).count()).sum::<usize>();
    // Skill makes up for parts.
    let both = (0..6).map(|k| (0..10).filter(|s| fight(0, &[(plain(good(k)), 0.05), (starter(k as usize % 3), 1.0)], *s).winner == Some(0)).count()).sum::<usize>();
    println!("good hands {hands}/60, good parts {parts}/60, good parts in bad hands against good hands {both}/60");
    assert!(hands >= 42 && parts >= 40 && both < parts);
}

#[test]
fn every_part_and_every_dish_works() {
    let mut rng = Rng::new(5);
    for (n, id) in all().enumerate() {
        let mut card = starter(n % 3);
        card.build.parts[id.slot() as usize] = id;
        let other = folk::card_like(1 + rng.below(36) as u8, folk::HOMES[n % 8], n as u64, false);
        let told = fight((n % OWNABLE) as u8, &[(card, 0.7), (other, 0.7)], n as u64);
        assert!(told.winner.is_some(), "{} in dish {} never ends", id.part().name, n % OWNABLE);
        assert!(told.seconds < 400.0, "{}: {} s", id.part().name, told.seconds);
    }
}

#[test]
fn wild_builds_for_four() {
    let mut rng = Rng::new(8);
    for seed in 0..40 {
        let cards: Vec<(Card, f32)> = (0..4).map(|_| (Card { build: Build { parts: Slot::ALL.map(|s| ripcord::parts::Id::new(s, rng.below(table(s).len()))), levels: [5; SLOTS], stamps: std::array::from_fn(|_| rng.below(STAMPS.len() + 1) as u8) }, level: 40, talents: [3; TALENTS], trick: rng.below(8) as u8, boons: std::array::from_fn(|_| rng.below(BOONS.len() + 1) as u8) }, 0.9)).collect();
        assert!(fight((seed % 18) as u8, &cards, seed).winner.is_some());
    }
}

#[test]
fn the_giant_falls_to_friends() {
    let mut won = 0;
    let mut times = Vec::new();
    for seed in 0..12 {
        let mut players: Vec<(Who, Card, u8)> = (0..3).map(|i| (Who::Player(i), folk::card_like(12, folk::HOMES[i as usize], seed + i as u64, false), 0)).collect();
        players.push((Who::Giant, folk::card_like(8, folk::HOMES[0], seed, true), 1));
        let mut b = Battle::new(0, ripcord::arenas::GRAND, Kind::Giant(0), players, seed + 9);
        let mut minds: Vec<Mind> = (0..4).map(|i| Mind::new(0.6, seed * 9 + i)).collect();
        let mut t = 0.0;
        while !b.over() && t < 300.0 {
            t += STEP;
            for i in 0..4 {
                let (hands, press) = minds[i].hands(&b, i, STEP);
                b.tops[i].hands = hands;
                if let Some(p) = press { b.press(i, p) }
            }
            b.step(STEP);
        }
        won += (b.stage == Stage::Over(0)) as u32;
        times.push(t as u32);
    }
    println!("giant beaten {won}/12, {times:?} s");
    assert!((2..=11).contains(&won), "{won}");
}

#[test]
fn a_guard_in_time_turns_a_dash_back_and_a_slam_breaks_it() {
    let make = || {
        let mut b = Battle::new(0, 2, Kind::Friends, vec![(Who::Player(0), starter(1), 0), (Who::Player(1), starter(1), 1)], 4);
        while b.stage == Stage::Rip {
            b.step(STEP);
        }
        (b.tops[0].pos, b.tops[1].pos) = (Vec2::new(-0.6, 0.0), Vec2::new(0.6, 0.0));
        (b.tops[0].vel, b.tops[1].vel) = (Vec2::ZERO, Vec2::ZERO);
        for t in &mut b.tops {
            (t.y, t.vy, t.plates) = (0.0, 0.0, 0);
        }
        b
    };
    let run = |b: &mut Battle, s: f32| (0..(s / STEP) as u32).for_each(|_| b.step(STEP));
    // Not ready: it hurts.
    let mut b = make();
    b.press(0, Press::Dash);
    run(&mut b, 0.4);
    assert!(b.tops[1].lock > 3.0 && b.tops[0].tally.smashes == 1, "{} {:?} {:?}", b.tops[1].lock, b.tops[0].tally, b.log);
    let open = b.tops[1].lock;
    // Guarding for long: it hurts little.
    let mut b = make();
    b.tops[1].hands.guard = true;
    run(&mut b, 0.5);
    (b.tops[0].pos, b.tops[1].pos) = (Vec2::new(-0.6, 0.0), Vec2::new(0.6, 0.0));
    b.press(0, Press::Dash);
    run(&mut b, 0.4);
    assert!(b.tops[1].lock < open * 0.5 && b.tops[1].tally.parries == 0);
    // Just in time: the other is dazed.
    let mut b = make();
    b.press(0, Press::Dash);
    b.tops[1].hands.guard = true;
    run(&mut b, 0.3);
    assert!(b.tops[1].tally.parries == 1 && b.tops[0].stun > 0.0, "{:?}", b.tops[1]);
    // And from above it is no use at all.
    let mut b = make();
    b.tops[1].hands.guard = true;
    (b.tops[0].pos, b.tops[1].pos) = (Vec2::new(-0.36, 0.0), Vec2::new(0.36, 0.0));
    run(&mut b, 0.3);
    b.press(0, Press::Slam);
    run(&mut b, 0.9);
    assert!(b.tops[0].tally.slams == 1 && b.tops[1].lock > open, "{:?}", b.tops);
}

#[test]
fn two_machines_agree() {
    let mut a = Battle::new(0, 4, Kind::Friends, vec![(Who::Player(0), starter(0), 0), (Who::Player(1), starter(2), 1)], 4);
    let bytes = bincode::serialize(&a).unwrap();
    let mut b: Battle = bincode::deserialize(&bytes).unwrap();
    b.ready();
    for n in 0..1200 {
        let steer = Vec2::from_angle(n as f32 * 0.02);
        for x in [&mut a, &mut b] {
            (x.tops[0].hands.steer, x.tops[1].hands.steer) = (steer, -steer);
            if n % 50 == 0 {
                x.press(0, Press::Dash);
            }
            x.step(STEP);
        }
    }
    assert_eq!(a.tops, b.tops);
    assert!(bytes.len() < 1_400, "{} bytes", bytes.len());
}

#[test]
fn the_first_top_can_be_beaten_alone_but_not_by_anybody() {
    use ripcord::doings::{FIRST_FLOOR, floor_foe};
    let share = |level: u8, skill: f32| {
        let mut won = 0;
        let mut long = 0.0;
        for seed in 0..16 {
            let me = folk::card_like(level, folk::HOMES[seed as usize % 8], seed * 3 + 1, true);
            let mut b = Battle::new(18, ripcord::arenas::GRAND, Kind::Deep(FIRST_FLOOR), vec![(Who::Player(0), me, 0), (Who::Giant, floor_foe(FIRST_FLOOR, seed), 1)], seed + 40);
            let mut minds = [Mind::new(skill, seed), Mind::new(0.7, seed + 99)];
            let mut t = 0.0;
            while !b.over() && t < 300.0 {
                t += STEP;
                for i in 0..2 {
                    let (hands, press) = minds[i].hands(&b, i, STEP);
                    b.tops[i].hands = hands;
                    if let Some(p) = press { b.press(i, p) }
                }
                b.step(STEP);
            }
            won += (b.stage == Stage::Over(0)) as u32;
            long += t / 16.0;
        }
        println!("level {level}, skill {skill}: {won}/16, {long:.0} s");
        won
    };
    assert!((5..=14).contains(&share(26, 0.8)));
    assert!(share(10, 0.4) <= 4);
}

#[test]
fn cups_and_the_deep_get_harder() {
    use ripcord::doings::{cup_foe, floor_foe};
    // One of level twelve gets through the first floors and not through the late ones.
    let me = |s: u64| folk::card_like(12, folk::HOMES[s as usize % 8], s + 5, false);
    let wins = |foe: &dyn Fn(u64) -> Card| (0..24).filter(|s| fight(0, &[(me(*s), 0.6), (foe(*s), 0.6)], *s).winner == Some(0)).count();
    let (early, late) = (wins(&|s| floor_foe(1, s)), wins(&|s| floor_foe(40, s)));
    let (easy, hard) = (wins(&|s| cup_foe(0, 0, s)), wins(&|s| cup_foe(8, 2, s)));
    println!("floor 1: {early}/24, floor 40: {late}/24, first cup: {easy}/24, last cup: {hard}/24");
    assert!(early > 13 && late < 8 && early > late + 6);
    assert!(easy > hard + 4 && hard < 12);
}
