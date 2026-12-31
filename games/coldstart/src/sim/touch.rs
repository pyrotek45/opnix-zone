//! Laying a hand on things: what the lines of [`crate::data::touch`] do. Whoever keeps the world decides
//! and tells everybody, so that a lamp that is lit is lit for all; whoever sits somewhere sits by
//! themself. Nothing here stays for ever, and nothing pays twice.

use super::{
    bag::Item,
    body::{Input, flat, xz},
    game::{Ask, EMOTES_FROM, Emote, Game, News, RIDES, Tell, Who},
    loot::Loot,
    places::Places,
    shows::{RINGING, is_phone},
    world::{CHUNK, chunk_of},
};
use crate::data::{
    blades::BladeKind,
    cues::Cue,
    secrets::Secret,
    shows::channels,
    stuff::{Heap, Stuff, heap},
    touch::{ANSWERS, Does, Drawn, MENDED, Moves, Touchy, WORDS},
    touch_shapes::pivot,
};
use glam::{IVec2, Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, f32::consts::PI};

/// Something in a chunk that can be touched.
#[derive(Clone, Copy, Debug)]
pub struct Touch {
    pub what: Touchy,
    /// What it stands on, or the foot of the wall it hangs on; its front is to +z, turned by `yaw`.
    pub foot: Vec3,
    pub yaw: f32,
    /// Which of its looks it has.
    pub look: u32,
    /// The secret it belongs to, and which part of that it is.
    pub part: Option<(Secret, u8)>,
    /// It is one more place at something that is there already.
    pub twin: bool,
    /// It is the handle of a find, of that number in its chunk: what it says and gives is told there.
    pub find: Option<u8>,
}

/// The part of a secret that tells the hint.
pub const HINT: u8 = 255;

impl Touch {
    /// Where one looks to use it.
    pub fn aim(&self) -> Vec3 {
        let r = self.what.row();
        self.foot + Quat::from_rotation_y(self.yaw) * Vec3::new(0.0, r.high, r.ahead)
    }
    /// A place beside it, given as it sees it.
    pub fn out(&self, p: Vec3) -> Vec3 { self.foot + Quat::from_rotation_y(self.yaw) * p }
}

/// Which one: the chunk it is in, and its number there.
pub type Spot = (IVec2, u16);

/// How something is, that is not as it was made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub on: bool,
    /// It is in pieces, picked, or lies on its side.
    pub broken: bool,
    /// Quarter turns, or how often it was shaken.
    pub turn: u8,
    /// Seconds since it was last touched, and until it is as it was.
    pub t: f32,
    pub left: f32,
    /// How far it has rolled from where it stood, and how fast it still goes.
    pub off: Vec3,
    pub vel: Vec3,
    pub by: Who,
}

impl State {
    /// All of it is a number.
    pub fn is_sound(&self) -> bool { self.t.is_finite() && self.left.is_finite() && self.off.is_finite() && self.vel.is_finite() }
}

/// What is done with it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum How {
    Tap,
    /// The second thing there is to do with it.
    Other,
    /// It is shot at, struck, or something goes off beside it.
    Struck,
    /// Whoever sat on it gets up.
    Rises,
    /// So many seconds of sitting there.
    Sat(u16),
    /// A number that was dialled or set.
    Number(u16),
    /// A word from each of [`WORDS`].
    Words([u8; 3]),
    /// One of four notes.
    Note(u8),
    /// Points, in a game on it.
    Score(u16),
    /// It is as it was again; or it lies still.
    Ends,
    Rests,
}

/// A sentence somebody left somewhere.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Written {
    pub at: Spot,
    pub words: [u8; 3],
    pub by: String,
    pub day: u32,
}
impl Written {
    /// It, as it is read.
    pub fn read(&self) -> String { format!("{} ({})", sentence(self.words), self.by) }
}

/// The words of a sentence from [`WORDS`].
pub fn sentence(w: [u8; 3]) -> String {
    (0..3).map(|i| WORDS[i][usize::from(w[i]) % WORDS[i].len()]).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ")
}

/// What all of them know of it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Shared {
    /// The secrets that are found, by number, and on which day.
    pub found: Vec<(u8, u32)>,
    pub walls: Vec<Written>,
    /// Who was best at each of the machines, and with how much. Nobody yet: ALMA.
    pub best: Vec<(String, u16)>,
}

/// What is kept of all this with the world.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Kept {
    pub shared: Shared,
    /// What has given what it had: and on which day, for what grows again.
    pub spent: Vec<(Spot, u32)>,
    /// How far a secret has got that takes days: how often, and when last.
    pub marks: Vec<((IVec2, u8), u8, u32)>,
}

/// Somebody sits on something.
#[derive(Clone, Copy, Debug)]
pub struct Perch {
    pub spot: Spot,
    pub what: Touchy,
    /// Where they stood before.
    pub from: Vec3,
    pub t: f32,
}

/// Something that wants more than one press: a number, notes, words or a game.
#[derive(Clone, Debug)]
pub enum Fiddle {
    /// Figures, one after another.
    Digits { spot: Spot, put: Vec<u8>, need: usize, digit: u8 },
    Notes { spot: Spot, played: Vec<u8> },
    Words { spot: Spot, picks: [u8; 3], row: usize },
    Plays { spot: Spot, round: super::arcade::Round },
}

/// Metres within which something can be touched, struck by a shot, and cheered by.
const REACH: f32 = 2.6;
const CHEERS: f32 = 12.0;
/// How far one can be from it, with a line that lags.
const LAG: f32 = 16.0;
/// Whoever stands as near as this sees it: nothing is put back meanwhile.
const WATCHED: f32 = 34.0;
/// Seconds between two touches of the same thing.
const APART: f32 = 0.12;
/// Metres a second something goes that is kicked, and one that is only pushed.
const KICKED: f32 = 8.0;
const PUSHED: f32 = 3.6;
/// Slower than this it lies still.
const STILL: f32 = 0.12;
const FALLS: f32 = 16.0;
/// How many a machine has, how often it keeps the tokens, and how often it falls on whoever shakes it.
const STOCK: u8 = 4;
const KEEPS_TOKENS: f32 = 0.12;
const TOPPLES: f32 = 0.35;
/// What it costs.
pub const PRICE: u16 = 2;
/// What being fallen on hurts.
const CRUSHES: f32 = 9.0;
/// How many walls are remembered, and how many things that have given.
const WALLS: usize = 60;
const SPENT: usize = 4000;
/// How often something small is found under what is looked under.
const LUCK: f32 = 0.4;
/// What a gas bottle does, how far, and a chandelier.
const BOTTLE: (f32, f32) = (4.6, 55.0);
const LUSTRE: (f32, f32) = (1.6, 26.0);
/// How near water puts out what burns.
const WETS: f32 = 5.0;
/// Seconds it takes until one has gone down a slide, up the ladder included.
const SLIDES: f32 = 2.2;
const CLIMBS: f32 = 0.9;
/// How far from the middle of a sofa each of the two sits on it (m).
pub const HALF_SOFA: f32 = 0.42;
/// How much lower the eyes of somebody are who sits.
pub const SITS_LOW: f32 = 0.42;
/// Seconds a direction is held until it counts again.
const REPEATS: f32 = 0.22;
/// Notes that are kept in mind, and after how many it is somebody else's tune.
const TUNE: usize = 12;
/// Secret sitting is told of at these seconds.
pub const SITTING: u16 = 41;
/// The one to beat.
pub const RECORD: [(&str, u16); 2] = [("ALMA", 9), ("ALMA", 41)];

/// Where somebody sits on it: seen from its foot, and how much higher than a chair.
fn seat(what: Touchy) -> Vec3 {
    match what {
        Touchy::Toilet => Vec3::new(0.0, -0.02, 0.08), Touchy::Sofa => Vec3::new(0.0, -0.04, 0.12), Touchy::Bench => Vec3::new(0.0, 0.0, 0.05), Touchy::Tub => Vec3::new(0.0, -0.24, 0.0), Touchy::Hay => Vec3::new(0.0, 0.5, 0.0), Touchy::Log => Vec3::new(0.0, -0.06, 0.0), Touchy::Stump => Vec3::new(0.0, -0.04, 0.0),
        _ => Vec3::ZERO,
    }
}

/// How a swing hangs, so many seconds after somebody got on.
pub fn swings(t: f32) -> f32 { (t * 1.95).sin() * 0.62 * (t / 5.0).min(1.0) }
/// How a see-saw lies: toward whoever sits on it, or to and fro when both ends are taken.
pub fn tilts(one: bool, other: bool, clock: f64) -> f32 {
    match (one, other) { (true, true) => (clock as f32 * 1.7).sin() * 0.24, (true, false) => 0.24, (false, true) => -0.24, _ => 0.1 }
}
/// How far down a slide somebody is, as it sees it.
fn slides(t: f32) -> Vec3 {
    if t < CLIMBS { let k = t / CLIMBS; Vec3::new(0.0, 1.1 * k, -1.4 + 0.6 * k) } else { let k = ((t - CLIMBS) / (SLIDES - CLIMBS)).clamp(0.0, 1.0).powf(1.5); Vec3::new(0.0, 1.1 - 1.36 * k, -0.8 + 2.4 * k) }
}

/// How quickly it comes to rest, a second, and how thick it is.
fn rolls(what: Touchy) -> (f32, f32) {
    match what { Touchy::Ball => (0.75, 0.13), Touchy::Tyre => (0.55, 0.2), Touchy::Barrel => (0.9, 0.3), Touchy::Trolley => (1.2, 0.3), Touchy::Can => (1.9, 0.07), _ => (2.4, 0.15) }
}

/// Moves what rolls, for a moment. Whether it has come to rest.
pub fn roll(places: &Places, foot: Vec3, what: Touchy, s: &mut State, dt: f32) -> bool {
    let (drag, wide) = rolls(what);
    let at = foot + s.off;
    let (mut p, hit) = places.walk(at, xz(s.vel) * dt, wide, wide * 1.6, 0.22);
    if hit.is_some() {
        // Off a wall, on whichever side of it that is.
        if (p.x - at.x).abs() < (s.vel.x * dt).abs() * 0.5 { s.vel.x *= -0.55 }
        if (p.z - at.z).abs() < (s.vel.z * dt).abs() * 0.5 { s.vel.z *= -0.55 }
    }
    let floor = places.support(p, wide * 0.6, 0.24);
    s.vel.y -= FALLS * dt;
    p.y += s.vel.y * dt;
    if p.y <= floor { p.y = floor; s.vel.y = if s.vel.y < -2.0 && matches!(what, Touchy::Ball | Touchy::Can | Touchy::Tyre) { s.vel.y * -0.45 } else { 0.0 } }
    let slows = (-drag * dt).exp();
    (s.vel.x, s.vel.z) = (s.vel.x * slows, s.vel.z * slows);
    s.off = p - foot;
    xz(s.vel).length() < STILL && s.vel.y == 0.0
}

impl Game {
    // ---- What is there ----

    /// The one of that number, if the land there is made.
    pub fn touch(&self, s: Spot) -> Option<Touch> {
        self.places.made.get(&s.0)?.touches.get(usize::from(s.1)).copied()
    }
    /// How it is.
    pub fn touch_state(&self, s: Spot) -> State { self.touches.get(&s).copied().unwrap_or_default() }
    /// Where it is looked at now: it may have rolled.
    pub fn touch_at(&self, s: Spot, t: &Touch) -> Vec3 { t.aim() + self.touches.get(&s).map_or(Vec3::ZERO, |s| s.off) }
    /// All of them within so many metres: which, and what.
    pub fn touches_near(&self, at: Vec3, metres: f32) -> Vec<(Spot, Touch)> {
        let (lo, hi) = (chunk_of(at - Vec3::new(metres, 0.0, metres)), chunk_of(at + Vec3::new(metres, 0.0, metres)));
        let mut all = Vec::new();
        for x in lo.x..=hi.x { for z in lo.y..=hi.y {
            let c = IVec2::new(x, z);
            let Some(k) = self.places.made.get(&c) else { continue };
            all.extend(k.touches.iter().enumerate().map(|(n, t)| ((c, n as u16), *t)).filter(|(s, t)| self.touch_at(*s, t).distance(at) < metres));
        } }
        all
    }
    /// Nobody is after one: there is time for such things.
    pub(super) fn at_leisure(&self) -> bool {
        let at = self.hero.at;
        !self.foes.iter().any(|f| f.wild() && f.alive() && f.hunts() && f.at.distance(at) < 14.0)
    }
    /// What the button would do to it, and the second one.
    pub(super) fn touch_words(&self, s: Spot, t: &Touch) -> Option<(String, Option<String>)> {
        if let Some(n) = t.find { return self.find_words(s.0, n).map(|w| (w, None)) }
        let (r, now) = (t.what.row(), self.touches.get(&s));
        if r.tap.is_empty() || now.is_some_and(|n| n.broken) { return None }
        // Taken by another.
        if r.does == Does::Sits && now.is_some_and(|n| n.on && n.by != self.me) { return None }
        // It rings, or somebody talks on it.
        if is_phone(t.what) && let Some(n) = now.filter(|n| n.on) { return Some((if n.turn == RINGING { "ANSWER IT" } else { "HANG UP" }.into(), None)) }
        // First what is in it, then what it is.
        if r.drawn == Drawn::Already && let Some(k) = self.places.made.get(&s.0) {
            let at = t.aim();
            if k.holds.iter().enumerate().any(|(n, h)| h.at.distance(at) < 0.9 && self.can_open(s.0, n as u16)) { return None }
        }
        let tap = if now.is_some_and(|n| n.on) && !r.again.is_empty() { r.again } else { r.tap };
        let other = (!r.other.is_empty() && !(r.others == Does::Channel && !now.is_some_and(|n| n.on)) && !(r.others == Does::Siphons && self.is_spent(s, None))).then(|| r.other.to_string());
        Some((tap.into(), other))
    }

    // ---- What one's own hands do ----

    /// The button.
    pub(super) fn touch_tap(&mut self, s: Spot) {
        let Some(t) = self.touch(s) else { return };
        if let Some(n) = t.find { self.uses_find(s, n); return }
        match t.what.row().does {
            Does::Sits => self.sits_on(s, &t),
            Does::Sells => {
                if self.touch_state(s).turn >= STOCK { self.toast("SOLD OUT. IT LOOKS PLEASED."); self.cue(Cue::Deny); return }
                let price = [heap(Stuff::Token, PRICE)];
                if !self.hero.life.bag.pay(&price) { self.lack(&price); return }
                self.lays_hand(s, How::Tap);
            }
            Does::Cracks | Does::Dials | Does::Keys | Does::Plays | Does::Writes => self.fiddles(s, t.what.row().does),
            Does::Throws => self.begin(super::deeds::Doing::Darts(s)),
            Does::Pots => self.begin(super::deeds::Doing::Pool(s)),
            _ => self.lays_hand(s, How::Tap),
        }
    }
    /// The second button.
    pub(super) fn touch_other(&mut self, s: Spot) {
        let Some(t) = self.touch(s) else { return };
        match t.what.row().others {
            does @ (Does::Cracks | Does::Dials | Does::Keys | Does::Writes) => self.fiddles(s, does),
            _ => self.lays_hand(s, How::Other),
        }
    }
    pub(super) fn lays_hand(&mut self, (chunk, n): Spot, how: How) {
        let way = flat(self.hero.yaw);
        self.ask(Ask::Touch { chunk, n, how, way });
    }
    /// Darts and balls: how well it went, from 0 to 1.
    pub(super) fn scored(&mut self, s: Spot, well: f32) { self.lays_hand(s, How::Score((well * 180.0) as u16)) }

    fn sits_on(&mut self, s: Spot, t: &Touch) {
        if self.touches.get(&s).is_some_and(|n| n.on && n.by != self.me) { return }
        let h = &mut self.hero;
        h.perch = Some(Perch { spot: s, what: t.what, from: h.at, t: 0.0 });
        (h.vel, h.emote, h.run, h.crouch) = (Vec3::ZERO, None, false, false);
        // Everybody looks the way the seat does.
        h.yaw = t.yaw + if t.what == Touchy::SeeSaw { 0.0 } else { PI };
        self.lays_hand(s, How::Tap);
    }
    /// Gets up again.
    pub fn stands_up(&mut self) {
        let Some(p) = self.hero.perch.take() else { return };
        let (wide, tall) = (super::body::WIDE, super::body::TALL);
        let off = if p.what == Touchy::Slide && p.t >= SLIDES { self.touch(p.spot).map(|t| t.out(Vec3::new(0.0, 0.1, 2.3))) } else { None };
        let to = off.unwrap_or(p.from);
        let to = if self.places.blocked(to + Vec3::Y * 0.05, wide, tall).is_none() { to } else { self.places.free_near(to, wide, tall, 3.0).unwrap_or(p.from) };
        self.hero.at = to;
        self.hero.vel = Vec3::ZERO;
        self.lays_hand(p.spot, How::Rises);
    }
    /// How somebody holds themself who sits.
    pub(super) fn perch_emote(&self) -> Option<Emote> {
        self.hero.perch.map(|p| Emote { what: RIDES, t: p.t, yaw: self.touch(p.spot).map_or(self.hero.yaw, |t| t.yaw + if p.what == Touchy::SeeSaw { 0.0 } else { PI }), met: false })
    }
    /// Sits, and says whether that was all there is to do this step.
    pub(super) fn perches(&mut self, input: &Input, dt: f32) -> bool {
        let Some(mut p) = self.hero.perch else { return false };
        let Some(t) = self.touch(p.spot) else { self.hero.perch = None; return false };
        let was = p.t;
        p.t += dt;
        self.hero.perch = Some(p);
        let leaves = input.go.length() > 0.4 || input.jump || input.dodge || input.melee || input.fire || self.hero.since_hurt < 0.1 || self.hero.down.is_some() || self.touches.get(&p.spot).is_some_and(|s| s.on && s.by != self.me);
        if (leaves && p.t > 0.25 && p.what != Touchy::Slide) || self.hero.down.is_some() || p.what == Touchy::Slide && p.t >= SLIDES || self.places.blocked(self.hero.at + Vec3::Y * 1.1, 0.1, 0.1).is_some() && p.t > 6.0 && p.what == Touchy::Slide { self.stands_up(); return true }
        let to = match p.what {
            Touchy::Swing => { let a = swings(p.t); let r = pivot(Touchy::Swing); Vec3::from(r) + Vec3::new(0.0, -a.cos() * 1.76 - 0.46, -a.sin() * 1.76) }
            Touchy::SeeSaw => { let other = self.other_end(p.spot, &t); let a = tilts(true, other, self.clock); Vec3::new(0.0, 0.55 - a.sin() * 1.2 - 0.42, 1.2) }
            Touchy::Slide => slides(p.t),
            w => seat(w),
        };
        self.hero.at = t.out(to);
        (self.hero.vel, self.hero.on_ground, self.hero.crouch, self.hero.run) = (Vec3::ZERO, true, false, false);
        if was < f32::from(SITTING) && p.t >= f32::from(SITTING) { self.lays_hand(p.spot, How::Sat(SITTING)) }
        true
    }
    /// Whether somebody sits at the other end of it.
    pub fn other_end(&self, s: Spot, t: &Touch) -> bool {
        let Some(k) = self.places.made.get(&s.0) else { return false };
        k.touches.iter().enumerate().any(|(n, o)| n != usize::from(s.1) && o.what == Touchy::SeeSaw && o.foot.distance(t.foot) < 0.1 && self.touches.get(&(s.0, n as u16)).is_some_and(|s| s.on))
    }

    // ---- What wants more than one press ----

    fn fiddles(&mut self, spot: Spot, does: Does) {
        let Some(t) = self.touch(spot) else { return };
        self.hero.vel = Vec3::ZERO;
        self.cue(Cue::Click);
        self.fiddle = Some(match does {
            Does::Dials => Fiddle::Digits { spot, put: Vec::new(), need: 4, digit: 0 },
            Does::Cracks => Fiddle::Digits { spot, put: Vec::new(), need: if t.what == Touchy::Lift { 2 } else { 3 }, digit: 0 },
            Does::Keys => Fiddle::Notes { spot, played: Vec::new() },
            Does::Writes => Fiddle::Words { spot, picks: [0; 3], row: 0 },
            _ => Fiddle::Plays { spot, round: super::arcade::Round::new(t.look as u8 % 2, self.rng.next_u64()) },
        });
        self.fiddled = REPEATS;
    }
    /// Takes the buttons while there is something to fiddle with, and leaves the rest of them to the body.
    pub(super) fn fiddle_step(&mut self, input: &Input, dt: f32) -> Input {
        let still = Input { yaw: input.yaw, pitch: input.pitch, ..Input::default() };
        self.fiddled = (self.fiddled - dt).max(0.0);
        let Some(mut f) = self.fiddle.take() else { return *input };
        let away = input.dodge || self.hero.since_hurt < 0.1 || self.hero.down.is_some();
        // A direction counts once, and again when it is held.
        let go = input.go;
        let turned = if go.length() < 0.5 { self.fiddled = 0.0; IVec2::ZERO } else if self.fiddled > 0.0 { IVec2::ZERO } else { self.fiddled = REPEATS; if go.x.abs() > go.y.abs() { IVec2::new(go.x.signum() as i32, 0) } else { IVec2::new(0, go.y.signum() as i32) } };
        let press = input.tap || input.fire || input.jump;
        let stays = match &mut f {
            Fiddle::Digits { spot, put, need, digit } => {
                let by = turned.x + turned.y;
                if by != 0 { *digit = (i32::from(*digit) + by).rem_euclid(10) as u8; self.cue(Cue::Tick) }
                if press { put.push(*digit); self.cue(Cue::Dial) }
                let done = put.len() >= *need;
                if done { let n = put.iter().fold(0, |n, d| n * 10 + u16::from(*d)); let s = *spot; self.lays_hand(s, How::Number(n)) }
                !done && !away
            }
            Fiddle::Notes { spot, played } => {
                let note = match (turned.x, turned.y) { (0, 1) => Some(0), (-1, 0) => Some(1), (1, 0) => Some(2), (0, -1) => Some(3), _ => None };
                if let Some(n) = note { played.push(n); if played.len() > TUNE { played.remove(0); } let s = *spot; self.lays_hand(s, How::Note(n)) }
                !press && !away
            }
            Fiddle::Words { spot, picks, row } => {
                let many = WORDS[*row].len() as i32;
                let by = turned.x - turned.y;
                if by != 0 { picks[*row] = (i32::from(picks[*row]) + by).rem_euclid(many) as u8; self.cue(Cue::Tick) }
                if press { *row += 1; self.cue(Cue::Click) }
                let done = *row >= WORDS.len();
                if done { let (s, w) = (*spot, *picks); self.lays_hand(s, How::Words(w)) }
                !done && !away
            }
            Fiddle::Plays { spot, round } => {
                let (score, s) = (round.score, *spot);
                round.step(press, dt);
                if round.score > score { self.cue(Cue::Coin) } else if press && !round.over { self.cue(Cue::Tick) }
                let left = away || go.length() > 0.7 && round.over || round.over && press && round.since > 0.6;
                if round.over && round.since == 0.0 { self.cue(Cue::Miss); let n = round.score; self.lays_hand(s, How::Score(n)) }
                !left
            }
        };
        if stays { self.fiddle = Some(f) } else { self.fiddled = REPEATS }
        still
    }

    // ---- What comes of it ----

    /// It has given what it had: ever, or on that day.
    pub(super) fn is_spent(&self, s: Spot, day: Option<u32>) -> bool {
        self.kept.spent.iter().any(|(at, d)| *at == s && day.is_none_or(|day| *d == day))
    }
    fn spends(&mut self, s: Spot) {
        let day = self.day();
        self.kept.spent.retain(|(at, _)| *at != s);
        if self.kept.spent.len() >= SPENT { self.kept.spent.remove(0); }
        self.kept.spent.push((s, day));
    }
    pub(super) fn shares(&mut self) {
        let all = self.kept.shared.clone();
        if !self.mates.is_empty() { self.told.push((None, Tell::Shared(all))) }
    }

    /// Somebody lays a hand on it: decided by whoever keeps the world.
    pub(super) fn hand_laid(&mut self, who: Who, spot: Spot, how: How, way: Vec2) {
        self.places.chunk(spot.0);
        let Some(t) = self.touch(spot) else { return };
        if let Some(n) = t.find { if how == How::Tap && self.find_used(who, spot.0, n, t.aim()) { self.tell(Tell::Touched { chunk: spot.0, n: spot.1, how, state: State::default(), words: String::new() }) } return }
        let r = t.what.row();
        let mut s = self.touch_state(spot);
        let fresh = !self.touches.contains_key(&spot);
        if s.broken && how != How::Rises || (!fresh && s.t < APART && matches!(how, How::Tap | How::Other | How::Struck)) { return }
        let at = self.touch_at(spot, &t);
        let mut words = String::new();
        let does = match how { How::Tap => r.does, How::Other => r.others, How::Struck => r.hit, _ => Does::Speaks };
        let pick = |rng: &mut oz_core::rng::Rng, all: &[&str]| rng.pick(all).map_or(String::new(), |w| (*w).to_string());
        match how {
            How::Tap => words = pick(&mut self.rng, r.says),
            How::Other => words = pick(&mut self.rng, r.also),
            _ => {}
        }
        // Somebody sits there: it is theirs, whatever others do to it meanwhile.
        let sat_on = r.does == Does::Sits && s.on;
        if sat_on && s.by != who && matches!(how, How::Tap | How::Rises | How::Sat(_)) { return }
        if !sat_on { s.by = who }
        if !sat_on || how == How::Rises { s.t = 0.0 }
        let moment = 1.6_f32.min(r.lasts);
        let on_the_line = is_phone(t.what) && s.on && how == How::Tap;
        match how {
            How::Rises => { s.on = false; s.left = moment }
            How::Sat(_) => {}
            How::Note(_) => s.left = moment,
            How::Number(n) => { s.left = moment; words = self.number_set(who, spot, &t, n) }
            How::Words(w) => {
                let (by, day) = (self.name_of(who), self.day());
                let walls = &mut self.kept.shared.walls;
                walls.retain(|w| w.at != spot);
                if walls.len() >= WALLS { walls.remove(0); }
                let w = Written { at: spot, words: w.map(|n| n % 60), by, day };
                words = w.read();
                walls.push(w);
                self.shares();
                s.left = moment;
            }
            How::Score(n) => { s.left = moment; words = self.score_of(who, &t, n) }
            _ if on_the_line => words = self.lifted(&mut s),
            _ => match does {
                Does::Switches | Does::Opens | Does::Music => {
                    // What was only brushed by goes on; what burns is not lit by a bullet.
                    s.on = !s.on && how != How::Struck;
                    s.left = if s.on { r.lasts } else { words.clear(); 0.8 };
                    // What was on when it was turned off is not what is on now.
                    if s.on { s.turn = self.rng.below(usize::from(channels(t.what))) as u8 }
                    if s.on && does == Does::Music { self.tell(Tell::Tune { good: 0.5, at, longer: false }) }
                }
                Does::Channel => {
                    if !s.on { return }
                    s.turn = (s.turn + 1) % channels(t.what);
                    s.left = r.lasts;
                }
                Does::Sits => { s.on = true; s.left = MENDED }
                Does::Lifts => { s.on = true; s.left = r.lasts }
                Does::Turns => { s.turn = (s.turn + 1) % 4; s.left = r.lasts }
                Does::Rolls => {
                    let hard = if how == How::Struck || r.cue == Cue::Kick || t.what == Touchy::Can { KICKED } else { PUSHED };
                    let way = way.normalize_or(Vec2::NEG_Y);
                    s.vel = Vec3::new(way.x * hard, if hard > PUSHED { 2.6 } else { 0.0 }, way.y * hard);
                    s.left = MENDED / 4.0;
                    s.on = true;
                }
                Does::Breaks => { (s.broken, s.on, s.left) = (true, false, MENDED); words.clear() }
                Does::Falls => {
                    (s.broken, s.left) = (true, r.lasts.max(60.0));
                    if t.what == Touchy::Chandelier { s.left = MENDED; let floor = self.places.support(at - Vec3::Y, 0.2, 0.0); self.explode(Vec3::new(at.x, floor, at.z), LUSTRE.0, LUSTRE.1) }
                }
                Does::Bursts => { (s.broken, s.left) = (true, MENDED); self.touches.insert(spot, s); self.explode(t.foot, BOTTLE.0, BOTTLE.1) }
                Does::Picks => {
                    let day = self.day();
                    (s.broken, s.left) = (true, r.lasts);
                    if !self.is_spent(spot, Some(day)) {
                        self.spends(spot);
                        let what = match t.what { Touchy::Mushrooms => Some(Stuff::Shroom), Touchy::Crop => Some(Stuff::Grain), _ => None };
                        if let Some(what) = what { self.tell_one(who, Tell::Give(Loot::Heap(heap(what, 1)))) }
                    }
                }
                Does::Finds => {
                    s.left = moment;
                    if self.is_spent(spot, None) { words = "NOTHING MORE. YOU LOOKED ALREADY.".into() } else {
                        self.spends(spot);
                        if self.rng.chance(LUCK) {
                            let n = 1 + self.rng.below(3) as u16;
                            let h: Heap = [heap(Stuff::Token, n), heap(Stuff::Token, n), heap(Stuff::Scrap, 1), heap(Stuff::Cloth, 1), heap(Stuff::Wire, 1), heap(Stuff::Light, 3)][self.rng.below(6)];
                            self.tell_one(who, Tell::Give(Loot::Heap(h)));
                            words = "WELL. SOMETHING AFTER ALL.".into();
                        }
                    }
                }
                Does::Sells => {
                    // What was paid comes back if there is nothing left.
                    if s.turn >= STOCK { self.tell_one(who, Tell::Refund(vec![heap(Stuff::Token, PRICE)])); return }
                    s.left = MENDED;
                    if self.rng.chance(KEEPS_TOKENS) { words = "IT KEEPS THE TOKENS. IT LOOKS AT YOU.".into() } else { s.turn += 1; self.drops_snack(&t) }
                }
                Does::Shaken => {
                    s.left = MENDED;
                    let owed = t.part.is_some_and(|p| p.0 == Secret::OwesYou);
                    let falls = if owed { self.hints_at(spot.0, Secret::OwesYou, who, 3) } else { self.rng.chance(TOPPLES) };
                    if falls {
                        s.broken = true;
                        words = "IT FALLS. ON YOU, MOSTLY.".into();
                        if s.turn < STOCK { self.drops_snack(&t) }
                    }
                }
                Does::Sprays => {
                    if s.on && how != How::Struck && t.what == Touchy::Hydrant { s.on = false; s.left = 0.8 } else { s.on = true; s.left = r.lasts; self.wets(at) }
                }
                Does::Siphons => {
                    s.left = moment;
                    if !self.is_spent(spot, None) {
                        self.spends(spot);
                        if self.rng.chance(0.6) { self.tell_one(who, Tell::Give(Loot::Heap(heap(Stuff::Fuel, 1)))); words = "A CUPFUL. IT TASTES OF ANOTHER CENTURY.".into() }
                    }
                }
                Does::Fuses => { s.left = moment; words = self.throws_fuse(spot.0, at) }
                Does::Reads => { s.left = if t.what == Touchy::Mirror { 5.0 } else { moment }; words = self.what_it_says(who, spot, &t, words) }
                Does::Digs | Does::Moves | Does::Speaks | Does::Rides | Does::Plays | Does::Throws | Does::Pots | Does::Dials | Does::Cracks | Does::Keys | Does::Writes => s.left = r.lasts,
            },
        }
        if sat_on && s.on { s.left = MENDED }
        // What a secret says of itself, whichever way it is said.
        if how == How::Tap && let Some((secret, HINT)) = t.part && (s.on || r.again.is_empty()) { words = self.hint_of(secret, spot.0) }
        if self.touches.contains_key(&spot) || s.left > 0.0 { self.touches.insert(spot, s); }
        self.tell(Tell::Touched { chunk: spot.0, n: spot.1, how, state: s, words });
        if r.noise > 0.0 && matches!(how, How::Tap | How::Other | How::Struck | How::Note(_)) && (s.on || s.broken || !matches!(does, Does::Switches | Does::Opens)) { self.heard(at, r.noise) }
        self.puzzles(who, spot, &t, how, &s);
    }

    /// Something small out of a machine.
    fn drops_snack(&mut self, t: &Touch) {
        let what = [Stuff::Tin, Stuff::Tin, Stuff::Syrup][self.rng.below(3)];
        self.throw(Loot::Heap(heap(what, 1)), t.out(Vec3::new(0.0, 0.5, 0.9)), 0.3);
    }
    /// Water over everything near.
    fn wets(&mut self, at: Vec3) {
        let near = self.touches_near(at, WETS);
        for (s, t) in near { if t.what.row().moves == Moves::Burns && let Some(k) = self.touches.get_mut(&s).filter(|k| k.on) { (k.on, k.left, k.t) = (false, 0.8, 0.0); let state = *k; self.tell(Tell::Touched { chunk: s.0, n: s.1, how: How::Rests, state, words: String::new() }) } }
        self.tell(Tell::Wet { at });
    }
    /// Every lamp in the house, out or on.
    fn throws_fuse(&mut self, chunk: IVec2, at: Vec3) -> String {
        let Some(k) = self.places.made.get(&chunk).cloned() else { return String::new() };
        let Some((_, home)) = k.home(at) else { return "IT IS NOT CONNECTED TO ANYTHING. NEITHER ARE YOU.".into() };
        let lamps: Vec<u16> = k.lamps.iter().enumerate().filter(|(_, l)| l.at.cmpge(home.min).all() && l.at.cmple(home.max).all()).map(|(n, _)| n as u16).collect();
        let dark = self.places.changed.get(&chunk).map_or(0, |c| lamps.iter().filter(|n| c.dark.contains(n)).count());
        if lamps.is_empty() { return "A CLUNK. NOTHING. THERE WAS NOTHING LEFT TO PUT OUT.".into() }
        let out = dark * 2 < lamps.len();
        self.change(chunk, |c| { for n in &lamps { c.dark.retain(|d| d != n); if out { c.dark.push(*n) } } });
        if out { "CLUNK. THE WHOLE HOUSE SHUTS ITS EYES." } else { "CLUNK. EVERY LAMP AT ONCE. HOW IT MUST HAVE BEEN." }.into()
    }
    /// What stands there, or what it would say.
    fn what_it_says(&mut self, who: Who, s: Spot, t: &Touch, otherwise: String) -> String {
        if let Some((secret, HINT)) = t.part { return self.hint_of(secret, s.0) }
        if let Some(w) = self.kept.shared.walls.iter().find(|w| w.at == s) { return w.read() }
        if t.part.is_some_and(|p| p.0 == Secret::YourGrave) { return format!("HERE LIES {}. {}", self.name_of(who), Secret::YourGrave.tale().hint) }
        if t.what == Touchy::Arcade { let (n, b) = self.best_at(t.look as u8 % 2); return format!("BEST: {n}, {b}") }
        otherwise
    }
    /// The best there has been at one of the machines.
    pub fn best_at(&self, game: u8) -> (String, u16) {
        let g = usize::from(game) % RECORD.len();
        self.kept.shared.best.get(g).filter(|b| b.1 > RECORD[g].1).cloned().unwrap_or_else(|| (RECORD[g].0.to_string(), RECORD[g].1))
    }
    fn score_of(&mut self, who: Who, t: &Touch, n: u16) -> String {
        let name = self.name_of(who);
        match t.what {
            Touchy::Darts => match n.min(180) { 180 => format!("{name}: ONE HUNDRED AND EIGHTY!"), n if n > 120 => format!("{name}: {n}. THE WALL IS SAFE."), n => format!("{name}: {n}. THE WALL IS NOT.") },
            Touchy::Pool => match n { n if n > 140 => format!("{name} POTS TWO WITH ONE STROKE"), n if n > 80 => format!("{name} POTS ONE. ON PURPOSE, SAYS {name}."), _ => format!("{name} POTS THE WHITE ONE") },
            Touchy::Arcade => {
                let g = usize::from(t.look as u8 % 2);
                // More than anybody can have made: somebody is making it up.
                let n = n.min(super::arcade::MOST);
                let (best, b) = self.best_at(g as u8);
                if n <= b { return format!("{name}: {n}. BEST IS {best}, {b}.") }
                let all = &mut self.kept.shared.best;
                while all.len() < RECORD.len() { all.push((RECORD[all.len()].0.into(), RECORD[all.len()].1)) }
                all[g] = (name.clone(), n);
                self.shares();
                format!("{name}: {n}. A NEW RECORD!")
            }
            _ => String::new(),
        }
    }
    fn number_set(&mut self, who: Who, s: Spot, t: &Touch, n: u16) -> String {
        if let Some(words) = self.dialled(who, s, t, n) { return words }
        match t.what {
            Touchy::Combination => "CLICK. CLICK. NO.".into(),
            Touchy::Lift => format!("{n}. THE LIFT CONSIDERS IT. NO."),
            _ => ANSWERS[self.rng.below(ANSWERS.len())].into(),
        }
    }

    // ---- What everybody hears of it ----

    pub(super) fn hears_touch(&mut self, spot: Spot, how: How, state: State, words: String) {
        if !state.is_sound() { return }
        if how == How::Ends { self.touches.remove(&spot); return }
        // What comes of a handle is told by what it belongs to: only the hand feels it here.
        if let Some(t) = self.touch(spot).filter(|t| t.find.is_some()) { self.news.push(News::Touched { what: t.what, at: t.aim(), how, on: false, broken: false }); return }
        self.touches.insert(spot, state);
        let Some(t) = self.touch(spot) else { return };
        let (r, at) = (t.what.row(), self.touch_at(spot, &t));
        let far = at.distance(self.hero.at);
        if how == How::Rests { return }
        let cue = match how {
            How::Other => Some(r.other_cue),
            How::Struck => Some(match r.hit { Does::Breaks => match t.what { Touchy::Gnome | Touchy::Doll => Cue::Crunch, Touchy::Hollow => Cue::WoodBreak, _ => Cue::Glass }, Does::Bursts | Does::Speaks => Cue::Clang, Does::Falls if t.what == Touchy::Chandelier => Cue::Glass, _ => r.cue }),
            How::Rises | How::Sat(_) => None,
            // It was picked up while it rang, or put down.
            How::Tap if is_phone(t.what) && (state.on || words.is_empty()) => { if state.on { self.news.push(News::Played { cue: Cue::Telly, at, rate: 1.1 }) } Some(Cue::Click) }
            How::Note(_) => Some(Cue::Note),
            How::Number(_) => Some(Cue::Click),
            How::Words(_) => Some(Cue::Page),
            How::Score(_) => None,
            _ => Some(if state.on || r.again.is_empty() { r.cue } else { r.ends }),
        };
        // A bigger piece of glass, and a bigger bell, are lower.
        let rate = match (how, t.what) { (How::Note(n), _) => NOTES[usize::from(n) % NOTES.len()], (_, Touchy::Shard) => 1.6 - 0.09 * (t.look % 16) as f32, (_, Touchy::HandBell) => BELLS[t.part.map_or(t.look as usize, |p| usize::from(p.1)) % BELLS.len()], _ => 1.0 };
        if let Some(cue) = cue { self.news.push(News::Played { cue, at, rate }) }
        if !words.is_empty() { self.news.push(News::Speech { at: at + Vec3::Y * 0.45, words }) }
        self.news.push(News::Touched { what: t.what, at, how, on: state.on, broken: state.broken });
        if r.cheers > 0.0 && far < CHEERS && (state.on || r.again.is_empty()) && matches!(how, How::Tap | How::Other) { self.hero.life.cheer = self.hero.life.cheer.max(r.cheers) }
        // The machine lies on whoever shook it.
        if state.broken && how == How::Other && t.what == Touchy::Vending && state.by == self.me { let from = t.foot; self.hurt(CRUSHES, from); self.hero.shake = 0.6 }
    }
    /// Water comes down on everybody near: what burns does not.
    pub(super) fn hears_wet(&mut self, at: Vec3) {
        self.patches.retain(|p| p.what != Stuff::Firebomb || p.at.distance(at) > WETS);
        if self.hero.at.distance(at) < WETS { self.hero.ills[crate::data::stuff::Element::Fire as usize] = 0.0 }
    }

    // ---- What goes on by itself ----

    pub(super) fn touch_step(&mut self, dt: f32) {
        let mut over = Vec::new();
        let keys: Vec<Spot> = self.touches.keys().copied().collect();
        for spot in keys {
            let Some(mut s) = self.touches.get(&spot).copied() else { continue };
            let Some(t) = self.touch(spot) else {
                // The land there is not made just now: only its time goes on.
                s.left -= dt;
                if self.keeps && s.left <= 0.0 { over.push(spot) } else { self.touches.insert(spot, s); }
                continue
            };
            let row = t.what.row();
            s.t += dt;
            s.left -= dt;
            let mut rests = false;
            if s.vel != Vec3::ZERO {
                if roll(&self.places, t.foot, t.what, &mut s, dt) { s.vel = Vec3::ZERO; rests = true }
                // It has left the world, or nearly.
                if s.off.length() > CHUNK { s.left = 0.0 }
            }
            if self.keeps {
                // Whoever sat there has gone.
                if row.does == Does::Sits && s.on && s.by != self.me && !self.mates.iter().any(|m| m.id == s.by && (m.at.distance(t.foot) < LAG || self.lines.newest_of(m.id).is_some_and(|at| at.distance(t.foot) < LAG))) { (s.on, s.left) = (false, 0.5) }
                // It goes off by itself; and is put back only when nobody looks.
                if s.left <= 0.0 && s.on && !s.broken && !matches!(row.does, Does::Rolls) && s.turn == 0 { over.push(spot) }
                else if s.left <= 0.0 { if (s.broken || s.off != Vec3::ZERO) && self.everybody().any(|p| p.distance(t.foot + s.off) < WATCHED) { s.left = 4.0 } else { over.push(spot) } }
            } else { s.left = s.left.max(0.0) }
            self.touches.insert(spot, s);
            if rests && self.keeps { self.tell_quietly(Tell::Touched { chunk: spot.0, n: spot.1, how: How::Rests, state: s, words: String::new() }) }
        }
        for spot in over {
            self.touches.remove(&spot);
            if self.keeps { self.tell_quietly(Tell::Touched { chunk: spot.0, n: spot.1, how: How::Ends, state: State::default(), words: String::new() }) }
        }
        self.clears_the_way();
    }
    /// What is broken is walked through, and what fell over is in the way where it lies.
    fn clears_the_way(&mut self) {
        /// Metres a vending machine lies to the front of where it stood, from here to there; half as wide, and how high.
        const LIES: (f32, f32, f32, f32) = (0.36, 2.2, 0.5, 0.7);
        let broken: Vec<_> = self.touches.iter().filter(|(_, s)| s.broken).filter_map(|(k, _)| {
            let t = self.touch(*k).filter(|t| t.what.row().hard.is_some())?;
            let (a, b) = (t.out(Vec3::new(-LIES.2, 0.0, LIES.0)), t.out(Vec3::new(LIES.2, LIES.3, LIES.1)));
            Some((*k, (t.what == Touchy::Vending).then(|| (a.min(b), a.max(b)))))
        }).collect();
        self.places.fallen.clear();
        self.places.fallen.extend(broken);
    }
    /// Tells the others, but not oneself, who knows.
    fn tell_quietly(&mut self, tell: Tell) { if !self.mates.is_empty() { self.told.push((None, tell)) } }

    /// How well one is seen by what was lit nearby.
    pub(super) fn touch_light(&self, at: Vec3) -> f32 {
        self.touches.iter().filter(|(_, s)| s.on && !s.broken).filter_map(|(k, _)| { let t = self.touch(*k)?; let (_, power, reach) = t.what.row().glow?; let far = t.aim().distance(at); (far < reach).then(|| power * (1.0 - far / reach)) }).fold(0.0, f32::max)
    }

    // ---- Shots, blows and blasts ----

    /// The first of them a line meets before it meets anything else.
    pub(super) fn line_meets(&self, from: Vec3, dir: Vec3, far: f32) -> Option<(Spot, f32)> {
        let mut best: Option<(Spot, f32)> = None;
        let mut chunks = vec![chunk_of(from)];
        for k in 1..=(far / (CHUNK / 2.0)) as usize { let c = chunk_of(from + dir * k as f32 * CHUNK / 2.0); if !chunks.contains(&c) { chunks.push(c) } }
        let end = chunk_of(from + dir * far);
        if !chunks.contains(&end) { chunks.push(end) }
        for c in chunks {
            let Some(k) = self.places.made.get(&c) else { continue };
            for (n, t) in k.touches.iter().enumerate() {
                let r = t.what.row();
                // What somebody else drew stays whole, whatever hits it: it only rings.
                if r.hit == Does::Speaks || t.twin && r.hit != Does::Moves { continue }
                let spot = (c, n as u16);
                let to = self.touch_at(spot, t) - from;
                let along = to.dot(dir);
                // What it hangs on is a little farther than its middle.
                if along < 0.0 || along > far + r.wide || best.is_some_and(|b| b.1 < along) || (to - dir * along).length_squared() > r.wide * r.wide || self.touches.get(&spot).is_some_and(|s| s.broken) { continue }
                best = Some((spot, along));
            }
        }
        best
    }
    /// A shot or a blow lands on it.
    pub(super) fn strikes_touch(&mut self, (chunk, n): Spot, way: Vec3) { self.ask(Ask::Touch { chunk, n, how: How::Struck, way: xz(way) }) }
    /// Every line of a shot: the first thing each of them meets.
    pub(super) fn shoots_touches(&mut self, lines: &[(Vec3, Vec3)]) {
        let mut met: Vec<(Spot, Vec3)> = Vec::new();
        for (a, b) in lines {
            let dir = (*b - *a).normalize_or_zero();
            if let Some((s, _)) = self.line_meets(*a, dir, a.distance(*b)) && !met.iter().any(|m| m.0 == s) { met.push((s, dir)) }
        }
        for (s, dir) in met { self.strikes_touch(s, dir) }
    }
    /// The one thing right before a blade.
    pub(super) fn blow_touches(&mut self) {
        let (eye, dir) = (self.hero.eye(), self.hero.dir());
        let far = self.places.ray(eye, dir, REACH).map_or(REACH, |w| w.far + 0.3);
        let Some((s, _)) = self.line_meets(eye, dir, far) else { return };
        self.strikes_touch(s, dir);
        if self.touch(s).is_some_and(|t| t.what == Touchy::Tree) { self.chops(s) }
    }
    /// A blow of a blade at a tree is boards, until there are none left in it.
    fn chops(&mut self, tree: Spot) {
        let given = self.chopped.get(&tree).copied().unwrap_or(0);
        let axe = matches!(self.hero.life.blade, Item::Blade { seed, .. } if seed.kind == BladeKind::FireAxe);
        let many = if axe { AXE_CUTS } else { BLADE_CUTS }.min(IN_A_TREE - given);
        if many == 0 { self.toast("THIS TREE HAS NOTHING LEFT TO GIVE. THE NEXT ONE DOES."); return }
        self.chopped.insert(tree, given + many);
        let boards = heap(Stuff::Wood, many);
        self.pockets(&[boards]);
        self.news.push(News::Got(Loot::Heap(boards)));
        self.cue(Cue::WoodHit);
        self.make_noise(CHOP_HEARD);
    }
    /// The lamp there hangs on something that is broken.
    pub fn lamp_broken(&self, chunk: IVec2, at: Vec3) -> bool {
        self.touches.iter().any(|(k, s)| s.broken && k.0 == chunk && self.touch(*k).is_some_and(|t| matches!(t.what, Touchy::LampPost | Touchy::Neon | Touchy::MotelSign) && t.aim().distance(at) < 3.0))
    }
    /// Something goes off: decided by whoever keeps the world.
    pub(super) fn blast_touches(&mut self, who: Who, at: Vec3, reach: f32) {
        for (s, t) in self.touches_near(at, reach) {
            if t.what.row().hit == Does::Speaks || self.touches.get(&s).is_some_and(|k| k.broken) { continue }
            let to = self.touch_at(s, &t);
            if self.places.sees(at + Vec3::Y * 0.3, to + (at - to).normalize_or_zero() * 0.5) { self.hand_laid(who, s, How::Struck, xz(to - at)) }
        }
    }

    /// Whether somebody sits, seen from outside.
    pub fn is_seated(&self, who: Who) -> bool { if who == self.me { self.hero.perch.is_some() } else { self.mates.iter().any(|m| m.id == who && m.pose.doing == EMOTES_FROM + RIDES) } }
    /// How far from it somebody may be, for it to be believed.
    pub(super) fn may_touch(&self, from: Vec3, s: Spot, how: How) -> bool {
        let Some(t) = self.touch(s) else { return false };
        let far = self.touch_at(s, &t).distance(from);
        match how { How::Struck => far < 160.0, How::Ends | How::Rests => false, _ => far < LAG.min(REACH * 4.0) }
    }
}

/// Boards out of a tree with one blow of an axe or of any other blade, how many are in one, and how far off that is heard (m).
const AXE_CUTS: u16 = 4;
const BLADE_CUTS: u16 = 2;
const IN_A_TREE: u16 = 16;
const CHOP_HEARD: f32 = 12.0;

/// How fast each of the four notes is played: a chord that wants to go home.
pub const NOTES: [f32; 4] = [1.5, 1.0, 1.26, 0.75];

/// And four bells, from the biggest to the smallest.
const BELLS: [f32; 4] = [0.75, 1.0, 1.26, 1.5];

/// Everything of it by which it can be told from others that are the same.
pub type Touches = HashMap<Spot, State>;
