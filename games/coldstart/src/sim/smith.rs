//! Working on guns: hanging parts on them and taking them off, paint and charms. A part is always in
//! one place, on a gun or in the bag, and never lost or there twice.

use super::{bag::Item, body::Hand, deeds::Slot, game::Game};
use crate::data::{
    cues::Cue,
    fits::{CHARMS, COATS, Fit},
    guns::{Gun, GunSeed},
    skills::Skill,
    stuff::heap,
};
use oz_core::arsenal::SLOT_COUNT;

/// What is learned by hanging a part on a gun.
const LEARNED: f32 = 1.5;

/// A part in the bag that goes on a gun, or one that is yet to be found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Choice {
    pub fit: Fit,
    /// Where on the gun's own list that is.
    pub at: u8,
    /// Where one lies in the bag, and how many of them there are.
    pub have: Option<usize>,
    pub many: usize,
}

impl GunSeed {
    /// The same gun with this in that place, or with nothing there.
    pub fn with(self, place: usize, at: u8) -> Self {
        Self { worked: self.worked.with(&self.build(), place, at), ..self }
    }
}

impl Game {
    /// The gun there, if it is one.
    pub fn gun_at(&self, s: Slot) -> Option<Gun> {
        if let Some(Item::Gun { seed, .. }) = self.worn(s) { Some(seed.build()) } else { None }
    }

    /// Everything that could hang there: what is in the bag first, then what nobody has found yet.
    pub fn choices(&self, g: &Gun, place: usize) -> Vec<Choice> {
        let bag = &self.hero.life.bag.items;
        let mut all: Vec<Choice> = Fit::all().filter(|f| usize::from(f.place) == place).filter_map(|fit| {
            let at = fit.on(&g.def)?;
            let is = |i: &Item| matches!(i, Item::Fit { fit: f, .. } if *f == fit);
            Some(Choice { fit, at, have: bag.iter().position(is), many: bag.iter().filter(|i| is(i)).count() })
        }).filter(|c| c.at != g.parts[place]).collect();
        all.sort_by_key(|c| c.have.is_none());
        all
    }
    /// How many parts in the bag would go there.
    pub fn spare(&self, g: &Gun, place: usize) -> usize {
        self.hero.life.bag.items.iter().filter(|i| matches!(i, Item::Fit { fit, .. } if usize::from(fit.place) == place && fit.on(&g.def).is_some_and(|at| at != g.parts[place]))).count()
    }

    /// Puts what was made of a gun in its place, with no more rounds in it than go in.
    fn reworked(&mut self, s: Slot, seed: GunSeed) {
        let gun = seed.build();
        let mut over = 0;
        if let Some(Item::Gun { seed: was, loaded, .. }) = self.worn_mut(s) {
            *was = seed;
            over = loaded.saturating_sub(gun.stats.mag);
            *loaded -= over;
        }
        if over > 0 { self.pockets(&[heap(gun.ammo, over)]) }
        self.hero.dress();
        if matches!((s, self.hero.life.hand), (Slot::Gun(n), Hand::Gun(h)) if n == h) { (self.hero.arms.reload, self.hero.arms.burst) = (None, 0) }
    }
    fn put_by(&mut self, fit: Fit) {
        let id = self.rng.next_u64() as u32;
        self.hero.life.bag.items.push(Item::Fit { fit, id });
    }

    /// Hangs a part from the bag on a gun; what was there goes into the bag. Says where the gun is after
    /// that, for one that lies in the bag itself moves up when something before it is gone.
    pub fn hang(&mut self, s: Slot, part: usize) -> Option<Slot> {
        let g = self.gun_at(s)?;
        let Some(Item::Fit { fit, .. }) = self.hero.life.bag.items.get(part).copied() else { return None };
        let Some(at) = fit.on(&g.def) else { self.cue(Cue::Deny); return None };
        let place = usize::from(fit.place);
        self.hero.life.bag.items.remove(part);
        let s = match s { Slot::Bag(n) if n > part => Slot::Bag(n - 1), s => s };
        if let Some(old) = Fit::off(&g.def, place, g.parts[place]) { self.put_by(old) }
        self.reworked(s, g.seed.with(place, at));
        self.learn(Skill::Craft, LEARNED);
        self.cue(Cue::Rack);
        Some(s)
    }
    /// Takes off what hangs there.
    pub fn unhang(&mut self, s: Slot, place: usize) -> bool {
        let Some(g) = self.gun_at(s) else { return false };
        let Some(old) = g.parts.get(place).and_then(|at| Fit::off(&g.def, place, *at)) else { self.cue(Cue::Deny); return false };
        self.put_by(old);
        self.reworked(s, g.seed.with(place, 0));
        self.cue(Cue::MagOut);
        true
    }
    /// Takes everything off that can come off.
    pub fn strip(&mut self, s: Slot) {
        let off = (0..SLOT_COUNT).filter(|p| self.gun_at(s).is_some_and(|g| g.parts[*p] != 0) && self.unhang(s, *p)).count();
        if off > 0 { self.toast(format!("{off} PARTS OFF IT")) }
    }
    /// Paints a gun.
    pub fn paint_gun(&mut self, s: Slot, coat: u8) -> bool {
        let level = self.hero.life.level;
        if COATS.get(usize::from(coat)).is_none_or(|c| c.level > level) { self.cue(Cue::Deny); return false }
        let Some(mut seed) = self.gun_at(s).map(|g| g.seed) else { return false };
        seed.worked.coat = coat;
        self.reworked(s, seed);
        self.cue(Cue::Hush);
        true
    }
    /// Hangs a charm on a gun.
    pub fn charm_gun(&mut self, s: Slot, charm: u8) -> bool {
        let level = self.hero.life.level;
        if CHARMS.get(usize::from(charm)).is_none_or(|c| c.1 > level) { self.cue(Cue::Deny); return false }
        let Some(mut seed) = self.gun_at(s).map(|g| g.seed) else { return false };
        seed.worked.charm = charm;
        self.reworked(s, seed);
        self.cue(Cue::Ding);
        true
    }
    /// The gun a part goes on: the one in hand if it does, or the other one.
    pub fn gun_for(&self, fit: Fit) -> Option<Slot> {
        let hand = if let Hand::Gun(n) = self.hero.life.hand { n } else { 0 };
        [hand, 1 - hand.min(1)].into_iter().map(Slot::Gun).find(|s| self.gun_at(*s).is_some_and(|g| fit.on(&g.def).is_some()))
    }
}
