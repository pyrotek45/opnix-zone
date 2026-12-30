//! Who beats whom, worked out from the tables alone. Bots choose what to make by it, and players
//! read it in the list of units. (The battles in [`crate::proving`] check that it is true.)

use crate::data::{Arm, Flight, Kind, tag};

/// What one arm does to that in a second, armor and all, when `many` of them stand together.
fn harm(a: &Arm, b: Kind, many: f32) -> f32 {
    let t = b.def();
    if !(if t.flies() { a.air } else { a.ground }) {
        return 0.0;
    }
    let blow = a.damage + if t.tags & a.versus != 0 { a.bonus } else { 0.0 };
    let blow = (blow - t.armor).max(0.5) * a.hits as f32;
    // How many it catches: more of them if they are small and stand close, fewer if they fight at arm's length.
    let wide = match a.flight {
        Flight::Line(w) => a.range * w * 1.2,
        _ => a.splash * a.splash * 3.1,
    };
    let each = (t.radius * 2.0 + 0.25).powi(2);
    let caught = (1.0 + wide / each * 0.4).min(many.max(1.0));
    let missed = if matches!(a.flight, Flight::Lob(_)) { 0.7 } else { 1.0 };
    blow / a.every * caught * missed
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
        best * n * crowd * first * (x.hp + x.shield * 1.1) * n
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
    let mut all: Vec<(f32, f32, Kind)> = Kind::ALL.iter().copied().filter(|o| o.is_army() && *o != k && *o != Kind::Grub && o.def().people != crate::data::People::Wild && o.def().ore > 0 && o.def().armed()).map(|o| (odds(k, o), odds(o, k), o)).collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.total_cmp(&b.1)));
    let good = all.iter().filter(|o| o.0 > 1.15).take(4).map(|o| o.2).collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.total_cmp(&b.0)));
    let bad = all.iter().filter(|o| o.1 > 1.15).take(4).map(|o| o.2).collect();
    (good, bad)
}

/// Whether it does its work without shooting: healers, casters, carriers.
pub fn helps(k: Kind) -> bool {
    k.is_army() && (!k.def().armed() || matches!(k, Kind::Warden | Kind::Nurse)) && k.def().tags & tag::BUILDING == 0
}
