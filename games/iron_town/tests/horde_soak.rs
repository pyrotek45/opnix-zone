//! Horde soak: a squad of bots (kept alive) plus a "chaos monkey" seat plays every horde map
//! round after round, and every tick the rules of the world are checked for robots and
//! husks alike: nobody inside a wall, under the ground, out of the map, teleporting or
//! hanging in the air, and no husk stuck for long without getting anywhere.
//!
//! The default run is short. `SOAK_SECONDS=600 cargo test --release -p iron_town --test
//! horde_soak -- --nocapture` plays much longer games.

use bevy::{prelude::*, state::app::StatesPlugin, time::TimeUpdateStrategy};
use iron_town::{IronTownPlugin, horde_rules};
use oz_core::worldgen::{Layout, WorldRecipe};
use oz_sim::{
    enemy::{Enemy, pose},
    prelude::*,
};
use std::{collections::HashMap, time::Duration};

const FRAME: f32 = 1.0 / 30.0;
/// A husk that gets nowhere this long, with nobody to swing at and nothing to tear or climb.
const HUSK_STUCK_SECONDS: f32 = 12.0;

#[derive(Default)]
struct Report {
    problems: Vec<String>,
    ticks: usize,
    husks_seen: usize,
    round: u16,
}

impl Report {
    fn flag(&mut self, kind: &str, text: String) {
        if self.problems.iter().filter(|p| p.starts_with(kind)).count() < 6 {
            self.problems.push(format!("{kind}: {text}"));
        }
    }
}

fn soak(layout: Layout, seconds: f32) -> Report {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, SimPlugin, IronTownPlugin));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(FRAME)));
    let mut rules = horde_rules(5);
    rules.recipe = WorldRecipe::horde(layout);
    rules.team_size = 4;
    app.world_mut().resource_mut::<PendingMatch>().0 = Some(MatchSetup::offline(rules, "SOAK"));
    for _ in 0..30 {
        app.update();
    }
    let map = app.world().resource::<Map>().0.clone();
    let statics = app.world().resource::<Statics>().0.clone();
    let half = map.recipe.half_extent;
    let mut report = Report::default();
    let mut chaos = oz_core::rng::Rng::new(0xC4A05 ^ layout as u64);
    let mut wish = PlayerInput::default();
    let mut last: HashMap<u8, (Vec3, f32)> = HashMap::new();
    let mut airborne: HashMap<u8, f32> = HashMap::new();
    let mut trails: HashMap<u8, Vec<String>> = HashMap::new();
    let mut husk_last: HashMap<Entity, Vec3> = HashMap::new();
    let mut husk_headway: HashMap<Entity, (Vec3, f32)> = HashMap::new();
    let mut seen: std::collections::HashSet<Entity> = Default::default();
    let mut elapsed = 0.0;
    while elapsed < seconds {
        if chaos.chance(0.12) {
            wish.movement = Vec2::new(chaos.range(-1.0, 1.0), chaos.range(-0.3, 1.0)).clamp_length_max(1.0);
            wish.yaw += chaos.range(-1.2, 1.2);
            wish.pitch = chaos.range(-0.6, 0.6);
            wish.buttons = 0;
            for (button, odds) in [(buttons::JUMP, 0.3), (buttons::SPRINT, 0.4), (buttons::FIRE, 0.5), (buttons::AIM, 0.3), (buttons::MELEE, 0.1), (buttons::GEAR, 0.02), (buttons::RELOAD, 0.05)] {
                if chaos.chance(odds) {
                    wish.buttons |= button;
                }
            }
            if chaos.chance(0.2) {
                wish.stance = chaos.range(0.0, 2.99) as u8;
            }
        }
        {
            let world = app.world_mut();
            if let Ok(mut input) = world.query_filtered::<&mut PlayerInput, With<LocalPlayer>>().single_mut(world) {
                *input = PlayerInput { weapon: input.weapon, ..wish };
            }
            // The squad never falls (no hit can take this much), so the rounds keep coming.
            for mut health in world.query_filtered::<&mut Health, With<Player>>().iter_mut(world) {
                health.hp = 1.0e6;
            }
        }
        app.update();
        elapsed += FRAME;
        report.ticks += 1;
        let world = app.world_mut();
        let state = world.resource::<MatchState>();
        assert!(!state.over(), "{layout:?}: the run ended at t={elapsed:.1} with the squad kept alive");
        report.round = state.horde.round;
        let robots: Vec<(u8, Vec3, bool, f32, bool, u8)> = world
            .query::<(&Player, &Transform, &Health, &Mover, &PlayerInput)>()
            .iter(world)
            .map(|(p, t, h, m, i)| (p.id, t.translation, h.alive(), p.life, m.grounded, i.stance))
            .collect();
        let husks: Vec<(Entity, Vec3, Enemy, bool)> =
            world.query::<(Entity, &Transform, &Enemy, &Health)>().iter(world).map(|(e, t, enemy, h)| (e, t.translation, *enemy, h.alive())).collect();

        for &(id, feet, alive, life, grounded, stance_now) in &robots {
            if !feet.is_finite() {
                report.flag("NOT FINITE", format!("robot {id} at {feet}"));
                continue;
            }
            if !alive {
                last.remove(&id);
                continue;
            }
            let trail = trails.entry(id).or_default();
            trail.push(format!("t={elapsed:.2} {feet:.2} grounded {grounded} stance {stance_now}"));
            if trail.len() > 60 {
                trail.remove(0);
            }
            let ground = map.height(feet.x, feet.z);
            if feet.y < ground - 0.25 {
                report.flag("UNDER GROUND", format!("robot {id} at {feet:.2}, ground {ground:.2}, t={elapsed:.1}"));
            }
            if feet.x.abs() > half + 0.01 || feet.z.abs() > half + 0.01 {
                report.flag("OUT OF BOUNDS", format!("robot {id} at {feet:.2}, t={elapsed:.1}"));
            }
            if statics.blocked(feet.x, feet.z, feet.y + 0.05, stance::height(stance_now) - 0.1, 0.18) {
                let mut boxes = Vec::new();
                let top = feet.y + stance::height(stance_now) - 0.05;
                statics.near(feet.x, feet.z, 0.18, |_, b| {
                    if b.touches(feet.x, feet.z, 0.18) && b.top() > feet.y + 0.05 && b.bottom() < top {
                        boxes.push(format!("{:.2}..{:.2}", b.min(), b.max()));
                    }
                });
                let before = last.get(&id).map(|l| l.0);
                if std::env::var_os("SOAK_DEBUG").is_some() && !report.problems.iter().any(|p| p.starts_with("ROBOT INSIDE")) {
                    println!("{}", trails[&id].join("\n"));
                }
                report.flag("ROBOT INSIDE WALL", format!("robot {id} at {feet:.2} (was {before:.2?}), stance {stance_now}, grounded {grounded}, t={elapsed:.1}; boxes {boxes:?}"));
            }
            let air = airborne.entry(id).or_default();
            *air = if grounded { 0.0 } else { *air + FRAME };
            if *air > 4.0 {
                report.flag("FLYING", format!("robot {id} off the ground for {air:.1}s at {feet:.2}"));
                *air = -999.0;
            }
            if let Some((before, before_life)) = last.get(&id)
                && life > *before_life
                && before.distance(feet) > 1.2
            {
                report.flag("TELEPORT", format!("robot {id} jumped {:.2} m in one tick, {before:.2} -> {feet:.2}", before.distance(feet)));
            }
            last.insert(id, (feet, life));
        }

        let living: Vec<Vec3> = robots.iter().filter(|r| r.2).map(|r| r.1).collect();
        husk_last.retain(|e, _| husks.iter().any(|h| h.0 == *e));
        husk_headway.retain(|e, _| husks.iter().any(|h| h.0 == *e));
        for &(entity, at, enemy, alive) in &husks {
            if !alive {
                continue;
            }
            seen.insert(entity);
            if !at.is_finite() {
                report.flag("NOT FINITE", format!("husk {entity} at {at}"));
                continue;
            }
            if at.x.abs() > half + 0.5 || at.z.abs() > half + 0.5 {
                report.flag("HUSK OUT OF BOUNDS", format!("husk {entity} (kind {}) at {at:.2}, t={elapsed:.1}", enemy.kind));
            }
            let ground = map.height(at.x, at.z);
            if at.y < ground - 0.5 {
                report.flag("HUSK UNDER GROUND", format!("husk {entity} (kind {}) at {at:.2}, ground {ground:.2}, t={elapsed:.1}", enemy.kind));
            }
            // A thin core: husks brush past walls, squeeze through windows and climb ledges.
            let busy = enemy.pose & (pose::CLIMB | pose::TEAR | pose::LEAP) != 0;
            if !busy && statics.blocked(at.x, at.z, at.y + 0.3, 1.0, 0.08) {
                report.flag("HUSK INSIDE WALL", format!("husk {entity} (kind {}) at {at:.2}, pose {}, t={elapsed:.1}", enemy.kind, enemy.pose));
            }
            if let Some(before) = husk_last.get(&entity)
                && before.distance(at) > 2.0
            {
                report.flag("HUSK TELEPORT", format!("husk {entity} (kind {}) jumped {:.2} m in one tick, {before:.2} -> {at:.2}", enemy.kind, before.distance(at)));
            }
            husk_last.insert(entity, at);
            // Spitters hang back on purpose, lobbing acid from up to 17 m.
            let keeps_off = if enemy.kind == oz_sim::zombies::kind::SPITTER { 18.0 } else { 3.0 };
            let near_someone = living.iter().any(|r| r.distance(at) < keeps_off);
            let entry = husk_headway.entry(entity).or_insert((at, 0.0));
            if near_someone || busy || entry.0.distance(at) > 1.0 {
                *entry = (at, 0.0);
                continue;
            }
            entry.1 += FRAME;
            if entry.1 > HUSK_STUCK_SECONDS {
                let nearest = living.iter().map(|r| r.distance(at)).fold(f32::MAX, f32::min);
                report.flag("HUSK STUCK", format!("husk {entity} (kind {}) stayed within 1 m of {at:.2} for {:.0}s, pose {}, nearest robot {nearest:.1} m, t={elapsed:.1}", enemy.kind, entry.1, enemy.pose));
                *entry = (at, 0.0);
            }
        }
    }
    report.husks_seen = seen.len();
    report
}

fn seconds() -> f32 {
    std::env::var("SOAK_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(150.0)
}

fn check(layout: Layout) {
    let report = soak(layout, seconds());
    println!("{layout:?}: {} ticks, round {}, {} husks seen", report.ticks, report.round, report.husks_seen);
    assert!(report.husks_seen > 20, "{layout:?}: hardly any husks came ({})", report.husks_seen);
    assert!(report.problems.is_empty(), "{layout:?}:\n{}", report.problems.join("\n"));
}

#[test]
fn horde_soak_cinder_works() {
    check(Layout::CinderWorks);
}

#[test]
fn horde_soak_blackfen() {
    check(Layout::Blackfen);
}

#[test]
fn horde_soak_pyramid() {
    check(Layout::Necropolis);
}

#[test]
fn horde_soak_hospital() {
    check(Layout::Hospital);
}

#[test]
fn horde_soak_island() {
    check(Layout::Isle);
}

#[test]
fn horde_soak_fair() {
    check(Layout::HollowFair);
}

#[test]
fn horde_soak_lodge() {
    check(Layout::WhiteoutLodge);
}
