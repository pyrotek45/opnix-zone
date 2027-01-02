//! The whole of it, played: a player that only does what a player can, from a new life to the morning.

use coldstart::{client::saves::{self, Kept}, player::{Plan, Player, Sort}, sim::{Game, body::Life, ember::{HEARTH, fire}, story::{TOLD, WALKED}}};

/// Plays so many seconds of the world, or until it is over. Says how many steps it took.
fn play(g: &mut Game, p: &mut Player, seconds: f64, mut over: impl FnMut(&Game, &Player) -> bool) -> u64 {
    let mut said = 0;
    let loud = std::env::var("LOUD").is_ok();
    let from = g.steps;
    let mut took = (0.0, 0.0);
    let mut stood = g.hero.at;
    while ((g.steps - from) as f64) < seconds * 60.0 && !over(g, p) {
        let t = std::time::Instant::now();
        let i = p.plays(g);
        let u = std::time::Instant::now();
        g.step(&i);
        took.0 += (u - t).as_secs_f64();
        took.1 += u.elapsed().as_secs_f64();
        p.hears(&g.news);
        g.news.clear();
        while loud && said < p.story.len() { let (t, w) = &p.story[said]; println!("{:7.0} d{} h{:4.0} at {:5.0} {:4.0} {:5.0} L{} hp{:3.0} | {w}", (g.steps - from) as f64 / 60.0, g.day(), t % 1140.0, g.hero.at.x, g.hero.at.y, g.hero.at.z, g.hero.life.level, g.hero.life.health); said += 1 }
        // Whoever does not move for a minute is stuck in something: in what?
        if loud && (g.steps - from).is_multiple_of(3600) {
            if g.hero.at.distance(stood) < 0.3 {
                let cars: Vec<_> = g.cars.iter().filter(|c| c.at.distance(g.hero.at) < 6.0).map(|c| (c.kind, c.at, c.yaw, c.fuel)).collect();
                println!("STUCK at {:.2} seat {:?} sleeps {} down {} blocked {:?} cars {cars:?}", g.hero.at, g.hero.seat, g.sleeping, g.hero.down.is_some(), g.places.blocked(g.hero.at + glam::Vec3::Y * 0.05, 0.3, 1.7));
            }
            stood = g.hero.at;
        }
        if loud && (g.steps - from).is_multiple_of(3600) { println!("{:7.0} .. at {:.0} L{} hp{:.0} tok{} light{} patch{} kg{:.0}{} | {}", (g.steps - from) as f64 / 60.0, g.hero.at, g.hero.life.level, g.hero.life.health, g.hero.life.bag.has(coldstart::data::stuff::Stuff::Token), g.hero.life.bag.has(coldstart::data::stuff::Stuff::Light), g.hero.life.bag.has(coldstart::data::stuff::Stuff::Patch), g.hero.life.bag.kilograms(), if g.hero.laden() { " LADEN" } else { "" }, p.now()) }
    }
    if loud { println!("thought {:.0} s, stepped {:.0} s", took.0, took.1) }
    g.steps - from
}

fn number(name: &str, usual: f64) -> f64 { std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(usual) }

/// `SEED=3 HOURS=8 LOUD=1 cargo test --release -p coldstart --test whole whole_story -- --ignored --nocapture`
#[test]
#[ignore = "plays for many minutes"]
fn whole_story() {
    let seed = number("SEED", 1.0) as u64;
    let mut g = Game::new(seed, Life::new("ROWAN"));
    let mut p = Player::new(Plan::Story, seed);
    let t = std::time::Instant::now();
    let mut kept = None;
    let steps = play(&mut g, &mut p, number("HOURS", 10.0) * 3600.0, |g, _| { keeps(g, &mut kept); g.chapter == TOLD });
    println!("seed {seed}: chapter {} embers {} after {:.2} h, day {}, level {}, {} deaths, {} felled; took {:.0} s", g.chapter, g.embers, steps as f64 / 216_000.0, g.day(), g.hero.life.level, p.deaths, g.hero.life.felled, t.elapsed().as_secs_f32());
    table(seed, &p);
    assert_eq!(g.chapter, TOLD);
}

/// Every errand there was: what kind, how far out, when taken, when paid.
fn table(seed: u64, p: &Player) {
    for e in &p.ledger {
        println!("ERRAND | {:?} | {} | seed {seed} | level {} | taken {:.0} | {} | {}", Sort::of(&e.what), if e.chapter.is_some() { "story" } else { "board" }, e.level, e.taken,
            e.paid.map_or("never paid".into(), |t| format!("paid {t:.0} | {:.0} s", t - e.taken)), e.name);
    }
}

/// `SEED=2 HOURS=3 LOUD=1`: each kind of errand off the board, taken, done and paid.
#[test]
#[ignore = "plays for many minutes"]
fn every_kind_of_errand() {
    let seed = number("SEED", 1.0) as u64;
    for sort in [Sort::Fetch, Sort::Find, Sort::Climb, Sort::Slay, Sort::Nest, Sort::Deliver, Sort::Hold, Sort::Gather] {
        let (g, p) = one_errand(seed, sort, number("HOURS", 3.0) * 3600.0);
        table(seed, &p);
        assert!(p.ledger.iter().any(|e| Sort::of(&e.what) == sort && e.paid.is_some()), "{sort:?} on seed {seed}, day {}", g.day());
    }
}

/// From a new life until one errand of that kind is paid.
fn one_errand(seed: u64, sort: Sort, seconds: f64) -> (Game, Player) {
    let mut g = Game::new(seed, Life::new("ROWAN"));
    let mut p = Player::new(Plan::Errands(sort), seed);
    play(&mut g, &mut p, seconds, |_, p| p.ledger.iter().any(|e| Sort::of(&e.what) == sort && e.paid.is_some()));
    (g, p)
}

/// The short one: somebody new gets up, takes the first errand there is, does it and is paid.
#[test]
fn somebody_new_earns_their_first_thanks() {
    let (_, p) = one_errand(1, Sort::Find, 2400.0);
    table(1, &p);
    assert!(p.ledger.iter().any(|e| e.what == coldstart::sim::story::Errand::Find && e.paid.is_some()));
}

/// Metres from the end of a chapter, and from the great fire with the last of it, at which a life is written down.
const NEARLY: f32 = 45.0;

/// With `SAVES=<folder>` a life is written just before each chapter ends, and before the morning, for the
/// real program to go on from: `COLDSTART_HOME=<folder>/<chapter>`, and `COLDSTART_STANDS` as it is printed.
fn keeps(g: &Game, kept: &mut Option<u8>) {
    let Ok(dir) = std::env::var("SAVES") else { return };
    if !g.steps.is_multiple_of(30) || *kept == Some(g.chapter) || g.hero.down.is_some() { return }
    let nearly = if g.chapter == WALKED { fire(g.embers + 2 * g.carries()).1 == 0 && g.carries() > 0 && g.hero.at.distance(HEARTH) < NEARLY }
        else { g.quests.iter().any(|q| q.chapter.is_some() && q.at.distance(g.hero.at) < NEARLY) };
    if !nearly { return }
    *kept = Some(g.chapter);
    let to = std::path::Path::new(&dir).join(g.chapter.to_string());
    saves::write(&to, 0, &Kept { life: g.life_to_keep(), world: g.save() }).expect("a life can be written");
    println!("KEPT COLDSTART_HOME={} COLDSTART_STANDS={},{},{}", to.display(), g.hero.at.x, g.hero.at.y, g.hero.at.z);
}
