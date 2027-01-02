//! Somebody who plays by the rules: it is shown what a player is shown (the marks on the map, prompts, those
//! in sight) and does what a player can do, which is an [`Input`] each step, and on a page what the page's own
//! rows call. It is never put anywhere, given anything or mended by anybody. What it cannot do, the game may
//! be asking too much of. Used by `tests/whole.rs`, and by the program with `COLDSTART_BOT=story`.

use crate::{
    data::{guns::GunKind, skills::Perk, stuff::Stuff},
    sim::{
        Game, Input,
        bag::Item,
        body::{Hand, TALL, WIDE, flat, toward, xz},
        chunk::{Job, Station},
        deeds::{Slot, Thing},
        foe::{Foe, Mood},
        game::{Ask, News, Page, Whose},
        loot::Loot,
        path::{Way, find_within},
        places::{STEP, What},
        story::{Errand, Quest, TOLD, WALKED},
        world::{chunk_of, level_at},
    },
};
use glam::{IVec2, Vec2, Vec3};
use oz_core::rng::Rng;
use std::{collections::HashMap, f32::consts::{PI, TAU}};

/// Steps of the rules in a second.
const STEPS: u64 = 60;
/// Seconds before anybody answers to what they see, as people do.
const REACTS: f32 = 0.22;
/// Radians a hand turns the view in a step at the most, and the share of the way it goes in one.
const TURNS_MOST: f32 = 0.13;
const TURNS_SHARE: f32 = 0.24;
/// Radians its aim wanders off.
const SHAKES: f32 = 0.010;
/// Metres from which somebody is minded.
const MINDS: f32 = 42.0;
/// Metres it walks at once towards what is far off, and how much is thought about that.
const LEG: f32 = 44.0;
const LEG_LOOKS: usize = 1600;
/// The same for a way up a whole tower.
const ALL_LOOKS: usize = 14_000;
/// Seconds one thing may take before it is let be, and for how long it then is.
const PATIENCE: f32 = 40.0;
const PATIENCE_LYING: f32 = 14.0;
/// Seconds a fight may go on without a scratch to the other, and how long they are then let be.
const NOTHING_COMES_OF_IT: f64 = 15.0;
const LETS_BE: f64 = 45.0;
const LET_BE: f32 = 600.0;
/// Share of its health below which it takes something for it, and below which it runs.
const MENDS_BELOW: f32 = 0.62;
const RUNS_BELOW: f32 = 0.30;
/// Of a hundred: what it eats at, and what it warms up at.
const EATS_BELOW: f32 = 55.0;
const COLD_BELOW: f32 = 35.0;
/// The hour of the day, in seconds, from which it looks for a bed. One can sleep from a little before.
const BED_TIME: f64 = 548.0;
/// How many levels a place may be above one before one goes and learns something first.
const DARES: u8 = 2;
/// Errands taken along at once, besides the story.
const TAKES: usize = 3;
/// Kilograms from which things are taken apart.
const HEAVY: f32 = 44.0;

/// Heaps come by themselves to whoever is near.
const LIES: &str = "WHAT LIES THERE";

/// Up there, and how many days until there is somebody again.
const ROOF: &str = "THE ROOF";
const TOPS_AGAIN: u32 = 3;
/// Metres from which on a car is worth it, how near one has to stand, and how near to the place one gets out.
const DRIVES_FROM: f32 = 520.0;
const CAR_NEAR: f32 = 45.0;
const GETS_OUT: f32 = 48.0;
/// Metres from the middle of the longest one to its door, and one more.
const CAR_LONG: f32 = 6.0;

/// Metres from home, for each ember, from which it is worth the way back at once.
const GOES_HOME: f32 = 900.0;
/// Metres to the side in which a train is waited for.
const WAITS_FOR_TRAIN: (f32, f32) = (4.0, 20.0);

/// What it plays for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    /// The long story, to the morning.
    Story,
    /// Errands off the board, of one kind.
    Errands(Sort),
    /// Only what it has already.
    Has,
}

/// The kinds of errand there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[rustfmt::skip]
pub enum Sort { Any, Fetch, Find, Climb, Slay, Nest, Deliver, Hold, Gather, Job }

impl Sort {
    pub fn of(e: &Errand) -> Self {
        match e { Errand::Fetch(_) => Sort::Fetch, Errand::Find => Sort::Find, Errand::Climb => Sort::Climb, Errand::Slay(_) => Sort::Slay, Errand::Nest(_) => Sort::Nest, Errand::Deliver => Sort::Deliver, Errand::Hold(_) => Sort::Hold, Errand::Gather(_) => Sort::Gather, Errand::Job(..) => Sort::Job }
    }
    fn wants(self, e: &Errand) -> bool { self == Sort::Any || self == Sort::of(e) }
}

/// One thing it is about to do.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Doing {
    /// Go there, so near, for the errand with this number.
    Errand(u32, Vec3, f32),
    Go(Vec3, f32, &'static str),
    Take(u32, Vec3),
    Open(IVec2, u16, Vec3),
    Talk(IVec2, u16, Vec3),
    Board(Vec3),
    Bed(Vec3),
    Camp,
    Bell(Vec3),
    /// Into that car, at its wheel.
    Car(u32, Vec3),
    /// Something that waits by the road, to be answered.
    Answer(u32, Vec3),
}

impl Doing {
    fn key(&self) -> [i32; 4] {
        let p = |v: Vec3| [v.x as i32, v.y as i32, v.z as i32];
        let (n, [x, y, z]) = match self { Doing::Errand(id, ..) => (1000 + *id as i32, [0; 3]), Doing::Go(a, ..) => (1, p(*a)), Doing::Take(_, a) => (2, p(*a)), Doing::Open(_, _, a) => (3, p(*a)), Doing::Talk(_, _, a) => (4, p(*a)), Doing::Board(a) => (5, p(*a)), Doing::Bed(a) => (6, p(*a)), Doing::Camp => (7, [0; 3]), Doing::Bell(a) => (8, p(*a)), Doing::Car(id, _) => (9, [*id as i32, 0, 0]), Doing::Answer(id, _) => (10, [*id as i32, 0, 0]) };
        [n, x, y, z]
    }
}

/// On its way somewhere on foot.
#[derive(Default)]
struct Walk {
    to: Vec3,
    way: Way,
    next: usize,
    age: f32,
    stuck: f32,
    was: Vec3,
    /// It has gone wrong this often on the way there.
    wrong: u32,
    /// Seconds without coming nearer than ever before.
    nearest: f32,
    no_nearer: f32,
    /// Seconds until it is thought about again, and how often there was no way at all.
    waits: f32,
    hopeless: u32,
}

/// One errand, from when it was taken.
#[derive(Clone, Debug)]
pub struct Entry {
    pub id: u32,
    pub what: Errand,
    pub name: String,
    pub chapter: Option<u8>,
    /// How far out it is.
    pub level: u8,
    /// Seconds of the world.
    pub taken: f64,
    pub paid: Option<f64>,
}

/// The one who plays.
pub struct Player {
    pub plan: Plan,
    /// What happened, in words, each with the seconds of the world.
    pub story: Vec<(f64, String)>,
    /// Everything it was ever paid for.
    pub paid: Vec<String>,
    pub deaths: u32,
    rng: Rng,
    look: Vec2,
    want: Vec2,
    walk: Walk,
    doing: Option<Doing>,
    since: f32,
    let_be: HashMap<[i32; 4], f64>,
    seen: HashMap<u32, f64>,
    page: Option<Page>,
    boards: HashMap<[i32; 2], u32>,
    shopped: HashMap<[i32; 2], u32>,
    tapped: f32,
    ate: f32,
    threw: f32,
    /// Who is fought, and which way one goes for it: thought about a few times a second.
    at_whom: Option<(u32, bool)>,
    steps_to: Vec2,
    side: f32,
    rests: f32,
    thinks: u32,
    /// The fight that goes on: whom with, how much was left of them, and since when that did not change.
    round: (u32, f32, f64),
    /// Whom to let be, for nothing came of it, and until when.
    spared: HashMap<u32, f64>,
    /// Who is fought right now, of what level, with how much health, and how far off.
    foe_was: Option<(crate::data::foes::Kind, u8, f32, f32)>,
    /// Who is after it just now, for telling whom it fell to.
    around: String,
    /// The last few blows it had: when, and how much of its health they took.
    blows: Vec<(f64, f32)>,
    clock: f64,
    /// The errands there were, and what became of them.
    pub ledger: Vec<Entry>,
    /// The way by road, how far along it is, and how often it ran into something.
    road: Vec<Vec2>,
    along: usize,
    trip: Option<Vec3>,
    backs: f32,
    slow: f32,
    crashes: u32,
    pub drove: f32,
    /// Seconds it was where it wanted to be, and nothing came of it.
    idles: f32,
    rung: Option<u32>,
    tops: HashMap<[i32; 2], u32>,
}

/// Which way to press, for going some way over the ground while looking another.
fn pressed(way: Vec2, yaw: f32) -> Vec2 {
    let ahead = flat(yaw);
    Vec2::new(way.dot(Vec2::new(-ahead.y, ahead.x)), way.dot(ahead))
}

fn round(a: f32) -> f32 { (a + PI).rem_euclid(TAU) - PI }

/// Yaw and pitch for looking from one place at another.
fn eyes_on(from: Vec3, to: Vec3) -> Vec2 {
    let d = to - from;
    Vec2::new(toward(xz(d)), (d.y / d.length().max(0.01)).clamp(-1.0, 1.0).asin())
}

impl Player {
    pub fn new(plan: Plan, seed: u64) -> Self {
        Self { plan, round: (0, 0.0, 0.0), spared: HashMap::new(), story: Vec::new(), paid: Vec::new(), deaths: 0, rng: Rng::new(seed ^ 0x9_1a7e), look: Vec2::ZERO, want: Vec2::ZERO, walk: Walk::default(), doing: None, since: 0.0, let_be: HashMap::new(), seen: HashMap::new(), page: None, boards: HashMap::new(), shopped: HashMap::new(), tapped: 9.0, ate: 9.0, threw: 9.0, at_whom: None, steps_to: Vec2::ZERO, side: 1.0, rests: 0.0, thinks: 0, foe_was: None, around: String::new(), blows: Vec::new(), clock: 0.0, ledger: Vec::new(), road: Vec::new(), along: 0, trip: None, backs: 0.0, slow: 0.0, crashes: 0, drove: 0.0, idles: 0.0, rung: None, tops: HashMap::new() }
    }

    /// Asked for with `COLDSTART_BOT=story`.
    pub fn called() -> Option<Self> {
        (std::env::var("COLDSTART_BOT").ok()? == "story").then(|| Self::new(Plan::Story, 1))
    }

    fn says(&mut self, words: impl Into<String>) { self.story.push((self.clock, words.into())) }

    /// What happened since: everything a player is told.
    pub fn hears(&mut self, news: &[News]) {
        for n in news {
            match n {
                News::Opens(p) => self.page = Some(*p),
                News::Moved => { self.walk = Walk::default(); self.doing = None }
                News::Hurt { through, .. } => { self.blows.push((self.clock, *through)); if self.blows.len() > 7 { self.blows.remove(0); } }
                News::Down => { let (now, driving) = (self.clock, self.trip.is_some() && !self.road.is_empty()); let blows: Vec<String> = self.blows.iter().map(|b| format!("{:.0} {:.1}s", b.1, now - b.0)).collect(); self.says(format!("FELL TO {} BLOWS {} DRIVING {driving}", self.around, blows.join(", "))) }
                News::Died => { self.deaths += 1; self.says("DIED") }
                News::Paid { tokens, words } => {
                    if let Some(e) = self.ledger.iter_mut().find(|e| e.paid.is_none() && e.name == *words) { e.paid = Some(self.clock) } self.paid.push(words.clone()); self.says(format!("PAID {tokens} FOR {words}")) }
                News::Tale { title, .. } => self.says(format!("TALE: {title}")),
                News::Kindled { step, left, .. } => self.says(format!("THE FIRE IS AT {step}, {left} TO GO")),
                News::Died2 { kind, mine: true, .. } if kind.facts().great => self.says(format!("FELLED {}", kind.facts().name)),
                News::Level(l) => self.says(format!("LEVEL {l}")),
                News::Dawn(d) => self.says(format!("DAY {d}")),
                _ => {}
            }
        }
    }

    /// Whoever turns the view otherwise says so: a page, a car, a new morning.
    pub fn looks(&mut self, look: Vec2) { self.look = look }

    /// What it is about, in a word or two, for whoever watches.
    pub fn now(&self) -> String { format!("{:?} {:.0}s AGAINST {:?}", self.doing, self.since, self.foe_was) }

    /// What it presses this step.
    pub fn plays(&mut self, g: &mut Game) -> Input {
        self.clock = g.clock;
        let dt = 1.0 / STEPS as f32;
        for t in [&mut self.tapped, &mut self.ate, &mut self.threw, &mut self.since] { *t += dt }
        self.thinks = self.thinks.wrapping_add(1);
        let mut i = Input::default();
        // The kick of a gun goes on in the view, as the program does it.
        self.look += Vec2::new(-g.hero.kick.x, g.hero.kick.y);
        if g.hero.down.is_none() && !g.hero.resting { self.lives(g, &mut i) }
        if g.hero.resting { self.sleeps(g, &mut i) }
        let d = Vec2::new(round(self.want.x - self.look.x), self.want.y - self.look.y);
        self.look += (d * TURNS_SHARE).clamp(Vec2::splat(-TURNS_MOST), Vec2::splat(TURNS_MOST));
        self.look.y = self.look.y.clamp(-1.42, 1.42);
        (i.yaw, i.pitch) = (self.look.x, self.look.y);
        i
    }

    fn sleeps(&mut self, g: &Game, i: &mut Input) {
        self.rests += 1.0 / STEPS as f32;
        // Up again when something comes, or nothing does.
        let near = g.foes.iter().any(|f| f.alive() && f.wild() && f.hunts() && f.at.distance(g.hero.at) < 13.0);
        if near || self.rests > 90.0 { i.jump = true; self.rests = 0.0 }
    }

    fn lives(&mut self, g: &mut Game, i: &mut Input) {
        self.rests = 0.0;
        // Something for a steady hand.
        if let Some(t) = &g.task {
            if (t.needle - t.spot).abs() < t.room * 0.36 && t.since > 0.12 { i.tap = true }
            if self.foe(g).is_some_and(|f| f.0.at.distance(g.hero.at) < 6.0) { i.dodge = true }
            return;
        }
        if g.hero.seat.is_some() { self.drives(g, i); return }
        if self.thinks.is_multiple_of(15) {
            let mut all: Vec<(crate::data::foes::Kind, u8, i32)> = g.foes.iter().filter(|f| f.alive() && f.hunts() && f.at.distance(g.hero.at) < 30.0).map(|f| (f.kind, f.level, f.at.distance(g.hero.at) as i32)).collect();
            all.sort_by_key(|k| k.2);
            self.around = format!("{all:?}, {} PATCHES, {:?}", g.hero.life.bag.has(Stuff::Patch), g.phase());
        }
        self.body(g);
        if let Some(p) = self.page.take() { self.reads(g, p) }
        if self.fights(g, i) { return }
        if self.thinks.is_multiple_of(30) { self.pack(g) }
        if self.thinks.is_multiple_of(20) {
            for q in &g.quests { if !self.ledger.iter().any(|e| e.id == q.id) { self.ledger.push(Entry { id: q.id, what: q.what, name: q.name.clone(), chapter: q.chapter, level: level_at(xz(q.at)), taken: self.clock, paid: None }) } }
        }
        self.does(g, i);
        // Rounds in while there is time.
        let (loaded, most) = (g.hero.loaded(), g.hero.gun().map_or(0, |(g, _)| g.stats.mag));
        if loaded < most * 7 / 10 && g.hero.arms.reload.is_none() && g.hero.gun().is_some_and(|(k, _)| g.hero.life.bag.has(k.ammo) > 0) && self.thinks.is_multiple_of(20) { i.reload = true }
    }

    // ---- Its own skin ----

    /// Eats, drinks, and sees to its wounds: on the page of the pack, which can be opened anywhere.
    fn body(&mut self, g: &mut Game) {
        if self.ate < 1.6 || !self.thinks.is_multiple_of(6) { return }
        let h = &g.hero;
        let share = h.life.health / h.most();
        let has = |s: Stuff| h.life.bag.has(s) > 0;
        let bare = share < MENDS_BELOW && h.mending < 5.0;
        let what = if share < 0.35 && has(Stuff::Surge) { Stuff::Surge }
            else if bare && has(Stuff::Patch) { Stuff::Patch }
            else if share < 0.45 && has(Stuff::Surge) { Stuff::Surge }
            else if h.life.warmth < COLD_BELOW + 15.0 && let Some(s) = [Stuff::Cocoa, Stuff::Stew].into_iter().find(|s| has(*s)) { s }
            else if (h.life.charge < EATS_BELOW || bare && h.life.charge < 90.0) && let Some(s) = [Stuff::Stew, Stuff::Skewer, Stuff::Bread, Stuff::Tin, Stuff::Shroom, Stuff::Syrup, Stuff::Cocoa].into_iter().find(|s| has(*s)) { s }
            else if h.life.charge < 30.0 && has(Stuff::Battery) { Stuff::Battery }
            else { return };
        g.swallow(what);
        self.ate = 0.0;
    }

    /// Goes through the pack: what is better is put on, what is heavy taken apart, what can be learned learned.
    fn pack(&mut self, g: &mut Game) {
        if g.hero.life.points > 0 {
            const LIKES: [Perk; 14] = [Perk::SteadyHands, Perk::SecondWind, Perk::Reaper, Perk::Executioner, Perk::LongStride, Perk::GlassJaw, Perk::HotBarrel, Perk::Pockets, Perk::Magpie, Perk::Insulated, Perk::Counterweight, Perk::Slowburn, Perk::LightFeet, Perk::Tinkerer];
            if let Some(p) = LIKES.into_iter().chain(Perk::ALL).find(|p| !g.hero.life.perks.contains(p) && p.is_open(&g.hero.life.perks)) { g.choose_perk(p); }
        }
        // As a player compares them, by the numbers on the page.
        let rounds = |g: &Game, i: &Item| if let Item::Gun { seed, .. } = i { let k = seed.build(); (f32::from(g.hero.life.bag.has(k.ammo)) / f32::from(k.stats.mag.max(1))).min(4.0) } else { 4.0 };
        let good = |g: &Game, i: &Item| match i {
            Item::Gun { seed, .. } => { let k = seed.build(); if seed.kind == GunKind::Launcher { 1.0 } else { k.a_second() * (0.06 + rounds(g, i) * 0.25) * if k.stats.spread > 0.05 { 0.8 } else { 1.0 } } }
            Item::Blade { seed, .. } => { let b = seed.build(); b.harm * b.haste / (seed.kind.facts().wind_seconds + seed.kind.facts().rest_seconds) }
            Item::Plate { seed, .. } => seed.build().guard,
            Item::Core { seed } => 1.0 + seed.rare as u8 as f32,
            Item::Fit { .. } => 0.0,
        };
        let n = self.thinks as usize / 30;
        let many = g.hero.life.bag.items.len();
        if many > 0 {
            let n = n % many;
            let i = g.hero.life.bag.items[n];
            let slot = match i { Item::Gun { .. } => { let l = &g.hero.life.guns; if l[1].is_none() { Slot::Gun(1) } else if l[0].is_none() || l[0].as_ref().map(|k| good(g, k)) < l[1].as_ref().map(|k| good(g, k)) { Slot::Gun(0) } else { Slot::Gun(1) } } Item::Blade { .. } => Slot::Blade, Item::Plate { .. } => Slot::Plate, Item::Core { .. } => Slot::Core, Item::Fit { .. } => Slot::Bag(n) };
            if let Item::Fit { fit, .. } = i { if g.gun_for(fit).is_some_and(|s| !matches!(s, Slot::Bag(_))) { g.wear(n, 0); return } }
            else if g.worn(slot).is_none_or(|w| good(g, &i) > good(g, w) * 1.12) { g.wear(n, if let Slot::Gun(h) = slot { h } else { 0 }); return }
            if g.hero.life.bag.kilograms() > HEAVY { g.scrap(n); return }
        }
        let b = &g.hero.life.bag;
        // A patch kit, while there is what it takes, and no more cloth goes into them than a bed leaves over.
        if b.has(Stuff::Patch) < 6 && b.has(Stuff::Cloth) >= 6 && b.has(Stuff::Wire) >= 1 && g.cannot_make(0).is_none() && self.foe(g).is_none() { g.begin(crate::sim::deeds::Doing::Make(0)); return }
        // What weighs and is of no use on the road.
        if b.kilograms() > HEAVY && let Some((s, n)) = [(Stuff::Scrap, 24), (Stuff::Wood, 14), (Stuff::Fuel, 10), (Stuff::Rocket, 0), (Stuff::Grain, 6), (Stuff::Parts, 8), (Stuff::Chems, 10), (Stuff::Tin, 10), (Stuff::Flare, 6), (Stuff::Firebomb, 8), (Stuff::Pipebomb, 8), (Stuff::MusicBox, 2), (Stuff::Shroom, 14), (Stuff::Syrup, 8), (Stuff::Cloth, 30), (Stuff::Wire, 24), (Stuff::Battery, 6)].into_iter().find(|(s, n)| b.has(*s) > *n) { let more = b.has(s) - n; g.toss_heap(s, more) }
    }

    // ---- Those who come ----

    /// Who is minded first, how far off they are, and whether they can be seen.
    fn foe<'a>(&self, g: &'a Game) -> Option<(&'a Foe, f32, bool)> {
        let (at, eye, level) = (g.hero.at, g.hero.eye(), g.hero.life.level);
        let strong = g.hero.life.health > g.hero.most() * 0.7;
        g.foes.iter().filter(|f| f.alive() && f.wild() && f.kind.facts().health > 0.0 && f.kind != crate::data::foes::Kind::Dummy).filter_map(|f| {
            let far = f.at.distance(at);
            if far > MINDS || self.spared.get(&f.id).is_some_and(|t| *t > self.clock) { return None }
            let mine = f.quest.is_some_and(|q| g.quests.iter().any(|k| k.id == q));
            // Those who mind nobody are let be, unless they are worth it and it is safe.
            let minded = f.hunts() || mine && far < 32.0 || f.mood == Mood::Look && far < 14.0 || strong && f.level <= level + 1 && far < 22.0;
            if !minded { return None }
            let sees = g.places.sees(eye, f.middle()) || g.places.sees(eye, f.head().0);
            if !sees && far > 12.0 { return None }
            Some((f, far + if sees { 0.0 } else { 30.0 } - if matches!(f.mood, Mood::Wind | Mood::Act) { 4.0 } else { 0.0 }, sees))
        }).min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Fights, if there is somebody to fight. Says whether there was.
    fn fights(&mut self, g: &mut Game, i: &mut Input) -> bool {
        let still = |id: u32| g.foes.iter().any(|f| f.id == id && f.alive());
        if self.thinks.is_multiple_of(5) || self.at_whom.is_some_and(|w| !still(w.0)) { self.at_whom = self.foe(g).map(|(f, _, s)| (f.id, s)) }
        let Some((id, sees)) = self.at_whom else { self.foe_was = None; return false };
        let since = self.clock - *self.seen.entry(id).or_insert(self.clock);
        if !sees || (since as f32) < REACTS { return false }
        let h = &g.hero;
        let f = g.foes.iter().find(|f| f.id == id).expect("just found");
        if self.round.0 != id || f.health < self.round.1 { self.round = (id, f.health, self.clock) }
        // Two on two sides of a wall can stand there for ever.
        if self.clock - self.round.2 > NOTHING_COMES_OF_IT { self.spared.insert(id, self.clock + LETS_BE); self.at_whom = None; return false }
        let facts = f.kind.facts();
        let d = f.at - h.at;
        let far = xz(d).length();
        self.foe_was = Some((f.kind, f.level, f.health, far));
        let gap = far - facts.wide - WIDE;
        let to = xz(d).normalize_or(Vec2::Y);
        let share = h.life.health / h.most();

        // What is in hand: the better gun with rounds in it, and the blade for what is near and small.
        let rounds = |n: usize| h.built[n].as_ref().zip(h.life.guns[n].as_ref()).map_or(0, |(k, i)| if let Item::Gun { loaded, .. } = i { u32::from(*loaded) + u32::from(h.life.bag.has(k.ammo)) } else { 0 });
        let loaded = |n: usize| if let Some(Item::Gun { loaded, .. }) = &h.life.guns[n] { *loaded } else { 0 };
        let does = |n: usize| h.built[n].as_ref().map_or(0.0, |k| k.a_second() * if loaded(n) == 0 { 0.4 } else { 1.0 } * if k.seed.kind == GunKind::Launcher { 0.0 } else { 1.0 } * if k.stats.spread > 0.05 && far > 14.0 { 0.3 } else { 1.0 });
        let gun = (0..2).filter(|n| rounds(*n) > 0 && does(*n) > 0.0).max_by(|a, b| does(*a).total_cmp(&does(*b)));
        let has_gun = gun.is_some();
        let small = facts.poise < 8.0 && !facts.great;
        let blade = !has_gun || small && gap < if h.life.hand == Hand::Blade { 3.6 } else { 2.0 } && f.level <= h.life.level + 2;
        let slot = if blade { 2 } else { gun.unwrap_or(0) as u8 };
        let now = match h.life.hand { Hand::Gun(n) => n, Hand::Blade => 2 };
        if slot != now && self.thinks.is_multiple_of(12) { i.slot = Some(slot) }

        // Where it will be, as one gets the feel of.
        let head = f.head();
        let aim_at = if !blade && head.1 > 0.12 && far < 16.0 { head.0 } else { f.middle() };
        let shake = Vec2::new((self.clock as f32 * 1.9).sin() + (self.clock as f32 * 3.7).sin() * 0.5, (self.clock as f32 * 2.3).cos()) * SHAKES;
        self.want = eyes_on(h.eye(), aim_at) + shake;
        let off = Vec2::new(round(self.want.x - self.look.x) * self.want.y.cos(), self.want.y - self.look.y).length();
        let room = (if aim_at == head.0 { head.1 } else { facts.wide.min(facts.tall * 0.4) } / far.max(1.0)).atan().max(0.012);

        // Out of the way: of a blow that is about to come, and of what flies.
        let winds = matches!(f.mood, Mood::Wind) && f.attack().is_some_and(|a| f.t > a.wind - 0.16 && gap < a.from + 1.6);
        let blows = g.foes.iter().any(|o| o.alive() && o.wild() && o.id != id && o.mood == Mood::Wind && o.attack().is_some_and(|a| o.t > a.wind - 0.16 && xz(o.at - h.at).length() - o.kind.facts().wide < a.from + 0.8));
        let flies = g.shots.iter().any(|s| matches!(s.whose, Whose::Foe(_)) && { let d = h.at + Vec3::Y - s.at; let t = d.dot(s.vel) / s.vel.length_squared().max(1.0); (0.0..0.22).contains(&t) && (d - s.vel * t).length() < 1.1 });
        let dodge = (winds || blows || flies) && h.breath > 20.0;


        // Where to stand.
        let flees = share < RUNS_BELOW && h.mending < 5.0 && g.foes.iter().filter(|f| f.alive() && f.hunts() && f.at.distance(h.at) < 14.0).count() > 0 && !facts.great;
        let likes = if flees { 40.0 } else if blade { 1.2 } else if facts.great { 13.0 } else { 9.0 };
        if self.thinks.is_multiple_of(110) && self.rng.chance(0.5) { self.side = -self.side }
        let tangent = Vec2::new(-to.y, to.x) * self.side;
        let others: Vec<Vec2> = g.foes.iter().filter(|o| o.alive() && o.wild() && o.hunts() && o.id != id).map(|o| xz(h.at - o.at)).filter(|d| d.length() < 7.0).collect();
        let mut best = (f32::MIN, self.steps_to);
        for n in 0..if self.thinks.is_multiple_of(4) { 12 } else { 0 } {
            let a = n as f32 / 12.0 * TAU;
            let w = Vec2::new(a.cos(), a.sin());
            let (p, _) = g.places.walk(h.at, w * 1.6, WIDE, TALL, STEP);
            let got = xz(p - h.at).length() / 1.6;
            let falls = g.places.support(p + Vec3::Y * 0.3, WIDE, STEP) < h.at.y - 1.6;
            let after = xz(f.at - p).length() - facts.wide - WIDE;
            let mut worth = -(after - likes).abs() * if blade { 1.0 } else { 0.35 } + got * 2.0 + w.dot(tangent) * if blade { 0.15 } else { 0.9 } - if falls { 9.0 } else { 0.0 };
            for o in &others { worth += w.dot(o.normalize_or_zero()) * (7.0 - o.length()) * 0.25 }
            if worth > best.0 { best = (worth, w) }
        }
        let way = best.1;
        self.steps_to = way;
        if flees { self.want = Vec2::new(toward(way), 0.0); i.run = true; i.go = pressed(way, self.look.x); if dodge { i.dodge = true } return true }
        i.go = pressed(way, self.look.x);
        if blade && gap > 3.0 { i.run = true }
        if dodge { let away = if winds && !blade { (tangent - to * 0.4).normalize() } else { tangent }; i.go = pressed(away, self.look.x); i.dodge = true; return true }

        // Something thrown, at what is large or many.
        let crowd = g.foes.iter().filter(|o| o.alive() && o.hunts() && o.at.distance(f.at) < 4.5).count();
        if (facts.great || crowd > 2) && (7.0..19.0).contains(&far) && h.thrown_wait <= 0.0 && off < 0.2 && self.threw > 2.5 && let Some(s) = [Stuff::Pipebomb, Stuff::Firebomb].into_iter().find(|s| h.life.bag.has(*s) > 0) {
            g.hero.life.item = s;
            i.throw = true;
            self.threw = 0.0;
            return true;
        }
        let (f, h) = (g.foes.iter().find(|f| f.id == id).expect("still there"), &g.hero);

        // And the trigger.
        if blade {
            let reach = h.blade.seed.kind.facts().reach - 0.25;
            if h.life.hand == Hand::Blade {
                if gap < reach && off < 0.5 && h.breath > 12.0 { if self.thinks.is_multiple_of(9) { i.fire = true } if f.staggered() && self.thinks.is_multiple_of(23) { i.melee = true } }
                // Whatever cannot be reached is not fought with a blade.
                if gap < 0.6 { i.go *= 0.2 }
            }
        } else if h.gun().is_some() {
            i.aim = far > 5.0 && !dodge;
            if h.loaded() == 0 { i.reload = self.thinks.is_multiple_of(10); return true }
            let steady = off < room * 1.05 + g.spread() * 0.4;
            if steady { i.fire_held = true; if self.thinks.is_multiple_of(5) { i.fire = true } }
        }
        true
    }

    // ---- One thing after another ----

    fn is_let_be(&self, d: &Doing) -> bool { self.let_be.get(&d.key()).is_some_and(|t| self.clock < *t) }

    fn does(&mut self, g: &mut Game, i: &mut Input) {
        if self.thinks.is_multiple_of(30) || self.doing.is_none() {
            let next = match self.doing { Some(d) if self.goes_on(g, &d) => Some(d), _ => self.decides(g) };
            if next.map(|n| n.key()) != self.doing.map(|n| n.key()) { self.since = 0.0; self.walk = Walk::default() }
            self.doing = next;
            // By car, when it is far and there is one that goes.
            if let Some(Doing::Errand(_, to, _) | Doing::Go(to, ..)) = next && xz(to - g.hero.at).length() > DRIVES_FROM && let Some(d) = self.car(g) { self.trip = Some(to); self.doing = Some(d) }
        }
        let Some(d) = self.doing else { return };
        // It does not go on for ever about anything.
        let far = matches!(d, Doing::Errand(..) | Doing::Go(..)) && !matches!(d, Doing::Go(_, _, LIES));
        if self.since > if matches!(d, Doing::Go(_, _, LIES)) { PATIENCE_LYING } else { PATIENCE } && !far || self.walk.no_nearer > PATIENCE * if far { 3.0 } else { 1.0 } {
            if far { self.says(format!("GAVE UP ON {d:?}, FROM {:.0?}", g.hero.at)) }
            self.let_be.insert(d.key(), self.clock + f64::from(LET_BE));
            self.doing = None;
            return;
        }
        match d {
            Doing::Errand(_, at, near) | Doing::Go(at, near, _) => if self.walks(g, at, near, i) {
                if matches!(d, Doing::Go(_, _, ROOF)) { self.tops.insert(chunk_of(at).to_array(), g.day()); }
                // There, and nothing comes of it.
                self.idles += 1.0 / STEPS as f32;
                if self.idles > if matches!(d, Doing::Go(_, _, LIES)) { 4.0 } else { PATIENCE } {
                    let near: Vec<String> = g.foes.iter().filter(|f| f.alive() && f.at.distance(g.hero.at) < 6.0).map(|f| format!("{:?} {:?} AT {:.2} IN {:?} QUEST {:?}", f.kind, f.mood, f.at, g.places.blocked(f.at + Vec3::Y * 0.05, f.kind.facts().wide * 0.8, f.kind.facts().tall * 0.8), f.quest)).collect();
                    self.says(format!("NOTHING HAPPENS AT {:.2} {d:?}: {near:?}", g.hero.at));
                    self.let_be.insert(d.key(), self.clock + f64::from(LET_BE));
                    (self.idles, self.doing) = (0.0, None);
                }
            } else { self.idles = (self.idles - 0.25 / STEPS as f32).max(0.0) },
            Doing::Take(id, at) => self.uses(g, at, |t| matches!(t, Thing::Drop(n) if *n == id), i),
            Doing::Open(c, n, at) => self.uses(g, at, |t| matches!(t, Thing::Hold(a, b) if (*a, *b) == (c, n)), i),
            Doing::Talk(c, n, at) => self.uses(g, at + Vec3::Y * 1.3, |t| matches!(t, Thing::Person(a, b) if (*a, *b) == (c, n)), i),
            Doing::Board(at) => self.uses(g, at, |t| matches!(t, Thing::Station(Station::Quests | Station::Radio, _) | Thing::Person(..)), i),
            Doing::Bed(at) => self.uses(g, at, |t| matches!(t, Thing::Station(Station::Bed, _)) || matches!(t, Thing::Placed(..)), i),
            Doing::Bell(at) => { self.uses(g, at, |t| matches!(t, Thing::Station(Station::Bell, _)), i); if i.tap { self.rung = Some(g.day()) } }
            Doing::Car(id, at) => self.uses(g, at, |t| matches!(t, Thing::Car(n, 0) if *n == id), i),
            Doing::Answer(id, at) => self.uses(g, at + Vec3::Y, |t| matches!(t, Thing::Event(n) if *n == id), i),
            Doing::Camp => self.camps(g, i),
        }
    }

    /// Goes to a thing, looks at it, and presses the button when it says so.
    fn uses(&mut self, g: &mut Game, at: Vec3, is: impl Fn(&Thing) -> bool, i: &mut Input) {
        let d = at - g.hero.at;
        if xz(d).length() > 1.7 || (d.y - 0.8).abs() > 1.9 { if !self.walks(g, at, 1.5, i) || xz(d).length() > 2.6 { return } }
        self.want = eyes_on(g.hero.eye(), at);
        match g.prompt() {
            Some(p) if is(&p.what) => if self.tapped > 0.6 {
                self.tapped = 0.0;
                i.tap = true;
            },
            _ => { let to = xz(d).normalize_or_zero(); if xz(d).length() > 0.9 { i.go = pressed(to, self.look.x) * 0.5 } }
        }
    }

    /// A cot where it stands, and into it.
    fn camps(&mut self, g: &mut Game, i: &mut Input) {
        use crate::data::recipes::Works;
        let mine = g.places.changed.values().flat_map(|k| &k.placed).filter(|p| p.what == Works::Cot).map(|p| p.at).find(|p| p.distance(g.hero.at) < 9.0);
        if let Some(at) = mine { self.uses(g, at + Vec3::Y * 0.25, |t| matches!(t, Thing::Placed(..)), i); return }
        if !g.affords(&Works::Cot.facts().takes) { return }
        // Turns round until there is room for it.
        self.want = Vec2::new(self.look.x + 0.05, -0.35);
        if self.thinks.is_multiple_of(20) && g.would_stand(Works::Cot, 0).1 && g.put_up(Works::Cot, 0) { self.says("PUT UP A COT") }
    }

    /// What was begun is ended, as long as it is there.
    fn goes_on(&self, g: &Game, d: &Doing) -> bool {
        let at = g.hero.at;
        !self.is_let_be(d) && match d {
            Doing::Car(id, to) => g.cars.iter().any(|c| c.id == *id && c.runs() && c.at.distance(*to) < CAR_LONG),
            Doing::Answer(id, _) => g.events.iter().any(|e| e.id == *id && e.waits()),
            Doing::Take(id, _) => g.drops.iter().any(|k| k.id == *id && k.age < 1.0e6),
            Doing::Go(to, _, LIES) => g.drops.iter().any(|k| k.at.distance(*to) < 0.3 && k.age < 1.0e6) && to.distance(at) < 24.0,
            Doing::Open(c, n, to) => g.can_open(*c, *n) && to.distance(at) < 30.0 && g.hour() < BED_TIME,
            _ => false,
        }
    }

    /// One that goes, near enough to be worth the steps.
    fn car(&self, g: &Game) -> Option<Doing> {
        g.cars.iter().filter(|c| c.runs() && c.seats[0].is_none() && c.at.distance(g.hero.at) < CAR_NEAR && c.vel.length() < 0.5).map(|c| {
            let (f, s) = (c.kind.facts(), c.kind.facts().seats[0]);
            // Its own door is the one seat it gives.
            let door = c.part(crate::sim::contact::CarPart::Door(0)).map_or_else(|| c.out(Vec3::new((f.half.x + 0.1).copysign(if s.x == 0.0 { 1.0 } else { s.x }), s.y + 0.3, s.z)), |d| d.at);
            Doing::Car(c.id, door)
        }).filter(|d| !self.is_let_be(d)).min_by(|a, b| spot(a).distance(g.hero.at).total_cmp(&spot(b).distance(g.hero.at)))
    }

    /// At the wheel: along the way the map shows, back when something is in it, and out near the place.
    fn drives(&mut self, g: &mut Game, i: &mut Input) {
        let dt = 1.0 / STEPS as f32;
        let Some(c) = g.my_car() else { return };
        self.want = Vec2::new(c.yaw, -0.05);
        self.look.x = self.want.x;
        let at = Vec2::new(c.at.x, c.at.z);
        self.drove += c.vel.length() * dt;
        let to = self.trip.map(xz);
        if self.road.is_empty() && let Some(to) = to { self.road = crate::sim::world::way(&g.places.world, at, to); (self.along, self.crashes, self.slow, self.backs) = (0, 0, 0.0, 0.0); self.says(format!("DRIVES A {}", c.kind.facts().name)) }
        let over = to.is_none_or(|t| t.distance(at) < GETS_OUT) || self.crashes > 7 || !c.runs() || self.along + 1 >= self.road.len();
        if over {
            i.brake = if c.vel.length() > 1.0 { 1.0 } else { 0.0 };
            if c.vel.length() < 1.5 && self.tapped > 0.6 {
                i.tap = true;
                self.tapped = 0.0;
                if self.crashes > 7 || !c.runs() || self.along + 1 >= self.road.len() { self.let_be.insert(Doing::Car(c.id, Vec3::ZERO).key(), self.clock + f64::from(LET_BE)); }
                self.road.clear();
                self.doing = None;
            }
            return;
        }
        while self.along + 1 < self.road.len() && self.road[self.along].distance(at) < 9.0 + c.vel.length() * 0.45 { self.along += 1 }
        let off = round(toward(self.road[self.along] - at) - c.yaw);
        let pace = c.vel.length();
        if self.backs > 0.0 {
            self.backs -= dt;
            i.brake = 1.0;
            i.go.x = (off * 2.0).clamp(-1.0, 1.0);
            return;
        }
        self.slow = if pace < 1.2 { self.slow + dt } else { 0.0 };
        if self.slow > 1.4 { (self.slow, self.backs) = (0.0, 1.5); self.crashes += 1 }
        i.go.x = (-off * 2.2).clamp(-1.0, 1.0);
        let likes = if off.abs() > 0.7 { 5.0 } else if off.abs() > 0.3 { 10.0 } else { 19.0 };
        // The train goes first.
        let ahead = flat(c.yaw);
        let train = crate::sim::world::train::near(c.at, g.clock).any(|(m, v)| { let d = xz(m - c.at); d.x * ahead.x > 0.0 && (WAITS_FOR_TRAIN.0..WAITS_FOR_TRAIN.1).contains(&d.x.abs()) && (-110.0..25.0).contains(&(d.y * if v < 0.0 { -1.0 } else { 1.0 })) && v.abs() > 0.5 });
        if train && ahead.x.abs() > 0.4 { i.brake = if pace > 0.6 { 1.0 } else { 0.0 }; self.slow = 0.0; return }
        if pace < likes { i.gas = 1.0 } else if pace > likes + 3.0 { i.brake = 0.7 }
    }

    fn decides(&mut self, g: &mut Game) -> Option<Doing> {
        let at = g.hero.at;
        let bag = &g.hero.life.bag;
        let free = |d: Doing, s: &Self| (!s.is_let_be(&d)).then_some(d);
        let tokens = bag.has(Stuff::Token);
        // Out of rounds, with the price of some: nothing else matters as much.
        let rounds: u32 = g.hero.built.iter().zip(&g.hero.life.guns).filter_map(|(k, i)| Some((k.as_ref()?, i.as_ref()?))).map(|(k, i)| u32::from(bag.has(k.ammo)) + if let Item::Gun { loaded, .. } = i { u32::from(*loaded) } else { 0 }).sum();
        let dry = rounds < 25 && tokens > 60;
        // Those that lie about, first: they do not wait for ever.
        let drop = g.drops.iter().filter(|d| d.age > 0.4 && d.age < 1.0e6 && d.at.distance(at) < if matches!(d.what, Loot::Heap(h) if h.what == Stuff::Ember) { 60.0 } else { 15.0 } && (d.at.y - at.y).abs() < 3.0)
            .filter(|d| match d.what { Loot::Item(_) => bag.kilograms() < HEAVY, Loot::Heap(h) => bag.kilograms() < HEAVY - 10.0 && d.at.y - at.y < 1.9 || matches!(h.what, Stuff::Ember | Stuff::Patch | Stuff::Surge | Stuff::Token) || h.what.facts().sort == crate::data::stuff::Sort::Ammo && bag.has(h.what) < 200 })
            .map(|d| if matches!(d.what, Loot::Item(_)) { Doing::Take(d.id, d.at) } else { Doing::Go(d.at, 1.4, LIES) })
            .filter(|d| !self.is_let_be(d)).min_by(|a, b| spot(a).distance(at).total_cmp(&spot(b).distance(at)));
        if drop.is_some() { return drop }
        // To bed.
        if g.hour() > BED_TIME && !uneasy(g) {
            let bed = g.places.made.values().flat_map(|k| k.stations.iter()).filter(|s| s.0 == Station::Bed && s.1.distance(at) < if Game::in_sanctuary(at) { 90.0 } else { 40.0 }).map(|s| Doing::Bed(s.1)).filter(|d| !self.is_let_be(d)).min_by(|a, b| spot(a).distance(at).total_cmp(&spot(b).distance(at)));
            if bed.is_some() && Game::in_sanctuary(at) { return bed }
            if g.affords(crate::data::recipes::Works::Cot.facts().takes) && let Some(d) = free(Doing::Camp, self) { return Some(d) }
            if bed.is_some() { return bed }
        }
        // The fire, with what belongs in it.
        let embers = bag.has(Stuff::Ember);
        let home = crate::sim::ember::HEARTH;
        if embers > 0 && (at.distance(home) < GOES_HOME * f32::from(embers) || g.chapter >= WALKED) && let Some(d) = free(Doing::Go(home, 3.6, "THE FIRE"), self) { return Some(d) }
        // In the ring until it is over, and once a day into it, when there is nothing else left to win a piece of the sun with.
        let day = g.day();
        if g.bout.is_some() { return Some(Doing::Go(crate::sim::pit::MIDDLE, 6.0, "THE RING")) }
        let hunts = g.chapter == WALKED;
        if hunts && self.rung != Some(day) && g.hour() < 400.0 && at.distance(crate::sim::pit::MIDDLE) < 800.0 {
            let bell = g.places.made.get(&crate::sim::pit::AT).and_then(|k| k.stations.iter().find(|s| s.0 == Station::Bell)).map(|s| s.1);
            let d = bell.map_or(Doing::Go(crate::sim::pit::MIDDLE, 20.0, "THE PIT"), Doing::Bell);
            if let Some(d) = free(d, self) { return Some(d) }
        }
        // Whoever calls out by the road is answered, by those who are well.
        if g.hero.life.health > g.hero.most() * 0.7 && embers == 0 && let Some(d) = g.events.iter().filter(|e| e.waits() && e.at.distance(at) < 38.0 && e.facts().asks.is_none_or(|h| bag.has(h.what) >= h.many) && level_at(xz(e.at)) <= g.hero.life.level + 1).map(|e| Doing::Answer(e.id, e.at)).find(|d| !self.is_let_be(d)) { return Some(d) }
        // Cupboards near by. The poorer one is the further one looks.
        let poor = bag.has(Stuff::Patch) < 3 || g.hero.life.bag.has(Stuff::Light) < 60 || bag.has(Stuff::Cloth) < 4 || bag.has(Stuff::Wood) < 3;
        let looks = if g.hour() > BED_TIME - 60.0 { 5.0 } else if poor { 19.0 } else { 5.0 };
        if bag.kilograms() < HEAVY {
            let here = chunk_of(at);
            let mut best: Option<(f32, Doing)> = None;
            for x in -1..=1 { for z in -1..=1 {
                let c = here + IVec2::new(x, z);
                let Some(k) = g.places.made.get(&c) else { continue };
                for (n, s) in k.holds.iter().enumerate() {
                    let far = s.at.distance(at) + (s.at.y - at.y).abs() * 3.0;
                    let d = Doing::Open(c, n as u16, s.at);
                    if far < looks && best.as_ref().is_none_or(|b| far < b.0) && g.can_open(c, n as u16) && !self.is_let_be(&d) { best = Some((far, d)) }
                }
            } }
            if let Some(b) = best { return Some(b.1) }
        }
        // People, where there are some: a board and a shop once a day.
        for k in g.places.made.values().filter(|k| (k.at.as_vec2() * 64.0 + 32.0).distance(xz(at)) < 110.0 && !k.people.is_empty()) {
            let key = k.at.to_array();
            if tokens > 45 && (self.shopped.get(&key) != Some(&day) || dry) && let Some((n, p)) = k.people.iter().enumerate().find(|(_, p)| p.job == Job::Trader) && let Some(d) = free(Doing::Talk(k.at, n as u16, p.at), self) { return Some(d) }
            if self.plan != Plan::Has && self.boards.get(&key) != Some(&day) && g.chapter < TOLD {
                let board = k.stations.iter().find(|s| s.0 == Station::Quests).map(|s| s.1).or_else(|| k.people.iter().find(|p| p.job == Job::Keeper).map(|p| p.at + Vec3::Y * 1.3));
                if let Some(b) = board && let Some(d) = free(Doing::Board(b), self) { return Some(d) }
            }
        }
        let people = g.known.iter().filter(|k| matches!(k.what, crate::sim::together::Place::Home | crate::sim::together::Place::Settlement)).map(|k| k.spot).min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)));
        if dry && let Some(b) = people && b.distance(at) > 40.0 && let Some(d) = free(Doing::Go(b, 20.0, "ROUNDS"), self) { return Some(d) }
        // What was promised: the nearest first, and the long story once one is up to it.
        let level = g.hero.life.level;
        let mut all: Vec<&Quest> = g.quests.iter().filter(|q| !matches!(q.what, Errand::Fetch(_) | Errand::Job(..)) && (self.plan == Plan::Story || q.chapter.is_none())).collect();
        all.sort_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)));
        let ready = |q: &Quest| level + DARES >= level_at(xz(q.at));
        let pick = all.iter().filter(|q| ready(q)).map(|q| self.errand(g, q)).find(|d| !self.is_let_be(d));
        if pick.is_some() { return pick }
        // Every tower has somebody at the top of it, and that one has a piece of the sun.
        if hunts {
            let top = g.known.iter().filter(|k| k.what == crate::sim::together::Place::Tower && self.tops.get(&k.at.to_array()).is_none_or(|d| *d + TOPS_AGAIN <= day) && level_at(xz(k.spot)) < level + DARES).map(|k| Doing::Go(k.spot, 2.0, ROOF)).filter(|d| !self.is_let_be(d)).min_by(|a, b| spot(a).distance(at).total_cmp(&spot(b).distance(at)));
            if top.is_some() { return top }
        }
        // Goods asked for that are there by now are brought home.
        if let Some(b) = people && b.distance(at) > 60.0 && let Some(d) = free(Doing::Go(b, 20.0, "PEOPLE"), self) { return Some(d) }
        // Nothing else to do: one is as ready as one will be.
        all.iter().map(|q| self.errand(g, q)).find(|d| !self.is_let_be(d))
    }

    fn errand(&self, g: &Game, q: &Quest) -> Doing {
        // What it is about is marked on the map, and so are those who belong to it.
        let to = if matches!(q.what, Errand::Slay(_) | Errand::Nest(_)) && q.at.distance(g.hero.at) < 60.0 { g.foes.iter().filter(|f| f.alive() && f.quest == Some(q.id)).map(|f| f.at).min_by(|a, b| a.distance(g.hero.at).total_cmp(&b.distance(g.hero.at))).unwrap_or(q.at) } else { q.at };
        Doing::Errand(q.id, to, match q.what { Errand::Deliver => 18.0, Errand::Slay(_) | Errand::Nest(_) | Errand::Hold(_) => 1.2, _ => 1.6 })
    }

    // ---- What is on the pages ----

    fn reads(&mut self, g: &mut Game, p: Page) {
        match p {
            Page::Quests(at) => {
                self.boards.insert(chunk_of(at).to_array(), g.day());
                let ready: Vec<u32> = g.quests.iter().filter_map(|q| if let Errand::Fetch(h) = q.what { (g.hero.life.bag.has(h.what) >= h.many).then_some(q.id) } else { None }).collect();
                for id in ready { g.bring_goods(id) }
                let sort = if let Plan::Errands(s) = self.plan { s } else { Sort::Any };
                let level = g.hero.life.level;
                for q in g.offers(at) {
                    let open = g.quests.iter().filter(|q| q.chapter.is_none()).count();
                    if open >= TAKES || g.quests.iter().any(|k| k.name == q.name) { break }
                    if sort.wants(&q.what) && (sort != Sort::Any || level + DARES >= level_at(xz(q.at))) { self.says(format!("TOOK {:?} {} AT {:.0}", q.what, q.name, q.at)); g.ask(Ask::Accept { quest: q }) }
                }
            }
            Page::Shop { chunk, person } => {
                self.shopped.insert(chunk.to_array(), g.day());
                self.shops(g, chunk, person);
            }
            _ => {}
        }
    }

    fn shops(&mut self, g: &mut Game, chunk: IVec2, person: u16) {
        // What it does not wear goes; then rounds, patches, and with what is left something better.
        while !g.hero.life.bag.items.is_empty() { g.sell(0); }
        for (s, keep) in [(Stuff::Scrap, 20), (Stuff::Wood, 12), (Stuff::Cloth, 14), (Stuff::Parts, 6), (Stuff::Fuel, 10), (Stuff::Chems, 6), (Stuff::Wire, 10), (Stuff::Cell, 0), (Stuff::Rocket, 0), (Stuff::Grain, 0), (Stuff::Syrup, 2)] {
            let used = g.hero.built.iter().flatten().any(|k| k.ammo == s);
            let has = g.hero.life.bag.has(s);
            if has > keep && !used { g.sell_heap(s, has - keep) }
        }
        let ammo: Vec<Stuff> = g.hero.built.iter().flatten().map(|k| k.ammo).collect();
        for _ in 0..24 {
            let tokens = u32::from(g.hero.life.bag.has(Stuff::Token));
            let stock = g.stock(chunk, person);
            let bag = &g.hero.life.bag;
            let wants = |l: &Loot| match l {
                Loot::Heap(h) if ammo.contains(&h.what) => bag.has(h.what) < 150,
                Loot::Heap(h) => match h.what { Stuff::Patch => bag.has(Stuff::Patch) < 5, Stuff::Tin | Stuff::Stew => bag.has(Stuff::Tin) + bag.has(Stuff::Stew) < 3, Stuff::Cloth => bag.has(Stuff::Cloth) < 4, Stuff::Wood => bag.has(Stuff::Wood) < 3, _ => false },
                Loot::Item(Item::Gun { seed, .. }) => { let k = seed.build(); seed.kind != GunKind::Launcher && k.stats.spread < 0.05 && k.a_second() > 1.35 * g.hero.built.iter().flatten().map(|b| b.a_second()).fold(0.0, f32::max) }
                Loot::Item(Item::Plate { seed, .. }) => seed.build().guard > 1.35 * g.hero.plate.as_ref().map_or(0.0, |p| p.guard),
                Loot::Item(_) => false,
            };
            let Some(n) = stock.iter().position(|(l, cost)| *cost <= tokens && wants(l)) else { break };
            if let Loot::Item(i) = &stock[n].0 { self.says(format!("BOUGHT {}", i.name())) }
            g.buy(chunk, person, n);
        }
    }

    // ---- On foot ----

    /// Walks there. Says whether it is there.
    fn walks(&mut self, g: &mut Game, to: Vec3, near: f32, i: &mut Input) -> bool {
        let dt = 1.0 / STEPS as f32;
        let at = g.hero.at;
        let far = xz(to - at).length();
        let up = (to.y - at.y).abs();
        if far < near && up < 2.6 { self.walk.no_nearer = 0.0; return true }
        let w = &mut self.walk;
        if w.to.distance(to) > 2.5 { *w = Walk { to, nearest: f32::MAX, was: at, ..Walk::default() } }
        w.age += dt;
        let score = far + up * 2.0;
        if score < w.nearest - 1.0 { (w.nearest, w.no_nearer) = (score, 0.0) } else { w.no_nearer += dt }
        if at.distance(w.was) > 0.5 { (w.was, w.stuck) = (at, 0.0) } else { w.stuck += dt }
        // On to the next one, or past those that can be left out.
        let there = |p: Vec3, r: f32| xz(p - at).length() < r && (p.y - at.y).abs() < 1.3;
        while w.next < w.way.points.len() && there(w.way.points[w.next], 0.42) { w.next += 1 }
        if self.thinks.is_multiple_of(8) {
            for k in (w.next + 1..(w.next + 7).min(w.way.points.len())).rev() {
                let p = w.way.points[k];
                if (p.y - at.y).abs() > 0.5 { continue }
                let by = xz(p - at);
                let (got, _) = g.places.walk(at, by, WIDE + 0.08, TALL, STEP);
                // Over a stairwell it is straight, too, and a long way down.
                let holds = (1..6).all(|n| { let q = at + (p - at) * (n as f32 / 6.0); (g.places.support(q + Vec3::Y * 0.3, WIDE, STEP) - q.y).abs() < 0.6 });
                if holds && xz(got - p).length() < 0.25 && (got.y - p.y).abs() < 0.6 { w.next = k; break }
            }
        }
        let over = w.next >= w.way.points.len();
        // Something shut at the end of it.
        if over && let Some(what) = w.way.through && w.age < 14.0 {
            match what {
                What::Gate(c, n) => {
                    let s = g.places.shut(c, n);
                    if s.shut() && let Some(k) = g.places.made.get(&c).map(|k| k.gates[usize::from(n)]) {
                        let eye = g.hero.eye();
                        let mid = eye.clamp(k.mid - k.half * 0.6, k.mid + k.half * 0.6);
                        self.want = eyes_on(eye, mid);
                        if matches!(g.prompt(), Some(p) if p.what == Thing::Gate(c, n)) { if self.tapped > 0.5 { self.tapped = 0.0; i.tap = true } } else if xz(mid - eye).length() > 0.7 { i.go = pressed(xz(mid - eye).normalize_or_zero(), self.look.x) * 0.6 }
                        return false;
                    }
                }
                _ => { self.want = Vec2::new(self.want.x, -0.2); i.slot = Some(2); if self.thinks.is_multiple_of(12) { i.fire = true } if w.age < 6.0 { return false } }
            }
            w.age = 99.0;
        }
        w.waits -= dt;
        if (over || w.age > 25.0 || w.stuck > 1.3) && w.waits > 0.0 { return false }
        if over || w.age > 25.0 || w.stuck > 1.3 {
            if w.stuck > 1.3 || over && w.age < 0.5 { w.wrong += 1; if w.wrong > 14 && far < LEG { w.no_nearer = f32::MAX } } else if w.wrong > 0 && w.no_nearer < 3.0 { w.wrong = 0 }
            let (via, looks) = if far > LEG + 6.0 {
                // The further it goes wrong, the further to the side it tries.
                let turn = [0.0, 0.5, -0.5, 1.1, -1.1, 1.8, -1.8, 2.6][w.wrong as usize % 8];
                let dir = Vec2::from_angle(turn).rotate(xz(to - at).normalize_or(Vec2::Y)) * LEG;
                let p = Vec2::new(at.x, at.z) + dir;
                // Upstairs, and wherever it went wrong before, the way out takes more thought.
                let looks = if at.y > g.places.ground(at.x, at.z) + 1.5 { ALL_LOOKS } else { LEG_LOOKS * (1 + w.wrong as usize % 4) };
                (Vec3::new(p.x, g.places.ground(p.x, p.y).max(-40.0), p.y), looks)
            } else { (Vec3::new(to.x, if up < 2.4 { at.y } else { to.y - 0.6 }, to.z), ALL_LOOKS) };
            {
                g.need_land(via);
                w.way = find_within(&g.places, at, via, WIDE, TALL, true, looks);
                (w.next, w.age, w.stuck, w.was, w.waits) = (0, 0.0, 0.0, at, 0.4);
                let ends = w.way.points.last().copied().unwrap_or(at);
                if far <= LEG + 6.0 && w.way.through.is_none() && (xz(ends - to).length() > 2.2 || (ends.y - to.y).abs() > 2.6) { w.hopeless += 1; if w.hopeless > 2 { w.no_nearer = f32::MAX } }
            }
            return false;
        }
        let p = w.way.points[w.next];
        let d = xz(p - at);
        let way = d.normalize_or_zero();
        self.want = Vec2::new(toward(way), ((p.y - at.y) * 0.25).clamp(-0.4, 0.4));
        i.go = pressed(way, self.look.x);
        // Round a corner on a stair nobody runs.
        let ahead = flat(self.look.x).dot(way);
        if ahead < 0.3 && d.length() < 1.6 { i.go *= 0.35 }
        i.run = ahead > 0.85 && (g.hero.breath > 45.0 || g.hero.run && g.hero.breath > 8.0) && w.next + 2 < w.way.points.len();
        // In at a window, or out of one: a jump, and small.
        let within = Vec2::new(at.x, at.z);
        let window = g.places.made.get(&chunk_of(at)).is_some_and(|k| k.gates.iter().any(|k| !k.door && (k.mid.y - at.y - 1.3).abs() < 1.5 && {
            let mid = Vec2::new(k.mid.x, k.mid.z);
            let across = if k.half.x < k.half.z { Vec2::X } else { Vec2::Y };
            let (a, b) = ((within - mid).dot(across), (xz(p) - mid).dot(across));
            mid.distance(within) < 1.7 && (a * b < 0.0 || a.abs() < 0.5)
        }));
        if window {
            // Small only once off the ground: whoever creeps has no swing to get in with.
            i.crouch = !g.hero.on_ground || at.y > g.places.ground(at.x, at.z) + 0.45 && g.places.blocked(at + Vec3::Y * 0.05, WIDE, TALL).is_some() || g.hero.crouch && w.stuck < 0.3;
            i.run = false;
            i.go = pressed(way, self.look.x);
            if g.hero.on_ground && w.stuck > 0.1 && self.thinks.is_multiple_of(10) { i.jump = true }
            return false;
        }
        if w.stuck > 0.45 && self.thinks.is_multiple_of(25) || p.y - at.y > STEP + 0.05 && d.length() < 1.1 && self.thinks.is_multiple_of(25) { i.jump = true }
        false
    }
}

fn spot(d: &Doing) -> Vec3 {
    match d { Doing::Errand(_, a, _) | Doing::Go(a, ..) | Doing::Take(_, a) | Doing::Open(_, _, a) | Doing::Talk(_, _, a) | Doing::Board(a) | Doing::Bed(a) | Doing::Bell(a) | Doing::Car(_, a) | Doing::Answer(_, a) => *a, Doing::Camp => Vec3::ZERO }
}

/// Whether anybody who hunts is too near for lying down.
fn uneasy(g: &Game) -> bool {
    g.foes.iter().any(|f| f.alive() && f.wild() && f.hunts() && f.at.distance(g.hero.at) < 17.0)
}
