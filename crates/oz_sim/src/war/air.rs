//! Flying: helicopters and the jump jet.
//!
//! Everything flies towards where its pilot looks. A **helicopter** turns its nose there, goes
//! forward, back and sideways with the movement keys, and up and down with its own two. The
//! **jet** hovers like one while it is slow; past [`STALL`] its wings carry it and it goes
//! where its nose points, climbing and diving with the view.
//!
//! Hitting something hurts by how hard; with nobody at the stick a helicopter comes down
//! fast on its freewheeling rotor, and a jet falls. Runs on the host, and on the machine of a
//! guest at the stick.

use super::vehicle::{Kind, Vehicle, ahead, wrap};
use crate::player::ground_under;
use bevy::prelude::*;
use oz_core::{
    collide::{Aabb, StaticWorld, turned},
    worldgen::World as GameMap,
};

/// How something flies.
#[derive(Clone, Copy, Debug)]
pub struct Air {
    pub climb: f32,
    /// Sideways, metres a second.
    pub slide: f32,
    /// Half the rotor or the wings, and how high up they are.
    pub span: f32,
    pub high: f32,
    pub jet: bool,
}

/// Nothing flies higher than this (above the water).
pub const CEILING: f32 = 115.0;
/// The same over the great battlefields, whose mountains stand higher than that.
const HIGH_CEILING: f32 = 240.0;

/// How high machines can climb on a map.
pub fn ceiling(map: &GameMap) -> f32 {
    if map.recipe.layout.is_great() { HIGH_CEILING } else { CEILING }
}
/// Below this speed a jet hangs on its nozzles.
pub const STALL: f32 = 24.0;
/// What it cruises at with the throttle left alone.
pub const CRUISE: f32 = 42.0;
/// How far past the edge of the map a jet is let turn round.
const OVERSHOOT: f32 = 10.0;

/// What the pilot asks for. `None` in [`Vehicle::fly`]: nobody is at the stick.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stick {
    pub throttle: f32,
    pub side: f32,
    /// Up (above zero) or down.
    pub lift: f32,
    pub yaw: f32,
    pub pitch: f32,
}

impl Stick {
    pub fn from_input(i: &crate::player::PlayerInput) -> Self {
        use crate::player::buttons::{JUMP, SPRINT};
        let key = |b: u8| f32::from(u8::from(i.held(b)));
        Self { throttle: i.movement.y, side: i.movement.x, lift: key(JUMP) - key(SPRINT), yaw: i.yaw, pitch: i.pitch }
    }
}

impl Vehicle {
    /// Off the ground (a wreck still falling counts).
    pub fn aloft(&self) -> bool {
        self.kind.flies() && self.aloft
    }

    /// People can come in at it: a troop carrier, or its flying cousin once it is down.
    pub fn carries(&self) -> bool {
        self.hp > 0.0 && match self.kind {
            Kind::Carrier => true,
            Kind::Transport => !self.aloft,
            _ => false,
        }
    }

    /// Anything solid within its body or rotor, standing at `p`?
    fn strikes(&self, statics: &StaticWorld, others: &[Aabb], air: &Air, p: Vec3) -> bool {
        let half = self.spec().half;
        let reach = half.z - half.x;
        let along = [-reach, 0.0, reach].map(|z| p.xz() + turned(Vec2::new(0.0, z), self.yaw));
        let feet = p.y + 0.25;
        let tall = half.y * 2.0 - 0.3;
        // (A wreck's rotor breaks off on what it touches, instead of holding it up.)
        let wing = if self.hp > 0.0 { air.span * 0.8 } else { half.x * 0.5 };
        along.iter().any(|q| statics.blocked(q.x, q.y, feet, tall, half.x * 0.9) || others.iter().any(|b| b.touches(q.x, q.y, half.x) && b.bottom() < feet + tall && b.top() > feet))
            || statics.blocked(p.x, p.z, p.y + air.high - 0.25, 0.5, wing)
            || others.iter().any(|b| b.touches(p.x, p.z, wing) && b.bottom() < p.y + air.high + 0.25 && b.top() > p.y + air.high - 0.25)
    }

    /// One step of flying. Adds to [`Vehicle::crash`] what it did to itself.
    pub fn fly(&mut self, map: &GameMap, statics: &StaticWorld, others: &[Aabb], stick: Option<Stick>, dt: f32) {
        let spec = self.spec();
        let Some(air) = spec.air else { return };
        let ground = |p: Vec3| ground_under(map, statics, p.x, p.z, p.y + 0.6).max(map.water - 0.3);
        let height = self.pos.y - ground(self.pos);
        // The rotor (or the turbine) takes a moment to run up.
        let wanted = if stick.is_some() { 1.0 } else if self.aloft && !air.jet { 0.55 } else { 0.0 };
        self.power += (wanted - self.power).clamp(-dt * 0.35, dt * 0.75);
        if !self.aloft {
            let off = stick.is_some_and(|s| s.lift > 0.0 || air.jet && s.throttle > 0.1) && self.power > 0.85;
            if !off {
                self.vel *= (-dt * 6.0).exp();
                self.speed = 0.0;
                self.nose *= (-dt * 5.0).exp();
                let base = ground(self.pos);
                // What it stood on has gone: it drops.
                if self.pos.y > base + 0.3 {
                    self.aloft = true;
                } else {
                    self.pos.y += (base - self.pos.y) * (1.0 - (-dt * 16.0).exp());
                    self.vel = Vec3::ZERO;
                }
                return;
            }
            self.aloft = true;
            self.vel.y = 1.0;
        }

        let half = map.recipe.half_extent;
        match stick {
            None => {
                // Going down: a rotor still holds some of it up.
                let sink = if air.jet || self.hp <= 0.0 { 40.0 } else { 9.5 };
                self.vel.y = (self.vel.y - (if air.jet || self.hp <= 0.0 { 15.0 } else { 8.0 }) * dt).max(-sink);
                let drag = (-dt * if air.jet { 0.15 } else { 0.5 }).exp();
                self.vel.x *= drag;
                self.vel.z *= drag;
                if self.hp <= 0.0 && !air.jet {
                    // No tail rotor: round it goes.
                    self.yaw = (self.yaw + 3.2 * dt).rem_euclid(std::f32::consts::TAU);
                }
                self.nose.x += (-0.25 - self.nose.x) * (1.0 - (-dt * 0.8).exp());
                self.nose.y += (0.3 - self.nose.y) * (1.0 - (-dt * 0.6).exp());
                self.speed = self.vel.xz().length();
            }
            Some(s) if air.jet => self.fly_jet(s, &air, height, (half, ceiling(map)), dt),
            Some(s) => {
                let diff = wrap(s.yaw - self.yaw);
                let turning = (diff * 3.2).clamp(-spec.turn, spec.turn);
                self.yaw = (self.yaw + turning * dt).rem_euclid(std::f32::consts::TAU);
                let (fore, right) = (ahead(self.yaw), Vec3::new(self.yaw.cos(), 0.0, -self.yaw.sin()));
                // (Right on the ground it only goes up.)
                let free = (height / 1.5).clamp(0.0, 1.0);
                let go = (fore * s.throttle * if s.throttle > 0.0 { spec.speed } else { spec.reverse } + right * s.side * air.slide) * free;
                let up = if self.pos.y > ceiling(map) { s.lift.min(-0.3) } else { s.lift } * air.climb;
                let (flat, was) = (Vec3::new(go.x, 0.0, go.z), Vec3::new(self.vel.x, 0.0, self.vel.z));
                // Letting go of the keys lets it coast; it never stops dead.
                let grip = if s.throttle == 0.0 && s.side == 0.0 { 0.75 } else { 1.0 };
                let gain = ((flat - was) * 1.5).clamp_length_max(spec.accel * grip);
                let flat = was + gain * dt;
                // Coming down on something: gently.
                let up = if s.lift < 0.0 { up.max(-(height * 1.1 + 1.6)) } else { up };
                self.vel = Vec3::new(flat.x, self.vel.y + ((up - self.vel.y) * 3.0).clamp(-16.0, 13.0) * dt, flat.z);
                self.speed = flat.dot(fore);
                // It leans the way it is pushing.
                let pitch = -(self.speed / spec.speed) * 0.2 - gain.dot(fore) * 0.026;
                let roll = -(flat.dot(right) / air.slide) * 0.2 - gain.dot(right) * 0.02 + turning * 0.13 * (self.speed / spec.speed).max(0.0);
                let k = 1.0 - (-dt * 3.6).exp();
                self.nose += (Vec2::new(pitch, roll).clamp(Vec2::splat(-0.5), Vec2::splat(0.5)) * free - self.nose) * k;
            }
        }

        // The edges of the world.
        let edge = if air.jet { half + 60.0 } else { half - 16.0 };
        for axis in [0, 2] {
            if self.pos[axis].abs() > edge && self.pos[axis] * self.vel[axis] > 0.0 {
                self.vel[axis] = 0.0;
            }
        }

        let to = self.pos + self.vel * dt;
        if !to.is_finite() {
            (self.vel, self.speed) = (Vec3::ZERO, 0.0);
            return;
        }
        let stuck = self.strikes(statics, others, &air, self.pos);
        if !stuck && self.strikes(statics, others, &air, to) {
            // Into something: what is left of the way round it, and the bump.
            let hard = self.vel.length();
            let slide = [Vec3::new(to.x, self.pos.y, self.pos.z), Vec3::new(self.pos.x, self.pos.y, to.z), Vec3::new(self.pos.x, to.y, self.pos.z)].into_iter().filter(|p| !self.strikes(statics, others, &air, *p)).max_by(|a, b| a.distance_squared(self.pos).total_cmp(&b.distance_squared(self.pos)));
            let kept = slide.map_or(Vec3::ZERO, |p| (p - self.pos) / dt);
            let lost = (self.vel - kept).length();
            self.crash += bump(lost, hard, air.jet);
            self.pos = slide.unwrap_or(self.pos);
            self.vel = kept * 0.8 - (self.vel - kept) * 0.25;
            self.speed = if air.jet { self.speed * 0.4 } else { self.vel.dot(ahead(self.yaw)) };
        } else {
            let was = self.pos.y;
            self.pos = to;
            if stuck {
                // Something has come down on it, or it has turned into something: up and out,
                // and never deeper in.
                self.vel.y = self.vel.y.max(0.0);
                self.pos.y = to.y.max(was) + 2.0 * dt;
            }
        }

        let base = ground(self.pos);
        if self.pos.y <= base {
            self.pos.y = base;
            let (down, along) = (-self.vel.y, self.vel.xz().length());
            // How it comes down: on its feet, slowly, or not.
            let upright = self.nose.y.abs() < 0.45;
            let hurt = (down - 6.5).max(0.0) * 75.0 + (along - if air.jet { 20.0 } else { 13.0 }).max(0.0) * if air.jet { 60.0 } else { 14.0 };
            self.crash += if upright { hurt } else { hurt + 60.0 };
            let landing = stick.is_none_or(|s| s.lift <= 0.0) || self.hp <= 0.0;
            self.vel.y = 0.0;
            if landing && (along < 6.0 || self.hp <= 0.0 || stick.is_none()) {
                self.aloft = false;
                self.vel = Vec3::ZERO;
                self.speed = 0.0;
                self.fall = 0.0;
            } else {
                self.vel.x *= 1.0 - 1.4 * dt;
                self.vel.z *= 1.0 - 1.4 * dt;
                self.vel.y = 1.5;
            }
        }
    }

    fn fly_jet(&mut self, s: Stick, air: &Air, height: f32, (half, ceiling): (f32, f32), dt: f32) {
        let spec = self.spec();
        // Out past the edge it is brought round, whatever the pilot wants.
        let out = self.pos.xz().abs().max_element() > half + OVERSHOOT && self.pos.xz().dot(ahead(self.yaw).xz()) > 0.0;
        let look = if out { (self.pos.x).atan2(self.pos.z) } else { s.yaw };
        let wings = ((self.speed - STALL * 0.6) / (STALL * 0.6)).clamp(0.0, 1.0);
        let turning = (wrap(look - self.yaw) * 2.6).clamp(-spec.turn, spec.turn) * (0.8 + 0.2 * wings);
        self.yaw = (self.yaw + turning * dt).rem_euclid(std::f32::consts::TAU);
        let above = self.pos.y > ceiling;
        let pitch = if above { s.pitch.min(-0.1) } else { s.pitch.clamp(-1.1, 0.9) };
        let tilt = ((pitch * wings - self.nose.x) * 3.0).clamp(-1.0, 1.0);
        self.nose.x += tilt * dt;
        let roll = turning * 0.95 * wings - s.side * 0.2 * (1.0 - wings);
        self.nose.y += (roll.clamp(-1.15, 1.15) - self.nose.y) * (1.0 - (-dt * 4.0).exp());
        let wanted = if height < 2.5 && wings == 0.0 {
            0.0
        } else if s.throttle > 0.1 {
            spec.speed
        } else if s.throttle < -0.1 {
            0.0
        } else if self.speed > STALL {
            CRUISE
        } else {
            self.speed * 0.5
        };
        self.speed += (wanted - self.speed).clamp(-spec.accel * 0.9 * dt, spec.accel * dt);
        // Climbing costs speed, diving gives some.
        self.speed = (self.speed - self.nose.x.sin() * 7.0 * wings * dt).max(0.0);
        // The nozzles: up and down, sideways, and off the ground without being asked.
        let rise = if s.lift == 0.0 && s.throttle > 0.1 && height < 9.0 { 0.6 } else if above { s.lift.min(-0.2) } else { s.lift };
        let rise = if rise < 0.0 { (rise * air.climb).max(-(height * 1.0 + 1.6)) } else { rise * air.climb };
        let along = Quat::from_euler(EulerRot::YXZ, self.yaw, self.nose.x, 0.0) * Vec3::NEG_Z;
        let right = Vec3::new(self.yaw.cos(), 0.0, -self.yaw.sin());
        let hang = 1.0 - wings;
        let goal = along * self.speed + right * s.side * air.slide * hang * (height / 2.0).min(1.0) + Vec3::Y * rise * hang;
        self.vel += (goal - self.vel) * (1.0 - (-dt * (2.6 + 5.0 * wings)).exp());
    }

    /// The jet is being turned back to the field.
    pub fn turned_back(&self, map: &GameMap) -> bool {
        self.kind == Kind::Jet && self.pos.xz().abs().max_element() > map.recipe.half_extent + OVERSHOOT
    }
}

/// What running into something does.
fn bump(lost: f32, hard: f32, jet: bool) -> f32 {
    if jet && hard > STALL { 4000.0 } else { (lost - 4.0).max(0.0).powf(1.35) * 9.0 }
}

/// Where a fixed gun points: with the nose, but a helicopter's are on mounts that follow the
/// pilot's eyes some way up and down.
pub fn fixed_aim(kind: Kind, yaw: f32, nose: Vec2, look: f32) -> (f32, f32) {
    (yaw, if kind == Kind::Jet { nose.x } else { look.clamp(nose.x - 0.6, nose.x + 0.35) })
}

/// How it sits in the air.
pub fn attitude(yaw: f32, nose: Vec2) -> Quat {
    Quat::from_euler(EulerRot::YXZ, yaw, nose.x, nose.y)
}

/// The highest thing (land or built) within a few metres of `p`.
pub fn skyline(map: &GameMap, statics: &StaticWorld, p: Vec2) -> f32 {
    [Vec2::ZERO, Vec2::new(4.0, 4.0), Vec2::new(-4.0, 4.0), Vec2::new(4.0, -4.0), Vec2::new(-4.0, -4.0)].into_iter().map(|d| p + d).map(|q| map.height(q.x, q.y).max(statics.support(q.x, q.y, 500.0))).fold(map.water, f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::war::{crew::Pilot, pilots};
    use oz_core::worldgen::{Biome, Layout, Weather, WorldRecipe};
    use std::{cell::Cell, sync::OnceLock};

    const DT: f32 = 1.0 / 30.0;
    const FLYERS: [Kind; 4] = [Kind::Scout, Kind::Gunship, Kind::Transport, Kind::Jet];

    thread_local! {
        /// Which of [`Layout::WAR`] this test flies over.
        static OVER: Cell<usize> = const { Cell::new(0) };
    }

    fn field() -> &'static (GameMap, StaticWorld) {
        static FIELDS: [OnceLock<(GameMap, StaticWorld)>; Layout::WAR.len()] = [const { OnceLock::new() }; Layout::WAR.len()];
        let over = OVER.get();
        FIELDS[over].get_or_init(|| {
            let map = GameMap::generate(WorldRecipe::war(Layout::WAR[over], Biome::IronShoals, Weather::Clear));
            let statics = map.statics();
            (map, statics)
        })
    }

    /// One of these, on its own pad.
    fn parked(kind: Kind, team: u8) -> Vehicle {
        let (map, _) = field();
        let pad = map.war.as_ref().unwrap().pads.iter().find(|p| Kind::from(p.kind) == kind && p.team == team).expect("every side has one");
        Vehicle::new(3, kind, team, map.ground(pad.at.x, pad.at.y), pad.yaw)
    }

    fn fly(v: &mut Vehicle, secs: f32, mut stick: impl FnMut(&Vehicle, f32) -> Option<Stick>) {
        let (map, statics) = field();
        for n in 0..(secs / DT) as usize {
            let s = stick(v, n as f32 * DT);
            v.fly(map, statics, &[], s, DT);
            v.hp -= std::mem::take(&mut v.crash);
            assert!(v.pos.is_finite() && v.vel.is_finite(), "{v:?}");
        }
    }

    #[test]
    fn every_aircraft_goes_up_hovers_and_comes_down_whole() {
        for team in [0, 1] {
            for kind in FLYERS {
                let mut v = parked(kind, team);
                let (start, full, yaw) = (v.pos, v.hp, v.yaw);
                fly(&mut v, 7.0, |v, _| Some(Stick { lift: 1.0, yaw: v.yaw, ..default() }));
                let up = v.pos.y - start.y;
                assert!(v.aloft && up > 25.0, "{kind:?} only got {up:.1} m up");
                fly(&mut v, 4.0, |v, _| Some(Stick { yaw: v.yaw, ..default() }));
                let at = v.pos;
                fly(&mut v, 2.0, |v, _| Some(Stick { yaw: v.yaw, ..default() }));
                assert!(at.distance(v.pos) < 0.3 && at.xz().distance(start.xz()) < 0.5, "{kind:?} drifts: {}", v.pos - at);
                fly(&mut v, 16.0, |_, _| Some(Stick { lift: -1.0, yaw, ..default() }));
                eprintln!("{kind:?}: {up:.0} m in 7 s, back down {:.2} from where it stood", v.pos.distance(start));
                assert!(!v.aloft && v.pos.distance(start) < 0.6, "{kind:?} did not land: {v:?}");
                assert_eq!(v.hp, full, "{kind:?} hurt itself landing");
            }
        }
    }

    #[test]
    fn they_go_where_the_nose_points() {
        for kind in FLYERS {
            let mut v = parked(kind, 0);
            fly(&mut v, 8.0, |v, _| Some(Stick { lift: 1.0, yaw: v.yaw, ..default() }));
            // Turned to the north, full ahead.
            let from = v.pos;
            fly(&mut v, 6.0, |_, _| Some(Stick { throttle: 1.0, yaw: 0.0, ..default() }));
            let went = v.pos - from;
            eprintln!("{kind:?}: {went:.0}, {:.0} m/s, nose {:.2}", v.vel.length(), v.nose);
            assert!(went.z < -60.0, "{kind:?} went {went}");
            assert!(v.vel.length() > v.spec().speed * 0.85, "{kind:?} makes {} of {}", v.vel.length(), v.spec().speed);
            if kind == Kind::Jet {
                // It climbs with its nose, and stands on its nozzles again when slowed down.
                let high = v.pos.y;
                fly(&mut v, 1.5, |_, _| Some(Stick { throttle: 1.0, yaw: 0.0, pitch: 0.6, ..default() }));
                assert!(v.pos.y > high + 25.0, "climbed {}", v.pos.y - high);
                fly(&mut v, 7.0, |_, _| Some(Stick { throttle: -1.0, yaw: 0.0, ..default() }));
                assert!(v.vel.length() < 2.0 && v.aloft, "still doing {}", v.vel.length());
            } else {
                assert!(v.nose.x < -0.1, "{kind:?} does not put its nose down");
                let from = v.pos;
                fly(&mut v, 5.0, |v, _| Some(Stick { side: 1.0, yaw: v.yaw, ..default() }));
                assert!((v.pos - from).x > 15.0, "{kind:?} slides {}", v.pos - from);
            }
        }
    }

    #[test]
    fn hitting_things_hurts_by_how_hard() {
        let (map, statics) = field();
        for kind in FLYERS {
            // Nobody at the stick, sixty metres up.
            let mut v = parked(kind, 0);
            v.pos.y += 60.0;
            v.aloft = true;
            fly(&mut v, 12.0, |_, _| None);
            assert!(!v.aloft && v.hp < v.spec().hp * 0.8, "{kind:?} came down like a leaf: {} hp, {v:?}", v.hp);
            if kind == Kind::Jet {
                assert!(v.hp <= 0.0);
            }
            // Into their own watchtower.
            let yaw = std::f32::consts::FRAC_PI_2;
            let mut v = parked(kind, 0);
            let mut hit = 0.0f32;
            v.pos = Vec3::new(-190.0, map.height(-232.0, -40.0) + 4.0, -40.0);
            v.yaw = yaw;
            v.aloft = true;
            v.power = 1.0;
            for _ in 0..(8.0 / DT) as usize {
                v.fly(map, statics, &[], Some(Stick { throttle: 1.0, yaw, ..default() }), DT);
                hit = hit.max(std::mem::take(&mut v.crash));
            }
            eprintln!("{kind:?}: worst bump {hit:.0}");
            assert!(hit > 60.0, "{kind:?} flew through the tower");
        }
    }

    /// Whatever anybody does with the stick: never through anything, under anything or out of
    /// the world.
    #[test]
    fn wild_flying_never_breaks_out() {
        let (map, statics) = field();
        let mut rng = oz_core::rng::Rng::new(77);
        for round in 0..40 {
            let kind = FLYERS[round % 4];
            let air = kind.spec().air.unwrap();
            let mut v = parked(kind, (round / 4 % 2) as u8);
            v.power = 1.0;
            let mut stick = Stick::default();
            for n in 0..(60.0 / DT) as usize {
                if n % 40 == 0 {
                    let pick = |rng: &mut oz_core::rng::Rng| [-1.0, 0.0, 1.0][rng.below(3)];
                    stick = Stick { throttle: pick(&mut rng), side: pick(&mut rng), lift: [-1.0, 0.0, 1.0, 1.0][rng.below(4)], yaw: rng.range(0.0, std::f32::consts::TAU), pitch: rng.range(-0.9, 0.7) };
                }
                let was = v.pos;
                v.fly(map, statics, &[], (!rng.chance(0.002)).then_some(stick), DT);
                let half = map.recipe.half_extent + if air.jet { 61.0 } else { 0.0 };
                assert!(v.pos.x.abs() < half && v.pos.z.abs() < half && v.pos.y < ceiling(&field().0) + 25.0, "{kind:?} out at {}", v.pos);
                assert!(v.pos.y >= map.height(v.pos.x, v.pos.z) - 0.05, "{kind:?} underground at {}", v.pos);
                assert!(v.pos.distance(was) < if air.jet { 7.0 } else { 3.0 }, "{kind:?} jumped {}", v.pos.distance(was));
                let inside = v.strikes(statics, &[], &air, v.pos);
                assert!(!inside || v.pos.y > was.y || !v.aloft, "{kind:?} inside something at {}", v.pos);
            }
        }
    }

    /// The bots' own pilots, given an objective: they get there, work it, and do not fly into
    /// things.
    #[test]
    fn bots_can_fly() {
        fly_everywhere(75.0);
    }

    #[test]
    fn bots_can_fly_over_the_coast() {
        OVER.set(1);
        fly_everywhere(130.0);
    }

    fn fly_everywhere(secs: f32) {
        let (map, statics) = field();
        let war = map.war.as_ref().unwrap();
        let mut worst = String::new();
        for kind in FLYERS {
            for team in [0, 1u8] {
                let mut state = crate::state::MatchState::default();
                state.obj.points = war.points.iter().map(|(_, p)| crate::objective::Point::new(map.ground(p.x, p.y))).collect();
                let mut rng = crate::state::SimRng(oz_core::rng::Rng::new(9 + u64::from(team)));
                for goal in 0..war.points.len() {
                    let mut v = parked(kind, team);
                    v.seats[0] = 200;
                    if kind == Kind::Transport {
                        v.seats[3] = 201;
                    }
                    let at = state.obj.points[goal].at;
                    let mut pilot = Pilot::default();
                    (pilot.goal, pilot.waited) = (Some(goal), 99.0);
                    let mut input = crate::player::PlayerInput { yaw: v.yaw, ..default() };
                    let (mut near, mut hurt, mut runs, mut was_near, mut down) = (f32::MAX, 0.0, 0, false, false);
                    for n in 0..(secs / DT) as usize {
                        pilot.think = 9.0;
                        input.buttons = 0;
                        input.movement = Vec2::ZERO;
                        pilots::fly((map, statics), &v, team, &mut input, &mut pilot, &state, &mut rng, None, n as f32 * DT, DT);
                        v.fly(map, statics, &[], Some(Stick::from_input(&input)), DT);
                        if v.crash > 0.0 && std::env::var("FLY_DEBUG").is_ok() {
                            eprintln!("  {kind:?} hits at {:.0} going {:.0}, t {:.1}, away {}, spot {:?}", v.pos, v.vel, n as f32 * DT, pilot.away, pilot.spot);
                        }
                        hurt += std::mem::take(&mut v.crash);
                        let d = v.pos.xz().distance(at.xz());
                        near = near.min(d);
                        if d < 70.0 && !was_near {
                            runs += 1;
                        }
                        was_near = d < 70.0 || was_near && d < 110.0;
                        if !v.aloft && n > 300 && v.home.unwrap().0.distance(v.pos) > 30.0 {
                            down = true;
                            v.seats[3] = crate::war::vehicle::EMPTY;
                        }
                    }
                    let line = format!("{kind:?} {team} -> {}: nearest {near:.0}, {runs} times, hurt {hurt:.0}, landed {down}", war.points[goal].0);
                    eprintln!("{line}");
                    if near > 70.0 || hurt > v.spec().hp * 0.3 || kind == Kind::Transport && !down || kind == Kind::Jet && runs < 2 {
                        worst = line;
                    }
                }
            }
        }
        assert!(worst.is_empty(), "{worst}");
    }
}
