//! Changing what is in hand for what lies on the ground.

use coldstart::{
    data::{recipes::Works, stuff::{Rare, Stuff, heap}},
    sim::{
        Game, Input,
        bag::Item,
        body::{Do, Hand, Life},
        car::Car,
        chunk::CarKind,
        deeds::{Doing, Slot},
        far::{Hosting, Up, Visiting, Word},
        game::{Ask, News, Who},
        loot::{Loot, thing},
    },
};
use glam::Vec3;
use oz_core::rng::Rng;

/// Somebody who looks down at a thing at their feet, with two guns already.
fn before(new: Item, bag: usize) -> Game {
    let mut g = Game::new(5, Life::new("TEST"));
    (g.clock, g.first_fell, g.met) = (200.0, true, u128::MAX);
    g.move_to(Vec3::new(700.0, 1.0, 480.0));
    let mut rng = Rng::new(9);
    for n in 0..2 { g.hero.life.guns[n] = Some(thing(&mut rng, 3, 1.0, Rare::Plain, Some(0))) }
    for _ in 0..bag { g.hero.life.bag.items.push(thing(&mut rng, 3, 1.0, Rare::Plain, Some(0))) }
    g.hero.life.hand = Hand::Gun(1);
    g.hero.dress();
    for _ in 0..30 { g.step(&Input::default()) }
    g.foes.clear();
    let at = g.hero.at + g.hero.dir() * 1.2 + Vec3::Y * 0.3;
    g.ask(Ask::Toss { at, vel: Vec3::ZERO, item: new });
    for _ in 0..40 { g.step(&Input { yaw: g.hero.yaw, pitch: -0.9, ..Input::default() }) }
    g
}

#[test]
fn with_the_second_button_it_is_swapped_and_the_old_one_lies_there() {
    let new = thing(&mut Rng::new(77), 6, 1.0, Rare::Great, Some(0));
    for bag in [0, 3, 300] {
        let mut g = before(new, bag);
        let old = g.hero.life.guns[1].unwrap();
        let other = g.hero.life.guns[0];
        let p = g.prompt().expect("nothing is offered");
        assert!(p.other.is_some_and(|h| h.starts_with("SWAP IT FOR")), "{}", p.tap);
        for n in 0..60 { g.step(&Input { other: n == 0, yaw: g.hero.yaw, pitch: -0.9, ..Input::default() }) }
        assert_eq!((g.hero.life.guns, g.hero.life.hand), ([other, Some(new)], Hand::Gun(1)), "with {bag} in the bag");
        assert_eq!(g.hero.life.bag.items.len(), bag);
        assert_eq!(g.drops.iter().filter(|d| matches!(d.what, coldstart::sim::loot::Loot::Item(i) if i == old)).count(), 1);
        assert!(!g.drops.iter().any(|d| matches!(d.what, coldstart::sim::loot::Loot::Item(i) if i == new)));
    }
}

// ---- In the middle of something ----

#[derive(Clone, Copy, Debug, PartialEq)]
enum Midst { Nothing, Loading, Stuck, Striking, Driving, Riding, Down, Trading, Full, Working }
const MIDST: [Midst; 10] = [Midst::Nothing, Midst::Loading, Midst::Stuck, Midst::Striking, Midst::Driving, Midst::Riding, Midst::Down, Midst::Trading, Midst::Full, Midst::Working];
const PLACES: [Slot; 11] = [Slot::Gun(0), Slot::Gun(1), Slot::Gun(9), Slot::Blade, Slot::Plate, Slot::Core, Slot::Bag(0), Slot::Bag(1), Slot::Bag(2), Slot::Bag(3), Slot::Bag(9000)];

/// Somebody with one of everything on them and in the bag, who is in the middle of something.
fn amid(m: Midst) -> Game {
    let mut g = Game::new(5, Life::new("TEST"));
    (g.clock, g.first_fell, g.met) = (200.0, true, u128::MAX);
    g.move_to(Vec3::new(700.0, 1.0, 480.0));
    let mut rng = Rng::new(9);
    let mut some = |sort: u8| thing(&mut rng, 3, 1.0, Rare::Plain, Some(sort));
    let l = &mut g.hero.life;
    (l.guns, l.blade, l.plate, l.core) = ([Some(some(0)), Some(some(0))], some(1), Some(some(2)), Some(some(3)));
    l.bag.items = (0..4).map(&mut some).collect();
    if m == Midst::Full { l.bag.items.extend((0..296).map(|_| some(0))) }
    for i in l.guns.iter_mut().flatten() { if let Item::Gun { loaded, .. } = i { *loaded = 1 } }
    for s in [Stuff::Light, Stuff::Heavy, Stuff::Shell, Stuff::Cell, Stuff::Rocket, Stuff::Scrap] { l.bag.put(heap(s, 10)); }
    l.hand = Hand::Gun(0);
    g.hero.dress();
    for _ in 0..30 { g.step(&Input::default()) }
    let seat = match m { Midst::Driving => Some(0), Midst::Riding => Some(1), _ => None };
    if let Some(seat) = seat {
        let id = g.new_id();
        let mut c = Car::new(id, CarKind::Hatch, g.hero.at + Vec3::X * 3.0, 0.0, 1.0);
        (c.fuel, c.used) = (20.0, true);
        g.cars.push(c);
        g.ask(Ask::Sit { car: id, seat });
    }
    match m {
        Midst::Loading => { g.hero.arms.drawn = 9.0; g.step(&Input { reload: true, ..Input::default() }); }
        Midst::Stuck => (g.hero.arms.jammed, g.hero.arms.burst) = (true, 2),
        Midst::Striking => { g.hero.life.hand = Hand::Blade; g.hero.begin(Do::Strike { n: 0, heavy: true, landed: false }) }
        Midst::Down => g.hero.down = Some(30.0),
        Midst::Trading => {
            Hosting::default().welcome(&mut g, &Life::new("BO")).expect("there is room");
            g.trade_with(1);
            for i in g.hero.life.bag.items.clone() { g.lay_item(i) }
        }
        Midst::Working => {
            let at = g.hero.at + Vec3::Z * 1.5;
            g.settle(0, Ask::Place { what: Works::Bench, at, turn: 0 });
            if let Some(w) = g.hero.life.bag.items[1].wear_mut() { *w = 0.9 }
            g.begin(Doing::Mend(Slot::Bag(1)));
            assert!(g.work.is_some());
        }
        _ => {}
    }
    g
}
/// Everything there is, on them and about, told apart by what it is and not by how it is. In order.
fn all_things(g: &Game) -> Vec<u64> {
    let l = &g.hero.life;
    let lies = g.drops.iter().filter_map(|d| if let Loot::Item(i) = &d.what { Some(i) } else { None });
    let mut all: Vec<u64> = l.guns.iter().flatten().chain([&l.blade]).chain(&l.plate).chain(&l.core).chain(&l.bag.items).chain(lies).map(Item::tag).collect();
    all.sort_unstable();
    all
}
/// What is drawn and shot with is what is worn, and nothing is there by halves.
fn sound(g: &Game, what: &str) {
    let h = &g.hero;
    for n in 0..2 {
        let worn = h.life.guns[n].map(|i| if let Item::Gun { seed, .. } = i { seed } else { panic!("{what}: no gun") });
        assert_eq!(h.built[n].as_ref().map(|b| b.seed), worn, "{what}: it shoots with another gun than it has");
    }
    assert!(matches!(h.life.blade, Item::Blade { seed, .. } if h.blade.seed == seed), "{what}");
    assert!(if let Hand::Gun(n) = h.life.hand { h.life.guns[usize::from(n)].is_some() } else { true }, "{what}: an empty hand");
    assert_eq!((h.plate.is_some(), h.core.is_some()), (h.life.plate.is_some(), h.life.core.is_some()), "{what}");
}
fn in_hand(g: &Game) -> Item {
    match g.hero.life.hand { Hand::Gun(n) => g.hero.life.guns[usize::from(n)].expect("a gun"), Hand::Blade => g.hero.life.blade }
}
fn toasts(g: &mut Game) -> Vec<String> {
    g.news.drain(..).filter_map(|n| if let News::Toast(t) = n { Some(t) } else { None }).collect()
}

#[test]
fn whatever_one_is_at_nothing_is_lost_by_changing_it() {
    for m in MIDST {
        // Each of them alone, and then one after the other without a pause.
        for alone in [true, false] {
            let mut g = amid(m);
            let all = all_things(&g);
            for a in PLACES {
                for b in PLACES {
                    for how in 0..3 {
                        if how > 0 && b != PLACES[0] { continue }
                        if alone { g = amid(m) }
                        let (held, loads) = (in_hand(&g).tag(), g.hero.arms.reload.is_some());
                        match how { 0 => { g.put_item(a, b); } 1 => { g.take_in_hand(a); } _ => { g.throw_down(a); } }
                        let what = format!("{m:?} {how} {a:?} {b:?}");
                        assert_eq!(all_things(&g), all, "{what}");
                        sound(&g, &what);
                        // Another gun is not loaded because the one before was being loaded.
                        if held != in_hand(&g).tag() { assert!(g.hero.arms.reload.is_none() && g.hero.arms.burst == 0 && !g.hero.arms.jammed, "{what}") } else if loads && how == 1 { assert!(g.hero.arms.reload.is_some(), "{what}: taken in hand again it is no longer loaded") }
                        if b == PLACES[0] { for _ in 0..4 { g.step(&Input { fire: true, fire_held: true, ..Input::default() }) } }
                        sound(&g, &what);
                    }
                }
            }
        }
    }
}

#[test]
fn what_is_chosen_in_the_middle_of_a_blow_is_in_hand_after_it() {
    for s in [Slot::Gun(1), Slot::Bag(0)] {
        let mut g = amid(Midst::Striking);
        let want = g.worn(s).expect("there").tag();
        assert!(g.take_in_hand(s));
        assert_eq!(g.hero.life.hand, Hand::Blade, "first the blow");
        for _ in 0..150 { g.step(&Input::default()) }
        assert_eq!(in_hand(&g).tag(), want);
        // Gone meanwhile: nothing comes of it.
        let mut g = amid(Midst::Striking);
        assert!(g.take_in_hand(s));
        g.throw_down(s);
        for _ in 0..150 { g.step(&Input::default()) }
        assert_ne!(in_hand(&g).tag(), want);
    }
}

#[test]
fn a_blade_is_kept_and_that_is_said() {
    let mut g = amid(Midst::Nothing);
    g.news.clear();
    assert!(!g.throw_down(Slot::Blade));
    assert!(toasts(&mut g).iter().any(|t| t.contains("BLADE")));
}

#[test]
fn what_lies_on_the_table_can_be_thrown_down_and_no_hand_is_shaken_on_it() {
    let mut g = amid(Midst::Trading);
    let all = all_things(&g);
    g.settle(1, Ask::Table(coldstart::sim::trade::Says::Come(0)));
    g.throw_down(Slot::Bag(0));
    g.news.clear();
    g.shake();
    assert!(toasts(&mut g).iter().any(|t| t.contains("NO LONGER HAVE")));
    assert_eq!(all_things(&g), all);
}

#[test]
fn with_a_full_pack_an_empty_place_is_still_filled() {
    let new = thing(&mut Rng::new(77), 6, 1.0, Rare::Great, Some(2));
    let mut g = before(new, 300);
    assert_eq!(g.hero.life.plate, None);
    g.step(&Input { tap: true, yaw: g.hero.yaw, pitch: -0.9, ..Input::default() });
    for _ in 0..10 { g.step(&Input::default()) }
    assert_eq!((g.hero.life.plate, g.hero.life.bag.items.len()), (Some(new), 300));
}

// ---- With somebody else, over a line that is late and loses things ----

/// What was sent, and in which turn it is there. What has to arrive does, and in order; the rest may not.
struct Line<T> { on_its_way: Vec<(u32, T)>, last: u32 }
impl<T> Line<T> {
    fn new() -> Self { Self { on_its_way: Vec::new(), last: 0 } }
    fn send(&mut self, now: u32, rng: &mut Rng, what: T, may_be_lost: bool) {
        if may_be_lost && rng.chance(0.4) { return }
        let at = now + 4 + rng.below(26) as u32;
        let at = if may_be_lost { at } else { self.last = self.last.max(at); self.last };
        self.on_its_way.push((at, what));
    }
    fn arrives(&mut self, now: u32) -> Vec<T> {
        let (there, not): (Vec<_>, Vec<_>) = std::mem::take(&mut self.on_its_way).into_iter().partition(|w| w.0 <= now);
        self.on_its_way = not;
        there.into_iter().map(|w| w.1).collect()
    }
}
struct Two { host: Game, hosting: Hosting, guest: Game, visiting: Visiting, up: Line<Up>, down: Line<Word>, now: u32, rng: Rng }
impl Two {
    fn new(seed: u64) -> Self {
        let mut host = amid(Midst::Nothing);
        let mut hosting = Hosting::default();
        let mut life = amid(Midst::Nothing).hero.life;
        life.name = "BO".into();
        // Not the same things as the other one has.
        let mut rng = Rng::new(500 + seed);
        for (n, i) in life.guns.iter_mut().flatten().chain(&mut life.bag.items).enumerate() { *i = thing(&mut rng, 4, 1.0, Rare::Plain, Some(u8::try_from(n.saturating_sub(2) % 4).expect("few"))) }
        let who = hosting.welcome(&mut host, &life).expect("there is room");
        let mut guest = Game::guest(host.places.world.seed, host.clock, who, life);
        guest.move_to(host.hero.at + Vec3::X * 1.2);
        let mut t = Self { host, hosting, guest, visiting: Visiting::default(), up: Line::new(), down: Line::new(), now: 0, rng: Rng::new(seed) };
        t.turns(60, &Input::default(), &Input::default());
        t
    }
    fn turns(&mut self, n: usize, a: &Input, b: &Input) {
        for _ in 0..n {
            self.now += 1;
            for (u, lost) in self.visiting.after(&mut self.guest) { self.up.send(self.now, &mut self.rng, u, lost) }
            for u in self.up.arrives(self.now) { self.hosting.hear(&mut self.host, 1, u) }
            self.host.step(a);
            self.host.foes.clear();
            for (_, w, lost) in self.hosting.after(&mut self.host) { self.down.send(self.now, &mut self.rng, w, lost) }
            for w in self.down.arrives(self.now) { self.visiting.hear(&mut self.guest, w) }
            self.guest.step(b);
        }
    }
    /// Everything on both of them and on the ground, as the one sees it who keeps the world.
    fn all(&self) -> Vec<u64> {
        let l = &self.guest.hero.life;
        let mut all = all_things(&self.host);
        all.extend(l.guns.iter().flatten().chain([&l.blade]).chain(&l.plate).chain(&l.core).chain(&l.bag.items).map(Item::tag));
        all.sort_unstable();
        all
    }
}
fn down_at(g: &Game, at: Vec3) -> Input {
    let d = at - g.hero.eye();
    Input { other: true, yaw: (-d.x).atan2(-d.z), pitch: (d.y / d.length()).asin(), ..Input::default() }
}

#[test]
fn two_who_swap_for_the_same_thing_over_a_bad_line_make_one_of_them_happy() {
    let mut whose = [0; 2];
    for seed in 0..24 {
        let mut t = Two::new(seed);
        let new = thing(&mut Rng::new(77), 6, 1.0, Rare::Great, Some(0));
        let mid = (t.host.hero.at + t.guest.hero.at) / 2.0;
        t.host.settle(0, Ask::Toss { at: mid + Vec3::new(0.0, 0.4, -0.8), vel: Vec3::ZERO, item: new });
        t.turns(90, &Input::default(), &Input::default());
        let all = t.all();
        let at = t.host.drops.iter().find(|d| d.what == Loot::Item(new)).expect("it lies there").at;
        (t.host.news, t.guest.news) = (Vec::new(), Vec::new());
        // The guest is sometimes a little earlier, for all the good it does them.
        let (a, b) = (down_at(&t.host, at), down_at(&t.guest, at));
        // One press each: a second one would swap it back.
        let still = |i: &Input| Input { other: false, ..*i };
        if seed == 0 { t.turns(1, &a, &b) } else {
            t.turns(1, &still(&a), &b);
            t.turns(seed as usize * 2 - 1, &still(&a), &still(&b));
            t.turns(1, &a, &still(&b));
        }
        t.turns(60, &still(&a), &still(&b));
        t.turns(300, &Input::default(), &Input::default());
        assert_eq!(t.all(), all, "with {seed}");
        let has = |g: &Game| g.hero.life.guns.contains(&Some(new));
        assert!(has(&t.host) != has(&t.guest), "with {seed}: {} {}", has(&t.host), has(&t.guest));
        whose[usize::from(has(&t.guest))] += 1;
        if has(&t.host) { let said = toasts(&mut t.guest); assert!(said.iter().any(|s| s == "YOU DID NOT GET IT"), "with {seed}: {said:?}") }
        sound(&t.host, "host");
        sound(&t.guest, "guest");
    }
    assert!(whose[0] > 0 && whose[1] > 0, "{whose:?}");
}

#[test]
fn what_a_guest_throws_about_over_a_bad_line_is_there_once() {
    for seed in 0..8 {
        let mut t = Two::new(seed);
        let all = t.all();
        let mut rng = Rng::new(seed + 90);
        for _ in 0..60 {
            let who: Who = rng.below(2) as Who;
            let g = if who == 0 { &mut t.host } else { &mut t.guest };
            let (a, b) = (PLACES[rng.below(PLACES.len())], PLACES[rng.below(PLACES.len())]);
            match rng.below(5) {
                0 | 1 => { g.put_item(a, b); }
                2 => { g.take_in_hand(a); }
                3 => { g.throw_down(a); }
                // Both of them go for it.
                _ => if let Some(id) = t.host.drops.last().map(|d| d.id) { t.host.ask(Ask::Grab { id }); t.guest.ask(Ask::Grab { id }) },
            }
            t.turns(1 + rng.below(20), &Input::default(), &Input::default());
        }
        t.turns(300, &Input::default(), &Input::default());
        assert_eq!(t.all(), all, "with {seed}");
        assert_eq!(t.guest.drops.len(), t.host.drops.len());
        sound(&t.guest, "guest");
    }
}
