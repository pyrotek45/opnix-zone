//! Every item there is, and everything that may happen to it: taken with a full bag, used for nothing,
//! dropped at a wall, sold for more than can be carried, put up where something stands. Whatever is
//! done, nothing is lost, nothing is there twice, and what cannot be done says why.

use coldstart::{
    data::{
        blades::{BladeKind, BladeSeed},
        fits::{CHARMS, COATS, Fit, Worked},
        guns::{GunKind, GunSeed, Maker, Quirk},
        recipes::{Made, Place, RECIPES, Recipe, Works},
        skills::{SKILL_MOST, Skill},
        stuff::{Element, Heap, KINDS, Rare, Sort, Stuff, heap},
        worn::{CoreSeed, PlateSeed},
    },
    sim::{
        Game, Input,
        bag::{Bag, Item, WORN_OUT},
        body::{Hand, Life},
        car::{Car, PARTS, fix_price},
        chunk::{CarKind, Job},
        deeds::{ASKS_MOST, Doing, Slot, heap_fetches, item_fetches},
        far::Hosting,
        game::{Ask, Keep, News, STEP, ShotKind, Tell, WorldSave},
        loot::{CHEST_HOLDS, Drop, Loot},
        story::{Errand, Quest},
        world::CHUNK,
    },
};
use glam::{IVec2, Vec3};
use oz_engine::canvas;

/// Out in the country, where nobody is about.
const OUT: Vec3 = Vec3::new(560.0, 0.0, 300.0);
/// The widest a line may be that is shown for a moment, in dots of the page.
const WIDEST: i32 = 400;
const MOST_THINGS: usize = 300;

// ---- What there is ----

fn guns() -> Vec<Item> {
    let mut all = Vec::new();
    for (m, maker) in Maker::ALL.into_iter().enumerate() {
        for (k, kind) in GunKind::ALL.into_iter().enumerate() {
            let rare = Rare::ALL[(m + k) % Rare::ALL.len()];
            for level in [1, 60] { all.push(Item::gun(GunSeed { seed: (m * 31 + k) as u32, maker, kind, rare, level, worked: Worked::NOT })) }
        }
    }
    all
}
fn things() -> Vec<Item> {
    let mut all = guns();
    for (n, kind) in BladeKind::ALL.into_iter().enumerate() { for rare in Rare::ALL { all.push(Item::Blade { seed: BladeSeed { seed: n as u32, kind, rare, level: 1 + 59 * u8::from(n % 2 == 0) }, wear: 0.2 }) } }
    for seed in 0..12 { for rare in Rare::ALL { all.push(Item::Plate { seed: PlateSeed { seed, rare, level: 9 }, wear: 0.1 }); all.push(Item::Core { seed: CoreSeed { seed, rare } }) } }
    all.extend(Fit::all().enumerate().map(|(n, fit)| Item::Fit { fit, id: n as u32 }));
    all
}

// ---- Where it all is ----

fn game() -> Game {
    let mut g = Game::new(5, Life::new("TEST"));
    g.hero.life.bag = Bag::new();
    g.stash = (vec![0; KINDS], Vec::new());
    g.drops.clear();
    // The first ember comes down beside whoever goes far enough, with all that is in a star.
    g.first_fell = true;
    g
}
fn game_at(at: Vec3) -> Game {
    let mut g = game();
    g.move_to(at);
    g
}
/// How much of something there is, wherever it is.
fn all_of(g: &Game, s: Stuff) -> u32 {
    let at = |h: &[u16]| u32::from(h.get(s as usize).copied().unwrap_or(0));
    let of = |h: &Heap| if h.what == s { u32::from(h.many) } else { 0 };
    at(&g.hero.life.bag.heaps) + at(&g.stash.0) + g.cars.iter().map(|c| at(&c.heaps)).sum::<u32>()
        + g.drops.iter().map(|d| if let Loot::Heap(h) = d.what { of(&h) } else { 0 }).sum::<u32>()
        + g.places.changed.values().flat_map(|k| &k.placed).flat_map(|p| &p.heaps).map(of).sum::<u32>()
}
/// How many of a thing there are, wherever they are.
fn many(g: &Game, i: &Item) -> usize {
    let l = &g.hero.life;
    l.bag.items.iter().chain(l.guns.iter().flatten()).chain([&l.blade]).chain(&l.plate).chain(&l.core).chain(&g.stash.1).chain(g.cars.iter().flat_map(|c| &c.items))
        .chain(g.drops.iter().filter_map(|d| if let Loot::Item(i) = &d.what { Some(i) } else { None }))
        .chain(g.places.changed.values().flat_map(|k| &k.placed).flat_map(|p| &p.items)).filter(|o| *o == i).count()
}
/// What was said since the last time, all of it readable.
fn said(g: &mut Game) -> Vec<String> {
    let all: Vec<String> = g.news.drain(..).filter_map(|n| if let News::Toast(t) = n { Some(t) } else { None }).collect();
    for t in &all { reads(t, WIDEST) }
    all
}
fn says(g: &mut Game, what: &str) {
    let all = said(g);
    assert!(all.iter().any(|t| t.contains(what)), "{what:?} is not among {all:?}");
}
fn reads(t: &str, wide: i32) {
    assert!(!t.trim().is_empty() && !t.chars().any(char::is_lowercase), "{t:?}");
    assert!(canvas::width(t) <= wide, "{t:?} is {} wide", canvas::width(t));
}
fn steps(g: &mut Game, seconds: f32) {
    for _ in 0..(seconds / STEP) as usize { g.step(&Input::default()) }
}
/// Does what is asked for with a steady hand.
fn steady(g: &mut Game) {
    for _ in 0..(60.0 / STEP) as usize {
        if g.task.is_none() && g.work.is_none() { return }
        let tap = g.task.as_ref().is_some_and(|t| (t.needle - t.spot).abs() < t.room * 0.3 && t.since > 0.1);
        // Whoever is bitten lets go of the work: that is asked for elsewhere.
        g.foes.clear();
        g.step(&Input { tap, ..Input::default() });
    }
    panic!("it is never done");
}
fn placed(g: &Game, what: Works) -> Vec<(IVec2, u32)> {
    let mut all: Vec<(IVec2, u32)> = g.places.changed.iter().flat_map(|(c, k)| k.placed.iter().filter(|p| p.what == what).map(|p| (*c, p.id))).collect();
    all.sort_by_key(|p| p.1);
    all
}
fn chest(g: &mut Game) -> Keep {
    let at = g.hero.at + Vec3::Z * 2.0;
    g.settle(0, Ask::Place { what: Works::Chest, at, turn: 0 });
    let (c, id) = *placed(g, Works::Chest).last().expect("it stands");
    Keep::Chest(c, id)
}
fn car(g: &mut Game) -> u32 {
    let id = g.new_id();
    let mut c = Car::new(id, CarKind::Hatch, g.hero.at + Vec3::X * 3.0, 0.0, 1.0);
    // How worn it is found goes by its number.
    (c.fuel, c.used, c.parts) = (20.0, true, [1.0; 4]);
    g.cars.push(c);
    id
}

// ---- The words ----

#[test]
fn everything_has_a_name_that_fits() {
    const NAME: i32 = 300;
    // Beside what it weighs and is worth, on the narrowest page.
    const ABOUT: i32 = 368;
    // All of those that do not, at once.
    let mut wrong = Vec::new();
    let mut read = |t: &str, wide: i32| if t.trim().is_empty() || t.chars().any(char::is_lowercase) || canvas::width(t) > wide { wrong.push(format!("{t} ({} of {wide})", canvas::width(t))) };
    for s in Stuff::ALL { read(s.name(), 96); read(s.facts().about, ABOUT); assert!(s.facts().kilograms.is_finite()) }
    for i in things() {
        read(&i.name(), NAME);
        assert!(i.worth() > 0 && i.kilograms() > 0.0 && item_fetches(&i) > 0 && u32::from(item_fetches(&i)) < ASKS_MOST, "{}", i.name());
        assert!(!i.scrap().is_empty() && i.scrap().iter().all(|h| h.many > 0));
        if let Item::Fit { fit, .. } = i { read(&fit.about(), WIDEST); assert!(fit.is_real()) }
        if let Item::Gun { seed, loaded, .. } = i { let g = seed.build(); assert!(g.stats.mag > 0 && loaded == g.stats.mag && g.stats.damage.is_finite() && g.stats.damage > 0.0 && g.stats.interval > 0.0 && g.stats.reload > 0.0, "{}", g.name) }
    }
    for m in Maker::ALL { read(m.facts().name, 120); read(m.facts().says, WIDEST) }
    for e in Element::REAL { read(e.name(), 96) }
    for c in &COATS { read(c.name, 120) }
    for c in &CHARMS { read(c.0, 140) }
    for r in &RECIPES { read(r.name, 160); assert!(!r.takes.is_empty() && r.takes.iter().all(|h| h.many > 0)) }
    for w in Works::ALL { let f = w.facts(); read(f.name, 160); read(f.about, WIDEST); assert!(!f.takes.is_empty() && f.health > 0.0) }
    for p in PARTS { read(p, 96) }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// ---- What comes in heaps ----

#[test]
fn no_heap_is_lost_or_won_wherever_it_goes() {
    for s in Stuff::ALL {
        let mut g = game_at(OUT);
        let most = g.hero.life.bag.room(s);
        assert!(most > 0 && g.hero.life.bag.put(heap(s, u16::MAX)) == u16::MAX - most);
        // The bag is as full of it as it gets: whatever comes now lies at their feet.
        let mut all = u32::from(most);
        for how in 0..3 {
            g.news.clear();
            g.tell_one(0, match how { 0 => Tell::Refund(vec![heap(s, 7)]), 1 => Tell::Back(Loot::Heap(heap(s, 7))), _ => Tell::Handed { from: 0, what: Loot::Heap(heap(s, 7)) } });
            all += 7;
            assert_eq!(all_of(&g, s), all, "{s:?} {how}");
            says(&mut g, "AT YOUR FEET");
        }
        steps(&mut g, 3.0);
        assert_eq!((all_of(&g, s), g.hero.life.bag.room(s)), (all, 0), "{s:?}");
        // Thrown down, a part of it, all of it, and more than there is.
        for n in [1, most / 2, most] { g.toss_heap(s, n); assert_eq!(all_of(&g, s), all, "{s:?}") }
        assert_eq!(g.hero.life.bag.has(s), 0);
        g.toss_heap(s, 5);
        assert_eq!(all_of(&g, s), all);
        g.drops.clear();
        // Into a chest, the stash and a boot, and out again.
        let keeps = [chest(&mut g), Keep::Stash, Keep::Boot(car(&mut g))];
        for k in keeps {
            let has = most.min(9);
            g.hero.life.bag.put(heap(s, has));
            g.store_heap(k, s, u16::MAX);
            let shut_away = if s.facts().sort == Sort::Sun { says(&mut g, "GREAT FIRE"); 0 } else { has };
            assert_eq!((g.hero.life.bag.has(s), g.kept(k).0[s as usize], all_of(&g, s)), (has - shut_away, shut_away, u32::from(has)), "{s:?} {k:?}");
            // Twice at once is still only once.
            for _ in 0..2 { g.ask(Ask::Fetch { chest: k, heap: Some(heap(s, has)), item: None }) }
            assert_eq!((g.hero.life.bag.has(s), all_of(&g, s)), (has, u32::from(has)), "{s:?} {k:?}");
            // One that is not there any more.
            g.store_heap(Keep::Chest(IVec2::splat(70), 999_999), s, has);
            assert_eq!(all_of(&g, s), u32::from(has), "{s:?}");
            g.hero.life.bag = Bag::new();
        }
        // One of them down: nothing comes by itself.
        g.throw(Loot::Heap(heap(s, 1)), g.hero.at, 0.0);
        g.hero.down = Some(30.0);
        steps(&mut g, 2.0);
        assert_eq!((g.hero.life.bag.has(s), all_of(&g, s)), (0, 1));
    }
}

#[test]
fn a_heap_that_does_not_fit_says_so_and_not_all_the_time() {
    let mut g = game_at(OUT);
    g.hero.life.bag.put(heap(Stuff::Wood, 9999));
    g.throw(Loot::Heap(heap(Stuff::Wood, 5)), g.hero.at + Vec3::Y, 0.0);
    steps(&mut g, 10.0);
    let all = said(&mut g);
    assert_eq!(all.iter().filter(|t| t.contains("CANNOT CARRY MORE BOARDS")).count(), 1, "{all:?}");
    // With room for some of it, the rest stays.
    g.hero.life.bag.pay(&[heap(Stuff::Wood, 2)]);
    steps(&mut g, 4.0);
    assert_eq!((g.hero.life.bag.room(Stuff::Wood), all_of(&g, Stuff::Wood)), (0, 1002));
}

#[test]
fn what_nobody_hands_over_lies_there_again() {
    // A guest takes something, and the answer never comes.
    let mut g = Game::guest(5, 0.0, 1, Life::new("BO"));
    g.move_to(OUT);
    let at = g.hero.at + Vec3::Y * 0.3;
    g.hear(Tell::Drop(Drop { id: 9, at, vel: Vec3::ZERO, what: Loot::Heap(heap(Stuff::Wood, 3)), had: false, age: 1.0, rests: true }));
    let grabs = |g: &mut Game| { let n = g.asked.iter().filter(|a| matches!(a, Ask::Grab { id: 9 })).count(); g.asked.clear(); n };
    steps(&mut g, 1.0);
    assert_eq!((grabs(&mut g), g.drops[0].is_there()), (1, false), "asked for once");
    steps(&mut g, 6.0);
    assert_eq!(grabs(&mut g), 1, "and once more after a while");
}

#[test]
fn an_ember_does_not_go_out_by_itself() {
    let mut g = game_at(OUT);
    let at = g.hero.at + Vec3::new(9.0, 1.0, 0.0);
    for s in [Stuff::Ember, Stuff::Wood] { g.throw(Loot::Heap(heap(s, 1)), at, 0.0) }
    for d in &mut g.drops { d.age = 5000.0 }
    steps(&mut g, 6.0);
    assert_eq!((all_of(&g, Stuff::Ember), all_of(&g, Stuff::Wood)), (1, 0));
}

#[test]
fn nothing_is_used_up_for_nothing() {
    for s in Stuff::ALL.into_iter().filter(|s| s.handy()) {
        let mut g = game_at(OUT);
        let eaten = s.facts().sort != Sort::Thrown;
        let most = g.hero.most();
        let whole = |g: &mut Game| { let l = &mut g.hero.life; (l.health, l.charge, l.warmth, l.cheer) = (most, 100.0, 100.0, 1.0e6); g.hero.mending = 0.0; g.hero.thrown_wait = 0.0 };
        g.hero.life.bag.put(heap(s, 3));
        g.hero.life.item = s;
        let has = |g: &Game| g.hero.life.bag.has(s);
        if eaten {
            whole(&mut g);
            g.use_item();
            assert_eq!(has(&g), 3, "{s:?} is wasted on somebody who needs nothing");
            assert_eq!(said(&mut g).len(), 1, "{s:?}");
            // On the ground it would do nothing either.
            g.hero.life.health = 1.0;
            g.hero.down = Some(20.0);
            assert!(!g.swallow(s));
            says(&mut g, "NOT WHILE YOU ARE DOWN");
            g.hero.down = None;
            assert_eq!(has(&g), 3);
            { let l = &mut g.hero.life; (l.health, l.charge, l.warmth, l.cheer) = (10.0, 10.0, 10.0, 0.0) }
        }
        // That one is for friends who are down, and there are none here: tests/speaker.rs has some.
        if s == Stuff::Fuse { continue }
        // Twice at once is one of them.
        g.hero.thrown_wait = 0.0;
        g.use_item();
        g.use_item();
        assert_eq!(has(&g), 2, "{s:?}");
        let l = &g.hero.life;
        assert!([l.health, l.charge, l.warmth, l.cheer, g.hero.mending].iter().all(|v| v.is_finite()) && l.health <= most && l.charge <= 100.0 && l.warmth <= 100.0);
        // The last one, and then none.
        for left in [1, 0] { let l = &mut g.hero.life; (l.health, l.charge, l.warmth, l.cheer) = (10.0, 10.0, 10.0, 0.0); g.hero.mending = 0.0; g.hero.thrown_wait = 0.0; g.use_item(); assert_eq!(has(&g), left, "{s:?}") }
        g.news.clear();
        g.hero.thrown_wait = 0.0;
        g.use_item();
        says(&mut g, "NOTHING TO EAT");
        // What is ready next is the first there is, not the second.
        for next in [Stuff::Stew, Stuff::Patch].into_iter().filter(|n| *n != s) { g.hero.life.bag.put(heap(next, 1)); }
        g.hero.life.item = s;
        let first = Stuff::ALL.into_iter().find(|s| s.handy() && g.hero.life.bag.has(*s) > 0);
        g.use_item();
        assert_eq!(Some(g.hero.life.item), first);
    }
}

#[test]
fn whoever_drives_throws_nothing_and_hears_why() {
    let mut g = game_at(OUT);
    let id = car(&mut g);
    g.ask(Ask::Sit { car: id, seat: 0 });
    for s in Stuff::ALL.into_iter().filter(|s| s.facts().sort == Sort::Thrown) {
        g.hero.life.bag.put(heap(s, 1));
        g.hero.life.item = s;
        g.hero.thrown_wait = 0.0;
        g.use_item();
        says(&mut g, "WHILE YOU DRIVE");
        assert_eq!(g.hero.life.bag.has(s), 1);
    }
    // But they can eat.
    (g.hero.life.charge, g.hero.life.item, g.hero.thrown_wait) = (10.0, Stuff::Tin, 0.0);
    g.hero.life.bag.put(heap(Stuff::Tin, 1));
    g.use_item();
    assert_eq!(g.hero.life.bag.has(Stuff::Tin), 0);
    assert!(!g.put_up(Works::Fire, 0));
    says(&mut g, "GET OUT FIRST");
}

/// Somebody with a wall right before them, looking at it.
fn at_a_wall() -> (Game, f32) {
    let mut g = game_at(OUT);
    let at = g.hero.at;
    g.settle(0, Ask::Place { what: Works::Wall, at: at - Vec3::Z * 0.45, turn: 0 });
    (g.hero.yaw, g.hero.pitch) = (0.0, 0.0);
    let (eye, dir) = (g.hero.eye(), g.hero.dir());
    let wall = g.places.ray(eye, dir, 3.0).expect("a wall").far;
    assert!(wall < 0.6, "{wall}");
    (g, wall)
}

#[test]
fn nothing_goes_through_a_wall_one_stands_at() {
    let beyond = |g: &Game, at: Vec3, wall: f32| (at - g.hero.eye()).dot(g.hero.dir()) > wall;
    for s in Stuff::ALL {
        let (mut g, wall) = at_a_wall();
        g.hero.life.bag.put(heap(s, 2));
        if s.facts().sort == Sort::Thrown {
            g.hero.life.item = s;
            g.use_item();
            let shot = g.shots.iter().find(|x| x.kind == ShotKind::Thrown(s)).expect("it flies");
            assert!(!beyond(&g, shot.at, wall), "{s:?}");
        }
        g.toss_heap(s, 1);
        for _ in 0..200 { assert!(g.drops.iter().all(|d| !beyond(&g, d.at, wall)), "{s:?}"); g.hero.down = Some(9.0); g.step(&Input::default()) }
    }
    for i in things().into_iter().step_by(17) {
        let (mut g, wall) = at_a_wall();
        g.hero.life.bag.items.push(i);
        g.toss(0);
        for _ in 0..200 { assert!(g.drops.iter().all(|d| !beyond(&g, d.at, wall)), "{}", i.name()); g.step(&Input::default()) }
    }
    for i in guns().into_iter().filter(|i| matches!(i, Item::Gun { seed, .. } if seed.kind == GunKind::Launcher)) {
        let (mut g, wall) = at_a_wall();
        g.hero.life.guns[0] = Some(i);
        g.hero.life.hand = Hand::Gun(0);
        g.hero.dress();
        g.hero.arms.drawn = 9.0;
        g.step(&Input { fire: true, fire_held: true, ..Input::default() });
        assert!(g.shots.iter().all(|s| !beyond(&g, s.at, wall)), "{}", i.name());
    }
}

// ---- Things ----

#[test]
fn no_thing_is_lost_or_there_twice_wherever_it_goes() {
    let mut g = game_at(OUT);
    let keeps = [chest(&mut g), Keep::Stash, Keep::Boot(car(&mut g))];
    for i in things() {
        let l = &mut g.hero.life;
        l.bag.items = vec![i];
        let name = i.name();
        for k in keeps {
            g.store_item(k, 0);
            assert_eq!((many(&g, &i), g.kept(k).1.len()), (1, 1), "{name} {k:?}");
            for _ in 0..2 { g.ask(Ask::Fetch { chest: k, heap: None, item: Some(i) }) }
            assert_eq!((many(&g, &i), g.kept(k).1.len()), (1, 0), "{name} {k:?}");
            // An empty place on them is filled with it at once: it goes back into the bag.
            for s in [Slot::Gun(0), Slot::Gun(1), Slot::Plate, Slot::Core] { if g.worn(s) == Some(&i) { g.take_off(s); } }
        }
        // Down, and up again; with two hands on it at once.
        let n = g.hero.life.bag.items.iter().position(|o| *o == i).expect("in the bag");
        g.toss(n);
        assert_eq!((many(&g, &i), g.drops.len()), (1, 1), "{name}");
        let id = g.drops[0].id;
        for _ in 0..2 { g.ask(Ask::Grab { id }) }
        assert_eq!((many(&g, &i), g.drops.len()), (1, 0), "{name}");
        for s in [Slot::Gun(0), Slot::Gun(1), Slot::Plate, Slot::Core] { if g.worn(s) == Some(&i) { g.take_off(s); } }
        // On, in both hands, and off.
        for hand in [0, 1, 7] {
            let Some(n) = g.hero.life.bag.items.iter().position(|o| *o == i) else { break };
            if matches!(i, Item::Fit { .. }) { break }
            g.wear(n, hand);
            assert_eq!(many(&g, &i), 1, "{name}");
            assert!(g.hero.guard.is_finite() && g.hero.arms.reload.is_none());
            for s in [Slot::Gun(0), Slot::Gun(1), Slot::Plate, Slot::Core, Slot::Blade] { if g.worn(s) == Some(&i) { g.take_off(s); } }
            assert_eq!(many(&g, &i), 1, "{name}");
        }
        assert!(matches!(g.hero.life.blade, Item::Blade { .. }), "nobody goes without one");
        // What is not there does no harm.
        for n in [1, 5000] { g.wear(n + g.hero.life.bag.items.len(), 0); g.toss(n + 9); g.scrap(n + 9); assert!(!g.sell(n + 9)) }
        // Written down and read again, on them and lying about.
        let (life, save) = (g.life_to_keep(), g.save());
        let life: Life = bincode::deserialize(&bincode::serialize(&life).expect("it can be written")).expect("and read");
        let save: WorldSave = bincode::deserialize(&bincode::serialize(&save).expect("it can be written")).expect("and read");
        if i.name().len().is_multiple_of(5) { assert_eq!(many(&Game::open(save, life), &i), 1, "{name}") } else { assert_eq!(life, g.hero.life) }
        (g.hero.life.guns, g.hero.life.plate, g.hero.life.core) = ([None, None], None, None);
        g.hero.dress();
        g.news.clear();
    }
}

#[test]
fn a_gun_that_is_found_takes_the_empty_hand_and_not_the_place_of_another() {
    let (a, b) = (guns()[2], guns()[9]);
    for has in [[None, None], [Some(a), None], [None, Some(a)], [Some(a), Some(a)]] {
        let mut g = game_at(OUT);
        g.hero.life.guns = has;
        g.hero.dress();
        g.tell_one(0, Tell::Give(Loot::Item(b)));
        assert_eq!(many(&g, &b), 1);
        assert_eq!(many(&g, &a), has.iter().flatten().count(), "{has:?}");
        assert_eq!(g.hero.life.bag.items.len(), usize::from(has.iter().all(Option::is_some)));
    }
}

#[test]
fn a_full_bag_takes_no_more_and_loses_nothing() {
    let mut g = game_at(OUT);
    let some = things();
    g.hero.life.bag.items = (0..MOST_THINGS).map(|n| some[n % some.len()]).collect();
    assert!(g.hero.life.bag.is_full());
    let i = Item::Core { seed: CoreSeed { seed: 4040, rare: Rare::Storied } };
    // They wear something of everything, or it would be put on.
    (g.hero.life.core, g.hero.life.plate, g.hero.life.guns) = (Some(Item::Core { seed: CoreSeed { seed: 1, rare: Rare::Good } }), Some(Item::Plate { seed: PlateSeed { seed: 77, rare: Rare::Good, level: 2 }, wear: 0.0 }), [Some(guns()[0]), Some(guns()[1])]);
    // It is taken all the same when it comes back from somewhere, and is not on the floor.
    g.tell_one(0, Tell::Back(Loot::Item(i)));
    assert_eq!(many(&g, &i), 1);
    // The chest has an end too, and what does not go in comes back.
    let k = chest(&mut g);
    while g.kept(k).1.len() < CHEST_HOLDS { g.store_item(k, 0) }
    let had = g.hero.life.bag.items.len();
    g.news.clear();
    g.store_item(k, 0);
    says(&mut g, "NO ROOM");
    assert_eq!((g.hero.life.bag.items.len(), g.kept(k).1.len()), (had, CHEST_HOLDS));
}

#[test]
fn what_is_taken_apart_leaves_everything_it_was() {
    for i in things() {
        let mut g = game_at(OUT);
        g.hero.life.bag.items = vec![i];
        // As full as it gets of everything: it lies at their feet then, and is not gone.
        for s in Stuff::ALL { g.hero.life.bag.put(heap(s, u16::MAX)); }
        let before: Vec<u32> = Stuff::ALL.map(|s| all_of(&g, s)).to_vec();
        let fits = if let Item::Gun { seed, .. } = i { seed.build().hung().count() } else { 0 };
        g.scrap(0);
        assert_eq!(g.hero.life.bag.items.len(), fits, "{}", i.name());
        for h in i.scrap() { assert!(all_of(&g, h.what) - before[h.what as usize] >= u32::from(h.many), "{} {h:?}", i.name()) }
        if let Item::Gun { seed, loaded, .. } = i {
            assert!(all_of(&g, seed.build().ammo) - before[seed.build().ammo as usize] >= u32::from(loaded), "the rounds in {} are gone", i.name());
        }
    }
}

#[test]
fn what_is_marked_to_keep_stays() {
    let mut g = game_at(OUT);
    let i = Item::Plate { seed: PlateSeed { seed: 3, rare: Rare::Plain, level: 1 }, wear: 0.0 };
    g.hero.life.bag.items = vec![i];
    g.hero.life.bag.mark_next(0);
    g.scrap(0);
    says(&mut g, "TO KEEP");
    assert!(!g.sell(0));
    says(&mut g, "TO KEEP");
    g.sell_junk();
    g.scrap_junk();
    assert_eq!(many(&g, &i), 1);
    g.hero.life.level = 9;
    g.mark_junk();
    says(&mut g, "NOTHING ELSE");
    g.hero.life.bag.mark_next(0);
    g.hero.life.bag.mark_next(0);
    g.mark_junk();
    says(&mut g, "1 MARKED");
    g.sell_junk();
    says(&mut g, "1 SOLD FOR");
    assert!(g.hero.life.bag.junk.is_empty() && g.hero.life.bag.has(Stuff::Token) > 0);
}

#[test]
fn whatever_is_worn_can_be_mended_once_and_only_while_it_is_there() {
    let bench = |g: &mut Game| { let at = g.hero.at + Vec3::Z * 1.5; g.settle(0, Ask::Place { what: Works::Bench, at, turn: 0 }) };
    for mut i in things().into_iter().step_by(7).filter(|i| !matches!(i, Item::Core { .. } | Item::Fit { .. })) {
        let mut g = game_at(OUT);
        bench(&mut g);
        if let Some(w) = i.wear_mut() { *w = WORN_OUT }
        g.hero.life.bag.items = vec![i];
        // With nothing to do it with it is not even begun.
        g.begin(Doing::Mend(Slot::Bag(0)));
        assert!(g.task.is_none() && g.work.is_none());
        says(&mut g, "2 SCRAP MORE");
        g.hero.life.bag.put(heap(Stuff::Scrap, 2));
        g.begin(Doing::Mend(Slot::Bag(0)));
        steady(&mut g);
        assert!(g.hero.life.bag.items[0].wear() < 0.7 && g.hero.life.bag.has(Stuff::Scrap) == 0, "{}", i.name());
        // As good as new is as good as it gets.
        if let Some(w) = g.hero.life.bag.items[0].wear_mut() { *w = 0.0 }
        g.hero.life.bag.put(heap(Stuff::Scrap, 2));
        g.begin(Doing::Mend(Slot::Bag(0)));
        says(&mut g, "AS GOOD AS NEW");
        assert_eq!((g.work.is_none(), g.hero.life.bag.has(Stuff::Scrap)), (true, 2));
    }
    // Something else lies in its place by the time it is done; then it is gone altogether.
    let (a, b) = (Item::Plate { seed: PlateSeed { seed: 1, rare: Rare::Plain, level: 1 }, wear: 0.9 }, Item::Plate { seed: PlateSeed { seed: 2, rare: Rare::Plain, level: 1 }, wear: 0.9 });
    for gone in [false, true] {
        let mut g = game_at(OUT);
        g.hero.life.bag.items = vec![a];
        g.hero.life.bag.put(heap(Stuff::Scrap, 2));
        g.begin(Doing::Mend(Slot::Bag(0)));
        g.hero.life.bag.items = if gone { vec![b] } else { vec![b, a] };
        steady(&mut g);
        assert_eq!(g.hero.life.bag.items[0], b, "the wrong one is mended");
        assert_eq!(g.hero.life.bag.has(Stuff::Scrap), if gone { 2 } else { 0 });
        if !gone { assert!(g.hero.life.bag.items[1].wear() < 0.9) }
    }
}

#[test]
fn what_comes_crooked_out_of_a_file_is_put_right() {
    let mut life = Life::new("TEST");
    let gun = guns()[0];
    let Item::Gun { seed, .. } = gun else { panic!("a gun") };
    life.guns[0] = Some(Item::Gun { seed, loaded: u16::MAX, wear: f32::NAN });
    life.bag.items = vec![Item::Plate { seed: PlateSeed { seed: 1, rare: Rare::Plain, level: 1 }, wear: -4.0 }, Item::Fit { fit: Fit { place: 200, which: 200 }, id: 1 }, Item::Gun { seed, loaded: 1, wear: 9.0 }];
    // From before there were as many kinds of things.
    life.bag.heaps.truncate(3);
    let mut g = Game::new(5, life);
    let l = &g.hero.life;
    assert_eq!(l.guns[0], Some(Item::gun(seed)));
    assert_eq!(l.bag.items.len(), 2, "nobody ever made that part");
    assert!(l.bag.items.iter().all(|i| (0.0..=WORN_OUT).contains(&i.wear())));
    for s in Stuff::ALL { g.hero.life.bag.pay(&[heap(s, 0)]); }
    g.move_to(OUT);
    steps(&mut g, 1.0);
}

// ---- Guns in hand ----

fn holding(i: Item) -> Game {
    let mut g = game_at(OUT);
    g.hero.life.guns = [Some(i), Some(guns()[0])];
    g.hero.life.hand = Hand::Gun(0);
    g.hero.dress();
    g.hero.arms.drawn = 9.0;
    g
}
fn empty(g: &mut Game, left: u16) {
    if let Some(Item::Gun { loaded, .. }) = &mut g.hero.life.guns[0] { *loaded = left }
}

#[test]
fn every_gun_loads_what_there_is_and_no_more() {
    for i in guns() {
        let Item::Gun { seed, .. } = i else { continue };
        let b = seed.build();
        if matches!(b.quirk, Quirk::Recharges(_)) { continue }
        for has in [0, 1, b.stats.mag, b.stats.mag + 1] {
            let mut g = holding(i);
            empty(&mut g, 0);
            g.hero.life.bag.put(heap(b.ammo, has));
            let has = g.hero.life.bag.has(b.ammo);
            g.step(&Input { reload: true, ..Input::default() });
            if has == 0 { says(&mut g, "LEFT") }
            for _ in 0..(60.0 / STEP) as usize { if g.hero.arms.reload.is_none() { break } g.step(&Input::default()) }
            assert_eq!((g.hero.loaded(), g.hero.life.bag.has(b.ammo)), (has.min(b.stats.mag), has - has.min(b.stats.mag)), "{} with {has}", b.name);
        }
        // Given away while it was being loaded: nothing comes of it, and nothing is made of nothing.
        let mut g = holding(i);
        empty(&mut g, 0);
        g.hero.life.bag.put(heap(b.ammo, 5));
        g.step(&Input { reload: true, ..Input::default() });
        g.hero.life.bag = Bag::new();
        steps(&mut g, 8.0);
        assert_eq!((g.hero.loaded(), all_of(&g, b.ammo)), (0, 0), "{}", b.name);
        assert!(!g.hero.arms.fresh);
    }
}

#[test]
fn a_reload_or_a_burst_is_not_gone_on_with_by_another_gun() {
    for i in guns() {
        let mut g = holding(i);
        (g.hero.arms.reload, g.hero.arms.burst, g.hero.arms.jammed) = (Some(0.5), 2, true);
        g.take_off(Slot::Gun(0));
        let a = &g.hero.arms;
        assert_eq!((a.reload, a.burst, a.jammed, g.hero.life.hand), (None, 0, false, Hand::Gun(1)), "{}", i.name());
        g.take_off(Slot::Gun(1));
        assert_eq!(g.hero.life.hand, Hand::Blade);
        steps(&mut g, 0.2);
    }
}

#[test]
fn a_burst_ends_with_the_last_round() {
    for i in guns().into_iter().filter(|i| matches!(i, Item::Gun { seed, .. } if seed.kind == GunKind::Burst && !matches!(seed.build().quirk, Quirk::Recharges(_) | Quirk::Finds(_)))) {
        let Item::Gun { seed, .. } = i else { continue };
        let ammo = seed.build().ammo;
        let mut g = holding(i);
        empty(&mut g, 2);
        g.step(&Input { fire: true, fire_held: true, ..Input::default() });
        steps(&mut g, 1.0);
        assert_eq!((g.hero.loaded(), g.hero.arms.burst), (0, 0), "{}", i.name());
        // With nothing to load, pulling the trigger says so.
        g.news.clear();
        g.step(&Input { fire: true, fire_held: true, ..Input::default() });
        says(&mut g, "LEFT");
        // And what is loaded afterwards stays in it until somebody pulls the trigger.
        g.hero.life.bag.put(heap(ammo, 90));
        g.step(&Input { reload: true, ..Input::default() });
        steps(&mut g, 9.0);
        assert_eq!(g.hero.loaded(), seed.build().stats.mag, "{} went off by itself", i.name());
    }
}

// ---- Made and built ----

/// Somebody beside a bench and a fire who knows all of it.
fn at_work(r: &Recipe) -> Game {
    let mut g = game_at(OUT);
    let at = g.hero.at;
    g.settle(0, Ask::Place { what: Works::Bench, at: at + Vec3::Z * 1.5, turn: 0 });
    g.settle(0, Ask::Place { what: Works::Fire, at: at - Vec3::Z * 1.5, turn: 0 });
    g.hero.life.skills[r.skill as usize].0 = SKILL_MOST;
    g
}
/// Everything they have of what goes into it.
fn spent(g: &Game, r: &Recipe) -> u32 { r.takes.iter().map(|h| u32::from(g.hero.life.bag.has(h.what))).sum() }

#[test]
fn what_is_made_costs_what_it_says_once_and_only_when_it_is_done() {
    for (n, r) in RECIPES.iter().enumerate() {
        let costs: u32 = r.takes.iter().map(|h| u32::from(h.many)).sum();
        let mut g = at_work(r);
        for h in r.takes { assert_eq!(g.hero.life.bag.put(*h), 0, "{} can never be made", r.name) }
        assert_eq!(g.cannot_make(n), None, "{}", r.name);
        // Begun and left: it has cost nothing.
        g.begin(Doing::Make(n));
        g.step(&Input { dodge: true, ..Input::default() });
        assert!(g.task.is_none() && g.work.is_none());
        assert_eq!(spent(&g, r), costs, "{}", r.name);
        // Exactly enough is enough.
        steps(&mut g, 1.5);
        g.begin(Doing::Make(n));
        steady(&mut g);
        let made = match r.gives { Made::Heap(h) => all_of(&g, h.what) >= u32::from(h.many), _ => g.hero.life.bag.items.len() + g.hero.life.guns.iter().flatten().count() + usize::from(g.hero.life.plate.is_some()) > 1 };
        assert!(made, "{}: {:?}", r.name, said(&mut g));
        assert!(!r.takes.iter().any(|h| if let Made::Heap(m) = r.gives { m.what != h.what && g.hero.life.bag.has(h.what) > 0 } else { g.hero.life.bag.has(h.what) > 0 }), "{}", r.name);
        // One too few is not, and that is said.
        let mut g = at_work(r);
        for h in r.takes { g.hero.life.bag.put(*h); }
        g.begin(Doing::Make(n));
        g.hero.life.bag.pay(&[heap(r.takes[0].what, 1)]);
        g.news.clear();
        steady(&mut g);
        assert_eq!(spent(&g, r), costs - 1, "{}", r.name);
        says(&mut g, "NOT ENOUGH");
        // Too far from where it is made.
        g.hero.life.bag.put(heap(r.takes[0].what, 1));
        if r.place != Place::Anywhere { g.hero.at += Vec3::X * 30.0; assert!(g.cannot_make(n).is_some_and(|w| w == "AT A BENCH" || w == "OVER A FIRE")) }
        // With no room for more of it: at their feet.
        if let Made::Heap(m) = r.gives {
            let mut g = at_work(r);
            g.hero.life.bag.put(heap(m.what, u16::MAX));
            for h in r.takes { g.hero.life.bag.put(*h); }
            let had = all_of(&g, m.what);
            g.begin(Doing::Make(n));
            steady(&mut g);
            assert!(all_of(&g, m.what) + r.takes.iter().filter(|h| h.what == m.what).map(|h| u32::from(h.many)).sum::<u32>() >= had + u32::from(m.many), "{}", r.name);
        }
    }
}

#[test]
fn many_are_made_one_after_the_other_and_quicker_by_whoever_is_good_at_it() {
    let n = RECIPES.iter().position(|r| r.name == "LIGHT ROUNDS").unwrap();
    let r = &RECIPES[n];
    let mut long = Vec::new();
    for skill in [0, SKILL_MOST] {
        let mut g = at_work(r);
        g.hero.life.skills[r.skill as usize].0 = skill;
        g.hero.life.bag.put(heap(Stuff::Scrap, 23));
        let scrap = g.hero.life.bag.has(Stuff::Scrap);
        assert_eq!(g.can_make(n), scrap / 5);
        g.makes(Doing::Make(n), 3);
        let (had, mut steps) = (all_of(&g, Stuff::Light), 0);
        assert_eq!(g.hero.life.bag.has(Stuff::Scrap), scrap, "nothing is paid before it is done");
        while !g.making.is_empty() { g.foes.clear(); g.step(&Input::default()); steps += 1; assert!(steps < 60 * 60) }
        assert_eq!(g.hero.life.bag.has(Stuff::Scrap), scrap - 15);
        assert!(all_of(&g, Stuff::Light) >= had + 72);
        long.push(steps);
        // With nothing left for it, it ends by itself and says so.
        g.makes(Doing::Make(n), 99);
        for _ in 0..60 * 20 { g.foes.clear(); g.step(&Input::default()) }
        assert!(g.making.is_empty() && g.hero.life.bag.has(Stuff::Scrap) < 5);
    }
    assert!(long[1] * 3 < long[0] * 2, "a master takes {} steps and a beginner {}", long[1], long[0]);
}

#[test]
fn every_car_carries_as_much_as_it_can_and_no_more() {
    use coldstart::sim::{car::Car, chunk::CarKind, game::Keep};
    let mut all = Vec::new();
    for kind in CarKind::ALL {
        let mut g = game_at(OUT);
        g.cars.clear();
        g.cars.push(Car::new(900, kind, g.hero.at + Vec3::X * 2.0, 0.0, 1.0));
        let boot = kind.facts().boot;
        for _ in 0..40 { g.hero.life.bag.put(heap(Stuff::Scrap, 900)); g.store_heap(Keep::Boot(900), Stuff::Scrap, 900) }
        let has = g.cars[0].carries();
        assert!(has <= boot + 0.01 && has > boot - 1.0, "{kind:?}: {has} of {boot} kg");
        let left = g.hero.life.bag.has(Stuff::Scrap);
        g.store_heap(Keep::Boot(900), Stuff::Scrap, 5);
        assert_eq!(g.hero.life.bag.has(Stuff::Scrap), left, "what does not go in stays in the bag");
        all.push(boot);
    }
    all.sort_by(f32::total_cmp);
    assert!(all.windows(2).all(|w| w[1] > w[0] * 1.3), "one can tell them apart: {all:?}");
}

#[test]
fn everything_can_be_put_up_once_in_one_place_and_never_for_nothing() {
    for w in Works::ALL {
        let f = w.facts();
        let mut g = game_at(OUT);
        // One too few.
        for h in f.takes { g.hero.life.bag.put(*h); }
        g.hero.life.bag.pay(&[heap(f.takes[0].what, 1)]);
        (g.hero.yaw, g.hero.pitch) = (0.0, 0.0);
        assert!(!g.put_up(w, 0), "{}", f.name);
        says(&mut g, "MORE");
        g.hero.life.bag.put(heap(f.takes[0].what, 1));
        assert!(g.put_up(w, 0), "{}: {:?}", f.name, said(&mut g));
        assert_eq!((placed(&g, w).len(), g.hero.life.bag.heaps.iter().sum::<u16>()), (1, 0), "{}", f.name);
        // Again, in the same place.
        for h in f.takes { g.hero.life.bag.put(*h); }
        assert!(!g.put_up(w, 0) || placed(&g, w).len() == 2, "{}", f.name);
        // Two of them at the same moment: one has it back.
        let mut g = game_at(OUT);
        let at = g.hero.at + Vec3::Z * 3.0;
        for _ in 0..2 { g.settle(0, Ask::Place { what: w, at, turn: 1 }) }
        assert_eq!(placed(&g, w).len(), 1, "{}", f.name);
        for h in f.takes { assert_eq!(g.hero.life.bag.has(h.what), h.many, "{}", f.name) }
        says(&mut g, "STANDS THERE ALREADY");
        // Nowhere at all, and where the land is not loaded, over the edge of a chunk.
        g.settle(0, Ask::Place { what: w, at: Vec3::splat(f32::NAN), turn: 9 });
        let edge = Vec3::new(CHUNK * 40.0, 0.0, CHUNK * -40.0);
        g.settle(0, Ask::Place { what: w, at: edge, turn: 255 });
        assert_eq!(placed(&g, w).len(), 2);
        g.move_to(edge + Vec3::new(-3.0, 0.0, 3.0));
        steps(&mut g, 0.5);
        // Taken down twice, it gives back once.
        let (chunk, id) = *placed(&g, w).last().expect("it stands");
        g.hero.life.bag = Bag::new();
        for _ in 0..2 { g.ask(Ask::TakeDown { chunk, id }) }
        for h in f.takes { assert!(all_of(&g, h.what) < u32::from(h.many), "{}", f.name) }
    }
}

#[test]
fn nothing_is_put_up_on_a_car_or_on_a_friend() {
    for w in [Works::Wall, Works::Bench, Works::Chest, Works::Generator, Works::Turret, Works::Fence] {
        let mut g = game_at(OUT);
        (g.hero.yaw, g.hero.pitch) = (0.0, 0.0);
        let (at, stands) = g.would_stand(w, 0);
        assert!(stands, "{w:?}");
        let id = car(&mut g);
        g.cars.iter_mut().find(|c| c.id == id).expect("it is there").at = at;
        assert!(!g.would_stand(w, 0).1, "{w:?} in a car");
        g.cars.clear();
        assert!(g.would_stand(w, 0).1);
        Hosting::default().welcome(&mut g, &Life::new("BO")).expect("there is room");
        g.mates[0].at = at;
        assert!(!g.would_stand(w, 0).1, "{w:?} on a friend");
        g.mates[0].at = at + Vec3::X * 4.0;
        assert!(g.would_stand(w, 0).1);
    }
}

#[test]
fn what_is_in_a_chest_falls_out_when_it_goes() {
    for broken in [false, true] {
        let mut g = game_at(OUT);
        let k = chest(&mut g);
        let Keep::Chest(chunk, id) = k else { panic!("a chest") };
        let i = guns()[3];
        for s in Stuff::ALL { g.settle(0, Ask::Store { chest: k, heap: Some(heap(s, 5)), item: None }) }
        g.settle(0, Ask::Store { chest: k, heap: None, item: Some(i) });
        let all: Vec<u32> = Stuff::ALL.map(|s| all_of(&g, s)).to_vec();
        // Harm that is none does none.
        g.settle(0, Ask::Damage { chunk, id, harm: f32::NAN });
        g.settle(0, Ask::Damage { chunk, id, harm: -5.0 });
        assert_eq!(g.kept(k).1.len(), 1);
        g.settle(0, if broken { Ask::Damage { chunk, id, harm: 1.0e9 } } else { Ask::TakeDown { chunk, id } });
        assert!(Stuff::ALL.iter().zip(&all).all(|(s, n)| all_of(&g, *s) >= *n) && many(&g, &i) == 1);
        assert!(g.kept(k).1.is_empty());
    }
}

#[test]
fn whatever_is_opened_is_opened_once() {
    let mut g = game();
    let mut kinds = std::collections::HashSet::new();
    'all: for x in -12..12 {
        for z in -12..12 {
            let c = IVec2::new(x, z);
            let holds = g.places.chunk(c).holds.clone();
            for (n, h) in holds.iter().enumerate() {
                if !kinds.insert(std::mem::discriminant(&h.kind)) { continue }
                g.drops.clear();
                g.settle(0, Ask::Open { chunk: c, hold: n as u16, luck: f32::INFINITY });
                let many = g.drops.len();
                assert!(g.drops.iter().all(|d| match d.what { Loot::Heap(h) => h.many > 0, Loot::Item(i) => i.wear() <= WORN_OUT }));
                g.news.clear();
                g.settle(0, Ask::Open { chunk: c, hold: n as u16, luck: 1.0 });
                assert_eq!(g.drops.len(), many, "{:?} gives twice", h.kind.name());
                says(&mut g, "HERE FIRST");
            }
            g.settle(0, Ask::Open { chunk: c, hold: u16::MAX, luck: 1.0 });
            if kinds.len() > 12 { break 'all }
        }
    }
    assert!(kinds.len() >= 5, "{}", kinds.len());
}

// ---- Cars ----

#[test]
fn a_car_takes_no_more_than_it_needs() {
    let mut g = game_at(OUT);
    let id = car(&mut g);
    let tank = g.cars[0].kind.facts().tank;
    g.refuel(id);
    says(&mut g, "1 FUEL MORE");
    g.hero.life.bag.put(heap(Stuff::Fuel, 30));
    g.cars[0].fuel = tank - 3.0;
    g.refuel(id);
    for _ in 0..600 { if g.work.is_none() { break } g.step(&Input::default()); }
    assert_eq!((g.cars[0].fuel, g.hero.life.bag.has(Stuff::Fuel)), (tank, 27));
    g.refuel(id);
    says(&mut g, "TANK IS FULL");
    // Somebody else was quicker, and then the car is gone.
    g.settle(0, Ask::Refuel { car: id, litres: 10.0 });
    g.settle(0, Ask::Refuel { car: 424_242, litres: 10.0 });
    assert_eq!(all_of(&g, Stuff::Fuel), 47, "ten for each");
    // How worn one is when it is found is a matter of luck.
    g.cars[0].parts = [1.0; PARTS.len()];
    for part in 0..PARTS.len() as u8 {
        let price = fix_price(usize::from(part));
        g.hero.life.bag = Bag::new();
        g.drops.clear();
        g.begin(Doing::Fix(id, part));
        says(&mut g, "NOTHING IS WRONG");
        g.cars[0].parts[usize::from(part)] = 0.2;
        g.begin(Doing::Fix(id, part));
        says(&mut g, "MORE");
        assert!(g.task.is_none() && g.work.is_none());
        g.hero.life.bag.put(price);
        g.begin(Doing::Fix(id, part));
        steady(&mut g);
        assert!(g.cars[0].parts[usize::from(part)] > 0.4 && g.hero.life.bag.has(price.what) == 0);
        // A friend has mended it meanwhile.
        g.hero.life.bag.put(price);
        g.begin(Doing::Fix(id, part));
        g.cars[0].parts[usize::from(part)] = 1.0;
        steady(&mut g);
        assert_eq!(g.hero.life.bag.has(price.what), price.many);
        g.settle(0, Ask::Fix { car: 424_242, part, by: 0.4 });
        assert_eq!(all_of(&g, price.what), u32::from(price.many) * 2);
    }
    g.settle(0, Ask::Fix { car: id, part: 200, by: 0.4 });
    g.settle(0, Ask::Service { car: 424_242 });
}

// ---- Tokens ----

#[test]
fn nobody_pays_for_nothing_or_sells_for_nothing() {
    let mut g = game();
    g.need_land(g.hero.at);
    let trader = g.places.made[&IVec2::ZERO].people.iter().position(|p| p.job == Job::Trader).expect("a trader") as u16;
    for level in [1, 60] {
        g.hero.life.level = level;
        g.hero.life.bag = Bag::new();
        for (n, (l, cost)) in g.stock(IVec2::ZERO, trader).into_iter().enumerate() {
            assert!(cost > 0 && cost <= ASKS_MOST, "{l:?} for {cost}");
            g.hero.life.bag = Bag::new();
            g.buy(IVec2::ZERO, trader, n);
            says(&mut g, "TOKENS MORE");
            // No room for it: it is not paid for.
            g.hero.life.bag.put(heap(Stuff::Token, 9999));
            match l { Loot::Heap(h) => { g.hero.life.bag.put(heap(h.what, 9999)); } Loot::Item(i) => g.hero.life.bag.items = vec![i; MOST_THINGS] }
            g.buy(IVec2::ZERO, trader, n);
            assert_eq!((g.hero.life.bag.has(Stuff::Token), g.drops.len()), (9999, 0), "{l:?}");
            assert_eq!(said(&mut g).len(), 1);
        }
        g.buy(IVec2::ZERO, trader, 5000);
    }
    // As rich as one can be: nothing is given away for tokens nobody can carry.
    for i in things() {
        g.hero.life.bag = Bag::new();
        g.hero.life.bag.put(heap(Stuff::Token, 9999));
        g.hero.life.bag.items = vec![i];
        assert!(!g.sell(0), "{}", i.name());
        says(&mut g, "CANNOT CARRY MORE TOKENS");
        g.hero.life.bag.pay(&[heap(Stuff::Token, item_fetches(&i))]);
        assert!(g.sell(0));
        assert_eq!((g.hero.life.bag.has(Stuff::Token), many(&g, &i)), (9999, 0));
    }
    for s in Stuff::ALL {
        for tokens in [0, 9999] {
            g.hero.life.bag = Bag::new();
            g.hero.life.bag.put(heap(Stuff::Token, tokens));
            g.hero.life.bag.put(heap(s, 10));
            let (had, before) = (g.hero.life.bag.has(s), g.hero.life.bag.has(Stuff::Token));
            g.sell_heap(s, 10);
            let sold = had - g.hero.life.bag.has(s);
            if s != Stuff::Token { assert_eq!(g.hero.life.bag.has(Stuff::Token) - before, heap_fetches(s, sold), "{s:?}"); assert!(sold == 0 || heap_fetches(s, sold) > 0) }
        }
    }
    // Won, or paid for something done: at their feet.
    g.hero.life.bag = Bag::new();
    g.hero.life.bag.put(heap(Stuff::Token, 9999));
    g.drops.clear();
    g.tell_one(0, Tell::Paid { tokens: 50, learned: 0.0, words: String::new() });
    assert_eq!(all_of(&g, Stuff::Token), 10_049);
    // And no lesson about what one knows all of.
    g.hero.life.skills[Skill::Guns as usize].0 = SKILL_MOST;
    g.take_lesson(Skill::Guns);
    says(&mut g, "NOTHING LEFT TO TEACH");
    assert_eq!(g.hero.life.bag.has(Stuff::Token), 9999);
    assert!(g.lesson().is_some());
}

#[test]
fn two_who_bring_the_same_at_once_are_not_both_out_of_it() {
    let mut g = game_at(OUT);
    let who = Hosting::default().welcome(&mut g, &Life::new("BO")).expect("there is room");
    let wants = heap(Stuff::Wood, 6);
    let at = g.hero.at;
    g.settle(0, Ask::Accept { quest: Quest { id: 0, what: Errand::Fetch(wants), name: "WOOD".into(), about: "WOOD.".into(), at, pays: 10, least: Rare::Plain, left: 1, met: false, chapter: None } });
    let quest = g.quests.iter().find(|q| q.what == Errand::Fetch(wants)).expect("taken on").id;
    g.settle(0, Ask::HandIn { quest });
    g.told.clear();
    g.settle(who, Ask::HandIn { quest });
    assert!(g.told.iter().any(|(to, t)| *to == Some(who) && matches!(t, Tell::Refund(h) if *h == [wants])));
}
