//! Every page there is: the title, lives, joining, the pack, the map, benches, shops, settings. Each is
//! written down anew every frame with [`Ui`], and does what was asked of it on the spot.

use super::{chart::{self, Atlas, View}, signs::{self, Look, Sign}, options::{Do, KNOBS, Options, PAGES, name_buttons}, saves::{self, LIVES}, ui::{Did, Ui, cut, short}};
use crate::{
    data::{bodies::PAINTS, fits::PLACES, lore::{CHAPTERS, ENDS, NOTES}, recipes::{Made, Place, RECIPES, Works}, skills::{Perk, SKILL_MOST, Skill, level_next, skill_next}, stuff::{Element, Heap, KINDS, Rare, Sort, Stuff, heap}},
    net::Visit,
    sim::{Game, bag::{Item, Order}, body::Life, car::{PARTS, fix_price}, deeds::{BAG_FULL, Doing, Slot, heap_fetches, item_fetches}, game::{Ask, Keep, Page}, loot::Loot, trade::Wish, world::chunk_of},
};
use bevy::{input::keyboard::Key, prelude::*};
use oz_engine::{canvas::{self, AMBER, DIM, GREEN, Ink, LINE, PALE, SHADE, fade, wrap}, clipboard};
use oz_net::doorway::Reach;
use oz_input::hands::{Action, ActionMap, Bind, Devices, map::Slot as Way};

pub(super) const BAD: Ink = [226, 84, 66, 255];
pub(super) const GOOD: Ink = [134, 214, 120, 255];
/// Letters a name can have.
const NAME_MOST: usize = 12;
const CODE_LEN: usize = 6;

/// What is on the screen before there is a game.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Front {
    #[default]
    Title,
    /// Somebody to be, or to be somewhere with.
    Lives { join: bool },
    New { slot: usize, join: bool },
    Join { slot: usize },
    Knocking { slot: usize },
    Shut { why: String },
    Forget { slot: usize },
}

/// What is open over the game.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Open {
    Pause,
    /// One of [`TABS`].
    Pack(usize),
    World(Page),
    /// A gun, being worked on.
    Smith(Slot),
}

pub const TABS: [&str; 6] = ["GEAR", "STUFF", "MAP", "SELF", "FRIENDS", "PAGES"];
pub const MAP: usize = 2;
pub const FRIENDS: usize = 4;

/// What pages remember.
pub struct Desk {
    pub front: Front,
    pub settings: bool,
    /// The guide lies open, over whatever else there is, at which of its chapters and which page of that.
    pub guide: bool,
    pub guide_at: (usize, usize),
    page: usize,
    waiting: bool,
    pub typed: String,
    paint: u8,
    pub code: String,
    /// What the line last said.
    pub word: String,
    /// The list of what else can be done with something, and with what.
    more: Option<Slot>,
    /// The place for which something out of the pack is being chosen: only what goes there is shown.
    fits: Option<Slot>,
    /// What the pointer pulls along.
    pulls: Option<Slot>,
    order: Order,
    /// Where the map looks, and how close.
    pub map: Option<(Vec2, f32)>,
    /// Where it is on its way to, and that it is a pointer that points at it.
    fly: Option<Vec2>,
    pointed: bool,
    /// The errand that is let go when asked once more.
    lets_go: Option<u32>,
    /// Frames for which there has been no table to trade at.
    empty: u32,
    pub atlas: Atlas,
    /// The page of the pack that was open last.
    pub tab: usize,
    /// The thing being looked at, and how it was turned.
    pub shown: Option<Item>,
    pub turned: Vec2,
    /// The middle of the window left open for it, as a share of the screen.
    pub window: Vec2,
    /// How much larger than usual it is held up.
    pub close: f32,
    /// Which place on a gun is being looked at.
    pub place: usize,
    /// Where to go from here.
    to: Option<Open>,
    /// What is to be laid on the table as soon as there is one.
    lays: Option<Item>,
    /// How many of something are to be laid down.
    picks: Option<(Stuff, u16)>,
    /// The other one's things are open at a table, and not one's own.
    theirs: bool,
    /// Where one goes back to once it is said how many.
    picked_at: u32,
    note: usize,
    pub lives: Vec<Option<saves::Kept>>,
    /// Which one was played last.
    pub last: usize,
    pub icons: super::icons::Icons,
    /// Something was begun that wants both hands: the page goes.
    away: bool,
}

impl Desk {
    pub fn new(lives: Vec<Option<saves::Kept>>) -> Self {
        let last = saves::latest(&super::options::home()).filter(|n| lives.get(*n).is_some_and(Option::is_some)).or_else(|| lives.iter().position(Option::is_some)).unwrap_or(0);
        Self { front: Front::Title, settings: false, guide: false, guide_at: (0, 0), page: 0, waiting: false, typed: String::new(), paint: 0, code: String::new(), word: String::new(), more: None, fits: None, pulls: None, order: Order::Best, map: None, fly: None, pointed: false, lets_go: None, empty: 0, atlas: Atlas::default(), tab: 0, shown: None, turned: Vec2::ZERO, window: Vec2::splat(0.5), close: 1.0, place: 0, to: None, lays: None, picks: None, theirs: false, picked_at: 400, note: 0, lives, last, icons: super::icons::Icons::default(), away: false }
    }
    /// Something lies over the page there was.
    pub fn covers(&self) -> bool { self.settings || self.guide }
    pub fn is_typing(&self) -> bool {
        matches!(self.front, Front::New { .. } | Front::Join { .. })
    }
    /// Which page of the settings is open. While one waits for a button it is still the same page, or
    /// it would be forgotten which button is meant.
    pub fn page(&self) -> usize {
        self.page
    }
    /// A list of what else can be done is open.
    pub fn is_choosing(&self) -> bool {
        self.more.is_some() || self.picks.is_some()
    }
}

/// What a page wants of the whole program.
#[derive(Debug)]
pub enum Wants {
    Begin { slot: usize, life: Box<Life> },
    Knock { slot: usize, life: Box<Life>, to: String },
    Leave,
    Home,
    Quit,
    OpenDoor,
    ShutDoor,
    SendHome(u8),
    PasteReply,
    CopyInvite,
    CopyCode,
}

pub fn rare_ink(r: Rare) -> Ink {
    let c = r.ink();
    [c[0], c[1], c[2], 255]
}

pub(super) fn number(v: f32) -> String {
    if v >= 100.0 || (v - v.round()).abs() < 0.05 { format!("{:.0}", v) } else { format!("{v:.1}") }
}

// ---- Before a game ----

pub fn front(ui: &mut Ui, desk: &mut Desk, visit: Option<&Visit>, near: &[(String, u8, String)], typed: &[Key], ctrl: bool, d: &Devices, now: f32) -> Option<Wants> {
    let (w, h) = (ui.c.w, ui.c.h);
    let mut wants = None;
    if desk.front != Front::Title { ui.c.rect(0, 0, w, h, [6, 7, 12, 150]) }
    let hint = |ui: &mut Ui, text: &str| { let t = d.family.hint(text); ui.hint(&if d.is_pad() { t } else { text.replace("(A)", "ENTER").replace("(B)", "ESC").replace("(Y)", "DEL").replace("(X)", "X") }) };
    match desk.front.clone() {
        Front::Title => {
            // The name, as a sign with one tube that is about to go.
            let x = 34;
            let y = h / 6;
            let dead = (now * 7.0).sin() * (now * 2.3).sin() > 0.86;
            ui.c.bold(x + 2, y + 2, 6, [0, 0, 0, 190], "COLD START");
            ui.c.bold(x, y, 6, [255, 190, 104, 255], "COLD");
            ui.c.bold(x + canvas::width("COLD ") * 6 + 6, y, 6, if dead { [86, 56, 38, 255] } else { [255, 190, 104, 255] }, "START");
            ui.c.text(x + 2, y + 54, 1, PALE, "THE SUN WENT OUT. WE DID NOT.");
            let mut y = h / 2 - 34;
            let any = desk.lives.iter().any(Option::is_some);
            if let Some(k) = desk.lives.get(desk.last).and_then(Option::as_ref) {
                let did = ui.large(1, x, y, 230, "GO ON");
                ui.c.text(x + 240, y + 9, 1, DIM, &format!("{}, LEVEL {}", k.life.name, k.life.level));
                if did.accept { wants = Some(Wants::Begin { slot: desk.last, life: Box::new(k.life.clone()) }) }
                y += 27;
            }
            if ui.large(2, x, y, 230, if any { "LIVES" } else { "WAKE UP" }).accept {
                desk.front = if any { Front::Lives { join: false } } else { Front::New { slot: 0, join: false } };
            }
            y += 27;
            if ui.large(3, x, y, 230, "JOIN A FRIEND").accept {
                desk.front = if any { Front::Lives { join: true } } else { Front::New { slot: 0, join: true } };
            }
            y += 27;
            if ui.large(6, x, y, 230, "THE GUIDE").accept { desk.guide = true }
            y += 27;
            if ui.large(4, x, y, 230, "SETTINGS").accept { desk.settings = true }
            y += 27;
            if ui.large(5, x, y, 230, oz_shell::frame::quit_label()).accept { wants = Some(Wants::Quit) }
            if ui.back() && oz_shell::frame::launched() { wants = Some(Wants::Quit) }
            hint(ui, "(A) CHOOSE");
        }
        Front::Lives { join } => {
            let x = w / 2 - 190;
            ui.c.bold(x, 34, 2, AMBER, if join { "WHO GOES?" } else { "WHOSE LIFE?" });
            for n in 0..LIVES {
                let y = 64 + n as i32 * 42;
                let at = [x, y, 380, 38];
                let did = ui.spot(10 + n as u32, at, false, true);
                ui.plate(at, did.on);
                if let Some(k) = &desk.lives[n] {
                    let ink = chart::ink(k.life.paint);
                    ui.c.rect(x + 8, y + 8, 6, 22, ink);
                    ui.c.text(x + 22, y + 7, 2, PALE, &k.life.name);
                    let days = (k.world.clock / crate::sim::game::DAY_SECONDS) as u32 + 1;
                    ui.c.text(x + 22, y + 25, 1, DIM, &format!("DAY {days} OF THEIR WORLD.  {} FELLED.  {:.1} KM ON FOOT, {:.1} ON WHEELS.", k.life.felled, k.life.walked / 1000.0, k.life.driven / 1000.0));
                    ui.c.right(x + 372, y + 7, 1, AMBER, &format!("LEVEL {}", k.life.level));
                    if did.accept {
                        desk.last = n;
                        if join { desk.front = Front::Join { slot: n } } else { wants = Some(Wants::Begin { slot: n, life: Box::new(k.life.clone()) }) }
                    }
                    if did.more { desk.front = Front::Forget { slot: n } }
                } else {
                    ui.c.text(x + 22, y + 15, 1, DIM, "NOBODY YET");
                    if did.accept { (desk.front, desk.typed) = (Front::New { slot: n, join }, String::new()) }
                }
            }
            if ui.back() { desk.front = Front::Title }
            hint(ui, "(A) CHOOSE   (Y) FORGET   (B) BACK");
        }
        Front::Forget { slot } => {
            let name = desk.lives[slot].as_ref().map_or(String::new(), |k| k.life.name.clone());
            ui.c.centred(w / 2, h / 3, 2, PALE, &format!("FORGET {name}?"));
            ui.c.centred(w / 2, h / 3 + 24, 1, DIM, "THEIR WORLD GOES WITH THEM.");
            if ui.large(1, w / 2 - 110, h / 2, 220, "KEEP THEM").accept || ui.back() { ui.at = 1; desk.front = Front::Lives { join: false } }
            if ui.large(2, w / 2 - 110, h / 2 + 28, 220, "FORGET THEM").accept {
                if let Err(e) = saves::forget(&super::options::home(), slot) { warn!("Could not put a life aside: {e}") }
                desk.lives[slot] = None;
                // The next time the cursor is on keeping them again.
                ui.at = 1;
                desk.front = Front::Lives { join: false };
            }
        }
        Front::New { slot, join } => {
            let x = w / 2 - 190;
            type_in(&mut desk.typed, typed, NAME_MOST, |c| c.is_ascii_alphanumeric() || c == ' ' || c == '-');
            ui.c.bold(x, 30, 2, AMBER, "WHAT DID THEY CALL YOU?");
            ui.c.rect(x, 54, 250, 24, [16, 16, 23, 230]);
            ui.c.frame(x, 54, 250, 24, AMBER);
            ui.c.text(x + 10, 60, 2, chart::ink(desk.paint), &format!("{}{}", desk.typed, if (now * 2.0).fract() < 0.5 { "_" } else { "" }));
            ui.c.text(x, 92, 1, DIM, "PAINT");
            for n in 0..PAINTS.len() {
                let at = [x + 50 + n as i32 * 34, 86, 30, 20];
                let did = ui.spot(20 + n as u32, at, false, true);
                ui.c.rect(at[0] + 3, at[1] + 3, 24, 14, chart::ink(n as u8));
                if did.on { ui.c.frame(at[0], at[1], at[2], at[3], PALE) }
                if desk.paint == n as u8 { ui.c.rect(at[0] + 10, at[1] + 19, 10, 2, PALE) }
                if did.accept || did.on && ui.said.step.is_some() { desk.paint = n as u8 }
            }
            letters(ui, &mut desk.typed, NAME_MOST, x, 116, "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789- ");
            let did = ui.large(1, x, 226, 290, if desk.typed.trim().is_empty() { "NOBODY REMEMBERS. GO ON." } else { "WAKE UP" });
            if did.accept || typed.contains(&Key::Enter) {
                let name = if desk.typed.trim().is_empty() { crate::data::names::someone(&mut oz_core::rng::Rng::new(super::fresh_seed())).chars().take(NAME_MOST).collect() } else { desk.typed.trim().to_string() };
                let mut life = Life::new(&name);
                life.paint = desk.paint;
                desk.last = slot;
                if join {
                    desk.lives[slot] = Some(super::new_kept(&life));
                    if let Err(e) = saves::write(&super::options::home(), slot, desk.lives[slot].as_ref().expect("just put there")) { warn!("Could not save: {e}") }
                    desk.front = Front::Join { slot };
                } else {
                    wants = Some(Wants::Begin { slot, life: Box::new(life) });
                }
                desk.typed.clear();
            }
            if ui.back() { desk.front = Front::Title }
            hint(ui, if d.is_pad() { "(A) CHOOSE   (B) BACK" } else { "TYPE A NAME.   ENTER GOES ON   ESC BACK" });
        }
        Front::Join { slot } => {
            let x = w / 2 - 230;
            if ctrl && typed.iter().any(|k| matches!(k, Key::Character(c) if c.eq_ignore_ascii_case("v"))) { paste(desk, slot, &mut wants) } else if !ctrl { type_in(&mut desk.code, typed, CODE_LEN, |c| c.is_ascii_alphanumeric()) }
            ui.c.bold(x, 30, 2, AMBER, "THEIR CODE");
            ui.c.text(x, 50, 1, DIM, "THEY FIND IT UNDER FRIENDS, IN THEIR PACK, ONCE THEIR DOOR IS OPEN.");
            for i in 0..CODE_LEN {
                let bx = x + i as i32 * 30;
                ui.c.rect(bx, 66, 26, 28, [16, 16, 23, 230]);
                ui.c.frame(bx, 66, 26, 28, if i == desk.code.len() { AMBER } else { LINE });
                if let Some(c) = desk.code.chars().nth(i) { ui.c.centred(bx + 13, 73, 2, PALE, &c.to_string()) }
            }
            letters(ui, &mut desk.code, CODE_LEN, x, 106, "ABCDEFGHJKMNPQRSTUVWXYZ23456789");
            let ready = desk.code.len() == CODE_LEN;
            let did = ui.large(1, x, 206, 200, "KNOCK");
            if did.accept || typed.contains(&Key::Enter) && !matches!(ui.at, 2 | 40..=49) { if ready { knock(desk, slot, desk.code.clone(), &mut wants) } else { ui.deny() } }
            if ui.row(2, x, 236, 200, PALE, "PASTE AN INVITATION", "").accept { paste(desk, slot, &mut wants) }
            ui.c.text(x + 270, 70, 1, AMBER, "IN THE SAME HOUSE");
            if near.is_empty() { ui.c.text(x + 270, 86, 1, DIM, "NOBODY'S DOOR IS OPEN HERE."); }
            for (n, (name, many, address)) in near.iter().take(6).enumerate() {
                if ui.row(40 + n as u32, x + 270, 84 + n as i32 * 17, 190, PALE, name, &format!("{many} OF 4")).accept { knock(desk, slot, address.clone(), &mut wants) }
            }
            if ui.back() { desk.front = Front::Title }
            hint(ui, "(A) CHOOSE   (B) BACK");
        }
        Front::Knocking { slot } => {
            ui.c.centred(w / 2, h / 3, 2, PALE, &desk.word);
            let n = (now * 2.0) as i32 % 4;
            for i in 0..4 { ui.c.rect(w / 2 - 22 + i * 12, h / 3 + 28, 7, 7, if i == n { AMBER } else { LINE }) }
            let mut y = h / 2;
            if visit.and_then(Visit::reply).is_some() {
                let y0 = ui.c.block(w / 2 - 150, y - 6, 300, DIM, "YOUR ROUTERS WILL NOT MEET HALF WAY. SEND THEM THIS REPLY, AND HAVE THEM PASTE IT UNDER FRIENDS.");
                y = y0 + 8;
                if ui.large(2, w / 2 - 110, y, 220, "COPY THE REPLY").accept { let _ = clipboard::copy(&visit.and_then(Visit::reply).unwrap_or_default()); desk.word = "COPIED. SEND IT TO THEM.".into() }
                y += 28;
            }
            if ui.large(1, w / 2 - 110, y, 220, "STOP").accept || ui.back() { desk.front = Front::Join { slot }; wants = Some(Wants::Leave) }
        }
        Front::Shut { why } => {
            for (i, l) in wrap(&why, 220).iter().enumerate() { ui.c.centred(w / 2, h / 3 + i as i32 * 22, 2, PALE, l) }
            if !desk.code.is_empty() && desk.code.len() == CODE_LEN && ui.large(2, w / 2 - 110, h / 2 + 10, 220, "KNOCK AGAIN").accept { let (slot, code) = (desk.last, desk.code.clone()); knock(desk, slot, code, &mut wants) }
            if ui.large(1, w / 2 - 110, h / 2 + 38, 220, "BACK").accept || ui.back() { desk.front = Front::Title }
        }
    }
    wants
}

fn knock(desk: &mut Desk, slot: usize, to: String, wants: &mut Option<Wants>) {
    let Some(k) = &desk.lives[slot] else { desk.front = Front::Title; return };
    desk.word = "KNOCKING".into();
    *wants = Some(Wants::Knock { slot, life: Box::new(k.life.clone()), to });
    desk.front = Front::Knocking { slot };
}
fn paste(desk: &mut Desk, slot: usize, wants: &mut Option<Wants>) {
    let text = clipboard::paste().unwrap_or_default();
    let text = text.trim().to_string();
    let short: String = text.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_uppercase();
    if short.len() == CODE_LEN { desk.code = short } else if !text.is_empty() { knock(desk, slot, text, wants) }
}

fn type_in(into: &mut String, typed: &[Key], most: usize, fits: impl Fn(char) -> bool) {
    for k in typed {
        match k {
            Key::Character(c) => for c in c.chars().map(|c| c.to_ascii_uppercase()).filter(|c| fits(*c)) { if into.len() < most { into.push(c) } },
            Key::Space if fits(' ') && into.len() < most && !into.is_empty() => into.push(' '),
            Key::Backspace => { into.pop(); }
            _ => {}
        }
    }
}

/// Letters to be pressed with a pad or a mouse.
fn letters(ui: &mut Ui, into: &mut String, most: usize, x: i32, y: i32, all: &str) {
    const ROW: usize = 10;
    let many = all.chars().count();
    for (n, c) in all.chars().chain(['<']).enumerate() {
        let last = n == many;
        let at = [x + (n % ROW) as i32 * 24, y + (n / ROW) as i32 * 24, if last { 46 } else { 22 }, 22];
        let did = ui.spot(100 + n as u32, at, false, true);
        ui.plate(at, did.on);
        ui.c.centred(at[0] + at[2] / 2, at[1] + 8, 1, if did.on { PALE } else { DIM }, &if last { "ERASE".to_string() } else if c == ' ' { "_".into() } else { c.to_string() });
        if did.accept { if last { into.pop(); } else if into.len() < most { into.push(c) } }
    }
}

// ---- Settings ----

/// Says whether anything was changed.
pub fn settings(ui: &mut Ui, desk: &mut Desk, o: &mut Options, d: &Devices) -> bool {
    let (w, h) = (ui.c.w, ui.c.h);
    ui.c.rect(0, 0, w, h, [6, 7, 12, 225]);
    let names: Vec<&str> = PAGES.into_iter().chain(["BUTTONS"]).collect();
    let mut changed = false;
    let x = w / 2 - 250;
    if desk.waiting {
        let a = Do::all()[(ui.at.saturating_sub(200)) as usize % Do::all().len()];
        ui.c.centred(w / 2, h / 2 - 30, 2, PALE, a.title());
        // The key that opens this page stays where it is, or there would be no way back.
        let pause = a == Do::Pause;
        let menu = Bind::Pad(GamepadButton::Start);
        ui.c.centred(w / 2, h / 2, 1, AMBER, if pause { "PRESS A PAD BUTTON. THE KEY FOR IT STAYS ESCAPE." } else { "PRESS WHAT IT SHOULD BE: A KEY, A MOUSE BUTTON OR A PAD BUTTON." });
        ui.c.centred(w / 2, h / 2 + 16, 1, DIM, &if !d.is_pad() { "ESCAPE LEAVES IT AS IT IS.".into() } else if pause { "THE BUTTON IT HAS NOW LEAVES IT AS IT IS.".into() } else { format!("{} LEAVES IT AS IT IS.", d.label(menu)) });
        if d.hit(Bind::Key(KeyCode::Escape)) || !pause && d.hit(menu) { desk.waiting = false } else if let Some(b) = d.first_hit(false).filter(|_| !pause).or_else(|| d.first_hit(true)) {
            desk.waiting = false;
            o.binds.set(a, b);
            changed = true;
        }
        // The chosen entry has to be there still when the page comes back.
        ui.spot(ui.at, [0, 0, 1, 1], false, false);
        return changed;
    }
    desk.page = ui.tabs(&names, desk.page, 14, if d.is_pad() { ("<", ">") } else { ("Q", "E") });
    if desk.page == PAGES.len() {
        ui.c.text(x + 290, 38, 1, DIM, "KEYS");
        ui.c.text(x + 410, 38, 1, DIM, "PAD");
        let mut wait = false;
        let mut all_back = false;
        ui.list(200, [x, 50, 500, h - 76], 16, Do::all().len() + 1, |ui, i, at, did| {
            ui.plate(at, did.on);
            let Some(a) = Do::all().get(i) else { ui.c.text(at[0] + 7, at[1] + 4, 1, PALE, "PUT THEM ALL BACK"); all_back |= did.accept; return };
            ui.c.text(at[0] + 7, at[1] + 4, 1, if did.on { PALE } else { DIM }, a.title());
            for (way, dx) in [(Way::Keys, 290), (Way::Pad, 410)] { ui.c.text(at[0] + dx, at[1] + 4, 1, AMBER, &o.binds.get(*a, way).map_or("-".into(), |b| d.label(b))); }
            wait |= did.accept;
        });
        desk.waiting = wait;
        if all_back { o.binds = ActionMap::default(); changed = true }
    } else {
        let mut y = 44;
        let mut about = "";
        let all: Vec<usize> = (0..KNOBS.len()).filter(|n| KNOBS[*n].page == desk.page).collect();
        for n in &all {
            let k = &KNOBS[*n];
            let at = [x, y, 500, 17];
            let did = ui.spot(1 + *n as u32, at, true, true);
            ui.plate(at, did.on);
            ui.c.text(x + 8, y + 5, 1, if did.on { PALE } else { DIM }, k.title);
            let ink = if o.at(*n) == k.usual { PALE } else { AMBER };
            if let Some(a) = o.along(*n) { ui.c.rect(x + 300, y + 7, 130, 3, LINE); ui.c.rect(x + 300, y + 7, (130.0 * a) as i32, 3, AMBER); ui.c.rect(x + 298 + (130.0 * a) as i32, y + 4, 4, 9, PALE); }
            if did.on { about = k.about; ui.c.text(x + 286, y + 5, 1, AMBER, "<"); ui.c.right(x + 494, y + 5, 1, AMBER, ">") }
            ui.c.right(x + 484, y + 5, 1, ink, &o.says(*n));
            // A click on a slider sets it where it was pressed.
            if did.side != 0 { o.turn(*n, did.side); changed = true }
            if did.accept {
                if let (Some(_), Some(p), true) = (o.along(*n), ui.said.at, ui.said.click) && p.0 > x + 280 { if p.0 < x + 296 { o.turn(*n, -1) } else if p.0 > x + 432 { o.turn(*n, 1) } else { for _ in 0..200 { let a = o.along(*n).unwrap_or(0.0); let want = (p.0 - x - 300) as f32 / 130.0; if (a - want).abs() < 0.04 { break } let was = o.at(*n); o.turn(*n, if want > a { 1 } else { -1 }); if o.at(*n) == was || (o.along(*n).unwrap_or(0.0) - want).signum() != (a - want).signum() { break } } } } else { o.press(*n) }
                changed = true;
            }
            y += 19;
        }
        if ui.row(190, x, y + 4, 200, DIM, "PUT THIS PAGE BACK", "").accept { for n in all { o.back(n) } changed = true }
        ui.c.block(x, h - 46, 500, DIM, about);
    }
    if ui.back() { desk.settings = false }
    ui.hint(&if d.is_pad() { d.family.hint("(LB)(RB) PAGE   LEFT RIGHT CHANGE   (B) BACK") } else { "Q E PAGE   LEFT RIGHT CHANGE   ESC BACK".into() });
    changed
}

// ---- During a game ----

/// The page one gets to when one stops. `goes_on`: with a door open, or in somebody else's world, nothing waits.
pub fn pause(ui: &mut Ui, desk: &mut Desk, open: &mut Option<Open>, game: &Game, guest: bool, goes_on: bool) -> Option<Wants> {
    let (w, h) = (ui.c.w, ui.c.h);
    ui.c.rect(0, 0, w, h, [6, 7, 12, 165]);
    let x = 34;
    ui.c.bold(x, 40, 3, AMBER, if goes_on { "THE WORLD DOES NOT WAIT" } else { "THE WORLD WAITS" });
    ui.c.text(x, 70, 1, DIM, &format!("{}.  {}", game.phase().name(), game.places.world.land(chunk_of(game.hero.at)).name()));
    let mut wants = None;
    let mut y = 92;
    let mut next = |ui: &mut Ui, id, t: &str| { let d = ui.large(id, x, y, 250, t); y += 27; d.accept };
    if next(ui, 1, "GO ON") || ui.back() { *open = None }
    if next(ui, 2, "PACK") { *open = Some(Open::Pack(0)) }
    if next(ui, 3, "FRIENDS") { *open = Some(Open::Pack(FRIENDS)) }
    if next(ui, 7, "THE GUIDE") { desk.guide = true }
    if next(ui, 4, "SETTINGS") { desk.settings = true }
    if next(ui, 5, if guest { "SAY GOODBYE" } else { "SAVE AND LEAVE" }) { wants = Some(Wants::Home) }
    if next(ui, 6, oz_shell::frame::quit_label()) { wants = Some(Wants::Quit) }
    super::pastimes::today(&mut ui.c, game, w - 34, 40, true);
    let l = &game.hero.life;
    let facts = [format!("LEVEL {}", l.level), format!("{} FELLED", l.felled), format!("{} TIMES THE BLACK WENT BY", l.nights), { let (know, all) = game.acquaintances(); format!("{know} OF {all} KINDS MET") }, format!("{:.1} KM ON FOOT", l.walked / 1000.0), format!("{:.1} KM ON WHEELS", l.driven / 1000.0), format!("PUT BACK TOGETHER {} TIMES", l.deaths), format!("{} PLACES FOUND", game.known.len())];
    for (i, f) in facts.iter().enumerate() { ui.c.right(w - 34, h - 132 + i as i32 * 12, 1, DIM, f) }
    wants
}

pub struct Out {
    pub wants: Option<Wants>,
}

/// The page that is open over the game. Everything it does, it asks the game for.
#[allow(clippy::too_many_arguments)]
pub fn over(ui: &mut Ui, desk: &mut Desk, open: &mut Option<Open>, game: &mut Game, door: Option<AtDoor>, guest: bool, o: &Options, d: &Devices, now: f32) -> Out {
    desk.shown = None;
    desk.close = 1.0;
    let mut out = Out { wants: None };
    let Some(what) = *open else { return out };
    if what == Open::Pause { out.wants = pause(ui, desk, open, game, guest, guest || door.is_some()); return out }
    let (w, h) = (ui.c.w, ui.c.h);
    let clear = matches!(what, Open::Pack(0) | Open::World(Page::Shop { .. } | Page::Chest(_)));
    // Where a thing is turned round in the light, nothing lies over it.
    let side = w - 212;
    if matches!(what, Open::Smith(_)) { let [x, y, ww, wh] = super::smithy::window(w); let ink = [6, 7, 12, 252]; ui.c.rect(0, 0, w, y, ink); ui.c.rect(0, y, x, wh, ink); ui.c.rect(x + ww, y, w - x - ww, wh, ink); ui.c.rect(0, y + wh, w, h - y - wh, ink) } else if clear { ui.c.rect(0, 0, side, h, [6, 7, 12, 236]); ui.c.rect(side, 0, 212, 34, [6, 7, 12, 236]); ui.c.rect(side, 142, 212, h - 142, [6, 7, 12, 236]) } else { ui.c.rect(0, 0, w, h, [6, 7, 12, 236]) }
    let mut hint = "(A) CHOOSE   (B) BACK".to_string();
    match what {
        Open::Pause => {}
        Open::Pack(t) => {
            let points = game.hero.life.points > 0;
            let names = TABS.map(|n| if n == "SELF" && points { "SELF +" } else { n });
            let to = ui.tabs(&names, t, 12, if d.is_pad() { ("<", ">") } else { ("Q", "E") });
            let to = ui.said.go.filter(|n| *n < TABS.len()).unwrap_or(to);
            if to != t { *open = Some(Open::Pack(to)); (desk.more, desk.fits, desk.pulls) = (None, None, None) }
            // A tap opens what was open last, but for the map: that has its own way in.
            if to != MAP { desk.tab = to }
            match t {
                0 => hint = gear(ui, desk, game, side),
                1 => hint = heaps(ui, desk, game),
                MAP => hint = map(ui, desk, game, now),
                3 => hint = own(ui, game),
                FRIENDS => { let (wants, trade) = friends(ui, game, door, guest); out.wants = wants; if trade { *open = Some(Open::World(Page::Trade)) } }
                _ => notes(ui, desk, game),
            }
        }
        Open::Smith(s) => {
            let (says, to) = super::smithy::smithy(ui, desk, game, s);
            hint = says;
            if to != s { *open = Some(Open::Smith(to)) }
            if ui.back() { *open = Some(Open::Pack(0)) }
        }
        Open::World(Page::Shop { chunk, person }) => hint = shop(ui, desk, game, chunk, person, side),
        Open::World(Page::Chest(k)) => hint = chest(ui, desk, game, k, side),
        Open::World(p @ (Page::Bench | Page::Cook)) => { if make(ui, desk, game, p == Page::Cook) { *open = None } }
        Open::World(Page::Quests(at)) => board(ui, game, at),
        Open::World(Page::Car(id)) => { if car(ui, desk, game, id) { *open = None } }
        Open::World(Page::Teacher) => teacher(ui, game),
        Open::World(Page::Trade) => hint = trade(ui, desk, game),
    }
    if let Some(to) = desk.to.take() { *open = Some(to) }
    if !desk.is_choosing() && ui.back() || std::mem::take(&mut desk.away) { if *open == Some(Open::World(Page::Trade)) { game.stop_trading() } *open = None }
    let t = if d.is_pad() { d.family.hint(&hint) } else { hint.replace("(RT) DROP", "G DROP").replace("(A)", "CLICK").replace("(B)", "ESC").replace("(Y)", "Z").replace("(LS) MOVE   (LT) (RT) FARTHER, NEARER", "DRAG OR WASD MOVES IT   WHEEL NEARER, FARTHER").replace("(RS) TURN IT", "DRAG TURNS IT").replace("(X)", "X").replace("(LB)(RB)", "Q E") };
    ui.hint(&name_buttons(&t, o, d));
    out
}

/// A cell with a thing in it.
fn cell(ui: &mut Ui, desk: &mut Desk, at: [i32; 4], i: Option<&Item>, on: bool, name: &str, tag: (bool, bool, i32)) {
    let [x, y, w, h] = at;
    let ink = i.map_or(LINE, |i| rare_ink(i.rare()));
    ui.c.rect(x, y, w, h, if on { [60, 46, 32, 240] } else { [18, 18, 26, 225] });
    // The colour of how good it is comes up from the floor of the cell.
    if i.is_some() { for k in 0..10 { ui.c.rect(x + 1, y + h - 1 - k, w - 2, 1, fade(ink, 0.30 * (1.0 - k as f32 / 10.0))) } }
    ui.c.rect(x, y + h - 2, w, 2, fade(ink, if i.is_some() { 1.0 } else { 0.4 }));
    if on { ui.c.frame(x, y, w, h, AMBER) }
    let Some(i) = i else { ui.c.centred(x + w / 2, y + h / 2 - 3, 1, LINE, name); return };
    desk.icons.item(&mut ui.c, i, [x + 4, y + 4, w - 8, h - 10], 1.0);
    if !matches!(i, Item::Fit { .. }) { ui.c.text(x + 3, y + 3, 1, PALE, &i.level().to_string()); }
    if tag.0 { ui.c.sprite(x + w - 9, y + 3, 1, &[".#.#.", "#####", "#####", ".###.", "..#.."], |_| [230, 96, 110, 255]) }
    if tag.1 { ui.c.sprite(x + w - 9, y + 3, 1, &["#...#", ".#.#.", "..#..", ".#.#.", "#...#"], |_| DIM) }
    mark_better(ui, x + w - 9, y + h - 10, tag.2);
}

/// One number for how good a thing is, to say which of two is better.
pub fn merit(i: &Item) -> f32 {
    match i {
        Item::Gun { seed, .. } => seed.build().a_second(),
        Item::Blade { seed, .. } => { let b = seed.build(); b.harm * b.haste / (b.facts().wind_seconds + b.facts().rest_seconds) }
        Item::Plate { seed, .. } => seed.build().guard,
        Item::Core { seed } => seed.build().gives.len() as f32 + f32::from(seed.rare as u8),
        Item::Fit { fit, .. } => f32::from(fit.rare() as u8),
    }
}
/// What is worn where that would go.
fn rival(g: &Game, i: &Item) -> Option<Item> {
    let l = &g.hero.life;
    match i {
        Item::Gun { seed, .. } => l.guns.iter().flatten().find(|o| matches!(o, Item::Gun { seed: s, .. } if s.kind == seed.kind)).or_else(|| l.guns[usize::from(g.free_hand())].as_ref()).copied(),
        Item::Blade { .. } => Some(l.blade), Item::Plate { .. } => l.plate, Item::Core { .. } => l.core, Item::Fit { .. } => None,
    }
}
/// Whether that is better than what is worn: more than nothing if it is, less if it is worse.
fn better(g: &Game, i: &Item) -> i32 {
    // A part is worth a look when there is nothing where it would go.
    if let Item::Fit { fit, .. } = i { return i32::from(g.gun_for(*fit).and_then(|s| g.gun_at(s)).is_some_and(|gun| gun.parts[usize::from(fit.place)] == 0)) }
    rival(g, i).map_or(1, |o| { let (a, b) = (merit(i), merit(&o)); if a > b * 1.04 { 1 } else if a < b * 0.96 { -1 } else { 0 } })
}

/// Everything there is to know of a thing, beside what is worn now.
fn describe(ui: &mut Ui, desk: &mut Desk, g: &Game, i: &Item, x: i32, compare: bool) {
    desk.shown = Some(*i);
    desk.window = Vec2::new((x + 106) as f32 / ui.c.w as f32, 88.0 / ui.c.h as f32);
    desk.turned += Vec2::new(ui.said.turn.0, ui.said.turn.1);
    let ink = rare_ink(i.rare());
    ui.c.rect(x, 34, 1, 108, LINE);
    let mut y = 148;
    for l in wrap(&i.name(), 100) { ui.c.bold(x + 6, y, 2, ink, &l); y += 20 }
    ui.c.text(x + 6, y, 1, DIM, &if matches!(i, Item::Fit { .. }) { i.rare().name().to_string() } else { format!("{}  LEVEL {}", i.rare().name(), i.level()) });
    if let (true, Some(n)) = (i.level() > g.hero.life.level + 2, Some(())) { let () = n; ui.c.right(x + 206, y, 1, BAD, "OVER YOUR HEAD") }
    y += 14;
    let other = if compare { rival(g, i).filter(|o| o.tag() != i.tag()) } else { None };
    let mut line = |ui: &mut Ui, name: &str, v: f32, was: Option<f32>, less: bool, unit: &str| {
        ui.c.text(x + 6, y, 1, DIM, name);
        let d = was.map_or(0.0, |w| v - w);
        let same = d.abs() < v.abs().max(0.05) * 0.02;
        let ink = if same { PALE } else if (d > 0.0) != less { GOOD } else { BAD };
        ui.c.right(x + 158, y, 1, ink, &format!("{}{unit}", number(v)));
        if !same { ui.c.right(x + 206, y, 1, ink, &format!("{}{}", if d > 0.0 { "+" } else { "-" }, number(d.abs()))) }
        y += 11;
    };
    let mut say: Vec<(String, Ink)> = Vec::new();
    match i {
        Item::Gun { seed, wear, .. } => {
            let (a, b) = (seed.build(), other.and_then(|o| if let Item::Gun { seed, .. } = o { Some(seed.build()) } else { None }));
            let b = b.as_ref();
            let shots = |s: &oz_core::arsenal::Resolved| 60.0 / s.interval.max(0.01);
            line(ui, "HARM", a.stats.damage, b.map(|b| b.stats.damage), false, &if a.stats.pellets > 1 { format!(" X{}", a.stats.pellets) } else { String::new() });
            line(ui, "A SECOND", a.a_second(), b.map(|b| b.a_second()), false, "");
            line(ui, "SHOTS A MINUTE", shots(&a.stats), b.map(|b| shots(&b.stats)), false, "");
            line(ui, "MAGAZINE", f32::from(a.stats.mag), b.map(|b| f32::from(b.stats.mag)), false, "");
            line(ui, "RELOAD", a.stats.reload, b.map(|b| b.stats.reload), true, " S");
            line(ui, "SPREAD", a.stats.spread.to_degrees(), b.map(|b| b.stats.spread.to_degrees()), true, "");
            line(ui, "HEARD FROM", a.loud(), b.map(|b| b.loud()), true, " M");
            let f = seed.maker.facts();
            say.push((format!("{} {}. EATS {}, YOU HAVE {}.", f.name, seed.kind.name(), a.ammo.name(), g.hero.life.bag.has(a.ammo)), PALE));
            if a.element != Element::None { let c = a.element.rgb(); say.push((format!("{}: {:.0}% OF HITS TAKE HOLD.", a.element.name(), a.takes * 100.0), [(c[0].min(1.0) * 255.0) as u8, (c[1].min(1.0) * 255.0) as u8, (c[2].min(1.0) * 255.0) as u8, 255])) }
            say.push((f.says.into(), AMBER));
            if let Some(t) = a.tale { say.push((t.into(), ink)) } else { say.push((f.motto.into(), DIM)) }
            worn_line(&mut say, *wear);
        }
        Item::Fit { fit, .. } => {
            say.push((fit.about(), PALE));
            say.push((format!("GOES ON: {}.", PLACES[usize::from(fit.place)]), DIM));
            if let Some((s, gun)) = g.gun_for(*fit).and_then(|s| Some((s, g.gun_at(s)?))) {
                let would = fit.on(&gun.def).map_or(gun.clone(), |at| gun.seed.with(usize::from(fit.place), at).build());
                let (a, b) = (&would.stats, &gun.stats);
                line(ui, "HARM", a.damage, Some(b.damage), false, "");
                line(ui, "MAGAZINE", f32::from(a.mag), Some(f32::from(b.mag)), false, "");
                line(ui, "RELOAD", a.reload, Some(b.reload), true, " S");
                line(ui, "SPREAD", a.spread.to_degrees(), Some(b.spread.to_degrees()), true, "");
                line(ui, "KICK", a.recoil * 100.0, Some(b.recoil * 100.0), true, "");
                line(ui, "REACH", a.range, Some(b.range), false, " M");
                line(ui, "HEARD FROM", would.loud(), Some(gun.loud()), true, " M");
                say.push((format!("AS IT WOULD BE ON YOUR {} GUN.", if s == Slot::Gun(0) { "FIRST" } else { "SECOND" }), AMBER));
            } else { say.push(("IT GOES ON NEITHER OF YOUR GUNS.".into(), BAD)) }
        }
        Item::Blade { seed, wear } => {
            let (a, b) = (seed.build(), other.and_then(|o| if let Item::Blade { seed, .. } = o { Some(seed.build()) } else { None }));
            let b = b.as_ref();
            line(ui, "HARM", a.harm, b.map(|b| b.harm), false, "");
            line(ui, "STAGGERS", a.shake, b.map(|b| b.shake), false, "");
            line(ui, "QUICKNESS", a.haste * 100.0, b.map(|b| b.haste * 100.0), false, "%");
            line(ui, "REACH", a.facts().reach, b.map(|b| b.facts().reach), false, " M");
            line(ui, "BLOCKS", a.facts().guard * 100.0, b.map(|b| b.facts().guard * 100.0), false, "%");
            if a.element != Element::None { say.push((format!("{}: {:.0}% OF HITS TAKE HOLD.", a.element.name(), a.takes * 100.0), AMBER)) }
            say.push((a.facts().about.into(), DIM));
            worn_line(&mut say, *wear);
        }
        Item::Plate { seed, wear } => {
            let (a, b) = (seed.build(), other.and_then(|o| if let Item::Plate { seed, .. } = o { Some(seed.build()) } else { None }));
            let b = b.as_ref();
            line(ui, "TAKES FOR YOU", a.guard, b.map(|b| b.guard), false, "");
            line(ui, "MENDS AFTER", a.waits, b.map(|b| b.waits), true, " S");
            line(ui, "KEEPS THE COLD OUT", a.warm * 100.0, b.map(|b| b.warm * 100.0), false, "%");
            worn_line(&mut say, *wear);
        }
        Item::Core { seed } => {
            for p in seed.build().gives { say.push((p.name().into(), AMBER)); say.push((p.about().into(), DIM)) }
        }
    }
    let mut y = y + 4;
    for (s, ink) in say { if y + (wrap(&s, 200).len() as i32 - 1) * 10 < ui.c.h - 36 { y = ui.c.block(x + 6, y, 200, ink, &s) + 1 } }
    ui.c.right(x + 206, ui.c.h - 27, 1, DIM, &format!("{:.1} KG   WORTH {}", i.kilograms(), i.worth()));
}
fn worn_line(say: &mut Vec<(String, Ink)>, wear: f32) {
    if wear > 0.12 { say.push((format!("{} WEAR IT DOWN TO {:.0}%. CLEAN IT AT A BENCH.", if wear > 0.6 { "GRIT AND RUST" } else { "DIRT AND DUST" }, (1.0 - wear * 0.5) * 100.0), if wear > 0.6 { BAD } else { DIM })) }
}

/// Everything that is worn has a place, each with its name.
const WORN: [(Slot, &str); 5] = [(Slot::Gun(0), "FIRST GUN"), (Slot::Gun(1), "SECOND GUN"), (Slot::Blade, "BLADE"), (Slot::Plate, "PLATE"), (Slot::Core, "CORE")];
/// Ids of the first thing worn, and of the first in the pack.
const ON_YOU: u32 = 1;
const IN_PACK: u32 = 100;

/// What is in the pack that goes there, the best first.
fn fitting(g: &Game, s: Slot) -> Vec<usize> {
    let items = &g.hero.life.bag.items;
    let mut all: Vec<usize> = (0..items.len()).filter(|n| Game::goes_in(&items[*n], s)).collect();
    all.sort_by(|a, b| merit(&items[*b]).total_cmp(&merit(&items[*a])));
    all
}

/// What is worn and what is carried. Choosing a place shows what would go there; the pointer pulls things about.
fn gear(ui: &mut Ui, desk: &mut Desk, g: &mut Game, side: i32) -> String {
    if let Some(s) = desk.fits && desk.more.is_none() && ui.back() { desk.fits = None; ui.go_to(ON_YOU + WORN.iter().position(|w| w.0 == s).unwrap_or(0) as u32) }
    ui.c.text(12, 38, 1, AMBER, "ON YOU");
    let mut looks: Option<(Slot, bool)> = None;
    let mut acts: Option<(Slot, Did)> = None;
    let mut places: Vec<([i32; 4], Slot)> = Vec::new();
    let blocked = desk.more.is_some();
    let pulls = desk.pulls.and_then(|s| g.worn(s).copied());
    for (n, (s, name)) in WORN.iter().enumerate() {
        let at = [12, 50 + n as i32 * 50, 104, 46];
        let did = if blocked { Did { on: desk.more == Some(*s), ..Did::default() } } else { ui.spot(ON_YOU + n as u32, at, false, true) };
        places.push((at, *s));
        let i = g.worn(*s).copied();
        cell(ui, desk, at, i.as_ref(), did.on || desk.fits == Some(*s), name, (false, false, 0));
        if let Some(w) = i.map(|i| i.wear()).filter(|w| *w > 0.02) { ui.c.rect(at[0] + 2, at[1] + 41, 100, 2, LINE); ui.c.rect(at[0] + 2, at[1] + 41, (100.0 * (1.0 - w)) as i32, 2, if w > 0.6 { BAD } else { DIM }) }
        // Where what is pulled along could go.
        if pulls.is_some_and(|p| Game::goes_in(&p, *s)) { ui.c.frame(at[0], at[1], at[2], at[3], GOOD) }
        if did.on { looks = Some((*s, false)); if did.accept || did.alt || did.more || did.drop { acts = Some((*s, did)) } }
    }
    if !blocked && desk.fits.is_none() {
        // How many parts in the pack would go on one of the two.
        let spare: usize = (0..2).filter_map(|n| g.gun_at(Slot::Gun(n))).map(|gun| (0..oz_core::arsenal::SLOT_COUNT).map(|p| g.spare(&gun, p)).sum::<usize>()).max().unwrap_or(0);
        if ui.row(82, 12, ui.c.h - 34, 104, AMBER, "GUNSMITH", &if spare > 0 { format!("+{spare}") } else { String::new() }).accept { desk.to = Some(Open::Smith(Slot::Gun(u8::from(g.hero.life.hand == crate::sim::body::Hand::Gun(1))))) }
    }
    let l = &g.hero.life;
    let kg = g.hero.carries();
    let items = l.bag.items.clone();
    let shown: Vec<usize> = desk.fits.map_or_else(|| (0..items.len()).collect(), |s| fitting(g, s));
    let title = match desk.fits { Some(s) => format!("{}: {} TO CHOOSE FROM", WORN.iter().find(|w| w.0 == s).map_or("", |w| w.1), shown.len()), None => format!("IN THE PACK: {}", items.len()) };
    ui.c.text(128, 38, 1, AMBER, &title);
    let kilos = l.bag.kilograms();
    ui.c.right(side - 10, 38, 1, if g.hero.laden() { BAD } else { DIM }, &format!("{kilos:.0} OF {kg:.0} KG"));
    ui.c.rect(side - 92, 47, 82, 2, LINE);
    ui.c.rect(side - 92, 47, ((82.0 * kilos / kg.max(1.0)) as i32).min(82), 2, if g.hero.laden() { BAD } else { AMBER });
    let cols = ((side - 134) / 72).max(2);
    let rows = (ui.c.h - 52 - 40) / 46;
    // Rows of cells, the one that is chosen always among them.
    let on = ui.at.checked_sub(IN_PACK).and_then(|id| shown.iter().position(|n| *n as u32 == id)).map(|n| n as i32);
    let row = on.map_or(0, |n| n / cols);
    let off = (row - rows + 1).max(0);
    if shown.is_empty() { ui.c.block(134, 70, 200, DIM, if desk.fits.is_some() { "NOTHING IN THE PACK GOES THERE." } else { "NOTHING BUT WHAT YOU WEAR. LOOK IN CUPBOARDS. LOOK UNDER THE STAIRS. THE BEST OF IT IS ON ROOFS." }); }
    for (k, n) in shown.iter().enumerate() {
        let (i, s) = (&items[*n], Slot::Bag(*n));
        let (cx, cy) = (k as i32 % cols, k as i32 / cols - off);
        let at = [128 + cx * 72, 52 + cy * 46, 69, 43];
        let seen = cy >= 0 && cy < rows;
        let did = if blocked { Did { on: desk.more == Some(s), ..Did::default() } } else { ui.spot(IN_PACK + *n as u32, at, false, seen) };
        if !seen { continue }
        places.push((at, s));
        cell(ui, desk, at, Some(i), did.on, "", (g.hero.life.bag.is_kept(i), g.hero.life.bag.is_junk(i), better(g, i)));
        if did.on { looks = Some((s, true)); if did.accept || did.alt || did.more || did.drop { acts = Some((s, did)) } }
    }
    let y = ui.c.h - 34;
    if !blocked && desk.fits.is_none() {
        if ui.row(80, 128, y, 112, PALE, "SORT", desk.order.name()).accept { g.hero.life.bag.sort(desk.order); desk.order = desk.order.next() }
        if ui.row(81, 244, y, (side - 254).max(100), PALE, "JUNK ALL THAT IS PLAIN", "").accept { g.mark_junk() }
    }
    if let Some((s, compare)) = looks && let Some(i) = g.worn(s).copied() { describe(ui, desk, g, &i, side, compare) }
    if let Some((s, did)) = acts {
        match s {
            _ if did.drop => if !g.throw_down(s) { ui.deny() },
            Slot::Bag(n) if did.accept => match desk.fits.take() {
                Some(to) => { g.put_item(s, to); ui.go_to(ON_YOU + WORN.iter().position(|w| w.0 == to).unwrap_or(0) as u32) }
                None => { let hand = g.free_hand(); g.wear(n, hand) }
            },
            Slot::Bag(n) if did.alt => g.hero.life.bag.mark_next(n),
            // Pressed once more, the place that is open shuts.
            _ if did.accept && desk.fits == Some(s) => desk.fits = None,
            _ if did.accept => match fitting(g, s).first() { Some(best) => { desk.fits = Some(s); ui.go_to(IN_PACK + *best as u32) } None => ui.deny() },
            _ if did.more && g.worn(s).is_some_and(|i| !ways_with(g, s, i, false).is_empty()) => desk.more = Some(s),
            _ => {}
        }
    }
    if let Some(s) = desk.more { more(ui, desk, g, s) } else { pull(ui, desk, g, &places, side) }
    let ways = |s: Slot| g.worn(s).is_some_and(|i| !ways_with(g, s, i, false).is_empty());
    match looks {
        _ if blocked => "(A) CHOOSE   (B) BACK".into(),
        Some((Slot::Bag(_), _)) if desk.fits.is_some() => "(A) PUT IT THERE   (RT) DROP   (RS) TURN IT   (B) BACK".into(),
        Some((Slot::Bag(_), _)) => "(A) PUT IT ON   (X) KEEP OR JUNK   (Y) MORE   (RT) DROP   (B) BACK".into(),
        Some((s, _)) => format!("{}{}{}(B) BACK", if fitting(g, s).is_empty() { "" } else { "(A) CHANGE IT   " }, if ways(s) { "(Y) MORE   " } else { "" }, if s != Slot::Blade && g.worn(s).is_some() { "(RT) DROP   " } else { "" }),
        None => "(A) CHOOSE   (B) BACK".into(),
    }
}

/// What the pointer pulls along: from the pack onto a place, from there back into the pack, or out of
/// both, beside the thing that is shown, to throw it down.
fn pull(ui: &mut Ui, desk: &mut Desk, g: &mut Game, places: &[([i32; 4], Slot)], side: i32) {
    let (Some(from), Some(at)) = (ui.said.pulls, ui.said.at) else { desk.pulls = None; return };
    let under = |p| places.iter().find(|(r, _)| super::ui::inside(r, p)).map(|(_, s)| *s);
    if desk.pulls.is_none() { desk.pulls = under(from).filter(|s| g.worn(*s).is_some()) }
    let Some((s, i)) = desk.pulls.and_then(|s| Some((s, *g.worn(s)?))) else { return };
    let out = [side + 8, 40, ui.c.w - side - 16, 60];
    let can_go = s != Slot::Blade;
    if can_go {
        let over = at.0 >= side;
        ui.c.rect(out[0], out[1], out[2], out[3], if over { [74, 52, 30, 235] } else { [12, 12, 18, 215] });
        ui.c.frame(out[0], out[1], out[2], out[3], if over { AMBER } else { LINE });
        ui.c.centred(out[0] + out[2] / 2, out[1] + 26, 1, if over { PALE } else { DIM }, "LET GO HERE TO DROP IT");
    }
    if ui.said.lets_go {
        desk.pulls = None;
        let to = under(at);
        let done = match to {
            _ if to == Some(s) => return,
            _ if at.0 >= side => g.throw_down(s),
            Some(to) if !matches!((s, to), (Slot::Bag(_), Slot::Bag(_))) => g.put_item(s, to),
            None if at.0 > 120 && !matches!(s, Slot::Bag(_)) => g.take_off(s),
            _ => return,
        };
        if done { desk.fits = None; ui.heard.push(super::ui::Heard::Accept) } else { ui.deny() }
        return;
    }
    desk.icons.item(&mut ui.c, &i, [at.0 - 32, at.1 - 16, 64, 32], 0.9);
}

/// Id of the first entry of what else can be done with a thing.
const MORE: u32 = 60;

/// Everything else that can be done with a thing just now, each with its number for [`more`].
fn ways_with(g: &Game, s: Slot, i: &Item, bench: bool) -> Vec<(String, u8)> {
    let mates: Vec<(u8, String)> = g.mates.iter().map(|m| (m.id, m.name.clone())).collect();
    let bag = matches!(s, Slot::Bag(_));
    let mut all: Vec<(String, u8)> = Vec::new();
    if matches!(i, Item::Gun { .. }) { all.push(("PARTS AND PAINT".into(), 6)) }
    if bag { all.push(("PUT IT ON".into(), 0)); if matches!(i, Item::Gun { .. }) { all.push(("IN THE OTHER HAND".into(), 1)) } }
    if i.wear() > 0.02 { all.push((if bench { "CLEAN AND MEND IT" } else { "MEND IT (AT A BENCH)" }.into(), 2)) }
    if bag {
        for (id, name) in &mates { all.push((format!("GIVE IT TO {name}"), 10 + id)); all.push((format!("TRADE IT WITH {name}"), 20 + id)) }
        all.push(("TAKE IT APART".into(), 3));
        all.push(("THROW IT DOWN".into(), 4));
    } else if !matches!(s, Slot::Blade) { all.push(("TAKE IT OFF".into(), 5)) }
    if !mates.is_empty() { all.push(("SHOW IT TO EVERYBODY".into(), 7)) }
    all
}

/// The list of what else can be done with a thing. It always opens at its first entry: at the last one
/// used, a quick press would take the next thing apart as well.
fn more(ui: &mut Ui, desk: &mut Desk, g: &mut Game, s: Slot) {
    let Some(i) = g.worn(s).copied() else { desk.more = None; return };
    let (bench, _) = g.near_work();
    let all = ways_with(g, s, &i, bench);
    if all.is_empty() { desk.more = None; ui.deny(); return }

    let (w, y0) = (196, 60);
    let x = 150;
    ui.panel([x, y0, w, 26 + all.len() as i32 * 17], &short(&i.name(), 30));
    let mut did = None;
    for (n, (t, k)) in all.iter().enumerate() { if ui.row(MORE + n as u32, x + 6, y0 + 21 + n as i32 * 17, w - 12, PALE, t, "").accept { did = Some(*k) } }
    if ui.back() { (desk.more, ui.at) = (None, MORE); return }
    let Some(k) = did else { return };
    (desk.more, ui.at) = (None, MORE);
    match (k, s) {
        (0 | 1, Slot::Bag(n)) => { let a = g.free_hand(); g.wear(n, if k == 0 { a } else { 1 - a }) }
        (2, _) => if bench { g.begin(Doing::Mend(s)); desk.away = true } else { g.toast("ONLY AT A BENCH"); ui.deny() },
        (3, Slot::Bag(n)) => g.scrap(n),
        (4, Slot::Bag(n)) => g.toss(n),
        (5, _) => { g.take_off(s); }
        (6, _) => desk.to = Some(Open::Smith(s)),
        (7, _) => g.show_all(i),
        (id, _) if id >= 20 => { g.trade_with(id - 20); desk.lays = Some(i); desk.to = Some(Open::World(Page::Trade)) }
        (id, Slot::Bag(n)) if id >= 10 => g.give_item(n, Some(id - 10)),
        _ => {}
    }
}

fn eaten(s: Stuff) -> String {
    let e = s.facts().eaten;
    let mut t = String::new();
    for (v, n) in [(e.charge, "CHARGE"), (e.warmth, "WARMTH"), (e.health, "HEALTH")] { if v != 0.0 { t.push_str(&format!("+{v:.0} {n}  ")) } }
    if e.cheer_seconds > 0.0 { t.push_str(&format!("GOOD SPIRITS FOR {:.0} MINUTES", e.cheer_seconds / 60.0)) }
    t
}

fn heap_cell(ui: &mut Ui, desk: &mut Desk, at: [i32; 4], s: Stuff, many: u16, on: bool) {
    let [x, y, w, h] = at;
    ui.c.rect(x, y, w, h, if on { [60, 46, 32, 240] } else { [18, 18, 26, 225] });
    if on { ui.c.frame(x, y, w, h, AMBER) }
    let k = if many == 0 { 0.25 } else { 1.0 };
    desk.icons.stuff(&mut ui.c, s, [x + 4, y + 3, 34, h - 6], k);
    // Under the heading of rounds they need not be called that again.
    ui.c.text(x + 42, y + 5, 1, fade(PALE, k), s.name().strip_suffix(" ROUNDS").unwrap_or(s.name()));
    ui.c.text(x + 42, y + 17, 1, fade(AMBER, k), &many.to_string());
}

fn heaps(ui: &mut Ui, desk: &mut Desk, g: &mut Game) -> String {
    let w = ui.c.w;
    let groups = [("TO MAKE THINGS OF", vec![Sort::Material]), ("ROUNDS", vec![Sort::Ammo]), ("TO EAT AND TO COOK", vec![Sort::Raw, Sort::Meal]), ("TO MEND WITH, TO THROW, TO SPEND", vec![Sort::Aid, Sort::Thrown, Sort::Money, Sort::Sun])];
    let mut y = 36;
    let mut on = None;
    let wide = (w - 24) / 6;
    for (name, sorts) in groups {
        ui.c.text(12, y, 1, AMBER, name);
        y += 11;
        let all: Vec<Stuff> = Stuff::ALL.into_iter().filter(|s| sorts.contains(&s.facts().sort)).collect();
        for (n, s) in all.iter().enumerate() {
            let at = [12 + (n as i32 % 6) * wide, y + (n as i32 / 6) * 31, wide - 4, 28];
            let did = ui.spot(1 + *s as u32, at, false, true);
            heap_cell(ui, desk, at, *s, g.hero.life.bag.has(*s), did.on);
            if s == &g.hero.life.item { ui.c.right(at[0] + at[2] - 4, at[1] + 17, 1, GOOD, "READY") }
            if did.on { on = Some((*s, did)) }
        }
        y += (all.len() as i32 + 5) / 6 * 31 + 5;
    }
    let Some((s, did)) = on else { return "(B) BACK".into() };
    let f = s.facts();
    let yy = ui.c.h - 42;
    ui.c.rect(0, yy - 4, w, 30, SHADE);
    ui.c.bold(12, yy, 1, PALE, f.name);
    ui.c.text(110, yy, 1, DIM, f.about);
    ui.c.text(110, yy + 11, 1, GOOD, &eaten(s));
    ui.c.right(w - 12, yy, 1, DIM, &format!("{:.2} KG   WORTH {}", f.kilograms, f.worth));
    let have = g.hero.life.bag.has(s);
    let use_now = !eaten(s).is_empty() || f.sort == Sort::Aid;
    if did.accept { if s.handy() { g.hero.life.item = s } else if use_now && have > 0 { if g.swallow(s) { let _ = have; } } else { ui.deny() } }
    if did.alt && use_now && have > 0 { let _ = g.swallow(s); }
    if did.more && have > 0 {
        let many = if f.sort == Sort::Ammo || f.sort == Sort::Money { (have / 2).max(1) } else { have.min(5) };
        if g.mates.is_empty() { g.toss_heap(s, many) } else { g.give_heap(s, many, None) }
    }
    let give = if g.mates.is_empty() { "THROW SOME DOWN" } else { "GIVE SOME TO WHOEVER IS NEAREST" };
    format!("{}{}(Y) {give}   (B) BACK", if s.handy() { "(A) HAVE IT READY   " } else if use_now { "(A) TAKE ONE   " } else { "" }, if s.handy() && use_now { "(X) TAKE ONE   " } else { "" })
}

/// How one gets to a place at once, and what that would be called.
enum Ride { To(u8), Train(IVec2) }
fn ride(g: &Game, s: &Sign) -> Option<(Ride, String)> {
    match s.look {
        Look::Mate { .. } if s.who == g.me => None,
        Look::Mate { .. } => Some((Ride::To(s.who), format!("GO TO {}", s.name))),
        Look::Place(_) => { let k = g.known.iter().find(|k| k.spot == s.at)?; g.fare(k).map(|f| (Ride::Train(k.at), format!("TAKE THE TRAIN, {f} TOKENS"))) }
        _ => None,
    }
}

/// The map. What is under the cross, or under the pointer, is what the buttons are for: one press to go
/// there, one for a note, one to be there. Up and down walk from one thing worth knowing to the next.
fn map(ui: &mut Ui, desk: &mut Desk, g: &mut Game, now: f32) -> String {
    let (w, h) = (ui.c.w, ui.c.h);
    let flat = |p: Vec3| Vec2::new(p.x, p.z);
    let (mut mid, mut scale) = desk.map.unwrap_or((flat(g.hero.at), 0.36));
    desk.atlas.tick(g, 1.0 / 60.0);
    let area = [10, 34, w - 186, h - 54];
    let v = View { mid, scale, at: area, yaw: 0.0, round: false };
    ui.c.rect(area[0], area[1], area[2], area[3], [15, 15, 21, 255]);
    // Paper nobody has drawn on yet.
    for y in (0..area[3]).step_by(6) { for x in ((y / 6 % 2 * 3)..area[2]).step_by(6) { ui.c.dot(area[0] + x, area[1] + y, [32, 31, 40, 255]) } }
    desk.atlas.land(&mut ui.c, g, &v);
    let (a, b) = (v.from((area[0], area[1])), v.from((area[0] + area[2], area[1] + area[3])));
    let net = if scale > 0.3 { 250.0 } else { 1000.0 };
    for i in (a.x / net).ceil() as i32..=(b.x / net) as i32 { let x = v.to(Vec2::new(i as f32 * net, 0.0)).0; if x > area[0] && x < area[0] + area[2] { ui.c.rect(x, area[1], 1, area[3], [255, 240, 210, 14]) } }
    for i in (a.y / net).ceil() as i32..=(b.y / net) as i32 { let y = v.to(Vec2::new(0.0, i as f32 * net)).1; if y > area[1] && y < area[1] + area[3] { ui.c.rect(area[0], y, area[2], 1, [255, 240, 210, 14]) } }
    let all = signs::all(g);
    signs::on_map(&mut ui.c, g, &desk.atlas, &v, &all, false, g.hero.yaw, now);

    // What is worth knowing, for the list beside it.
    let me = Sign { at: g.hero.at, look: Look::Mate { down: false }, ink: PALE, name: "YOU".into(), yaw: g.hero.yaw, who: g.me };
    let mut list: Vec<&Sign> = vec![&me];
    let rank = |s: &Sign| match s.look { Look::Mate { .. } => 0, Look::Way { .. } => 1, Look::Errand { story } => 3 - i32::from(story), Look::Ping { .. } => 4, Look::Camp => 5, Look::Car => 6, Look::Note(_) => 7, _ => 8 };
    let mut rest: Vec<&Sign> = all.iter().filter(|s| !matches!(s.look, Look::Foe(_))).collect();
    rest.sort_by_key(|s| (rank(s), s.at.distance(g.hero.at) as i32));
    list.extend(rest);

    // ---- What is meant ----
    let over = ui.said.at.filter(|p| v.holds(*p));
    let push = Vec2::new(ui.said.turn.0, ui.said.turn.1);
    let drags = over.is_some() && ui.said.drags;
    if ui.said.moved || ui.said.click { desk.pointed = over.is_some() } else if ui.said.step.is_some() || push != Vec2::ZERO && !drags { desk.pointed = false }
    let focus = over.filter(|_| desk.pointed).map_or(desk.fly.unwrap_or(mid), |p| v.from(p));
    // Several may be in one spot: then it is the one chosen in the list.
    let row = ui.at.checked_sub(100).filter(|_| !desk.pointed).and_then(|n| list.get(n as usize).copied()).filter(|s| flat(s.at).distance(focus) * scale < 11.0);
    let near = row.or_else(|| all.iter().rev().filter(|s| flat(s.at).distance(focus) * scale < 11.0).min_by(|a, b| flat(a.at).distance(focus).total_cmp(&flat(b.at).distance(focus))));
    let meant = near.map_or(focus, |s| flat(s.at));
    let (cx, cy) = v.to(if desk.fly.is_some() { mid } else { meant });
    if v.holds((cx, cy)) {
        let r = if near.is_some() { 9 + ((now * 4.0).sin() * 1.4) as i32 } else { 5 };
        for (sx, sy) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] { for k in 0..4 { for (dx, dy) in [(r - k, r), (r, r - k)] { ui.c.dot(cx + sx * dx + 1, cy + sy * dy + 1, [0, 0, 0, 200]); ui.c.dot(cx + sx * dx, cy + sy * dy, if near.is_some() { AMBER } else { PALE }) } } }
    }
    let c = chunk_of(Vec3::new(meant.x, 0.0, meant.y));
    let known = g.seen.contains(&c);
    let level = crate::sim::world::level_at(meant);
    let name = near.map_or_else(|| if known { g.places.world.land(c).name().to_string() } else { "NOBODY HAS BEEN THERE".into() }, |s| s.name.clone());
    let way = near.and_then(|s| ride(g, s));
    // A label beside it, that stays on the map.
    let far = distance(flat(g.hero.at).distance(meant));
    let wide = (canvas::width(&name)).max(canvas::width(&format!("{far}   LEVEL {level}"))) + 14;
    let (lx, ly) = ((cx + 15).min(area[0] + area[2] - wide - 3).max(area[0] + 3), (cy - 12).clamp(area[1] + 3, area[1] + area[3] - 30));
    ui.c.plate(lx, ly, wide, 26, [12, 12, 18, 226], near.map_or(LINE, |s| s.ink));
    ui.c.text(lx + 7, ly + 4, 1, near.map_or(PALE, |s| s.ink), &name);
    ui.c.text(lx + 7, ly + 14, 1, if level > g.hero.life.level + 2 { BAD } else { DIM }, &format!("{far}   LEVEL {level}"));
    ui.c.frame(area[0], area[1], area[2], area[3], LINE);
    ui.c.bold(area[0] + area[2] / 2 - 2, area[1] + 4, 1, [236, 110, 88, 255], "N");
    // How long a hundred metres are, or a thousand.
    let ruler = if scale > 0.3 { 100.0 } else if scale > 0.08 { 500.0 } else { 2000.0 };
    let long = (ruler * scale) as i32;
    ui.c.rect(area[0] + 8, area[1] + area[3] - 9, long, 2, PALE);
    ui.c.text(area[0] + 12 + long, area[1] + area[3] - 12, 1, PALE, &distance(ruler));

    // ---- What is worth knowing, beside it ----
    let x = w - 170;
    let mut row_of: Option<usize> = None;
    let mut fly = None;
    let (hero, stepped, clicked) = (g.hero.at, ui.said.step.is_some(), ui.said.click);
    let mut chosen = false;
    ui.list(100, [x, 34, 160, h - 54 - 74], 17, list.len(), |ui, n, at, did| {
        let s = list[n];
        ui.plate(at, did.on);
        signs::in_row(&mut ui.c, s, at[0] + 12, at[1] + 8);
        ui.c.text(at[0] + 23, at[1] + 5, 1, if did.on { PALE } else { s.ink }, &cut(&s.name, 15));
        if n > 0 { ui.c.right(at[0] + at[2] - 4, at[1] + 5, 1, DIM, &distance(s.at.distance(hero))) }
        if did.on { row_of = Some(n); chosen = did.accept; if stepped || did.accept && clicked { fly = Some(flat(s.at)) } }
    });
    if fly.is_some() { desk.pointed = false; desk.fly = fly }
    let errand = near.filter(|s| matches!(s.look, Look::Errand { .. })).or_else(|| row_of.map(|n| list[n])).and_then(|s| g.quests.iter().find(|q| q.at == s.at && matches!(s.look, Look::Errand { .. }))).cloned();
    let y = h - 90;
    ui.c.plate(x, y, 160, 70, [12, 12, 18, 226], LINE);
    if let Some(q) = &errand {
        ui.c.text(x + 6, y + 5, 1, AMBER, &cut(&q.name, 25));
        let mut yy = y + 16;
        for l in wrap(&q.about, 148).iter().take(3) { ui.c.text(x + 6, yy, 1, DIM, l); yy += 10 }
        ui.c.text(x + 6, y + 48, 1, GOOD, &q.line());
        ui.c.text(x + 6, y + 58, 1, rare_ink(q.least), &format!("{} TOKENS, SOMETHING {}", q.pays, q.least.name()).chars().take(25).collect::<String>());
    } else {
        for (i, (a, b)) in [("KNOWN", format!("{:.1} KM2", g.seen.len() as f32 * 64.0 * 64.0 / 1.0e6)), ("PLACES", g.known.len().to_string()), ("TO DO", g.quests.len().to_string()), ("NOTES", g.notes.len().to_string())].iter().enumerate() { ui.c.text(x + 6, y + 8 + i as i32 * 14, 1, DIM, a); ui.c.right(x + 152, y + 8 + i as i32 * 14, 1, PALE, b) }
    }

    // ---- What was pressed ----
    let on_ground = |g: &Game, p: Vec2| Vec3::new(p.x, g.places.ground(p.x, p.y), p.y);
    let press = chosen && !clicked || ui.said.accept || over.is_some() && clicked;
    if press && let Some(s) = near && matches!(s.look, Look::Way { mine: true }) { g.set_mark(s.at) } else if press { let p = near.map_or_else(|| on_ground(g, meant), |s| s.at); g.set_mark(p) }
    if ui.said.alt { let p = on_ground(g, meant); g.next_note(p) }
    let story = errand.as_ref().is_some_and(|q| q.chapter.is_some());
    if ui.said.more {
        match (&way, &errand) {
            (Some((Ride::To(who), _)), _) => { g.go_to(*who); desk.away = true }
            (Some((Ride::Train(to), _)), _) => { g.take_train(*to); desk.away = true }
            (None, Some(q)) if !story => if desk.lets_go == Some(q.id) { g.ask(Ask::Drop { quest: q.id }); desk.lets_go = None } else { desk.lets_go = Some(q.id); g.toast("ONCE MORE LETS IT GO") },
            _ => { desk.fly = Some(flat(g.hero.at)); desk.pointed = false }
        }
    }
    // The wheel holds on to what is under the pointer.
    if ui.said.zoom != 0.0 { let k = (1.0 + 0.25 * ui.said.zoom).clamp(0.5, 1.6); let was = scale; scale = (scale * k).clamp(0.025, 2.4); if let (true, Some(p)) = (desk.pointed, over) { let at = v.from(p); mid = at + (mid - at) * (was / scale) } }
    if push != Vec2::ZERO { mid += push / scale; desk.fly = None } else if desk.fly.is_none() && !desk.pointed && let Some(s) = near { mid += (flat(s.at) - mid) * 0.16 }
    if let Some(to) = desk.fly { mid += (to - mid) * 0.2; if mid.distance(to) * scale < 0.6 { mid = to; desk.fly = None } }
    let reach = 60_000.0;
    desk.map = Some((mid.clamp(Vec2::splat(-reach), Vec2::splat(reach)), scale));
    let third = way.map_or_else(|| if errand.is_some() && !story { "LET IT GO".to_string() } else { "BACK TO YOU".into() }, |w| w.1);
    format!("(A) {}   (X) NOTE   (Y) {third}   (LS) MOVE   (LT) (RT) FARTHER, NEARER   (B) BACK", if near.is_some_and(|s| matches!(s.look, Look::Way { mine: true })) { "NO MARK" } else { "GO HERE" })
}

/// Across a table from a friend. What one lays down is only given once both have shaken on it.
fn trade(ui: &mut Ui, desk: &mut Desk, g: &mut Game) -> String {
    let (w, h) = (ui.c.w, ui.c.h);
    if let Some(who) = g.wants_to_trade() { g.trade_with(who) }
    let Some(t) = g.trades().cloned() else {
        // It takes a moment until the table is there; when both have shaken, it is gone again.
        desk.empty += 1;
        if desk.empty > 40 { (desk.away, desk.empty, desk.lays, desk.picks) = (true, 0, None, None) }
        return "(B) BACK".into();
    };
    desk.empty = 0;
    if let Some(i) = desk.lays.take() { g.lay_item(i); return "(B) BACK".into() }
    let name = g.name_of(t.across.with);
    let own = chart::ink(chart::paint_of(g, t.across.with));
    ui.c.bold(12, 12, 2, own, &format!("TRADING WITH {name}"));
    let (a, b, c) = (12, w / 3 + 6, w * 2 / 3 + 2);
    let wide = w / 3 - 12;
    // On the left is what either of the two has on them.
    ui.still = desk.picks.is_some();
    let theirs = t.across.carries.all();
    if desk.picks.is_none() {
        let half = wide / 2 - 1;
        for (n, words) in ["YOURS", "THEIRS"].into_iter().enumerate() {
            let at = [a + n as i32 * (half + 2), 32, half, 13];
            let now = desk.theirs == (n == 1);
            ui.c.rect(at[0], at[1], at[2], at[3], if now { [74, 52, 30, 235] } else { [16, 16, 23, 190] });
            ui.c.centred(at[0] + half / 2, at[1] + 3, 1, if now { PALE } else { DIM }, words);
            if ui.said.click && ui.said.at.is_some_and(|p| p.0 >= at[0] && p.0 < at[0] + at[2] && p.1 >= at[1] && p.1 < at[1] + at[3]) { desk.theirs = n == 1 }
        }
        if ui.said.tab != 0 { desk.theirs = !desk.theirs; ui.at = 400; ui.heard.push(super::ui::Heard::Move) }
    }
    ui.c.text(b, 36, 1, AMBER, "YOU GIVE");
    ui.c.text(c, 36, 1, own, if t.across.here { "THEY GIVE" } else { "THEY HAVE NOT SAT DOWN YET" });
    let table_h = h - 50 - 62;
    for (x, i) in [(b, AMBER), (c, own)] { ui.c.plate(x - 3, 46, wide + 6, table_h + 6, [16, 15, 20, 230], fade(i, 0.35)) }
    // What they would like of one's own comes first.
    let asked = |l: &Loot| t.across.wants.contains(&Wish::of(l));
    let mut mine = all_of(&g.hero.life.bag.heaps, &g.hero.life.bag.items);
    mine.sort_by_key(|l| !asked(l));
    let (mut lay, mut wish, mut back, mut look) = (None, None, None, None);
    let area = [a, 48, wide, h - 50 - 24];
    let arrow = |ui: &mut Ui, g: &Game, l: &Loot, at: [i32; 4]| if let Loot::Item(i) = l { mark_better(ui, at[0] + 5, at[1] + at[3] - 8, better(g, i)) };
    if let Some((what, many)) = desk.picks {
        pick(ui, desk, g, &t.mine, area, what, many);
    } else if desk.theirs {
        if theirs.is_empty() { ui.c.block(a + 6, 60, wide - 12, DIM, if t.across.here { "THEY HAVE NOTHING ON THEM THAT THEY WOULD PART WITH." } else { "YOU SEE WHAT THEY HAVE ONCE THEY SIT DOWN." }); }
        ui.list(400, area, 23, theirs.len(), |ui, n, at, did| {
            let l = &theirs[n];
            let wanted = t.wants.contains(&Wish::of(l));
            loot_row(ui, desk, at, l, did.on, if wanted { "ASKED FOR" } else { "" }, true);
            arrow(ui, g, l, at);
            if did.on { if let Loot::Item(i) = l { look = Some((*i, c)) }
                if did.accept { wish = Some(Wish::of(l)) } }
        });
    } else {
        ui.list(400, area, 23, mine.len(), |ui, n, at, did| {
            let l = &mine[n];
            let laid = match l { Loot::Item(i) => t.mine.items.iter().any(|x| x.tag() == i.tag()), Loot::Heap(x) => t.mine.heaps.iter().any(|o| o.what == x.what) };
            loot_row(ui, desk, at, l, did.on, if laid { "ON IT" } else if asked(l) { "WANTED" } else { "" }, true);
            if asked(l) && !did.on { ui.c.frame(at[0], at[1], at[2], at[3], fade(own, 0.7)) }
            if did.on { look = match l { Loot::Item(i) => Some((*i, c)), Loot::Heap(_) => None }; if did.accept || did.alt { lay = Some((n, did.alt)) } }
        });
    }
    let give = t.mine.all();
    ui.list(100, [b, 49, wide, table_h], 23, give.len(), |ui, n, at, did| { loot_row(ui, desk, at, &give[n], did.on, "", true); if did.on { if did.accept { back = Some((n, false)) }
        if did.alt { back = Some((n, true)) } } });
    let get = t.across.theirs.all();
    ui.list(200, [c, 49, wide, table_h], 23, get.len(), |ui, n, at, did| { loot_row(ui, desk, at, &get[n], did.on, "", true); arrow(ui, g, &get[n], at); if did.on && let Loot::Item(i) = &get[n] { look = Some((*i, a)) } });
    if give.is_empty() { ui.c.block(b + 8, 60, wide - 16, DIM, "PICK SOMETHING ON THE LEFT TO LAY IT DOWN. NOTHING IS GIVEN UNTIL YOU BOTH SHAKE."); }
    if get.is_empty() && t.across.here { ui.c.block(c + 8, 60, wide - 16, DIM, "SEE SOMETHING YOU LIKE? OPEN THEIRS AND ASK FOR IT."); }
    // How even it is.
    let (x, y) = (t.mine.worth() as f32, t.across.theirs.worth() as f32);
    let even = if x + y > 0.0 { y / (x + y) } else { 0.5 };
    let yy = h - 58;
    ui.c.text(b, yy, 1, DIM, &format!("WORTH {x:.0}"));
    ui.c.right(c + wide, yy, 1, DIM, &format!("WORTH {y:.0}"));
    let says = if x + y <= 0.0 { "" } else if even < 0.02 { "A GIFT" } else if even > 0.98 { "A GIFT TO YOU" } else if even < 0.42 { "YOU GIVE MORE" } else if even > 0.58 { "THEY GIVE MORE" } else { "ABOUT EVEN" };
    let bar = c + wide - b;
    ui.c.centred(b + bar / 2, yy, 1, PALE, says);
    ui.c.rect(b, yy + 11, bar, 3, LINE);
    ui.c.rect(b, yy + 11, (bar as f32 * (1.0 - even)) as i32, 3, AMBER);
    ui.c.rect(b + (bar as f32 * (1.0 - even)) as i32, yy + 11, bar - (bar as f32 * (1.0 - even)) as i32, 3, own);
    let did = ui.large(80, b, h - 42, wide, if t.across.shook { "TAKE IT BACK" } else { "SHAKE ON IT" });
    ui.c.plate(c, h - 42, wide, 24, if t.across.they_shook { [40, 78, 44, 240] } else { [16, 16, 23, 200] }, if t.across.they_shook { GOOD } else { LINE });
    ui.c.centred(c + wide / 2, h - 34, 1, if t.across.they_shook { PALE } else { DIM }, &if t.across.they_shook { format!("{name} HOLDS OUT A HAND") } else { "NOT YET".to_string() });
    if t.across.shook { ui.c.frame(b - 1, h - 43, wide + 2, 26, GOOD) }
    if let Some((i, at)) = look { super::hud::card(&mut ui.c, &mut desk.icons, g, &i, at + (wide - 164).max(0), 49 + table_h - 140) }
    if did.accept { g.shake() }
    if let Some(w) = wish { g.wish(w) }
    let have = |g: &Game, s: Stuff| g.hero.life.bag.has(s);
    if let Some((n, whole)) = lay { match mine[n] {
        Loot::Item(i) => g.lay_item(i),
        Loot::Heap(x) if whole || x.many == 1 => g.lay_heap(x.what, i32::from(x.many)),
        Loot::Heap(x) => { let on = t.mine.heaps.iter().find(|o| o.what == x.what).map_or(0, |o| o.many); desk.picks = Some((x.what, if on > 0 { on } else { x.many.min(PICK_FIRST) })); desk.picked_at = ui.at }
    } }
    if let Some((n, whole)) = back { match give[n] {
        Loot::Item(i) => g.lay_item(i),
        Loot::Heap(x) if whole || have(g, x.what) == 0 => g.lay_heap(x.what, -i32::from(x.many)),
        Loot::Heap(x) => (desk.picks, desk.picked_at) = (Some((x.what, x.many)), ui.at),
    } }
    if desk.picks.is_some() { "(A) LAY IT DOWN   LEFT RIGHT HOW MANY   (B) NEVER MIND" } else if desk.theirs { "(A) ASK FOR IT   (LB)(RB) YOURS, THEIRS   (B) GET UP" } else { "(A) LAY IT DOWN, OR HOW MANY   (X) ALL OF IT   (LB)(RB) YOURS, THEIRS   (B) GET UP" }.into()
}

/// How many of a heap are offered to begin with, and the ids of what is on that panel.
const PICK_FIRST: u16 = 10;
const PICK: u32 = 300;
/// More of them than this go up and down in larger steps.
const PICK_ONES: u16 = 30;

/// How many of something are to be laid down.
fn pick(ui: &mut Ui, desk: &mut Desk, g: &mut Game, laid: &crate::sim::trade::Offer, at: [i32; 4], what: Stuff, many: u16) {
    let [x, y, w, _] = at;
    let have = g.hero.life.bag.has(what).max(1);
    let on = laid.heaps.iter().find(|o| o.what == what).map_or(0, |o| o.many);
    let mut many = many.clamp(1, have);
    ui.still = false;
    if !(PICK..PICK + 4).contains(&ui.at) { ui.at = PICK }
    ui.panel([x, y, w, 124], what.name());
    desk.icons.stuff(&mut ui.c, what, [x + 10, y + 24, 34, 28], 1.0);
    ui.c.text(x + 54, y + 34, 1, DIM, &format!("YOU HAVE {have}"));
    let r = [x + 6, y + 58, w - 12, 18];
    let did = ui.spot(PICK, r, true, true);
    ui.plate(r, did.on);
    ui.c.text(r[0] + 6, r[1] + 6, 1, AMBER, "<");
    ui.c.right(r[0] + r[2] - 6, r[1] + 6, 1, AMBER, ">");
    ui.c.centred(r[0] + r[2] / 2, r[1] + 3, 2, PALE, &many.to_string());
    let step = if have > PICK_ONES { 5 } else { 1 };
    let mut side = did.side;
    let mut done = did.accept;
    // A click beside the number is less or more of it.
    if done && ui.said.click && let Some(p) = ui.said.at { if p.0 < r[0] + r[2] / 3 { (side, done) = (-1, false) } else if p.0 > r[0] + r[2] * 2 / 3 { (side, done) = (1, false) } }
    if side != 0 { many = if side > 0 { (many / step + 1) * step } else { many.saturating_sub(1) / step * step }.clamp(1, have); desk.picks = Some((what, many)) }
    if ui.row(PICK + 1, x + 6, y + 80, (w - 14) / 2, PALE, "HALF", "").accept { desk.picks = Some((what, (have / 2).max(1))) }
    if ui.row(PICK + 2, x + 8 + (w - 14) / 2, y + 80, (w - 14) / 2, PALE, "ALL", "").accept { desk.picks = Some((what, have)) }
    done |= ui.row(PICK + 3, x + 6, y + 98, w - 12, GOOD, "LAY IT DOWN", &many.to_string()).accept;
    if done { g.lay_heap(what, i32::from(many) - i32::from(on)); desk.picks = None; ui.go_to(desk.picked_at) } else if ui.back() { desk.picks = None; ui.go_to(desk.picked_at) }
    ui.still = true;
}

/// A small arrow up or down for what is better or worse than what is worn.
fn mark_better(ui: &mut Ui, x: i32, y: i32, better: i32) {
    if better != 0 { ui.c.sprite(x, y, 1, if better > 0 { &["..#..", ".###.", "#####", "..#.."] } else { &["..#..", "#####", ".###.", "..#.."] }, |_| if better > 0 { GOOD } else { BAD }) }
}

/// How far something is, in a word.
pub fn distance(m: f32) -> String {
    if m < 1000.0 { format!("{m:.0} M") } else { format!("{:.1} KM", m / 1000.0) }
}

fn own(ui: &mut Ui, g: &mut Game) -> String {
    let w = ui.c.w;
    let l = g.hero.life.clone();
    ui.c.bold(14, 36, 2, chart::ink(l.paint), &l.name);
    ui.c.text(14, 54, 1, DIM, &format!("LEVEL {}", l.level));
    ui.c.bar(70, 56, 130, 3, l.learned / level_next(l.level), AMBER);
    let mut y = 72;
    let mut about = (String::new(), String::new());
    for (n, s) in Skill::ALL.into_iter().enumerate() {
        let (level, by) = l.skills[n];
        let at = [14, y, 196, 24];
        let did = ui.spot(1 + n as u32, at, false, true);
        ui.plate(at, did.on);
        ui.c.text(22, y + 5, 1, PALE, s.name());
        ui.c.right(202, y + 5, 1, AMBER, &level.to_string());
        if level < SKILL_MOST { ui.c.bar(22, y + 17, 180, 2, by / skill_next(level), GREEN) }
        if did.on { about = (s.name().into(), s.about().into()) }
        y += 26;
    }
    ui.c.text(224, 38, 1, AMBER, "PERKS");
    ui.c.right(w - 14, 38, 1, if l.points > 0 { GOOD } else { DIM }, &if l.points > 0 { format!("{} TO CHOOSE", l.points) } else { "ONE EACH LEVEL".into() });
    let wide = (w - 238) / 3;
    let mut take = None;
    for (n, p) in Perk::ALL.into_iter().enumerate() {
        let (cx, cy) = (n as i32 % 3, n as i32 / 3);
        let at = [224 + cx * wide, 50 + cy * 25, wide - 4, 22];
        let did = ui.spot(40 + n as u32, at, false, true);
        let has = l.perks.contains(&p);
        ui.c.rect(at[0], at[1], at[2], at[3], if has { [88, 62, 30, 245] } else if did.on { [50, 42, 34, 240] } else { [18, 18, 26, 225] });
        if p.together() { ui.c.rect(at[0], at[1], 2, at[3], [120, 200, 214, 255]) }
        if did.on { ui.c.frame(at[0], at[1], at[2], at[3], AMBER); about = (p.name().into(), format!("{}{}", p.about(), if p.together() { "  BETTER TOGETHER." } else { "" })); if did.accept { take = Some(p) } }
        ui.c.text(at[0] + 7, at[1] + 7, 1, if has { PALE } else if l.points > 0 { [190, 180, 164, 255] } else { DIM }, p.name());
    }
    if let Some(p) = take { g.choose_perk(p); }
    let y = ui.c.h - 42;
    ui.c.rect(0, y - 4, w, 28, SHADE);
    ui.c.bold(14, y, 1, PALE, &about.0);
    ui.c.block(14, y + 11, w - 28, DIM, &about.1);
    if l.points > 0 { "(A) TAKE THE PERK   (B) BACK" } else { "SKILLS GROW BY DOING.   (B) BACK" }.into()
}

/// What there is to know of a door that stands open.
pub struct AtDoor {
    pub code: Option<String>,
    pub invite: bool,
    pub reach: Reach,
    /// Milliseconds there and back to each guest.
    pub pings: Vec<(u8, u32)>,
}

/// Whether the code works, in plain words: one that nobody can find looks like any other.
fn found(reach: Reach) -> (Ink, &'static str) {
    match reach {
        Reach::Near => (AMBER, "ONLY FRIENDS IN THIS HOUSE CAN FIND YOU."),
        Reach::Asking => (DIM, "TELLING THE WORLD ABOUT IT. A FEW SECONDS..."),
        Reach::Unanswered => (BAD, "NO ANSWER FROM OUTSIDE. IS THE INTERNET THERE? A FIREWALL MAY BE BLOCKING THE GAME."),
        Reach::Strict => (AMBER, "FRIENDS CAN FIND YOU, BUT YOUR ROUTER IS STRICT. IF THEY CANNOT GET IN, LET THEM OPEN THE DOOR."),
        Reach::Anywhere => (GOOD, "READY. FRIENDS ANYWHERE CAN COME IN WITH IT."),
    }
}

fn friends(ui: &mut Ui, g: &mut Game, door: Option<AtDoor>, guest: bool) -> (Option<Wants>, bool) {
    let w = ui.c.w;
    let mut wants = None;
    let mut trades = false;
    let x = 20;
    let mut y = 40;
    if guest { ui.c.text(x, y, 1, DIM, "YOU ARE IN SOMEBODY ELSE'S WORLD. WHAT YOU FIND, AND WHAT YOU LEARN, IS YOURS TO KEEP."); y += 18 } else if let Some(AtDoor { code, invite, reach, .. }) = &door {
        ui.c.text(x, y, 1, DIM, "YOUR DOOR IS OPEN. THIS IS YOUR CODE:");
        if let Some(c) = code { ui.c.bold(x, y + 14, 4, AMBER, c) } else { ui.c.bold(x, y + 16, 2, DIM, "ONE MOMENT...") }
        if ui.row(1, x + 250, y, 170, PALE, "COPY THE CODE", "").accept { wants = Some(Wants::CopyCode) }
        if *invite && ui.row(2, x + 250, y + 17, 170, PALE, "COPY A LONG INVITATION", "").accept { wants = Some(Wants::CopyInvite) }
        if *invite && ui.row(3, x + 425, y + 17, 170, PALE, "PASTE THEIR REPLY", "").accept { wants = Some(Wants::PasteReply) }
        if ui.row(4, x + 425, y, 170, PALE, "SHUT THE DOOR", "").accept { wants = Some(Wants::ShutDoor) }
        // (Whoever has a friend in knows that it works.)
        let (ink, how) = if g.mates.is_empty() { found(*reach) } else { (GOOD, "THEY FOUND IT. THERE IS ROOM FOR FOUR.") };
        ui.c.text(x, y + 47, 1, ink, how);
        y += 64;
    } else {
        ui.c.text(x, y, 1, DIM, "UP TO THREE FRIENDS CAN COME INTO THIS WORLD, FROM ANYWHERE. NO ACCOUNT, NO SERVER.");
        if ui.large(1, x, y + 14, 250, "OPEN THE DOOR").accept { wants = Some(Wants::OpenDoor) }
        y += 54;
    }
    let pings = door.map_or(Vec::new(), |d| d.pings);
    let mut act: Option<(u8, u8)> = None;
    if g.mates.is_empty() { ui.c.text(x, y + 8, 1, DIM, "NOBODY ELSE IS HERE. THE DOG DOES NOT COUNT."); }
    for m in &g.mates {
        let ink = chart::ink(m.paint);
        ui.c.plate(x, y, w - 40, 44, [16, 16, 23, 225], LINE);
        ui.c.rect(x, y, 4, 44, ink);
        ui.c.bold(x + 12, y + 5, 2, ink, &m.name);
        let how = if m.down { "DOWN! GO TO THEM." } else if m.pose.resting { "ASLEEP" } else if let Some((_, seat)) = m.pose.seat { if seat == 0 { "DRIVING" } else { "ALONG FOR THE RIDE" } } else { "ON THEIR FEET" };
        ui.c.text(x + 12, y + 24, 1, if m.down { BAD } else { DIM }, &format!("LEVEL {}   {how}   {} AWAY{}", m.level, distance(m.at.distance(g.hero.at)), pings.iter().find(|p| p.0 == m.id).map_or(String::new(), |p| format!("   {} MS", p.1))));
        ui.c.bar(x + 12, y + 36, 150, 3, m.pose.health, GOOD);
        let base = 20 + u32::from(m.id) * 8;
        let bx = w - 24 - 4 * 92;
        for (n, t) in ["GO TO THEM", if g.wants_to_trade() == Some(m.id) { "YES, TRADE" } else { "TRADE" }, "SHARE ROUNDS", if guest || g.me != 0 { "" } else { "SEND HOME" }].iter().enumerate() { if !t.is_empty() && ui.row(base + n as u32, bx + n as i32 * 92, y + 4, 89, PALE, t, "").accept { act = Some((m.id, n as u8)) } }
        y += 48;
    }
    match act {
        Some((id, 0)) => g.go_to(id),
        Some((id, 1)) => { g.trade_with(id); trades = true }
        Some((id, 2)) => g.share_rounds(id),
        Some((id, _)) => wants = Some(Wants::SendHome(id)),
        None => {}
    }
    (wants, trades)
}

/// What was found: how far the long story has come, a leaf for each chapter, and then every page that
/// lay about.
fn notes(ui: &mut Ui, desk: &mut Desk, g: &Game) {
    let mut all = g.hero.life.pages.clone();
    all.sort_unstable();
    all.dedup();
    let walked = usize::from(g.chapter).min(CHAPTERS.len());
    let leaves: Vec<(&str, String)> = CHAPTERS.iter().take(walked + 1).enumerate().map(|(n, c)| (c.title, if n < walked { format!("{}\n \n{}", c.text, c.found) } else { format!("{}\n \nNOBODY KNOWS YET HOW THIS ONE ENDS.", c.text) }))
        .chain((g.chapter == crate::sim::story::TOLD).then(|| (ENDS.0, ENDS.1.to_string())))
        // Secrets that are found; how many there are is one of them.
        .chain(g.found().map(|(s, day)| { let t = s.tale(); (t.name, format!("{}\n \nFOUND ON DAY {day}. SOME CALL YOU {}.", t.story, t.title)) })).collect();
    ui.c.text(14, 38, 1, AMBER, &format!("THE ROAD: {walked} OF {}   PAGES: {} OF {}", CHAPTERS.len(), all.len(), NOTES.len()));
    let secrets = g.found().count();
    if secrets > 0 { ui.c.text(320, 38, 1, [190, 160, 230, 255], &format!("SECRETS FOUND: {secrets}")); }
    ui.list(100, [14, 50, 190, ui.c.h - 72], 16, leaves.len() + all.len(), |ui, n, at, did| {
        ui.plate(at, did.on);
        let (title, ink) = if let Some(l) = leaves.get(n) { (l.0, if did.on { PALE } else { AMBER }) } else { (NOTES[usize::from(all[n - leaves.len()]) % NOTES.len()].title, if did.on { PALE } else { DIM }) };
        if n < leaves.len() { ui.c.rect(at[0], at[1], 2, at[3], AMBER) }
        ui.c.text(at[0] + 7, at[1] + 4, 1, ink, title);
        if did.on { desk.note = n }
    });
    let note = desk.note.min((leaves.len() + all.len()).saturating_sub(1));
    let (title, words) = if let Some(l) = leaves.get(note) { (l.0, l.1.as_str()) } else if let Some(p) = all.get(note - leaves.len()) { let n = &NOTES[usize::from(*p) % NOTES.len()]; (n.title, n.text) } else { return };
    let (x, w) = (222, (ui.c.w - 222 - 20).min(390));
    let lines: Vec<String> = words.split('\n').flat_map(|p| wrap(p, w - 40)).collect();
    let h = 50 + lines.len() as i32 * 13;
    // Paper, with a fold across it.
    ui.c.rect(x + 3, 53, w, h, [0, 0, 0, 160]);
    ui.c.rect(x, 50, w, h, [206, 194, 164, 255]);
    ui.c.rect(x + w / 2, 50, 1, h, [190, 177, 147, 255]);
    ui.c.text(x + 20, 64, 1, [120, 48, 34, 255], title);
    ui.c.rect(x + 20, 75, canvas::width(title), 1, [120, 48, 34, 255]);
    for (i, l) in lines.iter().enumerate() { ui.c.text(x + 20, 84 + i as i32 * 13, 1, [44, 40, 44, 255], l); }
}

fn loot_row(ui: &mut Ui, desk: &mut Desk, at: [i32; 4], l: &Loot, on: bool, right: &str, can: bool) {
    ui.plate(at, on);
    let (name, ink) = match l { Loot::Item(i) => (i.name(), rare_ink(i.rare())), Loot::Heap(h) => (format!("{} {}", h.many, h.what.name()), PALE) };
    match l { Loot::Item(i) => desk.icons.item(&mut ui.c, i, [at[0] + 5, at[1] + 2, 40, at[3] - 4], 1.0), Loot::Heap(h) => desk.icons.stuff(&mut ui.c, h.what, [at[0] + 13, at[1] + 2, 24, at[3] - 4], 1.0) }
    let most = ((at[2] - 50 - canvas::width(right) - 12) / 6).max(4) as usize;
    ui.c.text(at[0] + 50, at[1] + at[3] / 2 - 3, 1, ink, &short(&name, most));
    ui.c.right(at[0] + at[2] - 6, at[1] + at[3] / 2 - 3, 1, if can { AMBER } else { BAD }, right);
}

/// All that is in a bag or a chest, as one list: things first.
fn all_of(heaps: &[u16], items: &[Item]) -> Vec<Loot> {
    items.iter().map(|i| Loot::Item(*i)).chain(Stuff::ALL.into_iter().filter(|s| heaps.get(*s as usize).is_some_and(|n| *n > 0)).map(|s| Loot::Heap(Heap { what: s, many: heaps[s as usize] }))).collect()
}

fn shop(ui: &mut Ui, desk: &mut Desk, g: &mut Game, chunk: IVec2, person: u16, side: i32) -> String {
    let stock = g.stock(chunk, person);
    let name = g.places.made.get(&chunk).and_then(|k| k.people.get(usize::from(person))).map_or("SOMEBODY".to_string(), |p| p.name.clone());
    let half = (side - 30) / 2;
    let tokens = g.hero.life.bag.has(Stuff::Token);
    ui.c.bold(12, 14, 2, AMBER, &name);
    ui.c.right(side - 12, 18, 1, [255, 214, 96, 255], &format!("YOU HAVE {tokens} TOKENS"));
    ui.c.text(12, 38, 1, DIM, "THEIRS, NEW EVERY MORNING");
    ui.c.text(22 + half, 38, 1, DIM, "YOURS");
    let h = ui.c.h - 52 - 36;
    let (mut buy, mut sell, mut look) = (None, None, None);
    ui.list(100, [12, 50, half, h], 23, stock.len(), |ui, n, at, did| {
        let (l, cost) = &stock[n];
        loot_row(ui, desk, at, l, did.on, &cost.to_string(), *cost <= u32::from(tokens));
        if did.on { look = Some(*l); if did.accept { buy = Some(n) } }
    });
    let mine: Vec<Loot> = all_of(&g.hero.life.bag.heaps, &g.hero.life.bag.items).into_iter().filter(|l| !matches!(l, Loot::Heap(h) if h.what == Stuff::Token)).collect();
    ui.list(400, [22 + half, 50, half, h], 23, mine.len(), |ui, n, at, did| {
        let l = &mine[n];
        let (worth, kept) = match l { Loot::Item(i) => (u32::from(item_fetches(i)), g.hero.life.bag.is_kept(i)), Loot::Heap(h) => (u32::from(heap_fetches(h.what, h.many.min(10))), false) };
        loot_row(ui, desk, at, l, did.on, &if kept { "KEPT".into() } else { format!("+{worth}") }, true);
        if did.on { look = Some(*l); if did.accept { if kept { sell = None } else { sell = Some(n) } }
                if did.alt && let Loot::Item(_) = l { g.hero.life.bag.mark_next(n) } }
    });
    if ui.row(80, 22 + half, ui.c.h - 33, half, PALE, "SELL ALL THE JUNK", "").accept { g.sell_junk() }
    match look { Some(Loot::Item(i)) => describe(ui, desk, g, &i, side, true), Some(Loot::Heap(h)) => { ui.c.block(side + 6, 150, 200, PALE, h.what.facts().about); ui.c.block(side + 6, 180, 200, GOOD, &eaten(h.what)); } None => {} }
    if let Some(n) = buy { g.buy(chunk, person, n) }
    if let Some(n) = sell { match mine[n] { Loot::Item(_) => { g.sell(n); } Loot::Heap(h) => g.sell_heap(h.what, h.many.min(10)) } }
    "(A) BUY OR SELL   (X) KEEP OR JUNK   (RS) TURN IT   (B) BACK".into()
}

fn chest(ui: &mut Ui, desk: &mut Desk, g: &mut Game, k: Keep, side: i32) -> String {
    let (heaps, items) = g.kept(k);
    let half = (side - 30) / 2;
    ui.c.bold(12, 14, 2, AMBER, match k { Keep::Stash => "THE STASH", Keep::Chest(..) => "THE CHEST", Keep::Boot(_) => "THE BOOT" });
    ui.c.right(side - 12, 18, 1, DIM, if g.mates.is_empty() { "BENCHES NEAR IT USE WHAT IS IN IT" } else { "EVERYBODY'S. BENCHES NEAR IT USE IT." });
    ui.c.text(12, 38, 1, DIM, "IN IT");
    ui.c.text(22 + half, 38, 1, DIM, "ON YOU");
    let h = ui.c.h - 52 - 36;
    let theirs = all_of(&heaps, &items);
    let mine = all_of(&g.hero.life.bag.heaps, &g.hero.life.bag.items);
    let (mut out, mut into, mut look) = (None, None, None);
    if theirs.is_empty() { ui.c.text(20, 60, 1, DIM, "NOTHING YET"); }
    ui.list(100, [12, 50, half, h], 23, theirs.len(), |ui, n, at, did| { loot_row(ui, desk, at, &theirs[n], did.on, "", true); if did.on { look = Some(theirs[n]); if did.accept { out = Some(theirs[n]) } } });
    ui.list(400, [22 + half, 50, half, h], 23, mine.len(), |ui, n, at, did| { loot_row(ui, desk, at, &mine[n], did.on, if matches!(mine[n], Loot::Item(i) if g.hero.life.bag.is_kept(&i)) { "KEPT" } else { "" }, true); if did.on { look = Some(mine[n]); if did.accept { into = Some(n) } } });
    if ui.row(80, 12, ui.c.h - 33, half, PALE, "TAKE ALL OF IT", "").accept { for l in &theirs { take(g, k, *l) } }
    if ui.row(81, 22 + half, ui.c.h - 33, half, PALE, "PUT AWAY WHAT THINGS ARE MADE OF", "").accept { g.put_away(k) }
    match look { Some(Loot::Item(i)) => describe(ui, desk, g, &i, side, true), Some(Loot::Heap(h)) => { ui.c.bold(side + 6, 150, 2, PALE, h.what.name()); ui.c.block(side + 6, 170, 200, DIM, h.what.facts().about); } None => {} }
    if let Some(l) = out { take(g, k, l) }
    if let Some(n) = into { match mine[n] { Loot::Item(_) => g.store_item(k, n), Loot::Heap(h) => g.store_heap(k, h.what, h.many) } }
    "(A) MOVE IT ACROSS   (RS) TURN IT   (B) BACK".into()
}
fn take(g: &mut Game, k: Keep, l: Loot) {
    let (heap, item) = match l {
        // The rest stays where it is, and not on the floor.
        Loot::Heap(h) => {
            let many = h.many.min(g.hero.life.bag.room(h.what));
            if many == 0 { g.toast(format!("YOU CANNOT CARRY MORE {}", h.what.name())); g.cue(crate::data::cues::Cue::Deny); return }
            (Some(heap(h.what, many)), None)
        }
        Loot::Item(_) if g.hero.life.bag.is_full() => { g.toast(BAG_FULL); g.cue(crate::data::cues::Cue::Deny); return }
        Loot::Item(i) => (None, Some(i)),
    };
    g.ask(Ask::Fetch { chest: k, heap, item });
}

fn costs(ui: &mut Ui, desk: &mut Desk, g: &Game, takes: &[Heap], x: i32, y: i32) {
    for (i, h) in takes.iter().enumerate() {
        let have = g.to_hand(h.what);
        let yy = y + i as i32 * 20;
        desk.icons.stuff(&mut ui.c, h.what, [x, yy, 24, 16], 1.0);
        ui.c.text(x + 30, yy + 4, 1, PALE, h.what.name());
        ui.c.right(x + 190, yy + 4, 1, if have >= h.many { GOOD } else { BAD }, &format!("{have} OF {}", h.many));
    }
}

/// The bench, or the pot. Says whether something was begun that wants both hands.
fn make(ui: &mut Ui, desk: &mut Desk, g: &mut Game, cook: bool) -> bool {
    ui.c.bold(14, 14, 2, AMBER, if cook { "OVER THE FIRE" } else { "THE BENCH" });
    ui.c.text(14, 36, 1, DIM, if cook { "STOP THE NEEDLE WHERE IT IS BRIGHT. DONE WELL, THERE IS MORE OF IT." } else { "A STEADY HAND MAKES BETTER THINGS. CHESTS NEARBY ARE USED AS WELL." });
    let all: Vec<usize> = (0..RECIPES.len()).filter(|n| (RECIPES[*n].place == Place::Fire) == cook).collect();
    let mut begin = None;
    let mut on = None;
    let mends: Vec<Slot> = if cook { Vec::new() } else { [Slot::Gun(0), Slot::Gun(1), Slot::Blade, Slot::Plate].into_iter().filter(|s| g.worn(*s).is_some_and(|i| i.wear() > 0.04)).collect() };
    ui.list(100, [14, 50, 330, ui.c.h - 72 - if cook { 0 } else { 18 }], 22, all.len() + mends.len(), |ui, n, at, did| {
        ui.plate(at, did.on);
        if let Some(s) = n.checked_sub(all.len()).map(|n| mends[n]) {
            let Some(i) = g.worn(s) else { return };
            desk.icons.item(&mut ui.c, i, [at[0] + 5, at[1] + 2, 34, 17], 1.0);
            ui.c.text(at[0] + 46, at[1] + 7, 1, PALE, &format!("MEND THE {}", i.name()).chars().take(36).collect::<String>());
            ui.c.right(at[0] + at[2] - 6, at[1] + 7, 1, AMBER, &format!("{:.0}% WORN", i.wear() * 100.0));
            if did.on && did.accept { begin = Some(Doing::Mend(s)) }
            return;
        }
        let r = &RECIPES[all[n]];
        let why = g.cannot_make(all[n]);
        if let Made::Heap(h) = r.gives { desk.icons.stuff(&mut ui.c, h.what, [at[0] + 10, at[1] + 2, 26, 17], if why.is_none() { 1.0 } else { 0.35 }) } else { ui.c.centred(at[0] + 23, at[1] + 4, 2, AMBER, "?") }
        ui.c.text(at[0] + 46, at[1] + 7, 1, if why.is_none() { PALE } else { DIM }, r.name);
        if let Some(w) = &why { ui.c.right(at[0] + at[2] - 6, at[1] + 7, 1, DIM, w) }
        if did.on { on = Some(all[n]); if did.accept { if why.is_none() { begin = Some(Doing::Make(all[n])) } else { ui.deny() } } }
    });
    if !cook && ui.row(80, 14, ui.c.h - 33, 330, PALE, "TAKE ALL THE JUNK APART", "").accept { g.scrap_junk() }
    if let Some(n) = on {
        let r = &RECIPES[n];
        let x = 366;
        let mut y = 56;
        ui.c.bold(x, y, 2, PALE, r.name);
        y += 24;
        match r.gives {
            Made::Heap(h) => { y = ui.c.block(x, y, 210, DIM, &format!("MAKES {}. {}", h.many, h.what.facts().about)); y = ui.c.block(x, y + 2, 210, GOOD, &eaten(h.what)) }
            _ => y = ui.c.block(x, y, 210, DIM, "NOBODY KNOWS WHAT COMES OF IT. THE BETTER YOU ARE AT IT, THE BETTER IT IS."),
        }
        costs(ui, desk, g, r.takes, x, y + 10);
        ui.c.text(x, y + 20 + r.takes.len() as i32 * 20, 1, DIM, &format!("{} {}", r.skill.name(), g.hero.life.skills[r.skill as usize].0));
    }
    let Some(job) = begin else { return false };
    g.begin(job);
    true
}

fn board(ui: &mut Ui, g: &mut Game, at: Vec3) {
    ui.c.bold(14, 14, 2, AMBER, "SOMEBODY WANTS SOMETHING DONE");
    let offers = g.offers(at);
    let w = ui.c.w;
    let low = ui.c.h - 62;
    super::pastimes::today(&mut ui.c, g, w - 14, low, true);
    let mut take = None;
    let mut y = 40;
    // What was asked for can be handed in at any board.
    let goods: Vec<(u32, String, bool)> = g.quests.iter().filter_map(|q| if let crate::sim::story::Errand::Fetch(h) = q.what { Some((q.id, q.line(), g.hero.life.bag.has(h.what) >= h.many)) } else { None }).collect();
    for (id, line, has) in goods { if ui.row(30 + id % 50, 14, y, w - 28, if has { GOOD } else { DIM }, &line, if has { "HAND IT OVER" } else { "NOT YET" }).accept { if has { g.bring_goods(id) } else { ui.deny() } } y += 18 }
    if offers.is_empty() { ui.c.text(20, y + 8, 1, DIM, "NOTHING NEW TODAY."); }
    for (n, q) in offers.iter().enumerate() {
        let r = [14, y, w - 28, 56];
        let did = ui.spot(1 + n as u32, r, false, true);
        ui.plate(r, did.on);
        ui.c.bold(r[0] + 10, y + 6, 1, PALE, &q.name);
        for (i, l) in wrap(&q.about, w - 220).iter().take(3).enumerate() { ui.c.text(r[0] + 10, y + 20 + i as i32 * 11, 1, DIM, l); }
        ui.c.right(r[0] + r[2] - 10, y + 6, 1, AMBER, &format!("{} TOKENS", q.pays));
        ui.c.right(r[0] + r[2] - 10, y + 20, 1, rare_ink(q.least), &format!("AND SOMETHING {}", q.least.name()));
        ui.c.right(r[0] + r[2] - 10, y + 34, 1, DIM, &distance(q.at.distance(g.hero.at)));
        if did.accept { take = Some(q.clone()) }
        y += 60;
    }
    if let Some(q) = take { if g.quests.iter().any(|x| x.at == q.at && x.what == q.what) { g.toast("YOU HAVE TAKEN THAT ALREADY"); ui.deny() } else if g.quests.len() < crate::sim::story::MOST_QUESTS { g.toast(if matches!(q.what, crate::sim::story::Errand::Fetch(_)) { "TAKEN. ANY BOARD TAKES IT" } else { "TAKEN. IT IS ON YOUR MAP" }); g.ask(Ask::Accept { quest: q }) } else { g.toast("ENOUGH TO DO ALREADY"); ui.deny() } }
}

/// Under the bonnet. Says whether something was begun.
fn car(ui: &mut Ui, desk: &mut Desk, g: &mut Game, id: u32) -> bool {
    let Some(c) = g.cars.iter().find(|c| c.id == id).cloned() else { return true };
    let f = c.kind.facts();
    ui.c.bold(14, 14, 2, AMBER, f.name);
    let wrong = c.wrong();
    ui.c.text(14, 36, 1, if wrong.is_some() { BAD } else { GOOD }, wrong.unwrap_or("IT RUNS."));
    let left = ui.c.w - 270;
    desk.icons.car(&mut ui.c, &c, [left, 50, 250, 130]);
    ui.c.right(ui.c.w - 20, 190, 1, DIM, &format!("SEATS {}   BOOT {:.0} KG   {:.0} KM/H", f.seats.len(), f.boot, f.top * 3.6));
    let mut begin = None;
    let mut y = 54;
    for (n, name) in PARTS.iter().enumerate() {
        let at = [14, y, 330, 26];
        let did = ui.spot(1 + n as u32, at, false, true);
        ui.plate(at, did.on);
        let v = c.parts[n];
        ui.c.text(24, y + 5, 1, PALE, name);
        ui.c.bar(24, y + 18, 200, 3, v, if v < 0.3 { BAD } else if v < 0.6 { AMBER } else { GOOD });
        let p = fix_price(n);
        ui.c.right(336, y + 5, 1, if g.affords(&[p]) { GOOD } else { BAD }, &format!("{} {}, HAVE {}", p.many, p.what.name(), g.to_hand(p.what)));
        ui.c.right(336, y + 16, 1, DIM, &format!("{:.0}%", v * 100.0));
        if did.accept { if v > 0.98 { g.toast("NOTHING IS WRONG WITH THAT"); ui.deny() } else if !g.affords(&[p]) { g.toast(format!("IT TAKES {} {}", p.many, p.what.name())); ui.deny() } else { begin = Some(n as u8) } }
        y += 30;
    }
    let have = g.hero.life.bag.has(Stuff::Fuel);
    if ui.row(10, 14, y + 4, 330, PALE, &format!("FILL IT UP  ({have} CANS)"), &format!("{:.0} OF {:.0} LITRES", c.fuel, f.tank)).accept { g.refuel(id); return true }
    ui.c.bar(24, y + 26, 310, 3, c.fuel / f.tank, AMBER);
    if let Some(cost) = g.service_price(id) && ui.row(11, 14, y + 36, 330, GOOD, "HAVE THE MECHANIC DO ALL OF IT", &format!("{cost} TOKENS")).accept { g.service(id) }
    if let Some(p) = begin { g.begin(Doing::Fix(id, p)); return true }
    false
}

fn teacher(ui: &mut Ui, g: &mut Game) {
    ui.c.bold(14, 14, 2, AMBER, "SIT DOWN. SHOW ME YOUR HANDS.");
    let price = g.lesson();
    ui.c.text(14, 38, 1, DIM, &price.map_or("ONE LESSON A DAY. COME BACK TOMORROW.".into(), |p| format!("ONE LESSON A DAY, {p} TOKENS. YOU HAVE {}.", g.hero.life.bag.has(Stuff::Token))));
    let mut take = None;
    for (n, s) in Skill::ALL.into_iter().enumerate() {
        let (level, by) = g.hero.life.skills[n];
        let at = [14, 54 + n as i32 * 30, 300, 27];
        let did = ui.spot(1 + n as u32, at, false, true);
        ui.plate(at, did.on);
        ui.c.text(24, at[1] + 5, 1, PALE, s.name());
        if did.on {
            ui.c.bold(334, 56, 2, AMBER, s.name());
            ui.c.block(334, 80, (ui.c.w - 350).min(280), DIM, s.about());
        }
        ui.c.right(306, at[1] + 5, 1, AMBER, &level.to_string());
        ui.c.bar(24, at[1] + 19, 280, 2, by / skill_next(level.min(SKILL_MOST - 1)), GREEN);
        if did.accept { take = Some(s) }
    }
    if let Some(s) = take { if price.is_some() { g.take_lesson(s) } else { ui.deny() } }
}

/// What can be built, along the bottom, and what the one in hand costs.
pub fn build_bar(ui: &mut Ui, desk: &mut Desk, g: &Game, n: usize, stands: bool, o: &Options, d: &Devices) {
    let (w, h) = (ui.c.w, ui.c.h);
    let what = Works::ALL[n];
    let f = what.facts();
    let y = h - 92;
    ui.c.rect(0, y, w, 92, [6, 7, 12, 190]);
    for k in -4..=4_i32 {
        let i = (n as i32 + k).rem_euclid(Works::ALL.len() as i32) as usize;
        let at = [w / 2 - 22 + k * 48, y + 6, 44, 40];
        ui.c.rect(at[0], at[1], at[2], at[3], if k == 0 { [60, 46, 32, 240] } else { [18, 18, 26, 225] });
        desk.icons.works(&mut ui.c, Works::ALL[i], [at[0] + 4, at[1] + 3, 36, 34], if g.affords(Works::ALL[i].facts().takes) { 1.0 } else { 0.3 });
        if k == 0 { ui.c.frame(at[0], at[1], at[2], at[3], if stands { GOOD } else { BAD }) }
    }
    let cost: String = f.takes.iter().map(|t| format!("{} {} ({})", t.many, t.what.name(), g.to_hand(t.what))).collect::<Vec<_>>().join("   ");
    ui.c.centred(w / 2, y + 52, 1, PALE, &format!("{}: {}", f.name, f.about));
    ui.c.centred(w / 2, y + 64, 1, if g.affords(f.takes) { GOOD } else { BAD }, &cost);
    ui.c.centred(w / 2, y + 78, 1, DIM, &name_buttons(if d.is_pad() { "{fire} PUT IT THERE   {throw} {melee} WHAT   {swap} TURN IT   {dodge} DONE" } else { "{fire} PUT IT THERE   WHEEL: WHAT   {reload} TURN IT   {build} DONE" }, o, d));
}

/// Kept so that nothing here outgrows the bag.
const _: () = assert!(KINDS == 29);

#[cfg(test)]
mod tests {
    use super::super::{easel::key, ui::Said};
    use super::*;

    const PRESS: Said = Said { step: None, scroll: 0, accept: true, back: false, alt: false, more: false, drop: false, tab: 0, at: None, moved: false, click: false, turn: (0.0, 0.0), zoom: 0.0, drags: false, pulls: None, lets_go: false, go: None };

    /// One frame of the settings, with what was pressed on the devices.
    fn set(ui: &mut Ui, desk: &mut Desk, o: &mut Options, said: Said, hit: Option<Bind>) {
        let mut d = Devices::default();
        if let Some(b) = hit { d.press(b) }
        ui.begin(640, 360, said, key(("settings", desk.page())));
        settings(ui, desk, o, &d);
    }

    #[test]
    fn the_button_that_was_chosen_is_the_one_that_changes() {
        let (mut ui, mut desk, mut o) = (Ui::default(), Desk::new(Vec::new()), Options::default());
        desk.page = PAGES.len();
        for _ in 0..2 { set(&mut ui, &mut desk, &mut o, Said::default(), None) }
        let choose = |ui: &mut Ui, desk: &mut Desk, o: &mut Options, a: Do| {
            ui.at = 200 + a as u32;
            set(ui, desk, o, PRESS, None);
            assert!(desk.waiting);
            set(ui, desk, o, Said::default(), None);
        };
        choose(&mut ui, &mut desk, &mut o, Do::Jump);
        set(&mut ui, &mut desk, &mut o, Said::default(), Some(Bind::Key(KeyCode::KeyJ)));
        assert!(!desk.waiting);
        assert_eq!(o.binds.get(Do::Jump, Way::Keys), Some(Bind::Key(KeyCode::KeyJ)));
        assert_eq!(o.binds.get(Do::North, Way::Keys), Some(Bind::Key(KeyCode::KeyW)));
        set(&mut ui, &mut desk, &mut o, Said::default(), None);
        assert_eq!(ui.at, 200 + Do::Jump as u32, "back where one was");
        // A pad gets out of it as well, and nothing is changed.
        choose(&mut ui, &mut desk, &mut o, Do::Map);
        set(&mut ui, &mut desk, &mut o, Said::default(), Some(Bind::Pad(GamepadButton::Start)));
        assert!(!desk.waiting);
        assert_eq!((o.binds.get(Do::Map, Way::Pad), o.binds.get(Do::Pause, Way::Pad)), (None, Some(Bind::Pad(GamepadButton::Start))));
    }

    /// One frame of what is worn and carried.
    fn pack(ui: &mut Ui, desk: &mut Desk, g: &mut Game, said: Said) -> String {
        ui.begin(640, 360, said, key(("pack", 0, desk.is_choosing())));
        gear(ui, desk, g, 640 - 212)
    }

    #[test]
    fn what_else_can_be_done_begins_at_its_first_entry_and_leads_back() {
        let mut life = Life::new("BO");
        let mut rng = oz_core::rng::Rng::new(3);
        for _ in 0..9 { life.bag.items.push(crate::sim::loot::thing(&mut rng, 5, 1.0, Rare::Good, None)) }
        let (mut ui, mut desk, mut g) = (Ui::default(), Desk::new(Vec::new()), Game::new(1, life));
        for _ in 0..2 { pack(&mut ui, &mut desk, &mut g, Said::default()); }
        for _ in 0..2 {
            ui.at = 105;
            pack(&mut ui, &mut desk, &mut g, Said::default());
            pack(&mut ui, &mut desk, &mut g, Said { more: true, ..Said::default() });
            assert_eq!(desk.more, Some(Slot::Bag(5)));
            for _ in 0..2 { pack(&mut ui, &mut desk, &mut g, Said::default()); }
            assert_eq!(ui.at, MORE);
            // Down the list, and out of it.
            pack(&mut ui, &mut desk, &mut g, Said { step: Some((0, 1)), ..Said::default() });
            assert_eq!(ui.at, MORE + 1);
            pack(&mut ui, &mut desk, &mut g, Said { back: true, ..Said::default() });
            for _ in 0..2 { pack(&mut ui, &mut desk, &mut g, Said::default()); }
            assert_eq!((desk.more, ui.at), (None, 105));
        }
    }

    /// Somebody with two guns, and three guns, two plates and a blade in the pack.
    fn somebody() -> Game {
        let mut rng = oz_core::rng::Rng::new(7);
        let mut one = |fits: fn(&Item) -> bool| std::iter::repeat_with(|| crate::sim::loot::thing(&mut rng, 6, 1.0, Rare::Good, None)).find(fits).unwrap();
        let mut life = Life::new("BO");
        life.guns = [Some(one(|i| matches!(i, Item::Gun { .. }))), Some(one(|i| matches!(i, Item::Gun { .. })))];
        for _ in 0..3 { life.bag.items.push(one(|i| matches!(i, Item::Gun { .. }))) }
        for _ in 0..2 { life.bag.items.push(one(|i| matches!(i, Item::Plate { .. }))) }
        life.bag.items.push(one(|i| matches!(i, Item::Blade { .. })));
        Game::new(1, life)
    }

    #[test]
    fn a_place_shows_only_what_goes_there_and_takes_it() {
        let (mut ui, mut desk, mut g) = (Ui::default(), Desk::new(Vec::new()), somebody());
        for _ in 0..2 { pack(&mut ui, &mut desk, &mut g, Said::default()); }
        // The second gun, by pressing twice.
        ui.at = 2;
        let first = g.hero.life.guns[0];
        let best = fitting(&g, Slot::Gun(1));
        assert_eq!(best.len(), 3);
        let best = g.hero.life.bag.items[best[0]];
        pack(&mut ui, &mut desk, &mut g, PRESS);
        assert_eq!(desk.fits, Some(Slot::Gun(1)));
        assert!(pack(&mut ui, &mut desk, &mut g, Said::default()).contains("PUT IT THERE"));
        pack(&mut ui, &mut desk, &mut g, PRESS);
        assert_eq!((g.hero.life.guns[0], g.hero.life.guns[1], g.hero.life.bag.items.len(), desk.fits), (first, Some(best), 6, None));
        pack(&mut ui, &mut desk, &mut g, Said::default());
        assert_eq!(ui.at, 2, "back at the place");
        // Back shuts the place and not the pack.
        ui.at = 4;
        pack(&mut ui, &mut desk, &mut g, PRESS);
        assert_eq!(desk.fits, Some(Slot::Plate));
        pack(&mut ui, &mut desk, &mut g, Said { back: true, ..Said::default() });
        assert_eq!((desk.fits, ui.said.back), (None, false));
    }

    #[test]
    fn things_are_pulled_onto_a_place_off_it_and_out() {
        let (mut ui, mut desk, mut g) = (Ui::default(), Desk::new(Vec::new()), somebody());
        let mut pull = |g: &mut Game, from: (i32, i32), to: (i32, i32)| {
            let said = Said { at: Some(from), moved: true, ..Said::default() };
            for _ in 0..2 { pack(&mut ui, &mut desk, g, said); }
            pack(&mut ui, &mut desk, g, Said { at: Some(((from.0 + to.0) / 2, (from.1 + to.1) / 2)), pulls: Some(from), ..said });
            pack(&mut ui, &mut desk, g, Said { at: Some(to), pulls: Some(from), lets_go: true, ..said });
            assert_eq!(desk.pulls, None);
        };
        let (slot, cell, out) = (|n: i32| (60, 60 + n * 50), |n: i32| (140 + n * 72, 70), (600, 200));
        let (guns, bag) = (g.hero.life.guns, g.hero.life.bag.items.clone());
        pull(&mut g, slot(0), slot(1));
        assert_eq!(g.hero.life.guns, [guns[1], guns[0]], "they change places");
        pull(&mut g, cell(0), slot(0));
        assert_eq!((g.hero.life.guns[0], g.hero.life.bag.items.len()), (Some(bag[0]), 6));
        // Where it does not go nothing happens.
        pull(&mut g, slot(1), slot(3));
        assert_eq!(g.hero.life.guns[1], guns[0]);
        pull(&mut g, slot(1), cell(1));
        assert_eq!((g.hero.life.guns[1], g.hero.life.bag.items.len()), (None, 7));
        pull(&mut g, cell(0), out);
        assert_eq!((g.hero.life.bag.items.len(), g.hero.life.guns[1]), (6, None));
        // The blade stays, whatever is tried.
        let blade = g.hero.life.blade;
        pull(&mut g, slot(2), out);
        assert_eq!((g.hero.life.blade, g.hero.life.bag.items.len()), (blade, 6));
    }

    #[test]
    fn one_button_drops_it() {
        let (mut ui, mut desk, mut g) = (Ui::default(), Desk::new(Vec::new()), somebody());
        for _ in 0..2 { pack(&mut ui, &mut desk, &mut g, Said::default()); }
        ui.at = 100;
        pack(&mut ui, &mut desk, &mut g, Said { drop: true, ..Said::default() });
        assert_eq!(g.hero.life.bag.items.len(), 5);
        ui.at = 1;
        pack(&mut ui, &mut desk, &mut g, Said { drop: true, ..Said::default() });
        assert_eq!((g.hero.life.guns[0], g.hero.life.bag.items.len()), (None, 5));
    }

    #[test]
    fn a_list_with_nothing_in_it_does_not_open() {
        let (mut ui, mut desk, mut g) = (Ui::default(), Desk::new(Vec::new()), Game::new(1, Life::new("BO")));
        for _ in 0..2 { pack(&mut ui, &mut desk, &mut g, Said::default()); }
        ui.at = 3;
        assert!(!pack(&mut ui, &mut desk, &mut g, Said::default()).contains("MORE"));
        pack(&mut ui, &mut desk, &mut g, PRESS);
        assert_eq!(desk.more, None);
    }

    #[test]
    fn on_a_pad_the_sights_make_the_use_button_reload() {
        let mut rng = oz_core::rng::Rng::new(3);
        let mut life = Life::new("BO");
        life.guns[0] = std::iter::repeat_with(|| crate::sim::loot::thing(&mut rng, 5, 1.0, Rare::Good, None)).find(|i| matches!(i, Item::Gun { .. }));
        life.hand = crate::sim::body::Hand::Gun(0);
        let (mut g, o) = (Game::new(1, life), Options::default());
        let (ammo, holds) = g.hero.gun().map(|(b, _)| (b.ammo, b.stats.mag)).unwrap();
        g.hero.life.bag.put(Heap { what: ammo, many: 20 });
        if let Some(n) = g.hero.loaded_mut() { *n = 0 }
        let mut d = Devices::default();
        d.device = oz_input::hands::Device::Pad;
        assert!(!super::super::use_loads(&d, &o, &g), "without the sights it uses what is near");
        d.press(Bind::Pad(GamepadButton::LeftTrigger2));
        assert!(super::super::use_loads(&d, &o, &g));
        if let Some(n) = g.hero.loaded_mut() { *n = holds }
        assert!(!super::super::use_loads(&d, &o, &g), "nothing to put in, so it uses what is near");
    }

    #[test]
    fn what_is_written_large_on_the_name_page_fits_its_plate() {
        assert!(canvas::width("NOBODY REMEMBERS. GO ON.") * 2 + 13 < 290);
    }
}
