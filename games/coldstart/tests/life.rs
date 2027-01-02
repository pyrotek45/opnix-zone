//! The whole game without a window: somebody who presses everything, for a long time, in many places.

use coldstart::{data::{foes::Kind, happenings::{HAPPENINGS, Turn}, recipes::Works, stuff::{KINDS, Stuff, heap}}, sim::{Game, Input, body::Life, chunk::Station, game::{Keep, WorldSave, DAY_SECONDS, GREY_SECONDS}}};
use glam::{IVec2, Vec2, Vec3};
use oz_core::rng::Rng;

fn game(seed: u64) -> Game {
    Game::new(seed, Life::new("TEST"))
}

fn monkey(rng: &mut Rng, i: &mut Input) {
    if rng.chance(0.03) { i.go = Vec2::new(rng.range(-1.0, 1.0), rng.range(-0.4, 1.0)) }
    i.yaw += rng.range(-0.08, 0.08);
    i.pitch = (i.pitch + rng.range(-0.05, 0.05)).clamp(-0.6, 0.5);
    if rng.chance(0.02) { i.run = !i.run }
    if rng.chance(0.01) { i.crouch = !i.crouch }
    if rng.chance(0.02) { i.aim = !i.aim }
    if rng.chance(0.03) { i.fire_held = !i.fire_held }
    if rng.chance(0.02) { i.other = !i.other }
    i.fire = i.fire_held && rng.chance(0.2);
    (i.jump, i.dodge, i.melee, i.reload, i.throw) = (rng.chance(0.02), rng.chance(0.02), rng.chance(0.02), rng.chance(0.01), rng.chance(0.004));
    (i.tap, i.lamp, i.ping, i.horn) = (rng.chance(0.03), rng.chance(0.004), rng.chance(0.004), rng.chance(0.004));
    (i.swap, i.item) = (i8::from(rng.chance(0.01)), i8::from(rng.chance(0.01)));
    (i.gas, i.brake) = (if rng.chance(0.7) { 1.0 } else { 0.0 }, if rng.chance(0.1) { 1.0 } else { 0.0 });
}

fn whole(g: &Game) {
    let h = &g.hero;
    assert!(h.at.is_finite() && h.at.y > -40.0 && h.at.y < 200.0, "{:?}", h.at);
    assert!(h.life.is_whole());
    assert!(g.foes.iter().all(|f| f.at.is_finite() && f.health.is_finite()));
    assert!(g.cars.iter().all(|c| c.at.is_finite() && c.at.y > -40.0));
    assert!(g.foes.len() < 80 && g.drops.len() < 900, "{} {}", g.foes.len(), g.drops.len());
}

/// Six deaths in one night round one cot: whoever woke there half dead was found again before a minute was over.
#[test]
fn whoever_wakes_again_has_a_moment_to_get_away() {
    for fights in [false, true] {
        let mut g = game(5);
        (g.clock, g.met, g.first_fell) = (900.0, u128::MAX, true);
        g.move_to(Vec3::new(700.0, 1.0, 480.0));
        g.hero.life.bag.put(heap(Stuff::Wood, 9));
        g.hero.life.bag.put(heap(Stuff::Cloth, 9));
        for n in 0..200 { g.hero.yaw = n as f32 * 0.4; g.step(&Input { yaw: g.hero.yaw, ..Input::default() }); if g.put_up(Works::Cot, 0) { break } }
        g.step(&Input::default());
        g.hurt(1.0e5, Vec3::ZERO);
        g.hurt(1.0e5, Vec3::ZERO);
        while g.hero.down.is_some() { g.step(&Input::default()) }
        assert!(g.hero.at.distance(Vec3::new(700.0, 1.0, 480.0)) < 30.0, "the cot is where one wakes: {}", g.hero.at);
        assert!(g.hero.life.health > g.hero.most() * 0.95);
        g.foes.clear();
        let at = g.hero.at + Vec3::new(4.0, 0.0, 0.0);
        g.spawn(Kind::Runner, 3, at);
        if fights { g.step(&Input { fire: true, ..Input::default() }) }
        // At any time of it: whoever is killed has woken again, and well, before it is over.
        let mut hurt = false;
        for _ in 0..60 * 15 { g.foes.truncate(1); g.step(&Input::default()); hurt |= g.hero.life.health < g.hero.most() * 0.9 || g.hero.down.is_some() }
        assert_eq!(hurt, fights, "health {}", g.hero.life.health);
    }
}

#[test]
fn a_monkey_lives_through_a_night_anywhere() {
    for (n, far) in [0.0_f32, 380.0, 900.0, 2600.0].into_iter().enumerate() {
        let mut g = game(11 + n as u64);
        let a = n as f32 * 1.9;
        g.move_to(Vec3::new(32.0 + a.cos() * far, 1.0, 48.0 + a.sin() * far));
        g.clock = GREY_SECONDS - 25.0;
        for s in Stuff::ALL { g.hero.life.bag.put(heap(s, 30)); }
        let (mut rng, mut input) = (Rng::new(5 + n as u64), Input::default());
        for step in 0..60 * 100 {
            monkey(&mut rng, &mut input);
            g.step(&input);
            g.news.clear();
            if step % 600 == 0 { whole(&g) }
        }
        whole(&g);
    }
}

#[test]
fn every_kind_and_every_happening_can_be_met() {
    let mut g = game(3);
    g.move_to(Vec3::new(700.0, 1.0, 480.0));
    let at = g.hero.at;
    let mut rng = Rng::new(9);
    let mut input = Input::default();
    for k in Kind::ALL {
        let p = at + Vec3::new(6.0, 0.4, 0.0);
        g.spawn(k, 6, p);
        for _ in 0..240 { monkey(&mut rng, &mut input); g.step(&input) }
        g.foes.clear();
        g.hero.life.health = g.hero.most();
        whole(&g);
    }
    for (n, h) in HAPPENINGS.iter().enumerate() {
        for t in h.turns {
            g.begin_event(n, g.hero.at + Vec3::X * 2.0, Some(*t));
            let id = g.events.last().expect("begun").id;
            g.ask(coldstart::sim::game::Ask::Answer { event: id });
            for _ in 0..if matches!(t, Turn::Bang | Turn::Siege) { 200 } else { 20 } { g.step(&Input::default()) }
            g.foes.retain(|f| !f.wild());
            g.hero.life.health = g.hero.most();
        }
    }
    whole(&g);
}

#[test]
fn a_world_can_be_kept() {
    let mut g = game(8);
    let at = g.hero.at + Vec3::new(3.0, 0.0, 12.0);
    g.ask(coldstart::sim::game::Ask::Place { what: Works::Chest, at, turn: 0 });
    let (c, id) = g.places.changed.iter().find_map(|(c, k)| k.placed.first().map(|p| (*c, p.id))).expect("it stands");
    g.ask(coldstart::sim::game::Ask::Store { chest: Keep::Chest(c, id), heap: Some(heap(Stuff::Wood, 12)), item: None });
    for _ in 0..200 { g.step(&Input::default()) }
    let bytes = bincode::serialize(&g.save()).expect("it can be written");
    let save: WorldSave = bincode::deserialize(&bytes).expect("and read");
    let life = g.hero.life.clone();
    let again = Game::open(save, life);
    assert_eq!(again.kept(Keep::Chest(c, id)).0[Stuff::Wood as usize], 12);
    assert_eq!(again.quests, g.quests);
    assert!(!again.seen.is_empty());
}

#[test]
fn what_lies_in_a_chest_beside_can_be_used() {
    let mut g = game(8);
    g.hero.life.bag.heaps = vec![0; KINDS];
    g.stash.0 = vec![0; KINDS];
    g.stash.0[Stuff::Wood as usize] = 20;
    let stash = g.places.made[&IVec2::ZERO].stations.iter().find(|s| s.0 == Station::Stash).expect("there is one").1;
    g.move_to(stash + Vec3::new(0.0, 0.0, 1.0));
    assert_eq!(g.to_hand(Stuff::Wood), 20);
    assert!(g.pay(&[heap(Stuff::Wood, 7)]));
    assert_eq!(g.stash.0[Stuff::Wood as usize], 13);
    assert!(!g.pay(&[heap(Stuff::Wood, 14)]));
}

#[test]
fn a_boarded_house_is_dark_and_they_come_through_in_the_end() {
    let mut g = game(21);
    // The nearest ordinary house.
    let mut at = None;
    'out: for r in 2..9 { for x in -r..=r { for z in -r..=r {
        let k = g.places.chunk(IVec2::new(x, z));
        if let Some(h) = k.homes.iter().position(|h| h.floors == 1 && !h.tower && h.sort == coldstart::sim::build::Sort::House) { at = Some((IVec2::new(x, z), h)); break 'out }
    } } }
    let Some((c, h)) = at else { return };
    let k = g.places.chunk(c);
    let inside = *k.lairs.iter().find(|l| k.home(**l).is_some_and(|x| x.0 == h)).expect("a place to stand");
    g.move_to(inside);
    let open = g.shelter(g.hero.at);
    let gates: Vec<u16> = k.gates.iter().enumerate().filter(|(_, x)| usize::from(x.home) == h && x.out != Vec3::ZERO).map(|(n, _)| n as u16).collect();
    for n in &gates { for _ in 0..3 { g.ask(coldstart::sim::game::Ask::Board { chunk: c, gate: *n, health: 130.0 }) } }
    let shut = g.shelter(g.hero.at);
    assert!(shut > open && shut > 0.95, "{open} {shut}");
    // Somebody outside who knows.
    g.clock = GREY_SECONDS + 5.0;
    let gate = k.gates[usize::from(gates[0])];
    let f = g.spawn(Kind::Husk, 1, gate.mid + gate.out * 1.6);
    f.mind.hunter = true;
    f.mind.goal = Some(inside);
    let id = f.id;
    g.hero.life.health = 1.0e4;
    let (mut hit, mut n) = (false, 0);
    while n < 60 * 60 && !hit {
        g.make_noise(20.0);
        g.step(&Input::default());
        hit = gates.iter().any(|n| g.places.shut(c, *n).health < 129.0 || g.places.shut(c, *n).boards < 3);
        n += 1;
    }
    assert!(hit || g.foes.iter().all(|f| f.id != id), "it stands outside and does nothing");
    assert!(g.clock < DAY_SECONDS * 2.0);
}

/// How long the rules take while the land flies past, at night. `cargo test -p coldstart --test life -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn how_long_a_step_takes() {
    let mut g = Game::open(WorldSave { seed: 5, clock: DAY_SECONDS + 60.0, ..WorldSave::default() }, Life::new("TEST"));
    let mut took = Vec::new();
    for n in 0..1800 {
        // As fast as a car goes, to the north.
        let to = g.hero.at + Vec3::new(0.0, 0.0, -30.0 / 60.0);
        let y = g.places.ground(to.x, to.z);
        g.move_to(Vec3::new(to.x, y + 0.1, to.z));
        let since = std::time::Instant::now();
        g.step(&Input { fire: n % 9 == 0, ..Input::default() });
        took.push(since.elapsed().as_secs_f32() * 1000.0);
        std::thread::sleep(std::time::Duration::from_millis(8));
    }
    took.sort_by(f32::total_cmp);
    let at = |part: f32| took[((took.len() - 1) as f32 * part) as usize];
    println!("A STEP: {:.2} ms middling, {:.2} at 95%, {:.2} at 99%, {:.2} at worst; {} foes", at(0.5), at(0.95), at(0.99), at(1.0), g.foes.len());
}
