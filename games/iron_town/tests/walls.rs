//! Running at walls: on the largest maps, on a slow machine, faster than anybody should be. They
//! hold all the same.

use bevy::prelude::*;
use iron_town::{battlefield_rules, catalog};
use oz_core::worldgen::{Biome, Layout, Weather, World as GameMap, WorldRecipe};
use oz_sim::{player::{BODY_RADIUS, Mover, PlayerInput, move_players}, prelude::*, session::{Map, Statics, player_bundle}};
use std::{sync::Arc, time::Duration};

#[test]
fn nobody_runs_through_a_wall() {
    std::thread::scope(|s| {
        for recipe in [
            WorldRecipe::war(Layout::Battlefield, Biome::IronShoals, Weather::Clear),
            WorldRecipe::war(Layout::BrokenCoast, Biome::IronShoals, Weather::Clear),
            WorldRecipe::metropolis(3, Weather::Clear),
            WorldRecipe::preset(Layout::Mountainside, Biome::IronShoals, Weather::Clear),
        ] {
            s.spawn(move || run_at_walls(recipe));
        }
    });
}

fn run_at_walls(recipe: WorldRecipe) {
    let what = format!("{:?}", recipe.layout);
    let mut rules = battlefield_rules(1);
    rules.recipe = recipe;
    let map = Arc::new(GameMap::generate(recipe));
    let statics = Arc::new(map.statics());
    let content = catalog(&rules);
    // Walls as wide as a body is, square to the map, with room in front of them.
    let walls: Vec<(Vec3, Vec3, f32)> = map.blocks.iter().filter(|b| b.solid && b.aabb.yaw == 0.0 && b.aabb.half.y > 1.2).flat_map(|b| {
        let (c, h) = (b.aabb.center, b.aabb.half);
        [(Vec3::X, h.x, h.z), (Vec3::Z, h.z, h.x)].into_iter().filter(|(_, thick, wide)| *thick < 0.5 && *wide > 1.0).map(move |(out, thick, _)| (c.with_y(b.aabb.bottom()), out, thick))
    }).filter(|(at, out, thick)| {
        let from = *at + *out * (thick + 1.6);
        let floor = map.height(from.x, from.z).max(statics.support(from.x, from.z, at.y + 0.6));
        (floor - at.y).abs() < 0.4 && floor > map.water && !statics.blocked(from.x, from.z, floor, 1.8, 0.6)
    }).collect();
    assert!(walls.len() > 40, "{what}: only {} walls to run at", walls.len());
    let every = (walls.len() / 60).max(1);
    let mut app = App::new();
    let bundle = |k: u8| player_bundle(&content, &rules, &map, k, String::new(), 0);
    let mut runners = Vec::new();
    for (k, (at, out, thick)) in walls.iter().step_by(every).enumerate() {
        let from = *at + *out * (thick + 1.6);
        let floor = map.height(from.x, from.z).max(statics.support(from.x, from.z, at.y + 0.6));
        let e = app.world_mut().spawn((bundle(k as u8), LocalPlayer)).id();
        let input = PlayerInput { movement: Vec2::Y, yaw: f32::atan2(out.x, out.z), buttons: buttons::SPRINT, ..default() };
        app.world_mut().entity_mut(e).insert((input, Transform::from_translation(from.with_y(floor))));
        runners.push((e, *at, *out, *thick));
    }
    // Faster than any perk makes anybody.
    let mut fast = content.clone();
    fast.perks.iter_mut().for_each(|p| p.effect = oz_core::content::PerkEffect::Speed(3.0));
    app.init_resource::<oz_sim::around::SolidGrid>().insert_resource(Time::<()>::default()).insert_resource(Map(map.clone())).insert_resource(Statics(statics)).insert_resource(Content(Arc::new(fast))).insert_resource(MatchState::default()).insert_resource(rules.clone()).add_systems(Update, move_players);
    for _ in 0..14 {
        app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(80));
        app.update();
        for (e, at, out, thick) in &runners {
            let now = app.world().get::<Transform>(*e).unwrap().translation;
            let left = (now - *at).dot(*out);
            let over = now.y > at.y + 1.0;
            assert!(over || left > *thick + BODY_RADIUS - 0.05, "{what}: through the wall at {at:.1}, {left:.2} m from its middle");
        }
    }
    assert!(runners.iter().filter(|(e, at, out, thick)| (app.world().get::<Transform>(*e).unwrap().translation - *at).dot(*out) < thick + 1.0).count() > runners.len() / 2, "{what}: hardly anybody ran");
    let _ = app.world().get::<Mover>(runners[0].0);
}
