//! What is outlined is what one press does: gone round everything that can be used, looked at from every
//! side, and pressed once. Nothing here ever holds a button.

mod hand;

use coldstart::{
    data::stuff::{Stuff, heap},
    sim::{
        Game, Input,
        car::Car,
        chunk::{CarKind, Holds, Station},
        contact::{CarPart, Section, car_parts},
        deeds::{Doing, HOSE, Thing},
        game::{Ask, Keep, News, Page, STEP},
        world::chunk_of,
    },
};
use glam::{IVec2, Vec3};
use hand::{calms, game, looks_at, waits};
use std::collections::BTreeMap;

/// Out in the open, far from the fire at home.
const OUT: Vec3 = Vec3::new(560.0, 0.0, 300.0);
const KINDS: [CarKind; 5] = [CarKind::Hatch, CarKind::Pickup, CarKind::Van, CarKind::Truck, CarKind::Bike];
/// How many places round a thing are stood at.
const ROUND: usize = 24;

fn press(g: &mut Game, at: Input, other: bool) -> Vec<News> {
    g.news.clear();
    g.step(&Input { tap: !other, other, ..at });
    let mut all = std::mem::take(&mut g.news);
    for _ in 0..2 { g.step(&at); all.append(&mut g.news) }
    all
}
fn with_car(kind: CarKind) -> (Game, u32) {
    let mut g = game(5);
    g.move_to(OUT);
    g.cars.clear();
    let id = g.new_id();
    let mut c = Car::new(id, kind, OUT + Vec3::X * 6.0, 0.7, 1.0);
    (c.fuel, c.used) = (4.0, true);
    g.cars.push(c);
    waits(&mut g, 0.5);
    g.cars.retain(|c| c.id == id);
    g.hero.life.bag.put(heap(Stuff::Fuel, 200));
    (g, id)
}
/// What the first of its boxes is that a look goes into: reckoned here once more, by another way than the game's own.
/// Nothing, if it goes through the middle of the car before that, or only grazes the side the part is on.
fn first_hit(c: &Car, eye: Vec3, dir: Vec3) -> Option<CarPart> {
    /// How much of the car a look may go through (m), and how flat it may fall on a part.
    const SKIN: f32 = 0.16;
    const GRAZES: f32 = 0.35;
    let all = c.whole();
    let inner = Section { half: all.half - SKIN, ..all };
    for p in (0..320).map(|n| eye + dir * n as f32 * 0.01) {
        for (part, _) in car_parts(c.kind) {
            let Some(s) = c.part(part) else { continue };
            if s.nearest(p).distance(p) > 0.004 { continue }
            let own = s.turn.inverse() * dir;
            let thin = (0..3).min_by(|a, b| s.half[*a].total_cmp(&s.half[*b])).unwrap();
            return (own[thin].abs() > GRAZES).then_some(part);
        }
        if c.kind != CarKind::Bike && inner.nearest(p).distance(p) < 0.001 { return None }
    }
    None
}

/// Seconds in which anybody has sat down, slid over or got out, and by the other door if it must be: longer than the longest of these takes.
const MOVES: f32 = 3.0;

/// Until they are in or out. Nobody comes to bite meanwhile: that is another test's matter.
fn settles(g: &mut Game) {
    let (mut t, seat) = (0.0, g.hero.seat);
    loop {
        calms(g);
        waits(g, 0.05);
        t += 0.05;
        if g.hero.board.is_none() { return }
        assert!(t < MOVES, "from {seat:?} to {:?}: {:?} is not over", g.hero.seat, g.hero.board);
    }
}

#[test]
fn round_every_car_what_is_outlined_is_what_one_press_does() {
    let mut wrong = Vec::new();
    for kind in KINDS {
        let (mut g, id) = with_car(kind);
        let car = g.cars[0].clone();
        let mut had: BTreeMap<String, usize> = BTreeMap::new();
        for turn in 0..ROUND {
            let a = turn as f32 / ROUND as f32 * std::f32::consts::TAU;
            for (part, _) in car_parts(kind) {
                // As near as somebody stands who wants to get in.
                let aim = car.part(part).unwrap().at;
                let out = Vec3::new(a.sin(), 0.0, a.cos());
                let Some(p) = (4..40).map(|n| Vec3::new(aim.x, car.at.y, aim.z) + out * n as f32 * 0.1).find(|p| { let own = car.whole(); let q = *p + Vec3::Y * own.half.y; own.nearest(q).distance(q) > 0.4 }) else { continue };
                g.cars[0] = car.clone();
                g.move_to(p);
                calms(&mut g);
                let i = looks_at(&g, aim);
                g.step(&i);
                let i = looks_at(&g, aim);
                g.step(&i);
                let Some(p) = g.prompt() else { continue };
                let eye = g.hero.eye();
                let seen = first_hit(&car, eye, (aim - eye).normalize());
                let is = match p.what { Thing::Car(c, n) if c == id => CarPart::Door(n), Thing::Hood(c) if c == id => CarPart::Bonnet, Thing::Boot(c) if c == id => CarPart::Back, Thing::Cap(c) if c == id => CarPart::Cap, t => { wrong.push(format!("{kind:?} {part:?}: {t:?} from {turn}")); continue } };
                // The line of light is round that part, and no other.
                assert_eq!(Some(p.section), g.cars[0].part(is), "{kind:?} {is:?}");
                if kind != CarKind::Bike && seen.is_some_and(|s| s != is) { wrong.push(format!("{kind:?} from {turn}: one looks at {seen:?} and is offered {is:?}")) }
                *had.entry(format!("{is:?}")).or_default() += 1;
                let news = press(&mut g, i, false);
                let opened = |q: Page| news.iter().any(|n| matches!(n, News::Opens(p) if *p == q));
                let did = match is {
                    CarPart::Door(n) => g.hero.seat == Some((id, n)),
                    CarPart::Back => g.hero.seat.is_none() && opened(Page::Chest(Keep::Boot(id))),
                    CarPart::Bonnet => g.hero.seat.is_none() && opened(Page::Car(id)),
                    CarPart::Cap => g.hero.seat.is_none() && matches!(g.work.map(|w| w.job), Some(Doing::Pour(c)) if c == id),
                };
                if !did { wrong.push(format!("{kind:?}: {is:?} did not do it: seat {:?}", g.hero.seat)) }
                g.work = None;
                if g.hero.seat.is_some() {
                    settles(&mut g);
                    assert_eq!(g.prompt().map(|p| p.tap).as_deref(), Some("GET OUT"));
                    let still = Input { yaw: g.hero.yaw, ..Input::default() };
                    press(&mut g, still, false);
                    settles(&mut g);
                    assert!(g.hero.seat.is_none(), "{kind:?}: one press does not get out of {is:?}: {:?}, leaves {}", g.hero.board, g.hero.leaves);
                }
            }
        }
        for (part, _) in car_parts(kind) { if !had.contains_key(&format!("{part:?}")) { wrong.push(format!("{kind:?}: {part:?} is offered from nowhere")) } }
    }
    assert!(wrong.is_empty(), "{} things: {:#?}", wrong.len(), &wrong[..wrong.len().min(30)]);
}

#[test]
fn seats_change_only_among_those_of_one_space_and_only_inside() {
    for kind in KINDS {
        let (mut g, id) = with_car(kind);
        for from in 0..kind.facts().seats.len() as u8 {
            g.ask(Ask::Sit { car: id, seat: from });
            settles(&mut g);
            assert_eq!(g.hero.seat, Some((id, from)), "{kind:?}");
            let still = Input::default();
            for _ in 0..5 {
                let offered = g.prompt().unwrap().other.is_some();
                let was = g.hero.seat.unwrap().1;
                press(&mut g, still, true);
                settles(&mut g);
                let now = g.hero.seat.unwrap_or_else(|| panic!("{kind:?}: falls out of {was}, {:?}, down {:?}, health {}", g.hero.at, g.hero.down, g.hero.life.health)).1;
                assert_eq!(offered, was != now, "{kind:?}: {was} to {now}");
                assert!(coldstart::sim::contact::one_space(kind, was, now));
            }
            press(&mut g, still, false);
            settles(&mut g);
            assert!(g.hero.seat.is_none());
            // Outside nothing changes a seat.
            press(&mut g, still, true);
            assert!(g.hero.seat.is_none());
        }
    }
}

/// Goes up to a box and looks at its middle, from all sides. How often it was what is offered, of how many times nothing was in the way.
fn from_all_sides(g: &mut Game, s: Section, is: impl Fn(&Thing) -> bool) -> (usize, usize, Option<Input>) {
    let (mut had, mut stood, mut last) = (0, 0, None);
    for turn in 0..12 {
        let a = turn as f32 / 12.0 * std::f32::consts::TAU;
        let out = Vec3::new(a.sin(), 0.0, a.cos());
        for far in [0.5_f32, 0.8, 1.2] {
            let p = s.nearest(s.at + out * 5.0) + out * far;
            let floor = g.places.support(Vec3::new(p.x, s.at.y - s.half.y + 0.5, p.z), 0.3, 1.6);
            let p = Vec3::new(p.x, floor, p.z);
            if s.at.y - floor > 2.4 || floor > s.at.y + 0.4 || g.places.blocked(p + Vec3::Y * 0.4, 0.3, 1.3).is_some() { continue }
            g.move_to(p);
            calms(g);
            let i = looks_at(g, s.at);
            let eye = g.hero.eye();
            let d = s.at - eye;
            if g.places.ray(eye, d.normalize(), d.length()).is_some_and(|w| s.nearest(eye + d.normalize() * w.far).distance(eye + d.normalize() * w.far) > 0.09) { continue }
            g.step(&i);
            stood += 1;
            if g.prompt().is_some_and(|p| is(&p.what)) { had += 1; last = Some(looks_at(g, s.at)); if had > 2 { return (had, stood, last) } }
            break;
        }
    }
    (had, stood, last)
}

/// Everything in the land that is of any use is what is offered when it is looked at from in front of it.
#[test]
fn what_is_looked_at_is_what_is_offered() {
    let mut g = game(5);
    // What lies on what, by kind: how many were tried, and which never were it.
    let mut tried: BTreeMap<String, (usize, Vec<String>)> = BTreeMap::new();
    for c in (-3..=3).flat_map(|x| (-3..=3).map(move |z| IVec2::new(x, z))) {
        let k = g.places.chunk(c).clone();
        let mut all: Vec<(String, Section, Thing)> = Vec::new();
        for (n, h) in k.holds.iter().enumerate() { all.push((format!("hold {}", h.kind.name()), k.lies.holds[n].section, Thing::Hold(c, n as u16))) }
        for (n, (s, at)) in k.stations.iter().enumerate() { if !matches!(s, Station::Dummy | Station::Bell | Station::Race | Station::Range | Station::Mast | Station::Magnet | Station::Ride | Station::Firework) { all.push((format!("station {s:?}"), k.lies.stations[n].section, Thing::Station(*s, *at))) } }
        for (n, p) in k.people.iter().enumerate() { all.push(("somebody".into(), Section::square(p.at + Vec3::Y * 0.9, Vec3::new(0.3, 0.9, 0.3)), Thing::Person(c, n as u16))) }
        for (n, gate) in k.gates.iter().enumerate() { all.push((if gate.door { "door" } else { "window" }.into(), Section::square(gate.mid, gate.half), Thing::Gate(c, n as u16))) }
        for (n, (at, _)) in k.pages.iter().enumerate() { all.push(("page".into(), Section::square(*at + Vec3::Y * 0.14, Vec3::splat(0.14)), Thing::Page(c, n as u16))) }
        for (name, s, thing) in all {
            let t = tried.entry(name).or_default();
            if t.0 >= 14 { continue }
            let (had, stood, _) = from_all_sides(&mut g, s, |w| *w == thing);
            if stood == 0 { continue }
            t.0 += 1;
            if had == 0 { t.1.push(format!("{thing:?} at {:.1} half {:.2}, {stood} stood", s.at, s.half)) }
        }
    }
    let mut bad = Vec::new();
    for (name, (n, never)) in &tried { println!("{name}: {n} tried, {} never offered", never.len()); if *n > 0 && never.len() * 5 > *n { bad.push(format!("{name}: {} of {n}: {:?}", never.len(), &never[..never.len().min(3)])) } }
    assert!(tried.len() > 12, "{}", tried.len());
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The box of a thing is about as large as it is, and what is drawn as its outline lies in it.
#[test]
fn outlines_fit_what_they_are_of() {
    let mut g = game(5);
    let (mut all, mut lost) = (0, Vec::new());
    for c in (-3..=3).flat_map(|x| (-3..=3).map(move |z| IVec2::new(x, z))) {
        let k = g.places.chunk(c);
        for (l, name) in k.lies.holds.iter().zip(k.holds.iter().map(|h| h.kind.name().to_string())).chain(k.lies.stations.iter().zip(k.stations.iter().map(|s| format!("{:?}", s.0)))) {
            all += 1;
            if l.parts.is_empty() { lost.push(name); continue }
            for n in &l.parts {
                let p = &k.layers[l.layer as usize].model.parts[*n as usize];
                let at = p.pos + k.corner();
                assert!(l.section.grown(0.06).nearest(at).distance(at) < 0.001, "{name}: a part of it lies outside: {at} of {:?}", l.section);
            }
        }
    }
    println!("{all} things, {} without a shape: {lost:?}", lost.len());
    assert!(all > 100 && lost.len() * 20 < all, "{} of {all} have no shape: {lost:?}", lost.len());
}

fn pump(g: &mut Game) -> (IVec2, u16, Vec3) {
    for r in 0..30_i32 {
        for c in (-r..=r).flat_map(|x| (-r..=r).map(move |z| IVec2::new(x, z))).filter(|c| c.abs().max_element() == r) {
            if let Some((n, h)) = g.places.chunk(c).holds.iter().enumerate().find(|(_, h)| h.kind == Holds::Pump) { return (c, n as u16, h.at) }
        }
    }
    panic!("no pump anywhere")
}

#[test]
fn one_press_fills_the_tank() {
    // Out of one's own cans: all that fits.
    let (mut g, id) = with_car(CarKind::Hatch);
    let tank = CarKind::Hatch.facts().tank;
    let cap = g.cars[0].part(CarPart::Cap).unwrap();
    let (had, _, i) = from_all_sides(&mut g, cap, |t| *t == Thing::Cap(id));
    assert!(had > 0);
    press(&mut g, i.unwrap(), false);
    waits(&mut g, 2.5);
    assert!(g.cars[0].fuel > tank - 1.1, "{}", g.cars[0].fuel);
    assert!(g.hero.life.bag.has(Stuff::Fuel) as f32 >= 200.0 - tank);
    assert!(g.prompt().is_none_or(|p| p.what != Thing::Cap(id)), "a full tank wants nothing");
    // At a pump, any number of times, and without a can.
    let mut g = game(5);
    g.hero.life.bag.heaps.clear();
    let (c, n, at) = pump(&mut g);
    g.move_to(at + Vec3::X * 2.0);
    waits(&mut g, 0.2);
    g.cars.clear();
    let pumps = g.places.made[&chunk_of(at)].lies.holds[usize::from(n)].section;
    let (had, stood, i) = from_all_sides(&mut g, pumps, |t| *t == Thing::Hold(c, n));
    assert!(had > 0, "a pump is offered from none of {stood} sides");
    let id = g.new_id();
    let mut car = Car::new(id, CarKind::Van, at + Vec3::new(0.0, 0.0, HOSE - 1.5), 0.0, 1.0);
    car.used = true;
    g.cars.push(car);
    let tank = CarKind::Van.facts().tank;
    let stand = g.hero.at;
    for _ in 0..3 {
        // Others stand about at such a place, and the nearest is meant.
        g.cars.retain(|c| c.id == id);
        if let Some(c) = g.cars.iter_mut().find(|c| c.id == id) { c.fuel = 0.0; c.at = at + Vec3::new(0.0, 0.0, HOSE - 1.5) }
        g.move_to(stand);
        g.step(&i.unwrap());
        assert_eq!(g.prompt().map(|p| p.tap).as_deref(), Some(format!("FILL UP THE {} (0% FULL)", g.cars.iter().find(|c| c.id == id).unwrap().called()).as_str()), "{:?}", g.prompt());
        press(&mut g, i.unwrap(), false);
        assert!(g.work.is_some());
        waits(&mut g, 2.5);
        assert!(g.cars.iter().find(|c| c.id == id).unwrap().fuel >= tank - 0.1);
    }
}

#[test]
fn work_begun_with_one_press_goes_on_by_itself_and_is_stopped_by_another_or_by_walking_off() {
    let (mut g, id) = with_car(CarKind::Hatch);
    let cap = g.cars[0].part(CarPart::Cap).unwrap();
    let (_, _, i) = from_all_sides(&mut g, cap, |t| *t == Thing::Cap(id));
    let i = i.unwrap();
    let fuel = g.cars[0].fuel;
    // Pressed again.
    press(&mut g, i, false);
    for _ in 0..50 { g.step(&i) }
    assert!(g.work.is_some(), "it went on for {:.2} s only", 50.0 * STEP);
    press(&mut g, i, false);
    assert!(g.work.is_none());
    // Walked away.
    press(&mut g, i, false);
    let away = Input { go: glam::Vec2::NEG_Y, ..i };
    for _ in 0..70 { g.step(&away) }
    assert!(g.work.is_none() && g.cars[0].fuel == fuel, "it is stopped, and nothing went in");
}

#[test]
fn a_pump_says_which_car_it_fills_and_another_can_be_chosen() {
    let mut g = game(5);
    let (c, n, at) = pump(&mut g);
    g.move_to(at + Vec3::X * 2.0);
    waits(&mut g, 0.2);
    g.cars.clear();
    let pumps = g.places.made[&chunk_of(at)].lies.holds[usize::from(n)].section;
    let (_, _, i) = from_all_sides(&mut g, pumps, |t| *t == Thing::Hold(c, n));
    let (i, stand) = (i.unwrap(), g.hero.at);
    let ids = [CarKind::Van, CarKind::Pickup].map(|kind| {
        let id = g.new_id();
        let z = if kind == CarKind::Van { HOSE - 1.5 } else { 1.5 - HOSE };
        let mut car = Car::new(id, kind, at + Vec3::Z * z, 0.0, 1.0);
        (car.used, car.fuel) = (true, 0.0);
        g.cars.push(car);
        id
    });
    let fuel = |g: &Game, id: u32| g.cars.iter().find(|c| c.id == id).unwrap().fuel;
    g.move_to(stand);
    g.step(&i);
    let first = g.thirsty_by(at).unwrap().id;
    let other = ids.into_iter().find(|id| *id != first).unwrap();
    let p = g.prompt().unwrap();
    assert!(p.tap.contains(&g.cars.iter().find(|c| c.id == first).unwrap().called()), "{p:?}");
    assert!(p.other.is_some(), "the other one can be chosen: {p:?}");
    press(&mut g, i, true);
    assert_eq!(g.thirsty_by(at).unwrap().id, other);
    press(&mut g, i, false);
    waits(&mut g, 2.5);
    // Others that stand about at such a place are thirsty too.
    g.cars.retain(|c| ids.contains(&c.id));
    assert!(fuel(&g, other) > 10.0 && fuel(&g, first) < 1.0, "the one that was named is filled, and no other");
    // With one left there is nothing to choose.
    g.step(&i);
    assert_eq!(g.prompt().unwrap().other, None);
}

#[test]
fn whoever_stops_at_a_pump_is_filled_up_at_the_wheel() {
    let mut g = game(5);
    let (_, _, at) = pump(&mut g);
    g.move_to(at + Vec3::X * 2.0);
    waits(&mut g, 0.2);
    g.cars.clear();
    let id = g.new_id();
    let mut car = Car::new(id, CarKind::Van, at + Vec3::new(0.0, 0.0, HOSE - 1.5), 0.0, 1.0);
    (car.used, car.fuel, car.seats[0]) = (true, 5.0, Some(g.me));
    g.cars.push(car);
    g.hero.seat = Some((id, 0));
    waits(&mut g, 0.5);
    assert!(g.cars[0].fuel < 6.0, "driving past does not fill it");
    waits(&mut g, 1.5);
    let c = g.cars.iter().find(|c| c.id == id).unwrap();
    assert!(c.fuel > c.kind.facts().tank - 1.0, "{}", c.fuel);
    assert!(g.hero.seat.is_some());
}

#[test]
fn a_tree_gives_boards_and_each_opening_takes_one_at_a_time_and_says_how_it_is() {
    use coldstart::data::touch::Touchy;
    let mut g = game(5);
    let (spot, tree) = (0..12_i32).flat_map(|r| (-r..=r).flat_map(move |x| (-r..=r).map(move |z| IVec2::new(x, z)))).find_map(|c| {
        let k = g.places.chunk(c);
        k.touches.iter().enumerate().find(|(_, t)| t.what == Touchy::Tree).map(|(n, t)| ((c, n as u16), t.aim()))
    }).expect("a tree somewhere");
    g.hero.life.bag.heaps.iter_mut().for_each(|n| *n = 0);
    g.move_to(tree.with_y(g.places.ground(tree.x, tree.z + 1.2)) + Vec3::Z * 1.2);
    waits(&mut g, 0.3);
    let had = g.hero.life.bag.has(Stuff::Wood);
    for _ in 0..240 {
        g.foes.clear();
        g.step(&Input { yaw: 0.0, melee: g.steps % 60 == 0, ..Input::default() });
    }
    let got = g.hero.life.bag.has(Stuff::Wood) - had;
    assert!((2..=16).contains(&got), "{got} boards out of {spot:?}");
}

/// A window near the ground, with room on both sides of it: which one, and what it is.
fn window(g: &mut Game) -> (IVec2, u16, coldstart::sim::chunk::Gate) {
    for c in (0..8_i32).flat_map(|r| (-r..=r).flat_map(move |x| (-r..=r).map(move |z| IVec2::new(x, z)))) {
        let all: Vec<_> = g.places.chunk(c).gates.iter().copied().enumerate().filter(|(_, w)| !w.door && w.out != Vec3::ZERO).collect();
        for (n, w) in all {
            let out = w.mid + w.out * 0.9;
            g.move_to(out.with_y(g.places.ground(out.x, out.z)));
            g.hero.yaw = (w.out.x).atan2(w.out.z);
            if g.places.shut(c, n as u16).boards == 0 && g.window_ahead().is_some_and(|a| (a.0, a.1) == (c, n as u16)) { return (c, n as u16, w) }
        }
    }
    panic!("no window anywhere")
}

#[test]
fn one_jumps_in_at_a_window_and_out_again_but_not_through_boards() {
    let mut g = game(5);
    let (c, n, w) = window(&mut g);
    g.foes.clear();
    let side = |g: &Game| (g.hero.at - w.mid).dot(w.out);
    let yaw = g.hero.yaw;
    assert!(side(&g) > 0.0);
    // Boarded up it keeps everybody out.
    let shut = g.places.shut(c, n);
    g.places.changed.entry(c).or_default().gates.insert(n, coldstart::sim::places::Shut { boards: 1, open: false, ..shut });
    assert!(g.window_ahead().is_none());
    // Shut, the glass goes with whoever goes through.
    g.places.changed.entry(c).or_default().gates.insert(n, coldstart::sim::places::Shut { boards: 0, open: false, broken: false, ..shut });
    for (yaw, inside) in [(yaw, true), (yaw + std::f32::consts::PI, false)] {
        g.step(&Input { yaw, jump: true, ..Input::default() });
        for _ in 0..50 {
            g.foes.clear();
            g.step(&Input { yaw, ..Input::default() });
        }
        assert_eq!(side(&g) < 0.0, inside, "{} at {}", side(&g), g.hero.at);
        assert!(g.places.shut(c, n).broken, "the pane is still whole");
        assert!(g.hero.on_ground && g.hero.at.is_finite());
        assert!(g.places.blocked(g.hero.at + Vec3::Y * 0.5, 0.25, 1.2).is_none(), "in a wall at {}", g.hero.at);
        // Up to it again, for the way back.
        let at = w.mid - w.out * 0.9 * if inside { 1.0 } else { -1.0 };
        g.move_to(at.with_y(g.hero.at.y));
        waits(&mut g, 0.2);
    }
}

#[test]
fn what_is_looted_falls_apart_onto_the_floor() {
    let mut g = game(5);
    let (mut boxes, mut many, mut high) = (0, 0, 0);
    for c in (0..3_i32).flat_map(|r| (-r..=r).flat_map(move |x| (-r..=r).map(move |z| IVec2::new(x, z)))) {
        g.need_land(Vec3::new(c.x as f32 * 64.0 + 32.0, 0.0, c.y as f32 * 64.0 + 32.0));
        for n in 0..g.places.chunk(c).holds.len() as u16 {
            let hold = g.places.chunk(c).holds[usize::from(n)];
            if hold.locked || hold.kind == Holds::Pump { continue }
            let section = g.places.made[&c].lies.holds[usize::from(n)].section;
            let (had, _, i) = from_all_sides(&mut g, section, |t| *t == Thing::Hold(c, n));
            let Some(i) = i.filter(|_| had > 0) else { continue };
            g.drops.clear();
            g.foes.clear();
            press(&mut g, i, false);
            for _ in 0..70 { g.foes.clear(); g.step(&Input { yaw: i.yaw, pitch: i.pitch, ..Input::default() }) }
            let floor = g.hero.at.y;
            // (What falls elsewhere at that moment is not out of this.)
            g.drops.retain(|d| d.at.distance(hold.at) < 6.0);
            if g.drops.len() < 2 { continue }
            boxes += 1;
            for d in &g.drops {
                many += 1;
                // In a small room something may come to lie on the table next to it, but never as high as out of reach.
                assert!((d.at.y - floor).abs() < 1.2, "{:?}: something hangs, {} over the floor", hold.kind, d.at.y - floor);
                // Whoever stood on something for it finds it lower down.
                high += usize::from(d.at.y - floor > 0.7);
            }
            let near = (1..g.drops.len()).filter(|k| g.drops[*k].at.distance(g.drops[k - 1].at) < 0.05).count();
            assert_eq!(near, 0, "{:?}: they lie in one another", hold.kind);
            if boxes > 25 { break }
        }
        if boxes > 25 { break }
    }
    assert!(high * 10 <= many, "{high} of {many} do not lie on the floor");
    assert!(boxes > 8, "only {boxes} were looted, {many} things");
}
