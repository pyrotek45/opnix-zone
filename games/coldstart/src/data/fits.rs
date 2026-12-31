//! What can be hung on a gun, and what it can be painted with: parts that are found, bought, made and
//! traded, paints and charms that come with levels. What a gun wears is kept beside its seed.

use super::{
    guns::{Gun, parts},
    stuff::Rare,
};
use oz_core::{
    arsenal::{Caliber, SLOT_COUNT, WeaponDef, ammo_for, slot},
    model::Paint,
    rng::Rng,
};
use serde::{Deserialize, Serialize};

/// Where a part goes, in the order of [`oz_core::arsenal::SLOTS`].
pub const PLACES: [&str; SLOT_COUNT] = ["SIGHT", "MUZZLE", "BARREL", "UNDER IT", "MAGAZINE", "STOCK", "ROUNDS"];

/// Special rounds, by the names a caliber knows them by: one box of them fits whatever can fire them.
const ROUNDS: [&str; 10] = ["HOLLOW POINT", "ARMOR PIERCING", "INCENDIARY", "EXPLOSIVE", "SLUG", "DRAGON'S BREATH", "FLECHETTE", "THERMOBARIC", "NAPALM", "OVERCHARGE"];

/// A part for a gun, off it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Fit {
    /// Which of [`PLACES`].
    pub place: u8,
    /// Which of those that go there, from 1; for rounds it counts [`ROUNDS`].
    pub which: u8,
}

/// Every caliber there can be a round for.
const CALIBERS: [Caliber; 5] = [Caliber::Pistol, Caliber::Rifle, Caliber::Magnum, Caliber::Shell, Caliber::Rocket];

impl Fit {
    /// Every part there is.
    pub fn all() -> impl Iterator<Item = Fit> {
        parts().iter().take(slot::AMMO).enumerate().flat_map(|(p, v)| (1..v.len()).map(move |w| Fit { place: p as u8, which: w as u8 })).chain((1..=ROUNDS.len()).map(|w| Fit { place: slot::AMMO as u8, which: w as u8 }))
    }
    /// Any of them; the luckier, the more often a dear one.
    pub fn roll(rng: &mut Rng, luck: f32) -> Self {
        let least = Rare::roll(rng.unit(), luck).min(Rare::Great);
        let some: Vec<Fit> = Self::all().filter(|f| f.rare() == least).collect();
        rng.pick(&some).copied().unwrap_or(Fit { place: slot::OPTIC as u8, which: 1 })
    }
    /// There is such a one.
    pub fn is_real(self) -> bool {
        Self::all().any(|f| f == self)
    }
    /// What stands in the table for it: name, words and price.
    fn facts(self) -> (&'static str, &'static str, u32) {
        let (place, which) = (usize::from(self.place), usize::from(self.which));
        if place == slot::AMMO {
            let name = ROUNDS.get(which.wrapping_sub(1)).copied().unwrap_or(ROUNDS[0]);
            let of = CALIBERS.into_iter().chain([Caliber::Energy]).flat_map(ammo_for).find(|a| a.name == name);
            return of.map_or((name, "", 80), |a| (name, a.blurb, a.cost));
        }
        parts().get(place).and_then(|v| v.get(which)).map_or(("NOTHING", "", 0), |a| (a.name, a.blurb, a.cost))
    }
    pub fn name(self) -> &'static str {
        self.facts().0
    }
    /// What it does, in a line.
    pub fn about(self) -> String {
        match (usize::from(self.place), self.which) {
            (slot::MUZZLE, 2) => "THEY HEAR YOU FROM A THIRD AS FAR. LESS RANGE.".into(),
            (slot::MUZZLE, 4) => "LESS FLASH: HEARD FROM A LITTLE LESS FAR.".into(),
            (slot::UNDER, 3) => "CROUCH, AND IT HARDLY MOVES.".into(),
            (slot::UNDER, 5) => "CROUCH TO BRACE IT. SOME CONTROL ON YOUR FEET.".into(),
            (slot::OPTIC, 6) => "THE LONGEST GLASS THERE IS.".into(),
            (slot::AMMO, _) => match self.name() {
                "ARMOR PIERCING" | "FLECHETTE" => "GOES THROUGH ONE AND INTO THE NEXT.".into(),
                "INCENDIARY" | "DRAGON'S BREATH" | "NAPALM" => "SETS THEM BURNING. A LITTLE LESS HARM.".into(),
                "OVERCHARGE" => "+30% HARM, AND GOES THROUGH ONE INTO THE NEXT.".into(),
                _ => self.facts().1.to_uppercase(),
            },
            _ => self.facts().1.to_uppercase(),
        }
    }
    /// How hard it is to come by.
    pub fn rare(self) -> Rare {
        match self.facts().2 { 0..=90 => Rare::Plain, 91..=130 => Rare::Good, 131..=190 => Rare::Fine, _ => Rare::Great }
    }
    /// Tokens, before anybody haggles.
    pub fn worth(self) -> u32 {
        self.facts().2 / 6
    }
    /// Which of a gun's own list this is, if it goes on it at all.
    pub fn on(self, def: &WeaponDef) -> Option<u8> {
        let place = usize::from(self.place);
        if place == slot::AMMO {
            let at = ammo_for(def.caliber).iter().position(|a| a.name == self.name())?;
            return (at > 0).then_some(at as u8);
        }
        let part = parts().get(place)?.get(usize::from(self.which)).filter(|_| self.which > 0)?;
        // Light has no use for anything on the muzzle.
        (def.accepts(part.classes) && !(def.caliber == Caliber::Energy && place == slot::MUZZLE)).then_some(self.which)
    }
    /// The part that is on a gun there, or nothing if it is as plain as it can be.
    pub fn off(def: &WeaponDef, place: usize, at: u8) -> Option<Self> {
        if at == 0 { return None }
        if place == slot::AMMO {
            let name = ammo_for(def.caliber).get(usize::from(at))?.name;
            return ROUNDS.iter().position(|r| *r == name).map(|n| Fit { place: slot::AMMO as u8, which: n as u8 + 1 });
        }
        Some(Fit { place: place as u8, which: at })
    }
}

/// A place on a gun that is still as its maker left it.
const AS_MADE: u8 = u8::MAX;

/// What somebody has changed about a gun.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Worked {
    parts: [u8; SLOT_COUNT],
    /// Which of [`COATS`] and of [`CHARMS`]; the first of each is none.
    pub coat: u8,
    pub charm: u8,
}

impl Default for Worked {
    fn default() -> Self {
        Self::NOT
    }
}

impl Worked {
    /// As it came.
    pub const NOT: Self = Self { parts: [AS_MADE; SLOT_COUNT], coat: 0, charm: 0 };

    /// What is on it, when this is what its maker put there. What cannot be on it is not.
    pub fn over(&self, def: &WeaponDef, born: [u8; SLOT_COUNT]) -> [u8; SLOT_COUNT] {
        std::array::from_fn(|p| match self.parts[p] {
            AS_MADE => born[p],
            0 => 0,
            at => if Fit::off(def, p, at).and_then(|f| f.on(def)) == Some(at) { at } else { born[p] },
        })
    }
    /// With this one on it there, or with nothing.
    pub fn with(mut self, gun: &Gun, place: usize, at: u8) -> Self {
        self.parts[place] = if gun.born[place] == at { AS_MADE } else { at };
        self
    }
}

/// A way to paint a gun.
pub struct Coat {
    pub name: &'static str,
    /// The level of whoever may use it.
    pub level: u8,
    pub body: Paint,
    pub accent: Paint,
    pub furniture: Paint,
}

const fn c(name: &'static str, level: u8, body: Paint, accent: Paint, furniture: Paint) -> Coat {
    Coat { name, level, body, accent, furniture }
}

/// Every way to paint one. The first is how it was made.
pub static COATS: [Coat; 20] = [
    c("AS IT WAS MADE", 1, Paint::Metal, Paint::Metal, Paint::Metal),
    c("NIGHT SHIFT", 1, Paint::Polymer, Paint::Gunmetal, Paint::Dark),
    c("OLD BARRACKS", 1, Paint::Olive, Paint::Gunmetal, Paint::Walnut),
    c("SALT FLAT", 1, Paint::Tan, Paint::Cream, Paint::Canvas),
    c("TOMATO SOUP", 2, Paint::Coral, Paint::Cream, Paint::Polymer),
    c("SCHOOL BUS", 3, Paint::Mustard, Paint::Polymer, Paint::Rubber),
    c("SWIMMING POOL", 4, Paint::Teal, Paint::Porcelain, Paint::Navy),
    c("GRANDMOTHER", 5, Paint::Blush, Paint::Linen, Paint::Oak),
    c("WOODLAND", 6, Paint::Armour, Paint::Olive, Paint::Walnut),
    c("FIRST SNOW", 7, Paint::Snow, Paint::Porcelain, Paint::Haze),
    c("DUNES", 8, Paint::ArmourSand, Paint::Tan, Paint::Sandstone),
    c("LAUNDRETTE", 9, Paint::Haze, Paint::Porcelain, Paint::Rose),
    c("LEFT IN THE RAIN", 10, Paint::Rust, Paint::Copper, Paint::Burnt),
    c("NIGHT CLUB", 12, Paint::Purple, Paint::Violet, Paint::Polymer),
    c("EXIT SIGN", 14, Paint::Polymer, Paint::Green, Paint::Petrol),
    c("LAST TRAIN", 16, Paint::Navy, Paint::Red, Paint::Steel),
    c("COPPER PIPES", 18, Paint::Copper, Paint::Gold, Paint::Walnut),
    c("DEEP WATER", 20, Paint::Petrol, Paint::Aether, Paint::Slate),
    c("WEDDING RING", 24, Paint::Gold, Paint::Porcelain, Paint::Cream),
    c("THE SUN, REMEMBERED", 30, Paint::Gold, Paint::Glow, Paint::Burnt),
];

/// What can hang from one, and the level of whoever may hang it there. The first is nothing.
pub static CHARMS: [(&str, u8); 13] = [
    ("NOTHING", 1), ("BRASS KEY", 1), ("LUCKY DIE", 2), ("LITTLE BELL", 3), ("RUBBER DUCK", 5), ("FOOTBALL", 6), ("PAPER LANTERN", 8), ("TEACUP", 10), ("DOG TAG", 12), ("BROKEN BULB", 15), ("TINY SKULL", 18),
    ("GLASS HEART", 22), ("A PIECE OF THE SUN", 28),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_has_words_a_price_and_a_gun_it_goes_on() {
        use crate::data::guns::{GunKind, GunSeed, Maker};
        let mut guns = Vec::new();
        for (n, kind) in GunKind::ALL.into_iter().enumerate() {
            for maker in [Maker::Hollis, Maker::Meridian] { guns.push(GunSeed { seed: n as u32, maker, kind, rare: Rare::Plain, level: 5, worked: Worked::NOT }.build()) }
        }
        for f in Fit::all() {
            assert!(f.is_real() && !f.name().is_empty() && !f.about().is_empty() && f.worth() > 5, "{f:?}");
            assert!(guns.iter().any(|g| f.on(&g.def).is_some()), "{} goes on nothing", f.name());
            for g in &guns {
                let Some(at) = f.on(&g.def) else { continue };
                assert_eq!(Fit::off(&g.def, usize::from(f.place), at), Some(f));
            }
        }
        assert!(Fit::all().count() > 40);
    }
}
