//! What is played together, from beginning to end, and that nobody gets rich by it.

use coldstart::{
    data::stuff::{Stuff, heap},
    sim::{
        Game, Input,
        body::{Life, look},
        chunk::Station,
        deeds::Thing,
        fairground,
        game::{Ask, DANCES, FIVES, News},
        pastime::{self, Sport, VAULT},
        world::chunk_of,
    },
};
use glam::{IVec2, Vec3};

fn game(seed: u64) -> Game {
    let mut g = Game::new(seed, Life::new("TEST"));
    g.hero.life.tune = 99_999.0;
    g
}
fn runs(g: &mut Game, seconds: f32) -> Vec<News> {
    let mut all = Vec::new();
    for _ in 0..(seconds * 60.0) as u32 { g.step(&Input::default()); all.append(&mut g.news); }
    all
}
/// The first of its kind in the chunks round home.
fn finds(g: &mut Game, what: Station, reach: i32) -> Option<Vec3> {
    let mut all: Vec<IVec2> = (-reach..=reach).flat_map(|x| (-reach..=reach).map(move |z| IVec2::new(x, z))).collect();
    all.sort_by_key(|c| c.length_squared());
    all.into_iter().filter(|c| *c != fairground::AT).find_map(|c| g.places.chunk(c).stations.iter().find(|s| s.0 == what).map(|s| s.1))
}
fn stands_by(g: &mut Game, at: Vec3) {
    // On whichever side there is room.
    let free = (0..16).map(|n| at + Vec3::new((n as f32 * 0.4).sin(), 0.0, (n as f32 * 0.4).cos()) * 1.4).map(|p| Vec3::new(p.x, g.places.support(p, 0.3, 1.5), p.z)).find(|p| g.places.blocked(*p + Vec3::Y * 0.35, 0.3, 1.2).is_none()).expect("room to stand");
    g.move_to(free);
}

#[test]
fn everything_at_the_fair_can_be_reached_and_begun() {
    let mut g = game(5);
    let all = g.places.chunk(fairground::AT).stations.clone();
    for what in [Station::Race, Station::Range, Station::Magnet, Station::Dice, Station::Ride, Station::Firework] {
        let (_, at) = *all.iter().find(|s| s.0 == what).unwrap_or_else(|| panic!("no {what:?}"));
        stands_by(&mut g, at);
        let eye = g.hero.eye();
        let to = at - eye;
        let i = Input { yaw: (-to.x).atan2(-to.z), pitch: to.y.atan2(to.x.hypot(to.z)), ..Input::default() };
        g.step(&i);
        assert!(g.prompt().is_some_and(|p| matches!(p.what, Thing::Station(s, _) if s == what)), "{what:?} is not offered: {:?}", g.prompt());
    }
}

#[test]
fn they_are_out_in_the_world_too() {
    let mut g = game(7);
    for (what, reach) in [(Station::Race, 12), (Station::Magnet, 12), (Station::Mast, 40), (Station::Wheel, 40), (Station::Range, 40)] {
        assert!(finds(&mut g, what, reach).is_some(), "no {what:?} within {reach} blocks");
    }
}

#[test]
fn a_race_pays_once_a_day() {
    let mut g = game(5);
    let post = g.places.chunk(fairground::AT).stations.iter().find(|s| s.0 == Station::Race).expect("a post").1;
    let mut paid = Vec::new();
    for _ in 0..2 {
        stands_by(&mut g, post);
        g.ask(Ask::Begin { what: Sport::Race, at: post });
        runs(&mut g, 4.0);
        assert!(g.rings.len() >= 4 && pastime::length(chunk_of(post), &g.rings) > 200.0);
        while let Some(r) = g.next_ring() {
            let y = g.places.ground(r.x, r.z);
            g.move_to(Vec3::new(r.x, y, r.z));
            runs(&mut g, 0.3);
            g.foes.clear();
        }
        let had = g.hero.life.bag.has(Stuff::Token);
        runs(&mut g, 0.5);
        assert!(g.pastime.is_none(), "it does not end");
        let _ = had;
        paid.push(g.hero.life.bag.has(Stuff::Token));
    }
    let start = Game::new(5, Life::new("TEST")).hero.life.bag.has(Stuff::Token);
    assert!(paid[0] > start, "gold pays nothing");
    assert!(paid[1] <= paid[0], "the same gold twice: {paid:?}");
}

#[test]
fn the_range_counts_what_is_hit() {
    let mut g = game(5);
    let at = g.places.chunk(fairground::AT).stations.iter().find(|s| s.0 == Station::Range).expect("a range").1;
    stands_by(&mut g, at);
    g.ask(Ask::Begin { what: Sport::Range, at });
    runs(&mut g, 3.2);
    let (mut good, mut bad) = (0, 0);
    while let Some(p) = g.pastime.clone() {
        for n in 0..pastime::TARGETS {
            if let Some((_, _, friend)) = pastime::target(p.at, n, p.t) && !friend && p.flat & 1 << n == 0 { g.ask(Ask::Target { n }); }
        }
        for n in runs(&mut g, 0.2) { if let News::Target { friend, .. } = n { if friend { bad += 1 } else { good += 1 } } }
    }
    assert!(good >= 15 && bad == 0, "{good} {bad}");
}

#[test]
fn a_shot_finds_a_target() {
    let mut g = game(5);
    let at = g.places.chunk(fairground::AT).stations.iter().find(|s| s.0 == Station::Range).expect("a range").1;
    stands_by(&mut g, at);
    // What is in the gun and what is in the bag.
    let rounds = |g: &Game| [Stuff::Light, Stuff::Heavy, Stuff::Shell].iter().map(|s| g.hero.life.bag.has(*s)).sum::<u16>() + g.hero.loaded();
    let had = rounds(&g);
    g.hero.life.hand = coldstart::sim::body::Hand::Gun(0);
    g.ask(Ask::Begin { what: Sport::Range, at });
    let mut hits = 0;
    for step in 0..60 * 40 {
        let Some(p) = g.pastime.clone() else { break };
        let mut i = Input { aim: true, ..Input::default() };
        if let Some((to, ..)) = (0..pastime::TARGETS).filter(|n| p.flat & 1 << n == 0).filter_map(|n| pastime::target(p.at, n, p.t)).find(|t| !t.2 && t.1 > 0.9) {
            let d = to - g.hero.eye();
            (i.yaw, i.pitch) = ((-d.x).atan2(-d.z), d.y.atan2(d.x.hypot(d.z)));
            assert!(look(i.yaw, i.pitch).dot(d.normalize()) > 0.999);
            i.fire = step % 12 == 0;
            i.fire_held = i.fire;
        }
        g.step(&i);
        hits += g.news.drain(..).filter(|n| matches!(n, News::Target { .. })).count();
    }
    assert!(hits >= 5, "{hits}");
    assert_eq!(had, rounds(&g), "the house pays for the rounds");
}

#[test]
fn a_mast_that_is_held_shows_the_land() {
    let mut g = game(7);
    let at = finds(&mut g, Station::Mast, 40).expect("a mast");
    stands_by(&mut g, at);
    g.ask(Ask::Begin { what: Sport::Mast, at });
    let (known, mut came) = (g.known.len(), 0);
    for _ in 0..200 {
        runs(&mut g, 1.0);
        came += g.foes.len();
        g.foes.clear();
        g.hero.down = None;
        g.hero.life.health = 100.0;
        if g.pastime.is_none() { break }
    }
    assert!(g.pastime.is_none() && came > 4, "{came}");
    assert!(g.opened(chunk_of(at), pastime::MAST));
    assert!(g.known.len() > known + 3, "{} {known}", g.known.len());
    // Once is enough.
    g.ask(Ask::Begin { what: Sport::Mast, at });
    assert!(g.pastime.is_none());
}

#[test]
fn a_vault_can_be_opened_alone_by_who_is_quick() {
    let mut g = game(7);
    let at = finds(&mut g, Station::Wheel, 40).expect("a vault");
    let c = chunk_of(at);
    let wheels: Vec<Vec3> = g.places.chunk(c).stations.iter().filter(|s| s.0 == Station::Wheel).map(|s| s.1).collect();
    assert_eq!(wheels.len(), 2);
    g.ask(Ask::Wheel { at: wheels[0] });
    g.ask(Ask::Wheel { at: wheels[0] });
    assert!(!g.opened(c, VAULT), "one wheel is not two");
    runs(&mut g, pastime::WHEEL_ALONE + 0.5);
    g.ask(Ask::Wheel { at: wheels[1] });
    assert!(!g.opened(c, VAULT), "too late");
    g.ask(Ask::Wheel { at: wheels[0] });
    assert!(g.opened(c, VAULT));
    let lies = g.drops.len();
    assert!(lies > 2, "{lies}");
    g.ask(Ask::Wheel { at: wheels[0] });
    g.ask(Ask::Wheel { at: wheels[1] });
    assert_eq!(g.drops.len(), lies, "it is open, and empty");
}

#[test]
fn the_water_and_the_ground_are_not_a_mint() {
    let mut g = game(5);
    let at = g.places.chunk(fairground::AT).stations.iter().find(|s| s.0 == Station::Magnet).expect("water").1;
    for _ in 0..50 { g.ask(Ask::Fish { at, well: 1.0 }); }
    assert_eq!(g.casts_left(at), 0);
    assert!(g.drops.len() + g.foes.len() + g.hoards.len() <= 6);
    // What is buried is there once.
    let spot = g.hero.at + Vec3::new(3.0, 0.0, 0.0);
    g.hoards = vec![spot];
    let before = g.drops.len();
    g.ask(Ask::Dig { at: spot });
    assert!(g.hoards.is_empty() && g.drops.len() > before);
    let after = g.drops.len();
    g.ask(Ask::Dig { at: spot });
    assert_eq!(g.drops.len(), after);
}

#[test]
fn dice_neither_make_nor_eat_tokens() {
    let mut g = game(5);
    let at = g.places.chunk(fairground::AT).stations.iter().find(|s| s.0 == Station::Dice).expect("a table").1;
    g.hero.life.bag.put(heap(Stuff::Token, 400));
    let (mut had, mut won, rounds) = (g.hero.life.bag.has(Stuff::Token), 0, 60);
    let first = had;
    for _ in 0..rounds {
        stands_by(&mut g, at);
        g.hero.life.bag.pay(&[heap(Stuff::Token, pastime::STAKE)]);
        g.ask(Ask::Dice { at });
        assert!(g.pot.is_some());
        runs(&mut g, 14.0);
        assert!(g.pot.is_none(), "they never fall");
        let now = g.hero.life.bag.has(Stuff::Token);
        won += usize::from(now > had);
        had = now;
        g.foes.clear();
    }
    assert!((15..=45).contains(&won), "{won} of {rounds}");
    assert!(had <= first + pastime::STAKE * 26, "{first} {had}");
}

#[test]
fn one_can_ride_and_get_off_again() {
    let mut g = game(5);
    let at = g.places.chunk(fairground::AT).stations.iter().find(|s| s.0 == Station::Ride).expect("a wheel").1;
    stands_by(&mut g, at);
    let back = g.hero.at;
    let to = at - g.hero.eye();
    g.step(&Input { yaw: (-to.x).atan2(-to.z), pitch: to.y.atan2(to.x.hypot(to.z)), tap: true, ..Input::default() });
    let mut top = g.hero.at.y;
    for _ in 0..60 { runs(&mut g, 1.0); top = top.max(g.hero.at.y); }
    assert!(g.hero.rides.is_some() && top > back.y + 12.0, "{top} {back} {:?} {:?} {:?}", g.hero.rides, g.hero.at, g.hero.down);
    // Only from down here.
    for _ in 0..90 { g.step(&Input { jump: true, ..Input::default() }); runs(&mut g, 0.5); if g.hero.rides.is_none() { break } }
    runs(&mut g, 1.0);
    assert!(g.hero.rides.is_none() && g.hero.at.y < back.y + 2.0 && g.hero.life.health > 99.0, "{:?}", g.hero.at);
}

#[test]
fn the_ball_goes_in_and_comes_back() {
    let mut g = game(5);
    g.need_land(coldstart::sim::ball::MIDDLE);
    g.move_to(coldstart::sim::ball::MIDDLE + Vec3::new(3.0, 0.5, 5.0));
    g.step(&Input::default());
    let mut goals = 0;
    for n in 0..6 {
        g.ask(Ask::Kick { vel: Vec3::new(if n % 2 == 0 { 17.0 } else { -17.0 }, 2.0, 0.0) });
        goals += runs(&mut g, 5.0).iter().filter(|n| matches!(n, News::Goal { .. })).count();
        assert!(g.ball.at.is_finite());
    }
    assert!(goals >= 4, "{goals} {:?}", g.ball);
}

#[test]
fn a_whole_list_makes_a_row_of_days() {
    let mut g = game(5);
    // That home was found counts as well.
    runs(&mut g, 1.0);
    for (what, many) in pastime::wants(5, 0) { for _ in 0..many { g.did_deed_for_test(what) } }
    assert_eq!(g.today.streak, 1);
    assert!(g.todays().iter().all(|d| d.2 == d.1));
    g.clock += coldstart::sim::game::DAY_SECONDS;
    runs(&mut g, 1.2);
    assert_eq!((g.today.streak, g.today.day), (1, 2));
    g.clock += coldstart::sim::game::DAY_SECONDS;
    runs(&mut g, 1.2);
    assert_eq!(g.today.streak, 0, "a day was missed");
}

#[test]
fn gestures_end_when_one_moves() {
    let mut g = game(5);
    g.emote(DANCES);
    runs(&mut g, 5.0);
    assert!(g.hero.emote.is_some());
    g.step(&Input { go: glam::Vec2::Y, ..Input::default() });
    assert!(g.hero.emote.is_none());
    g.emote(FIVES);
    runs(&mut g, 4.5);
    assert!(g.hero.emote.is_none(), "nobody holds a hand up for ever");
}
#[test]
#[ignore = "prints where they are, for pictures"]
fn where_they_are() {
    for what in [Station::Race, Station::Magnet, Station::Mast, Station::Wheel, Station::Range] { let mut g = game(1); println!("{what:?} {:?}", finds(&mut g, what, 40)); }
}
#[test]
#[ignore = "a list of the land round home, for whoever looks for a place to film"]
fn what_lies_where() {
    let g = game(1);
    let mut seen = std::collections::HashMap::new();
    let mut all: Vec<IVec2> = (-40..=40).flat_map(|x| (-40..=40).map(move |z| IVec2::new(x, z))).collect();
    all.sort_by_key(|c| c.length_squared());
    for c in all {
        let l = format!("{:?}", g.places.world.land(c));
        let near = coldstart::sim::make::hearsay(&g.places.world, c).map(|h| h.0);
        let n = seen.entry(l.clone()).or_insert(0);
        if *n < 4 { *n += 1; println!("LAND {l} {c}") }
        if let Some(h) = near { let n = seen.entry(h.clone()).or_insert(0); if *n < 2 { *n += 1; println!("PLACE {h} {c} {l}") } }
    }
}
