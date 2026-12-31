//! The page where a gun is worked on: the gun itself turning in the light, every place on it, what goes
//! there, and what that would change before it is done.

use super::{pages::{Desk, GOOD, BAD, number, rare_ink}, ui::{Ui, short}};
use crate::{
    data::{fits::{CHARMS, COATS, Fit, PLACES}, guns::Gun},
    sim::{Game, bag::Item, deeds::Slot},
};
use bevy::prelude::*;
use oz_core::{arsenal::SLOT_COUNT, model::Paint};
use oz_engine::canvas::{AMBER, DIM, Ink, LINE, PALE, fade, wrap};

/// The rows after the places on it.
const PAINT: usize = SLOT_COUNT;
const CHARM: usize = SLOT_COUNT + 1;
const ROWS: usize = SLOT_COUNT + 2;
/// Ids of the first place, and of the first thing that goes there.
const PLACE: u32 = 1;
const CHOICE: u32 = 100;
/// Where the columns begin, how wide they are, and where the window for the gun is.
const LEFT: i32 = 12;
const LEFT_W: i32 = 206;
const MID: i32 = 228;
const TOP: i32 = 36;
const WINDOW_H: i32 = 148;
const NUMBERS_W: i32 = 190;
/// How much larger than in the pack it is held up.
const CLOSER: f32 = 1.55;

/// The window left open for the gun, on a sheet so wide.
pub fn window(w: i32) -> [i32; 4] {
    [MID, TOP, w - MID - 12, WINDOW_H]
}

/// Something to choose for the place that is open.
struct Entry {
    name: String,
    ink: Ink,
    right: String,
    about: String,
    /// The gun with it.
    would: Gun,
    /// It can be done, or why not.
    can: Result<(), String>,
    does: Does,
    swatch: Option<[Paint; 3]>,
}
#[derive(Clone, Copy)]
enum Does { Nothing, Off, Hang(usize), Paint(u8), Charm(u8) }

fn paint_ink(p: Paint) -> Ink {
    let h = p.hex();
    [(h >> 16) as u8, (h >> 8) as u8, h as u8, 255]
}

fn entries(g: &Game, gun: &Gun, place: usize) -> Vec<Entry> {
    let level = g.hero.life.level;
    let locked = |at: u8| if at <= level { Ok(()) } else { Err(format!("AT LEVEL {at}")) };
    match place {
        PAINT => COATS.iter().enumerate().map(|(n, c)| {
            let mut seed = gun.seed;
            seed.worked.coat = n as u8;
            let now = gun.seed.worked.coat == n as u8;
            let would = seed.build();
            let swatch = would.def.frame.map(|f| [f.body, f.accent, f.furniture]);
            Entry { name: c.name.into(), ink: PALE, right: if now { "ON IT".into() } else { String::new() }, about: "PAINT CHANGES HOW IT LOOKS, AND NOTHING ELSE. FRIENDS SEE IT TOO.".into(), would, can: locked(c.level), does: if now { Does::Nothing } else { Does::Paint(n as u8) }, swatch }
        }).collect(),
        CHARM => CHARMS.iter().enumerate().map(|(n, (name, at))| {
            let mut seed = gun.seed;
            seed.worked.charm = n as u8;
            let now = gun.seed.worked.charm == n as u8;
            Entry { name: (*name).into(), ink: PALE, right: if now { "ON IT".into() } else { String::new() }, about: "IT HANGS AT THE SIDE AND SWINGS WHEN YOU MOVE. LUCK IS NOT INCLUDED.".into(), would: seed.build(), can: locked(*at), does: if now { Does::Nothing } else { Does::Charm(n as u8) }, swatch: None }
        }).collect(),
        _ => {
            let mut all = Vec::new();
            let on = Fit::off(&gun.def, place, gun.parts[place]);
            if let Some(f) = on {
                all.push(Entry { name: f.name().into(), ink: rare_ink(f.rare()), right: "ON IT".into(), about: f.about(), would: gun.clone(), can: Ok(()), does: Does::Nothing, swatch: None });
                all.push(Entry { name: "TAKE IT OFF".into(), ink: PALE, right: String::new(), about: "IT GOES INTO YOUR PACK. PUT IT ON ANOTHER GUN, OR GIVE IT TO SOMEBODY.".into(), would: gun.seed.with(place, 0).build(), can: Ok(()), does: Does::Off, swatch: None });
            }
            all.extend(g.choices(gun, place).into_iter().map(|c| Entry {
                name: c.fit.name().into(), ink: if c.have.is_some() { rare_ink(c.fit.rare()) } else { fade(rare_ink(c.fit.rare()), 0.5) },
                right: if c.have.is_some() { format!("YOU HAVE {}", c.many) } else { "NOT FOUND YET".into() },
                about: c.fit.about(), would: gun.seed.with(place, c.at).build(),
                can: if c.have.is_some() { Ok(()) } else { Err("IN RACKS, TOOLBOXES AND SHOPS, OR MADE AT A BENCH".into()) },
                does: c.have.map_or(Does::Nothing, Does::Hang), swatch: None,
            }));
            all
        }
    }
}

/// The page. Says what the buttons do, and which gun is open after it.
pub fn smithy(ui: &mut Ui, desk: &mut Desk, g: &mut Game, s: Slot) -> (String, Slot) {
    let (w, h) = (ui.c.w, ui.c.h);
    // One of the two at hand, or the one from the pack that it was opened with.
    let mut guns: Vec<(Slot, &str)> = [(Slot::Gun(0), "FIRST GUN"), (Slot::Gun(1), "SECOND GUN")].into_iter().filter(|(s, _)| g.gun_at(*s).is_some()).collect();
    if matches!(s, Slot::Bag(_)) { guns.push((s, "IN THE PACK")) }
    let Some(gun) = g.gun_at(s) else {
        let to = guns.iter().find(|x| g.gun_at(x.0).is_some()).map_or(s, |x| x.0);
        if to == s { ui.c.centred(w / 2, h / 2, 1, DIM, "YOU HAVE NO GUN TO WORK ON."); }
        return ("(B) BACK".into(), to);
    };
    let names: Vec<&str> = guns.iter().map(|x| x.1).collect();
    let now = guns.iter().position(|x| x.0 == s).unwrap_or(0);
    let to = ui.tabs(&names, now, 12, ("", ""));
    if to != now { return (String::new(), guns[to].0) }

    // ---- The places on it ----
    ui.c.text(LEFT, TOP, 1, rare_ink(gun.seed.rare), &short(&gun.name, 34));
    let in_choices = ui.at >= CHOICE;
    let mut off = None;
    for n in 0..ROWS {
        let at = [LEFT, TOP + 13 + n as i32 * 26, LEFT_W, 24];
        let did = ui.spot(PLACE + n as u32, at, false, true);
        // A pointer goes over other places on its way to the parts: with it, one is opened by a click.
        if did.on && (did.accept || ui.said.step.is_some() || ui.said.scroll != 0 || ui.said.at.is_none()) { desk.place = n }
        let open = desk.place == n;
        ui.plate(at, did.on);
        if open && !did.on { ui.c.rect(at[0], at[1], 2, at[3], AMBER) }
        let on = gun.parts.get(n).and_then(|p| Fit::off(&gun.def, n, *p));
        let (name, ink) = match n {
            PAINT => (COATS[usize::from(gun.seed.worked.coat) % COATS.len()].name, PALE),
            CHARM => (CHARMS[usize::from(gun.seed.worked.charm) % CHARMS.len()].0, PALE),
            _ => on.map_or(("-", LINE), |f| (f.name(), rare_ink(f.rare()))),
        };
        ui.c.text(at[0] + 7, at[1] + 3, 1, if open { AMBER } else { DIM }, match n { PAINT => "PAINT", CHARM => "CHARM", n => PLACES[n] });
        ui.c.text(at[0] + 7, at[1] + 13, 1, ink, name);
        if n < SLOT_COUNT && let more @ 1.. = g.spare(&gun, n) { ui.c.right(at[0] + at[2] - 6, at[1] + 8, 1, GOOD, &format!("{more} IN PACK")) }
        if did.on && did.accept { ui.at = CHOICE; }
        if did.on && did.alt { off = Some(n) }
    }
    let y = TOP + 13 + ROWS as i32 * 26 + 2;
    let strip = ui.row(90, LEFT, y, LEFT_W, PALE, "TAKE EVERYTHING OFF", "").accept;

    // ---- What goes there ----
    let all = entries(g, &gun, desk.place);
    let list = [MID, TOP + WINDOW_H + 18, w - MID - NUMBERS_W - 24, h - TOP - WINDOW_H - 18 - 48];
    ui.c.text(MID, list[1] - 11, 1, AMBER, match desk.place { PAINT => "PAINTS", CHARM => "CHARMS", _ => "WHAT GOES THERE" });
    if all.is_empty() { ui.c.block(MID, list[1] + 4, list[2], DIM, "NOTHING GOES THERE ON THIS ONE."); }
    let mut chosen: Option<(usize, bool)> = None;
    ui.list(CHOICE, list, 17, all.len(), |ui, n, at, did| {
        let e = &all[n];
        ui.plate(at, did.on);
        let mut x = at[0] + 7;
        if let Some(paints) = e.swatch { for p in paints { ui.c.rect(x, at[1] + 4, 7, 8, paint_ink(p)); x += 7 } x += 5 }
        let right = if let (Err(why), None) = (&e.can, matches!(e.does, Does::Hang(_) | Does::Nothing).then_some(())) { why.clone() } else { e.right.clone() };
        let most = ((at[2] - (x - at[0]) - oz_engine::canvas::width(&right) - 12) / 6).max(4) as usize;
        ui.c.text(x, at[1] + 5, 1, if e.can.is_err() { fade(e.ink, 0.55) } else { e.ink }, &short(&e.name, most));
        ui.c.right(at[0] + at[2] - 6, at[1] + 5, 1, if e.can.is_err() { DIM } else { AMBER }, &right);
        if did.on { chosen = Some((n, did.accept)) }
    });

    // ---- The gun, as it is or as it would be ----
    let e = chosen.map(|(n, _)| &all[n]);
    let seen = e.map_or(&gun, |e| &e.would);
    desk.shown = Some(Item::gun(seen.seed));
    desk.window = Vec2::new((MID + (w - MID) / 2) as f32 / w as f32, (TOP + WINDOW_H / 2) as f32 / h as f32);
    desk.close = CLOSER;
    desk.turned += Vec2::new(ui.said.turn.0, ui.said.turn.1);
    ui.c.frame(MID - 1, TOP - 1, w - MID - 10, WINDOW_H + 2, LINE);
    numbers(ui, &gun, seen, w - NUMBERS_W - 12, TOP + WINDOW_H + 7);
    let about = e.map_or_else(|| g.gun_at(s).map_or(String::new(), |g| g.seed.maker.facts().says.into()), |e| if let Err(why) = &e.can { format!("{} {why}.", e.about) } else { e.about.clone() });
    for (n, l) in wrap(&about, list[2]).iter().take(3).enumerate() { ui.c.text(MID, h - 46 + n as i32 * 10, 1, DIM, l); }

    // ---- And it is done ----
    let mut to = s;
    if strip { g.strip(s) }
    if let Some(n) = off { match n { PAINT => { g.paint_gun(s, 0); } CHARM => { g.charm_gun(s, 0); } n => if !g.unhang(s, n) { ui.deny() } } }
    if let Some((n, true)) = chosen {
        let done = all[n].can.is_ok() && match all[n].does {
            Does::Nothing => false,
            Does::Off => g.unhang(s, desk.place),
            Does::Hang(part) => { if let Some(at) = g.hang(s, part) { to = at; true } else { false } }
            Does::Paint(c) => g.paint_gun(s, c),
            Does::Charm(c) => g.charm_gun(s, c),
        };
        // What hangs there now is at the top; paints stay where they were.
        if done && desk.place < SLOT_COUNT { ui.at = CHOICE } else if !done { ui.deny() }
    }
    if in_choices && ui.back() { ui.at = PLACE + desk.place as u32 }
    (if in_choices { "(A) PUT IT ON   (RS) TURN IT   (B) BACK TO THE GUN" } else { "(A) CHOOSE   (X) TAKE IT OFF   (LB)(RB) OTHER GUN   (RS) TURN IT   (B) BACK" }.into(), to)
}

/// What it does, and by how much that would change.
fn numbers(ui: &mut Ui, now: &Gun, would: &Gun, x: i32, y: i32) {
    let (a, b) = (&would.stats, &now.stats);
    let lines: [(&str, f32, f32, bool, &str); 11] = [
        ("HARM", a.damage, b.damage, false, ""),
        ("A SECOND", would.a_second(), now.a_second(), false, ""),
        ("MAGAZINE", f32::from(a.mag), f32::from(b.mag), false, ""),
        ("RELOAD", a.reload, b.reload, true, " S"),
        ("SPREAD", a.spread.to_degrees(), b.spread.to_degrees(), true, ""),
        ("SPREAD, AIMED", (a.spread * a.ads_spread).to_degrees(), (b.spread * b.ads_spread).to_degrees(), true, ""),
        ("KICK", a.recoil * 100.0, b.recoil * 100.0, true, ""),
        ("REACH", a.range, b.range, false, " M"),
        ("QUICK TO THE EYE", a.handling * 100.0, b.handling * 100.0, false, "%"),
        ("HEARD FROM", would.loud(), now.loud(), true, " M"),
        ("WEIGHT", a.weight, b.weight, true, " KG"),
    ];
    for (n, (name, v, was, less, unit)) in lines.into_iter().enumerate() {
        let y = y + n as i32 * 12;
        let d = v - was;
        let same = d.abs() < v.abs().max(0.02) * 0.01;
        let ink = if same { PALE } else if (d > 0.0) != less { GOOD } else { BAD };
        ui.c.text(x, y, 1, DIM, name);
        ui.c.right(x + 145, y, 1, ink, &format!("{}{unit}", number(v)));
        if !same { ui.c.right(x + NUMBERS_W, y, 1, ink, &format!("{}{}", if d > 0.0 { "+" } else { "-" }, number(d.abs()))) }
    }
}
