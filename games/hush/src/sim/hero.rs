//! The delver: walking, striking, blocking, dodging, casting. Everything here answers at
//! once or remembers that it was asked: a press a little too early still counts.

use serde::{Deserialize, Serialize};
use super::{
    far::Want,
    foe::{Act, Foe, State},
    game::{EYE, Field, Fx, Game, Input, STEP, Snd},
    map::{Floor, Prop, Tile, ahead, toward, turn},
    save::Save,
    works::{ART_REST, ART_WIND, stirs},
};
use crate::data::{
    arms::{Blow, Element, Path, Special, Weapon},
    foes::{Able, Kind, Missile},
    gear::{Held, Slot, Use, What},
    magic::Spell,
    perks::{Perk, Sum},
};
use glam::Vec2;

/// Two who hit the same reeling thing within so many seconds of each other hit so much harder.
pub(super) const TOGETHER_WITHIN: f32 = 1.2;
pub(super) const TOGETHER: f32 = 1.35;

pub const WALK: f32 = 4.5;
pub const RUN: f32 = 6.9;
/// How hard the feet grip when they are to go the other way.
const TURNS_BACK: f32 = 20.0;
/// Seconds from a walk to a full run.
const INTO_A_RUN: f32 = 0.35;
/// How fast a dodge sets off, and how it slows; and the same for one made out of a run, which goes
/// lower and further.
const DODGE_PACE: f32 = 12.5;
const DODGE_SLOWS: f32 = 1.3;
const SLIDE_PACE: f32 = 13.0;
const SLIDE_SLOWS: f32 = 0.95;
/// The share of a full run from which a dodge is a slide.
const SLIDES_FROM: f32 = 0.6;
/// Metres round a heavy blow that [`Perk::Quake`] shakes, and round a hit that [`Perk::Thunder`] burns.
const QUAKE: f32 = 4.5;
const THUNDER: f32 = 5.5;
/// Seconds of standing still that make the next blow a [`Perk::Stillness`] one.
const POISE: f32 = 0.6;
/// Under a third of life with [`Perk::Lastblood`]: how much faster, and life for each hit.
const CORNERED_HASTE: f32 = 1.2;
const CORNERED_LEECH: f32 = 2.0;
/// Seconds of [`Perk::Spite`].
const SPITE: f32 = 4.0;
/// Of breath, each second of running.
const RUN_BREATH: f32 = 5.0;
/// Across the shoulders.
pub const WIDE: f32 = 0.42;
/// How long a press is remembered.
const REMEMBER: f32 = 0.22;
/// A dodge: how long, how much of it nothing can touch, and how late a clean one is.
pub const DODGE: f32 = 0.42;
pub const SAFE: f32 = 0.27;
pub const CLEAN: f32 = 0.15;
/// How far a shared spell carries, in metres.
pub(super) const SHARED: f32 = 11.0;
/// A block raised this short a time before the blow is a perfect one.
pub const PERFECT: f32 = 0.17;
/// Seconds a clean dodge or a perfect block leaves to answer in.
pub const ANSWER: f32 = 1.6;
/// The weapon in the other set comes round with a blow of its own: how long after the
/// swap it can be asked for, and how long until it can be done again.
pub const FLOW: f32 = 0.75;
pub const FLOW_WAIT: f32 = 3.5;
/// How much of its rest a blow needs before the next one can begin.
const CHAIN: f32 = 0.48;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Do {
    #[default]
    Stand,
    /// Which blow of the string (or the heavy one), and whether it has landed.
    Strike { blow: usize, heavy: bool, landed: bool },
    Dodge { way: Vec2 },
    Cast { spell: Spell, said: bool },
    /// The calling's own.
    Art { said: bool },
    Drink { thing: Use, done: bool },
    Stagger { long: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Light,
    Heavy,
    Dodge,
    Cast,
    Item,
    Swap,
    Art,
}

const ASKS: usize = 7;
/// How far off the whistle still sounds near, in metres.
const WHISTLE: f32 = 24.0;

#[derive(Clone, Debug)]
pub struct Body {
    pub at: Vec2,
    pub pace: Vec2,
    pub yaw: f32,
    pub pitch: f32,
    pub life: f32,
    pub spirit: f32,
    pub breath: f32,
    /// Ran until there was none left, and has to get some back before running again.
    pub winded: bool,
    /// The floor on which they last got up by themselves.
    pub rose: Option<u16>,
    pub max_life: f32,
    pub max_spirit: f32,
    pub max_breath: f32,
    pub now: Do,
    /// Seconds into it.
    pub t: f32,
    /// The next blow of the string, and how long since the last.
    pub string: usize,
    pub since_blow: f32,
    pub since_breath: f32,
    pub since_hurt: f32,
    pub blocking: bool,
    pub block_for: f32,
    pub since_block: f32,
    /// Seconds left to answer a clean dodge or a perfect block in.
    pub answer: f32,
    pub lock: Option<u32>,
    pub ward: f32,
    pub balm: (f32, f32),
    pub fury: (f32, f32),
    pub unseen: f32,
    pub rooted: f32,
    pub bread: f32,
    pub burning: f32,
    pub rhythm: u32,
    /// Blows landed in all, and the last foe to draw blood.
    pub landed: u32,
    pub grudge: Option<u32>,
    /// Perfect blocks since the last guardian.
    pub turned_aside: u32,
    pub still: f32,
    pub walked: f32,
    pub swapped: f32,
    /// Seconds left to land a switch blow in, and until there can be another.
    pub flow: f32,
    pub flow_wait: f32,
    /// What was pressed while a blow held everything still, for as soon as it lets go.
    pub(super) late: Input,
    /// They stood quite still before this blow.
    poised: bool,
    /// This blow is one, and what its wind-up is multiplied by.
    pub turned: bool,
    pub quick: f32,
    /// How far into a run they are, 0..1; and that this dodge was made out of one.
    pub stride: f32,
    pub slides: bool,
    /// How much of the art is ready, 0..1.
    pub art: f32,
    /// Seconds left of being angry about having been hurt ([`Perk::Spite`]).
    pub spite: f32,
    /// Dodged into somebody, and not yet out of them.
    within: bool,
    asked: [f32; ASKS],
    light_for: f32,
    pub tricks: super::tricks::Tricks,
}

impl Body {
    pub fn new(save: &Save, sum: &Sum, at: Vec2, yaw: f32) -> Self {
        let (max_life, max_spirit, max_breath) = (save.max_life(sum), save.max_spirit(sum), save.max_breath(sum));
        Self {
            at, yaw, pitch: 0.0, pace: Vec2::ZERO, life: save.life.min(max_life), spirit: save.spirit.min(max_spirit), breath: max_breath, winded: false, rose: None, max_life, max_spirit, max_breath,
            late: Input::default(), poised: false, now: Do::Stand, t: 0.0, string: 0, since_blow: 9.0, since_breath: 9.0, since_hurt: 99.0, blocking: false, block_for: 0.0, since_block: 9.0, answer: 0.0,
            lock: None, ward: 0.0, balm: (0.0, 0.0), fury: (0.0, 0.0), unseen: 0.0, rooted: 0.0, bread: 0.0, burning: 0.0, rhythm: 0, landed: 0, grudge: None, turned_aside: 0, still: 0.0, walked: 0.0,
            swapped: 9.0, flow: 0.0, flow_wait: 0.0, turned: false, quick: 1.0, stride: 0.0, slides: false, art: 0.0, spite: 0.0, within: false, asked: [9.0; ASKS], light_for: 0.0, tricks: Default::default(),
        }
    }

    pub fn ahead(&self) -> Vec2 {
        ahead(self.yaw)
    }

    /// Whether nothing can touch them, and whether a blow now would be dodged cleanly.
    pub fn safe(&self, sum: &Sum, window: f32) -> (bool, bool) {
        match self.now {
            Do::Dodge { .. } => (self.t < SAFE * window.max(1.0), self.t < CLEAN * window * sum.more(Perk::Clean)),
            Do::Art { said: false } => (true, false),
            _ => (false, false),
        }
    }

    fn waits(&self, ask: Ask) -> bool {
        self.asked[ask as usize] < REMEMBER
    }
    fn take(&mut self, ask: Ask) -> bool {
        let waits = self.waits(ask);
        if waits {
            self.asked[ask as usize] = 9.0;
        }
        waits
    }
    pub(super) fn begin(&mut self, now: Do) {
        (self.now, self.t) = (now, 0.0);
    }
}

/// One blow as it will be made: with what, and by which hand.
#[derive(Clone, Copy, Debug)]
pub struct Swing {
    pub blow: &'static Blow,
    pub weapon: Weapon,
    /// The other hand's.
    pub off: bool,
    pub last: bool,
}

/// How the two hands are used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hands {
    /// A weapon made for both.
    Long,
    /// One weapon, and the other hand on it too.
    Both,
    /// A weapon in each.
    Two,
    /// A weapon, and something else.
    Beside,
}

/// How a hit is made: what to count beside the harm itself.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub harm: f32,
    pub shake: f32,
    pub element: Element,
    pub from: Vec2,
    /// A blow of a weapon in the hand (rather than a spell or a fire).
    pub by_hand: bool,
    pub heavy: bool,
    pub last: bool,
}

impl Save {
    pub fn weapon(&self) -> Weapon {
        match self.arm().map(|a| a.what) {
            Some(What::Arm(weapon)) => weapon,
            _ => Weapon::Dagger,
        }
    }

    /// What the other hand holds, if anything, and if it is free to.
    pub fn other_hand(&self) -> Option<What> {
        self.other().map(|t| t.what)
    }

    pub fn has_shield(&self) -> bool {
        self.other_hand().is_some_and(|w| match w {
            What::Worn(Slot::Shield) => true,
            What::Held(h) => h.is_shield(),
            _ => false,
        })
    }

    pub fn hands_in_use(&self) -> Hands {
        match self.other_hand() {
            _ if self.weapon().facts().two_hands => Hands::Long,
            None => Hands::Both,
            Some(What::Arm(_)) => Hands::Two,
            Some(_) => Hands::Beside,
        }
    }

    /// How many blows the string has. With two blades every other one is the other hand's.
    pub fn string_len(&self) -> usize {
        let n = self.weapon().facts().string.len();
        if self.hands_in_use() == Hands::Two { n * 2 - 1 } else { n }
    }

    pub fn swing(&self, n: usize, heavy: bool) -> Swing {
        let weapon = self.weapon();
        let w = weapon.facts();
        if heavy {
            return Swing { blow: &w.heavy, weapon, off: false, last: false };
        }
        let n = n % self.string_len();
        let last = n + 1 == self.string_len();
        match self.other_hand() {
            Some(What::Arm(other)) if !w.two_hands => {
                if n.is_multiple_of(2) {
                    return Swing { blow: &w.string[n / 2], weapon, off: false, last };
                }
                // Its own finisher is never the other hand's to use.
                let o = other.facts();
                Swing { blow: &o.string[(n / 2) % (o.string.len() - 1).max(1)], weapon: other, off: true, last }
            }
            _ => Swing { blow: &w.string[n], weapon, off: false, last },
        }
    }
}

impl Game {
    pub fn weapon(&self) -> Weapon {
        self.save.weapon()
    }

    pub fn other_hand(&self) -> Option<What> {
        self.save.other_hand()
    }
    pub fn has_shield(&self) -> bool {
        self.save.has_shield()
    }
    pub fn hands(&self) -> Hands {
        self.save.hands_in_use()
    }
    pub fn string_len(&self) -> usize {
        self.save.string_len()
    }
    pub fn swing(&self, n: usize, heavy: bool) -> Swing {
        self.save.swing(n, heavy)
    }

    /// Takes note of what was asked, even while the world holds still.
    pub(super) fn hear(&mut self, input: &Input) {
        let b = &mut self.body;
        for (ask, on) in [(Ask::Light, input.light), (Ask::Heavy, input.heavy), (Ask::Dodge, input.dodge), (Ask::Cast, input.cast), (Ask::Item, input.item), (Ask::Swap, input.swap), (Ask::Art, input.art)] {
            let asked = &mut b.asked[ask as usize];
            *asked = if on { 0.0 } else { *asked + STEP };
        }
        b.light_for = if input.light_held { b.light_for + STEP } else { 0.0 };
        (b.yaw, b.pitch) = (input.yaw, input.pitch);
    }

    pub(super) fn hero_step(&mut self, input: &Input, dt: f32) {
        self.timers(dt);
        self.lock_on(input);
        if input.spell_step != 0 && !self.save.ready.is_empty() {
            let n = self.save.ready.len() as i32;
            self.save.ready_at = (i32::from(self.save.ready_at) + input.spell_step).rem_euclid(n) as u8;
            self.sound(Snd::Move);
        }
        if input.item_step != 0 {
            let n = Use::ALL.len() as i32;
            let mut at = i32::from(self.save.ready_use);
            for _ in 0..n {
                at = (at + input.item_step).rem_euclid(n);
                if self.save.uses[at as usize] > 0 {
                    break;
                }
            }
            self.save.ready_use = at as u8;
            self.sound(Snd::Move);
        }
        if input.ping {
            self.point_out(input.yaw, input.pitch);
        }
        if input.lamp {
            self.save.lamp = !self.save.lamp;
            self.sound(Snd::Lamp);
            if self.save.lamp {
                self.flash();
            }
            self.flow_from = glam::IVec2::MIN;
        }
        if input.act && self.fallen_near().is_none() && !matches!(self.body.now, Do::Stagger { .. }) {
            if self.prompt().is_none() && let Some(id) = self.hurt_near() {
                self.nurse(id);
            } else {
                self.act();
            }
            if self.paused() {
                return;
            }
        }

        self.body.t += dt;
        let t = self.body.t;
        match self.body.now {
            Do::Stand => {}
            Do::Strike { blow, heavy, landed } => {
                let (blow_facts, wind, rest) = self.timing(blow, heavy);
                if !landed && t >= wind {
                    self.body.now = Do::Strike { blow, heavy, landed: true };
                    self.land(blow_facts, blow, heavy);
                }
                if t >= wind + rest {
                    self.body.begin(Do::Stand);
                }
            }
            Do::Dodge { .. } if t >= DODGE => self.body.begin(Do::Stand),
            Do::Dodge { .. } => {}
            Do::Cast { spell, said } => {
                let say = spell.facts().say / self.sum.more(Perk::Quicktongue);
                if !said && t >= say {
                    self.body.now = Do::Cast { spell, said: true };
                    self.speak(spell);
                }
                if t >= say + 0.22 {
                    self.body.begin(Do::Stand);
                }
            }
            Do::Art { said } => {
                if !said && t >= ART_WIND {
                    self.body.now = Do::Art { said: true };
                    self.let_art_go();
                }
                if t >= ART_WIND + ART_REST {
                    self.body.begin(Do::Stand);
                }
            }
            Do::Drink { thing, done } => {
                if !done && t >= 0.75 {
                    self.body.now = Do::Drink { thing, done: true };
                    self.swallow(thing);
                }
                if t >= 1.0 {
                    self.body.begin(Do::Stand);
                }
            }
            Do::Stagger { long } => {
                if t >= long {
                    self.body.begin(Do::Stand);
                }
            }
        }
        self.choose(input);
        self.guard(input, dt);
        self.walk(input, dt);
        self.tricks_step(matches!(self.body.now, Do::Dodge { .. }), dt);
    }

    fn timers(&mut self, dt: f32) {
        let regen = self.sum.get(Perk::Mending) as f32 / 10.0;
        let lungs = self.sum.more(Perk::Lungs);
        let fire = self.by_friends(Perk::Campfire) as f32 / 10.0;
        let b = &mut self.body;
        for t in [&mut b.since_blow, &mut b.since_breath, &mut b.since_hurt, &mut b.since_block, &mut b.swapped] {
            *t += dt;
        }
        for t in [&mut b.flow, &mut b.flow_wait, &mut b.answer, &mut b.unseen, &mut b.rooted, &mut b.bread, &mut b.burning, &mut b.fury.1, &mut b.spite] {
            *t = (*t - dt).max(0.0);
        }
        if b.since_blow > 0.55 && matches!(b.now, Do::Stand) {
            b.string = 0;
        }
        let wait = if b.blocking { 0.9 } else { 0.55 };
        if b.since_breath > wait && !matches!(b.now, Do::Strike { .. } | Do::Dodge { .. }) {
            let share = if b.blocking { 0.35 } else { 1.0 } * if b.bread > 0.0 { 2.0 } else { 1.0 };
            b.breath = (b.breath + 34.0 * lungs * share * dt).min(b.max_breath);
            b.winded &= b.breath < 20.0;
        }
        let mut heal = (regen + fire) * dt;
        if b.balm.1 > 0.0 {
            heal += b.balm.0 * dt;
            b.balm.1 -= dt;
        }
        if b.bread > 0.0 {
            heal += b.max_life * 0.004 * dt;
        }
        b.life = (b.life + heal).min(b.max_life);
        let burning = b.burning > 0.0;
        if burning {
            b.life -= b.max_life * 0.035 * dt;
        }
        // A ward wears thin by itself.
        b.ward = (b.ward - 0.8 * dt).max(0.0);
        if burning {
            self.not_yet();
        }
    }

    /// The lock: on the foe nearest the middle of the view, off again if it dies or hides.
    fn lock_on(&mut self, input: &Input) {
        let (at, yaw) = (self.body.at, self.body.yaw);
        let candidates = |game: &Self, skip: Option<u32>| {
            let mut all: Vec<(f32, u32)> = game.foes.iter().filter(|f| f.shows() && Some(f.id) != skip && f.at.distance(at) < 17.0 && game.floor.sees(at, f.at))
                .map(|f| (turn(yaw, toward(f.at - at)), f.id)).collect();
            all.sort_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
            all
        };
        if input.lock {
            self.body.lock = match self.body.lock {
                Some(_) => None,
                None => candidates(self, None).first().filter(|(a, _)| a.abs() < 0.9).map(|(_, id)| *id),
            };
            let sound = if self.body.lock.is_some() { Snd::Accept } else { Snd::Back };
            self.sound(sound);
        }
        let Some(id) = self.body.lock else { return };
        if input.lock_step != 0 {
            // The next one round to that side.
            let next = candidates(self, Some(id)).into_iter().filter(|(a, _)| if input.lock_step > 0 { *a < -0.02 } else { *a > 0.02 }).map(|(_, id)| id).next();
            if next.is_some() {
                self.body.lock = next;
                self.sound(Snd::Move);
            }
        }
        let gone = self.foes.iter().find(|f| f.id == id).is_none_or(|f| !f.alive() || f.at.distance(at) > 21.0);
        if gone {
            // On to the next one near, so a fight with three does not take three presses.
            self.body.lock = candidates(self, Some(id)).into_iter().find(|(a, id)| a.abs() < 1.2 && self.foes.iter().any(|f| f.id == *id && f.awake() && f.at.distance(at) < 9.0)).map(|(_, id)| id);
        }
    }

    /// A blow's facts, and the seconds before and after it.
    pub fn timing(&self, blow: usize, heavy: bool) -> (&'static Blow, f32, f32) {
        let s = self.swing(blow, heavy);
        let w = s.weapon.facts();
        // Two blades keep each other company; a hand more on the haft takes a moment.
        let (wind, rest) = match self.hands() {
            Hands::Two if s.off => (0.80, 0.85),
            Hands::Two => (0.95, 0.90),
            Hands::Both => (1.06, 1.0),
            _ => (1.0, 1.0),
        };
        let fast = self.sum.more(Perk::Haste) * self.body.tricks.hurry() * if self.cornered() { CORNERED_HASTE } else { 1.0 };
        (s.blow, w.wind * s.blow.wind * wind * self.body.quick / fast, w.rest * s.blow.rest * rest / fast)
    }

    /// Whether what is being done can be left for something else now.
    fn can_leave(&self, to: Ask) -> bool {
        let b = &self.body;
        match b.now {
            Do::Stand => true,
            Do::Strike { blow, heavy, landed } => {
                let (_, wind, rest) = self.timing(blow, heavy);
                match to {
                    // Out of a blow at any time but the last moment before it lands.
                    Ask::Dodge => landed || b.t < wind * 0.75,
                    // The other weapon comes round out of the blow that has just landed.
                    Ask::Swap => landed,
                    Ask::Light | Ask::Heavy => landed && b.t > wind + rest * CHAIN,
                    _ => landed && b.t > wind + rest * 0.7,
                }
            }
            Do::Dodge { .. } => match to {
                Ask::Dodge => b.t > 0.34,
                Ask::Light | Ask::Heavy => b.t > 0.25,
                Ask::Swap => true,
                _ => b.t > 0.36,
            },
            Do::Cast { said, .. } => said || to == Ask::Dodge,
            Do::Art { said } => said && b.t > ART_WIND + ART_REST * 0.4,
            Do::Drink { done, .. } => done || to == Ask::Dodge,
            Do::Stagger { .. } => false,
        }
    }

    fn choose(&mut self, input: &Input) {
        // By its own button, or by a heavy blow asked for from behind the guard.
        let art = self.body.waits(Ask::Art) || input.block && self.body.waits(Ask::Heavy) && self.art_ready();
        if art && self.can_leave(Ask::Dodge) {
            self.body.take(Ask::Art);
            if self.art_ready() {
                self.body.take(Ask::Heavy);
                return self.begin_art();
            }
            self.sound(Snd::Deny);
        }
        if self.body.waits(Ask::Dodge) && self.can_leave(Ask::Dodge) && self.body.rooted <= 0.0 {
            self.body.take(Ask::Dodge);
            if self.spend(18.0 * self.sum.less(Perk::Nimble)) {
                let side = if input.walk.length() > 0.25 { input.walk.normalize() } else { Vec2::new(0.0, -1.0) };
                let way = ahead(self.body.yaw) * side.y + ahead(self.body.yaw).perp() * side.x;
                self.body.slides = self.body.stride > SLIDES_FROM && side.y > 0.3;
                self.body.begin(Do::Dodge { way });
                self.body.blocking = false;
                self.sound(Snd::Dodge);
            }
            return;
        }
        // Holding the light button through a string ends it with the heavy blow.
        let held = self.body.light_for > 0.34 && matches!(self.body.now, Do::Strike { heavy: false, landed: true, .. });
        if (self.body.waits(Ask::Heavy) || held) && self.can_leave(Ask::Heavy) {
            self.body.take(Ask::Heavy);
            self.body.take(Ask::Light);
            self.body.light_for = 0.0;
            self.strike(0, true);
            return;
        }
        if self.body.waits(Ask::Light) && self.can_leave(Ask::Light) {
            self.body.take(Ask::Light);
            let next = self.body.string % self.string_len();
            self.strike(next, false);
            return;
        }
        if self.body.waits(Ask::Cast) && self.can_leave(Ask::Cast) {
            self.body.take(Ask::Cast);
            self.cast();
        } else if self.body.waits(Ask::Item) && self.can_leave(Ask::Item) {
            self.body.take(Ask::Item);
            self.use_ready();
        } else if self.body.waits(Ask::Swap) && self.can_leave(Ask::Swap) {
            self.body.take(Ask::Swap);
            if self.save.hands.iter().all(Option::is_some) {
                // Out of a blow that found somebody, or out of a dodge, it comes round swinging.
                let b = &mut self.body;
                let moving = matches!(b.now, Do::Dodge { .. }) || b.since_blow < 0.6 || b.answer > 0.0;
                if moving && b.flow_wait <= 0.0 {
                    b.flow = FLOW;
                }
                if matches!(b.now, Do::Strike { .. }) {
                    b.begin(Do::Stand);
                }
                self.save.hand ^= 1;
                self.body.string = 0;
                self.body.swapped = 0.0;
                self.tally();
                self.sound(if self.body.flow > 0.0 { Snd::Draw } else { Snd::Move });
            }
        }
    }

    /// Spends breath. One can always do one thing more than there is breath for, and pays.
    pub fn spend(&mut self, breath: f32) -> bool {
        if self.body.breath <= 0.0 {
            self.sound(Snd::Tired);
            return false;
        }
        self.body.breath = (self.body.breath - breath).max(-20.0);
        self.body.since_breath = 0.0;
        true
    }

    fn strike(&mut self, blow: usize, heavy: bool) {
        // A switch blow is the last of the new weapon's string, before the others.
        let turned = self.body.flow > 0.0 && !heavy;
        let blow = if turned { self.string_len() - 1 } else { blow };
        let made = self.swing(blow, heavy);
        let w = made.weapon.facts();
        if !self.spend(w.breath * if heavy { 1.7 } else if made.off { 0.75 } else { 1.0 } * self.sum.less(Perk::Ease)) {
            return;
        }
        let dodging = matches!(self.body.now, Do::Dodge { .. });
        let farther = self.trick_strike(heavy, dodging, w.shot == 0.0);
        self.body.turned = turned;
        // The step into the blow is not moving about.
        self.body.poised = self.body.still > POISE;
        self.body.quick = if turned { 0.62 } else if dodging { 0.78 } else { 1.0 };
        if turned {
            (self.body.flow, self.body.flow_wait) = (0.0, FLOW_WAIT);
        }
        let (facts, wind, rest) = self.timing(blow, heavy);
        self.body.begin(Do::Strike { blow, heavy, landed: false });
        self.body.blocking = false;
        self.body.string = if heavy || turned { 0 } else { blow + 1 };
        self.sound(if w.shot > 0.0 { Snd::Loose } else if wind > 0.3 { Snd::BigSwing } else { Snd::Swing });
        self.fx.push(Fx::Swing(facts.path, wind, wind + rest));
        // The feet carry the blow to whoever it is meant for.
        if w.shot == 0.0 {
            let (at, way) = (self.body.at, self.body.ahead());
            let near = self.foes.iter().filter(|f| f.shows()).map(|f| (f.at - at, f.wide())).filter(|(to, wide)| to.length() - wide < w.reach + 1.8 + farther && to.normalize_or_zero().dot(way) > 0.8).min_by(|a, b| a.0.length().total_cmp(&b.0.length()));
            let step = match near {
                Some((to, wide)) => (to.length() - wide - w.reach * 0.6).clamp(0.0, facts.step + 1.2 + farther),
                None => facts.step * 0.6 + farther * 0.6,
            };
            self.body.pace = way * step / wind.max(0.1) * 1.5;
        }
    }

    fn walk(&mut self, input: &Input, dt: f32) {
        let b = &self.body;
        let fast = self.sum.more(Perk::Stride) * self.body.tricks.hurry().sqrt();
        let share = match b.now {
            Do::Stand if b.blocking => if self.other_hand() == Some(What::Held(Held::Tower)) { 0.38 } else { 0.55 },
            Do::Stand => 1.0,
            Do::Strike { landed: false, .. } => 0.35,
            Do::Strike { .. } => 0.55,
            Do::Cast { .. } => 0.6,
            Do::Art { .. } => 0.25,
            Do::Drink { .. } => 0.45,
            Do::Stagger { .. } => 0.2,
            Do::Dodge { .. } => 0.0,
        };
        let running = input.sprint && input.walk.y > 0.3 && matches!(b.now, Do::Stand) && !b.blocking && !b.winded;
        if running && !self.in_town() {
            // A little of the same breath that blows and dodges are made of.
            let cost = RUN_BREATH * self.sum.less(Perk::Ease) * dt;
            let b = &mut self.body;
            b.breath = (b.breath - cost).max(0.0);
            b.since_breath = b.since_breath.min(0.35);
            b.winded = b.breath <= 0.0;
        }
        let b = &self.body;
        let wet = self.floor.tile_at(b.at) == Tile::Water;
        self.body.stride = if running { (self.body.stride + dt / INTO_A_RUN).min(1.0) } else { (self.body.stride - dt * 6.0).max(0.0) };
        let b = &self.body;
        let speed = (WALK + (RUN - WALK) * b.stride) * fast * share * if wet { 0.72 } else { 1.0 } * if b.rooted > 0.0 { 0.0 } else { 1.0 };
        let way = ahead(b.yaw);
        let wish = (way * input.walk.y + way.perp() * input.walk.x).clamp_length_max(1.0) * speed;
        let b = &mut self.body;
        if let Do::Dodge { way } = b.now {
            // Fast out, soft landing.
            let p = (b.t / DODGE).clamp(0.0, 1.0);
            let (pace, slows) = if b.slides { (SLIDE_PACE, SLIDE_SLOWS) } else { (DODGE_PACE, DODGE_SLOWS) };
            b.pace = way * pace * (1.0 - p).powf(slows) * if b.rooted > 0.0 { 0.0 } else { 1.0 };
        } else {
            let grip = if matches!(b.now, Do::Strike { .. }) { 6.0 } else if wish == Vec2::ZERO { 16.0 } else if b.pace.dot(wish) < 0.0 { TURNS_BACK } else { 13.0 };
            b.pace += (wish - b.pace) * (1.0 - (-grip * dt).exp());
        }
        let from = b.at;
        let mut to = b.at + b.pace * dt;
        let dodging = matches!(b.now, Do::Dodge { .. });
        let mut within = false;
        for foe in &self.foes {
            if !foe.solid() || dodging && foe.wide() < 0.7 {
                within |= foe.solid() && to.distance(foe.at) < foe.wide() + WIDE;
                continue;
            }
            let gap = to - foe.at;
            let least = foe.wide() + WIDE;
            if gap.length() < least {
                // Come out of a dodge inside something, one is eased out of it, not thrown. One
                // that runs at you still carries you before it.
                within = true;
                let fast = if self.body.within { 5.0 } else { 12.0 };
                let least = least.min(from.distance(foe.at) + fast * dt).max(gap.length());
                to = foe.at + gap.normalize_or(Vec2::X) * least;
            }
        }
        self.body.within = within && (dodging || self.body.within);
        for p in &self.floor.props {
            if let Some(wide) = p.prop.bulk(p.used) {
                let gap = to - p.at;
                if gap.length() < wide + WIDE {
                    to = p.at + gap.normalize_or(Vec2::X) * (wide + WIDE);
                }
            }
        }
        self.body.at = self.floor.go(from, to - from, WIDE, false);
        let moved = self.body.at.distance(from);
        self.body.still = if moved < 0.004 { self.body.still + dt } else { 0.0 };
        if !dodging {
            let before = (self.body.walked / 2.1).floor();
            self.body.walked += moved;
            if (self.body.walked / 2.1).floor() > before {
                self.sound(if wet { Snd::WetStep } else { Snd::Step });
            }
        }
        self.walk_flow();
    }

    fn guard(&mut self, input: &Input, dt: f32) {
        let can = matches!(self.body.now, Do::Stand) || matches!(self.body.now, Do::Strike { .. }) && self.can_leave(Ask::Cast) || matches!(self.body.now, Do::Dodge { .. }) && self.body.t > 0.3;
        let up = input.block && can;
        if up && !self.body.blocking {
            self.body.block_for = 0.0;
            if !matches!(self.body.now, Do::Stand) {
                self.body.begin(Do::Stand);
            }
        }
        if !up && self.body.blocking {
            self.body.since_block = 0.0;
        }
        self.body.blocking = up;
        if up {
            self.body.block_for += dt;
        }
    }

    /// How much of a blow the guard stops.
    pub fn guards(&self) -> f32 {
        let base = match self.other_hand() {
            _ if self.weapon().facts().two_hands => 0.42,
            Some(What::Worn(Slot::Shield)) => 0.60,
            Some(What::Held(Held::Tower)) => 0.76,
            Some(What::Held(Held::Buckler)) => 0.46,
            Some(What::Arm(_)) => 0.34,
            _ => 0.42,
        };
        (base + self.sum.get(Perk::Guard) as f32 / 100.0 * if self.has_shield() { 1.0 } else { 0.5 }).min(0.96)
    }

    /// Friends on their feet and near enough to count.
    pub fn company(&self) -> impl Iterator<Item = &super::party::Soul> {
        self.others.iter().filter(|o| o.down.is_none() && o.body.at.distance(self.body.at) < 12.0)
    }

    /// What those near have learned that does one good.
    fn by_friends(&self, perk: Perk) -> i32 {
        self.company().map(|o| o.sum.get(perk)).sum()
    }

    /// Little enough life left for [`Perk::Lastblood`].
    fn cornered(&self) -> bool {
        self.sum.has(Perk::Lastblood) && self.body.life < self.body.max_life / 3.0
    }

    /// Everything that makes a hand's blow harder, before who it lands on.
    pub fn might(&self) -> f32 {
        let b = &self.body;
        let mut more = self.sum.more(Perk::Might);
        if b.fury.1 > 0.0 {
            more *= 1.0 + b.fury.0 / 100.0;
        }
        if self.ways.now.round {
            more *= super::doors::ROUND_MIGHT;
        }
        if b.spite > 0.0 {
            more *= self.sum.more(Perk::Spite);
        }
        if self.sum.has(Perk::Wrath) {
            more *= 1.0 + 0.4 * (1.0 - b.life / b.max_life);
        }
        if self.sum.has(Perk::Glass) {
            more *= 2.0;
        }
        if self.sum.has(Perk::Blaze) && self.save.lamp {
            more *= 1.0 + 0.25 * self.save.oil.clamp(0.0, 1.0);
        }
        if self.sum.has(Perk::Blackheart) && !(self.save.lamp && self.save.oil > 0.0) {
            more *= 1.35;
        }
        if self.sum.has(Perk::Carrion) {
            more *= 1.0 + 0.02 * self.night.felled.min(20) as f32;
        }
        if self.sum.has(Perk::Kin) && self.others.iter().any(|o| o.down.is_none() && o.body.at.distance(b.at) < 12.0) {
            more *= self.sum.more(Perk::Kin);
        }
        if self.others.iter().any(|o| o.down.is_some()) {
            more *= self.sum.more(Perk::Anger);
        }
        let own = self.sum.has(Perk::Chorus);
        more *= 1.0 + 0.10 * self.company().filter(|o| own || o.sum.has(Perk::Chorus)).count() as f32;
        if self.sum.has(Perk::Rhythm) {
            more *= 1.0 + 0.03 * b.rhythm.min(10) as f32;
        }
        more
    }

    /// A blow reaches where it was going.
    fn land(&mut self, blow: &'static Blow, index: usize, heavy: bool) {
        self.body.since_blow = 0.0;
        let made = self.swing(index, heavy);
        let before = self.body.landed;
        let weapon = made.weapon.facts();
        let of = |t: Option<&crate::data::gear::Thing>| t.map_or(0.0, |t| t.harm());
        let (main, off) = (of(self.save.arm()).max(1.0), of(self.save.other()) * 0.80 * self.sum.more(Perk::Offhand));
        let last = made.last;
        // Both blades end a string, and both are in a heavy blow.
        let harm = match self.hands() {
            Hands::Two if made.off => off,
            Hands::Two if last || heavy => main + off * 0.45,
            Hands::Both => main * 1.16 * self.sum.more(Perk::Grip),
            Hands::Long => main * self.sum.more(Perk::Grip),
            _ => main,
        };
        let turned = self.body.turned;
        let mut hit = Hit {
            harm: harm * blow.harm * self.might() * if heavy { self.sum.more(Perk::Heavy) } else { 1.0 } * if turned { 1.25 * self.sum.more(Perk::Switch) } else { 1.0 },
            shake: weapon.shake * blow.harm.max(1.0) * self.sum.more(Perk::Shake) * if heavy { 1.3 } else { 1.0 } * match self.hands() { Hands::Both => 1.2, _ => 1.0 } * if turned { 1.4 } else { 1.0 },
            element: weapon.element, from: self.body.at, by_hand: true, heavy, last,
        };
        if self.sum.has(Perk::Stillness) && self.body.poised {
            hit.harm *= 1.6;
        }
        self.trick_blow(&mut hit);
        let way = self.body.ahead();
        if weapon.shot > 0.0 && blow.path == Path::Shot {
            // What a bow or a staff looses is aimed a little for you.
            let aim = self.aim(30.0, 0.05);
            let spread: &[f32] = if blow.special == Special::Fan { &[-0.16, 0.0, 0.16] } else { &[0.0] };
            let missile = if weapon.element == Element::Light { Missile::Wisp } else { Missile::Arrow };
            for aside in spread {
                let shot = self.loose(aim, *aside, missile, weapon.shot, hit.harm, weapon.element);
                shot.shake = hit.shake;
                shot.pierce = blow.special == Special::Pierce;
                shot.blast = if blow.special == Special::Ring { 2.6 } else { 0.0 };
                (shot.left, shot.heavy, shot.last) = (1.6, heavy, last);
            }
            if heavy {
                self.blow_shakes(hit, &[]);
            }
            if last {
                self.string_done(harm);
            }
            return;
        }
        let round = matches!(blow.special, Special::Round | Special::Ground | Special::Ring);
        let reach = weapon.reach + if blow.special == Special::Ground { 0.6 } else { 0.0 } + if blow.special == Special::Pierce { 1.2 } else { 0.0 };
        let struck = self.strike_near(reach, if round { 180.0 } else { weapon.arc }, hit);
        // The world is made of things too.
        self.break_near(reach, way);
        match blow.special {
            Special::Ground => {
                self.fx.push(Fx::Wave { at: self.body.at + way * 1.2, radius: reach, element: Element::None });
                self.fx.push(Fx::Shake(0.35));
                self.sound(Snd::Slam);
            }
            Special::Ring => {
                self.sound(Snd::Bell);
                self.fx.push(Fx::Wave { at: self.body.at, radius: reach + 1.5, element: Element::Toll });
                for i in self.near(self.body.at, reach + 1.5) {
                    self.foes[i].toll += 3.5;
                }
            }
            Special::Wave => {
                let aim = self.aim(14.0, 0.08);
                let shot = self.loose(aim, 0.0, Missile::Note, 15.0, hit.harm * 0.6, weapon.element);
                (shot.pierce, shot.left, shot.shake) = (true, 0.8, hit.shake * 0.6);
            }
            Special::Embers => {
                let at = self.body.at + way * reach * 0.7;
                self.fields.push(Field { id: 0, at, radius: 1.8, harm: harm * 0.16, element: Element::Fire, left: 3.5, tick: 0.0, theirs: false, whose: self.me });
            }
            Special::Shove | Special::Hook => {
                let pull = if blow.special == Special::Hook { -1.0 } else { 1.0 };
                for i in &struck {
                    let foe = &mut self.foes[*i];
                    let away = (foe.at - self.body.at).normalize_or_zero();
                    foe.shove += away * pull * 9.0 / foe.weight();
                }
            }
            Special::Wound => {
                for i in &struck {
                    self.foes[*i].bleed += 3.0;
                }
            }
            _ => {}
        }
        if heavy {
            self.blow_shakes(hit, &struck);
        }
        self.trick_landed(hit, &struck);
        self.blow_echoes(hit, &struck, before);
        if last {
            self.string_done(harm);
        }
        if !struck.is_empty() {
            self.fx.push(Fx::Shake(if heavy || last { 0.28 } else { 0.12 }));
            self.fx.push(Fx::Rumble(if heavy || last { 0.7 } else { 0.35 }, 0.4, if heavy { 0.14 } else { 0.07 }));
        }
    }

    /// What a heavy blow does beyond what it hits.
    fn blow_shakes(&mut self, hit: Hit, struck: &[usize]) {
        if self.sum.has(Perk::Ghostblow) {
            let aim = self.aim(16.0, 0.08);
            let shot = self.loose(aim, 0.0, Missile::Note, 15.0, hit.harm * 0.6, Element::Light);
            (shot.pierce, shot.left) = (true, 1.1);
        }
        if self.sum.has(Perk::Quake) {
            self.fx.push(Fx::Wave { at: self.body.at, radius: QUAKE, element: Element::None });
            let quake = Hit { harm: hit.harm * 0.35, shake: hit.shake * 0.7, by_hand: false, ..hit };
            for i in self.near_in_sight(self.body.at, QUAKE) {
                if !struck.contains(&i) {
                    self.harm_foe(i, quake);
                }
            }
        }
    }

    /// What a blow or an arrow does once more, when it has found somebody. `before` is how many
    /// had landed until then.
    pub(super) fn blow_echoes(&mut self, hit: Hit, struck: &[usize], before: u32) {
        if self.sum.has(Perk::Thunder) && self.body.landed / 5 != before / 5 {
            let at = struck.first().map_or(self.body.at, |i| self.foes[*i].at.lerp(self.body.at, 0.5));
            self.fx.push(Fx::Wave { at, radius: THUNDER, element: Element::Light });
            self.sound(Snd::Knell);
            for i in self.near_in_sight(at, THUNDER) {
                self.harm_foe(i, Hit { harm: hit.harm * 0.55, element: Element::Light, by_hand: false, ..hit });
            }
        }
        if hit.last && self.sum.has(Perk::Echo) && !struck.is_empty() {
            for i in struck {
                if self.foes[*i].alive() {
                    self.harm_foe(*i, Hit { harm: hit.harm * 0.6, by_hand: false, ..hit });
                }
            }
            self.sound(Snd::Bell);
        }
    }

    /// For those who have learned it, a clean dodge or a perfect block readies the other weapon.
    fn ready_flow(&mut self) {
        if self.sum.has(Perk::Flow) {
            self.body.flow_wait = 0.0;
        }
    }

    fn string_done(&mut self, _harm: f32) {
        let coda = self.sum.get(Perk::Coda) as f32;
        self.body.spirit = (self.body.spirit + coda).min(self.body.max_spirit);
    }

    /// Foes standing near a place.
    /// They hit the same reeling thing at the same moment, and it is felt.
    pub(super) fn together_at(&mut self, at: Vec2, tall: f32) {
        self.everyone(|g| g.stir(super::works::stirs::GREAT_HIT));
        self.sound_at(Snd::Perfect, at);
        self.fx.push(Fx::Chips { at, high: tall * 0.6, element: Element::Light, many: 26, from: Vec2::ZERO });
        self.fx.push(Fx::Wave { at, radius: 2.4, element: Element::Light });
        self.banner("", "TOGETHER.");
    }

    pub fn near(&self, at: Vec2, radius: f32) -> Vec<usize> {
        (0..self.foes.len()).filter(|i| self.foes[*i].solid() && !self.foes[*i].ally && self.foes[*i].at.distance(at) < radius + self.foes[*i].wide()).collect()
    }

    /// Those of them that nothing stands before.
    pub fn near_in_sight(&self, at: Vec2, radius: f32) -> Vec<usize> {
        let mut all = self.near(at, radius);
        all.retain(|i| self.floor.sees(at, self.foes[*i].at));
        all
    }

    /// Hits everything in reach and within so many degrees of ahead; says which.
    fn strike_near(&mut self, reach: f32, arc: f32, hit: Hit) -> Vec<usize> {
        let (at, yaw) = (self.body.at, self.body.yaw);
        let mut struck: Vec<usize> = self.near(at, reach);
        struck.retain(|i| {
            let to = self.foes[*i].at - at;
            // Close things are wide.
            let wide = (self.foes[*i].wide() / to.length().max(0.4)).atan().to_degrees();
            turn(yaw, toward(to)).abs().to_degrees() < arc + wide && self.floor.sees(at, self.foes[*i].at)
        });
        struck.sort_by(|a, b| self.foes[*a].at.distance(at).total_cmp(&self.foes[*b].at.distance(at)));
        for i in &struck {
            self.harm_foe(*i, hit);
        }
        if hit.by_hand && !struck.is_empty() {
            self.body.answer = 0.0;
        }
        struck
    }

    /// The place being looked at, no farther than so far, and how high it is. Whatever stands
    /// within `bend` of the line, all round, is what was meant.
    pub(super) fn aim(&self, reach: f32, bend: f32) -> (Vec2, f32) {
        let (at, way, yaw) = (self.body.at, self.body.ahead(), self.body.yaw);
        let climb = self.body.pitch.clamp(-1.5, 1.5).tan();
        let fair = |f: &&Foe| f.shows() && f.solid() && f.at.distance(at) < reach && self.floor.sees(at, f.at);
        let lead = |f: &Foe| f.pace * (f.at.distance(at) / 24.0);
        let locked = self.body.lock.and_then(|id| self.foes.iter().find(|f| f.id == id)).filter(fair).filter(|f| turn(yaw, toward(f.at - at)).abs() < 0.6);
        if let Some(f) = locked {
            return (f.at + lead(f), f.tall() * 0.6);
        }
        let meant = self.foes.iter().filter(fair).filter_map(|f| {
            let gap = f.at.distance(at).max(0.3);
            let looked = EYE + climb * gap;
            let high = looked.clamp(f.tall() * 0.12, f.tall() * 0.95);
            let half = (f.wide() * 0.8 / gap).atan();
            let side = turn(yaw, toward(f.at - at)).abs();
            let off = (side - half).max(0.0).hypot(((looked - EYE) / gap).atan() - ((high - EYE) / gap).atan());
            let to = if side < half { at + way * gap } else { f.at };
            (off < bend).then_some((off + gap * 0.0005, to + lead(f), high))
        }).min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, to, high)) = meant {
            return (to, high);
        }
        // Nobody: the floor, a wall, or as far as it goes.
        let floor = if climb < -0.01 { EYE / -climb } else { f32::MAX };
        let mut far = reach.min(floor);
        let wall = (1..=(far / 0.25) as i32).map(|i| i as f32 * 0.25).find(|k| !self.floor.tile_at(at + way * *k).sees());
        far = wall.unwrap_or(far).max(0.4);
        (at + way * far, (EYE + climb * far).max(0.0))
    }

    pub fn heal(&mut self, share: f32) {
        self.body.life = (self.body.life + self.body.max_life * share).min(self.body.max_life);
        self.body.burning = 0.0;
        self.sound(Snd::Heal);
    }

    /// Heals every friend who stands near, but not the one in hand.
    pub(super) fn heal_near(&mut self, share: f32) {
        let (me, at) = (self.me, self.body.at);
        self.everyone(|g| {
            if g.me != me && g.down.is_none() && g.body.at.distance(at) < SHARED {
                g.heal(share);
            }
        });
    }

    fn use_ready(&mut self) {
        let thing = Use::ALL[usize::from(self.save.ready_use) % Use::ALL.len()];
        if self.save.count(thing) == 0 {
            // The tonic is what is meant when nothing else is left.
            if self.save.count(Use::Tonic) > 0 {
                self.save.ready_use = Use::Tonic as u8;
            } else {
                self.sound(Snd::Deny);
                self.note(format!("NO {} LEFT.", thing.facts().0));
            }
            return;
        }
        if let Some(why) = self.is_wasted(thing) {
            self.sound(Snd::Deny);
            return self.note(why);
        }
        self.body.begin(Do::Drink { thing, done: false });
        self.body.blocking = false;
        self.sound(if matches!(thing, Use::Firepot | Use::Saltbag) { Snd::Throw } else { Snd::Drink });
        if thing == Use::Firepot {
            self.body.t = 0.45;
        }
    }

    /// Why it would do nothing now, if it would: nobody means to pour it away.
    fn is_wasted(&self, thing: Use) -> Option<&'static str> {
        let b = &self.body;
        let shared = self.sum.has(Perk::Sharecup) && !self.others.is_empty();
        match thing {
            Use::Tonic if b.life >= b.max_life && b.burning <= 0.0 && !shared => Some("YOU ARE WHOLE."),
            Use::Cordial if b.spirit >= b.max_spirit => Some("YOU HAVE ALL YOUR SPIRIT."),
            Use::Oil if self.save.oil >= 1.0 && self.save.lamp => Some("THE LAMP IS FULL."),
            _ => None,
        }
    }

    /// Uses one up.
    pub fn swallow(&mut self, thing: Use) {
        if self.save.count(thing) == 0 {
            return;
        }
        if let Some(why) = self.is_wasted(thing) {
            self.sound(Snd::Deny);
            return self.note(why);
        }
        if thing == Use::Bellcord {
            if self.in_town() {
                self.note("YOU ARE ALREADY HERE.");
                return;
            }
            if self.vigil.is_some() {
                self.note("THERE IS NO WAY UP FROM HERE.");
                return self.sound(Snd::Deny);
            }
            if self.away {
                self.wants.push(Want::Home);
                return;
            }
            if !self.gathered(self.body.at, 0) {
                return;
            }
        }
        if thing == Use::Portal {
            if let Some(why) = self.no_door() {
                self.note(why);
                return self.sound(Snd::Deny);
            }
            if self.away {
                return self.wants.push(Want::Portal);
            }
        }
        self.save.uses[thing as usize] -= 1;
        let at = self.body.at;
        match thing {
            Use::Tonic => {
                let share = 0.45 * self.sum.get(Perk::Sharecup) as f32 / 100.0;
                if share > 0.0 && self.away {
                    self.wants.push(Want::Share(share));
                } else if share > 0.0 {
                    self.heal_near(share);
                }
                self.heal(0.45 * (self.sum.more(Perk::Tonic) + 0.08 * f32::from(self.save.favour(1))));
            }
            Use::Cordial => {
                self.body.spirit = (self.body.spirit + self.body.max_spirit * 0.6).min(self.body.max_spirit);
                self.sound(Snd::Ward);
            }
            Use::Oil => {
                self.save.oil = (self.save.oil + 0.5).min(1.0);
                self.save.lamp = true;
                self.sound(Snd::Lamp);
            }
            Use::Bread => {
                self.body.bread = 60.0;
                self.heal(0.12);
            }
            Use::Bellcord => {
                self.sound(Snd::Bell);
                self.go_home();
            }
            Use::Portal => self.open_portal(),
            Use::Firepot => {
                let harm = self.spell_harm(16.0) / self.sum.more(Perk::Lore);
                let aim = self.aim(14.0, 0.10);
                let shot = self.loose(aim, 0.0, Missile::Coal, 14.0, harm, Element::Fire);
                (shot.blast, shot.left) = (2.8, 0.9);
            }
            Use::Saltbag => {
                self.fx.push(Fx::Wave { at, radius: 4.5, element: Element::Light });
                self.sound(Snd::Knell);
                for i in self.near_in_sight(at, 4.5) {
                    let foe = &mut self.foes[i];
                    foe.shove += (foe.at - at).normalize_or_zero() * 11.0 / foe.weight();
                    foe.toll += 6.0;
                }
            }
            Use::Whistle => {
                self.sound(Snd::Talk);
                for foe in &mut self.foes {
                    if foe.at.distance(at) < WHISTLE {
                        foe.wake();
                    } else {
                        foe.lose_sight();
                    }
                }
            }
        }
    }

    /// A blow comes to the delver. Says whether it got to them.
    pub fn take_blow(&mut self, by: Option<usize>, harm: f32, through: bool, from: Vec2, shot: bool) -> Taken {
        if self.far {
            // Their own machine says whether they got out of the way.
            return Taken::Dodged;
        }
        let harm = harm * self.evened().1;
        let (safe, clean) = self.body.safe(&self.sum, self.rules.window);
        if safe {
            if clean && self.body.answer < ANSWER - 0.2 {
                self.body.answer = ANSWER;
                self.ready_flow();
                self.crawl = if self.sum.has(Perk::Longshadow) { 0.75 } else { 0.38 };
                if self.away {
                    self.wants.push(Want::Crawl(self.crawl));
                }
                self.body.breath = (self.body.breath + 8.0).min(self.body.max_breath);
                self.sound(Snd::Clean);
                self.stir(stirs::CLEAN_DODGE);
                self.fx.push(Fx::Rumble(0.1, 0.8, 0.08));
                if self.sum.has(Perk::Burst) {
                    let at = self.body.at;
                    self.fx.push(Fx::Wave { at, radius: 3.4, element: Element::Frost });
                    let harm = self.spell_harm(8.0);
                    for i in self.near(at, 3.4) {
                        self.harm_foe(i, Hit { harm, shake: 1.0, element: Element::Frost, from: at, by_hand: false, heavy: false, last: false });
                        self.foes[i].chill += 3.0;
                    }
                }
                if self.sum.has(Perk::Undertow) {
                    let at = self.body.at;
                    for i in self.near(at, 8.0) {
                        let foe = &mut self.foes[i];
                        if foe.chill > 0.5 {
                            foe.shove += (at - foe.at).normalize_or_zero() * 7.0 / foe.weight();
                        }
                    }
                }
                return Taken::Clean;
            }
            return Taken::Dodged;
        }
        let facing = (from - self.body.at).normalize_or(self.body.ahead()).dot(self.body.ahead()) > 0.25;
        if self.body.blocking && facing && !through {
            // Raising it again and again is not the same as raising it once.
            let perfect = self.body.block_for < PERFECT * self.rules.window * self.sum.more(Perk::Parry) && self.body.since_block > 0.22 + self.body.block_for;
            if perfect {
                let guardian = by.is_some_and(|i| self.lord == Some(self.foes[i].id));
                self.body.turned_aside = if guardian { self.body.turned_aside + 1 } else if self.lord.is_none() { 0 } else { self.body.turned_aside };
                if self.body.turned_aside == 6 {
                    self.own_deed(crate::data::deeds::POLITE);
                }
                self.body.answer = ANSWER;
                self.ready_flow();
                self.trick_block();
                if self.sum.has(Perk::Bash) {
                    let at = self.body.at;
                    for i in self.near(at, 2.6) {
                        let foe = &mut self.foes[i];
                        foe.shove += (foe.at - at).normalize_or_zero() * 10.0 / foe.weight();
                    }
                }
                self.body.breath = (self.body.breath + 12.0).min(self.body.max_breath);
                self.hitstop = 0.09;
                self.sound(Snd::Perfect);
                self.stir(stirs::PERFECT_BLOCK);
                self.fx.push(Fx::Shake(0.25));
                self.fx.push(Fx::Rumble(0.5, 1.0, 0.12));
                let at = self.body.at + self.body.ahead() * 0.7;
                self.fx.push(Fx::Chips { at, high: 1.4, element: Element::Light, many: 12, from: self.body.ahead() });
                if let Some(i) = by.filter(|_| !shot) {
                    let thorns = self.sum.get(Perk::Thorns) as f32 / 100.0;
                    self.foes[i].stance -= self.foes[i].sturdy() * if self.foes[i].kind.is_lord() { 0.22 } else { 0.55 };
                    if thorns > 0.0 {
                        let at = self.body.at;
                        self.harm_foe(i, Hit { harm: harm * thorns, shake: 1.0, element: Element::None, from: at, by_hand: false, heavy: false, last: false });
                    }
                }
                return Taken::Perfect;
            }
            self.body.grudge = by.map(|i| self.foes[i].id).or(self.body.grudge);
            let stopped = self.guards();
            let cost = (9.0 + 34.0 * harm / self.body.max_life) * self.sum.less(Perk::Bulwark);
            self.body.breath -= cost;
            self.body.since_breath = 0.0;
            if self.body.breath <= -8.0 {
                self.body.breath = 0.0;
                self.body.begin(Do::Stagger { long: 0.85 });
                self.body.blocking = false;
                self.sound(Snd::GuardBreak);
                self.hurt(harm * (1.0 - stopped * 0.5), from);
                return Taken::Hit;
            }
            self.sound(Snd::Block);
            self.fx.push(Fx::Shake(0.2));
            self.fx.push(Fx::Rumble(0.6, 0.2, 0.09));
            self.wound(harm * (1.0 - stopped), from, false);
            return Taken::Blocked;
        }
        self.body.grudge = by.map(|i| self.foes[i].id).or(self.body.grudge);
        self.hurt(harm, from);
        Taken::Hit
    }

    fn hurt(&mut self, harm: f32, from: Vec2) {
        self.wound(harm, from, true);
        // Small things sting; great ones take the feet away.
        let share = harm / self.body.max_life;
        if share > 0.06 && !matches!(self.body.now, Do::Stagger { .. }) {
            self.body.begin(Do::Stagger { long: 0.16 + share.min(0.4) * 0.6 });
        }
        self.body.pace += (self.body.at - from).normalize_or_zero() * (2.0 + share * 14.0).min(8.0);
        self.hitstop = self.hitstop.max((0.05 + share * 0.2).min(0.12));
        self.sound(Snd::Hurt);
        self.fx.push(Fx::Rumble(0.9, 0.6, 0.2));
    }

    /// Takes life away, through armour and ward.
    pub fn wound(&mut self, harm: f32, from: Vec2, open: bool) {
        if self.far {
            return;
        }
        let mut harm = harm * self.rules.harm * (1.0 - self.sum.get(Perk::Armour) as f32 / 100.0).max(0.4);
        if self.save.lamp && self.save.oil > 0.0 {
            harm *= self.sum.less(Perk::Beacon);
        }
        let vigil = if self.company().next().is_some() { self.sum.get(Perk::Vigil) } else { 0 };
        harm *= 1.0 - (vigil + self.by_friends(Perk::Shelter)).min(35) as f32 / 100.0;
        if self.sum.has(Perk::Glass) {
            harm *= 2.0;
        }
        if self.sum.has(Perk::Debt) {
            harm *= 1.0 - (self.save.gold as f32 / 4000.0).min(1.0) * 0.25;
        }
        let warded = harm.min(self.body.ward);
        self.body.ward -= warded;
        harm -= warded;
        if open {
            self.body.rhythm = 0;
            self.body.since_hurt = 0.0;
            self.body.spite = SPITE;
            self.stir(stirs::HURT * (harm / self.body.max_life).min(1.0));
        }
        self.body.life -= harm;
        let share = (harm / self.body.max_life).min(1.0);
        self.fx.push(Fx::Bleed(0.25 + share * 1.6));
        self.fx.push(Fx::Shake(0.2 + share));
        let away = (self.body.at - from).normalize_or_zero();
        let side = self.body.ahead().perp();
        self.fx.push(Fx::Knock(Vec2::new(away.dot(side), away.dot(self.body.ahead())) * (0.4 + share * 2.0)));
        self.not_yet();
    }

    /// Whatever has just taken the last of their life, once it does not.
    fn not_yet(&mut self) {
        if self.body.life <= 0.0 && self.sum.has(Perk::SecondWind) && self.save.second_wind {
            self.save.second_wind = false;
            // The fire is out as well, or it would only take what is given back.
            (self.body.life, self.body.burning) = (1.0, 0.0);
            self.body.ward = self.body.max_life * 0.3;
            self.crawl = 0.8;
            self.fx.push(Fx::Banner("NOT YET".into(), "SOMETHING IN YOU WOULD NOT LIE DOWN.".into()));
            self.sound(Snd::Heal);
        }
    }

    /// Hits a foe. Says how much life it took.
    pub fn harm_foe(&mut self, i: usize, hit: Hit) -> f32 {
        let answer = hit.by_hand && self.body.answer > 0.0;
        let facts = self.foes[i].kind.facts();
        if !self.foes[i].solid() {
            return 0.0;
        }
        let even = self.evened().0;
        let opening = if hit.by_hand { self.trick_opening(&self.foes[i]) } else { 1.0 };
        let pent_up = if hit.by_hand && hit.heavy { self.trick_sets_off(i) } else { 0.0 };
        let foe = &mut self.foes[i];
        let to = (hit.from - foe.at).normalize_or_zero();
        let behind = foe.awake() && to.dot(ahead(foe.yaw)) < -0.25 || !foe.awake() && !foe.practice();
        let reeling = matches!(foe.state, State::Reel { .. });
        let open = matches!(foe.state, State::Rest { .. } | State::Show { act: Act::Taunt, .. });
        let aloof = foe.hurried();
        let mut harm = (hit.harm * opening + pent_up) * even;
        let mut shake = hit.shake;
        let mut great = opening > 1.0 || pent_up > 0.0;
        if hit.element != Element::None && hit.element == facts.weak {
            harm *= 1.35;
            shake *= 1.4;
        }
        if hit.by_hand {
            if answer {
                harm *= 1.6 * self.sum.more(Perk::Riposte);
                shake *= 1.6;
                great = true;
            }
            if behind {
                harm *= 1.4 * self.sum.more(Perk::Backstab);
                great = true;
            }
        }
        if reeling {
            harm *= 1.8 * self.sum.more(Perk::Execute);
            great = true;
        } else if open {
            harm *= 1.2;
        }
        if !self.others.is_empty() && foe.awake() && foe.whom != self.me {
            harm *= self.sum.more(Perk::Flank);
        }
        if self.body.grudge == Some(foe.id) {
            harm *= self.sum.more(Perk::Grudge);
        }
        if hit.by_hand && self.sum.has(Perk::Ninth) && self.body.landed % 9 == 8 {
            harm *= 3.0;
            foe.toll += 3.0;
            great = true;
            let at = foe.at;
            self.fx.push(Fx::Wave { at, radius: 1.8, element: Element::Toll });
            self.fx.push(Fx::Sound(Snd::Bell, Some(at)));
        }
        if foe.kind == Kind::Stillstone && foe.stone {
            harm *= 0.1;
        }
        if aloof {
            (harm, shake) = (harm * 0.25, 0.0);
        }
        // Shells, and things that parry what they see coming.
        if foe.kind.can(Able::Shelled) && !behind && !reeling && !foe.cracked {
            if hit.heavy || hit.element == Element::Toll || hit.element == facts.weak {
                foe.cracked = true;
                self.fx.push(Fx::Note(format!("{}: THE SHELL IS CRACKED.", facts.name)));
            } else {
                harm *= 0.3;
                self.fx.push(Fx::Chips { at: foe.at, high: 1.0, element: Element::None, many: 6, from: -to });
            }
        }
        if hit.by_hand && foe.kind.can(Able::Fences) && !behind && !reeling && !open && !answer && !hit.heavy && matches!(foe.state, State::Hunt) && foe.fence <= 0.0 {
            foe.fence = 2.4;
            let at = foe.at;
            self.fx.push(Fx::Sound(Snd::Block, Some(at)));
            self.fx.push(Fx::Chips { at, high: 1.3, element: Element::Light, many: 8, from: -to });
            self.body.pace = -self.body.ahead() * 3.0;
            return 0.0;
        }
        // Two of them on one that reels.
        let together = !self.away && reeling && foe.sore != self.me && foe.struck < TOGETHER_WITHIN;
        if together {
            harm *= TOGETHER;
            great = true;
        }
        foe.wake();
        foe.stirred_up();
        foe.smug = 0;
        foe.sore = self.me;
        // Many hands do not make it stagger the sooner.
        let shake = shake / (1.0 + 0.45 * self.others.len() as f32);
        let harm = harm.max(1.0);
        foe.life -= harm;
        foe.struck = 0.0;
        foe.stance -= shake;
        foe.stance_wait = 0.0;
        let sum = self.sum.clone();
        let element = |p: Perk| sum.get(p) as f32;
        if hit.by_hand {
            foe.burn += element(Perk::Burn) * 0.4 + if hit.element == Element::Fire { 1.6 } else { 0.0 };
            foe.chill += element(Perk::Chill) * 0.4;
            foe.bleed += element(Perk::Bleed) * 0.4 + if hit.element == Element::Blood { 1.2 } else { 0.0 };
            foe.toll += element(Perk::Toll) * 0.4 + if hit.element == Element::Toll { 1.6 } else { 0.0 };
        } else if hit.element == Element::Fire {
            foe.burn += 2.0;
        }
        if !foe.kind.is_lord() {
            foe.shove += -to * (0.8 + shake * 0.5) / foe.weight();
        }
        let (foe_at, tall) = (foe.at, foe.tall());
        self.credit(self.me, harm, false);
        if together {
            self.together_at(foe_at, tall);
        }
        self.fx.push(Fx::Harm { at: foe_at, high: tall, amount: harm, great, element: hit.element, mine: true });
        self.fx.push(Fx::Chips { at: foe_at, high: tall * 0.6, element: hit.element, many: if great { 14 } else { 7 }, from: -to });
        self.sound_at(if great || hit.heavy { Snd::BigHit } else { Snd::Hit }, foe_at);
        if hit.by_hand {
            // A heavier thing stops harder.
            let weight = (self.weapon().facts().wind / 0.17).sqrt().clamp(0.85, 1.35);
            self.hitstop = self.hitstop.max(weight * if great { 0.11 } else if hit.heavy || hit.last { 0.085 } else { 0.045 });
            self.body.rhythm += 1;
            self.body.landed += 1;
            let bleeding = if self.foes[i].bleed > 0.0 { element(Perk::Thirst) } else { 0.0 };
            let leech = element(Perk::Leech) + bleeding + if self.cornered() { CORNERED_LEECH } else { 0.0 };
            if !self.foes[i].practice() {
                self.stir(if hit.heavy || hit.last { stirs::GREAT_HIT } else { stirs::HIT });
            }
            self.body.life = (self.body.life + leech).min(self.body.max_life);
        }
        if self.foes[i].practice() {
            self.save.straw_hits += 1;
            self.foes[i].life = self.foes[i].max;
            if self.save.straw_hits == 300 {
                self.own_deed(crate::data::deeds::STRAW);
            }
            if self.save.straw_hits == 100 {
                self.note("SOMEWHERE BEHIND THE BARN, A HATCH COMES UNSTUCK.");
                if self.away {
                    self.wants.push(Want::Hatch);
                } else {
                    self.enter_hatch();
                }
            }
        }
        self.foe_shaken(i);
        let ends = hit.by_hand && reeling && self.foes[i].life > 0.0 && self.finishes(i);
        if self.foes[i].life <= 0.0 || ends {
            let over = -self.foes[i].life;
            let finished = ends || hit.by_hand && (hit.heavy || hit.last);
            self.foe_dies(i, finished, reeling);
            if !self.foes[i].alive() {
                if ends {
                    self.finished(foe_at);
                }
                self.trick_kill(i, over, finished);
            }
        }
        harm
    }

    /// Breaks what stands in the way of a swing, and finds walls that are not walls.
    fn break_near(&mut self, reach: f32, way: Vec2) {
        let at = self.body.at;
        let urns: Vec<usize> = (0..self.floor.props.len()).filter(|i| {
            let p = &self.floor.props[*i];
            matches!(p.prop, Prop::Urn | Prop::Barrel) && !p.used && !self.in_town() && p.at.distance(at) < reach + 0.4 && (p.at - at).normalize_or_zero().dot(way) > 0.3
        }).collect();
        for i in urns {
            self.break_urn(i);
        }
        let cell = Floor::cell(at + way * 1.9);
        if self.floor.tile(cell) == Tile::Hidden {
            self.open_hidden(cell);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taken {
    Hit,
    Blocked,
    Perfect,
    Dodged,
    Clean,
}
