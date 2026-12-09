//! A small CPU particle system: data-driven emitters, a fixed-capacity pool, and nothing
//! engine-specific, so it runs (and is tested) without a renderer. The client draws the pool
//! as camera-facing quads in two batched meshes (glowing and plain); see
//! `oz_client::particles`.
//!
//! An [`Emitter`] describes one kind of puff (sparks, flame, smoke, acid, dust...): how many,
//! how fast and which way, how long they live, how big and what colour at birth and at death,
//! gravity and drag. [`Particles::burst`] spawns a burst of one at a point, aimed along a
//! direction; [`Particles::step`] moves everything on.

use glam::Vec3;

/// How a particle is blended when drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blend {
    /// Adds light: sparks, fire, beams, energy.
    Glow,
    /// Covers what is behind it: smoke, dust, goo.
    Plain,
}

/// One kind of particle burst.
#[derive(Clone, Copy, Debug)]
pub struct Emitter {
    /// Particles per burst (min, max).
    pub count: (u16, u16),
    /// Launch speed in m/s (min, max).
    pub speed: (f32, f32),
    /// Half-angle of the launch cone round the burst direction, in radians (PI = all round).
    pub cone: f32,
    /// Spawn anywhere within this radius of the burst point.
    pub spread: f32,
    /// Seconds (min, max).
    pub life: (f32, f32),
    /// Quad size in metres at birth and at death.
    pub size: (f32, f32),
    /// Linear RGBA at birth and at death (glow colours can go past 1).
    pub color: ([f32; 4], [f32; 4]),
    /// Acceleration along +Y in m/s² (negative falls, positive rises).
    pub gravity: f32,
    /// Fraction of speed lost per second.
    pub drag: f32,
    /// Bounce off the floor (`floor` passed to [`Particles::burst`]) instead of sinking.
    pub bounce: bool,
    pub blend: Blend,
    /// Fraction of its life spent fading in from clear (0: born at full strength).
    pub fade_in: f32,
}

/// One live particle.
#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub pos: Vec3,
    pub vel: Vec3,
    pub age: f32,
    pub life: f32,
    pub size: (f32, f32),
    pub color: ([f32; 4], [f32; 4]),
    pub gravity: f32,
    pub drag: f32,
    pub floor: Option<f32>,
    pub blend: Blend,
    pub fade_in: f32,
    /// A per-particle random in 0..1 (for spin and flicker).
    pub seed: f32,
}

impl Particle {
    /// 0 at birth, 1 at death.
    pub fn t(&self) -> f32 {
        (self.age / self.life.max(1e-4)).clamp(0.0, 1.0)
    }

    pub fn size_now(&self) -> f32 {
        let t = self.t();
        self.size.0 + (self.size.1 - self.size.0) * t
    }

    pub fn color_now(&self) -> [f32; 4] {
        let t = self.t();
        let (a, b) = self.color;
        let fade = if self.fade_in > 0.0 { (t / self.fade_in).min(1.0) } else { 1.0 };
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, (a[3] + (b[3] - a[3]) * t) * fade]
    }
}

/// The pool. Oldest particles give way when it is full.
pub struct Particles {
    pub live: Vec<Particle>,
    pub capacity: usize,
    state: u32,
}

impl Particles {
    pub fn new(capacity: usize) -> Self {
        Self { live: Vec::with_capacity(capacity), capacity, state: 0x9e37_79b9 }
    }

    fn rand(&mut self) -> f32 {
        // xorshift32: cheap, and good enough for sparks.
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }

    fn range(&mut self, (lo, hi): (f32, f32)) -> f32 {
        lo + (hi - lo) * self.rand()
    }

    /// A random unit vector within `cone` radians of `dir`.
    fn in_cone(&mut self, dir: Vec3, cone: f32) -> Vec3 {
        let dir = dir.try_normalize().unwrap_or(Vec3::Y);
        let cos = 1.0 - (1.0 - cone.min(std::f32::consts::PI).cos()) * self.rand();
        let sin = (1.0 - cos * cos).max(0.0).sqrt();
        let phi = self.rand() * std::f32::consts::TAU;
        let (u, v) = dir.any_orthonormal_pair();
        (dir * cos + (u * phi.cos() + v * phi.sin()) * sin).normalize_or(dir)
    }

    /// Spawns one burst of `emitter` at `at`, aimed along `dir`, scaled by `scale` (count and
    /// size). `floor`: a height to bounce on (or sink into) if the emitter bounces.
    pub fn burst(&mut self, emitter: &Emitter, at: Vec3, dir: Vec3, scale: f32, floor: Option<f32>) {
        let n = self.range((emitter.count.0 as f32, emitter.count.1 as f32 + 0.999)) * scale.max(0.05);
        for _ in 0..(n as usize).max(1) {
            let spawn = at + self.in_cone(Vec3::Y, std::f32::consts::PI) * emitter.spread * self.rand();
            let vel = self.in_cone(dir, emitter.cone) * self.range(emitter.speed);
            let particle = Particle {
                pos: spawn,
                vel,
                age: 0.0,
                life: self.range(emitter.life),
                size: (emitter.size.0 * scale.sqrt().max(0.3), emitter.size.1 * scale.sqrt().max(0.3)),
                color: emitter.color,
                gravity: emitter.gravity,
                drag: emitter.drag,
                floor: if emitter.bounce { floor } else { None },
                blend: emitter.blend,
                fade_in: emitter.fade_in,
                seed: self.rand(),
            };
            if self.live.len() >= self.capacity {
                // Replace the oldest-looking slot rather than grow.
                let slot = (self.rand() * self.live.len() as f32) as usize % self.live.len().max(1);
                if let Some(old) = self.live.get_mut(slot) {
                    *old = particle;
                }
            } else {
                self.live.push(particle);
            }
        }
    }

    /// Spawns particles along a line (a beam, a trail): `per_metre` bursts' worth.
    pub fn line(&mut self, emitter: &Emitter, from: Vec3, to: Vec3, per_metre: f32) {
        let length = from.distance(to);
        let steps = (length * per_metre).ceil().clamp(1.0, 200.0) as usize;
        let dir = (to - from).normalize_or(Vec3::Y);
        for i in 0..steps {
            let at = from.lerp(to, (i as f32 + self.rand()) / steps as f32);
            self.burst(emitter, at, dir, 0.3, None);
        }
    }

    /// Moves everything on by `dt` seconds and drops the dead.
    pub fn step(&mut self, dt: f32) {
        for p in &mut self.live {
            p.age += dt;
            p.vel.y += p.gravity * dt;
            p.vel *= (1.0 - p.drag * dt).max(0.0);
            p.pos += p.vel * dt;
            if let Some(floor) = p.floor
                && p.pos.y < floor
            {
                p.pos.y = floor;
                if p.vel.y < 0.0 {
                    p.vel.y = -p.vel.y * 0.35;
                    p.vel.x *= 0.6;
                    p.vel.z *= 0.6;
                }
            }
        }
        self.live.retain(|p| p.age < p.life);
    }
}

/// Ready-made emitters.
pub mod preset {
    use super::{Blend, Emitter};
    use std::f32::consts::PI;

    const fn glow(count: (u16, u16), speed: (f32, f32), cone: f32, life: (f32, f32), size: (f32, f32), born: [f32; 4], dies: [f32; 4], gravity: f32, drag: f32) -> Emitter {
        Emitter { count, speed, cone, spread: 0.05, life, size, color: (born, dies), gravity, drag, bounce: false, blend: Blend::Glow, fade_in: 0.0 }
    }

    /// Hot metal sparks that arc down and bounce.
    pub const SPARKS: Emitter = Emitter { bounce: true, ..glow((10, 16), (3.0, 9.0), 0.9, (0.25, 0.6), (0.06, 0.02), [6.0, 3.2, 1.0, 1.0], [2.0, 0.4, 0.05, 0.0], -14.0, 0.6) };
    /// A small puff of sparks where a bullet hits a wall.
    pub const IMPACT: Emitter = Emitter { bounce: true, ..glow((4, 7), (2.0, 6.0), 0.8, (0.12, 0.3), (0.05, 0.015), [5.0, 3.5, 1.5, 1.0], [1.5, 0.5, 0.1, 0.0], -12.0, 0.5) };
    /// Rolling fire at the heart of an explosion.
    pub const FIREBALL: Emitter = Emitter { spread: 0.4, ..glow((22, 30), (1.5, 6.5), PI, (0.35, 0.8), (0.9, 1.6), [5.0, 2.4, 0.6, 0.9], [0.8, 0.15, 0.03, 0.0], 2.5, 2.4) };
    /// Embers thrown out of an explosion or a fire.
    pub const EMBERS: Emitter = Emitter { bounce: true, ..glow((12, 20), (2.0, 7.5), PI * 0.6, (0.8, 1.8), (0.07, 0.03), [5.0, 2.2, 0.5, 1.0], [1.4, 0.3, 0.05, 0.0], -6.0, 0.4) };
    /// A brazier's flame: short tongues licking up.
    pub const FLAME: Emitter = Emitter { spread: 0.2, ..glow((3, 5), (0.7, 1.6), 0.3, (0.35, 0.75), (0.6, 0.12), [4.0, 1.9, 0.45, 0.9], [1.4, 0.25, 0.03, 0.0], 1.8, 1.0) };
    /// Electric crackle (arc chains, volt bursts, tesla weapons).
    pub const ZAP: Emitter = glow((6, 10), (2.0, 7.0), PI, (0.08, 0.22), (0.09, 0.02), [1.4, 3.0, 6.0, 1.0], [0.4, 0.8, 3.0, 0.0], 0.0, 4.0);
    /// Shed along a laser beam.
    pub const BEAM: Emitter = glow((1, 2), (0.1, 0.6), PI, (0.12, 0.3), (0.12, 0.02), [6.0, 1.2, 0.8, 0.9], [2.0, 0.2, 0.1, 0.0], 0.4, 2.0);
    /// Solar motes for the sun staff.
    pub const SOLAR: Emitter = glow((1, 2), (0.2, 1.0), PI, (0.25, 0.55), (0.16, 0.03), [6.0, 4.5, 1.5, 0.9], [2.5, 1.0, 0.2, 0.0], 0.8, 1.6);
    /// Violet plasma (graviton orbs, reforged shots).
    pub const PLASMA: Emitter = glow((14, 22), (1.0, 5.0), PI, (0.3, 0.7), (0.3, 0.05), [3.0, 1.0, 5.5, 0.9], [0.8, 0.2, 2.0, 0.0], 0.0, 2.5);
    /// Glowing green acid droplets.
    pub const ACID: Emitter = Emitter { bounce: true, ..glow((14, 22), (1.5, 5.0), 1.2, (0.4, 0.9), (0.12, 0.05), [1.0, 4.0, 0.6, 1.0], [0.2, 1.0, 0.1, 0.0], -11.0, 0.5) };
    /// Smoke rising off a blast.
    pub const SMOKE: Emitter = Emitter {
        count: (8, 12),
        speed: (0.4, 2.0),
        cone: PI * 0.5,
        spread: 0.5,
        life: (1.4, 2.6),
        size: (0.8, 2.6),
        color: ([0.09, 0.08, 0.075, 0.55], [0.05, 0.05, 0.05, 0.0]),
        gravity: 1.1,
        drag: 1.2,
        bounce: false,
        blend: Blend::Plain,
        fade_in: 0.0,
    };
    /// Scrap, oil and grit thrown off a husk as it comes apart.
    pub const SCRAP: Emitter = Emitter {
        count: (10, 16),
        speed: (1.5, 5.5),
        cone: 1.2,
        spread: 0.25,
        life: (0.5, 1.1),
        size: (0.09, 0.05),
        color: ([0.06, 0.05, 0.05, 1.0], [0.03, 0.03, 0.03, 0.0]),
        gravity: -13.0,
        drag: 0.4,
        bounce: true,
        blend: Blend::Plain,
        fade_in: 0.0,
    };
    /// A bank of low ground mist: huge, faint, slow, fading in and out.
    pub const MIST: Emitter = Emitter {
        count: (1, 1),
        speed: (0.05, 0.3),
        cone: PI,
        spread: 0.0,
        life: (8.0, 13.0),
        size: (5.0, 8.5),
        color: ([0.5, 0.45, 0.42, 0.14], [0.5, 0.45, 0.42, 0.0]),
        gravity: 0.0,
        drag: 0.0,
        bounce: false,
        blend: Blend::Plain,
        fade_in: 0.35,
    };
    /// Dust kicked up off the floor (landings, pounces, rubble).
    pub const DUST: Emitter = Emitter {
        count: (6, 10),
        speed: (0.5, 2.0),
        cone: 1.3,
        spread: 0.3,
        life: (0.7, 1.4),
        size: (0.3, 1.0),
        color: ([0.42, 0.36, 0.28, 0.4], [0.3, 0.27, 0.22, 0.0]),
        gravity: 0.3,
        drag: 2.0,
        bounce: false,
        blend: Blend::Plain,
        fade_in: 0.0,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bursts_live_move_and_die() {
        let mut p = Particles::new(500);
        p.burst(&preset::SPARKS, Vec3::new(0.0, 1.0, 0.0), Vec3::Y, 1.0, Some(0.0));
        let n = p.live.len();
        assert!((10..=16).contains(&n), "{n} sparks");
        let start: Vec<Vec3> = p.live.iter().map(|q| q.pos).collect();
        p.step(0.05);
        assert!(p.live.iter().zip(&start).any(|(q, s)| q.pos.distance(*s) > 0.01), "they move");
        for _ in 0..60 {
            p.step(0.05);
            assert!(p.live.iter().all(|q| q.pos.y >= -1e-4), "sparks bounce, never sink");
        }
        assert!(p.live.is_empty(), "and burn out");
    }

    #[test]
    fn the_pool_never_grows_past_capacity() {
        let mut p = Particles::new(64);
        for _ in 0..40 {
            p.burst(&preset::FIREBALL, Vec3::ZERO, Vec3::Y, 1.0, None);
        }
        assert_eq!(p.live.len(), 64);
    }

    #[test]
    fn launch_stays_in_the_cone() {
        let mut p = Particles::new(1000);
        let narrow = Emitter { cone: 0.2, count: (200, 200), ..preset::IMPACT };
        p.burst(&narrow, Vec3::ZERO, Vec3::X, 1.0, None);
        assert!(p.live.iter().all(|q| q.vel.normalize().dot(Vec3::X) > 0.2f32.cos() - 1e-3));
    }

    #[test]
    fn colours_and_sizes_blend_birth_to_death() {
        let mut p = Particles::new(8);
        p.burst(&Emitter { count: (1, 1), ..preset::SMOKE }, Vec3::ZERO, Vec3::Y, 1.0, None);
        let q = &mut p.live[0];
        let (born, dies) = (q.color_now(), q.size_now());
        q.age = q.life;
        assert!(q.color_now()[3] < born[3] && q.size_now() > dies);
    }
}
