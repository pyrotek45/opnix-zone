//! Whoever is not a player: watches, decides a few times a second, and makes mistakes. The better
//! they are, the sooner they see a thing and the surer their hands.

use crate::{
    arenas::Feature,
    battle::{Battle, Hands, Press, Stage, Stuff, Who},
    rules::Twist,
};
use bevy::prelude::Vec2;
use oz_core::rng::Rng;
use std::f32::consts::TAU;

/// What one of them is thinking.
#[derive(Clone)]
pub struct Mind {
    /// 0 has never held a cord, 1 misses next to nothing.
    pub skill: f32,
    rng: Rng,
    think: f32,
    want: Vec2,
    guard: f32,
    /// The dash or jump it already made up its mind about.
    seen: bool,
    rip: f32,
    circle: f32,
}

impl Mind {
    pub fn new(skill: f32, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let circle = if rng.chance(0.5) { 1.0 } else { -1.0 };
        Self { skill: skill.clamp(0.0, 1.0), rng, think: 0.0, want: Vec2::ZERO, guard: 0.0, seen: false, rip: 0.0, circle }
    }

    pub fn hands(&mut self, b: &Battle, i: usize, dt: f32) -> (Hands, Option<Press>) {
        let me = &b.tops[i];
        if b.stage == Stage::Rip {
            if self.rip == 0.0 || b.t < 0.1 {
                // How high the needle has to be before it lets go.
                self.rip = (0.55 + self.rng.range(0.0, 0.25) + self.skill * self.rng.range(0.05, 0.24)).min(0.985);
            }
            let ready = b.t > 0.7 + (1.0 - self.skill) * 0.5 && b.needle() >= self.rip;
            return (Hands::default(), ready.then_some(Press::Dash));
        }
        self.rip = 0.0;
        let Some(f) = b.nearest(i).filter(|_| me.up() && b.stage == Stage::Fight) else { return (Hands::default(), None) };
        let foe = &b.tops[f];
        // The false ones fool the simple.
        let false_one = b.things.iter().find(|t| t.what == Stuff::Decoy && t.owner == f as u8).filter(|_| self.skill < 0.75).map(|t| t.at);
        let (target, drift) = false_one.map_or((foe.pos, foe.vel), |p| (p, Vec2::ZERO));
        let gap = target - me.pos;
        let far = gap.length();
        let kit = b.kit(i);
        let mut press = None;
        self.think -= dt;
        self.guard -= dt;
        // ---- What cannot wait -------------------------------------------------------------------------
        let coming = foe.dash > 0.0 && far < 1.9 && foe.vel.normalize_or_zero().dot(-gap.normalize_or_zero()) > 0.75;
        let falling = foe.slamming && foe.vy < 1.5 && far < 1.3;
        if (coming || falling) && !self.seen {
            self.seen = true;
            let sees = self.rng.chance(0.12 + self.skill * 0.62);
            if sees && coming && me.wind > 8.0 {
                self.guard = 0.24;
            } else if sees && falling {
                let away = (-gap).normalize_or(Vec2::X);
                self.want = away;
                self.think = 0.3;
                if me.wind > 45.0 && self.rng.chance(0.4) && self.safe(b, me.pos, away) {
                    return (Hands { steer: away, guard: false }, Some(Press::Dash));
                }
            }
        }
        if !coming && !falling {
            self.seen = false;
        }
        // ---- What to do next --------------------------------------------------------------------------
        if self.think <= 0.0 {
            self.think = 0.30 - self.skill * 0.18 + self.rng.range(0.0, 0.08);
            let lead = target + drift * 0.14;
            let aim = (lead - me.pos).normalize_or(Vec2::X);
            let open = foe.stun > 0.05 || (foe.wind < 20.0 && !foe.guarding());
            let fierce = (kit.attack / (kit.attack + kit.guard)).clamp(0.3, 0.7) - 0.5;
            let keep = if kit.has(Twist::LightFeet) { 15.0 } else { 30.0 };
            let eager = 0.22 + fierce * 0.5 + if open { 0.5 } else { 0.0 } + if me.might > 0.3 { 0.25 } else { 0.0 };
            if far > 0.6 && far < 2.0 && me.wind >= keep && !foe.aloft() && !(foe.guarding() && self.rng.chance(0.3 + self.skill * 0.6)) && self.rng.chance(eager) && self.safe(b, me.pos, aim) {
                self.want = aim;
                press = Some(Press::Dash);
            } else if far < 1.05 && me.wind >= 34.0 && self.rng.chance(if foe.guard > 0.15 { 0.35 + self.skill * 0.5 } else if foe.stun > 0.3 { 0.35 } else { 0.05 }) {
                self.want = aim;
                press = Some(Press::Slam);
            } else if far < 1.7 && foe.wind > 30.0 && me.wind > 40.0 && self.rng.chance(0.10 + fierce.min(0.0).abs() * 0.5) {
                // Baits a dash.
                self.guard = self.rng.range(0.2, 0.7);
            }
            if me.charge >= kit.full && far < 2.4 && self.rng.chance(0.25 + self.skill * 0.35) {
                press = Some(Press::Power);
            } else if me.charge >= me.card.trick().cost && me.charge < kit.full * 0.8 && self.rng.chance(0.03 + if me.share(kit) < 0.4 { 0.08 } else { 0.0 }) {
                press = Some(Press::Trick);
            }
            if press.is_none() {
                self.want = self.stroll(b, i, target, far);
            }
        }
        (Hands { steer: self.want, guard: self.guard > 0.0 }, press)
    }

    /// Where to go when nothing is happening: near them, not on them, and not near a gate.
    fn stroll(&mut self, b: &Battle, i: usize, target: Vec2, far: f32) -> Vec2 {
        let (me, a) = (&b.tops[i], b.arena());
        let to = (target - me.pos).normalize_or(Vec2::X);
        if self.rng.chance(0.08) {
            self.circle = -self.circle;
        }
        let keep = if me.wind > 55.0 { 1.2 } else { 1.9 };
        let mut want = to * ((far - keep) * 1.2).clamp(-1.0, 1.0) + to.perp() * self.circle * 0.65;
        if me.who == Who::Giant {
            want = to;
        }
        if let Some(gift) = b.things.iter().filter(|t| matches!(t.what, Stuff::Pickup(_))).min_by(|x, y| x.at.distance(me.pos).total_cmp(&y.at.distance(me.pos)))
            && gift.at.distance(me.pos) < gift.at.distance(target) + 0.4
            && self.rng.chance(0.35 + self.skill * 0.5)
        {
            want = (gift.at - me.pos).normalize_or_zero();
        }
        // Away from what burns, blows up or lies in wait.
        for t in b.things.iter().filter(|t| t.owner != i as u8 && matches!(t.what, Stuff::Fire | Stuff::Mine | Stuff::Well | Stuff::Echo)) {
            let away = me.pos - t.at;
            if away.length() < t.r + 0.6 {
                want += away.normalize_or_zero() * (0.4 + self.skill);
            }
        }
        let r = me.pos.length();
        let edge = a.radius * 0.66;
        if r > edge {
            want -= me.pos / r * ((r - edge) / (a.radius - edge) * 2.2);
        }
        for f in a.features {
            match *f {
                Feature::Pit { r: hole } if r < hole + 0.9 => want += me.pos.normalize_or(Vec2::X) * 2.0,
                Feature::Lava { at, r: hot } if me.pos.distance(at) < hot + 0.35 && !b.kit(i).has(Twist::FireEater) => want += (me.pos - at).normalize_or(Vec2::from_angle(self.circle)) * 1.6,
                _ => {}
            }
        }
        want.clamp_length_max(1.0)
    }

    /// Would a dash this way end in a gate or a hole?
    fn safe(&mut self, b: &Battle, from: Vec2, way: Vec2) -> bool {
        let a = b.arena();
        let far = from + way * 1.9;
        let hole = a.features.iter().find_map(|f| if let Feature::Pit { r } = f { Some(*r) } else { None });
        let holed = hole.is_some_and(|h| (0..8).any(|k| (from + way * k as f32 * 0.22).length() < h + 0.05));
        let out = far.length() > a.radius * 0.95 && a.open(far.to_angle(), b.clock);
        // (The simple do not look.)
        !(holed || out) || self.rng.chance(0.30 * (1.0 - self.skill))
    }
}

/// A place on a circle, for whoever has to stand round something.
pub fn round_about(k: usize, n: usize, start: f32) -> Vec2 {
    Vec2::from_angle(start + k as f32 / n.max(1) as f32 * TAU)
}
