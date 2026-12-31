//! Somebody who plays by themselves, for whoever looks for what is wrong. `COLDSTART_BOT=<number>` lets one
//! go on once `COLDSTART_KEYS` are through, with the buttons and the mouse and nothing else: it walks, opens,
//! takes, shoots, looks into pages, and turns round where it gets no further. The number is its luck.
//! What it thinks strange it says in the log, with the picture it happened in.

use super::Play;
use crate::sim::{body::{Hand, WIDE, toward}, foe::Foe};
use bevy::prelude::*;
use oz_core::rng::Rng;
use oz_input::hands::{Bind, Devices};
use std::f32::consts::{PI, TAU};

/// Metres at which it shoots, and radians it may be off by when it does.
const SHOOTS: f32 = 24.0;
const NEAR_ENOUGH: f32 = 0.05;
/// How much of the way to where it wants to look it turns in a picture.
const TURNS: f32 = 0.16;
/// Pictures after which it asks itself whether it got anywhere, and how far it should have.
const ASKS: u32 = 30;
const ANYWHERE: f32 = 0.6;
/// Pictures it looks into a page for.
const READS: u32 = 45;
/// Metres one cannot have come in a single picture on foot.
const LEAPT: f32 = 1.2;

pub struct Bot { rng: Rng, n: u32, yaw: f32, from: Vec3, last: Vec3, page: u32, busy: u32, held: Vec<(Bind, u32)>, inside: u32 }

impl Bot {
    pub fn called() -> Option<Self> {
        let luck = std::env::var("COLDSTART_BOT").ok()?.parse().ok()?;
        Some(Self { rng: Rng::new(luck), n: 0, yaw: 0.0, from: Vec3::ZERO, last: Vec3::ZERO, page: 0, busy: 0, held: Vec::new(), inside: 0 })
    }

    fn holds(&mut self, name: &str, long: u32) {
        if let Some(b) = Bind::parse(name) && !self.held.iter().any(|h| h.0 == b) { self.held.push((b, long + 1)) }
    }

    /// One picture of playing.
    pub fn plays(&mut self, d: &mut Devices, play: &Play) {
        self.n += 1;
        let Some(g) = play.game.as_ref().filter(|_| play.on) else { return };
        // What is held goes on being held.
        for (b, left) in &mut self.held {
            *left -= 1;
            if *left == 0 { d.release(*b) } else { d.hold(*b) }
        }
        self.held.retain(|h| h.1 > 0);
        let before = self.held.len();
        self.decides(d, play, g);
        for (b, _) in &self.held[before.min(self.held.len())..] { d.press(*b) }
        self.watches(g);
    }

    fn decides(&mut self, d: &mut Devices, play: &Play, g: &crate::sim::Game) {
        let h = &g.hero;
        if play.pages_open() {
            self.page += 1;
            if self.page == READS / 2 { d.nav.step = Some(oz_input::hands::Direction::Down) }
            if self.page.is_multiple_of(READS) { self.holds("ESC", 1) }
            return;
        }
        self.page = 0;
        if self.from == Vec3::ZERO { (self.from, self.last, self.yaw) = (h.at, h.at, h.yaw) }
        let eye = h.at + Vec3::Y * 1.62;
        let foe: Option<&Foe> = g.foes.iter().filter(|f| f.alive() && f.wild() && f.at.distance(h.at) < SHOOTS && g.places.sees(eye, f.middle())).min_by(|a, b| a.at.distance(h.at).total_cmp(&b.at.distance(h.at)));
        let (mut yaw, mut pitch) = (self.yaw, (self.n as f32 * 0.021).sin() * 0.16 - 0.04);
        if let Some(f) = foe {
            let to = f.middle() - eye;
            (yaw, pitch) = (toward(Vec2::new(to.x, to.z)), to.y.atan2(to.x.hypot(to.z)));
        }
        let off = Vec2::new((yaw - play.look.x + PI).rem_euclid(TAU) - PI, pitch - play.look.y);
        // The mouse goes the other way round, across.
        d.mouse += Vec2::new(-off.x, -off.y) * TURNS / super::MOUSE;
        if foe.is_some() && off.length() < NEAR_ENOUGH + 0.05 {
            match h.life.hand {
                Hand::Gun(_) if self.n.is_multiple_of(7) => self.holds("MOUSE1", 2),
                Hand::Blade if self.n % 14 == 0 => self.holds("MOUSE1", 3),
                _ => {}
            }
        }
        let near = foe.is_some_and(|f| f.at.distance(h.at) < 6.0);
        self.holds(if near { "S" } else { "W" }, 1);
        if self.n % 200 < 70 && foe.is_none() { self.holds("LSHIFT", 1) }
        self.busy = self.busy.saturating_sub(1);
        if self.busy == 0 && foe.is_none() && g.prompt().is_some() { self.holds("E", 2); self.busy = 60 }
        if self.rng.chance(0.004) { self.holds("SPACE", 2) }
        if self.rng.chance(0.003) { self.holds("R", 2) }
        if self.rng.chance(0.0015) { self.holds("Q", 2) }
        if self.rng.chance(0.0015) { self.holds("F", 2) }
        if self.rng.chance(0.001) { let page = if self.rng.chance(0.5) { "TAB" } else { "M" }; self.holds(page, 2) }
        if self.n % ASKS == 0 {
            if h.at.distance(self.from) < ANYWHERE && h.seat.is_none() { self.yaw += self.rng.range(1.2, 2.6) * if self.rng.chance(0.5) { 1.0 } else { -1.0 }; self.holds("SPACE", 2) } else { self.yaw += self.rng.range(-0.18, 0.18) }
            self.from = h.at;
        }
    }

    /// Says what should not be.
    fn watches(&mut self, g: &crate::sim::Game) {
        let h = &g.hero;
        let n = self.n;
        if n % 60 == 0 { info!("BOT {n}: at {:.1}, {:.0} left, {} of them about, in {:?}", h.at, h.life.health, g.foes.len(), h.life.hand) }
        if self.last != Vec3::ZERO && h.seat.is_none() && h.rides.is_none() {
            if h.at.distance(self.last) > LEAPT { warn!("BOT {n}: LEAPT from {:.2} to {:.2}", self.last, h.at) }
            if h.at.y < g.places.ground(h.at.x, h.at.z) - 0.3 { warn!("BOT {n}: UNDER the ground at {:.2}", h.at) }
            self.inside = if g.places.blocked(h.at + Vec3::Y * 0.5, WIDE - 0.02, h.tall() - 0.52).is_some() { self.inside + 1 } else { 0 };
            if self.inside == 10 { warn!("BOT {n}: INSIDE something at {:.2}", h.at) }
        }
        self.last = h.at;
        for f in g.foes.iter().filter(|f| f.alive() && f.at.distance(h.at) < 40.0) {
            if f.at.y < g.places.ground(f.at.x, f.at.z) - 0.8 && f.age > 3.0 && n % 30 == 0 { warn!("BOT {n}: {:?} under the ground at {:.2}", f.kind, f.at) }
        }
    }
}
