//! Getting somebody up, as one thing that everybody shares: it begins with a press, whoever keeps the
//! world counts, and all the others see who helps whom, how far they are, and the same end.

use super::{
    body::{GETS_UP_WITH, Input, xz},
    game::{Ask, Game, Tell, Who},
};
use crate::data::{cues::Cue, skills::Perk};
use serde::{Deserialize, Serialize};

/// Seconds it takes to get somebody up.
pub const HELP_SECONDS: f32 = 3.2;
/// The share of their health they get up with when a medic did it.
const MEDIC_GIVES: f32 = 0.7;
/// Metres to the side, and up or down, from which on it is let go of: a little more than from where it begins,
/// for the one who keeps the world sees both a moment later.
const LETS_GO: (f32, f32) = (3.9, 2.4);
/// What somebody loses (share of all of their health) that makes them let go.
const HURTS: f32 = 0.01;
/// Seconds somebody has to want to walk away before they do: whoever comes running still has the stick forward.
const WALKS_OFF: f32 = 0.45;
/// Seconds within which a second press is only the first once more, and does not stop it.
const BEGUN: f32 = 0.7;
/// Seconds after which it is taken for refused.
const REFUSED: f32 = 1.5;

/// Somebody who gets somebody up.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Help {
    pub by: Who,
    pub who: Who,
    /// How far they are, from 0 to 1.
    pub k: f32,
    /// A medic does it: faster, and better.
    pub more: bool,
    /// The share of their health the one who helps had last.
    #[serde(skip)]
    pub(super) health: f32,
}

impl Help {
    /// It begins.
    pub fn new(by: Who, who: Who) -> Self {
        Self { by, who, k: 0.0, more: false, health: 1.0 }
    }
    /// Seconds it still takes.
    pub fn left(&self) -> f32 {
        (1.0 - self.k) * HELP_SECONDS / self.speed()
    }
    fn speed(&self) -> f32 {
        if self.more { 2.0 } else { 1.0 }
    }
}

/// What one's own hands are at.
#[derive(Clone, Copy, Debug)]
pub(super) struct Helping {
    t: f32,
    /// Everybody knows of it.
    seen: bool,
    away: f32,
}

impl Game {
    /// Whether somebody helps this one up, and how far they are.
    pub fn helped(&self, who: Who) -> Option<&Help> {
        self.helps.iter().find(|h| h.who == who)
    }
    /// Whom somebody helps up.
    pub fn helper(&self, by: Who) -> Option<&Help> {
        self.helps.iter().find(|h| h.by == by)
    }
    /// The one this screen has to do with: whom one gets up oneself, or who gets one up.
    pub fn own_help(&self) -> Option<&Help> {
        self.helper(self.me).or_else(|| self.helped(self.me))
    }
    pub fn is_down(&self, who: Who) -> bool {
        if who == self.me { self.hero.down.is_some() } else { self.mates.iter().any(|m| m.id == who && m.down) }
    }

    /// One press: from here on it goes by itself.
    pub fn helps_up(&mut self, who: Who) {
        if self.hero.down.is_some() || self.hero.seat.is_some() || self.helper(self.me).is_some_and(|h| h.who == who) { return }
        self.helping = Some(Helping { t: 0.0, seen: false, away: 0.0 });
        (self.hero.resting, self.hero.emote) = (false, None);
        let more = self.hero.perk(Perk::Medic) > 0.0;
        self.ask(Ask::Raise { who, on: true, more });
    }

    /// Whoever helps stands still, until they want something else.
    pub(super) fn helps_input(&mut self, input: &Input, dt: f32) -> Input {
        let mut input = *input;
        let Some(mut h) = self.helping else { return input };
        h.t += dt;
        let on = self.helper(self.me).is_some();
        h.seen |= on;
        h.away = if input.go.length() > 0.4 { h.away + dt } else { 0.0 };
        let wants = input.jump || input.dodge || input.fire || input.melee || input.throw || (input.tap || input.other) && h.t > BEGUN || h.away > WALKS_OFF || self.hero.down.is_some();
        if wants || h.seen && !on || h.t > REFUSED && !h.seen {
            self.helping = None;
            if wants { self.ask(Ask::Raise { who: self.me, on: false, more: false }) }
            return input;
        }
        self.helping = Some(h);
        (input.go, input.run, input.aim, input.tap, input.other) = (glam::Vec2::ZERO, false, false, false, false);
        input
    }

    /// Asked for by one of them: it begins, or is let go of.
    pub(super) fn raises(&mut self, by: Who, who: Who, on: bool, more: bool) {
        self.helps.retain(|h| h.by != by || on && h.who == who);
        if !on || by == who || self.helper(by).is_some() || !self.is_down(who) || self.is_down(by) { return }
        if let Some(other) = self.helped(who).map(|h| h.by) {
            let name = self.name_of(other);
            self.tell_one(by, Tell::Toast(format!("{name} IS GETTING THEM UP")));
            return;
        }
        let health = self.health_of(by);
        self.helps.push(Help { more, health, ..Help::new(by, who) });
    }

    fn health_of(&self, who: Who) -> f32 {
        if who == self.me { self.hero.life.health / self.hero.most() } else { self.mates.iter().find(|m| m.id == who).map_or(0.0, |m| m.pose.health) }
    }

    /// Only where the world is kept.
    pub(super) fn helps_step(&mut self, dt: f32) {
        if self.helps.is_empty() { return }
        let mut helps = std::mem::take(&mut self.helps);
        let mut up = Vec::new();
        helps.retain_mut(|h| {
            let there = |g: &Self, w: Who| w == g.me || g.mates.iter().any(|m| m.id == w);
            let sits = if h.by == self.me { self.hero.seat.is_some() } else { self.mates.iter().any(|m| m.id == h.by && m.pose.seat.is_some()) };
            let d = self.of(h.by) - self.of(h.who);
            let health = self.health_of(h.by);
            let hurt = health < h.health - HURTS;
            h.health = health;
            if hurt || sits || !there(self, h.by) || !there(self, h.who) || !self.is_down(h.who) || self.is_down(h.by) || xz(d).length() > LETS_GO.0 || d.y.abs() > LETS_GO.1 { return false }
            h.k += dt / HELP_SECONDS * h.speed();
            if h.k >= 1.0 { up.push(*h) }
            h.k < 1.0
        });
        self.helps = helps;
        for h in up { self.tell(Tell::Raised { who: h.who, by: h.by, more: h.more }) }
    }

    /// Somebody is up again: on their own machine that is where it happens, and everybody else sees it.
    pub(super) fn raised(&mut self, who: Who, by: Who, more: bool) {
        self.helps.retain(|h| h.who != who);
        if who == self.me {
            if self.hero.down.is_some() { self.get_up(if more { MEDIC_GIVES } else { GETS_UP_WITH }) }
            return;
        }
        let at = self.of(who);
        self.news.push(super::game::News::CueAt(Cue::Up, at));
        if by == self.me { let name = self.name_of(who); self.toast(format!("{name} IS UP AGAIN")) }
    }
}
