//! The page of oneself: every place something can be worn or held, round one's own figure,
//! and what all of it comes to. Choosing a place shows what would fit it.

use super::{
    game::{Fx, Game, Snd},
    menu::{Icon, Page, Row, Shape, Tone, View, thing_row},
    save::{CHARMS_WORN, Save},
};
use crate::data::{
    boons::BOONS,
    gear::{Slot, Thing, Use, What},
    perks::{Perk, Sum},
    suits::{self, Burden},
};

/// Somewhere a thing can be put on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The right hand of one of the two sets, and the left.
    Hand(usize),
    Off(usize),
    Worn(Slot),
    Charm(usize),
    /// What the item button uses.
    Ready,
}

/// Every place, and where it stands beside the figure: columns from the left, rows upward.
pub const PLACES: [(Place, (f32, f32)); 17] = [
    (Place::Hand(0), (0.0, 4.0)), (Place::Off(0), (0.0, 3.0)), (Place::Hand(1), (0.0, 2.0)), (Place::Off(1), (0.0, 1.0)),
    (Place::Worn(Slot::Cap), (4.0, 4.0)), (Place::Worn(Slot::Mask), (4.0, 3.0)), (Place::Worn(Slot::Shoulders), (4.0, 2.0)), (Place::Worn(Slot::Coat), (4.0, 1.0)),
    (Place::Worn(Slot::Cloak), (5.0, 4.0)), (Place::Worn(Slot::Gloves), (5.0, 3.0)), (Place::Worn(Slot::Belt), (5.0, 2.0)), (Place::Worn(Slot::Legs), (5.0, 1.0)), (Place::Worn(Slot::Boots), (5.0, 0.0)),
    (Place::Ready, (0.0, 0.0)), (Place::Charm(0), (1.35, 0.0)), (Place::Charm(1), (2.65, 0.0)), (Place::Charm(2), (4.0, 0.0)),
];

/// How much of something there is, to be drawn as a line that is so full.
#[derive(Clone, Debug, PartialEq)]
pub struct Gauge {
    pub name: &'static str,
    pub right: String,
    pub full: f32,
    pub tone: Tone,
}

impl Place {
    pub fn name(self) -> &'static str {
        match self {
            Place::Hand(0) => "FIRST SET, RIGHT HAND",
            Place::Hand(_) => "SECOND SET, RIGHT HAND",
            Place::Off(0) => "FIRST SET, LEFT HAND",
            Place::Off(_) => "SECOND SET, LEFT HAND",
            Place::Worn(slot) => slot.name(),
            Place::Charm(_) => "CHARM",
            Place::Ready => "AT HAND",
        }
    }

    /// What is there now.
    pub fn holds(self, save: &Save) -> Option<&Thing> {
        let id = match self {
            Place::Hand(set) => save.hands[set],
            Place::Off(set) => save.off[set],
            Place::Worn(slot) => save.worn[slot as usize],
            Place::Charm(n) => save.charms[n],
            Place::Ready => None,
        }?;
        save.thing(id)
    }

    fn takes(self, t: &Thing) -> bool {
        match (self, t.what) {
            (Place::Hand(_), What::Arm(_)) => true,
            (Place::Off(_), what) => what.fits_off(),
            (Place::Worn(slot), what) => what.slot() == Some(slot),
            (Place::Charm(_), What::Charm(_)) => true,
            _ => false,
        }
    }

    /// Both hands are on what the other one holds.
    fn is_full(self, save: &Save) -> bool {
        matches!(self, Place::Off(set) if matches!(Place::Hand(set).holds(save).map(|t| t.what), Some(What::Arm(w)) if w.facts().two_hands))
    }

    /// Puts it there, whatever was there before. Says whether it went.
    pub fn put(self, save: &mut Save, id: u32) -> bool {
        match self {
            Place::Hand(set) => save.hold(id, set, false),
            Place::Off(set) => save.hold(id, set, true),
            Place::Worn(slot) => {
                save.worn[slot as usize] = Some(id);
                true
            }
            Place::Charm(n) => {
                // From one string to another they change places.
                let was = save.charms[n];
                if let Some(other) = (0..CHARMS_WORN).find(|k| save.charms[*k] == Some(id)) {
                    save.charms[other] = was;
                } else if let Some(twin) = (0..CHARMS_WORN).find(|k| *k != n && save.charms[*k].and_then(|c| save.thing(c)).map(|t| t.what) == save.thing(id).map(|t| t.what)) {
                    // Never two of the same.
                    save.charms[twin] = None;
                }
                save.charms[n] = Some(id);
                true
            }
            Place::Ready => false,
        }
    }

    fn clear(self, save: &mut Save) {
        match self {
            Place::Hand(_) | Place::Ready => {}
            Place::Off(set) => save.off[set] = None,
            Place::Worn(slot) => save.worn[slot as usize] = None,
            Place::Charm(n) => save.charms[n] = None,
        }
    }
}

/// What is on the page of a place, one below the other.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fits {
    Thing(u32),
    Use(Use),
    Nothing,
}

impl Game {
    /// What would go there: what is there already first, then the best.
    fn fitting(&self, place: Place) -> Vec<Fits> {
        let save = &self.save;
        if place == Place::Ready {
            return Use::ALL.into_iter().map(Fits::Use).collect();
        }
        let here = place.holds(save).map(|t| t.id);
        let mut all: Vec<&Thing> = save.pack.iter().filter(|t| place.takes(t)).collect();
        all.sort_by(|a, b| (here == Some(b.id)).cmp(&(here == Some(a.id))).then(b.pace().total_cmp(&a.pace())).then(b.strength().total_cmp(&a.strength())).then(b.rarity().cmp(&a.rarity())).then(a.id.cmp(&b.id)));
        let mut rows: Vec<Fits> = all.iter().map(|t| Fits::Thing(t.id)).collect();
        if here.is_some() && !matches!(place, Place::Hand(_)) {
            rows.push(Fits::Nothing);
        }
        rows
    }

    /// The page of oneself.
    pub(super) fn view_you(&self, at: usize, v: &mut View) {
        let save = &self.save;
        v.shape = Shape::Doll;
        v.figure = true;
        v.text = format!("{} GOLD", save.gold);
        for (place, _) in PLACES {
            let mut r = match (place, place.holds(save)) {
                (Place::Ready, _) => {
                    let u = Use::ALL[usize::from(save.ready_use) % Use::ALL.len()];
                    Row { text: u.facts().0.into(), icon: Some(Icon::Use(u)), right: save.count(u).to_string(), ..Row::default() }
                }
                (_, Some(t)) => Row { on: false, right: String::new(), ..thing_row(save, t) },
                _ => Row { tone: Tone::Dim, ..Row::default() },
            };
            r.off = place.is_full(save);
            v.rows.push(r);
        }
        let place = PLACES[at.min(PLACES.len() - 1)].0;
        v.detail = match (place, place.holds(save)) {
            (Place::Ready, _) => {
                let u = Use::ALL[usize::from(save.ready_use) % Use::ALL.len()];
                vec![(u.facts().0.into(), Tone::Gold), (place.name().into(), Tone::Dim), (u.facts().1.into(), Tone::Plain)]
            }
            _ if place.is_full(save) => vec![("BOTH HANDS ARE FULL".into(), Tone::Dim), (place.name().into(), Tone::Dim)],
            (_, Some(t)) => {
                let mut all = self.detail_against(t, None);
                all.insert(1, (place.name().into(), Tone::Dim));
                all
            }
            _ => vec![("NOTHING THERE".into(), Tone::Dim), (place.name().into(), Tone::Dim)],
        };
        v.gauges = self.gauges();
        v.lines = self.about_you();
        v.hint = format!("(A) CHANGE IT   (X) {}   (Y) WEAR THE BEST   (B) BACK", if matches!(place, Place::Worn(_)) { "HOW IT LOOKS" } else { "THE RACK" });
    }

    fn gauges(&self) -> Vec<Gauge> {
        let (save, sum, b) = (&self.save, &self.sum, &self.body);
        let of = |name, now: f32, all: f32, tone| Gauge { name, right: format!("{now:.0} OF {all:.0}"), full: now / all.max(1.0), tone };
        let harm = |set: usize| {
            let with = Save { hand: set as u8, ..save.clone() };
            with.arm().map_or(0.0, |t| t.pace() * with.sum().more(Perk::Might) * super::save::usual_harm(save.level as f32) / super::save::usual_harm(1.0))
        };
        let (first, second) = (harm(0), harm(1));
        let most = first.max(second).max(1.0);
        vec![
            of("LIFE", b.life.max(0.0), b.max_life, Tone::Bad),
            of("SPIRIT", b.spirit, b.max_spirit, Tone::Touch(crate::data::arms::Element::Frost)),
            of("BREATH", b.breath, b.max_breath, Tone::Good),
            Gauge { name: "TO LEVEL", right: format!("{:.0}%", save.lesson as f32 / save.needed() as f32 * 100.0), full: save.lesson as f32 / save.needed() as f32, tone: Tone::Gold },
            Gauge { name: "HARM I", right: format!("{first:.0} /S"), full: first / most, tone: Tone::Plain },
            Gauge { name: "HARM II", right: format!("{second:.0} /S"), full: second / most, tone: Tone::Plain },
            Gauge { name: "ARMOUR", right: format!("{:.0}%", 100.0 - sum.less(Perk::Armour) * 100.0), full: 1.0 - sum.less(Perk::Armour), tone: Tone::Plain },
            Gauge { name: "WEIGHT", right: save.burden().name().into(), full: f32::from(save.stones()) / f32::from(Burden::MOST), tone: Tone::Plain },
            Gauge { name: "ART", right: format!("{:.0}%", b.art * 100.0), full: b.art, tone: Tone::Touch(self.art().element) },
        ]
    }

    /// Who they are, and the rules of their own that they have picked up.
    fn about_you(&self) -> Vec<(String, Tone)> {
        let save = &self.save;
        let mut all = vec![(save.name.clone(), Tone::Gold), (format!("LEVEL {} {} {}", save.level, save.people().name, save.calling().name), Tone::Plain)];
        if save.points > 0 {
            all.push((format!("{} TO SPEND ON SKILLS", save.points), Tone::Good));
        }
        all.extend(save.suits_on().into_iter().filter(|(_, n)| *n > 1).map(|(suit, n)| (format!("{} {n} OF {}", suit.facts().name, suits::PLACES.len()), Tone::Gold)));
        match save.boons.len() {
            0 => {}
            1 => all.push(("ONE GIFT OF THE DARK".into(), Tone::Dim)),
            n => all.push((format!("{n} GIFTS OF THE DARK"), Tone::Dim)),
        }
        all.extend(Perk::ALL.iter().filter(|p| p.is_rule() && self.sum.has(**p)).map(|p| (p.text(1), Tone::Gold)));
        all
    }

    /// What was taken out of hands since they went down, and what all of it comes to.
    pub(super) fn view_gifts(&self, at: usize, v: &mut View) {
        let save = &self.save;
        v.text = format!("{} CARRIED", save.boons.len());
        for (floor, boon) in &save.boons {
            let b = &BOONS[usize::from(*boon) % BOONS.len()];
            v.rows.push(Row { text: b.name.into(), right: match crate::data::regions::vigil_level(*floor) { Some(level) => format!("LEVEL {level}"), None => format!("FLOOR {}", crate::data::regions::depth(*floor)) }, tone: if b.bargain { Tone::Bad } else { Tone::Gold }, ..Row::default() });
        }
        let Some((_, boon)) = save.boons.get(at) else {
            v.detail = vec![("NOTHING YET.".into(), Tone::Gold), (if self.vigil.is_some() { "IN EVERY CAMP A HAND COMES UP OUT OF THE STONE AND HOLDS OUT THREE THINGS. YOU MAY TAKE ONE." } else { "ON EVERY FLOOR A HAND COMES UP OUT OF THE STONE, NEAR WHERE YOU COME IN, AND HOLDS OUT THREE THINGS. YOU MAY TAKE ONE." }.into(), Tone::Plain), (if self.vigil.is_some() { "THEY ARE YOURS UNTIL THE VIGIL IS OVER." } else { "THEY ARE YOURS UNTIL YOU GO DOWN FROM THE TOWN AFRESH. THE LONGER YOU STAY DOWN, THE MORE YOU ARE." }.into(), Tone::Dim)];
            return;
        };
        let b = &BOONS[usize::from(*boon) % BOONS.len()];
        v.detail = vec![(b.name.into(), Tone::Gold)];
        v.detail.extend(b.perks.iter().map(|(p, n)| (p.text(*n), if *n < 0 { Tone::Bad } else { Tone::Good })));
        v.detail.push((b.about.into(), Tone::Dim));
        v.detail.push((String::new(), Tone::Plain));
        let mut all = Sum::default();
        save.boons.iter().for_each(|(_, b)| all.add(BOONS[usize::from(*b) % BOONS.len()].perks));
        v.detail.push(("ALL OF THEM TOGETHER".into(), Tone::Dim));
        v.detail.extend(Perk::ALL.iter().filter(|p| all.get(**p) != 0).map(|p| (p.text(all.get(*p)), if all.get(*p) < 0 { Tone::Bad } else { Tone::Plain })));
    }

    /// What would go in one of the places, beside what is there.
    pub(super) fn view_fit(&self, place: usize, at: usize, v: &mut View) {
        let place = PLACES[place % PLACES.len()].0;
        let save = &self.save;
        (v.title, v.figure) = (place.name().into(), true);
        let here = place.holds(save);
        let rows = self.fitting(place);
        v.rows = rows.iter().map(|f| match f {
            Fits::Thing(id) => save.thing(*id).map_or_else(Row::default, |t| {
                let on = here.is_some_and(|h| h.id == t.id);
                Row { on, right: if on { "THERE NOW".into() } else if save.is_on(t.id) { "ELSEWHERE ON YOU".into() } else { String::new() }, ..thing_row(save, t) }
            }),
            Fits::Use(u) => Row { text: u.facts().0.into(), right: save.count(*u).to_string(), icon: Some(Icon::Use(*u)), on: save.ready_use == *u as u8, off: save.count(*u) == 0, ..Row::default() },
            Fits::Nothing => Row { text: "TAKE IT OFF".into(), tone: Tone::Dim, ..Row::default() },
        }).collect();
        v.detail = match rows.get(at) {
            Some(Fits::Thing(id)) => save.thing(*id).map_or_else(Vec::new, |t| self.detail_against(t, here)),
            Some(Fits::Use(u)) => vec![(u.facts().0.into(), Tone::Gold), (u.facts().1.into(), Tone::Plain)],
            Some(Fits::Nothing) => Vec::new(),
            None => vec![("NOTHING YOU CARRY GOES THERE.".into(), Tone::Dim)],
        };
        v.trying = rows.get(at).and_then(|f| if let Fits::Thing(id) = f { Some((place, *id)) } else { None });
        v.hint = "(A) PUT IT THERE   (B) BACK".into();
    }

    pub(super) fn choose_fit(&mut self, place: usize, at: usize) {
        let place = PLACES[place % PLACES.len()].0;
        let done = match self.fitting(place).get(at) {
            Some(Fits::Thing(id)) => {
                if let Some(t) = self.save.pack.iter_mut().find(|t| t.id == *id) {
                    t.fresh = false;
                }
                place.put(&mut self.save, *id)
            }
            Some(Fits::Use(u)) => {
                self.save.ready_use = *u as u8;
                true
            }
            Some(Fits::Nothing) => {
                place.clear(&mut self.save);
                true
            }
            None => false,
        };
        if !done {
            return self.sound(Snd::Deny);
        }
        self.tally();
        self.sound(Snd::Accept);
        self.fx.push(Fx::Saved);
        self.pages.pop();
    }

    /// The other button: how a place looks, or the rack.
    pub(super) fn open_look(&mut self, at: usize) {
        self.sound(Snd::Accept);
        self.open(match PLACES.get(at) {
            Some((Place::Worn(slot), _)) => Page::Face(*slot),
            _ => Page::Rack,
        });
    }

    pub(super) fn open_place(&mut self, at: usize) {
        if PLACES.get(at).is_some_and(|(p, _)| p.is_full(&self.save)) {
            return self.sound(Snd::Deny);
        }
        self.sound(Snd::Accept);
        self.open(Page::Fit(at));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::suits::Suit;

    #[test]
    fn whatever_fits_a_place_goes_there_and_can_be_taken_off_again() {
        let mut game = Game::new(Save::new("A", 0, 0, 3));
        for slot in Slot::ALL {
            game.save.gain(if Slot::PLAIN.contains(&slot) || slot == Slot::Shield { What::Worn(slot) } else { What::Piece(Suit::Watch, slot) }, 2, Vec::new(), None);
        }
        for charm in 0..4 {
            game.save.gain(What::Charm(charm), 0, Vec::new(), None);
        }
        for (i, (place, _)) in PLACES.iter().enumerate() {
            let mut n = 0;
            while let Some(Fits::Thing(id)) = game.fitting(*place).get(n).copied() {
                n += 1;
                if place.is_full(&game.save) {
                    continue;
                }
                let was = place.holds(&game.save).map(|t| t.id);
                game.choose_fit(i, n - 1);
                let now = place.holds(&game.save).map(|t| t.id);
                assert!(now == Some(id) || now == was, "{place:?} holds neither");
                assert!(game.save.hands.iter().all(Option::is_some), "{place:?} left a hand with nothing in it");
            }
            if let Some(off) = game.fitting(*place).iter().position(|f| *f == Fits::Nothing) {
                game.choose_fit(i, off);
                assert!(place.holds(&game.save).is_none());
            }
        }
        let on: Vec<u32> = game.save.charms.iter().flatten().copied().collect();
        assert!(on.iter().enumerate().all(|(i, c)| !on[..i].contains(c)));
    }
}
