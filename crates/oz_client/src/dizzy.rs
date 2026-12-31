//! Little things shared by every rig's animation: the ring of stars that spins over a head
//! knocked silly by a flash, and the springs that rock a body when it is hit.

use crate::art::Baked;
use bevy::{light::NotShadowCaster, prelude::*};
use oz_core::model::{BlockModel, Paint};
use std::f32::consts::TAU;

/// How many stars circle a dazed head.
pub const STARS: usize = 4;

/// One four-pointed sparkle, flat, facing every way at once (two crossed sheets).
pub fn star_model() -> BlockModel {
    let (r, t) = (0.055, 0.016);
    let mut m = BlockModel::new();
    for (a, b) in [([-r, 0.0, 0.0], [r, 0.0, 0.0]), ([0.0, -r, 0.0], [0.0, r, 0.0]), ([0.0, 0.0, -r], [0.0, 0.0, r])] {
        m = m.segment(Paint::Glow, a, b, t);
    }
    let d = r * 0.55;
    m.segment(Paint::Spark, [-d, -d, 0.0], [d, d, 0.0], t * 0.8).segment(Paint::Spark, [d, -d, 0.0], [-d, d, 0.0], t * 0.8)
}

/// A hidden ring of stars over a head (a child of `parent`, `height` above it), and its stars.
pub fn spawn_stars(commands: &mut Commands, art: &crate::art::Art, star: &Baked, parent: Entity, height: f32) -> Entity {
    let ring = commands.spawn((Transform::from_xyz(0.0, height, 0.0), Visibility::Hidden, ChildOf(parent))).id();
    for k in 0..STARS {
        let a = k as f32 / STARS as f32 * TAU;
        let at = Vec3::new(a.cos(), 0.0, a.sin()) * 0.24;
        let one = commands.spawn((Transform::from_translation(at), Visibility::Inherited, ChildOf(ring))).id();
        if let Some(mesh) = &star.unlit {
            commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(art.unlit.clone()), NotShadowCaster, ChildOf(one)));
        }
        if let Some(mesh) = &star.lit {
            commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(art.lit.clone()), NotShadowCaster, ChildOf(one)));
        }
    }
    ring
}

/// Spins and bobs a ring of stars, shown while `dazed` (seconds left) is above zero; the
/// ring shrinks away over the last half second.
pub fn spin_stars(ring: Entity, dazed: f32, t: f32, transforms: &mut Query<&mut Transform, impl bevy::ecs::query::QueryFilter>, visibility: &mut Query<&mut Visibility, impl bevy::ecs::query::QueryFilter>) {
    let show = dazed > 0.0;
    if let Ok(mut v) = visibility.get_mut(ring) {
        let wanted = if show { Visibility::Inherited } else { Visibility::Hidden };
        if *v != wanted {
            *v = wanted;
        }
    }
    if !show {
        return;
    }
    if let Ok(mut ring) = transforms.get_mut(ring) {
        ring.rotation = Quat::from_rotation_y(t * 4.2) * Quat::from_rotation_x((t * 2.3).sin() * 0.25);
        ring.scale = Vec3::splat((dazed * 2.0).clamp(0.05, 1.0));
    }
}

/// A damped spring toward zero, for the jolt of a hit: kick its velocity, it swings and settles.
#[derive(Clone, Copy, Default, Debug)]
pub struct Jolt {
    pub value: f32,
    pub velocity: f32,
}

impl Jolt {
    pub fn kick(&mut self, by: f32) {
        self.velocity += by;
    }

    pub fn update(&mut self, stiffness: f32, damping: f32, dt: f32) -> f32 {
        // Semi-implicit Euler in a couple of steps keeps it steady at low frame rates.
        let steps = if dt > 1.0 / 60.0 { 2 } else { 1 };
        let h = dt / steps as f32;
        for _ in 0..steps {
            self.velocity += (-stiffness * self.value - damping * self.velocity) * h;
            self.value += self.velocity * h;
        }
        self.value
    }
}

/// How dazed a robot or husk at `eye`, looking along `look`, is left by a flash at `at`
/// (seconds), or none if it was out of range or behind a wall. The same rule the server
/// uses for bots, so everyone sees stars over the same heads.
pub fn flash_daze(eye: Vec3, look: Vec3, at: Vec3, radius: f32, seconds: f32, statics: &oz_sim::prelude::Statics) -> Option<f32> {
    let to = at - eye;
    let distance = to.length();
    if distance >= radius || statics.raycast(eye, to / distance.max(1e-3), distance).is_some() {
        return None;
    }
    let facing = (look.dot(to / distance.max(1e-3)) + 1.0) * 0.5;
    Some(seconds * (1.0 - distance / radius) * (0.35 + 0.65 * facing))
}

/// Stars circling the top of your own screen after a flashbang, fading with the daze.
pub struct DizzyPlugin;

impl Plugin for DizzyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(oz_sim::prelude::MatchPhase::Active), spawn_screen_stars)
            .add_systems(Update, screen_stars.run_if(in_state(oz_sim::prelude::MatchPhase::Active)));
        // Dev switch: `OPNIX_FLASH_TEST=1` sets off a flashbang in front of you every eight
        // seconds, for checking the screen stars, the wooziness and dazed husks and robots.
        if std::env::var_os("OPNIX_FLASH_TEST").is_some() {
            app.add_systems(Update, flash_test.run_if(in_state(oz_sim::prelude::MatchPhase::Active)));
        }
    }
}

fn flash_test(time: Res<Time>, mut next: Local<f32>, camera: Query<&GlobalTransform, With<crate::view::WorldCamera>>, mut fx: MessageWriter<oz_sim::prelude::FxEvent>) {
    let now = time.elapsed_secs();
    if *next == 0.0 {
        *next = now + 4.0;
    }
    let Ok(eye) = camera.single() else { return };
    if now >= *next {
        *next = now + 8.0;
        fx.write(oz_sim::prelude::FxEvent::Flash { at: eye.translation() + eye.forward() * 4.0, radius: 12.0, seconds: 4.0 });
    }
}

#[derive(Component)]
struct ScreenStar(usize);

const STAR_GOLD: Color = Color::srgb(1.0, 0.68, 0.12);

fn spawn_screen_stars(mut commands: Commands) {
    for k in 0..5 {
        commands
            .spawn((
                oz_sim::prelude::MatchEntity,
                ScreenStar(k),
                Node { position_type: PositionType::Absolute, width: Val::Px(22.0), height: Val::Px(22.0), ..default() },
                Visibility::Hidden,
                // Over the flash's whiteout (the hurt overlay), so they circle as it clears.
                GlobalZIndex(crate::layers::CURTAIN),
            ))
            .with_children(|star| {
                for (w, h, l, t) in [(22.0, 5.0, 0.0, 8.5), (5.0, 22.0, 8.5, 0.0)] {
                    star.spawn((
                        Node { position_type: PositionType::Absolute, left: Val::Px(l), top: Val::Px(t), width: Val::Px(w), height: Val::Px(h), ..default() },
                        BackgroundColor(STAR_GOLD),
                    ));
                }
            });
    }
}

fn screen_stars(
    time: Res<Time>,
    view: Res<crate::view::ViewState>,
    me: Query<&oz_sim::prelude::Health, With<oz_sim::prelude::LocalPlayer>>,
    mut stars: Query<(&ScreenStar, &mut Node, &mut Visibility, &mut UiTransform, &Children)>,
    mut bars: Query<&mut BackgroundColor>,
) {
    let alive = me.single().is_ok_and(|h| h.alive());
    let dazed = if alive { view.blind } else { 0.0 };
    let t = time.elapsed_secs();
    for (star, mut node, mut visible, mut transform, children) in &mut stars {
        let show = dazed > 0.05;
        let wanted = if show { Visibility::Inherited } else { Visibility::Hidden };
        if *visible != wanted {
            *visible = wanted;
        }
        if !show {
            continue;
        }
        let a = t * 2.4 + star.0 as f32 / 5.0 * TAU;
        node.left = Val::Percent(50.0 + a.cos() * 9.0);
        node.top = Val::Percent(16.0 + a.sin() * 3.5);
        transform.rotation = Rot2::radians(t * 3.0 + star.0 as f32);
        // In front of the circle they are bigger and brighter.
        let near = 0.75 + 0.25 * a.sin();
        transform.scale = Vec2::splat(near * dazed.clamp(0.0, 1.0));
        let alpha = (dazed * 1.2).clamp(0.0, 0.95) * near;
        for child in children.iter() {
            if let Ok(mut colour) = bars.get_mut(child) {
                colour.0 = STAR_GOLD.with_alpha(alpha);
            }
        }
    }
}
