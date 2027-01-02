//! Every game a loudspeaker can ask for, played from beginning to end: it can be begun, won and lost, and it pays.

use coldstart::{
    data::stuff::{Stuff, heap},
    sim::{
        Game, Input,
        body::Life,
        chunk::Station,
        fairground,
        game::Ask,
        pastime::{Pastime, Sport},
        speaker::{self, SPOKEN, WAVES, facts, looks},
        world::chunk_of,
    },
};
use glam::{IVec2, Vec3};

fn steps(g: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0).ceil() as u32 {
        g.step(&Input::default());
        g.news.clear();
        g.hero.life.health = g.hero.most();
        g.hero.down = None;
    }
}
fn goes(g: &mut Game, at: Vec3) { g.move_to(at); let y = g.places.support(at + Vec3::Y, 0.3, 2.0); g.hero.at.y = y }

/// Loudspeakers out in the world, nearest first.
fn speakers(g: &mut Game, many: usize) -> Vec<Vec3> {
    let mut all: Vec<IVec2> = (-14..=14).flat_map(|x| (-14..=14).map(move |z| IVec2::new(x, z))).filter(|c| *c != fairground::AT && *c != IVec2::ZERO).collect();
    all.sort_by_key(|c| c.length_squared());
    let mut found = Vec::new();
    for c in all { if let Some(s) = g.places.chunk(c).stations.iter().find(|s| s.0 == Station::Speaker) { found.push(s.1) } if found.len() == many { break } }
    found
}
/// A game of a kind that has just begun, at a loudspeaker that asks for it.
fn begun(what: Sport) -> Game {
    let mut g = Game::new(5, Life::new("TEST"));
    let all = speakers(&mut g, 8);
    for at in all {
        goes(&mut g, at + Vec3::new(1.4, -1.2, 1.4));
        for _ in 0..SPOKEN.len() { if g.asks(at) == what { break } g.was_played(at) }
        if g.asks(at) != what { continue }
        g.ask(Ask::Begin { what, at });
        if g.pastime.is_some() { steps(&mut g, 5.1); return g }
    }
    panic!("{what:?} is played nowhere")
}
fn of(g: &Game) -> Option<Pastime> { g.pastime.clone() }
fn tokens(g: &Game) -> u16 { g.hero.life.bag.has(Stuff::Token) }

#[test]
fn they_stand_about_and_ask_for_everything() {
    let mut g = Game::new(5, Life::new("TEST"));
    let all = speakers(&mut g, 8);
    assert_eq!(all.len(), 8, "there are hardly any");
    for at in all {
        let mut asked: Vec<Sport> = (0..8).map(|n| speaker::offer(&g.places.world, at, 0, n)).collect();
        assert_ne!(asked[0], asked[1], "after one game comes another");
        asked.sort_by_key(|s| *s as u8);
        asked.dedup();
        assert!(asked.len() >= if Game::in_sanctuary(at) { 2 } else { 5 }, "{asked:?}");
        // Only what is asked for can be begun.
        goes(&mut g, at + Vec3::new(1.4, -1.2, 1.4));
        let other = *SPOKEN.iter().find(|s| **s != g.asks(at)).unwrap();
        g.ask(Ask::Begin { what: other, at });
        assert!(g.pastime.is_none());
    }
    // Where nothing wild comes, nothing is asked for that needs it.
    for c in [IVec2::ZERO, fairground::AT] {
        let at = g.places.chunk(c).stations.iter().find(|s| s.0 == Station::Speaker).expect("one at home and at the fair").1;
        assert!(Game::in_sanctuary(at));
        for n in 0..8 { let s = speaker::offer(&g.places.world, at, 3, n); assert!(facts(s).is_some_and(|f| f.peaceful), "{s:?}") }
    }
}

#[test]
fn the_line_is_held_wave_by_wave() {
    let mut g = begun(Sport::Siege);
    let (had, mut most, mut came) = (tokens(&g), 0, 0);
    for _ in 0..400 {
        let Some(p) = of(&g) else { break };
        assert!(p.round.n >= most && p.round.n <= WAVES);
        most = p.round.n;
        goes(&mut g, p.at + Vec3::new(1.4, -1.2, 1.4));
        steps(&mut g, 1.0);
        came += g.foes.len();
        g.foes.clear();
    }
    assert!(g.pastime.is_none() && most == WAVES && came >= 15, "{most} {came}");
    assert!(tokens(&g) > had && g.hero.life.bag.items.len() + g.hero.life.guns.iter().flatten().count() > 1, "{} {had} {}", tokens(&g), g.hero.life.bag.items.len());
    // Whoever walks away loses it.
    let mut g = begun(Sport::Siege);
    let had = tokens(&g);
    let at = of(&g).unwrap().at;
    goes(&mut g, at + Vec3::X * 90.0);
    steps(&mut g, 1.0);
    assert!(g.pastime.is_none() && tokens(&g) == had);
}

#[test]
fn whoever_stands_in_the_light_is_paid() {
    let mut g = begun(Sport::Hill);
    let (had, mut spots) = (tokens(&g), Vec::new());
    while let Some(p) = of(&g) {
        if spots.last() != Some(&p.round.spot) { spots.push(p.round.spot) }
        goes(&mut g, p.round.spot);
        steps(&mut g, 0.5);
        g.foes.clear();
    }
    assert!(spots.len() >= 4 && tokens(&g) > had, "{spots:?}");
    let mut g = begun(Sport::Hill);
    let had = tokens(&g);
    while let Some(p) = of(&g) { assert!(p.entrants[0].score < 150); goes(&mut g, p.at + Vec3::X * 60.0); steps(&mut g, 1.0); g.foes.clear() }
    assert_eq!(tokens(&g), had);
}

#[test]
fn a_parcel_is_brought_in_time_or_it_goes_off() {
    let mut g = begun(Sport::Parcel);
    let (p, had) = (of(&g).unwrap(), tokens(&g));
    assert_eq!(p.round.holder, Some(0));
    let far = p.round.spot.distance(p.at);
    assert!(far > 60.0 && p.round.left > far / 5.5, "{far} m in {} s", p.round.left);
    steps(&mut g, p.round.left * 0.5);
    goes(&mut g, p.round.spot);
    steps(&mut g, 0.3);
    assert!(g.pastime.is_none() && tokens(&g) > had);
    let mut g = begun(Sport::Parcel);
    let (p, had) = (of(&g).unwrap(), tokens(&g));
    steps(&mut g, p.round.left + 0.5);
    assert!(g.pastime.is_none() && tokens(&g) == had);
}

#[test]
fn the_wanted_one_is_there_and_can_be_put_down() {
    let mut g = begun(Sport::Hunt);
    let had = tokens(&g);
    steps(&mut g, 3.0);
    let p = of(&g).expect("it goes on");
    let id = p.round.foe.expect("somebody is wanted");
    assert!(g.foes.iter().any(|f| f.id == id && f.at.distance(p.at) > 30.0 && f.name.is_some()));
    assert!(g.sport_spot().is_some());
    goes(&mut g, p.round.spot + Vec3::X * 12.0);
    g.foes.retain(|f| f.id != id);
    steps(&mut g, 0.5);
    assert!(g.pastime.is_none() && tokens(&g) > had);
}

#[test]
fn lights_are_snatched_and_pins_fall() {
    let mut g = begun(Sport::Scramble);
    let (p, had) = (of(&g).unwrap(), tokens(&g));
    for t in &p.round.things { goes(&mut g, *t); steps(&mut g, 0.15); g.foes.clear() }
    steps(&mut g, 0.3);
    assert!(g.pastime.is_none() && tokens(&g) > had);

    let mut g = begun(Sport::Pins);
    let (p, had) = (of(&g).unwrap(), tokens(&g));
    assert!(p.round.things.len() >= 10);
    // Whoever only stands beside one fells none.
    goes(&mut g, p.round.things[0]);
    steps(&mut g, 1.0);
    assert!(of(&g).unwrap().flat.count_ones() <= 1);
    // Along the street, from one to the next.
    for w in p.round.things.windows(2) { for k in 0..4 { let q = w[0].lerp(w[1], k as f32 / 4.0); goes(&mut g, q); steps(&mut g, 0.1); g.foes.clear() } }
    goes(&mut g, *p.round.things.last().unwrap());
    steps(&mut g, 0.2);
    let left = of(&g).map_or(0, |q| q.round.things.len() as u32 - q.flat.count_ones());
    assert!(left <= 4, "{left} still stand");
    while g.pastime.is_some() { goes(&mut g, p.at + Vec3::new(1.4, -1.2, 1.4)); steps(&mut g, 2.0); g.foes.clear() }
    assert!(tokens(&g) > had, "{} {had} {left}", tokens(&g));
}

#[test]
fn it_sees_whoever_moves() {
    let mut g = begun(Sport::Statues);
    let (p, had) = (of(&g).unwrap(), tokens(&g));
    let score = |g: &Game| of(g).map_or(9, |p| p.entrants[0].score);
    goes(&mut g, p.round.spot);
    steps(&mut g, 0.3);
    assert_eq!(score(&g), 1);
    // A dash while it looks.
    while { let (l, s) = looks(p.at, of(&g).unwrap().t); !(l && s > 0.7 && s < 1.0) } { steps(&mut g, 0.1) }
    goes(&mut g, p.round.spot + (p.at - p.round.spot) * 0.4);
    steps(&mut g, 0.3);
    assert_eq!(score(&g), 0, "it did not see that");
    goes(&mut g, p.round.spot);
    steps(&mut g, 0.3);
    while looks(p.at, of(&g).unwrap().t).0 { steps(&mut g, 0.1) }
    goes(&mut g, p.at + Vec3::new(1.4, -1.2, 1.4));
    steps(&mut g, 0.3);
    assert!(g.pastime.is_none() && tokens(&g) > had);
}

#[test]
fn grandmother_gets_home_and_only_rolls_with_somebody() {
    let mut g = begun(Sport::Escort);
    let had = tokens(&g);
    let at = of(&g).unwrap().round.spot;
    goes(&mut g, at + Vec3::X * 25.0);
    steps(&mut g, 0.5);
    let was = of(&g).unwrap().round.all;
    steps(&mut g, 2.0);
    assert!((of(&g).unwrap().round.all - was).abs() < 0.01, "she went alone");
    let mut seconds = 0;
    while let Some(p) = of(&g) { goes(&mut g, p.round.spot + Vec3::X * 2.5); steps(&mut g, 1.0); g.foes.clear(); seconds += 1; assert!(seconds < 200, "{:?}", p.round) }
    assert!(tokens(&g) > had && seconds > 50, "{seconds}");
}

#[test]
fn a_ticket_takes_one_from_anywhere_to_a_place() {
    let mut g = Game::new(5, Life::new("TEST"));
    goes(&mut g, Vec3::new(700.0, 0.0, 300.0));
    g.takes_tram(Vec3::new(40.0, 0.0, 40.0), None);
    assert!(g.hero.at.x > 600.0, "without a ticket");
    g.hero.life.bag.put(heap(Stuff::Ticket, 1));
    g.takes_tram(Vec3::new(40.0, 0.0, 40.0), None);
    assert!(g.hero.life.bag.has(Stuff::Ticket) == 0 && chunk_of(g.hero.at) == IVec2::ZERO && g.places.blocked(g.hero.at + Vec3::Y * 0.1, 0.3, 1.6).is_none(), "{}", g.hero.at);
}

#[test]
fn a_fuse_gets_up_whoever_is_alone_once() {
    let mut g = Game::new(5, Life::new("TEST"));
    goes(&mut g, Vec3::new(700.0, 0.0, 300.0));
    g.hero.life.bag.put(heap(Stuff::Fuse, 1));
    assert!(!g.swallow(Stuff::Fuse), "there is nobody to get up");
    g.hero.down = Some(0.3);
    for _ in 0..60 { g.step(&Input::default()); g.foes.clear() }
    assert!(g.hero.down.is_none() && g.hero.life.bag.has(Stuff::Fuse) == 0 && g.hero.at.x > 600.0);
}
