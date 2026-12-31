//! That nothing one has earned is lost on the way, or given twice.

use coldstart::{
    data::{foes::Kind, skills::Perk, stuff::{Element, Rare, Stuff, heap}, worn::CoreSeed},
    sim::{
        Game, Input,
        bag::Item,
        body::Life,
        car::Car,
        chunk::CarKind,
        foe::Side,
        game::{Ask, Blow, Mate, News, Pose, WorldSave},
        loot::Loot,
        story::{Errand, Quest},
    },
};
use glam::{IVec2, Vec2, Vec3};

const OUT: Vec3 = Vec3::new(700.0, 1.0, 480.0);

fn game(seed: u64) -> Game {
    Game::new(seed, Life::new("TEST"))
}
fn out_there(seed: u64) -> Game {
    let mut g = game(seed);
    g.first_fell = true;
    g.move_to(OUT);
    g
}
fn steps(g: &mut Game, many: u32) {
    for _ in 0..many { g.step(&Input::default()) }
}
fn embers(g: &Game) -> usize {
    usize::from(g.carries()) + g.drops.iter().filter(|d| matches!(d.what, Loot::Heap(h) if h.what == Stuff::Ember)).count()
}
fn blow(foe: u32, harm: f32, element: Element) -> Blow {
    Blow { foe, harm, shake: 0.0, element, takes: element != Element::None, push: Vec2::ZERO, head: true, at: OUT, blade: false }
}
fn great(g: &mut Game) -> u32 {
    let at = g.hero.at + Vec3::X * 9.0;
    g.spawn(Kind::Strider, 1, at).id
}

#[test]
fn a_board_asks_for_the_same_thing_once_a_day() {
    let mut g = game(5);
    let at = g.hero.at;
    let first = g.offers(at);
    let q = first.first().cloned().expect("somebody wants something");
    let listed = |g: &mut Game| g.offers(at).iter().any(|o| o.at == q.at && o.what == q.what);
    g.ask(Ask::Accept { quest: q.clone() });
    assert!(!listed(&mut g), "it is taken");
    // Thought better of, it is there again.
    let id = g.quests.last().expect("it is to be done").id;
    g.ask(Ask::Drop { quest: id });
    assert!(listed(&mut g));
    g.ask(Ask::Accept { quest: q.clone() });
    g.quests.retain(|q| q.chapter.is_some());
    assert!(!listed(&mut g), "it is done");
    let life = g.hero.life.clone();
    let mut again = Game::open(g.save(), life);
    assert!(!listed(&mut again), "and going out and coming in again does not help");
}

#[test]
fn what_the_hunted_one_had_lies_where_it_fell() {
    let mut g = out_there(7);
    let stood = OUT + Vec3::Z * 150.0;
    let quest = Quest { id: 0, what: Errand::Slay(Kind::Husk), name: "WANTED".into(), about: String::new(), at: stood, pays: 10, least: Rare::Good, left: 1, met: true, chapter: None };
    g.ask(Ask::Accept { quest });
    let id = g.quests.last().unwrap().id;
    let at = g.hero.at + Vec3::X * 12.0;
    let f = g.spawn(Kind::Husk, 1, at);
    f.quest = Some(id);
    let foe = f.id;
    g.struck(0, &blow(foe, 1.0e6, Element::None));
    steps(&mut g, 40);
    assert!(g.quests.iter().all(|q| q.id != id), "it is done");
    let things: Vec<Vec3> = g.drops.iter().filter(|d| matches!(d.what, Loot::Item(_))).map(|d| d.at).collect();
    assert!(things.iter().any(|d| d.distance(at) < 12.0) && things.iter().all(|d| d.distance(stood) > 60.0), "{things:?}");
}

#[test]
fn whoever_set_it_alight_has_felled_it() {
    for element in [Element::Fire, Element::Acid] {
        let mut g = out_there(7);
        let foe = great(&mut g);
        g.struck(0, &blow(foe, 1.0, element));
        g.foes.iter_mut().find(|f| f.id == foe).unwrap().health = 1.5;
        let had = embers(&g);
        for _ in 0..200 { g.hero.life.health = 100.0; g.step(&Input::default()) }
        assert!(!g.foes.iter().any(|f| f.id == foe && f.alive()), "{element:?}: it burned to the end");
        assert_eq!((g.hero.life.felled, embers(&g)), (1, had + 1), "{element:?}");
    }
}

#[test]
fn a_great_one_leaves_its_ember_whoever_finished_it() {
    let mut g = out_there(7);
    let had = embers(&g);
    let foe = great(&mut g);
    g.hits_foe(0, foe, 1.0e7);
    assert_eq!(embers(&g), had + 1, "a turret did");
    // Far from everybody a friend counts, and one of their own does not.
    let far = OUT + Vec3::X * 300.0;
    let foe = g.spawn(Kind::Strider, 1, far).id;
    let other = g.spawn(Kind::Husk, 1, far).id;
    g.hits_foe(other, foe, 1.0e7);
    assert_eq!(embers(&g), had + 1);
    let foe = g.spawn(Kind::Strider, 1, far).id;
    g.foes.iter_mut().find(|f| f.id == other).unwrap().side = Side::Friend;
    g.hits_foe(other, foe, 1.0e7);
    assert_eq!(embers(&g), had + 2);
}

#[test]
fn what_lies_out_there_waits_on_the_ground_and_in_the_file() {
    let mut g = out_there(7);
    // Somewhere high, where a fall to nothing would end under the hill.
    let high = (0..400).map(|n| Vec3::new(400.0 + (n % 20) as f32 * 64.0, 0.0, 400.0 + (n / 20) as f32 * 64.0)).find(|p| { g.need_land(*p); g.places.ground(p.x, p.z) > 3.0 }).expect("there is a hill");
    let top = g.places.ground(high.x, high.z);
    let had = g.drops.len();
    g.ask(Ask::Leave { at: Vec3::new(high.x, top, high.z), heaps: vec![heap(Stuff::Ember, 1)] });
    // One wakes up far away, and the land there is let go.
    g.places.made.clear();
    g.move_to(Vec3::new(32.0, 1.0, 39.0));
    for _ in 0..600 { g.step(&Input::default()); g.places.made.retain(|c, _| c.abs().max_element() < 3) }
    let life = g.hero.life.clone();
    let mut g = Game::open(g.save(), life);
    assert_eq!(g.drops.len(), had + 1, "it is still there when one comes in again");
    g.need_land(high);
    steps(&mut g, 300);
    let d = g.drops.iter().find(|d| matches!(d.what, Loot::Heap(h) if h.what == Stuff::Ember)).expect("it waits");
    let ground = g.places.ground(d.at.x, d.at.z);
    assert!(d.rests && d.at.y >= ground, "{} under {ground}", d.at.y);
}

#[test]
fn friends_and_health_come_back_as_they_were() {
    let mut g = game(5);
    let at = g.hero.at;
    g.befriend("PATCH".into(), Kind::Usher, 1, at + Vec3::X);
    let id = g.foes.iter().find(|f| f.side == Side::Friend).unwrap().id;
    g.hits_foe(0, id, 1.0e6);
    assert!(!g.foes.iter().any(|f| f.id == id && f.alive()), "down");
    g.embers = 55;
    steps(&mut g, 1);
    g.hero.life.health = g.hero.most();
    let whole = g.hero.life.health;
    let life = g.hero.life.clone();
    let mut again = Game::open(g.save(), life);
    assert!(again.foes.iter().any(|f| f.side == Side::Friend && f.alive() && f.name.as_deref() == Some("PATCH")));
    steps(&mut again, 30);
    assert!(again.hero.life.health >= whole - 0.5, "{} of {whole}", again.hero.life.health);
    // Whoever left while they were down is not a ghost.
    let mut life = again.hero.life.clone();
    life.health = 0.0;
    let mut again = Game::open(WorldSave::default(), life);
    let was = again.hero.life.health;
    assert!(was > 10.0);
    again.hero.guard = 0.0;
    again.hurt(5.0, at);
    assert!(again.hero.life.health < was);
}

#[test]
fn every_board_is_as_good_as_whoever_nailed_it_up() {
    const STRONG: f32 = 300.0;
    let mut g = game(5);
    let chunk = IVec2::ZERO;
    let gate = (0..g.places.chunk(chunk).gates.len() as u16).find(|n| g.places.shut(chunk, *n).boards == 0).expect("a door");
    let of = |g: &Game| { let s = g.places.shut(chunk, gate); (s.boards, s.health) };
    for _ in 0..3 { g.ask(Ask::Board { chunk, gate, health: STRONG }) }
    assert_eq!(of(&g), (3, STRONG));
    g.ask(Ask::Batter { chunk, gate, harm: STRONG });
    assert_eq!(of(&g), (2, STRONG));
    // Also after coming in again, and when one is taken off by hand.
    let life = g.hero.life.clone();
    let mut g = Game::open(g.save(), life);
    g.places.chunk(chunk);
    g.ask(Ask::Unboard { chunk, gate });
    assert_eq!(of(&g), (1, STRONG));
}

#[test]
fn perks_do_what_they_say() {
    // Out of a core as well as learned.
    let seed = (0..4000).map(|seed| CoreSeed { seed, rare: Rare::Storied }).find(|s| s.build().gives.contains(&Perk::Insulated)).expect("one of them keeps warm");
    let cools = |core: bool| {
        let mut g = out_there(7);
        if core { g.hero.life.core = Some(Item::Core { seed }); g.hero.dress() }
        g.hero.life.warmth = 90.0;
        steps(&mut g, 600);
        90.0 - g.hero.life.warmth
    };
    let (without, with) = (cools(false), cools(true));
    assert!(without > 0.0 && with < without * 0.7, "{with} and {without}");
    // Whoever sits beside the driver counts too.
    let drinks = |roadie: bool| {
        let mut g = out_there(7);
        let mut c = Car::new(900, CarKind::Hatch, OUT, 0.0, 1.0);
        (c.parts, c.fuel, c.used) = ([1.0; 4], 20.0, true);
        (c.seats[0], c.seats[1]) = (Some(0), Some(1));
        g.cars = vec![c];
        g.hero.seat = Some((900, 0));
        g.mates.push(Mate { id: 1, name: "WREN".into(), paint: 1, level: 1, pose: Pose { at: OUT, seat: Some((900, 1)), roadie, ..Pose::default() }, at: OUT, down: false, stories: false, back_to_back: false, since: 0.0 });
        for _ in 0..60 { g.step(&Input { gas: 1.0, ..Input::default() }) }
        20.0 - g.cars.iter().find(|c| c.id == 900).expect("it stands there").fuel
    };
    let (alone, helped) = (drinks(false), drinks(true));
    assert!(alone > 0.0 && helped < alone * 0.8, "{helped} and {alone}");
}

#[test]
fn a_bag_has_an_end_and_junk_brings_what_is_said() {
    let mut g = game(5);
    let item = Item::Core { seed: CoreSeed { seed: 3, rare: Rare::Plain } };
    g.hero.life.bag.items = vec![item; 500];
    assert!(g.hero.life.bag.is_full() && g.hero.life.is_whole(), "it is too much, but nobody loses their life over it");
    assert_eq!(g.hero.life.bag.room(Stuff::Scrap), 400 - g.hero.life.bag.has(Stuff::Scrap));
    g.hero.life.bag.items.truncate(1);
    for _ in 0..2 { g.hero.life.bag.mark_next(0) }
    g.news.clear();
    let had = g.hero.life.bag.has(Stuff::Token);
    g.sell_junk();
    let got = g.hero.life.bag.has(Stuff::Token) - had;
    assert!(got > 0 && g.news.iter().any(|n| matches!(n, News::Toast(t) if *t == format!("1 SOLD FOR {got} TOKENS"))));
}
