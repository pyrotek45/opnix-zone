//! What is worn, all of it together: how heavily one is dressed, how much of each suit is on,
//! how it looks, which need not be what it is, and whole outfits kept ready on a rack.

use super::{
    game::{Fx, Game, Snd},
    menu::{Page, Row, Tone, View, icon_of},
    save::{CHARMS_WORN, Save},
};
use crate::data::{
    gear::{Quality, Slot, Thing, What},
    perks::Sum,
    suits::{Burden, PLACES, Suit, Together, Weight},
};
use serde::{Deserialize, Serialize};

/// How many outfits the rack holds.
pub const PEGS: usize = 3;

/// How one place is shown, whatever is worn there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shown {
    #[default]
    AsItIs,
    Hidden,
    Like(Suit),
}

/// What cloth can be dyed, and with what. The first is no dye at all.
pub const DYES: [(&str, Option<u32>); 16] = [
    ("AS IT CAME", None), ("GRAVE BLACK", Some(0x10_10_14)), ("OLD BLOOD", Some(0x5e_10_10)), ("RUST", Some(0x7a_3a_18)), ("MUSTARD", Some(0x8a_6a_1c)), ("MOSS", Some(0x34_44_1c)), ("DEEP WATER", Some(0x14_46_48)),
    ("LAST LIGHT", Some(0x24_38_66)), ("BRUISE", Some(0x44_24_50)), ("MOTH", Some(0x7c_70_58)), ("ASH", Some(0x62_62_66)), ("BONE", Some(0xb8_ae_94)),
    // Won on the endless vigil ([`crate::data::vows`]).
    ("LIVE COAL", Some(0xd8_4a_12)), ("CLOTH OF GOLD", Some(0xd8_a0_28)), ("GHOST LIGHT", Some(0x58_e0_c8)), ("STARLIGHT", Some(0x9c_7c_f0)),
];

/// How somebody chose to look.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Wardrobe {
    /// By [`Slot`]; those past the end are as they are.
    pub shown: Vec<Shown>,
    pub dye: u8,
    /// Every piece that was ever theirs.
    pub known: Vec<(Suit, Slot)>,
    pub rack: Vec<Outfit>,
}

/// Everything that is on, by the number of each thing.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Outfit {
    pub hands: [Option<u32>; 2],
    pub off: [Option<u32>; 2],
    pub worn: [Option<u32>; Slot::COUNT],
    pub charms: [Option<u32>; CHARMS_WORN],
}

/// One thing as others see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Seen {
    pub what: What,
    pub tier: u8,
    pub named: Option<u8>,
    pub quality: Quality,
}

impl Seen {
    pub fn of(t: &Thing) -> Self {
        Self { what: t.what, tier: t.tier, named: t.named, quality: t.quality() }
    }
}

/// Every piece on somebody, as they are seen, and the colour their cloth is dyed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Dressed {
    pub worn: [Option<Seen>; Slot::COUNT],
    pub dye: Option<u32>,
}

impl Dressed {
    pub fn at(&self, slot: Slot) -> Option<Seen> {
        self.worn[slot as usize]
    }
}

impl Wardrobe {
    pub fn shown(&self, slot: Slot) -> Shown {
        self.shown.get(slot as usize).copied().unwrap_or_default()
    }

    pub fn show(&mut self, slot: Slot, how: Shown) {
        self.shown.resize(Slot::COUNT, Shown::AsItIs);
        self.shown[slot as usize] = how;
    }

    pub fn learn(&mut self, what: What) {
        if let What::Piece(suit, slot) = what && !self.known.contains(&(suit, slot)) {
            self.known.push((suit, slot));
        }
    }

    pub fn dyed(&self) -> Option<u32> {
        DYES[usize::from(self.dye) % DYES.len()].1
    }
}

impl Save {
    fn dressed_in(&self) -> impl Iterator<Item = &Thing> {
        self.worn.iter().flatten().filter_map(|id| self.thing(*id))
    }

    /// How heavy everything worn is.
    pub fn stones(&self) -> u8 {
        self.dressed_in().map(|t| t.what.weight().map_or(0, Weight::stones)).sum()
    }

    pub fn burden(&self) -> Burden {
        Burden::of(self.stones())
    }

    /// How many pieces of this suit are on.
    pub fn pieces_of(&self, suit: Suit) -> u8 {
        self.dressed_in().filter(|t| matches!(t.what, What::Piece(s, _) if s == suit)).count() as u8
    }

    /// Every suit of which there is anything on, and how many pieces: the most first.
    pub fn suits_on(&self) -> Vec<(Suit, u8)> {
        let mut all: Vec<(Suit, u8)> = Suit::ALL.into_iter().map(|s| (s, self.pieces_of(s))).filter(|(_, n)| *n > 0).collect();
        all.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        all
    }

    /// What all of it does together, beyond what each piece does.
    pub(super) fn add_dress(&self, sum: &mut Sum) {
        sum.add(self.burden().perks());
        for (suit, pieces) in self.suits_on() {
            suit.facts().together.iter().filter(|t| t.pieces <= pieces).for_each(|t| sum.add(t.perks));
        }
    }

    /// Everything on them, the way they chose to be seen.
    pub fn dressed(&self) -> Dressed {
        let worn = std::array::from_fn(|i| {
            let slot = Slot::ALL[i];
            let on = self.worn[i].and_then(|id| self.thing(id)).map(Seen::of);
            match self.wardrobe.shown(slot) {
                Shown::AsItIs => on,
                Shown::Hidden => None,
                Shown::Like(suit) => Some(Seen { what: What::Piece(suit, slot), tier: 0, named: None, quality: Quality::Fine }),
            }
        });
        Dressed { worn, dye: self.wardrobe.dyed() }
    }

    /// Takes what is on for an outfit, to be put on again later.
    pub fn hang_up(&mut self, peg: usize) {
        let now = Outfit { hands: self.hands, off: self.off, worn: self.worn, charms: self.charms };
        self.wardrobe.rack.resize(PEGS, Outfit::default());
        self.wardrobe.rack[peg % PEGS] = now;
    }

    pub fn outfit(&self, peg: usize) -> Option<&Outfit> {
        self.wardrobe.rack.get(peg).filter(|o| o.hands.iter().any(Option::is_some))
    }

    /// Puts a whole outfit on: whatever of it there still is. What is gone leaves what is on.
    pub fn put_on(&mut self, peg: usize) -> bool {
        let Some(outfit) = self.outfit(peg).cloned() else { return false };
        let there: Vec<u32> = self.pack.iter().map(|t| t.id).collect();
        let has = |id: Option<u32>| id.filter(|id| there.contains(id));
        let hands = outfit.hands.map(has);
        // Nobody is left with nothing to strike with, or with one blade in two hands.
        if let [Some(a), Some(b)] = hands && a != b {
            self.hands = [Some(a), Some(b)];
            self.off = outfit.off.map(has).map(|o| o.filter(|o| *o != a && *o != b));
        }
        for (i, id) in outfit.worn.iter().enumerate() {
            self.worn[i] = if id.is_none() { None } else { has(*id).or(self.worn[i]) };
        }
        self.charms = outfit.charms.map(has);
        true
    }

    /// Puts on the best there is for every place: of one weight, if one is asked for and there
    /// is any. What is worn already counts for a little more, so that a suit is not broken up
    /// for nothing.
    pub fn dress_well(&mut self, weight: Option<Weight>) {
        for slot in PLACES {
            let worth = |t: &Thing| {
                let suit = if let What::Piece(s, _) = t.what { f32::from(self.pieces_of(s)) * SUIT_COUNTS } else { 0.0 };
                let fits = if weight.is_some() && t.what.weight() == weight { FITS_COUNTS } else { 0.0 };
                t.strength() + f32::from(t.rarity()) * RARE_COUNTS + suit + fits
            };
            let best = self.pack.iter().filter(|t| t.what.slot() == Some(slot)).max_by(|a, b| worth(a).total_cmp(&worth(b))).map(|t| t.id);
            self.worn[slot as usize] = best.or(self.worn[slot as usize]);
        }
    }
}

/// What a step of rarity is worth, in tiers, when choosing what to put on; and what each piece
/// of the same suit is, and being of the weight that was asked for.
const RARE_COUNTS: f32 = 0.7;
const SUIT_COUNTS: f32 = 0.35;
const FITS_COUNTS: f32 = 100.0;

/// What can be done at the rack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Peg {
    PutOn(usize),
    HangUp(usize),
    Best(Option<Weight>),
    Dye,
    Plain,
}

const PEG_NAMES: [&str; PEGS] = ["I", "II", "III"];

impl Game {
    fn pegs(&self) -> Vec<(Row, Peg)> {
        let save = &self.save;
        let row = |text: String, right: &str| Row { text, right: right.into(), ..Row::default() };
        let mut all = Vec::new();
        for (peg, name) in PEG_NAMES.iter().enumerate() {
            let kept = save.outfit(peg);
            let on = kept.is_some_and(|o| o.worn == save.worn && o.hands == save.hands && o.off == save.off && o.charms == save.charms);
            all.push((Row { on, off: kept.is_none(), ..row(format!("PUT ON OUTFIT {name}"), if on { "ON NOW" } else if kept.is_none() { "NOTHING YET" } else { "" }) }, Peg::PutOn(peg)));
        }
        for (peg, name) in PEG_NAMES.iter().enumerate() {
            all.push((row(format!("KEEP WHAT IS ON AS {name}"), ""), Peg::HangUp(peg)));
        }
        all.push((row("PUT ON THE BEST THERE IS".into(), ""), Peg::Best(None)));
        for weight in [Weight::Light, Weight::Middling, Weight::Heavy] {
            all.push((row(format!("THE BEST THAT IS {}", weight.name()), ""), Peg::Best(Some(weight))));
        }
        let dye = DYES[usize::from(save.wardrobe.dye) % DYES.len()].0;
        all.push((row("DYE THE CLOTH".into(), dye), Peg::Dye));
        all.push((row("SHOW EVERYTHING AS IT IS".into(), ""), Peg::Plain));
        all
    }

    pub(super) fn view_rack(&self, at: usize, v: &mut View) {
        let pegs = self.pegs();
        (v.title, v.figure) = ("THE RACK".into(), true);
        v.detail = match pegs.get(at).map(|p| p.1) {
            Some(Peg::PutOn(peg)) => {
                let mut all = vec![(format!("OUTFIT {}", PEG_NAMES[peg]), Tone::Gold)];
                match self.save.outfit(peg) {
                    Some(o) => all.extend(o.hands.iter().chain(&o.off).chain(&o.worn).chain(&o.charms).flatten().filter_map(|id| self.save.thing(*id)).map(|t| (t.name(), Tone::Rare(t.rarity())))),
                    None => all.push(("KEEP WHAT IS ON FIRST. THEN IT CAN BE PUT ON AGAIN FROM HERE, ALL AT ONCE.".into(), Tone::Dim)),
                }
                all
            }
            Some(Peg::HangUp(_)) => vec![("EVERYTHING THAT IS ON, BOTH HANDS OF BOTH SETS AND THE CHARMS WITH IT.".into(), Tone::Plain)],
            Some(Peg::Best(_)) => vec![("FOR EVERY PLACE THE BEST YOU CARRY. PIECES OF A SUIT YOU ARE WEARING COUNT FOR MORE.".into(), Tone::Plain)],
            Some(Peg::Dye) => vec![("CLOTH, CLOAKS AND LEATHER. METAL TAKES NO DYE. CHOOSE AGAIN FOR THE NEXT ONE.".into(), Tone::Plain), ("THE BRIGHTEST ARE WON ON THE ENDLESS VIGIL.".into(), Tone::Dim)],
            _ => vec![("EVERY PLACE SHOWS WHAT IS REALLY ON IT AGAIN.".into(), Tone::Plain)],
        };
        v.detail.push((String::new(), Tone::Plain));
        v.detail.extend(self.dress_lines());
        v.rows = pegs.into_iter().map(|p| p.0).collect();
        v.hint = "(A) DO THAT   (B) BACK".into();
    }

    pub(super) fn choose_peg(&mut self, at: usize) {
        let Some((_, peg)) = self.pegs().into_iter().nth(at) else { return };
        match peg {
            Peg::PutOn(peg) => if !self.save.put_on(peg) { return self.sound(Snd::Deny) },
            Peg::HangUp(peg) => self.save.hang_up(peg),
            Peg::Best(weight) => self.save.dress_well(weight),
            Peg::Dye => {
                let all = DYES.len() as u8;
                self.save.wardrobe.dye = (1..=all).map(|n| (self.save.wardrobe.dye + n) % all).find(|d| self.save.has_dye(*d)).unwrap_or(0);
            }
            Peg::Plain => self.save.wardrobe.shown.clear(),
        }
        self.tally();
        self.sound(Snd::Accept);
        self.fx.push(Fx::Saved);
    }

    /// How heavily one is dressed, and how much of which suit.
    pub(super) fn dress_lines(&self) -> Vec<(String, Tone)> {
        let burden = self.save.burden();
        let mut all = vec![(format!("DRESSED {}: {}", burden.name(), burden.perks().iter().map(|(p, n)| p.text(*n)).collect::<Vec<_>>().join(", ")), Tone::Plain)];
        for (suit, pieces) in self.save.suits_on() {
            all.push((format!("{} {pieces} OF {}", suit.facts().name, PLACES.len()), Tone::Gold));
        }
        all
    }

    /// How a place can be made to look: as it is, not at all, or like anything one ever had.
    fn faces_of(&self, slot: Slot) -> Vec<Shown> {
        let mut all = vec![Shown::AsItIs, Shown::Hidden];
        all.extend(Suit::ALL.into_iter().filter(|s| self.save.wardrobe.known.contains(&(*s, slot))).map(Shown::Like));
        all
    }

    pub(super) fn view_face(&self, slot: Slot, at: usize, v: &mut View) {
        let all = self.faces_of(slot);
        let now = self.save.wardrobe.shown(slot);
        (v.title, v.figure) = (format!("HOW THE {} LOOKS", slot.name()), true);
        v.rows = all.iter().map(|how| {
            let (text, icon) = match how {
                Shown::AsItIs => ("AS IT IS".into(), self.save.worn[slot as usize].and_then(|id| self.save.thing(id)).map(icon_of)),
                Shown::Hidden => ("NOT SHOWN".into(), None),
                Shown::Like(suit) => (suit.piece(slot).to_string(), Some(super::menu::Icon::Piece(*suit, slot))),
            };
            Row { text, icon, on: *how == now, ..Row::default() }
        }).collect();
        v.looking = all.get(at).map(|how| (slot, *how));
        v.detail = vec![
            ("ONLY HOW IT LOOKS. WHAT IT DOES STAYS WITH WHAT IS REALLY ON.".into(), Tone::Plain),
            (format!("{} OF {} PIECES FOR THIS PLACE HAVE BEEN YOURS.", all.len() - 2, Suit::ALL.len()), Tone::Dim),
        ];
        v.hint = "(A) LOOK LIKE THAT   (B) BACK".into();
    }

    pub(super) fn choose_face(&mut self, slot: Slot, at: usize) {
        let Some(how) = self.faces_of(slot).get(at).copied() else { return self.sound(Snd::Deny) };
        self.save.wardrobe.show(slot, how);
        self.sound(Snd::Accept);
        self.fx.push(Fx::Saved);
        if matches!(self.pages.last().map(|p| &p.page), Some(Page::Face(_))) {
            self.pages.pop();
        }
    }
}

/// What a suit does together, a line for each step, and which of them are had.
pub fn together_lines(suit: Suit, on: u8) -> Vec<(String, Tone)> {
    let f = suit.facts();
    let mut all = vec![(format!("{}, {}: {on} OF {} ON", f.name, f.weight.name(), PLACES.len()), Tone::Gold)];
    all.extend(f.together.iter().map(|Together { pieces, perks }| {
        let does = perks.iter().map(|(p, n)| p.text(*n)).collect::<Vec<_>>().join(", ");
        (format!("{pieces}: {does}"), if *pieces <= on { Tone::Good } else { Tone::Dim })
    }));
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::perks::Perk;

    fn in_a(suit: Suit) -> Save {
        let mut save = Save::new("A", 0, 0, 1);
        for slot in PLACES {
            let id = save.gain(What::Piece(suit, slot), 2, Vec::new(), None);
            save.wear(id);
        }
        save
    }

    #[test]
    fn a_whole_suit_does_more_than_its_pieces() {
        let save = in_a(Suit::Quiet);
        assert_eq!((save.pieces_of(Suit::Quiet), save.burden()), (9, Burden::Ironclad));
        assert!(save.sum().has(Perk::Reaper));
        let mut less = save.clone();
        less.worn[Slot::Cap as usize] = None;
        less.worn[Slot::Belt as usize] = None;
        less.worn[Slot::Legs as usize] = None;
        assert!(!less.sum().has(Perk::Reaper) && less.sum().has(Perk::Softfoot));
    }

    #[test]
    fn an_outfit_comes_back_as_it_was_and_without_what_was_sold() {
        let mut save = in_a(Suit::Ossuary);
        save.hang_up(0);
        let was = (save.worn, save.hands, save.off);
        assert!(!save.put_on(1));
        for slot in PLACES {
            let id = save.gain(What::Piece(Suit::Mourner, slot), 5, Vec::new(), None);
            save.wear(id);
        }
        assert_eq!(save.burden(), Burden::Quick);
        assert!(save.put_on(0));
        assert_eq!((save.worn, save.hands, save.off), was);
        let gone = save.worn[Slot::Mask as usize].unwrap();
        save.dress_well(Some(Weight::Light));
        save.pack.retain(|t| t.id != gone);
        let mask = save.worn[Slot::Mask as usize];
        assert!(save.put_on(0) && save.worn[Slot::Mask as usize] == mask && save.pieces_of(Suit::Ossuary) == 8);
    }

    #[test]
    fn a_place_can_look_like_anything_that_was_ever_had() {
        let mut save = in_a(Suit::Redhand);
        save.wardrobe.show(Slot::Cap, Shown::Hidden);
        save.wardrobe.show(Slot::Cloak, Shown::Like(Suit::Crowfather));
        let seen = save.dressed();
        assert!(seen.at(Slot::Cap).is_none() && save.pieces_of(Suit::Redhand) == 9);
        assert_eq!(seen.at(Slot::Cloak).map(|s| s.what), Some(What::Piece(Suit::Crowfather, Slot::Cloak)));
        assert!(PLACES.iter().all(|p| save.wardrobe.known.contains(&(Suit::Redhand, *p))));
    }
}
