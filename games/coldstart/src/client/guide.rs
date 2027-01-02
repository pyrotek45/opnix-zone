//! The guide: how the game is won and all there is in it, in the start menu and wherever one stops. Chapters on the
//! left, and the pages of each on the right. What is in the game's tables is read out of those, so it is never old.

use super::{options::{Do, Options, name_buttons}, pages::Desk, ui::{Heard, Ui, inside}};
use crate::data::{
    foes::Kind,
    guide::{BLACK, CARS, CHAPTER_HINTS, EMBERS, FIGHTS, START, Said, WIN},
    guns::Maker,
    lore::CHAPTERS,
    nights::Night,
    recipes::{Place, RECIPES, Works},
    skills::{Tree, Skill},
    stuff::Heap,
};
use oz_engine::canvas::{self, AMBER, DIM, Ink, LINE, PALE, wrap};
use oz_input::hands::{Action, Devices, map::Slot as Way};

const NAMES: [&str; 11] = ["HOW TO WIN", "FIRST HOUR", "THE STORY", "EMBERS", "CARS AND FUEL", "THE BLACK", "FIGHTING", "WHO IS OUT THERE", "THINGS TO MAKE", "SKILLS AND PERKS", "BUTTONS"];
/// Pixels: between two lines, how wide the chapters are, and how far what is said of something stands in.
const LEAD: i32 = 11;
const SIDE: i32 = 132;
const IN: i32 = 10;
/// How wide words may run, to be read well.
const WIDEST: i32 = 430;

struct Line { x: i32, ink: Ink, text: String, right: String }

/// A chapter as it is laid down, line by line.
struct Lines<'a> { all: Vec<Line>, wide: i32, o: &'a Options, d: &'a Devices }
impl Lines<'_> {
    fn put(&mut self, x: i32, ink: Ink, text: &str) {
        let text = name_buttons(text, self.o, self.d);
        for l in wrap(&text, self.wide - x) { self.all.push(Line { x, ink, text: l, right: String::new() }) }
    }
    fn gap(&mut self) { if self.all.last().is_some_and(|l| !l.text.is_empty()) { self.all.push(Line { x: 0, ink: DIM, text: String::new(), right: String::new() }) } }
    fn head(&mut self, text: &str) { self.gap(); self.put(0, AMBER, text) }
    fn of(&mut self, name: &str, says: &str) { self.put(0, PALE, name); self.put(IN, DIM, says) }
    fn said(&mut self, all: &[Said]) {
        for s in all { match *s { Said::Head(t) => self.head(t), Said::Words(t) => { self.put(0, PALE, t); self.gap() } Said::Of(n, t) => self.of(n, t) } }
    }
    fn costs(&mut self, name: &str, takes: &[Heap]) {
        let right = takes.iter().map(|h| format!("{} {}", h.many, h.what.name())).collect::<Vec<_>>().join(", ");
        // What does not fit beside the name goes under it.
        if canvas::width(name) + canvas::width(&right) + IN < self.wide { self.all.push(Line { x: 0, ink: PALE, text: name.into(), right }) } else { self.of(name, &right) }
    }
}

fn chapter(n: usize, l: &mut Lines) {
    match n {
        0 => l.said(WIN),
        1 => l.said(START),
        2 => {
            l.head("MARROW'S STORY");
            l.put(0, PALE, "EACH CHAPTER BEGINS WHERE THE LAST ONE ENDED. THE NEXT PLACE IS ALWAYS ON YOUR MAP: {map}.");
            l.gap();
            for (i, (c, hint)) in CHAPTERS.iter().zip(CHAPTER_HINTS).enumerate() { l.of(&format!("{}. {}", i + 1, c.title), &format!("ABOUT {:.0} METRES. {hint}", crate::sim::story::leg(i))) }
        }
        3 => l.said(EMBERS),
        4 => l.said(CARS),
        5 => { l.said(BLACK); for n in Night::ALL { let f = n.facts(); l.of(f.name, f.warning) } }
        6 => { l.said(FIGHTS); for m in Maker::ALL { let f = m.facts(); l.of(f.name, f.says) } }
        7 => {
            l.head("WHO IS OUT THERE");
            for great in [false, true] {
                if great { l.head("GREAT ONES") }
                let mut all: Vec<_> = Kind::ALL.into_iter().map(|k| (k, k.facts())).filter(|(_, f)| f.great == great && f.threat > 0.0).collect();
                all.sort_by_key(|(_, f)| f.from_level);
                for (k, f) in all { l.of(&if f.from_level > 1 { format!("{}  (FROM LEVEL {})", f.name, f.from_level) } else { f.name.into() }, &format!("{} {}", f.about, k.notices())) }
            }
        }
        8 => {
            for (place, name) in [(Place::Anywhere, "ANYWHERE, OUT OF THE PACK"), (Place::Bench, "AT A BENCH"), (Place::Fire, "AT A FIRE OR A STOVE")] {
                l.head(name);
                for r in RECIPES.iter().filter(|r| r.place == place) { l.costs(&if r.level > 0 { format!("{}  ({} {})", r.name, r.skill.name(), r.level) } else { r.name.into() }, r.takes) }
            }
            l.head(&format!("BUILT, WITH {}", "{build}"));
            for w in Works::ALL { let f = w.facts(); l.costs(f.name, f.takes); l.put(IN, DIM, f.about) }
        }
        9 => {
            l.head("SKILLS: YOU GET BETTER AT WHAT YOU DO");
            for s in Skill::ALL { l.of(s.name(), s.about()) }
            l.head("PERKS: ONE WITH EVERY LEVEL, IN THE PACK UNDER SELF");
            l.put(IN, DIM, "THEY GROW ON SIX TREES. ONE IS OPEN ONCE YOU HAVE ONE OF THOSE ABOVE IT THAT IT HANGS ON.");
            l.of("GOOD ONES ALONE", "SECOND WIND, STEADY HANDS, FRUGAL.");
            l.of("GOOD ONES WITH FRIENDS", "FIELD MEDIC, BACK TO BACK, RIDING SHOTGUN, ROADIE.");
            l.gap();
            for t in Tree::ALL { l.head(&format!("{}: {}", t.name(), t.about())); for p in t.perks() { l.of(p.name(), p.about()) } }
        }
        _ => {
            l.head("EVERYTHING IS ONE PRESS. NOTHING HAS TO BE HELD TO GET A JOB DONE.");
            let way = if l.d.is_pad() { Way::Pad } else { Way::Keys };
            for a in Do::all() {
                let right = l.o.binds.get(*a, way).map_or("-".into(), |b| l.d.label(b));
                l.all.push(Line { x: 0, ink: PALE, text: a.title().into(), right });
            }
            l.gap();
            l.put(0, DIM, "ALL OF THEM CAN BE CHANGED: SETTINGS, THEN BUTTONS.");
        }
    }
}

/// Where each page begins and ends, when so many lines go on one: a name is never left alone at the foot of one.
fn pages(all: &[Line], fit: usize) -> Vec<(usize, usize)> {
    let (mut out, mut from) = (Vec::new(), 0);
    while from < all.len() {
        while from < all.len() && all[from].text.is_empty() { from += 1 }
        let mut to = (from + fit).min(all.len());
        if to < all.len() {
            let whole = to;
            // Back to before the name of whatever would be cut in two.
            while to > from + fit / 2 && (all[to].x > 0 || all[to - 1].ink == AMBER || all[to - 1].text.is_empty() || (all[to - 1].x == 0 && all[to - 1].right.is_empty() && all[to].x > 0)) { to -= 1 }
            if to <= from + fit / 2 { to = whole }
        }
        if to > from { out.push((from, to)) }
        from = to.max(from + 1);
    }
    if out.is_empty() { out.push((0, all.len())) }
    out
}

pub fn draw(ui: &mut Ui, desk: &mut Desk, o: &Options, d: &Devices) {
    let (w, h) = (ui.c.w, ui.c.h);
    ui.c.rect(0, 0, w, h, [6, 7, 12, 232]);
    let wide = (w - SIDE - 60).min(WIDEST);
    let x = (w - SIDE - 24 - wide) / 2;
    let left = x + SIDE + 24;
    ui.c.bold(x, 14, 2, AMBER, "THE GUIDE");
    let (mut at, mut page) = desk.guide_at;
    // Chapters: the one that is chosen is open at once.
    let mut side = 0;
    for (i, name) in NAMES.iter().enumerate() {
        let spot = [x, 44 + i as i32 * 19, SIDE, 17];
        if ui.said.click && ui.said.at.is_some_and(|p| inside(&spot, p)) { at = i; page = 0; ui.go_to(1 + i as u32) }
        let did = ui.spot(1 + i as u32, spot, true, true);
        if did.on && at != i { (at, page) = (i, 0) }
        if did.on { side += did.side; if did.accept { side += 1 } }
        ui.plate(spot, at == i);
        ui.c.text(spot[0] + 7, spot[1] + 5, 1, if at == i { PALE } else { DIM }, name);
    }
    at = at.min(NAMES.len() - 1);
    let mut lines = Lines { all: Vec::new(), wide, o, d };
    chapter(at, &mut lines);
    let top = 44;
    let fit = ((h - 40 - top) / LEAD).max(4) as usize;
    let sheets = pages(&lines.all, fit);
    // Arrows for the mouse, the stick and the bumpers for a pad, and the wheel.
    let foot = h - 32;
    let arrows = [[left + wide - 96, foot, 14, 13], [left + wide - 14, foot, 14, 13]];
    let mut turn = side + ui.said.tab - ui.said.scroll;
    for (a, by) in arrows.iter().zip([-1, 1]) { if ui.said.click && ui.said.at.is_some_and(|p| inside(a, p)) { turn += by } }
    let last = sheets.len() - 1;
    let to = (page.min(last) as i32 + turn.signum()).clamp(0, last as i32) as usize;
    if to != page.min(last) { ui.heard.push(Heard::Move) }
    page = to;
    let (from, until) = sheets[page];
    ui.c.rect(left - 13, top, 1, h - 40 - top, LINE);
    for (i, l) in lines.all[from..until].iter().enumerate() {
        let y = top + i as i32 * LEAD;
        ui.c.text(left + l.x, y, 1, l.ink, &l.text);
        if !l.right.is_empty() { ui.c.right(left + wide, y, 1, AMBER, &l.right) }
    }
    if last > 0 {
        ui.c.text(arrows[0][0] + 4, foot + 3, 1, if page > 0 { AMBER } else { LINE }, "<");
        ui.c.centred(left + wide - 48, foot + 3, 1, DIM, &format!("{} OF {}", page + 1, sheets.len()));
        ui.c.text(arrows[1][0] + 4, foot + 3, 1, if page < last { AMBER } else { LINE }, ">");
    }
    desk.guide_at = (at, page);
    if ui.back() { desk.guide = false }
    ui.hint(&if d.is_pad() { d.family.hint("UP DOWN CHAPTER   LEFT RIGHT TURNS THE PAGE   (B) BACK") } else { "UP DOWN CHAPTER   LEFT RIGHT OR THE WHEEL TURNS THE PAGE   ESC BACK".into() });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_chapter_has_all_its_lines_on_some_page_and_none_too_wide() {
        let (o, d) = (Options::default(), Devices::default());
        for n in 0..NAMES.len() {
            let mut l = Lines { all: Vec::new(), wide: 400, o: &o, d: &d };
            chapter(n, &mut l);
            assert!(l.all.len() > 6, "{}", NAMES[n]);
            for i in &l.all {
                assert!(i.x + canvas::width(&i.text) <= 400, "{}: {}", NAMES[n], i.text);
                assert!(!i.text.contains('{'), "{}: a button without a name: {}", NAMES[n], i.text);
            }
            let sheets = pages(&l.all, 22);
            assert!(sheets.iter().all(|(a, b)| b > a && b - a <= 22));
            let shown: usize = sheets.iter().map(|(a, b)| l.all[*a..*b].iter().filter(|l| !l.text.is_empty()).count()).sum();
            assert_eq!(shown, l.all.iter().filter(|l| !l.text.is_empty()).count(), "{}", NAMES[n]);
        }
    }
}
