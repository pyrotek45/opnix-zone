//! The one grid everything carried lies in: guns and scrap side by side, in the pack, a chest, a shop and
//! at a table. It draws the cells, lets the pointer pull things from one place to another, has the buttons
//! for what was picked out, and asks how many of something are meant.

use super::{pages::{BAD, Desk, GOOD, rare_ink}, ui::{Did, Heard, Ui, inside}};
use crate::{
    data::{cues::Cue, stuff::{Sort, Stuff, heap}},
    sim::{Game, bag::Item, deeds::Slot, game::{Ask, Keep}, loot::Loot},
};
use oz_engine::canvas::{self, AMBER, BLACK, DIM, Ink, LINE, PALE, fade};

/// Something in a grid, and where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    /// A thing that is worn, or in the pack.
    Thing(Slot),
    /// Some of what is in the pack.
    Heap(Stuff),
    /// What is not one's own: in a chest, in a shop, or the other one's.
    There(Loot),
    /// What one has laid on a table.
    Laid(Loot),
}

impl What {
    /// What it is, if it is still there.
    pub fn loot(self, g: &Game) -> Option<Loot> {
        match self {
            What::Thing(s) => g.worn(s).map(|i| Loot::Item(*i)),
            What::Heap(s) => Some(g.hero.life.bag.has(s)).filter(|n| *n > 0).map(|n| Loot::Heap(heap(s, n))),
            What::There(l) | What::Laid(l) => Some(l),
        }
    }
}

/// One cell.
pub struct Cell {
    pub id: u32,
    pub what: What,
    pub loot: Loot,
    /// What is written at its foot, and how.
    pub words: (String, Ink),
    /// It is kept, or it is junk.
    pub kept: bool,
    pub junk: bool,
    /// More than nothing if it is better than what is worn, less if it is worse.
    pub better: i32,
    /// Somebody would like to have it.
    pub wanted: Option<Ink>,
}

impl Cell {
    pub fn new(id: u32, what: What, loot: Loot) -> Self {
        Self { id, what, loot, words: (String::new(), DIM), kept: false, junk: false, better: 0, wanted: None }
    }
}

/// How large a cell is, with the gap to the next.
const CELL: (i32, i32) = (48, 42);
/// Ids of the kinds of things one can look at alone, and of the buttons for what is picked out.
const SORTS: u32 = 20;
pub const BUTTONS: u32 = 90;
/// The ids of a grid begin here: what is in the pack, heaps of it, what is not one's own, what lies on the table.
pub const IN_PACK: u32 = 100;
pub const HEAPS: u32 = 10_000;
pub const THERE: u32 = 20_000;
pub const LAID: u32 = 30_000;

/// What can be looked at alone.
const SORT_NAMES: [&str; 8] = ["ALL", "GUNS", "WEAR", "PARTS", "MAKE", "AMMO", "FOOD", "USE"];

/// Whether something belongs to one of the [`SORT_NAMES`].
pub fn belongs(sort: usize, l: &Loot) -> bool {
    match (sort, l) {
        (0, _) => true,
        (1, Loot::Item(i)) => matches!(i, Item::Gun { .. } | Item::Blade { .. }),
        (2, Loot::Item(i)) => matches!(i, Item::Plate { .. } | Item::Core { .. }),
        (3, Loot::Item(i)) => matches!(i, Item::Fit { .. }),
        (4, Loot::Heap(h)) => h.what.facts().sort == Sort::Material,
        (5, Loot::Heap(h)) => h.what.facts().sort == Sort::Ammo,
        (6, Loot::Heap(h)) => matches!(h.what.facts().sort, Sort::Raw | Sort::Meal),
        (7, Loot::Heap(h)) => matches!(h.what.facts().sort, Sort::Aid | Sort::Thrown | Sort::Money | Sort::Sun | Sort::Ride),
        _ => false,
    }
}

/// The names of what can be looked at alone, in a row.
pub fn sorts(ui: &mut Ui, desk: &mut Desk, x: i32, y: i32, w: i32) {
    let each = w / SORT_NAMES.len() as i32;
    for (n, name) in SORT_NAMES.iter().enumerate() {
        let at = [x + n as i32 * each, y, each - 2, 17];
        let did = ui.spot(SORTS + n as u32, at, false, true);
        let open = desk.sort == n;
        ui.c.rect(at[0], at[1], at[2], at[3], if open { [74, 52, 30, 235] } else { [16, 16, 23, 210] });
        if open { ui.c.rect(at[0], at[1] + at[3] - 2, at[2], 2, AMBER) }
        if did.on { ui.c.frame(at[0], at[1], at[2], at[3], AMBER) }
        ui.c.centred(at[0] + at[2] / 2, at[1] + 5, 1, if open || did.on { PALE } else { DIM }, name);
        if did.accept { desk.sort = n }
    }
}

/// Everything in the pack, of the kind that is looked at: things first, then heaps.
pub fn pack(desk: &Desk, g: &Game) -> Vec<Cell> {
    let bag = &g.hero.life.bag;
    let things = bag.items.iter().enumerate().map(|(n, i)| Cell { kept: bag.is_kept(i), junk: bag.is_junk(i), better: super::pages::better(g, i), ..Cell::new(IN_PACK + n as u32, What::Thing(Slot::Bag(n)), Loot::Item(*i)) });
    let heaps = Stuff::ALL.into_iter().filter(|s| bag.has(*s) > 0).map(|s| Cell::new(HEAPS + s as u32, What::Heap(s), Loot::Heap(heap(s, bag.has(s)))));
    things.chain(heaps).filter(|c| belongs(desk.sort, &c.loot)).collect()
}

/// The name of something, for a label.
pub fn name(l: &Loot) -> String {
    match l { Loot::Item(i) => i.name(), Loot::Heap(h) => format!("{} {}", h.many, h.what.name()) }
}
fn ink(l: &Loot) -> Ink {
    match l { Loot::Item(i) => rare_ink(i.rare()), Loot::Heap(_) => [150, 132, 110, 255] }
}

/// The frame of a cell, with what is in it.
fn draw(ui: &mut Ui, desk: &mut Desk, at: [i32; 4], c: &Cell, on: bool) {
    let [x, y, w, h] = at;
    let ink = ink(&c.loot);
    ui.c.rect(x, y, w, h, if on { [60, 46, 32, 240] } else { [18, 18, 26, 225] });
    if let Loot::Item(_) = c.loot { for k in 0..10 { ui.c.rect(x + 1, y + h - 1 - k, w - 2, 1, fade(ink, 0.30 * (1.0 - k as f32 / 10.0))) } }
    ui.c.rect(x, y + h - 2, w, 2, fade(ink, if matches!(c.loot, Loot::Item(_)) { 1.0 } else { 0.35 }));
    match &c.loot {
        Loot::Item(i) => {
            desk.icons.item(&mut ui.c, i, [x + 3, y + 8, w - 6, h - 18], 1.0);
            if !matches!(i, Item::Fit { .. }) { ui.c.text(x + 3, y + 3, 1, PALE, &i.level().to_string()); }
        }
        Loot::Heap(s) => { desk.icons.stuff(&mut ui.c, s.what, [x + 8, y + 8, w - 16, h - 18], 1.0); ui.c.right(x + w - 3, y + 3, 1, AMBER, &s.many.to_string()) }
    }
    if c.kept { ui.c.sprite(x + w - 9, y + 3, 1, &[".#.#.", "#####", "#####", ".###.", "..#.."], |_| [230, 96, 110, 255]) }
    if c.junk { ui.c.sprite(x + w - 9, y + 3, 1, &["#...#", ".#.#.", "..#..", ".#.#.", "#...#"], |_| DIM) }
    if c.better != 0 { super::pages::mark_better(ui, x + 3, y + h - 10, c.better) }
    if !c.words.0.is_empty() { ui.c.right(x + w - 3, y + h - 10, 1, c.words.1, &c.words.0) }
    if let Some(i) = c.wanted { ui.c.frame(x, y, w, h, i) }
    if desk.held == Some(c.what) { ui.c.frame(x, y, w, h, PALE) }
    if on { ui.c.frame(x, y, w, h, AMBER) }
}

/// What lies in a grid, and what was done to the one that answers. Where each is goes to `places`, for
/// pulling. With the pointer the first press picks something out, and only the second does something with it.
pub fn grid(ui: &mut Ui, desk: &mut Desk, area: [i32; 4], cells: &[Cell], places: &mut Vec<([i32; 4], What)>) -> Option<(usize, Did)> {
    let [x, y, w, h] = area;
    let (cols, rows) = ((w / CELL.0).max(1), (h / CELL.1).max(1));
    let first = cells.first()?.id / HEAPS + area[0] as u32 * 8;
    let whole = (cells.len() as i32 + cols - 1) / cols;
    let n = desk.offs.iter().position(|o| o.0 == first).unwrap_or_else(|| { desk.offs.push((first, 0)); desk.offs.len() - 1 });
    let on = cells.iter().position(|c| c.id == ui.at).map(|n| n as i32 / cols);
    let off = &mut desk.offs[n].1;
    if let Some(row) = on { *off = (*off).clamp((row - rows + 1).max(0), row) }
    *off = (*off).clamp(0, (whole - rows).max(0));
    let off = *off;
    let mut did_what = None;
    let mut label = None;
    for (k, c) in cells.iter().enumerate() {
        let (cx, cy) = (k as i32 % cols, k as i32 / cols - off);
        let at = [x + cx * CELL.0, y + cy * CELL.1, CELL.0 - 2, CELL.1 - 2];
        let seen = cy >= 0 && cy < rows;
        let mut did = ui.spot(c.id, at, false, seen);
        if did.on {
            // By hand, the one that answers is the one picked out; a pointer only goes over them.
            if did.accept && ui.said.click && desk.held != Some(c.what) { did.accept = false; desk.held = Some(c.what) }
            if ui.said.at.is_none() || ui.said.step.is_some() || did.alt || did.more || did.drop { desk.held = Some(c.what) }
            // The other button of the mouse, on something, asks what else can be done with it.
            if ui.said.right && ui.said.at.is_some_and(|p| inside(&at, p)) { (did.more, ui.said.back) = (true, false); desk.held = Some(c.what) }
            did_what = Some((k, did));
        }
        if !seen { continue }
        places.push((at, c.what));
        draw(ui, desk, at, c, did.on);
        if did.on { label = Some((at, name(&c.loot), ink(&c.loot))) }
    }
    if whole > rows {
        let (long, tall) = (rows * CELL.1 - 2, (rows * CELL.1 * rows / whole).max(8));
        ui.c.rect(x + cols * CELL.0 + 1, y, 2, long, LINE);
        ui.c.rect(x + cols * CELL.0 + 1, y + (long - tall) * off / (whole - rows), 2, tall, AMBER);
    }
    // What it is called, right over it.
    if let Some((at, words, ink)) = label {
        let wide = canvas::width(&words) + 8;
        let lx = (at[0] + at[2] / 2 - wide / 2).min(ui.c.w - wide - 2).max(2);
        let ly = if at[1] - 12 > 24 { at[1] - 12 } else { at[1] + at[3] + 1 };
        ui.c.rect(lx, ly, wide, 12, [8, 8, 12, 245]);
        ui.c.text(lx + 4, ly + 3, 1, if ink[0] > 120 || ink[1] > 120 { ink } else { PALE }, &words);
    }
    did_what
}

/// What is meant now: the one that answers, or the one picked out while one is at its buttons.
pub fn meant(ui: &Ui, desk: &mut Desk, g: &Game, on: Option<What>) -> Option<What> {
    if desk.held.is_some_and(|w| w.loot(g).is_none()) { desk.held = None }
    on.or(desk.held).filter(|_| on.is_some() || ui.at >= BUTTONS && ui.at < BUTTONS + 4 || ui.said.at.is_some())
}

/// Buttons for what is picked out, side by side. Gives back which of them was pressed.
pub fn buttons(ui: &mut Ui, x: i32, y: i32, w: i32, names: &[&str]) -> Option<usize> {
    let each = w / names.len().max(1) as i32;
    let mut pressed = None;
    for (n, name) in names.iter().enumerate() {
        let at = [x + n as i32 * each, y, each - 3, 18];
        let did = ui.spot(BUTTONS + n as u32, at, false, true);
        ui.plate(at, did.on);
        if !did.on { ui.c.frame(at[0], at[1], at[2], at[3], LINE) }
        ui.c.centred(at[0] + at[2] / 2, at[1] + 6, 1, if did.on { PALE } else { AMBER }, name);
        if did.accept { pressed = Some(n) }
    }
    pressed
}

/// Where something that is pulled can be let go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Onto { Place(Slot), Pack, There, Table, Ground }

/// What the pointer pulls along. Once it is let go over one of the zones, that is given back.
pub fn pull(ui: &mut Ui, desk: &mut Desk, g: &Game, places: &[([i32; 4], What)], zones: &[([i32; 4], Onto, &str)]) -> Option<(What, Onto)> {
    let (Some(from), Some(at)) = (ui.said.pulls, ui.said.at) else { desk.pulls = None; return None };
    if desk.pulls.is_none() { desk.pulls = places.iter().find(|(r, _)| inside(r, from)).map(|p| p.1) }
    let what = desk.pulls?;
    let Some(l) = what.loot(g) else { desk.pulls = None; return None };
    let mut over = None;
    for (r, onto, words) in zones {
        let here = over.is_none() && inside(r, at);
        if here { over = Some(*onto) }
        // A place on oneself is framed by whoever draws it.
        if matches!(onto, Onto::Place(_)) { continue }
        if *onto == Onto::Ground { ui.c.rect(r[0], r[1], r[2], r[3], if here { [74, 52, 30, 235] } else { [12, 12, 18, 225] }) }
        ui.c.frame(r[0], r[1], r[2], r[3], if here { AMBER } else { LINE });
        if !words.is_empty() { ui.c.centred(r[0] + r[2] / 2, if *onto == Onto::Ground { r[1] + r[3] / 2 - 3 } else { r[1] + r[3] - 12 }, 1, if here { PALE } else { DIM }, words) }
    }
    if ui.said.lets_go { desk.pulls = None; return Some((what, over?)) }
    match &l { Loot::Item(i) => desk.icons.item(&mut ui.c, i, [at.0 - 32, at.1 - 16, 64, 32], 0.9), Loot::Heap(h) => { desk.icons.stuff(&mut ui.c, h.what, [at.0 - 18, at.1 - 14, 36, 28], 0.9); ui.c.text(at.0 + 14, at.1 + 6, 1, AMBER, &h.many.to_string()); } }
    None
}

// ---- How many ----

/// What is to be done with so many of something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Why { Drop, Give(u8), Put(Keep), Take(Keep), Sell, Lay { laid: u16 } }

/// So many of something, while one makes up one's mind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick { pub what: Stuff, pub many: u16, pub most: u16, pub why: Why }

/// Ids of what is on that panel.
pub const PICK: u32 = 300;
/// More of them than this go up and down in larger steps.
const PICK_ONES: u16 = 30;

/// Asks how many, or does it at once where there is only one.
pub fn ask(ui: &mut Ui, desk: &mut Desk, g: &mut Game, what: Stuff, many: u16, most: u16, why: Why) {
    if most == 0 { ui.deny(); return }
    let p = Pick { what, many: many.clamp(1, most), most, why };
    if most == 1 { settle(g, p); return }
    (desk.picks, desk.picked_at) = (Some(p), ui.at);
}

fn settle(g: &mut Game, p: Pick) {
    match p.why {
        Why::Drop => g.toss_heap(p.what, p.many),
        Why::Give(to) => g.give_heap(p.what, p.many, Some(to)),
        Why::Put(k) => g.store_heap(k, p.what, p.many),
        Why::Take(k) => { g.ask(Ask::Fetch { chest: k, heap: Some(heap(p.what, p.many)), item: None }); g.cue(Cue::Swap) }
        Why::Sell => g.sell_heap(p.what, p.many),
        Why::Lay { laid } => g.lay_heap(p.what, i32::from(p.many) - i32::from(laid)),
    }
}

/// The panel that asks how many, over whatever page there is.
pub fn how_many(ui: &mut Ui, desk: &mut Desk, g: &mut Game) {
    let Some(mut p) = desk.picks else { return };
    ui.still = false;
    if !(PICK..PICK + 6).contains(&ui.at) { ui.at = PICK }
    let (w, h) = (260, 138);
    let (x, y) = (ui.c.w / 2 - w / 2, ui.c.h / 2 - h / 2);
    ui.c.rect(0, 0, ui.c.w, ui.c.h, fade(BLACK, 0.55));
    let (title, does) = match p.why { Why::Drop => ("HOW MANY TO DROP?", "DROP"), Why::Give(_) => ("HOW MANY TO GIVE?", "GIVE"), Why::Put(_) => ("HOW MANY TO PUT IN?", "PUT IN"), Why::Take(_) => ("HOW MANY TO TAKE?", "TAKE"), Why::Sell => ("HOW MANY TO SELL?", "SELL"), Why::Lay { .. } => ("HOW MANY TO LAY DOWN?", "LAY DOWN") };
    ui.c.plate(x - 2, y - 2, w + 4, h + 4, [10, 10, 15, 250], AMBER);
    ui.c.text(x + 10, y + 8, 1, AMBER, title);
    desk.icons.stuff(&mut ui.c, p.what, [x + 10, y + 22, 34, 28], 1.0);
    ui.c.text(x + 52, y + 26, 1, PALE, p.what.name());
    let weighs = format!("{:.1} KG", p.what.facts().kilograms * f32::from(p.many));
    ui.c.text(x + 52, y + 38, 1, DIM, &if p.why == Why::Sell { format!("FOR {} TOKENS", g.heap_pays(p.what, p.many)) } else { weighs });
    ui.c.right(x + w - 10, y + 24, 2, PALE, &p.many.to_string());
    ui.c.right(x + w - 10, y + 42, 1, DIM, &format!("OF {}", p.most));
    // A line to pull along, or to go along with left and right.
    let r = [x + 8, y + 56, w - 16, 20];
    let did = ui.spot(PICK, r, true, true);
    ui.plate(r, did.on);
    let (from, long) = (r[0] + 16, r[2] - 32);
    let share = f32::from(p.many - 1) / f32::from((p.most - 1).max(1));
    ui.c.text(r[0] + 5, r[1] + 7, 1, AMBER, "<");
    ui.c.right(r[0] + r[2] - 5, r[1] + 7, 1, AMBER, ">");
    ui.c.rect(from, r[1] + 9, long, 3, LINE);
    ui.c.rect(from, r[1] + 9, (long as f32 * share) as i32, 3, AMBER);
    ui.c.rect(from - 3 + (long as f32 * share) as i32, r[1] + 4, 6, 13, PALE);
    let step = if p.most > PICK_ONES { 5 } else { 1 };
    let mut side = did.side;
    let mut done = did.accept;
    if let Some(at) = ui.said.at {
        let held = ui.said.pulls.filter(|f| inside(&r, *f)).map(|_| at.0).or((done && ui.said.click).then_some(at.0));
        if let Some(px) = held {
            done = false;
            if ui.said.pulls.is_none() && px < from - 3 { side = -1 } else if ui.said.pulls.is_none() && px > from + long + 3 { side = 1 } else { p.many = 1 + ((px - from) as f32 / long as f32 * f32::from(p.most - 1)).round().clamp(0.0, f32::from(p.most - 1)) as u16 }
        }
    }
    if side != 0 { p.many = if side > 0 { (p.many / step + 1) * step } else { p.many.saturating_sub(1) / step * step } }
    let third = (w - 16) / 3;
    for (n, (words, many)) in [("ONE", 1), ("HALF", p.most / 2), ("ALL", p.most)].into_iter().enumerate() { if ui.row(PICK + 1 + n as u32, x + 8 + n as i32 * third, y + 82, third - 2, PALE, words, "").accept { p.many = many } }
    p.many = p.many.clamp(1, p.most);
    let yes = [x + 8, y + 104, (w - 20) * 2 / 3, 24];
    let did = ui.spot(PICK + 4, yes, false, true);
    ui.plate(yes, did.on);
    ui.c.frame(yes[0], yes[1], yes[2], yes[3], if did.on { AMBER } else { GOOD });
    ui.c.centred(yes[0] + yes[2] / 2, yes[1] + 9, 1, PALE, &format!("{does} {}", p.many));
    done |= did.accept;
    let no = [yes[0] + yes[2] + 4, yes[1], w - 20 - yes[2], 24];
    let did = ui.spot(PICK + 5, no, false, true);
    ui.plate(no, did.on);
    ui.c.centred(no[0] + no[2] / 2, no[1] + 9, 1, if did.on { PALE } else { DIM }, "NO");
    desk.picks = Some(p);
    if done { settle(g, p); ui.heard.push(Heard::Accept) }
    if done || did.accept || ui.back() { desk.picks = None; ui.go_to(desk.picked_at) }
}

/// The colour a price is written in.
pub fn price_ink(can: bool) -> Ink { if can { AMBER } else { BAD } }
