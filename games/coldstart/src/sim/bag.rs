//! What somebody carries.

use crate::data::{
    blades::BladeSeed,
    fits::Fit,
    guns::GunSeed,
    stuff::{Heap, KINDS, Rare, Sort, Stuff},
    worn::{CoreSeed, PlateSeed},
};
use serde::{Deserialize, Serialize};

/// One thing that is not like any other.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Item {
    /// `loaded` is how many rounds are in it.
    Gun { seed: GunSeed, loaded: u16, wear: f32 },
    Blade { seed: BladeSeed, wear: f32 },
    Plate { seed: PlateSeed, wear: f32 },
    Core { seed: CoreSeed },
    /// A part for a gun. `id` tells two of the same from each other.
    Fit { fit: Fit, id: u32 },
}

/// `wear` runs from 0, as new, to 1, when it does half of what it should.
pub const WORN_OUT: f32 = 1.0;

impl Item {
    pub fn gun(seed: GunSeed) -> Self {
        Self::Gun { seed, loaded: seed.build().stats.mag, wear: 0.0 }
    }
    pub fn rare(&self) -> Rare {
        match self { Item::Gun { seed, .. } => seed.rare, Item::Blade { seed, .. } => seed.rare, Item::Plate { seed, .. } => seed.rare, Item::Core { seed } => seed.rare, Item::Fit { fit, .. } => fit.rare() }
    }
    pub fn level(&self) -> u8 {
        match self { Item::Gun { seed, .. } => seed.level, Item::Blade { seed, .. } => seed.level, Item::Plate { seed, .. } => seed.level, Item::Core { .. } | Item::Fit { .. } => 1 }
    }
    pub fn name(&self) -> String {
        match self { Item::Gun { seed, .. } => seed.build().name, Item::Blade { seed, .. } => seed.build().name, Item::Plate { seed, .. } => seed.build().name, Item::Core { seed } => seed.build().name, Item::Fit { fit, .. } => fit.name().into() }
    }
    /// The same for one thing as long as it is that thing, however worn or empty it is.
    pub fn tag(&self) -> u64 {
        let (sort, seed, rare, level) = match self { Item::Gun { seed, .. } => (1, u64::from(seed.seed), seed.rare, seed.level), Item::Blade { seed, .. } => (2, u64::from(seed.seed), seed.rare, seed.level), Item::Plate { seed, .. } => (3, u64::from(seed.seed), seed.rare, seed.level), Item::Core { seed } => (4, u64::from(seed.seed), seed.rare, 0), Item::Fit { fit, id } => (5, u64::from(*id) | u64::from(fit.place) << 40 | u64::from(fit.which) << 32, fit.rare(), 0) };
        seed ^ (sort << 60) ^ ((rare as u64) << 56) ^ (u64::from(level) << 48)
    }
    /// The same for two things as long as they look the same.
    pub fn look(&self) -> u64 {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut h = DefaultHasher::new();
        match self { Item::Gun { seed, .. } => seed.hash(&mut h), Item::Fit { fit, .. } => (5, fit).hash(&mut h), _ => self.tag().hash(&mut h) }
        h.finish()
    }
    pub fn kilograms(&self) -> f32 {
        match self {
            Item::Gun { seed, .. } => [0.6, 0.7, 1.3, 1.8, 1.7, 1.7, 1.8, 1.6, 2.6, 3.8, 3.0][seed.kind as usize],
            Item::Blade { seed, .. } => [0.9, 0.7, 0.7, 1.5, 2.6, 0.9, 1.0, 0.2, 0.8, 0.5][seed.kind as usize],
            Item::Plate { .. } => 1.8,
            Item::Core { .. } | Item::Fit { .. } => 0.1,
        }
    }
    pub fn worth(&self) -> u32 {
        // What hangs on a gun is worth the same on it and off it, so nothing is won by taking it off.
        let hung = if let Item::Gun { seed, .. } = self { seed.build().hung().map(Fit::worth).sum() } else { 0 };
        let whole = match self { Item::Gun { seed, .. } => seed.build().worth(), Item::Blade { seed, .. } => seed.build().worth(), Item::Plate { seed, .. } => 16 + u32::from(seed.level) * 5 * (1 + seed.rare as u32), Item::Core { seed } => 60 * (1 + seed.rare as u32), Item::Fit { fit, .. } => fit.worth() };
        (whole as f32 * (1.0 - 0.5 * self.wear())) as u32 + hung
    }
    pub fn wear(&self) -> f32 {
        match self { Item::Gun { wear, .. } | Item::Blade { wear, .. } | Item::Plate { wear, .. } => *wear, Item::Core { .. } | Item::Fit { .. } => 0.0 }
    }
    /// Brings what is counted in it to where it can be: it may come from a file, or from a stranger.
    pub fn put_right(&mut self) {
        if let Some(w) = self.wear_mut() { *w = if w.is_finite() { w.clamp(0.0, WORN_OUT) } else { 0.0 } }
        if let Item::Gun { seed, loaded, .. } = self { *loaded = (*loaded).min(seed.build().stats.mag) }
    }
    pub fn wear_mut(&mut self) -> Option<&mut f32> {
        match self { Item::Gun { wear, .. } | Item::Blade { wear, .. } | Item::Plate { wear, .. } => Some(wear), Item::Core { .. } | Item::Fit { .. } => None }
    }
    /// What is left of it when it is taken apart.
    pub fn scrap(&self) -> Vec<Heap> {
        let (r, heap) = (self.rare() as u16, crate::data::stuff::heap);
        match self {
            Item::Gun { .. } => vec![heap(Stuff::Scrap, 5 + 3 * r), heap(Stuff::Wire, 1 + r), heap(Stuff::Parts, r / 2 + 1)],
            Item::Blade { .. } => vec![heap(Stuff::Scrap, 4 + 2 * r)],
            Item::Plate { .. } => vec![heap(Stuff::Scrap, 4 + 2 * r), heap(Stuff::Cloth, 2 + r)],
            Item::Core { .. } => vec![heap(Stuff::Wire, 3), heap(Stuff::Battery, 1 + r)],
            Item::Fit { .. } => vec![heap(Stuff::Scrap, 2 + r)],
        }
    }
}

/// Everything on somebody.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Bag {
    pub heaps: Vec<u16>,
    pub items: Vec<Item>,
    /// What is not to be sold or taken apart, and what may go.
    pub kept: Vec<u64>,
    pub junk: Vec<u64>,
}

/// The most of one kind of round that can be carried, and of anything else.
fn most(what: Stuff) -> u16 {
    match what.facts().sort { Sort::Ammo => match what { Stuff::Rocket => 30, Stuff::Shell => 250, _ => 999 }, Sort::Money => 9999, Sort::Sun => super::ember::CARRIES, Sort::Material => 999, _ => 99 }
}

/// From how many things on nothing more is picked up; and how many a life may have that was written
/// before there was an end to it.
const THINGS: usize = 300;
pub(super) const THINGS_EVER: usize = 4000;

/// Kilograms anybody can carry.
pub const CARRY: f32 = 120.0;

/// How the things in a bag are laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Order { Newest, Best, Kind, Worth }
impl Order {
    pub fn name(self) -> &'static str { ["NEWEST", "BEST", "KIND", "WORTH"][self as usize] }
    pub fn next(self) -> Self { [Order::Best, Order::Kind, Order::Worth, Order::Newest][self as usize] }
}

impl Bag {
    pub fn is_kept(&self, i: &Item) -> bool { self.kept.contains(&i.tag()) }
    pub fn is_junk(&self, i: &Item) -> bool { self.junk.contains(&i.tag()) }
    /// Nothing, then kept, then junk, then nothing again.
    pub fn mark_next(&mut self, n: usize) {
        let Some(t) = self.items.get(n).map(Item::tag) else { return };
        if self.kept.contains(&t) { self.kept.retain(|k| *k != t); self.junk.push(t) } else if self.junk.contains(&t) { self.junk.retain(|k| *k != t) } else { self.kept.push(t) }
    }
    /// Lays them out; what was found last is last in the bag, so that is shown the other way round.
    pub fn sort(&mut self, by: Order) {
        let sort = |i: &Item| match i { Item::Gun { seed, .. } => (0, seed.kind as u8), Item::Blade { seed, .. } => (1, seed.kind as u8), Item::Plate { .. } => (2, 0), Item::Core { .. } => (3, 0), Item::Fit { fit, .. } => (4, fit.place) };
        match by {
            Order::Newest => self.items.reverse(),
            Order::Best => self.items.sort_by_key(|i| std::cmp::Reverse((i.rare() as u8, i.level()))),
            Order::Kind => self.items.sort_by_key(|i| (sort(i), std::cmp::Reverse((i.rare() as u8, i.level())))),
            Order::Worth => self.items.sort_by_key(|i| std::cmp::Reverse(i.worth())),
        }
    }
    pub fn new() -> Self {
        Self { heaps: vec![0; KINDS], items: Vec::new(), kept: Vec::new(), junk: Vec::new() }
    }
    pub fn has(&self, what: Stuff) -> u16 {
        self.heaps.get(what as usize).copied().unwrap_or(0)
    }
    /// How much more of it there is room for.
    pub fn room(&self, what: Stuff) -> u16 {
        most(what).saturating_sub(self.has(what))
    }
    /// Whether no more things can be picked up.
    pub fn is_full(&self) -> bool {
        self.items.len() >= THINGS
    }
    /// Puts back what was somebody's already, whether there is room for it or not.
    pub fn put_back(&mut self, heap: Heap) {
        if self.heaps.len() < KINDS { self.heaps.resize(KINDS, 0) }
        let slot = &mut self.heaps[heap.what as usize];
        *slot = slot.saturating_add(heap.many);
    }
    /// Puts it in, and returns how much did not fit.
    pub fn put(&mut self, heap: Heap) -> u16 {
        self.heaps.resize(KINDS, 0);
        let slot = &mut self.heaps[heap.what as usize];
        let room = most(heap.what).saturating_sub(*slot).min(heap.many);
        *slot += room;
        heap.many - room
    }
    pub fn afford(&self, cost: &[Heap]) -> bool {
        cost.iter().all(|h| self.has(h.what) >= h.many)
    }
    /// Takes all of it, or nothing.
    pub fn pay(&mut self, cost: &[Heap]) -> bool {
        if !self.afford(cost) {
            return false;
        }
        for h in cost {
            // A bag that was written before there was such a thing has no place for it.
            if let Some(n) = self.heaps.get_mut(h.what as usize) { *n -= h.many }
        }
        true
    }
    pub fn kilograms(&self) -> f32 {
        Stuff::ALL.iter().map(|s| f32::from(self.has(*s)) * s.facts().kilograms).sum::<f32>() + self.items.iter().map(Item::kilograms).sum::<f32>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::stuff::heap;

    #[test]
    fn paying_is_all_or_nothing() {
        let mut b = Bag::new();
        assert_eq!(b.put(heap(Stuff::Wood, 5)), 0);
        assert!(!b.pay(&[heap(Stuff::Wood, 3), heap(Stuff::Scrap, 1)]));
        assert_eq!(b.has(Stuff::Wood), 5);
        assert!(b.pay(&[heap(Stuff::Wood, 3)]));
        assert_eq!(b.has(Stuff::Wood), 2);
        assert_eq!(b.put(heap(Stuff::Rocket, 35)), 5);
    }
}
