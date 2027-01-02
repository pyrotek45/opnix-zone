//! Shooting, as in IRON TOWN, and striking, as in HUSH: what the hands do.

use super::{
    bag::Item,
    body::{Asked, Do, Hand, Input, REMEMBER, look, toward, xz},
    foe::Foe,
    game::{Ask, Blow as Hit, Game, News, Shot, ShotKind, Whose},
    cover::PLANK_LEAVES,
    places::{Struck, What},
};
use crate::data::{
    blades::{Blow, Special},
    cues::Cue,
    foes::Kind,
    guns::{GunKind, Quirk},
    skills::{Boost, CLOSE, FAR_OFF, Perk, SPITEFUL, Skill},
    stuff::{Element, Sort, Stuff},
};
use glam::{Quat, Vec2, Vec3};
use oz_core::arsenal::{Action, Bracing, FireMode, ReloadStyle, falloff, pellet_offset, shot_kick};
use oz_core::handling::{MAG_IN, MAG_OUT, RACKED, ROUND_IN};

/// Seconds to have the other thing in hand.
pub const SWAP: f32 = 0.3;
/// Seconds to bring it up to the eye, for a light gun.
const TO_THE_EYE: f32 = 0.16;
/// And for the heaviest: nobody waits longer for the sights.
const TO_THE_EYE_MOST: f32 = 0.23;
/// How much harder a hit to the head knocks somebody.
const HEAD_KNOCKS: f32 = 1.7;
/// A block raised this short a time ago is a parry.
const PERFECT: f32 = 0.17;
/// How long the answer to a parry or a clean dodge is open, and what it is worth.
const ANSWER: f32 = 1.6;
const ANSWERED: f32 = 1.6;
/// Which part of the rest after a blow the next one may begin in.
const CHAIN: f32 = 0.48;
/// A blow out of a dodge comes this much sooner.
const OUT_OF_DODGE: f32 = 0.78;
/// How long the world holds still for a blow that lands, for one that kills and for a heavy one, for a
/// blow of this wind-up; a slow one holds it longer.
const HOLDS: (f32, f32, f32) = (0.045, 0.085, 0.11);
const HOLDS_WIND: f32 = 0.17;
/// How far off somebody may be for the feet to carry a blow to them, and how much farther they step.
const CARRIED_FROM: f32 = 1.8;
const CARRIED_ON: f32 = 1.2;
/// Metres over one's feet at which a blade still reaches what hovers.
const UP_IN_THE_AIR: f32 = 2.6;
/// What acid leaves of the plate of whoever it gets on.
const ACID_LEAVES: f32 = 0.5;
/// The string begins again after so many seconds.
const FORGETS: f32 = 0.55;
/// Holding the button for so long makes the next one heavy.
const HOLD_HEAVY: f32 = 0.34;
/// How far a shot is worth following.
const FAR: f32 = 170.0;
/// How much of what one does is lost with a thing that is worn out.
const WORN: f32 = 0.45;
/// Wear of one shot and of one blow: some hundreds of them until it has to be mended.
const SHOT_WEARS: f32 = 1.0 / 900.0;
const BLOW_WEARS: f32 = 1.0 / 420.0;
/// The guns of a world that is not trying to kill you with its own weapons: harm to a head.
const HEAD: f32 = 1.8;
/// How much of its kick and spread is left to a gun with legs or a brace, crouching.
const BRACED: f32 = 0.45;
/// Harm to whoever stands right in what their own rounds do.
const OWN_BURST: f32 = 12.0;
/// The share of the harm that goes on into the next of them, and how many metres behind the first they may be.
const THROUGH: f32 = 0.6;
const PIERCES: f32 = 12.0;
/// The share of the harm that rounds which go off do round about.
const GOES_OFF: f32 = 0.35;

/// What a line of fire meets first among the living.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub far: f32,
    pub foe: usize,
    pub head: bool,
}

/// Seconds a gun stays up after a shot.
const STAYS_UP: f32 = 1.4;

impl Game {
    pub(super) fn arms_step(&mut self, input: &Input, dt: f32) {
        let h = &mut self.hero;
        let a = &mut h.arms;
        a.cool = (a.cool - dt).max(0.0);
        a.since += dt;
        a.drawn += dt;
        a.bloom = (a.bloom - dt * 2.6).max(0.0);
        h.thrown_wait = (h.thrown_wait - dt).max(0.0);
        h.kick = a.climb.step(dt);
        if h.down.is_some() || h.resting {
            (h.arms.aim, h.arms.aims) = (0.0, false);
            h.block = None;
            return;
        }
        self.fill_up(dt);
        self.swap(input);
        self.hand_step();
        if input.throw {
            self.use_item();
        }
        if input.item != 0 {
            self.next_item(input.item);
        }
        self.strike_step(input, dt);
        // From a car: passengers shoot, drivers drive.
        if self.hero.seat.is_some_and(|s| s.1 == 0) || self.hero.board.is_some() {
            (self.hero.arms.aim, self.hero.arms.aims) = (0.0, false);
            return;
        }
        self.gun_step(input, dt);
    }

    fn fill_up(&mut self, dt: f32) {
        let h = &mut self.hero;
        for i in 0..2 {
            if let (Some(gun), Some(Item::Gun { loaded, .. })) = (&h.built[i], &mut h.life.guns[i])
                && let Quirk::Recharges(rate) = gun.quirk
                && *loaded < gun.stats.mag
                && (h.arms.since > 1.0 || h.life.hand != Hand::Gun(i as u8))
            {
                h.arms.fills += rate * dt;
                if h.arms.fills >= 1.0 {
                    h.arms.fills -= 1.0;
                    *loaded += 1;
                }
            }
        }
    }

    fn swap(&mut self, input: &Input) {
        let h = &mut self.hero;
        let has = |n: u8| n > 1 || h.life.guns[usize::from(n)].is_some();
        let now = match h.life.hand { Hand::Gun(n) => n, Hand::Blade => 2 };
        let to = if let Some(s) = input.slot { s.min(2) } else if input.swap != 0 {
            let mut to = now;
            loop {
                to = (i16::from(to) + i16::from(input.swap)).rem_euclid(3) as u8;
                if has(to) { break }
            }
            to
        } else { return };
        if to == now || !has(to) || matches!(h.now, Do::Strike { landed: false, .. }) {
            return;
        }
        self.draw(if to == 2 { Hand::Blade } else { Hand::Gun(to) });
    }

    /// Takes that in hand, and whatever the other was doing is over.
    pub(super) fn draw(&mut self, to: Hand) {
        let h = &mut self.hero;
        h.life.hand = to;
        h.arms.other_gun();
        h.arms.cool = SWAP;
        self.cue(Cue::Swap);
    }

    /// How wide a shot goes, in radians.
    pub fn spread(&self) -> f32 {
        let h = &self.hero;
        let Some((gun, _)) = h.gun() else { return 0.0 };
        let (s, class) = (&gun.stats, gun.def.class);
        let steady = 1.0 - 0.012 * h.skill(Skill::Guns);
        let moving = (xz(h.vel).length() / 8.0).min(1.2) + if h.on_ground { 0.0 } else { 0.9 };
        let bloom = 1.0 + (moving + h.arms.bloom) * class.bloom_weight();
        let hip = class.hip_width() * bloom * if h.crouch { 0.75 } else { 1.0 };
        let mut wide = s.spread * (hip + (s.ads_spread * (1.0 + h.arms.bloom * 0.35) - hip) * h.arms.aim) * steady;
        if gun.quirk == Quirk::Settles {
            wide *= 1.0 - 0.8 * (h.arms.held / 1.3).min(1.0);
        }
        if h.crouch && s.bracing != Bracing::None {
            wide *= BRACED;
        }
        if h.seat.is_some() && h.perk(Perk::Shotgun) > 0.0 {
            wide *= 0.5;
        }
        if h.life.warmth < super::body::BAD { wide *= 1.0 + super::body::SHIVERS }
        wide * h.spared(Boost::Spread)
    }

    /// Whether whoever rides along can hold a gun that way: not into somebody beside them, nor the wall behind.
    pub fn may_aim(&self) -> bool {
        let (Some((_, seat)), Some(c)) = (self.hero.seat, self.my_car()) else { return true };
        // Whatever way is said, it is one of a whole turn round where they sit.
        let middle = { let (least, most) = c.kind.field(seat); (least + most) / 2.0 };
        c.kind.may_hold(seat, middle + super::foe::turn(c.yaw + middle, self.hero.yaw))
    }
    /// How far whoever rides along has their gun up: to aim, and for a while after each shot.
    pub fn has_up(&self) -> f32 {
        let a = &self.hero.arms;
        if self.may_aim() { a.aim.max(f32::from(u8::from(a.shots > 0 && a.since < STAYS_UP && a.reload.is_none()))) } else { 0.0 }
    }

    fn gun_step(&mut self, input: &Input, dt: f32) {
        let clear = self.may_aim();
        if !clear && input.fire && matches!(self.hero.life.hand, Hand::Gun(_)) { self.toast("NOT THROUGH THE CAR"); self.cue(Cue::Deny) }
        let h = &mut self.hero;
        let Hand::Gun(_) = h.life.hand else {
            (h.arms.aim, h.arms.aims) = (0.0, false);
            return;
        };
        let Some((gun, _)) = h.gun() else { return };
        let gun = gun.clone();
        let handling = gun.stats.handling.max(0.4);
        let ready = matches!(h.now, Do::Stand) && h.arms.drawn > SWAP;
        let ready = ready && clear;
        let wants_aim = input.aim && ready && h.arms.reload.is_none();
        h.arms.aims = wants_aim;
        let by = dt / (TO_THE_EYE / handling * (1.0 + gun.stats.weight * 0.05)).min(TO_THE_EYE_MOST);
        h.arms.aim = (h.arms.aim + if wants_aim { by } else { -by * 1.2 }).clamp(0.0, 1.0);
        h.arms.held = if input.fire_held && h.loaded() > 0 { h.arms.held + dt } else { 0.0 };

        self.reload_step(input, &gun, dt);
        let h = &mut self.hero;
        if !ready {
            return;
        }
        // What is left of a burst goes with the magazine, and nothing goes on by itself once it is stuck.
        if h.loaded() == 0 || h.arms.reload.is_some() || h.arms.jammed { h.arms.burst = 0 }
        if h.arms.burst > 0 {
            h.arms.burst_in -= dt;
            if h.arms.burst_in <= 0.0 && h.loaded() > 0 {
                h.arms.burst -= 1;
                h.arms.burst_in = gun.stats.interval;
                self.fire(&gun);
                if self.hero.arms.burst == 0 {
                    self.hero.arms.cool = 0.24;
                }
            }
            return;
        }
        let automatic = gun.def.action == Action::Auto;
        // A press is kept until it can be answered, by an automatic one too: a tap is a shot. Between two
        // rounds that are pushed in one by one, holding the trigger is asking as well.
        let asked = h.asked[Asked::Fire as usize] < REMEMBER;
        let pull = asked || input.fire_held && (automatic || h.arms.reload.is_some());
        if !pull || h.arms.cool > 0.0 {
            return;
        }
        if h.arms.jammed {
            if input.fire {
                self.cue(Cue::Dry);
            }
            return;
        }
        if h.loaded() == 0 {
            if input.fire && h.arms.reload.is_none() {
                self.cue(Cue::Dry);
                self.begin_reload(&gun);
            }
            return;
        }
        if h.arms.reload.is_some() {
            // A gun loaded round by round fires with what is in it.
            if gun.def.reload_style != ReloadStyle::Single { return }
            h.arms.reload = None;
        }
        h.asked[Asked::Fire as usize] = 9.0;
        h.asked[Asked::Light as usize] = 9.0;
        if let Action::Burst(n) = gun.def.action {
            h.arms.burst = n - 1;
            h.arms.burst_in = gun.stats.interval;
        }
        h.arms.cool = gun.stats.interval;
        self.fire(&gun);
    }

    fn reload_step(&mut self, input: &Input, gun: &crate::data::guns::Gun, dt: f32) {
        let quick = self.reload_haste();
        let h = &mut self.hero;
        if input.reload && h.arms.reload.is_none() && h.arms.drawn > SWAP {
            if h.arms.jammed {
                // Clearing it is quicker than loading it.
                h.arms.jammed = false;
                h.arms.cool = 0.5;
                self.cue(Cue::Rack);
                return;
            }
            self.begin_reload(gun);
        }
        let h = &mut self.hero;
        let Some(t) = h.arms.reload else { return };
        if matches!(h.now, Do::Strike { .. } | Do::Dodge { .. }) {
            h.arms.reload = None;
            return;
        }
        // What is done at which share of it, for whoever sees it and for whoever hears it.
        let long = gun.stats.reload.max(dt);
        let (was, t) = (t, t + dt * quick);
        let passes = |at: f32| was < long * at && t >= long * at;
        let single = gun.def.reload_style == ReloadStyle::Single;
        h.arms.reload = (t < long).then_some(t);
        if !single && passes(MAG_OUT) { self.cue(Cue::MagOut) }
        if passes(if single { ROUND_IN } else { MAG_IN }) { self.loads(gun, single) }
        if !single && self.hero.arms.empty && passes(RACKED) { self.cue(Cue::Rack) }
        let h = &mut self.hero;
        if t < long || !single { return }
        if h.loaded() < gun.stats.mag && h.life.bag.has(gun.ammo) > 0 && !input.fire_held {
            h.arms.reload = Some(0.0);
        } else if h.arms.empty && !oz_core::handling::has_lever(&gun.def) {
            self.cue(Cue::Rack);
        }
    }

    /// The new magazine is in, or one more round.
    fn loads(&mut self, gun: &crate::data::guns::Gun, single: bool) {
        let h = &mut self.hero;
        let mag = gun.stats.mag;
        let have = h.life.bag.has(gun.ammo);
        let want = mag - h.loaded().min(mag);
        let take = if single { 1.min(want) } else { want }.min(have);
        h.life.bag.pay(&[crate::data::stuff::heap(gun.ammo, take)]);
        if let Some(l) = h.loaded_mut() { *l += take }
        h.arms.fresh = take > 0;
        // Whoever has taken it apart to load it has cleared it as well.
        h.arms.jammed = false;
        self.cue(if single { Cue::Shell } else { Cue::MagIn });
    }

    pub fn reload_haste(&self) -> f32 {
        let h = &self.hero;
        (1.0 + 0.33 * h.perk(Perk::SteadyHands) + 0.015 * h.skill(Skill::Guns) + super::ember::WARM_RELOAD * h.heat / 100.0 + if h.seat.is_some() { h.boost(Boost::SeatReload) } else { 0.0 }) * h.spirits()
    }

    fn begin_reload(&mut self, gun: &crate::data::guns::Gun) {
        let h = &mut self.hero;
        if h.loaded() >= gun.stats.mag {
            return;
        }
        if h.life.bag.has(gun.ammo) == 0 {
            if !matches!(gun.quirk, Quirk::Recharges(_)) {
                self.news.push(News::Toast(format!("NO {} LEFT", gun.ammo.name())));
                self.cue(Cue::Deny);
            }
            return;
        }
        (h.arms.reload, h.arms.burst, h.arms.empty) = (Some(0.0), 0, h.loaded() == 0);
    }

    /// How much harm this one does now, all told.
    fn might(&self) -> f32 {
        let h = &self.hero;
        let mut m = h.spirits() * (1.0 + 0.33 * h.perk(Perk::GlassJaw));
        let beside = self.mates.iter().filter(|o| !o.down && o.at.distance(h.at) < 7.0);
        let backs = h.perk(Perk::BackToBack) + beside.filter(|o| o.back_to_back).count() as f32;
        if self.mates.iter().any(|o| o.at.distance(h.at) < 7.0) { m *= 1.0 + 0.16 * backs.min(2.0) }
        if h.hot > 0.0 { m *= super::ember::HOT_HARM }
        if h.life.health < h.most() * SPITEFUL { m *= 1.0 + h.boost(Boost::Spite) }
        if self.phase().curfew() { m *= 1.0 + h.boost(Boost::Black) }
        if self.mates.iter().any(|o| o.down) { m *= 1.0 + 0.5 * h.perk(Perk::LastOneUp) }
        m
    }

    fn fire(&mut self, gun: &crate::data::guns::Gun) {
        let house = self.on_the_house();
        let spread = self.spread();
        let might = self.might();
        let mut rng = self.rng.fork();
        let h = &mut self.hero;
        let wear = match h.life.hand { Hand::Gun(n) => h.life.guns[usize::from(n)].map_or(0.0, |g| g.wear()), Hand::Blade => 0.0 };
        let s = gun.stats;
        let last = h.loaded() == 1;
        let free = match gun.quirk { Quirk::Finds(c) => rng.chance(c), _ => false } || rng.chance(h.perk(Perk::Frugal) / 6.0);
        if !free && !house && let Some(l) = h.loaded_mut() { *l -= 1 }
        let mut harm = s.damage * might * (1.0 + 0.02 * h.skill(Skill::Guns)) * (1.0 - WORN * wear);
        if last && let Quirk::LastWord(x) = gun.quirk { harm *= x }
        if h.arms.fresh { harm *= 1.0 + h.perk(Perk::HotBarrel); h.arms.fresh = false }
        if h.seat.is_some() { harm *= 1.0 + 0.3 * h.perk(Perk::Shotgun) + h.boost(Boost::Seat) }
        h.arms.since = 0.0;
        h.arms.shots += 1;
        let kick = h.spared(Boost::Kick) * shot_kick(gun.def.class, s.recoil, if h.crouch && s.bracing != Bracing::None { BRACED } else if h.crouch { 0.75 } else { 1.0 }, h.arms.aim > 0.6);
        let settles = if gun.quirk == Quirk::Settles { 1.0 - 0.6 * (h.arms.held / 1.3).min(1.0) } else { 1.0 };
        h.arms.climb.shot(kick * settles, gun.seed.seed as f32 % 7.0);
        h.arms.bloom = (h.arms.bloom + 0.16 * kick.max(0.5)).min(1.6);
        h.shake = h.shake.max(0.05 + kick * 0.035);
        if let Hand::Gun(n) = h.life.hand && let Some(w) = h.life.guns[usize::from(n)].as_mut().and_then(Item::wear_mut) {
            *w = (*w + SHOT_WEARS * s.interval.max(0.1) * 4.0).min(1.0);
            // Nobody has cleaned it.
            if *w > 0.6 && rng.chance((*w - 0.6) * 0.06) { h.arms.jammed = true }
        }
        if h.arms.jammed { self.cue(Cue::Jam); self.news.push(News::Toast("JAMMED: RELOAD TO CLEAR IT".into())) }
        let h = &self.hero;
        let (eye, yaw, pitch) = (h.eye(), h.yaw, h.pitch);
        let from = self.places.before(eye, look(yaw, pitch), 0.7) + Quat::from_rotation_y(yaw) * Vec3::new(0.14 * (1.0 - h.arms.aim), -0.12, 0.0);
        self.make_noise(gun.loud());
        let slow_burn = 1.0 + 0.5 * self.hero.perk(Perk::Slowburn);

        if let FireMode::Projectile { speed, gravity } = gun.def.mode {
            let id = self.new_shot_id();
            let dir = look(yaw + rng.range(-1.0, 1.0) * spread, pitch + rng.range(-1.0, 1.0) * spread);
            let shot = Shot { id, whose: Whose::Hero(self.me), at: self.before_a_wall(from), vel: dir * speed, gravity, kind: ShotKind::Rocket, harm, reach: s.splash.max(3.0), element: gun.element, left: 6.0, level: gun.seed.level };
            self.launch(shot);
            self.news.push(News::Fired { who: self.me, from, to: from + dir * 3.0, gun: gun.seed, silent: false });
            self.ask(Ask::Fired { from, to: from + dir * 3.0, gun: gun.seed });
            return;
        }
        let spin = rng.range(0.0, std::f32::consts::TAU);
        let turn = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch);
        let mut ends = Vec::new();
        let mut done: Vec<(usize, f32, bool, Vec3)> = Vec::new();
        for i in 0..s.pellets {
            let (x, y) = if s.pellets > 1 { pellet_offset(i, s.pellets, spin, (rng.range(-1.0, 1.0), rng.range(-1.0, 1.0))) } else { let a = rng.range(0.0, std::f32::consts::TAU); let r = rng.unit().sqrt(); (a.cos() * r, a.sin() * r) };
            let mut dir = turn * Vec3::new(x * spread, y * spread, -1.0).normalize();
            if let Quirk::Bends(by) = gun.quirk { dir = self.bend(eye, dir, by) }
            let (wall, planks) = self.line_through(eye, dir, FAR);
            let far = wall.map_or(FAR, |w| w.far);
            let mark = self.mark(eye, dir, far);
            // Splinters on the way, and a little less of it behind each.
            let gone = mark.map_or(far, |m| m.far);
            let harm = harm * PLANK_LEAVES.powi(planks.iter().filter(|p| p.far < gone).count() as i32);
            for p in planks.iter().filter(|p| p.far < gone) { self.news.push(News::Struck { at: eye + dir * p.far, normal: p.normal, paint: self.made_of(p, eye + dir * p.far) }) }
            let end = eye + dir * mark.map_or(far, |m| m.far);
            ends.push(end);
            if let Some(m) = mark {
                let mut harm = harm * falloff(gun.def.class, s.range, m.far);
                if m.head { harm *= HEAD + match gun.quirk { Quirk::HeadHunter(x) => x, _ => 0.0 } }
                match done.iter_mut().find(|d| d.0 == m.foe) { Some(d) => { d.1 += harm; d.2 |= m.head } None => done.push((m.foe, harm, m.head, end)) }
                // Some rounds go on into whoever stands behind.
                if s.pierce && let Some(n) = self.mark_beyond(eye, dir, far, m) {
                    let harm = harm * THROUGH;
                    match done.iter_mut().find(|d| d.0 == n.foe) { Some(d) => d.1 += harm, None => done.push((n.foe, harm, false, eye + dir * n.far)) }
                }
            } else if let Some(w) = wall {
                self.hit_wall(&w, end, harm * 0.4);
            }
            if s.splash > 0.0 && (mark.is_some() || wall.is_some()) { self.burst(end, s.splash, harm * GOES_OFF, gun.element, 0.6) }
            if let Quirk::Bursts(reach) = gun.quirk && (i == 0 || s.pellets == 1) && (mark.is_some() || wall.is_some()) {
                self.burst(end, reach, harm * if s.pellets > 1 { 2.0 } else { 0.5 }, gun.element, 1.0);
                // It does not ask who pulled the trigger. Friends it leaves alone.
                let off = end.distance(self.hero.at + Vec3::Y);
                if off < reach && self.sees(end - dir * 0.1, self.hero.eye()) { self.hurt(OWN_BURST * (1.0 - off / reach), end) }
            }
        }
        let lines: Vec<(Vec3, Vec3)> = ends.iter().map(|e| (eye, *e)).collect();
        self.shoots_targets(&lines);
        self.shot_kicks(&lines);
        self.shoots_touches(&lines);
        let to = ends[0];
        for (i, end) in ends.iter().enumerate() {
            self.news.push(News::Fired { who: self.me, from, to: *end, gun: gun.seed, silent: i > 0 });
        }
        self.ask(Ask::Fired { from, to, gun: gun.seed });
        let push = xz(look(yaw, 0.0)) * (kick * 0.5).min(3.0);
        for (i, harm, head, end) in done {
            let foe = &self.foes[i];
            let id = foe.id;
            let taken = rng.chance(gun.takes * slow_burn);
            self.land(Hit { foe: id, harm, shake: harm / 26.0 * if head { HEAD_KNOCKS } else { 1.0 }, element: gun.element, takes: taken, push, head, at: end, blade: false });
            if head { self.warms(super::ember::Warms::Head) }
            self.learn(Skill::Guns, 0.5 + harm.min(200.0) * 0.012);
            if let Quirk::Mends(share) = gun.quirk {
                let by = (harm * share).min(6.0);
                self.mend(by);
                self.ask(Ask::MendNear { at: self.hero.at, by: by * 0.5 });
            }
        }
        if self.hero.loaded() == 0 {
            self.begin_reload(gun);
        }
    }

    /// Turns a line a little toward whoever it nearly meets.
    fn bend(&self, eye: Vec3, dir: Vec3, by: f32) -> Vec3 {
        let mut best = (by, dir);
        for f in self.foes.iter().filter(|f| f.alive() && f.wild()) {
            let to = (f.middle() - eye).normalize_or_zero();
            let off = dir.angle_between(to);
            if off < best.0 && self.sees(eye, f.middle()) { best = (off, to) }
        }
        best.1
    }

    fn hit_wall(&mut self, w: &Struck, at: Vec3, harm: f32) {
        let paint = self.made_of(w, at);
        self.news.push(News::Struck { at, normal: w.normal, paint });
        if let What::Gate(c, n) = w.what && self.places.shut(c, n).boards == 0 {
            self.ask(Ask::Batter { chunk: c, gate: n, harm });
        }
        if let What::Car(id) = w.what { self.shot_dents(id, at) }
    }

    /// Where a line meets one of them, as it was last seen; or as the rules have it, if nobody looked.
    fn met(&self, f: &Foe, from: Vec3, dir: Vec3) -> Option<(f32, bool)> {
        match self.shown.get(&f.id) {
            Some(limbs) if limbs.first().is_some_and(|l| l.mid.distance(f.middle()) < SEEN_NEAR + f.kind.facts().tall) => super::shown::met(limbs, f.kind.facts().tall, from, dir),
            _ => f.met_by(from, dir),
        }
    }

    /// The first of them a line meets.
    pub fn mark(&self, from: Vec3, dir: Vec3, far: f32) -> Option<Mark> {
        let mut best: Option<Mark> = None;
        for (i, f) in self.foes.iter().enumerate() {
            if !f.alive() || !f.wild() { continue }
            if let Some((t, head)) = self.met(f, from, dir)
                && t < far
                && best.is_none_or(|b| t < b.far)
            {
                best = Some(Mark { far: t, foe: i, head });
            }
        }
        best
    }

    /// The next of them on that line, behind one that is met.
    fn mark_beyond(&self, from: Vec3, dir: Vec3, far: f32, first: Mark) -> Option<Mark> {
        let past = first.far + self.foes[first.foe].kind.facts().wide;
        let next = self.foes.iter().enumerate().filter(|(i, f)| *i != first.foe && f.alive() && f.wild()).filter_map(|(i, f)| self.met(f, from, dir).map(|(t, head)| Mark { far: t, foe: i, head })).filter(|m| m.far > first.far && m.far < far).min_by(|a, b| a.far.total_cmp(&b.far))?;
        (next.far < past + PIERCES).then_some(next)
    }

    /// Something goes off, and everybody wild near it feels it.
    pub fn burst(&mut self, at: Vec3, reach: f32, harm: f32, element: Element, shake: f32) {
        let harm = harm * (1.0 + self.hero.boost(Boost::Blast));
        self.news.push(News::Blast { at, reach, element });
        self.ask(Ask::Blasted { at, reach, element });
        let near: Vec<(u32, f32, Vec2, Vec3)> = self.foes.iter().filter(|f| f.alive() && f.wild()).filter_map(|f| {
            // Of one as tall as a house what is nearest counts, and that may be its feet.
            let mid = if f.kind.strides() { f.at.with_y(at.y.clamp(f.at.y + 0.5, f.at.y + f.kind.facts().tall - 0.5)) } else { f.middle() };
            let off = (mid - at).length() - f.kind.facts().wide;
            (off < reach && self.sees(at + Vec3::Y * 0.3, mid)).then(|| (f.id, 1.0 - 0.6 * (off / reach).clamp(0.0, 1.0), xz(f.at - at).normalize_or_zero(), mid))
        }).collect();
        for (foe, share, way, mid) in near {
            self.land(Hit { foe, harm: harm * share, shake: harm * share / 20.0 * shake, element, takes: true, push: way * 4.0 * share, head: false, at: mid, blade: false });
        }
    }

    /// A hit on somebody, on its way to whoever keeps count. Seen and heard here at once.
    /// Says whether it looks like the last one.
    fn land(&mut self, mut hit: Hit) -> bool {
        let Some(f) = self.foes.iter().find(|f| f.id == hit.foe) else { return false };
        if f.staggered() { hit.harm *= 1.0 + 0.5 * self.hero.perk(Perk::Executioner) }
        // Horns are thin, and there is a lot behind them.
        if hit.head { hit.harm *= f.kind.head_hurts() * (1.0 + self.hero.boost(Boost::Head)) }
        if f.kind.facts().great { hit.harm *= 1.0 + self.hero.boost(Boost::Great) }
        if !hit.blade {
            let far = hit.at.distance(self.hero.at);
            if far < CLOSE { hit.harm *= 1.0 + self.hero.boost(Boost::Close) } else if far > FAR_OFF { hit.harm *= 1.0 + self.hero.boost(Boost::Far) }
        }
        // Plate, from the front.
        let facts = f.kind.facts();
        if facts.plate > 0.0 && f.plate > 0.0 && !hit.head {
            let front = f.facing().dot(xz(self.hero.at - f.at).normalize_or_zero()) > 0.25;
            if front { hit.harm *= 1.0 - facts.plate * if hit.element == Element::Acid { 0.4 } else { 1.0 } }
        }
        let last = f.health <= hit.harm;
        self.news.push(News::Harm { at: hit.at, amount: hit.harm, head: hit.head, element: if hit.takes { hit.element } else { Element::None }, foe: hit.foe });
        self.ask(Ask::Blow(hit));
        last
    }

    fn strike_step(&mut self, input: &Input, dt: f32) {
        if self.hero.seat.is_some() { return }
        let with_blade = self.hero.life.hand == Hand::Blade;
        // The guard.
        let h = &mut self.hero;
        let can = with_blade && input.aim && matches!(h.now, Do::Stand) && h.breath > 0.0;
        h.block = if can { Some(h.block.map_or(0.0, |t| t + dt)) } else { None };
        if h.idle > FORGETS && matches!(h.now, Do::Stand) { h.next = 0 }

        if let Do::Strike { n, heavy, landed } = h.now {
            let (blow, wind, rest) = self.timing(n, heavy);
            let h = &mut self.hero;
            if !landed && h.t >= wind {
                h.now = Do::Strike { n, heavy, landed: true };
                self.blow_lands(blow, heavy);
            }
            let h = &mut self.hero;
            if h.t >= wind + rest {
                h.begin(Do::Stand);
                h.idle = 0.0;
            } else if h.t >= wind + rest * CHAIN {
                self.may_strike(with_blade);
            }
            return;
        }
        if matches!(h.now, Do::Stand) || matches!(h.now, Do::Dodge { .. }) && h.t > SAFE_TO_STRIKE {
            self.may_strike(with_blade);
        }
    }

    /// The blow, and how long it takes to come and to be over.
    pub fn timing(&self, n: u8, heavy: bool) -> (&'static Blow, f32, f32) {
        let h = &self.hero;
        let (blow, wind, rest) = h.blade.blow(usize::from(n), heavy, h.spirits() * if h.answer > 0.0 { 1.15 } else { 1.0 });
        (blow, wind * h.quick, rest)
    }

    fn may_strike(&mut self, with_blade: bool) {
        let h = &mut self.hero;
        // Holding on after a blow has landed makes the next one heavy.
        let held = with_blade && h.light_for > HOLD_HEAVY && matches!(h.now, Do::Strike { landed: true, .. } | Do::Stand);
        let heavy = if with_blade { h.asks(Asked::Heavy) || (held && h.swing_heavy_after) } else { false };
        let light = if with_blade { h.asks(Asked::Light) } else { h.asks(Asked::Heavy) };
        if !heavy && !light { return }
        let breath = h.blade.facts().breath * if heavy { 1.7 } else { 1.0 };
        if !h.spend(breath * h.spared(Boost::Effort)) { return }
        let n = h.next;
        h.quick = if matches!(h.now, Do::Dodge { .. }) { OUT_OF_DODGE } else { 1.0 };
        h.begin(Do::Strike { n, heavy, landed: false });
        h.next = if heavy { 0 } else { (n + 1) % h.blade.facts().string.len() as u8 };
        h.block = None;
        h.arms.reload = None;
        h.swing_heavy_after = !heavy;
        let big = heavy || h.blade.facts().harm > 35.0;
        self.cue(if big { Cue::WhooshBig } else { Cue::Whoosh });
        self.steps_in(n, heavy);
    }

    /// The feet carry a blow to whoever it is meant for. Out of a run, all of the run goes into it.
    fn steps_in(&mut self, n: u8, heavy: bool) {
        let (blow, wind, _) = self.timing(n, heavy);
        let h = &mut self.hero;
        if !h.on_ground { return }
        let (at, ahead, reach) = (h.at, super::body::flat(h.yaw), h.blade.facts().reach);
        let near = self.foes.iter().filter(|f| f.alive() && f.wild()).map(|f| (xz(f.at - at), f.kind.facts().wide)).filter(|(to, wide)| to.length() - wide < reach + CARRIED_FROM && ahead.dot(to.normalize_or_zero()) > 0.8).min_by(|a, b| a.0.length().total_cmp(&b.0.length()));
        let (way, pace) = match near {
            Some((to, wide)) => (to.normalize_or_zero(), (to.length() - wide - reach * 0.6).clamp(0.0, blow.step + CARRIED_ON) / wind.max(0.1) * 1.5),
            None => (ahead, (blow.step * 0.6 / wind.max(0.1) * 1.5).max(xz(h.vel).dot(ahead))),
        };
        (h.vel.x, h.vel.z) = (way.x * pace, way.y * pace);
    }

    fn blow_lands(&mut self, blow: &'static Blow, heavy: bool) {
        self.blow_kicks(heavy);
        self.blow_touches();
        let mut rng = self.rng.fork();
        let might = self.might();
        let h = &self.hero;
        let f = h.blade.facts();
        let wear = h.life.blade.wear();
        let answered = h.answer > 0.0;
        let harm = h.blade.harm * blow.harm * might * (1.0 + h.boost(Boost::Blade)) * (1.0 + 0.03 * h.skill(Skill::Blades)) * (1.0 - WORN * wear) * if answered { ANSWERED } else { 1.0 };
        let shake = h.blade.shake * blow.harm * if heavy { 1.0 + h.perk(Perk::Counterweight) } else { 1.0 };
        let (at, eye, ahead, dir) = (h.at, h.eye(), super::body::flat(h.yaw), h.dir());
        let (element, takes) = (h.blade.element, h.blade.takes * (1.0 + 0.5 * h.perk(Perk::Slowburn) + h.boost(Boost::BladeTakes)));
        let round = blow.special == Special::Round;
        let reach = f.reach + if matches!(blow.special, Special::Pierce | Special::Ground) { 0.7 } else { 0.0 };
        let mut struck: Vec<(u32, bool, Vec3, f32)> = Vec::new();
        for foe in self.foes.iter().filter(|e| e.alive() && e.wild()) {
            let d = xz(foe.at - at);
            let off = d.length() - foe.kind.facts().wide;
            let up = foe.at.y - at.y;
            if off > reach || !(-2.4..if foe.kind.aloft() > 0.0 { UP_IN_THE_AIR } else { 2.2 }).contains(&up) { continue }
            let angle = ahead.dot(d.normalize_or_zero()).clamp(-1.0, 1.0).acos().to_degrees();
            if !round && off > 0.25 && angle > f.arc { continue }
            if !self.sees(eye, foe.at + Vec3::Y * (foe.kind.facts().tall * 0.6).min(1.5)) { continue }
            let (head_at, wide) = foe.head();
            let to = head_at - eye;
            let head = wide > 0.0 && (to - dir * to.dot(dir)).length() < wide + 0.12 && to.length() < reach + 0.8;
            struck.push((foe.id, head, foe.at + Vec3::Y * (foe.kind.facts().tall * 0.62).min(1.5), off));
        }
        struck.sort_by(|a, b| a.3.total_cmp(&b.3));
        let many = if blow.special == Special::None && !heavy { 3 } else { 9 };
        let behind = f.name == "KITCHEN KNIFE";
        let mut killed = false;
        for (id, head, mid, _) in struck.iter().take(many).copied().collect::<Vec<_>>() {
            let Some(foe) = self.foes.iter().find(|e| e.id == id) else { continue };
            let way = xz(foe.at - at).normalize_or_zero();
            let back = foe.facing().dot(way) > 0.4;
            let mut harm = harm * if head { 1.35 } else { 1.0 };
            // Nobody saw it coming.
            if back || !foe.awake() { harm *= if behind { 3.0 } else { 1.7 } }
            let push = way * match blow.special { Special::Shove => 9.0, _ if heavy => 6.0, _ => 3.0 };
            killed |= self.land(Hit { foe: id, harm, shake: shake * if blow.special == Special::Ground { 1.3 } else { 1.0 }, element, takes: rng.chance(takes), push, head, at: mid, blade: true });
            self.warms(super::ember::Warms::Blow);
            self.learn(Skill::Blades, 1.0 + harm.min(200.0) * 0.02);
        }
        let hit_any = !struck.is_empty();
        if blow.special == Special::Ground {
            let (at, reach) = (at + xz3(ahead) * 1.4, 2.2);
            self.news.push(News::Blast { at, reach, element: Element::None });
            self.ask(Ask::Shows(vec![super::others::Shows::Slam { at, reach }]));
        }
        if hit_any {
            self.hero.answer = 0.0;
            let holds = if heavy { HOLDS.2 } else if killed { HOLDS.1 } else { HOLDS.0 };
            let (_, wind, _) = self.timing(self.hero.next, heavy);
            self.hero.hitstop = self.hero.hitstop.max(holds * (wind / HOLDS_WIND).sqrt().clamp(0.7, 1.8));
            self.hero.shake = self.hero.shake.max(if heavy { 0.4 } else { 0.2 });
            self.cue(if f.harm > 35.0 || heavy { Cue::Crunch } else { Cue::Thud });
            if let Some(w) = self.hero.life.blade.wear_mut() { *w = (*w + BLOW_WEARS).min(1.0) }
            self.make_noise(9.0);
            return;
        }
        // A dummy to practise on.
        let dummy = self.dummies().find(|p| { let d = xz(*p - at); d.length() < reach + 0.3 && ahead.dot(d.normalize_or_zero()) > 0.5 });
        if let Some(p) = dummy {
            self.news.push(News::Harm { at: p, amount: harm, head: false, element: Element::None, foe: 0 });
            self.cue(Cue::Thud);
            self.hero.hitstop = 0.04;
            if self.hero.skill(Skill::Blades) < TRAINING_ENDS { self.learn(Skill::Blades, 1.6) }
            self.news.push(News::Dummy(p));
            return;
        }
        // Whatever is in the way: a door, a wall.
        if let Some(w) = self.line(eye, dir, reach) {
            let end = eye + dir * w.far;
            self.make_noise(12.0);
            match w.what {
                What::Gate(c, n) => { self.ask(Ask::Batter { chunk: c, gate: n, harm: harm * if f.name == "CROWBAR" || f.name == "FIRE AXE" { 2.5 } else { 1.0 } }); self.cue(Cue::WoodHit) }
                What::Placed(c, id) => { self.ask(Ask::Damage { chunk: c, id, harm: 0.0 }); self.cue(Cue::WoodHit) }
                _ => self.cue(Cue::Clang),
            }
            self.news.push(News::Struck { at: end, normal: w.normal, paint: oz_core::model::Paint::Concrete });
        }
    }

    /// Where the practice dummies near here are.
    pub fn dummies(&self) -> impl Iterator<Item = Vec3> {
        let at = self.hero.at;
        let c = super::world::chunk_of(at);
        let own = self.places.made.get(&c).into_iter().flat_map(|k| k.stations.iter()).filter(|s| s.0 == super::chunk::Station::Dummy).map(|s| s.1);
        let put = self.places.changed.get(&c).into_iter().flat_map(|k| k.placed.iter()).filter(|p| p.what == crate::data::recipes::Works::Dummy).map(|p| p.at + Vec3::Y);
        own.chain(put).filter(move |p| p.distance(at) < 6.0)
    }

    /// One of them struck: is this one there, and what do they do about it?
    pub fn judge(&mut self, foe: u32, attack: u8, at: Vec3, way: Vec2) {
        let Some(f) = self.foes.iter().find(|f| f.id == foe) else { return };
        let (kind, level) = (f.kind, f.level);
        let Some(a) = kind.facts().attacks.get(usize::from(attack)).copied() else { return };
        let element = if a.element == Element::None { f.twist.map_or(Element::None, |t| t.element()) } else { a.element };
        let harm = a.harm * Foe::strength(level);
        let h = &self.hero;
        if h.down.is_some() { return }
        let d = xz(h.at - at);
        let off = d.length() - super::body::WIDE - kind.facts().wide;
        let level_with = (h.at.y - at.y).abs() < 2.4;
        // No blow goes through a wall or a shut door, nor through glass: that breaks first. A car is no
        // shelter from the great ones.
        let from = [kind.facts().tall * 0.6, kind.head().0].map(|up| at + Vec3::Y * up.max(0.3));
        let clear = h.seat.is_some() || from.iter().any(|p| self.between(*p, h.eye()).is_none());
        use crate::data::foes::How;
        let (hit, blockable) = match a.how {
            How::Swipe | How::Lunge(_) => {
                let reach = if let How::Swipe = a.how { a.from } else { 1.5 + kind.facts().wide * 0.4 };
                (clear && level_with && off < reach && (off < 0.2 || way.dot(d.normalize_or_zero()) > 0.45), true)
            }
            How::Slam(r) => (clear && h.on_ground && level_with && off < r, false),
            How::Blast(r) => (off < r && self.sees(at + Vec3::Y, h.eye()), false),
            How::Snatch(_) => (clear && (h.at.y - at.y).abs() < 3.4 && off < 1.5, true),
            How::Flash(reach) => {
                // Only those who look see nothing.
                let eye = at + Vec3::Y * kind.head().0;
                let to = eye - h.eye();
                let blinds = to.length() < reach && h.dir().dot(to.normalize_or_zero()) > 0.45 && self.sees(h.eye(), eye);
                if blinds { self.hero.blind = BLIND_SECONDS }
                self.news.push(News::Flash { at: eye, blinds });
                self.news.push(News::CueAt(Cue::Flash, eye));
                return;
            }
            How::LastBreath(r) => (off < r && self.sees(at + Vec3::Y, h.eye()), false),
            How::Pull(line) => (off < line && (h.at.y - at.y).abs() < 3.0 && way.dot(d.normalize_or_zero()) > 0.93 && clear, true),
            How::Shot(_) | How::Beam | How::Scream | How::Mend(_) | How::Brood(_) | How::Lob(_) | How::Volley(..) | How::Blink(_) | How::Rally(_) => (false, false),
        };
        if !hit {
            // It was the pane that got it.
            if !clear && level_with && off < a.from.max(1.5) && let Some(What::Gate(c, n)) = from.iter().filter_map(|p| self.between(*p, h.eye())).map(|w| w.what).next() && self.places.shut(c, n).boards == 0 {
                self.ask(Ask::Batter { chunk: c, gate: n, harm: harm.max(10.0) });
            }
            return;
        }
        if !kind.facts().great && self.car_takes(a.harm) { return }
        self.hero.since_hurt = self.hero.since_hurt.max(0.01);
        self.taken(Some(foe), harm, element, blockable, at);
        if let (How::Pull(_), true) = (a.how, self.hero.since_hurt == 0.0) {
            // Off your feet, and over there.
            let to = xz(at - self.hero.at);
            let pull = to.normalize_or_zero() * (to.length() * PULLS).min(PULL_MOST);
            (self.hero.vel.x, self.hero.vel.z, self.hero.vel.y) = (pull.x, pull.y, 3.2);
            self.hero.on_ground = false;
            self.hero.shake = self.hero.shake.max(0.5);
        }
        // A dodge or a shield is enough to keep one's pockets shut.
        if let (How::Snatch(_), true) = (a.how, self.hero.since_hurt == 0.0) {
            let has = self.hero.life.bag.has(Stuff::Token);
            let many = (has / 6).clamp(STOLEN_LEAST, STOLEN_MOST).min(has);
            if many > 0 {
                self.hero.life.bag.pay(&[crate::data::stuff::heap(Stuff::Token, many)]);
                self.news.push(News::Robbed(many));
                self.cue(Cue::Coin);
                self.ask(Ask::Stolen { foe, many });
            }
        }
    }

    /// Something is about to hurt: dodged, blocked, parried or taken.
    pub fn taken(&mut self, foe: Option<u32>, harm: f32, element: Element, blockable: bool, from: Vec3) {
        let h = &mut self.hero;
        if let Do::Dodge { .. } = h.now && h.t < super::body::SAFE {
            if h.answer <= 0.0 {
                h.answer = ANSWER;
                h.hitstop = 0.06;
                self.news.push(News::Clean);
                self.cue(Cue::Ring);
                self.learn(Skill::Body, 4.0);
                self.warms(super::ember::Warms::Clean);
            }
            return;
        }
        let facing = super::body::flat(h.yaw).dot(xz(from - h.at).normalize_or_zero()) > 0.1;
        if let Some(t) = h.block && facing && blockable {
            if t < PERFECT {
                h.answer = ANSWER;
                h.hitstop = 0.1;
                h.shake = h.shake.max(0.3);
                h.breath = (h.breath + 25.0).min(h.breath_most());
                self.news.push(News::Parry { at: h.eye() + h.dir() * 0.8 });
                self.cue(Cue::Parry);
                self.learn(Skill::Blades, 9.0);
                self.warms(super::ember::Warms::Parry);
                if let Some(foe) = foe { self.ask(Ask::Parried { foe }) }
                return;
            }
            let guard = h.blade.facts().guard + 0.01 * f32::from(h.life.skills[Skill::Blades as usize].0);
            h.breath -= harm * 0.9;
            h.breath_waits = 0.9;
            self.cue(Cue::Block);
            self.learn(Skill::Blades, 1.5);
            let broken = self.hero.breath <= 0.0;
            if broken { self.hero.begin(Do::Stagger { long: 0.7 }); self.hero.block = None }
            self.hurt(harm * (1.0 - guard).max(0.1) * if broken { 1.4 } else { 1.0 }, from);
            return;
        }
        if element != Element::None { h.ills[element as usize] = if element == Element::Frost { 2.5 } else { 3.0 } }
        if element == Element::Shock { h.breath = (h.breath - 30.0).max(0.0) }
        if element == Element::Acid { h.guard *= ACID_LEAVES }
        let heavy = harm > h.most() * 0.28;
        self.hurt(harm, from);
        if heavy && self.hero.down.is_none() { self.hero.begin(Do::Stagger { long: 0.42 }) }
    }

    pub fn mend(&mut self, by: f32) {
        let h = &mut self.hero;
        if h.down.is_none() { h.life.health = (h.life.health + by).min(h.most()) }
    }

    fn next_item(&mut self, by: i8) {
        let all: Vec<Stuff> = Stuff::ALL.into_iter().filter(|s| s.handy() && self.hero.life.bag.has(*s) > 0).collect();
        if all.is_empty() { self.toast("YOU HAVE NOTHING TO EAT, MEND WITH OR THROW"); self.cue(Cue::Deny); return }
        // What was ready is used up: the next one is the first, not the second.
        let at = all.iter().position(|s| *s == self.hero.life.item).map_or(if by > 0 { -1 } else { 0 }, |n| n as i32);
        self.hero.life.item = all[(at + i32::from(by)).rem_euclid(all.len() as i32) as usize];
        self.cue(Cue::Click);
    }

    /// Eats, patches up or throws whatever is ready.
    pub fn use_item(&mut self) {
        let what = self.hero.life.item;
        if self.hero.thrown_wait > 0.0 { return }
        if self.hero.life.bag.has(what) == 0 {
            self.toast(format!("NO {} LEFT", what.name()));
            self.next_item(1);
            self.cue(Cue::Deny);
            return;
        }
        if what.facts().sort == Sort::Thrown {
            if self.hero.seat.is_some_and(|s| s.1 == 0) { self.toast("NOT WHILE YOU DRIVE"); self.cue(Cue::Deny); self.hero.thrown_wait = 0.7; return }
            self.hero.life.bag.pay(&[crate::data::stuff::heap(what, 1)]);
            self.hero.thrown_wait = 0.7;
            self.hero.used = Some((what, 0.7));
            let h = &self.hero;
            let (dir, level) = ((h.dir() + Vec3::Y * 0.16).normalize(), h.life.level);
            let id = self.new_shot_id();
            let harm = match what { Stuff::Pipebomb => 130.0, Stuff::Firebomb => 24.0, _ => 0.0 } * crate::data::guns::PER_LEVEL.powi(i32::from(level) - 1);
            let shot = Shot { id, whose: Whose::Hero(self.me), at: self.places.before(self.hero.eye(), dir, 0.5), vel: dir * 17.0 + self.hero.vel * 0.5, gravity: 14.0, kind: ShotKind::Thrown(what), harm, reach: 4.6, element: if what == Stuff::Firebomb { Element::Fire } else { Element::None }, left: if what == Stuff::Pipebomb { 1.7 } else { 8.0 }, level };
            self.launch(shot);
            self.cue(Cue::Whoosh);
        } else {
            self.swallow(what);
            self.hero.thrown_wait = 0.9;
            self.hero.used = Some((what, 0.9));
        }
    }

    /// Where something leaves the hand on its way there: never beyond a wall one stands close to.
    pub(super) fn before_a_wall(&self, to: Vec3) -> Vec3 {
        let eye = self.hero.eye();
        (to - eye).try_normalize().map_or(to, |dir| self.places.before(eye, dir, eye.distance(to)))
    }

    /// Why one of something would do nothing now, if it would not.
    fn no_use_for(&self, what: Stuff) -> Option<&'static str> {
        let (h, e) = (&self.hero, what.facts().eaten);
        if h.down.is_some() { return Some("NOT WHILE YOU ARE DOWN") }
        let hurt = h.life.health + h.mending < h.most() - 0.5;
        let low = |v: f32| v < 99.5;
        let helps = match what {
            Stuff::Patch => hurt,
            Stuff::Surge => h.life.health < h.most() - 0.5,
            Stuff::Battery => low(h.life.charge),
            // There may be somebody near who needs it.
            Stuff::Thermos => hurt || low(h.life.charge) || low(h.life.warmth) || !self.mates.is_empty(),
            Stuff::Fuse => self.mates.iter().any(|m| m.down),
            _ => e.charge > 0.0 && low(h.life.charge) || e.warmth > 0.0 && low(h.life.warmth) || e.health > 0.0 && hurt || e.cheer_seconds > h.life.cheer,
        };
        (!helps).then_some(match what { Stuff::Patch | Stuff::Surge => "YOU ARE NOT HURT", Stuff::Battery => "YOU ARE FULLY CHARGED", Stuff::Fuse => "NOBODY IS DOWN", _ => "YOU NEED NOTHING OF THAT NOW" })
    }

    /// Eats or takes one of something.
    pub fn swallow(&mut self, what: Stuff) -> bool {
        let h = &mut self.hero;
        let f = what.facts();
        let e = f.eaten;
        let does = f.sort == Sort::Aid || e.charge > 0.0 || what == Stuff::Battery;
        if does && h.life.bag.has(what) > 0 && let Some(why) = self.no_use_for(what) { self.toast(why); self.cue(Cue::Deny); return false }
        let h = &mut self.hero;
        if !does || !h.life.bag.pay(&[crate::data::stuff::heap(what, 1)]) { return false }
        let more = 1.0 + 0.05 * h.skill(Skill::Cooking);
        let (eats, cheers) = (1.0 + h.boost(Boost::Eats), 1.0 + h.boost(Boost::Cheer));
        match what {
            Stuff::Patch => h.mending += (55.0 + h.most() * 0.15) * eats,
            Stuff::Surge => { let by = h.most() * 0.7; self.mend(by) }
            Stuff::Battery => h.life.charge = (h.life.charge + 35.0).min(100.0),
            Stuff::Thermos => { let at = h.at; self.ask(Ask::Soup { at }); return true }
            Stuff::Fuse => { self.ask(Ask::Fuse); return true }
            _ => {}
        }
        let h = &mut self.hero;
        h.life.charge = (h.life.charge + e.charge * more * eats).min(100.0);
        h.life.warmth = (h.life.warmth + e.warmth * more * eats).min(100.0);
        h.life.cheer = h.life.cheer.max(e.cheer_seconds * more * cheers);
        h.mending += e.health * more * eats;
        self.cue(if matches!(what, Stuff::Patch | Stuff::Surge) { Cue::Heal } else { Cue::Eat });
        true
    }

    /// Any gun kind's own sound.
    pub fn gun_cue(kind: GunKind) -> Cue {
        use GunKind as K;
        match kind { K::Pistol => Cue::Pistol, K::Revolver | K::Lever => Cue::Revolver, K::Smg => Cue::Smg, K::Rifle | K::Burst => Cue::Rifle, K::Shotgun | K::Double => Cue::Shotgun, K::Sniper => Cue::Long, K::Lmg => Cue::Heavy, K::Launcher => Cue::Launcher }
    }

    /// Who is nearly aimed at, and the way to them: for whoever plays with a stick.
    pub fn helped_aim(&self) -> Option<(u32, f32, f32)> {
        let h = &self.hero;
        let (eye, dir) = (h.eye(), h.dir());
        self.foes.iter().filter(|f| f.alive() && f.wild() && f.kind != Kind::Dummy).filter_map(|f| {
            let d = f.middle() - eye;
            let far = d.length();
            let off = dir.angle_between(d);
            let wide = (f.kind.facts().wide * HELPS_WIDE / far.max(1.0)).clamp(HELPS_LEAST, HELPS_MOST);
            (far < 42.0 && off < wide && self.sees(eye, f.middle())).then(|| (off, f.id, toward(xz(d)), (d.y / far).asin()))
        }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|b| (b.1, b.2, b.3))
    }
}

/// Metres from where the rules have somebody in which they can have been drawn.
const SEEN_NEAR: f32 = 1.5;
/// How far beside somebody the help with aiming begins: so many times as wide as they are, and in radians.
const HELPS_WIDE: f32 = 1.8;
const HELPS_LEAST: f32 = 0.03;
const HELPS_MOST: f32 = 0.11;
/// Seconds of white after looking into a flash.
pub const BLIND_SECONDS: f32 = 2.6;
/// Tokens one of them takes at once.
const STOLEN_LEAST: u16 = 12;
/// How hard a hook pulls, for each metre of line, and at most: metres a second.
const PULLS: f32 = 1.5;
const PULL_MOST: f32 = 15.0;
pub const STOLEN_MOST: u16 = 80;
/// A dodge can end in a blow from here on.
const SAFE_TO_STRIKE: f32 = 0.24;
/// What a dummy can still teach.
const TRAINING_ENDS: f32 = 6.0;

fn xz3(v: Vec2) -> Vec3 {
    Vec3::new(v.x, 0.0, v.y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{data::{foes::{How, Kind}, recipes::Works, worn::Core}, sim::{body::Life, foe::Mood}};

    /// Somebody on open ground who looks north, and nobody else there.
    fn field() -> Game {
        let mut g = Game::new(5, Life::new("TEST"));
        g.clock = 200.0;
        g.first_fell = true;
        g.met = u128::MAX;
        g.move_to(Vec3::new(700.0, 1.0, 480.0));
        for _ in 0..2 { g.step(&Input::default()) }
        g.foes.clear();
        (g.hero.yaw, g.hero.pitch) = (0.0, 0.0);
        g
    }
    /// A wall across the way, so far north.
    fn wall(g: &mut Game, off: f32) -> f32 {
        let at = g.hero.at - Vec3::Z * off;
        g.settle(0, Ask::Place { what: Works::Wall, at, turn: 0 });
        assert!(!g.places.sees(g.hero.eye(), g.hero.eye() - Vec3::Z * (off + 1.0)), "there is a wall");
        at.z
    }

    #[test]
    fn no_blow_goes_through_a_wall() {
        for kind in [Kind::Husk, Kind::Magpie, Kind::Matron] {
            for walled in [false, true] {
                let mut g = field();
                if walled { wall(&mut g, 0.6); }
                let id = g.spawn(kind, 1, g.hero.at - Vec3::Z * (1.3 + kind.facts().wide)).id;
                let at = g.foes[0].at;
                let n = kind.facts().attacks.iter().position(|a| matches!(a.how, How::Swipe | How::Slam(_) | How::Snatch(_))).expect("a blow") as u8;
                (g.hero.life.health, g.hero.guard, g.hero.on_ground) = (100.0, 0.0, true);
                g.judge(id, n, at, Vec2::Y);
                assert_eq!(g.hero.life.health < 100.0, !walled, "{kind:?}, a wall between: {walled}");
            }
        }
    }

    #[test]
    fn nothing_is_thrown_to_the_far_side_of_a_wall() {
        let mut g = field();
        let z = wall(&mut g, 0.45);
        g.hero.life.bag.put(crate::data::stuff::heap(Stuff::Pipebomb, 1));
        g.hero.life.item = Stuff::Pipebomb;
        g.use_item();
        assert!(g.shots[0].at.z > z + 0.1, "it is in one's own room");
        for _ in 0..30 { g.step(&Input::default()) }
        assert!(g.shots.iter().all(|s| s.at.z > z), "and stays there");
    }

    #[test]
    fn a_burst_ends_with_the_magazine() {
        for (left, reload) in [(0, None), (5, Some(0.1))] {
            let mut g = field();
            g.hero.arms.drawn = 9.0;
            if let Some(l) = g.hero.loaded_mut() { *l = left }
            (g.hero.arms.burst, g.hero.arms.reload) = (2, reload);
            g.gun_step(&Input::default(), 1.0 / 60.0);
            assert_eq!((g.hero.arms.burst, g.hero.loaded()), (0, left));
        }
    }

    #[test]
    fn a_reaper_is_mended_by_whoever_falls_and_by_nobody_else() {
        for (harm, blade, mends) in [(1.0e6, true, true), (1.0, true, false), (1.0e6, false, false)] {
            let mut g = field();
            g.hero.life.perks.push(Perk::Reaper);
            let id = g.spawn(Kind::Husk, 1, g.hero.at - Vec3::Z * 2.0).id;
            g.hero.life.health = 20.0;
            g.settle(0, Ask::Blow(Hit { foe: id, harm, shake: 0.0, element: Element::None, takes: false, push: Vec2::ZERO, head: false, at: Vec3::ZERO, blade }));
            g.step(&Input::default());
            assert_eq!(g.hero.life.health > 25.0, mends, "harm {harm}, blade {blade}");
        }
    }

    #[test]
    fn a_blow_of_one_that_is_looked_at_waits() {
        let mut g = field();
        let id = g.spawn(Kind::Mannequin, 6, g.hero.at - Vec3::Z * 2.0).id;
        g.foes[0].comes = super::super::arrive::Comes::Before;
        (g.foes[0].mood, g.foes[0].t) = (Mood::Wind, 0.0);
        for _ in 0..60 { g.hero.life.health = 100.0; g.step(&Input::default()) }
        let f = g.foes.iter().find(|f| f.id == id).expect("there");
        assert!(f.mood == Mood::Wind && f.t < 0.05, "{:?} for {}", f.mood, f.t);
    }

    #[test]
    fn a_tall_one_behind_a_wall_is_seen_to_come() {
        let mut g = field();
        wall(&mut g, 3.0);
        let at = g.hero.at - Vec3::Z * 9.0;
        assert!(!g.witnessed(at));
        assert_eq!(g.comes_in(Kind::Husk, 1, at).comes, super::super::arrive::Comes::Before);
        assert_eq!(g.comes_in(Kind::Strider, 5, at).comes, super::super::arrive::Comes::Ground);
    }

    #[test]
    fn what_a_core_gives_keeps_one_warm() {
        let left = |core: Option<Core>| {
            let mut g = field();
            (g.hero.core, g.hero.life.warmth) = (core, 50.0);
            for _ in 0..120 { g.step(&Input::default()) }
            g.hero.life.warmth
        };
        assert!(left(Some(Core { name: String::new(), gives: vec![Perk::Insulated] })) > left(None));
    }
}
