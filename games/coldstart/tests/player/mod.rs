//! Somebody who plays by the rules, for the tests: they see through the hero's eyes, turn no faster than
//! a hand does, and do everything with the buttons, step by step. Nothing is set for them once they are out there.
#![allow(dead_code)]

use coldstart::{
    data::{cues::Cue, foes::{How, Kind}, stuff::{Rare, Stuff, heap}},
    sim::{
        Game, Input,
        bag::Item,
        body::{Do, Hand, Life, TALL, WALK, toward, xz},
        chunk::Chunk,
        deeds::{Prompt, Thing},
        foe::Mood,
        game::{News, Page, STEP, WorldSave},
        loot::{self, Loot},
        path,
        places::What,
        world::{Land, level_at},
    },
};
use glam::{IVec2, Vec2, Vec3};
use oz_core::{arsenal::Action, rng::Rng};
use std::{cell::RefCell, collections::{BTreeSet, HashMap}, f32::consts::{PI, TAU}, sync::Arc};

/// Radians a second somebody turns at the most.
const TURNS: f32 = 8.0;
/// Metres at which it shoots, and those it would rather keep between it and the others.
const SHOOTS: f32 = 34.0;
const ROOM: f32 = 8.0;
/// Share of its health under which it patches itself up.
const HURTS: f32 = 0.55;
/// Seconds between two looks for a way.
const LOOKS: f32 = 0.7;
/// Seconds it shoots at one of them.
const PATIENCE: f32 = 40.0;
/// How wide it takes itself for when it looks for one: corners are walked round, not along.
const BERTH: f32 = 0.38;
/// How many places it looks at when it stops to think.
const CAR_WIDE: f32 = 2.4;
const FAR_LOOKS: usize = 9000;

/// Everything it saw, heard and got.
#[derive(Default, Debug)]
pub struct Log {
    pub said: Vec<String>,
    /// The same, and where it came from.
    pub voices: Vec<(Vec3, String)>,
    pub toasts: Vec<String>,
    pub cues: Vec<Cue>,
    pub got: Vec<Loot>,
    pub paid: Vec<(u16, String)>,
    pub pages: Vec<u16>,
    pub prompts: BTreeSet<String>,
    pub opened: Vec<Page>,
    pub felled: Vec<Kind>,
    pub hurt: f32,
    pub blasts: u32,
    pub downs: u32,
    pub died: u32,
    pub trouble: Vec<String>,
    pub sirens: u32,
    pub curfews: u32,
    pub dawns: u32,
    pub goals: u32,
    pub targets: u32,
}

pub struct Player {
    pub g: Game,
    pub log: Log,
    pub rng: Rng,
    yaw: f32,
    pitch: f32,
    way: Vec<Vec3>,
    through: Option<What>,
    way_to: Vec3,
    way_age: f32,
    stuck: f32,
    best: f32,
    since_best: f32,
    side: f32,
    last: Vec3,
    n: u64,
    /// It does not stop to fight: somebody is waiting.
    pub hurries: bool,
    /// It leaves everybody alone.
    pub peaceful: bool,
    watched: bool,
    /// Seconds spent on each of them: whoever cannot be hit from here is left alone in the end.
    spent: HashMap<u32, f32>,
    went: Vec2,
}

thread_local! {
    /// Land made once is made for every game in the same world.
    static LAND: RefCell<HashMap<u64, HashMap<IVec2, Arc<Chunk>>>> = RefCell::default();
}

/// Somebody who has come as far as this on their own: things of their level, and enough in the bag for a day.
pub fn traveller(level: u8, luck: u64) -> Life {
    let mut l = Life::new("ROWAN");
    let mut rng = Rng::new(luck);
    l.level = level.max(1);
    let gun = |rng: &mut Rng| loop {
        let i = loot::thing(rng, level.max(1), 1.0, Rare::Good, Some(0));
        // Nothing that blows up in one's own face, and nothing for one shot a minute.
        if let Item::Gun { seed, .. } = i { let g = seed.build(); if g.stats.splash == 0.0 && g.stats.mag >= 5 && !matches!(g.def.mode, oz_core::arsenal::FireMode::Projectile { .. }) { break i } }
    };
    l.guns = [Some(gun(&mut rng)), Some(gun(&mut rng))];
    l.blade = loot::thing(&mut rng, level.max(1), 1.0, Rare::Good, Some(1));
    l.plate = Some(loot::thing(&mut rng, level.max(1), 1.0, Rare::Good, Some(2)));
    for (s, n) in [(Stuff::Light, 180), (Stuff::Heavy, 120), (Stuff::Shell, 60), (Stuff::Cell, 90), (Stuff::Patch, 8), (Stuff::Tin, 3), (Stuff::Parts, 3), (Stuff::Fuel, 4), (Stuff::Cloth, 5), (Stuff::Wire, 4), (Stuff::Token, 120)] { l.bag.put(heap(s, n)); }
    l.hand = Hand::Gun(0);
    l.health = 100.0 + 7.0 * f32::from(l.level - 1);
    l
}

/// The nearest place in this land to stand on, on a road or off it, a little way out of home.
pub fn in_land(seed: u64, land: Land, road: bool) -> Vec3 {
    let mut p = Player::at(seed, 120.0, Vec3::new(160.0, 0.0, 300.0), 1);
    let mut all: Vec<IVec2> = (-60..=60).flat_map(|x| (-60..=60).map(move |z| IVec2::new(x, z))).filter(|c| c.length_squared() > 9 && p.g.places.world.land(*c) == land).collect();
    all.sort_by_key(|c| c.length_squared());
    for c in all {
        let k = p.g.places.chunk(c);
        if k.people.len() > 3 { continue }
        for i in 0..64 {
            let at = c.as_vec2() * 64.0 + Vec2::new(2.0 + 8.0 * (i % 8) as f32, 2.0 + 8.0 * (i / 8) as f32);
            let near = p.g.places.world.roads_near(at).into_iter().fold(f32::MAX, f32::min);
            if (near < 4.0) != road { continue }
            let at = Vec3::new(at.x, p.g.places.ground(at.x, at.y), at.y);
            if k.home(at + Vec3::Y).is_none() && p.g.places.blocked(at + Vec3::Y * 0.4, 0.8, 1.6).is_none() && !Game::in_sanctuary(at) { return at }
        }
    }
    panic!("no {land:?} anywhere near")
}

impl Player {
    /// Somebody out there at an hour, ready for the place they are in.
    pub fn at(seed: u64, clock: f64, at: Vec3, luck: u64) -> Self {
        let life = traveller(level_at(xz(at)) + 1, luck);
        let mut g = Game::open(WorldSave { seed, clock, first_fell: true, ..WorldSave::default() }, life);
        LAND.with_borrow(|l| if let Some(k) = l.get(&seed) { for (c, k) in k { g.places.made.entry(*c).or_insert_with(|| k.clone()); } });
        g.rng = Rng::new(luck ^ 0xbeef);
        // The long road is walked by another test.
        g.quests.clear();
        g.chapter = 99;
        g.move_to(at);
        g.news.clear();
        let mut p = Self { g, log: Log::default(), rng: Rng::new(luck), yaw: 0.0, pitch: 0.0, way: Vec::new(), through: None, way_to: Vec3::MAX, way_age: 9.0, stuck: 0.0, best: f32::MAX, since_best: 0.0, side: 1.0, last: at, n: 0, hurries: false, peaceful: false, watched: std::env::var("WATCH").is_ok(), went: Vec2::ZERO, spent: HashMap::new() };
        p.last = p.g.hero.at;
        p.yaw = p.rng.range(0.0, TAU);
        p.g.hero.yaw = p.yaw;
        p
    }
    /// The land it walked over is there for the next one.
    pub fn leaves(self) -> Log {
        let seed = self.g.places.world.seed;
        LAND.with_borrow_mut(|l| l.entry(seed).or_default().extend(self.g.places.made));
        self.log
    }

    pub fn hero(&self) -> Vec3 { self.g.hero.at }
    pub fn far(&self, at: Vec3) -> f32 { xz(at - self.g.hero.at).length() }
    pub fn alive(&self) -> bool { self.g.hero.down.is_none() }

    /// One step of the rules, looking there as fast as a hand allows.
    pub fn step(&mut self, mut i: Input, look: Option<Vec3>) {
        if let Some(at) = look {
            let d = at - self.g.hero.eye();
            let most = TURNS * STEP;
            let off = (toward(Vec2::new(d.x, d.z)) - self.yaw + PI).rem_euclid(TAU) - PI;
            self.yaw += off.clamp(-most, most);
            let up = d.y.atan2(d.x.hypot(d.z)) - self.pitch;
            self.pitch = (self.pitch + up.clamp(-most, most)).clamp(-1.45, 1.45);
        }
        (i.yaw, i.pitch) = (self.yaw, self.pitch);
        self.n += 1;
        self.went = i.go;
        self.g.step(&i);
        self.yaw += self.g.hero.kick.x;
        self.pitch += self.g.hero.kick.y;
        self.notes();
    }

    fn notes(&mut self) {
        let mut moved = false;
        for n in std::mem::take(&mut self.g.news) {
            match n {
                News::Speech { at, words, .. } => { self.log.said.push(words.clone()); self.log.voices.push((at, words)) }
                News::Toast(t) => self.log.toasts.push(t),
                News::Cue(c) | News::CueAt(c, _) => self.log.cues.push(c),
                News::Got(l) => self.log.got.push(l),
                News::Paid { tokens, words } => self.log.paid.push((tokens, words)),
                News::Page(n) => self.log.pages.push(n),
                News::Opens(p) => self.log.opened.push(p),
                News::Died2 { kind, mine: true, .. } => self.log.felled.push(kind),
                News::Hurt { amount, .. } => self.log.hurt += amount,
                News::Blast { .. } => self.log.blasts += 1,
                News::Down => self.log.downs += 1,
                News::Died => self.log.died += 1,
                News::Siren => self.log.sirens += 1,
                News::Curfew => self.log.curfews += 1,
                News::Dawn(_) => self.log.dawns += 1,
                News::Goal { .. } => self.log.goals += 1,
                News::Target { friend: false, .. } => self.log.targets += 1,
                News::Moved => moved = true,
                _ => {}
            }
        }
        if self.watched && self.n.is_multiple_of(30) {
            let h = &self.g.hero;
            println!("{:>6.1} at {:.1} v {:.1} health {:.0} way {:.1?} through {:?} go {:.1} foes {:?} prompt {:?}", self.n as f32 * STEP, h.at, xz(h.vel).length(), h.life.health, self.way.first(), self.through, self.went, self.g.foes.iter().filter(|f| f.alive() && f.at.distance(h.at) < 45.0).map(|f| (f.kind, f.mood, f.at.as_ivec3(), f.side)).collect::<Vec<_>>(), self.g.prompt().map(|p| p.tap));
        }
        let h = &self.g.hero;
        assert!(h.at.is_finite() && h.life.health.is_finite());
        if moved || h.seat.is_some() || h.rides.is_some() { self.last = h.at; return }
        if h.at.distance(self.last) > 1.3 { self.log.trouble.push(format!("thrown from {:.1} to {:.1}", self.last, h.at)) }
        if h.at.y < self.g.places.ground(h.at.x, h.at.z) - 0.5 && !self.g.places.roofed(h.at) { self.log.trouble.push(format!("under the ground at {:.1}", h.at)) }
        self.last = h.at;
    }

    /// Stands there for a while, and defends itself.
    pub fn waits(&mut self, seconds: f32) {
        for _ in 0..(seconds / STEP) as u32 { let mut i = Input::default(); let look = self.minds_itself(&mut i); self.step(i, look) }
    }

    /// Whoever wants something of it, nearest first.
    pub fn threat(&self) -> Option<usize> {
        if self.peaceful { return None }
        let h = &self.g.hero;
        let eye = h.eye();
        let far = if self.hurries { 3.5 } else { SHOOTS };
        self.g.foes.iter().enumerate().filter(|(_, f)| f.alive() && (f.at.distance(h.at) < 5.0 || self.spent.get(&f.id).is_none_or(|s| *s < PATIENCE)) && f.wild() && !f.mind.calm && f.awake() && f.at.distance(h.at) < far && !(f.mind.flees && f.at.distance(h.at) > 20.0) && (f.at.distance(h.at) < 3.0 || self.g.places.sees(eye, f.middle()))).min_by(|a, b| a.1.at.distance(h.at).total_cmp(&b.1.at.distance(h.at))).map(|f| f.0)
    }

    /// Fights if it has to, patches itself up, loads. Where it wants to look, if it is busy with any of it.
    fn minds_itself(&mut self, i: &mut Input) -> Option<Vec3> {
        let h = &self.g.hero;
        if h.down.is_some() { return None }
        if h.life.health < h.most() * HURTS && h.mending <= 0.0 && h.thrown_wait <= 0.0 && h.life.bag.has(Stuff::Patch) > 0 {
            if h.life.item == Stuff::Patch { i.throw = true } else if self.n.is_multiple_of(8) { i.item = 1 }
        }
        let t = self.threat();
        if let Some(t) = t { return Some(self.fights(t, i)) }
        if let Hand::Gun(_) = h.life.hand && h.arms.reload.is_none() && let Some((g, _)) = h.gun() && h.loaded() < g.stats.mag * 2 / 3 && h.life.bag.has(g.ammo) > 0 { i.reload = true }
        None
    }

    fn rounds(&self, n: usize) -> bool {
        let l = &self.g.hero.life;
        match (&l.guns[n], &self.g.hero.built[n]) { (Some(Item::Gun { loaded, .. }), Some(g)) => *loaded > 0 || l.bag.has(g.ammo) > 0, _ => false }
    }

    pub fn fights(&mut self, t: usize, i: &mut Input) -> Vec3 {
        *self.spent.entry(self.g.foes[t].id).or_default() += STEP;
        let f = &self.g.foes[t];
        let h = &self.g.hero;
        let eye = h.eye();
        // Low ones are shot at where they are, tall ones in the middle.
        let aim = f.middle();
        let d = aim - eye;
        let far = xz(f.at - h.at).length();
        let want = [0, 1].into_iter().find(|n| self.rounds(*n)).map_or(2, |n| match h.life.hand { Hand::Gun(m) if self.rounds(usize::from(m)) => usize::from(m), _ => n });
        let now = match h.life.hand { Hand::Gun(n) => usize::from(n), Hand::Blade => 2 };
        if want != now { i.slot = Some(want as u8) }
        let off = h.dir().angle_between(d.normalize_or(h.dir()));
        let wide = (f.kind.facts().wide * 0.8 / d.length().max(0.5)).atan().max(0.012);
        let shy = f.mind.flees;
        if now == 2 {
            i.go.y = if far > 1.7 { 1.0 } else { 0.0 };
            i.run = far > 5.0;
            if far < 2.6 && off < 0.5 && self.n.is_multiple_of(9) { (i.fire, i.fire_held) = (true, true) }
        } else {
            i.aim = far > 6.0;
            // Not while somebody who waits for a word stands in the line: they would run.
            if off < wide && !self.bystander() { i.fire_held = true; i.fire = self.n.is_multiple_of(5) || h.gun().is_some_and(|g| g.0.def.action == Action::Auto) }
            if h.loaded() == 0 && h.arms.reload.is_none() { i.reload = true }
            if shy { i.go.y = 1.0; if far > 16.0 { i.aim = false; i.run = off > wide } } else if far < ROOM { i.go.y = -1.0 } else if far > SHOOTS * 0.8 { i.go.y = 1.0 }
            i.go.x = self.side * 0.7;
        }
        // Out of the way of what is about to land.
        if let (Mood::Wind, Some(a)) = (f.mood, f.attack()) && !matches!(a.how, How::Beam) && f.t > a.wind - 0.16 && f.t < a.wind && far < a.from + 2.5 && h.breath > 20.0 { i.dodge = true; i.go = Vec2::new(self.side, 0.0) }
        self.shoves(i);
        aim
    }

    /// Whether a shot fired now would pass somebody who only stands there.
    fn bystander(&self) -> bool {
        /// Metres to the side of them, with some to spare, for a shot leaves a moment after the button; and how high their middle is.
        const BESIDE: f32 = 1.6;
        const MIDDLE: f32 = 0.9;
        let (from, dir) = (self.g.hero.eye(), self.g.hero.dir());
        self.g.events.iter().filter(|e| e.waits()).any(|e| { let d = e.at + Vec3::Y * MIDDLE - from; let t = d.dot(dir); t > 0.0 && (d - dir * t).length() < BESIDE })
    }

    /// Whoever gets nowhere goes another way.
    fn shoves(&mut self, i: &mut Input) {
        if i.go.length() < 0.3 { self.stuck = 0.0; return }
        if xz(self.g.hero.vel).length() < 0.8 { self.stuck += STEP } else { self.stuck = (self.stuck - STEP * 2.0).max(0.0) }
        if self.stuck > 0.35 { self.side = -self.side; self.stuck = 0.0; i.jump = true }
    }

    /// One step of the way there. True once it is as near as that.
    pub fn goes(&mut self, to: Vec3, near: f32) -> bool {
        let mut i = Input::default();
        if self.far(to) < near && (to.y - self.hero().y).abs() < 3.0 { let look = self.minds_itself(&mut i); self.step(i, look); return true }
        if self.g.hero.down.is_some() { self.step(i, None); return false }
        if let Some(look) = self.minds_itself(&mut i) { self.way_age = 9.0; self.step(i, Some(look)); return false }
        let look = self.walks(to, &mut i);
        self.step(i, Some(look));
        false
    }

    /// What stands around there, for whoever reads the test: a letter a half metre, `#` walls, `~` what one steps on.
    pub fn map(&self, at: Vec3, wide: i32) {
        for z in -wide..=wide {
            let row: String = (-wide..=wide).map(|x| {
                let q = at + Vec3::new(x as f32, 0.0, z as f32) * 0.5;
                if x == 0 && z == 0 { '@' } else if xz(q - self.hero()).length() < 0.3 { 'P' }
                else if self.g.places.blocked(q + Vec3::Y * 0.5, 0.3, 1.2).is_some() { '#' }
                else { let up = self.g.places.support(q + Vec3::Y * 0.5, 0.2, 0.6) - at.y; if up > 0.3 { '^' } else if up < -0.4 { 'v' } else { '.' } }
            }).collect();
            println!("{row}");
        }
        for c in &self.g.cars { if c.at.distance(at) < 30.0 { println!("a {:?} at {:.1}, {:.1} from it, {} seats", c.kind, c.at, c.at.distance(at), c.seats.len()) } }
        println!("hero at {:.1}, prompt {:?}", self.hero(), self.g.prompt());
    }
    /// Whether there is a way there at all, through doors if need be: none that a wall ends.
    pub fn way_there(&self, to: Vec3) -> bool {
        let way = path::find_far(&self.g.places, self.hero(), to, 0.32, TALL, true, path::Looks { most: FAR_LOOKS, windows: false });
        way.through.is_some() || way.points.last().is_some_and(|p| p.distance(to) < 2.0)
    }

    fn walks(&mut self, to: Vec3, i: &mut Input) -> Vec3 {
        let at = self.hero();
        self.way_age += STEP;
        if self.way_age > LOOKS && self.g.hero.on_ground || self.way_to.distance(to) > 2.5 {
            let d = to - at;
            let far = xz(d).length();
            let part = if far > 22.0 { let p = at + d * (20.0 / far); Vec3::new(p.x, self.g.places.ground(p.x, p.z), p.z) } else { to };
            // Whoever does not get nearer thinks about it for a moment.
            if self.way_to.distance(to) > 2.5 { (self.best, self.since_best) = (f32::MAX, 0.0) }
            if far < self.best - 1.0 { (self.best, self.since_best) = (far, 0.0) } else { self.since_best += self.way_age }
            if self.since_best > 2.5 {
                let way = path::find_far(&self.g.places, at, to, BERTH, TALL, true, path::Looks { most: FAR_LOOKS, windows: false });
                (self.way, self.through, self.way_age, self.way_to, self.since_best) = (way.points, way.through, -8.0, to, 0.0);
            } else {
                let way = path::find_far(&self.g.places, at, part, BERTH, TALL, true, path::Looks { most: 420, windows: false });
                (self.way, self.through, self.way_age, self.way_to) = (way.points, way.through, 0.0, to);
            }
        }
        while self.way.first().is_some_and(|p| xz(*p - at).length() < 0.55) { self.way.remove(0); }
        // Straight to the furthest of them that can be walked to.
        let clear = |p: Vec3| (p.y - at.y).abs() < 0.6 && { let d = p - at; let n = (d.length() / 0.5).ceil().max(1.0) as i32; (1..=n).all(|k| { let q = at + d * (k as f32 / n as f32); self.g.places.blocked(q + Vec3::Y * 0.46, 0.34, 1.2).is_none() }) };
        let next = self.way.iter().take(7).rposition(|p| clear(*p)).map(|n| self.way[n]).or(self.way.first().copied());
        if next.is_none() && let Some(What::Gate(c, n)) = self.through {
            // A door: it is opened, as anybody would.
            if let Some(mid) = path::gate_at(&self.g.places, c, n) {
                if self.g.prompt().is_some_and(|p| p.what == Thing::Gate(c, n)) { if self.n.is_multiple_of(20) { i.tap = true; self.way_age = LOOKS - 0.1 } } else { i.go.y = 0.4 }
                return mid;
            }
        }
        let next = next.unwrap_or(to);
        let mut d = xz(next - at);
        // Round cars and what stands in the middle of a meeting, which no way knows of.
        let hard = self.g.cars.iter().map(|c| (c.at, CAR_WIDE, true)).chain(self.g.encounters.iter().filter_map(|e| e.hard().map(|(w, l)| (e.at, w.max(l) + 0.6, false)))).filter(|h| self.g.places.sees(at + Vec3::Y, h.0 + Vec3::Y) || xz(h.0 - at).length() < 3.0).collect::<Vec<_>>();
        for (stands, wide, always) in hard {
            let (o, u) = (xz(stands - at), d.normalize_or_zero());
            let (along, off) = (o.dot(u), o.perp_dot(u));
            // On the way, and nearer than where it is going.
            if o.length() < 5.0 && (always || xz(stands - to).length() > wide) && along > 0.0 && along < d.length() + 1.0 && off.abs() < wide { let out = Vec2::new(-o.y, o.x).normalize_or_zero() * if off.abs() < 0.3 { self.side } else { off.signum() }; d = out * 3.0 - o.normalize_or_zero() * (3.2 - o.length()).max(0.0) }
        }
        // The feet go there, wherever the eyes are on the way to.
        let (sin, cos) = self.yaw.sin_cos();
        let (ahead, right) = (Vec2::new(-sin, -cos), Vec2::new(cos, -sin));
        let u = d.normalize_or_zero();
        i.go = Vec2::new(u.dot(right), u.dot(ahead));
        let far = self.far(to);
        i.run = i.go.y > 0.7 && (far > 6.0 || self.hurries) && self.g.hero.breath > if self.g.hero.run { 4.0 } else { 40.0 };
        self.shoves(i);
        if self.stuck > 0.2 { i.go.x += self.side * 0.8; self.way_age += STEP * 3.0 }
        Vec3::new(at.x + d.x * 4.0, at.y + if far < 6.0 { 1.2 } else { 1.5 }, at.z + d.y * 4.0)
    }

    /// Goes somewhere. False when it takes longer than that.
    pub fn walk_to(&mut self, to: Vec3, near: f32, seconds: f32) -> bool {
        let mut left = (seconds / STEP) as u32;
        while left > 0 {
            if self.threat().is_none() || self.n.is_multiple_of(4) { left -= 1 }
            if self.goes(to, near) { return true }
            if self.log.died > 0 { return false }
        }
        false
    }

    /// Goes to a thing, looks at it until the words are there, and presses. Those words, or none in that time.
    pub fn presses(&mut self, thing: Thing, at: Vec3, seconds: f32) -> Option<Prompt> {
        let mut near = 1.9;
        let mut left = (seconds / STEP) as u32;
        let mut n = 0;
        while left > 0 {
            // Fighting does not count, up to a point.
            if self.threat().is_none() || self.n.is_multiple_of(4) { left -= 1 }
            n += 1;
            if self.log.died > 0 { return None }
            if self.g.hero.down.is_some() { self.step(Input::default(), None); continue }
            if self.far(at) > near { self.goes(at, near); continue }
            let mut i = Input::default();
            if let Some(look) = self.minds_itself(&mut i) { self.step(i, Some(look)); continue }
            let p = self.g.prompt().filter(|p| p.what == thing);
            if let Some(p) = p && n > 3 {
                self.log.prompts.insert(p.tap.clone());
                i.tap = true;
                self.step(i, Some(at));
                self.step(Input::default(), Some(at));
                return Some(p);
            }
            self.step(i, Some(at));
            if n % 90 == 89 { near = (near - 0.4).max(0.5) }
        }
        None
    }

    /// Goes after something that may move and presses once the words for it are there. Those words, or none
    /// when it is gone or it takes too long.
    pub fn catches(&mut self, seconds: f32, mut what: impl FnMut(&Game) -> Option<(Thing, Vec3)>) -> Option<Prompt> {
        /// Steps the words have to stand there: of several close together the right ones.
        const SURE: u32 = 5;
        let mut left = (seconds / STEP) as u32;
        let mut read = 0;
        while left > 0 {
            if self.threat().is_none() || self.n.is_multiple_of(4) { left -= 1 }
            if self.log.died > 0 { return None }
            let (thing, at) = what(&self.g)?;
            if self.g.hero.down.is_some() { self.step(Input::default(), None); continue }
            read = if self.g.prompt().is_some_and(|p| p.what == thing) { read + 1 } else { 0 };
            if read > SURE {
                let p = self.g.prompt();
                self.log.prompts.extend(p.iter().map(|p| p.tap.clone()));
                self.step(Input { tap: true, ..Input::default() }, Some(at));
                self.step(Input::default(), Some(at));
                return p;
            }
            if self.far(at) > 1.4 && (read == 0 || self.far(at) > 2.2) { self.goes(at, 1.3); } else { let mut i = Input::default(); let look = self.minds_itself(&mut i); self.step(i, look.or(Some(at))) }
        }
        None
    }

    /// The same with the second button, and waits until what it began is done.
    pub fn holds(&mut self, thing: Thing, at: Vec3, seconds: f32) -> Option<Prompt> {
        for _ in 0..(seconds / STEP) as u32 {
            if self.log.died > 0 { return None }
            if self.far(at) > 1.7 { self.goes(at, 1.6); continue }
            let p = self.g.prompt().filter(|p| p.what == thing);
            if p.is_some() { self.step(Input { other: true, ..Input::default() }, Some(at)); for _ in 0..600 { self.step(Input::default(), Some(at)); if self.g.work.is_none() { break } } return p }
            self.step(Input::default(), Some(at));
        }
        None
    }

    /// Picks up all that lies there, and says what it could not get.
    pub fn gathers(&mut self, at: Vec3, wide: f32, seconds: f32) -> Vec<String> {
        let mut end = self.n + ((seconds + self.far(at)) / STEP) as u64;
        // Whoever has to fight has not begun to look yet, but not for ever.
        let at_most = end + (90.0 / STEP) as u64;
        let (mut left_alone, mut tries): (Vec<u32>, Vec<u32>) = (Vec::new(), Vec::new());
        while self.n < end && self.log.died == 0 {
            if self.threat().is_some() || !self.alive() { let mut i = Input::default(); let look = self.minds_itself(&mut i); self.step(i, look); end = (end + 1).min(at_most); continue }
            let h = self.hero();
            let next = self.g.drops.iter().filter(|d| d.age < 1.0e6 && !matches!(d.what, Loot::Heap(h) if self.g.hero.life.bag.room(h.what) == 0) && xz(d.at - at).length() < wide && !left_alone.contains(&d.id)).min_by(|a, b| a.at.distance(h).total_cmp(&b.at.distance(h))).copied();
            let Some(d) = next else { if self.g.drops.iter().any(|d| d.age > 1.0e6) { self.step(Input::default(), None); continue } break };
            if d.age < 0.6 { self.step(Input::default(), Some(d.at)); continue }
            let ok = match d.what {
                Loot::Heap(_) => { let mut ok = false; for _ in 0..60 * 8 { if !self.g.drops.iter().any(|o| o.id == d.id && o.age < 1.0e6) { ok = true; break } let now = self.g.drops.iter().find(|o| o.id == d.id).map_or(d.at, |o| o.at); if self.goes(now, 0.3) && self.log.died > 0 { break } } ok }
                Loot::Item(_) => self.presses(Thing::Drop(d.id), d.at, 20.0).is_some() || !self.g.drops.iter().any(|o| o.id == d.id && o.age < 1.0e6),
            };
            // Somebody came between: again, unless there is no way there.
            if !ok && tries.iter().filter(|n| **n == d.id).count() < 3 && self.way_there(d.at) { tries.push(d.id) } else if !ok { left_alone.push(d.id) }
        }
        self.g.drops.iter().filter(|d| left_alone.contains(&d.id)).map(|d| format!("{} at {:.1}", coldstart::sim::together::words_for(&d.what), d.at)).collect()
    }

    /// Fights on until none of these stands, or it takes too long.
    pub fn puts_down(&mut self, ids: &[u32], seconds: f32) -> bool {
        for _ in 0..(seconds / STEP) as u32 {
            if self.log.died > 0 { return false }
            let Some(at) = self.g.foes.iter().filter(|f| ids.contains(&f.id) && f.alive()).map(|f| f.at).min_by(|a, b| self.far(*a).total_cmp(&self.far(*b))) else { return true };
            let mut i = Input::default();
            if !self.alive() { self.step(i, None); continue }
            // One that runs is run after, one that hides is looked for.
            let see = self.g.foes.iter().position(|f| ids.contains(&f.id) && f.alive() && self.far(f.at) < SHOOTS && self.g.places.sees(self.g.hero.eye(), f.middle()));
            if self.threat().is_none() && let Some(t) = see { let look = self.fights(t, &mut i); self.step(i, Some(look)) } else { self.goes(at, 2.0); }
        }
        false
    }

    /// Presses whenever the needle is where it should be, until the work is done or lost.
    pub fn works(&mut self, look: Vec3) {
        for _ in 0..60 * 40 {
            let Some(t) = &self.g.task else { return };
            let tap = t.since > 0.25 && (t.needle - t.spot).abs() < t.room * 0.3;
            self.step(Input { tap, ..Input::default() }, Some(look));
        }
    }

    /// Drives for a while, wherever the road goes.
    pub fn drives(&mut self, seconds: f32) -> f32 {
        let from = self.hero();
        let mut far: f32 = 0.0;
        for n in 0..(seconds / STEP) as u32 {
            let back = n % 240 > 180 && far < 4.0;
            self.step(Input { gas: if back { 0.0 } else { 0.8 }, brake: if back { 1.0 } else { 0.0 }, go: Vec2::new((n as f32 / 90.0).sin() * 0.4, 0.0), ..Input::default() }, None);
            far = far.max(self.far(from));
        }
        far
    }

    /// What it is doing can be read off it.
    pub fn stands(&self) -> bool { matches!(self.g.hero.now, Do::Stand) }
    pub fn pace(&self) -> f32 { WALK }
}
