//! Changing what is in hand, quickly: for something out of the bag, or for what lies on the ground.

use crate::data::cues::Cue;
use super::{
    Game,
    bag::Item,
    body::{Do, Hand},
    deeds::Slot,
    game::{Ask, STEP},
};

/// Seconds the wish to change for something that lies there is remembered: until it has come over the wire.
const WISH_SECONDS: f32 = 3.0;
/// Seconds a blow may last that has to be over before something else is in hand.
const BLOW_SECONDS: f32 = 1.5;

/// What is to be put on as soon as it is in the bag, where, and until which step.
pub(super) type Wish = Option<(Item, Slot, u64)>;
/// What is to be in hand as soon as the blow is over, and until which step.
pub(super) type Next = Option<(Item, u64)>;

impl Game {
    /// The hand a gun would go into: the one that is empty, or the one in use.
    pub fn free_hand(&self) -> u8 {
        let l = &self.hero.life;
        match l.hand {
            _ if l.guns[0].is_none() => 0,
            _ if l.guns[1].is_none() => 1,
            Hand::Gun(n) => n,
            Hand::Blade => 0,
        }
    }

    /// Where something is worn or held, if it is anything that is.
    pub fn place_of(&self, i: &Item) -> Option<Slot> {
        match i {
            Item::Gun { .. } => Some(Slot::Gun(self.free_hand())),
            Item::Blade { .. } => Some(Slot::Blade),
            Item::Plate { .. } => Some(Slot::Plate),
            Item::Core { .. } => Some(Slot::Core),
            Item::Fit { .. } => None,
        }
    }

    /// Takes a gun or a blade in hand: one that is worn, or one out of the bag, for which the one it
    /// takes the place of goes in there. Whether that was possible.
    pub fn take_in_hand(&mut self, s: Slot) -> bool {
        let Some(i) = self.worn(s).copied() else { return false };
        if self.hero.down.is_some() { return false }
        // What is in hand already is not taken again: it would only stop being loaded.
        if s == match self.hero.life.hand { Hand::Gun(n) => Slot::Gun(n), Hand::Blade => Slot::Blade } { return true }
        // First the blow, then the change: what was chosen is not forgotten.
        if matches!(self.hero.now, Do::Strike { landed: false, .. }) { self.next_hand = Some((i, self.steps + (BLOW_SECONDS / STEP) as u64)); return true }
        let to = match (s, self.worn(s)) {
            (Slot::Bag(n), Some(Item::Gun { .. })) => { let hand = self.free_hand(); self.wear(n, hand); Hand::Gun(hand) }
            (Slot::Bag(n), Some(Item::Blade { .. })) => { self.wear(n, 0); Hand::Blade }
            (Slot::Gun(n), _) => Hand::Gun(n),
            (Slot::Blade, _) => Hand::Blade,
            _ => return false,
        };
        self.draw(to);
        true
    }

    /// What was chosen in the middle of a blow is taken once that is over. And what was wished for and has
    /// not come by now, somebody else has.
    pub(super) fn hand_step(&mut self) {
        if let Some((i, until)) = self.next_hand && !matches!(self.hero.now, Do::Strike { landed: false, .. }) {
            self.next_hand = None;
            let slot = [Slot::Gun(0), Slot::Gun(1), Slot::Blade].into_iter().chain((0..self.hero.life.bag.items.len()).map(Slot::Bag)).find(|s| self.worn(*s).is_some_and(|o| o.tag() == i.tag()));
            if self.steps <= until && let Some(s) = slot { self.take_in_hand(s); }
        }
        if self.wish.is_some_and(|w| self.steps > w.2) { self.wish = None; self.toast("YOU DID NOT GET IT"); self.cue(Cue::Deny) }
    }

    /// Whether something can be worn or held there.
    pub fn goes_in(i: &Item, s: Slot) -> bool {
        matches!((i, s), (Item::Gun { .. }, Slot::Gun(_)) | (Item::Blade { .. }, Slot::Blade) | (Item::Plate { .. }, Slot::Plate) | (Item::Core { .. }, Slot::Core))
    }

    /// Puts something from one place into another: out of the bag into a place of its kind, one gun in
    /// the other's place, or with `to` a place in the bag, off again. Whether that was possible.
    pub fn put_item(&mut self, from: Slot, to: Slot) -> bool {
        let Some(i) = self.worn(from).copied() else { return false };
        match (from, to) {
            (Slot::Bag(n), _) if Self::goes_in(&i, to) => self.wear(n, if let Slot::Gun(hand) = to { hand } else { 0 }),
            (Slot::Gun(a), Slot::Gun(b)) if a != b && usize::from(a.max(b)) < self.hero.life.guns.len() => {
                self.hero.life.guns.swap(usize::from(a), usize::from(b));
                self.hero.arms.other_gun();
                self.hero.dress();
            }
            (Slot::Bag(_) | Slot::Blade, _) | (_, Slot::Gun(_) | Slot::Blade | Slot::Plate | Slot::Core) => return false,
            (_, Slot::Bag(_)) => return self.take_off(from),
        }
        true
    }

    /// Takes off what is worn there, into the bag. The blade stays: there has to be something in hand.
    pub fn take_off(&mut self, s: Slot) -> bool {
        let l = &mut self.hero.life;
        let old = match s { Slot::Gun(n) => l.guns.get_mut(usize::from(n)).and_then(Option::take), Slot::Plate => l.plate.take(), Slot::Core => l.core.take(), Slot::Blade | Slot::Bag(_) => None };
        let Some(old) = old else { return false };
        l.bag.items.push(old);
        // What was half loaded was that one, and not the other.
        if s == match self.hero.life.hand { Hand::Gun(n) => Slot::Gun(n), Hand::Blade => Slot::Blade } { self.hero.arms.other_gun() }
        self.hero.dress();
        true
    }

    /// Throws something down, whether it is worn or in the bag. A blade one keeps: there has to be something.
    pub fn throw_down(&mut self, s: Slot) -> bool {
        if let Slot::Bag(n) = s {
            let there = self.worn(s).is_some();
            self.toss(n);
            return there;
        }
        if s == Slot::Blade { self.toast("ONE BLADE YOU ALWAYS KEEP"); return false }
        if !self.take_off(s) { return false }
        self.toss(self.hero.life.bag.items.len() - 1);
        true
    }

    /// Takes what lies there and puts it on at once; what it takes the place of is left lying instead.
    pub(super) fn swap_for(&mut self, id: u32) {
        let Some(crate::sim::loot::Loot::Item(i)) = self.drops.iter().find(|d| d.id == id).map(|d| d.what) else { return };
        let Some(place) = self.place_of(&i) else { return };
        self.wish = Some((i, place, self.steps + (WISH_SECONDS / STEP) as u64));
        self.ask(Ask::Grab { id });
    }

    /// Something has come into the bag, at its end: whether it was wished for, and is worn now.
    pub(super) fn grant(&mut self, i: Item) -> bool {
        let Some((_, place, until)) = self.wish.filter(|w| w.0 == i) else { return false };
        self.wish = None;
        if self.steps > until || self.hero.down.is_some() { return false }
        let Some(n) = self.hero.life.bag.items.iter().rposition(|o| *o == i) else { return false };
        let had = self.worn(place).is_some();
        self.wear(n, if let Slot::Gun(h) = place { h } else { 0 });
        if let Slot::Blade = place { self.draw(Hand::Blade) }
        if had { self.toss(n) }
        true
    }
}
