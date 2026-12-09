//! Extraction on screen: the round, district and contract in the corner, the city's alert
//! meter, your bag (slots and value), your ability and its cooldown, the three pickups and
//! where they stand, markers over the pads and the high-value target, and the helicopters
//! themselves. Between rounds `shop_screen` draws the shop (or the run's summary) in place of
//! the results.
//!
//! Everything is read from `MatchState::extract`, so it is the same on a host and on a client.
//! The ability goes out as `PlayerCommand::Mode(act::ABILITY)` on the killstreak key, and the
//! shop's buttons as `PlayerCommand::Mode(shop code)`.

use crate::{
    ClientSet,
    input::Controls,
    ui::{self, Act, Order, Screen, UiDirty},
    view::WorldCamera,
};
use bevy::{pbr::NotShadowCaster, prelude::*};
use oz_core::weapon_progression::UpgradeTrack;
use oz_sim::{
    extraction::{self, BAG_SLOTS, Kit, ability, act, alert, contract, shop, zone},
    prelude::*,
    session::Content,
};

pub struct ExtractionHudPlugin;

impl Plugin for ExtractionHudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(MatchPhase::Active), (spawn_hud, spawn_helis).run_if(extraction::extraction))
            .add_systems(Update, demo.in_set(ClientSet::Input).after(crate::input::DrivePlayer).run_if(in_state(MatchPhase::Active)).run_if(extraction::extraction))
            .add_systems(Update, send_ability.in_set(ClientSet::Input).after(crate::input::ReadDevices).run_if(in_state(MatchPhase::Active)).run_if(extraction::extraction))
            .add_systems(Update, (update_hud, mark_pads, fly_helis, open_shop).chain().in_set(ClientSet::Present).run_if(in_state(MatchPhase::Active)).run_if(extraction::extraction));
    }
}

const NEON: Color = Color::srgb(0.25, 0.95, 1.0);
const ALERT_TINTS: [Color; 4] = [Color::srgb(0.35, 0.95, 0.55), Color::srgb(1.0, 0.82, 0.25), Color::srgb(1.0, 0.45, 0.15), Color::srgb(1.0, 0.12, 0.2)];

fn send_ability(controls: Res<Controls>, screen: Res<Screen>, state: Res<MatchState>, me: Query<&Player, With<LocalPlayer>>, mut orders: EventWriter<CommandEvent>) {
    let Ok(me) = me.single() else { return };
    if *screen != Screen::None || state.over() || !controls.killstreak {
        return;
    }
    if state.extract.run.kit(me.id).is_some_and(|kit| kit.ability != ability::NONE) {
        orders.write(CommandEvent { player: me.id, command: PlayerCommand::Mode(act::ABILITY) });
    }
}

/// Developer fast-forward: `OPNIX_EXTRACT_DEMO=seconds[,pad]` jumps the round's clock to
/// `seconds` once the insertion is over and, with `pad`, puts the local player on the pad of
/// the pickup coming in next. Handy for screenshots of the helicopters and the shop.
fn demo(mut state: ResMut<MatchState>, mut me: Query<&mut Transform, With<LocalPlayer>>, mut done: Local<bool>) {
    if *done || state.extract.insertion > 0.0 || !state.extract.started {
        return;
    }
    *done = true;
    let Ok(spec) = std::env::var("OPNIX_EXTRACT_DEMO") else { return };
    let mut parts = spec.split(',');
    let seconds = parts.next().and_then(|s| s.trim().parse::<f32>().ok()).unwrap_or(0.0);
    state.extract.clock = seconds;
    // The pickup coming in next.
    let next = state.extract.zones.iter().rev().find(|z| z.opens <= seconds + 30.0).or(state.extract.zones.first()).copied();
    if parts.next().is_some_and(|p| p.trim() == "pad")
        && let (Some(z), Ok(mut transform)) = (next, me.single_mut())
    {
        transform.translation = z.at + Vec3::new(3.0, 0.5, 3.0);
    }
}

#[derive(Component)]
struct ExtractOverlay;
#[derive(Component)]
struct RoundInfo;
#[derive(Component)]
struct AlertName;
#[derive(Component)]
struct AlertFill;
#[derive(Component)]
struct BagText;
#[derive(Component)]
struct AbilityText;
#[derive(Component)]
struct PickupText;
#[derive(Component)]
struct CentreText;
#[derive(Component)]
struct PadMarker(usize);
#[derive(Component)]
struct HvtMarker;

fn spawn_hud(mut commands: Commands) {
    let at = |node: Node| Node { position_type: PositionType::Absolute, ..node };
    let shadow = TextShadow::default();
    commands.spawn((MatchEntity, ExtractOverlay, at(Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }), GlobalZIndex(-38))).with_children(|hud| {
        // Top left: round, district, contract.
        hud.spawn(at(Node { left: Val::Px(22.0), top: Val::Px(12.0), flex_direction: FlexDirection::Column, row_gap: Val::Px(2.0), ..default() })).with_children(|corner| {
            corner.spawn((RoundInfo, Text::new(""), TextFont { font_size: 18.0, ..default() }, TextColor(NEON), shadow));
            corner.spawn((PickupText, Text::new(""), TextFont { font_size: 15.0, ..default() }, TextColor(ui::TEXT), shadow));
        });
        // Top middle: the alert meter.
        hud.spawn(at(Node { width: Val::Percent(100.0), top: Val::Px(84.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(4.0), ..default() })).with_children(|top| {
            top.spawn((AlertName, Text::new(""), TextFont { font_size: 16.0, ..default() }, TextColor(ALERT_TINTS[0]), shadow));
            top.spawn((Node { width: Val::Px(320.0), height: Val::Px(8.0), border: UiRect::all(Val::Px(1.0)), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)), BorderColor(Color::srgba(0.25, 0.95, 1.0, 0.5)))).with_children(|bar| {
                bar.spawn((AlertFill, Node { width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(ALERT_TINTS[0])));
            });
        });
        // Right, above the weapon panel: the bag and the ability.
        hud.spawn(at(Node { right: Val::Px(22.0), bottom: Val::Px(215.0), flex_direction: FlexDirection::Column, align_items: AlignItems::End, row_gap: Val::Px(4.0), ..default() })).with_children(|col| {
            col.spawn((BagText, Text::new(""), TextFont { font_size: 22.0, ..default() }, TextColor(Color::srgb(1.0, 0.82, 0.25)), TextLayout::new_with_justify(JustifyText::Right), shadow));
            col.spawn((AbilityText, Text::new(""), TextFont { font_size: 15.0, ..default() }, TextColor(NEON), TextLayout::new_with_justify(JustifyText::Right), shadow));
        });
        // Lower middle: insertion, aboard, holding the pad.
        hud.spawn(at(Node { width: Val::Percent(100.0), top: Val::Percent(70.0), justify_content: JustifyContent::Center, ..default() })).with_children(|mid| {
            mid.spawn((CentreText, Text::new(""), TextFont { font_size: 22.0, ..default() }, TextColor(ui::ACCENT), TextLayout::new_with_justify(JustifyText::Center), shadow));
        });
        for i in 0..3 {
            hud.spawn((PadMarker(i), at(Node { width: Val::Px(160.0), margin: UiRect::left(Val::Px(-80.0)), ..default() }), Visibility::Hidden,
                Text::new(""), TextFont { font_size: 15.0, ..default() }, TextColor(NEON), TextLayout::new_with_justify(JustifyText::Center), shadow));
        }
        hud.spawn((HvtMarker, at(Node { width: Val::Px(140.0), margin: UiRect::left(Val::Px(-70.0)), ..default() }), Visibility::Hidden,
            Text::new(""), TextFont { font_size: 15.0, ..default() }, TextColor(ui::WARN), TextLayout::new_with_justify(JustifyText::Center), shadow));
    });
}

fn clock(seconds: f32) -> String {
    let s = seconds.max(0.0).ceil() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

/// What a pickup is doing, for the list and its marker.
fn pickup_line(z: &extraction::Zone, clock_now: f32) -> (String, Color) {
    match z.state {
        zone::SHUT => (format!("INBOUND IN {}", clock(z.opens - clock_now)), ui::DIM),
        zone::COMING => (format!("LANDING {}", clock(z.timer)), ui::ACCENT),
        zone::DOWN => (format!("ON THE PAD - LEAVES {}", clock(z.timer)), ui::GOOD),
        zone::LEAVING_STATE => ("LIFTING OFF".to_string(), ui::WARN),
        _ => ("GONE".to_string(), Color::srgba(0.6, 0.6, 0.6, 0.6)),
    }
}

#[allow(clippy::type_complexity)]
fn update_hud(
    state: Res<MatchState>,
    rules: Res<Rules>,
    time: Res<Time<Real>>,
    me: Query<(&Player, &Health, &Transform), With<LocalPlayer>>,
    mut texts: ParamSet<(
        Query<&mut Text, With<RoundInfo>>,
        Query<&mut Text, With<PickupText>>,
        Query<(&mut Text, &mut TextColor), With<AlertName>>,
        Query<&mut Text, With<BagText>>,
        Query<(&mut Text, &mut TextColor), With<AbilityText>>,
        Query<(&mut Text, &mut TextColor), With<CentreText>>,
    )>,
    mut fill: Query<(&mut Node, &mut BackgroundColor), With<AlertFill>>,
) {
    let x = &state.extract;
    let run = &rules.run;
    let set = |text: &mut Text, value: String| {
        if text.0 != value {
            text.0 = value;
        }
    };
    let mods = if run.contract == 0 { "STANDARD JOB".to_string() } else { contract::describe(run.contract) };
    let district = contract::DISTRICTS.get(run.district as usize).copied().unwrap_or("THE CITY");
    if let Ok(mut text) = texts.p0().single_mut() {
        set(&mut text, format!("ROUND {}  -  {district}\n{mods}\nBANKED ${}", run.round(), run.banked + x.haul));
    }
    let lines: Vec<String> = x.zones.iter().enumerate().map(|(i, z)| format!("{}  {}", zone::NAMES.get(i).copied().unwrap_or("PICKUP"), pickup_line(z, x.clock).0)).collect();
    if let Ok(mut text) = texts.p1().single_mut() {
        set(&mut text, lines.join("\n"));
    }
    let level = x.level();
    let tint = ALERT_TINTS[level];
    if let Ok((mut text, mut color)) = texts.p2().single_mut() {
        set(&mut text, format!("CITY ALERT: {}", alert::NAMES[level]));
        color.0 = tint;
    }
    if let Ok((mut node, mut back)) = fill.single_mut() {
        node.width = Val::Percent(if level >= 3 { 100.0 } else { (x.alert.fract() * 100.0).clamp(0.0, 100.0) });
        let pulse = if level >= 2 { 0.75 + 0.25 * (time.elapsed_secs() * 6.0).sin() } else { 1.0 };
        back.0 = tint.with_alpha(pulse);
    }
    let Ok((me, health, body)) = me.single() else { return };
    let kit = x.run.kit(me.id).cloned().unwrap_or_else(|| Kit::new(me.id));
    let bag = x.bag(me.id);
    if let Ok(mut text) = texts.p3().single_mut() {
        set(&mut text, format!("BAG ${}\n{}/{} SLOTS", bag.value, bag.used, kit.slots().max(BAG_SLOTS[0])));
    }
    let charge = x.charge(me.id);
    if let Ok((mut text, mut color)) = texts.p4().single_mut() {
        let name = ability::NAMES[kit.ability.min(ability::COUNT - 1) as usize];
        let (line, tint) = if kit.ability == ability::NONE {
            ("NO ABILITY - BUY ONE BETWEEN ROUNDS".to_string(), ui::DIM)
        } else if charge.cloak > 0.0 {
            (format!("{name} - CLOAKED {:.0}", charge.cloak.ceil()), NEON)
        } else if charge.cooldown > 0.0 {
            (format!("{name} - {:.0}", charge.cooldown.ceil()), ui::DIM)
        } else {
            (format!("{name} READY [X]"), NEON)
        };
        set(&mut text, line);
        color.0 = tint;
    }
    let aboard = x.out.iter().find(|(id, _)| *id == me.id);
    let pad = x.zones.iter().position(|z| z.state == zone::DOWN && z.at.xz().distance(body.translation.xz()) < zone::RADIUS);
    let (centre, tint) = if state.over() {
        (String::new(), ui::TEXT)
    } else if x.insertion > 0.0 {
        (format!("INSERTION - {}\nLOOT THE CITY, THEN GET TO A PICKUP", district), NEON)
    } else if let Some((_, z)) = aboard {
        (format!("ABOARD THE {} - ${} SECURED\nWAITING ON THE SQUAD", zone::NAMES.get(*z as usize).copied().unwrap_or("PICKUP"), bag.value), ui::GOOD)
    } else if state.downed.iter().any(|d| d.player == me.id) {
        ("DOWN - HOLD ON, A TEAMMATE CAN REVIVE YOU".to_string(), ui::WARN)
    } else if !health.alive() {
        ("LOST - YOUR BAG IS ON THE GROUND\nTHE SQUAD CAN STILL CARRY IT OUT".to_string(), ui::WARN)
    } else if let Some(i) = pad {
        (format!("HOLD THE PAD - {} LEAVES IN {}", zone::NAMES[i], clock(x.zones[i].timer)), ui::GOOD)
    } else if bag.used >= kit.slots() {
        ("BAG FULL - GET TO A PICKUP".to_string(), ui::ACCENT)
    } else {
        (String::new(), ui::TEXT)
    };
    if let Ok((mut text, mut color)) = texts.p5().single_mut() {
        set(&mut text, centre);
        color.0 = tint;
    }
}

fn mark_pads(
    state: Res<MatchState>,
    screen: Res<Screen>,
    camera: Query<(&Camera, &GlobalTransform), With<WorldCamera>>,
    players: Query<(&Player, &Transform, &Health)>,
    mut pads: Query<(&PadMarker, &mut Node, &mut Visibility, &mut Text, &mut TextColor), Without<HvtMarker>>,
    mut hvt: Query<(&mut Node, &mut Visibility, &mut Text), (With<HvtMarker>, Without<PadMarker>)>,
) {
    let x = &state.extract;
    let show = !state.over() && *screen == Screen::None && x.insertion <= 0.0;
    let view = camera.single().ok();
    for (marker, mut node, mut visibility, mut text, mut color) in &mut pads {
        let spot = x.zones.get(marker.0).filter(|z| show && z.state != zone::GONE).and_then(|z| {
            let (camera, view) = view?;
            let at = crate::objectives::marker_position(camera, view, z.at + Vec3::Y * 4.0)?;
            let metres = view.translation().distance(z.at);
            let (line, tint) = pickup_line(z, x.clock);
            Some((at, format!("{}\n{line}\n{metres:.0} M", zone::NAMES[marker.0]), tint))
        });
        if let Some((position, label, tint)) = spot {
            *visibility = Visibility::Inherited;
            node.left = Val::Percent((position.x + 1.0) * 50.0);
            node.top = Val::Percent((1.0 - position.y) * 50.0);
            if text.0 != label {
                text.0 = label;
            }
            color.0 = tint;
        } else if *visibility != Visibility::Hidden {
            *visibility = Visibility::Hidden;
        }
    }
    if let Ok((mut node, mut visibility, mut text)) = hvt.single_mut() {
        let target = x.hvt.filter(|_| show).and_then(|id| players.iter().find(|(p, _, hp)| p.id == id && hp.alive())).and_then(|(_, t, _)| {
            let (camera, view) = view?;
            let at = crate::objectives::marker_position(camera, view, t.translation + Vec3::Y * 2.4)?;
            Some((at, view.translation().distance(t.translation)))
        });
        if let Some((position, metres)) = target {
            *visibility = Visibility::Inherited;
            node.left = Val::Percent((position.x + 1.0) * 50.0);
            node.top = Val::Percent((1.0 - position.y) * 50.0);
            let label = format!("HIGH-VALUE TARGET\n{metres:.0} M");
            if text.0 != label {
                text.0 = label;
            }
        } else if *visibility != Visibility::Hidden {
            *visibility = Visibility::Hidden;
        }
    }
}

/// A helicopter: index 0..3 are the pickups, 3 is the insertion.
#[derive(Component)]
struct Heli(usize);
#[derive(Component)]
struct Rotor(bool);

fn spawn_helis(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let hull = materials.add(StandardMaterial { base_color: Color::srgb(0.16, 0.18, 0.22), metallic: 0.6, perceptual_roughness: 0.4, ..default() });
    let glass = materials.add(StandardMaterial { base_color: Color::srgba(0.1, 0.5, 0.6, 0.85), emissive: LinearRgba::rgb(0.05, 0.35, 0.45), perceptual_roughness: 0.1, ..default() });
    let neon = materials.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(0.3, 3.0, 3.4), ..default() });
    let red = materials.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(4.0, 0.2, 0.2), ..default() });
    let blade = materials.add(StandardMaterial { base_color: Color::srgb(0.08, 0.08, 0.09), ..default() });
    let body = meshes.add(Cuboid::new(2.6, 2.0, 5.2));
    let nose = meshes.add(Cuboid::new(2.2, 1.5, 1.6));
    let boom = meshes.add(Cuboid::new(0.5, 0.6, 5.0));
    let fin = meshes.add(Cuboid::new(0.15, 1.6, 1.0));
    let strip = meshes.add(Cuboid::new(2.65, 0.12, 4.6));
    let skid = meshes.add(Cuboid::new(0.15, 0.15, 4.6));
    let strut = meshes.add(Cuboid::new(0.12, 0.7, 0.12));
    let rotor = meshes.add(Cuboid::new(11.0, 0.08, 0.4));
    let tail_rotor = meshes.add(Cuboid::new(0.08, 2.0, 0.25));
    let lamp = meshes.add(Sphere::new(0.14));
    for i in 0..4 {
        commands.spawn((MatchEntity, Heli(i), Transform::from_xyz(0.0, -500.0, 0.0), Visibility::Hidden)).with_children(|heli| {
            let mut part = |mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, at: Vec3| {
                heli.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::from_translation(at)));
            };
            part(&body, &hull, Vec3::new(0.0, 1.6, 0.0));
            part(&nose, &glass, Vec3::new(0.0, 1.4, -3.2));
            part(&boom, &hull, Vec3::new(0.0, 2.0, 5.0));
            part(&fin, &hull, Vec3::new(0.0, 2.6, 7.3));
            part(&strip, &neon, Vec3::new(0.0, 1.0, 0.0));
            part(&lamp, &red, Vec3::new(0.0, 3.4, 7.6));
            part(&lamp, &neon, Vec3::new(0.0, 0.55, -3.9));
            for side in [-1.0, 1.0] {
                part(&skid, &hull, Vec3::new(side * 1.2, 0.05, -0.2));
                part(&strut, &hull, Vec3::new(side * 1.2, 0.4, -1.4));
                part(&strut, &hull, Vec3::new(side * 1.2, 0.4, 1.0));
            }
            heli.spawn((Rotor(true), Transform::from_xyz(0.0, 2.85, 0.0), Visibility::Inherited)).with_children(|r| {
                r.spawn((Mesh3d(rotor.clone()), MeshMaterial3d(blade.clone()), Transform::default(), NotShadowCaster));
                r.spawn((Mesh3d(rotor.clone()), MeshMaterial3d(blade.clone()), Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)), NotShadowCaster));
            });
            heli.spawn((Rotor(false), Transform::from_xyz(0.35, 2.6, 7.4), Visibility::Inherited)).with_children(|r| {
                r.spawn((Mesh3d(tail_rotor.clone()), MeshMaterial3d(blade.clone()), Transform::default(), NotShadowCaster));
            });
        });
    }
}

fn fly_helis(
    state: Res<MatchState>,
    time: Res<Time>,
    me: Query<&Transform, (With<LocalPlayer>, Without<Heli>, Without<Rotor>)>,
    mut helis: Query<(&Heli, &mut Transform, &mut Visibility), Without<Rotor>>,
    mut rotors: Query<(&Rotor, &mut Transform), Without<Heli>>,
    mut drop: Local<Option<Vec3>>,
) {
    let x = &state.extract;
    // The insertion helicopter hangs over where the squad dropped, then climbs away.
    if x.insertion > extraction::INSERTION - 0.5 || drop.is_none() {
        if let Ok(me) = me.single() {
            *drop = Some(me.translation);
        }
    }
    for (heli, mut transform, mut visibility) in &mut helis {
        let spot = if heli.0 < 3 {
            x.zones.get(heli.0).filter(|z| matches!(z.state, zone::COMING | zone::DOWN | zone::LEAVING_STATE)).map(|z| {
                let to = z.heli();
                let facing = if z.state == zone::COMING { Vec3::new(-6.0, 0.0, -2.0) } else if z.state == zone::LEAVING_STATE { Vec3::new(-1.4, 0.0, -0.4) } else { Vec3::NEG_X };
                (to + Vec3::Y * -1.2, facing)
            })
        } else {
            drop.filter(|_| x.insertion > 0.0).map(|at| {
                let gone = (3.0 - x.insertion).max(0.0);
                (at + Vec3::new(-gone * gone * 3.0, 9.0 + gone * gone * 2.5, 0.0), Vec3::NEG_X)
            })
        };
        match spot {
            Some((at, facing)) => {
                transform.translation = at;
                let yaw = (-facing.x).atan2(-facing.z);
                transform.rotation = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(if heli.0 < 3 && x.zones[heli.0].state != zone::DOWN { -0.12 } else { 0.0 });
                *visibility = Visibility::Inherited;
            }
            None => {
                if *visibility != Visibility::Hidden {
                    *visibility = Visibility::Hidden;
                }
            }
        }
    }
    let spin = time.delta_secs() * 28.0;
    for (rotor, mut transform) in &mut rotors {
        if rotor.0 {
            transform.rotate_y(spin);
        } else {
            transform.rotate_x(spin * 1.6);
        }
    }
}

/// The shop opens itself between rounds (and the summary when the run is over), and redraws
/// when a purchase, a ready or a contract pick changes it.
fn open_shop(state: Res<MatchState>, mut screen: ResMut<Screen>, mut dirty: ResMut<UiDirty>, me: Query<&Player, With<LocalPlayer>>, mut seen: Local<(bool, u64)>) {
    let shopping = state.over() && state.extract.started;
    if shopping && !seen.0 && *screen == Screen::None {
        *screen = Screen::GameOver;
    }
    let x = &state.extract;
    let mine = me.single().ok().and_then(|p| x.run.kit(p.id).cloned());
    let signature = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        x.pick.hash(&mut h);
        x.ready.hash(&mut h);
        x.run.round.hash(&mut h);
        if let Some(kit) = mine {
            (kit.cash, kit.guns, kit.primary, kit.armour, kit.bag, kit.ammo, kit.gear, kit.gear_extra, kit.ability, kit.ability_level).hash(&mut h);
            kit.upgrades.len().hash(&mut h);
            for (g, p) in &kit.upgrades {
                (g, format!("{p:?}")).hash(&mut h);
            }
        }
        h.finish()
    };
    if shopping && *screen == Screen::GameOver && signature != seen.1 {
        dirty.0 = true;
    }
    *seen = (shopping, signature);
}

/// The between-rounds screen: the round's result, then the shop (or, when nobody got out, the
/// run's summary). Built by the menu in place of the usual results.
pub(crate) fn shop_screen(commands: &mut Commands, order: &mut Order, state: &MatchState, content: &Content, me: Option<u8>, host: bool) {
    let x = &state.extract;
    let run = &x.run;
    let id = me.unwrap_or(0);
    let kit = run.kit(id).cloned().unwrap_or_else(|| Kit::new(id));
    let seconds = state.timer.max(0.0).ceil();
    let catalog = &content.0;
    let buy = |item: u8| Act::Order(PlayerCommand::Mode(item));
    ui::root(commands, 0.8).with_children(|root| {
        if x.run_over {
            ui::label(root, "NOBODY GOT OUT", 44.0, ui::WARN);
            ui::label(root, format!("THE RUN ENDS ON ROUND {}", run.round()), 20.0, ui::TEXT);
            root.spawn(ui::panel(520.0)).with_children(|panel| {
                ui::label(panel, format!("BANKED OVER THE RUN   ${}", run.banked), 18.0, Color::srgb(1.0, 0.82, 0.25));
                for k in &run.crew {
                    let name = state.roster.iter().find(|r| r.id == k.id).map_or_else(|| format!("#{}", k.id), |r| r.name.clone());
                    ui::label(panel, format!("{name:<16}  {} KILLS   {} EXTRACTIONS   ${} CARRIED OUT", k.kills, k.extracted, k.value), 15.0, ui::TEXT);
                }
                ui::label(panel, format!("A NEW RUN STARTS IN {seconds}"), 15.0, ui::DIM);
                ui::button(panel, order, "DISCONNECT", Act::Leave);
            });
            return;
        }
        ui::label(root, format!("ROUND {} - EXTRACTED", run.round()), 34.0, ui::GOOD);
        let out: Vec<String> = x.out.iter().map(|(o, _)| state.roster.iter().find(|r| r.id == *o).map_or_else(|| format!("#{o}"), |r| r.name.clone())).collect();
        ui::label(root, format!("HAUL ${}   |   OUT: {}   |   LOST: {}", x.haul, out.join(", "), x.lost.len()), 16.0, ui::TEXT);
        ui::label(root, format!("YOUR CREDITS ${}   |   NEXT ROUND IN {seconds}", kit.cash), 20.0, Color::srgb(1.0, 0.82, 0.25));
        root.spawn(ui::row(14.0)).with_children(|cols| {
            // Guns.
            cols.spawn(ui::panel(330.0)).with_children(|panel| {
                ui::label(panel, "WEAPONS", 18.0, ui::ACCENT);
                for (i, def) in catalog.weapons.iter().enumerate().take(shop::UPGRADE as usize) {
                    let Some(cost) = extraction::price(catalog, run, &kit, i as u8) else { continue };
                    let text = if kit.primary == i as u8 {
                        format!("{}  - CARRYING", def.name)
                    } else if cost == 0 {
                        format!("{}  - OWNED, EQUIP", def.name)
                    } else {
                        format!("{}  {:?}  ${cost}", def.name, def.class)
                    };
                    if kit.primary == i as u8 || (cost > kit.cash) {
                        ui::disabled(panel, text, Val::Percent(100.0));
                    } else {
                        ui::button(panel, order, text, buy(i as u8));
                    }
                }
            });
            // Upgrades and kit.
            cols.spawn(ui::panel(330.0)).with_children(|panel| {
                let gun = catalog.weapons.get(kit.primary as usize).map_or("?", |d| d.name);
                ui::label(panel, format!("UPGRADE {gun}"), 18.0, ui::ACCENT);
                for (t, track) in UpgradeTrack::ALL.iter().enumerate() {
                    let item = shop::UPGRADE + t as u8;
                    match extraction::price(catalog, run, &kit, item) {
                        Some(cost) if cost <= kit.cash => ui::button(panel, order, format!("{} +1  ${cost}", track.name()), buy(item)),
                        Some(cost) => ui::disabled(panel, format!("{} +1  ${cost}", track.name()), Val::Percent(100.0)),
                        None => ui::disabled(panel, format!("{}  MAXED", track.name()), Val::Percent(100.0)),
                    }
                }
                ui::label(panel, "KIT", 18.0, ui::ACCENT);
                let mut item = |label: String, code: u8| match extraction::price(catalog, run, &kit, code) {
                    Some(cost) if cost <= kit.cash => ui::button(panel, order, format!("{label}  ${cost}"), buy(code)),
                    Some(cost) => ui::disabled(panel, format!("{label}  ${cost}"), Val::Percent(100.0)),
                    None => ui::disabled(panel, format!("{label}  MAXED"), Val::Percent(100.0)),
                };
                item(format!("ARMOUR {} -> {}", kit.armour, kit.armour + 1), shop::ARMOUR);
                item(format!("BAG {} SLOTS -> MORE", kit.slots()), shop::BAG);
                item(format!("AMMO LEVEL {}", kit.ammo + 1), shop::AMMO);
                item("EXTRA GEAR".to_string(), shop::GEAR_EXTRA);
                ui::label(panel, "GEAR (FREE SWAP)", 15.0, ui::DIM);
                panel.spawn(ui::row(6.0)).with_children(|row| {
                    for (g, def) in catalog.gear.iter().enumerate().take(10) {
                        let text = if kit.gear == g as u8 { format!("[{}]", def.name) } else { def.name.to_string() };
                        ui::sized_button(row, order, text, buy(shop::GEAR + g as u8), None, Val::Auto);
                    }
                });
            });
            // Abilities and the next contract.
            cols.spawn(ui::panel(330.0)).with_children(|panel| {
                ui::label(panel, "ABILITY", 18.0, ui::ACCENT);
                for a in 1..ability::COUNT {
                    let item = shop::ABILITY + a;
                    let name = ability::NAMES[a as usize];
                    match extraction::price(catalog, run, &kit, item) {
                        _ if kit.ability == a => ui::disabled(panel, format!("{name} - LEVEL {}", kit.ability_level + 1), Val::Percent(100.0)),
                        Some(cost) if cost <= kit.cash => ui::button(panel, order, format!("{name}  ${cost}"), buy(item)),
                        Some(cost) => ui::disabled(panel, format!("{name}  ${cost}"), Val::Percent(100.0)),
                        None => {}
                    }
                    ui::label(panel, ability::BLURBS[a as usize], 12.0, ui::DIM);
                }
                if let Some(cost) = extraction::price(catalog, run, &kit, shop::ABILITY_LEVEL) {
                    let text = format!("LEVEL UP {}  ${cost}", ability::NAMES[kit.ability as usize]);
                    if cost <= kit.cash { ui::button(panel, order, text, buy(shop::ABILITY_LEVEL)) } else { ui::disabled(panel, text, Val::Percent(100.0)) }
                }
                ui::label(panel, if host { "NEXT CONTRACT (YOU PICK)" } else { "NEXT CONTRACT (HOST PICKS)" }, 18.0, ui::ACCENT);
                for (i, offer) in x.offers.iter().enumerate() {
                    let district = contract::DISTRICTS.get(offer.district as usize).copied().unwrap_or("?");
                    let mods = if offer.mods == 0 { "STANDARD".to_string() } else { contract::describe(offer.mods) };
                    let pay = contract::bonus(offer.mods);
                    let mark = if x.pick as usize == i { "> " } else { "" };
                    let text = format!("{mark}{district}  {mods}  x{pay:.2} PAY");
                    if host {
                        ui::button(panel, order, text, Act::Order(PlayerCommand::Mode(act::CONTRACT + i as u8)));
                    } else {
                        ui::label(panel, text, 14.0, if x.pick as usize == i { ui::GOOD } else { ui::DIM });
                    }
                }
                let ready = x.ready.contains(&id);
                ui::button(panel, order, if ready { "READY - WAITING ON THE SQUAD" } else { "READY" }, Act::Order(PlayerCommand::Mode(act::READY)));
                ui::button(panel, order, "DISCONNECT", Act::Leave);
            });
        });
    });
}
