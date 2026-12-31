//! The field menu: put works up, buy kit, and the battle map with everywhere you can deploy.
//! It opens on its key in play, and on the map by itself while you are down.

use crate::{
    ClientSet,
    input::Controls,
    lobby::TEAM_COLORS,
    settings::Settings,
    shop_ui::{self, Item, Price},
    stations::Placement,
    tactical::MinimapImage,
    ui::{self, Act, ActEvent, Order, Screen, UiDirty},
};
use bevy::prelude::*;
use oz_sim::{
    objective::letter,
    prelude::*,
    war::{KITS, WORKS, WarOrder, WorkKind, deploy, deploy_choices, vehicle},
};

pub const BUILD: usize = 0;
pub const BUY: usize = 1;
pub const MAP: usize = 2;
const PAGES: [&str; 3] = ["BUILD", "BUY", "MAP AND DEPLOYMENT"];
/// The battle map's side on screen.
const SIDE: f32 = 540.0;
/// Most places to come back at that the list beside the map has room for.
const LISTED: usize = 14;
const DOTS: usize = 128;

/// The line that counts down to coming back.
#[derive(Component)]
struct Countdown;

/// Someone (or something) on the map, moved every frame.
#[derive(Component)]
struct Dot(usize);

pub struct WarMenuPlugin;

impl Plugin for WarMenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            actions
                .in_set(ClientSet::Input)
                .after(crate::input::ReadDevices)
                .after(crate::stations::StationInput)
                .before(crate::menu::MenuActions)
                .run_if(in_state(MatchPhase::Active))
                .run_if(oz_sim::war::battle),
        )
        .add_systems(Update, live.after(crate::menu::BuildScreens).in_set(ClientSet::Present).run_if(in_state(MatchPhase::Active)).run_if(oz_sim::war::battle));
    }
}

/// What a deployment choice is called, and where it is.
fn place(state: &MatchState, map: &Map, team: u8, choice: u16) -> Option<(String, String, Vec2)> {
    let base = |team: u8| oz_sim::player::base_centre(map, team);
    let name = |i: usize| map.war.as_ref().and_then(|w| w.points.get(i)).map_or("", |p| p.0);
    Some(match choice {
        deploy::AUTO => ("AS NEAR THE FIGHTING AS IS SAFE".into(), "Picked for you each time".into(), base(team)?),
        deploy::HQ => ("HEADQUARTERS".into(), "Always open. The motor pool is here".into(), base(team)?),
        c if c >= deploy::CARRIER => {
            let v = state.war.vehicle(c - deploy::CARRIER)?;
            ("TROOP CARRIER".into(), "Beside your side's carrier, wherever it is".into(), v.pos.xz())
        }
        c if c >= deploy::GARRISON => {
            let w = state.war.works.iter().find(|w| w.id == c - deploy::GARRISON)?;
            let near = state.obj.points.iter().enumerate().min_by(|(_, a), (_, b)| a.at.distance(w.at).total_cmp(&b.at.distance(w.at))).map_or("", |(i, _)| name(i));
            let by = state.roster.iter().find(|r| r.id == w.owner).map_or("", |r| r.name.as_str());
            (format!("GARRISON BY {near}"), format!("Put up by {by}"), w.at.xz())
        }
        c => {
            let i = (c - deploy::POINT) as usize;
            let p = state.obj.points.get(i)?;
            (format!("{}  {}", letter(i), name(i)), "A point your side holds".into(), p.at.xz())
        }
    })
}

#[allow(clippy::too_many_arguments)]
fn actions(
    mut controls: ResMut<Controls>,
    state: Res<MatchState>,
    mut screen: ResMut<Screen>,
    mut dirty: ResMut<UiDirty>,
    mut placing: ResMut<Placement>,
    me: Query<(&Player, &Health), With<LocalPlayer>>,
    (killcam, spectate): (Res<crate::killcam::KillCam>, Res<crate::spectate::Spectate>),
    mut events: MessageReader<ActEvent>,
    mut orders: MessageWriter<CommandEvent>,
    // Whether the map has come up for this death, how long ago it was, and what the page showed.
    mut dead: Local<(bool, f32)>,
    mut last: Local<Option<(u16, u16, bool, Vec<u16>, Vec<(u8, bool)>)>>,
    time: Res<Time>,
) {
    let Ok((me, health)) = me.single() else { return };
    let alive = health.alive();
    if alive {
        if dead.0 && matches!(*screen, Screen::Field { page: MAP }) {
            *screen = Screen::None;
        }
        *dead = (false, 0.0);
    } else if state.phase == Phase::Live && !spectate.observing {
        // The map comes up once there has been a look at what happened.
        dead.1 += time.delta_secs();
        if !dead.0 && dead.1 > 1.3 && !killcam.holds_respawn() && *screen == Screen::None {
            dead.0 = true;
            *screen = Screen::Field { page: MAP };
        }
    }
    let Screen::Field { page } = *screen else {
        *last = None;
        events.clear();
        if controls.field && *screen == Screen::None && !state.over() && state.phase == Phase::Live && !spectate.enabled && !killcam.playing() && placing.work.is_none() {
            *screen = Screen::Field { page: if alive { BUILD } else { MAP } };
            controls.inspect = false;
            controls.field = false;
            controls.ui = default();
        }
        return;
    };
    if state.over() {
        *screen = Screen::None;
        return;
    }
    let now = (state.war.funds(me.id), state.war.deploy_choice(me.id), alive, deploy_choices(&state, me.team.min(1)), state.obj.points.iter().map(|p| (p.owner, p.contested)).collect::<Vec<_>>());
    if last.as_ref() != Some(&now) {
        if last.is_some() {
            dirty.0 = true;
        }
        *last = Some(now);
    }
    if controls.field {
        *screen = Screen::None;
        controls.field = false;
        return;
    }
    for ActEvent(act) in events.read() {
        match act {
            Act::Raise(kind) if alive && state.war.seat(me.id).is_none() => {
                placing.work = Some(*kind);
                (placing.spin, placing.spot, placing.why) = (0.0, None, None);
                *screen = Screen::None;
            }
            Act::Raise(_) => {
                orders.write(CommandEvent { player: me.id, command: PlayerCommand::War(WarOrder::Build { kind: WorkKind::Sandbags, at: Vec3::ZERO, turn: 0 }) });
            }
            Act::Order(command @ PlayerCommand::War(war)) => {
                orders.write(CommandEvent { player: me.id, command: command.clone() });
                // A strike is aimed with the killstreak key; get out of its way.
                if matches!(war, WarOrder::Buy(_)) && state.war.funds(me.id) < 20 {
                    dirty.0 = true;
                }
            }
            Act::Page(i) => *screen = Screen::Field { page: *i },
            Act::Tab(step) => *screen = Screen::Field { page: (page as i32 + step).rem_euclid(PAGES.len() as i32) as usize },
            Act::Back => *screen = Screen::None,
            _ => {}
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build(
    mut commands: Commands,
    screen: Res<Screen>,
    dirty: Res<UiDirty>,
    state: Option<Res<MatchState>>,
    map: Option<Res<Map>>,
    (controls, settings): (Res<Controls>, Res<Settings>),
    me: Query<(&Player, &Health), With<LocalPlayer>>,
    images: Query<(&MinimapImage, &ImageNode)>,
) {
    let Screen::Field { page } = *screen else { return };
    if !dirty.0 {
        return;
    }
    let (Some(state), Some(map), Ok((me, health))) = (state, map, me.single()) else { return };
    let funds = state.war.funds(me.id);
    let team = me.team.min(1);
    let wallet = format!("{funds} SUPPLIES");
    let mut order = Order::default();
    let order = &mut order;
    let subtitle = if health.alive() { "SUPPLIES COME IN FOR KILLS, CAPTURES, WRECKED ARMOUR AND EVERY POINT YOUR SIDE HOLDS" } else { "PICK WHERE YOU COME BACK" };
    let width = if page == BUILD { 860.0 } else { 1010.0 };
    shop_ui::window(&mut commands, width, "FIELD ORDERS", subtitle, &wallet, |body| {
        shop_ui::tabs(body, order, &PAGES, page, Act::Page);
        match page {
            BUILD => {
                for def in &WORKS {
                    let seconds = if def.build.fract() > 0.0 { format!("UP IN {:.1} S", def.build) } else { format!("UP IN {:.0} S", def.build) };
                    shop_ui::row(body, order, Item::new(def.name, Price::cost(u32::from(def.cost), "SUP", u32::from(funds)), Act::Raise(def.kind)).tag(seconds).detail(def.blurb));
                }
                let turn = if controls.gamepad { controls.pad(GamepadButton::North) } else { settings.bindings.label(crate::bindings::Action::Reload) };
                shop_ui::note(body, format!("PICK ONE, THEN PLACE IT WHERE YOU LOOK. [{turn}] TURNS IT. ENEMY FIRE WEARS WORKS DOWN; EXPLOSIVES DO IT FASTER."), ui::DIM);
            }
            BUY => {
                // Side by side: in one column they would run off a small screen.
                body.spawn(Node { column_gap: Val::Px(18.0), ..default() }).with_children(|split| {
                    for half in KITS.chunks(KITS.len().div_ceil(2)) {
                        split.spawn(Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, flex_basis: Val::Px(0.0), row_gap: Val::Px(2.0), ..default() }).with_children(|list| {
                            for def in half {
                                shop_ui::row(list, order, Item::new(def.name, Price::cost(u32::from(def.cost), "SUP", u32::from(funds)), Act::Order(PlayerCommand::War(WarOrder::Buy(def.kit)))).detail(def.blurb));
                            }
                        });
                    }
                });
                let call = if controls.gamepad { controls.pad(GamepadButton::DPadRight) } else { settings.bindings.label(crate::bindings::Action::Killstreak) };
                shop_ui::note(body, format!("[{call}] CALLS IN A UAV, DROP, SENTRY OR STRIKE ONCE YOU HAVE BOUGHT IT."), ui::DIM);
            }
            _ => {
                body.spawn((Countdown, Text::new(""), TextFont { font_size: FontSize::Px(17.0), ..default() }, TextColor(ui::TEXT)));
                body.spawn(Node { column_gap: Val::Px(14.0), ..default() }).with_children(|split| {
                    let chosen = state.war.deploy_choice(me.id);
                    let choices: Vec<u16> = [deploy::AUTO].into_iter().chain(deploy_choices(&state, team)).collect();
                    // Somewhere that is gone (or lost) is as good as no choice.
                    let chosen = if choices.contains(&chosen) { chosen } else { deploy::AUTO };
                    let act = |c: u16| Act::Order(PlayerCommand::War(WarOrder::Deploy(c)));
                    split.spawn(Node { width: Val::Px(410.0), flex_direction: FlexDirection::Column, row_gap: Val::Px(2.0), ..default() }).with_children(|list| {
                        shop_ui::section(list, "WHERE YOU COME BACK");
                        for c in choices.iter().take(LISTED) {
                            let Some((name, detail, _)) = place(&state, &map, team, *c) else { continue };
                            let mark = if *c == chosen { Price::Tag("CHOSEN".into(), ui::GOOD) } else { Price::Tag(String::new(), ui::DIM) };
                            shop_ui::slim_row(list, order, Item::new(name, mark, act(*c)).detail(detail));
                        }
                    });
                    let Some((image, picture)) = images.iter().next() else { return };
                    let extent = image.extent;
                    let at = |p: Vec2| (Val::Percent((p.x + extent) / (2.0 * extent) * 100.0), Val::Percent((p.y + extent) / (2.0 * extent) * 100.0));
                    split
                        .spawn((Node { width: Val::Px(SIDE), height: Val::Px(SIDE), border: UiRect::all(Val::Px(2.0)), overflow: Overflow::clip(), ..default() }, BorderColor::all(Color::srgba(0.45, 0.88, 0.95, 0.35)), BackgroundColor(Color::srgb(0.05, 0.08, 0.08))))
                        .with_children(|sheet| {
                            sheet.spawn((ImageNode::new(picture.image.clone()), Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }));
                            for i in 0..DOTS {
                                sheet.spawn((Dot(i), Node { position_type: PositionType::Absolute, width: Val::Px(6.0), height: Val::Px(6.0), margin: UiRect::new(Val::Px(-3.0), Val::ZERO, Val::Px(-3.0), Val::ZERO), border_radius: BorderRadius::all(Val::Px(3.0)), ..default() }, BackgroundColor(Color::WHITE), Visibility::Hidden));
                            }
                            let mut flag = |p: Vec2, word: &str, color: Color, choice: Option<u16>| {
                                let (left, top) = at(p);
                                let on = choice == Some(chosen) && choice != Some(deploy::AUTO);
                                ui::map_button(sheet, left, top, word, color, on, choice.map(act));
                            };
                            for (i, p) in state.obj.points.iter().enumerate() {
                                let c = deploy::POINT + i as u16;
                                let color = if p.owner < 2 { TEAM_COLORS[p.owner as usize] } else { Color::srgb(0.82, 0.84, 0.86) };
                                flag(p.at.xz(), letter(i), color, choices.contains(&c).then_some(c));
                            }
                            for side in 0..2u8 {
                                if let Some(p) = oz_sim::player::base_centre(&map, side) {
                                    flag(p, "HQ", TEAM_COLORS[side as usize], (side == team).then_some(deploy::HQ));
                                }
                            }
                            for w in state.war.works.iter().filter(|w| w.kind == WorkKind::Garrison && w.team == team) {
                                let c = deploy::GARRISON + w.id;
                                flag(w.at.xz(), "G", TEAM_COLORS[team as usize], choices.contains(&c).then_some(c));
                            }
                            for v in state.war.vehicles.iter().filter(|v| v.kind == vehicle::Kind::Carrier && v.team == team && v.hp > 0.0) {
                                let c = deploy::CARRIER + v.id;
                                if choices.contains(&c) {
                                    flag(v.pos.xz(), "C", TEAM_COLORS[team as usize], Some(c));
                                }
                            }
                        });
                });
            }
        }
    });
}

/// The map's people and the countdown, every frame.
fn live(
    state: Res<MatchState>,
    screen: Res<Screen>,
    players: Query<(&Player, &Transform, &Health, Has<LocalPlayer>)>,
    images: Query<&MinimapImage>,
    mut dots: Query<(&Dot, &mut Node, &mut BackgroundColor, &mut Visibility)>,
    mut lines: Query<&mut Text, With<Countdown>>,
) {
    if !matches!(*screen, Screen::Field { page: MAP }) {
        return;
    }
    let (Some((me, _, health, _)), Some(image)) = (players.iter().find(|(.., local)| *local), images.iter().next()) else { return };
    let team = me.team.min(1);
    if let Ok(mut line) = lines.single_mut() {
        crate::hud::set(&mut line.0, if health.alive() { "YOU ARE IN THE FIELD: THIS IS FOR NEXT TIME".to_string() } else { format!("BACK IN {:.0}", me.respawn.max(0.0).ceil()) });
    }
    let friend = TEAM_COLORS[team as usize];
    let uav = state.uav[team as usize] > 0.0 || state.sweep[team as usize] > 0.0;
    let mut spots: Vec<(Vec2, Color, f32)> = state.war.vehicles.iter().filter(|v| v.hp > 0.0 && v.kind.mobile() && v.team == team).map(|v| (v.pos.xz(), friend.with_alpha(0.55), 11.0)).collect();
    spots.extend(players.iter().filter(|(p, _, h, local)| h.alive() && !local && (p.team.min(1) == team || uav)).map(|(p, t, ..)| (t.translation.xz(), TEAM_COLORS[p.team.min(1) as usize], 6.0)));
    if let Some((_, t, ..)) = players.iter().find(|(_, _, h, local)| *local && h.alive()) {
        spots.push((t.translation.xz(), Color::srgb(1.0, 0.96, 0.72), 9.0));
    }
    let extent = image.extent;
    for (dot, mut node, mut color, mut shown) in &mut dots {
        let Some((p, tint, size)) = spots.get(dot.0) else {
            shown.set_if_neq(Visibility::Hidden);
            continue;
        };
        shown.set_if_neq(Visibility::Inherited);
        crate::hud::set(&mut node.left, Val::Percent((p.x + extent) / (2.0 * extent) * 100.0));
        crate::hud::set(&mut node.top, Val::Percent((p.y + extent) / (2.0 * extent) * 100.0));
        crate::hud::set(&mut node.width, Val::Px(*size));
        crate::hud::set(&mut node.height, Val::Px(*size));
        crate::hud::set(&mut color.0, *tint);
    }
}
