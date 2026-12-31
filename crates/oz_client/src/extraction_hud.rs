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
use bevy::{light::NotShadowCaster, prelude::*};
use oz_core::weapon_progression::UpgradeTrack;
use oz_sim::{
    extraction::{self, BAG_SLOTS, Kit, ability, act, alert, contract, shop, zone},
    prelude::*,
    session::Content,
};

pub struct ExtractionHudPlugin;

impl Plugin for ExtractionHudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ShopTab>()
            .add_systems(OnEnter(MatchPhase::Active), (spawn_hud, spawn_helis).run_if(extraction::extraction))
            .add_systems(Update, shop_actions.in_set(ClientSet::Input).after(ui::UiInteract).before(crate::menu::MenuActions).run_if(in_state(MatchPhase::Active)).run_if(extraction::extraction))
            .add_systems(Update, demo.in_set(ClientSet::Input).after(crate::input::DrivePlayer).run_if(in_state(MatchPhase::Active)).run_if(extraction::extraction))
            .add_systems(Update, send_ability.in_set(ClientSet::Input).after(crate::input::ReadDevices).run_if(in_state(MatchPhase::Active)).run_if(extraction::extraction))
            .add_systems(Update, (update_hud, mark_pads, fly_helis, open_shop).chain().in_set(ClientSet::Present).run_if(in_state(MatchPhase::Active)).run_if(extraction::extraction));
    }
}

const NEON: Color = Color::srgb(0.25, 0.95, 1.0);
const ALERT_TINTS: [Color; 4] = [Color::srgb(0.35, 0.95, 0.55), Color::srgb(1.0, 0.82, 0.25), Color::srgb(1.0, 0.45, 0.15), Color::srgb(1.0, 0.12, 0.2)];

fn send_ability(controls: Res<Controls>, screen: Res<Screen>, state: Res<MatchState>, mut me: Query<(&Player, &Health, Option<&mut oz_sim::player::Mover>), With<LocalPlayer>>, role: Res<NetRole>, mut orders: MessageWriter<CommandEvent>) {
    let Ok((me, health, mover)) = me.single_mut() else { return };
    if *screen != Screen::None || state.over() || !controls.killstreak {
        return;
    }
    if let Some(kit) = state.extract.run.kit(me.id).filter(|kit| kit.ability != ability::NONE) {
        // A guest moves its own body: the host has no way to throw it up in the air.
        if *role == NetRole::Client
            && kit.ability == ability::JUMP_JET
            && health.alive()
            && state.extract.charge(me.id).cooldown <= 0.0
            && !state.extract.is_out(me.id)
            && !state.is_downed(me.id)
            && let Some(mut mover) = mover
        {
            mover.vertical = extraction::JET_LIFT;
            mover.grounded = false;
        }
        orders.write(CommandEvent { player: me.id, command: PlayerCommand::Mode(act::ABILITY) });
    }
}

/// Developer fast-forward: `OPNIX_EXTRACT_DEMO=seconds[,pad|shop[,tab]]` jumps the round's clock to
/// `seconds` once the insertion is over and, with `pad`, puts the local player on the pad of
/// the pickup coming in next; `shop` skips straight to the shop. Handy for screenshots of the helicopters and the shop.
fn demo(mut state: ResMut<MatchState>, mut me: Query<&mut Transform, With<LocalPlayer>>, mut done: Local<bool>, mut tab: ResMut<ShopTab>) {
    let Some(spec) = std::env::var("OPNIX_EXTRACT_DEMO").ok().filter(|_| !*done && state.extract.started && state.phase == Phase::Live) else { return };
    if state.extract.insertion > 0.0 && !spec.contains("shop") {
        return;
    }
    *done = true;
    let mut parts = spec.split(',');
    let seconds = parts.next().and_then(|s| s.trim().parse::<f32>().ok()).unwrap_or(0.0);
    state.extract.clock = seconds;
    // The pickup coming in next.
    let next = state.extract.zones.iter().rev().find(|z| z.opens <= seconds + 30.0).or(state.extract.zones.first()).copied();
    let what = parts.next().map(|p| p.trim().to_string()).unwrap_or_default();
    if what == "shop" {
        // Straight to the shop, with credits to spend.
        let ids: Vec<u8> = state.roster.iter().filter(|r| r.team == 0).map(|r| r.id).collect();
        for id in ids {
            state.extract.run.kit_mut(id).cash = 6000;
        }
        state.extract.haul = 2400;
        state.extract.shopping = true;
        if state.extract.offers.is_empty() {
            state.extract.offers = vec![extraction::Offer { mods: 0, district: 1 }, extraction::Offer { mods: contract::NIGHT | contract::HVT, district: 4 }, extraction::Offer { mods: contract::VAULT, district: 6 }];
        }
        state.phase = Phase::Won;
        state.winner = 0;
        state.timer = extraction::SHOP_SECONDS;
        tab.0 = parts.next().and_then(|t| t.trim().parse().ok()).unwrap_or(0);
        return;
    }
    if what == "pad"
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
    commands.spawn((MatchEntity, ExtractOverlay, at(Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }), GlobalZIndex(crate::layers::PROMPTS), Visibility::Hidden)).with_children(|hud| {
        // Top left: round, district, contract.
        hud.spawn(at(Node { left: Val::Px(22.0), top: Val::Px(12.0), flex_direction: FlexDirection::Column, row_gap: Val::Px(2.0), ..default() })).with_children(|corner| {
            corner.spawn((RoundInfo, Text::new(""), TextFont { font_size: FontSize::Px(18.0), ..default() }, TextColor(NEON), shadow));
            corner.spawn((PickupText, Text::new(""), TextFont { font_size: FontSize::Px(15.0), ..default() }, TextColor(ui::TEXT), shadow));
        });
        // Top middle: the alert meter.
        hud.spawn(at(Node { width: Val::Percent(100.0), top: Val::Px(84.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(4.0), ..default() })).with_children(|top| {
            top.spawn((AlertName, Text::new(""), TextFont { font_size: FontSize::Px(16.0), ..default() }, TextColor(ALERT_TINTS[0]), shadow));
            top.spawn((Node { width: Val::Px(320.0), height: Val::Px(8.0), border: UiRect::all(Val::Px(1.0)), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)), BorderColor::all(Color::srgba(0.25, 0.95, 1.0, 0.5)))).with_children(|bar| {
                bar.spawn((AlertFill, Node { width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(ALERT_TINTS[0])));
            });
        });
        // Right, above the weapon panel: the bag and the ability.
        hud.spawn(at(Node { right: Val::Px(22.0), bottom: Val::Px(215.0), flex_direction: FlexDirection::Column, align_items: AlignItems::End, row_gap: Val::Px(4.0), ..default() })).with_children(|col| {
            col.spawn((BagText, Text::new(""), TextFont { font_size: FontSize::Px(22.0), ..default() }, TextColor(Color::srgb(1.0, 0.82, 0.25)), TextLayout::justify(Justify::Right), shadow));
            col.spawn((AbilityText, Text::new(""), TextFont { font_size: FontSize::Px(15.0), ..default() }, TextColor(NEON), TextLayout::justify(Justify::Right), shadow));
        });
        // Lower middle: insertion, aboard, holding the pad.
        hud.spawn(at(Node { width: Val::Percent(100.0), top: Val::Percent(31.0), justify_content: JustifyContent::Center, ..default() })).with_children(|mid| {
            mid.spawn((CentreText, Text::new(""), TextFont { font_size: FontSize::Px(22.0), ..default() }, TextColor(ui::ACCENT), TextLayout::justify(Justify::Center), shadow));
        });
        for i in 0..3 {
            hud.spawn((PadMarker(i), at(Node { width: Val::Px(160.0), margin: UiRect::left(Val::Px(-80.0)), ..default() }), Visibility::Hidden,
                Text::new(""), TextFont { font_size: FontSize::Px(15.0), ..default() }, TextColor(NEON), TextLayout::justify(Justify::Center), shadow));
        }
        hud.spawn((HvtMarker, at(Node { width: Val::Px(140.0), margin: UiRect::left(Val::Px(-70.0)), ..default() }), Visibility::Hidden,
            Text::new(""), TextFont { font_size: FontSize::Px(15.0), ..default() }, TextColor(ui::WARN), TextLayout::justify(Justify::Center), shadow));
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
    mut overlay: Query<&mut Visibility, With<ExtractOverlay>>,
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
    let playing = matches!(state.phase, Phase::Live) && state.extract.started;
    for mut visibility in &mut overlay {
        let want = if playing { Visibility::Inherited } else { Visibility::Hidden };
        if *visibility != want {
            *visibility = want;
        }
    }
    if !playing {
        return;
    }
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
        set(&mut text, format!("ALERT: {}", alert::NAMES[level]));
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
        (format!("INSERTION - {}\nFIND THE LOOT, THEN GET TO A PICKUP", district), NEON)
    } else if let Some((_, z)) = aboard {
        (format!("ABOARD THE {} - ${} SECURED\nWAITING ON THE SQUAD", zone::NAMES.get(*z as usize).copied().unwrap_or("PICKUP"), bag.value), ui::GOOD)
    } else if state.downed.iter().any(|d| d.player == me.id) {
        (String::new(), ui::WARN)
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
    if (x.insertion > extraction::INSERTION - 0.5 || drop.is_none())
        && let Ok(me) = me.single()
    {
        *drop = Some(me.translation);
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
fn open_shop(state: Res<MatchState>, mut screen: ResMut<Screen>, mut dirty: ResMut<UiDirty>, me: Query<&Player, With<LocalPlayer>>, mut seen: Local<(bool, u64)>, mut tab: ResMut<ShopTab>) {
    let shopping = state.over() && state.extract.started;
    // The shop is the screen between rounds: closing it (Esc / back) just brings it back.
    if shopping && matches!(*screen, Screen::None | Screen::Lobby) {
        *screen = Screen::GameOver;
        dirty.0 = true;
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
    // Each shop opens on its first page.
    if !shopping && tab.0 != 0 {
        tab.0 = 0;
    }
    *seen = (shopping, signature);
}

/// Which page of the shop is open.
#[derive(Resource, Default, Clone, Copy)]
pub struct ShopTab(pub usize);

const TABS: [&str; 5] = ["WEAPONS", "UPGRADES", "KIT & GEAR", "ABILITY", "NEXT JOB"];

/// The shop's buttons: purchases go to the host as `Mode` orders, tabs switch pages.
fn shop_actions(state: Res<MatchState>, screen: Res<Screen>, mut tab: ResMut<ShopTab>, mut dirty: ResMut<UiDirty>, me: Query<&Player, With<LocalPlayer>>, mut events: MessageReader<ui::ActEvent>, mut orders: MessageWriter<CommandEvent>) {
    if *screen != Screen::GameOver || !state.extract.started {
        events.clear();
        return;
    }
    let Ok(me) = me.single() else { return };
    for ui::ActEvent(action) in events.read() {
        match action {
            Act::Order(command @ PlayerCommand::Mode(_)) => {
                orders.write(CommandEvent { player: me.id, command: command.clone() });
            }
            Act::Page(i) => {
                tab.0 = *i;
                dirty.0 = true;
            }
            Act::Tab(step) => {
                tab.0 = (tab.0 as i32 + step).rem_euclid(TABS.len() as i32) as usize;
                dirty.0 = true;
            }
            _ => {}
        }
    }
}

fn track_blurb(track: UpgradeTrack) -> &'static str {
    match track {
        UpgradeTrack::Firepower => "MORE DAMAGE A SHOT",
        UpgradeTrack::Capacity => "A BIGGER MAGAZINE",
        UpgradeTrack::Reload => "RELOADS FASTER",
        UpgradeTrack::Handling => "AIMS AND SWAPS FASTER",
        UpgradeTrack::Cadence => "FIRES FASTER",
        UpgradeTrack::Accuracy => "TIGHTER SPREAD",
    }
}

fn class_name(class: GunClass) -> &'static str {
    match class {
        GunClass::Pistol => "PISTOL",
        GunClass::Smg => "SMG",
        GunClass::Shotgun => "SHOTGUN",
        GunClass::Rifle => "RIFLE",
        GunClass::Sniper => "SNIPER",
        GunClass::Lmg => "LMG",
        GunClass::Launcher => "LAUNCHER",
        GunClass::Tool => "TOOL",
    }
}

/// The between-rounds screen: one window with the round's result in its header, the shop's
/// pages as tabs, and ready at the bottom (or, when nobody got out, the run's summary).
/// Built by the menu in place of the usual results.
pub(crate) fn shop_screen(commands: &mut Commands, order: &mut Order, state: &MatchState, content: &Content, me: Option<u8>, host: bool, tab: usize) {
    use crate::shop_ui::{self, Item, Price};
    let x = &state.extract;
    let run = &x.run;
    let id = me.unwrap_or(0);
    let kit = run.kit(id).cloned().unwrap_or_else(|| Kit::new(id));
    let seconds = state.timer.max(0.0).ceil();
    let catalog = &content.0;
    let buy = |item: u8| Act::Order(PlayerCommand::Mode(item));
    let name_of = |o: u8| state.roster.iter().find(|r| r.id == o).map_or_else(|| format!("#{o}"), |r| r.name.clone());
    if x.run_over {
        let subtitle = format!("THE RUN ENDS ON ROUND {}   |   ${} BANKED OVER THE RUN", run.round(), run.banked);
        shop_ui::window(commands, 760.0, "RUN OVER", &subtitle, "", |body| {
            shop_ui::section(body, "THE CREW");
            for k in &run.crew {
                let detail = format!("{} KILLS   |   {} EXTRACTIONS   |   ${} CARRIED OUT", k.kills, k.extracted, k.value);
                shop_ui::choice_row(body, order, &name_of(k.id), &detail, None, Vec::new());
            }
            shop_ui::note(body, format!("EVERYONE GOES BACK TO THE LOBBY IN {seconds}"), ui::DIM);
            body.spawn(Node { margin: UiRect::top(Val::Px(10.0)), ..default() }).with_children(|foot| {
                if host {
                    ui::sized_button(foot, order, "BACK TO THE LOBBY NOW", Act::Lobby(LobbyAction::EndMatch), None, Val::Px(300.0));
                } else {
                    ui::label(foot, "THE HOST CAN TAKE EVERYONE BACK SOONER", 14.0, ui::DIM);
                }
            });
        });
        return;
    }
    let out: Vec<String> = x.out.iter().map(|(o, _)| name_of(*o)).collect();
    let subtitle = format!(
        "HAUL ${} SPLIT ACROSS THE SQUAD   |   OUT: {}   |   LOST: {}   |   NEXT ROUND IN {seconds}",
        x.haul,
        if out.is_empty() { "-".to_string() } else { out.join(", ") },
        x.lost.len()
    );
    let tab = tab.min(TABS.len() - 1);
    let cost = |item: u8| extraction::price(catalog, run, &kit, item);
    let priced = |item: u8| cost(item).map_or(Price::Tag("MAXED".into(), ui::DIM), |c| Price::cost(c, "$", kit.cash));
    shop_ui::window(commands, 900.0, &format!("ROUND {} COMPLETE", run.round()), &subtitle, &format!("${}", kit.cash), |body| {
        shop_ui::tabs(body, order, &TABS, tab, Act::Page);
        match tab {
            0 => {
                // What you own (carry it), then the next few of each class.
                let mut per_class: Vec<(GunClass, u8)> = Vec::new();
                body.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(12.0), width: Val::Percent(100.0), ..default() }).with_children(|grid| {
                    for (i, def) in catalog.weapons.iter().enumerate().take(shop::UPGRADE as usize) {
                        let Some(price) = cost(i as u8) else { continue };
                        if price > 0 {
                            let seen = per_class.iter().find(|(c, _)| *c == def.class).map_or(0, |(_, n)| *n);
                            if seen >= 3 {
                                continue;
                            }
                            per_class.retain(|(c, _)| *c != def.class);
                            per_class.push((def.class, seen + 1));
                        }
                        let tag = if kit.primary == i as u8 {
                            Price::Tag("CARRYING".into(), ui::GOOD)
                        } else if price == 0 {
                            Price::Tag("EQUIP".into(), ui::ACCENT)
                        } else {
                            Price::cost(price, "$", kit.cash)
                        };
                        grid.spawn(Node { width: Val::Px(428.0), ..default() }).with_children(|cell| {
                            shop_ui::row(cell, order, Item::new(def.name, tag, buy(i as u8)).tag(class_name(def.class)));
                        });
                    }
                });
                shop_ui::note(body, "A NEW GUN REPLACES THE ONE YOU CARRY; GUNS YOU OWN STAY YOURS TO SWAP BACK FOR FREE.", ui::DIM);
            }
            1 => {
                let gun = catalog.weapons.get(kit.primary as usize).map_or("?", |d| d.name);
                shop_ui::section(body, format!("UPGRADES FOR YOUR {gun}  (THEY STAY WITH THE GUN)"));
                let progression = kit.progression(kit.primary);
                for (t, track) in UpgradeTrack::ALL.iter().enumerate() {
                    let item = shop::UPGRADE + t as u8;
                    let level = progression.level(*track);
                    shop_ui::row(body, order, Item::new(track.name(), priced(item), buy(item)).tag(format!("LEVEL {level}")).detail(track_blurb(*track)));
                }
            }
            2 => {
                shop_ui::section(body, "KIT  (CARRIES OVER EVERY ROUND)");
                let next_slots = BAG_SLOTS.get(kit.bag as usize + 1).copied();
                let next_armour = extraction::ARMOUR_HP.get(kit.armour as usize + 1).copied();
                shop_ui::row(body, order, Item::new("ARMOUR", priced(shop::ARMOUR), buy(shop::ARMOUR)).level(kit.armour, 3).detail(next_armour.map_or("FULLY ARMOURED".to_string(), |hp| format!("{hp:.0} ARMOUR A LIFE"))));
                shop_ui::row(body, order, Item::new("BIGGER BAG", priced(shop::BAG), buy(shop::BAG)).level(kit.bag, 3).detail(next_slots.map_or(format!("{} SLOTS - THE BIGGEST", kit.slots()), |n| format!("{} SLOTS NOW, {n} AFTER", kit.slots()))));
                shop_ui::row(body, order, Item::new("AMMO", priced(shop::AMMO), buy(shop::AMMO)).level(kit.ammo, 3).detail("MORE SPARE MAGAZINES FOR EVERY GUN"));
                shop_ui::row(body, order, Item::new("EXTRA GEAR", priced(shop::GEAR_EXTRA), buy(shop::GEAR_EXTRA)).level(kit.gear_extra, 2).detail("ONE MORE OF YOUR GEAR EACH ROUND"));
                shop_ui::section(body, "GEAR  (FREE TO SWAP)");
                body.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(12.0), width: Val::Percent(100.0), ..default() }).with_children(|grid| {
                    for (g, def) in catalog.gear.iter().enumerate().take(10) {
                        let tag = if kit.gear == g as u8 { Price::Tag("EQUIPPED".into(), ui::GOOD) } else { Price::Tag("TAKE".into(), ui::ACCENT) };
                        grid.spawn(Node { width: Val::Px(428.0), ..default() }).with_children(|cell| {
                            shop_ui::row(cell, order, Item::new(def.name, tag, buy(shop::GEAR + g as u8)));
                        });
                    }
                });
            }
            3 => {
                shop_ui::section(body, "ONE ABILITY AT A TIME  -  USE IT WITH X / D-PAD RIGHT");
                for a in 1..ability::COUNT {
                    let item = shop::ABILITY + a;
                    let name = ability::NAMES[a as usize];
                    let price = if kit.ability == a { Price::Tag("EQUIPPED".into(), ui::GOOD) } else { priced(item) };
                    let cooldown = ability::COOLDOWN[a as usize];
                    shop_ui::row(body, order, Item::new(name, price, buy(item)).tag(format!("{cooldown:.0} S COOLDOWN")).detail(ability::BLURBS[a as usize]));
                }
                if kit.ability != ability::NONE {
                    shop_ui::section(body, "LEVEL UP");
                    let name = ability::NAMES[kit.ability as usize];
                    shop_ui::row(body, order, Item::new(name, priced(shop::ABILITY_LEVEL), buy(shop::ABILITY_LEVEL)).level(kit.ability_level, 2).detail(format!("COOLDOWN {:.0} S  -  EACH LEVEL TAKES 20% OFF", kit.cooldown())));
                }
            }
            _ => {
                shop_ui::section(body, if host { "PICK THE NEXT JOB" } else { "THE NEXT JOB  (THE HOST PICKS)" });
                for (i, offer) in x.offers.iter().enumerate() {
                    let district = contract::DISTRICTS.get(offer.district as usize).copied().unwrap_or("?");
                    let mods = if offer.mods == 0 { "A STANDARD JOB".to_string() } else { contract::describe(offer.mods) };
                    let picked = x.pick as usize == i;
                    let price = if picked { Price::Tag("PICKED".into(), ui::GOOD) } else if host { Price::Tag("PICK".into(), ui::ACCENT) } else { Price::Tag(String::new(), ui::DIM) };
                    shop_ui::row(body, order, Item::new(district, price, Act::Order(PlayerCommand::Mode(act::CONTRACT + i as u8))).tag(format!("PAY X{:.2}", contract::bonus(offer.mods))).detail(mods));
                }
            }
        }
        // Ready, always at the bottom.
        let ready = x.ready.contains(&id);
        let waiting = state.roster.iter().filter(|r| r.team == 0 && !r.bot && !x.ready.contains(&r.id)).count();
        body.spawn(Node { margin: UiRect::top(Val::Px(10.0)), column_gap: Val::Px(14.0), align_items: AlignItems::Center, ..default() }).with_children(|foot| {
            ui::sized_button(foot, order, if ready { "READY" } else { "READY UP" }, Act::Order(PlayerCommand::Mode(act::READY)), None, Val::Px(200.0));
            let hint = if ready { format!("WAITING ON {waiting} MORE") } else { "PAGEUP / PAGEDOWN OR BUMPERS SWITCH TABS".to_string() };
            ui::label(foot, hint, 14.0, ui::DIM);
        });
    });
}
