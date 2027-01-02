//! What is worth finding again: friends, errands, marks, camps, cars. There is one list of it, and the
//! map, the little map, the compass and the marks in the world all draw from that, with the same
//! picture in the same colour. So they can never say different things.

use super::chart::{Atlas, View, ink, paint_of};
use crate::{
    data::{foes::Kind, recipes::Works},
    sim::{Game, foe::Side, together::{Note, Place, Pointed}},
};
use bevy::prelude::*;
use oz_engine::canvas::{AMBER, Canvas, Ink, PALE, fade, mix};

const BAD: Ink = [232, 74, 58, 255];
const GOOD: Ink = [134, 214, 120, 255];
const STEEL: Ink = [128, 184, 216, 255];
/// Metres from which what hunts is shown: about as far as it is heard.
const HEARD: f32 = 55.0;
/// Metres up or down from which a sign says so.
pub const STOREY: f32 = 3.2;

/// Metres from which a place still is on the compass.
const PLACES_FROM: f32 = 160.0;
/// How many errands besides the story are on the screen at once, and how many of the cars one has driven are remembered.
const ERRANDS: usize = 2;
const CARS: usize = 3;
/// Signs nearer to each other than this lie on one another (dots): of places, only the first is drawn then.
const APART: i32 = 20;
const DOTS_APART: i32 = 9;

/// What the map is asked for, and the list beside it: one sort of thing at a time, for after a few nights there is a lot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shelf {
    All,
    /// Whom and what one is on the way to.
    #[default]
    Todo,
    /// Camps, beds and cars.
    Yours,
    Notes,
    /// Where people live.
    Towns,
    Towers,
    Halts,
    /// Races, ranges and loudspeakers.
    Games,
    Fuel,
    /// Farms, camps and vaults: where much lies about.
    Loot,
    Sights,
}
impl Shelf {
    pub const ALL: [Self; 11] = [Self::All, Self::Todo, Self::Yours, Self::Notes, Self::Towns, Self::Towers, Self::Halts, Self::Games, Self::Fuel, Self::Loot, Self::Sights];
    pub fn name(self) -> &'static str {
        match self {
            Self::All => "EVERYTHING", Self::Todo => "TO DO", Self::Yours => "CAMPS AND CARS", Self::Notes => "NOTES", Self::Towns => "TOWNS", Self::Towers => "TOWERS",
            Self::Halts => "TRAIN HALTS", Self::Games => "RACES AND GAMES", Self::Fuel => "FUEL", Self::Loot => "GOOD FOR LOOT", Self::Sights => "SIGHTS",
        }
    }
    /// What to do about it when there is none yet.
    pub fn none(self) -> &'static str {
        match self {
            Self::Yours => "CAMPS YOU PUT UP AND CARS YOU DROVE ARE HERE.", Self::Notes => "POINT AT THE MAP AND LEAVE A NOTE: YOUR FRIENDS SEE IT.",
            Self::Halts => "FOLLOW THE RAILS. THERE IS A HALT EVERY KILOMETRE.", _ => "NONE FOUND YET. WHAT YOU COME ACROSS IS KEPT HERE.",
        }
    }
    /// Whether something of that sort belongs in it.
    pub fn has(self, s: &Sign) -> bool { self == Self::All || self == s.shelf() }
    /// Its picture, as it is on the map.
    fn picture(self) -> (Rows, Ink) {
        match self {
            Self::All => (EYE, PALE), Self::Todo => (BANG, AMBER), Self::Yours => (TENT, GOOD), Self::Notes => (LOOT, PALE), Self::Towns => (HOME, AMBER), Self::Towers => (TOWER, STEEL),
            Self::Halts => (TRAIN, STEEL), Self::Games => (HORN, AMBER), Self::Fuel => (FUEL, [236, 110, 88, 255]), Self::Loot => (FARM, GOOD), Self::Sights => (ODD, [190, 160, 230, 255]),
        }
    }
    /// The picture with its middle there.
    pub fn draw(self, c: &mut Canvas, x: i32, y: i32, share: f32) {
        let (r, ink) = self.picture();
        stamp(c, x - r[0].len() as i32 / 2, y - r.len() as i32 / 2, r, ink, share);
    }
}

/// What a sign is for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    Foe(Kind),
    Place(Place),
    Camp,
    Car,
    Note(Note),
    Errand { story: bool, followed: bool },
    /// Where somebody wants to go.
    Way { mine: bool },
    Ping { danger: bool },
    Mate { down: bool },
    /// The next ring of a race.
    Ring,
    /// Something is buried there.
    Cross,
}

/// One of them.
#[derive(Clone, Debug)]
pub struct Sign {
    pub at: Vec3,
    pub look: Look,
    pub ink: Ink,
    pub name: String,
    pub yaw: f32,
    /// Whose it is, for those that are somebody.
    pub who: u8,
}

impl Sign {
    /// It is shown at the edge as well when it is somewhere beyond.
    pub fn keeps(&self) -> bool {
        matches!(self.look, Look::Errand { .. } | Look::Way { .. } | Look::Ping { .. } | Look::Mate { .. } | Look::Ring | Look::Cross)
    }
    /// Under what it stands in the list beside the map.
    pub fn shelf(&self) -> Shelf {
        match self.look {
            Look::Place(p) => match p {
                Place::Home | Place::Settlement | Place::Fair => Shelf::Towns,
                Place::Tower => Shelf::Towers,
                Place::Halt => Shelf::Halts,
                Place::Race | Place::Range | Place::Speaker => Shelf::Games,
                Place::Fuel => Shelf::Fuel,
                Place::Farm | Place::Camp | Place::Vault => Shelf::Loot,
                Place::Odd | Place::Mast => Shelf::Sights,
            },
            Look::Camp | Look::Car => Shelf::Yours,
            Look::Note(_) => Shelf::Notes,
            _ => Shelf::Todo,
        }
    }
    /// The world has a mark for it as well, from so many metres.
    pub fn stands(&self) -> f32 {
        match self.look { Look::Foe(_) => 0.0, Look::Place(_) => 0.0, Look::Camp | Look::Car | Look::Note(_) => 170.0, _ => f32::MAX }
    }
    /// How high over its place a mark hangs.
    pub fn over(&self) -> f32 {
        match self.look { Look::Mate { down: true } => 0.9, Look::Ping { .. } => 0.0, _ => 2.3 }
    }
}

/// Everything there is a sign for, the most pressing last.
pub fn all(g: &Game) -> Vec<Sign> {
    let sign = |at, look, ink, name: String| Sign { at, look, ink, name, yaw: 0.0, who: 0 };
    let mut all: Vec<Sign> = g.known.iter().map(|k| sign(k.spot, Look::Place(k.what), if matches!(k.what, Place::Home | Place::Settlement | Place::Fair) { AMBER } else if matches!(k.what, Place::Race | Place::Speaker | Place::Halt | Place::Range | Place::Mast | Place::Vault) { [126, 220, 206, 255] } else { [206, 192, 166, 255] }, k.name.clone())).collect();
    for k in g.places.changed.values() { all.extend(k.placed.iter().filter(|p| p.what == Works::Cot).map(|p| sign(p.at, Look::Camp, GOOD, "YOUR CAMP".into()))) }
    all.extend(g.wakes.map(|at| sign(at, Look::Camp, GOOD, "YOUR BED".into())));
    // Whoever drives a lot leaves a lot of them about: only the nearest are worth a sign.
    let mut cars: Vec<_> = g.cars.iter().filter(|c| c.used && g.hero.seat.is_none_or(|s| s.0 != c.id)).collect();
    cars.sort_by(|a, b| a.at.distance(g.hero.at).total_cmp(&b.at.distance(g.hero.at)));
    all.extend(cars.into_iter().take(CARS).map(|c| sign(c.at, Look::Car, STEEL, format!("YOUR {}", c.kind.facts().name))));
    all.extend(g.notes.iter().map(|n| Sign { who: n.who, ..sign(n.at, Look::Note(n.what), if n.what == Note::Danger { BAD } else { ink(paint_of(g, n.who)) }, n.what.words().into()) }));
    all.extend(g.foes.iter().filter(|f| f.side != Side::Friend && f.alive() && f.wild() && f.hunts() && f.at.distance(g.hero.at) < HEARD).map(|f| sign(f.at, Look::Foe(f.kind), BAD, f.kind.facts().name.into())));
    let followed = g.followed().map(|q| q.id);
    all.extend(g.quests.iter().filter(|q| q.at != Vec3::ZERO).map(|q| sign(q.at, Look::Errand { story: q.chapter.is_some(), followed: followed == Some(q.id) }, if q.chapter.is_some() { AMBER } else { [240, 232, 214, 255] }, q.name.clone())));
    all.extend(g.hoards.iter().map(|h| sign(*h, Look::Cross, [240, 110, 76, 255], "BURIED".into())));
    all.extend(g.next_ring().map(|r| sign(r, Look::Ring, [255, 206, 84, 255], "NEXT RING".into())));
    all.extend(g.sport_spot().map(|(at, name)| sign(at, Look::Ring, [255, 206, 84, 255], name.into())));
    all.extend(g.pings.iter().map(|p| Sign { who: p.who, ..sign(p.at, Look::Ping { danger: p.what.danger() }, if p.what.danger() { BAD } else { ink(paint_of(g, p.who)) }, if matches!(p.what, Pointed::Here) { g.name_of(p.who) } else { p.what.words() }) }));
    all.extend(g.marks.iter().map(|(who, at)| Sign { who: *who, ..sign(*at, Look::Way { mine: *who == g.me }, ink(paint_of(g, *who)), if *who == g.me { "YOUR MARK".into() } else { format!("{}'S MARK", g.name_of(*who)) }) }));
    all.extend(g.mates.iter().map(|m| Sign { yaw: m.pose.yaw, who: m.id, ..sign(m.at, Look::Mate { down: m.down }, ink(m.paint), m.name.clone()) }));
    all
}

/// Those of them that belong on the screen while one walks about: what is far off and not pressing stays on the map.
pub fn pressing(all: &[Sign], at: Vec3) -> Vec<Sign> {
    let mut errands: Vec<f32> = all.iter().filter(|s| matches!(s.look, Look::Errand { story: false, followed: false })).map(|s| s.at.distance(at)).collect();
    errands.sort_by(f32::total_cmp);
    let errand = errands.get(ERRANDS - 1).copied().unwrap_or(f32::MAX);
    all.iter().filter(|s| match s.look { Look::Errand { followed: true, .. } => true, Look::Errand { story: false, .. } => s.at.distance(at) <= errand, Look::Errand { .. } => false, Look::Place(_) | Look::Note(_) | Look::Cross => s.at.distance(at) < PLACES_FROM, _ => true }).cloned().collect()
}

// Letters say which ink: a is its own colour, b that in shade, w what is lit, k black.
type Rows = &'static [&'static str];
const HOME: Rows = &["....a....", "...aaa.w.", "..aabaaw.", ".aabbbaa.", "aabbbbbaa", ".wwwkwww.", ".wkwkwkw.", ".wwwkwww."];
const TOWN: Rows = &["kaaaa....", "kaawaaaa.", "kawwwaaa.", "kaawaaaa.", "kaaaa.aa.", "k........", "k........", "k........"];
const TOWER: Rows = &["...a...", "..aaa..", ".aaaaa.", ".aksak.", ".aaaaa.", ".akakb.", ".aaaab.", ".akakb.", ".aaaab."];
const FARM: Rows = &["..aaaaa..", ".aaaaaaa.", "aaabbbaaa", ".wwwwwww.", ".wbwwwbw.", ".wwbwbww.", ".wbwbwbw."];
const FUEL: Rows = &["aaaaa....", "awwwa.a..", "awwwa..a.", "aaaaa..a.", "aabaaa.a.", "aabaa.aa.", "aaaaa....", "bbbbb...."];
const TENT: Rows = &["....a....", "...aaa...", "...aba...", "..aabba..", "..akkba..", ".aakkbba.", "aaakkbbba"];
const ODD: Rows = &[".aaaa.", "aa..aa", "....aa", "..aaa.", "..aa..", "......", "..aa.."];
const CAR: Rows = &["...aaaa...", "..awwbwa..", "aaaaaaaaaa", "waaaaaaaab", ".kk....kk."];
const FLAG: Rows = &["wa....", "waaa..", "waaaaa", "waaa..", "wa....", "w.....", "w.....", "w....."];
const LOOT: Rows = &[".aaaaaaa.", "aawwwwwaa", "aaaaaaaaa", "kkkwwwkkk", "aaawkwaaa", "aaaawaaaa", "bbbbbbbbb"];
const DANGER: Rows = &["....a....", "...aaa...", "...aka...", "..aakaa..", "..aakaa..", ".aaaaaaa.", ".aaakaaa."];
const SHELTER: Rows = &["aaaaaaa", "awwwwwa", "awwwwwa", "aawwwaa", ".aawaa.", "..aaa..", "...a..."];
const WRENCH: Rows = &["aa...aa", "aaa.aaa", ".aaaaa.", "..aaa..", "..aba..", "..aba..", "..aaa.."];
const BANG: Rows = &[".aa.", "aaaa", "aaaa", "aaab", ".aa.", ".ab.", "....", ".aa.", ".ab."];
const DOWN: Rows = &["..www..", "..www..", "wwwwwww", "wwwwwww", "wwwwwww", "..www..", "..www.."];
const EYE: Rows = &["a...a", ".a.a.", "aaaaa", "awawa", "aaaaa", ".a.a."];
const DIAMOND: Rows = &["...a...", "..awa..", ".awwba.", "awwbbba", ".awbba.", "..aba..", "...a..."];

const FAIR: Rows = &["..aaaaa..", ".aa.a.aa.", "aa..a..aa", "a.a.a.a.a", "aaaawaaaa", "a.a.a.a.a", "aa.bab.aa", ".aabababa", "..baaab..", ".bb...bb."];
const TRAIN: Rows = &[".aaaaa.", "aaaaaaa", "akakaka", "aaaaaaa", "aaaaaaa", "aawawaa", ".aaaaa.", "a.a.a.a"];
const HORN: Rows = &[".....aa.", "...aaaa.", "wwaaaaaw", "wwaaaaaw", "...aaaa.", ".b...aa.", ".b......"];
const CHECKS: Rows = &["wkwkwk.", "kwkwkw.", "wkwkwk.", "kwkwkw.", "a......", "a......", "a......", "a......"];
const TARGET: Rows = &["..aaaa..", ".awwwwa.", "awaaaawa", "awawwawa", "awawwawa", "awaaaawa", ".awwwwa.", "..aaaa.."];
const MAST: Rows = &["a...a...a", "a.a.w.a.a", "a.a.a.a.a", "a...a...a", "...aba...", "...a.a...", "..aabaa..", "..a...a..", ".aa...aa."];
const VAULT: Rows = &["aaaaaaaaa", "abbbbbbba", "abbawabba", "abaaaaaba", "abwakawba", "abaaaaaba", "abbawabba", "abbbbbbba", "aaaaaaaaa"];
const RING: Rows = &[".aaaaa.", "aa...aa", "a.....a", "a.....a", "a.....a", "aa...aa", ".aaaaa."];
const CROSS: Rows = &["aa...aa", "aaa.aaa", ".aaaaa.", "..aaa..", ".aaaaa.", "aaa.aaa", "aa...aa"];

fn rows(l: Look) -> Rows {
    match l {
        Look::Foe(_) => EYE, Look::Camp => TENT, Look::Car => CAR, Look::Way { .. } => FLAG, Look::Ping { .. } => DIAMOND, Look::Errand { .. } => BANG, Look::Mate { .. } => DOWN, Look::Ring => RING, Look::Cross => CROSS,
        Look::Note(n) => match n { Note::Loot => LOOT, Note::Danger => DANGER, Note::Shelter => SHELTER, Note::Car => WRENCH },
        Look::Place(p) => match p { Place::Home => HOME, Place::Settlement => TOWN, Place::Tower => TOWER, Place::Farm => FARM, Place::Fuel => FUEL, Place::Camp => TENT, Place::Odd => ODD, Place::Fair => FAIR, Place::Race => CHECKS, Place::Speaker => HORN, Place::Halt => TRAIN, Place::Range => TARGET, Place::Mast => MAST, Place::Vault => VAULT },
    }
}

/// A little picture with a dark line round it, so that it stands off whatever is behind.
pub fn stamp(c: &mut Canvas, x: i32, y: i32, rows: &[&str], own: Ink, share: f32) {
    let filled = |i: i32, j: i32| j >= 0 && i >= 0 && rows.get(j as usize).and_then(|r| r.as_bytes().get(i as usize)).is_some_and(|b| *b != b'.');
    let (w, h) = (rows.iter().map(|r| r.len()).max().unwrap_or(0) as i32, rows.len() as i32);
    for j in -1..=h { for i in -1..=w {
        if !filled(i, j) && (-1..=1).any(|a| (-1..=1).any(|b| filled(i + a, j + b))) { c.dot(x + i, y + j, fade([8, 8, 12, 255], share * 0.85)) }
    } }
    let a = f32::from(own[3]) / 255.0 * share;
    c.sprite(x, y, 1, rows, |b| fade(match b { b'b' => mix([12, 10, 18, 255], own, 0.62), b'w' => mix(own, [255, 250, 236, 255], 0.72), b'k' => [14, 13, 18, 255], b's' => [255, 214, 120, 255], _ => own }, a));
}

/// An arrow that points where somebody looks, on something that may be turned itself.
fn arrow(c: &mut Canvas, (x, y): (i32, i32), a: f32, own: Ink, size: f32) {
    let (f, s) = (Vec2::new(a.sin(), -a.cos()), Vec2::new(a.cos(), a.sin()));
    let r = size as i32 + 2;
    for (grow, i) in [(1.3, [8, 8, 12, 235]), (0.0, own)] {
        for dy in -r..=r { for dx in -r..=r {
            let p = Vec2::new(dx as f32, dy as f32);
            let (ahead, side) = (p.dot(f), p.dot(s).abs());
            // A spearhead with a notch behind.
            let inside = ahead <= size + grow && side <= (size - ahead) * 0.52 + grow && ahead >= -size * 0.75 + side * 0.55 - grow - 0.4;
            if inside { c.dot(x + dx, y + dy, if grow == 0.0 && p.dot(s) > 0.6 { mix([12, 10, 18, 255], i, 0.68) } else { i }) }
        } }
    }
}

/// Draws one, its middle at a place. `up` is which way up is there, for those that look somewhere.
pub fn draw(c: &mut Canvas, s: &Sign, x: i32, y: i32, up: Option<f32>, share: f32, now: f32) {
    let i = fade(s.ink, share);
    match (s.look, up) {
        (Look::Mate { down: false }, Some(up)) => { arrow(c, (x, y), up - s.yaw, i, 5.0); return }
        // From where one stands it does not matter which way they look: a head, as on their plate.
        (Look::Mate { down: false }, None) => { stamp(c, x - 3, y - 3, &[".aaaaa.", "aaaaaaa", "akwakwa", "aaaaaaa", "abbbbba", ".aaaaa."], s.ink, share); return }
        (Look::Mate { down: true }, _) => { let k = 0.5 + 0.5 * (now * 6.0).sin(); c.disc(x, y, 7, fade(mix([90, 12, 10, 255], BAD, k), share)); c.ring(x as f32, y as f32, 8.5 + k, 1.2, i) }
        (Look::Ping { .. }, _) => { let k = (now * 1.4).fract(); c.ring(x as f32, y as f32, 4.0 + k * 7.0, 1.4, fade(s.ink, share * (1.0 - k))) }
        _ => {}
    }
    let r = rows(s.look);
    let hop = if matches!(s.look, Look::Errand { .. }) { (now * 3.0).sin().round() as i32 } else { 0 };
    let (w, h) = (r.iter().map(|r| r.len()).max().unwrap_or(0) as i32, r.len() as i32);
    // A flag stands on its place, everything else lies on it.
    let (dx, dy) = if r == FLAG { (0, h - 1) } else { (w / 2, h / 2) };
    stamp(c, x - dx, y - dy + hop, r, s.ink, share);
}

/// One in a row of a list, `y` its middle: as large as a row, whatever it is in the world.
pub fn in_row(c: &mut Canvas, s: &Sign, x: i32, y: i32) {
    match s.look {
        Look::Mate { down: true } => { c.disc(x, y, 6, BAD); stamp(c, x - 3, y - 3, DOWN, PALE, 1.0) }
        // A flag stands on its place: here that is the foot of the row.
        Look::Way { .. } => draw(c, s, x, y + 4, None, 1.0, 0.0),
        _ => draw(c, s, x, y, Some(s.yaw), 1.0, 0.0),
    }
}

/// All of them on a map, and oneself. `open` is what the list beside the map is about: places and things of other kinds are
/// dots then. Without one it is the little map, which leaves out what is only of use on the page.
pub fn on_map(c: &mut Canvas, g: &Game, atlas: &Atlas, v: &View, all: &[Sign], open: Option<(Shelf, bool)>, look: f32, now: f32) {
    let small = open.is_none();
    atlas.way_on(c, g, v, now);
    // Where there is a picture already. What is hidden by it comes out as one goes nearer, and is in the list all the time.
    let mut taken: Vec<(i32, i32)> = Vec::new();
    let quiet = |s: &Sign| s.shelf() != Shelf::Todo;
    let hidden = |s: &Sign| open.is_some_and(|(o, only)| only && !o.has(s) && !matches!(s.look, Look::Mate { .. } | Look::Way { .. }));
    // Home and where people live come first, then what is nearest.
    let rank = |s: &Sign| match s.look { Look::Place(Place::Home | Place::Settlement | Place::Fair) => 0, Look::Camp => 1, Look::Place(Place::Odd) => 3, _ => 2 };
    let mut still: Vec<&Sign> = all.iter().filter(|s| quiet(s) && !hidden(s)).collect();
    still.sort_by(|a, b| rank(a).cmp(&rank(b)).then(a.at.distance(g.hero.at).total_cmp(&b.at.distance(g.hero.at))));
    for s in still {
        let (x, y, on) = v.held(Vec2::new(s.at.x, s.at.z), if small { 2 } else { 9 });
        if !on { continue }
        let plain = open.is_some_and(|o| !o.0.has(s)) && rank(s) > 0;
        let apart = if plain { DOTS_APART } else { APART };
        if taken.iter().any(|t| (t.0 - x).abs() < apart && (t.1 - y).abs() < apart) { continue }
        taken.push((x, y));
        if plain { c.disc(x, y, 2, fade([8, 8, 12, 255], 0.7)); c.rect(x - 1, y - 1, 2, 2, fade(s.ink, 0.6)); continue }
        draw(c, s, x, y, Some(v.yaw), 1.0, now);
    }
    for s in all.iter().filter(|s| !quiet(s) && !hidden(s)) {
        let (x, y, on) = v.held(Vec2::new(s.at.x, s.at.z), if small { 2 } else { 9 });
        if !on && !s.keeps() { continue }
        draw(c, s, x, y, Some(v.yaw), if on { 1.0 } else { 0.75 }, now);
        let far_up = s.at.y - g.hero.at.y;
        if small && on && far_up.abs() > STOREY && s.keeps() { let d = if far_up > 0.0 { -1 } else { 1 }; for k in 0..3 { c.rect(x + 7 + k, y + d * (2 - k).abs() - i32::from(d > 0), 5 - 2 * k, 1, PALE) } }
    }
    let me = v.to(Vec2::new(g.hero.at.x, g.hero.at.z));
    if v.holds(me) {
        // What one looks at, as light falls.
        let (a, reach) = (v.yaw - look, if small { 26 } else { 22 });
        for dy in -reach..=reach { for dx in -reach..=reach {
            let p = Vec2::new(dx as f32, dy as f32);
            let far = p.length();
            if far < 5.0 || far > reach as f32 || !v.holds((me.0 + dx, me.1 + dy)) { continue }
            let off = (p.x.atan2(-p.y) - a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            if off.abs() < 0.62 { c.dot(me.0 + dx, me.1 + dy, fade([255, 236, 190, 255], 0.20 * (1.0 - far / reach as f32))) }
        } }
        arrow(c, me, a, PALE, 6.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::body::Life;

    #[test]
    fn a_mark_is_on_every_list_there_is() {
        let mut g = Game::new(1, Life::new("BO"));
        let at = Vec3::new(300.0, 0.0, 40.0);
        g.set_mark(at);
        g.next_note(at + Vec3::X * 200.0);
        g.notes[0].what = Note::Danger;
        let l = all(&g);
        let mine = l.iter().find(|s| s.look == Look::Way { mine: true }).expect("the mark");
        assert_eq!((mine.at, mine.keeps(), mine.stands()), (at, true, f32::MAX));
        assert!(l.iter().any(|s| s.look == Look::Note(Note::Danger)));
        // The note goes round and is gone in the end.
        for _ in 0..3 { let at = g.notes[0].at; g.next_note(at); }
        assert!(g.notes.is_empty());
    }

    #[test]
    fn only_what_matters_now_is_on_the_screen() {
        let sign = |x: f32, look| Sign { at: Vec3::X * x, look, ink: PALE, name: String::new(), yaw: 0.0, who: 0 };
        let mut l: Vec<Sign> = (0..40).map(|n| sign(20.0 + 50.0 * n as f32, Look::Place(Place::Odd))).collect();
        l.extend((0..6).map(|n| sign(300.0 + 100.0 * n as f32, Look::Errand { story: false, followed: false })));
        l.push(sign(3000.0, Look::Errand { story: true, followed: true }));
        let few = pressing(&l, Vec3::ZERO);
        assert_eq!(few.iter().filter(|s| matches!(s.look, Look::Errand { .. })).count(), ERRANDS + 1);
        assert!(few.len() < 8, "{}", few.len());
        // And everything is under one of the headings.
        for s in Shelf::ALL { assert!(!s.name().is_empty()) }
        assert_eq!(l.iter().filter(|s| s.shelf() != Shelf::Todo).count(), 40);
    }

    #[test]
    fn every_sign_draws_something_of_its_own() {
        let looks = [Look::Foe(Kind::Husk), Look::Camp, Look::Car, Look::Note(Note::Loot), Look::Note(Note::Danger), Look::Note(Note::Shelter), Look::Note(Note::Car), Look::Errand { story: true, followed: true }, Look::Way { mine: true }, Look::Ping { danger: false }, Look::Place(Place::Home), Look::Place(Place::Settlement), Look::Place(Place::Tower), Look::Place(Place::Farm), Look::Place(Place::Fuel), Look::Place(Place::Odd)];
        for (i, a) in looks.iter().enumerate() { for b in &looks[i + 1..] { assert_ne!(rows(*a), rows(*b), "{a:?} {b:?}") } }
    }
}
