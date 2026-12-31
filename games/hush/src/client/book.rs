//! The pages of the book that are more than a list: oneself with everything that is on, the
//! branches of skills one at a time, and what a hand holds out.

use super::{
    icons,
    screen::{FOOT, LIT, SEEN, Sheet, corners, details, tone},
};
use crate::{
    data::{arms::Element, gear::Slot, skills::{self, Branch, PER_BRANCH}},
    sim::{doll::{Gauge, PLACES, Place}, menu::{Node, Row, Tone, View}},
};
use oz_engine::canvas::*;

/// One place for a thing, across; and the gap to the next.
const CELL: i32 = 32;
const GAP: i32 = 6;
/// From one line of a large name to the next.
const NAME_LEAD: i32 = 19;
/// Where a page of the book begins.
const TOP: i32 = 48;

/// The square a thing is shown in, with all that can be seen of it at a glance.
pub fn cell(c: &mut Canvas, r: &Row, (x, y): (i32, i32), on: bool) {
    c.plate(x, y, CELL, CELL, if on { LIT } else { DEEP }, if on { AMBER } else if r.on { PALE } else { LINE });
    if let Tone::Rare(n @ 1..) = r.tone {
        // What is rare shines a little from under.
        let ink = icons::of_rarity(n);
        for k in 0..6 {
            c.rect(x + 1, y + CELL - 2 - k, CELL - 2, 1, fade(ink, 0.30 - k as f32 * 0.05));
        }
        c.rect(x + 1, y + CELL - 2, CELL - 2, 1, ink);
    }
    if let Some(icon) = r.icon {
        if r.touch != Element::None {
            c.rect(x + 1, y + 1, CELL - 2, CELL - 2, fade(icons::of_element(r.touch), 0.20));
        }
        icons::draw_as(c, x + 4, y + 4, 2, icon, r.touch);
    }
    if r.off {
        c.rect(x + 1, y + 1, CELL - 2, CELL - 2, fade(BLACK, 0.6));
    }
}

fn gauge(c: &mut Canvas, g: &Gauge, x: i32, y: i32, wide: i32) {
    c.text(x, y, 1, DIM, g.name);
    let mut right = g.right.clone();
    while width(&right) > wide - width(g.name) - 4 && right.pop().is_some() {}
    c.right(x + wide, y, 1, PALE, &right);
    c.rect(x, y + 10, wide, 2, LINE);
    c.rect(x, y + 10, (wide as f32 * g.full.clamp(0.0, 1.0)) as i32, 2, tone(g.tone));
}

/// Oneself in the middle of everything that is on.
pub fn doll(s: &mut Sheet, v: &View) {
    let (w, h) = (s.c.w, s.c.h);
    let figure = (w * 24 / 100).clamp(76, 170);
    let left = 30;
    let right = left + CELL + GAP + figure + GAP;
    let rows = 5;
    let apart = ((h - TOP - FOOT - CELL) / (rows - 1)).min(56);
    let tall = apart * (rows - 2) + CELL;
    s.stand_at([left + CELL + GAP, TOP, figure, tall]);
    // Up to the column beside the figure they share the width; one more stands outside of it.
    let across = (right - left) as f32 / 4.0;
    let beyond = right + CELL + GAP;
    for (i, ((place, at), r)) in PLACES.iter().zip(&v.rows).enumerate() {
        let (x, y) = (if at.0 > 4.0 { beyond } else { left + (at.0 * across) as i32 }, TOP + (rows - 1 - at.1 as i32) * apart);
        let on = i == v.at;
        cell(&mut s.c, r, (x, y), on);
        if r.icon.is_none() && !r.off {
            // What belongs there, in chalk.
            hint_of(&mut s.c, *place, (x + CELL / 2, y + CELL / 2));
        }
        if !r.right.is_empty() {
            s.c.bold(x + CELL - 2 - width(&r.right), y + CELL - 10, 1, PALE, &r.right);
        }
        if on {
            corners(&mut s.c, x + CELL / 2, y + CELL / 2, CELL / 2 + 3, SEEN);
        }
        s.spots.push(([x, y, CELL, CELL], i));
    }
    // Which of the two sets is in hand.
    for (set, y) in [(0, TOP - 9), (1, TOP + 2 * apart - 9)] {
        s.c.text(left, y, 1, DIM, ["I", "II"][set]);
    }

    let x = beyond + CELL + 18;
    let wide = w - 26 - x;
    let mut y = TOP;
    for (i, (text, t)) in v.lines.iter().enumerate() {
        if i == 0 && width(text) * 2 <= wide {
            s.c.text(x, y, 2, tone(*t), text);
            y += 20;
        } else {
            y = s.c.block(x, y, wide, tone(*t), text);
        }
        if y > TOP + 84 {
            break;
        }
    }
    y += 6;
    let roomy = wide > 200;
    let columns = if roomy { 2 } else { 1 };
    let each = (wide - (columns - 1) * 16) / columns;
    // On a small window what is under the hand matters more than how one is doing.
    let gauges = if roomy || v.detail.is_empty() { &v.gauges[..] } else { &[] };
    for (i, g) in gauges.iter().enumerate() {
        gauge(&mut s.c, g, x + (i as i32 % columns) * (each + 16), y + i as i32 / columns * 17, each);
    }
    y += (gauges.len() as i32 + columns - 1) / columns * 17 + 4;
    s.c.rect(x, y, wide, 1, LINE);
    details(&mut s.c, x, y + 8, wide, v);
}

/// A few strokes that say what a bare place is for.
fn hint_of(c: &mut Canvas, place: Place, (x, y): (i32, i32)) {
    let word = match place {
        Place::Hand(_) => "RIGHT",
        Place::Off(_) => "LEFT",
        Place::Worn(Slot::Gloves) => "HANDS",
        Place::Worn(Slot::Shoulders) => "SHLDR",
        Place::Worn(_) => place.name(),
        Place::Charm(_) => "CHARM",
        Place::Ready => "",
    };
    let word: String = word.chars().take(6).collect();
    c.centred(x - 1, y - 3, 1, LINE, &word);
}

/// Three things side by side, and all that each does; one under the other if there is no room.
pub fn offer(s: &mut Sheet, v: &View) {
    let (w, h) = (s.c.w, s.c.h);
    let many = v.rows.len().max(1) as i32;
    s.c.centred(w / 2, h * 13 / 100, 2, AMBER, &v.title);
    for (i, line) in wrap(&v.text, w - 60).iter().enumerate() {
        s.c.centred(w / 2, h * 13 / 100 + 24 + i as i32 * LEAD, 1, DIM, line);
    }
    let wide = ((w - 60 - (many - 1) * 14) / many).min(178);
    let lines = |r: &Row| {
        let name = wrap(&r.text, (wide - 16) / 2).len() as i32 * NAME_LEAD;
        name + r.right.split('\n').map(|does| wrap(does, wide - 20).len() as i32 * LEAD + 4).sum::<i32>()
    };
    let tall = v.rows.iter().map(lines).max().unwrap_or(0) + 36;
    let (left, top) = (w / 2 - (wide * many + 14 * (many - 1)) / 2, h * 32 / 100);
    for (i, r) in v.rows.iter().enumerate() {
        let on = i == v.at;
        let (x, y) = (left + i as i32 * (wide + 14), top - if on { 6 } else { 0 });
        let ink = tone(r.tone);
        s.c.plate(x, y, wide, tall, fade(if on { LIT } else { DEEP }, 0.96), if on { AMBER } else { LINE });
        s.c.rect(x + 1, y + 1, wide - 2, 3, if on { ink } else { mix(ink, BLACK, 0.5) });
        let mut at = y + 14;
        for line in wrap(&r.text, (wide - 16) / 2) {
            s.c.centred(x + wide / 2, at, 2, if on { ink } else { mix(ink, BLACK, 0.25) }, &line);
            at += NAME_LEAD;
        }
        at += 6;
        s.c.rect(x + wide / 2 - 14, at - 4, 28, 1, LINE);
        for does in r.right.split('\n') {
            let bad = does.starts_with('-');
            for line in wrap(does, wide - 20) {
                s.c.centred(x + wide / 2, at + 4, 1, if bad { RED } else if on { PALE } else { DIM }, &line);
                at += LEAD;
            }
            at += 4;
        }
        s.spots.push(([x, y, wide, tall], i));
    }
    if let Some((about, t)) = v.detail.first() {
        s.c.centred(w / 2, top + tall + 14, 1, tone(*t), about);
    }
}

pub fn branch_ink(b: Branch) -> Ink {
    match b {
        Branch::Steel => [186, 190, 204, 255],
        Branch::Shadow => GREEN,
        Branch::Lore => [158, 122, 210, 255],
        Branch::Bell => AMBER,
        Branch::Kin => [112, 158, 204, 255],
        Branch::Red => [206, 84, 70, 255],
        Branch::Wick => [240, 150, 70, 255],
    }
}

/// A sheet as wide as this has room for a branch and what is said of it side by side.
const BESIDE_FROM: i32 = 380;

/// Seconds one that has just been learned rings.
pub const RINGS: f32 = 0.9;

/// The branch that is looked at, growing.
pub fn tree(s: &mut Sheet, v: &View, now: f32) {
    let (w, h) = (s.c.w, s.c.h);
    let Some(chosen) = v.nodes.get(v.at).map(|n| n.branch) else { return };
    // What is chosen stands beside the branch; under it, where there is no room.
    let beside = w >= BESIDE_FROM;
    let (field, text_x) = if beside { (w * 58 / 100, w * 58 / 100 + 14) } else { (w - 26, 36) };
    let top = TOP + 8;
    let floor = h - FOOT - 34 - if beside { 0 } else { 92 };
    let first = skills::first(chosen);
    let high = v.nodes[first..first + PER_BRANCH].iter().map(|n| n.at.1).fold(1.0f32, f32::max);
    let rise = (floor - top - 8) as f32 / high;
    let across = (field - 26 - 60) as f32 / 4.0;
    let spot = |n: &Node| (26 + 34 + ((n.at.0 - chosen as usize as f32 * 6.0) * across) as i32, floor - (n.at.1 * rise) as i32);
    let ink = branch_ink(chosen);
    // Roots.
    for (dx, dy) in [(-70, 12), (-38, 17), (-12, 20), (16, 19), (44, 15), (74, 11)] {
        let x = 26 + 34 + (2.0 * across) as i32;
        s.c.line((x, floor + 12), (x + dx, floor + 10 + dy), mix(ink, BLACK, 0.78));
    }
    let mine = || v.nodes.iter().enumerate().filter(|(_, n)| n.branch == chosen);
    for (_, n) in mine() {
        let to = spot(n);
        for need in &n.needs {
            let m = &v.nodes[*need];
            let from = spot(m);
            let ink = if m.rank > 0 && n.rank > 0 { ink } else if m.rank > 0 { mix(ink, BLACK, 0.35) } else { mix(ink, BLACK, 0.78) };
            // Up, over, and up again: like something that grew.
            let mid = (from.1 + to.1) / 2;
            for o in 0..if m.rank > 0 { 2 } else { 1 } {
                s.c.line((from.0 + o, from.1), (from.0 + o, mid + 3), ink);
                s.c.line((from.0 + o, mid + 3), (to.0 + o, mid - 3), ink);
                s.c.line((to.0 + o, mid - 3), (to.0 + o, to.1), ink);
            }
        }
    }
    let size = ((rise * 0.30) as i32).clamp(9, 18);
    for (i, n) in mine() {
        let (x, y) = spot(n);
        node(&mut s.c, n, (x, y), size, ink, now + i as f32);
        if i == v.at && !v.aside {
            corners(&mut s.c, x, y, size + 4 + i32::from((now * 4.0).sin() > 0.0), SEEN);
        }
        s.spots.push(([x - size - 5, y - size - 5, size * 2 + 10, size * 2 + 10], i));
    }
    // One that has just been learned rings out.
    if let Some((i, t)) = s.learned && let Some(n) = v.nodes.get(i).filter(|n| n.branch == chosen) {
        let (x, y) = spot(n);
        for k in 0..3 {
            let far = (t - k as f32 * 0.12) / RINGS;
            if (0.0..1.0).contains(&far) {
                let (r, ink) = (size as f32 + far.sqrt() * 70.0, fade(mix(ink, PALE, 0.5), 1.0 - far));
                for a in 0..90 {
                    let a = a as f32 * std::f32::consts::TAU / 90.0;
                    s.c.dot(x + (a.cos() * r) as i32, y + (a.sin() * r) as i32, ink);
                    s.c.dot(x + (a.cos() * (r - 1.0)) as i32, y + (a.sin() * (r - 1.0)) as i32, ink);
                }
            }
        }
    }
    if beside {
        s.c.rect(text_x - 8, top, 1, h - FOOT - top - 8, LINE);
        details(&mut s.c, text_x, top + 4, w - 26 - text_x, v);
    } else {
        let y = h - FOOT - 92;
        s.c.plate(26, y, w - 52, 90, DEEP, LINE);
        details(&mut s.c, text_x, y + 6, w - 72, v);
    }
}

fn node(c: &mut Canvas, n: &Node, (x, y): (i32, i32), r: i32, own: Ink, beat: f32) {
    let edge = if n.barred { mix(RED, BLACK, 0.5) } else if n.rank > 0 { own } else if n.open { mix(own, PALE, 0.3) } else { LINE };
    let full = if n.rank > 0 { mix(BLACK, own, 0.35 + 0.5 * f32::from(n.rank) / f32::from(n.ranks.max(1))) } else { DEEP };
    if n.last {
        // The two that shut each other out are cut like stones.
        let r = r + 2;
        for (r, ink) in [(r, edge), (r - 2, full)] {
            for k in 0..=r {
                c.rect(x - (r - k), y - k, (r - k) * 2 + 1, 1, ink);
                c.rect(x - (r - k), y + k, (r - k) * 2 + 1, 1, ink);
            }
        }
    } else {
        c.disc(x, y, r, edge);
        c.disc(x, y, r - 1, BLACK);
        c.disc(x, y, r - 2, full);
    }
    if n.barred {
        c.line((x - 3, y - 3), (x + 3, y + 3), RED);
        c.line((x + 3, y - 3), (x - 3, y + 3), RED);
    } else if n.rank > 0 {
        let k = (r / 3).max(3);
        for o in 0..2 {
            c.line((x - k, y + o), (x - k / 3, y + k * 2 / 3 + o), PALE);
            c.line((x - k / 3, y + k * 2 / 3 + o), (x + k, y - k * 2 / 3 + o), PALE);
        }
    } else if n.open && (beat * 3.0).sin() > -0.2 {
        let k = r / 3;
        c.rect(x - k, y, k * 2 + 1, 1, mix(own, PALE, 0.5));
        c.rect(x, y - k, 1, k * 2 + 1, mix(own, PALE, 0.5));
    }
    if n.ranks > 1 {
        for k in 0..n.ranks {
            c.rect(x - i32::from(n.ranks) * 2 + i32::from(k) * 4 + 1, y + r + 3, 2, 2, if k < n.rank { own } else { LINE });
        }
    }
}
