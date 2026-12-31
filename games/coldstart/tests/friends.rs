//! Three and more in one world, without a line between them: what one does is there for the others, and
//! nothing that goes from hand to hand grows, or is lost on the way.

use coldstart::{
    data::{happenings::Turn, recipes::Works, skills::Perk, stuff::{Rare, Stuff, heap}},
    sim::{
        Game, Input,
        bag::Item,
        body::Life,
        car::Car,
        chunk::CarKind,
        director::{Event, Stage},
        far::{Hosting, Visiting},
        game::{Ask, Keep, Tell, Who},
        loot::{CHEST_HOLDS, Loot, thing},
        story::{Errand, Quest},
        world::chunk_of,
    },
};
use glam::{Vec2, Vec3};

/// Out in the country, far from the fire at home.
const FAR: Vec3 = Vec3::new(560.0, 0.0, 300.0);
/// Steps after which what one does is seen by another guest: there, and on, each shown a little later.
const SHOWN: usize = 16;

/// One who keeps the world, and the others.
struct Party { host: Game, hosting: Hosting, guests: Vec<(Game, Visiting, Input)> }

impl Party {
    fn new(guests: &[&str]) -> Self {
        let mut p = Self { host: Game::new(5, Life::new("AL")), hosting: Hosting::default(), guests: Vec::new() };
        // Nothing that comes by may change what is counted here.
        p.host.hero.life.bag.heaps.clear();
        for g in guests { p.comes(Life::new(g)) }
        p.turns(4);
        p
    }
    fn comes(&mut self, mut life: Life) {
        life.bag.heaps.clear();
        let who = self.hosting.welcome(&mut self.host, &life).expect("there is room");
        let g = Game::guest(self.host.places.world.seed, self.host.clock, who, life);
        self.guests.push((g, Visiting::default(), Input::default()));
    }
    fn turn(&mut self) {
        for (g, v, _) in &mut self.guests { for (up, _) in v.after(g) { self.hosting.hear(&mut self.host, g.me, up) } }
        self.host.step(&Input::default());
        for (who, word, _) in self.hosting.after(&mut self.host) { let (g, v, _) = &mut self.guests[usize::from(who) - 1]; v.hear(g, word) }
        for (g, _, i) in &mut self.guests { g.step(i) }
    }
    fn turns(&mut self, n: usize) {
        for _ in 0..n { self.turn() }
    }
    /// The guest of that number, from 1 on.
    fn guest(&mut self, who: Who) -> &mut Game { &mut self.guests[usize::from(who) - 1].0 }
    fn all_go_to(&mut self, at: Vec3) {
        self.host.move_to(at);
        for (n, (g, ..)) in self.guests.iter_mut().enumerate() { g.move_to(at + Vec3::X * 2.0 * (n + 1) as f32) }
        self.turns(6);
    }
    /// A car that has been driven before.
    fn car(&mut self, at: Vec3) -> u32 {
        let id = self.host.new_id();
        let mut c = Car::new(id, CarKind::Hatch, at, 0.0, 1.0);
        (c.fuel, c.used) = (20.0, true);
        self.host.cars.push(c);
        id
    }
}

fn car(g: &Game, id: u32) -> Option<&Car> { g.cars.iter().find(|c| c.id == id) }
fn chest_at(g: &mut Game, at: Vec3) -> Keep {
    g.settle(0, Ask::Place { what: Works::Chest, at, turn: 0 });
    let c = chunk_of(at);
    Keep::Chest(c, g.places.changed[&c].placed.iter().rfind(|p| p.what == Works::Chest).expect("it stands").id)
}

#[test]
fn whoever_comes_last_is_seen_by_all() {
    let mut p = Party::new(&["BO", "CY", "DI"]);
    let names = |g: &Game| { let mut n: Vec<String> = g.mates.iter().map(|m| m.name.clone()).collect(); n.sort(); n };
    assert_eq!(names(&p.host), ["BO", "CY", "DI"]);
    assert_eq!(names(p.guest(1)), ["AL", "CY", "DI"]);
    assert_eq!(names(p.guest(2)), ["AL", "BO", "DI"]);
    assert_eq!(names(p.guest(3)), ["AL", "BO", "CY"]);
    // They are where they are, for each other as well as for whoever keeps the world.
    p.guest(3).move_to(FAR);
    p.turns(SHOWN);
    let at = p.guest(3).hero.at;
    assert!(p.guest(1).mates.iter().any(|m| m.name == "DI" && m.at.distance(at) < 1.0));
    p.hosting.part(&mut p.host, 2);
    let words = p.hosting.after(&mut p.host);
    for (who, word, _) in words { let (g, v, _) = &mut p.guests[usize::from(who) - 1]; v.hear(g, word) }
    assert_eq!(names(p.guest(1)), ["AL", "DI"]);
}

#[test]
fn a_magpie_finds_more_and_makes_nothing_of_what_was_there() {
    let mut p = Party::new(&["BO"]);
    p.guest(1).hero.life.perks.push(Perk::Magpie);
    p.host.hero.life.perks.push(Perk::Magpie);
    let has = |p: &Party| p.guests[0].0.hero.life.bag.has(Stuff::Token);
    // Found: more.
    p.host.tell_one(1, Tell::Give(Loot::Heap(heap(Stuff::Token, 100))));
    p.turns(3);
    let found = has(&p);
    assert_eq!(found, 140);
    // Put away, taken out, put down, picked up and handed to and fro: the same.
    for _ in 0..3 {
        p.guest(1).hero.life.bag.pay(&[heap(Stuff::Token, 100)]);
        p.guest(1).ask(Ask::Store { chest: Keep::Stash, heap: Some(heap(Stuff::Token, 100)), item: None });
        p.turns(3);
        p.guest(1).ask(Ask::Fetch { chest: Keep::Stash, heap: Some(heap(Stuff::Token, 100)), item: None });
        p.turns(3);
    }
    assert_eq!(has(&p), found);
    p.guest(1).give_heap(Stuff::Token, 100, Some(0));
    p.turns(3);
    assert_eq!((has(&p), p.host.hero.life.bag.has(Stuff::Token)), (40, 100));
    p.host.give_heap(Stuff::Token, 100, Some(1));
    p.turns(3);
    let at = p.guest(1).hero.at;
    p.guest(1).hero.life.bag.pay(&[heap(Stuff::Token, 100)]);
    p.guest(1).ask(Ask::Leave { at, heaps: vec![heap(Stuff::Token, 100)] });
    p.turns(3);
    let id = p.host.drops.last().expect("it lies there").id;
    p.guest(1).ask(Ask::Grab { id });
    p.turns(3);
    assert_eq!(has(&p), found);
}

#[test]
fn a_quartermaster_shares_whoever_that_is() {
    let mut p = Party::new(&["BO", "CY"]);
    p.all_go_to(FAR);
    p.guest(1).hero.life.perks.push(Perk::Quartermaster);
    p.turns(6);
    let rounds = |g: &Game| g.hero.life.bag.has(Stuff::Heavy);
    let picks_up = |p: &mut Party, who: Who| {
        // High up, so that nobody else has it first.
        let at = p.host.of(who) + Vec3::Y * 9.0;
        p.host.throw(Loot::Heap(heap(Stuff::Heavy, 20)), at, 0.0);
        let id = p.host.drops.last().expect("it falls").id;
        p.host.settle(who, Ask::Grab { id });
        p.turns(4);
    };
    picks_up(&mut p, 1);
    assert_eq!((rounds(&p.host), rounds(p.guest(1)), rounds(p.guest(2))), (10, 20, 10));
    // Nobody else does, and what was somebody's before is not shared again.
    picks_up(&mut p, 2);
    assert_eq!((rounds(&p.host), rounds(p.guest(1)), rounds(p.guest(2))), (10, 20, 30));
    let at = p.host.of(1) + Vec3::Y * 9.0;
    p.host.settle(0, Ask::Leave { at, heaps: vec![heap(Stuff::Heavy, 20)] });
    let id = p.host.drops.last().expect("it falls").id;
    p.host.settle(1, Ask::Grab { id });
    p.turns(4);
    assert_eq!((rounds(&p.host), rounds(p.guest(1)), rounds(p.guest(2))), (10, 40, 30));
}

#[test]
fn what_finds_no_place_comes_back() {
    let mut p = Party::new(&["BO"]);
    p.all_go_to(FAR);
    let at = p.host.hero.at + Vec3::new(0.0, 0.0, 3.0);
    let chest = chest_at(&mut p.host, at);
    let mut rng = oz_core::rng::Rng::new(4);
    let mut some = || thing(&mut rng, 2, 1.0, Rare::Plain, Some(3));
    let full: Vec<Item> = (0..CHEST_HOLDS).map(|_| some()).collect();
    for i in full { p.host.settle(0, Ask::Store { chest, heap: None, item: Some(i) }) }
    let core = some();
    // Something is worn already, or it would be put on.
    p.guest(1).hero.life.core = Some(some());
    p.guest(1).ask(Ask::Store { chest, heap: None, item: Some(core) });
    p.turns(3);
    assert_eq!(p.guest(1).hero.life.bag.items.iter().filter(|i| **i == core).count(), 1);
    assert_eq!(p.host.kept(chest).1.len(), CHEST_HOLDS);
    // One that somebody has taken down meanwhile, and the back of a car that is not there.
    for gone in [Keep::Chest(chunk_of(at), 999_999), Keep::Boot(999_999)] {
        let had = p.guest(1).hero.life.bag.has(Stuff::Wood);
        p.guest(1).ask(Ask::Store { chest: gone, heap: Some(heap(Stuff::Wood, 9)), item: None });
        p.turns(3);
        assert_eq!(p.guest(1).hero.life.bag.has(Stuff::Wood), had + 9, "{gone:?}");
    }
    // Room for some of it.
    p.host.settle(0, Ask::Store { chest, heap: Some(heap(Stuff::Wood, u16::MAX - 4)), item: None });
    let had = p.guest(1).hero.life.bag.has(Stuff::Wood);
    p.guest(1).ask(Ask::Store { chest, heap: Some(heap(Stuff::Wood, 9)), item: None });
    p.turns(3);
    assert_eq!((p.guest(1).hero.life.bag.has(Stuff::Wood), p.host.kept(chest).0[Stuff::Wood as usize]), (had + 5, u16::MAX));
}

#[test]
fn what_is_handed_to_somebody_who_left_comes_back() {
    let mut p = Party::new(&["BO"]);
    p.guest(1).ask(Ask::Hand { to: 3, what: Loot::Heap(heap(Stuff::Wood, 7)) });
    p.turns(3);
    assert_eq!(p.guest(1).hero.life.bag.has(Stuff::Wood), 7);
}

#[test]
fn what_falls_from_whoever_is_far_away_by_now_lies_there() {
    let mut p = Party::new(&["BO"]);
    let left = p.host.hero.at + Vec3::Y * 5.0;
    p.guest(1).move_to(FAR);
    p.turns(6);
    p.guest(1).ask(Ask::Leave { at: left, heaps: vec![heap(Stuff::Scrap, 12)] });
    p.turns(2);
    assert!(p.host.drops.iter().any(|d| d.what == Loot::Heap(heap(Stuff::Scrap, 12))));
    // A thing thrown from a place where they are not is theirs still.
    let blade = p.guest(1).hero.life.blade;
    p.guest(1).ask(Ask::Toss { at: left, vel: Vec3::ZERO, item: blade });
    p.turns(3);
    assert!(p.guest(1).hero.life.bag.items.contains(&blade));
}

#[test]
fn a_car_out_of_sight_is_forgotten_and_found_again() {
    let mut p = Party::new(&["BO"]);
    p.all_go_to(FAR);
    let id = p.car(FAR + Vec3::new(8.0, 0.3, 0.0));
    p.turns(6);
    assert!(car(p.guest(1), id).is_some());
    // It is driven away, which the guest does not see.
    let there = FAR + Vec3::new(700.0, 0.3, 0.0);
    for c in &mut p.host.cars { if c.id == id { c.at = there } }
    p.turns(6);
    assert!(car(p.guest(1), id).is_none(), "it stands where it stood");
    p.guest(1).move_to(there + Vec3::X * 6.0);
    p.turns(SHOWN);
    let at = car(&p.host, id).expect("it").at;
    assert!(car(p.guest(1), id).is_some_and(|c| c.at.distance(at) < 1.0));
}

#[test]
fn one_goes_straight_into_a_friends_car_and_keeps_ones_seat() {
    let mut p = Party::new(&["BO", "CY"]);
    p.guest(1).move_to(FAR);
    let id = p.car(FAR + Vec3::new(3.0, 0.3, 0.0));
    p.turns(6);
    p.guest(1).ask(Ask::Sit { car: id, seat: 0 });
    p.turns(6);
    assert_eq!(p.guest(1).hero.seat, Some((id, 0)));
    // Asked twice, it is the same seat.
    p.guest(1).ask(Ask::Sit { car: id, seat: 0 });
    p.turns(6);
    assert_eq!(p.guest(1).hero.seat, Some((id, 0)));
    // Somebody sits in it, so everybody knows where it is, however far away.
    assert!(car(p.guest(2), id).is_some_and(|c| c.seats[0] == Some(1)));
    p.guest(2).go_to(1);
    p.turns(6);
    assert_eq!(p.guest(2).hero.seat, Some((id, 1)));
    // Nobody takes the wheel of an empty one from across the world.
    let other = p.car(Vec3::new(60.0, 0.3, 60.0));
    p.guest(1).ask(Ask::Sit { car: other, seat: 0 });
    p.turns(6);
    assert_eq!(p.guest(1).hero.seat, Some((id, 0)));
}

#[test]
fn a_guest_pushes_a_car_as_far_as_the_host_does() {
    // Who drives, how far the other car was pushed, and where the guest sees it.
    let push = |who: Who| {
        let mut p = Party::new(&["BO"]);
        p.all_go_to(FAR);
        let id = p.car(FAR + Vec3::new(8.0, 0.3, 0.0));
        let mine = p.car(FAR + Vec3::new(3.0, 0.3, 0.0));
        p.turns(6);
        if who == 0 { p.host.ask(Ask::Sit { car: mine, seat: 0 }) } else { p.guest(1).ask(Ask::Sit { car: mine, seat: 0 }) }
        p.turns(60);
        let from = car(&p.host, id).expect("it").at;
        // Straight into it, and fast.
        let g = if who == 0 { &mut p.host } else { p.guest(1) };
        let c = g.cars.iter_mut().find(|c| c.id == mine).expect("it");
        (c.at.x, c.at.z, c.vel) = (from.x - 2.4, from.z, Vec2::new(12.0, 0.0));
        p.turns(60);
        let to = car(&p.host, id).expect("it").at;
        let seen = car(p.guest(1), id).expect("it").at;
        assert!(seen.distance(to) < 0.3, "{seen:?} {to:?}");
        (to.x - from.x, p, id)
    };
    let (host, ..) = push(0);
    let (guest, mut p, id) = push(1);
    assert!(host > 0.4 && (host - guest).abs() < host * 0.4, "pushed {host} by the host and {guest} by the guest");
    // Not one that somebody drives.
    p.host.settle(0, Ask::Sit { car: id, seat: 0 });
    let was = car(&p.host, id).expect("it").vel;
    p.host.settle(1, Ask::Shove { car: id, vel: Vec2::new(-9.0, 0.0) });
    assert_eq!(car(&p.host, id).expect("it").vel, was);
}

#[test]
fn a_car_somebody_else_moves_goes_on_between_two_tellings() {
    let mut p = Party::new(&["BO"]);
    p.all_go_to(FAR);
    let id = p.car(FAR + Vec3::new(8.0, 0.3, 0.0));
    p.host.ask(Ask::Sit { car: id, seat: 0 });
    p.turns(SHOWN);
    // As even as where it is driven: every step it takes there is seen here, a little later, and none is left out.
    let (mut there, mut seen) = (vec![car(&p.host, id).expect("it").at], vec![car(p.guest(1), id).expect("it").at]);
    for n in 0..120 {
        let way = if n < 60 { 10.0 } else { -10.0 };
        for c in &mut p.host.cars { if c.id == id { c.vel = Vec2::new(0.0, way) } }
        p.turn();
        there.push(car(&p.host, id).expect("it").at);
        seen.push(car(p.guest(1), id).expect("it").at);
    }
    for _ in 0..SHOWN { p.turn(); seen.push(car(p.guest(1), id).expect("it").at) }
    let went = |all: &[Vec3]| all.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
    let most = |all: &[Vec3]| all.windows(2).map(|w| w[0].distance(w[1])).fold(0.0, f32::max);
    assert!(went(&there) > 8.0, "it went nowhere: {}", went(&there));
    assert!((went(&seen) - went(&there)).abs() < 2.0, "{} seen of {}", went(&seen), went(&there));
    assert!(most(&seen) < most(&there) * 1.6, "{} in one step, where it is driven {}", most(&seen), most(&there));
    let last = *seen.last().expect("some");
    // With nothing heard for a while it does not go on for ever.
    let g = p.guest(1);
    let from = last;
    for _ in 0..600 { g.step(&Input::default()) }
    assert!(car(g, id).expect("it").at.distance(from) < 4.0);
}

#[test]
fn a_car_left_on_its_way_down_goes_down() {
    let mut p = Party::new(&["BO"]);
    let ice = (0..60).flat_map(|r| (0..60).map(move |z| Vec3::new(r as f32 * 32.0 + 16.0, 0.0, z as f32 * 32.0 + 16.0))).find(|at| { p.host.places.chunk(chunk_of(*at)); p.host.places.ice(*at) }).expect("a lake");
    let level = p.host.places.ground(ice.x, ice.z);
    p.host.move_to(ice + Vec3::X * 40.0);
    p.guest(1).move_to(ice + Vec3::X * 3.0);
    let id = p.car(Vec3::new(ice.x, level + 0.1, ice.z));
    p.turns(6);
    p.guest(1).ask(Ask::Sit { car: id, seat: 0 });
    p.turns(6);
    assert_eq!(p.guest(1).hero.seat, Some((id, 0)));
    // The guest's machine has it a hand's breadth under.
    for c in &mut p.guest(1).cars { if c.id == id { c.at.y = level - 0.2; c.parts[0] = 0.0; } }
    p.guest(1).director.ice.insert(id, 1.0);
    p.turns(4);
    p.guest(1).leave_car();
    p.turns(60 * 6);
    assert!(car(&p.host, id).is_none(), "it stands on the ice again: {:?}", car(&p.host, id).map(|c| c.at.y - level));
    assert!(car(p.guest(1), id).is_none());
}

#[test]
fn what_an_errand_pays_lies_beside_whoever_did_it() {
    let mut p = Party::new(&["BO"]);
    p.guest(1).move_to(FAR);
    p.turns(6);
    let id = p.host.new_id();
    p.host.quests.push(Quest { id, what: Errand::Fetch(heap(Stuff::Tin, 2)), name: "TINS".into(), about: String::new(), at: Vec3::ZERO, pays: 10, least: Rare::Plain, left: 1, met: false, chapter: None });
    p.host.settle(1, Ask::HandIn { quest: id });
    let at = p.host.of(1);
    assert!(!p.host.drops.is_empty() && p.host.drops.iter().all(|d| d.at.distance(at) < 6.0), "{:?}", p.host.drops);
}

#[test]
fn time_runs_out_for_everybody_and_nobody_pays_for_nothing() {
    let mut p = Party::new(&["BO"]);
    p.all_go_to(FAR);
    let what = coldstart::data::happenings::HAPPENINGS.iter().position(|h| h.asks.is_some()).expect("some ask for something") as u8;
    let asks = coldstart::data::happenings::HAPPENINGS[usize::from(what)].asks.expect("it does");
    let id = p.host.new_id();
    let e = Event { id, what, turn: Turn::Siege, call: 0, at: FAR, yaw: 0.0, stage: Stage::Runs(30.0), goal: FAR };
    p.host.events = vec![e];
    p.host.tell(Tell::Events(vec![e]));
    p.turns(60);
    let left = |g: &Game| g.events.iter().find(|e| e.id == id).map_or(0.0, |e| if let Stage::Runs(t) = e.stage { t } else { 0.0 });
    let (host, guest) = (left(&p.host), left(p.guest(1)));
    assert!(host < 29.5 && (host - guest).abs() < 0.2, "{host} and {guest}");
    // The other was first, and this one has paid as well.
    let had = p.guest(1).hero.life.bag.has(asks.what);
    p.guest(1).ask(Ask::Answer { event: id });
    p.turns(3);
    assert_eq!(p.guest(1).hero.life.bag.has(asks.what), had + asks.many);
}

// ---- Seats, tanks and those who are down, with others there ----

/// What the guest looks at is their seat, or none at all when somebody was quicker: never another one.
#[test]
fn a_guest_gets_the_seat_they_looked_at_or_none() {
    use coldstart::sim::{contact::CarPart, deeds::Thing};
    let mut p = Party::new(&["BO"]);
    p.all_go_to(FAR);
    let id = p.car(FAR + Vec3::X * 5.0);
    p.turns(20);
    for seat in 0..4u8 {
        for taken in [false, true] {
            // The host sits down in the same moment the guest presses: the line has not said so yet.
            let door = car(p.guest(1), id).unwrap().part(CarPart::Door(seat)).unwrap();
            let side = if seat % 2 == 0 { -1.0 } else { 1.0 };
            let side = if (door.at - car(p.guest(1), id).unwrap().at).x * side > 0.0 { side } else { -side };
            let g = p.guest(1);
            g.move_to(Vec3::new(door.at.x + side * 0.8, FAR.y, door.at.z));
            let to = door.at - g.hero.eye();
            let look = Input { yaw: (-to.x).atan2(-to.z), pitch: to.y.atan2(to.x.hypot(to.z)), ..Input::default() };
            p.guests[0].2 = look;
            p.turns(12);
            assert_eq!(p.guest(1).prompt().map(|p| p.what), Some(Thing::Car(id, seat)));
            if taken { p.host.hero.at = p.host.cars.iter().find(|c| c.id == id).unwrap().at + Vec3::X * 1.6; p.host.ask(Ask::Sit { car: id, seat }) }
            p.guests[0].2.tap = true;
            p.turn();
            p.guests[0].2.tap = false;
            p.turns(8);
            let got = p.guest(1).hero.seat;
            assert_eq!(got, if taken { None } else { Some((id, seat)) }, "seat {seat}, taken {taken}");
            for g in [&p.host, &p.guests[0].0] { let seats = &car(g, id).unwrap().seats; assert_eq!(seats[usize::from(seat)], Some(if taken { 0 } else { 1 })); assert_eq!(seats.iter().flatten().count(), 1) }
            // One sits down, and gets out again: both take their time.
            p.turns(60);
            if taken { p.host.leave_car() } else { p.guest(1).leave_car() }
            p.turns(90);
            assert!(car(&p.host, id).unwrap().seats.iter().all(Option::is_none));
        }
    }
}

/// One press gets a friend up, and both see it go on.
#[test]
fn one_press_gets_a_friend_up() {
    use coldstart::sim::deeds::Thing;
    let mut p = Party::new(&["BO"]);
    p.all_go_to(FAR);
    p.turns(10);
    p.host.hero.down = Some(30.0);
    p.turns(10);
    let at = p.host.hero.at + Vec3::Y * 0.3;
    let g = p.guest(1);
    let to = at - g.hero.eye();
    let look = Input { yaw: (-to.x).atan2(-to.z), pitch: to.y.atan2(to.x.hypot(to.z)), ..Input::default() };
    p.guests[0].2 = look;
    p.turns(6);
    assert_eq!(p.guest(1).prompt().map(|p| p.what), Some(Thing::Raise(0)));
    p.guests[0].2.tap = true;
    p.turn();
    p.guests[0].2.tap = false;
    p.turns(60);
    assert!(p.guest(1).helper(1).is_some() && p.host.hero.getting_up > 0.1, "nothing is seen of it by the one who lies there: {}", p.host.hero.getting_up);
    // The ring of the one and the bar of the other tell the same.
    let (a, b) = (p.guest(1).helper(1).unwrap().k, p.host.hero.getting_up);
    assert!((a - b).abs() < 0.12, "{a} and {b}");
    let mut n = 0;
    while p.host.hero.down.is_some() { p.turn(); n += 1; assert!(n < 400, "never up") }
    p.turns(8);
    assert!(p.guest(1).helper(1).is_none() && !p.guest(1).mates[0].down);
}
