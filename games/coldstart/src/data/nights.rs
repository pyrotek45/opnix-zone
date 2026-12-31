//! What the black brings with it (see `sim::black`). Mostly the dark and those who hunt in it; now and
//! then something else, and everybody has a minute to think about what that means.

/// What sort of black it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Night { Usual, Red, Fog, Stars, Hounds, Quiet, Aurora }

/// All there is to know of one.
pub struct Facts {
    pub name: &'static str,
    /// What is said with the siren.
    pub warning: &'static str,
    /// What is said at curfew.
    pub begins: &'static str,
    /// How often it comes, against the others.
    pub share: f32,
    /// From which day on.
    pub from_day: u32,
    /// How many more come, and how much sooner: 1 is the usual.
    pub many: f32,
    /// How far they see, against the usual.
    pub sees: f32,
    /// How far you see, against the usual.
    pub clear: f32,
    /// What is added to the luck of whoever goes through their pockets.
    pub luck: f32,
    /// How much more is learned from every one of them.
    pub learned: f32,
    /// The colour of the far away, as light, and how much of it there is.
    pub haze: [f32; 3],
    pub tint: f32,
    /// How much brighter the dark is.
    pub glow: f32,
}

const USUAL: Facts = Facts { name: "THE BLACK", warning: "ONE MINUTE. GET BEHIND BOARDS, OR DRIVE SOUTH.", begins: "THEY CAME WITH IT.", share: 18.0, from_day: 0, many: 1.0, sees: 1.0, clear: 1.0, luck: 0.0, learned: 1.0, haze: [0.0; 3], tint: 0.0, glow: 1.0 };

static FACTS: [Facts; 7] = [
    USUAL,
    Facts { name: "THE RED BLACK", warning: "IT GLOWS RED INSIDE. TWICE AS MANY, AND THEY CARRY MORE.", begins: "THEY ALL CAME WITH IT.", share: 3.0, from_day: 2, many: 1.9, luck: 1.8, learned: 1.25, haze: [0.075, 0.010, 0.007], tint: 0.9, glow: 1.5, ..USUAL },
    Facts { name: "THE THICK BLACK", warning: "THERE IS FOG IN IT. THEY SEE NO MORE THAN YOU DO.", begins: "THEY ARE HERE. YOU WILL HEAR THEM FIRST.", share: 3.0, from_day: 1, many: 0.9, sees: 0.5, clear: 0.5, haze: [0.056, 0.064, 0.070], tint: 0.85, glow: 1.7, ..USUAL },
    Facts { name: "FALLING STARS", warning: "THE STARS COME DOWN IN IT. SOMETHING IS IN THEM.", begins: "LOOK UP. THEN RUN THERE.", share: 3.0, from_day: 1, many: 0.75, haze: [0.012, 0.018, 0.046], tint: 0.7, glow: 1.8, ..USUAL },
    Facts { name: "THE HOUNDS", warning: "YOU HEAR BARKING. A LOT OF IT. GET OFF THE GROUND.", begins: "WHO LET THEM OUT?", share: 2.5, from_day: 2, many: 1.25, luck: 0.4, learned: 1.15, haze: [0.022, 0.016, 0.010], tint: 0.5, glow: 1.2, ..USUAL },
    Facts { name: "THE QUIET", warning: "NOTHING. NOT EVEN THE WIND. COUNT THE MANNEQUINS.", begins: "SOMEBODY KNOCKS.", share: 2.0, from_day: 3, many: 0.0, luck: 0.8, haze: [0.010, 0.010, 0.012], tint: 0.6, glow: 0.8, ..USUAL },
    Facts { name: "THE GREEN BLACK", warning: "GREEN LIGHT ON TOP OF IT. YOU FEEL WIDE AWAKE.", begins: "IT FEEDS YOU. IT FEEDS THEM TOO.", share: 2.5, from_day: 1, learned: 1.6, haze: [0.006, 0.040, 0.030], tint: 0.8, glow: 2.6, ..USUAL },
];

impl Night {
    pub const ALL: [Night; 7] = [Self::Usual, Self::Red, Self::Fog, Self::Stars, Self::Hounds, Self::Quiet, Self::Aurora];

    pub fn facts(self) -> &'static Facts {
        &FACTS[self as usize]
    }

    /// What the how manieth black is like. Everybody in a world works it out for themselves, and it is
    /// the same for all of them.
    pub fn of(seed: u64, day: u32) -> Night {
        // The first is for learning what one is like.
        let on = |n: &&Night| n.facts().from_day <= day;
        let all: f32 = Self::ALL.iter().filter(on).map(|n| n.facts().share).sum();
        let mut left = oz_core::rng::Rng::new(seed ^ 0x0_1167 ^ (u64::from(day) << 20)).unit() * all;
        Self::ALL.iter().filter(on).find(|n| { left -= n.facts().share; left < 0.0 }).copied().unwrap_or(Night::Usual)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nights_differ_and_the_first_is_an_ordinary_one() {
        for seed in 0..40 { assert_eq!(Night::of(seed, 0), Night::Usual) }
        for (i, n) in Night::ALL.iter().enumerate() {
            assert_eq!(*n as usize, i);
            assert!((0..200).any(|d| Night::of(5, d) == *n), "{n:?}");
        }
        let usual = (0..400).filter(|d| Night::of(9, *d) == Night::Usual).count();
        assert!((150..320).contains(&usual), "{usual}");
    }
}
