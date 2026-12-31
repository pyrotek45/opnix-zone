//! Hours of play against the laws of the world (`coldstart::laws`): one keeps the world, two are guests with
//! a line that is slow and loses things, and all of them press what a child would. Now and then something is
//! put in their way, so that what is rare happens as well: cars, a pack of them, somebody who goes down.
//!
//! What it finds it tells with its seed and its step; `LAWS_SEED=7 cargo test --test laws -- --nocapture`
//! plays the same again, `LAWS_MINUTES=0.2` only the beginning of it. `cargo test --release --test laws -- --ignored --nocapture` plays for long.

use coldstart::{
    data::foes::Kind,
    laws::{Broken, Law, Past, Watch},
    player::{Plan, Player},
    sim::{
        Game, Input,
        body::Life,
        foe::{Heel, Mood, Side},
        car::Car,
        chunk::CarKind,
        far::{Hosting, Up, Visiting, Word},
        game::{Ask, GREY_SECONDS, STEP, Who},
    },
};
use glam::{Vec2, Vec3};
use oz_core::rng::Rng;
use std::collections::{BTreeMap, VecDeque};

/// Steps a word is under way at the least, and how many more it may be; and the share of those that is lost
/// of what may be lost.
const LAG: u64 = 6;
const LAG_MORE: usize = 5;
const LOST: f32 = 0.05;
/// Steps between two looks.
const LOOKS: u64 = 6;
const CARS: [CarKind; 5] = [CarKind::Hatch, CarKind::Pickup, CarKind::Van, CarKind::Truck, CarKind::Bike];
/// Where they begin: a town not far from the first fire.
const OUT_THERE: Vec3 = Vec3::new(192.0, 0.2, -128.0);
/// Seconds between two things that are put in their way.
const MISCHIEF: f32 = 12.0;

/// Presses whatever there is, but means it for a while: walks somewhere, shoots at something, opens a thing.
struct Child { rng: Rng, left: f32, now: Input, turns: f32, taps: f32, meets: bool }

impl Child {
    fn new(seed: u64) -> Self { Self { rng: Rng::new(seed), left: 0.0, now: Input::default(), turns: 0.0, taps: 0.0, meets: false } }
    fn plays(&mut self, g: &Game) -> Input {
        self.left -= STEP;
        if self.left <= 0.0 {
            let r = &mut self.rng;
            self.left = r.range(0.4, 3.5);
            let yaw = r.range(-3.1, 3.1);
            let mut i = Input { yaw, pitch: r.range(-0.4, 0.3), ..Input::default() };
            // Often towards somebody or something that can be used: a child does not walk into the empty land.
            self.meets = r.chance(0.6);
            if r.chance(0.8) { i.go = Vec2::new(r.range(-0.4, 0.4), 1.0) }
            (i.run, i.crouch, i.aim) = (r.chance(0.4), r.chance(0.12), r.chance(0.25));
            (i.gas, i.brake) = if r.chance(0.8) { (r.range(0.4, 1.0), 0.0) } else { (0.0, 1.0) };
            i.fire_held = r.chance(0.2);
            self.turns = r.range(-0.8, 0.8);
            self.taps = if g.hero.seat.is_some() { 0.004 } else { 0.05 };
            self.now = i;
        }
        self.now.yaw += self.turns * STEP;
        if self.meets && g.hero.seat.is_none() {
            let me = g.hero.at;
            // It goes for what comes near, and hits or shoots it.
            if let Some(f) = g.foes.iter().filter(|f| f.alive() && f.wild() && f.at.distance(me) < 18.0).min_by(|a, b| a.at.distance(me).total_cmp(&b.at.distance(me))) {
                let d = f.middle() - (me + Vec3::Y * 1.6);
                (self.now.yaw, self.now.pitch) = ((-d.x).atan2(-d.z), d.y.atan2(d.x.hypot(d.z)));
                let mut i = self.now;
                (i.fire, i.fire_held, i.melee, i.go.y) = (self.rng.chance(0.3), true, d.length() < 2.6 && self.rng.chance(0.1), if d.length() > 6.0 { 0.6 } else { 0.0 });
                return i;
            }
            let cars = g.cars.iter().filter(|c| c.at.distance(me) < 40.0).map(|c| c.at);
            if let Some(to) = cars.chain(g.mates.iter().filter(|m| m.down).map(|m| m.at)).min_by(|a, b| a.distance(me).total_cmp(&b.distance(me))) {
                let d = to - me;
                self.now.yaw = (-d.x).atan2(-d.z);
                self.now.pitch = -0.25;
            }
        }
        let r = &mut self.rng;
        let mut i = self.now;
        (i.tap, i.jump, i.dodge, i.melee) = (r.chance(self.taps), r.chance(0.008), r.chance(0.004), r.chance(0.01));
        (i.fire, i.reload, i.throw, i.lamp, i.ping) = (i.fire_held && r.chance(0.2), r.chance(0.003), r.chance(0.001), r.chance(0.002), r.chance(0.001));
        if r.chance(0.003) { i.slot = Some(r.below(4) as u8) }
        i
    }
}

/// Words on their way, in order.
struct Line<T>(VecDeque<(u64, T)>);
impl<T> Line<T> {
    fn sends(&mut self, now: u64, rng: &mut Rng, word: T, may_be_lost: bool) {
        if may_be_lost && rng.chance(LOST) { return }
        let at = (now + LAG + rng.below(LAG_MORE) as u64).max(self.0.back().map_or(0, |l| l.0));
        self.0.push_back((at, word));
    }
    fn brings(&mut self, now: u64) -> Vec<T> {
        let mut all = Vec::new();
        while self.0.front().is_some_and(|l| l.0 <= now) { all.push(self.0.pop_front().expect("it is there").1) }
        all
    }
}

struct Guest { g: Game, visiting: Visiting, child: Child, up: Line<Up>, down: Line<Word>, watch: Watch, past: Past }

/// How often what is rare came about: without it a green light says nothing.
#[derive(Default, Debug)]
struct Saw { rides: usize, together: usize, downs: usize, raised: usize, helped: usize, along: usize, killed: usize, dark: usize }

fn play(seed: u64, minutes: f32) -> (Vec<Broken>, Saw) {
    let mut rng = Rng::new(seed ^ 0x1A35);
    let mut host = Game::new(seed, Life::new("AL"));
    // The black is there in a minute.
    host.clock = GREY_SECONDS - 60.0;
    // Not where nothing hunts.
    host.move_to(OUT_THERE);
    let mut hosting = Hosting::default();
    let mut leads = Player::new(Plan::Story, seed);
    let mut wild = Child::new(seed);
    let mut watch = Watch::default();
    let mut guests: Vec<Guest> = ["BO", "CY"].iter().enumerate().map(|(n, name)| {
        let life = Life::new(name);
        let who = hosting.welcome(&mut host, &life).expect("there is room");
        Guest { g: Game::guest(seed, host.clock, who, life), visiting: Visiting::default(), child: Child::new(seed * 31 + n as u64), up: Line(VecDeque::new()), down: Line(VecDeque::new()), watch: Watch::default(), past: Past::default() }
    }).collect();
    let mut past = Past::default();
    let mut saw = Saw::default();
    let mut lay = [false; 4];
    let mut trouble = MISCHIEF;
    for now in 0..(minutes * 60.0 / STEP) as u64 {
        for w in &mut guests {
            for up in w.up.brings(now) { hosting.hear(&mut host, w.g.me, up) }
        }
        // By turns a player with a plan and a child.
        let i = if now / 3600 % 2 == 0 { leads.plays(&mut host) } else { wild.plays(&host) };
        host.step(&i);
        past.goes_on(&host);
        for (who, word, lossy) in hosting.after(&mut host) {
            let w = &mut guests[usize::from(who) - 1];
            w.down.sends(now, &mut rng, word, lossy);
        }
        for w in &mut guests {
            for word in w.down.brings(now) { w.visiting.hear(&mut w.g, word) }
            let i = w.child.plays(&w.g);
            w.g.step(&i);
            w.past.goes_on(&w.g);
            for (up, lossy) in w.visiting.after(&mut w.g) { w.up.sends(now, &mut rng, up, lossy) }
        }
        if now % LOOKS == 0 {
            let dt = STEP * LOOKS as f32;
            watch.looks(&host, dt);
            for w in &mut guests { w.watch.looks(&w.g, dt); w.watch.compares(&host, &w.g, dt); w.watch.moments((&host, &past), (&w.g, &w.past), dt) }
            let sit = guests.iter().filter(|w| w.g.hero.seat.is_some()).count() + usize::from(host.hero.seat.is_some());
            (saw.rides, saw.together) = (saw.rides + usize::from(sit > 0), saw.together + usize::from(host.cars.iter().any(|c| c.seats.iter().flatten().count() > 1)));
            (saw.helped, saw.along) = (saw.helped + usize::from(!host.helps.is_empty()), saw.along + usize::from(host.foes.iter().any(|f| f.rides.is_some())));
            saw.dark += usize::from(host.phase().curfew());
        }
        for (n, is) in std::iter::once(host.hero.down.is_some()).chain(guests.iter().map(|w| w.g.hero.down.is_some())).enumerate() {
            if is && !lay[n] { saw.downs += 1 }
            if !is && lay[n] { saw.raised += 1 }
            lay[n] = is;
        }
        saw.killed = host.hero.life.felled as usize + guests.iter().map(|w| w.g.hero.life.felled as usize).sum::<usize>();
        host.news.clear();
        for w in &mut guests { w.g.news.clear() }
        trouble -= STEP;
        if trouble <= 0.0 {
            trouble = MISCHIEF * rng.range(0.6, 1.4);
            let near = host.hero.at;
            // The others do not stay behind.
            for w in &mut guests { if w.g.hero.at.distance(near) > 45.0 && w.g.hero.seat.is_none() && let Some(p) = host.places.free_near(near + Vec3::X * 3.0, 0.3, 1.8, 8.0) { w.g.move_to(p) } }
            match rng.below(6) {
                0 | 1 => if let Some(p) = host.places.free_near(near + Vec3::new(rng.range(-9.0, 9.0), 0.0, rng.range(-9.0, 9.0)), 1.6, 1.6, 14.0).filter(|p| p.y < host.places.ground(p.x, p.z) + 0.3) {
                    let id = host.new_id();
                    let mut c = Car::new(id, *rng.pick(&CARS).expect("there are some"), p, rng.range(-3.1, 3.1), 1.0);
                    c.used = true;
                    host.tell(coldstart::sim::game::Tell::Car(Box::new(c)));
                },
                2 => {
                    // One of every kind sooner or later, those that fly too; and now and then a friend.
                    for _ in 0..3 {
                        let Some(p) = host.places.free_near(near + Vec3::new(rng.range(-14.0, 14.0), 0.0, rng.range(-14.0, 14.0)), 0.6, 1.9, 12.0) else { continue };
                        let kind = *rng.pick(&Kind::ALL).expect("there are some");
                        let friend = rng.chance(0.15);
                        let f = host.comes_in(kind, 1, p);
                        (f.mood, f.health) = (Mood::Look, f.health.min(40.0));
                        if friend { (f.side, f.name) = (Side::Friend, Some("NINES".into())) }
                    }
                }
                3 => { let w = rng.below(2); guests[w].g.hero.life.health = 1.0; }
                4 => {
                    // One goes down, and another is beside them: they press what there is to press.
                    let (one, other) = if rng.chance(0.5) { (0, 1) } else { (1, 0) };
                    let at = guests[one].g.hero.at;
                    if guests[one].g.hero.seat.is_none() && guests[one].g.hero.down.is_none() && let Some(p) = guests[one].g.places.free_near(at + Vec3::X, 0.3, 1.8, 3.0) {
                        (guests[one].g.hero.life.health, guests[one].g.hero.life.plate) = (1.0, None);
                        guests[one].g.hurt(300.0, at + Vec3::Z);
                        if guests[other].g.hero.seat.is_none() { guests[other].g.move_to(p) }
                    }
                }
                _ => {
                    // All into one car, whoever is up and near.
                    if let Some(id) = host.cars.iter().filter(|c| c.at.distance(near) < 14.0 && c.kind.facts().seats.len() > 2).map(|c| c.id).next() {
                        // A friend who was asked along gets in as well, if there is a seat left.
                        if let Some(p) = host.places.free_near(near + Vec3::Z * 1.5, 0.6, 1.9, 6.0) {
                            let f = host.comes_in(Kind::Usher, 1, p);
                            (f.side, f.name, f.heel) = (Side::Friend, Some("NINES".into()), Heel::Follows);
                        }
                        host.ask(Ask::Sit { car: id, seat: 0 });
                        for (n, w) in guests.iter_mut().enumerate() { if w.g.hero.down.is_none() && w.g.hero.seat.is_none() && w.g.hero.at.distance(near) < 14.0 { w.g.ask(Ask::Sit { car: id, seat: n as u8 + 1 }) } }
                    }
                }
            }
        }
    }
    let mut all = watch.broken;
    for w in guests { all.extend(w.watch.broken) }
    all.sort_by_key(|b| b.step);
    (all, saw)
}

/// What is told of a law that was broken: how often, and the first few times.
fn tells(all: &[(u64, Broken)]) {
    let mut by: BTreeMap<Law, Vec<&(u64, Broken)>> = BTreeMap::new();
    for b in all { by.entry(b.1.law).or_default().push(b) }
    for (law, b) in by {
        println!("{law:?}: {} TIMES", b.len());
        for (seed, b) in b.iter().take(12) { println!("    seed {seed}, step {} ({:.0} s), at {:.1}: {}", b.step, b.step as f32 * STEP, b.at, b.what) }
    }
}

fn keeps_the_law(seeds: std::ops::Range<u64>, minutes: f32) {
    let seeds: Vec<u64> = std::env::var("LAWS_SEED").ok().and_then(|s| s.parse().ok()).map_or(seeds.collect(), |s| vec![s]);
    let done: Vec<_> = std::thread::scope(|s| { let all: Vec<_> = seeds.iter().map(|n| s.spawn(move || (*n, play(*n, minutes)))).collect(); all.into_iter().map(|t| t.join().expect("it was played to the end")).collect() });
    let mut all = Vec::new();
    let mut sum = Saw::default();
    for (seed, (broken, saw)) in done {
        println!("seed {seed}: {saw:?}");
        (sum.helped, sum.along, sum.raised) = (sum.helped + saw.helped, sum.along + saw.along, sum.raised + saw.raised);
        (sum.rides, sum.together, sum.downs, sum.killed, sum.dark) = (sum.rides + saw.rides, sum.together + saw.together, sum.downs + saw.downs, sum.killed + saw.killed, sum.dark + saw.dark);
        all.extend(broken.into_iter().map(|b| (seed, b)));
    }
    tells(&all);
    // One game alone may be a quiet one.
    assert!(std::env::var("LAWS_SEED").is_ok() || sum.rides > 0 && sum.together > 0 && sum.helped > 0 && sum.along > 0 && sum.downs > 0 && sum.raised > 0 && sum.killed > 20 && sum.dark > 0, "too little happened for it to mean anything: {sum:?}");
    assert!(all.is_empty(), "{} times a law was broken, see above", all.len());
}

#[test]
fn whatever_three_of_them_do_the_laws_hold() { keeps_the_law(1..7, std::env::var("LAWS_MINUTES").ok().and_then(|m| m.parse().ok()).unwrap_or(4.0)) }

#[test]
#[ignore = "an hour of play each: for a release"]
fn and_for_hours() { keeps_the_law(10..14, 40.0) }

/// A watch that never sees anything would let everything by.
#[test]
fn a_broken_law_is_seen() {
    let mut g = Game::new(3, Life::new("AL"));
    g.move_to(OUT_THERE);
    g.step(&Input::default());
    let at = g.hero.at;
    for side in [-1.0, 1.0] { g.spawn(coldstart::data::foes::Kind::Husk, 2, at + glam::Vec3::X * side * 6.0); }
    let see = |g: &mut Game, law: Law| { let mut w = Watch::default(); for _ in 0..60 { w.looks(g, 0.1) } w.broken.iter().any(|b| b.law == law) };
    assert!(g.foes.len() > 1 && !see(&mut g, Law::NobodyIsInsideAnother));
    let to = g.foes[0].at;
    g.foes[1].at = to;
    assert!(see(&mut g, Law::NobodyIsInsideAnother));
    g.foes[0].at.y += 4.0;
    g.foes[0].mood = Mood::Dead;
    assert!(see(&mut g, Law::TheDeadLieDown));
    g.cars.push(Car::new(900, CarKind::Van, at, 0.0, 1.0));
    assert!(see(&mut g, Law::NobodyIsInsideACar));
    g.cars[0].seats[1] = Some(3 as Who);
    assert!(see(&mut g, Law::ASeatIsForOne));
}
