//! What comes one's way with rules of its own: it begins, it can be played, and it ends by itself. And
//! nobody walks for long without anything.

use coldstart::{
    data::{encounters::{Meeting, Where}, stuff::{Stuff, heap}},
    sim::{Game, Input, bag::Item, body::{Life, TALL, WIDE}, encounters::Act, game::{Ask, DAY_SECONDS, WorldSave}, pace::{Came, flavour}, world::chunk_of},
};
use glam::{IVec2, Vec2, Vec3};
use std::collections::HashSet;

const STEP: f32 = 1.0 / 60.0;
const OPEN: Vec3 = Vec3::new(260.0, 0.0, -130.0);

fn out_there(seed: u64, clock: f64, at: Vec3) -> Game {
    let mut g = Game::open(WorldSave { seed, clock, chapter: 99, ..WorldSave::default() }, Life::new("ONE"));
    g.need_land(at);
    g.hero.at = Vec3::new(at.x, g.places.ground(at.x, at.z) + 0.1, at.z);
    g
}
/// Nothing else happens, and nobody dies of it.
fn alone(g: &mut Game) {
    g.hero.life.health = g.hero.most();
    g.hero.life.charge = 100.0;
    g.hero.life.warmth = 100.0;
    g.hero.down = None;
    g.worth_telling(g.hero.at);
    g.news.clear();
}

#[test]
fn each_ends_when_nobody_minds_it() {
    let mut g = out_there(5, 200.0, OPEN);
    let begun: Vec<u32> = Meeting::ALL.into_iter().enumerate().map(|(n, m)| {
        let a = n as f32 * 0.8;
        let at = g.hero.at + Vec3::new(a.cos(), 0.0, a.sin()) * (34.0 + n as f32 * 0.4);
        g.begin_encounter(m, at, Some((Vec2::new(at.x + 40.0, at.z), None)))
    }).collect();
    let home = g.hero.at;
    for _ in 0..60 * 460 {
        g.step(&Input::default());
        g.hero.at = home;
        alone(&mut g);
        g.foes.retain(|f| !f.wild());
    }
    let left: Vec<&str> = g.encounters.iter().filter(|e| begun.contains(&e.id)).map(|e| e.facts().name).collect();
    assert!(left.is_empty(), "{left:?}");
}

/// Uses what can be used of it, one after the other, beginning at the so-many-th, and shoots at what flies.
fn plays(what: Meeting, fate: u8, begins: usize) -> bool {
    let mut g = out_there(5 + u64::from(fate), 200.0, OPEN);
    g.hero.life.bag.put(heap(Stuff::Token, 500));
    g.hero.life.bag.put(heap(Stuff::Patch, 9));
    let at = g.hero.at + Vec3::new(9.0, 0.0, 0.0);
    let id = g.begin_encounter(what, at, Some((Vec2::new(at.x + 60.0, at.z), Some(fate))));
    let mut turn = begins;
    for n in 0..60 * 200_u32 {
        let Some(e) = g.encounters.iter().find(|e| e.id == id).cloned() else { return true };
        if e.act == Act::Over { return true }
        assert!(e.at.is_finite() && e.spots.iter().all(|s| s.is_finite()), "{what:?}");
        let all = g.handles(&e);
        // Beside it, and where it is used if it can be.
        let to = if what == Meeting::TwoPlates { e.spots[(n / 100) as usize % 2] } else if all.is_empty() { e.at } else { all[turn % all.len()].at };
        let beside = Vec3::new(to.x + 1.0, g.places.support(to + Vec3::Y * 0.4, 0.3, 2.0), to.z);
        if what != Meeting::BehindYou && e.act != Act::Ends { g.hero.at = beside; g.hero.vel = Vec3::ZERO }
        if n % 45 == 44 {
            if let Some(h) = all.get(turn % all.len().max(1)) { g.ask(Ask::Meet { id, n: h.n, paid: h.asks }); turn += 1 }
            let eye = g.hero.eye();
            let up = match what { Meeting::BalloonMan => 2.9, Meeting::AirMail => -0.9, _ => 1.0 };
            if matches!(what, Meeting::BalloonMan | Meeting::AirMail) || what == Meeting::TenPaces && e.act == Act::Turns { let gun = g.hero.life.guns.iter().flatten().find_map(|i| if let Item::Gun { seed, .. } = i { Some(*seed) } else { None }).expect("somebody has one"); g.ask(Ask::Fired { from: eye, to: e.at + Vec3::Y * up, gun }) }
        }
        g.step(&Input::default());
        alone(&mut g);
        g.foes.retain(|f| !f.wild() || f.name.is_some());
        for f in g.foes.iter_mut().filter(|f| f.wild()) { f.health = f.most * 0.2 }
    }
    false
}

#[test]
fn each_can_be_played_to_every_end() {
    let mut stuck = Vec::new();
    for m in Meeting::ALL {
        for fate in 0..m.facts().fates { for begins in 0..2 { if !plays(m, fate, begins) { stuck.push((m, fate, begins)) } } }
    }
    assert!(stuck.is_empty(), "{stuck:?}");
}

#[test]
fn a_debt_is_asked_for_two_days_later_and_kept_with_the_world() {
    let mut g = out_there(5, 200.0, OPEN);
    let id = g.begin_encounter(Meeting::Lender, g.hero.at + Vec3::X * 2.0, None);
    g.ask(Ask::Meet { id, n: 1, paid: None });
    assert_eq!(g.owed.len(), 1);
    let bytes = bincode::serialize(&g.save()).expect("written");
    let mut save: WorldSave = bincode::deserialize(&bytes).expect("read");
    save.clock += DAY_SECONDS * 2.0;
    let mut g = Game::open(save, Life::new("ONE"));
    g.need_land(OPEN);
    g.hero.at = Vec3::new(OPEN.x, g.places.ground(OPEN.x, OPEN.z) + 0.1, OPEN.z);
    g.hero.life.bag.put(heap(Stuff::Token, 400));
    let had = g.hero.life.bag.has(Stuff::Token);
    let mut paid = false;
    for n in 0..60 * 240 {
        let yaw = (n / 600) as f32;
        g.step(&Input { go: Vec2::Y, yaw, ..Input::default() });
        g.hero.life.health = g.hero.most();
        g.foes.retain(|f| !f.wild());
        let Some(e) = g.encounters.iter().find(|e| e.what == Meeting::CallsAgain && e.act == Act::Turns).cloned() else { continue };
        let h = g.handles(&e).remove(0);
        let want = h.asks.expect("he wants tokens");
        assert!(g.hero.life.bag.pay(&[want]));
        g.ask(Ask::Meet { id: e.id, n: h.n, paid: h.asks });
        paid = true;
        assert_eq!(g.hero.life.bag.has(Stuff::Token), had - want.many);
        break;
    }
    assert!(paid && g.owed.is_empty());
}

#[test]
fn what_was_given_for_nothing_comes_back() {
    let mut g = out_there(5, 200.0, OPEN);
    let had = g.hero.life.bag.has(Stuff::Token);
    g.ask(Ask::Meet { id: 4242, n: 0, paid: Some(heap(Stuff::Token, 20)) });
    assert_eq!(g.hero.life.bag.has(Stuff::Token), had + 20);
}

/// Walks and walks. The longest anybody went without anything, what came, how many large places lay on the
/// way (nothing else comes while one is there), and what came in plain sight.
fn walks(seed: u64, clock: f64, minutes: f32) -> (f32, Vec<Came>, usize, Vec<String>) {
    /// Metres from the middle of its room at which one is at a place.
    const AT_IT: f32 = 6.0;
    /// Ticks between two looks at how far it got, metres that are nowhere, and metres it is taken on.
    const LOOKS_BACK: u32 = 1500;
    const GOT_NOWHERE: f32 = 25.0;
    const FURTHER_ON: f32 = 50.0;
    let mut places: HashSet<(IVec2, usize)> = HashSet::new();
    let mut g = out_there(seed, clock, OPEN + Vec3::new(seed as f32 * 90.0, 0.0, 0.0));
    let (mut longest, mut came, mut bad): (f32, Vec<Came>, Vec<String>) = (0.0, Vec::new(), Vec::new());
    let mut known: HashSet<u32> = HashSet::new();
    let (mut yaw, mut was, mut lately) = (0.4_f32, g.hero.at, g.hero.at);
    for n in 0..(minutes * 60.0 / STEP) as u32 {
        g.hero.life.health = g.hero.most();
        (g.hero.life.charge, g.hero.life.warmth, g.hero.down) = (100.0, 100.0, None);
        if n % 20 == 0 { let c = chunk_of(g.hero.at); for x in -2..=2 { for z in -2..=2 { g.places.chunk(c + IVec2::new(x, z)); } } }
        // Round what is in the way.
        if n % 60 == 59 { if g.hero.at.distance(was) < 2.0 { yaw += 1.9 } was = g.hero.at }
        if n % LOOKS_BACK == 0 {
            yaw += 0.5;
            // In a garden with a fence it would go round and round. A player finds the gate: on it goes from further on.
            if n > 0 && g.hero.at.distance(lately) < GOT_NOWHERE {
                let on = g.hero.at + Vec3::new(-yaw.sin(), 0.0, -yaw.cos()) * FURTHER_ON;
                g.need_land(on);
                let y = g.places.ground(on.x, on.z);
                g.hero.at = g.places.free_near(Vec3::new(on.x, y + 0.1, on.z), WIDE, TALL, 20.0).unwrap_or(g.hero.at);
            }
            lately = g.hero.at;
        }
        let before = g.pace.came.back().copied();
        let many = g.encounters.len() + g.events.len();
        g.step(&Input { go: Vec2::Y, yaw, ..Input::default() });
        g.news.clear();
        for e in &g.encounters {
            if !known.insert(e.id) || matches!(e.what.facts().place, Where::Here | Where::Over) { continue }
            if e.age < STEP * 3.0 && g.witnessed(e.at) && e.at.distance(g.hero.at) < g.sight() - 3.0 { bad.push(format!("{} at {:.0} m", e.facts().name, e.at.distance(g.hero.at))) }
        }
        if g.pace.came.back().copied() != before || g.encounters.len() + g.events.len() > many && g.pace.came.back().is_some() && came.is_empty() { came.extend(g.pace.came.back()) }
        longest = longest.max(g.quiet_for(0));
        if n % 30 == 0 {
            let c = chunk_of(g.hero.at);
            for (n, f) in g.places.chunk(c).finds.iter().enumerate() { if f.what.large() && Vec2::new(f.at.x - g.hero.at.x, f.at.z - g.hero.at.z).length() < f.room + AT_IT { places.insert((c, n)); } }
        }
        // Fights would make it easy.
        if n % 30 == 0 { g.foes.retain(|f| !f.wild()) }
    }
    (longest, came, places.len(), bad)
}

#[test]
fn nobody_walks_long_without_anything() {
    const LONGEST: f32 = 90.0;
    const MINUTES: f32 = 12.0;
    for (seed, clock) in [(3, 60.0), (8, 400.0), (21, 800.0), (34, 100.0)] {
        let (longest, came, places, bad) = walks(seed, clock, MINUTES);
        println!("world {seed}: at most {longest:.0} s of quiet, {} things and {places} places: {came:?}", came.len());
        assert!(longest <= LONGEST, "world {seed}: {longest} s without anything");
        assert!((came.len() + places) as f32 >= MINUTES * 0.5, "world {seed}: only {} and {places} places", came.len());
        assert!(bad.is_empty(), "world {seed}: {bad:?}");
        let of = |c: &Came| match c { Came::Happening(n) => flavour(*n), Came::Meeting(m) => m.facts().flavour };
        for two in came.windows(2) { assert!(two[0] != two[1] && of(&two[0]) != of(&two[1]) || matches!(two[1], Came::Meeting(Meeting::CallsAgain | Meeting::Rival)), "world {seed}: {two:?}") }
        assert!(came.iter().map(|c| format!("{c:?}")).collect::<HashSet<_>>().len() * 5 >= came.len() * 4, "world {seed}: the same again and again");
    }
}

#[test]
fn whoever_drives_is_not_left_alone_either() {
    use coldstart::sim::{car::Car, chunk::CarKind};
    // By distance: at this pace more comes along than on foot.
    const METRES_MOST: f32 = 900.0;
    let mut g = out_there(8, 100.0, OPEN);
    let mut car = Car::new(77, CarKind::Pickup, g.hero.at, 0.0, 1.0);
    car.used = true;
    g.cars.push(car);
    g.ask(Ask::Sit { car: 77, seat: 0 });
    let (mut since, mut longest, mut all, mut last, mut known) = (0.0_f32, 0.0_f32, 0.0_f32, g.pace.came.len(), 0);
    let mut at = g.hero.at;
    for n in 0..60 * 150_u32 {
        // Straight on through everything, as fast as a car goes.
        at += Vec3::new((n as f32 / 1500.0).sin(), 0.0, (n as f32 / 1500.0).cos()) * 17.0 * STEP;
        if n % 20 == 0 { let c = chunk_of(at); for x in -2..=2 { for z in -2..=2 { g.places.chunk(c + IVec2::new(x, z)); } } }
        at.y = g.places.ground(at.x, at.z) + 0.5;
        g.step(&Input::default());
        if let Some(c) = g.cars.iter_mut().find(|c| c.id == 77) { c.at = at; c.vel = Vec2::new((n as f32 / 1500.0).sin(), (n as f32 / 1500.0).cos()) * 17.0 }
        g.hero.at = at;
        // What is driven through here hurts nobody.
        g.hero.life.health = g.hero.most();
        (g.hero.life.charge, g.hero.life.warmth, g.hero.down, g.hero.since_hurt) = (100.0, 100.0, None, 60.0);
        g.news.clear();
        // Being hunted is not nothing, and neither is a place nobody has been to.
        if g.foes.iter().any(|f| f.wild() && f.hunts()) || g.known.len() != known || Game::in_sanctuary(at) { known = g.known.len(); since = 0.0 }
        g.foes.retain(|f| !f.wild());
        since += 17.0 * STEP;
        all += 17.0 * STEP;
        if g.encounters.iter().any(|e| e.age < STEP * 2.0) || g.pace.came.len() != last { last = g.pace.came.len(); longest = longest.max(since); since = 0.0 }
    }
    println!("{all:.0} m, at most {longest:.0} m of nothing: {:?}", g.pace.came);
    assert!(g.hero.seat.is_some() && longest.max(since) <= METRES_MOST, "{longest} m");
}
