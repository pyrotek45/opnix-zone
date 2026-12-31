//! Everything that comes one's way with rules of its own, played through by somebody who does all of it with
//! the buttons: in each of its fates, as it should be done, wrongly, left in the middle, and not at all.
//!
//! `cargo test -p coldstart --test meetings -- --ignored --nocapture` plays each in more places and at every
//! hour and prints the table; what always runs takes each of them once.

mod player;

use coldstart::{
    data::{cues::Cue, encounters::{Later, Meeting, When, Where}, stuff::{Stuff, heap}},
    sim::{Input, body::xz, deeds::Thing, encounters::{Act, Encounter, Owed, liar_says, bell_of, swaps, why}, foe::Side, game::STEP, world::Land},
};
use glam::{IVec2, Vec2, Vec3};
use player::{Player, in_land};
use std::{collections::BTreeMap, sync::{Mutex, atomic::{AtomicUsize, Ordering}}};

const SEED: u64 = 3;
/// Midday, a little before the siren, and the middle of the night after the first day.
const HOURS: [f64; 3] = [200.0, 740.0, 1140.0 + 780.0 + 60.0];
const LANDS: [Land; 10] = [Land::City, Land::Homes, Land::Works, Land::Woods, Land::Hills, Land::Farms, Land::Marsh, Land::Ash, Land::Snow, Land::Glass];
/// Tokens somebody has who goes to an auction.
const PURSE: u16 = 400;
/// Metres within which all that is given has to lie.
const NEAR_BY: f32 = 18.0;

/// What somebody makes of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Manner {
    /// As it should be done.
    Plays,
    /// Another way it can be done.
    Other,
    /// Wrongly.
    Fails,
    /// Begun, and then off.
    Leaves,
    /// Never gone to.
    Ignores,
}
const MANNERS: [Manner; 5] = [Manner::Plays, Manner::Other, Manner::Fails, Manner::Leaves, Manner::Ignores];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum End { Won, Lost, Left, Died, Broken }

#[derive(Clone, Copy, Debug)]
struct Job { what: Meeting, fate: u8, manner: Manner, land: Land, hour: usize, luck: u64, why: Option<Later> }

#[derive(Debug)]
struct Played { job: Job, end: End, rewarded: bool, seconds: f32, last: String, trouble: Vec<String> }

/// One of them, and who meets it.
struct Meets { looks: Option<Vec3>, p: Player, id: u32, fate: u8, trouble: Vec<String>, wealth: usize, foes: Vec<u32>, friends: usize, paid: usize, pages: usize, at: Vec3 }

impl Meets {
    fn e(&self) -> Option<&Encounter> { self.p.g.encounters.iter().find(|e| e.id == self.id) }
    fn act(&self) -> Act { self.e().map_or(Act::Over, |e| e.act) }
    fn at(&self) -> Vec3 { self.e().map_or(self.at, |e| e.at) }
    fn n(&self, k: usize) -> i16 { self.e().map_or(0, |e| e.n[k]) }
    fn spot(&self, k: usize) -> Vec3 { self.e().and_then(|e| e.spots.get(k).copied()).unwrap_or(self.at()) }
    fn bad(&mut self, words: impl Into<String>) { if self.p.log.died == 0 { self.trouble.push(words.into()) } }
    /// Presses one of its handles, wherever that goes.
    fn uses(&mut self, n: u8, seconds: f32) -> bool {
        let id = self.id;
        let had = self.p.catches(seconds, |g| { let e = g.encounters.iter().find(|e| e.id == id)?; g.handles(e).into_iter().find(|h| h.n == n).map(|h| (Thing::Meet(id, n), h.at)) });
        if had.is_none() { let what = self.e().map(|e| (e.act, e.at, self.p.g.handles(e).into_iter().map(|h| h.n).collect::<Vec<_>>())); let (h, q) = (self.p.hero(), self.p.g.prompt().map(|q| q.tap)); let there = self.p.way_there(self.at()); self.bad(format!("cannot press {n} of {what:.1?} from {h:.1}, prompt {q:?}, a way: {there}")) }
        if std::env::var("JOB").is_ok() { println!("used {n}: {had:?}, {:?}", self.e().map(|e| (e.act, e.n, e.fate))) }
        had.is_some()
    }
    /// Goes on with something until it has come so far, or it takes too long.
    fn until(&mut self, seconds: f32, words: &str, mut then: impl FnMut(&Self) -> bool, mut does: impl FnMut(&mut Player, &Encounter)) -> bool {
        for _ in 0..(seconds / STEP) as u32 {
            if self.p.log.died > 0 { return false }
            if then(self) { return true }
            let Some(e) = self.e().cloned() else { self.p.step(Input::default(), None); continue };
            if self.p.alive() { does(&mut self.p, &e) } else { self.p.step(Input::default(), None) }
        }
        if then(self) { return true }
        let e = self.e().map(|e| (e.act, e.t, e.n, e.at));
        let (h, f) = (self.p.hero(), self.p.far(self.at()));
        self.bad(format!("not {words} in {seconds} s: {e:.1?} from {h:.1}, {f:.0} m"));
        false
    }
    /// Those who came out of it are fought.
    fn fights(&mut self) -> bool {
        self.p.waits(0.2);
        let new = self.new_foes();
        // Shot as soon as they stood there.
        if new.is_empty() && self.p.g.foes.iter().any(|f| !f.alive() && f.wild() && !self.foes.contains(&f.id) && self.p.far(f.at) < 12.0) { return true }
        if new.is_empty() { let near: Vec<_> = self.p.g.foes.iter().filter(|f| self.p.far(f.at) < 30.0).map(|f| (f.kind, f.mood, self.p.far(f.at) as i32, f.at.y)).collect(); self.bad(format!("nobody comes: {near:?}")); return false }
        let won = self.p.puts_down(&new, 120.0);
        if !won { let left = self.p.g.foes.iter().filter(|f| new.contains(&f.id) && f.alive()).map(|f| (f.kind, f.mood, f.at.as_ivec3(), self.p.far(f.at) as i32, (f.health / f.most * 100.0) as i32)).collect::<Vec<_>>(); self.bad(format!("not over after two minutes: {left:?}")) }
        won
    }
    fn new_foes(&self) -> Vec<u32> { self.p.g.foes.iter().filter(|f| f.alive() && f.wild() && !self.foes.contains(&f.id) && (f.hunts() || self.p.far(f.at) < 25.0)).map(|f| f.id).collect() }
    /// Nobody comes along who was not asked to.
    fn alone(&mut self) { let n = self.p.g.foes.iter().filter(|f| f.side == Side::Friend && f.alive()).count(); if n > self.friends { self.bad("somebody follows who was not asked") } }
    /// Off, as fast as it goes, away from there.
    fn runs(&mut self, from: Vec3, seconds: f32) {
        self.p.hurries = true;
        let mut way = xz(self.p.hero() - from).normalize_or(Vec2::X);
        for n in 0..(seconds / STEP) as u32 {
            // Round whatever is in the way.
            if n % 60 == 0 { let h = self.p.hero(); let free = |w: Vec2| (1..=6).take_while(|k| { let q = h + Vec3::new(w.x, 0.0, w.y) * *k as f32; let q = Vec3::new(q.x, self.p.g.places.ground(q.x, q.z), q.z); self.p.g.places.blocked(q + Vec3::Y * 0.6, 0.35, 1.2).is_none() }).count(); let base = xz(h - from).normalize_or(way); way = [0.0, 0.5, -0.5, 1.0, -1.0, 1.4, -1.4].into_iter().map(|a| Vec2::from_angle(a).rotate(base)).max_by_key(|w| free(*w)).unwrap_or(base) }
            let to = self.p.hero() + Vec3::new(way.x, 0.0, way.y) * 6.0;
            self.p.goes(to, 1.0);
        }
        self.p.hurries = false;
    }
    fn lamp(&mut self, on: bool) { if self.p.g.hero.lamp != on { self.p.step(Input { lamp: true, ..Input::default() }, None); if self.p.g.hero.lamp != on { self.bad("the lamp does not obey") } } }
    /// Shoots at a place until something is so.
    fn shoots(&mut self, seconds: f32, words: &str, mut then: impl FnMut(&Self) -> bool, aims: impl Fn(&Encounter) -> Option<Vec3>) -> bool {
        self.until(seconds, words, |m| then(m), |p, e| {
            let Some(at) = aims(e) else { p.step(Input::default(), Some(e.at + Vec3::Y)); return };
            let h = &p.g.hero;
            let off = h.dir().angle_between((at - h.eye()).normalize_or(Vec3::Y));
            let far = at.distance(h.eye());
            let empty = h.loaded() == 0 && h.arms.reload.is_none();
            let n = p.g.steps;
            let clear = p.g.places.sees(h.eye(), at);
            // Nearer, or to where it can be seen from.
            if !clear || xz(at - h.at).length() > 45.0 { let below = Vec3::new(e.at.x, p.g.places.ground(e.at.x, e.at.z), e.at.z); p.goes(below, 4.0); return }
            p.step(Input { aim: true, fire: off < 0.4 / far && n.is_multiple_of(6), fire_held: off < 0.4 / far, reload: empty, ..Input::default() }, Some(at));
        })
    }
}

/// The nearest house one can go into, and a place under its roof.
fn roof_near(p: &mut Player) -> Option<Vec3> {
    let at = p.hero();
    let c = coldstart::sim::world::chunk_of(at);
    let mut best: Option<(f32, Vec3)> = None;
    for x in -2..=2 { for z in -2..=2 {
        let k = p.g.places.chunk(c + IVec2::new(x, z));
        for h in &k.homes { let q = (h.min + h.max) * 0.5; let q = Vec3::new(q.x, h.min.y + 0.3, q.z); let far = xz(q - at).length(); if best.is_none_or(|b| far < b.0) && far > 6.0 { best = Some((far, q)) } }
    } }
    let q = best?.1;
    // Somewhere in there where one can stand.
    (0..80).map(|n| { let a = n as f32 * 2.4; q + Vec3::new(a.cos(), 0.0, a.sin()) * (n as f32 * 0.05) }).map(|s| Vec3::new(s.x, p.g.places.support(s + Vec3::Y * 0.5, 0.25, 1.0), s.z)).find(|s| p.g.places.roofed(*s) && p.g.places.blocked(*s + Vec3::Y * 0.4, 0.35, 1.3).is_none())
}
/// A place on a frozen lake.
fn ice_near(p: &mut Player) -> Option<Vec3> {
    let mut all: Vec<IVec2> = (-50..=50).flat_map(|x| (-50..=50).map(move |z| IVec2::new(x, z))).filter(|c| c.length_squared() > 25 && p.g.places.world.land(*c) == Land::Snow).collect();
    all.sort_by_key(|c| c.length_squared());
    for c in all.into_iter().take(300) {
        p.g.places.chunk(c);
        for i in 0..64 { let q = c.as_vec2() * 64.0 + Vec2::new(4.0 + 8.0 * (i % 8) as f32, 4.0 + 8.0 * (i / 8) as f32); let q = Vec3::new(q.x, p.g.places.ground(q.x, q.y), q.y); if p.g.places.ice(q) && [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z].iter().all(|d| p.g.places.ice(q + *d * 7.0)) { return Some(q) } }
    }
    None
}

/// Whether there is anything to do of this sort in it.
fn has(what: Meeting, m: Manner) -> bool {
    use Meeting::*;
    match m {
        Manner::Plays | Manner::Ignores => true,
        Manner::Leaves => !matches!(what, Blown | Falling | Stampede | MovingVan | NightBus),
        Manner::Other => matches!(what, Lender | Parcel | TwoVoices | Giant | YourFace | MovingVan | BehindYou | LooseSky | Searchlight | Runaway | CallsAgain | Cups),
        Manner::Fails => matches!(what, HideAndSeek | RedLight | TwoVoices | Wires | TenPaces | WalkingHouse | Bells | Cups | Funeral | Wedding | Sleepers | Chairs | BalloonMan | Searchlight | Shelter | Liars | Auction | NightBus | LanternWalk),
    }
}

/// Plays it. Whether that is a win, and whether something is given for it that lies there or is in the bag.
fn acts(m: &mut Meets, j: &Job) -> (bool, bool) {
    use {Manner::*, Meeting::*};
    let (what, fate, wrong, other) = (j.what, m.fate, j.manner == Fails, j.manner == Other);
    match what {
        Runaway => {
            m.p.hurries = true;
            if other { // Never caught: it tires of it.
                m.p.hurries = false;
                m.until(50.0, "begun", |m| m.act() != Act::Waits, |p, e| { p.goes(e.at, 2.0); });
                m.until(40.0, "tired", |m| m.act() == Act::Over, |p, e| if p.far(e.at) > 14.0 { p.goes(e.at, 9.0); } else { p.step(Input::default(), None) });
                return (true, true);
            }
            if !m.uses(0, 40.0) { return (false, false) }
            m.p.hurries = false;
            match fate { 1 => (m.fights(), false), 2 => { let (at, b) = (m.at(), m.p.log.blasts); m.runs(at, 4.0); if m.p.log.blasts == b { m.bad("it does not go off") } (true, true) } 3 => { m.alone(); (true, true) } _ => (true, true) }
        }
        HideAndSeek => {
            if !m.uses(0, 30.0) { return (false, false) }
            if m.act() == Act::Over { return (true, true) }
            m.p.log.voices.clear();
            m.until(12.0, "hidden", |m| m.act() == Act::Turns, |p, _| p.step(Input::default(), None));
            // Where it giggled, or anywhere else.
            let giggled = m.p.log.voices.iter().rev().find(|v| v.1.starts_with("READY")).map(|v| v.0).unwrap_or(m.at());
            let Some(e) = m.e().cloned() else { return (false, false) };
            let mut all: Vec<usize> = (0..e.spots.len()).collect();
            all.sort_by(|a, b| xz(e.spots[*a] - giggled).length().total_cmp(&xz(e.spots[*b] - giggled).length()));
            if wrong { all.reverse(); for k in all.iter().take(3) { if !m.uses(*k as u8 + 1, 25.0) { return (false, false) } } if m.act() != Act::Over { m.bad("three wrong, and it goes on") } return (false, true) }
            if !m.uses(all[0] as u8 + 1, 30.0) { return (false, false) }
            match fate {
                0 => (true, true),
                1 => { let at = m.at(); m.runs(at, 5.0); m.until(30.0, "looked for", |m| m.act() == Act::Over, |p, e| { let away = xz(p.hero() - e.at); if away.length() < 19.0 { let w = away.normalize_or(Vec2::X); let to = p.hero() + Vec3::new(w.x, 0.0, w.y) * 5.0; p.goes(to, 1.0); } else { p.step(Input::default(), None) } }); let won = m.p.log.said.iter().any(|s| s.starts_with("WHERE...")); if !won { m.bad("seen from far off") } (won, true) }
                _ => (m.fights(), false),
            }
        }
        LampAhead => {
            m.p.hurries = true;
            if !m.until(100.0, "led there", |m| m.act() == Act::Ends, |p, e| { p.goes(e.at, 2.0); }) { return (false, false) }
            m.p.hurries = false;
            if !m.until(20.0, "over", |m| m.act() == Act::Over, |p, e| { p.goes(e.at, 2.0); }) { return (false, false) }
            match fate { 1 => (m.fights(), false), 3 => { m.p.waits(8.0); (true, false) } _ => (true, true) }
        }
        RedLight => {
            m.p.peaceful = true;
            m.until(30.0, "begun", |m| m.act() != Act::Waits, |p, e| { p.goes(e.at, 2.0); });
            let hurt = m.p.log.hurt;
            if wrong { m.until(20.0, "burnt for it", |m| m.p.log.hurt > hurt, |p, e| if p.far(e.at) > 9.0 { p.goes(e.at, 2.0); } else { let n = p.g.steps; p.step(Input { go: Vec2::new(if n % 80 < 40 { 1.0 } else { -1.0 }, 0.0), ..Input::default() }, Some(e.at + Vec3::Y)) }); m.p.peaceful = false; return (false, false) }
            let id = m.id;
            for _ in 0..60 * 80 {
                let Some(e) = m.e().cloned() else { break };
                if m.p.g.prompt().is_some_and(|p| p.what == Thing::Meet(id, 0)) || m.p.log.died > 0 { break }
                if e.n[0] == 1 { m.p.step(Input::default(), None) } else { m.p.goes(e.at, 1.6); }
            }
            if m.p.log.hurt > hurt { m.bad(format!("stood still at red and was hurt all the same: {:.0}", m.p.log.hurt - hurt)) }
            m.p.peaceful = false;
            if !m.uses(0, 10.0) { return (false, false) }
            if fate == 1 { (m.fights(), false) } else { (true, true) }
        }
        NightBus => {
            // Beside the way it takes, not on it.
            let (a, b) = (m.at(), m.spot(0));
            let way = xz(b - a).normalize_or(Vec2::X);
            let along = xz(m.p.hero() - a).dot(way).clamp(8.0, xz(b - a).length() - 6.0);
            let side = if xz(m.p.hero() - a).perp_dot(way) > 0.0 { -1.0 } else { 1.0 };
            let q = xz(a) + way * along + way.perp() * side * if wrong { 0.0 } else { 4.6 };
            let q = Vec3::new(q.x, m.p.g.places.ground(q.x, q.y), q.y);
            let hurt = m.p.log.hurt;
            m.until(25.0, "come by", |m| m.n(0) == 1 || m.act() == Act::Over, |p, _| { p.goes(q, 0.6); });
            if wrong { m.p.waits(1.0); if fate != 1 && fate != 2 && m.p.log.hurt == hurt { m.bad("run over by a bus, and nothing") }
            if fate == 2 { m.fights(); } return (false, false) }
            if m.p.log.hurt > hurt && fate != 2 { m.bad("hit by it beside the road") }
            match fate {
                1 => { if !m.uses(0, 14.0) { return (false, false) } m.looks = Some(m.p.hero()); m.p.waits(4.0); (true, true) }
                2 => { let w = m.fights(); (w, false) }
                _ => { m.looks = Some(m.p.hero()); m.p.waits(4.0); (true, true) }
            }
        }
        Lender | Parcel => {
            let owed = m.p.g.owed.len();
            if !m.uses(u8::from(other), 30.0) { return (false, false) }
            if m.p.g.owed.len() != owed + 1 { m.bad("nobody will come again") }
            m.p.waits(0.3);
            if what == Lender && !m.p.log.paid.iter().any(|(t, w)| *t == if other { 150 } else { 60 } && w == "A LOAN") { m.bad("no loan") }
            (true, what == Parcel && other)
        }
        TwoVoices => {
            m.until(50.0, "begun", |m| m.act() == Act::Begun, |p, e| { p.goes(e.at, 2.5); });
            if wrong { m.until(30.0, "over", |m| m.act() == Act::Over, |p, _| p.step(Input::default(), None)); return (false, true) }
            let owed = m.p.g.owed.len();
            if !m.uses(u8::from(other), 18.0) { return (false, false) }
            m.until(10.0, "over", |m| m.act() == Act::Over, |p, _| p.step(Input::default(), None));
            if m.p.g.owed.len() == owed { m.bad("nobody remembers it") }
            (true, true)
        }
        Wires => {
            m.until(50.0, "begun", |m| m.act() == Act::Begun, |p, e| { p.goes(e.at, 2.0); });
            let right = m.n(0) as u8;
            if !m.uses(if wrong { (right + 1) % 3 } else { right }, 25.0) { return (false, false) }
            if !wrong { return (true, true) }
            let (at, b) = (m.at(), m.p.log.blasts);
            if fate == 3 { m.p.waits(4.0); return (true, true) }
            let hurt = m.p.log.hurt;
            m.runs(at, 5.0);
            if m.p.log.blasts == b { m.bad("it does not go off") }
            if m.p.log.hurt > hurt && m.new_foes().is_empty() { m.bad("nobody can run from it") }
            (false, true)
        }
        TwoPlates => {
            m.p.walk_to(m.spot(0), 0.6, 30.0);
            m.p.hurries = true;
            let mut to = 1;
            for _ in 0..12 { if m.act() == Act::Over { break } let q = m.spot(to); m.until(9.0, "at a plate", |m| m.act() == Act::Over || m.p.far(q) < 1.0, |p, _| { p.goes(q, 0.8); }); to = 1 - to; for _ in 0..70 { m.p.step(Input::default(), None) } }
            m.p.hurries = false;
            if m.act() != Act::Over { m.bad("nobody alone can do it"); return (false, false) }
            if fate == 1 { (m.fights(), true) } else { (true, true) }
        }
        LanternWalk => {
            if !m.uses(0, 30.0) { return (false, false) }
            if wrong { let at = m.at(); m.runs(at, 6.0); m.until(40.0, "gone out", |m| m.act() == Act::Over, |p, _| p.step(Input::default(), None)); if m.p.log.pages.len() == m.pages { m.bad("no page") } return (false, false) }
            m.until(110.0, "there", |m| m.act() == Act::Over, |p, e| if p.far(e.at) > 4.0 { p.goes(e.at, 3.0); } else { p.waits(STEP) });
            let won = !m.p.log.said.iter().any(|s| s.starts_with("IT IS OUT"));
            if fate == 2 && won { m.p.waits(0.5); if !m.p.g.drops.iter().any(|d| xz(d.at - m.at()).length() < 6.0) && m.p.log.got.len() == m.wealth { m.bad("no ember") } }
            (won, won)
        }
        TenPaces => {
            m.p.peaceful = true;
            if !m.uses(0, 30.0) { return (false, false) }
            m.until(15.0, "far enough", |m| m.n(0) == 1, |p, e| { let w = xz(p.hero() - e.at).normalize_or(Vec2::X); let to = e.at + Vec3::new(w.x, 0.0, w.y) * 11.0; p.goes(to, 0.5); });
            if wrong && j.luck.is_multiple_of(2) { m.shoots(8.0, "shot too soon", |m| m.act() == Act::Over, |e| Some(e.at + Vec3::Y * 1.1)); m.p.peaceful = false; return (m.fights(), false) }
            m.shoots(9.0, "rung", |m| m.act() != Act::Begun, |_| None);
            if wrong { let hurt = m.p.log.hurt; m.until(4.0, "over", |m| m.act() == Act::Over, |p, _| p.step(Input::default(), None)); m.p.peaceful = false; m.p.waits(0.2); if fate != 1 && m.p.log.hurt == hurt { m.bad("too slow, and nothing") } return (false, fate == 1) }
            m.shoots(4.0, "over", |m| m.act() == Act::Over, |e| Some(e.at + Vec3::Y * 1.1));
            m.p.peaceful = false;
            let won = m.p.log.said.iter().any(|s| s.starts_with("AH. THERE") || s.starts_with("...IN THE HAT"));
            if !won { m.bad("nobody is as quick as that") }
            (won, true)
        }
        Stampede => {
            let (a, b) = (m.at(), m.spot(0));
            let way = xz(b - a).normalize_or(Vec2::X);
            let along = xz(m.p.hero() - a).dot(way).clamp(4.0, xz(b - a).length());
            let q = xz(a) + way * along + way.perp() * 5.5 * if xz(m.p.hero() - a).perp_dot(way) > 0.0 { -1.0 } else { 1.0 };
            let q = Vec3::new(q.x, m.p.g.places.ground(q.x, q.y), q.y);
            m.until(35.0, "gone by", |m| m.act() == Act::Over, |p, _| { p.goes(q, 0.8); });
            if fate == 1 { (m.fights(), true) } else { (true, true) }
        }
        Auction => {
            m.until(50.0, "begun", |m| m.act() == Act::Begun, |p, e| { p.goes(e.at, 2.0); });
            if wrong { m.until(40.0, "sold", |m| m.act() == Act::Over, |p, e| { p.goes(e.at, 2.0); }); return (false, false) }
            for _ in 0..12 { if m.act() == Act::Over { break }
                if !m.uses(0, 12.0) { return (false, false) } m.until(12.0, "answered", |m| m.act() == Act::Over || m.e().is_some_and(|e| e.who.is_none()), |p, _| p.step(Input::default(), None)); }
            if !m.p.log.said.iter().any(|s| s.starts_with("SOLD!") && !s.contains("NOT TO YOU")) { m.bad("never sold to one") }
            match fate { 1 => (m.fights(), true), 3 => { m.alone(); (true, true) } _ => (true, true) }
        }
        BehindYou => {
            m.p.peaceful = true;
            if other { // Never looked at.
                m.until(75.0, "at one's neck", |m| m.act() == Act::Over, |p, e| { let d = p.hero() * 2.0 - e.at; p.step(Input::default(), Some(Vec3::new(d.x, p.hero().y + 1.5, d.z))) });
            } else {
                m.until(70.0, "near", |m| m.act() != Act::Waits, |p, e| { let d = p.hero() * 2.0 - e.at; p.step(Input::default(), Some(Vec3::new(d.x, p.hero().y + 1.5, d.z))) });
                if m.act() == Act::Begun && !m.uses(0, 12.0) { m.p.peaceful = false; return (false, false) }
            }
            m.p.peaceful = false;
            match fate { 1 => (m.fights(), false), 3 => { m.alone(); (true, true) } _ => (true, true) }
        }
        LooseSky => {
            // Out of the rings, and else to the lever.
            let dodges = |p: &mut Player, e: &Encounter, to: Option<Vec3>| {
                let h = p.hero();
                let near = e.spots.iter().copied().min_by(|a, b| xz(*a - h).length().total_cmp(&xz(*b - h).length()));
                if let Some(r) = near && xz(r - h).length() < 3.4 { let w = xz(h - r).normalize_or(Vec2::X); let to = h + Vec3::new(w.x, 0.0, w.y) * 4.0; p.hurries = true; p.goes(to, 0.5); p.hurries = false } else if let Some(t) = to { p.goes(t, 1.4); } else { p.waits(STEP) }
            };
            m.until(50.0, "begun", |m| m.act() == Act::Begun, |p, e| { p.goes(e.at, 2.0); });
            let hurt = m.p.log.hurt;
            let id = m.id;
            if other { m.until(40.0, "blown out", |m| m.act() == Act::Over, |p, e| dodges(p, e, None)) } else {
                m.until(40.0, "switched off", |m| m.act() == Act::Over, |p, e| if p.g.prompt().is_some_and(|q| q.what == Thing::Meet(id, 0)) { let at = e.at + Vec3::Y; p.step(Input { tap: true, ..Input::default() }, Some(at)); p.step(Input::default(), Some(at)) } else { let near = p.far(e.at) < 2.0; let ring = e.spots.iter().any(|r| p.far(*r) < 3.0); if near && !ring { p.step(Input::default(), Some(e.at + Vec3::Y)) } else { dodges(p, e, Some(e.at)) } })
            };
            if m.p.log.hurt - hurt > 90.0 { m.bad(format!("nobody gets out of the rings: {:.0}", m.p.log.hurt - hurt)) }
            if fate == 2 && !other { m.p.waits(6.0) }
            (true, true)
        }
        WalkingHouse => {
            if wrong { let far = m.p.log.said.len(); m.p.hurries = true; m.until(40.0, "frightened", |m| m.n(0) > 0, |p, e| { p.goes(e.at, 2.0); }); m.p.hurries = false; m.until(40.0, "still again", |m| m.act() == Act::Over, |p, _| p.step(Input::default(), None)); let _ = far; return (false, false) }
            m.p.peaceful = true;
            m.until(60.0, "sitting", |m| m.act() == Act::Turns, |p, e| if p.far(e.at) > 11.0 { let run = p.far(e.at) > 20.0; let h = p.hero(); let d = xz(e.at - h).normalize_or(Vec2::X); let to = h + Vec3::new(d.x, 0.0, d.y) * if run { 8.0 } else { 3.0 }; p.goes(to, 0.5); } else { p.step(Input::default(), Some(e.at + Vec3::Y * 2.0)) });
            m.p.peaceful = false;
            if !m.uses(0, 22.0) { return (false, false) }
            if fate == 1 { (m.fights(), false) } else { (true, true) }
        }
        Bells => {
            m.until(50.0, "playing", |m| m.act() == Act::Begun, |p, e| { p.goes(e.at, 2.0); });
            if wrong {
                for _ in 0..2 { m.until(12.0, "waiting", |m| m.act() == Act::Turns, |p, _| p.step(Input::default(), None)); let Some(e) = m.e().cloned() else { break }; let k = (bell_of(&e, e.n[1]) + 1) % 4; if !m.uses(k as u8, 12.0) { return (false, false) } }
                if m.act() != Act::Over { m.bad("wrong twice, and it goes on") }
                return (m.fights(), false);
            }
            m.until(12.0, "waiting", |m| m.act() == Act::Turns, |p, _| p.step(Input::default(), None));
            for _ in 0..9 { if m.act() != Act::Turns { break } let Some(e) = m.e().cloned() else { break }; if !m.uses(bell_of(&e, e.n[1]) as u8, 12.0) { return (false, false) } }
            if m.act() != Act::Over { m.bad("given back, and nothing") }
            if fate == 2 { m.p.waits(8.0); return (true, false) }
            (true, true)
        }
        Cups => {
            let mut won = false;
            for round in 0..3 {
                if m.act() == Act::Over { break }
                let had = m.p.g.hero.life.bag.has(Stuff::Token);
                if !m.uses(0, 30.0) { return (false, false) }
                if round == 0 && m.p.g.hero.life.bag.has(Stuff::Token) > had - 20 + 5 { m.bad("it costs nothing") }
                m.until(20.0, "mixed", |m| m.act() == Act::Turns, |p, _| p.step(Input::default(), None));
                let Some(e) = m.e().cloned() else { break };
                let (first, all) = swaps(&e);
                let ball = all.iter().fold(first, |at, (a, b)| if at == *a { *b } else if at == *b { *a } else { at });
                let sleeve = fate == 1 && !wrong && !other || wrong && fate != 1;
                let k = if sleeve { 4 } else if wrong { (ball + 1) % 3 + 1 } else { ball + 1 };
                if !m.uses(k as u8, 15.0) { return (false, false) }
                if sleeve && wrong { return (m.fights(), false) }
                if sleeve { return (true, true) }
                won |= fate != 1 && !wrong;
                if round == 2 && m.act() != Act::Over { m.bad("more than three rounds") }
            }
            (won, won)
        }
        Funeral => {
            m.lamp(wrong);
            m.p.peaceful = true;
            if wrong { m.p.hurries = true; m.until(60.0, "angry", |m| m.act() == Act::Over, |p, e| { let a = p.g.steps as f32 / 60.0; let to = e.at + Vec3::new(a.sin(), 0.0, a.cos()) * 6.0; p.goes(to, 0.2); }); m.p.hurries = false; m.p.peaceful = false; return if m.p.log.said.iter().any(|s| s.starts_with("THEY PUT IT DOWN")) { (m.fights(), false) } else { (false, false) } }
            // Up to them, and then beside them.
            m.until(90.0, "carried there", |m| m.act() == Act::Over, |p, e| {
                let w = xz(p.hero() - e.at).normalize_or(Vec2::X);
                let to = e.at + e.vel * 1.2 + Vec3::new(w.x, 0.0, w.y) * 3.0;
                if p.far(e.at) > 9.0 { p.goes(to, 0.4); } else { let d = xz(to - p.hero()); let i = Input::default(); let look = Vec3::new(to.x + d.x * 5.0, p.hero().y + 1.5, to.z + d.y * 5.0); p.step(Input { go: Vec2::Y * if d.length() > 0.5 { 0.45 } else { 0.2 }, ..i }, Some(look)) }
            });
            m.p.peaceful = false;
            m.lamp(true);
            if m.p.log.said.iter().any(|s| s.starts_with("THEY SET IT DOWN")) { m.bad("walked with them, and it was not enough"); return (false, false) }
            match fate { 1 => { m.alone(); (true, true) } _ => (true, true) }
        }
        Giant => {
            let owed = m.p.g.owed.len();
            let patches = m.p.g.hero.life.bag.has(Stuff::Patch);
            if !m.uses(u8::from(other), 30.0) { return (false, false) }
            if !other && patches < m.p.g.hero.life.bag.has(Stuff::Patch) + 2 { m.bad("it took nothing") }
            if (!other || fate == 0) && m.p.g.owed.len() == owed { m.bad("it forgets") }
            if other && fate == 1 { (m.fights(), true) } else { (true, other) }
        }
        MovingVan => {
            let shoot = other;
            if shoot { m.p.peaceful = true; m.shoots(20.0, "stopped", |m| m.act() == Act::Over, |e| Some(e.at + Vec3::Y * 0.7)); m.p.peaceful = false } else {
                let (a, b) = (m.at(), m.spot(0));
                let way = xz(b - a).normalize_or(Vec2::X);
                let along = xz(m.p.hero() - a).dot(way).clamp(4.0, xz(b - a).length());
                let q = xz(a) + way * along + way.perp() * 5.0 * if xz(m.p.hero() - a).perp_dot(way) > 0.0 { -1.0 } else { 1.0 };
                let q = Vec3::new(q.x, m.p.g.places.ground(q.x, q.y), q.y);
                m.until(30.0, "gone by", |m| m.act() == Act::Over, |p, _| { p.goes(q, 0.8); });
            }
            if fate == 2 { (m.fights(), true) } else { (true, true) }
        }
        Wedding => {
            m.until(30.0, "told", |m| m.n(1) == 1, |p, e| { p.goes(e.at, 3.0); });
            if !m.uses(0, 60.0) { return (false, false) }
            let her = m.spot(1);
            for _ in 0..2 {
                m.until(90.0, "brought", |m| m.act() != Act::Begun, |p, e| if p.far(e.at) > 12.0 { p.step(Input::default(), Some(e.at + Vec3::Y)) } else { p.goes(her, 1.0); });
                if m.act() != Act::Turns { break }
                if wrong { m.until(20.0, "lost", |m| m.act() == Act::Over, |p, _| p.step(Input::default(), None)); return (false, false) }
                m.p.hurries = true;
                let caught = m.uses(0, 16.0);
                m.p.hurries = false;
                if !caught { return (false, false) }
            }
            if fate == 2 { (m.fights(), true) } else { (true, true) }
        }
        Sleepers => {
            m.p.peaceful = true;
            if wrong {
                m.lamp(true);
                let at = m.at();
                m.p.hurries = true;
                if fate == 2 { m.until(20.0, "winked at", |m| m.n(2) == 1 || m.act() == Act::Over, |p, e| { let a = p.g.steps as f32 / 40.0; let to = e.at + Vec3::new(a.sin(), 0.0, a.cos()) * 5.0; p.goes(to, 0.2); }); }
                m.until(30.0, "awake", |m| m.act() == Act::Over, |p, _| { let a = p.g.steps as f32 / 40.0; let to = at + Vec3::new(a.sin(), 0.0, a.cos()) * 5.0; p.goes(to, 0.2); });
                (m.p.hurries, m.p.peaceful) = (false, false);
                return (m.fights(), false);
            }
            m.until(30.0, "near", |m| m.p.far(m.at()) < 11.0, |p, e| { p.goes(e.at, 10.0); });
            m.lamp(false);
            let id = m.id;
            let took = m.until(60.0, "taken", |m| m.act() == Act::Over, |p, e| {
                let at = e.at + Vec3::Y * if p.far(e.at) < 2.0 { 0.8 } else { 1.2 };
                if p.g.prompt().is_some_and(|q| q.what == Thing::Meet(id, 0)) { p.step(Input { crouch: true, tap: true, ..Input::default() }, Some(at)); p.step(Input { crouch: true, ..Input::default() }, Some(at)); return }
                p.step(Input { crouch: true, go: Vec2::Y * if p.far(e.at) > 1.2 { 1.0 } else { 0.0 }, ..Input::default() }, Some(at));
            });
            m.p.peaceful = false;
            m.lamp(true);
            if took && m.p.log.said.iter().any(|s| s.starts_with("THEY ARE AWAKE")) && fate != 1 { m.bad("crept, in the dark, and woke them") }
            if fate == 1 { (m.fights(), true) } else { (took, true) }
        }
        Chairs => {
            if !m.uses(9, 30.0) { return (false, false) }
            m.p.peaceful = true;
            for _ in 0..4 {
                m.until(12.0, "stopped", |m| m.act() != Act::Begun, |p, e| { let a = p.g.steps as f32 / 70.0; let to = e.at + Vec3::new(a.sin(), 0.0, a.cos()) * 2.9; if p.far(e.at) > 5.0 { p.goes(to, 0.3); } else { let d = xz(to - p.hero()); p.step(Input { go: Vec2::Y * d.length().min(0.6), ..Input::default() }, Some(Vec3::new(to.x + d.x * 3.0, to.y + 1.0, to.z + d.y * 3.0))) } });
                if m.act() == Act::Over { break }
                if wrong { m.until(9.0, "out", |m| m.act() == Act::Over, |p, _| p.step(Input::default(), None)); m.p.peaceful = false; return (false, true) }
                // The nearest that is free.
                let id = m.id;
                let sat = m.p.catches(4.0, |g| { let e = g.encounters.iter().find(|e| e.id == id)?; g.handles(e).into_iter().min_by(|a, b| a.at.distance(g.hero.at).total_cmp(&b.at.distance(g.hero.at))).map(|h| (Thing::Meet(id, h.n), h.at)) });
                if sat.is_none() && m.act() == Act::Over { m.p.peaceful = false; return (false, true) }
                if sat.is_none() { m.bad("no chair for one who is quick"); m.p.peaceful = false; return (false, false) }
                m.until(9.0, "all sit", |m| m.act() != Act::Turns, |p, _| p.step(Input::default(), None));
            }
            m.p.peaceful = false;
            if fate == 1 { (m.fights(), true) } else { (true, true) }
        }
        BalloonMan => {
            m.p.peaceful = true;
            // One, a moment, another; and one more for whoever does not listen.
            let mut last = -1000_i64;
            let mut shots = 0;
            m.until(80.0, "down", |m| m.act() == Act::Over, |p, e| {
                let at = e.at + Vec3::Y * 2.9;
                let h = &p.g.hero;
                let now = p.g.steps as i64;
                let want = if wrong { 3 } else { 2 };
                if i32::from(e.n[0]) > shots { shots = i32::from(e.n[0]); last = now }
                if i32::from(e.n[0]) >= want || now - last < 45 { p.step(Input::default(), Some(at)); return }
                let off = h.dir().angle_between((at - h.eye()).normalize_or(Vec3::Y));
                let far = at.distance(h.eye());
                if !p.g.places.sees(h.eye(), at) || xz(at - h.at).length() > 40.0 { p.goes(Vec3::new(e.at.x, p.g.places.ground(e.at.x, e.at.z), e.at.z), 6.0); return }
                let empty = h.loaded() == 0 && h.arms.reload.is_none();
                p.step(Input { aim: true, fire: off < 0.5 / far && now % 6 == 0, fire_held: off < 0.5 / far && now % 6 == 0, reload: empty, ..Input::default() }, Some(at))
            });
            m.p.peaceful = false;
            if wrong { if m.n(0) < 3 { m.bad("he takes no third") } return (false, true) }
            if m.p.log.said.iter().any(|s| s.starts_with("OW. I SAID TWO")) { return (false, true) }
            if !m.p.log.said.iter().any(|s| s.starts_with("THAT'S IT")) { m.bad("he goes over unshot"); return (false, false) }
            match fate { 1 => { m.alone(); (true, true) } 2 => (m.fights(), true), _ => (true, true) }
        }
        AirMail => {
            m.p.peaceful = true;
            let b = m.p.log.blasts;
            m.shoots(40.0, "down", |m| m.act() == Act::Over, |e| (e.act == Act::Waits).then_some(e.at - Vec3::Y * 0.9));
            m.p.waits(0.2);
            m.p.peaceful = false;
            if !m.p.log.said.iter().any(|s| s == "TWANG.") { m.bad("it goes over unshot"); return (false, false) }
            match fate { 1 => { if m.p.log.blasts == b { m.bad("no bang") } (true, true) } 3 => (m.fights(), true), _ => (true, true) }
        }
        Searchlight => {
            m.until(50.0, "begun", |m| m.act() == Act::Begun, |p, e| { p.goes(e.at, 2.0); });
            if wrong {
                m.p.peaceful = true;
                m.until(60.0, "counted", |m| m.act() == Act::Over, |p, e| if p.far(e.at) > 8.0 { p.goes(e.at, 6.0); } else { p.step(Input::default(), Some(e.at)) });
                m.p.peaceful = false;
                return (m.fights(), false);
            }
            // Behind the light, and round with it, to the plug or straight to what is in the crate.
            let first = u8::from(other);
            let to = |e: &Encounter, p: &Player| {
                let d = xz(p.hero() - e.at);
                let mut off = (coldstart::sim::body::toward(d) - e.yaw).rem_euclid(std::f32::consts::TAU);
                if off > std::f32::consts::PI { off -= std::f32::consts::TAU }
                (off, d.length())
            };
            m.p.hurries = true;
            m.until(60.0, "at it", |m| m.act() == Act::Over || m.p.g.prompt().is_some_and(|q| q.what == Thing::Meet(m.id, first)), |p, e| {
                let (off, far) = to(e, p);
                let goal = if first == 0 { e.at } else { e.spots[0] };
                // It has just gone by, or it is a good way off.
                let safe = off < -0.35 && off > -1.4;
                if p.far(goal) < 1.5 { p.step(Input::default(), Some(goal + Vec3::Y)) } else if safe || far < 13.5 || far > 17.0 { p.goes(goal, 1.3); } else { let mut i = Input::default(); if far < 15.0 { i.go = Vec2::NEG_Y } p.step(i, Some(e.at)) }
            });
            m.p.hurries = false;
            if m.act() != Act::Over && !m.uses(first, 6.0) { m.p.peaceful = false; return (false, false) }
            if !other { m.p.waits(0.5); if !m.uses(1, 14.0) { m.p.peaceful = false; return (false, false) } }
            m.p.peaceful = false;
            if fate == 2 { m.alone(); (true, true) } else { (true, true) }
        }
        Shelter => {
            let roof = roof_near(&mut m.p);
            if !m.uses(0, 30.0) { return (false, false) }
            if wrong { m.until(150.0, "given up", |m| m.act() == Act::Over, |p, e| if p.far(e.at) < 60.0 { let w = xz(p.hero() - e.at).normalize_or(Vec2::X); let to = p.hero() + Vec3::new(w.x, 0.0, w.y) * 6.0; p.hurries = true; p.goes(to, 1.0); p.hurries = false } else { p.waits(STEP) }); return (false, false) }
            let Some(roof) = roof else { m.bad("no house anywhere near"); return (false, false) };
            let owed = m.p.g.owed.len();
            m.until(140.0, "under a roof", |m| m.act() == Act::Over, |p, _| { p.goes(roof, 0.6); });
            if m.p.log.pages.len() > m.pages { m.bad("they gave up on the way") }
            if m.p.g.owed.len() == owed { m.bad("they will not come again") }
            (true, true)
        }
        Liars => {
            m.until(50.0, "talking", |m| m.n(0) == 1, |p, e| { p.goes(e.at, 4.0); });
            m.p.waits(10.0);
            let Some(e) = m.e().cloned() else { return (false, false) };
            for n in 0..3 { let s = liar_says(&e, n).0; if !m.p.log.said.iter().any(|w| w.ends_with(s)) { m.bad(format!("head {n} says nothing")) } }
            let right = liar_says(&e, 0).1;
            if !m.uses(if wrong { (right + 1) % 3 } else { right }, 20.0) { return (false, false) }
            if wrong { (m.fights(), true) } else { (true, true) }
        }
        Rival => {
            m.until(50.0, "met", |m| m.act() == Act::Begun, |p, e| { p.goes(e.at, 2.0); });
            let ids = m.e().map(|e| e.foes.clone()).unwrap_or_default();
            let times = m.n(2);
            let owed = m.p.g.owed.len();
            for _ in 0..60 * 150 {
                if m.act() == Act::Over || m.p.log.died > 0 { break }
                let mut i = Input::default();
                let Some(t) = m.p.g.foes.iter().position(|f| ids.contains(&f.id) && f.alive()) else { m.p.waits(STEP); continue };
                let f = &m.p.g.foes[t];
                if m.p.alive() && m.p.g.places.sees(m.p.g.hero.eye(), f.middle()) && m.p.far(f.at) < 34.0 { let look = m.p.fights(t, &mut i); m.p.step(i, Some(look)) } else { let at = f.at; m.p.goes(at, 2.0); }
            }
            if m.act() != Act::Over { m.bad("not beaten in two and a half minutes") }
            m.p.waits(0.3);
            if times + 1 >= 3 { m.alone() } else if m.p.g.owed.len() == owed && !m.p.log.said.iter().any(|s| s.starts_with("THE NOTEBOOK")) { m.bad("they will not come again") }
            (true, true)
        }
        UnderIce => {
            m.until(25.0, "following", |m| m.act() == Act::Begun, |p, e| { p.goes(e.at, 2.0); });
            m.until(25.0, "under one", |m| m.p.far(m.at()) < 2.2, |p, _| p.step(Input::default(), None));
            if !m.uses(0, 12.0) { return (false, false) }
            match fate { 1 => (m.fights(), false), 2 => { m.alone(); (true, true) } _ => (true, true) }
        }
        YourFace => {
            let owed = m.p.g.owed.len();
            if !m.uses(u8::from(other), 30.0) { return (false, false) }
            if other { if m.p.g.owed.len() == owed { m.bad("nobody will come for it") } return (true, true) }
            match fate { 1 => (m.fights(), false), 2 => { m.p.waits(0.2); if m.p.log.pages.len() == m.pages { m.bad("no page") } (true, false) } _ => (true, true) }
        }
        CallsAgain => {
            let why = m.e().map(why).unwrap_or(Later::Loan);
            m.until(60.0, "come up", |m| m.act() != Act::Waits, |p, _| p.waits(STEP));
            if matches!(why, Later::GiantBrother | Later::Hunters) { return (m.fights(), false) }
            let many = m.e().map_or(0, |e| m.p.g.handles(e).len());
            if other && many < 2 { m.until(40.0, "answered", |m| m.act() == Act::Over, |p, _| p.waits(STEP)); } else if !m.uses(u8::from(other), 25.0) { return (false, false) }
            let last = m.p.log.said.last().cloned().unwrap_or_default();
            match (why, other) {
                (Later::Loan, false) => (true, true),
                (Later::Loan, true) => if m.p.g.owed.is_empty() { (m.fights(), false) } else { (true, false) },
                (Later::ParcelOpened, false) => { m.p.waits(0.2); if m.p.log.pages.len() == m.pages { m.bad("no page") } (true, false) }
                (Later::ParcelKept | Later::ParcelOpened, true) => (m.fights(), false),
                (Later::GiantFriend, _) => { m.alone(); (true, true) }
                (Later::Robber, _) if last.starts_with("I TOLD MY") => (m.fights(), false),
                (Later::Guest, _) if last.starts_with("THEY GAVE ME") => (m.fights(), false),
                _ => (true, true),
            }
        }
        Blown => {
            m.p.hurries = true;
            let quests = m.p.g.quests.len();
            let ok = m.uses(0, 18.0);
            m.p.hurries = false;
            m.p.waits(0.3);
            match fate { 1 => { if ok && m.p.log.pages.len() == m.pages { m.bad("no letter") } (ok, false) } 3 if m.p.g.quests.len() > quests => (ok, false), _ => (ok, true) }
        }
        PasserBy => {
            let said = m.p.log.said.len();
            if !m.uses(0, 25.0) { return (false, false) }
            m.p.waits(0.2);
            if m.p.log.said.len() == said { m.bad("no answer") }
            (true, fate == 2)
        }
        Trail => {
            let at = m.at();
            m.until(40.0, "at its end", |m| m.act() == Act::Over, |p, e| {
                let h = p.hero();
                let next = p.g.drops.iter().filter(|d| xz(d.at - at).length() < 20.0 && d.age < 1.0e6).min_by(|a, b| a.at.distance(h).total_cmp(&b.at.distance(h))).map(|d| d.at);
                p.goes(next.unwrap_or(e.at), 0.3);
            });
            if m.p.log.got.len() < m.wealth + 4 { m.bad("hardly any tokens on the way") }
            if fate == 1 { (m.fights(), true) } else { (true, true) }
        }
        Falling => { let n = m.p.g.drops.len(); m.p.waits(9.0); if m.p.g.drops.len() == n && fate == 1 && m.p.log.got.len() == m.wealth { m.bad("nothing comes down") } (true, fate == 1) }
        Cat => {
            if !m.uses(0, 30.0) { return (false, false) }
            m.p.waits(0.3);
            m.until(70.0, "gone home", |m| m.act() == Act::Over || m.e().is_none(), |p, _| p.waits(STEP));
            (true, fate < 2)
        }
    }
}

fn plays(j: &Job) -> Played {
    let f = j.what.facts();
    let road = matches!(f.place, Where::Road(_));
    let mut begins = in_land(SEED, j.land, road);
    let mut clock = HOURS[j.hour];
    if f.when == When::BeforeTheSiren { clock = HOURS[1] }
    if f.when == When::Light { clock = HOURS[0] }
    if f.when == When::Dark { clock = HOURS[2] }
    if f.place == Where::Ice { let mut q = Player::at(SEED, clock, begins, 1); if let Some(at) = ice_near(&mut q) { begins = at } q.leaves(); }
    let mut p = Player::at(SEED, clock, begins, j.luck);
    if matches!(j.what, Meeting::Auction | Meeting::CallsAgain) { p.g.hero.life.bag.put(heap(Stuff::Token, PURSE)); }
    // Nothing else comes meanwhile, or it would be of that one that is told here.
    p.waits(0.5);
    let from = p.g.steps;
    let done = |m: Meets, end, rewarded| {
        let Meets { p, mut trouble, .. } = m;
        let seconds = (p.g.steps - from) as f32 * STEP;
        if std::env::var("JOB").is_ok() { p.map(p.hero(), 24) }
        let log = p.leaves();
        trouble.extend(log.trouble);
        let last = log.said.last().cloned().unwrap_or_default();
        Played { job: *j, end, rewarded, seconds, last, trouble }
    };
    let mut m = Meets { looks: None, p, id: 0, fate: j.fate, trouble: Vec::new(), wealth: 0, foes: Vec::new(), friends: 0, paid: 0, pages: 0, at: begins };
    let mut id = None;
    // One walks, and it comes; where there is no room for it, a little further on.
    if let Some(why) = j.why { let day = m.p.g.day(); m.p.g.owed.push(Owed { why, day, many: match why { Later::Loan => 215, _ => u16::from(j.fate) }, times: match why { Later::Loan | Later::Rival => j.fate, _ => 0 }, name: "PIPPA RUST".into() }) }
    for n in 0..60 {
        m.p.log = Default::default();
        id = if j.why.is_some() { let had = m.p.g.encounters.len(); m.p.g.somebody_calls_again().then(|| m.p.g.encounters[had].id) } else { m.p.g.comes_ones_way(j.what, Some(j.fate)) };
        if id.is_some() { break }
        let a = n as f32 * 0.7;
        let to = begins + Vec3::new(a.cos(), 0.0, a.sin()) * n as f32;
        for _ in 0..40 { m.p.goes(to, 1.0); }
    }
    let Some(id) = id else { m.bad("no room for it anywhere here"); return done(m, End::Broken, false) };
    m.id = id;
    m.at = m.at();
    m.foes = m.p.g.foes.iter().map(|f| f.id).collect();
    m.friends = m.p.g.foes.iter().filter(|f| f.side == Side::Friend).count();
    (m.wealth, m.paid, m.pages) = (m.p.log.got.len(), m.p.log.paid.len(), m.p.log.pages.len());
    m.p.step(Input::default(), None);
    if !m.p.log.said.iter().any(|s| f.calls.contains(&s.as_str())) { m.bad("no call") }
    if j.manner == Manner::Ignores {
        // Looked at from where one stands, and never gone to.
        for _ in 0..500 { if m.e().is_none() || m.p.log.died > 0 { break } m.p.waits(1.0) }
        if m.e().is_some() { let e = m.e().map(|e| (e.act, e.age, e.at)); m.bad(format!("it never ends: {e:?}")) }
        let end = if m.p.log.died > 0 { End::Died } else { End::Left };
        return done(m, end, false);
    }
    if j.manner == Manner::Leaves {
        let id = m.id;
        // Something of it is begun first, if there is anything.
        for _ in 0..60 * 20 { let Some(e) = m.e().cloned() else { break }; if e.act != Act::Waits || m.p.log.died > 0 { break } let h = m.p.g.handles(&e).into_iter().next(); match h { Some(h) if m.p.g.prompt().is_some_and(|q| q.what == Thing::Meet(id, h.n)) => { m.p.step(Input { tap: true, ..Input::default() }, Some(h.at)); m.p.step(Input::default(), None) } _ => { m.p.goes(e.at, 1.4); } } }
        let at = m.at();
        for _ in 0..6 { m.runs(at, 5.0); }
        for _ in 0..450 { if m.e().is_none() || m.p.log.died > 0 { break } m.p.waits(1.0) }
        if m.e().is_some() { let e = m.e().map(|e| (e.act, e.age, e.at)); m.bad(format!("left, and it never ends: {e:?}")) }
        let end = if m.p.log.died > 0 { End::Died } else { End::Left };
        return done(m, end, false);
    }
    let (won, pays) = acts(&mut m, j);
    let mut rewarded = false;
    if m.p.log.died == 0 && pays && m.trouble.is_empty() {
        m.p.waits(0.5);
        let at = m.looks.unwrap_or(m.at());
        let left = m.p.gathers(at, NEAR_BY, 60.0);
        rewarded = m.p.log.got.len() > m.wealth || !m.p.log.paid.is_empty() && m.p.log.paid.len() > m.paid && m.p.log.paid.last().is_some_and(|p| p.0 > 0);
        if std::env::var("JOB").is_ok() && !left.is_empty() { let at = m.p.g.drops.iter().map(|d| d.at).next().unwrap_or(m.p.hero()); m.p.map(at, 24) }
        if !rewarded { let drops = m.p.g.drops.len(); m.bad(format!("nothing in the bag for it, {drops} things lie about, out of reach: {left:?}")) } else if !left.is_empty() { m.bad(format!("out of reach: {left:?}")) }
    }
    // And then there is nothing left of it.
    for _ in 0..120 { if m.e().is_none() || m.p.log.died > 0 { break } m.p.waits(1.0) }
    if m.e().is_some() { let e = m.e().map(|e| (e.act, e.age, e.n)); m.bad(format!("it stays: {e:?}")) }
    if m.p.log.cues.iter().all(|c| matches!(c, Cue::StepHard | Cue::StepWood | Cue::StepSoft)) { m.bad("nothing was heard") }
    let end = if m.p.log.died > 0 { End::Died } else if !m.trouble.is_empty() { End::Broken } else if won { End::Won } else { End::Lost };
    done(m, end, rewarded)
}

fn all(jobs: &[Job]) -> Vec<Played> {
    let (next, out) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get()) {
        std::thread::Builder::new().stack_size(8 << 20).spawn_scoped(s, || while let Some(j) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
            let p = std::panic::catch_unwind(|| plays(j)).unwrap_or(Played { job: *j, end: End::Broken, rewarded: false, seconds: 0.0, last: String::new(), trouble: vec!["PANIC".into()] });
            if std::env::var("AS_IT_GOES").is_ok() { tells(&p) }
            out.lock().unwrap().push(p);
        }).unwrap();
    });
    let mut all = out.into_inner().unwrap();
    all.sort_by_key(|p| (p.job.what as usize, p.job.manner, p.job.fate, p.job.luck));
    all
}

const WHYS: [(Later, u8); 14] = [(Later::Loan, 0), (Later::Loan, 1), (Later::ParcelKept, 0), (Later::ParcelKept, 1), (Later::ParcelOpened, 0), (Later::Grateful, 0), (Later::Robber, 0), (Later::GiantFriend, 0), (Later::GiantBrother, 0), (Later::Rival, 1), (Later::Rival, 2), (Later::Guest, 0), (Later::Guest, 1), (Later::Hunters, 0)];

/// Each of them in each manner and fate it has, in one land and at one hour or in all.
fn jobs(times: u64, only: Option<&str>, manner: Option<Manner>) -> Vec<Job> {
    let mut jobs = Vec::new();
    for what in Meeting::ALL.into_iter().filter(|m| only.is_none_or(|o| format!("{m:?}") == o)) {
        let ways: Vec<(u8, Option<Later>)> = if what == Meeting::CallsAgain { WHYS.iter().map(|(w, f)| (*f, Some(*w))).collect() } else { (0..what.facts().fates).map(|f| (f, None)).collect() };
        for (n, (fate, why)) in ways.into_iter().enumerate() { for m in MANNERS.into_iter().filter(|m| has(what, *m) && manner.is_none_or(|o| o == *m)) {
            // What is not touched ends alike, whatever it would have been.
            if m == Manner::Ignores && n > 0 && what != Meeting::CallsAgain { continue }
            for k in 0..times { let salt = what as u64 * 5 + n as u64 * 3 + m as u64 + k * 7; jobs.push(Job { what: if why == Some(Later::Rival) { Meeting::Rival } else { what }, fate, manner: if why == Some(Later::Rival) && m == Manner::Other { continue } else { m }, land: LANDS[(salt % 10) as usize], hour: ((salt / 2 + k) % 3) as usize, luck: 1 + k * 101 + salt, why }) }
        } }
    }
    jobs
}

fn table(all: &[Played]) {
    let mut rows: BTreeMap<&str, Vec<&Played>> = BTreeMap::new();
    for p in all { rows.entry(p.job.what.facts().name).or_default().push(p) }
    println!("{:<26} {:>5} {:>4} {:>4} {:>4} {:>4} {:>6} {:>7}  TROUBLE", "NAME", "FATES", "WON", "LOST", "LEFT", "DIED", "BROKEN", "REWARD");
    for (n, r) in rows {
        let many = |e: End| r.iter().filter(|p| p.end == e).count();
        let seen: std::collections::BTreeSet<_> = r.iter().filter(|p| matches!(p.end, End::Won | End::Lost)).map(|p| (p.job.fate, p.job.why.map(|w| w as u8))).collect();
        println!("{n:<26} {:>2}/{:<2} {:>4} {:>4} {:>4} {:>4} {:>6} {:>7}  {}", seen.len(), if r[0].job.what == Meeting::CallsAgain { 12 } else { r[0].job.what.facts().fates as usize }, many(End::Won), many(End::Lost), many(End::Left), many(End::Died), many(End::Broken), r.iter().filter(|p| p.rewarded).count(), r.iter().filter(|p| !p.trouble.is_empty()).count());
    }
    all.iter().for_each(tells);
}

fn tells(p: &Played) {
    if !p.trouble.is_empty() || std::env::var("SHOWS").is_ok() { let j = &p.job; println!("  ! {:?};{};{:?};{:?};{};{};{} {:?} {:.0} s \"{}\": {}", j.what, j.fate, j.manner, j.land, j.hour, j.luck, j.why.map_or("-".into(), |w| format!("{w:?}")), p.end, p.seconds, p.last, p.trouble.join("; ")) }
}

/// So many of them may have to be tried twice.
const MAY_FAIL: usize = 4;

/// Each of them once from beginning to end, as those do who go along with it.
#[test]
fn every_meeting_can_be_played_to_its_end() {
    let mut had = std::collections::HashSet::new();
    let some: Vec<Job> = jobs(1, None, Some(Manner::Plays)).into_iter().filter(|j| had.insert(j.what as u8)).collect();
    let mut done = all(&some);
    table(&done);
    assert_eq!(done.len(), Meeting::MANY);
    // Whoever plays badly once, chased by half the town, may try again somewhere else. Twice is a fault of the game.
    let again: Vec<Job> = done.iter().filter(|p| !p.trouble.is_empty()).map(|p| Job { luck: p.job.luck + 500, land: Land::Farms, ..p.job }).collect();
    assert!(again.len() <= MAY_FAIL, "too many of them");
    if !again.is_empty() { done = all(&again); table(&done) }
    assert!(done.iter().all(|p| p.trouble.is_empty()), "see the list above");
}

#[test]
#[ignore = "all of it: a list of what goes wrong"]
fn everything() {
    let env = |n: &str| std::env::var(n).ok();
    let manner = |s: &str| MANNERS.into_iter().find(|m| format!("{m:?}") == s);
    // `JOB=what;fate;manner;land;hour;luck;why`: one of them, as it stands in the list.
    if let Some(j) = env("JOB") {
        let w: Vec<&str> = j.split(';').collect();
        let job = Job { what: Meeting::ALL.into_iter().find(|m| format!("{m:?}") == w[0]).expect("its name"), fate: w[1].parse().unwrap(), manner: manner(w[2]).expect("a manner"), land: LANDS.into_iter().find(|l| format!("{l:?}") == w[3]).expect("a land"), hour: w[4].parse().unwrap(), luck: w[5].parse().unwrap(), why: WHYS.iter().map(|y| y.0).find(|y| w.get(6).is_some_and(|w| *w == format!("{y:?}"))) };
        println!("{:#?}", plays(&job));
        return;
    }
    let t = std::time::Instant::now();
    let jobs = jobs(env("TIMES").and_then(|t| t.parse().ok()).unwrap_or(1), env("WHAT").as_deref(), env("MANNER").and_then(|m| manner(&m)));
    let done = all(&jobs);
    table(&done);
    println!("{} played in {:?}", done.len(), t.elapsed());
}
