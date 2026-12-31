//! What the tables mean, in words: for the guide, in the game and in print. In small letters, as
//! part of a longer line; the game's own letters are capitals.

use super::{
    arms::Special,
    charms::CHARMS,
    events::{Cost, Gift},
    foes::Able,
    gear::NAMED,
    magic::Work,
    perks::Perk,
    quests::Pay,
};

/// Everything a list of perks does.
pub fn perks(list: &[(Perk, i32)]) -> Vec<String> {
    list.iter().map(|(perk, amount)| perk.text(*amount)).collect()
}

/// What a blow does besides harm, if anything.
pub fn special(s: Special) -> &'static str {
    match s {
        Special::None => "",
        Special::Round => "hits all round",
        Special::Shove => "throws them back",
        Special::Pierce => "goes through a line",
        Special::Wound => "opens a wound",
        Special::Ground => "shakes the ground",
        Special::Wave => "sends a wave",
        Special::Hook => "drags them closer",
        Special::Fan => "three at once",
        Special::Embers => "sets the floor alight",
        Special::Ring => "rings everything near",
    }
}

/// What a spell or an art does.
pub fn work(w: &Work) -> String {
    let percent = |share: f32| format!("{:.0}%", share * 100.0);
    match *w {
        Work::Bolt { harm, count, blast, pierce, .. } => {
            let many = if count > 1 { format!("{count} bolts of {harm}") } else { format!("a bolt of {harm}") };
            format!("{many}{}{}", if blast > 0.0 { format!(", bursting {blast} m wide") } else { String::new() }, if pierce { ", through everything" } else { "" })
        }
        Work::Nova { harm, radius, .. } => format!("{harm} to all within {radius} m"),
        Work::Cone { harm, reach, arc } => format!("{harm} in a {reach} m cone, {arc}° to each side"),
        Work::Chain { harm, leaps } => format!("{harm}, leaping to {leaps} foes"),
        Work::Heal(share) => format!("heals {}", percent(share)),
        Work::Balm(share) => format!("heals {} over 10 s", percent(share)),
        Work::Share(share) => format!("heals you and friends near {}", percent(share)),
        Work::Ward(harm) => format!("a ward against {harm} harm"),
        Work::Drain { harm, share } => format!("draws {harm}, and {} of it is yours", percent(share)),
        Work::Field { harm, radius, secs } => format!("{harm} each half second, {radius} m wide, {secs} s"),
        Work::Blink(metres) => format!("a {metres} m step"),
        Work::Fury { might, secs } => format!("+{might}% harm for {secs} s"),
        Work::Slow { share, secs } => format!("foes at {} speed for {secs} s", percent(share)),
        Work::Friend { secs } => format!("something fights for you, {secs} s"),
        Work::Pull(metres) => format!("pulls foes in from {metres} m"),
        Work::Unseen(secs) => format!("unseen for {secs} s"),
        Work::Sight => "shows the floor's map and what is hidden near".into(),
        Work::Rush { harm, reach, .. } => format!("{harm} along {reach} m, with you in it"),
        Work::Raise(metres) => format!("gets fallen friends up within {metres} m"),
        Work::Taunt { reach, secs } => format!("all within {reach} m come for you, {secs} s"),
        Work::Pay(share) => format!("costs {} of the life you have left", percent(share)),
        Work::Chance(all) => format!("one of these: {}", all.iter().map(work).collect::<Vec<_>>().join("; ")),
    }
}

/// What an answer costs.
pub fn cost(c: Cost) -> String {
    match c {
        Cost::Nothing => "free".into(),
        Cost::Gold(n) => format!("{n} gold a floor down"),
        Cost::Life(n) => format!("{n}% life"),
        Cost::Spirit(n) => format!("{n}% spirit"),
        Cost::Oil(n) => format!("{n}% oil"),
        Cost::Tonic => "a tonic".into(),
        Cost::Forever(n) => format!("{n} life, for good"),
    }
}

/// What it brings.
pub fn gift(g: Gift) -> String {
    match g {
        Gift::Nothing => "nothing".into(),
        Gift::Gold(n) => format!("{n} gold a floor down"),
        Gift::Gear => "gear".into(),
        Gift::Named => "a named thing".into(),
        Gift::Charm => "a charm".into(),
        Gift::Book => "a spell".into(),
        Gift::Lesson(n) => format!("a lesson ({n})"),
        Gift::Point => "a skill point".into(),
        Gift::Heal => "all your life back".into(),
        Gift::Spirit => "all your spirit back".into(),
        Gift::Oil => "a full lamp".into(),
        Gift::Tonics(n) => format!("{n} tonic{}", if n == 1 { "" } else { "s" }),
        Gift::Map => "the map of the floor".into(),
        Gift::Fight => "a fight".into(),
    }
}

/// What a foe can do besides strike.
pub fn able(a: Able) -> String {
    match a {
        Able::Rises => "gets up again once".into(),
        Able::Throws(m) => format!("throws ({})", format!("{m:?}").to_lowercase()),
        Able::Shy(_) => "keeps its distance".into(),
        Able::Flies => "flies".into(),
        Able::Douses => "drinks the lamp".into(),
        Able::Dives => "goes under, comes up beside you".into(),
        Able::Shelled => "shelled in front".into(),
        Able::Stone => "stone while looked at".into(),
        Able::Hides => "looks like something else".into(),
        Able::Mends => "heals the others".into(),
        Able::Calls => "wakes everything near".into(),
        Able::Bursts => "goes off when it dies".into(),
        Able::Blinks => "steps through the dark".into(),
        Able::Steals => "steals gold and runs".into(),
        Able::Copies => "swings what you swing".into(),
        Able::Roots => "holds your feet".into(),
        Able::Splits => "splits in two".into(),
        Able::Fences => "parries what it sees".into(),
        Able::Silent => "never marks its blows".into(),
        Able::Rings(kind) => format!("raises {}", kind.facts().name.to_lowercase()),
        Able::Darkens => "puts the lamp out near the end".into(),
        Able::Dodges => "dodges".into(),
        Able::Kindles => "sets the floor on fire".into(),
    }
}

/// What an errand pays.
pub fn pay(p: &Pay) -> String {
    match *p {
        Pay::Nothing => "thanks".into(),
        Pay::Gold(n) => format!("{n} gold"),
        Pay::Named(n) => NAMED[usize::from(n)].name.into(),
        Pay::Charm(n) => CHARMS[usize::from(n)].name.into(),
        Pay::Point => "a skill point".into(),
        Pay::Bread(n) => format!("{n} loaves"),
    }
}
