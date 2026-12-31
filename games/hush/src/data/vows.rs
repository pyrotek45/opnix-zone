//! What the endless vigil ([`crate::sim::vigil`]) can be: how hard a night, and what there is
//! to be won on it. Each goal is met once, and what it gives is kept for good: in the story,
//! and at the start of every vigil from then on.

use super::gear::NAMED;

/// How hard a vigil is.
pub struct Night {
    pub name: &'static str,
    /// The same in a plain word.
    pub hard: &'static str,
    pub about: &'static str,
    /// The harm foes do, the life they have and how many there are, as shares of the usual.
    pub harm: f32,
    pub life: f32,
    pub many: f32,
    /// How many more of the old ones there are on a level that has any.
    pub greats: usize,
    /// How often a level has something of its own about it.
    pub strange: f32,
    /// What a level pays, as a share of the usual.
    pub pay: f32,
}

pub const NIGHTS: [Night; 4] = [
    Night { name: "CANDLELIGHT", hard: "EASY", about: "THEY HIT SOFTER, FALL SOONER, AND THERE ARE FEWER OF THEM. GOOD FOR A FIRST TIME.", harm: 0.68, life: 0.80, many: 0.80, greats: 0, strange: 0.20, pay: 1.1 },
    Night { name: "LAMPLIGHT", hard: "NORMAL", about: "AS IT IS MEANT TO BE.", harm: 1.0, life: 1.0, many: 1.0, greats: 0, strange: 0.35, pay: 1.0 },
    Night { name: "MOONLESS", hard: "HARD", about: "MORE OF THEM, AND THEY HIT A QUARTER HARDER. ONE MORE OF THE OLD ONES. IT PAYS BETTER.", harm: 1.25, life: 1.2, many: 1.2, greats: 1, strange: 0.45, pay: 1.25 },
    Night { name: "PITCH BLACK", hard: "BRUTAL", about: "HALF AS HARD AGAIN, HALF AS MANY AGAIN, AND SOMETHING IS WRONG WITH NEARLY EVERY LEVEL.", harm: 1.5, life: 1.4, many: 1.45, greats: 2, strange: 0.75, pay: 1.5 },
];
pub const NORMAL: u8 = 1;
const EASY: u8 = 0;
const HARD: u8 = 2;
const BRUTAL: u8 = 3;

/// That night, or the hardest.
pub fn night(n: u8) -> &'static Night {
    &NIGHTS[usize::from(n).min(NIGHTS.len() - 1)]
}

/// What has to be done, all of it in one run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    /// Come to this level.
    Reach(u16),
    /// Come to this level, and never have taken anything from a hand.
    Empty(u16),
    /// Come to this level in no more than so many minutes.
    Swift(u16, u16),
    /// Come to this level with a friend.
    Together(u16),
    /// Quiet the level of this guardian.
    Guardian(u16),
    /// Quiet a level, this one or a deeper one, and never once be hurt on it.
    Untouched(u16),
    /// So many of them, all of you together.
    Fell(u32),
    /// Have so much gold at once.
    Rich(u32),
}

/// What is known of a run, and of one delver on it, when goals are judged.
#[derive(Clone, Copy, Debug, Default)]
pub struct Run {
    pub night: u8,
    pub level: u16,
    /// It is quiet, and not only begun.
    pub clear: bool,
    pub untouched: bool,
    pub friends: usize,
    pub boons: usize,
    pub felled: u32,
    pub gold: u32,
    pub secs: f32,
}

impl Ask {
    pub fn is_met(self, r: &Run) -> bool {
        match self {
            Ask::Reach(level) => r.level >= level,
            Ask::Empty(level) => r.level >= level && r.boons == 0,
            Ask::Swift(level, minutes) => r.level >= level && r.secs <= f32::from(minutes) * 60.0,
            Ask::Together(level) => r.level >= level && r.friends > 0,
            Ask::Guardian(level) => r.clear && r.level >= level,
            Ask::Untouched(level) => r.clear && r.untouched && r.level >= level,
            Ask::Fell(n) => r.felled >= n,
            Ask::Rich(gold) => r.gold >= gold,
        }
    }
    fn text(self) -> String {
        match self {
            Ask::Reach(level) => format!("GET TO LEVEL {level}"),
            Ask::Empty(level) => format!("GET TO LEVEL {level}, AND TAKE NOTHING FROM ANY HAND"),
            Ask::Swift(level, minutes) => format!("GET TO LEVEL {level} IN {minutes} MINUTES OF FIGHTING"),
            Ask::Together(level) => format!("GET TO LEVEL {level} WITH A FRIEND BESIDE YOU"),
            Ask::Guardian(level) => format!("BEAT THE GUARDIAN OF LEVEL {level}"),
            Ask::Untouched(level) => format!("BEAT LEVEL {level} OR DEEPER WITHOUT BEING HURT ON IT"),
            Ask::Fell(n) => format!("FELL {n} OF THEM IN ONE VIGIL, ALL OF YOU TOGETHER"),
            Ask::Rich(gold) => format!("HAVE {gold} GOLD AT ONCE"),
        }
    }
}

/// What a vigil begins with that it did not before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    Tonics(u8),
    Gold(u32),
    Points(u32),
    Firepots(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prize {
    /// One of the things with names ([`NAMED`]).
    Thing(u8),
    /// One of the dyes ([`crate::sim::wardrobe::DYES`]).
    Dye(u8),
    Start(Start),
}

pub struct Goal {
    pub ask: Ask,
    /// The least hard night it counts on.
    pub night: u8,
    pub gives: Prize,
}

impl Goal {
    pub fn is_met(&self, run: &Run) -> bool {
        run.night >= self.night && self.ask.is_met(run)
    }
    pub fn text(&self) -> String {
        match self.night {
            EASY => format!("{}.", self.ask.text()),
            BRUTAL => format!("{}, ON {}.", self.ask.text(), night(BRUTAL).hard),
            n => format!("{}, ON {} OR HARDER.", self.ask.text(), night(n).hard),
        }
    }
    /// What it is called, which is what it gives.
    pub fn name(&self) -> String {
        match self.gives {
            Prize::Thing(n) => NAMED[usize::from(n) % NAMED.len()].name.into(),
            Prize::Dye(n) => format!("DYE: {}", crate::sim::wardrobe::DYES[usize::from(n) % crate::sim::wardrobe::DYES.len()].0),
            Prize::Start(Start::Tonics(n)) => format!("{n} MORE TONICS"),
            Prize::Start(Start::Gold(n)) => format!("{n} MORE GOLD"),
            Prize::Start(Start::Points(1)) => "ONE MORE SKILL POINT".into(),
            Prize::Start(Start::Points(n)) => format!("{n} MORE SKILL POINTS"),
            Prize::Start(Start::Firepots(n)) => format!("{n} FIREPOTS"),
        }
    }
    /// What that is good for.
    pub fn use_of(&self) -> &'static str {
        match self.gives {
            Prize::Thing(_) => "THERE IS ONLY THIS ONE. IT GOES HOME WITH YOU INTO THE STORY, AND IS IN YOUR PACK AT THE START OF EVERY VIGIL.",
            Prize::Dye(_) => "FOR YOUR CLOTH, AT THE RACK IN YOUR PACK. IT CANNOT BE BOUGHT.",
            Prize::Start(_) => "YOU HAVE THIS AT THE START OF EVERY VIGIL FROM NOW ON.",
        }
    }
}

/// The first of the things with names, and of the dyes, that are only won here.
pub const FIRST_THING: u8 = 105;
pub const FIRST_DYE: u8 = 12;

const fn goal(ask: Ask, night: u8, gives: Prize) -> Goal {
    Goal { ask, night, gives }
}
const fn thing(n: u8) -> Prize {
    Prize::Thing(FIRST_THING + n)
}
const fn dye(n: u8) -> Prize {
    Prize::Dye(FIRST_DYE + n)
}

/// All there is to win, the nearest first. A save knows them by their place in this list: new
/// ones go at the end.
pub static GOALS: [Goal; 18] = [
    goal(Ask::Reach(3), EASY, Prize::Start(Start::Tonics(2))),
    goal(Ask::Guardian(5), EASY, Prize::Start(Start::Gold(100))),
    goal(Ask::Together(5), EASY, thing(0)),
    goal(Ask::Reach(7), EASY, dye(0)),
    goal(Ask::Untouched(3), NORMAL, thing(1)),
    goal(Ask::Swift(6, 10), NORMAL, thing(2)),
    goal(Ask::Empty(8), NORMAL, thing(3)),
    goal(Ask::Fell(200), EASY, thing(4)),
    goal(Ask::Rich(1500), EASY, dye(1)),
    goal(Ask::Guardian(10), NORMAL, thing(5)),
    goal(Ask::Reach(12), EASY, Prize::Start(Start::Firepots(3))),
    goal(Ask::Guardian(5), HARD, Prize::Start(Start::Points(1))),
    goal(Ask::Guardian(10), HARD, thing(6)),
    goal(Ask::Guardian(15), NORMAL, Prize::Start(Start::Points(2))),
    goal(Ask::Guardian(5), BRUTAL, dye(2)),
    goal(Ask::Guardian(10), BRUTAL, thing(7)),
    goal(Ask::Reach(20), NORMAL, dye(3)),
    goal(Ask::Guardian(15), BRUTAL, thing(8)),
];

/// The goal a dye is won for, if it has to be won.
pub fn goal_of_dye(dye: u8) -> Option<u8> {
    GOALS.iter().position(|g| g.gives == Prize::Dye(dye)).map(|i| i as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::wardrobe::DYES;

    #[test]
    fn everything_there_is_to_win_is_won_one_way() {
        for (i, a) in GOALS.iter().enumerate() {
            assert!(!GOALS[i + 1..].iter().any(|b| b.gives == a.gives), "{} twice", a.name());
            assert!(!GOALS[i + 1..].iter().any(|b| b.ask == a.ask && b.night == a.night), "{} twice", a.text());
        }
        for n in usize::from(FIRST_THING)..NAMED.len() {
            assert!(NAMED[n].from.is_none() && GOALS.iter().any(|g| g.gives == Prize::Thing(n as u8)), "{}", NAMED[n].name);
        }
        for n in 0..DYES.len() as u8 {
            assert_eq!(goal_of_dye(n).is_some(), n >= FIRST_DYE);
        }
    }

    #[test]
    fn each_night_is_harder_than_the_last() {
        for w in NIGHTS.windows(2) {
            assert!(w[0].harm < w[1].harm && w[0].life < w[1].life && w[0].many < w[1].many && w[0].strange < w[1].strange && w[0].greats <= w[1].greats);
        }
        let usual = night(NORMAL);
        assert_eq!((usual.harm, usual.life, usual.many), (1.0, 1.0, 1.0));
    }

    #[test]
    fn a_goal_asks_for_what_it_says() {
        let run = Run { night: NORMAL, level: 10, clear: false, untouched: true, friends: 0, boons: 0, felled: 199, gold: 0, secs: 601.0 };
        assert!(Ask::Reach(10).is_met(&run) && !Ask::Guardian(10).is_met(&run) && Ask::Guardian(10).is_met(&Run { clear: true, ..run }));
        assert!(!Ask::Swift(6, 10).is_met(&run) && Ask::Swift(6, 10).is_met(&Run { secs: 599.0, ..run }));
        assert!(!Ask::Together(5).is_met(&run) && !Ask::Fell(200).is_met(&run));
        assert!(!goal(Ask::Reach(3), HARD, dye(0)).is_met(&run), "not on so easy a night");
    }
}
