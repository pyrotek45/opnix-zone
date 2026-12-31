//! Who beats whom, worked out from the tables alone. Bots choose what to make by it, and players
//! read it in the list of units. (The battles in [`crate::proving`] check that it is true.)

use crate::data::{Arm, BURN_SECONDS, Flight, Kind, tag};

/// What one arm does to that in a second, armor and all, when `many` of them stand together.
fn harm(a: &Arm, b: Kind, many: f32) -> f32 {
    let t = b.def();
    if !(if t.flies() { a.air } else { a.ground }) {
        return 0.0;
    }
    let blow = a.damage + if t.tags & a.versus != 0 { a.bonus } else { 0.0 };
    let blow = blow * if matches!(a.flight, Flight::Homing(_)) { t.door } else { 1.0 };
    let blow = (blow - t.armor).max(0.5) * a.hits as f32;
    // How many it catches: more of them if they are small and stand close, fewer if they fight at arm's length.
    let wide = match a.flight {
        Flight::Line(w) => a.range * w * 1.2,
        _ => a.splash * a.splash * 3.1,
    };
    let each = (t.radius * 2.0 + 0.25).powi(2);
    let caught = (1.0 + wide / each * 0.4).min(many.max(1.0));
    let missed = if matches!(a.flight, Flight::Lob(_)) { 0.7 } else { 1.0 };
    // A spark that jumps finds the next one only while there is a next one.
    let jumps: f32 = (1..=a.leaps as i32).take_while(|n| (*n as f32) < many).map(|n| 0.75f32.powi(n)).sum();
    // (A burn does not add up on the same one, but there is mostly another to light.)
    let burn = if t.tags & tag::BUILDING == 0 { a.burn / a.every.max(BURN_SECONDS * 0.6) } else { 0.0 };
    let fire = 9.0 * a.blaze / a.every * 0.5;
    // Who is slowed or thrown back does less in the meantime.
    let holds = 1.0 + if a.chill > 0.0 { 0.12 } else { 0.0 } + (a.push * 0.1).min(0.12);
    let shorts = 1.0 + (a.shorts - 1.0) * t.shield / (t.hp + t.shield).max(1.0);
    (blow * shorts / a.every * (1.0 + jumps * 0.8) + burn + fire) * caught * missed * holds
}

/// How a fight between the same worth of both ends: above 1 `a` wins, below it `b` does.
/// Zero: `a` cannot even touch `b`.
pub fn odds(a: Kind, b: Kind) -> f32 {
    /// What both sides bring, in ore.
    const WORTH: f32 = 900.0;
    let side = |a: Kind, b: Kind| {
        let (x, y) = (a.def(), b.def());
        let (n, m) = (WORTH / x.worth().max(20.0), WORTH / y.worth().max(20.0));
        let best = x.arms.iter().map(|w| harm(w, b, m)).fold(0.0, f32::max);
        // (A burster lives once.)
        let best = if a == Kind::Popper { best * 0.45 } else { best };
        // Long arms shoot first, and more of them can at once.
        let reach = x.arms.iter().filter(|w| if y.flies() { w.air } else { w.ground }).map(|w| w.range).fold(0.0, f32::max);
        let other = y.arms.iter().filter(|w| if x.flies() { w.air } else { w.ground }).map(|w| w.range).fold(0.0, f32::max);
        let crowd = if reach < 1.0 { 0.75 / (1.0 + n * 0.012) } else { 1.0 };
        let first = 1.0 + ((reach - other) / (x.speed + y.speed).max(1.0)).clamp(0.0, 1.5) * 0.3;
        // What the first blow, getting up again, drinking and falling to pieces are worth.
        let more = (1.0 + x.wind * 0.22) * (1.0 + x.grows * 1.5) * if x.raises { 1.15 } else { 1.0 } * if x.roams { 1.08 } else { 1.0 };
        let pieces = x.splits.map_or(0.0, |(k, n)| (k.def().hp + k.def().shield) * n as f32 * 0.7);
        let lasts = (x.hp + x.shield * 1.1 + pieces) * if x.rises > 0.0 { 1.3 } else { 1.0 } * (1.0 + x.drain * 1.1) * (1.0 + x.bursts / x.hp * 0.7);
        best * n * crowd * first * more * lasts * n
    };
    let (mine, theirs) = (side(a, b), side(b, a));
    if mine <= 0.0 {
        0.0
    } else if theirs <= 0.0 {
        4.0
    } else {
        (mine / theirs).sqrt().clamp(0.05, 4.0)
    }
}

/// The units it is best and worst against, of all peoples.
pub fn likes(k: Kind) -> (Vec<Kind>, Vec<Kind>) {
    let mut all: Vec<(f32, f32, Kind)> = Kind::ALL.iter().copied().filter(|o| o.is_army() && *o != k && !o.is_brief() && o.def().people != crate::data::People::Wild && o.def().ore > 0 && o.def().armed()).map(|o| (odds(k, o), odds(o, k), o)).collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.total_cmp(&b.1)));
    let good = all.iter().filter(|o| o.0 > 1.15).take(4).map(|o| o.2).collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.total_cmp(&b.0)));
    let bad = all.iter().filter(|o| o.1 > 1.15).take(4).map(|o| o.2).collect();
    (good, bad)
}

/// Whether it does its work without shooting: healers, casters, carriers.
pub fn helps(k: Kind) -> bool {
    k.is_army() && (!k.def().armed() || matches!(k, Kind::Warden | Kind::Nurse | Kind::Pennant | Kind::Parallax)) && k.def().tags & tag::BUILDING == 0
}
