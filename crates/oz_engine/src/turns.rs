//! Lamps draw their shadows only when these change, and then one after the other.
//!
//! Bevy draws everything a lamp shines on again for every shadow in every frame, though a room mostly
//! stands still. With this, a lamp's shadows are drawn when something moves in its light, when it
//! turns itself, and now and then in any case; and when many are due, only a few in each frame,
//! those that have waited longest first. A shadow that comes a frame or two late is not seen.
//!
//! For round lamps and spots. A sun's shadows follow the eye, so they are new in every frame.
//! Things that a shader moves (grass in the wind) are not noticed to have moved; with many of those
//! in a lamp's light, do without this.

use bevy::{
    core_pipeline::{Core3d, schedule::RootNonCameraView},
    camera::visibility::{CubemapVisibleEntities, VisibilitySystems, VisibleMeshEntities},
    ecs::{entity::EntityHashMap, schedule::ScheduleLabel},
    light::SimulationLightSystems,
    pbr::{LightEntity, ShadowView, ViewShadowBindings},
    prelude::*,
    render::{Render, RenderApp, RenderSystems, extract_resource::{ExtractResource, ExtractResourcePlugin}, render_resource::TextureId, view::ExtractedView},
};

/// How many lamps may draw their shadows in one frame.
#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub struct Turns(pub usize);

impl Default for Turns {
    fn default() -> Self {
        Self(2)
    }
}

/// After so many frames shadows are drawn even if nothing moved: what was still being loaded the
/// last time is there by now.
const AT_LAST: u32 = 60;

/// The lamps whose turn it is.
#[derive(Resource, Clone, Default, ExtractResource)]
#[extract_app(RenderApp)]
struct Due(Vec<Entity>);

/// What a lamp's shadows were last drawn of.
#[derive(Default, Clone, Copy)]
struct Drawn {
    /// Frames since then.
    waited: u32,
    /// Something has moved since.
    stale: bool,
    /// Which things were in its light.
    of: u64,
}

/// Those that go first: who has never been drawn, then who has waited longest.
fn choose(mut stale: Vec<(Entity, u32)>, most: usize) -> Vec<Entity> {
    stale.sort_by_key(|(e, waited)| (std::cmp::Reverse(*waited), *e));
    stale.truncate(most.max(1));
    stale.into_iter().map(|s| s.0).collect()
}

/// Which things, in any order.
fn sum(things: impl Iterator<Item = Entity>) -> u64 {
    things.fold(0, |sum, e| sum.wrapping_add(e.to_bits().wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(29)))
}

type Lamps<'w, 's> = Query<'w, 's, (Entity, Option<&'static PointLight>, Option<&'static SpotLight>, Option<&'static CubemapVisibleEntities>, Option<&'static VisibleMeshEntities>), Or<(With<PointLight>, With<SpotLight>)>>;

fn take_turns(turns: Res<Turns>, lamps: Lamps, moved: Query<(), Or<(Changed<GlobalTransform>, Changed<Mesh3d>)>>, mut due: ResMut<Due>, mut drawn: Local<EntityHashMap<Drawn>>) {
    let mut now = EntityHashMap::<Drawn>::default();
    let mut all = Vec::new();
    for (lamp, round, spot, cube, seen) in &lamps {
        if !(round.is_some_and(|l| l.shadow_maps_enabled) || spot.is_some_and(|l| l.shadow_maps_enabled)) {
            continue;
        }
        all.clear();
        match cube.filter(|_| round.is_some()) {
            Some(cube) => all.extend((0..6).flat_map(|side| cube.get(side).entities.iter().copied())),
            None => all.extend(seen.into_iter().flat_map(|seen| seen.entities.iter().copied())),
        }
        let of = sum(all.iter().copied());
        let before = drawn.get(&lamp).copied().unwrap_or(Drawn { waited: AT_LAST, stale: true, of });
        let stale = before.stale || before.of != of || before.waited >= AT_LAST || moved.contains(lamp) || all.iter().any(|e| moved.contains(*e));
        now.insert(lamp, Drawn { waited: before.waited.saturating_add(1), stale, of });
    }
    // Another lamp on or off: they stand elsewhere in the picture they share, and all are drawn.
    let same = now.len() == drawn.len() && now.keys().all(|lamp| drawn.contains_key(lamp));
    let stale = now.iter().filter(|(_, d)| d.stale || !same).map(|(e, d)| (*e, d.waited)).collect();
    let chosen = choose(stale, if same { turns.0 } else { usize::MAX });
    for lamp in &chosen {
        if let Some(d) = now.get_mut(lamp) {
            (d.waited, d.stale) = (0, false);
        }
    }
    *drawn = now;
    if due.0 != chosen {
        due.0 = chosen;
    }
}

/// A shadow that is not due is left out of the frame, and what was drawn before stays where it is.
fn skip(mut commands: Commands, due: Res<Due>, shadows: Query<(Entity, &LightEntity, &ExtractedView, Has<RootNonCameraView>), With<ShadowView>>, maps: Query<&ViewShadowBindings>, mut last: Local<Vec<TextureId>>) {
    // (In a new picture nothing has been drawn yet.)
    let mut pictures: Vec<_> = maps.iter().flat_map(|m| [m.point_light_depth_texture.id(), m.directional_light_depth_texture.id()]).collect();
    pictures.dedup();
    let new = *last != pictures;
    *last = pictures;
    for (shadow, lamp, view, drawn) in &shadows {
        if matches!(lamp, LightEntity::Directional { .. }) {
            continue;
        }
        let draw = new || due.0.contains(&view.retained_view_entity.main_entity.id());
        if draw && !drawn {
            commands.entity(shadow).insert(RootNonCameraView(Core3d.intern()));
        } else if !draw && drawn {
            commands.entity(shadow).remove::<RootNonCameraView>();
        }
    }
}

/// For games whose lamps throw shadows. [`Turns`] says how many in one frame.
pub struct TurnsPlugin;

impl Plugin for TurnsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Turns>()
            .init_resource::<Due>()
            .add_plugins(ExtractResourcePlugin::<Due>::default())
            .add_systems(PostUpdate, take_turns.after(SimulationLightSystems::CheckLightVisibility).after(VisibilitySystems::CheckVisibility));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(Render, skip.in_set(RenderSystems::PrepareBindGroups));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_waited_longest_goes_first_and_nobody_waits_for_good() {
        let mut world = World::new();
        let lamps: Vec<_> = (0..5).map(|_| world.spawn_empty().id()).collect();
        assert_eq!(choose(vec![(lamps[0], 1), (lamps[1], 9), (lamps[2], 4)], 2), [lamps[1], lamps[2]]);
        let mut waited = [0; 5];
        for _ in 0..20 {
            let chosen = choose(lamps.iter().copied().zip(waited).collect(), 2);
            for (n, lamp) in lamps.iter().enumerate() {
                waited[n] = if chosen.contains(lamp) { 0 } else { waited[n] + 1 };
                assert!(waited[n] <= 3, "{waited:?}");
            }
        }
    }

    #[test]
    fn it_matters_which_things_are_in_the_light_but_not_in_what_order() {
        let mut world = World::new();
        let [a, b, c] = std::array::from_fn(|_| world.spawn_empty().id());
        assert_eq!(sum([a, b].into_iter()), sum([b, a].into_iter()));
        assert_ne!(sum([a, b].into_iter()), sum([a, c].into_iter()));
    }
}
