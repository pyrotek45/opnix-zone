//! Every page there is, as a stack: what is on it, what is chosen, and what comes of
//! choosing it. A page is told as a [`View`], and the client only has to draw views.

use serde::{Deserialize, Serialize};
use super::{
    game::{DoorAsk, Fx, Game, STEP, Snd},
    save::{SLOTS, SPELLS_READY, Save},
};
use crate::data::{
    doors::{self, HELD_OPEN},
    arms::{Element, Weapon},
    boons::{self, BOONS},
    charms::CHARMS,
    events::{Cost, EVENTS},
    foes::Kind,
    help::{HELP, How},
    leaves,
    looks::{Knob, Looks, Part, Sort},
    gear::{self, Held, Slot, Thing, Trait, Use, What},
    magic::Spell,
    people::{CALLINGS, PEOPLES},
    perks::Perk,
    quests::{Goal, Quest},
    regions::{self, REGIONS},
    vows::{self, Prize},
    riddles::RIDDLES,
    skills::{self, Branch, PER_BRANCH, SKILLS},
    story::{self, Act, Ending, Who},
    suits::Suit,
};
use oz_core::rng::Rng;

#[derive(Clone, Copy, Debug, Default)]
pub struct MenuInput {
    pub step: Option<(i32, i32)>,
    pub accept: bool,
    pub back: bool,
    pub tab: i32,
    /// The third button: keep, ready, sell.
    pub alt: bool,
    /// The row the mouse is on, if it moved there.
    pub point: Option<usize>,
    pub click: bool,
    /// The fourth: put it down.
    pub drop: bool,
    /// The button that opened it, pressed again.
    pub close: bool,
    /// A line of the list at the side was clicked.
    pub section: Option<usize>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tab {
    /// Oneself, and everything that is on.
    #[default]
    You,
    Arms,
    Worn,
    Charms,
    Supplies,
    Spells,
    Skills,
    Gifts,
    Quests,
    Map,
    Foes,
    Stones,
    Deeds,
    Tidy,
}

/// One line of the list at the side of the book: what it is called, which page it opens, and for
/// the skills which branch.
type Section = (&'static str, Tab, usize);

/// The book has three parts, and each has a list at its side of what is in it.
pub const BOOK: [(&str, &[Section]); 3] = [
    ("GEAR", &[("ON YOU", Tab::You, 0), ("ARMS", Tab::Arms, 0), ("CLOTHES", Tab::Worn, 0), ("CHARMS", Tab::Charms, 0), ("SUPPLIES", Tab::Supplies, 0), ("TIDY UP", Tab::Tidy, 0)]),
    ("SKILLS", &[
        ("STEEL", Tab::Skills, 0), ("SHADOW", Tab::Skills, 1), ("LORE", Tab::Skills, 2), ("BELL", Tab::Skills, 3), ("KIN", Tab::Skills, 4), ("RED", Tab::Skills, 5), ("WICK", Tab::Skills, 6),
        ("SPELLS", Tab::Spells, 0), ("GIFTS", Tab::Gifts, 0),
    ]),
    ("JOURNAL", &[("MAP", Tab::Map, 0), ("QUESTS", Tab::Quests, 0), ("FOES", Tab::Foes, 0), ("WRITINGS", Tab::Stones, 0), ("DEEDS", Tab::Deeds, 0)]),
];

/// Where the book was last open: which part, and what of each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bookmark {
    pub part: usize,
    of: [Option<usize>; BOOK.len()],
}

/// Whether one is in the list at the side of a page, or in what it shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Focus {
    #[default]
    Aside,
    /// Something of it is pointed at with a mouse.
    Pointed,
    Inside,
}

impl Tab {
    pub const ALL: [Tab; 14] = [Tab::You, Tab::Arms, Tab::Worn, Tab::Charms, Tab::Supplies, Tab::Spells, Tab::Skills, Tab::Gifts, Tab::Quests, Tab::Map, Tab::Foes, Tab::Stones, Tab::Deeds, Tab::Tidy];
    pub fn name(self) -> &'static str {
        match self {
            Tab::You => "YOU",
            Tab::Arms => "ARMS",
            Tab::Worn => "WORN",
            Tab::Charms => "CHARMS",
            Tab::Supplies => "SUPPLIES",
            Tab::Spells => "SPELLS",
            Tab::Skills => "SKILLS",
            Tab::Gifts => "GIFTS",
            Tab::Quests => "QUESTS",
            Tab::Map => "MAP",
            Tab::Foes => "FOES",
            Tab::Stones => "WRITINGS",
            Tab::Deeds => "DEEDS",
            Tab::Tidy => "TIDY UP",
        }
    }
}

/// Gold is handed over in this much at a time.
const PURSE: u32 = 50;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Page {
    Say { name: String, lines: Vec<String>, n: usize, then: Box<Then> },
    Talk(Who),
    Shop { who: Who, selling: bool },
    Forge,
    /// The same thing with other traits.
    Recast,
    Rope,
    Book(Tab),
    Event { event: u8, prop: usize },
    Free(Who),
    /// What one looks like, and which side of it.
    Mirror(usize),
    MaeChoice,
    EndChoice,
    Sleep,
    Pause,
    /// Who is here, and how others come.
    Party,
    Help,
    /// Something short to say to the others.
    Words,
    Credits,
    /// Which hand is to have it.
    Hold(u32),
    /// What would go in one of the places on oneself ([`super::doll::PLACES`]).
    Fit(usize),
    /// Whole outfits, and what is done to all of what is worn at once.
    Rack,
    /// How one place is to look, whatever is on it.
    Face(Slot),
    /// What of one's own another is to have.
    Give(u8),
    /// The table between two who trade.
    Trade(u8),
    /// What a hand holds out: one of these three.
    Boon([u8; boons::HELD_OUT]),
    /// What a mouth asks, and its answers in the order they are shown.
    Riddle { riddle: u8, prop: usize, order: [u8; 4] },
    /// Whether everyone is here, and a vigil is to begin.
    SetOut,
    /// The doors at the foot of the stair of that floor ([`super::doors`]): which three.
    Doors { from: u16, three: [u8; HELD_OPEN] },
    /// How hard it is to be.
    Nights,
    /// What there is to win on one.
    Goals,
    /// How a vigil went: on which night, how deep, how many fell, how many seconds; how deep they
    /// had come before; and which goals they met.
    Tally { night: u8, level: u16, felled: u32, secs: u32, before: u16, won: Vec<u8> },
}

impl Page {
    /// Whether what is chosen on it is for the host to do: a guest asks, and may ask for these only.
    pub(super) fn is_the_hosts(&self) -> bool {
        matches!(self, Page::Rope | Page::Doors { .. } | Page::Event { .. } | Page::Riddle { .. } | Page::Free(_) | Page::Sleep)
    }
}

/// What a line of the trade does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Put {
    Agree,
    Gold,
    Theirs(usize),
    TheirGold,
    Mine(u32),
}

/// What comes when a speech is over.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Then {
    Nothing,
    Open(Page),
}

#[derive(Clone, Debug)]
pub struct Open {
    pub page: Page,
    pub at: usize,
    /// Seconds it has been up (speech is spelled out).
    pub t: f32,
    /// What the person last said.
    pub said: String,
    pub turn: usize,
    pub focus: Focus,
    /// What the row of the page of friends does that is chosen: rows come and go above it.
    pub on: Option<DoorAsk>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Sold {
    Thing(What, u8, Vec<Trait>, Option<u8>),
    Use(Use),
    Book(Spell),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Goods {
    pub sold: Sold,
    pub price: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Plain,
    Dim,
    Good,
    Bad,
    Gold,
    /// The colour of how rare a thing is, 0..4.
    Rare(u8),
    /// The colour of what a weapon does.
    Touch(Element),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Arm(Weapon),
    Worn(Slot),
    Charm(u8),
    Use(Use),
    Spell(Spell),
    Held(Held),
    Piece(Suit, Slot),
}

/// How a knob of the mirror is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dial {
    Much(u8),
    Ink(u32),
    Kind,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    /// What it does to what it hits, if that is plain to see.
    pub touch: Element,
    pub dial: Option<Dial>,
    pub text: String,
    pub right: String,
    /// How what stands on the right is meant, if not like the rest.
    pub aside: Tone,
    pub tone: Tone,
    pub icon: Option<Icon>,
    /// Worn, readied, learned.
    pub on: bool,
    pub fresh: bool,
    pub kept: bool,
    /// Better than what is on, or worse: 1, -1, or neither.
    pub better: i8,
    /// Cannot be chosen now.
    pub off: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub branch: Branch,
    pub at: (f32, f32),
    pub needs: Vec<usize>,
    pub rank: u8,
    pub ranks: u8,
    pub open: bool,
    pub barred: bool,
    /// One of the last two of its branch.
    pub last: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    /// Someone's words, with the rows under them.
    Speech,
    #[default]
    List,
    /// Knobs, and the one they are turned on.
    Mirror,
    Grid(usize),
    /// Cards side by side, each with all it does on it.
    Offer,
    /// One's own figure with every place about it.
    Doll,
    Tree,
    Map,
}

#[derive(Clone, Debug, Default)]
pub struct View {
    pub shape: Shape,
    /// One's own figure stands beside the rows.
    pub figure: bool,
    /// It is not one's own, but this friend's.
    pub whose: Option<u8>,
    pub title: String,
    pub text: String,
    pub tabs: Vec<&'static str>,
    pub tab: usize,
    /// The list at the side: what each line is called and what is said beside it; which of them is
    /// open; and whether one is in there, and not in the page.
    pub column: Vec<(String, String)>,
    pub section: usize,
    pub aside: bool,
    pub rows: Vec<Row>,
    pub at: usize,
    pub detail: Vec<(String, Tone)>,
    pub nodes: Vec<Node>,
    /// How much of what there is, and what else is to be said of whom it is about.
    pub gauges: Vec<super::doll::Gauge>,
    pub lines: Vec<(String, Tone)>,
    /// What the figure is to have on to be looked at.
    pub trying: Option<(super::doll::Place, u32)>,
    /// How a place is to be made to look, to be looked at.
    pub looking: Option<(Slot, super::wardrobe::Shown)>,
    /// What the buttons do: (A) (B) (X) are named for whatever is in the hand.
    pub hint: String,
}

impl View {
    /// Which tab is open, counted from one; nought if it has none.
    pub fn tabs_open(&self) -> usize {
        if self.tabs.is_empty() { 0 } else { self.tab + 1 }
    }
}

impl Game {
    /// Which page of the book is open.
    pub fn book(&self) -> Option<Tab> {
        match self.pages.last()?.page {
            Page::Book(tab) => Some(tab),
            _ => None,
        }
    }
}

fn row(text: impl Into<String>) -> Row {
    Row { text: text.into(), ..Row::default() }
}

pub fn icon_of(t: &Thing) -> Icon {
    match t.what {
        What::Arm(w) => Icon::Arm(w),
        What::Worn(s) => Icon::Worn(s),
        What::Charm(c) => Icon::Charm(c),
        What::Held(h) => Icon::Held(h),
        What::Piece(suit, slot) => Icon::Piece(suit, slot),
    }
}

/// Another's thing, looked at: its number is not one of ours.
fn theirs(t: &Thing) -> Thing {
    Thing { id: u32::MAX, fresh: false, kept: false, ..t.clone() }
}

pub(super) fn thing_row(save: &Save, t: &Thing) -> Row {
    let icon = icon_of(t);
    Row { text: t.name(), tone: Tone::Rare(t.rarity()), icon: Some(icon), on: save.is_on(t.id), fresh: t.fresh, kept: t.kept, better: better(save, t), touch: t.element(), ..Row::default() }
}

/// What this would be instead of.
fn instead(save: &Save, what: What) -> Option<&Thing> {
    match what {
        What::Arm(_) => save.arm(),
        What::Worn(Slot::Shield) | What::Held(_) => save.other(),
        What::Worn(slot) | What::Piece(_, slot) => save.worn[slot as usize].and_then(|id| save.thing(id)),
        What::Charm(_) => None,
    }
}

/// Whether a thing is better than what is on, as far as one glance can tell: weapons by their
/// harm a second, the rest, when they are of the same kind, by how well they are made.
pub(super) fn better(save: &Save, t: &Thing) -> i8 {
    let Some(on) = instead(save, t.what).filter(|on| on.id != t.id && !save.is_on(t.id)) else { return 0 };
    let (new, old) = match (t.what, on.what) {
        (What::Arm(_), What::Arm(_)) => (t.pace(), on.pace()),
        (a, b) if a == b || a.slot().is_some() => (4.0 + t.strength() + f32::from(t.rarity()) * 0.4, 4.0 + on.strength() + f32::from(on.rarity()) * 0.4),
        _ => return 0,
    };
    if new > old * 1.03 { 1 } else if new < old * 0.97 { -1 } else { 0 }
}

/// The nearest of them that way, and rather straight on than aside.
fn nearest(at: usize, all: impl Iterator<Item = (f32, f32)> + Clone, step: (i32, i32)) -> usize {
    let Some(from) = all.clone().nth(at) else { return at };
    let far = |to: (f32, f32)| {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let along = dx * step.0 as f32 - dy * step.1 as f32;
        let aside = (dx * step.1 as f32).abs() + (dy * step.0 as f32).abs();
        (along > 0.4).then_some(along + aside * 1.7)
    };
    all.enumerate().filter_map(|(i, to)| far(to).map(|d| (d, i))).min_by(|a, b| a.0.total_cmp(&b.0)).map_or(at, |(_, i)| i)
}

/// Moves about a branch of the skills: along a row of it, or to the nearest of the row above or
/// below. Where there is nothing that way, one stays.
fn climb(at: usize, all: &[Node], (x, y): (i32, i32)) -> usize {
    let Some(from) = all.get(at) else { return at };
    let own = || all.iter().enumerate().filter(|(_, n)| n.branch == from.branch);
    let aside = |n: &Node| (n.at.0 - from.at.0).abs();
    let on = |row: f32| own().filter(move |(_, n)| n.at.1 == row);
    let to = if x != 0 {
        on(from.at.1).filter(|(_, n)| (n.at.0 - from.at.0) * x as f32 > 0.0).min_by(|a, b| aside(a.1).total_cmp(&aside(b.1)))
    } else {
        // Up the page is up the tree.
        let rows = own().map(|(_, n)| n.at.1).filter(|r| (r - from.at.1) * -y as f32 > 0.0);
        rows.min_by(|a, b| (a - from.at.1).abs().total_cmp(&(b - from.at.1).abs())).and_then(|row| on(row).min_by(|a, b| aside(a.1).total_cmp(&aside(b.1))))
    };
    to.map_or(at, |(i, _)| i)
}

/// Which part of the book a page is in, and which line of its list.
fn section_of(tab: Tab, at: usize) -> (usize, usize) {
    let branch = if tab == Tab::Skills { at.min(SKILLS.len() - 1) / PER_BRANCH } else { 0 };
    BOOK.iter().enumerate().find_map(|(part, (_, all))| all.iter().position(|s| s.1 == tab && s.2 == branch).map(|i| (part, i))).unwrap_or_default()
}

/// Moves a choice about a list or a grid.
fn roam(at: usize, len: usize, columns: usize, (x, y): (i32, i32)) -> usize {
    if len == 0 {
        return 0;
    }
    let (at, len, columns) = (at.min(len - 1) as i32, len as i32, columns as i32);
    let next = if columns == 1 {
        (at + y).rem_euclid(len)
    } else if x != 0 {
        (at + x).rem_euclid(len)
    } else {
        let to = at + y * columns;
        if to < 0 {
            // Up from the top row comes round to the bottom.
            let last = (len - 1) / columns * columns + at;
            if last >= len { last - columns } else { last }
        } else if to >= len {
            if at / columns == (len - 1) / columns { at % columns } else { len - 1 }
        } else {
            to
        }
    };
    next.clamp(0, len - 1) as usize
}

impl Game {
    pub fn open(&mut self, page: Page) {
        let at = match &page {
            Page::Rope => (self.ropes().len() + usize::from(self.kept.is_some())).saturating_sub(1),
            Page::Book(Tab::Skills) => self.next_to_learn(self.save.calling().branch as usize),
            _ => 0,
        };
        let mut open = Open { page, at, t: 0.0, said: String::new(), turn: 0, focus: Focus::Aside, on: None };
        if let Page::Talk(who) = open.page {
            open.said = self.small_talk(who, 0);
        }
        self.pages.push(open);
    }

    pub fn say(&mut self, name: &str, lines: &[&str], then: Then) {
        self.say_text(name, lines.iter().map(|l| (*l).to_string()).collect(), then);
    }

    pub fn say_text(&mut self, name: &str, lines: Vec<String>, then: Then) {
        self.open(Page::Say { name: name.into(), lines, n: 0, then: Box::new(then) });
    }

    fn small_talk(&self, who: Who, turn: usize) -> String {
        let lines = story::chatter(who, self.save.act());
        lines[(turn + self.save.nights as usize) % lines.len().max(1)].to_string()
    }

    /// Fills the shelves: the same for as long as one does not sleep.
    pub fn restock(&mut self) {
        self.shelves.clear();
        let deep = self.save.deepest.max(1);
        let save = &self.save;
        let mut rng = Rng::new(save.seed ^ (u64::from(save.nights) * 977) ^ u64::from(save.stocked) << 40 ^ u64::from(deep) << 24);
        let dear = |price: u32| (price as f32 * (1.0 + 0.10 * f32::from(deep.min(27) - 1))) as u32;
        let uses = |all: &[Use]| all.iter().map(|u| Goods { sold: Sold::Use(*u), price: dear(u.facts().2) }).collect::<Vec<_>>();
        let mut gear = Vec::new();
        for _ in 0..9 {
            let (what, tier, traits, named) = save.roll(&mut rng, deep, 1);
            let thing = Thing { id: 0, what, tier, plus: 0, traits: traits.clone(), named, fresh: false, kept: false };
            let known = gear.iter().any(|g: &Goods| matches!(&g.sold, Sold::Thing(w, _, _, n) if *w == what && *n == named));
            if !known {
                gear.push(Goods { sold: Sold::Thing(what, tier, traits, named), price: thing.price() * if thing.rarity() == 4 { 2 } else { 1 } });
            }
        }
        let region = regions::of(deep) as u8 + 1;
        let mut books: Vec<Spell> = Spell::all().filter(|s| s.facts().from <= region && !save.spells.contains(s)).collect();
        let mut odd = Vec::new();
        while !books.is_empty() && odd.len() < 5 {
            let spell = books.swap_remove(rng.below(books.len()));
            odd.push(Goods { sold: Sold::Book(spell), price: 70 + 65 * u32::from(spell.facts().from) });
        }
        let mut charms: Vec<u8> = (0..CHARMS.len() as u8).filter(|c| CHARMS[usize::from(*c)].from.is_some_and(|r| r <= region) && !save.pack.iter().any(|t| t.what == What::Charm(*c))).collect();
        while !charms.is_empty() && odd.len() < 8 {
            let charm = charms.swap_remove(rng.below(charms.len()));
            odd.push(Goods { sold: Sold::Thing(What::Charm(charm), 0, Vec::new(), None), price: 90 + 60 * u32::from(CHARMS[usize::from(charm)].from.unwrap_or(1)) });
        }
        self.shelves = vec![
            (Who::Bram, gear), (Who::Ness, uses(&[Use::Bread, Use::Tonic, Use::Cordial])),
            // There is no town to go to from a vigil.
            (Who::Merrin, uses(if self.vigil.is_some() { &[Use::Oil, Use::Firepot, Use::Saltbag, Use::Whistle] } else { &[Use::Portal, Use::Bellcord, Use::Oil, Use::Firepot, Use::Saltbag, Use::Whistle] })), (Who::Odd, odd),
        ];
    }

    fn shelf(&self, who: Who) -> &[Goods] {
        self.shelves.iter().find(|(w, _)| *w == who).map_or(&[], |(_, g)| g)
    }

    /// Floors the rope goes to: the first of every region whose guardian before it is beaten.
    pub fn ropes(&self) -> Vec<u16> {
        let mut all: Vec<u16> = (0..=regions::BOTTOM).step_by(usize::from(regions::FLOORS)).filter(|f| *f == 0 || self.save.beaten.contains(f)).map(|f| f + 1).collect();
        // The places aside, once their stairs have been found.
        all.extend((0..regions::WAYS_ASIDE.len()).filter(|k| self.save.deeds.contains(&(100 + *k as u8))).map(regions::aside));
        // Past the bottom it goes down five at a time.
        all.extend((1..).map(|n| regions::BOTTOM + n * 5).take_while(|f| self.save.beaten.contains(f)).map(|f| f + 1));
        all
    }

    /// What someone can do for you, beside talk.
    fn services(who: Who) -> &'static [(&'static str, Service)] {
        match who {
            Who::Bram => &[("SEE WHAT HE HAS", Service::Buy), ("SELL", Service::Sell), ("PUT AN EDGE ON IT", Service::Forge), ("MAKE IT INTO SOMETHING ELSE", Service::Recast)],
            Who::Merrin => &[("SEE WHAT THERE IS", Service::Buy), ("GO DOWN THE ROPE", Service::Rope)],
            Who::Ness => &[("SEE WHAT'S BAKED", Service::Buy)],
            Who::Odd => &[("SEE WHAT'S UNDER THE BARREL", Service::Buy), ("SELL", Service::Sell)],
            Who::Olla => &[("ASK FOR A BED", Service::Sleep)],
            _ => &[],
        }
    }

    /// What anything costs that is priced by how deep they have been.
    fn dear(&self, first: u32, more: u32) -> u32 {
        first + more * u32::from(self.save.deepest.min(40))
    }

    /// What is paid for each time, and what is paid for once.
    fn paid(&self, who: Who) -> Vec<(String, TalkPick, u32)> {
        let mut out = Vec::new();
        if matches!(who, Who::Bram | Who::Odd) {
            let price = self.dear(40, 14) * (self.save.stocked + 1);
            out.push((format!("WHAT ELSE IS THERE?  {price} GOLD"), TalkPick::Restock(price), price));
        }
        if who == Who::Odd {
            // Never less than what comes out of it sells for.
            let price = self.dear(70, 30).max(gear::worth_of_luck(self.save.deepest));
            out.push((format!("PUT A HAND IN THE BARREL  {price} GOLD"), TalkPick::Barrel(price), price));
        }
        for (i, (whose, call, does, ..)) in super::save::FAVOURS.iter().enumerate().filter(|(_, f)| f.0 == who) {
            if let Some(price) = self.save.favour_price(i) {
                out.push((format!("{call}: {does}.  {price} GOLD"), TalkPick::Favour(i), price));
            }
            let _ = whose;
        }
        out
    }

    fn recastable(&self) -> Vec<u32> {
        self.forgeable().into_iter().filter(|id| self.save.thing(*id).is_some_and(|t| t.named.is_none())).collect()
    }

    fn recast_price(t: &Thing) -> u32 {
        60 + 45 * u32::from(t.tier)
    }

    /// The same make of the same thing, and everything else about it is new.
    fn recast(&mut self, id: u32) {
        let Some(t) = self.save.thing(id) else { return };
        let price = Self::recast_price(t);
        if price > self.save.gold {
            return;
        }
        let arms = matches!(t.what, What::Arm(_));
        let many = (t.traits.len().max(1) + usize::from(self.rng.chance(0.22))).min(3);
        let mut traits: Vec<gear::Trait> = Vec::new();
        while traits.len() < many {
            let new = gear::Trait(self.rng.below(gear::TRAITS.len()) as u8);
            let fits = if arms { new.facts().on_arms } else { new.facts().on_worn };
            if fits && !traits.contains(&new) {
                traits.push(new);
            }
        }
        if let Some(t) = self.save.pack.iter_mut().find(|t| t.id == id) {
            t.traits = traits;
        }
        self.save.gold -= price;
        self.sound(Snd::Perfect);
        self.tally();
        self.fx.push(Fx::Saved);
    }

    fn cards(&self, tab: Tab) -> Vec<u32> {
        let mut all: Vec<&Thing> = self.save.pack.iter().filter(|t| match t.what {
            What::Arm(_) | What::Held(_) | What::Worn(Slot::Shield) => tab == Tab::Arms,
            What::Worn(_) | What::Piece(..) => tab == Tab::Worn,
            What::Charm(_) => tab == Tab::Charms,
        }).collect();
        // What is on first, then by kind, then the best of each.
        all.sort_by_key(|t| (!self.save.is_on(t.id), match t.what { What::Worn(Slot::Shield) => 1, What::Held(_) => 2, What::Worn(s) | What::Piece(_, s) => s as u8, _ => 0 }, std::cmp::Reverse((t.strength() * 100.0) as i32), t.id));
        all.iter().map(|t| t.id).collect()
    }

    /// The lines of a trade: the agreement, what they put up, and what one has to put up.
    fn table(&self, to: u8) -> Vec<(Row, Put)> {
        let trade = self.trade_of(self.me).filter(|(_, t)| t.who == to);
        let name = self.name_of(to);
        let (agreed, they) = trade.map_or((false, false), |(m, t)| (m.agreed, t.agreed));
        let mut rows = vec![(Row { right: if they { format!("{name} AGREES") } else { String::new() }, tone: if they { Tone::Good } else { Tone::Gold }, on: agreed, off: !trade.is_some_and(|(_, t)| t.here), ..row(if agreed { "YOU AGREE" } else { "AGREE TO THIS" }) }, Put::Agree)];
        if let Some((_, t)) = trade {
            rows.extend(t.things.iter().enumerate().map(|(i, t)| (Row { right: format!("FROM {name}"), ..thing_row(&self.save, &theirs(t)) }, Put::Theirs(i))));
            if t.gold > 0 {
                rows.push((Row { right: format!("FROM {name}"), tone: Tone::Gold, ..row(format!("{} GOLD", t.gold)) }, Put::TheirGold));
            }
        }
        let (up, gold) = self.sitting.as_ref().map_or((&[][..], 0), |s| (&s.things[..], s.gold));
        rows.push((Row { right: if gold > 0 { "YOU GIVE".into() } else { String::new() }, on: gold > 0, ..row(format!("{gold} GOLD OF YOURS")) }, Put::Gold));
        for t in self.givable().iter().filter_map(|id| self.save.thing(*id)) {
            let on = up.contains(&t.id);
            rows.push((Row { right: if on { "YOU GIVE".into() } else { String::new() }, on, ..thing_row(&self.save, t) }, Put::Mine(t.id)));
        }
        rows
    }

    fn at_the_table(&mut self, to: u8, at: usize, alt: bool) {
        let Some((_, put)) = self.table(to).into_iter().nth(at) else { return };
        let have = self.save.gold;
        let trade = self.trade_of(self.me).map(|(m, t)| (m.agreed, t.turn, t.here));
        let Some(s) = &mut self.sitting else { return };
        match put {
            Put::Agree if !alt => {
                let Some((agreed, turn, true)) = trade else { return self.sound(Snd::Deny) };
                if self.is_quiet(Some(to)) {
                    return;
                }
                self.sound(Snd::Accept);
                self.sworn |= self.away && !agreed;
                return self.trade_says(super::trade::TradeSay::Agree(!agreed, turn));
            }
            Put::Gold => s.gold = if alt { s.gold.saturating_sub(PURSE) } else if s.gold + PURSE <= have { s.gold + PURSE } else { 0 },
            Put::Mine(id) if !alt => {
                if let Some(i) = s.things.iter().position(|t| *t == id) {
                    s.things.remove(i);
                } else if s.things.len() < super::trade::MOST {
                    s.things.push(id);
                } else {
                    return self.sound(Snd::Deny);
                }
            }
            _ => return,
        }
        self.sound(Snd::Move);
        self.put_up();
    }

    /// Whether that row of their talk is a quest, and not theirs to buy.
    pub(super) fn is_quest(&self, who: Who, at: usize) -> bool {
        matches!(self.talk_rows(who).get(at), Some((_, TalkPick::Quest(_))))
    }

    /// What can be handed on: what the forge has touched stays with whoever had it done.
    fn givable(&self) -> Vec<u32> {
        self.saleable().into_iter().rev().filter(|id| self.save.thing(*id).is_some_and(|t| t.plus == 0)).collect()
    }

    fn saleable(&self) -> Vec<u32> {
        let mut all: Vec<&Thing> = self.save.pack.iter().filter(|t| !t.kept && !self.save.is_on(t.id)).collect();
        all.sort_by_key(|t| (!self.save.is_junk(t.id), t.rarity() == 4, t.price()));
        all.iter().map(|t| t.id).collect()
    }

    fn forgeable(&self) -> Vec<u32> {
        let mut all: Vec<&Thing> = self.save.pack.iter().filter(|t| !matches!(t.what, What::Charm(_))).collect();
        all.sort_by_key(|t| (!self.save.is_on(t.id), t.id));
        all.iter().map(|t| t.id).collect()
    }

    fn forge_price(t: &Thing) -> Option<u32> {
        (t.plus < gear::MOST_PLUS).then(|| (28 + 24 * u32::from(t.tier)) * (u32::from(t.plus) + 1))
    }

    /// What one needs to know of a thing: what it does, and against what is on.
    pub(super) fn detail(&self, t: &Thing) -> Vec<(String, Tone)> {
        self.detail_against(t, instead(&self.save, t.what))
    }

    /// The same, against something in particular.
    pub(super) fn detail_against(&self, t: &Thing, worn: Option<&Thing>) -> Vec<(String, Tone)> {
        let mut out = vec![(t.name(), Tone::Rare(t.rarity()))];
        let does = match t.element() {
            Element::None => "",
            Element::Fire => "FIRE: WHAT IT HITS BURNS",
            Element::Frost => "FROST: WHAT IT HITS SLOWS DOWN",
            Element::Toll => "THE TOLL: WHAT IT HITS REELS SOONER",
            Element::Blood => "BLOOD: WHAT IT HITS GOES ON BLEEDING",
            Element::Light => "LIGHT: THE DARK HAS NO ANSWER TO IT",
        };
        if !does.is_empty() {
            out.push((does.into(), Tone::Touch(t.element())));
        }
        match t.what {
            What::Arm(w) => {
                let f = w.facts();
                out.push((format!("{:.0} HARM A BLOW, {:.0} BREATH", t.harm(), f.breath), Tone::Plain));
                out.push((format!("{} BLOWS TO A STRING, {:.1} S EACH", f.string.len(), f.wind + f.rest), Tone::Dim));
                out.push((if f.two_hands { "BOTH HANDS" } else { "ONE HAND: EITHER OF THEM" }.into(), Tone::Gold));
            }
            What::Worn(Slot::Shield) | What::Held(_) => {
                out.push(("FOR THE OTHER HAND".into(), Tone::Gold));
            }
            What::Worn(slot) | What::Piece(_, slot) => out.push((format!("{}, {}", slot.name(), t.what.weight().map_or("", |w| w.name())), Tone::Gold)),
            What::Charm(_) => {}
        }
        for (perk, amount) in t.perks() {
            out.push((perk.text(amount), if perk.is_rule() { Tone::Gold } else if amount < 0 { Tone::Bad } else { Tone::Good }));
        }
        if let What::Piece(suit, _) = t.what {
            out.extend(super::wardrobe::together_lines(suit, self.save.pieces_of(suit)));
        }
        if !t.about().is_empty() {
            out.push((t.about().into(), Tone::Dim));
        }
        if let Some(worn) = worn.filter(|w| w.id != t.id) {
            out.push((String::new(), Tone::Plain));
            out.push((format!("AGAINST {}", worn.name()), Tone::Dim));
            if let (What::Arm(_), What::Arm(_)) = (t.what, worn.what) {
                let (new, old) = (t.pace(), worn.pace());
                let change = ((new / old - 1.0) * 100.0).round();
                out.push((format!("{change:+.0}% HARM A SECOND"), if change < 0.0 { Tone::Bad } else { Tone::Good }));
            }
            let total = |t: &Thing, perk: Perk| t.perks().iter().filter(|(p, _)| *p == perk).map(|(_, n)| n).sum::<i32>();
            let mut told = Vec::new();
            for (perk, _) in t.perks().into_iter().chain(worn.perks()) {
                let change = total(t, perk) - total(worn, perk);
                if told.contains(&perk) || change == 0 {
                    continue;
                }
                told.push(perk);
                let text = if perk.is_rule() { format!("{} {}", if change > 0 { "GAIN:" } else { "LOSE:" }, perk.text(1)) } else { perk.text(change) };
                out.push((text, if change > 0 { Tone::Good } else { Tone::Bad }));
            }
        }
        out
    }

    /// The page on top, as it should be drawn.
    pub fn view(&self) -> Option<View> {
        let open = self.pages.last()?;
        let mut v = View { at: open.at, hint: "(A) CHOOSE   (B) BACK".into(), ..View::default() };
        let save = &self.save;
        match &open.page {
            Page::Say { name, lines, n, .. } => {
                v.shape = Shape::Speech;
                v.title.clone_from(name);
                let line = lines.get(*n).map_or("", String::as_str);
                v.text = line.chars().take((open.t * 52.0) as usize).collect();
                v.hint = "(A) GO ON".into();
            }
            Page::Talk(who) => {
                v.shape = Shape::Speech;
                v.title = who.name().into();
                v.text = open.said.chars().take((open.t * 52.0) as usize).collect();
                v.rows = self.talk_rows(*who).into_iter().map(|(text, pick)| {
                    let price = match pick { TalkPick::Restock(p) | TalkPick::Barrel(p) => p, TalkPick::Favour(i) => save.favour_price(i).unwrap_or(0), _ => 0 };
                    Row { off: price > save.gold, tone: if price > 0 { Tone::Gold } else { Tone::Plain }, ..row(text) }
                }).collect();
            }
            Page::Shop { who, selling: false } => {
                v.title = who.name().into();
                v.text = format!("{} GOLD", save.gold);
                for g in self.shelf(*who) {
                    let mut r = match &g.sold {
                        Sold::Thing(what, tier, traits, named) => thing_row(save, &Thing { id: 0, what: *what, tier: *tier, plus: 0, traits: traits.clone(), named: *named, fresh: false, kept: false }),
                        Sold::Use(u) => Row { text: format!("{} ({})", u.facts().0, save.count(*u)), icon: Some(Icon::Use(*u)), ..Row::default() },
                        Sold::Book(s) => Row { text: format!("BOOK: {}", s.facts().name), icon: Some(Icon::Spell(*s)), tone: Tone::Rare(2), ..Row::default() },
                    };
                    (r.right, r.off) = (g.price.to_string(), g.price > save.gold);
                    v.rows.push(r);
                }
                v.detail = match self.shelf(*who).get(open.at).map(|g| &g.sold) {
                    Some(Sold::Thing(what, tier, traits, named)) => self.detail(&Thing { id: 0, what: *what, tier: *tier, plus: 0, traits: traits.clone(), named: *named, fresh: false, kept: false }),
                    Some(Sold::Use(u)) => vec![(u.facts().0.into(), Tone::Plain), (u.facts().1.into(), Tone::Dim), (format!("YOU HAVE {} OF {}", save.count(*u), u.facts().3), Tone::Plain)],
                    Some(Sold::Book(s)) => spell_detail(self, *s),
                    None => vec![(if self.vigil.is_some() { "THE SHELF IS BARE." } else { "THE SHELF IS BARE. SLEEP, AND COME BACK." }.into(), Tone::Dim)],
                };
                v.hint = "(A) BUY   (B) BACK".into();
            }
            Page::Shop { who, selling: true } => {
                v.title = format!("SELL TO {}", who.name());
                v.text = format!("{} GOLD", save.gold);
                let all = self.saleable();
                v.rows = all.iter().filter_map(|id| save.thing(*id)).map(|t| Row { right: if save.is_junk(t.id) { format!("JUNK   {}", t.price() / 3) } else { (t.price() / 3).to_string() }, ..thing_row(save, t) }).collect();
                v.detail = all.get(open.at).and_then(|id| save.thing(*id)).map_or_else(|| vec![("NOTHING TO SELL. WHAT IS ON YOU IS NOT SHOWN.".into(), Tone::Dim)], |t| self.detail(t));
                v.hint = "(A) SELL   (X) SELL ALL JUNK   (B) BACK".into();
            }
            Page::Forge => {
                v.title = "BRAM'S ANVIL".into();
                v.text = format!("{} GOLD", save.gold);
                let all = self.forgeable();
                for t in all.iter().filter_map(|id| save.thing(*id)) {
                    let price = Self::forge_price(t);
                    v.rows.push(Row { right: price.map_or("AS GOOD AS IT GETS".into(), |p| p.to_string()), off: price.is_none_or(|p| p > save.gold), ..thing_row(save, t) });
                }
                if let Some(t) = all.get(open.at).and_then(|id| save.thing(*id)) {
                    v.detail = self.detail(t);
                    v.detail.push((String::new(), Tone::Plain));
                    let better = Thing { plus: t.plus + 1, ..t.clone() };
                    v.detail.push((if t.harm() > 0.0 { format!("AFTER: {:.1} HARM A BLOW", better.harm()) } else { "EVERY SECOND STEP COUNTS AS A BETTER MAKE".into() }, Tone::Gold));
                }
                v.hint = "(A) PAY HIM   (B) BACK".into();
            }
            Page::Recast => {
                v.title = "BRAM'S FIRE".into();
                v.text = format!("{} GOLD", save.gold);
                let all = self.recastable();
                for t in all.iter().filter_map(|id| save.thing(*id)) {
                    let price = Self::recast_price(t);
                    v.rows.push(Row { right: price.to_string(), off: price > save.gold, ..thing_row(save, t) });
                }
                if let Some(t) = all.get(open.at).and_then(|id| save.thing(*id)) {
                    v.detail = self.detail(t);
                    v.detail.push((String::new(), Tone::Plain));
                    v.detail.push(("IT KEEPS ITS MAKE AND ITS EDGE. EVERYTHING ELSE ABOUT IT COMES OUT NEW, AND NOW AND THEN THERE IS MORE OF IT.".into(), Tone::Gold));
                }
                v.hint = "(A) PAY HIM   (B) BACK".into();
            }
            Page::Trade(to) => {
                let name = self.name_of(*to).to_string();
                v.title = format!("TRADE WITH {name}");
                let rows = self.table(*to);
                let there = self.trade_of(self.me).is_some_and(|(_, t)| t.here);
                v.text = if there { format!("{} GOLD", save.gold) } else { format!("WAITING FOR {name}") };
                v.detail = match rows.get(open.at).map(|r| r.1) {
                    Some(Put::Theirs(i)) => self.trade_of(self.me).and_then(|(_, t)| t.things.get(i)).map_or_else(Vec::new, |t| self.detail(&theirs(t))),
                    Some(Put::Mine(id)) => save.thing(id).map_or_else(Vec::new, |t| self.detail(t)),
                    Some(Put::Gold) => vec![(format!("(A) {PURSE} MORE. (X) {PURSE} LESS."), Tone::Plain)],
                    _ => vec![("PUT UP WHAT YOU WOULD PART WITH. NOTHING CHANGES HANDS UNTIL BOTH OF YOU AGREE, AND ANY CHANGE MEANS AGREEING AGAIN.".into(), Tone::Dim), ("WHAT YOU WEAR, KEEP OR HAVE HAD FORGED IS NOT SHOWN.".into(), Tone::Dim)],
                };
                v.rows = rows.into_iter().map(|r| r.0).collect();
                v.hint = "(A) PUT UP OR TAKE BACK   (B) LEAVE".into();
            }
            Page::Give(to) => {
                v.title = format!("FOR {}", self.name_of(*to));
                v.text = format!("{} GOLD", save.gold);
                let all = self.givable();
                v.rows = vec![Row { text: format!("{PURSE} GOLD"), icon: None, off: save.gold < PURSE, ..Row::default() }];
                v.rows.extend(all.iter().filter_map(|id| save.thing(*id)).map(|t| thing_row(save, t)));
                v.detail = open.at.checked_sub(1).and_then(|i| all.get(i)).and_then(|id| save.thing(*id)).map_or_else(|| vec![("IT IS LAID AT THEIR FEET. WHAT YOU WEAR, KEEP OR HAVE HAD FORGED IS NOT SHOWN.".into(), Tone::Dim)], |t| self.detail(t));
                v.hint = "(A) GIVE   (B) BACK".into();
            }
            Page::Hold(id) => {
                let Some(t) = save.thing(*id) else { return Some(v) };
                v.title = t.name();
                v.text = "TWO SETS, AND A HAND OR TWO IN EACH. CHANGE SETS IN THE MIDDLE OF A FIGHT.".into();
                v.rows = self.hold_rows(*id).into_iter().map(|(r, _)| r).collect();
                v.detail = self.detail(t);
                v.hint = "(A) PUT IT THERE   (B) BACK".into();
            }
            Page::Fit(place) => self.view_fit(*place, open.at, &mut v),
            Page::Rack => self.view_rack(open.at, &mut v),
            Page::Face(slot) => self.view_face(*slot, open.at, &mut v),
            Page::Rope => {
                v.title = "THE STAIR".into();
                v.text = "THE ROPE GOES AS FAR AS THE LAST GUARDIAN YOU BEAT.".into();
                for floor in self.ropes() {
                    let region = &REGIONS[regions::of(floor)];
                    let name = if floor > regions::BOTTOM && regions::is_aside(floor).is_none() { "THE DEEP STAIR" } else { region.name };
                    v.rows.push(Row { text: name.into(), right: format!("FLOOR {}", regions::depth(floor)), ..Row::default() });
                }
                if let Some(floor) = self.kept {
                    v.rows.push(Row { tone: Tone::Gold, right: format!("FLOOR {}", regions::depth(floor)), ..row("BACK TO WHERE YOU WERE") });
                }
                v.detail = self.ropes().get(open.at).map_or_else(|| self.kept.map_or_else(Vec::new, |f| vec![
                    (REGIONS[regions::of(f)].name.to_string(), Tone::Gold), ("EVERYONE STANDS WHERE THEY STOOD. WHAT WAS DEAD IS STILL DEAD, AND WHAT LAY THERE STILL LIES THERE.".into(), Tone::Plain),
                    ("GOING ANYWHERE ELSE LETS GO OF THIS PLACE. SO DOES LEAVING THE GAME.".into(), Tone::Dim),
                ]), |f| {
                    let region = regions::of(*f);
                    let mut out = vec![(REGIONS[region].name.to_string(), Tone::Gold), (REGIONS[region].about.into(), Tone::Dim)];
                    out.push((format!("BEST GONE TO AT LEVEL {:.0}", regions::level(*f)), if save.level as f32 + 2.0 < regions::level(*f) { Tone::Bad } else { Tone::Plain }));
                    if save.bells.contains(&(region as u8)) && *f <= regions::BOTTOM {
                        out.push(("ITS HIDDEN BELL HAS RUNG".into(), Tone::Good));
                    } else if *f <= regions::BOTTOM {
                        out.push(("ITS HIDDEN BELL IS SILENT".into(), Tone::Dim));
                    }
                    out
                });
                v.hint = "(A) GO DOWN   (B) NOT YET".into();
            }
            Page::Book(tab) => self.view_book(*tab, open, &mut v),
            Page::Event { event, .. } => {
                let e = &EVENTS[usize::from(*event) % EVENTS.len()];
                v.shape = Shape::Speech;
                (v.title, v.text) = (e.name.into(), e.scene.chars().take((open.t * 60.0) as usize).collect());
                for p in e.picks {
                    let cost = match p.cost {
                        Cost::Nothing => String::new(),
                        Cost::Gold(g) => format!("{} GOLD", g * u32::from(self.depth())),
                        Cost::Life(n) => format!("{n}% LIFE"),
                        Cost::Spirit(n) => format!("{n}% SPIRIT"),
                        Cost::Oil(n) => format!("{n}% OIL"),
                        Cost::Tonic => "A TONIC".into(),
                        Cost::Forever(n) => format!("{n} LIFE, FOREVER"),
                    };
                    v.rows.push(Row { text: p.name.into(), right: cost, off: !self.can_pay(p.cost), tone: if p.other.is_some() { Tone::Gold } else { Tone::Plain }, ..Row::default() });
                }
            }
            Page::Boon(three) => {
                (v.title, v.shape) = ("IT HOLDS OUT THREE THINGS".into(), Shape::Offer);
                v.text = match save.boons.len() {
                    0 if self.vigil.is_some() => "TAKE ONE. IT STAYS WITH YOU UNTIL YOU FALL.".into(),
                    0 => "TAKE ONE. IT STAYS WITH YOU UNTIL YOU NEXT GO DOWN FROM THE TOWN.".into(),
                    n => format!("TAKE ONE. YOU CARRY {n} ALREADY."),
                };
                v.rows = three.iter().map(|b| {
                    let boon = &BOONS[usize::from(*b) % BOONS.len()];
                    let does = boon.perks.iter().map(|(p, n)| p.text(*n)).collect::<Vec<_>>().join("\n");
                    Row { text: boon.name.into(), right: does, tone: if boon.bargain { Tone::Bad } else { Tone::Gold }, ..Row::default() }
                }).collect();
                v.detail = three.get(open.at).map(|b| vec![(BOONS[usize::from(*b) % BOONS.len()].about.into(), Tone::Dim)]).unwrap_or_default();
                v.hint = "(A) TAKE IT   (B) NOT YET".into();
            }
            Page::Riddle { riddle, order, .. } => {
                let r = &RIDDLES[usize::from(*riddle) % RIDDLES.len()];
                v.shape = Shape::Speech;
                (v.title, v.text) = ("A MOUTH IN THE STONE".into(), r.asks.chars().take((open.t * 60.0) as usize).collect());
                v.rows = order.iter().map(|a| row(r.answers[usize::from(*a) % r.answers.len()])).collect();
                v.hint = format!("(A) SAY IT. IT BITES FOR {:.0}% OF YOUR LIFE   (B) SAY NOTHING", crate::data::riddles::BITE * 100.0);
            }
            Page::Free(who) => {
                v.shape = Shape::Speech;
                v.title = who.name().into();
                let (text, a, b) = match who {
                    Who::Rook => ("THE GATE BEHIND HIM RUSTED AWAY YEARS AGO. HIS ARMS ARE STILL UP.", "TELL HIM THEY GOT ACROSS", "SAY NOTHING"),
                    Who::Vex => ("THE BOARD IS OLD. ONE OF THE HORSES HAS BEEN DRAWN ON, IN BLUE.", "TELL VEX TO LET HER WIN", "SAY NOTHING"),
                    _ => ("THE PAGES GO ALL THE WAY UP THE WALLS. EVERY ONE IS BLANK.", "SAY IT WITH ORIN", "SAY NOTHING"),
                };
                v.text = text.into();
                v.rows = vec![row(a), row(b)];
            }
            Page::MaeChoice => {
                v.shape = Shape::Speech;
                (v.title, v.text) = ("MAE".into(), "SHE HAS PUT THE KNIFE DOWN. SHE IS LOOKING AT YOUR BOOTS, TO SEE IF THEY ARE TIED.".into());
                v.rows = vec![row("HELP HER UP"), row("END IT")];
                v.hint = "(A) CHOOSE. THIS CANNOT BE TAKEN BACK.".into();
            }
            Page::EndChoice => {
                v.shape = Shape::Speech;
                (v.title, v.text) = ("THE LAST BELL".into(), "SHE SITS ON THE SMALL BED WITH HER HANDS UNDER HER KNEES. THE LAST BELL HANGS OVER HER. IT IS WAITING TO BE TOLD.".into());
                v.rows = vec![row("RING IT. LET HER SLEEP, AND THE TOWN DREAM."), row("CUT IT DOWN. TAKE HER HOME.")];
                v.rows.push(if save.can_sing() { Row { tone: Tone::Gold, ..row("HUM THE TUNE THE NINE BELLS MADE.") } } else { Row { off: true, ..row("THERE IS A TUNE. YOU DON'T KNOW ALL OF IT. SOMEONE IS MISSING FROM IT.") } });
                v.hint = "(A) CHOOSE. THIS CANNOT BE TAKEN BACK.".into();
            }
            Page::Sleep => {
                v.shape = Shape::Speech;
                (v.title, v.text) = ("A FREE BED".into(), "CLEAN SHEETS. IT IS A LITTLE SHORT FOR YOU.".into());
                v.rows = vec![row("SLEEP. EVERY FLOOR WILL BE NEW."), row("NOT NOW")];
            }
            Page::Pause => {
                v.title = "PAUSED".into();
                v.figure = true;
                v.rows = self.pause_rows().into_iter().map(|(row, _)| row).collect();
                if open.turn > 0 && let Some(row) = v.rows.get_mut(open.at) {
                    (row.right, row.tone) = ("AGAIN, TO BE SURE".into(), Tone::Bad);
                }
                let (h, m) = ((save.played / 3600.0) as u32, (save.played / 60.0) as u32 % 60);
                v.detail = vec![
                    (save.name.clone(), Tone::Gold), (format!("LEVEL {} {} {}", save.level, save.people().name, save.calling().name), Tone::Plain),
                    (format!("{h} H {m:02} M"), Tone::Dim), 
                ];
                if self.vigil.is_some() {
                    v.detail.push((format!("DEEPEST VIGIL: LEVEL {}", save.best_of_vigils()), Tone::Dim));
                } else {
                    v.detail.extend([(format!("DEEPEST: FLOOR {}", save.deepest), Tone::Dim), (format!("CARRIED UP {} TIMES", save.falls), Tone::Dim)]);
                }
                match self.pause_rows().get(open.at).map(|r| r.1) {
                    Some(Pause::Climb) => v.detail.push(("EVERYONE GOES UP TOGETHER: SELL, SEW, SLEEP. THEN THE WELL, OR THIS PAGE, TAKES YOU ALL BACK TO THIS VERY SPOT.".into(), Tone::Good)),
                    Some(Pause::Return) => v.detail.push(("EVERYONE STANDS WHERE THEY STOOD, AND ALL IS AS YOU LEFT IT.".into(), Tone::Good)),
                    _ => {}
                }
                if self.vigil.is_some() {
                    if self.is_sealed() {
                        v.detail.push(("LEAVING NOW ENDS THIS VIGIL FOR YOU. ONLY HOW DEEP YOU CAME IS KEPT.".into(), Tone::Bad));
                    }
                } else if !self.in_town() {
                    v.detail.push(("LEAVE NOW AND YOU WAKE IN THE TOWN, WITH ALL YOU CARRY.".into(), Tone::Bad));
                }
            }
            Page::Doors { three, .. } => {
                v.title = "THREE DOORS".into();
                v.text = format!("{} GOLD", save.gold);
                v.rows = three.iter().map(|d| doors::door(*d)).map(|d| Row { tone: if d.gold >= 1.5 { Tone::Gold } else { Tone::Plain }, right: d.worth().into(), ..row(d.name) }).collect();
                let next = &self.ways.next;
                let stake = next.stake_of(self.me);
                v.rows.push(Row { right: if stake > 0 { format!("{stake} GOLD") } else { "NOTHING".into() }, off: stake == 0 && save.gold < super::doors::WAGERS[1], ..row("A WAGER THAT NOBODY GOES DOWN") });
                let price = self.round_price();
                v.rows.push(Row { right: if next.round { "PAID FOR".into() } else { format!("{price} GOLD") }, off: next.round || save.gold < price, ..row("A ROUND FOR EVERYBODY") });
                v.detail = match three.get(open.at).map(|d| doors::door(*d)) {
                    Some(d) => {
                        let mut out = vec![(d.name.into(), Tone::Gold), (d.about.into(), Tone::Plain), (String::new(), Tone::Plain), (format!("{:.0}% OF THE USUAL GOLD", d.gold * 100.0), Tone::Good)];
                        if let Some(luck) = d.find {
                            out.push((if luck >= 5 { "SOMETHING VERY GOOD FOR EACH OF YOU" } else { "SOMETHING GOOD FOR EACH OF YOU" }.into(), Tone::Good));
                        }
                        if d.tonics > 0 {
                            out.push(("A TONIC FOR EACH OF YOU".into(), Tone::Good));
                        }
                        out.extend(d.asks().map(|a| (a, Tone::Bad)));
                        out
                    }
                    None if open.at == HELD_OPEN => vec![("PUT GOLD ON IT".into(), Tone::Gold), ("IF NOBODY GOES DOWN BEHIND THE DOOR, IT COMES BACK DOUBLED. IF ANYBODY DOES, IT IS GONE.".into(), Tone::Plain), ("EACH OF YOU CAN WAGER THEIR OWN.".into(), Tone::Dim)],
                    None => vec![("EVERYBODY DRINKS".into(), Tone::Gold), ("ALL OF YOU ARE WHOLE AGAIN NOW, AND HIT A SEVENTH HARDER UNTIL THE NEXT STAIR.".into(), Tone::Plain), ("ONE OF YOU PAYS FOR ALL.".into(), Tone::Dim)],
                };
                v.hint = if open.at < HELD_OPEN { "(A) GO THROUGH   (B) NOT YET" } else if open.at == HELD_OPEN { "(A) MORE   (B) NOT YET" } else { "(A) PAY   (B) NOT YET" }.into();
            }
            Page::Nights => {
                v.title = "HOW HARD?".into();
                let now = usize::from(self.night_of_vigil());
                v.rows = vows::NIGHTS.iter().enumerate().map(|(i, n)| Row { right: n.hard.into(), on: i == now, ..row(n.name) }).collect();
                let at = open.at.min(vows::NIGHTS.len() - 1);
                let night = &vows::NIGHTS[at];
                v.detail = vec![(format!("{}: {}", night.name, night.hard), Tone::Gold), (night.about.into(), Tone::Plain)];
                v.detail.push(match self.save.best_vigil[at] {
                    0 => ("YOU HAVE NEVER TRIED IT.".into(), Tone::Dim),
                    best => (format!("YOUR BEST: LEVEL {best}."), Tone::Good),
                });
                let left = vows::GOALS.iter().enumerate().filter(|(i, g)| usize::from(g.night) <= at && !self.save.vows.contains(&(*i as u8))).count();
                v.detail.push((format!("{left} GOALS LEFT THAT CAN BE MET ON IT."), Tone::Dim));
                v.hint = "(A) CHOOSE   (B) BACK".into();
            }
            Page::Goals => view_goals(open.at, &|i| self.save.vows.contains(&i), &mut v),
            Page::SetOut => {
                let night = self.night_of_vigil();
                v.title = "GO DOWN?".into();
                v.text = "NOBODY CAN COME IN AFTER THIS, AND THERE IS NO WAY BACK UP.".into();
                v.rows = self.set_out_rows().into_iter().map(|(row, _)| row).collect();
                v.detail = vec![(if self.alone() { "NOBODY ELSE IS HERE".into() } else { format!("{} OF YOU ARE HERE", self.many()) }, Tone::Gold)];
                let mut all: Vec<(u8, &Save)> = std::iter::once((self.me, &self.save)).chain(self.others.iter().map(|o| (o.id, &o.save))).collect();
                all.sort_by_key(|(id, _)| *id);
                v.detail.extend(all.into_iter().map(|(_, s)| (format!("{}, {}. {}", s.name, s.calling().name, if s.best_vigil[usize::from(night)] == 0 { "FIRST TIME".into() } else { format!("BEST: LEVEL {}", s.best_vigil[usize::from(night)]) }), Tone::Plain)));
                v.detail.push((String::new(), Tone::Plain));
                v.detail.push(("FRIENDS HAVE TO BE IN THIS CAMP BEFORE YOU BEGIN. IF SOMEBODY'S LINE DROPS LATER, THEY ALONE CAN COME BACK.".into(), Tone::Dim));
            }
            Page::Tally { night, level, felled, secs, before, won } => {
                v.shape = Shape::Speech;
                v.title = format!("YOU CAME TO LEVEL {level}, {}", vows::night(*night).hard);
                let best = if level > before { "YOUR DEEPEST YET.".into() } else { format!("YOUR BEST IS STILL LEVEL {before}.") };
                v.text = format!("{felled} OF THEM FELL. IT TOOK {}:{:02}. {best}", secs / 60, secs % 60);
                if !won.is_empty() {
                    let names: Vec<String> = won.iter().filter_map(|w| vows::GOALS.get(usize::from(*w))).map(vows::Goal::name).collect();
                    v.text = format!("{} YOU WON, AND KEEP: {}.", v.text, names.join(", "));
                }
                v.rows = vec![row("AGAIN")];
                v.hint = "(A) GO ON".into();
            }
            Page::Mirror(part) => {
                v.title = "THE MIRROR".into();
                mirror(&self.save.looks, *part, open.at, &mut v);
            }
            Page::Party => {
                v.title = "FRIENDS".into();
                v.text = if self.door.open { self.door.word.clone() } else { String::new() };
                for (row, _) in self.party_rows() {
                    v.rows.push(row);
                }
                if open.turn > 0 && let Some(row) = v.rows.get_mut(open.at) {
                    (row.right, row.tone) = ("AGAIN, TO BE SURE".into(), Tone::Bad);
                }
                v.detail = if self.is_sealed() {
                    vec![("THE WAY IS SHUT".into(), Tone::Gold), ("NOBODY NEW COMES IN UNTIL THIS VIGIL IS OVER. ANYONE WHOSE LINE DROPPED CAN KNOCK AND COME BACK.".into(), Tone::Plain)]
                } else if self.vigil.is_some() && self.away {
                    vec![("SOMEBODY ELSE'S VIGIL".into(), Tone::Gold), ("EVERYONE STARTS WITH NOTHING. YOUR OWN DELVER AND THEIR STORY ARE SAFE AT HOME.".into(), Tone::Plain), ("HOW DEEP YOU GET IS WRITTEN DOWN AS YOURS.".into(), Tone::Dim)]
                } else if self.vigil.is_some() && !self.door.open {
                    vec![("UP TO FOUR GO DOWN".into(), Tone::Gold), ("OPEN YOUR DOOR NOW: NOBODY CAN COME IN ONCE YOU HAVE BEGUN.".into(), Tone::Plain), ("THERE IS MORE DOWN THERE WHEN THERE ARE MORE OF YOU.".into(), Tone::Dim)]
                } else if self.away {
                    vec![
                        ("SOMEBODY ELSE'S NIGHT".into(), Tone::Gold), ("WHAT YOU FIND, LEARN AND EARN IS YOURS, AND COMES HOME WITH YOU.".into(), Tone::Plain),
                        ("THE STORY AND THE STAIR ARE THEIRS. YOUR OWN WAIT WHERE YOU LEFT THEM.".into(), Tone::Dim),
                    ]
                } else if self.door.open {
                    let mut all = vec![(self.door.code.clone().unwrap_or_else(|| "THIS HOUSE ONLY".into()), Tone::Gold), ("SAY THIS TO A FRIEND. THEY CHOOSE PLAY WITH FRIENDS, JOIN, AND TYPE IT.".into(), Tone::Plain), ("ANYONE ON THE SAME HOME NETWORK SEES YOUR DOOR WITHOUT IT.".into(), Tone::Dim)];
                    if self.door.invite {
                        all.push(("IF A CODE WILL NOT FIND YOU: COPY THE LONG INVITE AND SEND THEM THAT.".into(), Tone::Dim));
                    }
                    all
                } else {
                    vec![
                        ("UP TO FOUR GO DOWN".into(), Tone::Gold), ("OPEN YOUR DOOR AND FRIENDS CAN COME IN WHENEVER THEY LIKE, EVEN HALFWAY DOWN.".into(), Tone::Plain), ("IT IS YOUR STORY THEY WALK IN. EVERYONE FINDS THEIR OWN LOOT.".into(), Tone::Dim),
                        ("THERE IS MORE DOWN THERE WHEN THERE ARE MORE OF YOU.".into(), Tone::Dim),
                    ]
                };
                if !self.alone() {
                    v.detail.push((String::new(), Tone::Plain));
                    v.detail.push((self.crowd(), Tone::Dim));
                }
                if let Some(o) = self.shown_friend(open.at) {
                    // Who they are, and what they have on.
                    let s = &o.save;
                    (v.figure, v.whose) = (true, Some(o.id));
                    v.detail = vec![(s.name.clone(), Tone::Good), (format!("LEVEL {} {} {}", s.level, s.people().name, s.calling().name), Tone::Plain)];
                    if o.down.is_none() {
                        v.detail.push((format!("{:.0} OF {:.0} LIFE", o.body.life.max(0.0), o.body.max_life), Tone::Dim));
                    } else {
                        v.detail.push(("DOWN".into(), Tone::Bad));
                    }
                    let on = s.pack.iter().filter(|t| s.is_on(t.id)).map(|t| (t.name(), Tone::Rare(t.rarity())));
                    v.detail.extend(on);
                }
            }
            Page::Help => {
                help(&mut v, open.at);
            }
            Page::Words => {
                v.title = "SAY".into();
                v.rows = crate::data::words::WORDS.iter().map(|w| row(w.says)).collect();
                v.detail = vec![("THEY SEE IT OVER YOUR HEAD, THROUGH WALLS.".into(), Tone::Dim)];
                v.hint = "(A) SAY IT   (B) BACK".into();
            }
            Page::Credits => {
                v.title = "HUSH".into();
                v.shape = Shape::Speech;
                v.text = "THE WELL IS STILL THERE. BELOW THE LAST FLOOR THE STAIR GOES ON, AND NOBODY KNOWS HOW FAR.".into();
                v.hint = "(A) GO ON".into();
            }
        }
        v.at = v.at.min(v.rows.len().max(v.nodes.len()).saturating_sub(1));
        if v.aside {
            v.hint = if v.shape == Shape::Map { "(LB)(RB) TURN THE PAGE   (A) MARK A PLACE   (B) CLOSE" } else { "(LB)(RB) TURN THE PAGE   (A) GO IN   (B) CLOSE" }.into();
        }
        Some(v)
    }

    /// What is said beside a line of the list at the side: what is new, and what there is to do.
    fn beside_section(&self, (_, tab, branch): &Section) -> String {
        let save = &self.save;
        let some = |n: usize| if n > 0 { n.to_string() } else { String::new() };
        match tab {
            Tab::Arms | Tab::Worn | Tab::Charms if self.cards(*tab).iter().any(|id| save.thing(*id).is_some_and(|t| t.fresh)) => "NEW".into(),
            Tab::Skills => some(save.skills[branch * PER_BRANCH..(branch + 1) * PER_BRANCH].iter().map(|n| usize::from(*n)).sum()),
            Tab::Spells => some(save.spells.len()),
            Tab::Gifts => some(save.boons.len()),
            Tab::Tidy => some(save.junk_carried().count() + save.worse().len()),
            _ => String::new(),
        }
    }

    /// The first skill of a branch that could be learned now; or its root.
    fn next_to_learn(&self, branch: usize) -> usize {
        let all = branch * PER_BRANCH..(branch + 1) * PER_BRANCH;
        all.clone().find(|i| skills::open(&self.save.skills, *i) && self.save.skills[*i] < SKILLS[*i].ranks).unwrap_or(all.start)
    }

    /// Opens the book where it was last open.
    pub fn open_book(&mut self) {
        let part = self.mark.part.min(BOOK.len() - 1);
        self.open_part(part);
    }

    /// Opens a part of the book, where that was last open.
    fn open_part(&mut self, part: usize) {
        let usual = if part == 1 { self.save.calling().branch as usize } else { 0 };
        self.open_section(part, self.mark.of[part].unwrap_or(usual));
    }

    fn open_section(&mut self, part: usize, section: usize) {
        let section = section.min(BOOK[part].1.len() - 1);
        self.mark.part = part;
        self.mark.of[part] = Some(section);
        let (_, tab, branch) = BOOK[part].1[section];
        self.open(Page::Book(tab));
        if tab == Tab::Skills {
            let at = self.next_to_learn(branch);
            if let Some(open) = self.pages.last_mut() {
                open.at = at;
            }
        }
    }

    /// Goes about the list at the side of the book, or from it into the page and back. True if
    /// there was no more to what was pressed than that.
    fn about_the_book(&mut self, tab: Tab, view: &View, input: &MenuInput) -> bool {
        let Some(open) = self.pages.last_mut() else { return false };
        let (part, section) = (view.tab, view.section);
        let to = if input.tab != 0 {
            Some(((part as i32 + input.tab).rem_euclid(BOOK.len() as i32) as usize, None))
        } else if let Some(to) = input.section {
            Some((part, Some(to)))
        } else if let Some((0, y)) = input.step.filter(|_| open.focus == Focus::Aside) {
            Some((part, Some(roam(section, BOOK[part].1.len(), 1, (0, y)))))
        } else {
            None
        };
        if let Some((part, section)) = to {
            self.pages.pop();
            match section {
                Some(section) => self.open_section(part, section),
                None => self.open_part(part),
            }
            self.sound(Snd::Move);
            return true;
        }
        let some = view.rows.len().max(view.nodes.len()) > 0 || tab == Tab::Map;
        if open.focus != Focus::Aside {
            // Off the left edge is the list again.
            let left = input.step.is_some_and(|s| s.0 < 0) && match view.shape {
                Shape::Grid(columns) => view.at.is_multiple_of(columns),
                Shape::Map => false,
                Shape::Tree => climb(view.at, &view.nodes, (-1, 0)) == view.at,
                Shape::Doll => nearest(view.at, super::doll::PLACES.iter().map(|p| p.1), (-1, 0)) == view.at,
                _ => true,
            };
            if left || input.back && open.focus == Focus::Inside {
                open.focus = Focus::Aside;
                open.turn = 0;
                self.sound(if left { Snd::Move } else { Snd::Back });
                return true;
            }
            if input.step.is_some() || input.accept {
                open.focus = Focus::Inside;
            }
            return false;
        }
        if some && input.point.is_some() {
            open.focus = Focus::Pointed;
            return false;
        }
        if input.accept || input.step.is_some_and(|s| s.0 > 0) {
            if some {
                open.focus = Focus::Inside;
                self.sound(Snd::Accept);
            }
            return true;
        }
        // Nothing of the page is chosen: nothing is done to it.
        input.alt || input.drop || input.step.is_some()
    }

    fn view_book(&self, tab: Tab, open: &Open, v: &mut View) {
        let save = &self.save;
        let (part, section) = section_of(tab, open.at);
        v.tabs = BOOK.iter().map(|p| p.0).collect();
        v.tab = part;
        v.column = BOOK[part].1.iter().map(|s| (s.0.to_string(), self.beside_section(s))).collect();
        v.section = section;
        v.aside = open.focus == Focus::Aside;
        v.title = tab.name().into();
        v.hint = "(B) BACK".into();
        match tab {
            Tab::You => self.view_you(open.at, v),
            Tab::Gifts => self.view_gifts(open.at, v),
            Tab::Tidy => self.view_tidy(open.at, v),
            Tab::Arms | Tab::Worn | Tab::Charms => {
                let all = self.cards(tab);
                v.rows = all.iter().filter_map(|id| save.thing(*id)).map(|t| {
                    let (right, aside) = self.compared(t);
                    Row { right, aside, ..thing_row(save, t) }
                }).collect();
                v.detail = all.get(open.at).and_then(|id| save.thing(*id)).map_or_else(|| vec![("NOTHING YET.".into(), Tone::Dim)], |t| self.detail(t));
                v.text = format!("{} OF {} CARRIED", save.pack.len(), save.room());
                if tab == Tab::Arms {
                    v.text = format!("{}   {}", self.set_name(0), self.set_name(1));
                }
                v.hint = format!("(A) {}   (X) JUNK   (Y) DROP   (B) BACK", if tab == Tab::Arms { "CHOOSE A HAND" } else { "PUT ON OR OFF" });
            }
            Tab::Supplies => {
                v.shape = Shape::Grid(4);
                v.rows = Use::ALL.iter().map(|u| Row { text: u.facts().0.into(), right: save.count(*u).to_string(), icon: Some(Icon::Use(*u)), on: save.ready_use == *u as u8, off: save.count(*u) == 0, ..Row::default() }).collect();
                let u = Use::ALL[open.at.min(Use::ALL.len() - 1)];
                v.detail = vec![(u.facts().0.into(), Tone::Gold), (u.facts().1.into(), Tone::Plain), (format!("{} OF {}", save.count(u), u.facts().3), Tone::Dim)];
                v.text = format!("{} GOLD", save.gold);
                v.hint = "(A) KEEP IT READY   (X) USE IT NOW   (Y) DROP ONE   (B) BACK".into();
            }
            Tab::Spells => {
                v.shape = Shape::Grid(6);
                v.rows = save.spells.iter().map(|s| Row { text: s.facts().name.into(), icon: Some(Icon::Spell(*s)), on: save.ready.contains(s), ..Row::default() }).collect();
                v.detail = save.spells.get(open.at).map_or_else(Vec::new, |s| spell_detail(self, *s));
                let art = self.art();
                v.detail.extend([(String::new(), Tone::Plain), (format!("YOUR ART: {}", art.name), Tone::Gold), (art.about.into(), Tone::Plain)]);
                v.detail.extend(art.works.iter().map(|w| (work_says(*w, self.art_might()), Tone::Good)));
                v.text = format!("{} OF {SPELLS_READY} READY", save.ready.len());
                v.hint = "(A) READY IT, OR PUT IT AWAY   (B) BACK".into();
            }
            Tab::Skills => {
                v.shape = Shape::Tree;
                v.nodes = (0..SKILLS.len()).map(|i| self.node(i)).collect();
                v.text = format!("{} TO SPEND", save.points);
                let i = open.at.min(SKILLS.len() - 1);
                let (s, rank) = (&SKILLS[i], save.skills[i]);
                let state = if rank > 0 { ("YOURS", Tone::Good) } else if v.nodes[i].barred { ("SHUT FOR GOOD", Tone::Bad) } else if !v.nodes[i].open { ("LEARN ONE BELOW IT FIRST", Tone::Dim) } else if save.points > 0 { ("YOURS FOR A POINT", Tone::Good) } else { ("ONE LEVEL AWAY", Tone::Dim) };
                v.detail = vec![(s.name.into(), Tone::Gold), (state.0.into(), state.1), (String::new(), Tone::Plain)];
                v.detail.extend(s.perks.iter().map(|(p, n)| (p.text(*n), if *n < 0 { Tone::Bad } else { Tone::Good })));
                v.detail.push((s.about.into(), Tone::Dim));
                if let Some(other) = s.bars {
                    v.detail.push((format!("TAKING IT SHUTS {}", SKILLS[skills::first(s.branch) + usize::from(other)].name), Tone::Bad));
                }
                v.hint = "(A) LEARN   (X) UNLEARN ALL   (B) BACK".into();
                if open.turn > 0 {
                    v.text = format!("(X) AGAIN: UNLEARN EVERYTHING FOR {} GOLD", self.unlearn_price());
                }
            }
            Tab::Quests => {
                let all = self.quest_order();
                for q in &all {
                    let e = save.errand(*q);
                    let done = e.is_some_and(|e| e.done);
                    v.rows.push(Row { text: q.facts().name.into(), right: if done { "DONE".into() } else { String::new() }, tone: if done { Tone::Dim } else if q.facts().main { Tone::Gold } else { Tone::Plain }, ..Row::default() });
                }
                if let Some(q) = all.get(open.at) {
                    let (f, e) = (q.facts(), save.errand(*q));
                    v.detail = vec![(f.name.into(), Tone::Gold), (f.ask.into(), Tone::Dim), (String::new(), Tone::Plain)];
                    let step = e.map_or(0, |e| usize::from(e.step));
                    for s in f.steps.iter().take(step) {
                        v.detail.push((format!("- {}", s.ask), Tone::Dim));
                    }
                    if !e.is_some_and(|e| e.done) {
                        match f.steps.get(step) {
                            Some(s) => {
                                let count = if let Goal::Hunt(_, n) = s.goal { format!(" {} OF {n}.", e.map_or(0, |e| e.count)) } else { String::new() };
                                v.detail.push((format!("- {}{count}", s.ask), Tone::Good));
                            }
                            None => v.detail.push((format!("- GO BACK TO {}.", f.giver.name()), Tone::Good)),
                        }
                    }
                }
            }
            Tab::Map => {
                v.shape = Shape::Map;
                v.at = self.map_place(open.at);
                v.hint = "(A) MARK IT, OR TAKE THE MARK AWAY   (B) BACK".into();
                v.title = if self.in_town() { "LOWMARCH".into() } else { REGIONS[self.floor.region].name.into() };
                v.text = if self.in_town() { "ABOVE THE STAIR".into() } else { format!("FLOOR {}", self.floor.number) };
            }
            Tab::Foes => {
                let all: Vec<(Kind, u32)> = Kind::all().filter(|k| *k != Kind::Straw).map(|k| (k, save.felled.iter().find(|(f, _)| *f == k).map_or(0, |(_, n)| *n))).collect();
                v.rows = all.iter().map(|(k, n)| if *n > 0 { Row { text: k.facts().name.into(), right: n.to_string(), tone: if k.is_lord() { Tone::Gold } else { Tone::Plain }, ..Row::default() } } else { Row { text: "?".into(), tone: Tone::Dim, ..Row::default() } }).collect();
                v.text = format!("{} OF {} FELLED", all.iter().filter(|(_, n)| *n > 0).count(), all.len());
                if let Some((k, n)) = all.get(open.at) {
                    v.detail = if *n > 0 {
                        let f = k.facts();
                        let mut out = vec![(f.name.to_string(), Tone::Gold), (f.beaten.into(), Tone::Plain)];
                        if f.weak != Element::None {
                            out.push((format!("WEAK TO {}", f.weak.name()), Tone::Good));
                        }
                        out
                    } else {
                        vec![("YOU HAVE NOT FELLED THIS YET.".into(), Tone::Dim)]
                    };
                }
            }
            Tab::Stones => {
                let all = REGIONS.len() * 3;
                for i in 0..all {
                    let has = save.tablets.contains(&((i / 3) as u8, (i % 3) as u8));
                    v.rows.push(if has { row(format!("{}, {}", REGIONS[i / 3].name, ["FIRST", "SECOND", "THIRD"][i % 3])) } else { Row { text: "?".into(), tone: Tone::Dim, ..Row::default() } });
                }
                for (book, facts) in leaves::BOOKS.iter().enumerate() {
                    let has = (0..leaves::LEAVES).filter(|l| save.leaves.contains(&((book * leaves::LEAVES + l) as u8))).count();
                    v.rows.push(if has > 0 { Row { right: format!("{has} OF {}", leaves::LEAVES), tone: Tone::Gold, on: has == leaves::LEAVES, ..row(facts.name) } } else { Row { text: "? A BOOK".into(), tone: Tone::Dim, ..Row::default() } });
                }
                v.text = format!("{} OF {all} STONES, {} OF {} LEAVES", save.tablets.len(), save.leaves.len(), leaves::ALL);
                if let Some(book) = open.at.checked_sub(all).map(|b| b.min(leaves::BOOKS.len() - 1)) {
                    let facts = &leaves::BOOKS[book];
                    let has = |l: usize| save.leaves.contains(&((book * leaves::LEAVES + l) as u8));
                    v.detail = if (0..leaves::LEAVES).any(has) { vec![(facts.name.into(), Tone::Gold), (facts.by.into(), Tone::Dim)] } else { vec![("ITS LEAVES LIE ABOUT THE STAIR, OFF THE WAY.".into(), Tone::Dim)] };
                    v.detail.extend((0..leaves::LEAVES).filter(|l| has(*l)).flat_map(|l| [(String::new(), Tone::Plain), (facts.leaves[l].into(), Tone::Plain)]));
                    return;
                }
                let i = open.at.min(all - 1);
                let has = save.tablets.contains(&((i / 3) as u8, (i % 3) as u8));
                v.detail = vec![if has { (REGIONS[i / 3].tablets[i % 3].into(), Tone::Plain) } else { ("ONE STANDS ON EVERY FLOOR.".into(), Tone::Dim) }];
            }
            Tab::Deeds => {
                let all = &crate::data::deeds::DEEDS;
                let has = |d: &crate::data::deeds::Deed| save.named_found.contains(&d.gives);
                for d in all {
                    v.rows.push(if has(d) { Row { tone: Tone::Rare(4), on: true, ..row(d.name()) } } else { Row { text: "?".into(), tone: Tone::Dim, ..Row::default() } });
                }
                v.text = format!("{} OF {}. EACH IS GOT ONE WAY, ONCE.", all.iter().filter(|d| has(d)).count(), all.len());
                if let Some(d) = all.get(open.at) {
                    v.detail = vec![(d.hint.into(), Tone::Plain)];
                    if has(d) {
                        let named = &gear::NAMED[usize::from(d.gives)];
                        v.detail.push((String::new(), Tone::Plain));
                        v.detail.push((named.name.into(), Tone::Rare(4)));
                        v.detail.extend(named.perks.iter().map(|(p, n)| (p.text(*n), Tone::Good)));
                        v.detail.push((named.tale.into(), Tone::Dim));
                    }
                }
            }
        }
    }

    fn quest_order(&self) -> Vec<Quest> {
        let mut all: Vec<Quest> = Quest::ALL.into_iter().filter(|q| self.save.errand(*q).is_some()).collect();
        all.sort_by_key(|q| (self.save.is_done(*q), !q.facts().main));
        all
    }

    fn node(&self, i: usize) -> Node {
        let s = &SKILLS[i];
        let first = skills::first(s.branch);
        Node {
            branch: s.branch, at: (s.branch as usize as f32 * 6.0 + f32::from(s.at.0), f32::from(s.at.1)), needs: s.needs.iter().map(|n| first + usize::from(*n)).collect(),
            rank: self.save.skills[i], ranks: s.ranks, open: skills::open(&self.save.skills, i),
            barred: s.bars.is_some_and(|b| self.save.skills[first + usize::from(b)] > 0), last: s.bars.is_some(),
        }
    }

    fn talk_rows(&self, who: Who) -> Vec<(String, TalkPick)> {
        let mut rows: Vec<(String, TalkPick)> = self.offers(who).into_iter().map(|q| (format!("! {}", q.facts().name), TalkPick::Quest(q))).collect();
        // Nobody sleeps on a vigil, and there is no rope to where it goes.
        let has = |s: Service| self.vigil.is_none() || !matches!(s, Service::Rope | Service::Sleep);
        rows.extend(Self::services(who).iter().filter(|(_, s)| has(*s)).map(|(t, s)| ((*t).to_string(), TalkPick::Service(*s))));
        rows.extend(self.paid(who).into_iter().map(|(t, p, _)| (t, p)));
        rows.push(("TALK".into(), TalkPick::Talk));
        rows.push(("GOODBYE".into(), TalkPick::Leave));
        rows
    }

    /// One step of whatever page is up.
    pub(super) fn menu_step(&mut self, input: &MenuInput) {
        let Some(open) = self.pages.last_mut() else { return };
        open.t += STEP;
        let (page, t) = (open.page.clone(), open.t);
        if let Page::Say { lines, n, then, .. } = &page {
            let long = lines.get(*n).map_or(0, |l| l.chars().count());
            if input.accept || input.click || input.back {
                if t * 52.0 < long as f32 {
                    self.pages.last_mut().expect("a page is up").t = 99.0;
                } else if n + 1 < lines.len() {
                    let open = self.pages.last_mut().expect("a page is up");
                    open.t = 0.0;
                    if let Page::Say { n, .. } = &mut open.page {
                        *n += 1;
                    }
                    self.sound(Snd::Talk);
                } else {
                    self.pages.pop();
                    if let Then::Open(next) = then.as_ref() {
                        self.open(next.clone());
                    }
                }
            }
            return;
        }
        if page == Page::Party {
            self.keep_row();
        }
        let Some(view) = self.view() else { return };
        if let Page::Book(tab) = page && self.about_the_book(tab, &view, input) {
            return;
        }
        if page == Page::Book(Tab::Map) && self.map_step(view.at, input) {
            return;
        }
        let len = view.rows.len().max(view.nodes.len());
        let mut at = view.at;
        if let Some(step) = input.step {
            let to = match view.shape {
                Shape::Tree => climb(at, &view.nodes, step),
                Shape::Doll => nearest(at, super::doll::PLACES.iter().map(|p| p.1), step),
                Shape::Offer => roam(at, len, 1, (0, step.0 + step.1)),
                Shape::Grid(columns) => roam(at, len, columns, step),
                _ => roam(at, len, 1, step),
            };
            if to != at {
                at = to;
                self.sound(Snd::Move);
            }
        }
        if let Some(point) = input.point.filter(|p| *p < len) {
            at = point;
        }
        // What has been looked at is not new any more.
        if at != view.at && let Some(Page::Book(tab @ (Tab::Arms | Tab::Worn | Tab::Charms))) = self.pages.last().map(|o| o.page.clone())
            && let Some(id) = self.cards(tab).get(view.at).copied() && let Some(t) = self.save.pack.iter_mut().find(|t| t.id == id) {
            t.fresh = false;
        }
        let on = if page == Page::Party { self.party_rows().get(at).and_then(|r| r.1) } else { None };
        if let Some(open) = self.pages.last_mut() {
            // Another row: what was half asked for is not any more.
            if open.at != at && matches!(page, Page::Party | Page::Pause) {
                open.turn = 0;
            }
            (open.at, open.on) = (at, on);
        }
        let tab = if let Page::Book(tab) = page { Some(tab) } else { None };
        if let Page::Mirror(part) = page && !input.back {
            let open = self.pages.last_mut().expect("a page is up");
            if input.tab != 0 {
                open.page = Page::Mirror((part as i32 + input.tab).rem_euclid(Part::ALL.len() as i32) as usize);
                open.at = 0;
                return self.sound(Snd::Move);
            }
            let (done, heard) = at_mirror(&mut self.save.looks, part, at, input, &mut self.rng);
            if let Some(heard) = heard {
                self.sound(heard);
            }
            if done || heard.is_some() {
                self.fx.push(Fx::Saved);
            }
            if done {
                self.pages.pop();
            }
            return;
        }
        if matches!(page, Page::Tally { .. }) && (input.back || input.close) {
            self.pages.pop();
            return self.sound(Snd::Back);
        }
        let must = matches!(page, Page::MaeChoice | Page::EndChoice | Page::Free(_));
        if (input.back || input.close && (tab.is_some() || page == Page::Pause)) && !must {
            // Seen is no longer new.
            if tab.is_some() {
                self.save.pack.iter_mut().for_each(|t| t.fresh = false);
            }
            self.pages.pop();
            self.sound(Snd::Back);
            return;
        }
        let accept = input.accept || input.click;
        if !accept && !input.alt && !input.drop {
            return;
        }
        if let Some(tab) = tab.filter(|_| input.drop && !accept) {
            return self.drop_from_book(tab, at);
        }
        if accept && view.rows.get(at).is_some_and(|r| r.off) {
            self.sound(Snd::Deny);
            return;
        }
        if accept || input.alt {
            self.choose_on(page, at, !accept);
        }
    }

    pub(super) fn choose_on(&mut self, page: Page, at: usize, alt: bool) {
        let parts = matches!(page, Page::Shop { .. } | Page::Talk(_) | Page::Forge | Page::Recast | Page::Give(_) | Page::Book(_) | Page::Doors { .. } | Page::Event { .. });
        if parts && self.is_sworn() {
            return;
        }
        if self.away && !alt {
            let asks = match &page {
                page if page.is_the_hosts() => true,
                Page::Talk(who) => matches!(self.talk_rows(*who).get(at), Some((_, TalkPick::Quest(_)))),
                _ => false,
            };
            if asks {
                if let Page::Talk(who) = &page {
                    if let Some((_, TalkPick::Quest(q))) = self.talk_rows(*who).get(at) {
                        self.told(q.facts().ask.into());
                    }
                } else if !matches!(page, Page::Doors { .. } if at >= HELD_OPEN) {
                    // (One goes on standing before the doors when it was only a wager.)
                    self.pages.pop();
                }
                self.sound(Snd::Accept);
                return self.wants.push(super::far::Want::Pick { page, at, alt });
            }
        }
        match page {
            Page::Talk(who) if !alt => {
                let Some((_, pick)) = self.talk_rows(who).into_iter().nth(at) else { return };
                match pick {
                    TalkPick::Quest(q) => {
                        self.take_quest(q);
                        self.told(q.facts().ask.into());
                    }
                    TalkPick::Service(Service::Buy) => self.open(Page::Shop { who, selling: false }),
                    TalkPick::Service(Service::Sell) => self.open(Page::Shop { who, selling: true }),
                    TalkPick::Service(Service::Forge) => self.open(Page::Forge),
                    TalkPick::Service(Service::Recast) => self.open(Page::Recast),
                    TalkPick::Restock(price) => {
                        self.save.gold -= price.min(self.save.gold);
                        self.save.stocked += 1;
                        self.restock();
                        self.sound(Snd::Buy);
                        self.told("THERE'S A BACK ROOM. THERE'S ALWAYS A BACK ROOM. HAVE A LOOK NOW.".into());
                        return;
                    }
                    TalkPick::Barrel(price) => {
                        self.save.gold -= price.min(self.save.gold);
                        let deep = self.save.deepest.max(1);
                        let (what, tier, traits, named) = self.save.roll(&mut self.rng.clone(), deep, 4);
                        self.rng.unit();
                        let id = self.save.gain(what, tier, traits, named);
                        let name = self.save.thing(id).map_or(String::new(), Thing::name);
                        self.sound(Snd::Find);
                        self.told(format!("SOMETHING IN THERE TAKES YOUR HAND, AND PUTS A THING IN IT. IT IS: {name}."));
                        self.fx.push(Fx::Saved);
                        return;
                    }
                    TalkPick::Favour(i) => {
                        let Some(price) = self.save.favour_price(i).filter(|p| *p <= self.save.gold) else { return };
                        self.save.gold -= price;
                        self.save.favours.resize(super::save::FAVOURS.len(), 0);
                        self.save.favours[i] += 1;
                        if i == 3 {
                            self.save.points += 1;
                        }
                        self.tally();
                        self.sound(Snd::Level);
                        self.told(["THERE. MIND THE NEEDLE, IT'S STILL IN THERE SOMEWHERE.", "IT'LL TASTE WORSE. THAT'S HOW YOU KNOW.", "SHE LIGHTS A CANDLE, AND YOU STAND A LITTLE STRAIGHTER, AND NEITHER OF YOU LOOKS AT THE OTHER.", "AGAIN. AGAIN. NO. AGAIN. ...YES. LIKE THAT."][i].into());
                        self.fx.push(Fx::Saved);
                        return;
                    }
                    TalkPick::Service(Service::Rope) => self.open(Page::Rope),
                    TalkPick::Service(Service::Sleep) => self.open(Page::Sleep),
                    TalkPick::Talk => {
                        let turn = self.pages.last().map_or(0, |o| o.turn + 1);
                        let said = self.small_talk(who, turn);
                        self.told(said);
                        if let Some(open) = self.pages.last_mut() {
                            open.turn = turn;
                        }
                    }
                    TalkPick::Leave => {
                        self.pages.pop();
                        self.sound(Snd::Back);
                        return;
                    }
                }
                self.sound(Snd::Accept);
            }
            Page::Shop { who, selling: false } if !alt => self.buy(who, at),
            Page::Shop { selling: true, .. } => {
                let all = self.saleable();
                let ids: Vec<u32> = if alt { all.into_iter().filter(|id| self.save.is_junk(*id)).collect() } else { all.get(at).copied().into_iter().collect() };
                if ids.is_empty() {
                    self.sound(Snd::Deny);
                    return;
                }
                for id in ids {
                    self.save.earn(self.save.thing(id).map_or(0, |t| t.price() / 3));
                    self.save.pack.retain(|t| t.id != id);
                }
                self.sound(Snd::Gold);
            }
            Page::Forge if !alt => {
                let Some(id) = self.forgeable().get(at).copied() else { return };
                let gold = self.save.gold;
                if let Some(t) = self.save.pack.iter_mut().find(|t| t.id == id)
                    && let Some(price) = Self::forge_price(t).filter(|p| *p <= gold) {
                        t.plus += 1;
                        self.save.gold -= price;
                        self.sound(Snd::Perfect);
                        self.tally();
                        self.fx.push(Fx::Saved);
                    }
            }
            Page::Recast if !alt => {
                if let Some(id) = self.recastable().get(at).copied() {
                    self.recast(id);
                }
            }
            Page::Rope if !alt && at == self.ropes().len() && self.kept.is_some() => {
                self.pages.clear();
                self.go_back();
            }
            Page::Rope if !alt => {
                if let Some(floor) = self.ropes().get(at).copied() {
                    self.pages.clear();
                    let here = self.floor.find(|p| p == super::map::Prop::Well).map_or(self.body.at, |i| self.floor.props[i].at);
                    if !self.gathered(here, floor) {
                        return;
                    }
                    self.sound(Snd::Accept);
                    self.enter(floor);
                    self.fx.push(Fx::Saved);
                }
            }
            Page::Book(tab) => self.choose_in_book(tab, at, alt),
            Page::Event { event, prop } if !alt => self.pick_event(event, prop, at),
            Page::Boon(three) if !alt => {
                if let Some(boon) = three.get(at) {
                    self.pages.pop();
                    self.take_boon(*boon);
                }
            }
            Page::Riddle { riddle, prop, order } if !alt => {
                self.pages.pop();
                if let Some(answer) = order.get(at) {
                    self.answer(riddle, prop, *answer);
                }
            }
            Page::Free(who) if !alt => {
                self.pages.pop();
                if at == 0 {
                    self.free(who);
                }
            }
            Page::MaeChoice if !alt => {
                self.pages.pop();
                self.end_mae(at == 0);
            }
            Page::EndChoice if !alt => {
                self.pages.pop();
                self.end_story([Ending::Ring, Ending::Cut, Ending::Sing][at.min(2)]);
            }
            Page::Sleep if !alt => {
                self.pages.clear();
                if at == 0 {
                    self.sleep();
                }
            }
            Page::Pause if !alt => {
                let Some((_, what)) = self.pause_rows().into_iter().nth(at) else { return };
                // A run is not ended by one press.
                if self.is_sealed() && matches!(what, Pause::GiveUp | Pause::Leave(_)) && let Some(open) = self.pages.last_mut() && open.turn == 0 {
                    open.turn = 1;
                    return self.sound(Snd::Deny);
                }
                self.sound(Snd::Accept);
                match what {
                    Pause::On => {
                        self.pages.pop();
                    }
                    Pause::Pack => self.open_book(),
                    Pause::Friends => self.open(Page::Party),
                    Pause::Climb => {
                        self.pages.clear();
                        self.climb();
                    }
                    Pause::Return => {
                        self.pages.clear();
                        self.go_back();
                    }
                    Pause::GiveUp => {
                        self.pages.clear();
                        self.vigil_ends();
                    }
                    Pause::Goals => self.open(Page::Goals),
                    Pause::Mirror => self.open(Page::Mirror(0)),
                    Pause::Settings => self.settings = true,
                    Pause::Guide => self.guide = true,
                    Pause::Help => self.open(Page::Help),
                    Pause::Leave(to) => {
                        self.keep_body();
                        self.fx.push(Fx::Saved);
                        self.leave = Some(to);
                    }
                    Pause::Again => {
                        (self.place, self.kept) = (None, None);
                        self.save.begin_again();
                        let quest = Quest::Stair;
                        self.save.errands.push(super::save::Errand { quest, step: 0, count: 0, done: false });
                        self.pages.clear();
                        self.enter(0);
                        self.everyone(Self::restock);
                        self.fx.push(Fx::Saved);
                        self.tell("", story::OPENING, Then::Nothing);
                    }
                }
            }
            Page::Party if !alt => {
                let ask = self.party_rows().into_iter().nth(at).and_then(|(_, ask)| ask);
                if let Some(DoorAsk::Trade(id)) = ask {
                    self.sound(Snd::Accept);
                    return self.sit_down(id);
                }
                // Nobody is sent home by one press.
                if let Some(DoorAsk::SendHome(_)) = ask && let Some(open) = self.pages.last_mut() && open.turn == 0 {
                    open.turn = 1;
                    return self.sound(Snd::Deny);
                }
                if let Some(DoorAsk::Give(id)) = ask {
                    self.sound(Snd::Accept);
                    return self.open(Page::Give(id));
                }
                if let Some(DoorAsk::GoTo(id)) = ask {
                    if self.go_to(id) {
                        self.pages.clear();
                    } else {
                        self.sound(Snd::Deny);
                        self.door.word = "NOT WHILE SOMETHING IS NEAR ONE OF YOU.".into();
                        self.fx.push(Fx::Note("NOT WHILE SOMETHING IS NEAR ONE OF YOU.".into()));
                    }
                    return;
                }
                self.sound(if ask.is_some() { Snd::Accept } else { Snd::Deny });
                self.door_asks = ask;
            }
            Page::Trade(to) => self.at_the_table(to, at, alt),
            Page::SetOut if !alt => {
                let Some((_, what)) = self.set_out_rows().into_iter().nth(at) else { return };
                self.sound(Snd::Accept);
                match what {
                    SetOut::Begin => self.begin_vigil(),
                    SetOut::Night => {
                        self.open(Page::Nights);
                        let night = usize::from(self.night_of_vigil());
                        if let Some(open) = self.pages.last_mut() {
                            open.at = night;
                        }
                    }
                    SetOut::Goals => self.open(Page::Goals),
                    SetOut::Friends => self.open(Page::Party),
                    SetOut::NotYet => {
                        self.pages.pop();
                    }
                }
            }
            Page::Doors { from, three } if !alt => match three.get(at) {
                Some(door) => {
                    self.pages.pop();
                    self.go_through(from, *door);
                }
                None if at == HELD_OPEN => self.wager_more(),
                None => self.buy_round(),
            },
            Page::Nights if !alt => {
                self.pages.pop();
                self.choose_night(at);
            }
            Page::Tally { .. } if !alt => {
                self.pages.pop();
                self.sound(Snd::Accept);
            }
            Page::Give(to) if !alt => {
                if !self.others.iter().any(|o| o.id == to) {
                    self.pages.pop();
                    return self.sound(Snd::Deny);
                }
                if self.is_quiet(Some(to)) {
                    return;
                }
                let loot = if at == 0 {
                    if self.save.gold < PURSE {
                        return self.sound(Snd::Deny);
                    }
                    self.save.gold -= PURSE;
                    super::game::Loot::Gold(PURSE)
                } else {
                    let Some(i) = self.givable().get(at - 1).and_then(|id| self.save.pack.iter().position(|t| t.id == *id)) else { return };
                    let t = self.save.pack.remove(i);
                    super::game::Loot::Thing(t.what, t.tier, t.traits, t.named, t.plus)
                };
                self.give_to(to, loot);
                self.fx.push(Fx::Saved);
                self.sound(Snd::Accept);
            }
            Page::Fit(place) if !alt => self.choose_fit(place, at),
            Page::Rack if !alt => self.choose_peg(at),
            Page::Face(slot) if !alt => self.choose_face(slot, at),
            Page::Hold(id) if !alt => {
                let Some((_, to)) = self.hold_rows(id).into_iter().nth(at) else { return };
                let done = match to {
                    Some((set, off)) => self.save.hold(id, set, off),
                    None => {
                        self.save.off.iter_mut().filter(|o| **o == Some(id)).for_each(|o| *o = None);
                        true
                    }
                };
                self.sound(if done { Snd::Draw } else { Snd::Deny });
                if done {
                    self.pages.pop();
                    let to = self.cards(Tab::Arms).iter().position(|i| *i == id).unwrap_or(0);
                    if let Some(open) = self.pages.last_mut().filter(|o| o.page == Page::Book(Tab::Arms)) {
                        open.at = to;
                    }
                    self.body.string = 0;
                    self.tally();
                }
            }
            Page::Words if !alt => {
                self.pages.clear();
                self.call_out(at);
            }
            Page::Credits | Page::Help if !alt => {
                self.pages.pop();
            }
            _ => {}
        }
    }

    /// What a set is called: what is in each hand of it.
    fn set_name(&self, set: usize) -> String {
        let short = |id: Option<u32>| id.and_then(|id| self.save.thing(id)).map(|t| match t.what {
            What::Arm(w) => w.facts().name,
            What::Worn(_) | What::Piece(..) => "SHIELD",
            What::Held(h) => h.name(),
            What::Charm(_) => "",
        });
        let long = self.save.hands[set].and_then(|id| self.save.thing(id)).is_some_and(|t| matches!(t.what, What::Arm(w) if w.facts().two_hands));
        let mark = if usize::from(self.save.hand) % 2 == set { "NOW" } else { "THEN" };
        match (short(self.save.hands[set]), short(self.save.off[set]).filter(|_| !long)) {
            (Some(a), Some(b)) => format!("{mark}: {a} AND {b}"),
            (Some(a), None) => format!("{mark}: {a}, BOTH HANDS"),
            _ => format!("{mark}: NOTHING"),
        }
    }

    /// The places a thing can go: which set, and whether it is the other hand of it. The
    /// last takes it out again.
    fn hold_rows(&self, id: u32) -> Vec<(Row, Option<(usize, bool)>)> {
        let Some(t) = self.save.thing(id) else { return Vec::new() };
        let is = |i: Option<u32>| i.and_then(|i| self.save.thing(i));
        let mut rows = Vec::new();
        for set in 0..2 {
            let name = ["FIRST SET", "SECOND SET"][set];
            let main = is(self.save.hands[set]);
            if let What::Arm(w) = t.what {
                let hand = if w.facts().two_hands { "BOTH HANDS" } else { "RIGHT HAND" };
                rows.push((Row { right: main.map_or(String::new(), Thing::name), on: self.save.hands[set] == Some(id), ..row(format!("{name}, {hand}")) }, Some((set, false))));
            }
            if t.what.fits_off() {
                let long = main.is_some_and(|m| matches!(m.what, What::Arm(w) if w.facts().two_hands));
                let right = if long { "BOTH HANDS ARE FULL".into() } else { is(self.save.off[set]).map_or("NOTHING".into(), Thing::name) };
                rows.push((Row { right, off: long || self.save.hands[set] == Some(id), on: self.save.off[set] == Some(id), ..row(format!("{name}, LEFT HAND")) }, Some((set, true))));
            }
        }
        if self.save.off.contains(&Some(id)) {
            rows.push((row("TAKE IT OUT OF THE LEFT HAND"), None));
        }
        rows
    }

    fn pause_rows(&self) -> Vec<(Row, Pause)> {
        let mut rows = vec![(row("GO ON"), Pause::On), (row("PACK"), Pause::Pack), (row("FRIENDS"), Pause::Friends)];
        if self.vigil.is_some() {
            let met = self.save.vows.len();
            rows.push((Row { right: format!("{met} OF {}", vows::GOALS.len()), ..row("GOALS AND REWARDS") }, Pause::Goals));
            if self.is_sealed() && self.me == 0 {
                rows.push((row(if self.alone() { "GIVE UP, AND START AGAIN" } else { "GIVE UP, AND ALL START AGAIN" }), Pause::GiveUp));
            }
        } else if !self.in_town() {
            let why = self.stays();
            rows.push((Row { off: why.is_some(), right: if why.is_some() { "NOT NOW".into() } else { String::new() }, ..row("UP TO THE TOWN, KEEP THIS PLACE") }, Pause::Climb));
        } else {
            if let Some(f) = self.kept {
                rows.push((Row { tone: Tone::Gold, right: format!("FLOOR {}", regions::depth(f)), ..row("BACK DOWN TO WHERE YOU WERE") }, Pause::Return));
            }
            rows.push((row("THE MIRROR"), Pause::Mirror));
        }
        rows.extend([(row("SETTINGS"), Pause::Settings), (row("HOW TO PLAY"), Pause::Help), (row("THE GUIDE"), Pause::Guide)]);
        if self.save.ending.is_some() && self.me == 0 {
            rows.push((row("BEGIN AGAIN, AS STRONG AS YOU ARE"), Pause::Again));
        }
        let first = if self.is_sealed() { "ENDS YOUR VIGIL" } else { "SAVES FIRST" };
        rows.push((Row { right: first.into(), ..row("TO THE TITLE") }, Pause::Leave(Leave::Title)));
        rows.push((Row { right: first.into(), ..row(oz_shell::quit_label()) }, Pause::Leave(Leave::Game)));
        rows
    }

    fn set_out_rows(&self) -> Vec<(Row, SetOut)> {
        let mut rows = vec![(Row { tone: Tone::Gold, ..row(match self.many() { 1 => "BEGIN, ALONE".to_string(), n => format!("BEGIN, ALL {n} OF US") }) }, SetOut::Begin)];
        let night = vows::night(self.night_of_vigil());
        rows.push((Row { right: night.hard.into(), ..row("HOW HARD") }, SetOut::Night));
        rows.push((Row { right: format!("{} OF {}", self.save.vows.len(), vows::GOALS.len()), ..row("GOALS AND REWARDS") }, SetOut::Goals));
        rows.push((Row { right: if self.door.open { "THE DOOR IS OPEN".into() } else { String::new() }, ..row("WAIT FOR FRIENDS") }, SetOut::Friends));
        rows.push((row("NOT YET"), SetOut::NotYet));
        rows
    }

    fn party_rows(&self) -> Vec<(Row, Option<DoorAsk>)> {
        let mut rows = Vec::new();
        if !self.away {
            if self.is_sealed() {
                if self.door.open {
                    rows.push((row(if self.alone() { "SHUT THE DOOR" } else { "SHUT THE DOOR, AND ALL GO HOME" }), Some(DoorAsk::Shut)));
                } else {
                    rows.push((Row { tone: Tone::Dim, off: true, right: "TOO LATE NOW".into(), ..row("OPEN MY DOOR") }, None));
                }
            } else if self.door.open {
                if self.door.code.is_some() {
                    rows.push((row("COPY THE CODE"), Some(DoorAsk::CopyCode)));
                }
                if self.door.invite {
                    rows.push((row("COPY THE LONG INVITE"), Some(DoorAsk::CopyInvite)));
                    rows.push((row("PASTE WHAT THEY SENT BACK"), Some(DoorAsk::PasteReply)));
                }
                rows.push((row(if self.alone() { "SHUT THE DOOR" } else { "SHUT THE DOOR, AND ALL GO HOME" }), Some(DoorAsk::Shut)));
            } else {
                rows.push((Row { tone: Tone::Gold, right: "HOST".into(), ..row("OPEN MY DOOR") }, Some(DoorAsk::Open)));
            }
        }
        let mut all: Vec<(u8, &Save)> = std::iter::once((self.me, &self.save)).chain(self.others.iter().map(|o| (o.id, &o.save))).collect();
        all.sort_by_key(|(id, _)| *id);
        for (id, save) in all {
            let ping = self.door.pings.iter().find(|(who, _)| *who == id).map_or(String::new(), |(_, ms)| format!("  {ms} MS"));
            let right = format!("LEVEL {}{}{ping}", save.level, if id == 0 { "  HOST" } else { "" });
            let sends = !self.away && id != 0;
            rows.push((Row { text: if sends { format!("{}: SEND HOME", save.name) } else { save.name.clone() }, right, tone: Tone::Good, ..Row::default() }, sends.then_some(DoorAsk::SendHome(id))));
            if id != self.me {
                rows.push((row(format!("   GO TO {}", save.name)), Some(DoorAsk::GoTo(id))));
                let asked = self.asked() == Some(id);
                rows.push((Row { right: if asked { "WAITING FOR YOU".into() } else { String::new() }, tone: if asked { Tone::Gold } else { Tone::Plain }, ..row(format!("   TRADE WITH {}", save.name)) }, Some(DoorAsk::Trade(id))));
                rows.push((row(format!("   GIVE {} SOMETHING", save.name)), Some(DoorAsk::Give(id))));
            }
        }
        rows
    }

    /// The choice stays on what it was on when somebody comes or goes.
    fn keep_row(&mut self) {
        let Some(on) = self.pages.last().and_then(|o| o.on) else { return };
        let rows = self.party_rows();
        let Some(open) = self.pages.last_mut() else { return };
        if rows.get(open.at).is_none_or(|r| r.1 != Some(on)) {
            open.turn = 0;
            open.at = rows.iter().position(|r| r.1 == Some(on)).unwrap_or(0);
        }
    }

    /// Which friend a row of the page of friends is about.
    fn shown_friend(&self, at: usize) -> Option<&super::party::Soul> {
        let mut ids = self.ids();
        ids.sort_unstable();
        // Four rows for each friend and one for oneself, after whatever the door has to say.
        let mut n = self.party_rows().len() - self.others.len() * 4 - 1;
        for id in ids {
            let many = if id == self.me { 1 } else { 4 };
            if (n..n + many).contains(&at) {
                return self.others.iter().find(|o| o.id == id);
            }
            n += many;
        }
        None
    }

    fn told(&mut self, said: String) {
        if let Some(open) = self.pages.last_mut() {
            (open.said, open.t) = (said, 0.0);
        }
        self.sound(Snd::Talk);
    }

    fn buy(&mut self, who: Who, at: usize) {
        let Some(goods) = self.shelf(who).get(at).cloned() else { return };
        if goods.price > self.save.gold {
            self.sound(Snd::Deny);
            return;
        }
        match goods.sold {
            Sold::Use(thing) => {
                if self.save.stock(thing, 1) == 0 {
                    self.sound(Snd::Deny);
                    self.note("YOU CAN'T CARRY ANY MORE OF THOSE.");
                    return;
                }
            }
            Sold::Thing(what, tier, traits, named) => {
                self.save.gain(what, tier, traits, named);
                self.take_down(who, at);
            }
            Sold::Book(spell) => {
                self.learn_spell(spell);
                self.take_down(who, at);
            }
        }
        self.save.gold -= goods.price;
        self.sound(Snd::Buy);
    }

    fn take_down(&mut self, who: Who, at: usize) {
        if let Some((_, shelf)) = self.shelves.iter_mut().find(|(w, _)| *w == who) {
            shelf.remove(at);
        }
    }

    /// Puts what is chosen on the ground.
    fn drop_from_book(&mut self, tab: Tab, at: usize) {
        match tab {
            Tab::Arms | Tab::Worn | Tab::Charms => {
                if let Some(id) = self.cards(tab).get(at).copied() {
                    self.put_down(id);
                }
            }
            Tab::You => self.put_on_the_best(),
            Tab::Supplies => {
                self.put_down_use(Use::ALL[at.min(Use::ALL.len() - 1)]);
            }
            _ => {}
        }
    }

    fn choose_in_book(&mut self, tab: Tab, at: usize, alt: bool) {
        match tab {
            Tab::Tidy => self.tidy(at),
            Tab::You if alt => self.open_look(at),
            Tab::You => self.open_place(at),
            Tab::Arms | Tab::Worn | Tab::Charms => {
                let Some(id) = self.cards(tab).get(at).copied() else { return };
                if alt {
                    return self.junk_or_not(id);
                }
                if tab == Tab::Arms {
                    if let Some(t) = self.save.pack.iter_mut().find(|t| t.id == id) {
                        t.fresh = false;
                    }
                    self.sound(Snd::Accept);
                    self.open(Page::Hold(id));
                    return;
                }
                self.save.wear(id);
                if let Some(t) = self.save.pack.iter_mut().find(|t| t.id == id) {
                    t.fresh = false;
                }
                // The choice stays on what was chosen, wherever it went.
                let to = self.cards(tab).iter().position(|i| *i == id).unwrap_or(at);
                if let Some(open) = self.pages.last_mut() {
                    open.at = to;
                }
                self.tally();
                self.sound(Snd::Accept);
            }
            Tab::Supplies => {
                let thing = Use::ALL[at.min(Use::ALL.len() - 1)];
                if alt {
                    if self.save.count(thing) > 0 {
                        if matches!(thing, Use::Firepot | Use::Saltbag | Use::Bellcord | Use::Portal) {
                            self.pages.clear();
                        }
                        self.swallow(thing);
                    } else {
                        self.sound(Snd::Deny);
                    }
                } else {
                    self.save.ready_use = thing as u8;
                    self.sound(Snd::Accept);
                }
            }
            Tab::Spells => {
                let Some(spell) = self.save.spells.get(at).copied() else { return };
                let ready = &mut self.save.ready;
                if let Some(i) = ready.iter().position(|s| *s == spell) {
                    if ready.len() > 1 {
                        ready.remove(i);
                    }
                } else {
                    if ready.len() >= SPELLS_READY {
                        ready.remove(0);
                    }
                    ready.push(spell);
                }
                self.save.ready_at = self.save.ready_at.min(self.save.ready.len() as u8 - 1);
                self.sound(Snd::Accept);
            }
            Tab::Skills if alt => {
                let price = self.unlearn_price();
                let spent: u32 = self.save.skills.iter().map(|n| u32::from(*n)).sum();
                let calm = self.in_town() || self.in_camp();
                if !calm || self.save.gold < price || spent == 0 {
                    self.note(if !calm { "THAT IS FOR THE TOWN, WITH A NIGHT TO THINK.".to_string() } else if spent == 0 { "THERE IS NOTHING TO UNLEARN.".into() } else { format!("IT TAKES {price} GOLD.") });
                    return self.sound(Snd::Deny);
                }
                // Asked twice, so that a thumb cannot do it.
                let Some(open) = self.pages.last_mut() else { return };
                if open.turn == 0 {
                    open.turn = 1;
                    return self.sound(Snd::Move);
                }
                open.turn = 0;
                self.save.gold -= price;
                self.save.points += spent;
                self.save.skills.fill(0);
                self.tally();
                self.sound(Snd::Learn);
                self.fx.push(Fx::Saved);
            }
            Tab::Skills => {
                if self.save.learn_skill(at) {
                    self.tally();
                    self.sound(Snd::Learn);
                    let s = &SKILLS[at.min(SKILLS.len() - 1)];
                    self.fx.push(Fx::Rumble(0.5, 0.9, 0.3));
                    self.fx.push(Fx::Learned(at));
                    self.fx.push(Fx::Banner(s.name.into(), s.perks.first().map_or(String::new(), |(p, n)| p.text(*n))));
                    if s.perks.iter().any(|(p, _)| *p == Perk::Company) {
                        self.meet_company();
                    }
                } else {
                    self.sound(Snd::Deny);
                }
            }
            _ => {}
        }
    }

    fn unlearn_price(&self) -> u32 {
        self.save.level * 15
    }

    /// The step of the story being followed, for the corner of the view.
    pub fn follows(&self) -> Option<String> {
        if self.vigil.is_none() && let Some(line) = self.way_says() {
            return Some(line);
        }
        if self.vigil.is_some() {
            return self.vigil_says();
        }
        if self.stands() && let Some(line) = self.dread_says() {
            return Some(line);
        }
        if self.save.met.is_empty() {
            return Some("SPEAK WITH HESK, BY THE WELL.".into());
        }
        self.dread_says().or_else(|| self.save.step_of(Quest::Stair).map(|s| s.ask.to_string()))
    }

    /// Whether anyone in town has something new to ask.
    pub fn wants(&self, who: Who) -> bool {
        if self.vigil.is_some() {
            return false;
        }
        !self.offers(who).is_empty() || !self.save.met.contains(&who) && who == Who::Hesk || self.save.act() != Act::Stair && self.save.errands.iter().any(|e| !e.done && self.save.step_of(e.quest).is_some_and(|s| s.goal == Goal::Talk(who)))
            || self.save.errands.iter().any(|e| !e.done && match self.save.step_of(e.quest) { Some(s) => s.goal == Goal::Talk(who), None => e.quest.facts().giver == who })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Service {
    Buy,
    Sell,
    Forge,
    Recast,
    Rope,
    Sleep,
}

/// Everything there is to win on a vigil, and what for.
fn view_goals(at: usize, has: &dyn Fn(u8) -> bool, v: &mut View) {
    v.title = "GOALS AND REWARDS".into();
    v.text = format!("{} OF {}. EACH IS WON ONCE, AND KEPT.", (0..vows::GOALS.len() as u8).filter(|i| has(*i)).count(), vows::GOALS.len());
    for (i, g) in vows::GOALS.iter().enumerate() {
        let met = has(i as u8);
        let tone = if matches!(g.gives, Prize::Thing(_)) { Tone::Rare(4) } else { Tone::Plain };
        v.rows.push(Row { on: met, tone: if met { tone } else { Tone::Dim }, right: if met { "WON".into() } else { vows::night(g.night).hard.into() }, ..row(g.name()) });
    }
    let i = at.min(vows::GOALS.len() - 1);
    let g = &vows::GOALS[i];
    v.detail = vec![(g.name(), Tone::Gold), (g.text(), if has(i as u8) { Tone::Good } else { Tone::Plain }), (String::new(), Tone::Plain)];
    if let Prize::Thing(n) = g.gives {
        let named = &gear::NAMED[usize::from(n)];
        let kind = match named.what {
            What::Arm(w) => w.facts().name,
            What::Held(h) => h.name(),
            What::Worn(slot) | What::Piece(_, slot) => slot.name(),
            What::Charm(_) => "CHARM",
        };
        v.detail.push((kind.into(), Tone::Dim));
        v.detail.extend(named.perks.iter().map(|(p, n)| (p.text(*n), Tone::Good)));
        v.detail.push((named.tale.into(), Tone::Dim));
        v.detail.push((String::new(), Tone::Plain));
    }
    v.detail.push((g.use_of().into(), Tone::Plain));
    v.hint = "(B) BACK".into();
}

/// What can be done at the stair of a vigil before it begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SetOut {
    Begin,
    Night,
    Goals,
    Friends,
    NotYet,
}

enum TalkPick {
    Restock(u32),
    Barrel(u32),
    Favour(usize),
    Quest(Quest),
    Service(Service),
    Talk,
    Leave,
}

/// What a work does, in numbers, when its harm is multiplied by so much.
pub fn work_says(work: crate::data::magic::Work, might: f32) -> String {
    use crate::data::magic::Work;
    let harm = |h: f32| format!("{:.0} HARM", h * might);
    match work {
        Work::Bolt { harm: h, count, blast, .. } => format!("{}{}{}", harm(h), if count > 1 { format!(" EACH, {count} OF THEM") } else { String::new() }, if blast > 0.0 { ", AND TO ALL AROUND" } else { "" }),
        Work::Nova { harm: h, radius, .. } => format!("{} TO ALL WITHIN {radius:.0} M", harm(h)),
        Work::Cone { harm: h, reach, .. } => format!("{} TO ALL AHEAD WITHIN {reach:.0} M", harm(h)),
        Work::Chain { harm: h, leaps } => format!("{}, LEAPS {leaps} TIMES", harm(h)),
        Work::Heal(p) => format!("HEALS {:.0}% OF ALL LIFE", p * 100.0),
        Work::Share(p) => format!("HEALS {:.0}% OF ALL LIFE, YOURS AND EVERY FRIEND'S NEAR", p * 100.0),
        Work::Balm(p) => format!("HEALS {:.0}% OF ALL LIFE OVER TEN SECONDS", p * 100.0),
        Work::Ward(h) => format!("STOPS {:.0} HARM", h * might),
        Work::Drain { harm: h, share } => format!("{}, {:.0}% OF IT YOURS", harm(h), share * 100.0),
        Work::Field { harm: h, secs, .. } => format!("{} EACH HALF SECOND, FOR {secs:.0} S", harm(h)),
        Work::Blink(m) => format!("{m:.0} M, THROUGH ANYTHING BUT WALLS"),
        Work::Fury { might, secs } => format!("+{might:.0}% HARM FOR {secs:.0} S"),
        Work::Slow { share, secs } => format!("ALL NEAR AT {:.0}% SPEED FOR {secs:.0} S", share * 100.0),
        Work::Friend { secs } => format!("FIGHTS BESIDE YOU FOR {secs:.0} S"),
        Work::Pull(m) => format!("PULLS ALL AHEAD WITHIN {m:.0} M"),
        Work::Unseen(secs) => format!("UNSEEN FOR {secs:.0} S"),
        Work::Sight => "SHOWS THE FLOOR, AND WALLS THAT ARE NOT WALLS".into(),
        Work::Rush { harm: h, reach, .. } => format!("{} TO ALL IN THE WAY, FOR {reach:.0} M", harm(h)),
        Work::Raise(m) => format!("FRIENDS DOWN WITHIN {m:.0} M GET UP"),
        Work::Taunt { reach, secs } => format!("ALL WITHIN {reach:.0} M COME FOR YOU, FOR {secs:.0} S"),
        Work::Pay(share) => format!("COSTS {:.0}% OF WHAT LIFE YOU HAVE", share * 100.0),
        Work::Chance(works) => works.iter().map(|w| work_says(*w, might)).collect::<Vec<_>>().join(", OR "),
    }
}

fn spell_detail(game: &Game, s: Spell) -> Vec<(String, Tone)> {
    let f = s.facts();
    let work = work_says(f.work, game.spell_harm(1.0));
    vec![(f.name.into(), Tone::Gold), (format!("{:.0} SPIRIT", game.spell_cost(s)), Tone::Plain), (work, Tone::Good), (f.about.into(), Tone::Dim)]
}

/// The pages of help: what there is on the left, and the one that is looked at.
fn help(v: &mut View, at: usize) {
    v.title = "HOW TO PLAY".into();
    v.rows = HELP.iter().map(|t| row(t.name)).collect();
    let topic = &HELP[at.min(HELP.len() - 1)];
    v.detail = vec![(topic.name.into(), Tone::Gold)];
    for (text, how) in topic.lines {
        v.detail.push((String::new(), Tone::Plain));
        v.detail.push(((*text).into(), match how { How::Plain => Tone::Plain, How::Do => Tone::Gold, How::Good => Tone::Good, How::Bad => Tone::Bad, How::Dim => Tone::Dim }));
    }
    v.hint = "UP DOWN ANOTHER PAGE   (B) BACK".into();
}

// ---- before the game ---------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrontPage {
    Title,
    Help,
    Slots,
    Erase(usize),
    People,
    Calling,
    /// What one looks like.
    Looks,
    Name,
    /// With friends: open one's own door, or knock at another.
    Friends,
    /// The endless vigil: alone, or with whom.
    Vigil,
    /// What there is to win on it.
    Goals,
    /// Whose door: a code, or one of those in the same house.
    Door,
    Knocking,
    /// It did not open, or it shut again.
    Shut,
}

/// What the pause page can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pause {
    On,
    Pack,
    Friends,
    Climb,
    Return,
    Mirror,
    Settings,
    Help,
    /// The magazine with everything in it.
    Guide,
    Again,
    GiveUp,
    Goals,
    Leave(Leave),
}

/// Where someone goes who leaves the evening.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    /// To the title.
    Title,
    /// Out of the game: to the shelf with all of them, where there is one.
    Game,
}

/// The rows of one side of the mirror.
fn mirror(looks: &Looks, part: usize, at: usize, v: &mut View) {
    let part = part % Part::ALL.len();
    v.tabs = Part::ALL.iter().map(|p| p.name()).collect();
    v.tab = part;
    v.shape = Shape::Mirror;
    v.rows = Knob::ALL.iter().filter(|k| k.part() as usize == part).map(|k| Row { right: looks.says(*k), dial: Some(match k.sort() { Sort::Much => Dial::Much(looks.get(*k)), Sort::Ink(_) => Dial::Ink(looks.ink(*k)), Sort::Kind(_) => Dial::Kind }), ..row(k.name()) }).collect();
    v.rows.push(row("SOMEBODY ELSE ENTIRELY"));
    v.rows.push(Row { tone: Tone::Gold, ..row("THAT IS ME") });
    v.at = at.min(v.rows.len() - 1);
    v.hint = "LEFT AND RIGHT CHANGE IT   (LB)(RB) TURN THE PAGE   (X) CHANCE   (B) BACK".into();
}

/// Turns what is chosen there. True once they are content.
fn at_mirror(looks: &mut Looks, part: usize, at: usize, input: &MenuInput, rng: &mut Rng) -> (bool, Option<Snd>) {
    let knobs: Vec<Knob> = Knob::ALL.into_iter().filter(|k| k.part() as usize == part % Part::ALL.len()).collect();
    let press = input.accept || input.click;
    if let Some(k) = knobs.get(at) {
        let by = input.step.map_or(0, |s| s.0) + i32::from(press);
        if input.alt {
            looks.put(*k, rng.range(0.0, f32::from(k.sort().many()) - 0.001) as u8);
        } else if by != 0 {
            let was = looks.get(*k);
            looks.turn(*k, by);
            if press && looks.get(*k) == was {
                looks.put(*k, 0);
            }
        }
        return (false, (by != 0 || input.alt).then_some(Snd::Move));
    }
    if at == knobs.len() && (press || input.alt) {
        *looks = Looks::anybody(rng);
        return (false, Some(Snd::Accept));
    }
    (press, press.then_some(Snd::Accept))
}

/// Who the evening is with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum With {
    #[default]
    Nobody,
    /// They come here.
    Host,
    /// One goes to them.
    Guest,
}

#[derive(Clone, Debug, PartialEq)]
pub enum FrontDoes {
    Play(usize, Box<Save>, With),
    /// The endless vigil: alone, or with one's own door open.
    Vigil(usize, Box<Save>, With),
    /// Knock at that door: a code, an invite or an address.
    Knock(usize, Box<Save>, String),
    Paste,
    Copy,
    /// Walk away from it.
    Leave,
    Erase(usize),
    Settings,
    /// Open the magazine with everything in it.
    Guide,
    Quit,
}

/// The title, the three delvers, and making a new one.
pub struct Front {
    pub page: FrontPage,
    pub at: usize,
    pub t: f32,
    pub slots: [Option<Save>; SLOTS],
    pub slot: usize,
    pub people: usize,
    pub calling: usize,
    pub name: String,
    pub looks: Looks,
    /// Which side of the mirror.
    pub part: usize,
    pub with: With,
    /// They are on their way to a vigil, and not into the story.
    pub vigil: bool,
    /// The delver who knocks.
    pub who: Option<Box<Save>>,
    pub code: [Option<char>; 6],
    /// Which letter is being turned, if any is.
    pub turning: Option<usize>,
    pub cursor: usize,
    /// Doors in the same house: whose, how many are in, and where.
    pub doors: Vec<(String, u8, String)>,
    /// How knocking goes, or why it stopped.
    pub word: String,
    pub reply: bool,
    pub last: String,
}

/// What a code is made of.
const LETTERS: &str = "ABCDEFGHJKMNPQRSTUVWXYZ23456789";

const NAMES: [&str; 14] = ["ROWAN", "ASH", "PERRIN", "SABLE", "MARLOW", "WYNN", "TARN", "LARK", "EMBER", "QUILL", "BRIAR", "SORREL", "FENN", "HOLLIS"];

impl Front {
    /// Whoever is on this page, to be shown standing there.
    pub fn figure(&self) -> Option<Save> {
        match self.page {
            FrontPage::Slots => self.slots.get(self.at)?.clone(),
            FrontPage::Looks | FrontPage::Name => {
                let mut save = Save::new("", self.people as u8, self.calling as u8, 1);
                save.looks = self.looks;
                Some(save)
            }
            _ => None,
        }
    }

    pub fn new(slots: [Option<Save>; SLOTS]) -> Self {
        Self { page: FrontPage::Title, at: 0, t: 0.0, slots, slot: 0, people: 0, calling: 0, name: String::new(), looks: Looks::default(), part: 0, with: With::Nobody, vigil: false, who: None, code: [None; 6], turning: None, cursor: 0, doors: Vec::new(), word: String::new(), reply: false, last: String::new() }
    }

    fn go(&mut self, page: FrontPage, at: usize) {
        (self.page, self.at, self.t) = (page, at, 0.0);
    }

    pub fn view(&self) -> View {
        let mut v = View { at: self.at, hint: "(A) CHOOSE   (B) BACK".into(), ..View::default() };
        match self.page {
            FrontPage::Title => {
                v.title = "HUSH".into();
                v.rows = ["PLAY", "PLAY WITH FRIENDS", "THE ENDLESS VIGIL", "HOW TO PLAY", "THE GUIDE", "SETTINGS", oz_shell::quit_label()].map(row).to_vec();
                v.hint = "(A) CHOOSE".into();
            }
            FrontPage::Help => help(&mut v, self.at),
            FrontPage::Friends => {
                v.title = "NOBODY SHOULD GO DOWN ALONE".into();
                v.rows = vec![Row { right: "HOST".into(), ..row("OPEN MY DOOR") }, Row { right: "JOIN".into(), ..row("KNOCK ON A FRIEND'S DOOR") }];
                v.detail = if self.at == 0 {
                    vec![("YOUR NIGHT".into(), Tone::Gold), ("YOU GET A CODE. UP TO THREE FRIENDS TYPE IT AND COME IN, NOW OR LATER.".into(), Tone::Plain), ("IT IS YOUR STORY AND YOUR STAIR.".into(), Tone::Dim)]
                } else {
                    vec![("THEIR NIGHT".into(), Tone::Gold), ("BRING YOUR OWN DELVER. WHAT YOU FIND IS YOURS TO KEEP.".into(), Tone::Plain), ("YOUR OWN STORY WAITS WHERE YOU LEFT IT.".into(), Tone::Dim)]
                };
            }
            FrontPage::Vigil => {
                v.title = "THE ENDLESS VIGIL".into();
                v.rows = vec![row("GO DOWN ALONE"), Row { right: "HOST".into(), ..row("OPEN MY DOOR") }, Row { right: "JOIN".into(), ..row("KNOCK ON A FRIEND'S DOOR") }, row("GOALS AND REWARDS")];
                v.detail = vec![
                    ("HOW DEEP CAN YOU GET?".into(), Tone::Gold), ("LEVEL AFTER LEVEL OF FIGHTING, EACH HARDER THAN THE LAST. BETWEEN THEM, A CAMP TO SPEND YOUR GOLD IN.".into(), Tone::Plain),
                    ("YOU START WITH NOTHING EACH TIME. WHEN ALL OF YOU HAVE FALLEN, IT IS OVER. WHAT YOU WIN FOR MEETING GOALS IS YOURS FOR GOOD.".into(), Tone::Plain),
                    (["YOU CAN STILL OPEN YOUR DOOR IN THE FIRST CAMP.", "YOU GET A CODE. UP TO THREE FRIENDS COME IN, AND THEN YOU BEGIN. NOBODY CAN JOIN AFTER THAT.", "GET THERE BEFORE THEY BEGIN. NOBODY CAN JOIN AFTER THAT.", "WEAPONS, ARMOUR AND DYES THERE IS NO OTHER WAY TO GET, AND A BETTER START NEXT TIME."][self.at.min(3)].into(), Tone::Dim),
                ];
            }
            // Whoever of those on this machine has met one shows that it can be done.
            FrontPage::Goals => view_goals(self.at, &|i| self.slots.iter().flatten().any(|s| s.vows.contains(&i)), &mut v),
            FrontPage::Door => {
                v.title = "WHOSE DOOR?".into();
                let code: String = self.code.iter().enumerate().flat_map(|(i, c)| {
                    let c = c.unwrap_or('_');
                    let shown = if self.turning == Some(i) { format!("[{c}]") } else { format!(" {c} ") };
                    if i == 3 { format!(" -{shown}") } else { shown }.chars().collect::<Vec<_>>()
                }).collect();
                v.rows = vec![Row { text: "CODE".into(), right: code, tone: Tone::Gold, ..Row::default() }, Row { off: self.code.iter().any(Option::is_none), ..row("KNOCK") }, row("PASTE A CODE OR AN INVITE")];
                for (name, many, _) in &self.doors {
                    v.rows.push(Row { text: format!("{name}'S NIGHT"), right: format!("{many} OF 4, IN THIS HOUSE"), tone: Tone::Good, off: *many >= 4, ..Row::default() });
                }
                v.detail = vec![("SIX LETTERS".into(), Tone::Gold), ("THEIR GAME SHOWS THEM UNDER PAUSE, FRIENDS.".into(), Tone::Plain), (if self.doors.is_empty() { "DOORS ON THE SAME HOME NETWORK SHOW UP HERE BY THEMSELVES. NONE YET.".into() } else { String::new() }, Tone::Dim)];
                v.hint = if self.turning.is_some() { "UP AND DOWN TURN IT, LEFT AND RIGHT MOVE   (A) DONE".into() } else { "TYPE IT, OR (A) TO TURN THE LETTERS   (B) BACK".into() };
            }
            FrontPage::Knocking => {
                v.title = "AT THE DOOR".into();
                v.shape = Shape::Speech;
                v.text.clone_from(&self.word);
                if self.reply {
                    v.text = "YOUR ROUTERS WANT TO BE INTRODUCED. SEND THIS REPLY BACK TO THEM, AND THEY PASTE IT UNDER PAUSE, FRIENDS.".into();
                    v.rows.push(row("COPY THE REPLY"));
                }
                v.rows.push(row("NEVER MIND"));
                v.hint = "(B) NEVER MIND".into();
            }
            FrontPage::Shut => {
                v.title = "THE DOOR IS SHUT".into();
                v.shape = Shape::Speech;
                v.text.clone_from(&self.word);
                v.rows = vec![row("KNOCK AGAIN"), row("GO HOME")];
            }
            FrontPage::Slots => {
                v.title = match self.with { With::Guest => "WHO GOES WITH THEM?", With::Host => "WHOSE NIGHT IS IT?", With::Nobody => "WHO GOES DOWN?" }.into();
                for s in &self.slots {
                    v.rows.push(match s {
                        Some(s) => Row { text: s.name.clone(), right: if !self.vigil { format!("LEVEL {}  FLOOR {}", s.level, s.deepest) } else if s.best_of_vigils() == 0 { "NEVER BEEN".into() } else { format!("BEST: LEVEL {}", s.best_of_vigils()) }, tone: Tone::Gold, ..Row::default() },
                        None => Row { text: "SOMEONE NEW".into(), tone: Tone::Dim, ..Row::default() },
                    });
                }
                if let Some(Some(s)) = self.slots.get(self.at) {
                    v.detail = vec![
                        (s.name.clone(), Tone::Gold), (format!("{} {}", s.people().name, s.calling().name), Tone::Plain), (format!("{} GOLD", s.gold), Tone::Dim),
                        (format!("{} OF 9 BELLS", s.bells.len()), Tone::Dim), (format!("CARRIED UP {} TIMES", s.falls), Tone::Dim),
                        (format!("{} H {:02} M", (s.played / 3600.0) as u32, (s.played / 60.0) as u32 % 60), Tone::Dim),
                    ];
                    v.hint = "(A) CHOOSE   (X) FORGET THEM   (B) BACK".into();
                }
            }
            FrontPage::Erase(i) => {
                let name = self.slots[i].as_ref().map_or("", |s| s.name.as_str());
                v.shape = Shape::Speech;
                (v.title, v.text) = (format!("FORGET {name}?"), "NOBODY WILL REMEMBER THEM. IT HAS HAPPENED BEFORE.".into());
                v.rows = vec![row("NO. KEEP THEM."), Row { tone: Tone::Bad, ..row("FORGET THEM.") }];
            }
            FrontPage::People => {
                v.title = "WHAT ARE YOU?".into();
                v.rows = PEOPLES.iter().map(|p| row(p.name)).collect();
                let p = &PEOPLES[self.at.min(PEOPLES.len() - 1)];
                v.detail = vec![(p.name.into(), Tone::Gold), (p.about.into(), Tone::Plain)];
                v.detail.extend(p.perks.iter().map(|(k, n)| (k.text(*n), if *n < 0 { Tone::Bad } else { Tone::Good })));
            }
            FrontPage::Calling => {
                v.title = "WHAT DO YOU DO?".into();
                v.rows = CALLINGS.iter().map(|c| row(c.name)).collect();
                let c = &CALLINGS[self.at.min(CALLINGS.len() - 1)];
                v.detail = vec![(c.name.into(), Tone::Gold), (c.about.into(), Tone::Plain)];
                v.detail.extend(c.perks.iter().map(|(k, n)| (k.text(*n), if *n < 0 { Tone::Bad } else { Tone::Good })));
                v.detail.push((format!("{} AND {}", c.arms[0].facts().name, c.arms[1].facts().name), Tone::Dim));
                v.detail.push((c.spells.iter().map(|s| s.facts().name).collect::<Vec<_>>().join(", "), Tone::Dim));
                v.detail.push((format!("LEARNS {} FIRST", c.branch.name()), Tone::Dim));
                v.detail.extend([(format!("ART: {}", c.art.name), Tone::Gold), (c.art.about.into(), Tone::Plain)]);
            }
            FrontPage::Looks => {
                v.title = "THE MIRROR".into();
                mirror(&self.looks, self.part, self.at, &mut v);
            }
            FrontPage::Name => {
                v.title = "WHAT WILL HESK WRITE DOWN?".into();
                v.text.clone_from(&self.name);
                v.rows = vec![Row { tone: Tone::Gold, ..row("GO DOWN") }, row("ANOTHER NAME")];
                v.hint = "TYPE A NAME, OR (A) CHOOSE   (B) BACK".into();
            }
        }
        v.figure = self.figure().is_some();
        v
    }

    /// Somebody was chosen or made: in they go, or on to whose door it is.
    fn chosen(&mut self, save: Save, sound: Snd) -> (Option<FrontDoes>, Option<Snd>) {
        if self.with == With::Guest {
            self.who = Some(Box::new(save));
            (self.cursor, self.turning) = (0, None);
            self.go(FrontPage::Door, 0);
            return (None, Some(sound));
        }
        let save = Box::new(save);
        (Some(if self.vigil { FrontDoes::Vigil(self.slot, save, self.with) } else { FrontDoes::Play(self.slot, save, self.with) }), Some(sound))
    }

    /// Goes and knocks.
    pub fn knock(&mut self, to: String) -> (Option<FrontDoes>, Option<Snd>) {
        let Some(save) = self.who.clone() else { return (None, Some(Snd::Deny)) };
        (self.word, self.reply) = ("LOOKING FOR THAT DOOR...".into(), false);
        self.last.clone_from(&to);
        self.go(FrontPage::Knocking, 0);
        (Some(FrontDoes::Knock(self.slot, save, to)), Some(Snd::Accept))
    }

    /// What was pasted: a code fills the letters in, anything longer is a door by itself.
    pub fn pasted(&mut self, text: &str) -> (Option<FrontDoes>, Option<Snd>) {
        let plain: Vec<char> = text.chars().map(|c| c.to_ascii_uppercase()).filter(|c| !c.is_whitespace() && *c != '-').collect();
        if plain.len() == 6 && plain.iter().all(|c| LETTERS.contains(*c)) {
            for (to, c) in self.code.iter_mut().zip(plain) {
                *to = Some(c);
            }
            (self.at, self.cursor) = (1, 6);
            return (None, Some(Snd::Accept));
        }
        if text.trim().len() > 6 { self.knock(text.trim().into()) } else { (None, Some(Snd::Deny)) }
    }

    pub fn shut(&mut self, why: String) {
        self.word = why;
        self.go(FrontPage::Shut, 0);
    }

    /// `seed` is only used for someone new.
    pub fn step(&mut self, input: &MenuInput, typed: &str, erase: bool, seed: u64) -> (Option<FrontDoes>, Option<Snd>) {
        self.t += STEP;
        let view = self.view();
        let mut sound = None;
        if self.page == FrontPage::Door {
            for c in typed.chars().map(|c| c.to_ascii_uppercase()).filter(|c| LETTERS.contains(*c)) {
                self.code[self.cursor.min(5)] = Some(c);
                (self.cursor, self.turning) = ((self.cursor + 1).min(6), None);
                self.at = usize::from(self.cursor == 6);
                sound = Some(Snd::Move);
            }
            if erase {
                self.cursor = self.cursor.min(6).saturating_sub(1);
                (self.code[self.cursor], self.at) = (None, 0);
            }
            if let Some(i) = self.turning {
                let all: Vec<char> = LETTERS.chars().collect();
                if let Some((x, y)) = input.step {
                    let i = (i as i32 + x).clamp(0, 5) as usize;
                    let now = self.code[i].and_then(|c| all.iter().position(|l| *l == c));
                    self.code[i] = Some(all[match now {
                        Some(n) => (n as i32 - y).rem_euclid(all.len() as i32) as usize,
                        None => 0,
                    }]);
                    (self.turning, self.cursor) = (Some(i), i);
                    sound = Some(Snd::Move);
                }
                if input.accept || input.back || input.click {
                    (self.turning, self.cursor) = (None, 6);
                    self.at = usize::from(self.code.iter().all(Option::is_some));
                    return (None, Some(Snd::Accept));
                }
                return (None, sound);
            }
        }
        if let Some(step) = input.step {
            self.at = roam(self.at, view.rows.len(), 1, step);
            sound = Some(Snd::Move);
        }
        if let Some(point) = input.point.filter(|p| *p < view.rows.len()) {
            self.at = point;
        }
        if self.page == FrontPage::Name {
            for c in typed.chars().map(|c| c.to_ascii_uppercase()).filter(|c| c.is_ascii_alphanumeric() || " '-".contains(*c)) {
                if self.name.len() < 14 {
                    self.name.push(c);
                }
            }
            if erase {
                self.name.pop();
            }
        }
        if self.page == FrontPage::Looks && !input.back {
            if input.tab != 0 {
                self.part = (self.part as i32 + input.tab).rem_euclid(Part::ALL.len() as i32) as usize;
                self.at = 0;
                return (None, Some(Snd::Move));
            }
            let (done, heard) = at_mirror(&mut self.looks, self.part, self.at, input, &mut Rng::new(seed ^ u64::from(self.t.to_bits())));
            if done {
                self.go(FrontPage::Name, 0);
            }
            return (None, heard.or(sound));
        }
        if input.back {
            match self.page {
                FrontPage::Title => return (None, None),
                FrontPage::Slots if self.vigil => self.go(FrontPage::Vigil, [With::Nobody, With::Host, With::Guest].iter().position(|w| *w == self.with).unwrap_or(0)),
                FrontPage::Slots if self.with != With::Nobody => self.go(FrontPage::Friends, usize::from(self.with == With::Guest)),
                FrontPage::Slots => self.go(FrontPage::Title, 0),
                FrontPage::Friends => self.go(FrontPage::Title, 1),
                FrontPage::Vigil => self.go(FrontPage::Title, 2),
                FrontPage::Goals => self.go(FrontPage::Vigil, 3),
                FrontPage::Help => self.go(FrontPage::Title, 3),
                FrontPage::Door => self.go(FrontPage::Slots, self.slot),
                FrontPage::Shut => self.go(FrontPage::Door, 0),
                FrontPage::Knocking => {
                    self.go(FrontPage::Door, 0);
                    return (Some(FrontDoes::Leave), Some(Snd::Back));
                }
                FrontPage::Erase(i) => self.go(FrontPage::Slots, i),
                FrontPage::People => self.go(FrontPage::Slots, self.slot),
                FrontPage::Calling => self.go(FrontPage::People, self.people),
                FrontPage::Looks => self.go(FrontPage::Calling, self.calling),
                FrontPage::Name => self.go(FrontPage::Looks, 0),
            }
            return (None, Some(Snd::Back));
        }
        if input.alt && self.page == FrontPage::Slots && self.slots.get(self.at).is_some_and(Option::is_some) {
            self.go(FrontPage::Erase(self.at), 0);
            return (None, Some(Snd::Accept));
        }
        if !(input.accept || input.click) {
            return (None, sound);
        }
        let at = self.at;
        match self.page {
            FrontPage::Title => match at {
                0..=2 => {
                    (self.with, self.vigil) = (With::Nobody, at == 2);
                    self.go([FrontPage::Slots, FrontPage::Friends, FrontPage::Vigil][at], 0);
                }
                3 => self.go(FrontPage::Help, 0),
                4 => return (Some(FrontDoes::Guide), Some(Snd::Page)),
                5 => return (Some(FrontDoes::Settings), Some(Snd::Accept)),
                _ => return (Some(FrontDoes::Quit), None),
            },
            FrontPage::Help => {}
            FrontPage::Friends => {
                self.with = [With::Host, With::Guest][at.min(1)];
                self.go(FrontPage::Slots, 0);
            }
            FrontPage::Goals => {}
            FrontPage::Vigil if at == 3 => self.go(FrontPage::Goals, 0),
            FrontPage::Vigil => {
                self.with = [With::Nobody, With::Host, With::Guest][at.min(2)];
                self.go(FrontPage::Slots, 0);
            }
            FrontPage::Door => match at {
                0 => {
                    self.turning = Some(0);
                    self.code[0] = self.code[0].or(Some('A'));
                }
                1 => return self.knock(self.code.iter().flatten().collect()),
                2 => return (Some(FrontDoes::Paste), None),
                n => {
                    if let Some((_, _, to)) = self.doors.get(n - 3).cloned() {
                        return self.knock(to);
                    }
                }
            },
            FrontPage::Knocking if self.reply && at == 0 => return (Some(FrontDoes::Copy), Some(Snd::Accept)),
            FrontPage::Knocking => {
                self.go(FrontPage::Door, 0);
                return (Some(FrontDoes::Leave), Some(Snd::Back));
            }
            FrontPage::Shut if at == 0 => return self.knock(self.last.clone()),
            FrontPage::Shut => self.go(FrontPage::Title, 0),
            FrontPage::Slots => {
                self.slot = at;
                match self.slots.get(at) {
                    Some(Some(save)) => {
                        let save = save.clone();
                        return self.chosen(save, Snd::Accept);
                    }
                    _ => self.go(FrontPage::People, 0),
                }
            }
            FrontPage::Erase(i) => {
                self.go(FrontPage::Slots, i);
                if at == 1 {
                    self.slots[i] = None;
                    return (Some(FrontDoes::Erase(i)), Some(Snd::Fall));
                }
            }
            FrontPage::People => {
                self.people = at;
                self.go(FrontPage::Calling, 0);
            }
            FrontPage::Calling => {
                self.calling = at;
                if self.name.is_empty() {
                    self.name = NAMES[(seed % NAMES.len() as u64) as usize].into();
                }
                if !self.looks.made {
                    self.looks = Looks::anybody(&mut Rng::new(seed));
                }
                self.part = 0;
                self.go(FrontPage::Looks, 0);
            }
            FrontPage::Looks => {}
            FrontPage::Name if at == 1 => {
                let now = NAMES.iter().position(|n| *n == self.name).unwrap_or(0);
                self.name = NAMES[(now + 1) % NAMES.len()].into();
            }
            FrontPage::Name => {
                let name = self.name.trim();
                let mut save = Save::new(if name.is_empty() { NAMES[0] } else { name }, self.people as u8, self.calling as u8, seed);
                save.looks = std::mem::take(&mut self.looks);
                return self.chosen(save, Snd::Level);
            }
        }
        (None, Some(Snd::Accept))
    }
}

const _: () = assert!(PER_BRANCH == 8);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Input;

    /// The magazine can be opened from the title, and from the middle of an evening.
    #[test]
    fn the_guide_can_be_reached_from_both_menus() {
        let mut f = Front::new([None, None, None]);
        let at = |rows: &[Row]| rows.iter().position(|r| r.text == "THE GUIDE").expect("it is in the menu");
        f.at = at(&f.view().rows);
        let press = MenuInput { accept: true, ..MenuInput::default() };
        assert_eq!(f.step(&press, "", false, 5).0, Some(FrontDoes::Guide));

        let mut g = Game::new(Save::new("ASH", 0, 0, 1));
        g.pages.clear();
        g.open(Page::Pause);
        let to = at(&g.view().expect("the pause page is open").rows);
        for _ in 0..to {
            g.step(&Input { menu: MenuInput { step: Some((0, 1)), ..MenuInput::default() }, ..Input::default() });
        }
        g.step(&Input { menu: press, ..Input::default() });
        assert!(g.guide && !g.settings);
    }

    /// From the title to a delver with a face, with nothing but what a pad has.
    #[test]
    fn a_face_is_made_before_a_name_is_written() {
        let mut f = Front::new([None, None, None]);
        let press = MenuInput { accept: true, ..MenuInput::default() };
        for page in [FrontPage::Slots, FrontPage::People, FrontPage::Calling, FrontPage::Looks] {
            f.step(&press, "", false, 5);
            assert_eq!(f.page, page);
        }
        assert!(f.looks.made && f.figure().is_some());
        let was = f.looks;
        f.step(&MenuInput { step: Some((1, 0)), ..MenuInput::default() }, "", false, 5);
        assert_ne!(f.looks, was);
        // Every side of it, every knob both ways.
        for part in Part::ALL {
            assert_eq!(f.part, part as usize);
            let rows = f.view().rows.len();
            for _ in 0..rows {
                for x in [-1, 1] {
                    f.step(&MenuInput { step: Some((x, 0)), ..MenuInput::default() }, "", false, 5);
                }
                f.step(&MenuInput { step: Some((0, 1)), ..MenuInput::default() }, "", false, 5);
            }
            f.step(&MenuInput { tab: 1, ..MenuInput::default() }, "", false, 5);
        }
        assert_eq!(f.page, FrontPage::Looks);
        let mine = f.looks;
        f.at = f.view().rows.len() - 1;
        f.step(&press, "", false, 5);
        assert_eq!(f.page, FrontPage::Name);
        let (does, _) = f.step(&press, "", false, 5);
        assert!(matches!(does, Some(FrontDoes::Play(0, save, _)) if save.looks == mine));
    }
}
