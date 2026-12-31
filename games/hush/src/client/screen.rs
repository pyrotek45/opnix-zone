//! Words and marks over the world, and every page: drawn on the one sheet of pixels.

use super::{
    Play,
    eye::{Eye, on_sheet},
    icons,
    options::{Do, Options, Set},
    scene::v3,
};
use crate::{
    data::{arms::Element, foes::{Able, Omen}, gear::{Slot, Use}, lords, regions::REGIONS},
    sim::{
        Fx, Game,
        foe::{Act, State},
        map::{Floor, Prop, Tile},
        menu::{Dial, Icon, Row, Shape, Tone, View},
        party::LIFT,
    },
};
use bevy::prelude::*;
use oz_engine::present::Picture;
use oz_input::hands::Devices;
use oz_engine::canvas::*;

#[derive(Resource, Default)]
pub struct Sheet {
    pub(super) c: Canvas,
    /// A page lies over nearly all of the world.
    pub covers: bool,
    /// Seconds since a blow of one's own found something, and whether it was a great one.
    found: (f32, bool),
    pub size: i32,
    /// What can be pointed at: where, and which it is.
    pub spots: Vec<([i32; 4], usize)>,
    pub tabs: Vec<([i32; 4], usize)>,
    /// The skill learned last, and seconds since.
    pub learned: Option<(usize, f32)>,
    /// How full the line of lessons looks, and seconds since it last grew.
    pub lesson: (f32, f32),
    /// The lines of the list at the side.
    pub columns: Vec<([i32; 4], usize)>,
    /// Where one's own figure is to stand, if this page has room for it.
    pub figure: Option<super::portrait::Figure>,
    /// The guide as it was before the page that is being turned.
    pub(super) leaves: super::magazine::Leaves,
    /// Who that would be.
    own: Option<super::beings::Outfit>,
    numbers: Vec<Number>,
    notes: Vec<(String, f32)>,
    banner: Option<(String, String, f32)>,
    /// What was shouted with an art, and how long ago.
    cry: Option<(String, f32)>,
    life: f32,
    from: usize,
    lord: f32,
    /// The streak as it was last seen, and seconds since it last went up.
    streak: (u32, f32),
    map_at: Vec2,
    pings: Vec<Pointed>,
    /// How much life each foe near here had a moment ago: what a blow took is seen to go.
    was: std::collections::HashMap<u32, f32>,
    /// Where one was hurt from: which way, facing which way, and how long since.
    hurts: Vec<(f32, f32, f32)>,
}

impl Sheet {
    /// Clean, and of this size.
    #[cfg(test)]
    pub(super) fn paper(&mut self, (w, h): (i32, i32)) {
        self.c.fit(w, h);
        self.spots.clear();
    }

    /// Pixels of its own there are.
    pub(super) fn wide_and_tall(&self) -> (i32, i32) {
        (self.c.w, self.c.h)
    }

    /// Whether the large words of the moment are there, so that nothing else is to be.
    fn under_words(&self, x: i32, y: i32) -> bool {
        self.banner.is_some() && (x - self.c.w / 2).abs() < 130 && (y - self.c.h / 5).abs() < 44
    }
}

/// Somebody has pointed at something.
struct Pointed {
    who: u8,
    at: Vec2,
    high: f32,
    word: String,
    age: f32,
}

/// For how long it is shown.
const POINTED: f32 = 7.0;

struct Number {
    at: Vec3,
    text: String,
    ink: Ink,
    great: bool,
    age: f32,
    side: f32,
}


pub(super) fn tone(t: Tone) -> Ink {
    match t {
        Tone::Plain => PALE,
        Tone::Dim => DIM,
        Tone::Good => GREEN,
        Tone::Bad => RED,
        Tone::Gold => AMBER,
        Tone::Rare(r) => icons::of_rarity(r),
        Tone::Touch(e) => icons::of_element(e),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw(time: Res<Time>, play: Res<Play>, o: Res<Options>, d: Res<Devices>, eye: Res<Eye>, mut sheet: ResMut<Sheet>, windows: Query<&Window>, mut picture: ResMut<Picture>) {
    let Ok(window) = windows.single() else { return };
    let (w, h) = (window.physical_width().max(16) as i32, window.physical_height().max(16) as i32);
    let size = ((h as f32 / [450.0, 360.0, 300.0, 240.0][o.n(Set::Words) as usize]).round() as i32).min(w / NARROWEST).max(1);
    let s = &mut *sheet;
    s.size = size;
    s.c.fit(w / size, h / size);
    s.spots.clear();
    s.tabs.clear();
    s.columns.clear();
    s.figure = None;
    s.covers = false;
    s.found.0 += time.delta_secs();
    s.own = play.game.as_ref().map(|g| super::beings::Outfit::of(&g.save, g.me)).or_else(|| play.front.figure().as_ref().map(super::portrait::of));
    let dt = time.delta_secs();
    hear(s, &play, dt);
    let now = time.elapsed_secs();
    if let Some(game) = &play.game {
        // While a guardian shows itself there is nothing else to look at.
        let shown = matches!(game.lord_shows(), Some((_, Act::Entrance, ..))) || play.staged();
        if !shown && !game.paused() && !play.aside() && !play.photo {
            marks(s, game, &eye, &o, now);
            hud(s, game, &o, &d, now, dt);
            if let Some(l) = play.lessons.shown().filter(|_| game.dying.is_none()) {
                lesson(s, l, &o, &d);
            }
        }
        if !play.photo {
            let enough = play.staged().then(|| super::options::name_buttons("{act} GET ON WITH IT", &o, &d));
            card(s, game, enough);
            said(s, play.game.as_ref().map_or(0, |g| g.others.len() as i32), play.aside() || game.view().is_some_and(|v| !matches!(v.shape, Shape::Speech)));
        }
        if let Some(t) = game.dying {
            let (cw, ch) = (s.c.w, s.c.h);
            s.c.rect(0, 0, cw, ch, fade(BLACK, (t - 0.8) / 1.4));
        }
        if play.guide.open {
            super::magazine::draw(s, &play.guide, &d, now);
        } else if play.panel.open {
            page(s, &play.panel.view(&o, &d), &d, Some(game), now, false);
        } else if let Some(v) = game.view() {
            if let Some(f) = v.whose.and_then(|id| game.others.iter().find(|f| f.id == id)) {
                s.own = Some(super::beings::Outfit::of(&f.save, f.id));
            }
            if let Some((place, id)) = v.trying {
                // As they would look with it on.
                let mut save = game.save.clone();
                if place.put(&mut save, id) {
                    s.own = Some(super::beings::Outfit::of(&save, game.me));
                }
            }
            if let Some((slot, how)) = v.looking {
                let mut save = game.save.clone();
                save.wardrobe.show(slot, how);
                s.own = Some(super::beings::Outfit::of(&save, game.me));
            }
            page(s, &named(v, &o, &d), &d, Some(game), now, false);
        }
    } else if play.guide.open {
        super::magazine::draw(s, &play.guide, &d, now);
    } else if play.panel.open {
        page(s, &play.panel.view(&o, &d), &d, None, now, false);
    } else {
        page(s, &named(play.front.view(), &o, &d), &d, None, now, play.front.page == crate::sim::menu::FrontPage::Title);
    }
    if play.black > 0.0 {
        let (cw, ch) = (s.c.w, s.c.h);
        s.c.rect(0, 0, cw, ch, fade(BLACK, play.black));
    }
    picture.sheet_each = size.max(1) as u32;
    picture.lay(s.c.w.max(1) as u32, &s.c.data);
}

/// The page, with the buttons called what they are.
fn named(mut v: View, o: &Options, d: &Devices) -> View {
    for (text, _) in v.detail.iter_mut().filter(|(t, _)| t.contains('{')) {
        *text = super::options::name_buttons(text, o, d);
    }
    v
}

/// One thing worth knowing, at the right, until it has been done.
fn lesson(s: &mut Sheet, (title, text, part, well): (&str, &str, f32, bool), o: &Options, d: &Devices) {
    let c = &mut s.c;
    let wide = (c.w / 3).clamp(150, 210);
    let lines = wrap(&super::options::name_buttons(text, o, d), wide - 20);
    let tall = 22 + lines.len() as i32 * LEAD;
    let (x, y) = (c.w - 10 - wide + ((1.0 - part) * 24.0) as i32, 110);
    let ink = if well { GREEN } else { AMBER };
    c.plate(x, y, wide, tall, fade(DEEP, 0.92 * part), fade(LINE, part));
    c.rect(x, y, 2, tall, fade(ink, part));
    c.text(x + 10, y + 6, 1, fade(ink, part), if well { "GOOD" } else { title });
    for (i, line) in lines.iter().enumerate() {
        c.text(x + 10, y + 19 + i as i32 * LEAD, 1, fade(if well { DIM } else { PALE }, part), line);
    }
}

/// Takes note of what the rules said happened.
fn hear(s: &mut Sheet, play: &Play, dt: f32) {
    for n in &mut s.numbers {
        n.age += dt;
    }
    s.numbers.retain(|n| n.age < 0.85);
    for n in &mut s.notes {
        n.1 += dt;
    }
    s.notes.retain(|n| n.1 < 4.6);
    if let Some(c) = &mut s.cry {
        c.1 += dt;
        if c.1 > CRY {
            s.cry = None;
        }
    }
    if let Some((_, t)) = &mut s.learned {
        *t += dt;
    }
    if play.staged() {
        s.banner = None;
    }
    if let Some(b) = &mut s.banner {
        // Not now, if something is coming.
        b.2 += dt * if play.game.as_ref().is_some_and(|g| g.foes.iter().any(|f| f.awake() && f.at.distance(g.body.at) < 9.0)) { 2.5 } else { 1.0 };
        if b.2 > 4.2 {
            s.banner = None;
        }
    }
    s.pings.iter_mut().for_each(|p| p.age += dt);
    s.pings.retain(|p| p.age < POINTED);
    s.hurts.iter_mut().for_each(|h| h.2 += dt);
    s.hurts.retain(|h| h.2 < 1.1);
    if let Some(g) = &play.game {
        let ease = 1.0 - (-3.5 * dt).exp();
        let old = std::mem::take(&mut s.was);
        s.was = g.foes.iter().filter(|f| f.alive() && f.at.distance(g.body.at) < 16.0).map(|f| {
            let was = old.get(&f.id).copied().unwrap_or(f.life).max(f.life);
            (f.id, was + (f.life - was) * ease)
        }).collect();
    }
    for fx in &play.fx {
        match fx {
            Fx::Knock(way) => if let Some(g) = &play.game && way.length() > 0.01 {
                s.hurts.push(((-way.x).atan2(-way.y), g.body.yaw, 0.0));
                if s.hurts.len() > 6 {
                    s.hurts.remove(0);
                }
            },
            Fx::Ping { who, at, high, word } => {
                // Each has one finger to point with.
                s.pings.retain(|p| p.who != *who);
                s.pings.push(Pointed { who: *who, at: *at, high: *high, word: word.clone(), age: 0.0 });
            }
            Fx::Harm { at, high, amount, great, element, mine } => {
                if *mine {
                    s.found = (0.0, *great);
                }
                let side = if s.numbers.len().is_multiple_of(2) { 1.0 } else { -1.0 };
                s.numbers.push(Number { at: v3(*at, *high), text: format!("{:.0}", amount.max(1.0)), ink: if *great { AMBER } else { icons::of_element(*element) }, great: *great, age: 0.0, side });
            }
            Fx::Note(text) => {
                s.notes.retain(|n| n.0 != *text);
                s.notes.push((text.clone(), 0.0));
                if s.notes.len() > 5 {
                    s.notes.remove(0);
                }
            }
            Fx::Learned(which) => s.learned = Some((*which, 0.0)),
            Fx::Cry(words) => s.cry = Some((words.clone(), 0.0)),
            Fx::Banner(big, small) => s.banner = Some((big.clone(), small.clone(), 0.0)),
            Fx::Enter => {
                s.numbers.clear();
                s.pings.clear();
            }
            _ => {}
        }
    }
}

/// Marks over heads, and the numbers of what was done to them.
fn marks(s: &mut Sheet, game: &Game, eye: &Eye, o: &Options, now: f32) {
    let (w, h) = (s.c.w as f32, s.c.h as f32);
    let place = |at: Vec3| on_sheet(eye, w / h, eye.vertical(), at).map(|p| (p.x * w, p.y * h));
    for foe in &game.foes {
        if !foe.shows() || !foe.alive() || foe.at.distance(game.body.at) > 26.0 {
            continue;
        }
        let near = foe.at.distance(game.body.at) < 9.0;
        let head = v3(foe.at, foe.tall() + 0.22);
        let lord = foe.kind.is_lord();
        let locked = game.body.lock == Some(foe.id);
        let sees = game.floor.sees(game.body.at, foe.at);
        if let Some((omen, along, left)) = foe.omen().filter(|_| o.on(Set::Marks) && !foe.silent() && (sees || near)) {
            let Some((x, y)) = place(head) else {
                // It is behind: a mark at the edge says so.
                aside(s, game, foe.at, left, omen);
                continue;
            };
            if x < 4.0 || x > w - 4.0 {
                aside(s, game, foe.at, left, omen);
                continue;
            }
            let y = y.clamp(16.0, h - 40.0);
            omen_mark(&mut s.c, x, y - 6.0, omen, along, left);
        } else if let Some((x, y)) = place(head) {
            let (x, y) = (x as i32, y as i32);
            if matches!(foe.state, State::Reel { .. }) {
                // Stars going round.
                for i in 0..3 {
                    let a = now * 5.0 + i as f32 * 2.1;
                    s.c.rect(x + (a.cos() * 11.0) as i32 - 1, y - 6 + (a.sin() * 3.0) as i32 - 1, 3, 3, AMBER);
                }
            }
        }
        if !lord && sees && (foe.life < foe.max || locked || foe.great && foe.awake()) && foe.at.distance(game.body.at) < 15.0 && let Some((x, y)) = place(head) && !s.under_words(x as i32, y as i32) {
            let (x, y) = (x as i32, y as i32 + 2);
            let half = if foe.great { 24 } else { 14 };
            if foe.great {
                s.c.centred(x, y - 10, 1, AMBER, &foe.name());
            }
            let was = s.was.get(&foe.id).copied().unwrap_or(foe.life);
            s.c.bar(x - half, y, half * 2, 2, was / foe.max, PALE);
            s.c.rect(x - half, y, (((half * 2) as f32 * foe.life / foe.max).ceil() as i32).clamp(0, half * 2), 2, RED);
            if foe.sturdy() > 1.5 {
                s.c.rect(x - half, y + 3, ((half * 2) as f32 * foe.stance / foe.sturdy()) as i32, 1, AMBER);
            }
        }
        if locked && !foe.airborne() && let Some((x, y)) = place(v3(foe.at, foe.tall() * 0.62)) {
            let (x, y) = (x as i32, y as i32);
            for (i, j) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                s.c.rect(x + i * 5 - i32::from(i < 0), y + j * 5, 2, 1, PALE);
                s.c.rect(x + i * 6, y + j * 4, 1, 1, PALE);
            }
            s.c.rect(x, y, 1, 1, PALE);
        }
    }
    // Friends: a name over each, further off the fainter; one who is down is seen through walls.
    for o in &game.others {
        let gap = o.body.at.distance(game.body.at);
        let down = o.down;
        let seen = game.floor.sees(game.body.at, o.body.at);
        if !seen && down.is_none() && gap < 12.0 {
            continue;
        }
        let Some((x, y)) = place(v3(o.body.at, if down.is_some() { 1.15 } else { 2.05 })).filter(|(x, _)| *x > 2.0 && *x < w - 2.0) else {
            if down.is_some() {
                let ink = if (now * 5.0).sin() > 0.0 { RED } else { PALE };
                beside(s, game, o.body.at, (s.c.h / 2, ink), &format!("DOWN  {gap:.0} M"));
            } else if gap > 5.0 {
                // Which way they went, without having to look for them.
                beside(s, game, o.body.at, (s.c.h / 2 + 14 + i32::from(o.id) * 12, fade(FRIEND, 0.8)), &format!("{}  {gap:.0} M", o.save.name));
            }
            continue;
        };
        let (x, y) = (x as i32, y.clamp(14.0, h - 60.0) as i32);
        if let Some(d) = down {
            if (now * 5.0).sin() > -0.5 {
                s.c.centred(x, y - 12, 1, RED, "DOWN");
            }
            s.c.centred(x, y - 2, 1, FRIEND, &format!("{}  {gap:.0} M", o.save.name));
            if d.lift > 0.02 {
                s.c.bar(x - 20, y + 9, 40, 3, d.lift / LIFT, GREEN);
            }
        } else {
            let k = (1.15 - gap / 40.0).clamp(0.35, 1.0);
            // Not through the large words, while there are any.
            if s.under_words(x, y) {
                continue;
            }
            s.c.centred(x, y - 8, 1, fade(FRIEND, k), &o.save.name);
            if gap < 18.0 && o.body.life < o.body.max_life * 0.995 {
                s.c.bar(x - 14, y + 2, 28, 2, o.body.life / o.body.max_life, RED);
            }
        }
    }
    // Where it came from, about the middle of the view.
    if o.on(Set::Marks) {
        for (way, yaw, age) in &s.hurts {
            let (a, k) = (way + crate::sim::map::turn(*yaw, game.body.yaw), (1.1 - age).min(1.0));
            let r = 44.0 + 10.0 * (1.0 - age * 6.0).max(0.0);
            for i in -14..=14 {
                let edge = 1.0 - (i as f32 / 15.0).abs();
                let t = a + i as f32 * 0.024;
                for d in 0..1 + (edge * 4.0) as i32 {
                    let r = r + d as f32;
                    s.c.dot((w / 2.0 + t.sin() * r) as i32, (h / 2.0 - t.cos() * r) as i32, fade(RED, k * 0.85));
                }
            }
        }
    }
    // What has been pointed at: a ring that closes on it, and its name.
    for p in std::mem::take(&mut s.pings) {
        let ink = fade(SEATS[usize::from(p.who) % 4], ((POINTED - p.age) * 1.2).min(1.0));
        let gap = p.at.distance(game.body.at);
        if let Some((x, y)) = place(v3(p.at, p.high)).filter(|(x, y)| *x > 4.0 && *x < w - 4.0 && *y > 4.0 && *y < h - 4.0) {
            let r = 6.0 + 26.0 * (1.0 - p.age * 3.0).max(0.0);
            s.c.ring(x, y, r + (now * 5.0).sin(), 1.4, ink);
            s.c.rect(x as i32 - 1, y as i32 - 1, 3, 3, ink);
            s.c.centred(x as i32, y as i32 - 22, 1, ink, &p.word);
            s.c.centred(x as i32, y as i32 + 11, 1, fade(PALE, 0.7), &format!("{gap:.0} M"));
        } else {
            beside(s, game, p.at, (s.c.h / 2 - 14 - i32::from(p.who) * 12, ink), &format!("{}  {gap:.0} M", p.word));
        }
        s.pings.push(p);
    }
    let numbers = std::mem::take(&mut s.numbers);
    for n in numbers.iter().filter(|_| o.on(Set::Numbers)) {
        if let Some((x, y)) = place(n.at) {
            let up = 1.0 - (1.0 - n.age / 0.85).powi(3);
            let size = if n.great { if n.age < 0.08 { 3 } else { 2 } } else { 1 };
            let ink = fade(n.ink, (0.85 - n.age) * 4.0);
            s.c.centred((x + n.side * up * 12.0) as i32, (y - 8.0 - up * 20.0) as i32, size, ink, &n.text);
        }
    }
    s.numbers = numbers;
    // The middle of the view.
    let (cx, cy) = (s.c.w / 2, s.c.h / 2);
    if game.body.lock.is_none() {
        s.c.rect(cx, cy, 1, 1, fade(PALE, 0.7));
    }
    // It answers when a blow of one's own has found something.
    let (age, great) = s.found;
    if age < FOUND {
        let k = age / FOUND;
        let (ink, out) = (fade(if great { AMBER } else { PALE }, 1.0 - k), 3 + (k * 3.0) as i32 + i32::from(great));
        for (x, y) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
            for i in 0..if great { 4 } else { 3 } {
                s.c.rect(cx + x * (out + i), cy + y * (out + i), 1, 1, ink);
            }
        }
    }
}

/// Each at the table has a colour: the one their scarf is.
/// Those on one's own side.
const FRIEND: Ink = [128, 220, 116, 255];
pub const SEATS: [Ink; 4] = [[216, 150, 70, 255], [104, 172, 196, 255], [154, 182, 96, 255], [206, 100, 98, 255]];

/// Someone who needs lifting, and is not in view: which way to turn.
fn beside(s: &mut Sheet, game: &Game, at: Vec2, (h, ink): (i32, Ink), words: &str) {
    let turn = game.bearing(at);
    let w = s.c.w;
    if turn > 0.0 {
        s.c.bold(6, h, 1, ink, &format!("< {words}"));
    } else {
        s.c.right(w - 6, h, 1, ink, &format!("{words} >"));
    }
}

/// The shape says how it comes; what closes on it says when.
pub(super) fn omen_mark(c: &mut Canvas, x: f32, y: f32, omen: Omen, along: f32, left: f32) {
    let now = left < 0.17;
    let own = match omen {
        Omen::Ring => PALE,
        Omen::Diamond => RED,
        Omen::Triangle => AMBER,
        Omen::Dart => BLUE,
    };
    let ink = if now { [255, 255, 255, 255] } else { own };
    let inner = 5.0;
    let outer = inner + 13.0 * (1.0 - along).max(0.0);
    let (xi, yi) = (x as i32, y as i32);
    match omen {
        Omen::Ring => {
            c.ring(x, y, inner + 1.0, 4.0, fade(BLACK, 0.7));
            c.ring(x, y, inner, 1.8, ink);
            c.ring(x, y, outer, 1.2, fade(ink, 0.8));
        }
        _ => {
            let shape = |r: f32| -> Vec<(i32, i32)> {
                match omen {
                    Omen::Diamond => vec![(0.0, -r), (r, 0.0), (0.0, r), (-r, 0.0)],
                    Omen::Triangle => vec![(0.0, -r), (r, r * 0.8), (-r, r * 0.8)],
                    _ => vec![(r, 0.0), (-r * 0.8, -r * 0.7), (-r * 0.3, 0.0), (-r * 0.8, r * 0.7)],
                }.into_iter().map(|(a, b)| (xi + a as i32, yi + b as i32)).collect()
            };
            let mut path = |r: f32, ink: Ink| {
                let p = shape(r);
                for i in 0..p.len() {
                    c.line(p[i], p[(i + 1) % p.len()], ink);
                }
            };
            path(inner + 3.0, fade(BLACK, 0.7));
            path(inner, fade(BLACK, 0.7));
            path(inner + 2.0, ink);
            path(inner + 1.0, ink);
            path(outer + 3.0, fade(ink, 0.8));
        }
    }
    if now {
        c.disc(xi, yi, 3, ink);
    }
}

fn aside(s: &mut Sheet, game: &Game, at: Vec2, left: f32, omen: Omen) {
    let turn = game.bearing(at);
    let (cx, cy) = (s.c.w as f32 / 2.0, s.c.h as f32 / 2.0);
    let way = Vec2::new(-turn.sin(), -turn.cos());
    let p = Vec2::new(cx, cy) + way * Vec2::new(cx * 0.62, cy * 0.62);
    let ink = if left < 0.17 { [255, 255, 255, 255] } else if omen == Omen::Ring { PALE } else { RED };
    let side = way.perp();
    for i in 0..8 {
        let k = i as f32;
        let (a, b) = (p - way * k + side * k * 0.8, p - way * k - side * k * 0.8);
        s.c.line((a.x as i32, a.y as i32), (b.x as i32, b.y as i32), ink);
    }
}

/// Seconds the words of an art stand there.
const CRY: f32 = 1.3;

/// How much the rest is moved up for it.
const LESSON_ROOM: i32 = 14;
/// How high the line of lessons is, and into how many it is cut.
const LESSON_HIGH: i32 = 9;
const LESSON_PARTS: i32 = 10;

/// The line along the foot of the view: how near the next level is.
fn lesson_line(c: &mut Canvas, seen: &mut (f32, f32), game: &Game, dt: f32) {
    let (w, h) = (c.w, c.h);
    let now = game.save.level as f32 + (game.save.lesson as f32 / game.save.needed().max(1) as f32).min(1.0);
    if (now - seen.0).abs() > 2.0 {
        *seen = (now, 9.0);
    }
    if now > seen.0 + 0.0005 {
        seen.1 = 0.0;
    }
    seen.0 += (now - seen.0) * (1.0 - (-4.0 * dt).exp());
    seen.1 += dt;
    let y = h - LESSON_HIGH - 1;
    let label = format!("LEVEL {}", game.save.level);
    let (left, right) = (12, w - 12);
    let long = right - left;
    let part = seen.0.fract();
    let lit = (1.0 - seen.1 / 0.8).clamp(0.0, 1.0);
    c.rect(left - 1, y - 2, long + 2, LESSON_HIGH + 1, fade(BLACK, 0.7));
    c.rect(left, y - 1, long, LESSON_HIGH - 1, DEEP);
    c.rect(left, y - 1, (long as f32 * part) as i32, LESSON_HIGH - 1, mix(AMBER, PALE, lit * 0.6));
    c.rect(left, y - 1, (long as f32 * part) as i32, 1, mix(AMBER, PALE, 0.4 + lit * 0.6));
    c.frame(left - 1, y - 2, long + 2, LESSON_HIGH + 1, LINE);
    for k in 1..LESSON_PARTS {
        c.rect(left + long * k / LESSON_PARTS, y - 1, 1, LESSON_HIGH - 1, fade(BLACK, 0.55));
    }
    c.bold(w / 2 - width(&label) / 2, y - 12, 1, mix(AMBER, PALE, lit), &label);
}

fn hud(s: &mut Sheet, game: &Game, o: &Options, d: &Devices, now: f32, dt: f32) {
    let (w, h) = (s.c.w, s.c.h);
    let b = &game.body;
    let c = &mut s.c;
    let label = |a: Do| o.binds.prompt(d, a).replace("MOUSE1", "LMB").replace("MOUSE2", "RMB").replace("MOUSE3", "MMB");
    // Life, spirit, breath: longer when there is more of it.
    s.life += (b.life - s.life) * (1.0 - (-3.0 * dt).exp());
    let (x, y) = (12, h - 38 - LESSON_ROOM);
    let wide = (70.0 + b.max_life * 0.32).min(190.0) as i32;
    c.bar(x, y, wide, 7, s.life.max(b.life) / b.max_life, [120, 40, 40, 255]);
    let full = (wide as f32 * (b.life / b.max_life).clamp(0.0, 1.0)) as i32;
    c.rect(x, y, full, 7, RED);
    c.rect(x, y, full, 1, [204, 74, 62, 255]);
    if b.ward > 0.0 {
        c.frame(x - 2, y - 2, wide + 4, 11, BLUE);
    }
    c.bold(x + 3, y, 1, PALE, &format!("{:.0}", b.life.max(0.0).ceil()));
    let blue = (56.0 + b.max_spirit * 0.5).min(150.0) as i32;
    c.bar(x, y + 11, blue, 4, b.spirit / b.max_spirit, BLUE);
    let tired = b.breath <= 0.0 || b.winded;
    c.bar(x, y + 19, (56.0 + b.max_breath * 0.35).min(130.0) as i32, 3, (b.breath / b.max_breath).max(0.0), if tired && (now * 8.0).sin() > 0.0 { RED } else { PALE });
    // The lamp: how much oil there is.
    let oil = game.save.oil;
    let on = game.save.lamp && oil > 0.0;
    c.rect(x, y + 26, 5, 6, if on { AMBER } else { LINE });
    c.rect(x + 1, y + 25, 3, 1, DIM);
    c.bar(x + 9, y + 28, 40, 2, oil, if oil < 0.2 { RED } else if on { AMBER } else { DIM });
    // Level, and how near the next is, along the whole foot of the view.
    lesson_line(c, &mut s.lesson, game, dt);
    if game.save.points > 0 {
        c.bold(x, y - 13, 1, if (now * 3.0).sin() > 0.0 { AMBER } else { PALE }, &format!("{} TO LEARN  {}", game.save.points, label(Do::Pack)));
    }

    // What is in hand, ready to be said, ready to be used.
    let does = game.save.arm().map_or(Element::None, crate::data::gear::Thing::element);
    let slot = |c: &mut Canvas, x: i32, y: i32, icon: Option<Icon>, name: &str, small: &str, off: bool| {
        c.plate(x, y, 30, 30, SHADE, LINE);
        if let Some(icon) = icon {
            icons::draw_as(c, x + 3, y + 3, 2, icon, if matches!(icon, Icon::Arm(_)) { does } else { Element::None });
            if off {
                c.rect(x + 1, y + 1, 28, 28, fade(BLACK, 0.6));
            }
        }
        c.bold(x + 15 - width(name) / 2, y - 9, 1, DIM, name);
        c.bold(x + 28 - width(small), y + 21, 1, PALE, small);
    };
    let (rx, ry) = (w - 42, h - 42 - LESSON_ROOM);
    slot(c, rx, ry, Some(Icon::Arm(game.weapon())), &label(Do::Light), "", false);
    let spell = game.save.ready_spell();
    let cost = spell.map(|s| game.spell_cost(s));
    slot(c, rx - 36, ry, spell.map(Icon::Spell), &label(Do::Cast), &cost.map_or(String::new(), |c| format!("{c:.0}")), cost.is_some_and(|c| c > b.spirit));
    let u = Use::ALL[usize::from(game.save.ready_use) % Use::ALL.len()];
    slot(c, rx - 72, ry, Some(Icon::Use(u)), &label(Do::Item), &game.save.count(u).to_string(), game.save.count(u) == 0);
    let other = game.save.hands[usize::from(game.save.hand ^ 1) % 2].and_then(|id| game.save.thing(id));
    if let Some(crate::data::gear::What::Arm(o)) = other.map(|t| t.what) {
        // It is lit while it would come round with a blow of its own, and dark until it can again.
        let y = ry - 28;
        c.plate(rx + 12, y, 18, 16, SHADE, if b.flow > 0.0 { AMBER } else { LINE });
        icons::draw(c, rx + 15, y + 2, 1, Icon::Arm(o));
        if b.flow > 0.0 {
            c.rect(rx + 10, y + 1, 1, (14.0 * b.flow / crate::sim::hero::FLOW) as i32, AMBER);
        } else if b.flow_wait > 0.0 {
            c.rect(rx + 13, y + 1, 16, (14.0 * b.flow_wait / crate::sim::hero::FLOW_WAIT) as i32, fade(BLACK, 0.6));
        }
    }
    if let Some(o) = game.save.other() {
        c.plate(rx - 8, ry - 28, 18, 16, SHADE, LINE);
        icons::draw(c, rx - 5, ry - 26, 1, crate::sim::menu::icon_of(o));
    }

    // A guardian's name stands there while it lives.
    if o.on(Set::Bar) && game.lord.is_none() {
        compass(s, game, now);
    }
    if o.on(Set::Compass) {
        small_map(s, game, &super::options::name_buttons("{map}", o, d), now);
    }
    let c = &mut s.c;
    let gold = format!("{} GOLD", game.save.gold);
    let under = if o.on(Set::Compass) { 12 + SMALL_MAP * 2 + 8 } else { 12 };
    c.bold(w - 12 - width(&gold), under, 1, AMBER, &gold);
    if game.keys > 0 {
        let keys = format!("{} KEY{}", game.keys, if game.keys > 1 { "S" } else { "" });
        c.bold(w - 12 - width(&keys), under + 11, 1, PALE, &keys);
    }
    // The streak: larger for a moment each time it goes up, and what is left of it under it.
    let glory = game.glory;
    if glory.streak != s.streak.0 {
        s.streak = (glory.streak, 0.0);
    }
    s.streak.1 += dt;
    if glory.step() > 0 {
        const POPS: f32 = 0.16;
        let hot = [PALE, AMBER, [232, 140, 60, 255], [226, 92, 52, 255], [150, 190, 255, 255]][glory.step() - 1];
        let new = s.streak.1 < POPS;
        let (size, y) = (if new { 4 } else { 3 }, h / 3);
        let many = glory.streak.to_string();
        let ink = if new { mix(hot, PALE, 0.7) } else if glory.along() < 0.3 && (now * 10.0).sin() > 0.0 { mix(hot, BLACK, 0.4) } else { hot };
        c.bold(w - 12 - width(&many) * size, y - 4 * size, size, ink, &many);
        c.bold(w - 12 - width(glory.name()), y + 16, 1, ink, glory.name());
        let long = 46;
        c.bar(w - 12 - long, y + 27, long, 2, glory.along(), hot);
    }
    // What the story wants.
    // Not over the name of what is trying to kill one.
    if let Some(ask) = game.follows().filter(|_| game.lord.is_none()) {
        let y = c.h;
        let mut at = 12;
        for line in wrap(&ask, 190) {
            c.bold(12, at, 1, PALE, &line);
            at += LEAD;
        }
        let _ = y;
        // (The line at the top says it better, if it is there.)
        if let Some(to) = game.beacon().filter(|_| !o.on(Set::Bar)) {
            let far = to.distance(b.at);
            let turn = game.bearing(to);
            let way = if turn.abs() < 0.35 { "AHEAD" } else if turn.abs() > 2.6 { "BEHIND" } else if turn > 0.0 { "TO THE LEFT" } else { "TO THE RIGHT" };
            c.bold(12, at, 1, AMBER, &format!("{far:.0} M, {way}"));
        }
    }
    // What can be done here.
    if let Some((_, words)) = game.prompt().filter(|(_, w)| !w.is_empty()) {
        let key = label(Do::Act);
        let long = width(&key) + width(&words) + 14;
        let (x, y) = (w / 2 - long / 2, h * 4 / 5);
        c.plate(x - 5, y - 4, width(&key) + 8, 15, SHADE, AMBER);
        c.text(x - 1, y, 1, AMBER, &key);
        c.bold(x + width(&key) + 10, y, 1, PALE, &words);
    }
    else if let Some(name) = game.hurt_near().map(|id| game.name_of(id).to_string()) {
        let key = label(Do::Act);
        let words = format!("GIVE {name} A TONIC");
        let long = width(&key) + width(&words) + 14;
        let (x, y) = (w / 2 - long / 2, h * 4 / 5);
        c.plate(x - 5, y - 4, width(&key) + 8, 15, SHADE, AMBER);
        c.text(x - 1, y, 1, AMBER, &key);
        c.bold(x + width(&key) + 10, y, 1, FRIEND, &words);
    }
    // Who else is here, and how they are.
    let mut at = y - 27;
    for o in game.others.iter().rev() {
        let ink = SEATS[usize::from(o.id) % 4];
        c.rect(x, at + 1, 3, 9, ink);
        c.bold(x + 7, at, 1, if o.down.is_some() { RED } else { FRIEND }, &o.save.name);
        let long = 60;
        if o.down.is_some() {
            c.bold(x + 7 + width(&o.save.name) + 6, at, 1, RED, "DOWN");
        }
        else {
            let far = o.body.at.distance(b.at);
            let hurt = o.body.life < o.body.max_life * 0.3 && (now * 6.0).sin() > 0.0;
            let words = if game.hushed.contains(&o.id) || game.hushed.contains(&0) { "LOST?".to_string() } else if hurt { "HURT".to_string() } else if far > 14.0 { format!("L{}  {far:.0} M", o.save.level) } else { format!("L{}", o.save.level) };
            c.bold(x + 7 + width(&o.save.name) + 6, at, 1, if hurt { RED } else { DIM }, &words);
        }
        c.bar(x + 7, at + 9, long, 2, o.body.life / o.body.max_life.max(1.0), if o.body.life < o.body.max_life * 0.3 { RED } else { ink });
        at -= 17;
    }
    if let Some(d) = game.down {
        c.centred(w / 2, h * 3 / 5, 2, RED, "DOWN");
        c.centred(w / 2, h * 3 / 5 + 22, 1, PALE, if d.lift > 0.02 { "SOMEBODY HAS YOU" } else { "SOMEBODY HAS TO COME AND GET YOU" });
        c.bar(w / 2 - 40, h * 3 / 5 + 36, 80, 3, d.lift / LIFT, GREEN);
    } else if let Some((id, d)) = game.fallen_near() {
        let name = game.others.iter().find(|o| o.id == id).map_or("", |o| &o.save.name);
        let words = format!("HOLD {} TO GET {name} UP", label(Do::Act));
        c.centred(w / 2, h * 3 / 5, 1, AMBER, &words);
        c.bar(w / 2 - 40, h * 3 / 5 + 13, 80, 3, d.lift / LIFT, GREEN);
    }
    // The art: how much of it there is, round what it is asked for with.
    let art = game.art();
    let ink = icons::of_element(art.element);
    let (ax, ay) = (rx - 108, ry + 9);
    let full = b.art >= 1.0;
    c.plate(ax - 14, ay, 44, 12, SHADE, if full { mix(ink, PALE, 0.3 + 0.3 * (now * 5.0).sin()) } else { LINE });
    c.rect(ax - 12, ay + 2, (40.0 * b.art.clamp(0.0, 1.0)) as i32, 8, if full { ink } else { mix(ink, BLACK, 0.5) });
    if full {
        let name = if d.is_pad() && o.binds.get(Do::Art, oz_input::hands::map::Slot::Pad).is_none() { format!("{} + {}", label(Do::Block), label(Do::Heavy)) } else { label(Do::Art) };
        c.bold(ax + 8 - width(&name) / 2, ay - 9, 1, AMBER, &name);
        c.bold(ax + 8 - width("ART") / 2, ay + 2, 1, BLACK, "ART");
    } else {
        c.bold(ax + 8 - width("ART") / 2, ay + 2, 1, DIM, "ART");
    }
    if let Some((words, age)) = &s.cry {
        let k = (age * 9.0).min(1.0) * ((CRY - age) * 3.0).clamp(0.0, 1.0);
        c.centred(w / 2, h / 2 - 64 - ((1.0 - (age * 9.0).min(1.0)) * 14.0) as i32, 3, fade(mix(ink, PALE, 0.45), k), words);
    }
    if b.answer > 0.0 {
        c.centred(w / 2, h / 2 + 26, 1, fade(AMBER, b.answer * 2.0), "NOW");
    }
    // Whoever's hall this is.
    let lord = game.lord.and_then(|id| game.foes.iter().find(|f| f.id == id));
    if let Some(f) = lord.filter(|f| f.alive() && !matches!(f.state, State::Show { act: Act::Entrance, .. })) {
        s.lord = if s.lord <= 0.0 || s.lord < f.life { f.life } else { s.lord + (f.life - s.lord) * (1.0 - (-2.5 * dt).exp()) };
        let long = (w * 5 / 9).min(380);
        let (x, y) = (w / 2 - long / 2, 26);
        c.centred(w / 2, y - 13, 1, PALE, f.kind.facts().name);
        c.bar(x, y, long, 6, s.lord / f.max, [120, 40, 40, 255]);
        let full = (long as f32 * f.life / f.max) as i32;
        c.rect(x, y, full, 6, RED);
        c.rect(x, y, full, 1, [204, 74, 62, 255]);
        c.bar(x + long / 4, y + 9, long / 2, 2, f.stance / f.sturdy().max(0.1), AMBER);
        if f.kind.can(Able::Silent) {
            c.centred(w / 2, y + 14, 1, DIM, "IT MAKES NO SIGN");
        }
    } else {
        s.lord = 0.0;
    }
}

/// A guardian's name, large, between two bars of dark, for as long as it takes to say.
fn card(s: &mut Sheet, game: &Game, enough: Option<String>) {
    if let Some((_, t)) = game.lord_ends().filter(|_| enough.is_some()) {
        // Between the same two bars, when it ends.
        let k = (t / 0.4).min((lords::BURST + lords::SEEN_OUT - t) / 0.4).clamp(0.0, 1.0);
        let (w, h) = (s.c.w, s.c.h);
        let bar = (h as f32 * 0.11 * k) as i32;
        s.c.rect(0, 0, w, bar, [0, 0, 0, 255]);
        s.c.rect(0, h - bar, w, bar, [0, 0, 0, 255]);
        return;
    }
    let Some((f, Act::Entrance, t, long)) = game.lord_shows() else { return };
    let Some(e) = lords::entrance(f.kind) else { return };
    let part = |from: f32, over: f32| ((t - from) / over).clamp(0.0, 1.0);
    let ease = |k: f32| k * k * (3.0 - 2.0 * k);
    let away = 1.0 - ease(((t - long + 0.35) / 0.35).clamp(0.0, 1.0));
    let (w, h) = (s.c.w, s.c.h);
    let bar = (h as f32 * 0.11 * ease(part(0.0, 0.5)) * away) as i32;
    s.c.rect(0, 0, w, bar, [0, 0, 0, 255]);
    s.c.rect(0, h - bar, w, bar, [0, 0, 0, 255]);
    let name = f.kind.facts().name;
    let size = (1..=4).rev().find(|n| width(name) * n < w - 60).unwrap_or(1);
    let (a, y) = (ease(part(long * 0.58, 0.6)) * away, h * 5 / 7);
    s.c.centred(w / 2 + 1, y + 1, size, fade([0, 0, 0, 255], a * 0.8), name);
    s.c.centred(w / 2, y, size, fade(PALE, a), name);
    let half = ((width(name) * size / 2 + 26) as f32 * ease(part(long * 0.58, 0.9))) as i32;
    let under = y + 8 * size + 5;
    s.c.rect(w / 2 - half, under, half * 2, 1, fade(RED, a));
    s.c.centred(w / 2, under + 6, 1, fade(AMBER, ease(part(long * 0.68, 0.5)) * away), e.title);
    if long > lords::MET {
        let a = ease(part(long * 0.06, 0.5)) * (1.0 - ease(part(long * 0.52, 0.4)));
        for (i, line) in wrap(e.says, 330).iter().enumerate() {
            s.c.centred(w / 2, h / 5 + i as i32 * LEAD, 1, fade(mix(DIM, PALE, 0.6), a), line);
        }
    }
    if let Some(enough) = enough.filter(|_| t > lords::HEARD_OUT) {
        s.c.text(w - 14 - width(&enough), h - bar / 2 - 4, 1, fade(DIM, ease(part(lords::HEARD_OUT, 0.5))), &enough);
    }
}

/// Lines at the side, and large words in the middle.
fn said(s: &mut Sheet, others: i32, page: bool) {
    let h = s.c.h;
    let mut y = h - 66 - others * 17;
    for (text, age) in s.notes.iter().rev() {
        let ink = fade(PALE, ((4.6 - age) * 1.5).min(age * 8.0));
        for line in wrap(text, 230).iter().rev() {
            y -= LEAD;
            s.c.bold(12, y, 1, ink, line);
        }
    }
    if let Some((big, small, age)) = s.banner.as_ref().filter(|_| !page) {
        let a = (age * 2.5).min(1.0) * ((4.2 - age) * 1.6).min(1.0);
        let (x, y) = (s.c.w / 2, s.c.h / 5);
        if !big.is_empty() {
            let size = if width(big) * 2 < s.c.w - 240 { 2 } else { 1 };
            s.c.centred(x, y - 12, size, fade(PALE, a), big);
            let half = (width(big) * size / 2 + 12) as f32 * (age * 1.6).min(1.0);
            s.c.rect(x - half as i32, y + 14, half as i32 * 2, 1, fade(AMBER, a));
        }
        for (i, line) in wrap(small, 330).iter().enumerate() {
            s.c.bold(x - width(line) / 2, y + 20 + i as i32 * LEAD, 1, fade(if big.is_empty() { AMBER } else { mix(DIM, PALE, 0.4) }, a), line);
        }
    }
}

fn tile_ink(floor: &Floor, c: IVec2) -> Option<Ink> {
    Some(match floor.tile(c) {
        Tile::Rock | Tile::Hidden => return None,
        Tile::Floor => [74, 70, 80, 255],
        Tile::Path => [96, 88, 86, 255],
        Tile::Open => [120, 92, 66, 255],
        Tile::Water => [48, 78, 92, 255],
        Tile::Deep => [22, 30, 42, 255],
        Tile::Pillar | Tile::Fence => [44, 42, 50, 255],
        Tile::Tree => [46, 62, 48, 255],
        Tile::House => [58, 50, 50, 255],
        Tile::Door => [170, 118, 70, 255],
        Tile::Locked => AMBER,
        Tile::Gate => [150, 154, 166, 255],
    })
}

/// Everything worth a mark on a map that has been seen, at its place: the small map and the large
/// one show the same.
fn on_the_map(game: &Game, mut put: impl FnMut(Vec2, Ink, char)) {
    let seen = |at: Vec2| game.floor.index(Floor::cell(at)).is_some_and(|i| game.seen.get(i).copied().unwrap_or(false));
    for p in game.floor.props.iter().filter(|p| seen(p.at)) {
        if let Some((ink, c)) = prop_ink(p.prop, p.used) {
            put(p.at, ink, c);
        }
    }
    for d in game.drops.iter().filter(|d| d.whose == game.me) {
        put(d.at, AMBER, '*');
    }
}

/// Props worth a mark on a map.
fn prop_ink(p: Prop, used: bool) -> Option<(Ink, char)> {
    Some(match p {
        Prop::Chest { .. } if !used => (AMBER, 'C'),
        Prop::Lever if !used => (GREEN, 'L'),
        Prop::Casket(_) if !used => (VIOLET, 'C'),
        Prop::Chime(_) => (AMBER, 'b'),
        Prop::Taper => (if used { AMBER } else { DIM }, 'i'),
        Prop::Bell(_) | Prop::Heartbell => (AMBER, 'B'),
        Prop::Spring if !used => (BLUE, 'S'),
        Prop::Tablet(..) => (DIM, 'T'),
        Prop::Down | Prop::Well | Prop::Hatch => (PALE, '>'),
        Prop::Aside(_) => (VIOLET, '>'),
        Prop::Up => (PALE, '<'),
        Prop::Event(_) if !used => (VIOLET, '?'),
        Prop::Mouth(_) if !used => (VIOLET, 'M'),
        Prop::Leaf(_) if !used => (GREEN, '-'),
        Prop::Watcher => (if used { AMBER } else { DIM }, 'o'),
        Prop::Hand => (PALE, 'v'),
        Prop::Key if !used => (AMBER, 'K'),
        Prop::Quest(_) if !used => (GREEN, '!'),
        Prop::Person(_) => (GREEN, '@'),
        Prop::Portal => (BLUE, 'O'),
        Prop::Left(_) if !used => (AMBER, '*'),
        _ => return None,
    })
}

/// The line of a wall on a map.
const WALL: Ink = [150, 138, 128, 255];
/// Sheet pixels from the middle of the small map to its edge.
const SMALL_MAP: i32 = 46;

/// A small flag on a pole, its foot at the place.
fn pennon(c: &mut Canvas, x: i32, y: i32, ink: Ink) {
    c.rect(x - 1, y - 9, 3, 11, fade(BLACK, 0.8));
    c.rect(x, y - 8, 1, 9, PALE);
    for k in 0..5 {
        c.rect(x + 1, y - 8 + k, 5 - (k - 2).abs() * 2 + 1, 1, ink);
    }
}

/// How much of the way round the line at the top shows, to either side; and how much of it the
/// edges fade over.
const COMPASS_SEES: f32 = 1.45;
const COMPASS_FADES: f32 = 0.3;
/// Sheet pixels from its top to its foot.
const COMPASS_HIGH: i32 = 13;

/// The line at the top: which way one looks, and where what one is after lies.
fn compass(s: &mut Sheet, game: &Game, now: f32) {
    let pings: Vec<(Vec2, Ink)> = s.pings.iter().map(|p| (p.at, SEATS[usize::from(p.who) % 4])).collect();
    let c = &mut s.c;
    // Between what the story wants and the small map.
    let half = (c.w / 2 - 212).clamp(56, 130);
    let (cx, y) = (c.w / 2, 8);
    for i in -half..=half {
        let k = (1.0 - (i as f32 / half as f32).abs()) / COMPASS_FADES;
        c.rect(cx + i, y, 1, COMPASS_HIGH, fade(BLACK, 0.55 * k.min(1.0)));
        c.rect(cx + i, y + COMPASS_HIGH, 1, 1, fade(LINE, k.min(1.0)));
    }
    // Where a turn to the left of straight on is on it, and how plain.
    let at = |turn: f32| (turn.abs() < COMPASS_SEES).then(|| (cx - (turn / COMPASS_SEES * half as f32).round() as i32, ((COMPASS_SEES - turn.abs()) / COMPASS_FADES).min(1.0)));
    const POINTS: i32 = 16;
    for i in 0..POINTS {
        let way = Vec2::from_angle(i as f32 * std::f32::consts::TAU / POINTS as f32 - std::f32::consts::FRAC_PI_2);
        let Some((x, k)) = at(game.bearing(game.body.at + way)) else { continue };
        match i % 4 {
            0 => { c.bold(x - 2, y + 3, 1, fade(if i == 0 { AMBER } else { PALE }, k), ["N", "E", "S", "W"][i as usize / 4]); }
            2 => c.rect(x, y + 5, 1, 5, fade(DIM, k)),
            _ => c.rect(x, y + 7, 1, 3, fade(DIM, k * 0.7)),
        }
    }
    // What is off the end of it waits there: one knows which way to turn.
    let held = |turn: f32| { let t = turn.clamp(-COMPASS_SEES * 0.96, COMPASS_SEES * 0.96); cx - (t / COMPASS_SEES * half as f32).round() as i32 };
    let known = |at: Vec2| game.floor.index(Floor::cell(at)).is_some_and(|i| game.seen.get(i).copied().unwrap_or(false));
    for p in game.floor.props.iter().filter(|p| !p.used && matches!(p.prop, Prop::Down | Prop::Key | Prop::Portal | Prop::Quest(_)) && known(p.at)) {
        if let (Some((x, k)), Some((ink, letter))) = (at(game.bearing(p.at)), prop_ink(p.prop, p.used)) {
            c.bold(x - 2, y + 3, 1, fade(ink, k), &letter.to_string());
        }
    }
    for f in game.foes.iter().filter(|f| f.awake() && f.shows() && !f.tame && f.at.distance(game.body.at) < 18.0) {
        if let Some((x, k)) = at(game.bearing(f.at)) {
            c.rect(x - 1, y + COMPASS_HIGH - 3, 3, 3, fade(RED, k));
        }
    }
    for o in &game.others {
        let ink = if o.down.is_some() && (now * 5.0).sin() > 0.0 { RED } else { SEATS[usize::from(o.id) % 4] };
        c.rect(held(game.bearing(o.body.at)) - 2, y + 2, 4, 5, ink);
    }
    for (to, ink) in pings {
        c.ring(held(game.bearing(to)) as f32, y as f32 + 6.0, 4.0 + (now * 6.0).sin(), 1.2, ink);
    }
    let far = |c: &mut Canvas, to: Vec2, ink: Ink, line: i32| {
        let words = format!("{:.0} M", to.distance(game.body.at));
        let x = held(game.bearing(to));
        c.bold(x - width(&words) / 2, y + COMPASS_HIGH + 4 + line, 1, ink, &words);
        x
    };
    let mut taken = None;
    if let Some(to) = game.beacon() {
        let x = far(c, to, AMBER, 0);
        taken = Some(x);
        for k in 0_i32..5 {
            c.rect(x - (2 - (k - 2).abs()), y + 4 + k, (2 - (k - 2).abs()) * 2 + 1, 1, AMBER);
        }
    }
    for flag in &game.flags {
        let ink = SEATS[usize::from(flag.by) % 4];
        let x = if flag.by == game.me {
            let near = taken.is_some_and(|t: i32| (t - held(game.bearing(flag.at))).abs() < 30);
            far(c, flag.at, ink, if near { 11 } else { 0 })
        } else {
            held(game.bearing(flag.at))
        };
        pennon(c, x, y + COMPASS_HIGH - 2, ink);
    }
    c.rect(cx, y - 2, 1, 3, PALE);
}

fn small_map(s: &mut Sheet, game: &Game, large: &str, now: f32) {
    let c = &mut s.c;
    let (r, cell) = (SMALL_MAP, 4);
    let (cx, cy) = (c.w - 12 - r, 12 + r);
    c.disc(cx, cy, r + 1, SHADE);
    let here = game.body.at / crate::sim::map::CELL;
    let inside = |x: i32, y: i32| (x - cx).pow(2) + (y - cy).pow(2) < r * r;
    for y in -13..=13 {
        for x in -13..=13 {
            let at = here.floor().as_ivec2() + IVec2::new(x, y);
            let Some(i) = game.floor.index(at) else { continue };
            if !game.seen.get(i).copied().unwrap_or(false) {
                continue;
            }
            let ink = tile_ink(&game.floor, at);
            let p = (at.as_vec2() - here) * cell as f32;
            // The line of a wall is on the side of it that somebody has seen.
            let open = |x: i32, y: i32| ink.is_none() && game.floor.index(at + IVec2::new(x, y)).is_some_and(|i| game.seen[i]) && tile_ink(&game.floor, at + IVec2::new(x, y)).is_some();
            let (east, west, south, north) = (open(1, 0), open(-1, 0), open(0, 1), open(0, -1));
            for j in 0..cell {
                for i in 0..cell {
                    let (px, py) = (cx + p.x.floor() as i32 + i, cy + p.y.floor() as i32 + j);
                    let wall = east && i == cell - 1 || west && i == 0 || south && j == cell - 1 || north && j == 0;
                    if inside(px, py) && let Some(ink) = ink.or(wall.then_some(WALL)) {
                        c.dot(px, py, ink);
                    }
                }
            }
        }
    }
    let dot = |c: &mut Canvas, at: Vec2, ink: Ink, size: i32, edge: bool| {
        let mut p = (at / crate::sim::map::CELL - here) * cell as f32;
        if edge {
            p = p.clamp_length_max(r as f32 - 2.0);
        }
        let (x, y) = (cx + p.x.round() as i32, cy + p.y.round() as i32);
        if inside(x, y) {
            c.rect(x - size / 2, y - size / 2, size, size, ink);
        }
    };
    let place = |at: Vec2| { let p = (at / crate::sim::map::CELL - here) * cell as f32; (cx + p.x.round() as i32, cy + p.y.round() as i32) };
    on_the_map(game, |at, ink, letter| {
        let (x, y) = place(at);
        if (x - cx).pow(2) + (y - cy).pow(2) < (r - 4).pow(2) {
            c.bold(x - 2, y - 3, 1, ink, &letter.to_string());
        }
    });
    for f in &game.foes {
        if f.awake() && f.shows() && f.at.distance(game.body.at) < 20.0 {
            dot(c, f.at, RED, 2, false);
        }
    }
    if let Some(to) = game.beacon() && (now * 3.0).sin() > -0.4 {
        dot(c, to, AMBER, 3, true);
    }
    for flag in &game.flags {
        let p = ((flag.at / crate::sim::map::CELL - here) * cell as f32).clamp_length_max(r as f32 - 5.0);
        pennon(c, cx + p.x.round() as i32, cy + p.y.round() as i32, SEATS[usize::from(flag.by) % 4]);
    }
    for o in &game.others {
        dot(c, o.body.at, if o.down.is_some() && (now * 5.0).sin() > 0.0 { RED } else { SEATS[usize::from(o.id) % 4] }, 3, true);
    }
    for p in s.pings.iter().filter(|p| (p.age * 6.0).sin() > -0.3) {
        dot(c, p.at, SEATS[usize::from(p.who) % 4], 3, true);
    }
    // Which way one looks.
    let way = game.body.ahead();
    for i in 0..5 {
        c.rect(cx + (way.x * i as f32) as i32, cy + (way.y * i as f32) as i32, 1, 1, PALE);
    }
    c.rect(cx - 1, cy - 1, 3, 3, PALE);
    c.ring(cx as f32, cy as f32, r as f32 + 0.5, 1.2, LINE);
    c.bold(cx - 2, cy - r - 4, 1, DIM, "N");
    // And how to see all of it.
    c.bold(cx - width(large) / 2, cy + r - 4, 1, DIM, large);
}

// ---- pages -------------------------------------------------------------------------------

/// Sheet pixels across, at the least: larger letters than that leave no room for words.
const NARROWEST: i32 = 380;
/// A sheet narrower than this has one column, with this much of it kept for what is said of a row.
const SIDE_BY_SIDE: i32 = 500;
const UNDER: i32 = 64;
/// The line that says what the buttons do, under every page.
pub(super) const FOOT: i32 = 26;
/// What is chosen lies on this, and is written in that.
pub(super) const LIT: Ink = [52, 42, 40, 255];
pub(super) const SEEN: Ink = [255, 246, 226, 255];
/// Seconds the middle of the view shows that a blow found something.
const FOUND: f32 = 0.16;

fn page(s: &mut Sheet, v: &View, d: &Devices, game: Option<&Game>, now: f32, title: bool) {
    let (w, h) = (s.c.w, s.c.h);
    if title {
        return title_page(s, v, d, now);
    }
    match v.shape {
        Shape::Speech => speech(s, v),
        Shape::Tree => {
            s.c.rect(0, 0, w, h, fade(BLACK, 0.90));
            s.covers = true;
            head(s, v);
            inside(s, v, |s, v| super::book::tree(s, v, now));
        }
        Shape::Map => {
            s.c.rect(0, 0, w, h, fade(BLACK, 0.88));
            s.covers = true;
            head(s, v);
            if let Some(game) = game {
                inside(s, v, |s, v| big_map(s, game, v, now));
            }
        }
        Shape::Grid(n) => {
            s.c.rect(0, 0, w, h, fade(BLACK, 0.92));
            s.covers = true;
            head(s, v);
            inside(s, v, |s, v| grid(s, v, n));
        }
        Shape::Doll => {
            s.c.rect(0, 0, w, h, fade(BLACK, 0.92));
            s.covers = true;
            head(s, v);
            inside(s, v, super::book::doll);
        }
        Shape::Offer => {
            s.c.rect(0, 0, w, h, fade(BLACK, 0.70));
            super::book::offer(s, v);
        }
        Shape::Mirror => {
            s.c.rect(0, 0, w, h, fade(BLACK, 0.93));
            s.covers = true;
            head(s, v);
            mirror(s, v);
        }
        Shape::List => {
            s.c.rect(0, 0, w, h, fade(BLACK, if game.is_none() { 0.62 } else { 0.90 }));
            s.covers = game.is_some();
            head(s, v);
            inside(s, v, list);
        }
    }
    // What the buttons do, under it all.
    let hint = d.family_hint(&v.hint);
    s.c.centred(w / 2, h - 14, 1, DIM, &hint);
}

/// What a line about buttons says with this in hand.
pub(super) trait Hint {
    fn family_hint(&self, text: &str) -> String;
}
impl Hint for Devices {
    fn family_hint(&self, text: &str) -> String {
        if self.is_pad() {
            return self.family.hint(text);
        }
        text.replace("(LB)(RB)", "Q E").replace("(A)", "ENTER").replace("(B)", "ESC").replace("(X)", "X").replace("(Y)", "Z")
    }
}

/// The name of the page, or the row of tabs.
fn head(s: &mut Sheet, v: &View) {
    let w = s.c.w;
    if v.tabs.is_empty() {
        let size = if width(&v.title) * 2 < w - 40 { 2 } else { 1 };
        s.c.text(26, 20, size, AMBER, &v.title);
        s.c.right(w - 26, 26, 1, DIM, &v.text);
        s.c.rect(26, 38, w - 52, 1, LINE);
        return;
    }
    if !v.column.is_empty() {
        return parts(s, v);
    }
    // As far apart as there is room for; if there is not enough even so, the one that is open
    // is kept in view, and the ends say that there are more.
    let words: i32 = v.tabs.iter().map(|t| width(t)).sum();
    let gap = ((w - 44 - words) / (v.tabs.len() as i32 - 1).max(1)).clamp(8, 15);
    let all = words + gap * (v.tabs.len() as i32 - 1);
    let (left, room) = (22, w - 44);
    let mut x = w / 2 - all / 2;
    if all > room {
        let before: i32 = v.tabs.iter().take(v.tab).map(|t| width(t) + gap).sum();
        let middle = before + v.tabs.get(v.tab).map_or(0, |t| width(t)) / 2;
        x = left - (middle - room / 2).clamp(0, all - room);
        if x < left {
            s.c.text(8, 14, 1, AMBER, "<");
        }
        if x + all > left + room {
            s.c.text(w - 14, 14, 1, AMBER, ">");
        }
    }
    for (i, t) in v.tabs.iter().enumerate() {
        let on = i == v.tab;
        if x < left - 2 || x + width(t) > left + room + 2 {
            x += width(t) + gap;
            continue;
        }
        s.c.text(x, 14, 1, if on { AMBER } else { DIM }, t);
        if on {
            s.c.rect(x - 2, 24, width(t) + 4, 1, AMBER);
        }
        s.tabs.push(([x - 6, 8, width(t) + 12, 20], i));
        x += width(t) + gap;
    }
    s.c.rect(26, 28, w - 52, 1, LINE);
    s.c.right(w - 26, 34, 1, DIM, &v.text);
}

/// The parts of the book side by side.
fn parts(s: &mut Sheet, v: &View) {
    let w = s.c.w;
    let each = (w - 52) / v.tabs.len() as i32;
    for (i, name) in v.tabs.iter().enumerate() {
        let (x, on) = (26 + i as i32 * each, i == v.tab);
        if on {
            s.c.rect(x, 8, each - 4, 18, LIT);
            s.c.rect(x, 25, each - 4, 1, AMBER);
        }
        s.c.text(x + (each - 4 - width(name)) / 2, 13, 1, if on { AMBER } else { DIM }, name);
        s.tabs.push(([x, 6, each - 4, 20], i));
    }
    s.c.rect(26, 26, w - 52, 1, LINE);
    s.c.right(w - 26, 32, 1, DIM, &v.text);
}

/// The page itself: all of the sheet, or what the list at its side leaves of it.
fn inside(s: &mut Sheet, v: &View, draw: impl FnOnce(&mut Sheet, &View)) {
    if v.column.is_empty() {
        return draw(s, v);
    }
    column(s, v);
    beside_column(s, v, draw);
}

/// How much of a page the list at its side takes.
const COLUMN: i32 = 104;
/// From one line of it to the next.
const LINE_OF_COLUMN: i32 = 20;

/// The list at the side: what there is in this part, and which of it is open.
fn column(s: &mut Sheet, v: &View) {
    let left = 26;
    let each = LINE_OF_COLUMN.min((s.c.h - 48 - FOOT) / v.column.len().max(1) as i32);
    for (i, (name, beside)) in v.column.iter().enumerate() {
        let (y, on) = (48 + i as i32 * each, i == v.section);
        if on {
            s.c.rect(left, y - 5, COLUMN - 10, each - 2, if v.aside { LIT } else { DEEP });
            s.c.rect(left, y - 5, 2, each - 2, if v.aside { AMBER } else { DIM });
        }
        s.c.text(left + 8, y, 1, if on && v.aside { SEEN } else if on { AMBER } else { DIM }, name);
        s.c.right(left + COLUMN - 16, y, 1, if beside == "NEW" { GREEN } else { PALE }, beside);
        s.columns.push(([left, y - 5, COLUMN - 10, each], i));
    }
    s.c.rect(left + COLUMN - 6, 44, 1, s.c.h - 44 - FOOT, LINE);
}

/// Nothing of the page is chosen while one is in the list at its side.
const NONE: usize = usize::MAX;

/// Draws what is on the page beside that list, as if the rest of the sheet were all there is.
fn beside_column(s: &mut Sheet, v: &View, draw: impl FnOnce(&mut Sheet, &View)) {
    let aside = COLUMN;
    let mut inner = Canvas::default();
    inner.fit((s.c.w - aside).max(16), s.c.h);
    std::mem::swap(&mut s.c, &mut inner);
    let mut v = v.clone();
    if v.aside && v.shape != Shape::Tree {
        v.at = NONE;
    }
    draw(s, &v);
    std::mem::swap(&mut s.c, &mut inner);
    s.c.lay(&inner, (aside, 0));
    s.spots.iter_mut().for_each(|(r, _)| r[0] += aside);
    if let Some(f) = &mut s.figure {
        f.at[0] += aside;
    }
}

pub(super) fn details(c: &mut Canvas, x: i32, y: i32, wide: i32, v: &View) -> i32 {
    let mut y = y;
    let end = c.h - FOOT - LEAD;
    for (i, (text, t)) in v.detail.iter().enumerate() {
        if y > end {
            // There is more of it than there is room.
            c.text(x, y - 4, 1, DIM, "...");
            break;
        }
        if text.is_empty() {
            y += 5;
            continue;
        }
        if i == 0 && width(text) * 2 <= wide && *t != Tone::Dim && v.detail.len() > 1 {
            c.text(x, y, 2, tone(*t), text);
            y += 21;
            continue;
        }
        for line in wrap(text, wide) {
            if y <= end {
                c.text(x, y, 1, tone(*t), &line);
            }
            y += LEAD;
        }
        y += 2;
    }
    y
}

/// Four corners round what is chosen.
pub(super) fn corners(c: &mut Canvas, x: i32, y: i32, k: i32, ink: Ink) {
    for (a, b) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
        c.rect(x + a * k - if a > 0 { 3 } else { 0 }, y + b * k, 4, 1, ink);
        c.rect(x + a * k, y + b * k - if b > 0 { 3 } else { 0 }, 1, 4, ink);
    }
}

fn row_line(c: &mut Canvas, r: &Row, x: i32, y: i32, wide: i32, on: bool) {
    let ink = if r.off { fade(DIM, 0.7) } else if on { SEEN } else { tone(r.tone) };
    if on {
        c.rect(x - 8, y - 3, wide + 16, 14, LIT);
        c.rect(x - 8, y - 3, 2, 14, AMBER);
    }
    let mut x0 = x;
    if let Some(icon) = r.icon {
        icons::draw(c, x, y - 2, 1, icon);
        x0 += 17;
    }
    c.text(x0, y, 1, ink, &r.text);
    let ink = if r.off { fade(RED, 0.8) } else if r.aside != Tone::Plain { tone(r.aside) } else if on { AMBER } else { DIM };
    c.right(x + wide, y, 1, ink, &r.right);
    if r.better != 0 && r.aside == Tone::Plain {
        // An arrow, up or down, before what it costs.
        let (x, ink) = (x + wide - width(&r.right) - 12, if r.better > 0 { GREEN } else { RED });
        for k in 0..4 {
            let y = if r.better > 0 { y + 1 + k } else { y + 5 - k };
            c.rect(x - k, y, k * 2 + 1, 1, ink);
        }
    }
}

fn list(s: &mut Sheet, v: &View) {
    let w = if v.figure && s.c.w >= 440 { stand(s, false, (s.c.w / 4).clamp(108, 180)) } else { s.c.w };
    let h = s.c.h;
    let top = 52;
    let both = !v.detail.is_empty();
    // On a narrow sheet what is said of a row goes under the rows, not beside them.
    let under = both && w < SIDE_BY_SIDE;
    // As much of it as is to be said, if the rows can spare it.
    let foot = if under { UNDER.max((v.detail.len() as i32 * (LEAD + 2) + 12).min((h - top) / 2)) } else { 0 };
    let many = ((h - top - 34 - foot) / 15).max(1) as usize;
    let wide = if both && !under { (w - 52) * 48 / 100 } else { (w - 52).min(340) };
    let from = scroll(s.from, v.at, v.rows.len(), many);
    s.from = from;
    for (i, r) in v.rows.iter().enumerate().skip(from).take(many) {
        let y = top + (i - from) as i32 * 15;
        row_line(&mut s.c, r, 34, y, wide - 16, i == v.at);
        s.spots.push(([26, y - 3, wide, 15], i));
    }
    if v.rows.len() > many {
        let tall = many as i32 * 15;
        let part = tall * many as i32 / v.rows.len() as i32;
        s.c.rect(26 + wide + 3, top - 3, 1, tall, LINE);
        s.c.rect(26 + wide + 2, top - 3 + (tall - part) * from as i32 / (v.rows.len() - many).max(1) as i32, 3, part, DIM);
    }
    if under {
        let y = h - 30 - foot;
        s.c.rect(26, y - 6, w - 52, 1, LINE);
        details(&mut s.c, 34, y, w - 68, v);
    } else if both {
        let x = if v.rows.is_empty() { 34 } else { 26 + wide + 22 };
        details(&mut s.c, x, top, w - 26 - x, v);
    }
}

fn scroll(from: usize, at: usize, len: usize, many: usize) -> usize {
    let from = from.min(len.saturating_sub(many));
    if at >= len {
        return from;
    }
    if at < from { at } else if at >= from + many { at + 1 - many } else { from }
}

/// One's own figure on the right of a page. Says how much of the page is left.
fn stand(s: &mut Sheet, near: bool, wide: i32) -> i32 {
    let (w, h) = (s.c.w, s.c.h);
    let Some(mut who) = s.own else { return w };
    if near {
        // Nothing between them and the glass.
        (who.weapon, who.off, who.worn.worn[Slot::Cap as usize], who.worn.worn[Slot::Mask as usize]) = (None, None, None, None);
    }
    let (x, y, tall) = (w - 26 - wide, 48, h - 48 - 26);
    s.c.plate(x, y, wide, tall, DEEP, LINE);
    s.figure = Some(super::portrait::Figure { at: [x + 2, y + 2, wide - 4, tall - 4], who: super::portrait::Model::Delver(who), near, shown: false });
    x - 10 + 26
}

impl Sheet {
    /// One's own figure, on a plate there.
    pub(super) fn stand_at(&mut self, [x, y, w, h]: [i32; 4]) {
        let Some(who) = self.own else { return };
        self.c.plate(x, y, w, h, DEEP, LINE);
        self.figure = Some(super::portrait::Figure { at: [x + 2, y + 2, w - 4, h - 4], who: super::portrait::Model::Delver(who), near: false, shown: false });
    }
}

/// Knobs on the left, and whoever they are turned on, large, on the right.
fn mirror(s: &mut Sheet, v: &View) {
    let near = (1..=4).contains(&v.tab);
    let wide = (s.c.w / 2 - 20).min(s.c.h - 60);
    let end = stand(s, near, wide) - 26;
    let left = 30;
    let (top, each) = (52, ((s.c.h - 52 - 30) / v.rows.len().max(1) as i32).min(20));
    for (i, r) in v.rows.iter().enumerate() {
        let (y, on) = (top + i as i32 * each, i == v.at);
        if on {
            s.c.rect(left - 6, y - 3, end - left + 6, each - 1, LIT);
            s.c.rect(left - 6, y - 3, 2, each - 1, AMBER);
        }
        s.c.text(left, y, 1, if on { AMBER } else { tone(r.tone) }, &r.text);
        let right = end - 6;
        match r.dial {
            Some(Dial::Much(n)) => {
                let x = right - 74;
                for k in 0..11 {
                    let (on_it, mid) = (k == i32::from(n), k == 5);
                    s.c.rect(x + k * 7, y + if on_it { 0 } else { 3 }, 5, if on_it { 8 } else { 2 }, if on_it { AMBER } else if mid { PALE } else { LINE });
                }
            }
            Some(Dial::Ink(hex)) => {
                let ink = [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255];
                // As it looks in the light, which is brighter than it is.
                let ink = ink.map(|c| (u32::from(c) * 3 / 2).min(255) as u8);
                s.c.plate(right - 14, y - 1, 14, 9, ink, if on { AMBER } else { LINE });
                s.c.right(right - 20, y, 1, if on { PALE } else { DIM }, &r.right);
            }
            Some(Dial::Kind) => s.c.right(right, y, 1, if on { PALE } else { DIM }, &if on { format!("< {} >", r.right) } else { r.right.clone() }),
            None => {}
        }
        s.spots.push(([left - 6, y - 3, end - left + 6, each], i));
    }
}

fn grid(s: &mut Sheet, v: &View, columns: usize) {
    // What is on is seen on: the arms, the clothes and the charms leave room for whoever wears them.
    let w = if v.figure && s.c.w >= 520 { stand(s, false, (s.c.w / 5).clamp(108, 170)) } else { s.c.w };
    let h = s.c.h;
    let (cell, top, left) = (36, 48, 34);
    let many = ((h - top - 30) / cell).max(1) as usize;
    let rows = v.rows.len().div_ceil(columns);
    let from = scroll(s.from, v.at / columns, rows, many);
    s.from = from;
    for (i, r) in v.rows.iter().enumerate().skip(from * columns).take(many * columns) {
        let (x, y) = (left + (i % columns) as i32 * cell, top + (i / columns - from) as i32 * cell);
        super::book::cell(&mut s.c, r, (x, y), i == v.at);
        if r.on {
            s.c.rect(x + 25, y + 25, 5, 5, BLACK);
            s.c.rect(x + 26, y + 26, 3, 3, GREEN);
        }
        if r.fresh {
            s.c.bold(x + 26, y + 2, 1, AMBER, "!");
        }
        // Up or down: against what is in hand, or on.
        if r.better != 0 {
            let ink = if r.better > 0 { GREEN } else { fade(RED, 0.75) };
            for k in 0..4 {
                let row = if r.better > 0 { k } else { 3 - k };
                s.c.rect(x + 26 - row, y + 25 + k, row * 2 + 1, 1, ink);
            }
        }
        if r.kept {
            s.c.bold(x + 3, y + 23, 1, DIM, "K");
        }
        if !r.right.is_empty() {
            s.c.bold(x + 30 - width(&r.right), y + 23, 1, PALE, &r.right);
        }
        s.spots.push(([x, y, cell, cell], i));
    }
    if rows > many {
        s.c.text(left, h - 28, 1, DIM, &format!("ROW {} OF {rows}", (v.at / columns).min(rows - 1) + 1));
    }
    let x = left + columns as i32 * cell + 18;
    if let Some(icon) = v.rows.get(v.at).and_then(|r| r.icon) {
        s.c.plate(x, top, 56, 56, DEEP, LINE);
        let touch = v.rows.get(v.at).map_or(Element::None, |r| r.touch);
        if touch != Element::None {
            s.c.rect(x + 1, top + 1, 54, 54, fade(icons::of_element(touch), 0.20));
        }
        icons::draw_as(&mut s.c, x + 4, top + 4, 4, icon, touch);
        let mut first = View { detail: v.detail.iter().take(1).cloned().collect(), ..View::default() };
        // The name beside the picture, the rest under it.
        if let Some((name, t)) = first.detail.pop() {
            let mut y = top + 6;
            for line in wrap(&name, (w - 26 - x - 66) / 2) {
                s.c.text(x + 66, y, 2, tone(t), &line);
                y += 19;
            }
        }
        let rest = View { detail: std::iter::once((String::new(), Tone::Plain)).chain(v.detail.iter().skip(1).cloned()).collect(), ..View::default() };
        details(&mut s.c, x, top + 58, w - 26 - x, &rest);
    } else {
        details(&mut s.c, x, top, w - 26 - x, v);
    }
}

fn speech(s: &mut Sheet, v: &View) {
    let (w, h) = (s.c.w, s.c.h);
    let wide = (w - 60).min(470);
    let x = w / 2 - wide / 2;
    let lines = wrap(&v.text, wide - 28).len().max(2) as i32;
    let tall = 30 + lines * LEAD + v.rows.len() as i32 * 15 + if v.rows.is_empty() { 0 } else { 8 };
    let y = (h - 34 - tall).max(20);
    s.c.plate(x, y, wide, tall, [12, 11, 16, 236], LINE);
    if !v.title.is_empty() {
        let n = width(&v.title) + 14;
        s.c.plate(x + 12, y - 7, n, 15, BLACK, AMBER);
        s.c.text(x + 19, y - 3, 1, AMBER, &v.title);
    }
    let mut at = s.c.block(x + 14, y + 17, wide - 28, PALE, &v.text);
    at = at.max(y + 17 + lines * LEAD) + 8;
    for (i, r) in v.rows.iter().enumerate() {
        row_line(&mut s.c, r, x + 20, at, wide - 40, i == v.at);
        s.spots.push(([x + 8, at - 3, wide - 16, 15], i));
        at += 15;
    }
}

fn big_map(s: &mut Sheet, game: &Game, v: &View, now: f32) {
    let (w, h) = (s.c.w, s.c.h);
    let f = &game.floor;
    let (top, left, right) = (36, 26, w - 128);
    // Only what has been seen, as large as will go.
    let mut low = IVec2::splat(i32::MAX);
    let mut high = IVec2::splat(i32::MIN);
    for (i, _) in game.seen.iter().enumerate().filter(|(_, s)| **s) {
        let c = IVec2::new(i as i32 % f.w, i as i32 / f.w);
        (low, high) = (low.min(c), high.max(c));
    }
    if low.x > high.x {
        return;
    }
    let span = high - low + 1;
    let cell = ((right - left) / span.x).min((h - top - 30) / span.y).clamp(2, 10);
    let from = IVec2::new((left + right) / 2 - span.x * cell / 2, (top + h - 24) / 2 - span.y * cell / 2);
    let at = |c: IVec2| from + (c - low) * cell;
    for y in low.y..=high.y {
        for x in low.x..=high.x {
            let c = IVec2::new(x, y);
            let seen = |c: IVec2| f.index(c).is_some_and(|i| game.seen[i]);
            if !seen(c) {
                continue;
            }
            let p = at(c);
            if f.tile(c).walks() && let Some(i) = f.index(c) {
                s.spots.push(([p.x, p.y, cell, cell], i));
            }
            match tile_ink(f, c) {
                Some(ink) => s.c.rect(p.x, p.y, cell, cell, ink),
                None => {
                    // The line of a wall.
                    for (dx, dy, x, y, w, h) in [(0, 1, 0, cell - 1, cell, 1), (0, -1, 0, 0, cell, 1), (1, 0, cell - 1, 0, 1, cell), (-1, 0, 0, 0, 1, cell)] {
                        let n = c + IVec2::new(dx, dy);
                        if seen(n) && tile_ink(f, n).is_some() {
                            s.c.rect(p.x + x, p.y + y, w, h, WALL);
                        }
                    }
                }
            }
        }
    }
    let spot = |p: Vec2| (from.as_vec2() + (p / crate::sim::map::CELL - low.as_vec2()) * cell as f32).as_ivec2();
    on_the_map(game, |at, ink, c| {
        let q = spot(at);
        s.c.bold(q.x - 2, q.y - 3, 1, ink, &c.to_string());
    });
    for flag in &game.flags {
        let q = spot(flag.at);
        pennon(&mut s.c, q.x, q.y, SEATS[usize::from(flag.by) % 4]);
    }
    // The hand on it, once one has gone in.
    if !v.aside {
        let q = spot(Floor::middle(IVec2::new(v.at as i32 % f.w, v.at as i32 / f.w)));
        corners(&mut s.c, q.x, q.y, 7, if (now * 6.0).sin() > -0.5 { SEEN } else { DIM });
    }
    if let Some(to) = game.beacon() {
        let q = spot(to);
        s.c.ring(q.x as f32, q.y as f32, 7.0 + (now * 4.0).sin(), 1.3, AMBER);
    }
    let arrow = |c: &mut Canvas, at: Vec2, way: Vec2, ink: Ink| {
        for i in 0..9 {
            let k = i as f32;
            let side = way.perp() * (k * 0.45);
            let p = at + way * (6.0 - k);
            c.line(((p + side).x as i32, (p + side).y as i32), ((p - side).x as i32, (p - side).y as i32), ink);
        }
    };
    for p in &s.pings {
        let q = spot(p.at);
        s.c.ring(q.x as f32, q.y as f32, 5.0 + (now * 5.0).sin(), 1.3, SEATS[usize::from(p.who) % 4]);
    }
    // The others, each in their own colour and with their name.
    for o in &game.others {
        let q = spot(o.body.at);
        let ink = if o.down.is_some() && (now * 5.0).sin() > 0.0 { RED } else { SEATS[usize::from(o.id) % 4] };
        arrow(&mut s.c, q.as_vec2(), o.body.ahead(), ink);
        let long = width(&o.save.name);
        s.c.bold((q.x - long / 2).clamp(left, (right - long).max(left)), q.y + 8, 1, if o.down.is_some() { RED } else { FRIEND }, &o.save.name);
    }
    arrow(&mut s.c, spot(game.body.at).as_vec2(), game.body.ahead(), SEEN);
    s.map_at = game.body.at;
    let x = right + 14;
    s.c.text(x, top + 14, 1, AMBER, &if game.in_town() { "LOWMARCH".to_string() } else if let Some(level) = game.vigil_level() { if game.is_gathering() { "THE FIRST CAMP".into() } else if game.in_camp() { "A CAMP".into() } else { format!("LEVEL {level}") } } else { format!("FLOOR {}", f.number) });
    let mut y = s.c.block(x, top + 28, w - 26 - x, DIM, if game.in_town() { "ABOVE THE STAIR" } else { REGIONS[f.region].name }) + 8;
    pennon(&mut s.c, x + 2, y + 7, SEATS[usize::from(game.me) % 4]);
    s.c.text(x + 12, y, 1, DIM, "YOUR MARK");
    y += 12;
    let key: &[(char, Ink, &str)] = if game.in_town() { &[('@', GREEN, "SOMEONE"), ('>', PALE, "THE WELL"), ('O', BLUE, "OPEN DOOR")] } else {
        &[('>', PALE, "DOWN"), ('<', PALE, "UP"), ('O', BLUE, "OPEN DOOR"), ('C', AMBER, "CHEST"), ('L', GREEN, "LEVER"), ('K', AMBER, "KEY"), ('S', BLUE, "SPRING"), ('T', DIM, "STONE"), ('?', VIOLET, "STRANGE"), ('M', VIOLET, "MOUTH"), ('v', PALE, "HAND"), ('!', GREEN, "ERRAND"), ('B', AMBER, "BELL"), ('*', AMBER, "LYING THERE")]
    };
    for (c, ink, name) in key {
        s.c.text(x, y, 1, *ink, &c.to_string());
        s.c.text(x + 12, y, 1, DIM, name);
        y += 12;
    }
    // And how far off they are.
    if !game.others.is_empty() {
        y += 6;
        for o in &game.others {
            s.c.rect(x, y + 1, 3, 7, SEATS[usize::from(o.id) % 4]);
            y = s.c.block(x + 8, y, w - 26 - x, if o.down.is_some() { RED } else { FRIEND }, &o.save.name);
            s.c.text(x + 8, y, 1, DIM, &if o.down.is_some() { "DOWN".to_string() } else { format!("{:.0} M OFF", o.body.at.distance(game.body.at)) });
            y += 14;
        }
    }
}

fn title_page(s: &mut Sheet, v: &View, d: &Devices, now: f32) {
    let (w, h) = (s.c.w, s.c.h);
    // Dark at the side the words are on.
    for x in 0..w * 6 / 10 {
        let k = 1.0 - x as f32 / (w as f32 * 0.6);
        for y in 0..h {
            // Dithered, as the world is.
            let grain = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]][(y & 3) as usize][(x & 3) as usize];
            if k * 16.0 > grain as f32 + 0.5 {
                s.c.dot(x, y, fade(BLACK, 0.86));
            }
        }
    }
    let (x, y) = (44, h * 15 / 100);
    let mut at = x;
    for (i, c) in "HUSH".chars().enumerate() {
        // The last letter is not quite there.
        let k = if i == 3 { 0.30 + 0.10 * (now * 0.9).sin() } else { 1.0 };
        s.c.text(at, y, 9, fade(PALE, k), &c.to_string());
        at += (width(&c.to_string()) + 2) * 9;
    }
    s.c.rect(x, y + 76, at - x - 18, 1, AMBER);
    s.c.text(x, y + 84, 1, DIM, "NOBODY IN LOWMARCH HAS DREAMED FOR A YEAR.");
    // As far apart as there is room for.
    let apart = ((h - 26 - (y + 118)) / v.rows.len().max(1) as i32).clamp(15, 20);
    for (i, r) in v.rows.iter().enumerate() {
        let y = y + 118 + i as i32 * apart;
        let on = i == v.at;
        if on {
            s.c.rect(x - 12, y + 1, 5, 5, AMBER);
        }
        s.c.text(x, y, 2, if on { PALE } else { DIM }, &r.text);
        s.spots.push(([x - 14, y - 3, 180, apart], i));
    }
    let hint = d.family_hint(&v.hint);
    s.c.text(x, h - 18, 1, DIM, &hint);
}
