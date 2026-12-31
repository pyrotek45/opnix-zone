//! How a page of the guide is laid out: things with some height each, poured onto as many pages
//! as they take. Nothing here knows what the guide is about, or draws anything.

use crate::{
    data::{foes::{Kind, Omen}, lords::Feat, skills::Branch, suits::Suit, arms::Weapon},
    sim::menu::Icon,
};
use oz_engine::canvas::{LEAD, width, wrap};
use std::collections::HashMap;

/// What words are printed in. Which colour that is depends on the paper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Plain,
    Dim,
    Blood,
    Moss,
    Rust,
}

/// Somebody, or something, that stands beside a page and moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shows {
    /// One of them, going through its blows as they are in this part of its fight.
    Foe(Kind, usize),
    /// A guardian as it is first seen.
    Entrance(Kind),
    Feat(Kind, Feat),
    /// All of a suit, and how well it is made.
    Suit(Suit, usize),
    /// Somebody plain with this in hand.
    Arm(Weapon),
    /// One of a calling as they set out.
    Calling(usize),
    /// Somebody dressed as one of the builds says.
    Build(usize),
}

/// What stands where a page has a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Plate {
    /// Whatever the chosen thing shows; this, if it shows nothing.
    Figure(Shows),
    Tree(Branch),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sign {
    Icon(Icon),
    /// The floor from above, while a guardian does this.
    Feat(Feat),
    /// A mark, closing, as it does over a head.
    Mark(Omen),
}

/// Each blow of a move: its mark, and the seconds one waits for it.
pub type Blows = Vec<(Omen, f32)>;

#[derive(Clone, Debug, PartialEq)]
pub enum Strip {
    Gap(i32),
    Line { x: i32, size: i32, ink: Ink, text: String },
    /// At both ends of one line.
    Ends { x: i32, left: String, right: String, ink: Ink, right_ink: Ink },
    Rule,
    /// Moves of a foe, by their place among all it has.
    Score { x: i32, moves: Vec<(usize, Blows)>, second: f32 },
    /// Where something is: the page it is on stands at the end of the line.
    Leads { x: i32, text: String, to: String, ink: Ink },
}

/// Pixels a line of words of this size takes.
pub const fn lead(size: i32) -> i32 {
    match size { 1 => LEAD, 2 => 18, 3 => 26, n => n * 9 }
}

/// Room for half a mark at the end of a move.
pub const MARK_ROOM: f32 = MARK_APART / 2.0;
const SCORE_HIGH: i32 = 27;
const RULE_HIGH: i32 = 7;

impl Strip {
    pub fn tall(&self) -> i32 {
        match self {
            Strip::Gap(n) => *n,
            Strip::Line { size, .. } => lead(*size),
            Strip::Ends { .. } | Strip::Leads { .. } => LEAD,
            Strip::Rule => RULE_HIGH,
            Strip::Score { .. } => SCORE_HIGH,
        }
    }
}

/// One thing on a page, which is kept together if a page has room for it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub wide: i32,
    x: i32,
    pub sign: Option<Sign>,
    pub strips: Vec<Strip>,
    /// What it is found by.
    pub id: Option<String>,
    /// Its name in the index, if it is to be there.
    pub listed: Option<String>,
    /// Where it leads, and what it shows.
    pub to: Option<String>,
    pub shows: Option<Shows>,
    /// It can be chosen though it does neither: it is lit up elsewhere on the page.
    pub live: bool,
}

/// Room for a picture and the air beside it.
const SIGN_WIDE: i32 = 32;
pub const SIGN_HIGH: i32 = 26;
/// Pixels of a score for a second, the least from one mark to the next, and from one move to the
/// next.
const SECOND: f32 = 34.0;
const MARK_APART: f32 = 17.0;
pub const MOVE_APART: f32 = 15.0;

impl Item {
    pub fn tall(&self) -> i32 {
        let all = self.strips.iter().map(Strip::tall).sum();
        if self.sign.is_some() { SIGN_HIGH.max(all) } else { all }
    }
    /// Whether it can be chosen.
    pub fn is_live(&self) -> bool {
        self.live || self.to.is_some() || self.shows.is_some()
    }

    pub fn sign(mut self, sign: Sign) -> Self {
        (self.sign, self.x) = (Some(sign), SIGN_WIDE);
        self
    }
    pub fn found(mut self, id: String, listed: &str) -> Self {
        (self.id, self.listed) = (Some(id), (!listed.is_empty()).then(|| listed.into()));
        self
    }
    pub fn leads(mut self, to: String) -> Self {
        self.to = Some(to);
        self
    }
    pub fn shows(mut self, shows: Shows) -> Self {
        self.shows = Some(shows);
        self
    }
    pub fn gap(mut self, n: i32) -> Self {
        self.strips.push(Strip::Gap(n));
        self
    }
    pub fn rule(mut self) -> Self {
        self.strips.push(Strip::Rule);
        self
    }

    /// Words, on as many lines as they take.
    pub fn say(mut self, text: &str, size: i32, ink: Ink) -> Self {
        for text in wrap(&said(text), (self.wide - self.x) / size) {
            self.strips.push(Strip::Line { x: self.x, size, ink, text });
        }
        self
    }
    pub fn plain(self, text: &str) -> Self {
        self.say(text, 1, Ink::Plain)
    }
    pub fn dim(self, text: &str) -> Self {
        self.say(text, 1, Ink::Dim)
    }
    /// The name of it.
    pub fn name(self, text: &str) -> Self {
        self.say(text, 1, Ink::Blood)
    }
    /// The same, as large as there is room for on one line.
    pub fn large(self, text: &str, size: i32) -> Self {
        let fits = (1..=size).rev().find(|n| width(&said(text)) * n <= self.wide - self.x).unwrap_or(1);
        self.say(text, fits, Ink::Blood)
    }
    /// At both ends of a line; under one another, where they do not go together.
    pub fn ends(mut self, left: &str, right: &str, ink: Ink, right_ink: Ink) -> Self {
        const APART: i32 = 8;
        let (left, right) = (said(left), said(right));
        if width(&left) + width(&right) + APART <= self.wide - self.x {
            self.strips.push(Strip::Ends { x: self.x, left, right, ink, right_ink });
            return self;
        }
        self.say(&left, 1, ink).say(&right, 1, right_ink)
    }
    pub fn lead(mut self, text: &str, to: &str, ink: Ink) -> Self {
        // Room for the number, and a few dots before it.
        const NUMBER: i32 = 30;
        let mut lines = wrap(&said(text), self.wide - self.x - NUMBER);
        let last = lines.pop().unwrap_or_default();
        self.strips.extend(lines.into_iter().map(|text| Strip::Line { x: self.x, size: 1, ink, text }));
        self.strips.push(Strip::Leads { x: self.x, text: last, to: to.into(), ink });
        self
    }
    /// The score of everything it does, on as many lines as that takes.
    pub fn score(mut self, moves: Vec<Blows>) -> Self {
        let room = (self.wide - self.x) as f32;
        let mut second = SECOND;
        while moves.iter().any(|m| score_wide(m, second) > room) && second > 6.0 {
            second *= 0.85;
        }
        let mut row = Vec::new();
        let mut used = 0.0;
        for (i, m) in moves.into_iter().enumerate() {
            let wide = score_wide(&m, second);
            if used + wide > room && !row.is_empty() {
                self.strips.push(Strip::Score { x: self.x, moves: std::mem::take(&mut row), second });
                used = 0.0;
            }
            used += wide + MOVE_APART;
            row.push((i, m));
        }
        if !row.is_empty() {
            self.strips.push(Strip::Score { x: self.x, moves: row, second });
        }
        self
    }
}

/// How far into a score a mark stands from the one before it.
pub fn apart(after: f32, second: f32) -> f32 {
    (after * second).max(MARK_APART)
}
fn score_wide(m: &Blows, second: f32) -> f32 {
    m.iter().map(|(_, after)| apart(*after, second)).sum::<f32>() + MARK_ROOM
}

/// As the game's own letters can say it.
pub fn said(text: &str) -> String {
    text.to_uppercase().replace('°', " DEGREES").replace(['’', '‘'], "'").replace('×', "X")
}

/// Where an item stands on a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Put {
    pub x: i32,
    pub y: i32,
    pub item: Item,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Face {
    #[default]
    Words,
    Cover,
    /// Nobody had anything for this page: which of the notices is on it.
    Notice(usize),
    /// Before the sealed pages.
    Stop,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub chapter: usize,
    pub night: bool,
    pub face: Face,
    pub plate: Option<Plate>,
    pub put: Vec<Put>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chapter {
    pub name: String,
    pub first: usize,
    pub sealed: bool,
}

/// The size of a page, edge to edge, and whether two lie side by side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Size {
    pub two: bool,
    pub wide: i32,
    pub tall: i32,
}

/// Air at the edges of a page: at the sides, over the words, and under them.
pub const MARGIN: i32 = 15;
pub const TOP: i32 = 14;
pub const FOOT: i32 = 22;
/// Pixels round the magazine on the sheet, and under it for the buttons.
pub const ROUND: i32 = 8;
pub const BUTTONS: i32 = 16;
/// The widest a page is, alone or beside another, and the least two may be.
const WIDEST: i32 = 316;
const WIDEST_ALONE: i32 = 470;
const LEAST_OF_TWO: i32 = 262;
/// What of a page that lies alone its picture has, in hundredths.
const PLATE_SHARE: i32 = 36;

impl Size {
    pub fn of(w: i32, h: i32) -> Self {
        let half = (w - 2 * ROUND) / 2;
        let two = half >= LEAST_OF_TWO;
        Self { two, wide: if two { half.min(WIDEST) } else { (w - 2 * ROUND).min(WIDEST_ALONE) }, tall: h - 2 * ROUND - BUTTONS + 4 }
    }
    /// Where the words of a page begin, and how wide they run.
    pub fn column(&self, plate: bool) -> (i32, i32) {
        let left = if plate && !self.two { self.wide * PLATE_SHARE / 100 + 2 } else { MARGIN };
        (left, self.wide - left - MARGIN)
    }
    pub fn room(&self) -> i32 {
        self.tall - TOP - FOOT
    }
}

/// Puts one thing after another on pages.
pub struct Press {
    pub size: Size,
    pub pages: Vec<Page>,
    pub chapters: Vec<Chapter>,
    /// Where each thing with a name is: its page, and its place on it.
    pub found: HashMap<String, (usize, usize)>,
    /// What the index has.
    pub listed: Vec<(String, String)>,
    y: i32,
    /// Where the columns begin.
    top: i32,
    column: usize,
    columns: usize,
    plate: Option<Plate>,
    night: bool,
    notices: usize,
    open: bool,
}

/// Air between two columns, and between one thing and the next.
const BETWEEN: i32 = 12;
pub const AFTER: i32 = 7;

impl Press {
    pub fn new(size: Size) -> Self {
        Self { size, pages: Vec::new(), chapters: Vec::new(), found: HashMap::new(), listed: Vec::new(), y: 0, top: 0, column: 0, columns: 1, plate: None, night: false, notices: 0, open: false }
    }

    /// Begins a chapter. The next thing stands on a page of its own.
    pub fn chapter(&mut self, name: &str, night: bool) {
        self.chapters.push(Chapter { name: said(name), first: usize::MAX, sealed: false });
        self.night = night;
        self.section(None, 1);
    }
    /// From here on nothing is for those who have not been there.
    pub fn seal(&mut self) {
        if let Some(c) = self.chapters.last_mut() {
            c.sealed = true;
        }
    }
    /// A new page, with this beside it, in so many columns.
    pub fn section(&mut self, plate: Option<Plate>, columns: usize) {
        (self.plate, self.columns, self.top, self.open) = (plate, columns, 0, false);
    }
    pub fn at_night(&mut self, night: bool) {
        self.night = night;
    }
    /// The same page, but in so many columns from here on, under what stands there.
    pub fn columns(&mut self, columns: usize) {
        (self.columns, self.column, self.top) = (columns, 0, if self.open { self.y } else { 0 });
    }

    pub fn item(&self) -> Item {
        let (_, wide) = self.size.column(self.plate.is_some());
        let n = self.columns as i32;
        Item { wide: (wide - (n - 1) * BETWEEN) / n, ..Item::default() }
    }

    /// A page that is not made of words.
    pub fn face(&mut self, face: Face) {
        self.add(Page { face, ..self.blank() });
        self.open = false;
    }

    fn blank(&self) -> Page {
        Page { chapter: self.chapters.len().saturating_sub(1), night: self.night, ..Page::default() }
    }

    fn add(&mut self, page: Page) {
        let at = self.pages.len();
        if let Some(c) = self.chapters.last_mut() {
            c.first = c.first.min(at);
        }
        self.pages.push(page);
    }

    fn turn(&mut self) {
        let page = self.blank();
        match self.plate {
            Some(plate) if self.size.two => {
                // A picture lies on the left, with its words across from it. The cover is alone.
                if self.pages.len().is_multiple_of(2) {
                    self.add(Page { face: Face::Notice(self.notices), night: false, ..page.clone() });
                    self.notices += 1;
                }
                self.add(Page { plate: Some(plate), ..page.clone() });
                self.add(page);
            }
            plate => self.add(Page { plate, ..page }),
        }
        (self.y, self.top, self.column, self.open) = (0, 0, 0, true);
    }

    /// The same, with no air after it.
    pub fn close(&mut self, item: Item) {
        self.put(item);
        self.y -= AFTER;
    }

    pub fn put(&mut self, item: Item) {
        if !self.open {
            self.turn();
        }
        let (room, tall) = (self.size.room(), item.tall());
        if self.y + tall > room && self.y > self.top {
            self.further();
        }
        if tall <= room {
            return self.set(item);
        }
        // More than a page of it: as much as goes on each.
        let mut rest = std::mem::take(&mut { item.strips.clone() });
        let mut part = Item { strips: Vec::new(), ..item };
        while !rest.is_empty() {
            let mut used = 0;
            let n = rest.iter().take_while(|s| { used += s.tall(); used <= room }).count().max(1);
            part.strips = rest.drain(..n).collect();
            self.set(part.clone());
            (part.sign, part.id, part.listed) = (None, None, None);
            if !rest.is_empty() {
                self.further();
            }
        }
    }

    /// To the next column, or the next page.
    fn further(&mut self) {
        if self.column + 1 < self.columns {
            self.column += 1;
            self.y = self.top;
        } else {
            self.turn();
        }
    }

    fn set(&mut self, item: Item) {
        let at = self.pages.len() - 1;
        let (left, _) = self.size.column(self.plate.is_some());
        let x = left + self.column as i32 * (item.wide + BETWEEN);
        let tall = item.tall();
        let place = self.pages[at].put.len();
        if let Some(id) = &item.id {
            self.found.entry(id.clone()).or_insert((at, place));
        }
        if let (Some(id), Some(name), false) = (&item.id, &item.listed, self.chapters.last().is_some_and(|c| c.sealed)) {
            self.listed.push((said(name), id.clone()));
        }
        // Chapters are found by the first page they have.
        self.pages[at].put.push(Put { x, y: TOP + self.y, item });
        self.y += tall + AFTER;
    }

    /// Gives every chapter that has been begun the page it was begun on.
    pub fn finish(&mut self) {
        self.chapters.retain(|c| c.first != usize::MAX);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press() -> Press {
        let mut p = Press::new(Size::of(640, 360));
        p.chapter("ONE", false);
        p
    }

    #[test]
    fn what_does_not_fit_goes_on_the_next_page() {
        let mut p = press();
        for i in 0..40 {
            let item = p.item().name("A THING").plain("AND WHAT IS SAID OF IT").found(format!("n{i}"), "A THING");
            p.put(item);
        }
        assert!(p.pages.len() > 1);
        for page in &p.pages {
            for put in &page.put {
                assert!(put.y + put.item.tall() <= p.size.tall - FOOT);
            }
        }
        assert_eq!(p.found["n0"], (0, 0));
        assert_eq!(p.found["n39"].0, p.pages.len() - 1);
    }

    #[test]
    fn more_than_a_page_of_one_thing_is_cut() {
        let mut p = press();
        let item = p.item().plain(&"WORD ".repeat(3000));
        p.put(item);
        assert!(p.pages.len() > 2 && p.pages.iter().all(|g| g.put.iter().all(|i| i.y + i.item.tall() <= p.size.tall - FOOT)));
    }

    #[test]
    fn a_picture_lies_on_the_left_with_its_words_beside_it() {
        let mut p = press();
        p.face(Face::Cover);
        p.section(Some(Plate::Tree(Branch::Steel)), 1);
        let item = p.item().plain("WORDS");
        p.put(item);
        let plate = p.pages.iter().position(|g| g.plate.is_some()).expect("there is one");
        assert!(plate % 2 == 1 && p.pages[plate].put.is_empty() && p.pages[plate + 1].put.len() == 1);
        // On a small window they share a page.
        let mut p = Press::new(Size::of(427, 240));
        p.chapter("ONE", false);
        p.section(Some(Plate::Tree(Branch::Steel)), 1);
        let item = p.item().plain("WORDS");
        p.put(item);
        assert!(!p.size.two && p.pages.len() == 1 && p.pages[0].plate.is_some() && p.pages[0].put[0].x > p.size.wide / 3);
    }

    #[test]
    fn a_long_score_goes_on_the_next_line() {
        let item = Item { wide: 200, ..Item::default() }.score(vec![vec![(Omen::Ring, 0.9); 3]; 4]);
        assert!(item.strips.len() > 1);
        let moves: usize = item.strips.iter().map(|s| if let Strip::Score { moves, .. } = s { moves.len() } else { 0 }).sum();
        assert_eq!(moves, 4);
    }
}
