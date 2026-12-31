//! Looking after what is carried without looking at all of it: one button puts the best of it
//! on, another says what is junk, and junk is broken up for gold wherever one is.

use super::{
    game::{Fx, Game, Snd},
    menu::{Row, Tone, View, better, thing_row},
    save::Save,
};
use crate::data::gear::{Slot, Thing, What};

/// What junk is broken up for, as one part in so many of its price. Whoever buys it pays more.
const BROKEN: u32 = 5;
/// From here on a thing is too rare to be called junk for its numbers alone.
const RARE: u8 = 3;

impl Save {
    pub fn is_junk(&self, id: u32) -> bool {
        self.junk.contains(&id)
    }

    /// Says that it is junk, or that it is not after all.
    pub fn mark(&mut self, id: u32, junk: bool) {
        self.junk.retain(|j| *j != id);
        if junk && !self.is_on(id) {
            self.junk.push(id);
        }
        if let Some(t) = self.pack.iter_mut().find(|t| t.id == id) {
            (t.kept, t.fresh) = (t.kept && !junk, false);
        }
    }

    /// Junk that is still carried, and not on after all.
    pub fn junk_carried(&self) -> impl Iterator<Item = &Thing> {
        self.pack.iter().filter(|t| self.is_junk(t.id) && !self.is_on(t.id))
    }

    /// What is worse than what is on in the same place, and nothing else speaks for it.
    pub fn worse(&self) -> Vec<u32> {
        self.pack.iter().filter(|t| !t.kept && !self.is_on(t.id) && !self.is_junk(t.id) && t.rarity() < RARE && self.outdone(t)).map(|t| t.id).collect()
    }

    fn outdone(&self, t: &Thing) -> bool {
        match t.what {
            // Another of the same make is on, or both that are on are far better.
            What::Arm(kind) => {
                let on: Vec<&Thing> = self.hands.iter().flatten().filter_map(|id| self.thing(*id)).collect();
                const FAR: f32 = 0.8;
                on.iter().any(|o| o.what == What::Arm(kind) && t.pace() <= o.pace()) || !on.is_empty() && on.iter().all(|o| t.pace() < o.pace() * FAR)
            }
            What::Held(_) | What::Worn(Slot::Shield) => self.off.iter().flatten().filter_map(|id| self.thing(*id)).any(|o| o.what == t.what && t.strength() <= o.strength()),
            What::Charm(_) => false,
            _ => better(self, t) < 0,
        }
    }

    /// Puts on whatever is better than what is on: the same make of weapon, the same weight of
    /// clothes, for how somebody fights is their own business. Says how many it was.
    pub fn wear_best(&mut self) -> usize {
        let mut changed = 0;
        let better = |a: &Thing, b: &Thing| (a.strength() + f32::from(a.rarity()) * 0.4).total_cmp(&(b.strength() + f32::from(b.rarity()) * 0.4));
        let score = |t: &Thing| t.strength() + f32::from(t.rarity()) * 0.4;
        for slot in Slot::ALL.into_iter().filter(|s| *s != Slot::Shield) {
            let on = self.worn[slot as usize].and_then(|id| self.thing(id));
            let fits = |t: &&Thing| t.what.slot() == Some(slot) && on.is_none_or(|on| t.what.weight() == on.what.weight() && score(t) > score(on));
            if let Some(id) = self.pack.iter().filter(fits).max_by(|a, b| better(a, b)).map(|t| t.id) {
                self.worn[slot as usize] = Some(id);
                changed += 1;
            }
        }
        for (off, set) in [(false, 0), (false, 1), (true, 0), (true, 1)] {
            let now = if off { self.off[set] } else { self.hands[set] };
            let Some(on) = now.and_then(|id| self.thing(id)) else { continue };
            let worth = |t: &Thing| if t.pace() > 0.0 { t.pace() } else { score(t) };
            let best = self.pack.iter().filter(|t| t.what == on.what && !self.is_on(t.id) && worth(t) > worth(on)).max_by(|a, b| worth(a).total_cmp(&worth(b))).map(|t| t.id);
            if let Some(id) = best {
                changed += usize::from(self.hold(id, set, off));
            }
        }
        for n in 0..self.charms.len() {
            // Never two of the same.
            let on = |what: What| self.charms.iter().flatten().any(|c| self.thing(*c).is_some_and(|t| t.what == what));
            if self.charms[n].is_none() && let Some(id) = self.pack.iter().find(|t| matches!(t.what, What::Charm(_)) && !on(t.what)).map(|t| t.id) {
                self.charms[n] = Some(id);
                changed += 1;
            }
        }
        changed
    }
}

fn scrap(t: &Thing) -> u32 {
    (t.price() / BROKEN).max(1)
}

impl Game {
    /// The best of everything goes on at once.
    pub(super) fn put_on_the_best(&mut self) {
        let many = self.save.wear_best();
        self.note(match many {
            0 => "YOU HAVE THE BEST OF IT ON.".into(),
            1 => "ONE BETTER THING ON.".into(),
            n => format!("{n} BETTER THINGS ON."),
        });
        if many == 0 {
            return self.sound(Snd::Deny);
        }
        self.tally();
        self.sound(Snd::Accept);
        self.fx.push(Fx::Saved);
    }

    pub(super) fn junk_or_not(&mut self, id: u32) {
        if self.save.is_on(id) {
            return self.sound(Snd::Deny);
        }
        self.save.mark(id, !self.save.is_junk(id));
        self.sound(Snd::Move);
    }

    /// Marks what is worse, breaks up what is marked; and under that, all that is marked.
    pub(super) fn view_tidy(&self, at: usize, v: &mut View) {
        let save = &self.save;
        let (worse, junk): (usize, Vec<&Thing>) = (save.worse().len(), save.junk_carried().collect());
        let gold: u32 = junk.iter().map(|t| scrap(t)).sum();
        v.text = format!("{} OF {} CARRIED", save.pack.len(), save.room());
        v.rows = vec![
            Row { text: "MARK WHAT IS WORSE".into(), right: if worse > 0 { worse.to_string() } else { "NOTHING".into() }, off: worse == 0, ..Row::default() },
            Row { text: "BREAK UP ALL JUNK".into(), right: if junk.is_empty() { "NOTHING".into() } else { format!("+{gold} GOLD") }, off: junk.is_empty(), tone: Tone::Gold, ..Row::default() },
        ];
        v.rows.extend(junk.iter().map(|t| Row { right: format!("+{}", scrap(t)), ..thing_row(save, t) }));
        v.detail = match at {
            0 => vec![("MARK WHAT IS WORSE".into(), Tone::Gold), ("EVERYTHING PLAINER THAN WHAT YOU HAVE ON IN ITS PLACE. NOTHING RARE, AND NO CHARMS.".into(), Tone::Plain)],
            1 => vec![("BREAK UP ALL JUNK".into(), Tone::Gold), (format!("{} THINGS, GONE FOR GOOD.", junk.len()), Tone::Plain), ("SOMEBODY WHO BUYS WOULD PAY MORE FOR THEM.".into(), Tone::Dim)],
            _ => junk.get(at - 2).map_or_else(Vec::new, |t| self.detail(t)),
        };
        v.hint = if at > 1 { "(A) NOT JUNK   (B) BACK" } else { "(A) DO IT   (B) BACK" }.into();
    }

    pub(super) fn tidy(&mut self, at: usize) {
        match at {
            0 => {
                let worse = self.save.worse();
                if worse.is_empty() {
                    return self.sound(Snd::Deny);
                }
                worse.into_iter().for_each(|id| self.save.mark(id, true));
                self.sound(Snd::Accept);
            }
            1 => {
                let junk: Vec<(u32, u32)> = self.save.junk_carried().map(|t| (t.id, scrap(t))).collect();
                if junk.is_empty() {
                    return self.sound(Snd::Deny);
                }
                self.save.earn(junk.iter().map(|j| j.1).sum::<u32>());
                self.save.pack.retain(|t| !junk.iter().any(|j| j.0 == t.id));
                self.save.junk.clear();
                self.sound(Snd::Urn);
                self.sound(Snd::Gold);
                self.fx.push(Fx::Saved);
            }
            _ => {
                let Some(id) = self.save.junk_carried().nth(at - 2).map(|t| t.id) else { return };
                self.save.mark(id, false);
                self.sound(Snd::Move);
            }
        }
    }

    /// What is said at the end of a thing's line: whether it is on, junk, or how it compares.
    pub(super) fn compared(&self, t: &Thing) -> (String, Tone) {
        let save = &self.save;
        if save.is_on(t.id) {
            return ("ON".into(), Tone::Gold);
        }
        if save.is_junk(t.id) {
            return ("JUNK".into(), Tone::Dim);
        }
        if let (What::Arm(_), Some(on)) = (t.what, save.arm()) {
            let change = ((t.pace() / on.pace().max(0.1) - 1.0) * 100.0).round();
            return (format!("{change:+.0}%"), if change > 0.0 { Tone::Good } else if change < 0.0 { Tone::Bad } else { Tone::Dim });
        }
        match better(save, t) {
            1 => ("BETTER".into(), Tone::Good),
            _ if t.what.slot().is_some_and(|s| save.worn[s as usize].is_none()) && t.what.slot() != Some(Slot::Shield) => ("BETTER".into(), Tone::Good),
            -1 => ("WORSE".into(), Tone::Bad),
            _ => (if t.fresh { "NEW".into() } else { String::new() }, Tone::Good),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn laden() -> Save {
        let mut save = Save::new("A", 0, 0, 3);
        let on = save.arm().expect("armed").clone();
        for tier in 0..6 {
            save.gain(on.what, tier, Vec::new(), None);
            save.gain(What::Worn(Slot::Coat), tier, Vec::new(), None);
            save.gain(What::Worn(Slot::Cap), tier, Vec::new(), None);
        }
        save.gain(What::Charm(1), 0, Vec::new(), None);
        save
    }

    #[test]
    fn one_button_puts_the_best_on_and_the_rest_can_be_broken_up() {
        let mut game = Game::new(laden());
        assert!(game.save.wear_best() >= 3);
        assert_eq!(game.save.wear_best(), 0, "there is nothing better left");
        assert_eq!(game.save.arm().expect("armed").tier, 5);
        let carried = game.save.pack.len();
        game.tidy(0);
        assert!(game.save.junk_carried().count() >= 10);
        assert!(game.save.junk_carried().all(|t| !game.save.is_on(t.id) && !matches!(t.what, What::Charm(_))));
        let (gold, junk) = (game.save.gold, game.save.junk_carried().count());
        game.tidy(2);
        assert_eq!(game.save.junk_carried().count(), junk - 1, "one is not junk after all");
        game.tidy(1);
        assert!(game.save.gold > gold);
        assert_eq!(game.save.pack.len(), carried - junk + 1);
    }

    #[test]
    fn what_is_on_is_never_junk() {
        let mut save = laden();
        let on = save.hands[0].expect("armed");
        save.mark(on, true);
        assert!(!save.is_junk(on));
        let other = save.pack.iter().find(|t| !save.is_on(t.id) && matches!(t.what, What::Worn(Slot::Cap))).expect("a cap").id;
        save.mark(other, true);
        save.wear(other);
        assert_eq!(save.junk_carried().count(), 0);
    }
}
