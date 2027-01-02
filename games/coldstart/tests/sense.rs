//! What stops what: walls, glass, doors, cars and the train, for blows, shots, blasts, light, warmth and eyes.
//! And that a few words are true. Each of these was wrong once.

use coldstart::{
    data::{happenings::HAPPENINGS, recipes::Works, stuff::{Element, Stuff, heap}},
    sim::{
        Game, Input,
        body::Life,
        car::Car,
        chunk::CarKind,
        game::{Ask, Keep, News},
        places::What,
        world::{chunk_of, train},
    },
};
use coldstart::data::foes::{How, Kind};
use glam::{IVec2, Vec2, Vec3};

const BODY: usize = 3;
const TYRES: usize = 1;
const BATTERY: usize = 2;

/// A game out in the open where nothing is but what a test puts there. Flat enough for all of them.
fn open() -> (Game, Vec3) {
    let mut g = Game::new(5, Life::new("TEST"));
    g.clock = 200.0;
    g.first_fell = true;
    g.met = u128::MAX;
    let spot = field(&mut g);
    g.move_to(spot);
    for _ in 0..3 { g.step(&Input::default()) }
    g.foes.clear();
    g.cars.clear();
    g.events.clear();
    let at = g.hero.at;
    (g, at)
}

/// Twelve metres round with nothing in it.
fn field(g: &mut Game) -> Vec3 {
    for n in 0..4000 {
        let p = Vec2::new(300.0 + (n % 60) as f32 * 9.0, 300.0 + (n / 60) as f32 * 9.0);
        if (p.x.rem_euclid(64.0) - 32.0).abs() > 18.0 || (p.y.rem_euclid(64.0) - 32.0).abs() > 18.0 { continue }
        let c = chunk_of(Vec3::new(p.x, 0.0, p.y));
        g.places.chunk(c);
        if g.places.world.rail(c) { continue }
        let y = g.places.ground(p.x, p.y);
        let clear = (-6..=6).all(|x| (-6..=6).all(|z| {
            let q = p + Vec2::new(x as f32, z as f32) * 2.0;
            let up = g.places.ground(q.x, q.y);
            (up - y).abs() < 0.25 && g.places.blocked(Vec3::new(q.x, up + 0.5, q.y), 0.7, 2.0).is_none()
        }));
        if clear { return Vec3::new(p.x, y + 0.05, p.y) }
    }
    panic!("no open field");
}

/// A house with a pane in it: the chunk, the pane, and which way is out.
fn pane(g: &mut Game) -> (IVec2, u16, Vec3, Vec3) {
    for x in 3..14 { for z in 3..14 {
        let c = IVec2::new(x, z);
        let k = g.places.chunk(c);
        for (n, w) in k.gates.iter().enumerate() {
            let n = n as u16;
            if w.door || w.out == Vec3::ZERO || g.places.shut(c, n).boards > 0 || !g.places.shut(c, n).shut() { continue }
            let (inside, outside) = (w.mid - w.out * 0.9, w.mid + w.out * 1.2);
            let low = inside.y - g.places.support(inside, 0.2, 0.3);
            if low > 2.0 || g.places.ground(outside.x, outside.z) < w.mid.y - 2.4 || k.home(inside).is_none() { continue }
            let first = g.places.ray(outside, -w.out, 2.1);
            let back = g.places.ray(inside, w.out, 2.1);
            if first.is_some_and(|s| s.what == What::Gate(c, n)) && back.is_some_and(|s| s.what == What::Gate(c, n)) { return (c, n, w.mid, w.out) }
        }
    } }
    panic!("no pane");
}

fn strike(kind: Kind) -> usize {
    kind.facts().attacks.iter().position(|a| matches!(a.how, How::Swipe)).expect("it swipes")
}

fn park(g: &mut Game, kind: CarKind, at: Vec3) -> u32 {
    let mut c = Car::new(900, kind, at, 0.0, 1.0);
    c.parts = [1.0; 4];
    c.fuel = 20.0;
    c.used = true;
    g.cars.push(c);
    900
}

fn health(g: &Game) -> f32 { g.hero.life.health + g.hero.guard }

#[test]
fn a_closed_car_takes_the_blow_and_a_bike_does_not() {
    let (mut g, at) = open();
    let car = park(&mut g, CarKind::Hatch, at);
    g.ask(Ask::Sit { car, seat: 0 });
    assert_eq!(g.hero.seat, Some((car, 0)));
    let from = at + Vec3::new(1.4, 0.0, 0.0);
    let id = g.spawn(Kind::Husk, 1, from).id;
    let n = strike(Kind::Husk) as u8;
    let before = health(&g);
    g.hero.at = at;
    g.judge(id, n, from, Vec2::new(-1.0, 0.0));
    assert_eq!(health(&g), before, "it was behind sheet metal");
    let dented = g.cars[0].parts[BODY];
    assert!(dented < 1.0 && dented > 0.5, "{dented}");
    // With the body gone there is nothing left between.
    g.cars[0].parts[BODY] = 0.0;
    g.judge(id, n, from, Vec2::new(-1.0, 0.0));
    assert!(health(&g) < before);

    let (mut g, at) = open();
    let bike = park(&mut g, CarKind::Bike, at);
    g.ask(Ask::Sit { car: bike, seat: 0 });
    let id = g.spawn(Kind::Husk, 1, from).id;
    let before = health(&g);
    g.hero.at = at;
    g.judge(id, n, from, Vec2::new(-1.0, 0.0));
    assert!(health(&g) < before, "a bike is no shelter");
}

#[test]
fn a_blow_breaks_the_pane_first_and_hurts_only_then() {
    let (mut g, _) = open();
    let (c, n, mid, out) = pane(&mut g);
    let floor = g.places.support(mid - out * 0.9, 0.2, 0.3);
    let y = mid.y - 1.5;
    g.hero.at = mid - out * 0.75 - Vec3::Y * (mid.y - floor.max(y));
    let from = Vec3::new(mid.x, g.hero.at.y, mid.z) + out * 0.75;
    let id = g.spawn(Kind::Husk, 1, from).id;
    let way = -Vec2::new(out.x, out.z);
    let before = health(&g);
    let kind = strike(Kind::Husk) as u8;
    let mut blows = 0;
    while g.places.shut(c, n).shut() {
        g.judge(id, kind, from, way);
        assert_eq!(health(&g), before, "through the glass, after {blows}");
        blows += 1;
        assert!(blows < 40, "the pane never breaks");
    }
    g.judge(id, kind, from, way);
    assert!(health(&g) < before, "and now there is nothing between");
}

/// Somebody of theirs shoots along a line.
fn shoot(g: &mut Game, from: Vec3, dir: Vec3) {
    use coldstart::sim::game::{Shot, ShotKind, Whose};
    g.shots.push(Shot { id: 77, whose: Whose::Foe(0), at: from, vel: dir * 30.0, gravity: 0.0, kind: ShotKind::Bolt, harm: 30.0, reach: 0.0, element: Element::None, left: 2.0, level: 1 });
    for _ in 0..90 { g.step(&Input::default()) }
}

#[test]
fn their_shots_break_a_pane() {
    let (mut g, _) = open();
    let (c, n, mid, out) = pane(&mut g);
    g.move_to(mid + out * 6.0 + Vec3::Y);
    for _ in 0..4 {
        g.foes.clear();
        g.hero.life.health = 100.0;
        let side = Vec3::new(-out.z, 0.0, out.x) * 0.1;
        shoot(&mut g, mid + out * 1.5 + side, -out);
    }
    assert!(g.places.shut(c, n).broken);
}

#[test]
fn a_blast_breaks_glass_and_what_was_built_but_not_behind_a_wall() {
    let (mut g, at) = open();
    let (c, n, mid, out) = pane(&mut g);
    g.ask(Ask::Blasted { at: mid + out * 1.2, reach: 4.0, element: Element::None });
    assert!(g.places.shut(c, n).broken, "a pipe bomb before the window");

    let wall = at + Vec3::new(0.0, 0.0, -3.0);
    g.settle(0, Ask::Place { what: Works::Wall, at: wall, turn: 0 });
    g.settle(0, Ask::Place { what: Works::Chest, at: wall - Vec3::Z * 1.2, turn: 0 });
    let health = |g: &Game, what: Works| g.places.changed.values().flat_map(|k| &k.placed).find(|p| p.what == what).map(|p| p.health);
    let (was, behind) = (health(&g, Works::Wall).expect("a wall"), health(&g, Works::Chest));
    g.ask(Ask::Blasted { at: wall + Vec3::new(0.0, 1.0, 1.0), reach: 4.0, element: Element::None });
    assert!(health(&g, Works::Wall).is_none_or(|h| h < was));
    assert_eq!(health(&g, Works::Chest), behind, "the wall was between");
}

#[test]
fn shots_and_looks_stop_at_a_car_and_at_the_train() {
    let (mut g, at) = open();
    let car = park(&mut g, CarKind::Van, at + Vec3::new(4.0, 0.0, 0.0));
    let (a, b) = (at + Vec3::Y * 0.7, at + Vec3::new(8.0, 0.7, 0.0));
    assert!(!g.sees(a, b) && !g.sees(b, a));
    assert!(g.places.sees(a, b), "nothing else is there");
    assert!(matches!(g.line(a, Vec3::X, 20.0), Some(w) if w.what == What::Car(car)));
    // To somebody who sits in it one sees, and they see out.
    assert!(g.sees(a, at + Vec3::new(4.0, 0.7, 0.0)));
    shoot(&mut g, a + Vec3::X, Vec3::X);
    assert!(g.cars[0].parts[BODY] < 1.0);
    // Low down, where a wheel is.
    let tyre = at + Vec3::new(1.0, 0.35, 1.65);
    shoot(&mut g, tyre, Vec3::X);
    assert!(g.cars[0].parts[TYRES] < 1.0);
    // Past it, everything is as before.
    assert!(g.sees(a + Vec3::Z * 5.0, b + Vec3::Z * 5.0));

    let (wagon, _) = train::near(at, g.clock).next().expect("there is always one");
    // Below its windows: through those one looks, and shoots.
    let wagon = wagon - Vec3::Y * 1.2;
    let side = Vec3::X * 2.4;
    assert!(g.line(wagon + side, -Vec3::X, 4.8).is_some_and(|w| w.what == What::Wagon));
    assert!(!g.sees(wagon + side, wagon - side));
}

#[test]
fn a_flat_battery_has_no_horn_and_lamps_do_not_burn_for_ever() {
    let (mut g, at) = open();
    let car = park(&mut g, CarKind::Hatch, at);
    g.ask(Ask::Sit { car, seat: 0 });
    // Nobody finds the horn before they have sat down.
    for _ in 0..60 { g.step(&Input::default()) }
    assert!(g.sits_still());
    let horn = Input { horn: true, ..Input::default() };
    let honks = |g: &Game| g.news.iter().any(|n| matches!(n, News::Cue(coldstart::data::cues::Cue::CarHorn)));
    g.step(&horn);
    assert!(g.cars[0].honks || honks(&g));
    g.cars[0].parts[BATTERY] = 0.0;
    // What was heard of it before dies away first.
    for _ in 0..180 { g.step(&horn) }
    assert!(!g.cars[0].honks);
    assert!(g.hero.noise < 40.0, "{}", g.hero.noise);
    // Left standing with the lamps on.
    let (mut g, at) = open();
    park(&mut g, CarKind::Hatch, at + Vec3::X * 5.0);
    g.cars[0].lamps = true;
    g.cars[0].parts[BATTERY] = 0.0802;
    for _ in 0..240 { g.step(&Input::default()) }
    assert!(!g.cars[0].lamps && g.cars[0].parts[BATTERY] <= 0.08);
}

#[test]
fn who_hides_is_looked_for_from_outside() {
    let (mut g, _) = open();
    let (c, _, mid, out) = pane(&mut g);
    let at = mid - out * 1.2;
    let home = { let k = g.places.chunk(c); let h = k.home(at).expect("indoors").1; (h.min, h.max) };
    let within = |p: Vec3| p.cmpge(home.0).all() && p.cmple(home.1).all();
    assert!((0..300).all(|_| !within(g.guess(at, 0.05))), "nobody knows which room");
    let off = |g: &mut Game, seen: f32| (0..300).map(|_| { let p = g.guess(at, seen); Vec2::new(p.x - at.x, p.z - at.z).length() }).sum::<f32>() / 300.0;
    let (dark, dim, bright) = (off(&mut g, 0.12), off(&mut g, 0.4), off(&mut g, 1.0));
    assert!(dark > dim && dim > bright && bright < 4.0, "{dark} {dim} {bright}");
}

#[test]
fn a_lit_fire_is_put_out_and_only_then_taken_down() {
    let (mut g, at) = open();
    g.settle(0, Ask::Place { what: Works::Fire, at: at + Vec3::new(0.0, 0.0, -1.4), turn: 0 });
    (g.hero.yaw, g.hero.pitch) = (0.0, -0.7);
    let second = |g: &Game| g.prompt().and_then(|p| p.other);
    assert_eq!(second(&g).as_deref(), Some("PUT IT OUT"));
    let input = |down: bool| Input { other: down, pitch: -0.7, ..Input::default() };
    let lit = |g: &Game| g.places.changed.values().flat_map(|k| &k.placed).find(|p| p.what == Works::Fire).map(|p| p.on);
    for n in 0..40 { g.step(&input(n == 0)) }
    assert_eq!(lit(&g), Some(false));
    for _ in 0..4 { g.step(&input(false)) }
    assert_eq!(second(&g).as_deref(), Some("TAKE IT DOWN"));
    for n in 0..100 { g.step(&input(n == 0)) }
    assert_eq!(lit(&g), None);
}

#[test]
fn neither_light_nor_warmth_goes_through_a_wall() {
    let (mut g, at) = open();
    g.settle(0, Ask::Place { what: Works::Fire, at: at + Vec3::new(0.0, 0.0, -3.4), turn: 0 });
    let look = |g: &mut Game| { g.hero.at = at; for _ in 0..40 { g.step(&Input::default()) } (g.hero.fire_near, g.hero.lit) };
    let (warm, lit) = look(&mut g);
    assert!(warm && lit > 0.3, "{warm} {lit}");
    for x in [-2.0, 0.0, 2.0] { g.settle(0, Ask::Place { what: Works::Wall, at: at + Vec3::new(x, 0.0, -1.6), turn: 0 }) }
    let (warm, lit) = look(&mut g);
    assert!(!warm && lit < 0.1, "{warm} {lit}");
}

/// Lets what was begun go on until it is done.
fn works(g: &mut Game) {
    for _ in 0..600 { if g.work.is_none() { return } g.step(&Input::default()); }
    panic!("it is never done");
}

#[test]
fn no_more_is_poured_than_fits() {
    let (mut g, at) = open();
    let car = park(&mut g, CarKind::Hatch, at + Vec3::X * 3.0);
    let tank = g.cars[0].kind.facts().tank;
    g.hero.life.bag.put(heap(Stuff::Fuel, 10));
    let had = g.hero.life.bag.has(Stuff::Fuel);
    g.cars[0].fuel = tank - 3.2;
    g.refuel(car);
    works(&mut g);
    assert_eq!(had - g.hero.life.bag.has(Stuff::Fuel), 3);
    g.cars[0].fuel = tank;
    let had = g.hero.life.bag.has(Stuff::Fuel);
    g.refuel(car);
    assert!(g.work.is_none(), "a full tank wants nothing");
    assert_eq!(g.hero.life.bag.has(Stuff::Fuel), had);
}

#[test]
fn the_lamp_on_the_roof_points_to_where_the_story_goes() {
    for seed in [3, 5, 8, 13, 21, 34] {
        let mut g = Game::new(seed, Life::new("TEST"));
        g.chapter = 1;
        g.begin_story();
        let lamp = g.quests[0].at;
        g.chapter = 2;
        g.begin_story();
        let to = g.quests[0].at - lamp;
        let looks = coldstart::sim::story::lamp_looks(&g, lamp);
        assert!(Vec2::new(looks.sin(), looks.cos()).dot(Vec2::new(to.x, to.z).normalize()) > 0.99, "{seed}");
    }
}

#[test]
fn a_turret_is_fed_across_the_edge_of_the_land() {
    let (mut g, _) = open();
    let edge = Vec3::new(640.0, 0.0, 420.0);
    for x in 9..=10 { g.places.chunk(IVec2::new(x, 6)); }
    let y = g.places.ground(edge.x, edge.z);
    let (turret, chest) = (edge + Vec3::new(-1.0, y, 0.0), edge + Vec3::new(1.5, y, 0.0));
    g.settle(0, Ask::Place { what: Works::Turret, at: turret, turn: 0 });
    g.settle(0, Ask::Place { what: Works::Chest, at: chest, turn: 0 });
    let (c, id) = g.places.changed.iter().find_map(|(c, k)| k.placed.iter().find(|p| p.what == Works::Chest).map(|p| (*c, p.id))).expect("a chest");
    assert_ne!(chunk_of(turret), c);
    assert_eq!(g.fed_from(turret), None);
    g.settle(0, Ask::Store { chest: Keep::Chest(c, id), heap: Some(heap(Stuff::Light, 60)), item: None });
    assert_eq!(g.fed_from(turret), Some((c, id)));
}

#[test]
fn things_do_not_say_thank_you() {
    use coldstart::data::happenings::{Turn, turned};
    for h in &HAPPENINGS {
        if h.prop.speaks() || !h.turns.contains(&Turn::Honest) { continue }
        assert!(turned(Turn::Honest, h.prop).iter().all(|w| !w.contains("BLESS") && !w.starts_with("I ")), "{}", h.name);
    }
}
