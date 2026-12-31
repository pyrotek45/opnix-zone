//! What the skills do. Each of them is something that happens in a fight and can be seen to:
//! a charge, a wisp out of the dead, a lamp that blinds. None of them is a number.

use super::{
    far::Want,
    foe::Foe,
    game::{Field, Fx, Game, Snd},
    hero::Hit,
    map::ahead,
};
use crate::data::{
    arms::Element,
    foes::{Kind, Missile},
    perks::Perk,
};
use glam::Vec2;

/// A run this far along makes a charge of the first blow.
const CHARGES_FROM: f32 = 0.6;
const CHARGE_HARM: f32 = 1.5;
const CHARGE_SHAKE: f32 = 3.0;
const CHARGE_THROWS: f32 = 13.0;
/// Metres more that the feet carry it.
pub(super) const CHARGE_STEP: f32 = 2.6;
/// The leap out of a dodge: how wide it comes down, and its share of the blow's harm.
const SLAM: f32 = 3.4;
const SLAM_HARM: f32 = 0.8;
/// A dodge cuts what is within so many metres of it.
const RAZOR: f32 = 0.95;
const RAZOR_HARM: f32 = 7.0;
const RAZOR_WOUND: f32 = 3.0;
/// Seconds between the flames a dodge leaves, how wide each is and how long it burns.
const TRAIL_EVERY: f32 = 0.09;
const TRAIL: f32 = 0.95;
const TRAIL_BURNS: f32 = 2.6;
const TRAIL_HARM: f32 = 2.6;
/// How much of its life something that reels may have left and still be finished.
const FINISHED_UNDER: f32 = 0.35;
const FINISH_SCARES: f32 = 5.0;
/// Every so many spells one is free, and so many times as strong.
const THIRD: u32 = 3;
const THIRD_MIGHT: f32 = 2.0;
/// Blows a weapon keeps a spell for, and how far and how hard it goes off.
const BLADE_BLOWS: u8 = 3;
const BLADE: f32 = 2.4;
const BLADE_HARM: f32 = 5.0;
const SHATTER: f32 = 3.4;
const SHATTER_HARM: f32 = 11.0;
const SOUL_REACH: f32 = 14.0;
const SOUL_HARM: f32 = 13.0;
const SOUL_PACE: f32 = 13.0;
/// What a heavy blow makes of each measure of the toll, and of each of an open wound.
const CLAP_HARM: f32 = 2.6;
const CLAP: f32 = 3.0;
const RUPTURE_HARM: f32 = 3.4;
/// Neither goes on for ever.
const MOST_PENT_UP: f32 = 12.0;
const CHIME: f32 = 5.0;
const TENOR: f32 = 14.0;
/// An art's share of what everybody near is given of theirs.
const DUET: f32 = 0.34;
pub(super) const DUET_REACH: f32 = 18.0;
const RUSHES: u8 = 5;
const RUSH_SECS: f32 = 6.0;
const RUSH_HASTE: f32 = 0.07;
const OVERKILL: f32 = 5.0;
const MOST_OVER: f32 = 60.0;
/// The lamp put on in somebody's face.
const FLASH: f32 = 7.0;
const FLASH_OIL: f32 = 0.06;
const FLASH_WAIT: f32 = 7.0;
const SPARKS: usize = 4;
const SPARK_HARM: f32 = 6.0;
const PURSE: f32 = 0.05;
const FINALE_AFTER: f32 = 0.7;
const FINALE_MIGHT: f32 = 0.6;
const UPRISING: f32 = 6.0;
/// How far from one's side whoever walks beside one stands, and when it is lost.
const AT_YOUR_SIDE: f32 = 2.2;
const LOST: f32 = 16.0;
/// How far behind somebody their company turns up, and how wide it is, in metres.
const STANDS_BEHIND: f32 = 1.4;
const COMPANY_WIDE: f32 = 0.35;
const GOES_FOR: f32 = 8.0;

/// What one's skills have in hand at the moment.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tricks {
    charging: bool,
    slamming: bool,
    /// Those this dodge has cut already, and seconds until it leaves the next flame.
    cut: [u32; 4],
    trail: f32,
    /// Spells said so far.
    said: u32,
    /// What the weapon has of the last spell, and for how many blows.
    blade: Element,
    blows: u8,
    /// Kills one after another, and seconds left of them.
    pub rush: u8,
    pub rush_left: f32,
    flash: f32,
    /// Seconds until the art goes off again.
    finale: f32,
    again: bool,
}

impl Tricks {
    /// How many times as fast blows and feet are for having just killed.
    pub fn hurry(&self) -> f32 {
        1.0 + RUSH_HASTE * f32::from(self.rush)
    }

    /// What the weapon has on it of a spell, if it has.
    pub fn blade(&self) -> Option<Element> {
        (self.blows > 0).then_some(self.blade)
    }
}

impl Game {
    fn trick_hit(&self, harm: f32, shake: f32, element: Element, from: Vec2) -> Hit {
        Hit { harm: self.spell_harm(harm), shake, element, from, by_hand: false, heavy: false, last: false }
    }

    /// Their seconds go by.
    pub(super) fn tricks_step(&mut self, dodging: bool, dt: f32) {
        let k = &mut self.body.tricks;
        (k.flash, k.rush_left) = ((k.flash - dt).max(0.0), (k.rush_left - dt).max(0.0));
        if k.rush_left <= 0.0 {
            k.rush = 0;
        }
        if k.finale > 0.0 {
            k.finale -= dt;
            if k.finale <= 0.0 {
                k.again = true;
                self.let_art_go();
                self.body.tricks.again = false;
            }
        }
        if dodging {
            self.dodge_cuts(dt);
        } else {
            (self.body.tricks.cut, self.body.tricks.trail) = ([0; 4], 0.0);
        }
    }

    fn dodge_cuts(&mut self, dt: f32) {
        let at = self.body.at;
        if self.sum.has(Perk::Trail) {
            self.body.tricks.trail -= dt;
            if self.body.tricks.trail <= 0.0 {
                self.body.tricks.trail = TRAIL_EVERY;
                let harm = self.spell_harm(TRAIL_HARM);
                self.fields.push(Field { id: 0, at, radius: TRAIL, harm, element: Element::Fire, left: TRAIL_BURNS, tick: 0.0, theirs: false, whose: self.me });
            }
        }
        if self.sum.has(Perk::Razor) {
            for i in self.near(at, RAZOR) {
                let id = self.foes[i].id;
                let cut = &mut self.body.tricks.cut;
                let Some(free) = cut.iter().position(|c| *c == 0).filter(|_| !cut.contains(&id)) else { continue };
                cut[free] = id;
                let hit = self.trick_hit(RAZOR_HARM, 1.0, Element::Blood, at);
                self.harm_foe(i, hit);
                self.foes[i].bleed += RAZOR_WOUND;
                self.sound_at(Snd::Hit, at);
            }
        }
    }

    /// A blow is begun; says how much farther the feet carry it.
    pub(super) fn trick_strike(&mut self, heavy: bool, dodging: bool, by_hand: bool) -> f32 {
        let charge = self.sum.has(Perk::Charge) && !heavy && by_hand && self.body.stride > CHARGES_FROM;
        let slam = self.sum.has(Perk::Slam) && heavy && dodging;
        (self.body.tricks.charging, self.body.tricks.slamming) = (charge, slam);
        if charge || slam {
            self.sound(Snd::BigSwing);
            CHARGE_STEP
        } else {
            0.0
        }
    }

    /// What is on this blow before it lands.
    pub(super) fn trick_blow(&mut self, hit: &mut Hit) {
        if self.body.tricks.charging {
            (hit.harm, hit.shake) = (hit.harm * CHARGE_HARM, hit.shake * CHARGE_SHAKE);
        }
        if let Some(element) = self.body.tricks.blade().filter(|_| hit.element == Element::None) {
            hit.element = element;
        }
    }

    /// And once it has.
    pub(super) fn trick_landed(&mut self, hit: Hit, struck: &[usize]) {
        let (at, way) = (self.body.at, self.body.ahead());
        if std::mem::take(&mut self.body.tricks.charging) && !struck.is_empty() {
            for i in struck {
                let foe = &mut self.foes[*i];
                foe.shove += way * CHARGE_THROWS / foe.weight();
            }
            self.fx.push(Fx::Wave { at: at + way, radius: 2.2, element: Element::None });
            self.fx.push(Fx::Shake(0.5));
            self.sound(Snd::Slam);
        }
        if std::mem::take(&mut self.body.tricks.slamming) {
            let at = at + way;
            self.fx.push(Fx::Wave { at, radius: SLAM, element: Element::None });
            self.fx.push(Fx::Shake(0.6));
            self.fx.push(Fx::Rumble(1.0, 0.4, 0.2));
            self.sound(Snd::Slam);
            for i in self.near_in_sight(at, SLAM).into_iter().filter(|i| !struck.contains(i)) {
                self.harm_foe(i, Hit { harm: hit.harm * SLAM_HARM, by_hand: false, from: at, ..hit });
            }
        }
        if self.body.tricks.blows > 0 && let Some(first) = struck.first() {
            self.body.tricks.blows -= 1;
            let (element, at) = (self.body.tricks.blade, self.foes[*first].at);
            self.fx.push(Fx::Wave { at, radius: BLADE, element });
            self.sound_at(Snd::Light, at);
            let hit = self.trick_hit(BLADE_HARM, 1.0, element, at);
            for i in self.near_in_sight(at, BLADE) {
                self.harm_foe(i, hit);
            }
        }
    }

    /// Whether the spell that is about to be said costs nothing.
    pub(super) fn third_spell(&self) -> bool {
        self.sum.has(Perk::Third) && self.body.tricks.said % THIRD == THIRD - 1
    }

    /// A spell is being said: how many times as strong it is.
    pub(super) fn trick_spell(&mut self, element: Element) -> f32 {
        let loud = self.third_spell();
        self.body.tricks.said += 1;
        if self.sum.has(Perk::Spellblade) {
            (self.body.tricks.blade, self.body.tricks.blows) = (element, BLADE_BLOWS);
        }
        if loud {
            let at = self.body.at;
            self.fx.push(Fx::Wave { at, radius: 3.0, element });
            self.fx.push(Fx::Shake(0.3));
            return THIRD_MIGHT;
        }
        1.0
    }

    /// How many times the harm a blow by hand does that finds something in this state.
    pub(super) fn trick_opening(&self, foe: &Foe) -> f32 {
        const AMBUSH: f32 = 2.5;
        if self.sum.has(Perk::Ambush) && !foe.awake() { AMBUSH } else { 1.0 }
    }

    /// A heavy blow sets off what has been gathering in somebody: the harm it adds.
    pub(super) fn trick_sets_off(&mut self, i: usize) -> f32 {
        let (at, tall) = (self.foes[i].at, self.foes[i].tall());
        let mut more = 0.0;
        if self.sum.has(Perk::Clapper) && self.foes[i].toll > 0.5 {
            let pent_up = std::mem::take(&mut self.foes[i].toll).min(MOST_PENT_UP);
            more += self.spell_harm(CLAP_HARM * pent_up);
            self.fx.push(Fx::Wave { at, radius: CLAP, element: Element::Toll });
            self.sound_at(Snd::Knell, at);
            for j in self.near(at, CLAP) {
                self.foes[j].stance -= 1.5;
            }
        }
        if self.sum.has(Perk::Rupture) && self.foes[i].bleed > 0.5 {
            let pent_up = std::mem::take(&mut self.foes[i].bleed).min(MOST_PENT_UP);
            more += self.spell_harm(RUPTURE_HARM * pent_up);
            self.fx.push(Fx::Chips { at, high: tall * 0.6, element: Element::Blood, many: 40, from: Vec2::ZERO });
            self.fx.push(Fx::Shake(0.3));
        }
        more
    }

    /// Whether what is reeling is finished by this.
    pub(super) fn finishes(&self, i: usize) -> bool {
        let f = &self.foes[i];
        self.sum.has(Perk::Finish) && !f.kind.is_lord() && !f.practice() && f.life < f.max * FINISHED_UNDER
    }

    /// The rest of them see it.
    pub(super) fn finished(&mut self, at: Vec2) {
        self.fx.push(Fx::Wave { at, radius: FINISH_SCARES, element: Element::Blood });
        self.fx.push(Fx::Shake(0.4));
        for i in self.near(at, FINISH_SCARES) {
            self.foes[i].stance -= self.foes[i].sturdy() * 0.5;
            self.foe_shaken(i);
        }
    }

    /// Somebody has just died by one's own doing: with `over` more harm than it took.
    pub(super) fn trick_kill(&mut self, i: usize, over: f32, finished: bool) {
        let (at, tall, chilled) = (self.foes[i].at, self.foes[i].tall(), self.foes[i].chill > 0.0);
        if self.sum.has(Perk::Rampage) {
            let k = &mut self.body.tricks;
            (k.rush, k.rush_left) = ((k.rush + 1).min(RUSHES), RUSH_SECS);
            self.fx.push(Fx::Rumble(0.3, 0.9, 0.12));
        }
        if chilled && self.sum.has(Perk::Shatter) {
            self.fx.push(Fx::Wave { at, radius: SHATTER, element: Element::Frost });
            self.sound_at(Snd::Frost, at);
            let hit = self.trick_hit(SHATTER_HARM, 1.5, Element::Frost, at);
            for j in self.near_in_sight(at, SHATTER) {
                self.foes[j].chill += 2.0;
                self.harm_foe(j, hit);
            }
        }
        let near = |g: &Self, reach: f32| {
            let mut all = g.near_in_sight(at, reach);
            all.sort_by(|a, b| g.foes[*a].at.distance(at).total_cmp(&g.foes[*b].at.distance(at)));
            all.into_iter().map(|j| (g.foes[j].at, g.foes[j].tall())).collect::<Vec<_>>()
        };
        let mut out: Vec<(Vec2, f32, Missile, f32, Element)> = Vec::new();
        if self.sum.has(Perk::Soulshot) && let Some((to, high)) = near(self, SOUL_REACH).first() {
            out.push((*to, *high, Missile::Wisp, SOUL_HARM, Element::Light));
        }
        if finished && self.sum.has(Perk::Fireworks) {
            out.extend(near(self, SOUL_REACH).into_iter().take(SPARKS).map(|(to, high)| (to, high, Missile::Coal, SPARK_HARM, Element::Fire)));
            self.fx.push(Fx::Chips { at, high: tall, element: Element::Fire, many: 40, from: Vec2::ZERO });
            self.sound_at(Snd::Fire, at);
        }
        for (to, high, missile, harm, element) in out {
            let harm = self.spell_harm(harm);
            let far = (to - at).length().max(0.1);
            let shot = self.loose((to, high * 0.6), 0.0, missile, SOUL_PACE, harm, element);
            (shot.at, shot.way) = (at, (to - at) / far * SOUL_PACE);
            (shot.high, shot.rise) = (tall * 0.7, (high * 0.6 - tall * 0.7) * SOUL_PACE / far);
            (shot.spell, shot.left) = (true, 1.6);
        }
        if over > 1.0 && self.sum.has(Perk::Overkill) && let Some(j) = self.near_in_sight(at, OVERKILL).into_iter().min_by(|a, b| self.foes[*a].at.distance(at).total_cmp(&self.foes[*b].at.distance(at))) {
            let harm = over.min(self.spell_harm(MOST_OVER));
            self.fx.push(Fx::Chips { at: self.foes[j].at, high: 1.0, element: Element::Blood, many: 16, from: at - self.foes[j].at });
            self.harm_foe(j, Hit { harm, shake: 1.5, element: Element::Blood, from: at, by_hand: false, heavy: false, last: false });
        }
    }

    /// A perfect block, for those who ring.
    pub(super) fn trick_block(&mut self) {
        if !self.sum.has(Perk::Chime) {
            return;
        }
        let at = self.body.at;
        self.fx.push(Fx::Wave { at, radius: CHIME, element: Element::Toll });
        self.sound(Snd::Bell);
        for i in self.near(at, CHIME) {
            self.foes[i].toll += 3.0;
            self.foes[i].stance -= 2.0;
            self.foe_shaken(i);
        }
    }

    /// The lamp has just been put on.
    pub(super) fn flash(&mut self) {
        if !self.sum.has(Perk::Flash) || self.body.tricks.flash > 0.0 || self.save.oil <= FLASH_OIL || self.in_town() {
            return;
        }
        self.body.tricks.flash = FLASH_WAIT;
        self.save.oil -= FLASH_OIL;
        let at = self.body.at;
        self.fx.push(Fx::Wave { at, radius: FLASH, element: Element::Light });
        self.fx.push(Fx::Shake(0.25));
        self.sound(Snd::Light);
        for i in self.near_in_sight(at, FLASH) {
            let share = if self.foes[i].kind.is_lord() { 0.12 } else { 1.1 };
            self.foes[i].wake();
            self.foes[i].stance -= self.foes[i].sturdy() * share;
            self.foe_shaken(i);
        }
    }

    pub(super) fn gold_rings(&mut self) {
        if self.sum.has(Perk::Purse) {
            self.stir(PURSE);
        }
    }

    /// What is multiplied when it is the art's second time.
    pub(super) fn finale_might(&self) -> f32 {
        if self.body.tricks.again { FINALE_MIGHT } else { 1.0 }
    }

    /// An art has been let go.
    pub(super) fn trick_art(&mut self) {
        if self.body.tricks.again {
            return;
        }
        let at = self.body.at;
        if self.sum.has(Perk::Tenor) {
            self.fx.push(Fx::Wave { at, radius: TENOR, element: Element::Toll });
            self.sound(Snd::Knell);
            for i in self.near_in_sight(at, TENOR) {
                let share = if self.foes[i].kind.is_lord() { 0.3 } else { 1.2 };
                self.foes[i].stance -= self.foes[i].sturdy() * share;
                self.foe_shaken(i);
            }
        }
        if self.sum.has(Perk::Duet) && !self.others.is_empty() {
            if self.away { self.wants.push(Want::Duet) } else { self.duet() }
        }
        if self.sum.has(Perk::Finale) {
            self.body.tricks.finale = FINALE_AFTER;
        }
    }

    /// Everybody near but whoever is in hand is so much nearer to an art of their own.
    pub(super) fn duet(&mut self) {
        let (me, at) = (self.me, self.body.at);
        self.everyone(|g| {
            if g.me != me && g.down.is_none() && g.body.at.distance(at) < DUET_REACH {
                g.stir_by(DUET);
            }
        });
    }

    /// A friend is on their feet again, and everything round them is not.
    pub(super) fn uprising(&mut self, at: Vec2) {
        if !self.sum.has(Perk::Uprising) {
            return;
        }
        self.fx.push(Fx::Wave { at, radius: UPRISING, element: Element::Light });
        self.fx.push(Fx::Shake(0.5));
        self.sound_at(Snd::Slam, at);
        for i in self.near(at, UPRISING) {
            let foe = &mut self.foes[i];
            foe.shove += (foe.at - at).normalize_or_zero() * CHARGE_THROWS / foe.weight();
            foe.stance -= foe.sturdy() * if foe.kind.is_lord() { 0.15 } else { 1.0 };
            self.foe_shaken(i);
        }
    }

    // ---- somebody with you ---------------------------------------------------------------

    /// Whoever has learned not to be alone is met at the stair. Only where the foes are kept.
    pub(super) fn meet_company(&mut self) {
        let before: Vec<u32> = self.beside.drain(..).map(|b| b.1).collect();
        self.foes.retain(|f| !before.contains(&f.id));
        if self.away || self.in_town() || self.in_camp() || self.is_gathering() {
            return;
        }
        let level = self.level();
        for id in self.ids() {
            let wants = self.with(id, |g| g.sum.has(Perk::Company).then_some((g.body.at, g.body.yaw)));
            if let Some((hero, yaw)) = wants {
                let at = self.behind(hero, yaw);
                let foe = self.add_foe(Kind::HollowSquire, at, level);
                if let Some(f) = self.foes.iter_mut().find(|f| f.id == foe) {
                    (f.tame, f.ally) = (true, true);
                    f.calm();
                }
                self.beside.push((id, foe));
            }
        }
    }

    /// A place behind somebody, as far as there is floor: never on the other side of a wall.
    fn behind(&self, hero: Vec2, yaw: f32) -> Vec2 {
        self.floor.go(hero, -ahead(yaw) * STANDS_BEHIND, COMPANY_WIDE, false)
    }

    /// They keep to one's side, and go for what goes for them.
    pub(super) fn company_step(&mut self, dt: f32) {
        for (id, foe) in self.beside.clone() {
            let Some(i) = self.foes.iter().position(|f| f.id == foe && f.alive()) else { continue };
            if !self.ids().contains(&id) || self.foes[i].quarrel.is_some() {
                continue;
            }
            let at = self.foes[i].at;
            let prey = self.foes.iter().filter(|f| f.awake() && f.solid() && !f.tame && f.at.distance(at) < GOES_FOR && self.floor.sees(at, f.at)).min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at))).map(|f| f.id);
            if prey.is_some() {
                self.foes[i].quarrel = prey;
                continue;
            }
            let (hero, yaw) = self.with(id, |g| (g.body.at, g.body.yaw));
            let side = hero - ahead(yaw).perp() * 1.2;
            let far = at.distance(hero);
            let step = if far > AT_YOUR_SIDE { (side - at).normalize_or_zero() * (far * 1.6).clamp(1.5, 6.0) } else { Vec2::ZERO };
            let to = self.floor.go(at, step * dt, COMPANY_WIDE, false);
            let lost = far > LOST || far > 5.0 && to.distance(at) < step.length() * dt * 0.2;
            let to = if lost { self.behind(hero, yaw) } else { to };
            let foe = &mut self.foes[i];
            (foe.pace, foe.at) = (step, to);
            let look = if step == Vec2::ZERO { yaw } else { super::map::toward(step) };
            foe.yaw += super::map::turn(foe.yaw, look).clamp(-6.0 * dt, 6.0 * dt);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{data::skills::SKILLS, sim::{Input, save::Save}};

    /// Somebody who has learned one thing, on a floor with three before them.
    fn with(perk: Perk) -> Game {
        let mut save = Save::new("ANN", 0, 0, 7);
        save.level = 5;
        save.skills.fill(0);
        let skill = SKILLS.iter().position(|s| s.perks.iter().any(|(p, _)| *p == perk)).unwrap_or_else(|| panic!("{perk:?} is nobody's"));
        save.skills[skill] = 1;
        let mut game = Game::new(save);
        game.pages.clear();
        game.enter(2);
        game.foes.clear();
        let (at, way) = (game.body.at, game.body.ahead());
        for (far, aside) in [(1.4, 0.0), (1.8, 0.9), (2.2, -0.9)] {
            game.add_foe(Kind::Rattlebone, at + way * far + way.perp() * aside, 3.0);
        }
        for f in &mut game.foes {
            (f.max, f.life) = (500.0, 500.0);
            f.wake();
        }
        game.fx.clear();
        game
    }

    fn plain(game: &Game) -> Hit {
        Hit { harm: 10.0, shake: 1.0, element: Element::None, from: game.body.at, by_hand: true, heavy: false, last: false }
    }

    #[test]
    fn nothing_that_is_learned_is_only_a_number() {
        for s in &SKILLS {
            assert!(s.perks.iter().any(|(p, _)| p.is_rule() || matches!(p, Perk::Rally | Perk::Sharecup | Perk::Spite | Perk::Thirst | Perk::Anger)), "{} is a number", s.name);
        }
    }

    #[test]
    fn a_dodge_through_them_cuts_each_once_and_can_leave_a_fire() {
        let mut game = with(Perk::Razor);
        game.body.at = game.foes[0].at;
        (0..5).for_each(|_| game.tricks_step(true, 0.02));
        let lost = 500.0 - game.foes[0].life;
        assert!(lost > 0.0 && game.foes[0].bleed > 0.0);
        (0..5).for_each(|_| game.tricks_step(true, 0.02));
        assert_eq!(500.0 - game.foes[0].life, lost);
        let mut game = with(Perk::Trail);
        (0..20).for_each(|_| game.tricks_step(true, 0.02));
        assert!(game.fields.len() >= 3);
    }

    #[test]
    fn the_third_spell_is_free_and_louder() {
        let mut game = with(Perk::Third);
        let said: Vec<(bool, f32)> = (0..6).map(|_| (game.third_spell(), game.trick_spell(Element::Fire))).collect();
        assert_eq!(said.iter().map(|s| s.0).collect::<Vec<_>>(), [false, false, true, false, false, true]);
        assert!(said[2].1 > said[1].1);
    }

    #[test]
    fn the_dead_go_on_to_the_living() {
        for (perk, set) in [(Perk::Shatter, 0), (Perk::Overkill, 1), (Perk::Soulshot, 2), (Perk::Fireworks, 3)] {
            let mut game = with(perk);
            if set == 0 {
                game.foes[0].chill = 3.0;
            }
            game.foes[0].life = 1.0;
            let hit = Hit { harm: 60.0, last: true, ..plain(&game) };
            game.harm_foe(0, hit);
            let shots = game.shots.len();
            let hurt = game.foes[1..].iter().any(|f| f.life < 500.0);
            assert!(hurt || shots > 0, "{perk:?}");
        }
    }

    #[test]
    fn a_heavy_blow_sets_off_what_is_pent_up() {
        for perk in [Perk::Clapper, Perk::Rupture] {
            let mut game = with(perk);
            let hit = Hit { heavy: true, ..plain(&game) };
            let plain = game.harm_foe(0, hit);
            (game.foes[0].toll, game.foes[0].bleed) = (6.0, 6.0);
            assert!(game.harm_foe(0, hit) > plain * 1.5, "{perk:?}");
        }
    }

    #[test]
    fn what_reels_and_is_nearly_done_is_done() {
        let mut game = with(Perk::Finish);
        game.foes[0].life = 150.0;
        game.foes[0].state = super::super::foe::State::Reel { t: 1.0 };
        let hit = plain(&game);
        game.harm_foe(0, hit);
        assert!(!game.foes[0].alive() && game.foes[1].alive());
    }

    #[test]
    fn the_lamp_blinds_whoever_looks_and_not_twice_at_once() {
        let mut game = with(Perk::Flash);
        let oil = game.save.oil;
        game.flash();
        assert!(game.foes.iter().any(|f| matches!(f.state, super::super::foe::State::Reel { .. })));
        let after = game.save.oil;
        assert!(after < oil);
        game.flash();
        assert_eq!(game.save.oil, after);
    }

    #[test]
    fn an_art_can_go_off_twice_and_ring_the_room() {
        let mut game = with(Perk::Finale);
        game.let_art_go();
        let once = game.foes.iter().map(|f| f.life).sum::<f32>();
        assert!(game.body.tricks.finale > 0.0);
        (0..60).for_each(|_| game.tricks_step(false, 0.02));
        let twice = game.foes.iter().map(|f| f.life).sum::<f32>();
        assert!(twice < once || game.body.ward > 0.0);
        assert_eq!(game.body.tricks.finale.max(0.0), 0.0, "and not a third time");
    }

    #[test]
    fn whoever_is_not_alone_has_somebody_who_follows_and_fights() {
        let mut game = with(Perk::Company);
        game.enter(2);
        assert_eq!(game.beside.len(), 1);
        let id = game.beside[0].1;
        let hero = game.body.at;
        let to = game.floor.go(hero, game.body.ahead() * 3.0, 0.4, false);
        game.foes.retain(|f| f.id == id);
        let foe = game.add_foe(Kind::Rattlebone, to, 3.0);
        if let Some(f) = game.foes.iter_mut().find(|f| f.id == foe) {
            f.wake();
            f.max *= 0.4;
            f.life = f.max;
        }
        for _ in 0..60 * 20 {
            game.body.life = game.body.max_life;
            game.step(&Input::default());
        }
        assert!(game.foes.iter().any(|f| f.id == id && f.alive()), "it is there still");
        assert!(game.foes.iter().find(|f| f.id == foe).is_none_or(|f| f.life < f.max), "it fought");
    }
}
