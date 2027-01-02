//! What is in things, what falls out of things, and who gets it.

use super::{
    bag::Item,
    build::Sort as House,
    chunk::Holds,
    foe::{Foe, Side},
    game::{Ask, Game, Keep, News, STEP, Tell, Who},
    world::level_at,
};
use crate::data::{
    blades::BladeSeed,
    cues::Cue,
    fits::Fit,
    foes::Kind,
    guns::GunSeed,
    skills::{Perk, Skill},
    stuff::{Heap, KINDS, Rare, Sort, Stuff, heap},
    worn::{CoreSeed, PlateSeed},
};
use glam::{IVec2, Vec2, Vec3};
use oz_core::rng::Rng;
use serde::{Deserialize, Serialize};

/// Something to pick up.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Loot {
    Heap(Heap),
    Item(Item),
}

/// That, lying about.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Drop {
    pub id: u32,
    pub at: Vec3,
    pub vel: Vec3,
    pub what: Loot,
    /// Somebody had it before: put down, not found.
    pub had: bool,
    pub age: f32,
    pub rests: bool,
}

impl Drop {
    /// It lies there still, and is not on its way into a bag.
    pub fn is_there(&self) -> bool {
        self.age >= 0.0
    }
}

/// How something comes into the bag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Came {
    /// Out in the world, where nobody had it.
    Found,
    /// Bought, or made of other things.
    Made,
    /// It was somebody's already: put away, put down or handed over.
    Back,
}

/// Days until somebody has put something in it again.
const FILLS_AGAIN: u32 = 4;
/// Seconds things lie about.
const LASTS: f32 = 600.0;
/// Seconds something lies there before it comes to whoever is near: long enough to be seen falling and lying.
const LIES_FIRST: f32 = 1.3;
/// How often it is drawn again when it is not as good as it has to be.
const THINGS_TRIED: usize = 12;
/// What the tallest of them leaves: things, the first of them with a name, embers besides the one every great one has, and tokens.
const CRIER_LEAVES: usize = 6;
const CRIER_EMBERS: usize = 2;
const CRIER_TOKENS: u16 = 400;
/// Half the width of what lies about (m).
const DROP_WIDE: f32 = 0.12;
/// How wide what comes out of something is spread (radians), at the most and for each of them, and how fast it flies (m/s).
const FAN: f32 = 3.4;
const FAN_EACH: f32 = 0.75;
const FLIES: (f32, f32) = (1.5, 2.9);
/// Radians from where one thing falls to where the next does: no two of a handful ever go the same way.
const NEXT_WAY: f32 = 2.399_963;
/// Metres a second something flies aside at the least, and for each that it is to go wide.
const THROWN_OUT: (f32, f32) = (0.7, 0.75);
/// Metres two things on the ground keep between them, and heaps, which are taken by walking over them; how fast they slide
/// apart (m/s), for how long they may (s), and how far down that may lead (m).
const APART: f32 = 0.62;
const APART_HEAPS: f32 = 0.34;
const SLIDES_APART: f32 = 1.7;
const SETTLES_WITHIN: f32 = 5.0;
const SLIDES_DOWN: f32 = 0.3;
/// How many more rounds there are than the tables say, how much more often, how many of those who fall have some on them, and
/// how often they are for a gun that somebody here carries.
const ROUNDS_MORE: f32 = 1.6;
const ROUNDS_OFTEN: f32 = 1.4;
const FOE_ROUNDS: f32 = 0.62;
const ROUNDS_WANTED: f32 = 0.7;
/// How high over the floor it begins at the most (m).
const POURS_FROM: f32 = 0.6;
/// Metres from which heaps come by themselves.
const COMES: f32 = 2.1;
/// Metres within which something lies at one's feet, and seconds after which it is said again that there is
/// no room for it.
const AT_FEET: f32 = 1.2;
const SAYS_FULL_EVERY: f32 = 30.0;
/// Seconds something is on its way into a bag before it is taken not to have got there.
const ON_ITS_WAY: f32 = 4.0;
/// How much more a magpie finds in everything.
const MAGPIE_MORE: f32 = 0.4;
/// Metres from a quartermaster within which everybody has rounds of what they pick up.
const SHARES_WITHIN: f32 = 20.0;
/// Things that go into one chest.
pub const CHEST_HOLDS: usize = 200;

/// Something of the kind that is kept in one of these.
fn find(rng: &mut Rng, kind: Holds, house: House, level: u8, least: Rare, luck: f32) -> Vec<Loot> {
    use Holds::*;
    use Stuff as S;
    let mut out = Vec::new();
    let l = f32::from(level);
    let many = |rng: &mut Rng, lo: f32, hi: f32| rng.range(lo, hi + 0.99) as u16;
    let mut give = |rng: &mut Rng, what: Stuff, lo: f32, hi: f32, p: f32| { let (more, often) = if what.facts().sort == crate::data::stuff::Sort::Ammo { (ROUNDS_MORE, ROUNDS_OFTEN) } else { (1.0, 1.0) }; if rng.chance((p * often).min(1.0)) { let n = (f32::from(many(rng, lo, hi)) * more) as u16; if n > 0 { out.push(Loot::Heap(heap(what, n))) } } };
    match kind {
        Fridge => { give(rng, S::Tin, 1.0, 2.0, 0.6); give(rng, S::Syrup, 1.0, 1.0, 0.35); give(rng, S::Shroom, 1.0, 3.0, 0.5) }
        Cupboard => { give(rng, S::Tin, 1.0, 2.0, 0.6); give(rng, S::Grain, 1.0, 2.0, 0.35); give(rng, S::Chems, 1.0, 2.0, 0.4); give(rng, S::Battery, 1.0, 1.0, 0.2) }
        Drawers => { give(rng, S::Cloth, 1.0, 2.0, 0.5); give(rng, S::Token, 3.0, 12.0, 0.6); give(rng, S::Light, 6.0, 16.0, 0.35); give(rng, S::Battery, 1.0, 1.0, 0.2) }
        Wardrobe => { give(rng, S::Cloth, 2.0, 5.0, 0.9); give(rng, S::Token, 2.0, 8.0, 0.3) }
        // On a shelf is what the house was for.
        Shelf if matches!(house, House::Shop | House::Diner | House::Flats | House::Hotel) => { give(rng, S::Tin, 1.0, 2.0, 0.5); give(rng, S::Grain, 1.0, 2.0, 0.4); give(rng, S::Cloth, 1.0, 2.0, 0.3); give(rng, S::Wire, 1.0, 2.0, 0.3); give(rng, S::Battery, 1.0, 1.0, 0.2) }
        Shelf if house == House::Clinic => { give(rng, S::Patch, 1.0, 1.0, 0.4); give(rng, S::Cloth, 1.0, 3.0, 0.5); give(rng, S::Chems, 1.0, 2.0, 0.4) }
        Shelf => { give(rng, S::Scrap, 2.0, 5.0, 0.5); give(rng, S::Wire, 1.0, 2.0, 0.4); give(rng, S::Tin, 1.0, 1.0, 0.3); give(rng, S::Grain, 1.0, 2.0, 0.2) }
        Locker => { give(rng, S::Light, 10.0, 24.0, 0.5); give(rng, S::Heavy, 6.0, 16.0, 0.4); give(rng, S::Shell, 3.0, 8.0, 0.4); give(rng, S::Patch, 1.0, 1.0, 0.35) }
        Crate => { give(rng, S::Wood, 5.0, 12.0, 0.8); give(rng, S::Scrap, 3.0, 8.0, 0.6); give(rng, S::Parts, 1.0, 2.0, 0.25); give(rng, S::Shell, 3.0, 8.0, 0.3); give(rng, S::Pipebomb, 1.0, 1.0, 0.12) }
        Register => { give(rng, S::Token, 14.0, 40.0, 1.0) }
        Toolbox => { give(rng, S::Parts, 1.0, 3.0, 0.8); give(rng, S::Scrap, 3.0, 7.0, 0.7); give(rng, S::Wire, 1.0, 3.0, 0.6); give(rng, S::Fuel, 5.0, 12.0, 0.4) }
        Cabinet => { give(rng, S::Patch, 1.0, 2.0, 0.85); give(rng, S::Chems, 1.0, 3.0, 0.6); give(rng, S::Surge, 1.0, 1.0, 0.2) }
        Safe => { give(rng, S::Token, 40.0, 110.0, 1.0); give(rng, S::Cell, 12.0, 30.0, 0.5) }
        Bin => { give(rng, S::Scrap, 1.0, 4.0, 0.7); give(rng, S::Cloth, 1.0, 2.0, 0.4); give(rng, S::Shroom, 1.0, 2.0, 0.3) }
        Trunk => { give(rng, S::Fuel, 8.0, 18.0, 0.7); give(rng, S::Parts, 1.0, 2.0, 0.6); give(rng, S::Flare, 1.0, 2.0, 0.4); give(rng, S::Heavy, 6.0, 14.0, 0.3) }
        Bag => { give(rng, S::Cloth, 1.0, 4.0, 0.8); give(rng, S::Token, 3.0, 12.0, 0.5); give(rng, S::Tin, 1.0, 1.0, 0.4); give(rng, S::Patch, 1.0, 1.0, 0.2); give(rng, S::Light, 6.0, 14.0, 0.2) }
        Pump => { give(rng, S::Fuel, 15.0, 25.0, 1.0) }
        Rack => { give(rng, S::Light, 14.0, 30.0, 0.6); give(rng, S::Heavy, 10.0, 24.0, 0.6); give(rng, S::Shell, 5.0, 12.0, 0.6); give(rng, S::Cell, 10.0, 24.0, 0.4) }
        // Everything one needs for a gun, behind a good lock.
        GunSafe => { give(rng, S::Light, 20.0, 40.0, 0.8); give(rng, S::Heavy, 16.0, 34.0, 0.8); give(rng, S::Shell, 8.0, 16.0, 0.7); give(rng, S::Cell, 12.0, 26.0, 0.4); give(rng, S::Pipebomb, 1.0, 2.0, 0.3) }
        PartsRack => { give(rng, S::Parts, 2.0, 5.0, 1.0); give(rng, S::Battery, 1.0, 2.0, 0.6); give(rng, S::Fuel, 8.0, 18.0, 0.5); give(rng, S::Wire, 2.0, 4.0, 0.5) }
        Engine => { give(rng, S::Parts, 2.0, 4.0, 1.0); give(rng, S::Wire, 1.0, 3.0, 0.6); give(rng, S::Fuel, 3.0, 8.0, 0.4) }
        Vending => { give(rng, S::Syrup, 1.0, 3.0, 0.8); give(rng, S::Tin, 1.0, 3.0, 0.7); give(rng, S::Token, 5.0, 20.0, 0.7); give(rng, S::Bread, 1.0, 1.0, 0.2) }
        Suitcase => { give(rng, S::Cloth, 2.0, 5.0, 0.9); give(rng, S::Token, 5.0, 25.0, 0.5); give(rng, S::Patch, 1.0, 1.0, 0.3); give(rng, S::Light, 6.0, 16.0, 0.3); give(rng, S::Surge, 1.0, 1.0, 0.08) }
        Mailbox => { give(rng, S::Token, 2.0, 12.0, 0.5); give(rng, S::Battery, 1.0, 1.0, 0.25); give(rng, S::Chems, 1.0, 1.0, 0.2); give(rng, S::Shell, 2.0, 6.0, 0.2) }
        Prize => { give(rng, S::Token, 60.0, 140.0, 1.0); give(rng, S::Surge, 1.0, 2.0, 0.8); give(rng, S::Rocket, 1.0, 3.0, 0.5); give(rng, S::Heavy, 14.0, 30.0, 0.8); give(rng, S::Pipebomb, 1.0, 2.0, 0.6) }
    }
    // And something that is not like any other.
    let things = match kind { Prize => 4, Rack => 1 + usize::from(rng.chance(0.4)), Safe => 1, GunSafe => 2 + usize::from(rng.chance(0.3)), Locker | Crate => usize::from(rng.chance(0.22)), Wardrobe | Toolbox | Trunk | Bag | Suitcase => usize::from(rng.chance(0.13)),
        // Nobody keeps a gun with the milk.
        Fridge | Cabinet | Pump | Vending | Engine => 0, _ => usize::from(rng.chance(0.045)) };
    for i in 0..things {
        let better = if i == 0 { least } else { Rare::Plain };
        let item = thing(rng, level, luck * (1.0 + l * 0.035), better, match kind { Wardrobe => Some(2), Toolbox => Some(1), Rack | GunSafe => Some(0), PartsRack => Some(4), _ => None });
        out.push(Loot::Item(item));
    }
    // Where guns are kept and mended, there are parts for them.
    let parts = match kind { Prize => 0.8, Rack => 0.6, GunSafe => 0.9, Toolbox => 0.22, Locker => 0.15, Safe => 0.3, _ => 0.0 };
    if rng.chance(parts) { out.push(Loot::Item(thing(rng, level, luck, Rare::Plain, Some(4)))) }
    out
}

/// One gun, blade, plate, core or part for a gun: 0, 1, 2, 3 or 4, or any of them.
pub fn thing(rng: &mut Rng, level: u8, luck: f32, least: Rare, sort: Option<u8>) -> Item {
    let sort = sort.unwrap_or_else(|| { let c = rng.unit(); if c < 0.54 { 0 } else if c < 0.70 { 1 } else if c < 0.82 { 2 } else if c < 0.88 { 3 } else { 4 } });
    // No part is better than EPIC.
    let sort = if least > Rare::Great && sort > 3 { 0 } else { sort };
    let level = (i32::from(level) + rng.below(3) as i32 - 1).max(1) as u8;
    match sort {
        0 => { let mut s = GunSeed::roll(rng, level, luck); if s.rare < least { s = GunSeed::of(rng, level, least) } Item::gun(s) }
        1 => { let mut s = BladeSeed::roll(rng, level, luck); s.rare = s.rare.max(least); Item::Blade { seed: s, wear: rng.range(0.0, 0.35) } }
        2 => { let mut s = PlateSeed::roll(rng, level, luck); s.rare = s.rare.max(least); Item::Plate { seed: s, wear: rng.range(0.0, 0.35) } }
        3 => { let mut s = CoreSeed::roll(rng, luck); s.rare = s.rare.max(least); Item::Core { seed: s } }
        _ => { let mut fit = Fit::roll(rng, luck); for _ in 0..12 { if fit.rare() >= least.min(Rare::Great) { break } fit = Fit::roll(rng, luck * 3.0) } Item::Fit { fit, id: rng.next_u64() as u32 } }
    }
}

/// How hard it was to bring one of the great ones down, for what it leaves: the farther out, the harder.
fn how_hard(f: &Foe) -> f32 {
    HARDEST.min(1.0 + 0.05 * f32::from(f.level) + match f.kind { Kind::Crier => 1.4, Kind::Foreman | Kind::Concierge | Kind::Collector | Kind::Locomotive => 0.6, _ => 0.0 })
}
/// Harder than this nothing counts as: what is best has to stay rare.
const HARDEST: f32 = 3.0;

/// A thief with more tokens than this has something better as well.
const RICH: u16 = 60;
/// How many of them carry a map to something that is buried.
const MAPS: f32 = 0.012;

/// How many of something go into so much room.
pub fn fits_in(room: f32, what: Stuff) -> u16 {
    let each = what.facts().kilograms;
    // A hair more, for a boot that is exactly full.
    if each <= 0.0 { u16::MAX } else { ((room + 0.001) / each).clamp(0.0, f32::from(u16::MAX)) as u16 }
}

impl Game {
    /// Lets something fall, a little way off.
    pub fn throw(&mut self, what: Loot, at: Vec3, wide: f32) {
        self.falls(what, at, wide, false);
    }
    /// The same with something that was somebody's: whoever picks it up has not found it.
    pub(super) fn throw_back(&mut self, what: Loot, at: Vec3, wide: f32) {
        self.falls(what, at, wide, true);
    }
    fn falls(&mut self, what: Loot, at: Vec3, wide: f32, had: bool) {
        let id = self.new_id();
        let a = (id % 1000) as f32 * NEXT_WAY + self.rng.range(-0.2, 0.2);
        let out = (THROWN_OUT.0 + THROWN_OUT.1 * wide) * self.rng.range(0.8, 1.2);
        let vel = Vec3::new(a.cos() * out, self.rng.range(2.6, 4.4), a.sin() * out);
        self.tell(Tell::Drop(Drop { id, at, vel, what, had, age: 0.0, rests: false }));
    }

    pub(super) fn open_hold(&mut self, _who: Who, c: IVec2, n: u16, luck: f32) {
        let chunk = self.places.chunk(c);
        let Some(hold) = chunk.holds.get(usize::from(n)).copied() else { return };
        let day = self.day();
        if !self.can_open(c, n) { self.tell_one(_who, Tell::Toast("SOMEBODY WAS HERE FIRST".into())); return }
        self.change(c, |k| { k.opened.insert(n, day); });
        let mut rng = Rng::new(super::world::chunk_seed(chunk.level.into(), c) ^ (u64::from(n) << 20) ^ (u64::from(day / FILLS_AGAIN) << 40) ^ self.rng.next_u64());
        let house = chunk.home(hold.at).map_or(House::House, |h| h.1.sort);
        let mut found = Vec::new();
        // There is something in it for each of them.
        for _ in 0..1 + (self.players() - 1).div_ceil(2) { found.append(&mut find(&mut rng, hold.kind, house, chunk.level, hold.least, luck.clamp(0.5, 4.0))) }
        // Where rounds are kept there are some that fit.
        if matches!(hold.kind, Holds::Locker | Holds::Rack | Holds::GunSafe | Holds::Crate | Holds::Drawers | Holds::Safe) && let Some((what, n)) = self.wanted_rounds(&mut rng) { found.push(Loot::Heap(heap(what, (n * rng.range(1.0, 1.8)) as u16))) }
        self.tell(Tell::Cue { cue: Cue::Chest, at: hold.at });
        self.did_deed(super::pastime::Deed::Open, 1);
        if found.is_empty() { self.tell_one(_who, Tell::Toast("EMPTY".into())) }
        self.bursts(found, hold.at, self.at_of(_who));
    }

    /// Where somebody is.
    fn at_of(&self, who: Who) -> Vec3 {
        if who == self.me { self.hero.at } else { self.mates.iter().find(|m| m.id == who).map_or(self.hero.at, |m| m.pose.at) }
    }

    /// Everything that was in something comes out of it at once, on the side it was opened from: up, apart from each
    /// other like a hand of cards, and down onto the floor.
    pub(super) fn bursts(&mut self, all: Vec<Loot>, from: Vec3, to: Vec3) {
        let way = (super::body::xz(to - from)).normalize_or(Vec2::Y);
        let far = super::body::xz(to - from).length();
        // From as low as it can, or it would come down on the next counter.
        let high = (from.y + 0.2).min(to.y + POURS_FROM);
        let out = |k: f32| (from + Vec3::new(way.x, 0.0, way.y) * k).with_y(high);
        let free = |k: f32| self.places.blocked(out(k).with_y(to.y + 0.1), DROP_WIDE, POURS_FROM).is_none();
        // Out of the thing itself, or it would lie on top of it; never as far as past whoever stands there.
        let mut k = 0.0;
        while k < (far - 0.3).max(0.0) && !free(k) { k += 0.1 }
        let many = all.len().max(1) as f32;
        for (i, what) in all.into_iter().enumerate() {
            let turn = ((i as f32 + 0.5) / many - 0.5) * FAN.min(many * FAN_EACH) + self.rng.range(-0.08, 0.08);
            // Those side by side do not fly equally far.
            let pace = if i % 2 == 0 { FLIES.0 } else { FLIES.1 } * self.rng.range(0.9, 1.1);
            let go = Vec2::from_angle(turn).rotate(way) * pace;
            let (id, up) = (self.new_id(), self.rng.range(1.9, 2.5));
            self.tell(Tell::Drop(Drop { id, at: out(k), vel: Vec3::new(go.x, up, go.y), what, had: false, age: 0.0, rests: false }));
        }
    }

    /// There may be something in it.
    pub fn can_open(&self, c: IVec2, n: u16) -> bool {
        self.places.changed.get(&c).and_then(|k| k.opened.get(&n)).is_none_or(|d| self.day() >= d + FILLS_AGAIN)
    }

    /// What is left of one of them.
    pub(super) fn leaves(&mut self, f: &Foe) {
        let facts = f.kind.facts();
        let at = f.at + Vec3::Y * 0.7;
        let luck = 1.0 + 0.1 * f32::from(f.level) + if f.twist.is_some() { 1.5 } else { 0.0 };
        let mut rng = self.rng.fork();
        let night = self.omen().map_or(0.0, |n| n.facts().luck);
        let luck = luck + night;
        let share = 1.0 + 0.4 * (self.players() - 1) as f32 + 0.35 * night;
        // What it had taken, all over the street.
        let mut holds = f.mind.holds;
        while holds > 0 { let n = holds.min(u16::max(9, f.mind.holds / 8)); holds -= n; self.throw(Loot::Heap(heap(Stuff::Token, n)), at, 2.6) }
        if f.kind == Kind::Vendor { for w in [Stuff::Syrup, Stuff::Tin, Stuff::Syrup] { self.throw(Loot::Heap(heap(w, 1)), at, 2.2) } }
        if rng.chance(MAPS) { self.finds_map(f.at) }
        let roll = |rng: &mut Rng, p: f32| rng.chance(p * share);
        if facts.threat < 0.7 && !roll(&mut rng, 0.25) { return }
        if roll(&mut rng, 0.55) { let n = rng.range(1.0, 3.0 + facts.threat) as u16; self.throw(Loot::Heap(heap(Stuff::Scrap, n)), at, 1.0) }
        if roll(&mut rng, 0.30) { let n = rng.range(2.0, 6.0 + 3.0 * facts.threat) as u16; self.throw(Loot::Heap(heap(Stuff::Token, n)), at, 1.0) }
        if roll(&mut rng, FOE_ROUNDS) {
            let (what, n) = [(Stuff::Light, 10.0), (Stuff::Light, 12.0), (Stuff::Heavy, 7.0), (Stuff::Shell, 4.0), (Stuff::Cell, 8.0)][rng.below(5)];
            let (what, n) = self.wanted_rounds(&mut rng).unwrap_or((what, n * ROUNDS_MORE));
            self.throw(Loot::Heap(heap(what, (n * rng.range(0.7, 1.4)).ceil() as u16)), at, 1.2);
        }
        if roll(&mut rng, 0.10) { self.throw(Loot::Heap(heap(if rng.chance(0.5) { Stuff::Patch } else { Stuff::Battery }, 1)), at, 1.0) }
        let things = if f.kind == Kind::Crier { CRIER_LEAVES + self.players() - 1 } else if facts.great { 2 + self.players() } else if matches!(f.kind, Kind::Magpie | Kind::PiggyBank | Kind::LostProperty) && f.mind.holds > RICH { 1 } else { usize::from(roll(&mut rng, 0.03 + 0.028 * facts.threat + if f.twist.is_some() { 0.35 } else { 0.0 } + if f.side == Side::Rustler { 0.10 } else { 0.0 })) };
        if f.kind == Kind::Crier {
            for _ in 0..CRIER_EMBERS { self.leaves_ember(at) }
            for _ in 0..8 { self.throw(Loot::Heap(heap(Stuff::Token, CRIER_TOKENS / 8)), at, 3.4) }
        }
        for i in 0..things {
            // One for each of them that is worth the fight.
            let spoils = facts.great && i < self.players();
            let least = if spoils { Rare::spoils(rng.unit(), how_hard(f)).max(if f.kind == Kind::Crier { Rare::Storied } else { Rare::Great }) } else if f.kind == Kind::Crier { Rare::Great } else if facts.great || f.kind == Kind::Magpie { Rare::Fine } else { Rare::Plain };
            // A part is as rare as it is: then it is something else that lies there.
            let item = (0..THINGS_TRIED).map(|_| thing(&mut rng, f.level, luck, least, None)).find(|i| i.rare() >= least).unwrap_or_else(|| thing(&mut rng, f.level, luck, least, None));
            self.throw(Loot::Item(item), at, 1.6);
        }
    }

    /// The same, for the tests.
    #[doc(hidden)]
    pub fn leaves_for_test(&mut self, f: &Foe) { self.leaves(f) }

    /// Most of the time: rounds for a gun somebody here carries, and how many of them at a time.
    fn wanted_rounds(&self, rng: &mut Rng) -> Option<(Stuff, f32)> {
        if !rng.chance(ROUNDS_WANTED) { return None }
        let mine = self.hero.life.guns.iter().flatten().filter_map(|i| if let Item::Gun { seed, .. } = i { Some(*seed) } else { None });
        let all: Vec<Stuff> = mine.chain(self.mates.iter().filter_map(|m| m.pose.gun)).map(|s| s.build().ammo).filter(|a| *a != Stuff::Rocket).collect();
        let what = *rng.pick(&all)?;
        Some((what, match what { Stuff::Light => 17.0, Stuff::Heavy => 12.0, Stuff::Cell => 14.0, _ => 7.0 }))
    }

    /// Puts heaps into the bag. What there is no room for lies at their feet, and that is said: nothing
    /// anybody has paid for or won is ever simply gone.
    pub(super) fn pockets(&mut self, all: &[Heap]) {
        let over: Vec<Heap> = all.iter().filter_map(|h| { let left = self.hero.life.bag.put(*h); (left > 0).then(|| heap(h.what, left)) }).collect();
        let Some(first) = over.first() else { return };
        self.toast(format!("NO ROOM FOR {}. IT LIES AT YOUR FEET.", first.what.name()));
        let until = self.steps + (SAYS_FULL_EVERY / STEP) as u64;
        self.no_room.retain(|n| !over.iter().any(|h| h.what == n.0));
        self.no_room.extend(over.iter().map(|h| (h.what, until)));
        let at = self.hero.at;
        self.ask(Ask::Leave { at, heaps: over });
    }

    /// Says why something is not picked up, once for each kind in a while.
    fn no_room_for(&mut self, what: Stuff) {
        if self.no_room.iter().any(|(s, until)| *s == what && self.steps < *until) { return }
        self.no_room.retain(|n| n.0 != what);
        self.no_room.push((what, self.steps + (SAYS_FULL_EVERY / STEP) as u64));
        self.toast(format!("YOU CANNOT CARRY MORE {}", what.name()));
        self.cue(Cue::Deny);
    }

    pub(super) fn drops_step(&mut self, dt: f32) {
        let me = self.hero.at + Vec3::Y * 0.6;
        let can = self.hero.down.is_none();
        let (mut grabs, mut full) = (Vec::new(), None);
        let mut drops = std::mem::take(&mut self.drops);
        for d in &mut drops {
            d.age += dt;
            let far = d.at.distance(me);
            if let (Loot::Heap(h), true) = (d.what, can && d.age > LIES_FIRST && (d.rests || d.age > LIES_FIRST * 2.0) && far < COMES) {
                // Only what there is room for.
                if self.hero.life.bag.room(h.what) > 0 {
                    d.at += (me - d.at) * (1.0 - (-9.0 * dt).exp());
                    // It is on its way. Should nobody hand it over, it lies there again after that.
                    if far < 0.7 { grabs.push(d.id); d.age = -ON_ITS_WAY }
                    continue;
                }
                if far < AT_FEET { full = Some(h.what) }
            }
            // Where the land is not in memory there is no ground: it would fall through the hill.
            if d.rests || self.places.at(d.at).is_none() { continue }
            d.vel.y -= 13.0 * dt;
            let (at, hit) = self.places.walk(d.at, glam::Vec2::new(d.vel.x, d.vel.z) * dt, DROP_WIDE, 0.2, 0.05);
            if hit.is_some() { d.vel.x *= -0.4; d.vel.z *= -0.4 }
            d.at.x = at.x;
            d.at.z = at.z;
            d.at.y += d.vel.y * dt;
            let floor = self.places.support(Vec3::new(d.at.x, d.at.y.max(at.y), d.at.z), 0.1, 0.3) + 0.12;
            if d.at.y <= floor && d.vel.y < 0.0 {
                d.at.y = floor;
                d.vel = Vec3::new(d.vel.x * 0.5, -d.vel.y * 0.35, d.vel.z * 0.5);
                if d.vel.length() < 0.8 { d.rests = true; d.vel = Vec3::ZERO }
            }
        }
        self.slide_apart(&mut drops, dt);
        drops.append(&mut self.drops);
        self.drops = drops;
        for id in grabs { self.ask(Ask::Grab { id }) }
        if let Some(what) = full { self.no_room_for(what) }
        if self.keeps && self.steps.is_multiple_of(300) {
            // What the sun left behind does not go anywhere: there are only so many of them.
            let stays = |d: &Drop| matches!(d.what, Loot::Heap(h) if h.what == Stuff::Ember);
            let old: Vec<u32> = self.drops.iter().filter(|d| d.age > LASTS && !stays(d)).map(|d| d.id).collect();
            for id in old { self.tell(Tell::Gone(id)) }
        }
        let _ = STEP;
    }

    /// Nothing lies on top of something else for long: what has come down too near to another slides away from it, so that
    /// each can be seen and taken by itself.
    fn slide_apart(&self, drops: &mut [Drop], dt: f32) {
        for n in 0..drops.len() {
            let d = drops[n];
            if !d.rests || !(0.0..SETTLES_WITHIN).contains(&d.age) { continue }
            let mut away = Vec2::ZERO;
            for (k, o) in drops.iter().enumerate() {
                if k == n || !o.is_there() || (o.at.y - d.at.y).abs() > 0.5 { continue }
                let gap = if matches!((d.what, o.what), (Loot::Item(_), Loot::Item(_))) { APART } else { APART_HEAPS };
                let v = super::body::xz(d.at - o.at);
                if v.length() < gap { away += v.normalize_or(Vec2::from_angle(d.id as f32 * NEXT_WAY)) * (1.0 - v.length() / gap) }
            }
            if away.length() < 0.02 { continue }
            let (at, _) = self.places.walk(d.at, away.normalize() * SLIDES_APART * dt, DROP_WIDE, 0.2, 0.05);
            let floor = self.places.support(Vec3::new(at.x, d.at.y, at.z), 0.1, 0.3) + 0.12;
            // Not down a stair, nor off the edge of a roof.
            if (floor - d.at.y).abs() < SLIDES_DOWN { drops[n].at = Vec3::new(at.x, floor, at.z) }
        }
    }

    /// Takes something into the bag. Only what was found is more for a magpie: else whatever is put away
    /// and taken out again would grow.
    pub(super) fn got(&mut self, l: Loot, came: Came) {
        let mut shown = l;
        match l {
            Loot::Heap(h) => {
                let more = if came == Came::Found && matches!(h.what.facts().sort, Sort::Ammo | Sort::Money) { 1.0 + MAGPIE_MORE * self.hero.perk(Perk::Magpie) } else { 1.0 };
                let h = heap(h.what, (f32::from(h.many) * more).round() as u16);
                shown = Loot::Heap(h);
                self.pockets(&[h]);
                self.cue(if h.what == Stuff::Token { Cue::Coin } else { Cue::Pick });
                if came != Came::Back { self.learn(Skill::Scavenging, 0.4) }
            }
            Loot::Item(i) => {
                self.hero.life.bag.items.push(i);
                self.cue(match i.rare() { r if r >= Rare::Storied => Cue::Storied, Rare::Fine | Rare::Great => Cue::Rare, _ => Cue::Pick });
                if came != Came::Back { self.learn(Skill::Scavenging, 2.0) }
                if came != Came::Back && i.rare() >= Rare::Great && !self.mates.is_empty() { let words = format!("{} FOUND {}", self.hero.life.name, i.name()); self.ask(Ask::Tell { words }) }
                if !self.grant(i) { self.wear_if_empty() }
            }
        }
        self.news.push(News::Got(shown));
    }

    /// Rounds a quartermaster finds are found for everybody near, as well: half as many for each.
    pub(super) fn shares_rounds(&mut self, who: Who, l: Loot) {
        let Loot::Heap(h) = l else { return };
        let shares = if who == self.me { self.hero.perk(Perk::Quartermaster) > 0.0 } else { self.mates.iter().any(|m| m.id == who && m.pose.shares) };
        if !shares || h.what.facts().sort != Sort::Ammo { return }
        let (at, half) = (self.of(who), heap(h.what, (h.many / 2).max(1)));
        let near: Vec<Who> = self.mates.iter().map(|m| m.id).chain([self.me]).filter(|m| *m != who && self.of(*m).distance(at) < SHARES_WITHIN).collect();
        for m in near { self.tell_one(m, Tell::Rounds(half)) }
    }

    /// The first gun one finds is taken in hand, and the first coat put on.
    fn wear_if_empty(&mut self) {
        let l = &mut self.hero.life;
        let Some(i) = l.bag.items.last().copied() else { return };
        match i {
            Item::Gun { .. } if l.guns.iter().any(Option::is_none) => { let hand = usize::from(l.guns[1].is_none()); l.guns[hand] = Some(i); l.bag.items.pop(); }
            Item::Plate { .. } if l.plate.is_none() => { l.plate = Some(i); l.bag.items.pop(); }
            Item::Core { .. } if l.core.is_none() => { l.core = Some(i); l.bag.items.pop(); }
            _ => return,
        }
        self.hero.dress();
        self.hero.guard = self.hero.guard_most();
    }

    // ---- What is kept for everybody ----

    fn keep(&mut self, k: Keep) -> Option<(&mut Vec<u16>, &mut Vec<Item>)> {
        match k {
            Keep::Stash => Some((&mut self.stash.0, &mut self.stash.1)),
            Keep::Boot(id) => self.cars.iter_mut().find(|c| c.id == id).map(|c| { c.used = true; (&mut c.heaps, &mut c.items) }),
            Keep::Chest(..) => None,
        }
    }

    pub(super) fn with_keep(&mut self, k: Keep, how: impl FnOnce(&mut Vec<u16>, &mut Vec<Item>)) {
        if let Keep::Chest(c, id) = k {
            self.change(c, |k| if let Some(p) = k.placed.iter_mut().find(|p| p.id == id) {
                let mut heaps = vec![0; KINDS];
                for h in &p.heaps { heaps[h.what as usize] += h.many }
                how(&mut heaps, &mut p.items);
                p.heaps = Stuff::ALL.iter().filter(|s| heaps[**s as usize] > 0).map(|s| heap(*s, heaps[*s as usize])).collect();
            });
        } else {
            if let Some((h, i)) = self.keep(k) { h.resize(KINDS, 0); how(h, i) }
            match k { Keep::Boot(id) => self.show_car(id), _ => if !self.mates.is_empty() { let s = self.stash.clone(); self.told.push((None, Tell::Keep(Keep::Stash, s.0, s.1))) } }
        }
    }

    pub(super) fn store(&mut self, who: Who, k: Keep, h: Option<Heap>, item: Option<Item>) {
        // What finds no place, for the chest is full or gone, goes back to whoever brought it.
        let (mut over, mut out) = (h, item);
        // A car carries what it can carry. What weighs nothing always finds a place.
        let room = self.boot_room(k);
        let (h, item) = (h.map(|h| heap(h.what, h.many.min(fits_in(room, h.what)))), item.filter(|i| i.kilograms() <= room));
        let brought = over.map_or(0, |h| h.many);
        self.with_keep(k, |heaps, items| {
            if let Some(h) = h {
                let slot = &mut heaps[h.what as usize];
                let goes_in = h.many.min(u16::MAX - *slot);
                *slot += goes_in;
                over = (goes_in < brought).then(|| heap(h.what, brought - goes_in));
            }
            if let Some(i) = item && items.len() < CHEST_HOLDS { items.push(i); out = None }
        });
        let back: Vec<Loot> = over.map(Loot::Heap).into_iter().chain(out.map(Loot::Item)).collect();
        self.gives_back(who, back);
    }

    /// Kilograms that still go into the boot of a car. Chests have no end to them.
    pub fn boot_room(&self, k: Keep) -> f32 {
        let Keep::Boot(id) = k else { return f32::MAX };
        self.cars.iter().find(|c| c.id == id).map_or(0.0, |c| (c.kind.facts().boot - c.carries()).max(0.0))
    }

    /// What somebody held out and nobody could take is theirs again.
    pub(super) fn gives_back(&mut self, who: Who, all: Vec<Loot>) {
        if all.is_empty() { return }
        for l in all { self.tell_one(who, Tell::Back(l)) }
        self.tell_one(who, Tell::Toast("NO ROOM FOR THAT. YOU HAVE IT BACK.".into()));
    }

    pub(super) fn fetch(&mut self, who: Who, k: Keep, h: Option<Heap>, item: Option<Item>) {
        let mut give = Vec::new();
        self.with_keep(k, |heaps, items| {
            if let Some(h) = h { let n = heaps[h.what as usize].min(h.many); if n > 0 { heaps[h.what as usize] -= n; give.push(Loot::Heap(heap(h.what, n))) } }
            if let Some(i) = item && let Some(n) = items.iter().position(|o| *o == i) { items.remove(n); give.push(Loot::Item(i)) }
        });
        for g in give { self.tell_one(who, Tell::Back(g)) }
    }

    pub(super) fn boxed(&mut self, k: Keep, heaps: Vec<u16>, items: Vec<Item>) {
        if k == Keep::Stash { self.stash = (heaps, items) }
    }

    /// What is in one of them.
    pub fn kept(&self, k: Keep) -> (Vec<u16>, Vec<Item>) {
        let mut heaps = vec![0; KINDS];
        match k {
            Keep::Stash => { let mut h = self.stash.0.clone(); h.resize(KINDS, 0); (h, self.stash.1.clone()) }
            Keep::Boot(id) => self.boot(id).map_or((heaps, Vec::new()), |b| { let mut h = b.0.to_vec(); h.resize(KINDS, 0); (h, b.1.to_vec()) }),
            Keep::Chest(c, id) => {
                let Some(p) = self.places.changed.get(&c).and_then(|k| k.placed.iter().find(|p| p.id == id)) else { return (heaps, Vec::new()) };
                for h in &p.heaps { heaps[h.what as usize] += h.many }
                (heaps, p.items.clone())
            }
        }
    }

    /// Something out of a place that is this far out.
    /// A gun of at least that kind for each of them, which lies there.
    pub(super) fn arms_all(&mut self, at: Vec3, least: Rare) {
        let level = level_at(super::body::xz(at)).max(self.party_level());
        let mut rng = self.rng.fork();
        for _ in 0..self.players() { let t = thing(&mut rng, level, 2.0, least, Some(0)); self.throw(Loot::Item(t), at + Vec3::Y, 1.8) }
    }
    pub fn reward(&mut self, at: Vec3, things: usize, least: Rare) {
        let level = level_at(super::body::xz(at)).max(1);
        let mut rng = self.rng.fork();
        for i in 0..things { let t = thing(&mut rng, level, 2.0, if i == 0 { least } else { Rare::Plain }, None); self.throw(Loot::Item(t), at + Vec3::Y, 1.6) }
        let n = (rng.range(18.0, 40.0) * (1.0 + 0.1 * f32::from(level))) as u16;
        self.throw(Loot::Heap(heap(Stuff::Token, n)), at + Vec3::Y, 1.4);
        let (what, n) = [(Stuff::Light, 24), (Stuff::Heavy, 16), (Stuff::Shell, 10), (Stuff::Fuel, 15), (Stuff::Patch, 2)][rng.below(5)];
        self.throw(Loot::Heap(heap(what, n)), at + Vec3::Y, 1.4);
    }
}
