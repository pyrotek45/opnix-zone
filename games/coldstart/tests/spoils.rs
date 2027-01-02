//! What is hard pays: the best there is comes from what is great, and an errand beats going through cupboards.

use coldstart::{
    data::{foes::Kind, stuff::{Rare, Stuff}},
    sim::{
        Game, Input,
        bag::Item,
        body::Life,
        game::Ask,
        loot::Loot,
        pastime::Deed,
        story::{Errand, leg, on_spiral},
    },
};
use glam::Vec3;
use oz_core::rng::Rng;

fn game() -> Game {
    let mut g = Game::new(5, Life::new("TEST"));
    g.met = u128::MAX;
    g.first_fell = true;
    g
}
fn steps(g: &mut Game, many: u32) { for _ in 0..many { g.hero.life.health = g.hero.most(); g.hero.down = None; g.step(&Input::default()); g.news.clear() } }

#[test]
fn nobody_simply_finds_the_best_of_them() {
    let mut rng = Rng::new(3);
    for luck in [1.0, 4.0, 20.0] { for _ in 0..20_000 { assert!(Rare::roll(rng.unit(), luck) <= Rare::Storied) } }
    let shares = |hard: f32| { let mut r = Rng::new(9); let mut n = [0_u32; 8]; for _ in 0..40_000 { n[Rare::spoils(r.unit(), hard) as usize] += 1 } n };
    let (easy, hard) = (shares(1.0), shares(3.0));
    assert!(easy[..3].iter().all(|n| *n == 0) && easy[3] > easy[4] && easy[4] > easy[5] && easy[5] > easy[6] && easy[6] > easy[7] && easy[7] > 0, "{easy:?}");
    for n in 5..8 { assert!(hard[n] > easy[n] * 2, "{easy:?} {hard:?}") }
    for w in Rare::ALL.windows(2) { assert!(w[1] > w[0] && w[1].times() > w[0].times() && w[1].grace() >= w[0].grace() && w[1].ink() != w[0].ink()) }
}

#[test]
fn what_is_great_leaves_something_for_everybody_that_was_worth_it() {
    let mut g = game();
    let at = Vec3::new(900.0, 0.0, 900.0);
    g.move_to(at);
    let mut best = Rare::Plain;
    for n in 0..30 {
        g.drops.clear();
        let id = g.spawn(Kind::Strider, 8, at + Vec3::X * 9.0).id;
        let f = g.foes.iter().find(|f| f.id == id).unwrap().clone();
        g.leaves_for_test(&f);
        let all: Vec<Rare> = g.drops.iter().filter_map(|d| if let Loot::Item(i) = &d.what { Some(i.rare()) } else { None }).collect();
        assert!(all.iter().any(|r| *r >= Rare::Great), "{n}: {all:?}");
        best = all.into_iter().fold(best, Rare::max);
        g.foes.clear();
    }
    assert!(best >= Rare::Mythic, "{best:?}");
}

#[test]
fn a_job_can_be_done_again_and_again_and_pays_more_in_a_row() {
    let mut g = game();
    let at = g.hero.at;
    // Boards have jobs, and never run out of things to ask.
    let mut jobs = 0;
    for n in 0..8 {
        let all = g.offers(at + Vec3::X * 64.0 * n as f32);
        assert!(all.len() >= 3, "{n}: {}", all.len());
        for q in &all { assert!(!q.name.is_empty() && q.pays >= 60, "{} pays {}", q.name, q.pays) }
        jobs += all.iter().filter(|q| matches!(q.what, Errand::Job(..))).count();
    }
    assert!(jobs >= 4, "{jobs}");
    let job = (0..60).flat_map(|n| g.offers(at + Vec3::X * 64.0 * n as f32)).find(|q| matches!(q.what, Errand::Job(Deed::Fell, _))).expect("somebody has a pest");
    let Errand::Job(_, many) = job.what else { unreachable!() };
    let tokens = |g: &Game| g.hero.life.bag.has(Stuff::Token);
    let mut paid = Vec::new();
    for n in 0..3 {
        g.ask(Ask::Accept { quest: job.clone() });
        assert!(g.quests.iter().any(|q| q.what == job.what), "{n}: it is there again");
        let had = tokens(&g);
        for k in 0..many { assert!(g.quests.iter().any(|q| q.what == job.what && q.left == many - k)); g.did_deed_for_test(Deed::Fell) }
        steps(&mut g, 2);
        assert!(!g.quests.iter().any(|q| q.what == job.what));
        paid.push(tokens(&g) - had);
    }
    assert!(paid[0] >= job.pays && paid[1] > paid[0] && paid[2] > paid[1], "{paid:?}");
    // The third one came with a gun.
    let guns = g.hero.life.bag.items.iter().chain(g.hero.life.guns.iter().flatten()).filter(|i| matches!(i, Item::Gun { .. }) && i.rare() >= Rare::Great).count();
    assert!(guns >= 1, "no gun");
}

#[test]
fn the_story_winds_round_home_and_out() {
    let home = Vec3::new(32.0, 0.0, 32.0);
    let mut was = (0.0, 0.0_f32);
    for n in 0..17 {
        let d = on_spiral(n as f32) - home;
        let now = (d.length(), d.x.atan2(d.z).rem_euclid(std::f32::consts::TAU));
        if n > 0 { assert!(now.0 > was.0 + 200.0 && (0.4..0.7).contains(&(now.1 - was.1).rem_euclid(std::f32::consts::TAU)), "{n}: {was:?} {now:?}") }
        assert!((400.0..4000.0).contains(&leg(n)), "{n}: {}", leg(n));
        was = now;
    }
}

#[test]
fn every_world_has_a_place_for_each_chapter_and_each_is_farther_out() {
    let home = Vec3::new(32.0, 0.0, 32.0);
    for seed in [1, 7, 42, 1234, 99, 2024] {
        let mut g = Game::new(seed, Life::new("TEST"));
        g.quests.clear();
        let (mut was, mut before) = (0.0, home);
        let mut all = Vec::new();
        for n in 0..17 {
            g.chapter = n;
            g.begin_story();
            let at = g.quests.iter().find(|q| q.chapter == Some(n)).unwrap().at;
            let out = (at - home).length();
            all.push((out as i32, (at - home).x.atan2((at - home).z).to_degrees() as i32));
            assert!(out > was + 60.0 || n == 0, "world {seed}, chapter {n}: {all:?}");
            assert!(n == 0 || (at - before).length() > 690.0, "world {seed}, chapter {n} is next door");
            (was, before) = (out, at);
        }
        println!("{seed}: {all:?}");
        assert!(was < 9000.0, "world {seed}: {all:?}");
    }
}

#[test]
fn what_is_tracked_is_what_was_chosen() {
    let mut g = game();
    steps(&mut g, 2);
    assert!(g.followed().is_none_or(|q| q.chapter.is_some()), "the story, as long as nothing else was chosen");
    let all = g.offers(g.hero.at);
    for q in all.iter().take(2) { g.takes_on(q.clone()); steps(&mut g, 1); assert_eq!(g.followed().map(|o| (o.at, o.what)), Some((q.at, q.what)), "what is taken is tracked") }
    let first = g.quests.iter().find(|q| q.what == all[0].what).unwrap().id;
    assert!(g.tracks(first) && g.followed().unwrap().id == first && !g.tracks(99_999));
    g.ask(Ask::Drop { quest: first });
    assert!(g.followed().is_none_or(|q| q.id != first), "what is gone is not tracked any more");
    for q in &g.quests { assert!(!q.how().is_empty() && !q.line().is_empty()); if let Some((n, of)) = q.progress() { assert!(n <= of) } }
}
