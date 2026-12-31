//! The guide: a magazine with everything in it, to be read from the start menu and from the
//! middle of an evening. It is made anew from the tables the game is played by, so what it says
//! is so. Left and right turn its pages; whatever is chosen on a page moves.
//!
//! [`press`] lays pages out, [`issue`] says what is on them, and this reads and draws them.

mod issue;
pub mod press;

use super::{
    beings::Outfit,
    book::branch_ink,
    icons,
    portrait::{Figure, Model},
    screen::{Hint, Sheet},
};
use crate::{
    data::{
        foes::{Kind, Omen},
        gear::{Trait, What},
        guide,
        lords::{self, Feat},
        people::CALLINGS,
        skills::{Branch, SKILLS},
        suits::{PLACES, Suit},
    },
    sim::{Snd, feat, foe::{Act, Foe, State}, menu::MenuInput, save::Save},
};
use glam::Vec2;
use oz_engine::canvas::*;
use oz_input::hands::{Action, Devices};
use press::{BUTTONS, ROUND, Blows, FOOT, Face, Ink as Print, Item, MARGIN, MOVE_APART, Plate, Press, SIGN_HIGH, Shows, Sign, Size, Strip, TOP, apart};
use std::f32::consts::{PI, TAU};

/// All that have a name, for it to be seen when one of them has another.
static EVERY_BUTTON: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| super::options::Do::all().iter().map(|a| format!("{{{}}} ", a.id())).collect());

/// Seconds a page takes to turn.
const TURNS: f32 = 0.26;
/// What the edges of the magazine are among the things that can be pointed at.
const EDGE_BACK: usize = 9_000;
const EDGE_ON: usize = 9_001;
/// How many places one can go back to.
const REMEMBERED: usize = 32;
/// Seconds between two of its strings of blows, while somebody watches.
const RESTS: f32 = 1.2;
const STANDS_READY: f32 = 0.9;
/// Seconds a guardian is left alone before it shows itself once more.
const WAITS: f32 = 2.6;
/// How well what is lent for a picture is made.
const LENT_TIER: u8 = 3;
/// One of the things with names, for a suit of which every piece is one.
const GILT: u8 = 81;

/// The guide, and where in it somebody is.
#[derive(Default)]
pub struct Guide {
    pub open: bool,
    issue: Option<Press>,
    /// What the buttons in it are called: other ones, and it is printed again.
    called: String,
    /// The page that is open, or the left one of the two.
    at: usize,
    /// Which page, and which thing on it.
    chosen: Option<(usize, usize)>,
    past: Vec<(usize, Option<(usize, usize)>)>,
    /// Seconds since this was chosen.
    since: f32,
    /// Seconds since a page was turned, and whether it was turned forward.
    turned: f32,
    ahead: bool,
    /// Whoever the chosen thing shows, dressed.
    outfit: Option<(Shows, Outfit)>,
}

/// The last picture of it, for the page that is being turned.
#[derive(Default)]
pub struct Leaves {
    old: Canvas,
}

impl Guide {
    /// Opens it where it was left.
    pub fn show(&mut self) {
        (self.open, self.turned, self.since) = (true, TURNS, 0.0);
        self.past.clear();
    }

    /// Opens it at whatever is found by this, for pictures.
    pub fn show_at(&mut self, id: &str, sheet: (i32, i32), further: usize) {
        self.show();
        self.lay_out(sheet, &|t| t.into());
        self.go_to(id);
        for _ in 0..further {
            self.step(&MenuInput { step: Some((0, 1)), ..MenuInput::default() }, 0, sheet, &|t| t.into(), 0.0);
        }
        self.turned = TURNS;
    }

    fn lay_out(&mut self, (w, h): (i32, i32), buttons: &dyn Fn(&str) -> String) {
        let size = Size::of(w.max(1), h.max(1));
        let called = buttons(&EVERY_BUTTON);
        if self.called == called && self.issue.as_ref().is_some_and(|i| i.size == size) {
            return;
        }
        self.called = called;
        // Another window, or a pad in hand: the same chapter, about as far into it.
        let (chapter, far) = self.issue.as_ref().map_or((0, 0.0), |old| {
            let c = old.pages.get(self.at).map_or(0, |p| p.chapter);
            let (first, long) = span(old, c);
            (c, self.at.saturating_sub(first) as f32 / long.max(1) as f32)
        });
        let new = issue::print(size, buttons);
        if self.issue.as_ref().is_some_and(|old| old.size == size && old.pages.len() == new.pages.len()) {
            // Only the names of buttons: everything stands where it did.
            self.issue = Some(new);
            return;
        }
        let (first, long) = span(&new, chapter);
        let at = if self.at == 0 { 0 } else { first + (far * long as f32) as usize };
        self.issue = Some(new);
        self.past.clear();
        self.open_at(at, None);
    }

    /// The pages that lie open.
    fn spread(&self) -> std::ops::Range<usize> {
        let two = self.issue.as_ref().is_some_and(|i| i.size.two);
        let last = self.issue.as_ref().map_or(0, |i| i.pages.len());
        let end = if two && self.at > 0 { self.at + 2 } else { self.at + 1 };
        self.at..end.min(last)
    }

    /// Everything on them that can be chosen, from top to bottom.
    fn live(&self) -> Vec<(usize, usize)> {
        let Some(issue) = &self.issue else { return Vec::new() };
        self.spread().flat_map(|p| issue.pages[p].put.iter().enumerate().filter(|(_, q)| q.item.is_live()).map(move |(i, _)| (p, i))).collect()
    }

    fn item(&self, (page, place): (usize, usize)) -> Option<&Item> {
        self.issue.as_ref()?.pages.get(page)?.put.get(place).map(|p| &p.item)
    }

    /// What stands in the picture of these pages now, if they have one.
    fn shows(&self) -> Option<Shows> {
        let issue = self.issue.as_ref()?;
        if self.at == 0 {
            return Some(Shows::Suit(Suit::Redhand, usize::from(LENT_TIER)));
        }
        let usual = self.spread().find_map(|p| match issue.pages[p].plate { Some(Plate::Figure(s)) => Some(s), _ => None })?;
        Some(self.chosen.and_then(|c| self.item(c)).and_then(|i| i.shows).unwrap_or(usual))
    }

    /// Opens it there. Without anything to choose, the first thing that moves is.
    fn open_at(&mut self, page: usize, chosen: Option<(usize, usize)>) {
        let Some(issue) = &self.issue else { return };
        let page = page.min(issue.pages.len().saturating_sub(1));
        // Two lie side by side, and the cover alone.
        self.at = if issue.size.two && page > 0 { page - (page + 1) % 2 } else { page };
        let live = self.live();
        self.chosen = chosen.filter(|c| live.contains(c)).or_else(|| live.first().copied());
        self.since = 0.0;
        self.dress();
    }

    fn choose(&mut self, to: (usize, usize)) {
        if self.chosen != Some(to) {
            (self.chosen, self.since) = (Some(to), 0.0);
            self.dress();
        }
    }

    fn dress(&mut self) {
        let shows = self.shows();
        if shows != self.outfit.map(|o| o.0) {
            self.outfit = shows.and_then(|s| outfit(s).map(|o| (s, o)));
        }
    }

    /// One turn of a page, on or back. False at the covers.
    fn turn(&mut self, on: bool) -> bool {
        let last = self.issue.as_ref().map_or(0, |i| i.pages.len());
        let spread = self.spread();
        let to = if on { spread.end } else { self.at.wrapping_sub(1) };
        if to >= last {
            return false;
        }
        (self.turned, self.ahead) = (0.0, on);
        self.open_at(to, None);
        true
    }

    /// To the page of something, which can be gone back from.
    fn go_to(&mut self, id: &str) -> bool {
        let Some(place) = self.issue.as_ref().and_then(|i| i.found.get(id).copied()) else { return false };
        let from = (self.at, self.chosen);
        let was = self.at;
        self.open_at(place.0, Some(place));
        if self.at != was {
            (self.turned, self.ahead) = (0.0, self.at > was);
            self.past.push(from);
            if self.past.len() > REMEMBERED {
                self.past.remove(0);
            }
        }
        true
    }

    fn chapter(&mut self, by: i32) -> bool {
        let Some(issue) = &self.issue else { return false };
        let now = self.spread().filter_map(|p| issue.pages.get(p)).map(|p| p.chapter).next_back().unwrap_or(0);
        let first = |c: usize| issue.chapters.get(c).map(|c| c.first);
        // Back is to the beginning of this one first, as with a song.
        let to = if by > 0 { first(now + 1) } else {
            let own = first(now).unwrap_or(0);
            if self.at > own { Some(own) } else { now.checked_sub(1).and_then(first).or(Some(0)) }
        };
        let Some(to) = to else { return false };
        let was = self.at;
        self.open_at(to, None);
        if self.at == was {
            return false;
        }
        (self.turned, self.ahead) = (0.0, self.at > was);
        true
    }

    /// What the buttons said, and pages turned with the wheel. Says what is to be heard.
    pub fn step(&mut self, m: &MenuInput, wheel: i32, sheet: (i32, i32), buttons: &dyn Fn(&str) -> String, dt: f32) -> Option<Snd> {
        self.lay_out(sheet, buttons);
        self.since += dt;
        self.turned += dt;
        let live = self.live();
        let heard = |turned: bool| turned.then_some(Snd::Page);
        if m.close {
            self.open = false;
            return Some(Snd::Back);
        }
        if m.back {
            if let Some((at, chosen)) = self.past.pop() {
                (self.turned, self.ahead) = (0.0, at > self.at);
                self.open_at(at, chosen);
                return Some(Snd::Page);
            }
            let contents = self.issue.as_ref().and_then(|i| i.found.get("contents")).map_or(0, |c| c.0);
            if self.at > contents && !self.spread().any(|p| p == contents) {
                self.go_to("contents");
                self.past.clear();
                return Some(Snd::Page);
            }
            self.open = false;
            return Some(Snd::Back);
        }
        if wheel != 0 {
            return heard(self.turn(wheel < 0));
        }
        if m.tab != 0 {
            return heard(self.chapter(m.tab));
        }
        match m.point {
            Some(EDGE_BACK) if m.click => return heard(self.turn(false)),
            Some(EDGE_ON) if m.click => return heard(self.turn(true)),
            Some(i) => {
                if let Some(to) = live.get(i) {
                    self.choose(*to);
                }
            }
            None => {}
        }
        match m.step {
            Some((x, 0)) if x != 0 => return heard(self.turn(x > 0)),
            Some((_, y)) => {
                let now = self.chosen.and_then(|c| live.iter().position(|l| *l == c));
                let to = now.map_or(Some(0), |n| n.checked_add_signed(y as isize)).filter(|n| *n < live.len());
                if let Some(to) = to {
                    self.choose(live[to]);
                    return Some(Snd::Move);
                }
                // Past the last of them is the next page.
                let turned = self.turn(y > 0);
                if turned && y < 0 && let Some(last) = self.live().last() {
                    self.choose(*last);
                }
                return heard(turned);
            }
            None => {}
        }
        let on_it = m.click && m.point.is_some_and(|p| p < EDGE_BACK) || m.accept;
        if on_it && let Some(to) = self.chosen.and_then(|c| self.item(c)).and_then(|i| i.to.clone()) {
            return heard(self.go_to(&to));
        }
        if m.accept && self.at == 0 {
            return heard(self.turn(true));
        }
        None
    }

    fn hint(&self) -> String {
        let to = self.chosen.and_then(|c| self.item(c)).is_some_and(|i| i.to.is_some());
        let contents = self.past.is_empty() && self.issue.as_ref().and_then(|i| i.found.get("contents")).is_some_and(|c| self.at == 0 || self.spread().any(|p| p == c.0));
        let back = if !self.past.is_empty() { "BACK" } else if contents { "CLOSE" } else { "CONTENTS" };
        let go = if self.at == 0 { "(A) OPEN IT   " } else if to { "(A) GO THERE   " } else { "" };
        format!("LEFT AND RIGHT TURN THE PAGE   (LB)(RB) CHAPTER   {go}(B) {back}")
    }
}

/// The first page of a chapter, and how many it has.
fn span(issue: &Press, chapter: usize) -> (usize, usize) {
    let first = issue.chapters.get(chapter).map_or(0, |c| c.first);
    let next = issue.chapters.get(chapter + 1).map_or(issue.pages.len(), |c| c.first);
    (first, next.saturating_sub(first))
}

/// Somebody dressed, and holding what it is about; or nobody, if it is not about somebody.
fn outfit(shows: Shows) -> Option<Outfit> {
    let whole = |save: &mut Save, suit: Suit, made: usize| {
        for slot in PLACES {
            let id = save.gain(What::Piece(suit, slot), LENT_TIER, vec![Trait(12); made.min(3)], (made > 3).then_some(GILT));
            save.wear(id);
        }
    };
    let mut save = match shows {
        Shows::Calling(n) => Save::new("", (n % 6) as u8, n as u8, 1),
        Shows::Build(n) => {
            let b = &guide::BUILDS[n];
            let calling = CALLINGS.iter().position(|c| c.name == b.calling).unwrap_or(0);
            let mut save = Save::new("", (n % 6) as u8, calling as u8, 1);
            whole(&mut save, b.suit, 3);
            for what in [Some(What::Arm(b.hand)), b.other].into_iter().flatten() {
                let id = save.gain(what, LENT_TIER, Vec::new(), None);
                if what == What::Arm(b.hand) { save.hands[0] = Some(id) } else { save.off[0] = Some(id) }
            }
            save
        }
        Shows::Suit(suit, made) => {
            let mut save = Save::new("", 0, 0, 1);
            whole(&mut save, suit, made);
            save
        }
        Shows::Arm(w) => {
            let mut save = Save::new("", 0, 0, 1);
            let id = save.gain(What::Arm(w), LENT_TIER, Vec::new(), None);
            (save.hands[0], save.off) = (Some(id), [None; 2]);
            save
        }
        Shows::Foe(..) | Shows::Entrance(_) | Shows::Feat(..) => return None,
    };
    save.hand = 0;
    Some(super::portrait::of(&save))
}

/// Where in all it does somebody is, who does it over and over: which move, how many seconds
/// into it, and which blow of it is coming, with the seconds that one takes and has gone.
struct Turn {
    mv: usize,
    into: f32,
    blow: Option<(usize, f32, f32)>,
    /// Seconds left before it begins again.
    rests: f32,
}

fn turn_of(moves: &[Blows], since: f32) -> Option<Turn> {
    let long = |m: &Blows| m.iter().map(|b| b.1).sum::<f32>();
    let all: f32 = moves.iter().map(|m| long(m) + RESTS).sum();
    if since < STANDS_READY || all <= 0.0 {
        return None;
    }
    let mut t = (since - STANDS_READY) % all;
    for (mv, m) in moves.iter().enumerate() {
        if t < long(m) + RESTS {
            let mut from = 0.0;
            for (i, (_, after)) in m.iter().enumerate() {
                if t < from + after {
                    return Some(Turn { mv, into: t, blow: Some((i, t - from, *after)), rests: 0.0 });
                }
                from += after;
            }
            return Some(Turn { mv, into: long(m), blow: None, rests: long(m) + RESTS - t });
        }
        t -= long(m) + RESTS;
    }
    None
}

fn blows(kind: Kind, part: usize) -> Vec<Blows> {
    kind.moves(part).iter().map(|m| std::iter::once((m.omen, m.wind)).chain(m.then.iter().copied()).collect()).collect()
}

/// One of them as it is so long after somebody began to watch.
fn posing(shows: Shows, since: f32) -> Option<Foe> {
    let new = |kind| {
        let mut foe = Foe::new(1, kind, Vec2::ZERO, 0.0, 1.0);
        (foe.hidden, foe.stone, foe.state) = (false, false, State::Hunt);
        foe
    };
    Some(match shows {
        Shows::Foe(kind, part) => {
            let mut foe = new(kind);
            foe.part = part;
            if let Some(turn) = turn_of(&blows(kind, part), since) {
                foe.next = turn.mv;
                foe.state = match turn.blow {
                    Some((blow, t, long)) => State::Wind { mv: kind.moves(part)[turn.mv], blow, t, long },
                    None => State::Rest { t: turn.rests },
                };
            }
            foe
        }
        Shows::Entrance(kind) => {
            let mut foe = new(kind);
            let t = since % (WAITS + lords::ENTRANCE + STANDS_READY);
            foe.state = if t < WAITS { State::Idle } else if t < WAITS + lords::ENTRANCE { State::Show { act: Act::Entrance, t: t - WAITS, long: lords::ENTRANCE } } else { State::Hunt };
            foe
        }
        Shows::Feat(kind, feat) => {
            let mut foe = new(kind);
            let long = feat::length(feat, 0);
            let t = since % (long + lords::SPENT) - STANDS_READY.min(since);
            foe.state = if t < 0.0 { State::Hunt } else if t < long { State::Feat { feat, t, long } } else { State::Rest { t: lords::SPENT } };
            foe
        }
        _ => return None,
    })
}

/// What the game's own letters and lines are printed in, on day pages and on night ones.
struct Paper {
    paper: Ink,
    shade: Ink,
    plain: Ink,
    dim: Ink,
    blood: Ink,
    moss: Ink,
    rust: Ink,
    sea: Ink,
    /// Over what is chosen.
    marker: Ink,
}

const DAY: Paper = Paper {
    paper: [204, 202, 190, 255], shade: [176, 173, 162, 255], plain: [24, 21, 28, 255], dim: [88, 84, 88, 255], blood: [148, 20, 30, 255], moss: [26, 84, 70, 255], rust: [142, 72, 14, 255], sea: [34, 82, 138, 255], marker: [250, 190, 60, 70],
};
const NIGHT: Paper = Paper {
    paper: [17, 16, 24, 255], shade: [34, 33, 44, 255], plain: [208, 212, 212, 255], dim: [132, 138, 146, 255], blood: [236, 100, 98, 255], moss: [122, 190, 168, 255], rust: [234, 160, 88, 255], sea: [126, 180, 232, 255], marker: [240, 172, 84, 36],
};
/// Behind a branch.
const TREE_GROUND: Ink = [11, 10, 16, 255];
/// The page before the sealed ones.
const RED_PAGE: Ink = [128, 14, 24, 255];

impl Paper {
    fn ink(&self, i: Print) -> Ink {
        match i { Print::Plain => self.plain, Print::Dim => self.dim, Print::Blood => self.blood, Print::Moss => self.moss, Print::Rust => self.rust }
    }
    fn mark(&self, omen: Omen) -> Ink {
        match omen { Omen::Ring => self.plain, Omen::Diamond => self.blood, Omen::Triangle => self.rust, Omen::Dart => self.sea }
    }
}

/// Everything of it that is on the screen, with the buttons called by these names.
pub fn draw(s: &mut Sheet, g: &Guide, d: &Devices, now: f32) {
    let Some(issue) = &g.issue else { return };
    let size = issue.size;
    s.covers = true;
    let (w, h) = (s.c.w, s.c.h);
    s.c.rect(0, 0, w, h, fade(BLACK, 0.94));
    let top = (h - BUTTONS - size.tall) / 2;
    let middle = w / 2;
    let turning = g.turned < TURNS;
    let last = if size.two { middle } else { middle - size.wide / 2 };
    let first = if size.two { last - size.wide } else { last };
    let live = g.live();

    // How much of it lies on either side.
    let read = g.at as f32 / issue.pages.len().max(1) as f32;
    const THICK: f32 = 5.0;
    let (left, right) = (if g.at == 0 { last } else { first }, last + size.wide);
    for k in 0..(1.0 + read * THICK) as i32 {
        if g.at > 0 {
            s.c.rect(left - 1 - k, top + 2 + k, 1, size.tall - 3, if k % 2 == 0 { DAY.shade } else { mix(DAY.shade, BLACK, 0.4) });
        }
    }
    for k in 0..(1.0 + (1.0 - read) * THICK) as i32 {
        s.c.rect(right + k, top + 2 + k, 1, size.tall - 3, if k % 2 == 0 { DAY.shade } else { mix(DAY.shade, BLACK, 0.4) });
    }
    for p in g.spread() {
        // The cover lies on the right.
        let on_right = !size.two || p.is_multiple_of(2);
        let x = if on_right { last } else { first };
        page(s, g, issue, p, (x, top), on_right, &live, now, turning);
    }
    if turning {
        turn_page(s, g, size, (first, last, top));
    } else {
        s.leaves.old.fit(w, h);
        s.leaves.old.data.copy_from_slice(&s.c.data);
    }

    // The edges are for turning, and say so to whoever has a mouse.
    let wide = left.max(18);
    s.spots.push(([0, 0, wide + 6, h], EDGE_BACK));
    s.spots.push(([right - 6, 0, w - right + 6, h], EDGE_ON));
    let hint = d.family_hint(&g.hint());
    s.c.centred(middle, h - BUTTONS + 3, 1, DIM, &hint);
    if !d.is_pad() {
        for (x, there, text) in [(ROUND, g.at > 0, "<"), (w - ROUND - width(">"), g.spread().end < issue.pages.len(), ">")] {
            s.c.text(x, h - BUTTONS + 3, 1, if there { PALE } else { DEEP }, text);
        }
    }
}

/// The leaf that is on its way over: what was there is squeezed against the back of the
/// magazine, and what is new comes out from there.
fn turn_page(s: &mut Sheet, g: &Guide, size: Size, (first, last, top): (i32, i32, i32)) {
    if (s.leaves.old.w, s.leaves.old.h) != (s.c.w, s.c.h) {
        return;
    }
    let k = g.turned / TURNS;
    let k = k * k * (3.0 - 2.0 * k);
    let new = s.c.data.clone();
    let (wide, w) = (size.wide, s.c.w);
    let old = &s.leaves.old.data;
    let mut lay = |from: &[u8], source: i32, to: i32, share: f32, from_left: bool| {
        // A page as narrow as it looks from here, held by one of its edges.
        let seen = (wide as f32 * share) as i32;
        for y in top.max(0)..(top + size.tall).min(s.c.h) {
            for i in 0..seen {
                let at = source + (i as f32 / share) as i32;
                let x = if from_left { to + i } else { to + wide - seen + i };
                if at < 0 || at >= w || x < 0 || x >= w {
                    continue;
                }
                let (a, b) = (((y * w + at) * 4) as usize, ((y * w + x) * 4) as usize);
                let dark = 0.55 + 0.45 * share;
                for c in 0..3 {
                    s.c.data[b + c] = (f32::from(from[a + c]) * dark) as u8;
                }
                s.c.data[b + 3] = from[a + 3];
            }
        }
    };
    if !size.two {
        if g.ahead {
            lay(old, first, first, 1.0 - k, true);
        } else {
            lay(old, first, first, 1.0, true);
            lay(&new, first, first, k, true);
        }
        return;
    }
    let half = (k * PI).cos();
    match (g.ahead, half > 0.0) {
        (true, true) => {
            lay(old, first, first, 1.0, true);
            lay(old, last, last, half, true);
        }
        (true, false) => {
            lay(old, first, first, 1.0, true);
            lay(&new, first, first, -half, false);
        }
        (false, true) => {
            lay(old, last, last, 1.0, true);
            lay(old, first, first, half, false);
        }
        (false, false) => {
            lay(old, last, last, 1.0, true);
            lay(&new, last, last, -half, true);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn page(s: &mut Sheet, g: &Guide, issue: &Press, n: usize, (x, y): (i32, i32), on_right: bool, live: &[(usize, usize)], now: f32, turning: bool) {
    let page = &issue.pages[n];
    let size = issue.size;
    let of = if page.night { &NIGHT } else { &DAY };
    let sheet = match page.face { Face::Cover => BLACK, Face::Stop => RED_PAGE, _ => of.paper };
    leaf(&mut s.c, (x, y), size, sheet, size.two, on_right);
    match page.face {
        Face::Cover => return cover(s, g, (x, y), size, turning),
        Face::Notice(which) => notice(&mut s.c, (x, y), size, which),
        Face::Stop => stop(&mut s.c, (x, y), size),
        Face::Words => {}
    }
    if let Some(plate) = page.plate {
        // All of the page, or the side of it that is not for words.
        let (left, _) = size.column(true);
        let wide = if size.two { size.wide } else { left - 4 };
        match plate {
            Plate::Figure(_) => figure(s, g, [x, y, wide, size.tall], turning),
            Plate::Tree(branch) => tree(s, g, branch, [x, y, wide, size.tall], live, now),
        }
    }
    for (i, put) in page.put.iter().enumerate() {
        let on = g.chosen == Some((n, i));
        let tall = put.item.tall();
        let (left, high) = (x + put.x, y + put.y);
        if on {
            s.c.rect(left - 5, high - 2, put.item.wide + 9, tall + 2, of.marker);
            s.c.rect(left - 7, high - 2, 2, tall + 2, of.blood);
        }
        if let Some(at) = live.iter().position(|l| *l == (n, i)) {
            s.spots.push(([left - 7, high - 3, put.item.wide + 11, tall + 6], at));
        }
        item(&mut s.c, g, issue, &put.item, (left, high), of, on, now);
    }
    if page.face == Face::Stop || page.plate.is_some() && size.two {
        return;
    }
    // The number, on the outer side.
    let foot = y + size.tall - FOOT + 9;
    let (number, name) = ((n + 1).to_string(), issue.chapters.get(page.chapter).map_or("", |c| &*c.name));
    if on_right {
        s.c.right(x + size.wide - MARGIN, foot, 1, of.blood, &number);
        s.c.right(x + size.wide - MARGIN - width(&number) - 8, foot, 1, of.dim, name);
    } else {
        let end = s.c.text(x + MARGIN, foot, 1, of.blood, &number);
        s.c.text(end + 7, foot, 1, of.dim, name);
    }
}

/// Bare paper: a little uneven, and darker where it goes into the back of the magazine.
fn leaf(c: &mut Canvas, (x, y): (i32, i32), size: Size, ink: Ink, bound: bool, on_right: bool) {
    c.rect(x, y, size.wide, size.tall, ink);
    let (lighter, darker) = (mix(ink, PALE, 0.07), mix(ink, BLACK, 0.06));
    for j in 0..size.tall {
        // Fibres: few enough to cost nothing, and always the same ones.
        let mut i = (j * 37 + (j * j) % 53) % 29;
        while i < size.wide {
            c.dot(x + i, y + j, if (i + j) % 3 == 0 { lighter } else { darker });
            i += 17 + (i * 7 + j * 3) % 23;
        }
    }
    const DEEP_IN: i32 = 12;
    if bound {
        for k in 0..DEEP_IN {
            let share = 0.42 * (1.0 - k as f32 / DEEP_IN as f32).powi(2);
            c.rect(if on_right { x + k } else { x + size.wide - 1 - k }, y, 1, size.tall, fade(BLACK, share));
        }
    }
}

/// Words across the middle, without the dark edge that they have over the world.
fn across(c: &mut Canvas, x: i32, y: i32, size: i32, ink: Ink, text: &str) {
    c.text(x - width(text) * size / 2, y, size, ink, text);
}

/// The largest these words can be in so much room.
fn fitting(text: &str, wide: i32, most: i32) -> i32 {
    (1..=most).rev().find(|n| width(text) * n <= wide).unwrap_or(1)
}

fn cover(s: &mut Sheet, g: &Guide, (x, y): (i32, i32), size: Size, turning: bool) {
    let (middle, wide) = (x + size.wide / 2, size.wide - 2 * MARGIN);
    let great = fitting("HUSH", wide, (size.tall / 44).max(3));
    across(&mut s.c, middle, y + 12, great, PALE, "HUSH");
    let under = y + 12 + great * 9;
    across(&mut s.c, middle, under, 1, AMBER, "THE LOWMARCH ALMANAC");
    let lines = [("DRESS FOR THE DARK", 2, NIGHT.blood), ("EVERY FOE AND EVERY BLOW IT HAS", 1, PALE), ("TWELVE BUILDS THAT WORK", 1, PALE), ("THE LAST PAGES ARE SEALED. LEAVE THEM SO.", 1, DIM)];
    let tall: i32 = lines.iter().map(|(_, n, _)| press::lead(*n)).sum();
    let mut at = y + size.tall - 10 - tall;
    let window = [x + 8, under + 14, size.wide - 16, at - 8 - (under + 14)];
    stand(s, g, window, turning);
    for (text, n, ink) in lines {
        across(&mut s.c, middle, at, fitting(text, wide, n), ink, text);
        at += press::lead(n);
    }
}

fn notice(c: &mut Canvas, (x, y): (i32, i32), size: Size, which: usize) {
    let (head, text) = guide::NOTICES[which % guide::NOTICES.len()];
    let head = press::said(head);
    let wide = size.wide - 2 * MARGIN - 28;
    let great = fitting(&head, wide, 4);
    let lines = wrap(&press::said(text), wide);
    let tall = great * 9 + 16 + lines.len() as i32 * LEAD + 28;
    let top = y + (size.tall - tall) / 2;
    c.frame(x + MARGIN, top - 6, size.wide - 2 * MARGIN, tall + 12, DAY.plain);
    c.frame(x + MARGIN + 3, top - 3, size.wide - 2 * MARGIN - 6, tall + 6, DAY.dim);
    across(c, x + size.wide / 2, top + 14, great, DAY.plain, &head);
    for (i, line) in lines.iter().enumerate() {
        across(c, x + size.wide / 2, top + 14 + great * 9 + 10 + i as i32 * LEAD, 1, DAY.plain, line);
    }
}

fn stop(c: &mut Canvas, (x, y): (i32, i32), size: Size) {
    let wide = size.wide - 2 * MARGIN;
    let great = fitting("STOP HERE", wide, 5);
    let mut at = y + size.tall / 5;
    c.text(x + MARGIN, at, great, PALE, "STOP HERE");
    at += great * 9 + 16;
    for text in guide::STOP {
        at = c.block(x + MARGIN, at, wide, PALE, &press::said(text)) + LEAD;
    }
}

/// A dark window with whoever is to be looked at in it.
fn stand(s: &mut Sheet, g: &Guide, [x, y, w, h]: [i32; 4], turning: bool) {
    s.c.rect(x, y, w, h, [8, 7, 9, 255]);
    let Some(shows) = g.shows().filter(|_| !turning) else { return };
    let who = match posing(shows, g.since) {
        Some(foe) => Model::Foe(Box::new(foe)),
        None => match g.outfit { Some((_, o)) => Model::Delver(o), None => return },
    };
    s.figure = Some(Figure { at: [x, y, w, h], who, near: false, shown: matches!(shows, Shows::Arm(_)) });
}

/// What is under the picture: who that is, and more about them.
fn caption(shows: Shows) -> (String, String) {
    match shows {
        Shows::Foe(k, part) => (k.facts().name.into(), if k.is_lord() { ["AT FIRST", "HURT", "NEAR THE END"][part.min(2)].into() } else { String::new() }),
        Shows::Entrance(k) => (k.facts().name.into(), lords::entrance(k).map_or("", |e| e.title).into()),
        Shows::Feat(k, f) => (guide::FEATS.iter().find(|t| t.0 == f).map_or("", |t| t.1).to_uppercase(), k.facts().name.into()),
        Shows::Suit(s, made) => (s.facts().name.into(), ["WRETCHED", "WORN", "FINE", "DREAD", "NAMED"][made.min(4)].into()),
        Shows::Arm(w) => (w.facts().name.into(), String::new()),
        Shows::Calling(n) => (CALLINGS[n].name.into(), "AS THEY SET OUT".into()),
        Shows::Build(n) => (guide::BUILDS[n].name.to_uppercase(), guide::BUILDS[n].calling.into()),
    }
}

fn figure(s: &mut Sheet, g: &Guide, [x, y, w, h]: [i32; 4], turning: bool) {
    let Some(shows) = g.shows() else { return };
    let (name, more) = caption(shows);
    const UNDER: i32 = 38;
    s.c.rect(x, y, w, h, [8, 7, 9, 255]);
    stand(s, g, [x + 5, y + 5, w - 10, h - UNDER - 5], turning);
    let at = y + h - UNDER + 7;
    let great = fitting(&name, w - 20, 2);
    s.c.text(x + 10, at, great, NIGHT.plain, &name);
    if width(&more) <= w - 20 {
        s.c.text(x + 10, at + great * 9, 1, NIGHT.dim, &more);
    }
}

/// A branch as it grows, with the chosen skill lit.
fn tree(s: &mut Sheet, g: &Guide, branch: Branch, [x, y, w, h]: [i32; 4], live: &[(usize, usize)], now: f32) {
    let of = &NIGHT;
    let ink = branch_ink(branch);
    s.c.rect(x, y, w, h, TREE_GROUND);
    let great = fitting(branch.name(), w - 20, 3);
    across(&mut s.c, x + w / 2, y + TOP, great, ink, branch.name());
    across(&mut s.c, x + w / 2, y + TOP + great * 9 + 1, 1, of.dim, &press::said(branch.about()));
    let chosen = g.chosen.and_then(|c| g.item(c)).and_then(|i| i.id.as_deref());
    let mine: Vec<_> = SKILLS.iter().filter(|k| k.branch == branch).collect();
    let high = mine.iter().map(|k| k.at.1).max().unwrap_or(1).max(1);
    let (top, floor) = (y + TOP + great * 9 + 34, y + h - 66);
    let across_each = (w - 44) as f32 / 4.0;
    let spot = |at: (u8, u8)| (x + 22 + (f32::from(at.0) * across_each) as i32, floor - (floor - top) * i32::from(at.1) / i32::from(high));
    for k in &mine {
        let to = spot(k.at);
        for need in k.needs {
            let from = spot(mine[usize::from(*need)].at);
            let mid = (from.1 + to.1) / 2;
            let ink = mix(ink, BLACK, 0.55);
            for o in 0..2 {
                s.c.line((from.0 + o, from.1), (from.0 + o, mid + 3), ink);
                s.c.line((from.0 + o, mid + 3), (to.0 + o, mid - 3), ink);
                s.c.line((to.0 + o, mid - 3), (to.0 + o, to.1), ink);
            }
        }
    }
    let size = (w / 28).clamp(5, 10);
    // Which of the things on the page is which of these.
    let place = |n: usize| live.iter().position(|l| g.item(*l).and_then(|i| i.id.as_deref()).is_some_and(|id| if n == 0 { id == format!("branch:{branch:?}") } else { id == format!("skill:{}", mine[n].name) }));
    for (n, k) in mine.iter().enumerate() {
        let (cx, cy) = spot(k.at);
        let at = place(n);
        let on = chosen.is_some() && at.is_some_and(|at| g.chosen == Some(live[at]));
        let full = if on { mix(ink, PALE, 0.35 + 0.2 * (now * 4.0).sin()) } else { mix(ink, BLACK, 0.62) };
        if k.bars.is_some() {
            for (r, ink) in [(size + 2, if on { PALE } else { ink }), (size, full)] {
                for j in 0..=r {
                    s.c.rect(cx - (r - j), cy - j, (r - j) * 2 + 1, 1, ink);
                    s.c.rect(cx - (r - j), cy + j, (r - j) * 2 + 1, 1, ink);
                }
            }
        } else {
            s.c.disc(cx, cy, size, if on { PALE } else { ink });
            s.c.disc(cx, cy, size - 2, full);
        }
        if w > 200 {
            for (i, line) in wrap(k.name, (across_each * 1.7) as i32).iter().enumerate() {
                let half = width(line) / 2;
                let mid = cx.clamp(x + 6 + half, x + w - 6 - half);
                // The lines go behind it.
                s.c.rect(mid - half - 2, cy + size + 4 + i as i32 * 9, half * 2 + 4, 9, TREE_GROUND);
                s.c.bold(mid - half, cy + size + 5 + i as i32 * 9, 1, if on { PALE } else { of.dim }, line);
            }
        }
        if let Some(at) = at {
            s.spots.push(([cx - size - 6, cy - size - 6, size * 2 + 12, size * 2 + 12], at));
        }
    }
    // What is said of the one that is chosen.
    if let Some(k) = mine.iter().enumerate().find(|(n, _)| place(*n).is_some_and(|at| g.chosen == Some(live[at]))).map(|(_, k)| k) {
        for (i, line) in wrap(k.about, w - 24).iter().enumerate() {
            across(&mut s.c, x + w / 2, y + h - 26 + i as i32 * LEAD, 1, of.plain, line);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn item(c: &mut Canvas, g: &Guide, issue: &Press, item: &Item, (x, y): (i32, i32), of: &Paper, on: bool, now: f32) {
    match item.sign {
        Some(Sign::Icon(icon)) => {
            c.rect(x, y, SIGN_HIGH, SIGN_HIGH, NIGHT.paper);
            icons::draw(c, x + 1, y + 1, 2, icon);
        }
        Some(Sign::Mark(omen)) => {
            c.rect(x, y, SIGN_HIGH, SIGN_HIGH, NIGHT.paper);
            // It closes, lands, and comes again.
            const EACH: f32 = 1.5;
            let along = (now / EACH).fract();
            super::screen::omen_mark(c, (x + SIGN_HIGH / 2) as f32, (y + SIGN_HIGH / 2) as f32, omen, 0.45 + along * 0.55, (1.0 - along) * EACH);
        }
        Some(Sign::Feat(feat)) => floor_of(c, (x, y), feat, now),
        None => {}
    }
    let turn = match item.shows {
        Some(Shows::Foe(kind, part)) if on => turn_of(&blows(kind, part), g.since),
        _ => None,
    };
    let mut at = y;
    for strip in &item.strips {
        match strip {
            Strip::Gap(_) => {}
            Strip::Line { x: in_by, size, ink, text } => _ = c.text(x + in_by, at, *size, of.ink(*ink), text),
            Strip::Ends { x: in_by, left, right, ink, right_ink } => {
                c.text(x + in_by, at, 1, of.ink(*ink), left);
                c.right(x + item.wide, at, 1, of.ink(*right_ink), right);
            }
            Strip::Rule => c.rect(x, at + 1, item.wide, 1, mix(of.dim, of.paper, 0.4)),
            Strip::Score { x: in_by, moves, second } => score(c, (x + in_by, at), moves, *second, turn.as_ref(), of),
            Strip::Leads { x: in_by, text, to, ink } => {
                let end = c.text(x + in_by, at, 1, of.ink(*ink), text);
                let number = issue.found.get(to).map_or(String::new(), |p| (p.0 + 1).to_string());
                let from = x + item.wide - width(&number);
                c.text(from, at, 1, of.blood, &number);
                let mut dot = end + 4 - (end + 4) % 4;
                while dot < from - 4 {
                    c.dot(dot, at + 6, of.dim);
                    dot += 4;
                }
            }
        }
        at += strip.tall();
    }
}

/// What a foe does, written like music. While it does it, a line goes along.
fn score(c: &mut Canvas, (x, y): (i32, i32), moves: &[(usize, Blows)], second: f32, turn: Option<&Turn>, of: &Paper) {
    let mid = y + 8;
    let mut at = x as f32;
    for (n, m) in moves {
        let from = at;
        let end = from + m.iter().map(|(_, after)| apart(*after, second)).sum::<f32>();
        c.rect(from as i32, mid - 7, 2, 15, of.plain);
        c.rect(from as i32, mid, (end - from) as i32, 1, mix(of.dim, of.paper, 0.35));
        let here = turn.filter(|t| t.mv == *n);
        let mut gone = 0.0;
        for (i, (omen, after)) in m.iter().enumerate() {
            let step = apart(*after, second);
            at += step;
            gone += after;
            // It flares as it lands.
            let landed = here.map_or(f32::MAX, |t| t.into - gone + if t.blow.is_none() { RESTS - t.rests } else { 0.0 });
            let flares = (0.0..0.22).contains(&landed);
            note(c, (at as i32, mid), *omen, if flares { 7 } else { 5 }, of.mark(*omen), of.paper);
            let words = format!("{after:.2}");
            let ink = if here.is_some_and(|t| t.blow.is_some_and(|b| b.0 == i)) { of.plain } else { of.dim };
            // Where they stand close there is room for one place after the point.
            let room = m.get(i + 1).map_or(step, |(_, next)| step.min(apart(*next, second)));
            let words = if width(&words) > room as i32 - 3 { format!("{after:.1}") } else { words };
            c.text(at as i32 - width(&words) / 2, y + 18, 1, ink, &words);
        }
        if let Some((blow, t, long)) = here.and_then(|t| t.blow) {
            let before: f32 = m[..blow].iter().map(|(_, after)| apart(*after, second)).sum();
            let head = from + before + apart(m[blow].1, second) * (t / long.max(0.01));
            c.rect(head as i32, mid - 8, 1, 17, of.blood);
        }
        at += press::MARK_ROOM + MOVE_APART;
    }
}

/// One mark, small.
fn note(c: &mut Canvas, (x, y): (i32, i32), omen: Omen, r: i32, ink: Ink, paper: Ink) {
    match omen {
        Omen::Ring => {
            c.disc(x, y, r, ink);
            c.disc(x, y, r - 2, paper);
        }
        Omen::Diamond => (0..=r).for_each(|k| {
            c.rect(x - (r - k), y - k, (r - k) * 2 + 1, 1, ink);
            c.rect(x - (r - k), y + k, (r - k) * 2 + 1, 1, ink);
        }),
        Omen::Triangle => (0..=2 * r - 1).for_each(|k| c.rect(x - k / 2, y - r + k, k / 2 * 2 + 1, 1, ink)),
        Omen::Dart => (-r..=r).for_each(|k| {
            let half = (r - k) * 3 / 5;
            c.rect(x + k, y - half, 1, half * 2 + 1, ink);
        }),
    }
}

/// The floor of a hall from above, and what of it is about to be struck.
fn floor_of(c: &mut Canvas, (x, y): (i32, i32), feat: Feat, now: f32) {
    let r = SIGN_HIGH / 2;
    c.rect(x, y, SIGN_HIGH, SIGN_HIGH, NIGHT.paper);
    let t = (now * 0.6).fract();
    for j in 0..SIGN_HIGH {
        for i in 0..SIGN_HIGH {
            let p = Vec2::new((i - r) as f32 + 0.5, (j - r) as f32 + 0.5);
            let (far, turn) = (p.length() / r as f32, p.y.atan2(p.x));
            if far > 1.0 {
                continue;
            }
            let lit = match feat {
                Feat::Fall => p.distance(Vec2::new(4.0, -3.0)) < 6.0 * t.max(0.3),
                Feat::Rain => [(5.0, 4.0, 0.0), (-6.0, 2.0, 0.33), (1.0, -7.0, 0.66)].into_iter().any(|(a, b, late)| p.distance(Vec2::new(a, b)) < 4.0 * (t + late).fract()),
                Feat::Rings => (far - t).abs() < 0.09,
                Feat::Spokes => (turn * 6.0 / TAU).rem_euclid(1.0) < 0.22 && far < t * 1.6,
                Feat::Slices => (turn * 4.0 / TAU + if t < 0.5 { 0.0 } else { 0.5 }).rem_euclid(1.0) < 0.5,
                Feat::Beams => (turn / TAU * 2.0 - t).rem_euclid(1.0) < 0.10,
            };
            c.dot(x + i, y + j, if lit { NIGHT.rust } else if far < 0.16 { NIGHT.plain } else { NIGHT.shade });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHEET: (i32, i32) = (640, 360);
    const DT: f32 = 1.0 / 60.0;

    fn plain(text: &str) -> String {
        text.into()
    }
    fn guide() -> Guide {
        let mut g = Guide::default();
        g.show();
        g.step(&MenuInput::default(), 0, SHEET, &plain, DT);
        g
    }
    fn press(g: &mut Guide, m: MenuInput) -> Option<Snd> {
        g.step(&m, 0, SHEET, &plain, DT)
    }
    fn walk(x: i32, y: i32) -> MenuInput {
        MenuInput { step: Some((x, y)), ..MenuInput::default() }
    }

    #[test]
    fn it_can_be_read_from_cover_to_cover_with_one_button_and_back() {
        for sheet in [SHEET, (427, 240)] {
            let mut g = Guide::default();
            g.show();
            let mut seen = Vec::new();
            loop {
                g.step(&MenuInput::default(), 0, sheet, &plain, DT);
                seen.extend(g.spread());
                if g.step(&walk(1, 0), 0, sheet, &plain, DT).is_none() {
                    break;
                }
            }
            let all = g.issue.as_ref().expect("it is laid out").pages.len();
            assert_eq!(seen, (0..all).collect::<Vec<_>>());
            while g.step(&walk(-1, 0), 0, sheet, &plain, DT).is_some() {}
            assert_eq!(g.at, 0);
        }
    }

    #[test]
    fn every_page_can_be_drawn_on_every_sheet() {
        for sheet in [SHEET, (640, 400), (512, 384), (427, 240), (380, 214)] {
            let (mut g, mut s) = (Guide::default(), Sheet::default());
            g.show();
            let began = std::time::Instant::now();
            let mut drawn = 0;
            loop {
                g.step(&MenuInput::default(), 0, sheet, &plain, DT);
                for now in [TURNS / 2.0, TURNS * 2.0] {
                    g.turned = now;
                    s.paper(sheet);
                    draw(&mut s, &g, &Devices::default(), now);
                    drawn += 1;
                }
                // Everything that can be chosen can be pointed at, too.
                assert!((0..g.live().len()).all(|i| s.spots.iter().any(|(_, n)| *n == i)));
                if g.step(&walk(1, 0), 0, sheet, &plain, DT).is_none() {
                    break;
                }
            }
            println!("{sheet:?}: {:.2} ms a picture", began.elapsed().as_secs_f32() * 1000.0 / drawn as f32);
        }
    }

    #[test]
    fn whatever_is_followed_can_be_gone_back_from_and_the_way_out_is_short() {
        let mut g = guide();
        let accept = MenuInput { accept: true, ..MenuInput::default() };
        let back = MenuInput { back: true, ..MenuInput::default() };
        press(&mut g, accept);
        let contents = g.at;
        press(&mut g, walk(0, 1));
        let chosen = g.chosen;
        press(&mut g, accept);
        assert!(g.at > contents);
        press(&mut g, back);
        assert_eq!((g.at, g.chosen), (contents, chosen));
        // From anywhere: the contents, and out.
        for _ in 0..40 {
            press(&mut g, walk(1, 0));
        }
        press(&mut g, back);
        assert!(g.open && g.at == contents);
        press(&mut g, back);
        assert!(!g.open);
        // And it is where it was when it is opened again.
        g.show();
        assert!(g.open && g.at == contents);
    }

    #[test]
    fn down_goes_through_everything_and_on_to_the_next_page() {
        let mut g = guide();
        let mut turns = 0;
        for _ in 0..200 {
            if press(&mut g, walk(0, 1)) == Some(Snd::Page) {
                turns += 1;
            }
        }
        assert!(turns > 5 && g.at > 10);
    }

    #[test]
    fn the_mouse_can_do_all_of_it() {
        let mut g = guide();
        let click = |i| MenuInput { point: Some(i), click: true, ..MenuInput::default() };
        press(&mut g, click(EDGE_ON));
        assert_eq!(g.at, 1);
        press(&mut g, click(3));
        assert!(g.at > 1);
        press(&mut g, click(EDGE_BACK));
        g.step(&MenuInput::default(), -1, SHEET, &plain, DT);
        g.step(&MenuInput::default(), 1, SHEET, &plain, DT);
        assert!(g.at > 1);
    }

    #[test]
    fn the_buttons_of_chapters_go_from_one_to_the_next() {
        let mut g = guide();
        let mut firsts = Vec::new();
        while press(&mut g, MenuInput { tab: 1, ..MenuInput::default() }).is_some() {
            firsts.push(g.at);
        }
        let chapters = g.issue.as_ref().expect("it is laid out").chapters.len();
        assert!(firsts.len() + 1 >= chapters, "{} of {chapters}", firsts.len());
        while press(&mut g, MenuInput { tab: -1, ..MenuInput::default() }).is_some() {}
        assert_eq!(g.at, 0);
    }

    #[test]
    fn another_window_keeps_the_place() {
        let mut g = guide();
        g.go_to("suits");
        let chapter = |g: &Guide| g.issue.as_ref().map(|i| i.pages[g.at.max(1)].chapter);
        let was = chapter(&g);
        g.step(&MenuInput::default(), 0, (427, 240), &plain, DT);
        assert_eq!(chapter(&g), was);
    }

    #[test]
    fn everyone_in_it_goes_through_all_they_do() {
        for kind in Kind::all() {
            let moves = blows(kind, 0);
            let mut landed = vec![0; moves.len()];
            let mut before = None;
            for i in 0..6000 {
                let turn = turn_of(&moves, i as f32 * DT);
                let now = turn.as_ref().and_then(|t| t.blow.map(|b| (t.mv, b.0)));
                if let Some((mv, _)) = before && now != before {
                    landed[mv] += 1;
                }
                before = now;
                assert!(posing(Shows::Foe(kind, 0), i as f32 * DT).is_some());
            }
            assert!(moves.iter().zip(&landed).all(|(m, n)| *n >= m.len()), "{kind:?}: {landed:?}");
        }
    }
}
