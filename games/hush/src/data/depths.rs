//! How it gets worse. Things are stronger on every floor by themselves
//! ([`super::regions::level`]); this is what they *learn*, every few floors: to give less
//! rest, to come at one together, to strike once more when it seemed to be over. Each is told
//! to whoever comes down, once, on the floor where it begins.

use super::foes::Omen;

/// What foes are like from some depth on.
#[derive(Clone, Copy, Debug)]
pub struct Menace {
    /// The first floor it is so on.
    pub from: u16,
    /// What is said when one gets there.
    pub warning: &'static str,
    /// Seconds from a mark to its blow, as a share of what it says in the table of foes.
    pub wind: f32,
    /// Seconds one stands open after its blows, likewise.
    pub open: f32,
    /// Seconds between one string of blows and the next, likewise.
    pub patience: f32,
    /// How fast they walk, likewise.
    pub pace: f32,
    /// How many may be striking at one and the same delver.
    pub at_once: usize,
    /// How likely a blow that used to be the last has one more after it.
    pub once_more: f32,
    /// How likely it is that a camp has one more in it.
    pub company: f32,
    /// How many of the old ones, with names, are about.
    pub great: usize,
    /// Metres from which they hear somebody walk, as a share of the usual.
    pub ears: f32,
}

/// The blow after the last one: always a ring, always this long after, so it can be learned.
pub const ONCE_MORE: &[(Omen, f32)] = &[(Omen::Ring, 0.58)];

/// From the top down. The marks close faster, but never faster than a hand can answer.
pub static MENACES: [Menace; 9] = [
    Menace { from: 1, warning: "", wind: 1.0, open: 1.0, patience: 1.0, pace: 1.0, at_once: 1, once_more: 0.0, company: 0.0, great: 1, ears: 1.0 },
    Menace { from: 4, warning: "TWO WILL COME AT YOU AT ONCE NOW.", wind: 1.0, open: 1.0, patience: 0.95, pace: 1.0, at_once: 2, once_more: 0.0, company: 0.10, great: 1, ears: 1.0 },
    Menace { from: 7, warning: "THEY HAVE LEARNT A SECOND BLOW. WAIT FOR IT.", wind: 0.98, open: 0.95, patience: 0.90, pace: 1.03, at_once: 2, once_more: 0.15, company: 0.15, great: 1, ears: 1.05 },
    Menace { from: 10, warning: "THEY KEEP CLOSER COMPANY DOWN HERE.", wind: 0.96, open: 0.90, patience: 0.85, pace: 1.06, at_once: 2, once_more: 0.20, company: 0.35, great: 2, ears: 1.10 },
    Menace { from: 13, warning: "THREE AT ONCE. KEEP A WALL BEHIND YOU.", wind: 0.94, open: 0.86, patience: 0.80, pace: 1.09, at_once: 3, once_more: 0.25, company: 0.40, great: 2, ears: 1.15 },
    Menace { from: 16, warning: "THEY DO NOT STAND OPEN FOR LONG ANY MORE.", wind: 0.92, open: 0.78, patience: 0.72, pace: 1.12, at_once: 3, once_more: 0.32, company: 0.45, great: 3, ears: 1.20 },
    Menace { from: 19, warning: "THE OLD ONES ARE MANY HERE, AND THEY HEAR WELL.", wind: 0.90, open: 0.74, patience: 0.66, pace: 1.15, at_once: 3, once_more: 0.40, company: 0.50, great: 4, ears: 1.35 },
    Menace { from: 22, warning: "NOTHING HERE STRIKES ONLY ONCE.", wind: 0.88, open: 0.70, patience: 0.60, pace: 1.18, at_once: 4, once_more: 0.60, company: 0.55, great: 4, ears: 1.40 },
    Menace { from: 28, warning: "BELOW THE BOTTOM. THEY HAVE ALL OF IT, AND NO PATIENCE.", wind: 0.84, open: 0.64, patience: 0.50, pace: 1.22, at_once: 4, once_more: 0.75, company: 0.80, great: 6, ears: 1.50 },
];

/// What they are like so many floors down.
pub fn at(depth: u16) -> &'static Menace {
    MENACES.iter().rev().find(|m| m.from <= depth).unwrap_or(&MENACES[0])
}

/// What to say to somebody who is so far down for the first time.
pub fn warning(depth: u16) -> Option<&'static str> {
    MENACES.iter().find(|m| m.from == depth && !m.warning.is_empty()).map(|m| m.warning)
}

/// The last of what they have learnt between one depth and another, for those who go down by
/// more than a floor at a time.
pub fn learnt(from: u16, to: u16) -> Option<&'static str> {
    MENACES.iter().rev().find(|m| from < m.from && m.from <= to && !m.warning.is_empty()).map(|m| m.warning)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::foes::Kind;

    #[test]
    fn it_only_ever_gets_worse() {
        for w in MENACES.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            assert!(a.from < b.from && a.wind >= b.wind && a.open >= b.open && a.patience >= b.patience && a.pace <= b.pace && a.at_once <= b.at_once && a.once_more <= b.once_more && a.company <= b.company && a.great <= b.great && a.ears <= b.ears, "{b:?}");
        }
        assert_eq!((at(1).from, at(6).from, at(7).from, at(400).from), (1, 4, 7, 28));
    }

    /// The least time anybody has from a mark to its blow, in seconds.
    const HAND: f32 = 0.30;

    #[test]
    fn every_mark_can_still_be_answered_at_the_bottom() {
        let quickest = MENACES[MENACES.len() - 1].wind;
        for kind in Kind::all() {
            for part in 0..3 {
                for mv in kind.moves(part) {
                    assert!(mv.wind * quickest >= HAND, "{kind:?} {mv:?}");
                }
            }
        }
    }
}
