//! Pages one can walk through with anything: a mouse, keys or a pad. A page is written down anew every
//! frame, top to bottom, and each thing on it says at once what was done to it. Which one is next to
//! which follows from where they are, so nothing has to say so.

use oz_engine::canvas::{self, AMBER, Canvas, DIM, Ink, LEAD, LINE, PALE, SHADE, fade};

/// What the hands said to the page this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Said {
    pub step: Option<(i32, i32)>,
    pub scroll: i32,
    pub accept: bool,
    pub back: bool,
    /// It was the right button of the mouse that said so: on a thing it means something else.
    pub right: bool,
    /// The second and the third thing one can do with something.
    pub alt: bool,
    pub more: bool,
    /// It is to be thrown down.
    pub drop: bool,
    pub tab: i32,
    /// Where the pointer is, in pixels of the sheet, whether it moved, and whether it was pressed.
    pub at: Option<(i32, i32)>,
    pub moved: bool,
    pub click: bool,
    /// The right stick, or the wheel, or a drag: turns what is looked at.
    pub turn: (f32, f32),
    pub zoom: f32,
    /// It is the pointer that turns it.
    pub drags: bool,
    /// Where the button went down of a pointer that pulls something along, and that it was let go now.
    pub pulls: Option<(i32, i32)>,
    pub lets_go: bool,
    /// Straight to one of the names along the top.
    pub go: Option<usize>,
}

/// What was done to one thing on the page.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Did {
    /// It is the one that would answer.
    pub on: bool,
    pub accept: bool,
    pub alt: bool,
    pub more: bool,
    pub drop: bool,
    pub side: i32,
}

#[derive(Clone, Copy, Debug)]
struct Spot {
    id: u32,
    at: [i32; 4],
    /// Left and right change it instead of leaving it.
    side: bool,
    seen: bool,
}

/// Something a page wants heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heard { Move, Accept, Back, Deny }

#[derive(Default)]
pub struct Ui {
    pub c: Canvas,
    pub said: Said,
    /// The one that would answer.
    pub at: u32,
    /// Nothing on the page answers until this is taken back: something lies over it.
    pub still: bool,
    spots: Vec<Spot>,
    was: Vec<Spot>,
    side: i32,
    accept: bool,
    offs: Vec<(u32, i32)>,
    pub heard: Vec<Heard>,
    page: u64,
    /// What is remembered for pages one comes back to.
    left: Vec<(u64, u32)>,
    /// Seconds since another entry was chosen, since something was accepted, and since the page came.
    since: [f32; 3],
}

/// Seconds a page takes to come in, and pixels it comes from below.
const COMES_IN: f32 = 0.11;
const FROM_BELOW: f32 = 7.0;

pub fn inside(r: &[i32; 4], (x, y): (i32, i32)) -> bool {
    x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3]
}

/// A name in so many letters: what comes before the thing itself goes first, whole words of it.
pub fn short(name: &str, most: usize) -> String {
    let mut left = name;
    while left.chars().count() > most && let Some((_, rest)) = left.split_once(' ') { left = rest }
    cut(left, most)
}
/// The beginning of something, and a sign that there is more.
pub fn cut(words: &str, most: usize) -> String {
    if words.chars().count() <= most { return words.into() }
    let kept: String = words.chars().take(most.saturating_sub(2)).collect();
    format!("{}..", kept.trim_end())
}

impl Ui {
    /// Time goes on for what moves on a page. Call it once a frame, before `begin`.
    pub fn tick(&mut self, dt: f32) {
        self.since.iter_mut().for_each(|s| *s += dt);
        if self.heard.contains(&Heard::Move) { self.since[0] = 0.0 }
        if self.heard.contains(&Heard::Accept) { self.since[1] = 0.0 }
    }
    /// A page that has just come fades in, from a little below. Call it when all is drawn.
    pub fn comes_in(&mut self) {
        let k = self.since[2] / COMES_IN;
        if k >= 1.0 { return }
        let line = self.c.w as usize * 4;
        let down = ((1.0 - k).powi(2) * FROM_BELOW) as usize * line;
        let end = self.c.data.len();
        if down < end { self.c.data.copy_within(..end - down, down) }
        for a in self.c.data.iter_mut().skip(3).step_by(4) { *a = (f32::from(*a) * (0.35 + 0.65 * k)) as u8 }
    }

    /// A new frame. `page` tells one page from another: a new one begins at its first entry.
    pub fn begin(&mut self, w: i32, h: i32, said: Said, page: u64) {
        self.c.fit(w, h);
        self.said = said;
        self.heard.clear();
        self.still = false;
        (self.side, self.accept) = (0, said.accept);
        std::mem::swap(&mut self.was, &mut self.spots);
        self.spots.clear();
        if page != self.page {
            self.left.retain(|l| l.0 != self.page);
            self.left.push((self.page, self.at));
            if self.left.len() > 24 { self.left.remove(0); }
            self.at = self.left.iter().find(|l| l.0 == page).map_or(0, |l| l.1);
            (self.page, self.said, self.accept) = (page, Said { at: said.at, ..Said::default() }, false);
            self.was.clear();
            self.since[2] = 0.0;
            return;
        }
        if let Some(p) = said.at && (said.moved || said.click)
            && let Some(s) = self.was.iter().rev().find(|s| s.seen && inside(&s.at, p)) {
                if s.id != self.at { self.at = s.id; self.heard.push(Heard::Move) }
                self.accept |= said.click;
            }
        let step = said.step.or((said.scroll != 0).then_some((0, -said.scroll)));
        let Some(now) = self.was.iter().find(|s| s.id == self.at).copied() else { return };
        if let Some((x, y)) = step {
            if x != 0 && now.side { self.side = x; self.heard.push(Heard::Move); return }
            if let Some(n) = self.next(&now, x, y) { self.at = n; self.heard.push(Heard::Move) }
        }
    }

    /// The nearest that way, those straight ahead first; past the end it is the farthest the other way.
    fn next(&self, now: &Spot, x: i32, y: i32) -> Option<u32> {
        let mid = |s: &Spot| (s.at[0] + s.at[2] / 2, s.at[1] + s.at[3] / 2);
        let (ax, ay) = mid(now);
        let along = |s: &Spot| { let (bx, by) = mid(s); if x != 0 { ((bx - ax) * x, (by - ay).abs(), s.at[1] < now.at[1] + now.at[3] && s.at[1] + s.at[3] > now.at[1]) } else { ((by - ay) * y, (bx - ax).abs(), s.at[0] < now.at[0] + now.at[2] && s.at[0] + s.at[2] > now.at[0]) } };
        let ahead = self.was.iter().filter(|s| s.id != now.id).map(|s| (s, along(s))).filter(|(_, a)| a.0 > 2 && (x == 0 || a.2 || a.1 < 40)).min_by_key(|(_, a)| a.0 + a.1 / if a.2 { 8 } else { 1 } + if a.2 { 0 } else { 60 }).map(|(s, _)| s.id);
        ahead.or_else(|| if y == 0 { None } else { self.was.iter().filter(|s| s.id != now.id).map(|s| (s, along(s))).filter(|(_, a)| a.0 < -2 && a.2).min_by_key(|(_, a)| a.0).map(|(s, _)| s.id) })
    }

    /// Where an entry of this frame is, for hands at play in a test.
    #[cfg(test)]
    pub fn middle_of(&self, id: u32) -> Option<(i32, i32)> {
        self.spots.iter().find(|s| s.id == id && s.seen).map(|s| (s.at[0] + s.at[2] / 2, s.at[1] + s.at[3] / 2))
    }

    /// Something that can be chosen. Drawing it is up to whoever asks.
    pub fn spot(&mut self, id: u32, at: [i32; 4], side: bool, seen: bool) -> Did {
        if self.still { return Did::default() }
        // The first there is, if what was chosen is not there.
        if self.spots.is_empty() && !self.was.iter().any(|s| s.id == self.at) && (self.at == 0 || !self.was.is_empty()) { self.at = id }
        self.spots.push(Spot { id, at, side, seen });
        if id != self.at { return Did::default() }
        let accept = std::mem::take(&mut self.accept);
        let d = Did { on: true, accept, alt: std::mem::take(&mut self.said.alt), more: std::mem::take(&mut self.said.more), drop: std::mem::take(&mut self.said.drop), side: std::mem::take(&mut self.side) };
        if d.accept { self.heard.push(Heard::Accept) }
        d
    }
    /// The next frame begins at an entry that is not on the page yet.
    pub fn go_to(&mut self, id: u32) {
        self.at = id;
        self.spots.push(Spot { id, at: [0; 4], side: false, seen: false });
    }
    pub fn deny(&mut self) {
        self.heard.retain(|h| *h != Heard::Accept);
        self.heard.push(Heard::Deny);
    }
    /// Whether to go back a page.
    pub fn back(&mut self) -> bool {
        let b = std::mem::take(&mut self.said.back);
        if b { self.heard.push(Heard::Back) }
        b
    }

    /// The plate an entry is on.
    pub fn plate(&mut self, at: [i32; 4], on: bool) {
        let [x, y, w, h] = at;
        self.c.rect(x, y, w, h, [16, 16, 23, if on { 235 } else { 190 }]);
        if !on { return }
        // It runs out from the left, a gleam goes over it, and it lights up when it is pressed.
        let k = 1.0 - (1.0 - (self.since[0] / 0.10).min(1.0)).powi(3);
        let pressed = (1.0 - self.since[1] / 0.16).max(0.0);
        self.c.rect(x, y, (w as f32 * k) as i32, h, canvas::mix([74, 52, 30, 235], [236, 176, 92, 255], pressed * 0.7));
        let gleam = (self.since[0] / 0.35).min(1.0);
        if gleam < 1.0 { let at = (gleam * (w + h) as f32) as i32; for r in 0..h { let gx = at - r; if gx >= 0 && gx + 4 < w { self.c.rect(x + gx, y + r, 4, 1, fade([255, 226, 170, 255], 0.22 * (1.0 - gleam))) } } }
        self.c.rect(x, y, 2 + i32::from(k < 1.0) * 2, h, AMBER);
        self.c.frame(x, y, w, h, fade(AMBER, 0.55 + 0.45 * pressed));
    }
    /// An entry with words on it, and more at its right end.
    pub fn row(&mut self, id: u32, x: i32, y: i32, w: i32, ink: Ink, text: &str, right: &str) -> Did {
        let d = self.spot(id, [x, y, w, 15], false, true);
        self.plate([x, y, w, 15], d.on);
        self.c.text(x + 7, y + 4, 1, if d.on { PALE } else { ink }, text);
        self.c.right(x + w - 6, y + 4, 1, if d.on { AMBER } else { DIM }, right);
        d
    }
    /// A large entry of a main menu.
    pub fn large(&mut self, id: u32, x: i32, y: i32, w: i32, text: &str) -> Did {
        let d = self.spot(id, [x, y, w, 24], false, true);
        self.plate([x, y, w, 24], d.on);
        self.c.text(x + if d.on { 13 } else { 10 }, y + 5, 2, if d.on { PALE } else { DIM }, text);
        d
    }

    /// Entries that may be more than fit. Calls back for each that is on the screen, after asking what
    /// was done to it; `ids` begin at `first`.
    pub fn list(&mut self, first: u32, area: [i32; 4], row: i32, many: usize, each: impl FnMut(&mut Self, usize, [i32; 4], Did)) {
        self.lists(first, area, row, many, false, each);
    }
    /// The same for entries each of which has something left and right change.
    pub fn list_of_many(&mut self, first: u32, area: [i32; 4], row: i32, many: usize, each: impl FnMut(&mut Self, usize, [i32; 4], Did)) {
        self.lists(first, area, row, many, true, each);
    }
    fn lists(&mut self, first: u32, area: [i32; 4], row: i32, many: usize, side: bool, mut each: impl FnMut(&mut Self, usize, [i32; 4], Did)) {
        let [x, y, w, h] = area;
        let on = self.at.checked_sub(first).map(|n| n as i32).filter(|n| (*n as usize) < many);
        let n = self.offs.iter().position(|o| o.0 == first).unwrap_or_else(|| { self.offs.push((first, 0)); self.offs.len() - 1 });
        let most = (many as i32 * row - h).max(0);
        if let Some(on) = on { let o = &mut self.offs[n].1; *o = (*o).clamp((on * row + row - h).max(0), (on * row).max(0)) }
        self.offs[n].1 = self.offs[n].1.clamp(0, (most + row - 1) / row * row);
        let off = self.offs[n].1;
        for i in 0..many {
            let at = [x, y + i as i32 * row - off, w - if most > 0 { 5 } else { 0 }, row - 1];
            let seen = at[1] >= y && at[1] + row - 1 <= y + h;
            let d = self.spot(first + i as u32, at, side, seen);
            if seen { each(self, i, at, d) }
        }
        if most > 0 {
            self.c.rect(x + w - 3, y, 2, h, LINE);
            let tall = (h * h / (many as i32 * row)).max(8);
            self.c.rect(x + w - 3, y + (h - tall) * off / most.max(1), 2, tall, AMBER);
        }
    }

    /// Names along the top. Gives back which one is open now.
    pub fn tabs(&mut self, names: &[&str], now: usize, y: i32, hint: (&str, &str)) -> usize {
        let whole: i32 = names.iter().map(|n| canvas::width(n) + 18).sum();
        let mut x = (self.c.w - whole) / 2;
        self.c.right(x - 6, y + 4, 1, DIM, hint.0);
        let mut to = now;
        for (i, n) in names.iter().enumerate() {
            let w = canvas::width(n) + 18;
            let at = [x, y, w, 15];
            let over = self.said.at.is_some_and(|p| inside(&at, p));
            if i == now { self.c.rect(x, y, w, 15, [74, 52, 30, 235]); self.c.rect(x, y + 13, w, 2, AMBER) }
            self.c.text(x + 9, y + 4, 1, if i == now { PALE } else if over { AMBER } else { DIM }, n);
            if over && self.said.click && !self.still { to = i }
            x += w;
        }
        self.c.text(x + 6, y + 4, 1, DIM, hint.1);
        if self.said.tab != 0 && !self.still { to = (now as i32 + self.said.tab).rem_euclid(names.len() as i32) as usize }
        if to != now { self.heard.push(Heard::Move) }
        to
    }

    /// The line at the bottom that says what does what.
    pub fn hint(&mut self, text: &str) {
        let (w, h) = (self.c.w, self.c.h);
        self.c.rect(0, h - 15, w, 15, SHADE);
        self.c.centred(w / 2, h - 11, 1, DIM, text);
    }
    /// A panel with a name.
    pub fn panel(&mut self, at: [i32; 4], name: &str) {
        self.c.plate(at[0], at[1], at[2], at[3], [12, 12, 18, 215], LINE);
        if !name.is_empty() { self.c.text(at[0] + 7, at[1] + 6, 1, AMBER, name); self.c.rect(at[0] + 6, at[1] + 5 + LEAD, at[2] - 12, 1, LINE) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_is_too_long_keeps_what_it_is() {
        assert_eq!(short("BLISTERING KITCHEN KNIFE", 16), "KITCHEN KNIFE");
        assert_eq!(short("KNIFE", 16), "KNIFE");
        assert_eq!(short("REFRIGERATORDOOR", 8), "REFRIG..");
        assert_eq!(cut("SOMEBODY CALLED MARROW", 14), "SOMEBODY CAL..");
    }

    fn page(ui: &mut Ui, said: Said) -> Vec<(u32, Did)> {
        ui.begin(640, 360, said, 1);
        let mut all = Vec::new();
        for i in 0..4 { all.push((i + 1, ui.row(i + 1, 20, 40 + i as i32 * 16, 200, PALE, "A", ""))) }
        for i in 0..2 { all.push((i + 11, ui.row(i + 11, 300, 40 + i as i32 * 16, 200, PALE, "B", ""))) }
        all
    }

    #[test]
    fn everything_is_reached_with_a_stick_and_with_a_pointer() {
        let mut ui = Ui::default();
        page(&mut ui, Said::default());
        page(&mut ui, Said::default());
        assert_eq!(ui.at, 1);
        let go = |ui: &mut Ui, x, y| { page(ui, Said { step: Some((x, y)), ..Said::default() }); ui.at };
        assert_eq!(go(&mut ui, 0, 1), 2);
        assert_eq!(go(&mut ui, 1, 0), 12);
        assert_eq!(go(&mut ui, 0, -1), 11);
        assert_eq!(go(&mut ui, -1, 0), 1);
        assert_eq!(go(&mut ui, 0, -1), 4, "round from the top to the bottom");
        let did = page(&mut ui, Said { at: Some((310, 60)), click: true, ..Said::default() });
        assert_eq!(did.iter().filter(|d| d.1.accept).map(|d| d.0).collect::<Vec<_>>(), [12]);
        let did = page(&mut ui, Said { accept: true, ..Said::default() });
        assert!(did.iter().any(|d| d.0 == 12 && d.1.accept));
        // Pressed beside everything, nothing happens.
        let did = page(&mut ui, Said { at: Some((600, 300)), click: true, ..Said::default() });
        assert!(did.iter().all(|d| !d.1.accept));
    }

    #[test]
    fn a_long_list_follows_whoever_walks_it() {
        let mut ui = Ui::default();
        let mut seen = std::collections::HashSet::new();
        for n in 0..60 {
            ui.begin(640, 360, Said { step: (n > 1).then_some((0, 1)), ..Said::default() }, 1);
            ui.list(100, [10, 10, 200, 100], 16, 40, |_, i, at, d| { assert!(at[1] >= 10 && at[1] + at[3] <= 110); if d.on { seen.insert(i); } });
        }
        assert_eq!(seen.len(), 40);
    }
}
