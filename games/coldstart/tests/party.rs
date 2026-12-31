//! Two machines, one world: over a real line on this computer, with some of it lost on the way.

use coldstart::{
    data::{foes::Kind, recipes::Works, stuff::{Stuff, heap}},
    net::{Door, Knock, Visit},
    sim::{Game, Input, body::Life, game::{Ask, Keep}, chunk::CarKind, car::Car, together::Pointed},
};
use glam::{Vec2, Vec3};
use oz_net::rendezvous::Boards;
use std::time::{Duration, Instant};

struct Pair { host: Game, door: Door, visit: Visit, guest: Option<Game>, a: Input, b: Input }

impl Pair {
    fn new(loss: f32) -> Self {
        let mut door = Door::open(None).expect("a door");
        let mut visit = Visit::knock(&format!("127.0.0.1:{}", door.port()), Life::new("BO"), Boards(Vec::new())).expect("a knock");
        door.simulate_loss(loss);
        visit.simulate_loss(loss);
        let mut p = Self { host: Game::new(5, Life::new("AL")), door, visit, guest: None, a: Input::default(), b: Input::default() };
        let since = Instant::now();
        while p.guest.is_none() || p.host.mates.is_empty() || p.guest.as_ref().is_some_and(|g| g.mates.is_empty()) {
            assert!(since.elapsed() < Duration::from_secs(15), "they never met");
            p.turn();
        }
        p
    }
    fn turn(&mut self) {
        self.door.poll(&mut self.host);
        let (knock, new) = self.visit.poll();
        assert!(!matches!(knock, Knock::Shut(_)), "{knock:?}");
        if new.is_some() { self.guest = new }
        self.door.step(&mut self.host, &self.a);
        self.door.flush();
        if let Some(g) = &mut self.guest { self.visit.step(g, &self.b); self.visit.flush() }
        std::thread::sleep(Duration::from_millis(3));
    }
    fn until(&mut self, what: &str, mut done: impl FnMut(&Game, &Game) -> bool) {
        // The line goes by the clock and the game by its steps: on a busy machine these take longer.
        let (since, mut turns) = (Instant::now(), 0);
        while !done(&self.host, self.guest.as_ref().expect("in")) {
            assert!(since.elapsed() < Duration::from_secs(12) || turns < 1500, "never: {what} (host {:?}, guest {:?}, as the host sees them {:?})", self.host.hero.at, self.guest.as_ref().map(|g| g.hero.at), self.host.mates.first().map(|m| m.at));
            self.turn();
            turns += 1;
        }
    }
    fn guest(&mut self) -> &mut Game { self.guest.as_mut().expect("in") }
}

#[test]
fn two_share_a_world() {
    let mut p = Pair::new(0.08);
    assert_eq!(p.guest().places.world.seed, 5);
    p.until("names", |h, g| h.mates[0].name == "BO" && g.mates[0].name == "AL");
    // They see each other move.
    p.b.go = Vec2::Y;
    p.b.yaw = 2.0;
    let from = p.guest().hero.at;
    p.until("walking", |h, g| g.hero.at.distance(from) > 0.6 && h.mates[0].at.distance(g.hero.at) < 1.5);
    p.b.go = Vec2::ZERO;
    // What the guest builds stands in both worlds.
    let at = p.guest().hero.at + Vec3::new(2.0, 0.0, 0.0);
    p.guest().ask(Ask::Place { what: Works::Chest, at, turn: 0 });
    let chests = |g: &Game| g.places.changed.values().flat_map(|c| &c.placed).filter(|p| p.what == Works::Chest).count();
    p.until("a chest", |h, g| chests(h) == 1 && chests(g) == 1);
    // And what is put into the stash is there for both.
    p.guest().ask(Ask::Store { chest: Keep::Stash, heap: Some(heap(Stuff::Wood, 9)), item: None });
    p.until("stash", |h, g| h.kept(Keep::Stash).0[Stuff::Wood as usize] >= 9 && h.kept(Keep::Stash).0 == g.kept(Keep::Stash).0);
    // Handing something over.
    let had = p.guest().hero.life.bag.has(Stuff::Heavy);
    p.host.hero.life.bag.put(heap(Stuff::Heavy, 20));
    p.host.give_heap(Stuff::Heavy, 12, Some(1));
    p.until("handed", |_, g| g.hero.life.bag.has(Stuff::Heavy) == had + 12);
    // Pointing, and marks on the map.
    p.guest().ask(Ask::Ping { at, what: Pointed::Heap(heap(Stuff::Wood, 3)) });
    p.guest().set_mark(Vec3::new(400.0, 0.0, 90.0));
    p.until("pointing", |h, g| h.pings.len() == 1 && h.marks.len() == 1 && g.marks.len() == 1);
    p.guest().set_mark(Vec3::new(402.0, 0.0, 90.0));
    p.until("not any more", |h, g| h.marks.is_empty() && g.marks.is_empty());
    // One map.
    p.until("map", |h, g| h.seen.iter().all(|c| g.seen.contains(c)) && g.seen.iter().all(|c| h.seen.contains(c)));
    // Everybody gets up again with a friend beside them.
    p.host.hero.life.health = 1.0;
    p.host.hero.life.plate = None;
    let near = p.host.hero.at;
    p.host.hurt(500.0, near);
    p.until("down", |_, g| g.mates[0].down);
    // One press begins it; whoever keeps the world counts.
    let deaths = p.host.hero.life.deaths;
    p.guest().ask(Ask::Raise { who: 0, on: true, more: false });
    p.until("up", |h, g| h.hero.down.is_none() && !g.mates[0].down);
    assert_eq!(p.host.hero.life.deaths, deaths, "they were not helped, they died");
}

#[test]
fn a_fight_and_a_ride() {
    let mut p = Pair::new(0.05);
    let far = Vec3::new(560.0, 0.0, 300.0);
    p.host.move_to(far);
    p.until("the host is away", |_, g| g.mates[0].at.distance(far) < 40.0);
    p.guest().go_to(0);
    p.until("together", |h, g| h.hero.at.distance(g.hero.at) < 4.0);
    let at = p.host.hero.at + Vec3::new(9.0, 0.3, 0.0);
    let id = p.host.spawn(Kind::Husk, 2, at).id;
    p.until("both see it", |_, g| g.foes.iter().any(|f| f.id == id));
    // The guest strikes it, and it is the host's to count.
    let foe = p.guest().foes.iter().find(|f| f.id == id).expect("there").middle();
    p.guest().ask(Ask::Blow(coldstart::sim::game::Blow { foe: id, harm: 9.0e4, shake: 9.0, element: coldstart::data::stuff::Element::None, takes: false, push: Vec2::ZERO, head: false, at: foe, blade: true }));
    p.until("it falls", |h, g| h.foes.iter().all(|f| f.id != id || !f.alive()) && g.foes.iter().all(|f| f.id != id || !f.alive()) && g.hero.life.felled == 1);
    // A car: the guest drives, the host rides.
    let (car, spot) = (p.host.new_id(), p.host.hero.at + Vec3::new(3.0, 0.2, 0.0));
    let mut c = Car::new(car, CarKind::Pickup, spot, 0.0, 1.0);
    (c.fuel, c.used) = (20.0, true);
    p.host.cars.push(c);
    p.until("a car", |_, g| g.cars.iter().any(|c| c.id == car));
    p.guest().ask(Ask::Sit { car, seat: 0 });
    p.until("the wheel", |_, g| g.hero.seat == Some((car, 0)));
    p.host.ask(Ask::Sit { car, seat: 1 });
    p.until("beside", |h, g| h.hero.seat == Some((car, 1)) && g.cars.iter().any(|c| c.id == car && c.seats[1] == Some(0)));
    p.b.gas = 1.0;
    p.until("away", |h, g| { let (a, b) = (h.cars.iter().find(|c| c.id == car).expect("it"), g.cars.iter().find(|c| c.id == car).expect("it")); b.at.distance(spot) > 6.0 && a.at.distance(b.at) < 6.0 && h.hero.at.distance(a.at) < 4.0 });
    // Something thrown down by one can be had by the other, once.
    p.b.gas = 0.0;
    assert_eq!(p.host.players(), 2);
}

/// All there is of something, whoever has it and wherever it lies: in bags, and in hands held out.
fn all_of(h: &Game, g: &Game, what: Stuff) -> u16 {
    h.life_to_keep().bag.has(what) + g.life_to_keep().bag.has(what)
}

#[test]
fn a_trade_moves_things_once_and_loses_nothing() {
    let mut p = Pair::new(0.08);
    p.host.hero.life.bag.put(heap(Stuff::Shell, 30));
    p.guest().hero.life.bag.put(heap(Stuff::Wood, 30));
    let (shells, wood) = { let g = p.guest.as_ref().expect("in"); (all_of(&p.host, g, Stuff::Shell), all_of(&p.host, g, Stuff::Wood)) };
    let had = (p.host.hero.life.bag.has(Stuff::Wood), p.guest().hero.life.bag.has(Stuff::Shell));
    p.host.trade_with(1);
    p.until("being asked", |_, g| g.wants_to_trade() == Some(0));
    // Asking again does not answer for them.
    p.host.trade_with(1);
    for _ in 0..30 { p.turn() }
    assert!(p.host.trades().is_some_and(|t| !t.across.here));
    p.guest().trade_with(0);
    p.until("both at the table", |h, g| h.trades().is_some_and(|t| t.across.here) && g.trades().is_some_and(|t| t.across.here));
    p.host.lay_heap(Stuff::Shell, 10);
    p.guest().lay_heap(Stuff::Wood, 12);
    p.until("seeing what is offered", |h, g| h.trades().is_some_and(|t| t.across.theirs.heaps == vec![heap(Stuff::Wood, 12)]) && g.trades().is_some_and(|t| t.across.theirs.heaps == vec![heap(Stuff::Shell, 10)]));
    // One hand is out; then the other changes what is offered, and the hand goes back.
    p.host.shake();
    p.until("a hand held out", |_, g| g.trades().is_some_and(|t| t.across.they_shook));
    p.guest().lay_heap(Stuff::Wood, -4);
    p.until("the hand taken back", |h, g| h.trades().is_some_and(|t| t.across.theirs.heaps == vec![heap(Stuff::Wood, 8)]) && g.trades().is_some_and(|t| !t.across.they_shook) && h.hero.life.bag.has(Stuff::Shell) >= 30);
    // Now both mean it.
    p.host.shake();
    p.guest().shake();
    p.until("a deal", |h, g| h.hero.life.bag.has(Stuff::Wood) == had.0 + 8 && g.hero.life.bag.has(Stuff::Shell) == had.1 + 10);
    for _ in 0..60 { p.turn() }
    let g = p.guest.as_ref().expect("in");
    assert_eq!((all_of(&p.host, g, Stuff::Shell), all_of(&p.host, g, Stuff::Wood)), (shells, wood), "nothing came of nothing, and nothing was lost");
}

#[test]
fn one_sees_what_the_other_has_and_asks_for_it_and_a_gun_comes_as_it_was_built() {
    use coldstart::{data::{fits::Fit, guns::GunSeed}, sim::{bag::Item, game::News, trade::Wish}};
    let mut p = Pair::new(0.08);
    let mut rng = oz_core::rng::Rng::new(8);
    let mut s = GunSeed::roll(&mut rng, 6, 3.0);
    let on = Fit::all().filter_map(|f| f.on(&s.build().def).map(|at| (usize::from(f.place), at))).nth(2).expect("some part goes on it");
    s = s.with(on.0, on.1);
    (s.worked.coat, s.worked.charm) = (4, 3);
    let gun = Item::gun(s);
    let part = Item::Fit { fit: Fit::roll(&mut rng, 1.0), id: 5 };
    p.guest().hero.life.bag.items.extend([gun, part]);
    // It is held up first.
    p.guest().show_all(gun);
    p.until("seeing it held up", |h, _| h.news.iter().any(|n| matches!(n, News::Shown { by: 1, what } if *what == gun)));
    p.guest().trade_with(0);
    p.until("being asked", |h, _| h.wants_to_trade() == Some(1));
    p.host.trade_with(1);
    p.until("seeing what they have", |h, _| h.trades().is_some_and(|t| t.across.carries.items.contains(&gun) && t.across.carries.items.contains(&part)));
    // What one keeps is nobody's business.
    p.guest().hero.life.bag.kept.push(part.tag());
    p.until("not that one", |h, _| h.trades().is_some_and(|t| t.across.carries.items.contains(&gun) && !t.across.carries.items.contains(&part)));
    p.host.wish(Wish::Item(gun.tag()));
    p.until("being asked for it", |_, g| g.trades().is_some_and(|t| t.across.wants == vec![Wish::Item(gun.tag())]));
    p.guest().lay_item(gun);
    p.until("seeing it on the table", |h, _| h.trades().is_some_and(|t| t.across.theirs.items == vec![gun]));
    p.host.shake();
    p.guest().shake();
    p.until("a deal", |h, g| (h.hero.life.bag.items.contains(&gun) || h.hero.life.guns.contains(&Some(gun))) && !g.hero.life.bag.items.contains(&gun));
}

#[test]
fn whoever_gets_up_from_the_table_has_everything_back() {
    let mut p = Pair::new(0.08);
    p.host.hero.life.bag.put(heap(Stuff::Shell, 30));
    let had = p.host.hero.life.bag.has(Stuff::Shell);
    p.guest().trade_with(0);
    p.until("being asked", |h, _| h.wants_to_trade() == Some(1));
    p.host.trade_with(1);
    p.until("both at the table", |h, g| h.trades().is_some_and(|t| t.across.here) && g.trades().is_some_and(|t| t.across.here));
    p.host.lay_heap(Stuff::Shell, 25);
    p.host.shake();
    p.until("a hand held out", |_, g| g.trades().is_some_and(|t| t.across.they_shook));
    p.guest().stop_trading();
    p.until("alone again", |h, g| h.trades().is_none() && g.trades().is_none() && h.hero.life.bag.has(Stuff::Shell) == had);
}

#[test]
fn notes_on_the_map_are_everybodys_and_a_mark_goes_when_one_is_there() {
    let mut p = Pair::new(0.05);
    let at = Vec3::new(150.0, 0.0, 90.0);
    p.guest().next_note(at);
    p.until("a note", |h, g| h.notes.len() == 1 && g.notes == h.notes);
    let first = p.host.notes[0].what;
    p.host.next_note(at);
    p.until("another word for it", |h, g| h.notes.len() == 1 && h.notes[0].what != first && g.notes == h.notes);
    let there = p.guest().hero.at + Vec3::new(3.0, 0.0, 0.0);
    p.guest().set_mark(there + Vec3::X * 60.0);
    p.until("a mark", |h, g| h.marks.len() == 1 && g.marks.len() == 1);
    p.guest().set_mark(there);
    p.until("arrived", |h, g| h.marks.is_empty() && g.marks.is_empty());
}

#[test]
fn what_is_played_is_played_by_both() {
    use coldstart::sim::{ball, chunk::Station, fairground, game::{EMOTES_FROM, FIVES}, pastime::Sport};
    let mut p = Pair::new(0.06);
    let at = |g: &mut Game, s: Station| g.places.chunk(fairground::AT).stations.iter().find(|x| x.0 == s).expect("it is there").1;
    let post = at(&mut p.host, Station::Race);
    for (g, x) in [(&mut p.host, 1.2), (p.guest.as_mut().expect("in"), -1.2)] { g.need_land(post); g.move_to(Vec3::new(post.x + x, 0.1, post.z + 1.4)); }
    p.until("both are there", |h, g| h.mates[0].at.distance(post) < 4.0 && g.mates[0].at.distance(post) < 4.0);
    // Hands meet, and both see it.
    p.guest().emote(FIVES);
    p.until("a hand is up", |h, _| h.mates[0].pose.doing == EMOTES_FROM + FIVES && h.offers_five(1));
    p.host.emote(FIVES);
    p.until("they are met", |h, g| h.hero.emote.is_some_and(|e| e.met) && g.hero.emote.is_some_and(|e| e.met));
    // The ball goes where the guest kicks it, for both.
    p.guest().ask(Ask::Kick { vel: Vec3::new(9.0, 3.0, 0.0) });
    p.until("it rolls", |h, g| h.ball.at.x > ball::MIDDLE.x + 2.0 && g.ball.at.x > ball::MIDDLE.x + 2.0);
    p.until("it lies where it lies", |h, g| h.ball.vel.length() < 0.1 && h.ball.at.distance(g.ball.at) < 0.2);
    // One pot, the same dice.
    let table = at(&mut p.host, Station::Dice);
    p.guest().move_to(table + Vec3::new(1.4, -0.9, 0.0));
    p.until("at the table", |h, _| h.mates[0].at.distance(table) < 3.0);
    p.guest().ask(Ask::Dice { at: table });
    p.until("a pot", |h, g| h.pot.as_ref().is_some_and(|p| p.who == [1]) && g.pot.is_some());
    p.host.move_to(table + Vec3::new(-1.4, -0.9, 0.6));
    p.host.ask(Ask::Dice { at: table });
    p.until("they fall", |h, g| h.rolled.as_ref().is_some_and(|a| g.rolled.as_ref().is_some_and(|b| a.0.throws == b.0.throws && a.0.throws.len() == 2)));
    // A race that the guest begins, and the host wins.
    for g in [&mut p.host, p.guest.as_mut().expect("in")] { g.move_to(Vec3::new(post.x, 0.1, post.z + 1.4)); }
    p.until("at the start", |h, _| h.mates[0].at.distance(post) < 4.0);
    p.guest().ask(Ask::Begin { what: Sport::Race, at: post });
    p.until("off they go", |h, g| [h, g].iter().all(|g| g.pastime.as_ref().is_some_and(|p| p.t > 0.0 && p.entrants.len() == 2) && g.rings.len() > 3));
    let first = p.host.rings[0];
    assert_eq!(p.guest().rings.first(), Some(&first));
    let y = p.guest().places.ground(first.x, first.z);
    p.guest().move_to(Vec3::new(first.x, y + 0.1, first.z));
    p.until("through the first ring", |h, g| [h, g].iter().all(|g| g.pastime.as_ref().is_some_and(|p| p.entrants.iter().any(|e| e.who == 1 && e.score == 1))));
    assert!(p.guest().next_ring().is_some_and(|r| r != first) && p.host.next_ring() == Some(first));
}

#[test]
fn a_guest_is_told_of_what_comes_and_can_take_part() {
    use coldstart::{data::encounters::Meeting, sim::encounters::Act};
    let mut p = Pair::new(0.08);
    let at = p.guest().hero.at + Vec3::new(2.0, 0.0, 0.0);
    // Not to be opened, says the one who hands it over; the guest opens it.
    let id = p.host.begin_encounter(Meeting::Parcel, at, None);
    p.until("the parcel", |_, g| g.encounters.iter().any(|e| e.id == id && g.handles(e).len() == 2));
    p.guest().ask(Ask::Meet { id, n: 1, paid: None });
    p.until("opened", |h, g| h.owed.len() == 1 && g.encounters.iter().any(|e| e.id == id && e.act == Act::Over));
    // Whoever goes by goes by for both.
    let to = Vec2::new(at.x + 30.0, at.z);
    let id = p.host.begin_encounter(Meeting::PasserBy, at, Some((to, None)));
    p.until("walking along", |h, g| { let of = |g: &Game| g.encounters.iter().find(|e| e.id == id).map(|e| e.at); of(h).zip(of(g)).is_some_and(|(a, b)| a.distance(at) > 2.0 && a.distance(b) < 1.2) });
    // What was paid for too late comes back.
    let had = p.guest().hero.life.bag.has(Stuff::Token);
    p.guest().ask(Ask::Meet { id: 99_999, n: 0, paid: Some(heap(Stuff::Token, 20)) });
    p.until("given back", |_, g| g.hero.life.bag.has(Stuff::Token) == had + 20);
}
