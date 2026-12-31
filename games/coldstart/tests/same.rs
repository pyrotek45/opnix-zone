//! What one of them sees, everybody sees: one keeps the world, two are guests on a bad line (80 to 250 ms, uneven,
//! and some of it is lost), and at every moment what each of them would draw is held against what was so
//! (`coldstart::laws`). Then the things that went wrong before, one by one: getting somebody up, the dead that
//! hung in the air, those who stood inside each other, and those who came along uninvited.

use coldstart::{
    data::{foes::Kind, happenings::{HAPPENINGS, Turn}, stuff::{Stuff, heap}},
    laws::{Law, Past, Watch},
    sim::{
        Game, Input,
        body::Life,
        car::Car,
        chunk::CarKind,
        far::{Hosting, Up, Visiting, Word},
        foe::{Heel, Side},
        game::{Ask, EATS, MENDS, News, STEP, THROWS, Tell, Who},
        help::HELP_SECONDS,
    },
};
use glam::{Vec2, Vec3};
use oz_core::rng::Rng;

/// Open land with nobody about.
const OPEN: Vec3 = Vec3::new(560.0, 0.0, 300.0);
/// Steps a word takes at the least and at the most: 80 to 250 ms; and the share that never comes of what may be lost.
const TAKES: (usize, usize) = (5, 15);
const LOST: f32 = 0.08;

/// A line on which words overtake each other, as they do; those that must come do, and in their order.
struct Line<T> { words: Vec<(u64, bool, T)>, last: u64 }
impl<T> Line<T> {
    fn new() -> Self { Self { words: Vec::new(), last: 0 } }
    fn sends(&mut self, now: u64, rng: &mut Rng, word: T, lossy: bool) {
        let mut due = now + (TAKES.0 + rng.below(TAKES.1 - TAKES.0)) as u64;
        if lossy { if rng.chance(LOST) { return } } else { due = due.max(self.last); self.last = due }
        self.words.push((due, lossy, word));
    }
    fn brings(&mut self, now: u64) -> Vec<T> {
        let mut here = Vec::new();
        let mut n = 0;
        while n < self.words.len() { if self.words[n].0 <= now { here.push(self.words.remove(n).2) } else { n += 1 } }
        here
    }
}

struct Guest { g: Game, visiting: Visiting, up: Line<Up>, down: Line<Word>, past: Past, news: Vec<News> }

/// All of them, and the lines between.
struct Table { seed: u64, host: Game, hosting: Hosting, past: Past, guests: Vec<Guest>, rng: Rng, watch: Watch, now: u64, news: Vec<News>, inputs: [Input; 3], looks: bool }

impl Table {
    fn new(seed: u64, guests: usize) -> Self {
        let mut host = Game::new(seed, Life::new("AL"));
        host.need_land(OPEN);
        host.move_to(OPEN.with_y(host.places.ground(OPEN.x, OPEN.z)));
        let mut t = Self { seed, host, hosting: Hosting::default(), past: Past::default(), guests: Vec::new(), rng: Rng::new(seed), watch: Watch::default(), now: 0, news: Vec::new(), inputs: [Input::default(); 3], looks: true };
        for n in 0..guests { t.comes(["BO", "CY"][n]) }
        t.goes(1.5);
        t
    }
    fn comes(&mut self, name: &str) {
        let life = Life::new(name);
        let who = self.hosting.welcome(&mut self.host, &life).expect("there is room");
        let mut g = Game::guest(self.seed, self.host.clock, who, life);
        g.need_land(OPEN);
        let at = OPEN + Vec3::new(1.5 * f32::from(who), 0.0, 1.0);
        g.move_to(at.with_y(g.places.ground(at.x, at.z)));
        self.guests.push(Guest { g, visiting: Visiting::default(), up: Line::new(), down: Line::new(), past: Past::default(), news: Vec::new() });
    }
    fn step(&mut self) {
        self.now += 1;
        let now = self.now;
        for w in &mut self.guests { for up in w.up.brings(now) { self.hosting.hear(&mut self.host, w.g.me, up) } }
        let taps = |i: &mut Input| { let i2 = *i; (i.tap, i.fire, i.melee, i.jump, i.dodge) = (false, false, false, false, false); i2 };
        let i = taps(&mut self.inputs[0]);
        self.host.step(&i);
        self.past.goes_on(&self.host);
        self.news.append(&mut self.host.take_news());
        for (who, word, lossy) in self.hosting.after(&mut self.host) {
            if let Some(w) = self.guests.iter_mut().find(|w| w.g.me == who) { w.down.sends(now, &mut self.rng, word, lossy) }
        }
        for (n, w) in self.guests.iter_mut().enumerate() {
            for word in w.down.brings(now) { w.visiting.hear(&mut w.g, word) }
            let i = taps(&mut self.inputs[n + 1]);
            w.g.step(&i);
            w.past.goes_on(&w.g);
            w.news.append(&mut w.g.take_news());
            for (up, lossy) in w.visiting.after(&mut w.g) { w.up.sends(now, &mut self.rng, up, lossy) }
        }
        if self.looks && now > 120 { for w in &self.guests { self.watch.moments((&self.host, &self.past), (&w.g, &w.past), STEP) } }
    }
    fn goes(&mut self, seconds: f32) { for _ in 0..(seconds / STEP) as usize { self.step() } }
    /// Until it is so, or for this many seconds.
    fn until(&mut self, what: &str, seconds: f32, so: impl Fn(&Self) -> bool) {
        for _ in 0..(seconds / STEP) as usize { if so(self) { return } self.step() }
        panic!("never {what}");
    }
    fn all(&self) -> impl Iterator<Item = &Game> { std::iter::once(&self.host).chain(self.guests.iter().map(|w| &w.g)) }
    fn one(&mut self, who: Who) -> &mut Game { if who == 0 { &mut self.host } else { &mut self.guests.iter_mut().find(|w| w.g.me == who).expect("they are here").g } }
    fn fells(&mut self, who: Who) {
        let g = self.one(who);
        let at = g.hero.at;
        (g.hero.life.health, g.hero.life.plate) = (1.0, None);
        g.hurt(500.0, at + Vec3::X);
        self.until("down for all", 3.0, |t| t.all().all(|g| g.is_down(who)));
    }
    fn right(&self) {
        for b in &self.watch.broken { println!("step {}: {:?} {}", b.step, b.law, b.what) }
        assert!(self.watch.broken.is_empty(), "{} things were not the same for all", self.watch.broken.len());
    }
}

#[test]
fn getting_somebody_up_is_one_thing_that_all_of_them_see() {
    // Every way round: the keeper and a guest, and two guests.
    for (by, who) in [(0, 1), (1, 0), (1, 2)] {
        let mut t = Table::new(5, 2);
        t.fells(who);
        t.one(by).helps_up(who);
        t.until("seen by all", 1.5, |t| t.all().all(|g| g.helper(by).is_some_and(|h| h.who == who)));
        // One press was enough, and it grows for everybody, by the same.
        let mut most: f32 = 0.0;
        for _ in 0..90 {
            t.step();
            let k: Vec<f32> = t.all().map(|g| g.helper(by).map_or(0.0, |h| h.k)).collect();
            most = most.max(k.iter().fold(f32::MIN, |a, b| a.max(*b)) - k.iter().fold(f32::MAX, |a, b| a.min(*b)));
        }
        assert!(most < 0.17, "they are {most} apart");
        assert!(t.all().all(|g| g.is_down(who)));
        t.until("up for all", HELP_SECONDS, |t| t.all().all(|g| !g.is_down(who)));
        assert!(t.all().all(|g| g.helps.is_empty()));
        assert_eq!(t.one(who).hero.life.deaths, 0);
        t.goes(0.5);
        t.right();
    }
}

#[test]
fn what_is_done_with_the_hands_is_seen_by_all_with_what_is_in_them() {
    for by in [0, 1] {
        let mut t = Table::new(5, 2);
        for (what, doing) in [(Stuff::Pipebomb, THROWS), (Stuff::Tin, EATS), (Stuff::Patch, MENDS)] {
            let g = t.one(by);
            g.hero.life.bag.put(heap(what, 1));
            g.hero.life.item = what;
            g.hero.life.health = 50.0;
            g.hero.pitch = 0.6;
            for i in &mut t.inputs { i.pitch = 0.6 }
            t.one(by).use_item();
            let sees = |g: &Game| g.mates.iter().find(|m| m.id == by).is_some_and(|m| m.pose.doing == doing && Stuff::ALL[usize::from(m.pose.blow)] == what);
            let mut seen = [0; 3];
            for _ in 0..90 { t.step(); for g in t.all() { if sees(g) { seen[usize::from(g.me)] += 1 } } }
            for who in (0..3).filter(|w| *w != by) { assert!(seen[usize::from(who)] > 25, "{who} saw {by} with {what:?} for {} steps", seen[usize::from(who)]) }
        }
        t.right();
    }
}

#[test]
fn whoever_comes_to_somebody_stands_beside_them_and_not_in_them() {
    // By the beds they wake up in, where it is narrow, and in the open.
    let mut tried = 0;
    for seed in [5, 44, 91] {
        let g = Game::new(seed, Life::new("AL"));
        for whom in [g.hero.at, OPEN] {
            let mut n = Game::guest(seed, g.clock, 1, Life::new("BO"));
            n.need_land(whom);
            let whom = whom.with_y(n.places.support(whom + Vec3::Y * 0.6, 0.3, 0.8));
            n.comes_beside(whom);
            let far = n.hero.at.distance(whom);
            assert!(far > 0.6 && far < 5.0, "{far} m from them at {whom} in {seed}");
            assert!(n.places.sees(whom + Vec3::Y, n.hero.at + Vec3::Y), "in the next room");
            tried += 1;
        }
    }
    assert!(tried > 4);
    // And whoever got into the very same place all the same is out of it for everybody.
    let mut t = Table::new(5, 2);
    let at = t.host.hero.at;
    for who in [1, 2] { t.one(who).hero.at = at }
    t.goes(2.5);
    for g in t.all() {
        let all: Vec<Vec3> = g.mates.iter().map(|m| m.at).chain([g.hero.at]).collect();
        for (n, a) in all.iter().enumerate() { for b in &all[n + 1..] { assert!(a.distance(*b) > 0.4, "{} m apart for {}", a.distance(*b), g.me) } }
    }
}

#[test]
fn whoever_goes_off_is_hurt_or_leaves_lets_go_of_them_for_all() {
    for how in 0..3 {
        let mut t = Table::new(5, 2);
        t.fells(0);
        t.one(1).helps_up(0);
        t.until("seen by all", 1.5, |t| t.all().all(|g| g.helped(0).is_some()));
        match how {
            0 => t.inputs[1].go = Vec2::Y,
            1 => { let at = t.one(1).hero.at; t.one(1).hurt(9.0, at + Vec3::X) }
            _ => { t.hosting.part(&mut t.host, 1); t.guests.remove(0); }
        }
        t.until("let go", 2.0, |t| t.all().all(|g| g.helps.is_empty()));
        assert!(t.all().all(|g| g.is_down(0)), "they are not up by that");
        // Somebody else can, from the beginning.
        t.one(2).helps_up(0);
        t.until("up", HELP_SECONDS + 2.0, |t| t.all().all(|g| !g.is_down(0)));
        t.right();
    }
}

#[test]
fn two_do_not_get_one_up_twice_as_fast() {
    let mut t = Table::new(5, 2);
    t.fells(0);
    t.one(1).helps_up(0);
    t.one(2).helps_up(0);
    t.goes(HELP_SECONDS * 0.7);
    assert!(t.host.is_down(0) && t.host.helps.len() == 1);
    t.until("up", HELP_SECONDS, |t| t.all().all(|g| !g.is_down(0)));
    t.right();
}

#[test]
fn a_ride_a_fight_and_one_who_comes_late_look_the_same_to_all() {
    let mut t = Table::new(5, 1);
    let at = t.host.hero.at + Vec3::new(4.0, 0.2, -3.0);
    let id = t.host.new_id();
    let mut c = Car::new(id, CarKind::Pickup, at, 0.0, 1.0);
    (c.fuel, c.used) = (20.0, true);
    t.host.tell(Tell::Car(Box::new(c)));
    t.until("a car", 2.0, |t| t.guests[0].g.cars.iter().any(|c| c.id == id));
    t.one(1).ask(Ask::Sit { car: id, seat: 0 });
    t.host.ask(Ask::Sit { car: id, seat: 1 });
    t.until("both sit", 3.0, |t| t.all().all(|g| g.cars.iter().any(|c| c.id == id && c.seats[0] == Some(1) && c.seats[1] == Some(0))));
    t.goes(1.0);
    (t.inputs[1].gas, t.inputs[1].go.x) = (1.0, 0.3);
    let mut most: f32 = 0.0;
    for n in 0..500 {
        t.step();
        if n == 250 { t.inputs[1].go.x = -0.5 }
        // Whoever sits in it is in it, on every screen, in every step.
        for g in t.all() {
            let c = g.cars.iter().find(|c| c.id == id).expect("it is there");
            for m in &g.mates { if let Some((_, s)) = m.pose.seat { most = most.max(m.at.distance(c.rides_at(s, m.pose.board))) } }
        }
    }
    assert!(most < 0.01, "somebody is {most} m from their seat");
    t.inputs[1] = Input { brake: 1.0, ..Input::default() };
    t.goes(4.0);
    t.inputs[1] = Input::default();
    t.one(1).leave_car();
    t.host.leave_car();
    t.goes(1.5);
    // Now some that come for them, and one who joins in the middle of it.
    let near = t.host.hero.at;
    for (n, k) in [Kind::Husk, Kind::Hound, Kind::Wasp, Kind::Rustler, Kind::Boiler].into_iter().enumerate() { t.host.spawn(k, 1, near + Vec3::new(7.0 + n as f32, 0.2, 5.0)); }
    t.goes(2.0);
    t.comes("CY");
    let to = near + Vec3::new(-2.0, 0.0, 2.0);
    let w = t.one(2);
    w.need_land(to);
    w.move_to(to.with_y(w.places.ground(to.x, to.z)));
    for n in 0..1500 {
        if n % 20 == 0 { for who in 0..t.guests.len() {
            let g = &t.guests[who].g;
            let Some(f) = g.foes.iter().filter(|f| f.alive()).min_by(|a, b| a.at.distance(g.hero.at).total_cmp(&b.at.distance(g.hero.at))) else { continue };
            let d = f.middle() - g.hero.eye();
            t.inputs[who + 1] = Input { yaw: (-d.x).atan2(-d.z), pitch: d.y.atan2(d.x.hypot(d.z)), fire: true, melee: d.length() < 2.5, ..Input::default() };
        } }
        t.step();
    }
    let fell = t.host.foes.iter().filter(|f| !f.alive()).count() + t.all().map(|g| g.hero.life.felled as usize).sum::<usize>();
    assert!(fell > 0, "nothing fell: it says little");
    // What the keeper did was heard by the others.
    assert!(t.guests.iter().all(|w| w.news.iter().any(|n| matches!(n, News::Others { .. } | News::CueAt(..)))));
    t.right();
}

#[test]
fn whatever_falls_lies_on_the_ground_for_all_of_them() {
    let mut t = Table::new(5, 1);
    for kinds in Kind::ALL.chunks(6) {
        let near = t.host.hero.at;
        let mut ids = Vec::new();
        for (n, kind) in kinds.iter().enumerate() {
            let p = near + Vec3::new(-10.0 + 4.0 * n as f32, 0.0, 9.0);
            let ground = t.host.places.support(p.with_y(p.y + 2.0), 0.3, 1.0);
            // In mid air, thrown, struck in a jump: wherever it was.
            let f = t.host.spawn(*kind, 1, p.with_y(ground + 5.0));
            f.at.y = ground + 5.0;
            ids.push(f.id);
            let id = f.id;
            t.host.hits_foe(0, id, 1.0e7);
            // Those who get up once.
            t.host.hits_foe(0, id, 1.0e7);
        }
        t.goes(2.2);
        for (who, g) in t.all().enumerate() {
            for f in g.foes.iter().filter(|f| ids.contains(&f.id)) {
                let over = f.at.y - g.places.support(f.at + Vec3::Y * 0.2, 0.3, 0.5);
                assert!(f.alive() || over.abs() < 0.1, "{:?} lies {over} m up for {who}", f.kind);
            }
        }
        t.goes(10.0);
        for (who, g) in t.all().enumerate() { assert!(!g.foes.iter().any(|f| ids.contains(&f.id) && !f.alive()), "it lies there for ever for {who}") }
        t.host.foes.clear();
    }
    t.right();
}

/// A watch that never sees anything would let everything by.
#[test]
fn what_is_not_the_same_is_noticed() {
    for how in 0..5 {
        let mut t = Table::new(5, 1);
        let at = t.host.hero.at;
        t.host.spawn(Kind::Husk, 1, at + Vec3::new(9.0, 0.2, 0.0)).mind.wait = 99.0;
        t.goes(1.0);
        t.right();
        let id = t.host.foes[0].id;
        t.looks = false;
        for _ in 0..60 {
            t.step();
            let w = &mut t.guests[0];
            match how {
                0 => w.g.mates[0].at.x += 1.0,
                1 => for f in &mut w.g.foes { f.at.z += 1.0 },
                2 => w.g.foes.retain(|f| f.id != id),
                3 => w.g.mates[0].pose.resting = true,
                _ => w.g.helps.push(coldstart::sim::help::Help::new(0, 1)),
            }
            t.watch.moments((&t.host, &t.past), (&t.guests[0].g, &t.guests[0].past), STEP * 2.0);
        }
        assert!(!t.watch.broken.is_empty(), "nobody noticed number {how}");
    }
}

#[test]
fn nobody_comes_into_the_world_inside_somebody() {
    for (seed, at) in [(5, OPEN), (9, Vec3::new(40.0, 0.0, 60.0)), (23, Vec3::new(192.0, 0.0, -128.0)), (77, Vec3::new(-330.0, 0.0, 210.0))] {
        let mut g = Game::new(seed, Life::new("AL"));
        g.need_land(at);
        g.move_to(at.with_y(g.places.ground(at.x, at.z)));
        let me = g.hero.at;
        // A whole crowd in one place, all at once.
        for n in 0..14 { g.spawn(Kind::ALL[n * 3 % 18], 1, me + Vec3::new(5.0, 0.1, 0.0)).mind.wait = 9.0; }
        let mut w = Watch::default();
        for n in 0..600 { g.hero.life.health = 90.0; g.step(&Input::default()); if n % 6 == 0 { w.looks(&g, 0.1) } }
        let bad: Vec<_> = w.broken.iter().filter(|b| matches!(b.law, Law::NobodyIsInsideAnother | Law::NobodyIsInsideACar | Law::NobodyIsInAWall)).collect();
        assert!(bad.is_empty(), "seed {seed}: {bad:?}");
    }
}

#[test]
fn those_who_live_somewhere_stand_apart() {
    for seed in [3, 5, 11, 42] {
        let mut g = Game::new(seed, Life::new("AL"));
        let mut some = 0;
        for x in -5..5 { for z in -5..5 {
            let k = g.places.chunk(glam::IVec2::new(x, z));
            for (n, a) in k.people.iter().enumerate() {
                some += 1;
                for b in &k.people[n + 1..] { assert!(a.at.distance(b.at) > 0.6, "seed {seed}: two stand at {:.1}", a.at) }
            }
        } }
        assert!(some > 0);
    }
}

#[test]
fn nobody_comes_along_who_was_not_asked() {
    let mut g = Game::new(5, Life::new("AL"));
    g.need_land(OPEN);
    g.move_to(OPEN.with_y(g.places.ground(OPEN.x, OPEN.z)));
    let at = g.hero.at;
    for what in (0..HAPPENINGS.len()).filter(|n| HAPPENINGS[*n].turns.contains(&Turn::Follows)) {
        g.begin_event(what, at + Vec3::X, Some(Turn::Follows));
        let id = g.events.last().expect("it is there").id;
        g.ask(Ask::Answer { event: id });
        assert!(!g.foes.iter().any(|f| f.side == Side::Friend), "{} walks with one", HAPPENINGS[what].name);
        g.events.clear();
    }
}

#[test]
fn whoever_was_asked_along_waits_and_goes_home_when_told() {
    let mut t = Table::new(5, 1);
    let at = t.host.hero.at;
    t.host.befriend("WREN".into(), Kind::Usher, 1, at + Vec3::X * 3.0);
    let id = t.host.foes.last().expect("they are here").id;
    let heel = |g: &Game| g.foes.iter().find(|f| f.id == id).map(|f| f.heel);
    t.until("seen", 2.0, |t| t.all().all(|g| heel(g) == Some(Heel::Follows)));
    // They keep their distance.
    t.goes(3.0);
    let f = t.host.foes.iter().find(|f| f.id == id).expect("here");
    assert!(f.at.distance(t.host.hero.at) > 1.5);
    // They ride with whoever leads them, in a seat nobody else has.
    let car = t.host.new_id();
    let mut c = Car::new(car, CarKind::Van, at + Vec3::new(-3.5, 0.2, 0.0), 0.0, 1.0);
    c.used = true;
    t.host.tell(Tell::Car(Box::new(c)));
    t.host.ask(Ask::Sit { car, seat: 0 });
    t.until("they get in", 12.0, |t| t.all().all(|g| g.foes.iter().any(|f| f.id == id && f.rides.is_some_and(|r| r.0 == car && r.1 > 0))));
    t.host.leave_car();
    t.until("they get out", 3.0, |t| t.all().all(|g| g.foes.iter().any(|f| f.id == id && f.rides.is_none())));
    // One press by anybody, and they wait; then they are left, and go home by themselves.
    let to = t.host.foes.iter().find(|f| f.id == id).expect("here").at + Vec3::X;
    t.one(1).move_to(to);
    t.goes(0.5);
    t.one(1).ask(Ask::Friend { id });
    t.until("they wait", 2.0, |t| t.all().all(|g| heel(g) == Some(Heel::Waits)));
    let off = OPEN + Vec3::new(0.0, 0.0, 200.0);
    for who in 0..2 { let g = t.one(who); g.need_land(off); g.move_to(off.with_y(g.places.ground(off.x, off.z))) }
    t.until("they are gone", 8.0, |t| t.all().all(|g| heel(g).is_none()));
    t.right();
}
