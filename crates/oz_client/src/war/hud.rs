//! The battlefield's own bits of the HUD: supplies, the vehicle you are in, where its gun
//! really points, what you are about to build, and the key chips for all of it.

use super::{Riding, field_key};
use crate::{
    ClientSet,
    bindings::Action,
    hud::set,
    input::Controls,
    settings::Settings,
    stations::Placement,
    ui::{self, Screen},
    view::WorldCamera,
};
use bevy::prelude::*;
use oz_sim::{
    prelude::*,
    war::vehicle::{EMPTY, Gun, SEATS, VehicleBody},
};

const BACK: Color = Color::srgba(0.02, 0.04, 0.06, 0.62);
const EDGE: Color = Color::srgba(0.30, 0.40, 0.42, 0.8);
const OFF: Color = Color::srgba(0.45, 0.88, 0.95, 0.14);
const GOLD: Color = Color::srgb(1.0, 0.80, 0.36);
const BAR: f32 = 236.0;

#[derive(Component, Clone, Copy, PartialEq)]
enum Bit {
    Supplies,
    Count,
    Gain,
    MenuKey,
    Vehicle,
    Name,
    Armour,
    Load,
    LoadTrack,
    LoadWord,
    Seat(usize),
    /// Where the big gun points while it catches up with the crosshair.
    Gunsight,
    Plan,
    PlanWhy,
}

/// Key chips for the strip on the left; `only`: nothing else applies here.
#[derive(Resource, Default, Clone, PartialEq)]
pub struct Chips {
    pub list: Vec<(String, String)>,
    pub only: bool,
}

pub struct WarHudPlugin;

impl Plugin for WarHudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Chips>()
            .add_systems(OnEnter(MatchPhase::Active), (spawn, |mut chips: ResMut<Chips>| *chips = Chips::default()))
            .add_systems(Update, (chips, update, gunsight).in_set(ClientSet::Present).after(crate::view::FollowPlayer).run_if(in_state(MatchPhase::Active)).run_if(oz_sim::war::motorised));
    }
}

fn text(size: f32, color: Color) -> impl Bundle {
    (Text::new(""), TextFont { font_size: FontSize::Px(size), ..default() }, TextColor(color), TextShadow::default())
}

fn spawn(mut commands: Commands) {
    let boxed = |node: Node| (Node { border: UiRect::all(Val::Px(2.0)), ..node }, BackgroundColor(BACK), BorderColor::all(EDGE), GlobalZIndex(crate::layers::MODE));
    commands
        .spawn((MatchEntity, Bit::Supplies, Visibility::Hidden, boxed(Node { position_type: PositionType::Absolute, left: Val::Px(338.0), bottom: Val::Px(20.0), padding: UiRect::axes(Val::Px(12.0), Val::Px(7.0)), flex_direction: FlexDirection::Column, row_gap: Val::Px(3.0), ..default() })))
        .with_children(|p| {
            p.spawn((Text::new("SUPPLIES"), TextFont { font_size: FontSize::Px(11.0), ..default() }, TextColor(ui::DIM)));
            p.spawn(Node { column_gap: Val::Px(8.0), align_items: AlignItems::Baseline, ..default() }).with_children(|row| {
                row.spawn((Bit::Count, text(25.0, GOLD)));
                row.spawn((Bit::Gain, text(15.0, ui::GOOD)));
            });
            p.spawn((Bit::MenuKey, text(12.0, ui::ACCENT)));
        });
    let wide = |bottom: Val| Node { position_type: PositionType::Absolute, bottom, width: Val::Percent(100.0), justify_content: JustifyContent::Center, ..default() };
    commands.spawn((MatchEntity, Bit::Vehicle, Visibility::Hidden, wide(Val::Px(20.0)), GlobalZIndex(crate::layers::MODE))).with_children(|p| {
        p.spawn((Node { border: UiRect::all(Val::Px(2.0)), padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)), flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), margin: UiRect::left(Val::Px(190.0)), ..default() }, BackgroundColor(BACK), BorderColor::all(EDGE))).with_children(|p| {
            p.spawn((Bit::Name, text(15.0, ui::TEXT)));
            p.spawn((Node { width: Val::Px(BAR), height: Val::Px(9.0), ..default() }, BackgroundColor(OFF))).with_children(|t| {
                t.spawn((Bit::Armour, Node { height: Val::Percent(100.0), ..default() }, BackgroundColor(ui::GOOD)));
            });
            p.spawn(Node { column_gap: Val::Px(6.0), align_items: AlignItems::Center, height: Val::Px(13.0), ..default() }).with_children(|row| {
                for i in 0..SEATS {
                    row.spawn((Bit::Seat(i), Node { width: Val::Px(15.0), height: Val::Px(11.0), border: UiRect::all(Val::Px(1.0)), ..default() }, BackgroundColor(OFF), BorderColor::all(EDGE)));
                }
                row.spawn((Bit::LoadTrack, Node { width: Val::Px(96.0), height: Val::Px(7.0), margin: UiRect::left(Val::Px(8.0)), ..default() }, BackgroundColor(OFF))).with_children(|t| {
                    t.spawn((Bit::Load, Node { height: Val::Percent(100.0), ..default() }, BackgroundColor(GOLD)));
                });
                row.spawn((Bit::LoadWord, text(11.0, GOLD)));
            });
        });
    });
    commands.spawn((
        MatchEntity,
        Bit::Gunsight,
        Visibility::Hidden,
        Node { position_type: PositionType::Absolute, width: Val::Px(26.0), height: Val::Px(26.0), margin: UiRect::new(Val::Px(-13.0), Val::ZERO, Val::Px(-13.0), Val::ZERO), border: UiRect::all(Val::Px(2.0)), border_radius: BorderRadius::all(Val::Px(13.0)), ..default() },
        BorderColor::all(GOLD),
        GlobalZIndex(crate::layers::GUN_MARK),
    ));
    commands.spawn((MatchEntity, Node { top: Val::Percent(19.0), ..wide(Val::Auto) }, GlobalZIndex(crate::layers::MODE))).with_children(|p| {
        p.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(4.0), ..default() }).with_children(|p| {
            p.spawn((Bit::Plan, text(19.0, ui::TEXT)));
            p.spawn((Bit::PlanWhy, text(15.0, ui::WARN)));
        });
    });
}

/// What the Use button and friends do here.
#[allow(clippy::too_many_arguments)]
fn chips(
    state: Res<MatchState>,
    (controls, settings, riding, placing, context): (Res<Controls>, Res<Settings>, Res<Riding>, Res<Placement>, Res<crate::use_action::UseContext>),
    me: Query<&Transform, With<LocalPlayer>>,
    mut chips: ResMut<Chips>,
) {
    use crate::use_action::UseTarget;
    let key = |action: Action, pad: GamepadButton| if controls.gamepad { controls.pad(pad) } else { settings.bindings.label(action) };
    let mut list = Vec::new();
    let mut only = false;
    if placing.work.is_some() {
        only = true;
        list.push((key(Action::Fire, GamepadButton::RightTrigger2), "PUT IT UP".to_string()));
        list.push((key(Action::Reload, GamepadButton::North), "TURN IT".to_string()));
        list.push((key(Action::Aim, GamepadButton::LeftTrigger2), "DONE".to_string()));
    } else if riding.mine
        && let Some((id, kind, seat)) = riding.seat
    {
        only = true;
        let gun = kind.spec().seats[seat].gun;
        match gun {
            Gun::None | Gun::Own => {}
            _ => {
                list.push((key(Action::Fire, GamepadButton::RightTrigger2), if gun == Gun::Rockets { "ROCKETS" } else { "FIRE" }.into()));
                // (Four lines fit: a driver needs the brake more.)
                if (seat != 0 || !kind.mobile()) && !gun.fixed() {
                    list.push((key(Action::Aim, GamepadButton::LeftTrigger2), "ZOOM".into()));
                }
            }
        }
        if gun == Gun::Strafe {
            list.push((key(Action::Gear, GamepadButton::RightTrigger), "BOMBS".into()));
        }
        if kind.flies() && seat == 0 {
            list.push((key(Action::Jump, GamepadButton::South), "UP".into()));
            list.push((key(Action::Sprint, GamepadButton::LeftThumb), "DOWN".into()));
        }
        if kind.flies() && seat == 0 {
            list.push((key(Action::Melee, GamepadButton::RightThumb), "FLARES".into()));
        }
        let up = state.war.vehicle(id).is_some_and(|v| v.aloft);
        list.push((key(Action::Interact, GamepadButton::West), if up { "BAIL OUT" } else if kind.mobile() { "GET OUT" } else { "LET GO" }.into()));
        if kind.mobile() && !kind.flies() && seat == 0 {
            list.push((key(Action::Jump, GamepadButton::South), "BRAKE".into()));
        }
        if state.war.vehicle(id).is_some_and(|v| v.free_seat(seat + 1).is_some()) {
            list.push((key(Action::Crouch, GamepadButton::East), "NEXT SEAT".into()));
        }
    } else if let UseTarget::Vehicle(id) = context.target
        && let Some(v) = state.war.vehicle(id)
    {
        let spec = v.spec();
        let seat = me.single().ok().and_then(|at| v.seat_beside(at.translation)).unwrap_or(0);
        let what = match (v.kind.mobile(), seat) {
            (false, _) => format!("TAKE THE {}", spec.name),
            (true, 0) => format!("{} THE {}", if spec.air.is_some() { "FLY" } else { "DRIVE" }, spec.name),
            (true, s) => format!("GET IN: {}", spec.seats[s].name),
        };
        list.push((key(Action::Interact, GamepadButton::West), what));
    }
    chips.set_if_neq(Chips { list, only });
}

#[allow(clippy::too_many_arguments)]
fn update(
    time: Res<Time>,
    (state, map, rules): (Res<MatchState>, Res<Map>, Res<oz_sim::state::Rules>),
    (screen, controls, settings, riding, placing, killcam): (Res<Screen>, Res<Controls>, Res<Settings>, Res<Riding>, Res<Placement>, Res<crate::killcam::KillCam>),
    me: Query<(&Player, &Health), With<LocalPlayer>>,
    mut nodes: Query<(&Bit, &mut Node, Option<&mut BackgroundColor>, Option<&mut BorderColor>, Option<&mut Visibility>), Without<Text>>,
    mut texts: Query<(&Bit, &mut Text, &mut TextColor)>,
    mut gain: Local<(u16, i32, f32)>,
) {
    let Ok((me, health)) = me.single() else { return };
    let playing = matches!(*screen, Screen::None | Screen::Chat) && !killcam.playing();
    let funds = state.war.funds(me.id);
    // Supplies coming in add up on screen for a moment before they fade.
    let (had, sum, left) = &mut *gain;
    if funds != *had {
        let step = i32::from(funds) - i32::from(*had);
        *sum = if *left > 0.0 && step.signum() == sum.signum() { *sum + step } else { step };
        *left = 2.2;
        *had = funds;
    }
    *left = (*left - time.delta_secs()).max(0.0);
    let ride = riding.seat.and_then(|(id, _, seat)| state.war.vehicle(id).map(|v| (v, seat)));
    let big = ride.is_some_and(|(v, _)| v.spec().seats.iter().any(|s| matches!(s.gun, Gun::Cannon(..)) || s.gun.magazine().is_some()));
    for (bit, mut node, back, edge, shown) in &mut nodes {
        let on = match bit {
            Bit::Supplies => Some(playing && health.alive() && rules.battle),
            Bit::Vehicle => Some(playing && ride.is_some()),
            _ => None,
        };
        if let (Some(on), Some(mut shown)) = (on, shown) {
            shown.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
        }
        let Some((v, seat)) = ride else { continue };
        match *bit {
            Bit::Armour => {
                let left = (v.hp / v.spec().hp).clamp(0.0, 1.0);
                set(&mut node.width, Val::Percent((left * 100.0).ceil()));
                if let Some(mut back) = back {
                    set(&mut back.0, if left > 0.5 { ui::GOOD } else if left > 0.25 { GOLD } else { ui::WARN });
                }
            }
            Bit::LoadTrack => set(&mut node.display, if big { Display::Flex } else { Display::None }),
            Bit::Load => set(&mut node.width, Val::Percent((v.loaded.clamp(0.0, 1.0) * 100.0).round())),
            Bit::Seat(i) => {
                set(&mut node.display, if i < v.spec().seats.len() && v.kind.mobile() { Display::Flex } else { Display::None });
                if let Some(mut back) = back {
                    set(&mut back.0, if i == seat { ui::TEXT } else if v.seats[i] != EMPTY { ui::ACCENT } else { OFF });
                }
                if let Some(mut edge) = edge {
                    set(&mut *edge, BorderColor::all(if i == seat { ui::TEXT } else { EDGE }));
                }
            }
            _ => {}
        }
    }
    let field = field_key(&controls, &settings);
    for (bit, mut text, mut color) in &mut texts {
        let wanted = match bit {
            Bit::Count => funds.to_string(),
            Bit::Gain => {
                set(&mut color.0, if *sum > 0 { ui::GOOD } else { ui::DIM }.with_alpha((*left * 1.4).min(1.0)));
                if *left > 0.0 { format!("{sum:+}") } else { String::new() }
            }
            Bit::MenuKey => format!("[{field}] BUILD, BUY, MAP"),
            // (Flying: how high and how fast instead of the seat's name.)
            Bit::Name if ride.is_some_and(|(v, _)| v.aloft) => ride.map_or(String::new(), |(v, _)| {
                let up = v.pos.y - map.height(v.pos.x, v.pos.z).max(map.water);
                format!("{}   {:.0} KM/H   {:.0} M UP", v.spec().name, v.vel.length() * 3.6, up.max(0.0))
            }),
            Bit::Name => ride.map_or(String::new(), |(v, seat)| if v.kind.mobile() { format!("{}  -  {}", v.spec().name, v.spec().seats[seat].name) } else { v.spec().name.to_string() }),
            Bit::LoadWord => ride.filter(|_| big).map_or(String::new(), |(v, _)| if v.loaded >= 1.0 { "READY" } else { "LOADING" }.into()),
            Bit::Plan => placing.work.filter(|_| playing).map_or(String::new(), |kind| format!("{}   {} SUPPLIES", kind.def().name, kind.def().cost)),
            Bit::PlanWhy => placing.work.filter(|_| playing).and(placing.why).unwrap_or("").to_string(),
            _ => continue,
        };
        set(&mut text.0, wanted);
    }
}

/// A ring over the spot a slow gun points at right now.
fn gunsight(
    riding: Res<Riding>,
    screen: Res<Screen>,
    (map, statics): (Res<Map>, Res<Statics>),
    bodies: Query<(&VehicleBody, &Transform)>,
    look: Query<&PlayerInput, With<LocalPlayer>>,
    camera: Query<(&Camera, &Transform), With<WorldCamera>>,
    mut ring: Query<(&Bit, &mut Node, &mut Visibility)>,
    killcam: Res<crate::killcam::KillCam>,
) {
    let Ok((camera, eye)) = camera.single() else { return };
    let spot = riding
        .seat
        .filter(|(_, kind, seat)| (*screen == Screen::None || killcam.playing()) && (kind.spec().seats[*seat].gun.fixed() || kind.spec().turret == *seat && matches!(kind.spec().seats[*seat].gun, Gun::Cannon(..) | Gun::Autocannon)))
        .and_then(|(id, _, seat)| {
            let (body, place) = bodies.iter().find(|(b, _)| b.id == id)?;
            let (yaw, pitch) = if body.kind.spec().seats[seat].gun.fixed() { oz_sim::war::air::fixed_aim(body.kind, body.yaw, body.nose, killcam.pov.map(|p| p.pitch).or(look.single().ok().map(|i| i.pitch)).unwrap_or(0.0)) } else { (body.turret, body.pitch) };
            let muzzle = body.muzzle(place, seat, yaw, pitch);
            let along = Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0) * Vec3::NEG_Z;
            let far = map.raycast(muzzle, along, 400.0);
            let far = statics.raycast(muzzle, along, far).map_or(far, |(d, _)| d);
            // (The camera has only just moved: its own transform, not last frame's.)
            camera.world_to_ndc(&GlobalTransform::from(*eye), muzzle + along * far)
        })
        .filter(|p| p.z > 0.0 && p.x.abs() < 1.0 && p.y.abs() < 1.0);
    for (bit, mut node, mut shown) in &mut ring {
        if *bit != Bit::Gunsight {
            continue;
        }
        shown.set_if_neq(if spot.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(p) = spot {
            set(&mut node.left, Val::Percent((p.x + 1.0) * 50.0));
            set(&mut node.top, Val::Percent((1.0 - p.y) * 50.0));
        }
    }
}
