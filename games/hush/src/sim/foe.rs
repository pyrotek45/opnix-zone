//! Foes: how they notice, close in, take turns, strike and fall. Nothing here is luck in a
//! fight: each does its moves in the same order every time, and two blows from two foes
//! never land so close together that one dodge could not answer both.

use super::{
    far::Land,
    game::{Field, Fx, Game, Loot, Snd},
    hero::{Hit, Taken, WIDE},
    map::{Floor, Prop, Tile, ahead, toward, turn},
    save::{usual_harm, usual_life},
};
use crate::data::{
    arms::Element,
    depths,
    foes::{Able, Kind, Missile, Move, Omen},
    gear::Use,
    lords::{self, Feat},
    perks::Perk,
    regions,
};
use glam::Vec2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    /// Has not noticed.
    Idle,
    Hunt,
    /// Drawing back: which move, which blow of it, seconds in and in all.
    Wind { mv: Move, blow: usize, t: f32, long: f32 },
    /// Open, after its blows.
    Rest { t: f32 },
    /// Broken: everything hits twice as hard.
    Reel { t: f32 },
    Flinch { t: f32 },
    /// Bones, drawing themselves together again.
    Rise { t: f32 },
    /// Gone from sight, and coming up again there.
    Under { t: f32, to: Vec2 },
    Dead { t: f32 },
    /// Making something of itself, to be looked at: seconds in, and in all.
    Show { act: Act, t: f32, long: f32 },
    /// In the middle of what it does before everybody: seconds in, and in all.
    Feat { feat: Feat, t: f32, long: f32 },
}

/// Why it is making something of itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Before the fight. Little harms it, and a blow cuts it short.
    Entrance,
    /// It has had enough, and becomes the next thing it is.
    Turn,
    /// Pleased with itself, and wide open.
    Taunt,
}

/// Seconds one of the old ones takes to look you over, when it notices you.
const LOOKS_YOU_OVER: f32 = 0.9;
/// Seconds after it has shown itself before it does anything about you.
const CATCH_BREATH: f32 = 0.8;
/// How near a delver may be for a guardian to walk up to them, while it shows itself.
const AT_ARMS_LENGTH: f32 = 6.0;
/// Seconds one who has yielded waits for an answer: as long as it takes.
const YIELDS: f32 = 9999.0;

/// How near two of them come to fight each other, and how long they stand open after a blow.
const QUARREL_REACH: f32 = 0.9;
const QUARREL_REST: f32 = 0.7;
/// The share of all its life one of them loses to a blow of another's, and of an ally's.
/// How much more life one of the old ones has than its kind, and how much harder it hits.
const GREAT_LIFE: f32 = 2.3;
const GREAT_HARM: f32 = 1.15;
const QUARREL_BITE: f32 = 0.10;
/// Seconds the dead lie where they fell, and seconds in which they are gone from there.
pub const LIES: f32 = 1.5;
pub const WEARS: f32 = 1.2;
/// The same of a guardian, over what its table says.
const LORD_LIFE: f32 = 1.1;
const LORD_HARM: f32 = 1.1;
/// How much of its usual openings a guardian leaves in each part of its fight, and the least
/// seconds between the end of one string of blows and the next.
const LORD_OPEN: [f32; 3] = [1.0, 0.9, 0.78];
const LORD_PATIENCE: [f32; 3] = [0.35, 0.28, 0.18];
const ALLY_BITE: f32 = 0.16;

/// What the old ones are called, before what they are.
const OLD_NAMES: [&str; 14] = ["GRANDFATHER", "THE PATIENT", "OLD", "THE FED", "MOTHER", "THE ELDEST", "THE LAUGHING", "KIND", "THE WRONG", "POOR", "THE LISTENING", "DEAR", "THE SECOND", "UNCLE"];

#[derive(Clone, Debug)]
pub struct Foe {
    pub id: u32,
    pub kind: Kind,
    pub at: Vec2,
    pub pace: Vec2,
    pub yaw: f32,
    pub home: Vec2,
    pub life: f32,
    pub max: f32,
    pub harm: f32,
    pub level: f32,
    pub stance: f32,
    pub stance_wait: f32,
    pub state: State,
    /// Its next move, and the part of its fight.
    pub next: usize,
    pub part: usize,
    /// Seconds before it may strike again.
    pub wait: f32,
    pub struck: f32,
    pub burn: f32,
    pub chill: f32,
    pub bleed: f32,
    pub toll: f32,
    pub slow: (f32, f32),
    pub shove: Vec2,
    pub fence: f32,
    pub cracked: bool,
    pub stone: bool,
    /// Pretending to be a chest, a stump, a statue.
    pub hidden: bool,
    pub risen: bool,
    pub small: bool,
    /// One of the old ones, with a name of its own.
    pub great: bool,
    pub loot: u32,
    /// It has no quarrel with anybody, until somebody has one with it.
    pub tame: bool,
    /// Whose gold it has run off with.
    pub robbed: u8,
    /// Another of them it has a quarrel with, and is busy with.
    pub(super) quarrel: Option<u32>,
    /// It is on the delvers' side. Nothing they do harms it.
    pub ally: bool,
    pub blink: f32,
    /// Which delver it is after, and which one last hurt it.
    pub whom: u8,
    pub sore: u8,
    /// Which delver has dared it, and for how many seconds more it cares.
    pub dared: (u8, f32),
    /// Killed here, by a blow that ends things or not, and reeling or not; for the machine
    /// whose foe it is.
    pub(super) ended: Option<(bool, bool)>,
    /// Blows it has landed and had no answer to.
    pub(super) smug: u8,
    /// Seconds until a guardian does the next of its feats, and how many it has in this part.
    pub(super) feat_wait: f32,
    /// Seconds until the roof comes down on them again, in the last of a fight.
    pub(super) storm: f32,
    pub(super) feats: usize,
    circle: f32,
    lost: f32,
    tick: f32,
}

/// What a blow of any but a guardian is multiplied by: a room of them is to be taken seriously.
const FOE_HARM: f32 = 1.15;

/// Those who go down are better dressed the deeper they are, and what waits for them has seen it.
fn hardened(level: f32) -> f32 {
    const EACH_LEVEL: f32 = 0.006;
    const AT_MOST: f32 = 1.18;
    (1.0 + EACH_LEVEL * (level - 1.0)).min(AT_MOST)
}

impl Foe {
    pub fn new(id: u32, kind: Kind, at: Vec2, yaw: f32, level: f32) -> Self {
        let f = kind.facts();
        let max = f.hits * usual_harm(level) * hardened(level) * if kind.is_lord() { LORD_LIFE } else { 1.0 };
        let bite = f.bite * if kind.is_lord() { LORD_HARM } else { FOE_HARM };
        Self {
            id, kind, at, yaw, home: at, pace: Vec2::ZERO, life: max, max, harm: bite / 100.0 * usual_life(level) * hardened(level), level, stance: f.sturdy, stance_wait: 0.0,
            state: State::Idle, next: 0, part: 0, wait: 0.6, struck: 9.0, burn: 0.0, chill: 0.0, bleed: 0.0, toll: 0.0, slow: (1.0, 0.0), shove: Vec2::ZERO,
            fence: 0.0, cracked: false, stone: kind.can(Able::Stone), hidden: kind.can(Able::Hides), risen: false, small: false, great: false, loot: 0, robbed: 0, tame: false, quarrel: None, ally: false, blink: 2.0, whom: 0, sore: 0, dared: (0, 0.0), ended: None,
            smug: 0, feat_wait: lords::FIRST_FEAT, storm: 2.0, feats: 0, circle: if id.is_multiple_of(2) { 1.0 } else { -1.0 }, lost: 0.0, tick: 0.0,
        }
    }

    pub fn alive(&self) -> bool {
        !matches!(self.state, State::Dead { .. })
    }
    /// Can be hit and bumped into.
    pub fn solid(&self) -> bool {
        !matches!(self.state, State::Dead { .. } | State::Under { .. } | State::Rise { .. }) && !self.airborne()
    }
    /// Somebody has hurt it: it has no other quarrel now.
    pub(super) fn stirred_up(&mut self) {
        self.quarrel = None;
        self.tame &= self.ally;
    }
    /// It becomes one of the old ones.
    pub(super) fn make_great(&mut self) {
        self.great = true;
        self.max *= GREAT_LIFE;
        (self.life, self.stance) = (self.max, self.sturdy());
        self.harm *= GREAT_HARM;
    }
    /// It is made of straw, and stands there to be hit.
    pub fn practice(&self) -> bool {
        self.kind == Kind::Straw && !self.risen
    }
    /// It has had enough, and waits to hear what becomes of it.
    pub fn yields(&self) -> bool {
        matches!(self.state, State::Reel { t } if t > YIELDS * 0.5)
    }
    /// Is there to be looked at and aimed for.
    pub fn shows(&self) -> bool {
        self.solid() && !self.hidden
    }
    /// It has lost whoever it was after, and stays where it is.
    pub(super) fn calm(&mut self) {
        (self.state, self.home, self.lost) = (State::Idle, self.at, 0.0);
    }
    pub fn awake(&self) -> bool {
        !matches!(self.state, State::Idle)
    }
    pub fn wide(&self) -> f32 {
        self.kind.facts().wide * if self.small { 0.7 } else if self.great { 1.18 } else { 1.0 }
    }
    pub fn tall(&self) -> f32 {
        self.kind.facts().tall * self.size()
    }
    /// How large it is beside others of its kind.
    pub fn size(&self) -> f32 {
        if self.small { 0.65 } else if self.great { 1.28 } else { 1.0 }
    }
    /// What it is called.
    pub fn name(&self) -> String {
        let kind = self.kind.facts().name;
        if self.great {
            let kind = kind.strip_prefix("THE ").unwrap_or(kind);
            format!("{} {kind}", OLD_NAMES[self.id as usize % OLD_NAMES.len()])
        } else {
            kind.into()
        }
    }
    pub fn weight(&self) -> f32 {
        if self.kind.is_lord() { 6.0 } else { (self.wide() / 0.45).powi(2).clamp(0.5, 4.0) }
    }
    pub fn sturdy(&self) -> f32 {
        self.kind.facts().sturdy * if self.small { 0.5 } else if self.great { 1.7 } else { 1.0 }
    }
    pub fn flies(&self) -> bool {
        self.kind.can(Able::Flies)
    }
    /// It gives no warning over its head.
    pub fn silent(&self) -> bool {
        self.kind.can(Able::Silent) || self.kind == Kind::FirstSleeper && self.part == 2
    }
    pub fn wake(&mut self) {
        if matches!(self.state, State::Idle) {
            self.state = State::Hunt;
            self.wait = 0.5;
        }
        self.hidden = false;
        self.lost = 0.0;
    }
    /// Struck while it was showing itself: a blow brings an entrance to the point. True if it
    /// hardly felt it.
    pub(super) fn hurried(&mut self) -> bool {
        let State::Show { act: act @ (Act::Entrance | Act::Turn), t, long } = self.state else { return false };
        if act == Act::Entrance && t > lords::HEARD_OUT {
            self.state = State::Show { act, t: t.max(long - lords::SHOUT - super::game::STEP), long };
        }
        true
    }
    pub fn lose_sight(&mut self) {
        if matches!(self.state, State::Hunt) && !self.kind.is_lord() {
            self.state = State::Idle;
        }
    }

    /// The blow it is drawing back for: how it comes, and how far along it is, 0..1.
    pub fn omen(&self) -> Option<(Omen, f32, f32)> {
        let State::Wind { mv, blow, t, long } = self.state else { return None };
        let omen = if blow == 0 { mv.omen } else { mv.then[blow - 1].0 };
        Some((omen, (t / long).clamp(0.0, 1.0), long - t))
    }

    /// Seconds until each blow it has begun will land.
    fn landings(&self) -> impl Iterator<Item = f32> + '_ {
        let mut at = 0.0;
        let (mv, blow, left) = match &self.state {
            State::Wind { mv, blow, t, long } => (Some(mv), *blow, long - t),
            _ => (None, 0, 0.0),
        };
        mv.into_iter().flat_map(move |mv| std::iter::once(left).chain(mv.then[blow.min(mv.then.len())..].iter().map(|(_, gap)| *gap))).map(move |gap| {
            at += gap;
            at
        })
    }
}

/// How much more there is on a thief who is caught with somebody's gold, for everyone.
const CAUGHT: f32 = 4.0;

impl Game {
    pub(super) fn foes_step(&mut self, dt: f32) {
        for i in 0..self.foes.len() {
            // What is far away and has not noticed can be left alone.
            let at = self.foes[i].at;
            if !self.foes[i].awake() && self.bodies().all(|(_, b, _)| at.distance_squared(b.at) > 45.0 * 45.0) {
                continue;
            }
            let whom = self.whom(i);
            self.foes[i].whom = whom;
            self.with(whom, |g| g.foe_step(i, dt));
        }
        self.part_them();
        self.foes.retain(|f| !matches!(f.state, State::Dead { t } if t > if f.kind.is_lord() { lords::GONE } else { LIES + WEARS + 0.1 }));
    }

    fn foe_step(&mut self, i: usize, dt: f32) {
        self.foe_ails(i, dt);
        self.storm_step(i, dt);
        let hero = self.body.at;
        let rolling = matches!(self.body.now, super::hero::Do::Dodge { .. });
        let foe = &mut self.foes[i];
        let (whole, mut dt) = (dt, dt);
        foe.dared.1 = (foe.dared.1 - dt).max(0.0);
        if foe.slow.1 > 0.0 {
            foe.slow.1 -= dt;
            dt *= foe.slow.0;
        }
        if foe.chill > 1.0 {
            dt *= 0.72;
        }
        foe.struck += dt;
        foe.wait -= dt;
        foe.feat_wait -= dt;
        foe.blink -= dt;
        foe.fence -= dt;
        foe.stance_wait += dt;
        if foe.stance_wait > 2.5 {
            foe.stance = (foe.stance + foe.sturdy() * 0.6 * dt).min(foe.sturdy());
        }
        // Shoves slide out.
        // (Straw is tied to its post.)
        let push = if foe.practice() { Vec2::ZERO } else { foe.shove * dt * 3.0 };
        foe.shove *= (1.0 - dt * 6.0).max(0.0);
        let (wide, flies) = (foe.wide(), foe.flies());
        foe.at = self.floor.go(foe.at, push, wide.min(1.2), flies);

        if self.foes[i].quarrel.is_some() {
            return self.foe_quarrels(i, dt);
        }
        match self.foes[i].state {
            State::Idle => self.foe_idles(i, dt),
            State::Hunt => self.foe_hunts(i, dt),
            State::Wind { mv, blow, t, long } => {
                let open = self.menace().open * if self.foes[i].kind.is_lord() { LORD_OPEN[self.foes[i].part.min(2)] } else { 1.0 };
                let foe = &mut self.foes[i];
                let t = t + dt;
                foe.state = State::Wind { mv, blow, t, long };
                // It follows you until late, and then it has decided.
                let to = toward(hero - foe.at);
                if t < long * 0.72 {
                    let most = if blow > 0 { 4.5 } else { 6.5 };
                    foe.yaw += turn(foe.yaw, to).clamp(-most * dt, most * dt);
                }
                // The feet go with the last of it.
                let late = long * 0.3;
                if t > long - late && mv.step > 0.0 {
                    let gap = hero.distance(foe.at) - foe.wide() - WIDE;
                    let share = if blow == 0 { 1.0 } else { 0.7 };
                    // A leap goes all the way; a step stops short of you.
                    let far = if mv.step > 2.5 { mv.step } else { mv.step.min((gap - 0.4).max(0.0)) };
                    let mut step = ahead(foe.yaw) * far * share * dt / late;
                    // It does not go through whoever stands there; it stops in them.
                    if !rolling && gap < step.length() && step.dot(hero - foe.at) > 0.0 {
                        step = step.normalize_or_zero() * (gap + 0.05).max(0.0);
                    }
                    foe.at = self.floor.go(foe.at, step, foe.wide().min(1.2), foe.flies());
                }
                if t >= long {
                    self.foe_lands(i, mv, blow);
                    let foe = &mut self.foes[i];
                    if matches!(foe.state, State::Wind { .. }) {
                        foe.state = match mv.then.get(blow) {
                            Some((_, gap)) => State::Wind { mv, blow: blow + 1, t: 0.0, long: *gap },
                            None => State::Rest { t: foe.kind.facts().open * open },
                        };
                    }
                }
            }
            State::Rest { t } | State::Flinch { t } | State::Reel { t } => {
                let resting = matches!(self.foes[i].state, State::Rest { .. });
                let patience = self.menace().patience;
                let foe = &mut self.foes[i];
                let left = t - dt;
                if left > 0.0 {
                    foe.state = match foe.state {
                        State::Rest { .. } => State::Rest { t: left },
                        State::Reel { .. } => State::Reel { t: left },
                        _ => State::Flinch { t: left },
                    };
                } else {
                    if matches!(foe.state, State::Reel { .. }) {
                        foe.stance = foe.sturdy();
                        foe.toll = 0.0;
                    }
                    foe.state = State::Hunt;
                    foe.wait = foe.wait.max(if foe.kind.is_lord() { LORD_PATIENCE[foe.part.min(2)] } else { 0.55 } * patience);
                    if resting {
                        self.after_blows(i);
                    }
                }
            }
            State::Rise { t } => {
                let foe = &mut self.foes[i];
                foe.state = State::Rise { t: t - dt };
                if t - dt <= 0.0 {
                    foe.state = State::Hunt;
                    foe.life = foe.max * 0.5;
                    foe.risen = true;
                    foe.stance = foe.sturdy();
                    let at = foe.at;
                    self.sound_at(Snd::Wake, at);
                }
            }
            State::Under { t, to } => {
                let foe = &mut self.foes[i];
                foe.state = State::Under { t: t - dt, to };
                if t < 0.45 && t - dt >= 0.0 && foe.tick <= 0.0 {
                    foe.tick = 1.0;
                    let element = if foe.kind.can(Able::Dives) { Element::Frost } else { Element::Light };
                    self.fx.push(Fx::Wave { at: to, radius: 1.4, element });
                    self.sound_at(if element == Element::Frost { Snd::Water } else { Snd::Blink }, to);
                }
                let foe = &mut self.foes[i];
                if t - dt <= 0.0 {
                    foe.at = to;
                    foe.tick = 0.0;
                    foe.yaw = toward(hero - to);
                    foe.state = State::Hunt;
                    foe.wait = 0.15;
                }
            }
            State::Show { act, t, long } => self.foe_shows(i, act, (t, t + dt, long), dt),
            // What it has marked comes down when it said it would, whatever has slowed it.
            State::Feat { feat, t, long } => self.feat_step(i, feat, (t, t + whole, long)),
            State::Dead { t } => {
                self.foes[i].state = State::Dead { t: t + dt };
                if self.foes[i].kind.is_lord() && (t..t + dt).contains(&lords::BURST) {
                    self.lord_bursts(i);
                }
            }
        }
    }

    /// Fire, wounds, cold and the toll.
    fn foe_ails(&mut self, i: usize, dt: f32) {
        let foe = &mut self.foes[i];
        if !foe.solid() {
            return;
        }
        let unit = usual_harm(foe.level);
        foe.burn = (foe.burn - dt).clamp(0.0, 8.0);
        foe.chill = (foe.chill - dt).clamp(0.0, 9.0);
        foe.bleed = (foe.bleed - dt * 0.8).clamp(0.0, 9.0);
        let full = 6.0 + foe.kind.facts().sturdy * 0.8;
        foe.toll = (foe.toll - dt * 0.5).max(0.0);
        if foe.toll >= full && !matches!(foe.state, State::Reel { .. }) {
            foe.toll = 0.0;
            foe.stance = 0.0;
            let at = foe.at;
            self.sound_at(Snd::Knell, at);
            self.fx.push(Fx::Wave { at, radius: 2.5, element: Element::Toll });
            // It rings for whoever set it ringing.
            let sore = self.foes[i].sore;
            self.with(sore, |g| {
                if g.sum.has(Perk::Knellborn) {
                    for j in g.near(at, 6.0) {
                        if j != i {
                            g.foes[j].toll += 4.0;
                        }
                    }
                }
            });
            self.foe_shaken(i);
        }
        let foe = &mut self.foes[i];
        let (sore, reeling) = (foe.sore, matches!(foe.state, State::Reel { .. }));
        let mut harm = 0.0;
        if foe.burn > 0.0 {
            harm += unit * 0.11 * dt * if foe.kind.facts().weak == Element::Fire { 1.8 } else { 1.0 };
        }
        if foe.bleed > 0.0 {
            harm += unit * 0.035 * foe.bleed.min(6.0) * dt;
        }
        if harm > 0.0 && !foe.practice() && !foe.yields() {
            foe.life -= harm;
            foe.tick += dt;
            if foe.life <= 0.0 {
                self.with(sore, |g| g.foe_dies(i, false, reeling));
            }
        }
    }

    /// It is busy with another of them: walks up to it, draws back, and lands it.
    fn foe_quarrels(&mut self, i: usize, dt: f32) {
        let other = self.foes[i].quarrel.and_then(|id| self.foes.iter().position(|f| f.id == id && f.alive()));
        let Some(j) = other else {
            let foe = &mut self.foes[i];
            (foe.quarrel, foe.pace) = (None, Vec2::ZERO);
            return foe.calm();
        };
        let (to, wide) = (self.foes[j].at, self.foes[j].wide());
        let foe = &mut self.foes[i];
        let (way, gap) = (to - foe.at, to.distance(foe.at) - foe.wide() - wide);
        foe.yaw += turn(foe.yaw, toward(way)).clamp(-6.0 * dt, 6.0 * dt);
        match foe.state {
            State::Wind { mv, blow, t, long } if t + dt < long => foe.state = State::Wind { mv, blow, t: t + dt, long },
            State::Wind { .. } => {
                foe.state = State::Rest { t: QUARREL_REST };
                let (from, many) = (foe.at, if gap < QUARREL_REACH * 1.6 { 12 } else { 0 });
                if many > 0 {
                    // Of each other they are no more made than of you.
                    let harm = self.foes[j].max * if self.foes[i].ally { ALLY_BITE } else { QUARREL_BITE };
                    let (high, weak) = (self.foes[j].tall() * 0.6, self.foes[j].kind.facts().weak);
                    let struck = &mut self.foes[j];
                    struck.life -= harm;
                    struck.struck = 0.0;
                    struck.shove += way.normalize_or_zero() * 0.8;
                    let dies = struck.life <= 0.0;
                    self.fx.push(Fx::Chips { at: to, high, element: weak, many, from });
                    self.sound_at(Snd::Hit, to);
                    if dies {
                        self.foe_dies(j, false, false);
                    }
                }
            }
            State::Rest { t } | State::Flinch { t } | State::Reel { t } if t > dt => {
                foe.pace = Vec2::ZERO;
                foe.state = match foe.state {
                    State::Reel { .. } => State::Reel { t: t - dt },
                    State::Flinch { .. } => State::Flinch { t: t - dt },
                    _ => State::Rest { t: t - dt },
                };
            }
            _ if gap < QUARREL_REACH => {
                let mv = foe.kind.moves(0)[0];
                foe.pace = Vec2::ZERO;
                foe.state = State::Wind { mv, blow: 0, t: 0.0, long: mv.wind };
            }
            _ => {
                foe.state = State::Hunt;
                let step = way.normalize_or_zero() * foe.kind.facts().pace.max(2.0);
                foe.pace += (step - foe.pace) * (1.0 - (-8.0 * dt).exp());
                foe.at = self.floor.go(foe.at, foe.pace * dt, foe.wide().min(1.2), foe.flies());
            }
        }
    }

    fn foe_idles(&mut self, i: usize, dt: f32) {
        let hero = self.body.at;
        let foe = &self.foes[i];
        let gap = foe.at.distance(hero);
        if foe.practice() {
            if gap < 3.4 {
                self.foes[i].state = State::Hunt;
                self.foes[i].wait = 1.2;
            }
            return;
        }
        if foe.tame {
            return;
        }
        if foe.kind.is_lord() {
            if gap < 11.0 && self.floor.sees(foe.at, hero) {
                self.lord_wakes(i);
            }
            return;
        }
        // Noticing: farther if you run, or carry a light; hardly at all if you have the feet for it.
        let mut ear = 11.5;
        if self.body.pace.length() > 5.2 {
            ear += 4.0;
        }
        if self.save.lamp && self.save.oil > 0.0 {
            ear += 1.5;
        }
        ear *= self.menace().ears;
        if self.sum.has(Perk::Softfoot) {
            ear *= 0.55;
        }
        if self.body.unseen > 0.0 {
            ear = 1.6;
        }
        if foe.hidden {
            ear = 2.4;
        }
        let faces = turn(foe.yaw, toward(hero - foe.at)).abs() < 1.9;
        if gap < if faces { ear } else { ear * 0.5 } && self.floor.sees(foe.at, hero) {
            let hidden = foe.hidden;
            let at = foe.at;
            self.foes[i].wake();
            self.sound_at(Snd::Wake, at);
            if self.foes[i].great {
                self.foes[i].state = State::Show { act: Act::Taunt, t: 0.0, long: LOOKS_YOU_OVER };
            }
            if hidden {
                self.fx.push(Fx::Shake(0.3));
                self.foes[i].wait = 0.1;
            }
            // The ones beside it hear.
            for other in &mut self.foes {
                if other.at.distance(at) < 6.5 && !other.kind.is_lord() && !other.hidden && other.kind != Kind::Straw {
                    other.wake();
                }
            }
            return;
        }
        // Otherwise it wanders about home a little.
        if foe.hidden || foe.stone || foe.kind.facts().pace < 1.0 {
            return;
        }
        let foe = &mut self.foes[i];
        foe.tick -= dt;
        if foe.tick <= 0.0 {
            foe.tick = 2.0 + (foe.id % 5) as f32;
            foe.lost = if foe.lost > 0.0 { 0.0 } else { 1.6 };
            let home = foe.home - foe.at;
            foe.yaw = if home.length() > 3.0 { toward(home) } else { foe.yaw + 1.9 * foe.circle };
        }
        if foe.lost > 0.0 {
            foe.lost -= dt;
            let step = ahead(foe.yaw) * foe.kind.facts().pace * 0.35 * dt;
            let to = foe.at + step;
            if self.floor.tile_at(to + step.normalize_or_zero() * 0.9).walks() {
                foe.at = to;
                foe.pace = step / dt.max(1e-4);
            } else {
                foe.lost = 0.0;
            }
        } else {
            foe.pace = Vec2::ZERO;
        }
    }

    /// A guardian has seen somebody.
    pub fn lord_wakes(&mut self, i: usize) {
        let at = self.foes[i].at;
        if self.foes[i].kind == Kind::Mae && !self.save.mae_met {
            self.save.mae_met = true;
            self.tell("MAE", crate::data::story::MAE_BEFORE, super::menu::Then::Nothing);
        }
        self.make_entrance(i);
        // The door of the hall shuts, if this is whose hall it is.
        if let Some((middle, gate)) = self.floor.hall.filter(|(middle, _)| middle.distance(at) < super::build::HALL_REACH) {
            self.floor.set(gate, Tile::Gate);
            self.draw_in(at, middle);
            self.fx.push(Fx::Changed);
            self.sound_at(Snd::Gate, Floor::middle(gate));
        }
    }

    /// The guardian, while it is making something of itself: what for, seconds in, and in all.
    pub fn lord_shows(&self) -> Option<(&Foe, Act, f32, f32)> {
        let f = self.lord.and_then(|id| self.foes.iter().find(|f| f.id == id))?;
        if let State::Show { act, t, long } = f.state { Some((f, act, t, long)) } else { None }
    }

    /// A guardian that has had its last wound, and how long ago, until what was in it is out.
    pub fn lord_ends(&self) -> Option<(&Foe, f32)> {
        self.foes.iter().filter(|f| f.kind.is_lord()).find_map(|f| if let State::Dead { t } = f.state { (t < lords::BURST + lords::SEEN_OUT).then_some((f, t)) } else { None })
    }

    /// It lets itself be seen first: at length, unless they have met before.
    pub fn make_entrance(&mut self, i: usize) {
        let (id, kind, at) = (self.foes[i].id, self.foes[i].kind, self.foes[i].at);
        let met = self.met.contains(&kind);
        if !met {
            self.met.push(kind);
        }
        self.foes[i].wake();
        self.foes[i].feat_wait = lords::FIRST_FEAT + if met { lords::MET } else { lords::ENTRANCE };
        self.foes[i].state = State::Show { act: Act::Entrance, t: 0.0, long: if met { lords::MET } else { lords::ENTRANCE } };
        self.lord = Some(id);
        self.everyone(|g| g.body.lock = Some(id));
        self.fx.push(Fx::Shake(0.4));
        self.sound_at(Snd::LordWake, at);
    }

    fn foe_shows(&mut self, i: usize, act: Act, (was, t, long): (f32, f32, f32), dt: f32) {
        let hero = self.body.at;
        let entrance = lords::entrance(self.foes[i].kind);
        let shout = long - lords::SHOUT;
        if act == Act::Entrance {
            self.light_the_hall(was / shout, t / shout);
        }
        let foe = &mut self.foes[i];
        foe.state = State::Show { act, t, long };
        foe.pace = Vec2::ZERO;
        let to = hero - foe.at;
        // Slowly: it is not in any hurry.
        let most = if act == Act::Entrance { 2.2 } else { 4.0 } * dt;
        if act != Act::Entrance || t > long * 0.12 {
            foe.yaw += turn(foe.yaw, toward(to)).clamp(-most, most);
        }
        if let Some(e) = entrance.filter(|_| act == Act::Entrance) {
            let walking = long * 0.30..shout;
            if walking.contains(&t) && to.length() > AT_ARMS_LENGTH && e.walks > 0.0 {
                foe.pace = to.normalize_or_zero() * e.walks / (walking.end - walking.start);
                let (step, wide, flies) = (foe.pace * dt, foe.wide().min(1.2), foe.flies());
                foe.at = self.floor.go(foe.at, step, wide, flies);
            }
            if (was..t).contains(&shout) {
                let (at, element) = (self.foes[i].at, e.element());
                self.sound_at(Snd::LordPart, at);
                self.fx.push(Fx::Wave { at, radius: 9.0, element });
                self.fx.push(Fx::Shake(1.0));
                self.fx.push(Fx::Rumble(1.0, 0.7, 0.5));
                self.everyone(|g| {
                    let away = g.body.at - at;
                    if away.length() < 9.0 && g.down.is_none() {
                        g.body.pace += away.normalize_or(Vec2::Y) * 5.0;
                    }
                });
            }
        }
        if act == Act::Turn && (was..t).contains(&lords::TURN_BREAKS) {
            self.lord_breaks_out(i);
        }
        if t >= long {
            let foe = &mut self.foes[i];
            foe.state = State::Hunt;
            foe.wait = foe.wait.max(CATCH_BREATH);
        }
    }

    /// The bowls in its hall take fire two by two, from the door to the back of it, as it gets up.
    fn light_the_hall(&mut self, was: f32, now: f32) {
        /// The part of an entrance in which they do.
        const LIT: std::ops::Range<f32> = 0.05..0.44;
        let Some((middle, gate)) = self.floor.hall else { return };
        let way = (middle - Floor::middle(gate)).normalize_or(Vec2::Y);
        let mut bowls: Vec<(i32, usize)> = (0..self.floor.props.len()).filter(|n| self.floor.props[*n].prop == Prop::Brazier).map(|n| ((self.floor.props[n].at.dot(way) * 2.0).round() as i32, n)).collect();
        bowls.sort_unstable();
        let mut rows: Vec<i32> = bowls.iter().map(|b| b.0).collect();
        rows.dedup();
        for (row, n) in bowls {
            let k = rows.iter().position(|r| *r == row).unwrap_or(0) as f32 / rows.len().max(1) as f32;
            let when = LIT.start + (LIT.end - LIT.start) * k;
            if now < when || self.floor.props[n].used {
                continue;
            }
            self.floor.props[n].used = true;
            let at = self.floor.props[n].at;
            if was <= when {
                self.sound_at(Snd::Fire, at);
                self.fx.push(Fx::Chips { at, high: 1.5, element: Element::Fire, many: 12, from: Vec2::ZERO });
            }
        }
    }

    /// It has become the next thing it is, and the room is told.
    fn lord_breaks_out(&mut self, i: usize) {
        let (at, high, kind) = (self.foes[i].at, self.foes[i].tall() * 0.6, self.foes[i].kind);
        let element = lords::entrance(kind).map_or(Element::Light, lords::Entrance::element);
        self.sound_at(Snd::LordPart, at);
        for radius in [4.0, 8.0, 13.0] {
            self.fx.push(Fx::Wave { at, radius, element });
        }
        self.fx.push(Fx::Chips { at, high, element, many: 70, from: Vec2::ZERO });
        self.everyone(|g| {
            g.fx.push(Fx::Shake(1.2));
            g.fx.push(Fx::Rumble(1.0, 1.0, 0.6));
        });
    }

    /// Somebody would rather get on with it: what is being shown is brought to the point, as a
    /// blow would.
    pub fn hurry_on(&mut self) {
        if let Some(i) = self.lord.and_then(|id| self.foes.iter().position(|f| f.id == id)) {
            self.foes[i].hurried();
        }
    }

    /// What was in it gets out.
    fn lord_bursts(&mut self, i: usize) {
        let (at, high, kind) = (self.foes[i].at, self.foes[i].tall() * 0.6, self.foes[i].kind);
        let element = lords::entrance(kind).map_or(Element::Light, lords::Entrance::element);
        self.sound_at(Snd::LordPart, at);
        for radius in [5.0, 9.0, 14.0] {
            self.fx.push(Fx::Wave { at, radius, element });
        }
        self.fx.push(Fx::Chips { at, high, element, many: 90, from: Vec2::ZERO });
        self.fx.push(Fx::Shake(1.2));
        self.fx.push(Fx::Rumble(1.0, 1.0, 0.7));
    }

    /// Two in a row, and nothing in return: it takes a moment to enjoy that.
    fn lord_gloats(&mut self, i: usize) {
        let foe = &mut self.foes[i];
        if foe.smug < lords::TAUNT_AFTER {
            return;
        }
        foe.smug = 0;
        foe.state = State::Show { act: Act::Taunt, t: 0.0, long: lords::TAUNT };
        let (at, line) = (foe.at, lords::entrance(foe.kind).map(|e| e.taunts[foe.next % e.taunts.len()]));
        self.sound_at(Snd::Wake, at);
        if let Some(line) = line {
            self.banner("", line);
        }
    }

    fn foe_hunts(&mut self, i: usize, dt: f32) {
        let hero = self.body.at;
        let (kind, at) = (self.foes[i].kind, self.foes[i].at);
        // Shot from far off, it still comes on as it would have.
        if kind.is_lord() && self.lord.is_none() {
            return self.lord_wakes(i);
        }
        let facts = kind.facts();
        let to = hero - at;
        let gap = to.length() - self.foes[i].wide() - WIDE;
        let sees = gap < 26.0 && self.floor.sees(at, hero);
        if self.foes[i].practice() && gap > 3.0 {
            self.foes[i].state = State::Idle;
            return;
        }
        // It gives up in the end.
        let foe = &mut self.foes[i];
        foe.lost = if sees { 0.0 } else { foe.lost + dt };
        if foe.lost > 7.0 && !kind.is_lord() || self.body.unseen > 0.0 && !sees {
            foe.state = State::Idle;
            foe.home = foe.at;
            foe.lost = 0.0;
            return;
        }
        if kind.can(Able::Stone) {
            // Stone while you look at it.
            let seen = sees && turn(self.body.yaw, toward(at - hero)).abs() < 0.75 || self.others.iter().any(|o| o.down.is_none() && turn(o.body.yaw, toward(at - o.body.at)).abs() < 0.75 && self.floor.sees(at, o.body.at));
            if seen != foe.stone {
                foe.stone = seen;
                self.sound_at(Snd::Slam, at);
            }
            if seen && self.foes[i].struck > 0.8 {
                self.foes[i].pace = Vec2::ZERO;
                return;
            }
        }
        if kind.can(Able::Steals) && self.foes[i].loot > 0 {
            self.run_away(i, dt);
            return;
        }

        if kind.is_lord() && self.foes[i].feat_wait <= 0.0 && self.foes[i].wait <= 0.0 && sees && gap < super::feat::SEEN_FROM {
            return self.begin_feat(i);
        }
        let moves = kind.moves(self.foes[i].part);
        let mv = moves[self.foes[i].next % moves.len()];
        let throws = mv.omen == Omen::Dart;
        let reach = if throws { mv.reach } else { mv.reach + mv.step.min(5.0) * 0.8 - 0.3 };
        let facing = turn(self.foes[i].yaw, toward(to)).abs() < 0.6;
        if self.foes[i].wait <= 0.0 && gap < reach && facing && sees && self.may_strike(i, &mv, gap, throws) {
            self.begin_blow(i, mv);
            return;
        }

        // Going under, or through the dark, to come up closer.
        let can_go = kind.can(Able::Dives) && self.foes[i].blink <= 0.0 || kind.can(Able::Blinks) && self.foes[i].blink <= 0.0;
        if can_go && sees && (gap > 4.5 || kind.is_lord()) && gap < 16.0 && self.foes[i].wait > -2.0
            && let Some(to) = self.beside_hero(i) {
                let foe = &mut self.foes[i];
                foe.blink = if kind.is_lord() { 7.0 - foe.part as f32 } else { 6.0 };
                foe.state = State::Under { t: if kind.can(Able::Dives) { 0.95 } else { 0.6 }, to };
                foe.tick = 0.0;
                self.sound_at(if kind.can(Able::Dives) { Snd::Water } else { Snd::Blink }, at);
                self.fx.push(Fx::Chips { at, high: 0.8, element: Element::Light, many: 10, from: Vec2::ZERO });
                return;
            }

        // Walking: straight if there is nothing between, else the way round.
        let depth = self.depth();
        let shy = kind.shy();
        let busy = self.foes.iter().filter(|f| f.id != self.foes[i].id && matches!(f.state, State::Wind { .. })).count();
        let foe = &self.foes[i];
        let waiting = foe.wait > 0.0 || busy >= self.at_once();
        let ring = if shy > 0.0 && (throws || gap < shy * 0.6) { shy } else if waiting { mv.reach + 1.3 } else { (mv.reach * 0.62).min(1.7) };
        let mut wish = if sees && (foe.flies() || self.floor.clear(at, hero, foe.wide().min(0.6))) {
            let way = to.normalize_or_zero();
            let side = way.perp() * foe.circle;
            if gap > ring + 0.5 {
                way + side * if waiting && gap < 7.0 { 0.45 } else { 0.0 }
            } else if gap < ring - 0.7 {
                -way * 0.8 + side * 0.4
            } else if waiting || shy > 0.0 {
                side * 0.55
            } else {
                Vec2::ZERO
            }
        } else {
            self.floor.downhill(&self.flow, at).map_or(Vec2::ZERO, |next| (next - at).normalize_or_zero())
        };
        // Doors do not stop it.
        if !sees {
            let cell = Floor::cell(at + wish * 1.6);
            if self.floor.tile(cell) == Tile::Door {
                self.floor.set(cell, Tile::Open);
                self.sound_at(Snd::Door, Floor::middle(cell));
                self.fx.push(Fx::Changed);
            }
        }
        let foe = &mut self.foes[i];
        if wish.length() > 1.0 {
            wish = wish.normalize();
        }
        let learnt = depths::at(depth).pace;
        let fed = if kind.can(Able::Douses) && foe.loot > 0 { 1.3 } else { 1.0 };
        let speed = facts.pace * learnt * fed * if waiting && gap < 6.0 { 0.62 } else { 1.0 };
        foe.pace += (wish * speed - foe.pace) * (1.0 - (-8.0 * dt).exp());
        let before = foe.at;
        foe.at = self.floor.go(foe.at, foe.pace * dt, foe.wide().min(1.2), foe.flies());
        if wish.length() > 0.3 && foe.at.distance(before) < speed * dt * 0.2 {
            foe.circle = -foe.circle;
        }
        let look = if sees { toward(to) } else { toward(foe.pace) };
        foe.yaw += turn(foe.yaw, look).clamp(-5.5 * dt, 5.5 * dt);
        self.mend_and_call(i);
    }

    /// What foes have learnt, this far down.
    fn menace(&self) -> &'static depths::Menace {
        depths::at(self.depth())
    }

    /// How many may be striking at once here.
    fn at_once(&self) -> usize {
        self.menace().at_once
    }

    /// Whether it is its turn: a place among those striking, and a moment of its own.
    fn may_strike(&self, i: usize, mv: &Move, gap: f32, throws: bool) -> bool {
        let (id, whom) = (self.foes[i].id, self.foes[i].whom);
        let others = self.foes.iter().filter(|f| f.id != id && f.whom == whom && matches!(f.state, State::Wind { .. }));
        if others.clone().count() >= self.at_once() + usize::from(throws) && !self.foes[i].kind.is_lord() {
            return false;
        }
        let flight = if throws { gap / 13.0 } else { 0.0 };
        let mut at = mv.wind + flight;
        let mut mine = vec![at];
        for (_, more) in mv.then {
            at += more;
            mine.push(at);
        }
        !others.flat_map(Foe::landings).any(|theirs| mine.iter().any(|m| (m - theirs).abs() < 0.42))
    }

    pub fn begin_blow(&mut self, i: usize, mv: Move) {
        let copies = self.foes[i].kind.can(Able::Copies);
        // It has watched your hands: a heavy weapon makes it slow and hard, a light one quick.
        let heft = if copies { (self.weapon().facts().wind / 0.16).clamp(0.8, 1.7).powf(0.5) } else { 1.0 };
        let menace = self.menace();
        let practice = self.foes[i].practice();
        let mut mv = mv;
        // A guardian's strings are its own; everything else may have learnt another blow.
        if mv.then.is_empty() && !practice && !self.foes[i].kind.is_lord() && mv.omen != Omen::Dart && self.rng.chance(menace.once_more) {
            mv.then = depths::ONCE_MORE;
        }
        mv.wind *= if practice { 1.0 } else { menace.wind };
        let foe = &mut self.foes[i];
        foe.next += 1;
        foe.state = State::Wind { mv, blow: 0, t: 0.0, long: mv.wind * heft };
        let at = foe.at;
        let silent = foe.silent();
        if !silent {
            self.sound_at(if mv.omen == Omen::Diamond { Snd::Grab } else { Snd::Wind }, at);
        }
    }

    fn foe_harm(&self, i: usize, mv: Move) -> f32 {
        let foe = &self.foes[i];
        let copies = if foe.kind.can(Able::Copies) { (self.weapon().facts().wind / 0.16).clamp(0.8, 1.7).powf(0.4) } else { 1.0 };
        foe.harm * mv.harm * copies * if foe.small { 0.6 } else { 1.0 }
    }

    fn foe_lands(&mut self, i: usize, mv: Move, blow: usize) {
        let omen = if blow == 0 { mv.omen } else { mv.then[blow - 1].0 };
        let hero = self.body.at;
        let foe = &self.foes[i];
        let (at, yaw, kind) = (foe.at, foe.yaw, foe.kind);
        if self.many() > 1 {
            let mv = kind.moves(foe.part).iter().position(|m| *m == mv).unwrap_or(0);
            self.lands.push(Land { at: self.world, foe: foe.id, mv: mv as u8, blow: blow as u8 });
        }
        let harm = self.foe_harm(i, mv);
        let to = hero - at;
        let gap = to.length() - foe.wide() - WIDE;
        let off = turn(yaw, toward(to)).abs();
        match omen {
            Omen::Dart => {
                let missile = kind.missile().unwrap_or(Missile::Arrow);
                let element = match missile {
                    Missile::Coal => Element::Fire,
                    Missile::Wisp | Missile::Spark => Element::Light,
                    Missile::Note => Element::Toll,
                    Missile::Salt | Missile::Arrow => Element::None,
                    Missile::Dust => Element::Blood,
                };
                let speed = match missile {
                    Missile::Arrow => 17.0,
                    Missile::Dust => 8.0,
                    _ => 12.0,
                };
                let way = if off < 1.2 { to } else { ahead(yaw) };
                // One that flies past where you are going, now and then, is fair: it leads a little.
                let lead = self.body.pace * (to.length() / speed) * if blow % 2 == 1 { 0.55 } else { 0.0 };
                let from = at + ahead(yaw) * (self.foes[i].wide() + 0.2);
                let id = self.foes[i].id;
                self.throw(from, way + lead, true, missile, speed, harm, element).by = Some(id);
                self.sound_at(Snd::Throw, at);
                return;
            }
            Omen::Triangle => {
                self.fx.push(Fx::Wave { at, radius: mv.reach, element: if kind.can(Able::Kindles) { Element::Fire } else { Element::None } });
                self.fx.push(Fx::Shake((0.5 - gap * 0.04).max(0.1)));
                self.sound_at(Snd::Slam, at);
                if kind.can(Able::Kindles) {
                    let near = at + ahead(yaw) * 2.0;
                    self.fields.push(Field { id: 0, at: near, radius: 2.0, harm: harm * 0.25, element: Element::Fire, left: 4.0, tick: 0.6, theirs: true, whose: self.me });
                }
            }
            _ => self.sound_at(if mv.harm > 1.05 || kind.is_lord() { Snd::BigSwing } else { Snd::Swing }, at),
        }
        // What sweeps, sweeps whoever stands there.
        for id in if matches!(omen, Omen::Ring | Omen::Triangle) { self.ids() } else { vec![self.me] } {
            self.with(id, |g| {
                if !g.far && g.down.is_none() {
                    g.foe_reaches(i, mv, blow);
                }
            });
        }
    }

    /// Whether a blow that has come down got whoever is in hand, and what comes of it.
    pub(super) fn foe_reaches(&mut self, i: usize, mv: Move, blow: usize) {
        let omen = if blow == 0 { mv.omen } else { mv.then[blow - 1].0 };
        let hero = self.body.at;
        let foe = &self.foes[i];
        let (at, yaw, kind) = (foe.at, foe.yaw, foe.kind);
        let harm = self.foe_harm(i, mv);
        let to = hero - at;
        let gap = to.length() - foe.wide() - WIDE;
        let off = turn(yaw, toward(to)).abs();
        let reaches = match omen {
            Omen::Triangle => gap < mv.reach,
            // Under the very feet of it there is no side to be safe at.
            Omen::Diamond => gap < mv.reach * 0.8 && (off < 0.62 || gap < -0.05),
            _ => gap < mv.reach * 0.8 + 0.3 && (off < 0.95 || gap < -0.05),
        };
        let practice = foe.practice();
        // Nothing reaches through a wall or a shut door.
        if !reaches || !self.floor.sees(at, hero) || !practice && self.body.unseen > 0.0 && gap > 1.5 {
            return;
        }
        let through = matches!(omen, Omen::Diamond | Omen::Triangle);
        let taken = self.take_blow(Some(i), harm, through, at, false);
        if practice {
            let said = match taken {
                Taken::Clean => "CLEAN. NOW ANSWER IT.",
                Taken::Perfect => "PERFECT. NOW ANSWER IT.",
                Taken::Dodged => "SAFE, BUT EARLY. WAIT LONGER.",
                Taken::Blocked => "BLOCKED. RAISE IT LATER FOR A PERFECT ONE.",
                Taken::Hit if through => "A BROKEN SHIELD GOES THROUGH YOURS. DODGE.",
                Taken::Hit => "DODGE LATE, OR HOLD THE SHIELD UP.",
            };
            self.note(said);
            self.body.life = self.body.life.max(1.0);
            return;
        }
        // (What was given back may have been the end of it.)
        if taken == Taken::Perfect && self.foes[i].solid() {
            if !self.foes[i].kind.is_lord() {
                self.foes[i].state = State::Rest { t: 1.15 };
            }
            self.foe_shaken(i);
        }
        if taken == Taken::Hit {
            self.foes[i].smug += 1;
            if kind.can(Able::Douses) {
                if !self.keeps_light() {
                    self.save.oil = (self.save.oil - 0.12).max(0.0);
                    self.sound(Snd::LampOut);
                }
                self.foes[i].loot = 1;
            }
            if kind.can(Able::Roots) && omen == Omen::Diamond && !self.sum.has(Perk::Unheld) {
                self.body.rooted = 0.7;
            }
            if kind.can(Able::Kindles) && omen != Omen::Ring && !self.sum.has(Perk::Unheld) {
                self.body.burning = 2.0;
            }
            if kind.can(Able::Steals) {
                let tenth = (self.save.gold / 10).max(1).min(self.save.gold);
                self.save.gold -= tenth;
                (self.foes[i].loot, self.foes[i].robbed) = (tenth.max(1), self.me);
                self.foes[i].state = State::Hunt;
                self.note(format!("THE TAXMAN TOOK {tenth} GOLD. CATCH HIM."));
            }
        }
    }

    /// What some do when their blows are done.
    fn after_blows(&mut self, i: usize) {
        let foe = &self.foes[i];
        let dives = foe.kind.can(Able::Dives) && foe.blink < 3.0 && self.body.at.distance(foe.at) < 14.0;
        if foe.kind.can(Able::Dodges) {
            // Back out of reach, or round.
            let away = (foe.at - self.body.at).normalize_or_zero();
            let side = away.perp() * foe.circle;
            let foe = &mut self.foes[i];
            foe.shove += (away * 0.5 + side) * 4.5 / foe.weight().min(2.0);
        }
        if dives {
            self.foes[i].blink = 0.0;
        }
        if self.foes[i].kind.is_lord() {
            self.lord_gloats(i);
        }
    }

    fn mend_and_call(&mut self, i: usize) {
        let (kind, at) = (self.foes[i].kind, self.foes[i].at);
        if kind.can(Able::Mends) && self.foes[i].blink <= 0.0 {
            let hurt = (0..self.foes.len()).filter(|j| *j != i && self.foes[*j].alive() && self.foes[*j].life < self.foes[*j].max * 0.7 && self.foes[*j].at.distance(at) < 11.0).min_by(|a, b| (self.foes[*a].life / self.foes[*a].max).total_cmp(&(self.foes[*b].life / self.foes[*b].max)));
            if let Some(j) = hurt {
                self.foes[i].blink = 4.0;
                let foe = &mut self.foes[j];
                foe.life = (foe.life + foe.max * 0.3).min(foe.max);
                let to = foe.at;
                self.sound_at(Snd::Heal, to);
                self.fx.push(Fx::Wave { at: to, radius: 1.2, element: Element::Blood });
                self.fx.push(Fx::Wave { at, radius: 0.8, element: Element::Blood });
            }
        }
        if kind.can(Able::Calls) && !self.foes[i].risen {
            self.foes[i].risen = true;
            self.sound_at(Snd::Bell, at);
            self.fx.push(Fx::Wave { at, radius: 6.0, element: Element::Toll });
            for foe in &mut self.foes {
                if foe.at.distance(at) < 20.0 && !foe.kind.is_lord() && !foe.hidden {
                    foe.wake();
                }
            }
        }
    }

    fn run_away(&mut self, i: usize, dt: f32) {
        let hero = self.body.at;
        let heavy = self.strange() == Some(super::omen::Strange::Thief);
        let foe = &mut self.foes[i];
        let away = (foe.at - hero).normalize_or(Vec2::X);
        // Uphill on the field of steps: anywhere farther.
        let here = Floor::cell(foe.at);
        let value = |c: glam::IVec2| self.floor.index(c).map_or(0, |i| if self.flow[i] == u16::MAX { 0 } else { self.flow[i] });
        let next = super::map::AROUND.iter().map(|a| here + *a).max_by_key(|c| value(*c)).filter(|c| value(*c) > value(here));
        let wish = next.map_or(away, |c| (Floor::middle(c) - foe.at).normalize_or_zero());
        foe.pace = wish * foe.kind.facts().pace * 1.15;
        foe.at = self.floor.go(foe.at, foe.pace * dt, foe.wide(), false);
        foe.yaw = toward(foe.pace);
        if foe.at.distance(hero) > if heavy { 58.0 } else { 32.0 } {
            foe.state = State::Dead { t: 9.0 };
            self.note("THE TAXMAN GOT AWAY.");
        }
    }

    /// A place beside or behind the delver where it could stand.
    fn beside_hero(&self, i: usize) -> Option<Vec2> {
        let foe = &self.foes[i];
        // The order it chooses sides in never changes.
        let sides = [1.6f32, -1.6, 2.6, 0.7, -2.6];
        (0..sides.len()).map(|n| sides[(n + foe.next) % sides.len()]).map(|a| {
            let gap = foe.wide() + WIDE + 1.6;
            self.body.at + ahead(self.body.yaw + a) * gap
        }).find(|to| self.floor.tile_at(*to).walks() && self.floor.sees(self.body.at, *to))
    }

    /// Whether what was done to its stance breaks it.
    pub fn foe_shaken(&mut self, i: usize) {
        let foe = &mut self.foes[i];
        if !foe.solid() || matches!(foe.state, State::Reel { .. }) {
            return;
        }
        if foe.stance <= 0.0 {
            foe.state = State::Reel { t: if foe.kind.is_lord() { 2.6 } else { 1.9 } };
            foe.stance = 0.0;
            foe.cracked = true;
            foe.stone = false;
            let (at, high) = (foe.at, foe.tall());
            self.hitstop = self.hitstop.max(0.12);
            self.sound_at(Snd::Reel, at);
            self.fx.push(Fx::Shake(0.35));
            self.fx.push(Fx::Chips { at, high, element: Element::Light, many: 16, from: Vec2::ZERO });
            self.fx.push(Fx::Rumble(0.8, 0.8, 0.16));
        } else if foe.sturdy() < 3.5 && matches!(foe.state, State::Hunt | State::Flinch { .. } | State::Rest { .. }) {
            // The lighter ones are knocked off their thought, though never out of a blow begun.
            let t = if let State::Rest { t } = foe.state { t } else { 0.0 };
            foe.state = State::Flinch { t: 0.3f32.max(t) };
        }
    }

    /// What a kill puts round whoever made it.
    fn wards(&mut self) {
        let marrow = self.sum.get(Perk::Marrow) as f32;
        if marrow > 0.0 && !self.far {
            self.body.ward = (self.body.ward + marrow).min(marrow * 3.0).max(self.body.ward);
        }
        self.stir(super::works::stirs::KILL);
    }

    /// It dies burning, and takes whoever stands by it along ([`Perk::Pyre`]).
    fn go_up(&mut self, at: Vec2) {
        const WIDE: f32 = 3.2;
        const HARM: f32 = 9.0;
        self.fx.push(Fx::Wave { at, radius: WIDE, element: Element::Fire });
        self.sound_at(Snd::Fire, at);
        let harm = self.spell_harm(HARM);
        for j in self.near(at, WIDE) {
            self.harm_foe(j, Hit { harm, shake: 2.0, element: Element::Fire, from: at, by_hand: false, heavy: false, last: false });
        }
    }

    pub fn foe_dies(&mut self, i: usize, finished: bool, reeling: bool) {
        let (kind, at, level) = (self.foes[i].kind, self.foes[i].at, self.foes[i].level);
        if !self.foes[i].alive() || self.foes[i].practice() {
            return;
        }
        if self.foes[i].yields() {
            self.foes[i].life = 1.0;
            return;
        }
        if self.away {
            // It is as good as dead; the machine whose foe it is does the rest.
            let foe = &mut self.foes[i];
            foe.ended = Some((finished, reeling));
            let rises = kind.can(Able::Rises) && !foe.risen && !finished;
            if !rises && !kind.is_lord() {
                self.wards();
                let foe = &mut self.foes[i];
                (foe.life, foe.state, foe.pace) = (0.0, State::Dead { t: 0.0 }, Vec2::ZERO);
                let high = foe.tall() * 0.6;
                self.hitstop = self.hitstop.max(if finished { 0.13 } else { 0.08 });
                self.sound_at(Snd::Kill, at);
                self.fx.push(Fx::Chips { at, high, element: kind.facts().weak, many: 22, from: Vec2::ZERO });
            } else {
                self.foes[i].life = 1.0;
            }
            return;
        }
        if kind.can(Able::Rises) && !self.foes[i].risen && !finished {
            let foe = &mut self.foes[i];
            foe.life = 1.0;
            foe.state = State::Rise { t: 2.6 };
            self.sound_at(Snd::FoeDie, at);
            return;
        }
        // Two of them do not end with the last blow.
        // (Far below, where the stair repeats itself, they are only what is left of them.)
        if matches!(kind, Kind::Mae | Kind::FirstSleeper) && self.floor.number <= regions::BOTTOM {
            self.foes[i].life = 1.0;
            self.foes[i].state = State::Reel { t: YIELDS };
            (self.foes[i].burn, self.foes[i].bleed) = (0.0, 0.0);
            self.shots.clear();
            self.perils.clear();
            self.lord_yields(kind);
            return;
        }
        self.credit(self.foes[i].sore, 0.0, true);
        self.foes[i].life = 0.0;
        self.foes[i].state = State::Dead { t: 0.0 };
        self.foes[i].pace = Vec2::ZERO;
        // The last of a fight goes down slowly, and one has time to see it.
        if self.alone() && !kind.is_lord() && kind != Kind::Straw && (finished || self.foes[i].great) && !self.foes.iter().any(|f| f.alive() && f.awake() && !f.tame && f.at.distance(at) < 16.0) {
            self.crawl = self.crawl.max(if self.foes[i].great { 0.7 } else { 0.35 });
        }
        self.hitstop = self.hitstop.max(if kind.is_lord() { 0.3 } else if finished { 0.13 } else { 0.08 });
        self.sound_at(if kind.is_lord() { Snd::LordDie } else { Snd::Kill }, at);
        let high = self.foes[i].tall() * 0.6;
        self.fx.push(Fx::Chips { at, high, element: kind.facts().weak, many: if kind.is_lord() { 60 } else { 22 }, from: Vec2::ZERO });
        self.everyone(|g| g.save.fell(kind));

        // What the dead leave to the living.
        let (feast, sip) = (self.sum.get(Perk::Feast) as f32, self.sum.get(Perk::Sip) as f32);
        self.body.life = (self.body.life + feast).min(self.body.max_life);
        self.body.spirit = (self.body.spirit + sip + 0.5).min(self.body.max_spirit);
        self.wards();
        let rally = self.sum.get(Perk::Rally) as f32;
        if rally > 0.0 && !self.others.is_empty() && !self.away {
            let me = self.me;
            self.everyone(|g| {
                if g.me != me && g.down.is_none() && g.body.at.distance(at) < 14.0 {
                    g.body.life = (g.body.life + rally).min(g.body.max_life);
                }
            });
        }
        if reeling && self.sum.has(Perk::Reaper) {
            self.body.breath = self.body.max_breath;
        }
        if reeling && self.sum.has(Perk::Encore) && !self.far {
            self.body.life = (self.body.life + self.body.max_life / 6.0).min(self.body.max_life);
        }
        if self.sum.has(Perk::Pyre) && self.foes[i].burn > 0.0 {
            self.go_up(at);
        }
        if self.sum.has(Perk::Wildfire) && self.foes[i].burn > 0.0 {
            for j in self.near(at, 5.0) {
                self.foes[j].burn += 5.0;
            }
            self.fx.push(Fx::Wave { at, radius: 5.0, element: Element::Fire });
        }
        if kind.can(Able::Bursts) {
            self.fx.push(Fx::Wave { at, radius: 3.0, element: Element::Fire });
            self.sound_at(Snd::Fire, at);
            let harm = self.foes[i].harm;
            for j in self.near(at, 3.0) {
                if j != i {
                    let hit = Hit { harm: usual_harm(level) * 1.5, shake: 2.0, element: Element::Fire, from: at, by_hand: false, heavy: false, last: false };
                    self.harm_foe(j, hit);
                }
            }
            if self.body.at.distance(at) < 2.6 {
                self.take_blow(None, harm, false, at, true);
            }
        }
        if kind.can(Able::Splits) && !self.foes[i].small {
            for side in [-0.6, 0.6] {
                let to = self.floor.go(at, Vec2::new(side, 0.2), 0.4, false);
                let id = self.add_foe(kind, to, level);
                if let Some(foe) = self.foes.iter_mut().find(|f| f.id == id) {
                    (foe.small, foe.state, foe.wait) = (true, State::Flinch { t: 0.5 }, 0.8);
                    foe.max *= 0.4;
                    (foe.life, foe.stance) = (foe.max, foe.sturdy());
                }
            }
        }
        let small = self.foes[i].small;
        let stolen = if kind.can(Able::Steals) { self.foes[i].loot } else { 0 };
        self.foe_leaves(kind, at, level, small, stolen > 0);
        if stolen > 0 {
            // Theirs again, and nobody else's: what the others get for catching him is no part of it.
            let whose = self.foes[i].robbed;
            if self.bodies().any(|(id, ..)| id == whose) {
                self.drop_for(whose, at, Loot::Gold(stolen));
            }
        }
        if self.foes[i].great {
            let name = self.foes[i].name();
            self.banner("", format!("{name} IS DEAD. IT HAD BEEN KEEPING SOMETHING."));
            self.sound_at(Snd::Secret, at);
            self.drop_find(at, 7);
            self.drop_find(at, 2);
            let gold = (kind.facts().hits * (3.0 + level)) as u32;
            self.drop_loot(at, Loot::Gold(gold));
            self.teach(kind.facts().hits * 9.0 * (1.0 + 0.25 * (level - 1.0)));
        }
        self.felled(kind);
        self.way_felled();
        self.glory_felled(kind, at);
        self.omen_felled();
        if kind.is_lord() {
            self.lord_falls(kind, at);
        }
    }

    /// `thief`: it had somebody's gold on it.
    fn foe_leaves(&mut self, kind: Kind, at: Vec2, level: f32, small: bool, thief: bool) {
        let size = kind.facts().hits * if small { 0.3 } else { 1.0 };
        self.teach(size * 4.0 * (1.0 + 0.25 * (level - 1.0)) * if kind.is_lord() { 1.6 } else { 1.0 });
        let gold = (size * (0.8 + level * 0.32) * self.rng.range(0.7, 1.3) * if self.strange() == Some(super::omen::Strange::RedHour) { 2.0 } else { 1.0 } * if thief { CAUGHT } else { 1.0 }) as u32;
        if gold > 0 && (kind.is_lord() || thief || self.rng.chance(0.65)) {
            for _ in 0..if kind.is_lord() { 6 } else { 1 } {
                self.drop_loot(at, Loot::Gold(gold.max(1) / if kind.is_lord() { 3 } else { 1 }));
            }
        }
        if small || kind.is_lord() {
            return;
        }
        if kind == Kind::HungryChest {
            self.drop_find(at, 5);
        } else if self.rng.chance(0.07) {
            self.drop_find(at, 0);
        }
        let hurt = self.body.life < self.body.max_life * 0.4;
        if self.rng.chance(if hurt { 0.13 } else { 0.06 }) {
            self.drop_loot(at, Loot::Use(Use::Tonic));
        } else if self.rng.chance(0.07) {
            let thing = [Use::Oil, Use::Cordial, Use::Firepot, Use::Saltbag, Use::Bread][self.rng.below(5)];
            self.drop_loot(at, Loot::Use(thing));
        }
    }

    /// They do not stand inside one another.
    fn part_them(&mut self) {
        for i in 0..self.foes.len() {
            if !self.foes[i].solid() || !self.foes[i].awake() {
                continue;
            }
            for j in 0..i {
                if !self.foes[j].solid() {
                    continue;
                }
                let gap = self.foes[i].at - self.foes[j].at;
                let least = self.foes[i].wide() + self.foes[j].wide() + 0.15;
                if gap.length_squared() < least * least {
                    let push = gap.normalize_or(Vec2::X) * (least - gap.length()) * 0.5;
                    let (wi, wj) = (self.foes[i].wide().min(1.2), self.foes[j].wide().min(1.2));
                    let (fi, fj) = (self.foes[i].flies(), self.foes[j].flies());
                    self.foes[i].at = self.floor.go(self.foes[i].at, push, wi, fi);
                    if self.foes[j].kind != Kind::Straw && !self.foes[j].hidden {
                        self.foes[j].at = self.floor.go(self.foes[j].at, -push, wj, fj);
                    }
                }
            }
            // Guardians change as they are worn down.
            if self.foes[i].kind.is_lord() {
                let part = match self.foes[i].life / self.foes[i].max {
                    x if x > 0.67 => 0,
                    x if x > 0.34 => 1,
                    _ => 2,
                };
                if part > self.foes[i].part && !matches!(self.foes[i].state, State::Reel { .. } | State::Dead { .. } | State::Show { act: Act::Entrance, .. }) && !self.foes[i].airborne() {
                    self.lord_turns(i, part);
                }
            }
        }
    }

    fn lord_turns(&mut self, i: usize, part: usize) {
        let (kind, at, level) = (self.foes[i].kind, self.foes[i].at, self.foes[i].level);
        let foe = &mut self.foes[i];
        (foe.part, foe.next, foe.state, foe.wait) = (part, 0, State::Show { act: Act::Turn, t: 0.0, long: lords::TURN }, 0.5);
        foe.cracked = false;
        foe.stance = foe.sturdy();
        // The first thing the new one does is show what it has.
        (foe.feat_wait, foe.feats) = (lords::TURN + lords::FEAT_AFTER_TURN, 0);
        self.perils.clear();
        self.sound_at(Snd::Gather, at);
        self.fx.push(Fx::Wave { at, radius: 7.0, element: kind.facts().weak });
        self.fx.push(Fx::Shake(0.8));
        if let Some(e) = lords::entrance(kind) {
            self.banner("", e.turns[part.clamp(1, 2) - 1]);
        }
        // It throws you clear, and that is all it does.
        self.everyone(|g| g.body.pace += (g.body.at - at).normalize_or(Vec2::Y) * 9.0 * f32::from(u8::from(g.down.is_none())));
        // Some of its own get up with it: those it is known for, or whoever lives about there.
        let known = kind.facts().able.iter().find_map(|a| if let Able::Rings(small) = a { Some(*small) } else { None });
        let raised = match known {
            Some(_) => 2 + part,
            None if self.nearness().is_some() => 1 + self.others.len() / 2,
            None => 0,
        };
        for n in 0..raised {
            let small = known.unwrap_or_else(|| self.local());
            let way = Vec2::from_angle(n as f32 * 2.2 + 0.4) * 4.5;
            let to = self.floor.go(at, way, 0.5, false);
            if self.floor.tile_at(to).walks() {
                let id = self.add_foe(small, to, level);
                if let Some(foe) = self.foes.iter_mut().find(|f| f.id == id) {
                    foe.wake();
                    (foe.wait, foe.risen) = (1.6, true);
                    foe.life = foe.life.min(usual_harm(level) * 3.0);
                    foe.max = foe.life;
                }
                self.fx.push(Fx::Wave { at: to, radius: 1.0, element: Element::None });
            }
        }
        for able in kind.facts().able {
            match able {
                Able::Darkens if part == 2 => self.everyone(|g| {
                    if !g.sum.has(Perk::Lastlight) {
                        g.save.lamp = false;
                        g.sound(Snd::LampOut);
                        g.note("SOMETHING PINCHED YOUR LAMP OUT. LIGHT IT AGAIN.");
                    }
                }),
                _ => {}
            }
        }
    }
}
