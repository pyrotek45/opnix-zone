//! The bots. They see only what their team sees and say only what a player could say. They follow
//! a build order, then grow; they choose their army by what they have met, pull back from fights
//! they would lose, and on the higher levels use every unit's skill.

use crate::{
    data::{Kind, People, Skill, Study, TICKS, made_by, tag},
    land::{Spot, gap, heart, middle},
    odds::odds,
    plans::{self, Plan, Step},
    world::{Body, Cmd, Order, Stance, WILD, Want, World, ticks},
};
use glam::Vec2;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Level {
    Easy,
    #[default]
    Medium,
    Hard,
    Brutal,
    /// Brutal, and is given more for what it gathers. Says so on its label.
    Unfair,
}

impl Level {
    pub const ALL: [Level; 5] = [Level::Easy, Level::Medium, Level::Hard, Level::Brutal, Level::Unfair];
    pub fn name(self) -> &'static str {
        match self {
            Level::Easy => "EASY",
            Level::Medium => "MEDIUM",
            Level::Hard => "HARD",
            Level::Brutal => "BRUTAL",
            Level::Unfair => "UNFAIR +40%",
        }
    }
    /// Income it is given on top, in hundredths.
    pub fn bonus(self) -> u16 {
        if self == Level::Unfair { 40 } else { 0 }
    }
    /// Ticks between two looks at the economy.
    fn every(self) -> u32 {
        match self {
            Level::Easy => 50,
            Level::Medium => 24,
            Level::Hard => 18,
            _ => 6,
        }
    }
    /// Workers it wants at most.
    fn hands(self) -> usize {
        match self {
            Level::Easy => 24,
            Level::Medium => 40,
            Level::Hard => 48,
            _ => 66,
        }
    }
    fn bases(self) -> usize {
        match self {
            Level::Easy => 2,
            Level::Medium => 3,
            _ => 5,
        }
    }
    /// The most its army may be worth after so many minutes. Without this a weak one, that trains few
    /// workers, stands there with more soldiers than a careful player has.
    fn host(self, minutes: f32) -> f32 {
        match self {
            Level::Easy => (200.0 + 130.0 * minutes).min(2600.0),
            Level::Medium => (300.0 + 230.0 * minutes).min(5200.0),
            Level::Hard => (300.0 + 270.0 * minutes).min(7500.0),
            _ => f32::INFINITY,
        }
    }
    /// How much later than its build order says it comes for the first time.
    fn late(self) -> f32 {
        match self {
            Level::Easy => 1.7,
            Level::Medium => 1.3,
            Level::Hard => 1.1,
            _ => 1.0,
        }
    }
    /// Seconds it stays at home after an attack.
    fn rest(self) -> f32 {
        match self {
            Level::Easy => 110.0,
            Level::Medium | Level::Hard => 70.0,
            _ => 35.0,
        }
    }
    fn skilled(self) -> bool {
        self >= Level::Hard
    }
}
impl PartialOrd for Level {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        (*self as u8).partial_cmp(&(*o as u8))
    }
}

/// An enemy seen, and where.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Met {
    kind: Kind,
    at: Vec2,
    tick: u32,
    owner: u8,
}

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
enum Mood {
    /// Growing, and holding what there is.
    #[default]
    Home,
    /// Coming together on the way there.
    Gather(Vec2),
    Attack(Vec2),
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct Mind {
    pub level: Level,
    /// Which build order; 255: one that suits.
    pub plan: u8,
    luck: u64,
    step: u16,
    /// The tick the present step has been waited for since.
    since: u32,
    met: BTreeMap<u32, Met>,
    mood: Mood,
    /// Tick from which it thinks of attacking again.
    next_push: u32,
    pushes: u16,
    /// Who looks around, and those sent to harass.
    scout: u32,
    raiders: BTreeSet<u32>,
    /// Workers called to arms.
    militia: BTreeSet<u32>,
    mood_since: u32,
    /// Spots where nothing could be put.
    poor: Vec<Vec2>,
    /// The tick it was last hit by something nobody saw.
    haunted: u32,
    /// The worker on its way to where a new base will be.
    finder: u32,
}

/// What it knows at one look.
struct View<'a> {
    w: &'a World,
    me: u8,
    team: u8,
    people: People,
    mine: Vec<&'a Body>,
    ore: i32,
    flux: i32,
    out: Vec<Cmd>,
}

impl View<'_> {
    fn of(&self, k: Kind) -> impl Iterator<Item = &&Body> {
        self.mine.iter().filter(move |b| b.kind == k)
    }
    /// There, being built, or on somebody's list.
    fn count(&self, k: Kind) -> usize {
        self.of(k).count() + self.mine.iter().flat_map(|b| &b.orders).filter(|o| matches!(o, Order::Build(x, _) if *x == k)).count()
    }
    fn pending(&self, k: Kind) -> bool {
        self.of(k).any(|b| !b.done()) || self.mine.iter().flat_map(|b| &b.orders).any(|o| matches!(o, Order::Build(x, _) if *x == k))
    }
    /// Of a unit: those there are and those on their way.
    fn units(&self, k: Kind) -> usize {
        self.of(k).count() + self.mine.iter().flat_map(|b| &b.queue).filter(|j| j.task == crate::world::Task::Make(k)).count() * k.def().brood as usize
    }
    fn can(&self, (ore, flux): (u32, u32)) -> bool {
        self.ore >= ore as i32 && self.flux >= flux as i32
    }
    fn spend(&mut self, (ore, flux): (u32, u32)) {
        self.ore -= ore as i32;
        self.flux -= flux as i32;
    }
    fn hqs(&self) -> impl Iterator<Item = &&Body> {
        self.mine.iter().filter(|b| b.kind.is_hq())
    }
    fn say(&mut self, units: Vec<u32>, want: Want) {
        if !units.is_empty() {
            self.out.push(Cmd::Order { units, want, queue: false });
        }
    }
    fn cast(&mut self, id: u32, skill: Skill, at: Vec2, who: u32) {
        self.out.push(Cmd::Cast { units: vec![id], skill, at, who, queue: false });
    }
}

/// How well a kind has done in this game: above 1 it took more than was lost with it. What anyone
/// can see of their own army; the good ones make more of what works.
fn paid(tale: &crate::world::Tale, k: Kind) -> f32 {
    /// Worth on both sides that a first fight or two may cost without meaning anything.
    const DOUBT: f32 = 350.0;
    let took = tale.felled.iter().find(|f| f.0 == k).map_or(0.0, |f| f.1 as f32);
    let lost = tale.dead.iter().find(|f| f.0 == k).map_or(0.0, |f| f.1 as f32 * k.def().worth());
    ((took + DOUBT) / (lost + DOUBT)).clamp(0.45, 1.7)
}

/// The buildings a kind rests on that are not there yet, the nearest first.
fn missing(v: &View, k: Kind) -> Vec<Kind> {
    let mut line: Vec<Kind> = k.def().needs.to_vec();
    line.extend(made_by(k).filter(|m| m.is_building()));
    let mut n = 0;
    while n < line.len() {
        line.extend(line[n].def().needs);
        n += 1;
    }
    line.into_iter().filter(|b| v.count(*b) == 0).collect()
}

/// How well one kind does against another. Guns that stand still are best shot at from afar.
fn suits(k: Kind, o: Kind) -> f32 {
    let far = o.is_building() && k.def().arms.iter().any(|a| a.ground && a.range > o.def().reach());
    odds(k, o).min(2.5) * if far { 1.8 } else { 1.0 }
}

/// How many go after workers at once; more of them do more good in the army.
const RAIDERS_MOST: usize = 6;

impl Mind {
    pub fn new(level: Level, plan: u8, seed: u64) -> Self {
        Self { level, plan, luck: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1, ..Default::default() }
    }

    fn chance(&mut self) -> f32 {
        self.luck ^= self.luck << 13;
        self.luck ^= self.luck >> 7;
        self.luck ^= self.luck << 17;
        (self.luck >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn plan(&self, people: People) -> &'static Plan {
        let all: Vec<&'static Plan> = plans::of(people).collect();
        all.get(self.plan as usize).copied().unwrap_or(&plans::PLANS[0])
    }

    pub fn think(&mut self, w: &World, me: u8) -> Vec<Cmd> {
        let p = &w.players[me as usize];
        let people = p.people();
        if people == People::Wild {
            return Vec::new();
        }
        let phase = w.tick + me as u32 * 3;
        let (economy, war) = (phase.is_multiple_of(self.level.every()), phase % 10 == 1);
        let micro = self.level.skilled() && phase.is_multiple_of(if self.level >= Level::Brutal { 4 } else { 8 });
        if !economy && !war && !micro {
            return Vec::new();
        }
        if self.plan as usize >= plans::of(people).count() {
            self.plan = (self.chance() * plans::of(people).count() as f32) as u8;
        }
        let mine: Vec<&Body> = w.mine(me).filter(|b| b.alive()).collect();
        let mut v = View { w, me, team: p.team, people, mine, ore: p.ore as i32, flux: p.flux as i32, out: Vec::new() };
        // What is already promised to buildings on their way.
        let promised: Vec<Kind> = v.mine.iter().flat_map(|b| &b.orders).filter_map(|o| if let Order::Build(k, _) = o { Some(*k) } else { None }).collect();
        for k in promised {
            v.spend(w.cost(k));
        }
        if war {
            self.look(&v);
            self.war(&mut v);
        }
        if economy {
            self.hands(&mut v);
            self.grow(&mut v);
        }
        if micro {
            self.micro(&mut v);
        }
        v.out
    }

    // ---- What it has seen -------------------------------------------------------------------------

    fn look(&mut self, v: &View) {
        let w = v.w;
        for b in w.bodies.iter().filter(|b| w.hostile(v.me, b.owner) && b.alive() && !b.kind.is_pod() && !b.kind.is_brief()) {
            if w.sees(v.team, b) {
                self.met.insert(b.id, Met { kind: b.kind, at: b.at, tick: w.tick, owner: b.owner });
            }
        }
        // (Whoever is cut down by nobody knows well enough what that means.)
        if v.mine.iter().any(|b| b.hurt > 0 && b.hurt + 12 > w.tick && w.get(b.hurt_by).is_some_and(|x| x.alive() && x.unseen() && !w.sees(v.team, x))) {
            self.haunted = w.tick;
        }
        // Forgotten when it is seen to be gone, or after some minutes.
        self.met.retain(|id, m| {
            let seen_now = m.tick == w.tick;
            let gone = !seen_now && w.seen_at(v.team, m.at) >= 2 && (m.kind.is_building() || w.get(*id).is_none());
            let old = m.kind.is_unit() && w.tick > m.tick + 150 * TICKS;
            !gone && !old
        });
    }

    fn their_army(&self) -> f32 {
        self.met.values().filter(|m| m.kind.is_army()).map(|m| m.kind.def().worth()).sum()
    }

    /// Their army as far as it is known, by how well it suits what would be sent against it.
    fn menace(&self, army: &[&Body]) -> f32 {
        let all: f32 = army.iter().map(|b| b.kind.def().worth()).sum();
        let mut mine: BTreeMap<Kind, f32> = BTreeMap::new();
        for b in army {
            *mine.entry(b.kind).or_default() += b.kind.def().worth() / all.max(1.0);
        }
        self.met.values().filter(|m| m.kind.is_army() || m.kind == m.kind.def().people.guard()).map(|m| {
            let suits = if m.kind.def().armed() && !mine.is_empty() { mine.iter().map(|(k, part)| odds(m.kind, *k).min(2.0) * part).sum::<f32>() } else { 1.0 };
            m.kind.def().worth() * suits.sqrt().max(0.4)
        }).sum()
    }

    /// What an army has to get past, by worth: theirs, and their guns when there is a wall of them.
    fn faced(&self) -> BTreeMap<Kind, f32> {
        const WALL: usize = 4;
        let guns = self.met.values().filter(|m| m.kind == m.kind.def().people.guard()).count();
        let mut seen: BTreeMap<Kind, f32> = BTreeMap::new();
        for m in self.met.values().filter(|m| m.kind.def().armed() && (m.kind.is_army() || guns >= WALL && m.kind == m.kind.def().people.guard())) {
            *seen.entry(m.kind).or_default() += m.kind.def().worth();
        }
        seen
    }

    /// What the scout has seen looks like an attack that comes early: more than one place that
    /// makes fighters and no second base, or fighters when nobody should have any yet.
    fn rushed(&self, v: &View) -> bool {
        const EARLY: f32 = 330.0;
        if !self.level.skilled() || v.w.tick > ticks(EARLY) {
            return false;
        }
        let known = |f: &dyn Fn(Kind) -> bool| self.met.values().filter(|m| m.owner != WILD && f(m.kind)).count();
        let makers = known(&|k| k.is_building() && k.def().makes.iter().any(|u| u.is_army()) && !k.is_hq());
        let bases = known(&|k| k.is_hq());
        makers > 1 && bases == 1 || self.their_army() > if v.w.tick < ticks(200.0) { 110.0 } else { 250.0 }
    }

    /// More is known of their army than there is of ours.
    fn behind(&self, v: &View) -> bool {
        /// By how much, and how much is not worth a thought.
        const MORE: f32 = 1.15;
        const LITTLE: f32 = 80.0;
        let ours: f32 = v.mine.iter().filter(|b| b.kind.is_army()).map(|b| b.kind.def().worth()).sum();
        self.level.skilled() && self.their_army() > ours * MORE + LITTLE
    }

    /// Something is there that nobody sees: guns at home, and somebody with eyes for the army.
    fn watchmen(&mut self, v: &mut View, bases: usize) {
        let gun = v.people.guard();
        let eyes = v.people.eyes();
        let mut wants = Vec::new();
        if v.count(gun) < bases * 2 && !v.pending(gun) {
            wants.extend(missing(v, gun).into_iter().chain([gun]).find(|b| v.w.open_to(v.me, *b)));
        }
        if v.units(eyes) == 0 {
            wants.extend(missing(v, eyes).into_iter().find(|b| v.w.open_to(v.me, *b)));
        }
        for k in wants {
            if v.can(v.w.cost(k)) {
                self.put(v, k);
            } else {
                v.spend(v.w.cost(k));
            }
        }
        if v.units(eyes) == 0 && v.can(v.w.cost(eyes)) {
            self.make(v, eyes);
        }
    }

    fn behind_or_even(&self, v: &View) -> bool {
        const ENOUGH: f32 = 1.3;
        const FLOOR: f32 = 350.0;
        let ours: f32 = v.mine.iter().filter(|b| b.kind.is_army()).map(|b| b.kind.def().worth()).sum();
        ours < (self.their_army() * ENOUGH).max(FLOOR)
    }

    /// Puts up what is missing for a unit that suits what they have far better than anything
    /// that can be made now.
    fn answer(&mut self, v: &mut View) -> bool {
        /// How much better it has to be, and how much of an army is worth answering.
        const BETTER: f32 = 1.3;
        const CROWD: f32 = 700.0;
        let w = v.w;
        let seen = self.faced();
        let all: f32 = seen.values().sum();
        if all < CROWD {
            return false;
        }
        let (mut have, mut want) = (0.0f32, (0.0f32, Vec::new()));
        for k in crate::data::units(v.people).filter(|k| k.is_army() && k.def().armed() && !k.is_brief() && made_by(*k).is_some_and(|m| m.is_building())) {
            let good = seen.iter().map(|(o, n)| suits(k, *o) * n).sum::<f32>() / all;
            let missing = missing(v, k);
            if missing.is_empty() {
                have = have.max(good);
            } else if missing.len() < 3 && good > want.0 {
                want = (good, missing);
            }
        }
        if want.0 < have * BETTER {
            return false;
        }
        let Some(b) = want.1.into_iter().find(|b| w.open_to(v.me, *b)) else { return false };
        if v.can(w.cost(b)) { self.put(v, b) } else { false }
    }

    // ---- Workers ----------------------------------------------------------------------------------

    fn hands(&mut self, v: &mut View) {
        let w = v.w;
        let hqs: Vec<(u32, Vec2)> = v.hqs().filter(|b| b.done()).map(|b| (b.id, b.at)).collect();
        if hqs.is_empty() {
            return;
        }
        let workers: Vec<&Body> = v.mine.iter().copied().filter(|b| b.kind.is_worker() && b.id != self.scout && !self.militia.contains(&b.id)).collect();
        // How many are at each tap and at each base's ore.
        let mut at: BTreeMap<u32, usize> = BTreeMap::new();
        for b in &workers {
            if let Some(Order::Gather(id)) = b.orders.iter().find(|o| matches!(o, Order::Gather(_))) {
                *at.entry(*id).or_default() += 1;
            }
        }
        let rocks = |hq: Vec2| w.bodies.iter().filter(|o| o.kind == Kind::Ore && o.alive() && o.at.distance(hq) < 11.0).map(|o| o.id).collect::<Vec<u32>>();
        let mut fields: Vec<(Vec2, Vec<u32>, usize)> = hqs.iter().map(|(_, hq)| {
            let r = rocks(*hq);
            let n = r.iter().map(|id| at.get(id).copied().unwrap_or(0)).sum();
            (*hq, r, n)
        }).collect();
        let digs = |b: &Body| b.orders.front().is_some_and(|o| matches!(o, Order::Gather(id) if w.get(*id).is_some_and(|t| t.kind == Kind::Ore)));
        // Flux: three at each tap, unless there is far more than is used.
        let glut = v.flux > 500 && v.ore < 300;
        let taps: Vec<&Body> = v.mine.iter().copied().filter(|b| b.kind.is_tap() && b.done() && b.amount > 0).collect();
        let mut moved = 0;
        for t in taps {
            let n = at.get(&t.id).copied().unwrap_or(0);
            let want = if glut || workers.len() < 14 { 1 } else { 3 };
            if n < want {
                if let Some(b) = workers.iter().filter(|b| digs(b) && b.load == 0 && b.at.distance(t.at) < 16.0).min_by(|a, b| a.at.distance_squared(t.at).total_cmp(&b.at.distance_squared(t.at))) {
                    v.say(vec![b.id], Want::Smart(t.id));
                    moved += 1;
                }
            } else if n > want && let Some(b) = workers.iter().find(|b| b.load == 0 && matches!(b.orders.front(), Some(Order::Gather(id)) if *id == t.id)) && let Some(o) = w.next_ore(t.at, 0) {
                v.say(vec![b.id], Want::Smart(o));
            }
            if moved > 1 {
                break;
            }
        }
        // Those with nothing to do go where there is the most room.
        let free = |f: &(Vec2, Vec<u32>, usize)| f.1.len() as i32 * 2 - f.2 as i32;
        for b in workers.iter().filter(|b| b.idle()) {
            let Some(f) = fields.iter_mut().filter(|f| !f.1.is_empty()).max_by(|x, y| (free(x) as f32 - x.0.distance(b.at) * 0.1).total_cmp(&(free(y) as f32 - y.0.distance(b.at) * 0.1))) else { break };
            if let Some(o) = w.next_ore(f.0, 0).or(f.1.first().copied()) {
                f.2 += 1;
                v.say(vec![b.id], Want::Smart(o));
            }
        }
        // From where they stand in each other's way to a new base.
        if let (Some(full), Some(empty)) = (fields.iter().min_by_key(|f| free(f)).cloned(), fields.iter().max_by_key(|f| free(f)).cloned())
            && free(&full) < -1
            && free(&empty) > 3
        {
            let n = (-free(&full)).min(free(&empty)).clamp(1, 8) as usize;
            let go: Vec<u32> = workers.iter().filter(|b| digs(b) && b.load == 0 && b.at.distance(full.0) < 11.0).take(n).map(|b| b.id).collect();
            if let Some(o) = empty.1.first() {
                v.say(go, Want::Smart(*o));
            }
        }
        // Sites nobody works at.
        if v.people == People::Anvil {
            let sites: Vec<(u32, Vec2)> = v.mine.iter().filter(|b| b.kind.is_building() && !b.done() && b.hands == 0).map(|b| (b.id, b.at)).collect();
            for (id, place) in sites {
                let taken = workers.iter().any(|b| b.orders.iter().any(|o| *o == Order::Help(id)));
                if !taken && let Some(b) = workers.iter().filter(|b| digs(b)).min_by(|a, b| a.at.distance_squared(place).total_cmp(&b.at.distance_squared(place))) {
                    v.say(vec![b.id], Want::Smart(id));
                }
            }
            // And what is hurt, once nobody shoots any more.
            if self.level.skilled() {
                let hurt = v.mine.iter().find(|b| b.kind.is_building() && b.done() && b.hp < w.full(b.kind) * 0.8 && w.tick > b.hurt + 60).map(|b| (b.id, b.at));
                if let Some((id, place)) = hurt && !workers.iter().any(|b| b.orders.contains(&Order::Help(id))) && let Some(b) = workers.iter().find(|b| digs(b) && b.at.distance(place) < 25.0) {
                    v.say(vec![b.id], Want::Smart(id));
                }
            }
        }
    }

    // ---- Growing ------------------------------------------------------------------------------------

    fn grow(&mut self, v: &mut View) {
        let w = v.w;
        let plan = self.plan(v.people);
        let me = &w.players[v.me as usize];
        let used = me.used / 2;
        let workers = v.units(v.people.worker());
        let bases = v.hqs().count();
        self.energy(v);
        // Easy ones often do nothing.
        if self.level == Level::Easy && self.chance() < 0.35 {
            return;
        }
        // Workers come first, always.
        let want = (bases * 21 + 3).min(self.level.hands());
        let room = |v: &View, k: Kind| w.players[v.me as usize].used + k.def().supply as u32 * k.def().brood as u32 <= me.room;
        // (Unless what is at the door is more than there is to meet it: then all goes into that.)
        let siege = self.level.skilled() && workers > 15 && self.threatened(v) && self.behind(v);
        if workers < want && !siege && room(v, v.people.worker()) {
            let k = v.people.worker();
            let hqs: Vec<u32> = v.hqs().filter(|b| b.done() && (v.people == People::Bloom && b.eggs > 0 || b.queue.len() < 1 + (b.queue.first().is_some_and(|j| j.left < 40.0)) as usize)).map(|b| b.id).collect();
            // (A hive's eggs are for its army too: not all of them become workers once there is one to build.)
            let eggs = if v.people == People::Bloom { v.of(Kind::Hive).map(|b| b.eggs as usize).sum::<usize>() } else { hqs.len() };
            let share = if v.people != People::Bloom { hqs.len() } else if self.threatened(v) { eggs / 3 } else if self.step < 6 || workers < 26 { eggs.min(2) } else if (used as usize - workers.min(used as usize)) * 10 < (workers - 20) * 9 { 0 } else { eggs.div_ceil(2) };
            let slots: Vec<u32> = if v.people == People::Bloom { v.of(Kind::Hive).filter(|b| b.done()).flat_map(|b| std::iter::repeat_n(b.id, b.eggs as usize)).collect() } else { hqs };
            for id in slots.into_iter().take(share.min(want - workers)) {
                if v.can(w.cost(k)) {
                    v.spend(w.cost(k));
                    v.out.push(Cmd::Make { from: vec![id], kind: k });
                }
            }
        }
        self.feed(v, used);
        // The build order; but who can expect visitors makes ready for them first.
        if self.haunted > 0 && self.level > Level::Easy {
            self.watchmen(v, bases);
        }
        let rushed = self.rushed(v) && self.behind_or_even(v);
        if rushed {
            self.recruit(v, plan);
            let (gun, most) = (v.people.guard(), 2);
            if v.count(gun) < most && !v.pending(gun) && w.open_to(v.me, gun) {
                if v.can(w.cost(gun)) {
                    self.put(v, gun);
                } else {
                    v.spend(w.cost(gun));
                }
            }
            // A second place to make them, before any second base.
            if let Some(m) = v.people.yard() && v.count(m) == 1 && w.open_to(v.me, m) && v.can(w.cost(m)) {
                self.put(v, m);
            }
        }
        let mut waits = false;
        while let Some((at, step)) = plan.steps.get(self.step as usize) {
            if self.fulfilled(v, plan, *step) {
                self.step += 1;
                self.since = w.tick;
                continue;
            }
            if rushed && *step == Step::Expand {
                break;
            }
            // Ready for it, or it has been waited for long enough.
            if used < *at as u32 && w.tick < self.since + ticks(45.0) {
                break;
            }
            let cost = self.price(v, *step);
            if v.can(cost) {
                self.take(v, *step);
            } else {
                waits = true;
                // It is saved for: nothing else is bought.
                v.spend(cost);
            }
            if w.tick > self.since + ticks(if waits { 150.0 } else { 75.0 }) {
                self.step += 1;
                self.since = w.tick;
            }
            break;
        }
        let planned = (self.step as usize) < plan.steps.len();
        let pressed = self.threatened(v);
        let behind = self.behind(v);
        // Early on a gun or two by the workers is the cheapest way to live through it.
        let (gun, bases_now) = (v.people.guard(), bases.max(1));
        if behind && w.tick < ticks(420.0) && v.count(gun) < bases_now + 1 && !v.pending(gun) && w.open_to(v.me, gun) {
            (v.ore, v.flux) = (w.players[v.me as usize].ore as i32, w.players[v.me as usize].flux as i32);
            if v.can(w.cost(gun)) {
                self.put(v, gun);
            }
        }
        if waits && (pressed || behind) {
            // Not while they are at the door, or could be with more than there is to meet them.
            let me = &w.players[v.me as usize];
            (v.ore, v.flux) = (me.ore as i32, me.flux as i32);
        }
        if !planned || v.ore > 350 {
            self.beyond(v, plan, workers, bases);
        }
        self.recruit(v, plan);
    }

    /// Never out of room.
    fn feed(&mut self, v: &mut View, used: u32) {
        let w = v.w;
        let me = &w.players[v.me as usize];
        let k = v.people.feeder();
        let coming = v.count(k) - v.of(k).filter(|b| b.done()).count();
        let makers = v.mine.iter().filter(|b| b.kind.is_building() && !b.kind.def().makes.is_empty()).count() as u32;
        // (While the build order still says when, only what would otherwise stand still.)
        let margin = if self.step < 5 { 2 } else if v.people == People::Bloom { 4 + v.hqs().count() as u32 * 5 } else { 2 + makers * 3 };
        // (With money lying about it is not room that should be waited for.)
        let margin = margin + (v.ore.max(0) as u32 / 250).min(8);
        let room = me.room / 2 + coming as u32 * 8 + v.hqs().filter(|b| !b.done() && b.built > 0.6).count() as u32 * 14;
        if used + margin >= room && room < 200 && used >= 13 && coming < 1 + used as usize / 30 + (v.ore > 900) as usize && v.can(w.cost(k)) {
            self.put(v, k);
        }
    }

    fn fulfilled(&self, v: &View, plan: &Plan, step: Step) -> bool {
        let upto = &plan.steps[..=(self.step as usize).min(plan.steps.len() - 1)];
        match step {
            Step::Put(k) => v.count(k) >= upto.iter().filter(|s| s.1 == step).count(),
            Step::Have(k, n) => v.units(k) >= n as usize,
            Step::Learn(s) => v.w.players[v.me as usize].knows(s) || v.mine.iter().flat_map(|b| &b.queue).any(|j| j.task == crate::world::Task::Learn(s)),
            Step::Expand => v.count(v.people.hq()) > upto.iter().filter(|s| s.1 == step).count(),
        }
    }

    fn price(&self, v: &View, step: Step) -> (u32, u32) {
        match step {
            Step::Put(k) | Step::Have(k, _) => v.w.cost(k),
            Step::Learn(s) => {
                let c = v.w.cost_of(v.me, s);
                (c.0, c.1)
            }
            Step::Expand => v.w.cost(v.people.hq()),
        }
    }

    fn take(&mut self, v: &mut View, step: Step) {
        match step {
            Step::Put(k) if v.w.open_to(v.me, k) => {
                self.put(v, k);
            }
            Step::Have(k, _) => {
                self.make(v, k);
            }
            Step::Learn(s) => {
                self.learn(v, s);
            }
            Step::Expand => {
                self.expand(v);
            }
            _ => {}
        }
    }

    fn learn(&mut self, v: &mut View, s: Study) -> bool {
        let me = &v.w.players[v.me as usize];
        let (ore, flux, _) = v.w.cost_of(v.me, s);
        if me.level(s) >= s.def().levels || !v.can((ore, flux)) || s.def().needs.is_some_and(|k| !v.w.has(v.me, k)) {
            return false;
        }
        if v.mine.iter().flat_map(|b| &b.queue).any(|j| j.task == crate::world::Task::Learn(s)) {
            return false;
        }
        let from: Vec<u32> = v.mine.iter().filter(|b| b.done() && b.queue.is_empty() && b.kind.def().studies.contains(&s) && v.w.works(b)).map(|b| b.id).collect();
        if from.is_empty() {
            return false;
        }
        v.spend((ore, flux));
        v.out.push(Cmd::Learn { from, study: s });
        true
    }

    /// After the build order: bases, taps, more places to make things, studies.
    fn beyond(&mut self, v: &mut View, plan: &Plan, workers: usize, bases: usize) {
        let w = v.w;
        let me = &w.players[v.me as usize];
        // What the army needs and is not there (any more).
        for (k, _) in plan.army {
            let mut line: Vec<Kind> = k.def().needs.to_vec();
            line.extend(made_by(*k).filter(|m| m.is_building()));
            // (And what those need.)
            for n in 0..line.len() {
                line.extend(line[n].def().needs);
            }
            if let Some(b) = line.into_iter().find(|b| v.count(*b) == 0 && w.open_to(v.me, *b)) {
                if v.can(w.cost(b)) && self.put(v, b) {
                    return;
                }
                if !v.can(w.cost(b)) {
                    v.spend(w.cost(b));
                }
                return;
            }
        }
        if self.level.skilled() && self.answer(v) {
            return;
        }
        // A new base when the old ones are full, or run dry.
        let dry = v.hqs().filter(|h| w.bodies.iter().filter(|o| o.kind == Kind::Ore && o.alive() && o.at.distance(h.at) < 11.0).count() >= 4).count();
        let hq = v.people.hq();
        if !v.pending(hq) && dry < self.level.bases() && (workers + 6 >= dry * 19 || v.ore > 700) && !self.threatened(v) {
            if v.can(w.cost(hq)) {
                if self.expand(v) {
                    return;
                }
            } else if v.ore > 150 && workers >= dry * 19 {
                v.spend(w.cost(hq));
            }
        }
        // Flux.
        let taps = v.count(v.people.tap());
        if taps < bases * 2 && workers > 14 + taps * 5 && !v.pending(v.people.tap()) && v.flux < 400 && v.can(w.cost(v.people.tap())) {
            self.put(v, v.people.tap());
        }
        // More of what makes the army, as many as can be fed.
        let makers: Vec<Kind> = plan.army.iter().filter_map(|(k, _)| made_by(*k)).filter(|m| m.is_building() && !m.is_hq()).collect();
        let there: usize = v.mine.iter().filter(|b| b.kind.is_building() && !b.kind.is_hq() && !b.kind.def().makes.is_empty()).count();
        // (What lies about unspent asks for more of them, and at once.)
        let rich = (v.ore.max(0) / 500).min(5) as usize;
        if v.ore > 300 && there < bases * 4 + rich && !makers.is_empty() {
            let k = makers[(self.chance() * makers.len() as f32) as usize % makers.len()];
            if w.open_to(v.me, k) && v.can(w.cost(k)) && (!v.pending(k) || v.ore > 700) && v.count(k) < 7 + rich {
                self.put(v, k);
            }
        }
        // Bloom: another hive in the base when the eggs run out.
        if v.people == People::Bloom && v.ore > 500 && v.of(Kind::Hive).all(|h| h.eggs < 2) && !v.pending(Kind::Hive) {
            self.expand(v);
        }
        // Studies: what the army has use for, and the general ones.
        let has = |k: Kind| v.units(k) >= 3;
        let mut wishes: Vec<Study> = Vec::new();
        for (s, users) in [
            (Study::Redline, &[Kind::Pike, Kind::Longbore][..]), (Study::Optics, &[Kind::Howitzer, Kind::Longbore]), (Study::Drives, &[Kind::Wasp, Kind::Bulwark, Kind::Howitzer]), (Study::Tending, &[Kind::Titan, Kind::Howitzer]),
            (Study::Quicksilver, &[Kind::Skitter]), (Study::Glands, &[Kind::Barb, Kind::Spitter]), (Study::Burrow, &[Kind::Mantid]), (Study::Fever, &[Kind::Behemoth, Kind::Thornback]),
            (Study::Blink, &[Kind::Prism]), (Study::Stride, &[Kind::Sentinel]), (Study::Resonance, &[Kind::Sentinel, Kind::Halo]), (Study::Discord, &[Kind::Chorus]),
            (Study::Whistle, &[Kind::Kettle, Kind::Wrecker]), (Study::Appetite, &[Kind::Glutton, Kind::Spinner]), (Study::Parting, &[Kind::Facet]),
            (Study::Vigil, &[Kind::Watchman, Kind::Linesman]), (Study::Fuse, &[Kind::Linesman, Kind::Pyre]), (Study::Hunger, &[Kind::Revenant, Kind::Hound]),
            (Study::Tailwind, &[Kind::Skiff, Kind::Tusker, Kind::Stormcrow]), (Study::Sails, &[Kind::Skiff, Kind::Tusker, Kind::Bola]), (Study::Conductor, &[Kind::Thunderhead]),
        ] {
            if !me.knows(s) && users.iter().any(|k| has(*k)) {
                wishes.push(s);
            }
        }
        if self.level > Level::Easy {
            wishes.extend([Study::Arms, Study::Plate]);
            let house = v.people.school();
            if v.count(house) == 0 && v.ore > 250 && w.open_to(v.me, house) {
                self.put(v, house);
            }
        }
        for s in wishes {
            if self.learn(v, s) {
                break;
            }
        }
        // Guns where the workers are, on the hidden or the flying coming.
        let g = v.people.guard();
        let sneaks = self.met.values().any(|m| m.kind.def().hidden || matches!(m.kind, Kind::Gnat | Kind::Kestrel | Kind::Halo | Kind::Wasp | Kind::Moth | Kind::Stormcrow | Kind::Puffer | Kind::Censer));
        if (sneaks || v.ore > 500) && self.level > Level::Easy && w.open_to(v.me, g) && !v.pending(g) && v.count(g) < bases * if sneaks { 2 } else { 1 } && v.can(w.cost(g)) {
            self.put(v, g);
        }
    }

    /// What to make now, by the build order's army and what the enemy has shown.
    fn recruit(&mut self, v: &mut View, plan: &Plan) {
        let w = v.w;
        if w.army(v.me) as f32 >= self.level.host(w.seconds() / 60.0) {
            return;
        }
        let seen = self.faced();
        let all: f32 = seen.values().sum();
        let mut wishes: Vec<(f32, Kind)> = Vec::new();
        for k in crate::data::units(v.people).filter(|k| k.is_army() && !k.is_brief() && *k != Kind::Skyhook) {
            let base = plan.army.iter().find(|a| a.0 == k).map_or(0.0, |a| a.1 as f32);
            if !w.open_to(v.me, k) || made_by(k).is_none_or(|m| if m.is_unit() { v.units(m) < 4 } else { !w.has(v.me, m) }) {
                continue;
            }
            let mut wish = base;
            if self.level > Level::Easy && all > 0.0 && k.def().armed() {
                let good: f32 = seen.iter().map(|(o, n)| suits(k, *o) * n).sum::<f32>() / all;
                wish = (base + if self.level.skilled() { 2.2 } else { 0.4 }) * good * good;
                if self.level.skilled() {
                    wish *= paid(&w.players[v.me as usize].tale, k).powi(2);
                }
            }
            // A dome is for shots from afar: whom claws come for has no use for it.
            if k == Kind::Warden && all > 0.0 {
                wish *= (seen.iter().filter(|(o, _)| o.def().reach() > 2.0).map(|x| x.1).sum::<f32>() / all * 1.5).min(1.0);
            }
            // Some of these are enough.
            let most = match k {
                Kind::Fieldhand => 4,
                Kind::Warden | Kind::Chorus | Kind::Nurse => 4,
                Kind::Lens | Kind::Matriarch | Kind::Pennant | Kind::Piper | Kind::Parallax => 2,
                Kind::Kite => 1,
                Kind::Lampbearer | Kind::Foghorn | Kind::Bellringer | Kind::Wrecker => 3,
                Kind::Hound if base < 3.0 => 4,
                Kind::Burr if base < 1.5 => 3,
                Kind::Burr | Kind::Shade => 5,
                Kind::Wasp if base < 3.0 => 3,
                Kind::Popper => 8,
                Kind::Lance | Kind::Lamprey => {
                    // Only good for one thing: as many as there is work for.
                    let air: f32 = seen.iter().filter(|(o, _)| o.def().flies()).map(|x| x.1).sum();
                    (air / 170.0) as usize + (base > 0.0) as usize
                }
                _ => 90,
            };
            let hidden = self.haunted > 0 || self.met.values().any(|m| m.kind.def().hidden || m.kind == Kind::Mantid);
            if hidden && k.def().sees_hidden && v.units(k) == 0 {
                wish += 50.0;
            }
            if v.units(k) < most && wish > 0.05 {
                // The one that is most behind its share.
                wishes.push((v.units(k) as f32 * k.def().worth() / wish / 100.0, k));
            }
        }
        wishes.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        // As much as there is money for; the second choice only if the first cannot be made now.
        let tries = if self.level >= Level::Brutal { 8 } else { 4 };
        for _ in 0..tries {
            let mut made = false;
            for (n, (_, k)) in wishes.iter().enumerate() {
                if v.can(w.cost(*k)) && self.make(v, *k) {
                    let k = *k;
                    let more = k.def().worth() * k.def().brood as f32;
                    wishes[n].0 += more / 200.0;
                    wishes.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                    made = true;
                    break;
                }
                // Save up for the costly one, if it could be made.
                if n == 0 && !v.can(w.cost(*k)) && k.def().worth() > 250.0 && v.ore < 500 && !self.threatened(v) && v.mine.iter().any(|b| b.done() && b.kind.def().makes.contains(k) && b.queue.is_empty() && (b.kind != Kind::Hive || b.eggs > 0)) {
                    return;
                }
            }
            if !made {
                break;
            }
        }
    }

    fn make(&mut self, v: &mut View, k: Kind) -> bool {
        let w = v.w;
        let me = &w.players[v.me as usize];
        if !w.open_to(v.me, k) || !v.can(w.cost(k)) || me.used + k.def().supply as u32 * k.def().brood as u32 > me.room {
            return false;
        }
        let Some(maker) = made_by(k) else { return false };
        if maker == Kind::Gate {
            let gates = v.of(Kind::Gate).filter(|g| g.rest == 0 && w.works(g)).count();
            let sent = v.out.iter().filter(|c| matches!(c, Cmd::Project { .. })).count();
            if gates <= sent {
                return false;
            }
            let Some(at) = self.landing(v, k) else { return false };
            v.spend(w.cost(k));
            v.out.push(Cmd::Project { kind: k, at });
            return true;
        }
        let from: Vec<u32> = if maker.is_unit() {
            let already: Vec<u32> = v.out.iter().filter_map(|c| if let Cmd::Make { from, .. } = c { Some(from.clone()) } else { None }).flatten().collect();
            v.of(maker).filter(|b| b.stance == Stance::Up && b.target == 0 && !already.contains(&b.id)).take(1).map(|b| b.id).collect()
        } else {
            let asked = |id: u32| v.out.iter().filter(|c| matches!(c, Cmd::Make { from, .. } if from.first() == Some(&id))).count();
            let most = if self.level.skilled() { 2 } else { 1 };
            let mut free: Vec<(usize, u32)> = v.of(maker).filter(|b| b.done() && !b.walks()).filter_map(|b| {
                let n = b.queue.len() + asked(b.id);
                if maker == Kind::Hive { (b.eggs as usize > asked(b.id)).then_some((asked(b.id), b.id)) } else { (n == 0 || n < most && b.queue.first().is_some_and(|j| j.left < 60.0)).then_some((n, b.id)) }
            }).collect();
            free.sort_unstable();
            free.into_iter().take(1).map(|f| f.1).collect()
        };
        if from.is_empty() {
            return false;
        }
        v.spend(w.cost(k));
        v.out.push(Cmd::Make { from, kind: k });
        true
    }

    /// Where a unit is projected: at the node nearest to where the army is wanted.
    fn landing(&mut self, v: &View, k: Kind) -> Option<Vec2> {
        let w = v.w;
        let to = match self.mood {
            Mood::Attack(p) | Mood::Gather(p) => p,
            Mood::Home => self.post(v),
        };
        let mut nodes: Vec<Vec2> = v.of(Kind::Node).filter(|n| n.done() && w.tick > n.hurt + 60).map(|n| n.at).collect();
        nodes.sort_by(|a, b| a.distance_squared(to).total_cmp(&b.distance_squared(to)));
        for n in nodes.into_iter().take(3) {
            for _ in 0..7 {
                let off = Vec2::new(self.chance() * 2.0 - 1.0, self.chance() * 2.0 - 1.0) * 5.5;
                if w.can_project(v.me, k, n + off).is_none() {
                    return Some(n + off);
                }
            }
        }
        None
    }

    fn energy(&mut self, v: &mut View) {
        let w = v.w;
        for b in v.mine.clone().iter().filter(|b| b.kind.is_hq() && b.done()) {
            match v.people {
                People::Anvil if b.energy >= 50.0 => v.cast(b.id, Skill::Overdrive, b.at, 0),
                People::Bloom if b.energy >= 25.0 && b.eggs < 9 => v.cast(b.id, Skill::Surge, b.at, 0),
                // The more have fallen, the more the dead pay; but not so long that nothing is asked at all.
                People::Toll if b.energy >= 50.0 && (w.players[v.me as usize].fallen >= 6 || b.energy >= 75.0) => v.cast(b.id, Skill::Tithe, b.at, 0),
                People::Gale if b.energy >= 50.0 => {
                    let me = &w.players[v.me as usize];
                    let (ore, flux) = (me.ore as i32, me.flux as i32);
                    let short = ore >= 110 && ore > flux && flux < 160 && v.of(Kind::Bellows).next().is_some() || flux >= 110 && flux > ore + 40;
                    if short {
                        v.cast(b.id, Skill::Barter, b.at, 0);
                    }
                }
                People::Lattice if b.energy >= 50.0 && self.level > Level::Easy => {
                    let busy = v.mine.iter().filter(|t| t.kind.is_building() && t.done() && t.haste == 0 && t.queue.first().is_some_and(|j| j.left > 200.0) && w.works(t)).max_by_key(|t| (t.kind.def().makes.contains(&Kind::Maul) || t.kind == Kind::Spire, t.id)).map(|t| t.id);
                    if let Some(id) = busy {
                        v.cast(b.id, Skill::Quicken, b.at, id);
                    }
                }
                _ => {}
            }
        }
    }

    // ---- Where things go ----------------------------------------------------------------------------

    fn expand(&mut self, v: &mut View) -> bool {
        let w = v.w;
        let hq = v.people.hq();
        let home = w.players[v.me as usize].start;
        let foe = self.foe_home(v).unwrap_or(home);
        let mut sites: Vec<(f32, Spot)> = w.sites.iter().filter(|s| {
            let p = middle(**s);
            !w.bodies.iter().any(|b| b.kind.is_hq() && b.at.distance(p) < 7.0 && b.alive() && (w.team(b.owner) == v.team || w.sees(v.team, b)))
                && !self.met.values().any(|m| m.at.distance(p) < 13.0 && m.kind.is_building())
                && !self.poor.iter().any(|q| q.distance(p) < 3.0)
                && w.bodies.iter().filter(|o| o.kind == Kind::Ore && o.at.distance(p) < 11.0).count() >= 3
        }).map(|s| {
            let p = middle(*s);
            let near = v.hqs().map(|h| h.at.distance(p)).fold(p.distance(home), f32::min);
            (near - p.distance(foe) * 0.35, *s)
        }).collect();
        sites.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, s) in sites.into_iter().take(4) {
            // (What nobody has seen yet has to be looked at first: the builder walks there.)
            if w.seen_at(v.team, middle(s)) == 0 {
                let goes = w.get(self.finder).is_some_and(|b| b.alive() && matches!(b.orders.front(), Some(Order::Move(..))));
                if !goes && let Some(b) = self.builder(v, middle(s)) {
                    self.finder = b;
                    v.say(vec![b], Want::Move(middle(s)));
                }
                return true;
            }
            if let Some(spot) = around(s, 2).find(|s| w.obstacle(v.me, hq, *s).is_none()) {
                return self.send(v, hq, spot);
            }
            // Something stands there, or someone: later.
            if self.poor.len() > 8 {
                self.poor.clear();
            }
            self.poor.push(middle(s));
        }
        false
    }

    fn builder(&self, v: &View, at: Vec2) -> Option<u32> {
        let sent: Vec<u32> = v.out.iter().filter_map(|c| if let Cmd::Build { units, .. } = c { units.first().copied() } else { None }).collect();
        v.mine.iter().filter(|b| b.kind.is_worker() && b.id != self.scout && !sent.contains(&b.id) && b.orders.front().is_none_or(|o| matches!(o, Order::Gather(_)) || b.id == self.finder)).min_by(|a, b| {
            let far = |b: &Body| b.at.distance(at) + b.load as f32 * 0.8 + if matches!(b.orders.front(), Some(Order::Gather(id)) if v.w.get(*id).is_some_and(|t| t.kind != Kind::Ore)) { 8.0 } else { 0.0 };
            far(a).total_cmp(&far(b))
        }).map(|b| b.id)
    }

    fn send(&mut self, v: &mut View, k: Kind, spot: Spot) -> bool {
        let Some(b) = self.builder(v, heart(spot, k.def().size)) else { return false };
        v.spend(v.w.cost(k));
        v.out.push(Cmd::Build { units: vec![b], kind: k, at: spot, queue: false });
        true
    }

    /// Finds a place for a building and sends someone.
    fn put(&mut self, v: &mut View, k: Kind) -> bool {
        let w = v.w;
        if v.out.iter().filter(|c| matches!(c, Cmd::Build { .. })).count() > 1 {
            return false;
        }
        if k.is_hq() {
            return self.expand(v);
        }
        if k.is_tap() {
            let vents: Vec<Vec2> = w.bodies.iter().filter(|b| b.kind == Kind::Vent && b.amount > 0).map(|b| b.at).collect();
            let hqs: Vec<Vec2> = v.hqs().filter(|b| b.built > 0.5).map(|b| b.at).collect();
            for hq in hqs {
                for p in vents.iter().filter(|p| p.distance(hq) < 11.0) {
                    let spot = (p.x as u16, p.y as u16);
                    if w.obstacle(v.me, k, spot).is_none() && !v.mine.iter().flat_map(|b| &b.orders).any(|o| matches!(o, Order::Build(_, s) if *s == spot)) {
                        return self.send(v, k, spot);
                    }
                }
            }
            return false;
        }
        let size = k.def().size;
        let hqs: Vec<Vec2> = v.hqs().filter(|b| b.done()).map(|b| b.at).collect();
        if hqs.is_empty() {
            return false;
        }
        let guard = k == v.people.guard();
        // Guns go to the base with the fewest, everything else home, or next to it when that is full.
        let hub = if guard {
            *hqs.iter().min_by_key(|h| v.of(k).filter(|g| g.at.distance(**h) < 12.0).count()).unwrap_or(&hqs[0])
        } else if k == Kind::Node && self.chance() < 0.4 || self.chance() < 0.25 {
            hqs[(self.chance() * hqs.len() as f32) as usize % hqs.len()]
        } else {
            hqs[0]
        };
        let foe = self.foe_home(v).unwrap_or(Vec2::new(w.land.wide as f32, w.land.tall as f32) * 0.5);
        let front = (foe - hub).normalize_or(Vec2::Y);
        let land = &w.land;
        let planned: Vec<(Spot, u8)> = v.mine.iter().flat_map(|b| &b.orders).filter_map(|o| if let Order::Build(x, s) = o { Some((*s, x.def().size)) } else { None }).collect();
        let rocks: Vec<Vec2> = w.bodies.iter().filter(|b| matches!(b.kind, Kind::Ore | Kind::Vent) && b.at.distance(hub) < 14.0).map(|b| b.at).collect();
        let mut best: Option<(f32, Spot)> = None;
        for _ in 0..70 {
            let r = if guard { 8.0 } else { 15.0 };
            let off = Vec2::new(self.chance() * 2.0 - 1.0, self.chance() * 2.0 - 1.0) * r;
            let p = hub + off;
            if off.length() < 4.0 || p.x < 3.0 || p.y < 3.0 || p.x > land.wide as f32 - 3.0 || p.y > land.tall as f32 - 3.0 {
                continue;
            }
            let spot = (p.x as u16, p.y as u16);
            let from = crate::land::corner(spot, size);
            // Not on the workers' way, and with room to walk around.
            if rocks.iter().any(|o| {
                let way = *o - hub;
                let along = (off.dot(way) / way.length_squared()).clamp(0.0, 1.0);
                off.distance(way * along) < 1.6 + size as f32 * 0.5
            }) || planned.iter().any(|(s, n)| gap(from, size, *s, *n) < 1)
            {
                continue;
            }
            let ring = (-1..=size as i32).any(|n| {
                let s = size as i32;
                [(n, -1), (n, s), (-1, n), (s, n)].iter().any(|(x, y)| w.paths.0.index(from.x + x, from.y + y).is_none_or(|i| w.paths.0.held[i] > 0))
            });
            if ring || w.obstacle(v.me, k, spot).is_some() {
                continue;
            }
            let at = heart(spot, size);
            let score = match k {
                // Nodes far from each other, so that much is near one.
                Kind::Node => -v.of(Kind::Node).map(|n| n.at.distance(at)).fold(12.0, f32::min) + off.length() * 0.3,
                _ if guard => {
                    let ore = rocks.iter().map(|o| o.distance(at)).fold(20.0, f32::min);
                    ore - off.dot(front) * 0.2
                }
                _ if !k.def().makes.is_empty() => off.length() * 0.4 - off.dot(front) * 0.25,
                _ => off.length() * 0.3 + off.dot(front) * 0.25,
            };
            if best.is_none_or(|b| score < b.0) {
                best = Some((score, spot));
            }
        }
        best.is_some_and(|(_, spot)| self.send(v, k, spot))
    }

    // ---- War --------------------------------------------------------------------------------------

    /// Where an enemy lives, as far as is known.
    fn foe_home(&self, v: &View) -> Option<Vec2> {
        let w = v.w;
        let home = w.players[v.me as usize].start;
        let known = self.met.values().filter(|m| m.kind.is_building() && m.owner != WILD).map(|m| m.at).min_by(|a, b| a.distance_squared(home).total_cmp(&b.distance_squared(home)));
        known.or_else(|| {
            // Everyone knows where one can start.
            (0..w.players.len() as u8).filter(|p| *p < WILD && w.hostile(v.me, *p) && !w.players[*p as usize].out).map(|p| w.players[p as usize].start).min_by(|a, b| a.distance_squared(home).total_cmp(&b.distance_squared(home)))
        })
    }

    /// Where the army waits: before the base that is nearest to them.
    fn post(&self, v: &View) -> Vec2 {
        let foe = self.foe_home(v).unwrap_or(Vec2::new(v.w.land.wide as f32, v.w.land.tall as f32) * 0.5);
        let hq = v.hqs().map(|b| b.at).min_by(|a, b| a.distance_squared(foe).total_cmp(&b.distance_squared(foe))).unwrap_or(v.w.players[v.me as usize].start);
        v.w.paths.0.nearest(hq + (foe - hq).normalize_or(Vec2::Y) * 7.0)
    }

    /// Enemies near what is ours.
    fn intruders(&self, v: &View) -> Vec<(u32, Kind, Vec2)> {
        let w = v.w;
        let homes: Vec<Vec2> = w.bodies.iter().filter(|b| b.kind.is_building() && b.alive() && (b.owner == v.me || self.level > Level::Easy && w.team(b.owner) == v.team && b.owner != crate::world::NOBODY)).map(|b| b.at).collect();
        self.met.iter().filter(|(_, m)| m.tick + 20 >= w.tick && (m.kind.is_unit() && homes.iter().any(|h| h.distance(m.at) < 13.0) || self.level.skilled() && m.kind == m.kind.def().people.guard() && homes.iter().any(|h| h.distance(m.at) < 15.0))).map(|(id, m)| (*id, m.kind, m.at)).collect()
    }
    fn threatened(&self, v: &View) -> bool {
        self.intruders(v).iter().filter(|i| i.1.is_army()).map(|i| i.1.def().worth()).sum::<f32>() > 150.0
    }

    /// How strong a crowd is: worth, by how whole it is, and how well it suits those it meets.
    fn power<'a>(who: impl Iterator<Item = (&'a Body, f32)>, against: &[Kind]) -> f32 {
        who.map(|(b, full)| {
            let d = b.kind.def();
            let suits = if against.is_empty() || !d.armed() { 1.0 } else { against.iter().map(|o| odds(b.kind, *o).min(2.0)).sum::<f32>() / against.len() as f32 };
            d.worth() * (0.3 + 0.7 * (b.hp + b.shield) / (full + d.shield).max(1.0)) * suits.sqrt()
        }).sum()
    }

    fn war(&mut self, v: &mut View) {
        let w = v.w;
        let plan = self.plan(v.people);
        self.scouting(v);
        let intruders = self.intruders(v);
        self.raiders.retain(|id| w.get(*id).is_some_and(|b| b.alive()));
        self.militia.retain(|id| w.get(*id).is_some_and(|b| b.alive()));
        // The great fights are fought by everyone: those among their workers come along, or home.
        if matches!(self.mood, Mood::Attack(_)) || self.threatened(v) {
            self.raiders.clear();
        }
        let army: Vec<&Body> = v.mine.iter().copied().filter(|b| b.kind.is_army() && b.done() && !self.raiders.contains(&b.id) && b.kind != Kind::Grub && b.kind != Kind::Skyhook).collect();
        let danger: f32 = intruders.iter().map(|i| if i.1.is_worker() { 40.0 } else { i.1.def().worth() }).sum();
        let worth: f32 = army.iter().map(|b| b.kind.def().worth()).sum();
        // Everyone who can hold a tool, if it is that bad.
        if self.level > Level::Easy {
            // (One worker who looks around is no danger, a crowd of them is.)
            let crowd = intruders.iter().filter(|i| i.1.is_worker()).count() > 2;
            // (And no tools against guns that stand and shoot.)
            let guns: Vec<Vec2> = intruders.iter().filter(|i| i.1.is_building() && w.get(i.0).is_some_and(|b| b.done())).map(|i| i.2).collect();
            let covered = |at: Vec2| guns.iter().any(|g| g.distance(at) < 8.0);
            let close: Vec<&(u32, Kind, Vec2)> = intruders.iter().filter(|i| (i.1.is_army() || crowd || i.1.is_building() && w.get(i.0).is_some_and(|b| b.built < 0.6)) && !i.1.def().flies() && !i.1.def().hidden && !covered(i.2) && v.hqs().any(|h| h.at.distance(i.2) < 15.0)).collect();
            if danger > worth * 1.2 + 40.0 && !close.is_empty() && w.tick < ticks(330.0) && danger < 900.0 {
                let need = (danger / 45.0) as usize + 2;
                if self.militia.len() < need {
                    let more: Vec<u32> = v.mine.iter().filter(|b| b.kind.is_worker() && b.id != self.scout && !self.militia.contains(&b.id) && b.hp + b.shield > 22.0 && !b.orders.iter().any(|o| matches!(o, Order::Build(..) | Order::Help(_)))).take(need - self.militia.len()).map(|b| b.id).collect();
                    self.militia.extend(more);
                }
                let at = close[0].2;
                v.say(self.militia.iter().copied().collect(), Want::Fight(at));
            } else if !self.militia.is_empty() && (close.is_empty() || danger < worth * 0.7) {
                let ids: Vec<u32> = std::mem::take(&mut self.militia).into_iter().collect();
                let near = v.hqs().next().and_then(|h| w.next_ore(h.at, 0));
                if let Some(o) = near {
                    v.say(ids, Want::Smart(o));
                }
            }
        }
        // First of all: whoever is in the house.
        if danger > 0.0 {
            let post = self.post(v);
            let to = intruders.iter().max_by(|a, b| a.1.def().worth().total_cmp(&b.1.def().worth()).then(b.2.distance_squared(post).total_cmp(&a.2.distance_squared(post)))).map(|i| i.2).unwrap_or(post);
            let attacking = matches!(self.mood, Mood::Attack(_));
            // An army that is winning elsewhere stays there, unless home is really burning.
            if !attacking || danger > worth * 0.6 {
                let ids: Vec<u32> = army.iter().filter(|b| b.target == 0 && b.at.distance(to) > 4.0 && !(b.dug() && b.at.distance(to) < 14.0)).map(|b| b.id).collect();
                self.up(v, &ids);
                v.say(ids, Want::Fight(to));
                if attacking {
                    self.mood = Mood::Home;
                }
                return;
            }
        }
        self.raid(v, plan);
        let Some(mut foe) = self.foe_home(v).or_else(|| self.search(v)) else {
            self.muster(v, &army);
            return;
        };
        // The nearest building there is to where the army is; if nobody is home there, look for them.
        let middle_of = army.iter().map(|b| b.at).sum::<Vec2>() / army.len().max(1) as f32;
        if w.seen_at(v.team, foe) >= 2 && !self.met.values().any(|m| m.kind.is_building() && m.at.distance(foe) < 12.0) {
            foe = self.search(v).unwrap_or(foe);
        }
        let used = w.players[v.me as usize].used / 2;
        match self.mood {
            Mood::Home => {
                let first = if self.pushes == 0 { ticks(plan.push as f32 * self.level.late()) } else { self.next_push };
                // (Guns that would eat what walks up to them count for more than they cost.)
                let theirs = if self.level.skilled() { self.menace(&army) } else { self.their_army() };
                let strong = worth > theirs * if self.level >= Level::Brutal { 1.1 } else { 1.0 } + 250.0 + self.pushes.min(6) as f32 * 120.0;
                // (An easy one does not weigh it up: it comes with the few it has, and learns nothing from it.)
                if w.tick > first && ((strong || self.level == Level::Easy) && army.len() >= 5 || used > 180 || worth > 5000.0) {
                    let at = self.staging(v, foe);
                    self.mood = Mood::Gather(at);
                    self.mood_since = w.tick;
                    let ids: Vec<u32> = army.iter().map(|b| b.id).collect();
                    self.up(v, &ids);
                    v.say(ids, Want::Fight(at));
                    self.forward_node(v, at);
                } else {
                    self.muster(v, &army);
                }
            }
            Mood::Gather(at) => {
                let there: f32 = army.iter().filter(|b| b.at.distance(at) < 11.0).map(|b| b.kind.def().worth()).sum();
                let ids: Vec<u32> = army.iter().filter(|b| (b.idle() && b.at.distance(at) > 9.0 && b.target == 0) || b.dug() && b.target == 0).map(|b| b.id).collect();
                self.up(v, &ids);
                v.say(ids, Want::Fight(at));
                if there > worth * 0.75 || w.tick > self.mood_since + ticks(40.0) {
                    self.mood = Mood::Attack(foe);
                    self.mood_since = w.tick;
                    let ids: Vec<u32> = army.iter().map(|b| b.id).collect();
                    v.say(ids, Want::Fight(foe));
                }
            }
            Mood::Attack(at) => {
                // How it goes there, right now.
                let near: Vec<&Body> = w.bodies.iter().filter(|b| b.alive() && w.hostile(v.me, b.owner) && (b.kind.is_army() || b.kind == b.kind.def().people.guard() && b.done()) && b.at.distance(middle_of) < 16.0 && w.sees(v.team, b)).collect();
                let kinds: Vec<Kind> = near.iter().map(|b| b.kind).collect();
                let theirs = Self::power(near.iter().map(|b| (*b, w.full(b.kind))), &army.iter().map(|b| b.kind).collect::<Vec<_>>());
                let friends = w.bodies.iter().filter(|b| b.alive() && b.done() && w.team(b.owner) == v.team && b.kind.is_army() && b.at.distance(middle_of) < 14.0);
                let ours = Self::power(friends.map(|b| (b, w.full(b.kind))), &kinds);
                let brave = match self.level {
                    Level::Easy => 0.0,
                    Level::Medium => 0.35,
                    _ => 0.62,
                };
                if army.is_empty() || worth < 150.0 || theirs > 100.0 && ours < theirs * brave && used < 185 {
                    self.mood = Mood::Home;
                    self.pushes += 1;
                    self.next_push = w.tick + ticks(self.level.rest());
                    let post = self.post(v);
                    let ids: Vec<u32> = army.iter().map(|b| b.id).collect();
                    self.up(v, &ids);
                    v.say(ids, Want::Move(post));
                    return;
                }
                // On to the next one when this place is empty.
                let empty = w.seen_at(v.team, at) >= 2 && !self.met.values().any(|m| m.kind.is_building() && m.at.distance(at) < 9.0);
                let to = if empty { self.met.values().filter(|m| m.kind.is_building()).map(|m| m.at).min_by(|a, b| a.distance_squared(middle_of).total_cmp(&b.distance_squared(middle_of))).unwrap_or(foe) } else { at };
                if to != at {
                    self.mood = Mood::Attack(to);
                }
                let mut ids: Vec<u32> = army.iter().filter(|b| b.target == 0 && (to != at || b.idle() || b.orders.front().is_some_and(|o| matches!(o, Order::Follow(_)))) && b.at.distance(to) > 3.0).map(|b| b.id).collect();
                // Late ones come in groups, not one by one.
                if self.level.skilled() {
                    let late: Vec<&Body> = army.iter().copied().filter(|b| b.at.distance(middle_of) > 35.0).collect();
                    let post = self.post(v);
                    if late.iter().map(|b| b.kind.def().worth()).sum::<f32>() < 500.0 {
                        ids.retain(|id| !late.iter().any(|b| b.id == *id && b.at.distance(post) < 12.0));
                    }
                }
                self.up(v, &ids);
                // Those who heal and cast walk behind someone.
                let (help, fight): (Vec<u32>, Vec<u32>) = ids.into_iter().partition(|id| w.get(*id).is_some_and(|b| !b.kind.def().armed()));
                v.say(fight, Want::Fight(to));
                if let Some(lead) = army.iter().filter(|b| b.kind.def().armed() && !b.flies()).min_by(|a, b| a.at.distance_squared(middle_of).total_cmp(&b.at.distance_squared(middle_of))) {
                    v.say(help, Want::Smart(lead.id));
                } else {
                    v.say(help, Want::Move(to));
                }
            }
        }
    }

    /// Gets those up who are dug in and should move.
    fn up(&self, v: &mut View, ids: &[u32]) {
        for k in [Kind::Howitzer, Kind::Thornback, Kind::Mantid, Kind::Skitter, Kind::Spitter] {
            let dug: Vec<u32> = ids.iter().copied().filter(|id| v.w.get(*id).is_some_and(|b| b.kind == k && b.dug() && b.target == 0)).collect();
            if !dug.is_empty() {
                v.out.push(Cmd::Cast { units: dug, skill: Skill::Dig, at: Vec2::ZERO, who: 0, queue: false });
            }
        }
    }

    /// Where an army comes together: most of the way there, out of sight.
    fn staging(&self, v: &View, foe: Vec2) -> Vec2 {
        let post = self.post(v);
        let way = foe - post;
        let k = ((way.length() - 26.0) / way.length().max(1.0)).clamp(0.2, 0.75);
        v.w.paths.0.nearest(post + way * k)
    }

    fn forward_node(&mut self, v: &mut View, at: Vec2) {
        if v.people != People::Lattice || !self.level.skilled() || v.of(Kind::Node).any(|n| n.at.distance(at) < 25.0) || !v.can(v.w.cost(Kind::Node)) {
            return;
        }
        let s = (at.x as u16, at.y as u16);
        if let Some(spot) = around(s, 5).find(|s| v.w.obstacle(v.me, Kind::Node, *s).is_none()) {
            self.send(v, Kind::Node, spot);
        }
    }

    /// Together, in front of the base.
    fn muster(&mut self, v: &mut View, army: &[&Body]) {
        let post = self.post(v);
        let far: Vec<u32> = army.iter().filter(|b| b.at.distance(post) > 9.0 && b.idle() && b.target == 0 && b.kind != Kind::Burr).map(|b| b.id).collect();
        self.up(v, &far);
        v.say(far, Want::Fight(post));
        // Burrs lie on the way in.
        for b in army.iter().filter(|b| b.kind == Kind::Burr && b.idle()) {
            let n = (b.id % 5) as f32 - 2.0;
            let way = (self.foe_home(v).unwrap_or(post) - post).normalize_or(Vec2::Y);
            let spot = v.w.paths.0.nearest(post + way * 5.0 + Vec2::new(-way.y, way.x) * n * 2.5);
            if b.at.distance(spot) > 3.0 {
                if b.dug() {
                    v.cast(b.id, Skill::Dig, b.at, 0);
                } else {
                    v.say(vec![b.id], Want::Move(spot));
                }
            } else if b.stance == Stance::Up {
                v.cast(b.id, Skill::Dig, b.at, 0);
            }
        }
        // New ones come here by themselves.
        let from: Vec<u32> = v.mine.iter().filter(|b| b.kind.is_building() && !b.kind.def().makes.is_empty() && b.kind != Kind::Gate && !b.kind.is_hq() && b.rally.is_none_or(|r| r.0.distance(post) > 4.0)).map(|b| b.id).collect();
        if !from.is_empty() {
            v.out.push(Cmd::Rally { from, at: post, on: 0 });
        }
    }

    /// Someone to look for them when nobody knows where they are.
    fn search(&mut self, v: &View) -> Option<Vec2> {
        let w = v.w;
        let any = (0..WILD).any(|p| w.hostile(v.me, p) && !w.players[p as usize].out);
        if !any {
            return None;
        }
        let known = self.met.values().filter(|m| m.kind.is_building() && m.owner != WILD).map(|m| m.at).next();
        known.or_else(|| {
            let n = w.sites.len().max(1);
            // Another place every so often.
            w.sites.get((w.tick / 400 + v.me as u32) as usize % n).map(|s| middle(*s))
        })
    }

    fn scouting(&mut self, v: &mut View) {
        let w = v.w;
        if self.level == Level::Easy {
            return;
        }
        let alive = w.get(self.scout).is_some_and(|b| b.alive());
        if alive {
            let b = w.get(self.scout).cloned().unwrap_or_default();
            // Once around their base, and then it stays somewhere useful.
            if b.idle() && b.kind.is_worker() {
                self.scout = 0;
            }
            return;
        }
        let want = self.scout == 0 && self.pushes == 0 && w.tick > ticks(38.0) && w.tick < ticks(50.0);
        let Some(foe) = (0..WILD).filter(|p| w.hostile(v.me, *p) && !w.players[*p as usize].out).map(|p| w.players[p as usize].start).next() else { return };
        if want && let Some(b) = self.builder(v, foe) {
            self.scout = b;
            v.say(vec![b], Want::Move(foe));
            for k in 0..4 {
                let off = [Vec2::new(8.0, 0.0), Vec2::new(0.0, 8.0), Vec2::new(-8.0, 0.0), Vec2::new(0.0, -8.0)][k];
                v.out.push(Cmd::Order { units: vec![b], want: Want::Move(foe + off), queue: true });
            }
            v.out.push(Cmd::Order { units: vec![b], want: Want::Move(self.post(v)), queue: true });
        }
    }

    /// Fast ones among their workers, while the rest grows.
    fn raid(&mut self, v: &mut View, plan: &Plan) {
        if !self.level.skilled() {
            return;
        }
        let w = v.w;
        let quick = |k: Kind| matches!(k, Kind::Wasp | Kind::Gnat | Kind::Shade | Kind::Hound | Kind::Moth | Kind::Stormcrow);
        if !plan.army.iter().any(|a| quick(a.0) && a.1 >= 3) {
            return;
        }
        let attacks = matches!(self.mood, Mood::Attack(_));
        let free: Vec<u32> = v.mine.iter().filter(|b| quick(b.kind) && b.done() && !self.raiders.contains(&b.id)).map(|b| b.id).collect();
        let enough = if v.people == People::Lattice { 2 } else { 4 };
        if attacks {
            return;
        }
        if self.raiders.is_empty() && free.len() < enough {
            return;
        }
        if self.raiders.len() < RAIDERS_MOST {
            let room = RAIDERS_MOST - self.raiders.len();
            self.raiders.extend(free.into_iter().take(room));
        }
        let band: Vec<&Body> = self.raiders.iter().filter_map(|id| w.get(*id)).collect();
        let at = band.iter().map(|b| b.at).sum::<Vec2>() / band.len().max(1) as f32;
        let hp: f32 = band.iter().map(|b| (b.hp + b.shield) / (w.full(b.kind) + b.kind.def().shield)).sum::<f32>() / band.len().max(1) as f32;
        let guards: f32 = w.bodies.iter().filter(|b| w.hostile(v.me, b.owner) && b.alive() && b.at.distance(at) < 9.0 && w.sees(v.team, b) && (b.kind.is_army() || b.kind.is_building() && b.kind.def().armed())).map(|b| b.kind.def().worth().max(120.0)).sum();
        let worth: f32 = band.iter().map(|b| b.kind.def().worth()).sum();
        let hidden = band.iter().all(|b| b.kind.def().hidden);
        let ids: Vec<u32> = band.iter().map(|b| b.id).collect();
        if hp < 0.55 || guards > worth * if hidden { 3.0 } else { 0.9 } {
            let post = self.post(v);
            if at.distance(post) > 10.0 {
                v.say(ids, Want::Move(post));
            }
            return;
        }
        // The nearest worker, or the base with the fewest guns near it.
        if let Some(prey) = w.bodies.iter().filter(|b| w.hostile(v.me, b.owner) && b.alive() && b.kind.is_worker() && b.at.distance(at) < 8.0 && w.sees(v.team, b)).min_by(|a, b| a.at.distance_squared(at).total_cmp(&b.at.distance_squared(at))) {
            let idle: Vec<u32> = band.iter().filter(|b| w.get(b.target).is_none_or(|t| !t.kind.is_worker())).map(|b| b.id).collect();
            v.say(idle, Want::Strike(prey.id));
            return;
        }
        let idle: Vec<u32> = band.iter().filter(|b| b.idle()).map(|b| b.id).collect();
        let guns = |p: Vec2| self.met.values().filter(|m| m.kind.is_building() && m.kind.def().armed() && m.at.distance(p) < 12.0).count() as f32;
        let mut bases: Vec<Vec2> = self.met.values().filter(|m| m.kind.is_hq()).map(|m| m.at).collect();
        if bases.is_empty() {
            bases.extend(self.foe_home(v));
        }
        let turn = (w.tick / ticks(30.0)) as f32;
        if let Some(b) = bases.iter().min_by(|a, b| {
            let bad = |p: Vec2| guns(p) * 15.0 + ((p.x + turn * 17.0) % 23.0);
            bad(**a).total_cmp(&bad(**b))
        }) {
            let ore = w.bodies.iter().filter(|o| o.kind == Kind::Ore && o.at.distance(*b) < 11.0).map(|o| o.at).next().unwrap_or(*b);
            v.say(idle, Want::Move(w.paths.0.nearest(ore)));
        }
    }

    // ---- Skill --------------------------------------------------------------------------------------

    fn micro(&mut self, v: &mut View) {
        let w = v.w;
        let army: Vec<&Body> = v.mine.iter().copied().filter(|b| b.kind.is_army() && b.done()).collect();
        if army.is_empty() {
            return;
        }
        let foes: Vec<&Body> = w.bodies.iter().filter(|b| b.alive() && b.done() && w.hostile(v.me, b.owner) && b.owner != crate::world::NOBODY && w.sees(v.team, b) && army.iter().any(|a| a.at.distance_squared(b.at) < 200.0)).collect();
        if foes.is_empty() {
            return;
        }
        let me = &w.players[v.me as usize];
        let fighting: Vec<&&Body> = foes.iter().filter(|b| b.kind.def().armed() && !b.kind.is_worker()).collect();
        let near = |p: Vec2, r: f32| foes.iter().filter(move |f| f.at.distance_squared(p) < r * r);
        let crowd = |p: Vec2, r: f32| near(p, r).filter(|f| f.kind.is_army()).count();
        let nearest = |b: &Body| fighting.iter().map(|f| (b.apart(f), **f)).min_by(|x, y| x.0.total_cmp(&y.0));
        let mut line: Vec<u32> = Vec::new();
        for b in &army {
            let Some((far, foe)) = nearest(b) else {
                // Only buildings left: guns dig in for those too.
                let reach = if b.kind == Kind::Howitzer { 11.0 } else { 8.5 };
                if matches!(b.kind, Kind::Howitzer | Kind::Thornback) && b.stance == Stance::Up && near(b.at, reach).any(|f| f.kind.is_building()) {
                    line.push(b.id);
                }
                continue;
            };
            let share = b.hp / w.full(b.kind);
            match b.kind {
                Kind::Pike | Kind::Longbore if me.knows(Study::Redline) && b.rest == 0 && b.haste == 0 && far < w.range(b, 0) + 1.0 && share > 0.6 && fighting.len() > 2 => v.cast(b.id, Skill::Redline, b.at, 0),
                Kind::Howitzer if b.stance == Stance::Up && !foe.flies() && far < 10.5 && far > 3.0 && !matches!(b.orders.front(), Some(Order::Move(..))) => line.push(b.id),
                Kind::Thornback if b.stance == Stance::Up && !foe.flies() && far < 9.5 => line.push(b.id),
                Kind::Warden if b.energy >= 50.0 && b.rest == 0 && far < 8.0 && fighting.iter().filter(|f| f.kind.def().reach() > 2.0 && f.at.distance(b.at) < 11.0).count() >= 3 => {
                    let covered = w.zones.iter().any(|z| z.what == crate::world::What::Dome && z.at.distance(b.at) < 3.0 && w.team(z.owner) == v.team);
                    let friends: Vec<Vec2> = army.iter().filter(|a| a.at.distance(b.at) < 6.0 && !a.flies()).map(|a| a.at).collect();
                    if !covered && friends.len() >= 3 {
                        v.cast(b.id, Skill::Barrier, friends.iter().sum::<Vec2>() / friends.len() as f32, 0);
                    }
                }
                Kind::Chorus if b.energy >= 75.0 && b.rest == 0 && me.knows(Study::Discord) => {
                    let best = foes.iter().filter(|f| f.kind.is_army() && f.at.distance(b.at) < 9.5).map(|f| (crowd(f.at, 2.2), f.at)).max_by_key(|x| x.0);
                    if let Some((n, at)) = best && n >= 4 && army.iter().filter(|a| a.at.distance(at) < 2.6).count() * 2 < n && !w.zones.iter().any(|z| z.what == crate::world::What::Storm && z.at.distance(at) < 3.0) {
                        v.cast(b.id, Skill::Storm, at, 0);
                    }
                }
                Kind::Nurse if b.energy >= 50.0 && b.rest == 0 => {
                    if let Some(t) = v.mine.iter().filter(|t| t.id != b.id && t.done() && t.tags() & tag::BIO != 0 && t.kind.is_army() && w.full(t.kind) - t.hp > 85.0 && t.at.distance(b.at) < 7.0).max_by(|x, y| x.kind.def().worth().total_cmp(&y.kind.def().worth())) {
                        v.cast(b.id, Skill::Mend, t.at, t.id);
                    }
                }
                Kind::Matriarch if b.rest == 0 => {
                    if b.energy >= 60.0 && crowd(foe.at, 2.5) >= 4 && !foe.flies() && b.at.distance(foe.at) < 9.0 && !w.zones.iter().any(|z| z.what == crate::world::What::Snare && z.at.distance(foe.at) < 3.0) {
                        v.cast(b.id, Skill::Snare, foe.at, 0);
                    } else if b.energy >= 50.0 && !foe.flies() && far < 10.0 {
                        v.cast(b.id, Skill::Brood, foe.at, 0);
                    }
                }
                Kind::Prism if b.shield < 8.0 && share < 0.75 && b.rest == 0 && me.knows(Study::Blink) && b.hurt + 10 > w.tick => {
                    let back = b.at + (b.at - foe.at).normalize_or(Vec2::Y) * 7.0;
                    v.cast(b.id, Skill::Blink, w.paths.0.nearest(back), 0);
                }
                Kind::Mantid | Kind::Spitter if me.knows(Study::Burrow) && share < 0.3 && b.stance == Stance::Up && far > 2.0 && b.rest == 0 => v.cast(b.id, Skill::Dig, b.at, 0),
                _ if let Some((skill, at, who)) = trick(w, b, &army, &foes) => v.cast(b.id, skill, at, who),
                Kind::Popper if crowd(b.at, 2.0) >= 3 || near(b.at, 1.6).filter(|f| f.kind.is_worker()).count() >= 3 => v.cast(b.id, Skill::Detonate, b.at, 0),
                _ => {}
            }
            // Dancing: shoot, step back, shoot. Only against those with shorter arms.
            if self.level >= Level::Brutal && !b.dug() {
                let d = b.kind.def();
                let reach = (0..d.arms.len()).filter(|a| if foe.flies() { d.arms[*a].air } else { d.arms[*a].ground }).map(|a| w.range(b, a)).fold(0.0, f32::max);
                let theirs = foe.kind.def().reach();
                let waits = b.cool[0] as f32 > ticks(0.35) as f32;
                let quick = w.speed(b) > w.speed(foe) * 0.9;
                if d.roams && reach > theirs + 0.5 && far < reach - 0.8 && w.speed(b) > w.speed(foe) {
                    // (It shoots on its way: never stand.)
                    v.say(vec![b.id], Want::Move(b.at + (b.at - foe.at).normalize_or(Vec2::Y) * 2.5));
                } else if reach > theirs + 1.5 && waits && quick && far < reach - 1.2 && b.stance == Stance::Up && !matches!(b.kind, Kind::Howitzer | Kind::Titan | Kind::Arc | Kind::Catafalque) {
                    let back = b.at + (b.at - foe.at).normalize_or(Vec2::Y) * 2.0;
                    v.say(vec![b.id], Want::Move(back));
                } else if matches!(b.orders.front(), Some(Order::Move(..))) && !waits && far < reach + 1.5 && matches!(self.mood, Mood::Attack(_)) {
                    v.say(vec![b.id], Want::Fight(foe.at));
                }
            }
        }
        if !line.is_empty() {
            // (Digging goes one way for a whole group: only those who stand are asked.)
            for k in [Kind::Howitzer, Kind::Thornback] {
                let units: Vec<u32> = line.iter().copied().filter(|id| w.get(*id).is_some_and(|b| b.kind == k)).collect();
                if !units.is_empty() {
                    v.out.push(Cmd::Cast { units, skill: Skill::Dig, at: Vec2::ZERO, who: 0, queue: false });
                }
            }
        }
        // All on one: whoever dies first shoots no more.
        if self.level >= Level::Brutal && w.tick.is_multiple_of(8) {
            for f in fighting.iter().filter(|f| (f.hp + f.shield) < 60.0 && f.kind.def().worth() >= 90.0) {
                let who: Vec<u32> = army.iter().filter(|b| b.target != 0 && b.target != f.id && b.kind.def().reach() > 3.0 && w.arm_for(b, f).is_some_and(|a| b.apart(f) < w.range(b, a))).take(4).map(|b| b.id).collect();
                if who.len() >= 2 {
                    v.say(who.clone(), Want::Strike(f.id));
                    let at = f.at;
                    v.out.push(Cmd::Order { units: who, want: Want::Fight(at), queue: true });
                }
            }
        }
    }
}

/// The skill somebody would use now, and on whom, if a good player had it in hand. (Those whose
/// skill needs no choice of a target, or a study first, are looked after where they are led.)
pub fn trick(w: &World, b: &Body, army: &[&Body], foes: &[&Body]) -> Option<(Skill, Vec2, u32)> {
    let skill = *b.kind.def().skills.first()?;
    if b.rest > 0 || b.kind.is_building() {
        return None;
    }
    let ready = |s: Skill| b.energy >= s.def().energy;
    let fights = |f: &&&Body| f.kind.is_army() && !f.kind.is_brief();
    let near = |p: Vec2, r: f32| foes.iter().filter(fights).filter(|f| f.at.distance(p) < r).count();
    // The dearest one within reach that may be had.
    let dearest = |s: Skill, r: f32, least: f32| {
        foes.iter().filter(fights).filter(|f| f.at.distance(b.at) < r && f.kind.def().worth() >= least && w.can_seize(b.owner, s, f)).max_by(|x, y| x.kind.def().worth().total_cmp(&y.kind.def().worth()).then(y.id.cmp(&x.id))).copied()
    };
    match b.kind {
        Kind::Gallows if ready(skill) => {
            // Out of the back row and into ours; not somebody who only came to be among us anyway.
            let t = dearest(skill, 7.4, 100.0).filter(|t| t.kind.def().reach() > 2.0 || t.kind.def().energy > 0.0)?;
            (army.iter().filter(|a| a.at.distance(b.at) < 5.0).count() >= 3).then_some((skill, t.at, t.id))
        }
        Kind::Piper if ready(skill) => {
            let close = foes.iter().filter(fights).filter(|f| f.at.distance(b.at) < 4.0 && f.kind.def().reach() < 2.0 && !f.flies()).count();
            (close >= 3).then_some((skill, b.at, 0))
        }
        Kind::Foghorn => {
            let guns = foes.iter().filter(|f| f.kind.def().reach() > 2.5 && f.at.distance(b.at) < 11.0).count();
            let friends: Vec<Vec2> = army.iter().filter(|a| a.at.distance(b.at) < 6.0).map(|a| a.at).collect();
            let covered = w.zones.iter().any(|z| z.what == crate::world::What::Mist && z.at.distance(b.at) < 3.5);
            if ready(Skill::Mist) && guns >= 3 && friends.len() >= 4 && !covered {
                return Some((Skill::Mist, friends.iter().sum::<Vec2>() / friends.len() as f32, 0));
            }
            let at = foes.iter().filter(fights).filter(|f| f.at.distance(b.at) < 8.0).map(|f| (near(f.at, 2.2), f.at)).max_by_key(|x| x.0)?;
            (ready(Skill::Squall) && at.0 >= 4).then_some((Skill::Squall, at.1, 0))
        }
        Kind::Bellringer => {
            let t = foes.iter().filter(fights).filter(|f| f.at.distance(b.at) < 9.0).min_by(|x, y| x.at.distance_squared(b.at).total_cmp(&y.at.distance_squared(b.at)))?;
            if ready(Skill::Bind) && let Some(big) = dearest(Skill::Bind, 7.9, 240.0).filter(|t| t.bound.1 < w.tick && near(t.at, 4.5) > 1) {
                return Some((Skill::Bind, big.at, big.id));
            }
            ready(Skill::Echoes).then_some((Skill::Echoes, b.at + (t.at - b.at).clamp_length_max(5.0), 0))
        }
        Kind::Parallax if ready(skill) => {
            // Their long gun among our blades; it stands with them then, so only while it is whole.
            let t = dearest(skill, 8.9, 170.0).filter(|t| t.kind.def().reach() > 5.0 && t.at.distance(b.at) > 4.0)?;
            (b.shield > 80.0 && army.iter().filter(|a| a.at.distance(b.at) < 5.0).count() >= 4).then_some((skill, t.at, t.id))
        }
        _ => None,
    }
}

/// Tiles around one, the nearest first.
fn around(s: Spot, r: i32) -> impl Iterator<Item = Spot> {
    let mut all: Vec<(i32, i32)> = (-r..=r).flat_map(|y| (-r..=r).map(move |x| (x, y))).collect();
    all.sort_by_key(|(x, y)| x * x + y * y);
    all.into_iter().map(move |(x, y)| ((s.0 as i32 + x).max(0) as u16, (s.1 as i32 + y).max(0) as u16))
}
