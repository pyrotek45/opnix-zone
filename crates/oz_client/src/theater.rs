//! Isolated, disk-backed presentation of an authoritative match archive.

use crate::{
    ClientSet,
    menu::EnterMatch,
    spectate::Spectate,
    ui::{self, Act, ActEvent, Order, Screen, ScreenRoot, UiDirty},
    view::{FollowPlayer, ViewState},
};
use bevy::{platform::collections::HashMap, prelude::*, ui::RelativeCursorPosition};
use oz_core::content::ShotLook;
use oz_sim::{
    combat::Impact,
    loot::Pickup,
    prelude::*,
    replay::{
        FighterFrame,
        archive::{ArchiveTimeline, SceneFrame},
    },
    session::new_arsenal,
};
use std::{io, path::Path};

const SPEEDS: [f32; 5] = [0.25, 0.5, 1.0, 1.5, 2.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TheaterAction {
    Toggle,
    Seek(i8),
    Speed,
    Subject(i8),
    Camera,
}

#[derive(Resource)]
pub struct Theater {
    timeline: ArchiveTimeline,
    time: f32,
    playing: bool,
    speed: usize,
    first_person: bool,
    jump: Option<f32>,
    subject_step: i8,
    error: Option<String>,
    samples: Option<(usize, SceneFrame, Option<SceneFrame>)>,
    fighters: HashMap<u8, Entity>,
    projectiles: HashMap<u32, Entity>,
    enemies: HashMap<u32, Entity>,
    pickups: HashMap<u32, Entity>,
}

impl Theater {
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        let timeline = ArchiveTimeline::open(path)?;
        let (time, _) = timeline.range();
        Ok(Self {
            timeline,
            time,
            playing: true,
            speed: 2,
            first_person: true,
            jump: None,
            subject_step: 0,
            error: None,
            samples: None,
            fighters: HashMap::default(),
            projectiles: HashMap::default(),
            enemies: HashMap::default(),
            pickups: HashMap::default(),
        })
    }
}

pub struct TheaterPlugin;

impl Plugin for TheaterPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, launch.run_if(resource_exists::<Theater>))
            .add_systems(
                OnEnter(MatchPhase::Active),
                enter.after(EnterMatch).run_if(resource_exists::<Theater>),
            )
            .add_systems(
                OnExit(MatchPhase::Active),
                close.run_if(resource_exists::<Theater>),
            )
            .add_systems(
                Update,
                controls
                    .in_set(ClientSet::Input)
                    .after(ui::UiInteract)
                    .run_if(in_state(MatchPhase::Active))
                    .run_if(resource_exists::<Theater>),
            )
            .add_systems(
                Update,
                (present, status)
                    .chain()
                    .in_set(ClientSet::Present)
                    .before(FollowPlayer)
                    .run_if(in_state(MatchPhase::Active))
                    .run_if(resource_exists::<Theater>),
            );
    }
}

fn launch(theater: Res<Theater>, mut pending: ResMut<PendingMatch>) {
    pending.0 = Some(MatchSetup {
        rules: theater.timeline.header().rules.clone(),
        role: NetRole::Client,
        link: NetLink::None,
        player_name: String::new(),
        local_player: None,
        local_team: 0,
        carry: None,
    });
}

fn enter(mut screen: ResMut<Screen>, mut dirty: ResMut<UiDirty>) {
    *screen = Screen::Theater;
    dirty.0 = true;
}

fn close(mut commands: Commands, mut time: ResMut<Time<Virtual>>) {
    time.unpause();
    time.set_relative_speed(1.0);
    commands.remove_resource::<Theater>();
}

fn controls(
    mut theater: ResMut<Theater>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    timeline: Query<&RelativeCursorPosition, With<TimelineBar>>,
    mut actions: MessageReader<ActEvent>,
    mut dirty: ResMut<UiDirty>,
    mut next: ResMut<NextState<MatchPhase>>,
) {
    let mut change = None;
    for ActEvent(act) in actions.read() {
        match act {
            Act::Theater(action) => change = Some(*action),
            Act::Leave | Act::Back => return end_match(&mut next),
            _ => {}
        }
    }
    if keys.just_pressed(KeyCode::Space) {
        change = Some(TheaterAction::Toggle);
    }
    let (first, last) = theater.timeline.range();
    let clicked = mouse
        .pressed(MouseButton::Left)
        .then(|| timeline.single().ok())
        .flatten()
        .filter(|cursor| cursor.cursor_over())
        .and_then(|cursor| cursor.normalized)
        .map(|cursor| first + (cursor.x + 0.5).clamp(0.0, 1.0) * (last - first));
    if let Some(at) = clicked {
        if (theater.time - at).abs() >= 0.001 {
            theater.jump = Some(at);
        }
        if theater.playing {
            theater.playing = false;
            dirty.0 = true;
        }
        return;
    }
    for (key, at) in [(KeyCode::Home, first), (KeyCode::End, last)] {
        if keys.just_pressed(key) {
            theater.jump = Some(at);
            return;
        }
    }
    let Some(action) = change else { return };
    match action {
        TheaterAction::Toggle => {
            if !theater.playing && theater.time >= theater.timeline.range().1 {
                theater.jump = Some(theater.timeline.range().0);
            }
            theater.playing = !theater.playing;
        }
        TheaterAction::Seek(amount) => theater.jump = Some(theater.time + f32::from(amount)),
        TheaterAction::Speed => theater.speed = (theater.speed + 1) % SPEEDS.len(),
        TheaterAction::Subject(step) => theater.subject_step = step,
        TheaterAction::Camera => theater.first_person = !theater.first_person,
    }
    dirty.0 = true;
}

type Fighter<'w> = (
    &'w mut Player,
    &'w mut Health,
    &'w mut Arsenal,
    &'w mut Mover,
    &'w mut PlayerInput,
    &'w mut Transform,
);

#[allow(clippy::too_many_arguments)]
fn present(
    mut theater: ResMut<Theater>,
    time: Res<Time<Real>>,
    content: Res<Content>,
    rules: Res<Rules>,
    mut state: ResMut<MatchState>,
    mut spectate: ResMut<Spectate>,
    mut view: ResMut<ViewState>,
    mut dirty: ResMut<UiDirty>,
    mut visuals: ResMut<Time<Virtual>>,
    mut commands: Commands,
    mut fx: MessageWriter<FxEvent>,
    mut fighters: Query<Fighter, (Without<Projectile>, Without<Enemy>, Without<Pickup>)>,
    mut projectiles: Query<(&mut Projectile, &mut Transform), (Without<Player>, Without<Pickup>)>,
    mut enemies: Query<
        (&mut Enemy, &mut Health, &mut Transform),
        (Without<Player>, Without<Projectile>, Without<Pickup>),
    >,
    mut pickups: Query<
        (&mut Pickup, &mut Transform),
        (Without<Player>, Without<Projectile>, Without<Enemy>),
    >,
    particles: Query<Entity, With<crate::fx::Particle>>,
) {
    let theater = &mut *theater;
    if theater.error.is_some() {
        return;
    }
    let (first, last) = theater.timeline.range();
    let before = theater.time;
    let jump = theater.jump.take();
    if let Some(time) = jump {
        theater.time = time.clamp(first, last);
        *view = ViewState::default();
        for entity in &particles {
            commands.entity(entity).try_despawn();
        }
    } else if theater.playing {
        theater.time = (before + time.delta_secs().min(0.10) * SPEEDS[theater.speed]).min(last);
    }
    if theater.time >= last && theater.playing {
        theater.playing = false;
        dirty.0 = true;
    }
    if theater.playing {
        visuals.unpause();
        visuals.set_relative_speed(SPEEDS[theater.speed]);
    } else {
        visuals.pause();
    }
    let index = theater.timeline.frame_index(theater.time);
    let loaded = (|| -> io::Result<()> {
        if theater
            .samples
            .as_ref()
            .is_none_or(|(sample, ..)| *sample != index)
        {
            let frame = theater.timeline.frame(index)?.ok_or_else(|| {
                io::Error::new(io::ErrorKind::UnexpectedEof, "replay frame missing")
            })?;
            *state = frame.frame.state.clone();
            theater.samples = Some((index, frame, theater.timeline.frame(index + 1)?));
        }
        if jump.is_none() && before != theater.time {
            for event in theater.timeline.events_between(before, theater.time)? {
                fx.write(event.event);
            }
        }
        Ok(())
    })();
    if let Err(error) = loaded {
        theater.error = Some(format!("REPLAY STOPPED  |  {error}"));
        theater.playing = false;
        visuals.pause();
        dirty.0 = true;
        return;
    }
    let Some((_, scene, following_scene)) = &theater.samples else {
        return;
    };
    let frame = &scene.frame;
    let following = following_scene.as_ref().map(|scene| &scene.frame);
    let fraction = following
        .as_ref()
        .filter(|next| next.time > frame.time)
        .map_or(0.0, |next| {
            ((theater.time - frame.time) / (next.time - frame.time)).clamp(0.0, 1.0)
        });
    theater.fighters.retain(|&id, entity| {
        keep_actor(
            &mut commands,
            *entity,
            frame.fighters.iter().any(|actor| actor.id == id),
        )
    });
    for sample in &frame.fighters {
        let sample = following
            .as_ref()
            .and_then(|next| next.fighters.iter().find(|actor| actor.id == sample.id))
            .map_or(*sample, |next| sample.interpolate(*next, fraction));
        if let Some((mut player, mut health, mut arsenal, mut mover, mut input, mut position)) =
            theater
                .fighters
                .get(&sample.id)
                .and_then(|entity| fighters.get_mut(*entity).ok())
        {
            update_fighter(
                &mut player,
                &mut health,
                &mut arsenal,
                &mut mover,
                &mut input,
                &mut position,
                sample,
            );
        } else {
            let name = frame
                .state
                .roster
                .iter()
                .find(|entry| entry.id == sample.id)
                .map_or_else(
                    || format!("ROBOT {}", sample.id),
                    |entry| entry.name.clone(),
                );
            let mut player = Player::new(sample.id, name, sample.team);
            let mut input = PlayerInput::default();
            let mut position = Transform::default();
            let mut arsenal = new_arsenal(&content, &rules);
            let mut mover = Mover::default();
            let mut health = sample.health;
            update_fighter(
                &mut player,
                &mut health,
                &mut arsenal,
                &mut mover,
                &mut input,
                &mut position,
                sample,
            );
            let entity = commands
                .spawn((MatchEntity, player, health, arsenal, mover, input, position))
                .id();
            theater.fighters.insert(sample.id, entity);
        }
    }

    theater.projectiles.retain(|&id, entity| {
        keep_actor(
            &mut commands,
            *entity,
            frame.projectiles.iter().any(|shot| shot.id == id),
        )
    });
    for sample in &frame.projectiles {
        let at = following
            .as_ref()
            .and_then(|next| next.projectiles.iter().find(|shot| shot.id == sample.id))
            .map_or(sample.at, |next| sample.at.lerp(next.at, fraction));
        if let Some((mut projectile, mut transform)) = theater
            .projectiles
            .get(&sample.id)
            .and_then(|entity| projectiles.get_mut(*entity).ok())
        {
            transform.translation = at;
            projectile.velocity = sample.velocity;
        } else {
            let shot = Projectile {
                velocity: sample.velocity,
                gravity: 0.0,
                damage: 0.0,
                splash: 0.0,
                look: ShotLook::from_index(sample.look),
                owner: sample.owner,
                team: sample.team,
                life: 0.0,
                effect: Impact::Blast,
            };
            let entity = commands
                .spawn((MatchEntity, shot, Transform::from_translation(at)))
                .id();
            theater.projectiles.insert(sample.id, entity);
        }
    }
    theater.enemies.retain(|&id, entity| {
        keep_actor(
            &mut commands,
            *entity,
            scene
                .enemies
                .binary_search_by_key(&id, |enemy| enemy.id)
                .is_ok(),
        )
    });
    for (index, sample) in scene.enemies.iter().enumerate() {
        // Husk poses and lost limbs, where the replay has them (format 6 on).
        let look = scene.looks.get(index).copied().unwrap_or_default();
        let next = following_scene
            .as_ref()
            .and_then(|next| {
                let index = next
                    .enemies
                    .binary_search_by_key(&sample.id, |enemy| enemy.id)
                    .ok()?;
                next.enemies.get(index)
            })
            .filter(|next| {
                sample.position.distance_squared(next.position) < 36.0
                    && sample.health.alive() == next.health.alive()
            });
        let position = next.map_or(sample.position, |next| {
            sample.position.lerp(next.position, fraction)
        });
        let rotation = next.map_or(sample.rotation, |next| {
            sample.rotation.slerp(next.rotation, fraction)
        });
        if let Some((mut enemy, mut health, mut transform)) = theater
            .enemies
            .get(&sample.id)
            .and_then(|entity| enemies.get_mut(*entity).ok())
        {
            enemy.attacks = sample.attacks;
            enemy.melee_progress = sample.melee_progress;
            enemy.pose = look.pose;
            enemy.limbs = look.limbs;
            *health = sample.health;
            transform.translation = position;
            transform.rotation = rotation;
        } else {
            let enemy = Enemy {
                kind: sample.kind,
                attacks: sample.attacks,
                melee_progress: sample.melee_progress,
                pose: look.pose,
                limbs: look.limbs,
                ..default()
            };
            let entity = commands
                .spawn((
                    MatchEntity,
                    enemy,
                    sample.health,
                    Transform::from_translation(position).with_rotation(rotation),
                ))
                .id();
            theater.enemies.insert(sample.id, entity);
        }
    }
    theater.pickups.retain(|&id, entity| {
        keep_actor(
            &mut commands,
            *entity,
            scene
                .pickups
                .binary_search_by_key(&id, |pickup| pickup.id)
                .is_ok(),
        )
    });
    for sample in &scene.pickups {
        let next = following_scene.as_ref().and_then(|next| {
            let index = next
                .pickups
                .binary_search_by_key(&sample.id, |pickup| pickup.id)
                .ok()?;
            next.pickups.get(index)
        });
        let position = next.map_or(sample.position, |next| {
            sample.position.lerp(next.position, fraction)
        });
        let rotation = next.map_or(sample.rotation, |next| {
            sample.rotation.slerp(next.rotation, fraction)
        });
        let pose = Transform::from_translation(position).with_rotation(rotation);
        if let Some((mut pickup, mut transform)) = theater
            .pickups
            .get(&sample.id)
            .and_then(|entity| pickups.get_mut(*entity).ok())
        {
            *pickup = sample.pickup;
            *transform = pose;
        } else {
            let entity = commands.spawn((MatchEntity, sample.pickup, pose)).id();
            theater.pickups.insert(sample.id, entity);
        }
    }
    spectate.first_person = theater.first_person;
    let step = std::mem::take(&mut theater.subject_step);
    if step != 0 {
        let current = spectate.target.and_then(|entity| {
            theater
                .fighters
                .iter()
                .find_map(|(&id, &actor)| (actor == entity).then_some(id))
        });
        let alive = frame.fighters.iter().filter(|actor| actor.health.alive());
        let chosen = if step < 0 {
            alive.min_by_key(|actor| (current.is_some_and(|id| actor.id >= id), u8::MAX - actor.id))
        } else {
            alive.min_by_key(|actor| (current.is_some_and(|id| actor.id <= id), actor.id))
        };
        if let Some(actor) = chosen {
            let name = frame
                .state
                .roster
                .iter()
                .find(|entry| entry.id == actor.id)
                .map_or("ROBOT", |entry| entry.name.as_str());
            spectate.pin(theater.fighters[&actor.id], name);
            view.set_recorded_subject(actor);
        }
    } else if jump.is_some()
        && let Some(target) = spectate.target
        && let Some(actor) = frame
            .fighters
            .iter()
            .find(|actor| theater.fighters.get(&actor.id) == Some(&target))
    {
        view.set_recorded_subject(actor);
    }
}

fn keep_actor(commands: &mut Commands, entity: Entity, present: bool) -> bool {
    if !present {
        commands.entity(entity).try_despawn();
    }
    present
}

pub(crate) fn update_fighter(
    player: &mut Player,
    health: &mut Health,
    arsenal: &mut Arsenal,
    mover: &mut Mover,
    input: &mut PlayerInput,
    position: &mut Transform,
    sample: FighterFrame,
) {
    *health = sample.health;
    player.team = sample.team;
    player.lost = sample.limbs_lost;
    player.limb_hp = sample.limb_health;
    player.flags = sample.flags;
    player.perk = sample.perk;
    player.gear = sample.gear;
    player.gear_left = sample.gear_left;
    *input = sample.input;
    input.weapon = sample.equipped_slot;
    arsenal.current = sample.equipped_slot;
    arsenal.shots = sample.shots;
    arsenal.reload = sample.reload;
    arsenal.reload_total = sample.reload_total;
    arsenal.reload_empty = sample.reload_empty;
    if let Some(state) = arsenal.weapons.get_mut(usize::from(sample.equipped_slot)) {
        *state = sample.equipped.unwrap_or_default();
    }
    mover.grounded = sample.grounded;
    mover.vertical = sample.velocity.y;
    mover.speed = sample.speed;
    position.translation = sample.feet;
    position.rotation = Quat::from_rotation_y(sample.input.yaw);
}

#[derive(Component)]
struct TheaterStatus;

#[derive(Component)]
struct TimelineBar;

#[derive(Component)]
struct TimelineFill;

fn status(
    theater: Res<Theater>,
    spectate: Res<Spectate>,
    mut labels: Query<&mut Text, With<TheaterStatus>>,
    mut fills: Query<&mut Node, With<TimelineFill>>,
) {
    let (first, last) = theater.timeline.range();
    let progress = ((theater.time - first) / (last - first).max(f32::EPSILON)).clamp(0.0, 1.0);
    let width = Val::Percent(progress * 100.0);
    for mut fill in &mut fills {
        if fill.width != width {
            fill.width = width;
        }
    }
    let value = theater.error.clone().unwrap_or_else(|| {
        format!(
            "{:05.1} / {:.1} S   {}   {}",
            theater.time - first,
            last - first,
            if theater.playing { "PLAYING" } else { "PAUSED" },
            spectate.name
        )
    });
    for mut text in &mut labels {
        if text.0 != value {
            text.0.clone_from(&value);
        }
    }
}

pub(crate) fn build(
    mut commands: Commands,
    theater: Option<Res<Theater>>,
    screen: Res<Screen>,
    dirty: Res<UiDirty>,
) {
    let (Screen::Theater, true, Some(theater)) = (&*screen, dirty.0, theater) else {
        return;
    };
    let mut order = Order::default();
    commands
        .spawn((
            ScreenRoot,
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(14.0),
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                ..default()
            },
            GlobalZIndex(crate::layers::TABLE),
        ))
        .with_children(|root| {
            root.spawn(ui::panel(640.0)).with_children(|panel| {
                ui::label(
                    panel,
                    format!(
                        "REPLAY  |  {}",
                        theater.timeline.header().rules.recipe.layout.title()
                    ),
                    21.0,
                    ui::TEXT,
                );
                panel.spawn((
                    TheaterStatus,
                    Text::default(),
                    TextFont::from_font_size(15.0),
                    TextColor(ui::ACCENT),
                ));
                panel
                    .spawn((
                        TimelineBar,
                        Interaction::None,
                        RelativeCursorPosition::default(),
                        BackgroundColor(Color::srgb(0.1, 0.14, 0.18)),
                        BorderColor::all(ui::DIM),
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(14.0),
                            border: UiRect::all(Val::Px(1.0)),
                            ..default()
                        },
                    ))
                    .with_children(|bar| {
                        bar.spawn((
                            TimelineFill,
                            BackgroundColor(ui::ACCENT),
                            Node {
                                height: Val::Percent(100.0),
                                width: Val::Percent(0.0),
                                ..default()
                            },
                        ));
                    });
                let controls = [
                    [
                        ("BACK 10 S", TheaterAction::Seek(-10)),
                        (
                            if theater.playing { "PAUSE" } else { "PLAY" },
                            TheaterAction::Toggle,
                        ),
                        ("FORWARD 10 S", TheaterAction::Seek(10)),
                    ],
                    [
                        ("PREVIOUS POV", TheaterAction::Subject(-1)),
                        (
                            if theater.first_person {
                                "FIRST PERSON"
                            } else {
                                "SHOULDER VIEW"
                            },
                            TheaterAction::Camera,
                        ),
                        ("NEXT POV", TheaterAction::Subject(1)),
                    ],
                ];
                for actions in controls {
                    panel.spawn(ui::row(8.0)).with_children(|row| {
                        for (label, action) in actions {
                            ui::sized_button(
                                row,
                                &mut order,
                                label,
                                Act::Theater(action),
                                None,
                                Val::Px(188.0),
                            );
                        }
                    });
                }
                panel.spawn(ui::row(8.0)).with_children(|row| {
                    ui::sized_button(
                        row,
                        &mut order,
                        format!("SPEED  {}X", SPEEDS[theater.speed]),
                        Act::Theater(TheaterAction::Speed),
                        None,
                        Val::Px(188.0),
                    );
                    ui::sized_button(row, &mut order, "BACK", Act::Leave, None, Val::Px(188.0));
                });
            });
        });
}
