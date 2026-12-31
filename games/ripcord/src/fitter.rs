//! Puts a top together out of what somebody owns, for whoever would rather play than tinker.

use crate::{
    kit::Build,
    parts::{Id, STATS, Slot},
    purse,
    rules::Tribe,
};
use oz_arcade::save::Profile;

/// What a top should be good at: how much each number counts (in the order of
/// [`crate::parts::STAT_NAMES`]).
pub struct Aim {
    pub name: &'static str,
    pub counts: [f32; STATS],
}

pub const AIMS: [Aim; 4] = [
    Aim { name: "A BIT OF ALL", counts: [1.0, 1.0, 0.9, 1.0, 0.6] },
    Aim { name: "ATTACK", counts: [2.2, 0.4, 1.3, 0.6, 0.6] },
    Aim { name: "GUARD", counts: [0.5, 2.2, 0.4, 1.0, 1.3] },
    Aim { name: "STAMINA", counts: [0.5, 0.9, 0.5, 2.4, 0.4] },
];

/// What a rule, a twist, an awake family and a duet are worth beside the numbers. (Rules get
/// stronger with rarity, so that counts too.)
const RULE: f32 = 1.6;
const TWIST: f32 = 1.5;
const RARER: f32 = 1.1;
const THREE: f32 = 5.0;
const FIVE: f32 = 9.0;
const DUET: f32 = 4.0;
/// After so many rounds of exchanging one part at a time nothing gets better any more.
const ROUNDS: usize = 4;

/// How well a top does what it should.
pub fn worth(b: &Build, aim: &Aim) -> f32 {
    let numbers: f32 = b.stats().iter().zip(aim.counts).map(|(s, k)| s * k).sum();
    let parts: f32 = b.parts.iter().map(|id| id.part()).map(|p| p.rules.len() as f32 * RULE + p.twists.len() as f32 * TWIST + p.rare as usize as f32 * RARER).sum();
    let families: f32 = Tribe::ALL.iter().map(|t| match b.tribe(*t) { 0..=2 => 0.0, 3..=4 => THREE, _ => THREE + FIVE }).sum();
    numbers + parts + families + b.duets().count() as f32 * DUET
}

fn with(b: &Build, p: &Profile, id: Id) -> Build {
    let (mut b, i) = (*b, id.slot() as usize);
    (b.parts[i], b.levels[i], b.stamps[i]) = (id, purse::part_level(p, id), purse::stamp(p, id));
    b
}

/// The best top for this that can be made of what is owned.
pub fn best(p: &Profile, aim: &Aim) -> Build {
    let all = Slot::ALL.map(|s| purse::owned(p, s));
    // (Once from the top in hand, and once from each tribe, so a family is found that no single
    // exchange would lead to.)
    let now = purse::build(p);
    let mut starts = vec![now];
    starts.extend(Tribe::ALL.map(|t| all.iter().filter_map(|own| own.iter().find(|id| id.part().tribe == t)).fold(now, |b, id| with(&b, p, *id))));
    starts
        .into_iter()
        .map(|mut b| {
            let mut k = worth(&b, aim);
            for _ in 0..ROUNDS {
                let was = k;
                for id in all.iter().flatten() {
                    let next = with(&b, p, *id);
                    let better = worth(&next, aim);
                    if better > k {
                        (b, k) = (next, better);
                    }
                }
                if k <= was {
                    break;
                }
            }
            (b, k)
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(now, |b| b.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{parts, purse};

    #[test]
    fn it_only_takes_what_is_owned_and_never_makes_it_worse() {
        let mut p = Profile::default();
        purse::begin(&mut p, 1);
        for (n, id) in parts::all().enumerate() {
            if n % 5 == 0 {
                purse::gain(&mut p, id);
            }
        }
        let before = purse::build(&p);
        for aim in &AIMS {
            let b = best(&p, aim);
            assert!(b.real() && b.parts.iter().all(|id| purse::has(&p, *id) > 0), "{}", aim.name);
            assert!(worth(&b, aim) > worth(&before, aim), "{}", aim.name);
        }
        let [_, attack, guard, stamina] = AIMS.each_ref().map(|a| best(&p, a).stats());
        assert!(attack[0] > guard[0] && guard[1] > attack[1] && stamina[3] > attack[3], "each is good at what it is for");
    }
}
