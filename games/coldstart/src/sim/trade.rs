//! Two at one table: each lays down what they would give, sees what the other would, and both shake on
//! it. Whoever keeps the world holds what was shaken on until both have, so that nothing is ever there
//! twice, or lost, however bad the line is.

use super::{
    bag::Item,
    game::{Ask, Game, News, Tell, Who},
    loot::Loot,
};
use crate::data::{
    cues::Cue,
    stuff::{Heap, Stuff, heap},
};
use serde::{Deserialize, Serialize};

/// Different things one side can lay down.
pub const MOST_ON_TABLE: usize = 8;
/// Things of each sort of what somebody carries that the other one is shown.
const MOST_SHOWN: usize = 60;

/// Something of the other one's that somebody would like to have.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wish {
    /// By its tag.
    Item(u64),
    Heap(Stuff),
}

impl Wish {
    pub fn of(l: &Loot) -> Self {
        match l { Loot::Item(i) => Wish::Item(i.tag()), Loot::Heap(h) => Wish::Heap(h.what) }
    }
}

/// What one side would give.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Offer {
    pub heaps: Vec<Heap>,
    pub items: Vec<Item>,
}

impl Offer {
    pub fn is_empty(&self) -> bool {
        self.heaps.is_empty() && self.items.is_empty()
    }
    pub fn all(&self) -> Vec<Loot> {
        self.items.iter().map(|i| Loot::Item(*i)).chain(self.heaps.iter().map(|h| Loot::Heap(*h))).collect()
    }
    /// What it would fetch, for judging whether it is fair.
    pub fn worth(&self) -> u32 {
        self.items.iter().map(Item::worth).sum::<u32>() + self.heaps.iter().map(|h| u32::from(h.many) * h.what.facts().worth).sum::<u32>()
    }
    fn len(&self) -> usize {
        self.heaps.len() + self.items.len()
    }
}

/// What somebody at a table says.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Says {
    /// Sits down with somebody, or asks them to.
    Come(Who),
    Lay(Offer),
    /// The goods themselves, and what they are given for.
    Shake { gives: Offer, gets: Offer },
    /// Takes the hand back.
    Unshake,
    Go,
    /// What they have on them, for the other one to look through.
    Carries(Offer),
    /// What they would like of that.
    Wants(Vec<Wish>),
}

/// The other side of the table, as it is told.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Across {
    pub with: Who,
    /// They have sat down as well.
    pub here: bool,
    pub theirs: Offer,
    pub they_shook: bool,
    pub shook: bool,
    /// What they have on them, without what they keep, and what they would like of one's own.
    pub carries: Offer,
    pub wants: Vec<Wish>,
}

/// What somebody at a table is told.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Hears {
    Now(Across),
    /// Nothing came of it: what was held comes back.
    Back(Offer),
    /// Both shook.
    Done(Offer),
    Over,
}

/// A table, as whoever sits at it sees it.
#[derive(Clone, Debug)]
pub struct Table {
    pub mine: Offer,
    /// What was taken out of the bag when the hand went out.
    held: Option<Offer>,
    pub across: Across,
    /// What one would like of theirs.
    pub wants: Vec<Wish>,
    /// What they were last shown of one's own.
    shown: Option<Offer>,
}

/// A table, as whoever keeps the world sees it. The first of the two asked.
pub struct Laid {
    who: [Who; 2],
    here: [bool; 2],
    offers: [Offer; 2],
    /// What has been given over to be held.
    held: [Option<Offer>; 2],
    carries: [Offer; 2],
    wants: [Vec<Wish>; 2],
}

impl Laid {
    fn side(&self, who: Who) -> Option<usize> {
        self.who.iter().position(|w| *w == who)
    }
    fn seen_from(&self, n: usize) -> Across {
        Across { with: self.who[1 - n], here: self.here[1 - n], theirs: self.offers[1 - n].clone(), they_shook: self.held[1 - n].is_some(), shook: self.held[n].is_some(), carries: self.carries[1 - n].clone(), wants: self.wants[1 - n].clone() }
    }
}

impl Game {
    // ---- Whoever keeps the world ----

    pub(super) fn at_table(&mut self, who: Who, says: Says) {
        if let Says::Come(with) = says { self.sits_down(who, with); return }
        let Some(mut t) = self.tables.iter().position(|t| t.side(who).is_some_and(|n| t.here[n])).map(|n| self.tables.swap_remove(n)) else {
            // The table is gone, and the goods were on their way to it.
            if let Says::Shake { gives, .. } = says { self.tell_one(who, Tell::Table(Hears::Back(gives))) }
            self.tell_one(who, Tell::Table(Hears::Over));
            return;
        };
        let n = usize::from(t.who[1] == who);
        match says {
            Says::Come(_) => {}
            Says::Go => { self.clear_table(t); return }
            Says::Lay(o) => {
                if o.len() > MOST_ON_TABLE { self.tables.push(t); return }
                // A hand that was held out was held out for something else.
                for side in 0..2 { self.hands_back(&mut t, side) }
                t.offers[n] = o;
            }
            Says::Carries(o) => { if o.heaps.len() > MOST_SHOWN || o.items.len() > MOST_SHOWN { self.tables.push(t); return } t.carries[n] = o }
            Says::Wants(w) => { if w.len() > MOST_ON_TABLE { self.tables.push(t); return } t.wants[n] = w }
            Says::Unshake => self.hands_back(&mut t, n),
            Says::Shake { gives, gets } => {
                if t.held[n].is_some() || gets != t.offers[1 - n] || !t.here[1 - n] { self.tell_one(who, Tell::Table(Hears::Back(gives))) } else { t.offers[n] = gives.clone(); t.held[n] = Some(gives) }
            }
        }
        if let [Some(a), Some(b)] = &t.held {
            let (a, b) = (a.clone(), b.clone());
            self.tell_one(t.who[0], Tell::Table(Hears::Done(b)));
            self.tell_one(t.who[1], Tell::Table(Hears::Done(a)));
            return;
        }
        self.tell_table(&t);
        self.tables.push(t);
    }

    fn sits_down(&mut self, who: Who, with: Who) {
        if who == with || with != self.me && self.mates.iter().all(|m| m.id != with) { return }
        // They asked first: then this is the answer.
        if let Some(n) = self.tables.iter().position(|t| t.side(who).is_some() && t.side(with).is_some()) {
            let mut t = self.tables.swap_remove(n);
            // Only for oneself: asking twice does not sit the other one down.
            let own = usize::from(t.who[1] == who);
            t.here[own] = true;
            self.tell_table(&t);
            self.tables.push(t);
            return;
        }
        // One table each. Somebody who is busy at another one is not pulled away from it.
        if self.tables.iter().any(|t| t.side(with).is_some_and(|n| t.here[n] && t.here[1 - n])) { let words = format!("{} IS TRADING WITH SOMEBODY ELSE", self.name_of(with)); self.tell_one(who, Tell::Toast(words)); self.tell_one(who, Tell::Table(Hears::Over)); return }
        self.leaves_table(who);
        self.leaves_table(with);
        let t = Laid { who: [who, with], here: [true, false], offers: Default::default(), held: [None, None], carries: Default::default(), wants: Default::default() };
        self.tell_table(&t);
        self.tables.push(t);
    }

    fn tell_table(&mut self, t: &Laid) {
        for n in 0..2 { self.tell_one(t.who[n], Tell::Table(Hears::Now(t.seen_from(n)))) }
    }
    fn hands_back(&mut self, t: &mut Laid, n: usize) {
        if let Some(o) = t.held[n].take() { self.tell_one(t.who[n], Tell::Table(Hears::Back(o))) }
    }
    fn clear_table(&mut self, mut t: Laid) {
        for n in 0..2 {
            self.hands_back(&mut t, n);
            self.tell_one(t.who[n], Tell::Table(Hears::Over));
        }
    }
    /// Somebody gets up, or has gone.
    pub(super) fn leaves_table(&mut self, who: Who) {
        while let Some(n) = self.tables.iter().position(|t| t.side(who).is_some()) {
            let t = self.tables.swap_remove(n);
            self.clear_table(t);
        }
    }

    // ---- Whoever sits at it ----

    /// Asks somebody to trade, or says yes to them.
    pub fn trade_with(&mut self, who: Who) {
        // Sitting down is one's own doing: whoever is only asked is not dragged there.
        self.sat = true;
        if let Some(t) = self.table.as_mut().filter(|t| t.table.across.with == who) { t.invited = false }
        self.ask(Ask::Table(Says::Come(who)));
    }
    /// Who has asked, and still waits for an answer.
    pub fn wants_to_trade(&self) -> Option<Who> {
        self.table.as_ref().filter(|t| t.invited).map(|t| t.table.across.with)
    }
    /// The table one sits at.
    pub fn trades(&self) -> Option<&Table> {
        self.table.as_ref().filter(|t| !t.invited).map(|t| &t.table)
    }
    pub fn stop_trading(&mut self) {
        if let Some(w) = self.wants_to_trade() { self.trade_with(w) }
        self.ask(Ask::Table(Says::Go));
    }
    fn relay(&mut self, change: impl FnOnce(&mut Offer)) {
        let Some(t) = self.table.as_mut().filter(|t| !t.invited) else { return };
        let mut o = t.table.mine.clone();
        change(&mut o);
        if o.len() > MOST_ON_TABLE { self.toast("THE TABLE IS FULL"); self.cue(Cue::Deny); return }
        t.table.mine = o.clone();
        self.cue(Cue::Swap);
        self.ask(Ask::Table(Says::Lay(o)));
    }
    /// Lays a thing down, or takes it back.
    pub fn lay_item(&mut self, i: Item) {
        self.relay(|o| if let Some(n) = o.items.iter().position(|x| x.tag() == i.tag()) { o.items.remove(n); } else { o.items.push(i) });
    }
    /// Lays down so many more of something; less than none takes them back.
    pub fn lay_heap(&mut self, what: Stuff, more: i32) {
        // What is held already has left the bag, but it is still theirs to lay down.
        let held = self.table.as_ref().and_then(|t| t.table.held.as_ref()).and_then(|h| h.heaps.iter().find(|h| h.what == what)).map_or(0, |h| h.many);
        let have = i32::from(self.hero.life.bag.has(what) + held);
        self.relay(|o| {
            let now = o.heaps.iter().find(|h| h.what == what).map_or(0, |h| i32::from(h.many));
            o.heaps.retain(|h| h.what != what);
            let many = (now + more).clamp(0, have);
            if many > 0 { o.heaps.push(heap(what, many as u16)) }
        });
    }
    /// Asks for something of theirs, or does not want it after all.
    pub fn wish(&mut self, w: Wish) {
        let Some(t) = self.table.as_mut().filter(|t| !t.invited).map(|t| &mut t.table) else { return };
        if let Some(n) = t.wants.iter().position(|x| *x == w) { t.wants.remove(n); } else if t.wants.len() < MOST_ON_TABLE { t.wants.push(w) } else { self.cue(Cue::Deny); return }
        let all = t.wants.clone();
        self.cue(Cue::Click);
        self.ask(Ask::Table(Says::Wants(all)));
    }
    /// Lets the other one see what there is to be had, whenever that has changed.
    pub(super) fn shows_bag(&mut self) {
        let Some(t) = self.table.as_mut().filter(|t| !t.invited).map(|t| &mut t.table) else { return };
        let bag = &self.hero.life.bag;
        let o = Offer {
            heaps: Stuff::ALL.into_iter().map(|s| heap(s, bag.has(s))).filter(|h| h.many > 0).take(MOST_SHOWN).collect(),
            items: bag.items.iter().filter(|i| !bag.is_kept(i)).take(MOST_SHOWN).copied().collect(),
        };
        if t.shown.as_ref() == Some(&o) { return }
        t.shown = Some(o.clone());
        self.ask(Ask::Table(Says::Carries(o)));
    }
    /// Holds a thing up for everybody to see.
    pub fn show_all(&mut self, i: Item) {
        if self.mates.is_empty() { self.toast("NOBODY IS HERE TO SEE IT"); self.cue(Cue::Deny); return }
        self.ask(Ask::Show { what: i });
        self.toast("YOU HOLD IT UP");
        self.cue(Cue::Ding);
    }

    /// Holds the hand out, or takes it back.
    pub fn shake(&mut self) {
        let Some(t) = self.table.as_mut().filter(|t| !t.invited).map(|t| &mut t.table) else { return };
        if t.held.is_some() { self.ask(Ask::Table(Says::Unshake)); return }
        let bag = &mut self.hero.life.bag;
        let whole = t.mine.items.iter().all(|i| bag.items.iter().any(|x| x.tag() == i.tag())) && bag.afford(&t.mine.heaps);
        if !whole { self.toast("YOU NO LONGER HAVE ALL OF THAT"); self.cue(Cue::Deny); return }
        if !t.across.here || t.mine.is_empty() && t.across.theirs.is_empty() { self.cue(Cue::Deny); return }
        let mut gives = Offer { heaps: t.mine.heaps.clone(), items: Vec::new() };
        for i in &t.mine.items { if let Some(n) = bag.items.iter().position(|x| x.tag() == i.tag()) { gives.items.push(bag.items.remove(n)) } }
        bag.pay(&gives.heaps);
        t.held = Some(gives.clone());
        let gets = t.across.theirs.clone();
        self.cue(Cue::Click);
        self.ask(Ask::Table(Says::Shake { gives, gets }));
    }

    pub(super) fn table_says(&mut self, h: Hears) {
        match h {
            Hears::Now(a) => {
                let with = a.with;
                match &mut self.table {
                    Some(t) if t.table.across.with == with => {
                        if t.table.across.theirs != a.theirs || t.table.across.they_shook != a.they_shook { self.news.push(News::Cue(Cue::Swap)) }
                        // They have asked for something they had not asked for before.
                        let asks = a.wants.iter().any(|w| !t.table.across.wants.contains(w));
                        t.table.across = a;
                        if asks { let name = self.name_of(with); self.toast(format!("{name} WOULD LIKE SOMETHING OF YOURS")); self.cue(Cue::Ping) }
                    }
                    _ => {
                        self.table = Some(Seat { invited: !self.sat, table: Table { mine: Offer::default(), held: None, across: a, wants: Vec::new(), shown: None } });
                        if !self.sat { let name = self.name_of(with); self.toast(format!("{name} WANTS TO TRADE")); self.cue(Cue::Ping) }
                        self.news.push(News::Trades);
                    }
                }
            }
            Hears::Back(o) => { self.take_back(o); if let Some(t) = &mut self.table { t.table.held = None } }
            Hears::Done(o) => {
                let name = self.table.as_ref().map(|t| self.name_of(t.table.across.with)).unwrap_or_default();
                (self.table, self.sat) = (None, false);
                for l in o.all() { self.got(l, super::loot::Came::Back) }
                self.toast(format!("DONE. {name} SHAKES YOUR HAND."));
                self.cue(Cue::Good);
            }
            Hears::Over => { if self.table.take().is_some() { self.cue(Cue::Click) } self.sat = false }
        }
    }
    fn take_back(&mut self, o: Offer) {
        self.hero.life.bag.items.extend(o.items);
        self.pockets(&o.heaps);
    }

    /// The hero's life as it is to be written down: with what lies held on a table back in the bag.
    pub fn life_to_keep(&self) -> super::body::Life {
        let mut l = self.hero.life.clone();
        if let Some(o) = self.table.as_ref().and_then(|t| t.table.held.clone()) {
            l.bag.items.extend(o.items);
            for h in o.heaps { l.bag.put_back(h) }
        }
        l
    }
}

/// A table that is there, whether one has sat down at it or not.
pub struct Seat {
    /// The other one asked, and has had no answer.
    pub invited: bool,
    pub table: Table,
}
