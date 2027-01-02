//! What it is all for. Pieces of the sun came down when it went out, and the largest of them out there
//! keep one each. Carried home to the great fire they make the days lighter, for good.
//!
//! And what fighting feels like: whoever keeps at it runs warm, then hot.

use super::{
    body::xz,
    game::{Ask, Game, News, Tell, Who, Whose},
    loot::Loot,
    world::level_at,
};
use crate::data::skills::Boost;
use crate::data::{cues::Cue, stuff::{Rare, Stuff, heap}};
use glam::{Vec2, Vec3};
use std::f32::consts::TAU;

/// Where the great fire is.
pub const HEARTH: Vec3 = Vec3::new(32.0, 0.0, 32.0);
/// Metres from it at which embers are put in.
const PUTS_IN: f32 = 5.5;
/// How far the fire can be brought: then the sun is up.
pub const SUNRISE: u8 = 10;
/// The most embers one can carry.
pub const CARRIES: u16 = 3;
/// What an ember is worth to the fire once the long walk is over. Alone, at one or two a day, the last steps
/// would otherwise take longer than the whole story before them.
const WORTH_AFTER_THE_WALK: u16 = 2;
/// How much brighter the grey hours are for each step of the fire.
const LIGHTER: f32 = 0.07;
/// Health everybody here has more, and the share more they learn, for each step.
const HEALTH_A_STEP: f32 = 5.0;
const LEARNS_A_STEP: f32 = 0.04;
/// How much easier they see somebody with one, and from how many metres they feel it, every so many steps.
pub(super) const SHOWS: f32 = 1.6;
const FELT_FROM: f32 = 34.0;
const FELT_EVERY: u64 = 600;
/// Metres from home at which the first one falls, for whoever has never seen one.
const FIRST_FALLS: f32 = 92.0;

/// What is said of each step.
static STEPS: [&str; SUNRISE as usize] = [
    "IT CATCHES. FOR THE FIRST TIME IN NINE YEARS IT THROWS A SHADOW.",
    "PEOPLE STAND FURTHER BACK FROM IT NOW, AND SMILE ABOUT THAT.",
    "FROM THE HILLS THEY SAY THERE IS A STAR DOWN HERE.",
    "SOMEBODY HUNG OUT WASHING.",
    "THE CLOUDS OVER KINDLING HAVE AN UNDERSIDE AGAIN.",
    "ALMA PUT HER COAT AWAY. SHE DID NOT THROW IT OUT. SHE PUT IT AWAY.",
    "SOMETHING GREEN CAME UP BETWEEN TWO STONES. NOBODY WALKS THERE.",
    "THE SIREN SOUNDS LESS SURE OF ITSELF.",
    "YOU CAN SEE THE EDGE OF THE WORLD. IT IS FURTHER THAN THEY SAID.",
    "IT IS MORNING.",
];

/// How far the fire is with so many embers, and how many more the next step takes. Each takes one more
/// than the one before.
pub fn fire(embers: u16) -> (u8, u16) {
    let (mut step, mut left) = (0, embers);
    while step < SUNRISE && left > u16::from(step) { left -= u16::from(step) + 1; step += 1 }
    (step, if step == SUNRISE { 0 } else { u16::from(step) + 1 - left })
}

/// Everything that makes somebody warm in a fight, and how much, of 100.
#[derive(Clone, Copy, Debug)]
pub enum Warms { Blow, Head, Clean, Parry, Felled { near: bool, blade: bool, great: bool } }

impl Warms {
    fn by(self) -> f32 {
        match self {
            Warms::Blow => 4.0, Warms::Head => 4.0, Warms::Clean => 14.0, Warms::Parry => 20.0,
            // The nearer, the better: whoever stands back stays cold.
            Warms::Felled { near, blade, great } => 14.0 + if near { 10.0 } else { 0.0 } + if blade { 8.0 } else { 0.0 } + if great { 60.0 } else { 0.0 },
        }
    }
}

/// Seconds one runs hot, and to which more can be added; and how fast it goes when nothing happens.
pub const HOT_SECONDS: f32 = 9.0;
const HOT_MORE: f32 = 0.05;
const COOLS_AFTER: f32 = 4.5;
const COOLS: f32 = 8.0;
/// What being hot does.
pub const HOT_HARM: f32 = 1.25;
pub const WARM_RELOAD: f32 = 0.35;
pub const WARM_PACE: f32 = 0.08;
const HOT_MENDS: f32 = 0.05;

/// Metres to anybody within which it does not matter who finished somebody great.
const SEES_IT_FALL: f32 = 60.0;

impl Game {
    // ---- Heat ----

    pub(super) fn warms(&mut self, what: Warms) {
        let h = &mut self.hero;
        if h.down.is_some() { return }
        h.since_warm = 0.0;
        let more = 1.0 + h.boost(Boost::Heat);
        h.life.warmth = (h.life.warmth + what.by() * 0.12).min(100.0);
        if h.hot > 0.0 {
            h.hot = (h.hot + what.by() * HOT_MORE).min(HOT_SECONDS);
            if matches!(what, Warms::Felled { .. }) { let by = h.most() * HOT_MENDS; self.mend(by) }
            return;
        }
        h.heat += what.by() * more;
        if h.heat >= 100.0 {
            (h.heat, h.hot) = (100.0, HOT_SECONDS);
            h.breath = h.breath_most();
            h.guard_waits = 0.0;
            self.news.push(News::Hot);
            self.cue(Cue::Hot);
        }
    }

    pub(super) fn cools(&mut self, dt: f32) {
        let h = &mut self.hero;
        h.since_warm += dt;
        if h.hot > 0.0 {
            h.hot = (h.hot - dt).max(0.0);
            h.heat = 100.0 * h.hot / HOT_SECONDS;
            if h.hot == 0.0 { self.cue(Cue::Sizzle) }
        } else if h.since_warm > COOLS_AFTER { h.heat = (h.heat - COOLS * dt).max(0.0) }
    }

    // ---- Embers ----

    pub fn fire_step(&self) -> u8 {
        fire(self.embers).0
    }
    /// What the fire makes of one ember, by how far the story is.
    fn worth(&self) -> u16 {
        if self.chapter >= super::story::WALKED { WORTH_AFTER_THE_WALK } else { 1 }
    }
    /// How many embers the next step still takes.
    pub fn embers_to_go(&self) -> u16 {
        fire(self.embers).1.div_ceil(self.worth())
    }
    pub fn hearth_health(&self) -> f32 {
        HEALTH_A_STEP * f32::from(self.fire_step())
    }
    pub fn hearth_learns(&self) -> f32 {
        1.0 + LEARNS_A_STEP * f32::from(self.fire_step())
    }
    pub(super) fn hearth_light(&self) -> f32 {
        1.0 + LIGHTER * f32::from(self.fire_step())
    }
    /// How many of them the hero has.
    pub fn carries(&self) -> u16 {
        self.hero.life.bag.has(Stuff::Ember)
    }

    pub(super) fn ember_step(&mut self) {
        self.hero.hearth = self.hearth_health();
        let many = self.carries();
        if many > 0 && self.hero.down.is_none() {
            // It is warm to the hand, and they feel it from far off.
            self.hero.life.warmth = self.hero.life.warmth.max(60.0);
            let safe = Self::in_sanctuary(self.hero.at);
            if self.steps.is_multiple_of(FELT_EVERY) && !safe { let at = self.hero.at; self.ask(Ask::Noise { at, metres: FELT_FROM }) }
            if self.hero.at.distance(HEARTH) < PUTS_IN {
                self.hero.life.bag.pay(&[heap(Stuff::Ember, many)]);
                self.ask(Ask::Kindle { many });
            }
        }
        if self.keeps && !self.first_fell && self.steps.is_multiple_of(60) && self.phase() == super::game::Phase::Grey {
            let Some(at) = self.everybody().find(|p| xz(*p - HEARTH).length() > FIRST_FALLS) else { return };
            // The first comes to you, so that everybody knows what to look for.
            let a = self.rng.range(0.0, TAU);
            let mut to = at + Vec3::new(a.cos(), 0.0, a.sin()) * 24.0;
            for i in 0..12 {
                let a = a + i as f32 * TAU / 12.0;
                let p = at + Vec3::new(a.cos(), 0.0, a.sin()) * 24.0;
                let p = Vec3::new(p.x, self.places.ground(p.x, p.z), p.z);
                if self.places.blocked(p + Vec3::Y * 0.2, 0.6, 9.0).is_none() { to = p; break }
            }
            self.first_fell = true;
            self.owes_ember = true;
            self.star(to);
            self.tell(Tell::Toast("SOMETHING IS FALLING. GO AND LOOK.".into()));
        }
    }

    /// A piece of the sun lies here.
    pub fn leaves_ember(&mut self, at: Vec3) {
        self.throw(Loot::Heap(heap(Stuff::Ember, 1)), at, 1.2);
        self.tell(Tell::Rises { at, good: true });
    }

    /// They are put in. Everybody who is there has something of it.
    pub(super) fn kindle(&mut self, _who: Who, many: u16) {
        let was = self.fire_step();
        self.embers = self.embers.saturating_add(many.min(CARRIES) * self.worth());
        let now = self.fire_step();
        self.tell(Tell::Kindled { embers: self.embers, more: now > was });
        for _ in 0..u32::from(many.min(CARRIES)) * self.players() as u32 { self.throw(Loot::Heap(heap(Stuff::Token, 40)), HEARTH + Vec3::new(2.6, 1.0, 0.0), 2.0) }
        for step in was..now {
            let level = self.party_level().max(level_at(Vec2::ZERO));
            let mut rng = self.rng.fork();
            for _ in 0..self.players() { let t = super::loot::thing(&mut rng, level, 2.0 + f32::from(step) * 0.3, Rare::Great, None); self.throw(Loot::Item(t), HEARTH + Vec3::new(-2.6, 1.2, 0.0), 2.0) }
        }
    }

    pub(super) fn kindled(&mut self, embers: u16, more: bool) {
        self.embers = embers;
        let (step, left) = (self.fire_step(), self.embers_to_go());
        self.grow(90.0 + 40.0 * f32::from(self.hero.life.level));
        self.hero.life.health = (self.hero.life.health + 40.0).min(self.hero.most());
        self.news.push(News::Kindled { step, left, more, words: if more { STEPS[usize::from(step.max(1)) - 1] } else { "THE FIRE TAKES IT AND STANDS UP." } });
        self.cue(if more { Cue::Storied } else { Cue::QuestDone });
    }

    /// Somebody great is down: what they kept is anybody's.
    pub(super) fn great_fell(&mut self, at: Vec3, by: Whose) {
        let ours = match by {
            // Turrets, spikes and what falls from the sky are nobody in particular.
            Whose::Hero(_) | Whose::Foe(0) => true,
            Whose::Foe(id) => self.foes.iter().any(|f| f.id == id && f.side == super::foe::Side::Friend),
        };
        if !ours && !self.everybody().any(|p| p.distance(at) < SEES_IT_FALL) { return }
        // Whoever had a tower of their own had more than one.
        for _ in 0..=self.tower_falls(at) { self.leaves_ember(at + Vec3::Y * 0.8) }
        // And they are not back tomorrow, however often one comes in again.
        let day = self.day();
        self.change(super::world::chunk_of(at), |c| c.quiet = c.quiet.max(Some(day)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn after_the_walk_an_ember_counts_for_two() {
        let mut g = Game::new(3, crate::sim::body::Life::new("TEST"));
        for (chapter, worth) in [(0, 1), (super::super::story::WALKED, 2)] {
            (g.chapter, g.embers) = (chapter, 10);
            assert_eq!(g.embers_to_go(), 5_u16.div_ceil(worth));
            g.kindle(g.me, 1);
            assert_eq!(g.embers, 10 + worth);
        }
    }

    #[test]
    fn each_step_of_the_fire_takes_one_more_than_the_last() {
        assert_eq!(fire(0), (0, 1));
        assert_eq!(fire(1), (1, 2));
        assert_eq!(fire(2), (1, 1));
        assert_eq!(fire(3), (2, 3));
        assert_eq!(fire(54), (9, 1));
        assert_eq!(fire(55), (SUNRISE, 0));
        assert_eq!(fire(u16::MAX), (SUNRISE, 0));
    }
}
