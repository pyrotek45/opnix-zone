//! The host's referee: what a guest's machine says is only taken if a body could have done it.
//!
//! Guests move themselves, so that it feels instant (see `player::move_players`), and tell the
//! host where they are. Somebody with a changed program could say anything: that they stand
//! behind the enemy, in the middle of a wall or fifty metres up. [`Trail`] follows each guest
//! and turns such reports down; the host then puts them back where they last honestly were.
//!
//! It is generous wherever honest guests differ from what the host sees: after a hiccup of the
//! line a second of running arrives at once, and vehicles, pads and the sea carry people along.
//! What it lets through is worth little to a cheat; what it stops is what ruins a match.

use crate::{
    custom::pads::Pads,
    player::{BODY_RADIUS, Player, PlayerInput, SPRINT_SPEED, afloat, ground_under, perk},
    state::{MatchState, Rules},
};
use bevy::prelude::*;
use oz_core::{
    collide::StaticWorld,
    content::{Catalog, PerkEffect},
    worldgen::World as GameMap,
};
use std::collections::VecDeque;

/// The world as the referee needs it.
#[derive(Clone, Copy)]
pub struct Field<'a> {
    pub map: &'a GameMap,
    pub statics: &'a StaticWorld,
    /// Pads that throw people about, on a forged map.
    pub pads: Option<&'a Pads>,
    /// Horde: the doors that have been paid for.
    pub doors: u64,
}

/// How a guest may move just now.
#[derive(Clone, Copy, Debug)]
pub struct Pace {
    /// The fastest they get along on their own feet, m/s.
    pub run: f32,
    /// What else may be carrying them along (a vehicle against them), m/s.
    pub carried: f32,
    /// How long a jump can keep them up under the rules, against the usual.
    pub float: f32,
}

/// Within this of a vehicle one may be shoved along by it, at most this fast (metres, m/s).
const SHOVE_REACH: f32 = 9.0;
const SHOVE_SPEED: f32 = 14.0;


impl Pace {
    /// How `player` may move just now, standing at `at`.
    pub fn of(content: &Catalog, rules: &Rules, state: &MatchState, player: &Player, at: Vec3) -> Self {
        let quick = match perk(content, player) {
            Some(PerkEffect::Speed(times)) => times.max(1.0),
            _ => 1.0,
        };
        let value = |opt| rules.custom.as_ref().filter(|_| !rules.forging).map_or(1.0, |v| v.value(opt));
        let shoved = state.war.vehicles.iter().any(|v| v.hp >= 0.0 && v.pos.distance(at) < SHOVE_REACH);
        Self {
            run: SPRINT_SPEED * quick * crate::custom::speed(rules, state, player.id, player.team).max(1.0),
            carried: if shoved { SHOVE_SPEED } else { 0.0 },
            float: value(crate::custom::Opt::Jump).sqrt() / value(crate::custom::Opt::Gravity).max(0.05),
        }
    }
}

/// The longest one report may be behind the one before, in the guest's own time: a frame is
/// never counted for more than 0.05 s (see `sim_dt`), and they report thirty times a second.
const REPORT_SECONDS: f32 = 0.15;
/// Slack on a single step along the ground and up, in metres (it still counts in the long run): being eased out of a door or
/// another body; a stair, or the top of a roof.
const STEP_SLACK: f32 = 0.5;
const RISE_SLACK: f32 = 3.5;
/// How much faster than possible somebody may seem on average, and the seconds of running
/// always in hand.
const HASTE: f32 = 1.1;
const DRIFT: f32 = 0.8;
const IN_HAND: f32 = 0.8;
/// Metres in hand right after being put somewhere.
const AT_THE_START: f32 = 3.0;
/// What a silence longer than that has earned wears off in about this time, seconds.
const WEARS_OFF: f32 = 1.0;
/// The longest silence that counts, seconds (after which the line is given up anyway).
const LONGEST_SILENCE: f32 = 10.0;
/// The sea carries swimmers about this fast, m/s.
const CURRENT: f32 = 11.0;
/// Climbing: stairs at a sprint, ladders, vaults, a jump jet, m/s; and what is in hand, metres.
const CLIMB_SPEED: f32 = 8.0;
const CLIMB_IN_HAND: f32 = 5.0;
/// Nobody stays up in the air without coming down at all for this long, in seconds and in
/// reports (after a hiccup many come at once: then the clock says nothing).
const HOVER_SECONDS: f32 = 3.0;
const HOVER_REPORTS: u32 = 80;
/// Feet this far above anything to stand on are in the air, metres.
const IN_THE_AIR: f32 = 1.2;
/// Heights over the feet looked along for walls: only what stops all of them is a wall, and
/// not a sill to climb over or a gap to crawl through.
const WALL_RAYS: [f32; 3] = [0.3, 0.55, 1.2];
/// Feet are never this far under the ground, metres.
const BURIED: f32 = 1.0;
/// Where somebody has stood is remembered every so many metres, so many places back.
const TRACK_GAP: f32 = 1.0;
const TRACK_PLACES: usize = 40;
/// Somebody stuck is put back to where they last had room by their own machine: how near a
/// place on their track that has to be (metres), and how long they must have been still.
const RESCUE_NEAR: f32 = 1.3;
const RESCUE_STILL: f32 = 1.0;

/// Where a guest has honestly been, and how far they may have got since.
#[derive(Clone, Debug, Default)]
pub struct Trail {
    last: Vec3,
    /// When anything last came from them, on the wall clock.
    heard: Option<f32>,
    /// Metres they may still cover along the ground, and upward.
    along: f32,
    up: f32,
    /// In the air: since when, how many reports ago, and how high that was.
    aloft: Option<(f32, u32, f32)>,
    /// When they last moved to speak of.
    moved: Option<f32>,
    track: VecDeque<Vec3>,
    /// Nothing is known yet: the first report is only taken down.
    known: bool,
}

impl Trail {
    /// The authority put them at `at` (or something it moves itself carried them there).
    pub fn reset(&mut self, at: Vec3) {
        *self = Self { last: at, heard: self.heard, known: true, up: CLIMB_IN_HAND, along: AT_THE_START, ..default() };
        self.track.push_back(at);
    }

    /// Something came from them that says nothing of where they are on foot (they are aboard a
    /// vehicle, or have yet to hear where they were put): a silence counts from here.
    pub fn hear(&mut self, now: f32) {
        self.heard = Some(now);
    }

    /// Where they last honestly were.
    pub fn last(&self) -> Vec3 {
        self.last
    }

    /// Whether the guest can be at `at` now. Taken down if so.
    pub fn accepts(&mut self, field: Field, pace: Pace, now: f32, at: Vec3) -> bool {
        if !self.known {
            self.reset(at);
            return true;
        }
        // (Being put somewhere is a move as well.)
        let since = *self.moved.get_or_insert(now);
        let gap = (now - self.heard.unwrap_or(now)).clamp(0.0, LONGEST_SILENCE);
        self.heard = Some(now);
        let swims = afloat(field.map, field.statics, self.last);
        let thrown = field.pads.map_or(Vec2::ZERO, Pads::fastest);
        let fastest = pace.run + pace.carried + thrown.x + if swims { CURRENT } else { 0.0 };
        let earns = fastest * HASTE + DRIFT;
        let climbs = CLIMB_SPEED + thrown.y;
        let refill = |left: f32, earns: f32, hand: f32| {
            let over = (left - hand).max(0.0) * (-gap / WEARS_OFF).exp();
            left.min(hand) + over + earns * gap
        };
        self.along = refill(self.along, earns, earns * IN_HAND);
        self.up = refill(self.up, climbs, CLIMB_IN_HAND + thrown.y);

        let step = at.xz().distance(self.last.xz());
        let rise = (at.y - self.last.y).max(0.0);
        let rescued = self.rescued(field, now - since, at);
        let sent = field.pads.is_some_and(|p| p.sends(self.last, at));
        if !rescued && !sent {
            let far = step > fastest * REPORT_SECONDS + STEP_SLACK || step > self.along;
            let high = rise > climbs * REPORT_SECONDS + RISE_SLACK || rise > self.up;
            if far || high || through_wall(field.statics, self.last, at) {
                return false;
            }
        }
        if at.y < field.map.height(at.x, at.z) - BURIED {
            return false;
        }
        if field.map.horde.as_deref().is_some_and(|h| h.shut_off(at, field.doors) && !h.shut_off(self.last, field.doors)) {
            return false;
        }
        if self.hovers(field, pace, now, at) {
            return false;
        }

        self.along = (self.along - step).max(0.0);
        self.up = (self.up - rise).max(0.0);
        if step > 0.02 || (at.y - self.last.y).abs() > 0.02 {
            self.moved = Some(now);
        }
        self.last = at;
        if self.aloft.is_none() && self.track.back().is_none_or(|p| p.distance(at) > TRACK_GAP) {
            self.track.push_back(at);
            if self.track.len() > TRACK_PLACES {
                self.track.pop_front();
            }
        }
        true
    }

    /// Their own machine freed them from where they were stuck: back somewhere they have been.
    fn rescued(&self, field: Field, still: f32, at: Vec3) -> bool {
        let sunk = self.last.y < field.map.height(self.last.x, self.last.z) - BURIED * 0.5;
        (sunk || still > RESCUE_STILL) && self.track.iter().any(|p| p.distance(at) < RESCUE_NEAR)
    }

    /// Up in the air for longer than any jump, and still no lower.
    fn hovers(&mut self, field: Field, pace: Pace, now: f32, at: Vec3) -> bool {
        let floor = ground_under(field.map, field.statics, at.x, at.z, at.y).max(field.statics.support_within(at.x, at.z, at.y, BODY_RADIUS * 1.5));
        let ladder = field.map.ladders.iter().chain(field.pads.iter().flat_map(|p| &p.ladders))
            .any(|l| l.foot.xz().distance(at.xz()) < 1.5 && (l.foot.y - 1.0..l.top + 1.0).contains(&at.y));
        if at.y - floor < IN_THE_AIR || ladder || field.pads.is_some_and(|p| p.holds_up(at)) {
            self.aloft = None;
            return false;
        }
        let float = pace.float.max(1.0) * (1.0 + field.pads.map_or(0.0, |p| p.fastest().y) / CLIMB_SPEED);
        match &mut self.aloft {
            Some((since, reports, height)) => {
                *reports += 1;
                if now - *since < HOVER_SECONDS * float || (*reports as f32) < HOVER_REPORTS as f32 * float {
                    return false;
                }
                let hovering = at.y > *height - 0.5;
                self.aloft = Some((now, 0, at.y));
                hovering
            }
            None => {
                self.aloft = Some((now, 0, at.y));
                false
            }
        }
    }
}

/// Whether something solid from the knees to the chest is between two places.
fn through_wall(statics: &StaticWorld, from: Vec3, to: Vec3) -> bool {
    let way = (to - from).with_y(0.0);
    let far = way.length();
    if far < 0.02 {
        return false;
    }
    let feet = from.y.max(to.y);
    // (Somebody already in something, say where a wall was just put up, may always get out.)
    if statics.blocked(from.x, from.z, from.y + 0.1, 1.0, 0.05) {
        return false;
    }
    WALL_RAYS.iter().all(|h| statics.raycast(from.with_y(feet + h), way / far, far).is_some())
}

/// The most a guest may tilt their look, in radians (a little more than the game itself lets them).
const MOST_PITCH: f32 = 1.5;

/// A guest's input as a pad or a mouse could have made it. Nothing further on has to wonder
/// about numbers that are none, or a stick pushed to ten times its reach.
pub fn tidy(input: PlayerInput) -> PlayerInput {
    let number = |x: f32| if x.is_finite() { x } else { 0.0 };
    PlayerInput {
        movement: if input.movement.is_finite() { input.movement.clamp_length_max(1.0) } else { Vec2::ZERO },
        yaw: number(input.yaw) % std::f32::consts::TAU,
        pitch: number(input.pitch).clamp(-MOST_PITCH, MOST_PITCH),
        stance: input.stance.min(crate::player::stance::PRONE),
        lean: input.lean.clamp(-1, 1),
        ..input
    }
}

/// Lets through so many a second and no more, with some in hand for a quick row of them.
#[derive(Clone, Copy, Debug)]
pub struct Tap {
    left: f32,
    at: f32,
}

impl Tap {
    pub fn full(now: f32, in_hand: f32) -> Self {
        Self { left: in_hand, at: now }
    }

    /// Takes one, if there is one.
    pub fn take(&mut self, now: f32, per_second: f32, in_hand: f32) -> bool {
        self.left = (self.left + (now - self.at).max(0.0) * per_second).min(in_hand);
        self.at = now;
        let some = self.left >= 1.0;
        if some {
            self.left -= 1.0;
        }
        some
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oz_core::{collide::Aabb, worldgen::{Biome, Layout, Weather, WorldRecipe}};

    const DT: f32 = 1.0 / 30.0;
    const PACE: Pace = Pace { run: 9.2, carried: 0.0, float: 1.0 };

    /// A level map with one wall across it, two metres up the z axis.
    fn yard() -> (GameMap, StaticWorld, Vec3) {
        let map = GameMap::generate(WorldRecipe::preset(Layout::ProvingField, Biome::IronShoals, Weather::Clear));
        let at = map.ground(0.0, 0.0);
        let wall = Aabb::new(at + Vec3::new(0.0, 1.5, 2.0), Vec3::new(6.0, 1.5, 0.1));
        let mut statics = StaticWorld::new(map.recipe.half_extent);
        statics.add(wall);
        (map, statics, at)
    }

    fn field<'a>(map: &'a GameMap, statics: &'a StaticWorld) -> Field<'a> {
        Field { map, statics, pads: None, doors: 0 }
    }

    fn start(at: Vec3) -> Trail {
        let mut trail = Trail::default();
        trail.reset(at);
        trail
    }

    #[test]
    fn honest_running_and_jumping_goes_through_even_after_a_hiccup() {
        let (map, statics, at) = yard();
        let field = field(&map, &statics);
        let mut trail = start(at);
        let jump = |t: f32| (6.2 * (t % 0.9) - 7.5 * (t % 0.9).powi(2)).max(0.0);
        for i in 1..600 {
            let t = i as f32 * DT;
            // From the tenth to the thirteenth second nothing comes, then all of it at once.
            let heard = if (10.0..13.0).contains(&t) { 13.0 } else { t };
            let p = at + Vec3::new((t * 0.9).sin() * 9.0, jump(t), -8.0 + (t * 0.9).cos() * 9.0);
            assert!(trail.accepts(field, PACE, heard, p.with_z(p.z.min(1.5))), "turned down at {t:.2} s");
        }
    }

    #[test]
    fn nobody_jumps_across_the_map_runs_too_fast_or_walks_through_walls() {
        let (map, statics, at) = yard();
        let field = field(&map, &statics);
        let mut trail = start(at);
        assert!(!trail.accepts(field, PACE, 5.0, at + Vec3::X * 20.0), "a teleport");
        assert_eq!(trail.last(), at);

        let mut trail = start(at);
        let far = (1..90).take_while(|i| trail.accepts(field, PACE, *i as f32 * DT, at - Vec3::Z * 25.0 * DT * *i as f32)).count();
        assert!(far < 40, "ran {far} reports at 25 m/s");

        let mut trail = start(at + Vec3::Z * 1.5);
        assert!(!trail.accepts(field, PACE, DT, at + Vec3::Z * 2.4), "through the wall");
        assert!(trail.accepts(field, PACE, DT * 2.0, at + Vec3::new(0.3, 0.0, 1.5)), "along it");
        assert!(!trail.accepts(field, PACE, DT * 3.0, at + Vec3::new(0.3, 0.0, 2.0)), "into it");
        assert!(!trail.accepts(field, PACE, DT * 4.0, at - Vec3::Y * 3.0), "under the ground");
    }

    #[test]
    fn nobody_flies() {
        let (map, statics, at) = yard();
        let field = field(&map, &statics);
        let mut trail = start(at);
        let held = (1..400).take_while(|i| trail.accepts(field, PACE, *i as f32 * DT, at + Vec3::Y * (*i as f32 * 0.1).min(6.0))).count();
        assert!(held < 200, "hovered for {held} reports");
        // Somebody under a parachute comes down, slowly, and may.
        let mut trail = start(at + Vec3::Y * 60.0);
        assert!((1..300).all(|i| trail.accepts(field, PACE, i as f32 * DT, at + Vec3::Y * (60.0 - 5.0 * i as f32 * DT).max(0.0))));
    }

    #[test]
    fn pads_may_throw_and_send_people() {
        use crate::custom::pads::Pad;
        use oz_core::forge::Role;
        let (map, statics, at) = yard();
        let pad = |role, x: f32| Pad { role, at: at + Vec3::new(x, 0.0, -10.0), forward: Vec3::X, power: 1.0, channel: 1, half: Vec2::ONE };
        let mut pads = Pads::default();
        pads.list = vec![pad(Role::Teleporter, 0.0), pad(Role::Teleporter, 40.0), pad(Role::Cannon, 60.0)];
        let field = Field { pads: Some(&pads), ..field(&map, &statics) };
        let mut trail = start(pads.list[0].at + Vec3::X * 0.9);
        assert!(trail.clone().accepts(field, PACE, DT, pads.list[1].at + Vec3::Y * 0.12), "a teleporter");
        assert!(!trail.accepts(field, PACE, DT, pads.list[2].at), "no teleporter goes there");
        let mut body = crate::player::Mover { grounded: true, ..default() };
        let mut p = pads.list[2].at;
        let mut trail = start(p);
        for i in 1..120 {
            pads.act(p, &mut body, DT);
            body.vertical -= 15.0 * DT;
            p += (body.push + Vec3::Y * body.vertical) * DT;
            p.y = p.y.max(at.y);
            assert!(trail.accepts(field, PACE, i as f32 * DT, p), "thrown to {p}, report {i}");
        }
        assert!(p.x > at.x + 70.0);
    }

    #[test]
    fn somebody_stuck_gets_back_to_where_they_were() {
        let (map, statics, at) = yard();
        let field = field(&map, &statics);
        let mut trail = start(at);
        for i in 1..=60 {
            assert!(trail.accepts(field, PACE, i as f32 * DT, at - Vec3::Z * 8.0 * DT * i as f32));
        }
        let there = at - Vec3::Z * 16.0;
        assert!(!trail.clone().accepts(field, PACE, 2.1, at - Vec3::Z * 6.0), "on the move, that is a teleport");
        for i in 1..=60 {
            assert!(trail.accepts(field, PACE, 2.0 + i as f32 * DT, there));
        }
        assert!(trail.accepts(field, PACE, 4.1, at - Vec3::Z * 6.0), "after being stuck, it is a rescue");
    }

    #[test]
    fn impossible_input_is_made_possible() {
        let wild = PlayerInput { movement: Vec2::new(0.0, 900.0), yaw: f32::NAN, pitch: f32::INFINITY, stance: 200, lean: 90, ..default() };
        let tidy = tidy(wild);
        assert_eq!(tidy.movement, Vec2::Y);
        assert_eq!((tidy.yaw, tidy.pitch, tidy.stance, tidy.lean), (0.0, 0.0, crate::player::stance::PRONE, 1));
        assert_eq!(super::tidy(PlayerInput { movement: Vec2::NAN, ..default() }).movement, Vec2::ZERO);
        let fine = PlayerInput { movement: Vec2::new(0.6, -0.3), yaw: 2.0, pitch: -1.0, ..default() };
        assert_eq!(super::tidy(fine), fine);
    }

    #[test]
    fn a_tap_runs_dry_and_fills_again() {
        let mut tap = Tap::full(0.0, 5.0);
        assert_eq!((0..50).filter(|_| tap.take(0.0, 2.0, 5.0)).count(), 5);
        assert_eq!((0..50).filter(|_| tap.take(1.0, 2.0, 5.0)).count(), 2);
    }
}
