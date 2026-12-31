//! What there is to go out for: errands from the board, tips from strangers, and the long way after
//! somebody called Marrow.

use super::{
    body::xz,
    build::Sort as House,
    foe::{Foe, Side},
    game::{Game, News, Tell, Who},
    world::{CHUNK, Land, REGION, World, chunk_of, chunk_seed, level_at, middle_of},
};
use crate::data::{
    cues::Cue,
    foes::Kind,
    lore::{BY_THE_FIRE, CALLS_AT, CHAPTERS, ENDS, Goes, Scene},
    names,
    stuff::{Heap, KINDS, Rare, Stuff, heap},
};
use glam::{IVec2, Vec3};
use oz_core::rng::Rng;
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

/// Parts of a metre in which a place is told.
const FINE: f32 = 32.0;
/// How many can be kept in mind.
pub const MOST_QUESTS: usize = 6;
/// Of how many it is known what was brought, for whoever comes with the same a moment later.
const BROUGHT_MOST: usize = 12;

/// What one comes down to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Errand {
    /// Go there and find somebody.
    Find,
    /// Get to the top of it.
    Climb,
    Slay(Kind),
    /// Clear a house of so many of them.
    Nest(u8),
    /// Bring so much of something to any board.
    Fetch(Heap),
    /// Take something there.
    Deliver,
}

/// What is told of a chapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Beat {
    /// What it is about.
    Begins,
    /// MARROW calls: which of the calls it is.
    Calls(u8),
    /// It is done, there: and this is what was found.
    Found([i32; 3]),
    /// All of it is done.
    Ends,
}

/// The chapter count of whoever has walked the whole way, and of whoever has seen the morning as well.
pub const WALKED: u8 = CHAPTERS.len() as u8;
pub const TOLD: u8 = WALKED + 1;
/// Where MARROW sits from then on, by the great fire.
pub const BY_THE_HEARTH: Vec3 = Vec3::new(35.4, 0.0, 34.6);
/// Metres to MARROW from which they speak, and seconds between two things they say.
const HEARS_MARROW: f32 = 9.0;
const MARROW_SPEAKS: u64 = 60 * 26;

/// Something to be done.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Quest {
    pub id: u32,
    pub what: Errand,
    pub name: String,
    pub about: String,
    pub at: Vec3,
    /// Tokens, and how good the thing is that comes with them.
    pub pays: u16,
    pub least: Rare,
    pub left: u8,
    /// Whoever it is about has been met.
    pub met: bool,
    pub chapter: Option<u8>,
}

impl Errand {
    /// Under which number it is written down that a place has asked for this today. Those of the
    /// [sports](super::pastime::Sport) are all below [`ASKED`].
    pub(super) fn mark(self) -> u8 {
        const OTHERS: u8 = ASKED + KINDS as u8;
        match self { Self::Fetch(h) => ASKED + h.what as u8, Self::Find => OTHERS, Self::Climb => OTHERS + 1, Self::Slay(_) => OTHERS + 2, Self::Nest(_) => OTHERS + 3, Self::Deliver => OTHERS + 4 }
    }
}
/// The first of the numbers for errands.
const ASKED: u8 = 100;

impl Quest {
    /// One line on what is left to be done.
    pub fn line(&self) -> String {
        match self.what {
            Errand::Find => "GO THERE".into(),
            Errand::Climb => "CLIMB TO THE ROOF".into(),
            Errand::Slay(k) => format!("PUT DOWN {}", k.facts().name),
            Errand::Nest(_) => format!("{} LEFT IN THERE", self.left),
            Errand::Fetch(h) => format!("BRING {} {} TO A BOARD", h.many, h.what.name()),
            Errand::Deliver => "TAKE IT THERE".into(),
        }
    }
}

/// The nearest place of a kind, about so far from another.
fn seek(w: &World, rng: &mut Rng, from: Vec3, away: f32, fits: impl Fn(Land) -> bool) -> IVec2 {
    let turn = rng.range(0.0, TAU);
    for ring in 0..14 {
        for i in 0..12 {
            let a = turn + i as f32 * TAU / 12.0;
            let r = away + ring as f32 * CHUNK * 1.5 * if ring % 2 == 0 { 1.0 } else { -0.5 };
            let c = chunk_of(from + Vec3::new(a.cos(), 0.0, a.sin()) * r);
            if fits(w.land(c)) { return c }
        }
    }
    chunk_of(from + Vec3::X * away)
}

/// The same, but to the south of it if there is one there: that is where the lamp on the roof points.
fn seek_south(w: &World, rng: &mut Rng, from: Vec3, away: f32, fits: impl Fn(Land) -> bool) -> IVec2 {
    /// Radians to either side that are south still.
    const WIDE: f32 = std::f32::consts::FRAC_PI_3;
    const RINGS: usize = 9;
    const STEPS: usize = 8;
    for ring in 0..RINGS {
        let r = away + CHUNK * match ring { 0 => 0.0, n if n % 2 == 1 => n as f32 * 1.5, n => n as f32 * -0.5 };
        let first = rng.below(STEPS);
        for i in 0..STEPS {
            let a = -WIDE + ((first + i) % STEPS) as f32 / (STEPS - 1) as f32 * WIDE * 2.0;
            let c = chunk_of(from + Vec3::new(a.sin(), 0.0, a.cos()) * r);
            if fits(w.land(c)) { return c }
        }
    }
    seek(w, rng, from, away, fits)
}

impl Game {
    /// Three things to do that a board or a radio knows of today, without those taken already.
    pub fn offers(&mut self, at: Vec3) -> Vec<Quest> {
        let c = chunk_of(at);
        let mut rng = Rng::new(chunk_seed(self.places.world.seed ^ u64::from(self.day()) << 8, c));
        let all: Vec<Quest> = (0..3).filter_map(|_| self.errand(&mut rng, at)).collect();
        all.into_iter().filter(|q| self.did_today(q.at, q.what.mark()) == 0).collect()
    }

    pub(super) fn offer_near(&mut self, at: Vec3) -> Option<Quest> {
        // Nobody is told of a thing they have no room for.
        if self.quests.len() >= MOST_QUESTS { return None }
        let mut rng = self.rng.fork();
        self.errand(&mut rng, at)
    }

    fn errand(&mut self, rng: &mut Rng, from: Vec3) -> Option<Quest> {
        let w = self.places.world;
        let away = rng.range(180.0, 520.0);
        let who = names::someone(rng);
        let sort = rng.below(6);
        let urban = |l: Land| matches!(l, Land::City | Land::Homes);
        let c = match sort {
            0 => seek(&w, rng, from, away, |l| matches!(l, Land::Woods | Land::Farms | Land::Hills | Land::Marsh)),
            1 => seek(&w, rng, from, away, |l| l == Land::City),
            2 => seek(&w, rng, from, away, |l| !matches!(l, Land::Kindling | Land::Settlement)),
            5 => {
                let r = chunk_of(from).div_euclid(IVec2::splat(REGION));
                let all: Vec<IVec2> = (-1..=1).flat_map(|x| (-1..=1).map(move |z| r + IVec2::new(x, z))).map(|r| w.settlement(r)).filter(|c| w.land(*c) == Land::Settlement && middle_of(*c).distance(xz(from)) > 120.0).collect();
                *rng.pick(&all)?
            }
            _ => seek(&w, rng, from, away, urban),
        };
        let chunk = self.places.chunk(c);
        let mid = middle_of(c);
        let ground = Vec3::new(mid.x, chunk.height(mid.x, mid.y), mid.y);
        let level = level_at(mid).max(1);
        let lair = rng.pick(&chunk.lairs).copied().unwrap_or(ground);
        let open = rng.pick(&chunk.open).copied().unwrap_or(ground);
        let (what, name, about, at) = match sort {
            1 if chunk.throne.is_some() => {
                let t = chunk.throne?;
                let house = chunk.home(t).map_or("THE TOWER", |h| h.1.name.as_str());
                (Errand::Climb, format!("A LIGHT ON {house}"), format!("{who} SEES IT EVERY NIGHT. SOMEBODY SHOULD GO UP AND LOOK. ON THE STAIRS THEY SAY THE GOOD THINGS ARE ON THE ROOF."), t)
            }
            2 => {
                let kinds: Vec<Kind> = [Kind::Warden, Kind::Hauler, Kind::Lamphead, Kind::Strider, Kind::Usher, Kind::Boiler].into_iter().filter(|k| k.facts().from_level <= level + 1).collect();
                let kind = *rng.pick(&kinds).unwrap_or(&Kind::Usher);
                (Errand::Slay(kind), format!("THE {} OF {}", kind.facts().name.trim_start_matches("THE "), names::place(rng)), format!("IT TOOK {who}'S CART, AND THEN IT TOOK {who}'S LEG. {}", kind.facts().about), open)
            }
            3 => {
                let many = 5 + level.min(9) / 2;
                (Errand::Nest(many), format!("NOISES IN {who}'S OLD HOUSE"), format!("{who} WOULD LIKE TO GO HOME. SOMETHING ELSE LIVES THERE NOW. ABOUT {many} OF THEM."), lair)
            }
            4 => {
                let (s, n) = [(Stuff::Parts, 5), (Stuff::Cloth, 12), (Stuff::Shroom, 8), (Stuff::Fuel, 10), (Stuff::Battery, 3), (Stuff::Stew, 2), (Stuff::Wire, 8)][rng.below(7)];
                (Errand::Fetch(heap(s, n)), format!("{who} NEEDS {}", s.name()), format!("{n} OF THEM. DO NOT ASK WHAT FOR."), from)
            }
            5 => (Errand::Deliver, format!("A LETTER FOR {}", chunk.name.clone().unwrap_or_else(|| names::place(rng))), format!("{who} WROTE IT NINE YEARS AGO AND ONLY NOW FOUND A STAMP."), ground),
            _ => (Errand::Find, format!("{who} NEVER CAME BACK"), format!("{who} WENT OUT FOR {} AND SAID IT WOULD TAKE AN HOUR.", ["WOOD", "MUSHROOMS", "A WALK", "THE POST", "HELP"][rng.below(5)]), if sort == 0 { open } else { lair }),
        };
        let far = xz(at - from).length();
        let harder = match what { Errand::Climb => 90.0, Errand::Slay(k) => 14.0 * k.facts().threat + 25.0, Errand::Nest(n) => 8.0 * f32::from(n), Errand::Fetch(h) => f32::from(h.many) * h.what.facts().worth as f32 * 2.0, _ => 25.0 };
        let pays = ((far * 0.12 + harder) * (1.0 + 0.10 * f32::from(level))) as u16;
        let left = if let Errand::Nest(n) = what { n } else { 1 };
        Some(Quest { id: 0, what, name, about, at, pays, least: if matches!(what, Errand::Climb | Errand::Slay(_)) { Rare::Fine } else { Rare::Good }, left, met: false, chapter: None })
    }

    // ---- Marrow ----

    /// The next chapter, from wherever the last one ended.
    pub fn begin_story(&mut self) {
        let n = usize::from(self.chapter);
        let Some(ch) = CHAPTERS.get(n) else { return };
        let from = self.quests.iter().find(|q| q.chapter.is_some()).map_or(self.hero.at, |q| q.at);
        self.quests.retain(|q| q.chapter.is_none());
        let mut rng = Rng::new(self.places.world.seed ^ 0x3a44 ^ n as u64);
        let w = self.places.world;
        let mut at = from;
        let mut what = Errand::Find;
        match ch.goal {
            Goes::Climb => {
                what = Errand::Climb;
                // Somewhere there is a tower: a few cities are looked at.
                for i in 0..10 {
                    let c = seek(&w, &mut rng, from, ch.away + i as f32 * 110.0, |l| l == Land::City);
                    if let Some(t) = self.places.chunk(c).throne { at = t; break }
                }
                if at == from { let c = self.places.chunk(w.downtown); at = c.throne.unwrap_or(from + Vec3::X * 300.0) }
            }
            Goes::Slay => {
                what = Errand::Slay(if n == 2 { Kind::Strider } else { Kind::Collector });
                let c = if n == 2 { seek_south(&w, &mut rng, from, ch.away, |l| !l.urban()) } else { seek(&w, &mut rng, from, ch.away, |l| l == Land::Snow || l == Land::Hills) };
                let k = self.places.chunk(c);
                let m = middle_of(c);
                at = k.open.first().copied().unwrap_or(Vec3::new(m.x, k.height(m.x, m.y), m.y));
            }
            Goes::Find => {
                let c = if n == 3 { seek_south(&w, &mut rng, from, ch.away, |l| l == Land::Glass) } else { seek(&w, &mut rng, from, ch.away, |l| if n == 0 { matches!(l, Land::Homes | Land::Hills | Land::Woods) } else { !l.urban() }) };
                let k = self.places.chunk(c);
                let m = middle_of(c);
                // Indoors, if there is an indoors.
                at = k.lairs.first().or(k.open.first()).copied().unwrap_or(Vec3::new(m.x, k.height(m.x, m.y), m.y));
            }
        }
        let id = self.new_id();
        self.quests.insert(0, Quest { id, what, name: ch.title.into(), about: ch.text.into(), at, pays: 80 + 40 * n as u16, least: Rare::Great, left: 1, met: false, chapter: Some(n as u8) });
        self.tell_quests();
        self.tell(Tell::Tale(n as u8, Beat::Begins));
    }

    /// Something of the long story reaches this machine.
    pub(super) fn tale(&mut self, n: u8, beat: Beat) {
        let Some(c) = CHAPTERS.get(usize::from(n)) else {
            if beat == Beat::Ends { self.chapter = TOLD; self.cue(Cue::Storied); self.news.push(News::Tale { title: ENDS.0, words: ENDS.1, radio: false }) }
            return;
        };
        let (title, words, radio) = match beat {
            Beat::Begins => (c.title, c.text, false),
            Beat::Calls(i) => ("MARROW, ON THE RADIO", c.calls[usize::from(i).min(2)], true),
            Beat::Found(at) => { self.scene = Some((glam::IVec3::from_array(at).as_vec3() / FINE, c.scene)); self.cue(Cue::QuestDone); (c.title, c.found, false) }
            Beat::Ends => return,
        };
        self.news.push(News::Tale { title, words, radio });
    }

    /// What stands at the end of the chapter one is in, or of the one before: where, and what.
    pub fn scenes(&self) -> impl Iterator<Item = (Vec3, Scene)> + '_ {
        let ahead = self.quests.iter().filter_map(|q| CHAPTERS.get(usize::from(q.chapter?)).filter(|c| c.goal != Goes::Slay).map(|c| (q.at, c.scene)));
        let home = (self.chapter >= WALKED && self.chapter <= TOLD).then_some((BY_THE_HEARTH, Scene::Marrow));
        self.scene.into_iter().chain(ahead).chain(home)
    }

    /// MARROW calls while somebody is on the way, and talks by the fire once home.
    fn marrow_speaks(&mut self) {
        let all: Vec<Vec3> = self.everybody().collect();
        let near = |p: Vec3| all.iter().map(|a| xz(*a - p).length()).fold(f32::MAX, f32::min);
        if self.chapter >= WALKED && self.chapter <= TOLD {
            if self.chapter == WALKED && self.fire_step() == super::ember::SUNRISE && !self.phase().curfew() && near(super::ember::HEARTH) < 24.0 {
                self.chapter = TOLD;
                self.tell(Tell::Tale(WALKED, Beat::Ends));
                self.tell_quests();
            } else if self.steps.is_multiple_of(MARROW_SPEAKS) && near(BY_THE_HEARTH) < HEARS_MARROW {
                let last = BY_THE_FIRE.len() - 1;
                let n = if self.chapter == TOLD && !self.phase().curfew() { last } else { self.rng.below(last) };
                self.tell(Tell::Speech { at: BY_THE_HEARTH + Vec3::Y * 1.9, words: BY_THE_FIRE[n].into() });
            }
            return;
        }
        let Some((n, at)) = self.quests.iter().find_map(|q| Some((q.chapter?, q.at))) else { return };
        let Some(c) = CHAPTERS.get(usize::from(n)) else { return };
        let share = near(at) / c.away;
        let due = CALLS_AT.iter().filter(|k| share < **k).count() as u8;
        // Whoever comes back to a world has heard what was said before.
        let Some((_, said)) = self.calls.filter(|k| k.0 == n) else { self.calls = Some((n, due)); return };
        if due > said {
            self.calls = Some((n, due));
            self.tell(Tell::Tale(n, Beat::Calls(due - 1)));
        }
    }

    pub(super) fn tell_quests(&mut self) {
        self.tell(Tell::Cue { cue: Cue::Quest, at: self.hero.at });
        if !self.mates.is_empty() { let q = self.quests.clone(); let c = self.chapter; self.told.push((None, Tell::Quests(q, c))) }
    }

    pub(super) fn quests_step(&mut self) {
        self.marrow_speaks();
        if !self.steps.is_multiple_of(15) { return }
        let all: Vec<Vec3> = self.everybody().collect();
        let near = |p: Vec3, r: f32| all.iter().any(|a| a.distance(p) < r);
        let mut meet = Vec::new();
        let mut done = Vec::new();
        for q in &mut self.quests {
            match q.what {
                Errand::Slay(_) | Errand::Nest(_) => {
                    // Whoever wandered off with nobody near is there again when somebody comes back.
                    if near(q.at, 75.0) && !self.foes.iter().any(|f| f.quest == Some(q.id) && f.alive()) && q.left > 0 { q.met = true; meet.push(q.clone()) }
                    if q.left == 0 { done.push(q.id) }
                }
                Errand::Find | Errand::Climb => if near(q.at, if q.what == Errand::Climb { 5.0 } else { 4.5 }) { done.push(q.id) },
                Errand::Deliver => if near(q.at, 26.0) { done.push(q.id) },
                Errand::Fetch(_) => {}
            }
        }
        for q in meet { let q = Quest { what: if let Errand::Nest(_) = q.what { Errand::Nest(q.left) } else { q.what }, ..q }; self.bring(&q) }
        for id in done { self.finish(id, self.me) }
    }

    pub(super) fn quest_kill(&mut self, f: &Foe) {
        if f.side == Side::Friend { return }
        let Some(id) = f.quest else { return };
        if let Some(q) = self.quests.iter_mut().find(|q| q.id == id) {
            q.left = q.left.saturating_sub(1);
            // They went for somebody, and fell where that was: what they had lies there too.
            if q.left == 0 && matches!(q.what, Errand::Slay(_)) { q.at = f.at }
            if !self.mates.is_empty() { let q = self.quests.clone(); let c = self.chapter; self.told.push((None, Tell::Quests(q, c))) }
        }
    }

    pub(super) fn hand_in(&mut self, who: Who, id: u32) {
        let Some(q) = self.quests.iter().find(|q| q.id == id) else {
            // Two brought it at once, and each has given it out of their hands.
            if let Some((_, h)) = self.brought.iter().find(|b| b.0 == id).copied() { self.tell_one(who, Tell::Refund(vec![h])) }
            return;
        };
        if let Errand::Fetch(h) = q.what {
            // What was handed over has been paid by whoever brought it; only the world is told.
            if self.brought.len() >= BROUGHT_MOST { self.brought.remove(0); }
            self.brought.push((id, h));
            self.finish(id, who);
        }
    }

    /// Gives what is asked for, from the hero's own bag.
    pub fn bring_goods(&mut self, id: u32) {
        let Some(Errand::Fetch(h)) = self.quests.iter().find(|q| q.id == id).map(|q| q.what) else { return };
        if self.hero.life.bag.pay(&[h]) { self.ask(super::game::Ask::HandIn { quest: id }) } else { self.toast(format!("{} OF {} {}", self.hero.life.bag.has(h.what), h.many, h.what.name())); self.cue(Cue::Deny) }
    }

    /// It is done: what it pays lies where it was done, or beside whoever brought what was asked for.
    fn finish(&mut self, id: u32, by: Who) {
        let Some(n) = self.quests.iter().position(|q| q.id == id) else { return };
        let q = self.quests[n].clone();
        let level = f32::from(level_at(xz(q.at)));
        let learned = (70.0 + f32::from(q.pays) * 0.6) * (1.0 + 0.08 * level) * if q.chapter.is_some() { 3.0 } else { 1.0 };
        self.tell(Tell::Paid { tokens: q.pays, learned, words: q.name.clone() });
        self.did_deed(super::pastime::Deed::Errand, 1);
        let at = if matches!(q.what, Errand::Fetch(_)) { self.of(by) } else { q.at };
        for _ in 0..self.players() { self.reward(at, 1, q.least) }
        if matches!(q.what, Errand::Find) && q.chapter.is_none() { self.tell(Tell::Speech { at: q.at + Vec3::Y * 1.8, words: "YOU CAME. NOBODY EVER COMES. TAKE THIS, I'LL FIND MY OWN WAY NOW.".into() }) }
        if let Some(c) = q.chapter {
            self.tell(Tell::Tale(c, Beat::Found((q.at * FINE).as_ivec3().to_array())));
            // Each of them kept a piece of it. It belongs in the fire at home.
            // Whoever has their hands full does not lose it: it finds its own way there.
            if self.carries() >= super::ember::CARRIES { self.kindle(self.me, 1) } else { self.leaves_ember(q.at + Vec3::new(0.9, 0.8, 0.4)) }
            self.chapter = c + 1;
            self.begin_story();
            // The old one goes when there is no next.
            if usize::from(self.chapter) >= CHAPTERS.len() { self.quests.retain(|q| q.id != id) }
        } else {
            self.quests.retain(|q| q.id != id);
        }
        self.tell_quests();
        let _ = House::House;
    }
}
