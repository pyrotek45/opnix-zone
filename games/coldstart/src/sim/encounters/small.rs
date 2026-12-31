//! The small ones: a few seconds of something, so that a walk is never only a walk.

use super::{Act, Deal, Encounter};
use crate::{
    data::{cues::Cue, encounters::SMALL_TALK, foes::Kind, stuff::{Rare, Stuff}},
    sim::{body::{flat, xz}, game::{Ask, Game, Tell}},
};
use glam::{Vec2, Vec3};

/// Seconds the wind plays with something before it is gone.
const BLOWS_FOR: f32 = 20.0;
/// Metres between two tokens of a trail, and how many there are.
const TRAIL_STEP: f32 = 2.4;
const TRAIL: usize = 7;

impl Game {
    /// Fate 0: a hat, 1: a letter, 2: money, 3: a bag. `n[0]`: which way the wind goes, in tenths.
    pub(super) fn blown(&mut self, e: &mut Encounter, d: Deal) {
        const PACE: f32 = 4.4;
        match (d, e.act) {
            (Deal::Step(dt), Act::Waits) => {
                let a = e.odd(2, 628) as f32 / 100.0 + (e.t * 0.9).sin() * 0.8;
                let gust = (0.55 + 0.45 * (e.t * 2.1).sin()).max(0.0);
                let way = Vec2::from_angle(a);
                let to = e.at + Vec3::new(way.x, 0.0, way.y) * 5.0;
                if gust > 0.15 { self.walks_to(e, to, PACE * gust, dt); }
                if e.t > BLOWS_FOR { self.closes(e, "") }
            }
            (Deal::Used(who, _), Act::Waits) => {
                let at = e.at;
                self.sounds(Cue::Pick, at);
                match e.fate {
                    0 => { self.spills(at, Stuff::Cloth, 2); self.thank(at, 35.0); self.closes(e, "A HAT. INSIDE IT SAYS: IF FOUND, WEAR.") }
                    1 => { self.remembers(e) ; self.closes(e, "A LETTER. IT WAS NEARLY HOME.") }
                    2 => { self.spills(at, Stuff::Token, 18); self.closes(e, "MONEY. JUST BLOWING ABOUT. NOBODY EVER BELIEVES THAT.") }
                    _ => { let q = self.offer_near(at); if let Some(q) = q { self.closes(e, &format!("A NOTE, FOLDED SMALL. {}", q.name)); self.settle(who, Ask::Accept { quest: q }) } else { self.pays(at, 1, Rare::Plain, 20.0); self.closes(e, "A BAG. IT HAS SOMETHING IN IT. NO, NOT AIR.") } }
                }
            }
            _ => {}
        }
    }

    /// Fate 0 and 1 say something, 2 gives something, 3 knows of something.
    pub(super) fn passer_by(&mut self, e: &mut Encounter, d: Deal) {
        const PACE: f32 = 2.0;
        match (d, e.act) {
            (Deal::Step(dt), Act::Waits | Act::Begun) => {
                let to = e.spot(0);
                // Who is spoken to stands still for a moment.
                if e.act == Act::Begun && e.t < 3.0 { return }
                if self.walks_to(e, to, PACE, dt) { self.closes(e, "") }
            }
            (Deal::Used(who, _), Act::Waits) => {
                let at = e.at;
                e.vel = Vec3::ZERO;
                self.goes_to(e, Act::Begun);
                match e.fate {
                    2 => { let (what, many) = [(Stuff::Bread, 1), (Stuff::Token, 12), (Stuff::Cocoa, 1), (Stuff::Light, 14)][e.odd(8, 4) as usize]; self.spills(at, what, many); self.says(e, "YOU LOOK COLD. I DON'T NEED THIS. I'M MOSTLY PIPE.") }
                    3 => if let Some(q) = self.offer_near(at) { self.says(e, format!("YOU'RE GOING THAT WAY? THEN: {}", q.name)); self.settle(who, Ask::Accept { quest: q }) } else { self.says(e, SMALL_TALK[e.odd(9, SMALL_TALK.len() as u32) as usize]) },
                    _ => { self.thank(at, 20.0); self.says(e, SMALL_TALK[e.odd(9, SMALL_TALK.len() as u32) as usize]) }
                }
            }
            _ => {}
        }
    }

    /// Tokens in a row, and at the end of the row whatever put them there.
    pub(super) fn trail(&mut self, e: &mut Encounter, d: Deal) {
        const THERE: f32 = 3.2;
        let Deal::Step(_) = d else { return };
        if e.act != Act::Waits { return }
        if e.n[0] == 0 {
            e.n[0] = 1;
            // From the end of it toward whoever comes.
            let way = xz(self.nearest(e.at).0.at - e.at).normalize_or(Vec2::X);
            for i in 1..=TRAIL {
                let bend = (i as f32 * 0.7).sin() * 0.9;
                let p = xz(e.at) + way * TRAIL_STEP * i as f32 + Vec2::new(-way.y, way.x) * bend;
                let p = Vec3::new(p.x, self.places.support(Vec3::new(p.x, e.at.y + 1.0, p.y), 0.2, 1.2) + 0.3, p.y);
                if self.places.blocked(p, 0.2, 0.4).is_none() { self.puts_down(Stuff::Token, 2, p) }
            }
        }
        let (one, near) = self.nearest(e.at);
        if near > THERE { return }
        let at = e.at;
        match e.fate {
            0 => { self.pays(at, 1, Rare::Good, 40.0); self.closes(e, "A HOLE IN A POCKET. AND HERE IS THE POCKET.") }
            1 => { self.lets_out(e, Kind::Crawler, 0, at, one.who); self.closes(e, "BAIT. OF COURSE IT WAS BAIT.") }
            _ => { self.spills(at, Stuff::Token, 24); self.closes(e, "\"FORTY-ONE. FORTY-TWO. OH, YOU'VE PUT THEM IN ORDER FOR ME.\"") }
        }
    }

    /// Something comes down close by, bright.
    pub(super) fn falling(&mut self, e: &mut Encounter, d: Deal) {
        const RAINS: f32 = 1.2;
        const ENDS: f32 = 4.0;
        let Deal::Step(_) = d else { return };
        if e.act != Act::Waits { return }
        if e.n[0] == 0 {
            e.n[0] = 1;
            let way = flat(e.yaw);
            let to = e.at - Vec3::new(way.x, 0.0, way.y) * 12.0;
            if e.fate == 0 { self.star(to) } else { self.sounds(Cue::Whistle, e.at + Vec3::Y * 9.0) }
        }
        if e.fate == 1 && f32::from(e.n[0]) * RAINS < e.t && e.n[0] < 4 { e.n[0] += 1; self.rains(e.at) }
        if e.t > ENDS + 1.0 { self.goes_to(e, Act::Over) }
    }

    /// It walks along until it does not. `n[0]`: it has been stroked. Fate 0 finds things, 1 brings one,
    /// 2 has a home to go to.
    pub(super) fn cat(&mut self, e: &mut Encounter, d: Deal) {
        const NEAR: f32 = 2.4;
        const STAYS: f32 = 45.0;
        match (d, e.act) {
            (Deal::Step(dt), Act::Waits | Act::Begun) => {
                let (one, near) = self.nearest(e.at);
                if near > NEAR { self.walks_to(e, one.at, if near > 8.0 { 8.4 } else { 4.6 }, dt); } else if e.vel != Vec3::ZERO { e.vel = Vec3::ZERO; self.meets_changed = true }
                if self.steps.is_multiple_of(500) && near < 9.0 { self.says(e, ["MRP.", "MRRRP.", "TICK. PURR. TICK."][e.odd(self.steps as u32, 3) as usize]) }
                if e.age > STAYS || near > 60.0 { self.goes_to(e, Act::Ends); let to = self.far_ground(e.at, 40.0, 60.0); e.spots = vec![to] }
            }
            (Deal::Used(who, _), Act::Waits | Act::Begun) => {
                let at = e.at;
                self.goes_to(e, Act::Begun);
                self.says(e, "PURRRRRRRRRR");
                if e.n[0] == 1 { return }
                e.n[0] = 1;
                self.tell_one(who, Tell::Mend(60.0));
                match e.fate {
                    0 => self.spills(at, Stuff::Token, 9),
                    1 => { self.spills(at, Stuff::Parts, 1); self.spills(at, Stuff::Battery, 1); self.says(e, "IT PUTS SOMETHING DOWN IN FRONT OF YOU. IT IS VERY PROUD.") }
                    _ => { self.thank(at, 40.0); self.says(e, "THERE IS A TAG. IT SAYS: BUTTONS. IT SAYS: DO NOT FEED. IT HAS BEEN FED.") }
                }
            }
            (Deal::Step(dt), Act::Ends) => { let to = e.spot(0); if self.walks_to(e, to, 5.0, dt) || e.t > 25.0 { self.closes(e, "") } }
            _ => {}
        }
    }
}
