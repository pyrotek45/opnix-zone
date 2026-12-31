//! One-shot effects: tracers, beams, sparks, gibs and explosions.
//!
//! All particles are unit primitives sharing the palette materials, so even a
//! full burst batches into a few draw calls. A hard cap keeps worst-case
//! fights cheap.

use crate::{
    ClientSet,
    art::Art,
    hud::Notices,
    view::{ViewState, WorldCamera},
};
use bevy::{light::NotShadowCaster, prelude::*};
use oz_core::material::Material;
use oz_sim::prelude::*;

const MAX_PARTICLES: usize = 500;

/// A bullet hole left in a wall (the oldest are cleared past a cap).
#[derive(Component)]
pub struct BulletHole;

/// A loose fragment for other modules (glass, splinters, rubble): flies, falls and shrinks away.
pub fn fragment(commands: &mut Commands, art: &Art, shape: Shape, paint: Paint, at: Vec3, size: Vec3, velocity: Vec3, life: f32) {
    commands.spawn((
        MatchEntity,
        Mesh3d(art.primitive(shape)),
        MeshMaterial3d(art.paint(paint)),
        Transform::from_translation(at).with_scale(size),
        Particle { velocity, gravity: 9.8, life, initial: life, size, grow: 0.0 },
        NotShadowCaster,
    ));
}

#[derive(Component)]
pub struct Particle {
    velocity: Vec3,
    gravity: f32,
    life: f32,
    initial: f32,
    size: Vec3,
    /// Grows instead of shrinking (explosion flashes).
    grow: f32,
}

/// Who last took the local player down, for the death screen and kill-cam.
#[derive(Resource, Default)]
pub struct DeathInfo {
    pub killer: Option<u8>,
}

/// Request to play a sound. Consumed by the audio module when it is enabled.
#[derive(Message, Clone, Copy)]
pub struct PlaySfx {
    pub sfx: Sfx,
    pub at: Option<Vec3>,
    pub volume: f32,
    /// Seconds to wait before playing (casings landing, a reload's second click).
    pub delay: f32,
    /// Playback speed: above 1 is higher (hit ticks climb as a burst lands).
    pub pitch: f32,
    /// The shooter, so their recorded POV hears the report at the weapon.
    pub(crate) shooter: Option<u8>,
}

impl PlaySfx {
    pub fn new(sfx: Sfx, at: Option<Vec3>) -> Self {
        Self { sfx, at, volume: 1.0, delay: 0.0, pitch: 1.0, shooter: None }
    }

    /// A gun going off. (What has no powder in it has nothing for a suppressor to do, and is
    /// only fainter.)
    pub fn shot(voice: Voice, quiet: bool, at: Option<Vec3>) -> Self {
        match quiet {
            true if voice.powder() => Self::new(Sfx::ShotQuiet(voice), at),
            true => Self::new(Sfx::Shot(voice), at).quiet(0.3),
            false => Self::new(Sfx::Shot(voice), at),
        }
    }

    /// A non-positional interface sound.
    pub fn ui(sfx: Sfx) -> Self {
        Self::new(sfx, None)
    }

    pub fn later(self, delay: f32) -> Self {
        Self { delay, ..self }
    }

    pub fn quiet(self, volume: f32) -> Self {
        Self { volume, ..self }
    }

    pub fn pitched(self, pitch: f32) -> Self {
        Self { pitch, ..self }
    }
}

pub struct FxPlugin;

impl Plugin for FxPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<PlaySfx>()
            .init_resource::<DeathInfo>()
            .add_systems(Update, (spawn_effects.in_set(GameSounds), smoulder, dress_fire, burn_feedback, tick_particles, trim_marks, night_calls, dress_smoke, swell_smoke, churn_puffs).chain().in_set(ClientSet::Present).run_if(in_state(MatchPhase::Active)));
    }
}

#[derive(SystemSet, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct GameSounds;

struct Spawner<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    art: &'a Art,
    rng: &'a mut Rng,
    budget: usize,
}

impl Spawner<'_, '_, '_> {
    fn particle(&mut self, shape: Shape, paint: Paint, transform: Transform, particle: Particle) {
        if self.budget == 0 {
            return;
        }
        self.budget -= 1;
        self.commands.spawn((MatchEntity, Mesh3d(self.art.primitive(shape)), MeshMaterial3d(self.art.paint(paint)), transform, particle, NotShadowCaster));
    }

    fn burst(&mut self, at: Vec3, count: usize, paints: &[Paint], speed: f32, size: f32, life: f32) {
        for i in 0..count {
            let dir = Vec3::new(self.rng.range(-1.0, 1.0), self.rng.range(-0.3, 1.0), self.rng.range(-1.0, 1.0)).normalize_or_zero();
            let size = Vec3::splat(self.rng.range(0.4, 1.0) * size);
            let life = self.rng.range(0.4, 1.0) * life;
            let velocity = dir * self.rng.range(0.3, 1.0) * speed;
            self.particle(Shape::Cube, paints[i % paints.len()], Transform::from_translation(at).with_scale(size), Particle { velocity, gravity: 9.0, life, initial: life, size, grow: 0.0 });
        }
    }

    fn streak(&mut self, from: Vec3, to: Vec3, width: f32, paint: Paint, life: f32) {
        let span = to - from;
        let length = span.length();
        if length < 0.01 {
            return;
        }
        let size = Vec3::new(width, width, length);
        let transform = Transform::from_translation(from + span * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Z, span / length)).with_scale(size);
        self.particle(Shape::Cube, paint, transform, Particle { velocity: Vec3::ZERO, gravity: 0.0, life, initial: life, size, grow: 0.0 });
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_effects(
    mut events: MessageReader<FxEvent>,
    mut commands: Commands,
    art: Res<Art>,
    content: Res<Content>,
    mut view: ResMut<ViewState>,
    mut notices: ResMut<Notices>,
    mut sounds: MessageWriter<PlaySfx>,
    (local, state): (Query<(&Player, Option<&Arsenal>), With<LocalPlayer>>, Res<MatchState>),
    particles: Query<(), With<Particle>>,
    cameras: Query<&Transform, With<WorldCamera>>,
    (role, mut death, statics, bodies, map, rules): (Res<NetRole>, ResMut<DeathInfo>, Res<Statics>, Query<(&Player, &Transform)>, Res<Map>, Res<oz_sim::prelude::Rules>),
    (rigs, joints, cam, mut past): (Query<(&crate::avatar::Rig, &Player)>, Query<&GlobalTransform>, Res<crate::killcam::KillCam>, MessageReader<crate::killcam::Past>),
    mut rng: Local<Option<Rng>>,
    recent: Res<crate::actors::RecentBolts>,
) {
    let me = local.single().map_or(255, |(player, _)| player.id);
    // The colour our own gun glows in, if it is an energy gun.
    let my_glow = local.single().ok().and_then(|(_, arsenal)| arsenal).and_then(|a| content.weapons.get(a.current as usize)).and_then(crate::view::energy_glow);
    let camera = cameras.single().ok().copied().unwrap_or_default();
    // Shake falls off with distance from the blast.
    let rumble = |at: Vec3, power: f32| (power / (1.0 + camera.translation.distance(at) * 0.12)).min(1.6);
    let rng = rng.get_or_insert_with(|| Rng::new(0x5eed));
    let mut fx = Spawner { commands: &mut commands, art: &art, rng, budget: MAX_PARTICLES.saturating_sub(particles.iter().len()) };
    let mut hit = 0;
    let mut blasts_here: Vec<(Vec3, f32)> = Vec::new();
    for event in events.read().filter(|e| cam.lets(e)).chain(past.read().map(|e| &e.0).filter(|e| matches!(e, FxEvent::Explosion { .. }))) {
        match event {
            FxEvent::Shot { by, local, .. } if *role == NetRole::Client && *by == me && !*local => {
                // Our own shot, already shown when we predicted it.
            }
            FxEvent::Killed { victim, by, .. } => {
                if *victim == me {
                    death.killer = Some(*by);
                }
                // The robot comes apart: sparks, plates and a puff of smoke.
                if let Some((_, body)) = bodies.iter().find(|(p, _)| p.id == *victim) {
                    let chest = body.translation + Vec3::Y * 1.1;
                    sounds.write(PlaySfx::new(Sfx::LimbOff, Some(chest)).quiet(0.6));
                    sounds.write(PlaySfx::new(Sfx::Debris, Some(body.translation)).quiet(0.7).later(0.35));
                    fx.burst(chest, 14, &[Paint::Spark, Paint::Glow, Paint::Steel, Paint::Metal, Paint::Dark], 6.5, 0.12, 0.9);
                    let size = Vec3::splat(0.25);
                    fx.particle(
                        Shape::Shard,
                        Paint::Spark,
                        Transform::from_translation(chest).with_scale(size),
                        Particle { velocity: Vec3::ZERO, gravity: 0.0, life: 0.12, initial: 0.12, size, grow: 3.0 },
                    );
                    for i in 0..3 {
                        let puff = Vec3::splat(0.35);
                        let drift = Vec3::new(fx.rng.range(-0.4, 0.4), 1.2, fx.rng.range(-0.4, 0.4));
                        fx.particle(
                            Shape::Shard,
                            Paint::Dark,
                            Transform::from_translation(chest + Vec3::Y * 0.2 * i as f32).with_scale(puff),
                            Particle { velocity: drift, gravity: 0.0, life: 1.1, initial: 1.1, size: puff, grow: 1.4 },
                        );
                    }
                }
            }
            FxEvent::Shot { by, sound, from, to, beam, tracer, quiet, muzzle_flash, .. } => {
                // Tracers leave the real muzzle: our viewmodel's, or the shooter robot's gun.
                let muzzle = if *by == me && view.muzzle != Vec3::ZERO && view.third < 0.4 {
                    Some(camera.translation + camera.rotation * view.muzzle)
                } else {
                    rigs.iter().find(|(_, p)| p.id == *by).and_then(|(rig, _)| joints.get(rig.gun).ok()).map(|g| g.translation() + g.forward().as_vec3() * 0.55)
                };
                let from = &muzzle.unwrap_or(*from);
                if *by != me && *muzzle_flash > 0 && !*beam {
                    let size = Vec3::new(0.18, 0.18, 0.35) * (f32::from(*muzzle_flash) * 0.01);
                    let flare = Transform::from_translation(*from).looking_to(*to - *from, Vec3::Y).with_scale(size);
                    fx.particle(Shape::Shard, Paint::Spark, flare, Particle { velocity: Vec3::ZERO, gravity: 0.0, life: 0.05, initial: 0.05, size, grow: 1.5 });
                }
                if *by == me && !*quiet && !*beam {
                    // A wisp of smoke off the barrel.
                    let puff = Vec3::splat(0.012);
                    let drift = Vec3::new(fx.rng.range(-0.05, 0.05), 0.18, fx.rng.range(-0.05, 0.05));
                    fx.particle(
                        Shape::Shard,
                        Paint::Iron,
                        Transform::from_translation(*from).with_scale(puff),
                        Particle { velocity: drift, gravity: 0.0, life: 0.5, initial: 0.5, size: puff, grow: 2.0 },
                    );
                }
                if *beam {
                    // A beam burns in its gun's colour (plain tools and old guns stay cyan).
                    let colour = if *tracer == Paint::Glow { Paint::Aether } else { *tracer };
                    fx.streak(*from, *to, 0.035, colour, 0.11);
                    fx.streak(*from, *to, 0.012, Paint::White, 0.08);
                    fx.burst(*to, 2, &[colour, Paint::White], 2.5, 0.06, 0.25);
                } else {
                    // Our own tracers start a little ahead so they do not fill the screen (in first person).
                    let start = if *by == me && view.third < 0.4 { *from + (*to - *from).normalize_or_zero() * 0.6 } else { *from };
                    // Suppressed shots leave faint tracers; special ammo shows its colour.
                    let width = if *quiet { 0.012 } else { 0.022 };
                    fx.streak(start, *to, width, if *by == 255 { Paint::Blue } else { *tracer }, 0.055);
                    // The impact: dust off the ground, chips and sparks off walls, sparks off robots,
                    // and a hole that stays in the wall.
                    let robot = bodies.iter().any(|(_, t)| (t.translation + Vec3::Y).distance(*to) < 0.9);
                    let ground = to.y - map.height(to.x, to.z) < 0.2;
                    let dir = (*to - *from).normalize_or(Vec3::NEG_Z);
                    // What the round actually stopped on: the ground, or a wall / floor / prop face.
                    // Rounds that ran out of range (or hit something that has since gone) stop in the
                    // air, and must not leave a mark there.
                    let surface = if ground {
                        Some(Vec3::Y)
                    } else {
                        statics.raycast(*to - dir * 0.3, dir, 0.6).and_then(|(d, index)| statics.aabb(index).filter(|_| (d - 0.3).abs() < 0.12)).map(|b| {
                            let local = (*to - b.center) / b.half.max(Vec3::splat(1e-3));
                            let a = local.abs();
                            if a.x >= a.y && a.x >= a.z {
                                Vec3::X * local.x.signum()
                            } else if a.y >= a.z {
                                Vec3::Y * local.y.signum()
                            } else {
                                Vec3::Z * local.z.signum()
                            }
                        })
                    };
                    if robot {
                        fx.burst(*to, 8, &[Paint::Spark, Paint::Glow, Paint::Steel], 6.0, 0.06, 0.35);
                    } else if let Some(normal) = surface {
                        let dust = if ground { Paint::Sand } else { Paint::Bone };
                        fx.burst(*to, 5, &[Paint::Spark, dust, Paint::Dark], 4.0, 0.07, 0.4);
                        for _ in 0..2 {
                            let puff = Vec3::splat(fx.rng.range(0.1, 0.18));
                            let drift = -dir * fx.rng.range(0.4, 1.0) + Vec3::Y * fx.rng.range(0.2, 0.6);
                            fx.particle(
                                Shape::Shard,
                                dust,
                                Transform::from_translation(*to - dir * 0.05).with_scale(puff),
                                Particle { velocity: drift, gravity: 0.0, life: 0.6, initial: 0.6, size: puff, grow: 1.8 },
                            );
                        }
                        // Bullet hole: a dark chip in the surface, facing out of it.
                        let size = Vec3::new(0.07, 0.07, 0.01) * fx.rng.range(0.8, 1.3);
                        let at = *to + normal * 0.012;
                        fx.commands.spawn((
                            MatchEntity,
                            BulletHole,
                            Mesh3d(fx.art.primitive(Shape::Cube)),
                            MeshMaterial3d(fx.art.paint(Paint::Dark)),
                            Transform::from_translation(at).looking_to(-normal, if normal.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }).with_scale(size),
                            NotShadowCaster,
                        ));
                    }
                    // A hot flash where the round lands (not where it ran out of range).
                    let size = Vec3::splat(0.07);
                    if robot || surface.is_some() {
                        fx.particle(
                            Shape::Shard,
                            Paint::Spark,
                            Transform::from_translation(*to).with_scale(size),
                            Particle { velocity: Vec3::ZERO, gravity: 0.0, life: 0.07, initial: 0.07, size, grow: 2.5 },
                        );
                    }
                    if *by == me {
                        let port = camera.translation + camera.rotation * Vec3::new(0.24, -0.14, -0.45);
                        if let Some(glow) = my_glow {
                            // An energy gun vents a few motes of its colour instead of brass.
                            for _ in 0..3 {
                                let size = Vec3::splat(0.012);
                                let velocity = camera.rotation * Vec3::new(fx.rng.range(0.4, 1.2), fx.rng.range(0.3, 0.9), fx.rng.range(-0.3, 0.3));
                                fx.particle(Shape::Cube, glow, Transform::from_translation(port).with_scale(size), Particle { velocity, gravity: -0.5, life: 0.3, initial: 0.3, size, grow: 0.0 });
                            }
                        } else {
                            // Spent casing tumbling out of the ejection port.
                            let size = Vec3::new(0.02, 0.02, 0.05);
                            let velocity = camera.rotation * Vec3::new(fx.rng.range(1.2, 2.4), fx.rng.range(1.0, 2.0), fx.rng.range(-0.4, 0.4));
                            fx.particle(Shape::Cube, Paint::Gold, Transform::from_translation(port).with_scale(size), Particle { velocity, gravity: 9.8, life: 0.6, initial: 0.6, size, grow: 0.0 });
                        }
                    }
                }
                sounds.write(PlaySfx { shooter: Some(*by), ..PlaySfx::shot(*sound, *quiet, (*by != me).then_some(*from)) });
                if !*beam {
                    // Where it lands: dirt, a wall, or a robot.
                    let ground = to.y - map.height(to.x, to.z) < 0.2;
                    let robot = bodies.iter().any(|(_, t)| (t.translation + Vec3::Y).distance(*to) < 0.9);
                    let dir = (*to - *from).normalize_or(Vec3::NEG_Z);
                    let material = statics
                        .raycast(*to - dir * 0.3, dir, 0.6)
                        .filter(|(d, _)| (d - 0.3).abs() < 0.12)
                        .and_then(|(_, index)| statics.material(index));
                    let (impact, volume) = if robot {
                        (Sfx::ImpactMetal, 0.7)
                    } else if matches!(material, Some(Material::Metal | Material::Armored)) {
                        (Sfx::ImpactMetal, 0.55)
                    } else if matches!(material, Some(Material::Wood)) {
                        (Sfx::ImpactWood, 0.6)
                    } else if ground || matches!(material, Some(Material::Vegetation)) {
                        (Sfx::ImpactDirt, 0.5)
                    } else {
                        (Sfx::ImpactConcrete, 0.55)
                    };
                    if robot || ground || material.is_some() {
                        sounds.write(PlaySfx::new(impact, Some(*to)).quiet(volume));
                    }
                    if !robot && matches!(material, Some(Material::Metal | Material::Armored | Material::Masonry)) && fx.rng.chance(0.14) {
                        sounds.write(PlaySfx::new(Sfx::Ricochet, Some(*to)).quiet(0.45));
                    }
                    // Rounds that pass close by snap past your head.
                    if *by != me {
                        let span = *to - *from;
                        let length = span.length().max(1e-3);
                        let along = ((camera.translation - *from).dot(span) / length).clamp(0.0, length);
                        let nearest = *from + span / length * along;
                        if nearest.distance(camera.translation) < 2.5 && along > 2.0 && along < length - 0.5 {
                            sounds.write(PlaySfx::new(Sfx::Whizz, Some(nearest)));
                        }
                    }
                }
            }
            FxEvent::Explosion { at, radius } => {
                // A blinding core, a big rolling fireball, a column of black smoke and a ring of debris.
                // A plasma bolt's burst is drawn by `punch` alone: a shell of shards in its gun's
                // colour, and no fire or smoke.
                // The fireball, smoke column, shockwave and light are drawn by `punch`; this
                // adds only a few heavier chunks and the scorch mark.
                let tint = recent.tint_at(*at);
                // Blasts piling up on one spot in one frame (a pair of grenades, a chain of
                // volt husks) share one set of chunks and one scorch mark.
                let repeat = blasts_here.iter().any(|(p, r)| p.distance(*at) < r.max(*radius) * 0.6);
                blasts_here.push((*at, *radius));
                match tint {
                    _ if repeat => {}
                    Some(tint) => fx.burst(*at, 14, &[tint, Paint::White, tint, Paint::Dark], radius * 1.6, 0.2, 0.9),
                    None => fx.burst(*at, 12, &[Paint::Glow, Paint::Spark, Paint::Dark, Paint::Rust], radius * 1.6, 0.26, 1.3),
                }
                // A scorch mark that stays: a dark blast circle on the ground, singed walls nearby.
                let ground = map.height(at.x, at.z).max(statics.support(at.x, at.z, at.y + 0.5));
                if at.y - ground < radius * 0.6 && !repeat {
                    // Built from patches, each kept only where the surface under it is
                    // the floor the blast hit: the mark stops at roof edges and ledges instead
                    // of hanging out over them.
                    let surface = |x: f32, z: f32| map.height(x, z).max(statics.support(x, z, ground + 0.3));
                    let reach = radius * 0.4;
                    // Coarse enough that a grenade lays a few dozen patches, not a hundred.
                    let step = 0.7;
                    let cells = (reach / step).ceil() as i32;
                    for gz in -cells..=cells {
                        for gx in -cells..=cells {
                            let (dx, dz) = (gx as f32 * step + fx.rng.range(-0.08, 0.08), gz as f32 * step + fx.rng.range(-0.08, 0.08));
                            let from_centre = (dx * dx + dz * dz).sqrt();
                            if from_centre > reach * fx.rng.range(0.75, 1.0) {
                                continue;
                            }
                            let (x, z) = (at.x + dx, at.z + dz);
                            let half = step * 0.62;
                            let flat = [(0.0, 0.0), (half, 0.0), (-half, 0.0), (0.0, half), (0.0, -half)].iter().all(|(ox, oz)| (surface(x + ox, z + oz) - ground).abs() < 0.06);
                            if !flat {
                                continue;
                            }
                            let dark = from_centre < reach * 0.55;
                            let size = Vec3::new(step * 0.75, 0.01, step * 0.75) * fx.rng.range(0.85, 1.15);
                            fx.commands.spawn((
                                MatchEntity,
                                BulletHole,
                                Mesh3d(fx.art.primitive(Shape::Shard)),
                                MeshMaterial3d(fx.art.paint(if dark { Paint::Dark } else { Paint::Steel })),
                                Transform::from_translation(Vec3::new(x, ground + 0.015 + if dark { 0.002 } else { 0.0 }, z)).with_rotation(Quat::from_rotation_y(fx.rng.range(0.0, std::f32::consts::TAU))).with_scale(size),
                                NotShadowCaster,
                            ));
                        }
                    }
                }
                view.shake += rumble(*at, radius * 0.6);
                // Close enough to feel it: the head is thrown away from the blast.
                let near = camera.translation.distance(*at);
                if near < radius * 2.5 && local.single().is_ok() {
                    let k = 1.0 - near / (radius * 2.5);
                    let away = (camera.translation - *at).normalize_or(Vec3::Y);
                    let right = camera.right().as_vec3();
                    let back = camera.back().as_vec3();
                    view.rock_pitch.kick(1.3 * k * (0.4 + away.dot(back).max(0.0)));
                    view.rock_roll.kick(-1.6 * k * away.dot(right));
                }
                sounds.write(PlaySfx::new(Sfx::Explosion, Some(*at)));
                // Bits of the street rain back down.
                sounds.write(PlaySfx::new(Sfx::Debris, Some(*at)).quiet(0.5).later(0.45));
            }
            FxEvent::Smoke { at, radius, seconds } => {
                // The host already made the cloud in its own simulation.
                if *role == NetRole::Client {
                    fx.commands.spawn((MatchEntity, SmokeCloud { radius: *radius, time: *seconds }, Transform::from_translation(*at)));
                }
                fx.burst(*at, 8, &[Paint::Iron, Paint::Bone], 3.0, 0.2, 0.6);
                sounds.write(PlaySfx::new(Sfx::SmokeHiss, Some(*at)).quiet(0.8));
            }
            FxEvent::Flash { at, radius, seconds } => {
                let size = Vec3::splat(0.4);
                fx.particle(Shape::Shard, Paint::White, Transform::from_translation(*at).with_scale(size), Particle { velocity: Vec3::ZERO, gravity: 0.0, life: 0.15, initial: 0.15, size, grow: 6.0 });
                sounds.write(PlaySfx::new(Sfx::Explosion, Some(*at)));
                // Blinded if we had a clear line to it; worse looking straight at it.
                let eye = camera.translation;
                let to = *at - eye;
                let distance = to.length().max(1e-3);
                let alive = local.single().is_ok();
                if alive && distance < *radius && statics.raycast(eye, to / distance, distance).is_none() {
                    let facing = (camera.forward().dot(to / distance) + 1.0) * 0.5;
                    let strength = (1.0 - distance / radius) * (0.3 + 0.7 * facing * facing);
                    // In horde the flashes are the squad's own, thrown at husks: a short glare
                    // and a moment of stars, not a whiteout that gets you eaten.
                    let (strength, most) = if rules.horde { (strength * 0.3, 1.2) } else { (strength, f32::MAX) };
                    view.blind = view.blind.max((seconds * strength + 0.3).min(most));
                    view.shake += 0.6;
                    // Ears ring; the deafness itself is in the mixer (see `audio`).
                    sounds.write(PlaySfx::new(Sfx::FlashRing, None).quiet((strength * 1.4).min(1.0)));
                }
            }
            FxEvent::Nuke { .. } => {
                // White, then a long roll of thunder.
                view.blind = view.blind.max(1.6);
                view.shake += 3.0;
                for (k, sfx) in [Sfx::Explosion, Sfx::Thunder, Sfx::Explosion].into_iter().enumerate() {
                    sounds.write(PlaySfx::new(sfx, None).later(k as f32 * 0.35));
                }
            }
            FxEvent::Flyby { from, to } => {
                // The jet itself is a real, shootable entity now; this is its roar.
                let _ = (from, to);
                sounds.write(PlaySfx { volume: 0.9, ..PlaySfx::new(Sfx::Jet, None) });
                view.shake += 0.4;
            }
            FxEvent::EnemyDied { at, kind } => {
                let (gibs, big) = content.enemies.get(*kind as usize).map_or((Paint::Steel, 1.0), |def| (def.gibs, def.radius / 0.6));
                fx.burst(*at, (8.0 * big) as usize, &[gibs, Paint::Dark, Paint::Glow], 4.0 + big, 0.14 * big, 0.7);
                sounds.write(PlaySfx::new(Sfx::EnemyDeath, Some(*at)));
            }
            FxEvent::StructureLost { at } => {
                fx.burst(*at, 18, &[Paint::Metal, Paint::Dark, Paint::Glow], 6.0, 0.2, 0.9);
                sounds.write(PlaySfx::new(Sfx::Explosion, Some(*at)));
            }
            FxEvent::Arc { from, to } => fx.streak(*from, *to, 0.05, Paint::Blue, 0.09),
            FxEvent::Mined { at, ore } => {
                let paint = [Paint::Iron, Paint::Copper, Paint::Aether][(*ore as usize).min(2)];
                fx.burst(*at, 3, &[paint, Paint::Spark], 2.5, 0.09, 0.5);
                sounds.write(PlaySfx::new(Sfx::OreGet, Some(*at)));
            }
            FxEvent::HitMarker { player, kill, head } if *player == me => {
                view.hit = if *head { 0.22 } else { 0.14 };
                view.kill = *kill;
                view.head_hit = *head;
                // The tick, the kill thunk and the headshot ding are played by `punch`.
            }
            FxEvent::LimbLost { player, by, .. } if *by == me || *player == me || bodies.iter().any(|(p, _)| p.id == *player) => {
                if let Some((_, body)) = bodies.iter().find(|(p, _)| p.id == *player) {
                    sounds.write(PlaySfx::new(Sfx::LimbOff, Some(body.translation + Vec3::Y)).quiet(0.9));
                }
                if *by != me {
                    continue;
                }
                // A limb came off: the marker flares and a crunchy tick plays.
                view.hit = 0.25;
                view.limb_hit = 0.35;
                sounds.write(PlaySfx::new(Sfx::Medal, None));
            }
            FxEvent::Hurt { player, strength } if *player == me => hit = hit.max(*strength),
            FxEvent::Sound { sfx: Sfx::Dawn, at: None } if state.phase == Phase::Won && state.winner < 2 && state.roster.iter().any(|r| r.id == me && r.team != state.winner) => {
                // The other side's victory.
                sounds.write(PlaySfx::new(Sfx::Dusk, None));
            }
            FxEvent::Sound { sfx, at } => {
                sounds.write(PlaySfx::new(*sfx, *at));
            }
            FxEvent::Cue { to, sfx } if *to == me => {
                sounds.write(PlaySfx::new(*sfx, None));
            }
            FxEvent::Notice { to, text } if *to == 255 || *to == me => notices.push(text.clone()),
            _ => {}
        }
    }
    if hit > 0 {
        let weight = hit_weight(hit);
        view.hurt = view.hurt.max(weight);
        // A blow knocks the head back and to one side.
        let side = if fx.rng.range(0.0, 1.0) > 0.5 { 1.0 } else { -1.0 };
        view.rock_pitch.kick(0.2 + 0.45 * weight);
        view.rock_roll.kick(side * (0.15 + 0.35 * weight));
        if hit > 3 && view.hurt_sound <= 0.0 {
            sounds.write(PlaySfx::new(Sfx::Hurt, None).quiet(0.32 + 0.4 * weight));
            view.hurt_sound = 0.075;
        }
    }
}

pub(crate) fn hit_weight(strength: u8) -> f32 {
    (strength as f32 / 90.0).min(1.0).sqrt()
}

/// Now and then something out in the dark calls to the others.
fn night_calls(time: Res<Time>, state: Res<MatchState>, enemies: Query<&Transform, With<Enemy>>, mut sounds: MessageWriter<PlaySfx>, mut wait: Local<f32>, mut pick: Local<u32>) {
    *wait -= time.delta_secs();
    if *wait > 0.0 || state.phase != Phase::Night {
        return;
    }
    *pick = pick.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    *wait = 1.8 + (*pick >> 24) as f32 / 255.0 * 3.5;
    let count = enemies.iter().len();
    if let Some(caller) = enemies.iter().nth(*pick as usize % count.max(1)) {
        sounds.write(PlaySfx::new(Sfx::Growl, Some(caller.translation)));
    }
}

/// Gives a smoke cloud its puffs: a loose cluster of big grey shards.
fn dress_smoke(mut commands: Commands, art: Res<Art>, clouds: Query<(Entity, &SmokeCloud), Added<SmokeCloud>>) {
    for (entity, cloud) in &clouds {
        let mut rng = Rng::new(entity.to_bits());
        commands.entity(entity).insert((Visibility::Inherited, CloudAge::default())).with_children(|parent| {
            for i in 0..24 {
                let angle = i as f32 * 2.39996;
                let reach = cloud.radius * 0.7 * ((i as f32 + 0.5) / 24.0).sqrt();
                // A low dome: wide at the bottom, puffs piled up in the middle.
                let height = (1.0 - reach / cloud.radius).max(0.1) * cloud.radius * rng.range(0.3, 0.8) - cloud.radius * 0.2;
                let at = Vec3::new(angle.cos() * reach, height, angle.sin() * reach);
                let size = Vec3::new(rng.range(0.4, 0.6), rng.range(0.32, 0.5), rng.range(0.4, 0.6)) * cloud.radius;
                let paint = [Paint::Iron, Paint::Metal, Paint::Rock, Paint::Iron, Paint::Bone][i % 5];
                parent.spawn((
                    Mesh3d(art.primitive(Shape::Shard)),
                    MeshMaterial3d(art.paint(paint)),
                    Transform::from_translation(at).with_scale(size).with_rotation(Quat::from_euler(EulerRot::YXZ, angle, rng.range(-0.4, 0.4), rng.range(-0.4, 0.4))),
                    NotShadowCaster,
                    Puff(rng.range(-0.5, 0.5)),
                ));
            }
        });
    }
}

/// Clouds roll out quickly, churn slowly, and shrink away at the end.
fn swell_smoke(time: Res<Time>, mut clouds: Query<(&mut Transform, &SmokeCloud, &mut CloudAge)>) {
    let dt = time.delta_secs();
    for (mut transform, cloud, mut age) in &mut clouds {
        age.0 += dt;
        let grow = (age.0 / 0.8).min(1.0);
        let scale = (grow * (2.0 - grow)).max(0.05) * smoke_scale(cloud.time).max(0.05);
        transform.scale = Vec3::splat(scale);
        transform.rotate_y(dt * 0.08);
    }
}

#[derive(Component, Default)]
struct CloudAge(f32);

/// One lump of a smoke cloud, turning slowly at its own rate.
#[derive(Component)]
struct Puff(f32);

fn churn_puffs(time: Res<Time>, mut puffs: Query<(&mut Transform, &Puff)>) {
    let dt = time.delta_secs();
    for (mut transform, puff) in &mut puffs {
        transform.rotate_y(puff.0 * dt);
    }
}

/// Most bullet holes and scorch patches kept; the oldest go first, however many a blast adds.
const MAX_MARKS: usize = 500;

fn trim_marks(mut commands: Commands, fresh: Query<Entity, Added<BulletHole>>, alive: Query<(), With<BulletHole>>, mut order: Local<std::collections::VecDeque<Entity>>) {
    order.extend(fresh.iter());
    while order.len() > MAX_MARKS {
        if let Some(oldest) = order.pop_front()
            && alive.contains(oldest)
        {
            commands.entity(oldest).despawn();
        }
    }
    // Marks cleared with the match leave no stale entries behind.
    if order.front().is_some_and(|e| !alive.contains(*e)) {
        order.retain(|e| alive.contains(*e));
    }
}

fn tick_particles(time: Res<Time>, mut commands: Commands, mut particles: Query<(Entity, &mut Transform, &mut Particle)>) {
    let dt = time.delta_secs().min(0.05);
    for (entity, mut transform, mut particle) in &mut particles {
        particle.life -= dt;
        if particle.life <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let age = 1.0 - particle.life / particle.initial;
        if particle.grow > 0.0 {
            transform.scale = particle.size * (1.0 + particle.grow * age) * (1.0 - age * age * 0.6);
            transform.translation += particle.velocity * dt;
        } else if particle.gravity > 0.0 {
            particle.velocity.y -= particle.gravity * dt;
            transform.translation += particle.velocity * dt;
            transform.rotate_local_x(dt * 7.0);
            transform.scale = particle.size * (1.0 - age).sqrt();
        } else if particle.velocity != Vec3::ZERO {
            // Gliding pieces (jets): keep their size and heading.
            transform.translation += particle.velocity * dt;
        }
    }
}

/// Shot-up cars and barrels pour smoke; burning ones (about to blow) flame too.
fn smoulder(time: Res<Time>, map: Res<Map>, state: Res<MatchState>, art: Res<Art>, mut commands: Commands, particles: Query<(), With<Particle>>, mut wait: Local<f32>, mut seed: Local<u32>) {
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    *wait = 0.09;
    let mut budget = 700usize.saturating_sub(particles.iter().len()).min(40);
    let mut random = || {
        *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (*seed >> 8) as f32 / 16_777_216.0
    };
    for (index, spec) in map.clutter.iter().enumerate() {
        let Some(&hp) = state.clutter.get(index) else {
            continue;
        };
        if hp == 0 || hp > 90 || spec.kind.blast().is_none() || budget == 0 {
            continue;
        }
        let burning = hp == oz_sim::breakables::BURNING;
        // Light damage smokes now and then; a burning wreck smokes thick.
        if !burning && random() > 0.35 {
            continue;
        }
        let top = spec.center() + Vec3::Y * spec.half().y;
        let jitter = Vec3::new(random() - 0.5, 0.0, random() - 0.5) * spec.half().x.max(0.4);
        let size = Vec3::splat(if burning { 0.45 } else { 0.25 } + random() * 0.2);
        let paint = if burning || random() < 0.5 { Paint::Dark } else { Paint::Iron };
        let drift = Vec3::new((random() - 0.5) * 0.6, 1.3 + random(), (random() - 0.5) * 0.6);
        let life = if burning { 2.2 } else { 1.6 };
        commands.spawn((
            MatchEntity,
            Mesh3d(art.primitive(Shape::Shard)),
            MeshMaterial3d(art.paint(paint)),
            Transform::from_translation(top + jitter).with_scale(size),
            Particle { velocity: drift, gravity: 0.0, life, initial: life, size, grow: 1.9 },
            NotShadowCaster,
        ));
        budget -= 1;
        if burning && budget > 0 {
            let flame = Vec3::splat(0.22 + random() * 0.25);
            let paint = if random() < 0.5 { Paint::Glow } else { Paint::Spark };
            commands.spawn((
                MatchEntity,
                Mesh3d(art.primitive(Shape::Shard)),
                MeshMaterial3d(art.paint(paint)),
                Transform::from_translation(top + jitter * 0.8).with_scale(flame),
                Particle { velocity: Vec3::Y * 2.2, gravity: 0.0, life: 0.35, initial: 0.35, size: flame, grow: 0.0 },
                NotShadowCaster,
            ));
            budget -= 1;
        }
    }
}

fn dress_fire(
    time: Res<Time>,
    state: Res<MatchState>,
    art: Res<Art>,
    mut commands: Commands,
    particles: Query<(), With<Particle>>,
    players: Query<(&Player, &Transform, Has<LocalPlayer>, &Health)>,
    cameras: Query<&Transform, With<WorldCamera>>,
    mut sparks: ResMut<crate::particles::Sparks>,
    mut wait: Local<f32>,
    mut rng: Local<Option<Rng>>,
) {
    if state.fires.is_empty() && state.burning_players.is_empty() {
        return;
    }
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    *wait = 0.12;
    let Ok(camera) = cameras.single() else { return };
    let burning = players.iter().filter_map(|(player, transform, local, health)| {
        (health.alive() && state.burning_players.contains(&player.id))
            .then_some(transform.translation + Vec3::Y * if local { 0.35 } else { 0.9 })
    });
    let rng = rng.get_or_insert_with(|| Rng::new(0xf1ae));
    let mut fx = Spawner { commands: &mut commands, art: &art, rng, budget: MAX_PARTICLES.saturating_sub(particles.iter().len()).min(44) };
    // A pool of napalm burns all over: more flames, and bigger, the wider it is.
    let pools = state.fires.iter().flat_map(|fire| (0..(fire.radius * 1.6) as u32).map(move |_| (fire.at, fire.radius)));
    for (at, spread) in pools.chain(burning.map(|at| (at, 1.35))) {
        let distance = at.distance_squared(camera.translation);
        if distance > 70.0 * 70.0 || fx.budget == 0 {
            continue;
        }
        let wide = if spread > 2.0 { spread * 0.75 } else { 0.18 };
        let turn = fx.rng.range(0.0, std::f32::consts::TAU);
        let jitter = Vec3::new(turn.cos(), 0.0, turn.sin()) * wide * fx.rng.range(0.0, 1.0).sqrt();
        if spread > 2.0 {
            // Tall licking flames under a rolling black smoke.
            use oz_core::particles::{Emitter, preset};
            let near = 1.0 - (jitter.length() / spread.max(0.1)).min(1.0);
            let tall = Emitter { count: (2, 3), speed: (1.4, 3.4 + near * 2.0), life: (0.4, 0.95), size: (1.15, 0.25), spread: 0.45, ..preset::FLAME };
            sparks.0.burst(&tall, at + jitter + Vec3::Y * 0.3, Vec3::Y, 1.0, None);
            if fx.rng.chance(0.16) {
                sparks.0.burst(&Emitter { count: (1, 1), speed: (1.6, 3.0), cone: 0.4, life: (1.4, 2.4), size: (0.9, 2.8), ..preset::SMOKE }, at + jitter + Vec3::Y * 1.8, Vec3::Y, 1.0, None);
            }
            if fx.rng.chance(0.6) {
                continue;
            }
        }
        let size = Vec3::splat(fx.rng.range(0.18, 0.35));
        let paint = if fx.rng.chance(0.45) { Paint::Spark } else { Paint::Glow };
        fx.particle(Shape::Shard, paint, Transform::from_translation(at + jitter).with_scale(size), Particle { velocity: Vec3::Y * 1.8, gravity: 0.0, life: 0.38, initial: 0.38, size, grow: 0.0 });
        if spread <= 2.0 && distance < 35.0 * 35.0 && fx.rng.chance(0.45) {
            let size = Vec3::splat(0.23);
            fx.particle(Shape::Shard, Paint::Dark, Transform::from_translation(at + jitter + Vec3::Y * 0.38).with_scale(size), Particle { velocity: Vec3::Y * 1.2, gravity: 0.0, life: 1.2, initial: 1.2, size, grow: 1.7 });
        }
    }
}

fn burn_feedback(
    time: Res<Time>, state: Res<MatchState>, screen: Res<crate::ui::Screen>, cam: Res<crate::killcam::KillCam>,
    local: Query<&Player, With<LocalPlayer>>, mut sounds: MessageWriter<PlaySfx>, mut cooldown: Local<f32>,
) {
    let burning = local.single().is_ok_and(|player| state.burning_players.contains(&player.id));
    if !burning || *screen != crate::ui::Screen::None || cam.playing() {
        *cooldown = 0.0;
        return;
    }
    *cooldown -= time.delta_secs();
    if *cooldown <= 0.0 {
        sounds.write(PlaySfx::ui(Sfx::BurnSizzle).quiet(0.26));
        *cooldown = 0.68;
    }
}
