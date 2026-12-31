//! What spells and arts come to. Both are made of the same [`Work`]s: a spell is one of
//! them, paid for with spirit; an art is several at once, paid for by having fought well.

use super::{
    far::Want,
    game::{Field, Friend, Fx, Game, Snd},
    hero::{Do, Hit, SHARED, WIDE},
    map::{Floor, Tile, toward, turn},
    save::usual_harm,
};
use crate::data::{
    arms::{Element, Weapon},
    foes::Missile,
    magic::{Spell, Work},
    people::Art,
    perks::Perk,
};
use glam::Vec2;

/// Seconds from asking for an art to its being let go, and until the hands are free again.
/// Nothing can touch them before it is.
pub const ART_WIND: f32 = 0.42;
pub const ART_REST: f32 = 0.38;
/// How much of an art each thing done well is worth. A whole one is 1.
pub mod stirs {
    pub const HIT: f32 = 0.018;
    /// A heavy blow, or the last of a string.
    pub const GREAT_HIT: f32 = 0.032;
    pub const CLEAN_DODGE: f32 = 0.09;
    pub const PERFECT_BLOCK: f32 = 0.10;
    pub const KILL: f32 = 0.05;
    /// For all of one's life lost at once; less for less.
    pub const HURT: f32 = 0.45;
}
/// The share of its life with which somebody gets up who was told to.
const RAISED: f32 = 0.45;

/// How a work is said: what it is made of, and what its harm is multiplied by.
#[derive(Clone, Copy, Debug)]
pub(super) struct Say {
    pub element: Element,
    pub might: f32,
}

impl Game {
    pub fn spell_cost(&self, spell: Spell) -> f32 {
        (spell.facts().cost * self.sum.less(Perk::Thrift)).max(1.0).round()
    }

    pub(super) fn cast(&mut self) {
        let Some(spell) = self.save.ready_spell() else { return };
        let cost = if self.third_spell() { 0.0 } else { self.spell_cost(spell) };
        if self.body.spirit < cost {
            let blood = cost * 1.6;
            if !self.sum.has(Perk::Bloodink) || self.body.life <= blood + 1.0 {
                self.sound(Snd::Deny);
                self.note("NOT ENOUGH SPIRIT.");
                return;
            }
            self.body.life -= blood;
            self.fx.push(Fx::Bleed(0.3));
        } else {
            self.body.spirit -= cost;
        }
        self.body.begin(Do::Cast { spell, said: false });
        self.body.blocking = false;
        self.sound(Snd::Wind);
    }

    /// What a spell's harm comes to in this delver's mouth.
    pub fn spell_harm(&self, harm: f32) -> f32 {
        let staff = if self.weapon() == Weapon::Staff { 1.15 } else { 1.0 };
        harm * usual_harm(self.save.level as f32) / 10.0 * self.sum.more(Perk::Lore) * staff * if self.sum.has(Perk::Glass) { 2.0 } else { 1.0 }
    }

    pub(super) fn speak(&mut self, spell: Spell) {
        let facts = spell.facts();
        self.voice(facts.element);
        self.fx.push(Fx::Rumble(0.2, 0.5, 0.1));
        let louder = self.trick_spell(facts.element);
        self.work(facts.work, Say { element: facts.element, might: self.spell_harm(louder) });
    }

    fn voice(&mut self, element: Element) {
        self.sound(match element {
            Element::Fire => Snd::Fire,
            Element::Frost => Snd::Frost,
            Element::Toll => Snd::Knell,
            _ => Snd::Light,
        });
    }

    // ---- arts --------------------------------------------------------------------------

    pub fn art(&self) -> &'static Art {
        &self.save.calling().art
    }

    pub fn art_ready(&self) -> bool {
        self.body.art >= 1.0
    }

    /// What an art's harm is multiplied by.
    pub(super) fn art_might(&self) -> f32 {
        usual_harm(self.save.level as f32) / 10.0 * self.sum.more(Perk::Craft)
    }

    /// Something was done well: the art is so much nearer.
    pub(super) fn stir(&mut self, much: f32) {
        self.stir_by(much * self.sum.more(Perk::Ready));
    }

    /// The same, whatever they have learned.
    pub(super) fn stir_by(&mut self, much: f32) {
        if self.far || self.in_town() {
            return;
        }
        let was = self.body.art;
        self.body.art = (was + much).min(1.0);
        if was < 1.0 && self.body.art >= 1.0 {
            self.sound(Snd::Ready);
        }
    }

    pub(super) fn begin_art(&mut self) {
        self.body.begin(Do::Art { said: false });
        self.body.blocking = false;
        self.body.art = self.sum.get(Perk::Leftover) as f32 / 100.0;
        self.sound(Snd::ArtWind);
        self.fx.push(Fx::Rumble(0.3, 0.6, 0.3));
    }

    pub(super) fn let_art_go(&mut self) {
        let art = self.art();
        let say = Say { element: art.element, might: self.art_might() * self.finale_might() };
        self.voice(art.element);
        self.sound(Snd::Art);
        self.fx.push(Fx::Shake(0.7));
        self.fx.push(Fx::Rumble(1.0, 0.8, 0.35));
        self.fx.push(Fx::Cry(art.cry.into()));
        self.hitstop = self.hitstop.max(0.09);
        for work in art.works {
            self.work(*work, say);
        }
        self.trick_art();
    }

    /// Straight ahead and through everything, as far as there is floor.
    fn rush(&mut self, harm: f32, reach: f32, wide: f32, element: Element) {
        let (at, way) = (self.body.at, self.body.ahead());
        let to = self.floor.go(at, way * reach, WIDE, false);
        let long = to.distance(at);
        for i in self.near(at, long + wide + 2.0) {
            let foe = self.foes[i].at - at;
            let along = foe.dot(way);
            let aside = foe - way * along;
            if along > -0.5 && along < long + wide && aside.length() < wide + self.foes[i].wide() {
                self.harm_foe(i, Hit { harm, shake: 5.0, element, from: at, by_hand: false, heavy: true, last: false });
                let foe = &mut self.foes[i];
                foe.shove += (aside.normalize_or(way.perp()) + way * 0.4) * 8.0 / foe.weight();
            }
        }
        for step in 0..8 {
            self.fx.push(Fx::Chips { at: at.lerp(to, step as f32 / 8.0), high: 0.5, element, many: 5, from: way });
        }
        self.body.at = to;
        self.body.pace = way * 6.0;
        self.fx.push(Fx::Wave { at: to, radius: 2.4, element });
        self.sound(Snd::Slam);
    }

    /// Whoever is down near the one in hand gets up.
    pub(super) fn raise_near(&mut self, reach: f32) {
        let at = self.body.at;
        self.everyone(|g| {
            if g.down.is_some() && g.body.at.distance(at) < reach {
                g.get_up(RAISED);
            }
        });
    }

    /// Everything near comes for the one in hand.
    pub(super) fn taunt(&mut self, reach: f32, secs: f32) {
        let (me, at) = (self.me, self.body.at);
        for foe in self.foes.iter_mut().filter(|f| f.alive() && !f.hidden && !f.practice() && f.at.distance(at) < reach) {
            foe.wake();
            foe.dared = (me, secs);
        }
    }

    // ---- what each work does -----------------------------------------------------------

    pub(super) fn work(&mut self, work: Work, say: Say) {
        let (at, way) = (self.body.at, self.body.ahead());
        let hit = |harm: f32| Hit { harm, shake: 1.6, element: say.element, from: at, by_hand: false, heavy: false, last: false };
        match work {
            Work::Bolt { harm, count, speed, blast, pierce } => {
                let aim = self.aim(30.0, 0.06);
                let harm = harm * say.might;
                let missile = match say.element {
                    Element::Fire => Missile::Coal,
                    Element::Light => Missile::Wisp,
                    _ => Missile::Salt,
                };
                let twins: &[f32] = if self.sum.has(Perk::Twin) { &[-0.05, 0.05] } else { &[0.0] };
                for twin in twins {
                    for i in 0..count {
                        let turn = twin + (f32::from(i) - f32::from(count - 1) / 2.0) * 0.09;
                        let share = if twins.len() > 1 { 0.65 } else { 1.0 };
                        let shot = self.loose(aim, turn, missile, speed, harm * share, say.element);
                        (shot.blast, shot.pierce, shot.spell, shot.shake) = (blast, pierce, true, 1.5);
                    }
                }
            }
            Work::Nova { harm, radius, shove } => {
                self.fx.push(Fx::Wave { at, radius, element: say.element });
                self.fx.push(Fx::Shake(0.3));
                let harm = harm * say.might;
                for i in self.near_in_sight(at, radius) {
                    self.harm_foe(i, Hit { shake: 4.0, ..hit(harm) });
                    let foe = &mut self.foes[i];
                    foe.toll += if say.element == Element::Toll { 7.0 } else { 0.0 };
                    foe.shove += (foe.at - at).normalize_or_zero() * shove * 4.0 / foe.weight();
                }
            }
            Work::Cone { harm, reach, arc } => {
                let harm = harm * say.might;
                for step in 1..6 {
                    let far = at + way * reach * step as f32 / 5.0;
                    self.fx.push(Fx::Chips { at: far, high: 1.0, element: say.element, many: 7, from: way });
                }
                let yaw = self.body.yaw;
                for i in self.near(at, reach) {
                    let to = self.foes[i].at - at;
                    if turn(yaw, toward(to)).abs().to_degrees() < arc && self.floor.sees(at, self.foes[i].at) {
                        self.harm_foe(i, hit(harm));
                        match say.element {
                            Element::Frost => self.foes[i].chill += 6.0,
                            Element::Fire => self.foes[i].burn += 6.0,
                            _ => {}
                        }
                    }
                }
            }
            Work::Chain { harm, leaps } => {
                let harm = harm * say.might;
                let mut from = at;
                let mut struck: Vec<usize> = Vec::new();
                for leap in 0..leaps {
                    let reach = if leap == 0 { 14.0 } else { 7.0 };
                    let next = self.near(from, reach).into_iter()
                        .filter(|i| !struck.contains(i) && self.floor.sees(from, self.foes[*i].at) && (leap > 0 || turn(self.body.yaw, toward(self.foes[*i].at - at)).abs() < 0.6))
                        .min_by(|a, b| self.foes[*a].at.distance(from).total_cmp(&self.foes[*b].at.distance(from)));
                    let Some(i) = next else { break };
                    let to = self.foes[i].at;
                    for step in 0..6 {
                        self.fx.push(Fx::Chips { at: from.lerp(to, step as f32 / 6.0), high: 1.2, element: say.element, many: 2, from: Vec2::ZERO });
                    }
                    self.harm_foe(i, hit(harm * 0.88f32.powi(leap.into())));
                    struck.push(i);
                    from = to;
                }
            }
            Work::Heal(share) => self.heal(share),
            Work::Share(share) => {
                self.heal(share);
                if self.away {
                    self.wants.push(Want::Share(share));
                } else {
                    self.heal_near(share);
                }
                let at = self.body.at;
                self.fx.push(Fx::Wave { at, radius: SHARED, element: Element::Light });
            }
            Work::Balm(share) => self.body.balm = (self.body.max_life * share / 10.0, 10.0),
            Work::Ward(harm) => {
                self.body.ward = harm * say.might;
                self.sound(Snd::Ward);
            }
            Work::Drain { harm, share } => {
                let harm = harm * say.might;
                let next = self.near(at, 10.0).into_iter().filter(|i| turn(self.body.yaw, toward(self.foes[*i].at - at)).abs() < 0.5 && self.floor.sees(at, self.foes[*i].at)).min_by(|a, b| self.foes[*a].at.distance(at).total_cmp(&self.foes[*b].at.distance(at)));
                if let Some(i) = next {
                    let took = self.harm_foe(i, hit(harm));
                    self.body.life = (self.body.life + took * share).min(self.body.max_life);
                }
            }
            Work::Field { harm, radius, secs } => {
                let harm = harm * say.might;
                // Where one looks: at someone, or at the floor.
                let (to, high) = self.aim(10.0, 0.12);
                let to = if high < 0.3 || self.near(to, 0.4).iter().any(|i| self.foes[*i].shows()) { to } else { at + (to - at).clamp_length_max(5.0) * 0.95 };
                self.fields.push(Field { id: 0, at: to, radius, harm, element: say.element, left: secs, tick: 0.0, theirs: false, whose: self.me });
            }
            Work::Blink(reach) => {
                let wish = if self.body.pace.length() > 1.0 { self.body.pace.normalize() } else { way };
                let mut to = at;
                for step in 1..=(reach / 0.4) as i32 {
                    let next = at + wish * step as f32 * 0.4;
                    let tile = self.floor.tile_at(next);
                    if tile.walks() {
                        to = next;
                    } else if tile != Tile::Deep {
                        break;
                    }
                }
                self.fx.push(Fx::Chips { at, high: 1.0, element: Element::Light, many: 16, from: Vec2::ZERO });
                self.body.at = self.floor.slide(to, WIDE, false);
                self.sound(Snd::Blink);
            }
            Work::Fury { might, secs } => self.body.fury = (might, secs),
            Work::Slow { share, secs } => {
                self.fx.push(Fx::Wave { at, radius: 12.0, element: Element::None });
                for i in self.near(at, 13.0) {
                    self.foes[i].slow = (if self.foes[i].kind.is_lord() { share.max(0.6) } else { share }, secs);
                }
            }
            Work::Friend { secs } => self.friend = Some(Friend { at: at + way, left: secs, wait: 0.5 }),
            Work::Pull(reach) => {
                for i in self.near_in_sight(at, reach) {
                    let foe = &mut self.foes[i];
                    if turn(self.body.yaw, toward(foe.at - at)).abs() < 0.9 {
                        let to = at - foe.at;
                        foe.shove += to.normalize_or_zero() * (to.length() - 1.6).max(0.0) * 4.2 / foe.weight();
                        foe.chill += 3.0;
                    }
                }
            }
            Work::Unseen(secs) => {
                self.body.unseen = secs;
                for foe in &mut self.foes {
                    foe.lose_sight();
                }
            }
            Work::Sight => {
                self.seen.iter_mut().for_each(|s| *s = true);
                self.drafts = (0..self.floor.tiles.len() as i32).map(|i| glam::IVec2::new(i % self.floor.w, i / self.floor.w)).filter(|c| self.floor.tile(*c) == Tile::Hidden && Floor::middle(*c).distance(at) < 40.0).collect();
                self.fx.push(Fx::Changed);
            }
            Work::Rush { harm, reach, wide } => self.rush(harm * say.might, reach, wide, say.element),
            Work::Raise(reach) => {
                self.fx.push(Fx::Wave { at, radius: reach, element: Element::Light });
                if self.away {
                    self.wants.push(Want::Raise(reach));
                } else {
                    self.raise_near(reach);
                }
            }
            Work::Taunt { reach, secs } => {
                if self.away {
                    self.wants.push(Want::Taunt(reach, secs));
                } else {
                    self.taunt(reach, secs);
                }
            }
            Work::Pay(share) => {
                self.body.life = (self.body.life * (1.0 - share)).max(1.0);
                self.fx.push(Fx::Bleed(0.8));
            }
            Work::Chance(works) => {
                if let Some(work) = self.rng.pick(works).copied() {
                    self.work(work, say);
                }
            }
        }
    }
}
