//! Trading between friends: each puts up what they would part with, each sees what the other
//! has put up, and nothing changes hands until both have agreed to what is there now. The
//! host keeps the table; whatever is on it stays in its owner's pack until it is settled.

use super::{
    far::Want,
    game::{Fx, Game, Loot, Snd},
    menu::Page,
};
use crate::data::gear::Thing;
use serde::{Deserialize, Serialize};

/// The most that lies on one side.
pub const MOST: usize = 8;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Side {
    pub who: u8,
    /// Has come to the table.
    pub here: bool,
    pub things: Vec<Thing>,
    pub gold: u32,
    pub agreed: bool,
    /// Goes up with every change, so nobody agrees to what they have not seen.
    pub turn: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trade(pub [Side; 2]);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum TradeSay {
    Ask(u8),
    Offer(Vec<Thing>, u32),
    /// Agreed, or not after all; and which turn of the other's side was seen.
    Agree(bool, u32),
    Leave,
}

/// Whoever is at the table on this machine, and what they have put on it.
#[derive(Clone, Debug, PartialEq)]
pub struct Sitting {
    pub me: u8,
    pub to: u8,
    /// The host has set the table.
    pub set: bool,
    pub things: Vec<u32>,
    pub gold: u32,
    /// How many lines of the page are the other's.
    pub lines: usize,
}

impl Trade {
    /// One's own side, and the other.
    pub fn sides(&self, me: u8) -> Option<(&Side, &Side)> {
        let i = self.0.iter().position(|s| s.who == me)?;
        Some((&self.0[i], &self.0[1 - i]))
    }
}

impl Game {
    pub fn trade_of(&self, who: u8) -> Option<(&Side, &Side)> {
        self.trades.iter().find_map(|t| t.sides(who))
    }

    /// Who has asked this delver to trade and is waiting.
    pub fn asked(&self) -> Option<u8> {
        self.trade_of(self.me).filter(|(mine, _)| !mine.here).map(|(_, theirs)| theirs.who)
    }

    pub(super) fn sit_down(&mut self, to: u8) {
        if self.trade_of(to).is_some_and(|(_, with)| with.who != self.me) {
            let name = self.name_of(to).to_string();
            self.sound(Snd::Deny);
            return self.note(format!("{name} IS TRADING WITH SOMEBODY ELSE."));
        }
        self.sitting = Some(Sitting { me: self.me, to, set: false, things: Vec::new(), gold: 0, lines: 0 });
        self.open(Page::Trade(to));
        self.trade_says(TradeSay::Ask(to));
    }

    /// Says it to the host, or does it, if this is the host.
    pub(super) fn trade_says(&mut self, say: TradeSay) {
        if self.away {
            self.wants.push(Want::Trade(say));
        } else {
            self.trade_said(say);
        }
    }

    pub(super) fn put_up(&mut self) {
        let Some(s) = &self.sitting else { return };
        let (things, gold) = (s.things.iter().filter_map(|id| self.save.thing(*id)).cloned().collect(), s.gold);
        self.trade_says(TradeSay::Offer(things, gold));
    }

    /// Gets up when the page is shut, and clears up when the other has gone.
    pub(super) fn trade_step(&mut self) {
        if !self.away && !self.trades.is_empty() {
            let ids = self.ids();
            self.trades.retain(|t| t.0.iter().all(|s| ids.contains(&s.who)));
        }
        self.sworn &= self.away && self.trade_of(self.me).is_some();
        let Some(s) = self.sitting.clone().filter(|s| s.me == self.me) else { return };
        let page = Page::Trade(s.to);
        if !self.pages.iter().any(|p| p.page == page) {
            self.sitting = None;
            return self.trade_says(TradeSay::Leave);
        }
        let lines = self.trade_of(self.me).filter(|(_, theirs)| theirs.who == s.to).map(|(_, t)| t.things.len() + usize::from(t.gold > 0));
        if let Some(lines) = lines {
            // Theirs are above one's own: when they change, the choice stays on what it was on.
            if let Some(open) = self.pages.iter_mut().find(|p| p.page == page) {
                open.at = if open.at > s.lines { open.at - s.lines + lines } else { open.at.min(lines) };
            }
            self.sitting = Some(Sitting { set: true, lines, ..s });
        } else if s.set || !self.others.iter().any(|o| o.id == s.to) {
            self.sitting = None;
            self.pages.retain(|p| p.page != page);
        }
    }

    /// The host hears it from whoever is in hand.
    pub(super) fn trade_said(&mut self, say: TradeSay) {
        let me = self.me;
        let at = self.trades.iter().position(|t| t.sides(me).is_some());
        if let TradeSay::Ask(to) = say {
            if let Some(i) = at {
                if self.trades[i].0.iter().any(|s| s.who == to) {
                    self.trades[i].0.iter_mut().filter(|s| s.who == me).for_each(|s| s.here = true);
                    return;
                }
                self.trades.remove(i);
            }
            if to == me || !self.ids().contains(&to) {
                return;
            }
            if self.trade_of(to).is_some() {
                let name = self.name_of(to).to_string();
                return self.note(format!("{name} IS TRADING WITH SOMEBODY ELSE."));
            }
            self.trades.push(Trade([Side { who: me, here: true, ..Side::default() }, Side { who: to, ..Side::default() }]));
            let name = self.save.name.clone();
            self.with(to, |g| {
                g.note(format!("{name} WANTS TO TRADE. OPEN YOUR PACK."));
                g.sound(Snd::Accept);
            });
            return;
        }
        let Some(i) = at else { return };
        // Only what they have, and as it is: not what somebody says they have.
        let offered = if let TradeSay::Offer(things, gold) = &say { Some(self.can_part_with(things, *gold)) } else { None };
        let n = usize::from(self.trades[i].0[1].who == me);
        let sides = &mut self.trades[i].0;
        match say {
            TradeSay::Ask(_) => {}
            TradeSay::Offer(..) => {
                (sides[n].things, sides[n].gold) = offered.unwrap_or_default();
                sides[n].turn += 1;
                sides.iter_mut().for_each(|s| s.agreed = false);
            }
            TradeSay::Agree(yes, turn) => {
                // Not while one of them cannot be heard: what is handed over could be lost.
                let quiet = sides.iter().any(|s| self.hushed.contains(&s.who));
                sides[n].agreed = yes && turn == sides[1 - n].turn && !quiet;
                if yes && quiet {
                    return self.note("THE LINE IS QUIET. WAIT A MOMENT.");
                }
                if sides.iter().all(|s| s.agreed && s.here) {
                    self.shake_on(i);
                }
            }
            TradeSay::Leave => {
                let other = sides[1 - n].clone();
                self.trades.remove(i);
                if other.here {
                    let name = self.save.name.clone();
                    self.with(other.who, |g| g.note(format!("{name} HAS LEFT THE TRADE.")));
                }
            }
        }
    }

    /// What of that whoever is in hand can really give away now, each thing once.
    fn can_part_with(&self, things: &[Thing], gold: u32) -> (Vec<Thing>, u32) {
        let mut out: Vec<Thing> = Vec::new();
        for t in things {
            if let Some(own) = self.save.thing(t.id).filter(|own| !own.kept && !self.save.is_on(own.id))
                && out.len() < MOST && !out.iter().any(|o| o.id == own.id)
            {
                out.push(own.clone());
            }
        }
        (out, gold.min(self.save.gold))
    }

    /// Whether anything that was agreed to has gone, or is not what it was. Then the table shows
    /// what is left, and it has to be agreed again.
    fn has_changed(&mut self, i: usize) -> bool {
        let mut changed = false;
        for n in 0..2 {
            let side = self.trades[i].0[n].clone();
            let (things, gold) = self.with(side.who, |g| g.can_part_with(&side.things, side.gold));
            let same = |a: &Thing, b: &Thing| (a.id, a.what, a.tier, a.plus, &a.traits, a.named) == (b.id, b.what, b.tier, b.plus, &b.traits, b.named);
            if gold != side.gold || things.len() != side.things.len() || !things.iter().zip(&side.things).all(|(a, b)| same(a, b)) {
                changed = true;
                let side = &mut self.trades[i].0[n];
                (side.things, side.gold, side.turn) = (things, gold, side.turn + 1);
            }
        }
        if changed {
            let who = self.trades[i].0.each_ref().map(|s| s.who);
            self.trades[i].0.iter_mut().for_each(|s| s.agreed = false);
            for id in who {
                self.with(id, |g| g.note("SOMETHING ON THE TABLE HAS CHANGED. LOOK AGAIN."));
            }
        }
        changed
    }

    /// Whether they have agreed to a trade that the host has not settled yet: until then nothing
    /// they have may go anywhere else, or there would be two of it.
    pub(super) fn is_sworn(&mut self) -> bool {
        if self.sworn {
            self.note("THE TRADE IS STILL BEING SETTLED.");
            self.sound(Snd::Deny);
        }
        self.sworn
    }

    fn shake_on(&mut self, i: usize) {
        if self.has_changed(i) {
            return;
        }
        let Trade(sides) = self.trades.remove(i);
        for (from, to) in [(0, 1), (1, 0)] {
            let (from, to) = (&sides[from], sides[to].who);
            let ids: Vec<u32> = from.things.iter().map(|t| t.id).collect();
            self.with(from.who, |g| {
                if g.far {
                    // Their own machine keeps their pack.
                    g.settled.push((g.me, ids, from.gold));
                } else {
                    g.part_with(&ids, from.gold);
                }
            });
            let Some(at) = self.bodies().map(|(who, b, _)| (who, b.at)).find(|(who, _)| *who == to).map(|(_, at)| at) else { continue };
            for t in &from.things {
                self.drop_for(to, at, Loot::Thing(t.what, t.tier, t.traits.clone(), t.named, t.plus));
            }
            if from.gold > 0 {
                self.drop_for(to, at, Loot::Gold(from.gold));
            }
        }
    }

    /// Both have agreed: what was put up leaves the pack.
    pub(super) fn part_with(&mut self, ids: &[u32], gold: u32) {
        self.save.pack.retain(|t| !ids.contains(&t.id));
        self.save.gold = self.save.gold.saturating_sub(gold);
        if self.sitting.as_ref().is_some_and(|s| s.me == self.me) {
            self.sitting = None;
        }
        self.pages.clear();
        self.note("AGREED.");
        self.sound(Snd::Accept);
        self.fx.push(Fx::Saved);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::gear::What;
    use crate::sim::save::Save;

    /// Two at a table that is set, with a charm of the guest's.
    fn table() -> (Game, u8, Thing) {
        let mut game = Game::new(Save::new("ANN", 0, 0, 7));
        game.pages.clear();
        let mut save = Save::new("BO", 0, 0, 8);
        save.gold = 100;
        let id = save.gain(What::Charm(4), 0, Vec::new(), None);
        let thing = save.thing(id).unwrap().clone();
        let bo = game.join(save).unwrap();
        game.with(bo, |g| g.trade_said(TradeSay::Ask(0)));
        game.trade_said(TradeSay::Ask(bo));
        (game, bo, thing)
    }

    fn both_agree(game: &mut Game, bo: u8) {
        let turns = [game.trades[0].0[0].turn, game.trades[0].0[1].turn];
        let of = |who: u8, game: &Game| turns[usize::from(game.trades[0].0[0].who == who)];
        let (mine, theirs) = (of(0, game), of(bo, game));
        game.trade_said(TradeSay::Agree(true, mine));
        game.with(bo, |g| g.trade_said(TradeSay::Agree(true, theirs)));
    }

    #[test]
    fn nobody_puts_up_what_they_have_not_got() {
        let (mut game, bo, thing) = table();
        let forged = Thing { plus: 200, tier: 250, ..thing.clone() };
        let unheard_of = Thing { id: 9999, ..thing.clone() };
        game.with(bo, |g| g.trade_said(TradeSay::Offer(vec![forged.clone(), forged, unheard_of], u32::MAX)));
        let (_, side) = game.trade_of(0).unwrap();
        assert_eq!((side.things.len(), side.gold), (1, 100), "each thing once, and no more gold than there is");
        assert_eq!((side.things[0].plus, side.things[0].tier), (thing.plus, thing.tier), "as it is, not as it is said to be");
    }

    #[test]
    fn what_has_gone_from_the_pack_meanwhile_is_not_handed_over() {
        let (mut game, bo, thing) = table();
        game.with(bo, |g| g.trade_said(TradeSay::Offer(vec![thing.clone()], 60)));
        // It goes elsewhere, and so does the gold.
        game.with(bo, |g| {
            g.save.pack.retain(|t| t.id != thing.id);
            g.save.gold = 10;
        });
        both_agree(&mut game, bo);
        assert!(!game.trades.is_empty() && game.drops.is_empty(), "nothing changes hands");
        assert_eq!(game.trade_of(0).map(|(_, t)| (t.things.len(), t.gold)), Some((0, 10)));
        assert!(game.trades[0].0.iter().all(|s| !s.agreed), "and it has to be agreed again");
    }

    #[test]
    fn the_forges_work_is_handed_over_too() {
        let (mut game, bo, _) = table();
        let id = game.with(bo, |g| {
            let id = g.save.gain(What::Arm(crate::data::arms::Weapon::Axe), 2, Vec::new(), None);
            g.save.pack.iter_mut().find(|t| t.id == id).unwrap().plus = 5;
            id
        });
        let axe = game.with(bo, |g| g.save.thing(id).unwrap().clone());
        game.with(bo, |g| g.trade_said(TradeSay::Offer(vec![axe], 0)));
        both_agree(&mut game, bo);
        for _ in 0..240 {
            game.drops_step(super::super::game::STEP);
        }
        assert!(game.save.pack.iter().any(|t| t.what == What::Arm(crate::data::arms::Weapon::Axe) && t.plus == 5));
    }

    #[test]
    fn nothing_goes_elsewhere_while_a_trade_is_being_settled() {
        let mut game = Game::new(Save::new("ANN", 0, 0, 7));
        game.pages.clear();
        let id = game.save.gain(What::Charm(4), 0, Vec::new(), None);
        (game.away, game.sworn) = (true, true);
        assert!(!game.put_down(id) && game.save.thing(id).is_some());
        // The host's word that it is over lets go of it.
        game.trade_step();
        assert!(game.put_down(id));
    }
}
