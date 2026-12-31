//! That nobody gets something for nothing: the shops, the bench, the hammer, going out and coming in
//! again. And that a fight is about as hard far out as it is at home.

use coldstart::{
    data::{foes::Kind, guns::{GunKind, GunSeed, Maker}, recipes::{Made, RECIPES, Works}, skills::Skill, stuff::{Rare, Stuff, heap}, worn::PlateSeed},
    sim::{Game, Input, body::Life, chunk::{Job, Station}, deeds::heap_fetches, ember, foe::Foe, game::{Ask, GREY_SECONDS}, pit},
};
use glam::{IVec2, Vec3};
use oz_core::rng::Rng;

fn game(seed: u64) -> Game {
    Game::new(seed, Life::new("TEST"))
}

#[test]
fn nobody_gets_rich_between_two_counters() {
    // What a trader asks for one of something, in tokens.
    let asks = |s: Stuff| s.facts().worth as f32 * 1.5;
    let mut pays = Vec::new();
    for r in &RECIPES {
        let Made::Heap(h) = r.gives else { continue };
        let costs: f32 = r.takes.iter().map(|t| asks(t.what) * f32::from(t.many)).sum();
        // With the steadiest hand there is.
        let many = (f32::from(h.many) * if h.many > 1 { 1.6 } else { 1.5 }) as u16;
        let brings = f32::from(heap_fetches(h.what, many));
        if brings > costs { pays.push(format!("{}: costs {costs}, brings {brings}", r.name)) }
    }
    assert!(pays.is_empty(), "{pays:#?}");
    for s in Stuff::ALL {
        // One at a time is never more than all at once, and never more than it costs.
        assert!(100 * u32::from(heap_fetches(s, 1)) <= u32::from(heap_fetches(s, 100)) || s == Stuff::Token, "{s:?}");
        if s != Stuff::Token { assert!(f32::from(heap_fetches(s, 40)) <= asks(s) * 40.0, "{s:?}") }
    }
    assert_eq!(heap_fetches(Stuff::Ember, 3), 0);
}

#[test]
fn putting_things_up_and_down_again_costs_something() {
    for w in Works::ALL {
        let paid: u16 = w.facts().takes.iter().map(|h| h.many).sum();
        let mut g = game(3);
        for s in Stuff::ALL { g.hero.life.bag.put(heap(s, 60)); }
        let has = |g: &Game| -> u32 { w.facts().takes.iter().map(|h| u32::from(g.hero.life.bag.has(h.what))).sum() };
        let before = has(&g);
        let at = Vec3::new(120.0, 0.0, 120.0);
        g.hero.life.bag.pay(w.facts().takes);
        g.ask(Ask::Place { what: w, at, turn: 0 });
        let c = IVec2::new(1, 1);
        let id = g.places.changed[&c].placed.last().expect("it stands").id;
        g.ask(Ask::TakeDown { chunk: c, id });
        assert!(has(&g) < before, "{w:?} costs {paid} and gives all of it back");
    }
}

#[test]
fn coming_in_again_buys_no_second_lesson_and_fills_no_shelf() {
    let mut g = game(5);
    g.need_land(g.hero.at);
    g.hero.life.bag.put(heap(Stuff::Token, 9000));
    g.take_lesson(Skill::Guns);
    assert!(g.lesson().is_none());
    let trader = g.places.made[&IVec2::ZERO].people.iter().position(|p| p.job == Job::Trader).expect("a trader") as u16;
    let full = g.stock(IVec2::ZERO, trader).len();
    let first = full - 1;
    g.buy(IVec2::ZERO, trader, first);
    assert_eq!(g.stock(IVec2::ZERO, trader).len(), full - 1);
    let (save, life) = (g.save(), g.hero.life.clone());
    let trades = save.trades.clone();
    let mut again = Game::open(save, life);
    again.remember(trades);
    again.need_land(again.hero.at);
    assert!(again.lesson().is_none(), "a second lesson on the same day");
    assert_eq!(again.stock(IVec2::ZERO, trader).len(), full - 1, "the shelf is full again");
}

#[test]
fn the_great_keep_embers_and_the_fire_takes_them() {
    let mut g = game(5);
    g.move_to(Vec3::new(700.0, 1.0, 480.0));
    let at = g.hero.at + Vec3::X * 3.0;
    let f = g.spawn(Kind::Foreman, 3, at);
    let id = f.id;
    g.settle(0, Ask::Blow(coldstart::sim::game::Blow { foe: id, harm: 1.0e6, shake: 0.0, element: coldstart::data::stuff::Element::None, takes: false, push: glam::Vec2::ZERO, head: false, at, blade: false }));
    assert!(g.drops.iter().any(|d| matches!(d.what, coldstart::sim::loot::Loot::Heap(h) if h.what == Stuff::Ember)), "no ember");
    g.hero.life.bag.put(heap(Stuff::Ember, 1));
    let grey = { g.clock = 300.0; g.grey() };
    g.move_to(ember::HEARTH + Vec3::new(3.6, 0.2, 0.0));
    for _ in 0..30 { g.step(&Input::default()) }
    assert_eq!((g.carries(), g.embers, g.fire_step()), (0, 1, 1));
    g.clock = 300.0;
    assert!(g.grey() > grey, "it is no lighter");
    // Somebody who falls with one leaves it there.
    g.hero.life.bag.put(heap(Stuff::Ember, 2));
    g.move_to(Vec3::new(700.0, 1.0, 480.0));
    g.hurt(1.0e6, Vec3::ZERO);
    for _ in 0..60 * 60 { g.step(&Input::default()); if g.hero.down.is_none() { break } }
    assert_eq!(g.carries(), 0);
}

#[test]
fn the_first_ember_comes_to_whoever_goes_out() {
    let mut g = game(8);
    g.clock = 200.0;
    g.move_to(Vec3::new(150.0, 1.0, 100.0));
    g.hero.life.health = 1.0e4;
    let ember = |g: &Game| g.carries() > 0 || g.drops.iter().any(|d| matches!(d.what, coldstart::sim::loot::Loot::Heap(h) if h.what == Stuff::Ember));
    for _ in 0..60 * 8 { g.step(&Input::default()); if ember(&g) { return } }
    panic!("nothing fell");
}

#[test]
fn the_pit_goes_round_by_round_and_shuts_when_nobody_stands() {
    let mut g = game(5);
    g.move_to(pit::MIDDLE + Vec3::Y * 0.3);
    g.clock = 200.0;
    assert_eq!(g.places.made[&pit::AT].stations.iter().filter(|s| matches!(s.0, Station::Bell | Station::Slots)).count(), 2);
    g.ask(Ask::Ring);
    for round in 1..=5 {
        for _ in 0..60 * 9 { g.step(&Input::default()); g.hero.life.health = 1.0e4; if g.bout.is_some_and(|b| b.round == round && b.wait == 0.0) { break } }
        assert!(g.bout.is_some_and(|b| b.round == round && b.left > 0), "round {round}: nobody came");
        assert_eq!(g.foes.iter().any(|f| f.kind == Kind::Champion && f.alive()), round == 5);
        // Until nothing that was in them is left either.
        for _ in 0..3 {
        let foes: Vec<u32> = g.foes.iter().filter(|f| f.alive() && f.mind.pit).map(|f| f.id).collect();
        for id in foes { let at = pit::MIDDLE; g.settle(0, Ask::Blow(coldstart::sim::game::Blow { foe: id, harm: 1.0e7, shake: 0.0, element: coldstart::data::stuff::Element::None, takes: false, push: glam::Vec2::ZERO, head: false, at, blade: true })) }
        for _ in 0..12 { g.step(&Input::default()) }
        }
    }
    assert_eq!(g.best_round, 5);
    g.move_to(Vec3::new(32.0, 0.2, 48.0));
    for _ in 0..12 { g.step(&Input::default()) }
    assert!(g.bout.is_none() && g.foes.iter().all(|f| !f.mind.pit));
    g.clock = GREY_SECONDS + 20.0;
    g.ask(Ask::Ring);
    assert!(g.bout.is_none(), "not at curfew");
}

#[test]
fn keeping_at_it_runs_hot_and_standing_back_cools() {
    let mut g = game(5);
    g.move_to(Vec3::new(700.0, 1.0, 480.0));
    g.foes.clear();
    for _ in 0..4 {
        let at = g.hero.at + Vec3::X * 2.0;
        let id = g.spawn(Kind::Husk, 1, at).id;
        g.settle(0, Ask::Blow(coldstart::sim::game::Blow { foe: id, harm: 1.0e6, shake: 0.0, element: coldstart::data::stuff::Element::None, takes: false, push: glam::Vec2::ZERO, head: false, at, blade: true }));
    }
    assert!(g.hero.hot > 0.0, "{}", g.hero.heat);
    for _ in 0..60 * 25 { g.foes.clear(); g.step(&Input::default()) }
    assert!(g.hero.hot == 0.0 && g.hero.heat == 0.0, "{} {}", g.hero.hot, g.hero.heat);
}

/// Blows a husk takes from a good gun of its own level, and how many of its blows somebody of that level
/// takes: neither may run away with the level.
#[test]
fn a_fight_is_a_fight_at_every_level() {
    let mut rng = Rng::new(4);
    let mut table = Vec::new();
    for level in [1_u8, 5, 10, 20, 30, 45, 60] {
        // Of one kind, by every maker, a middling one.
        let mut harm: Vec<f32> = (0..60).map(|n| { let s = GunSeed { seed: n * 31 + 7, maker: Maker::ALL[n as usize % Maker::ALL.len()], kind: GunKind::Rifle, rare: Rare::Good, level, worked: coldstart::data::fits::Worked::NOT }.build().stats; s.damage * s.pellets as f32 }).collect();
        harm.sort_by(f32::total_cmp);
        let shots = Foe::new(1, Kind::Husk, level, Vec3::ZERO).most / harm[harm.len() / 2];
        let mut life = Life::new("TEST");
        life.level = level;
        let mut g = Game::new(1, life);
        let plate = PlateSeed { rare: Rare::Good, level, ..PlateSeed::roll(&mut rng, level, 1.0) };
        g.hero.life.plate = Some(coldstart::sim::bag::Item::Plate { seed: plate, wear: 0.0 });
        g.hero.dress();
        let blow = Kind::Husk.facts().attacks[0].harm * Foe::strength(level);
        let takes = (g.hero.most() + g.hero.guard_most()) / blow;
        table.push((level, shots, takes));
    }
    println!("LEVEL, SHOTS TO FELL A HUSK, BLOWS OF ONE THAT ARE SURVIVED: {table:.1?}");
    for (level, shots, takes) in table {
        assert!((1.5..12.0).contains(&shots), "level {level}: {shots:.1} shots");
        assert!((3.0..22.0).contains(&takes), "level {level}: {takes:.1} blows");
    }
}
