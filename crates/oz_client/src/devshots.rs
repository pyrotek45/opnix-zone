//! Developer test hooks driven by environment variables. None of this runs unless asked for.
//!
//! * `OPNIX_AUTOSTART=1` starts the match from the lobby straight away (host / offline).
//! * `OPNIX_KILLCAM_TEST=dir` checks the kill cam against the truth: while you are alive a
//!   second camera rides in the nearest enemy's real eye (their live position, stance, lean
//!   and aim) and saves what it sees as `dir/live_<t>.png`; when the kill cam plays, each
//!   replayed moment is saved as `dir/replay_<t>.png` with `t` on the same clock, and both
//!   are logged to `dir/views.csv` so the camera numbers can be compared too. Quits after
//!   the first kill cam.
//! * `OPNIX_ADS=weapon[:o,m,b,u,g,s,a]` holds the local player down the sights of that catalog
//!   weapon, fitted with those parts (slot variants), looking level (`OPNIX_ADS_PITCH` radians),
//!   to photograph the sight picture with `OPNIX_SHOTS` (`OPNIX_ADS_HIP=1`: held at rest;
//!   `OPNIX_ADS_FIRE=1`: trigger held).
//! * `OPNIX_SHATTER_CARS=secs`: (offline host) every car's windows shatter that many seconds
//!   into the live match, for photographing the glass going.
//! * `OPNIX_SCRIPT="3 pad South; 4 shot a.png; 5 quit"`: plays the whole program with a made
//!   controller, each command at its second (see [`script`]).
//! * `OPNIX_DOWN_TEST=1`: (offline host, a mode with revives) the nearest other robot is
//!   brought 5 m in front of you, shot down at 4 s and finished off at 7 s, for checking that
//!   a robot already down dies where it lies.
//! * `OPNIX_GARAGE=dir`: pictures of every vehicle from all round, taken in the menus, then quits.
//!   (`OPNIX_GARAGE_KINDS=Tank,Jeep`; with a `!` it is burnt out, with a `1` on the other side.)
//! * `OPNIX_CREW=30:20:4,...`: a camera beside whatever you ride in (yaw and lift in degrees, metres
//!   off), a new one every four seconds.
//! * `OPNIX_EYE=0:90:200:180:-10,...`: a free camera (x, height, z in metres; yaw and pitch in
//!   degrees), five seconds at each; the picture just before it moves on is kept as
//!   `$OPNIX_EYE_DIR/eye<n>.ppm`. For looking at a map and its sky from the air.
//! * `OPNIX_HOUR=n`: (offline host) the lobby's time of day setting, by number.
//! * `OPNIX_WAR=what,...`: (offline host, Battlefield) `rich`: supplies to spend; `works`: one of
//!   every field work in a row ahead of you; `Jeep`, `Tank`, `Carrier` (`Tank1`: the second seat):
//!   you start in one; `wreck`: the vehicle nearest you
//!   is badly hurt after ten seconds; `burn`: another burns out; `pop`: a tank ahead of you is hit,
//!   then blows up; `field`: your vehicle starts out in the open; `die`: you do; `drop`: you fall
//!   from high up; `byTank`, `byScout1`, `bySentry`, `bySky`: an enemy gets that 45 m ahead and
//!   you can take one hit, for the kill cam (`OPNIX_CREW` looks at you under your parachute too).
//! * `OPNIX_FILM=dir`: (offline host, Battlefield) films somebody getting into and out of every
//!   seat of every vehicle, and from seat to seat, as `dir/<vehicle><seat>/<frame>.ppm` at 30 frames a
//!   second (however long each takes to draw), then quits. (`OPNIX_FILM_ONLY=Tank0,Jeep0-2`)
//! * `OPNIX_REEL=shots.txt` films a trailer by a list of shots, with sound: see [`crate::reel`].
//! * `OPNIX_BOARD=0.5`: whoever starts in a vehicle climbs in and out of it over and over, at this
//!   speed.

use crate::{
    avatar::PlayerRobot,
    killcam::KillCam,
    ui::Screen,
};
use bevy::{
    asset::RenderAssetUsages,
    camera::RenderTarget,
    prelude::*,
    render::{
                
        render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages},
        view::screenshot::{Screenshot, ScreenshotCaptured},
    },
};
use oz_sim::prelude::*;
use std::{collections::VecDeque, io::Write};

pub struct DevShotsPlugin;

impl Plugin for DevShotsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, autostart.run_if(in_state(MatchPhase::Active)));
        if std::env::var("OPNIX_DOWN_TEST").is_ok() {
            app.add_systems(Update, down_test.run_if(in_state(MatchPhase::Active)));
        }
        if std::env::var("OPNIX_SCRIPT").is_ok() {
            app.add_systems(PreUpdate, script.after(bevy::input::InputSystems));
        }
        if std::env::var("OPNIX_UI_SHOT").is_ok() {
            app.add_systems(Update, ui_shot);
        }
        if std::env::var("OPNIX_GARAGE").is_ok() {
            app.add_systems(Update, garage.run_if(resource_exists::<Content>));
        }
        if std::env::var("OPNIX_STREAK").is_ok() {
            app.add_systems(Update, streak_test.run_if(in_state(MatchPhase::Active)));
        }
        if std::env::var("OPNIX_CREW").is_ok() {
            app.add_systems(PostUpdate, crew_view.before(bevy::transform::TransformSystems::Propagate).run_if(in_state(MatchPhase::Active)));
        }
        if let Some::<oz_sim::versus::Hours>(hour) = std::env::var("OPNIX_HOUR").ok().and_then(|n| n.parse::<u8>().ok()?.try_into().ok()) {
            app.add_systems(Update, (move |mut state: ResMut<MatchState>| state.time_mode = hour).run_if(in_state(MatchPhase::Active)));
        }
        if std::env::var("OPNIX_EYE").is_ok() {
            app.add_systems(PostUpdate, free_eye.after(crew_view).before(crate::statics::cull_detail).before(bevy::transform::TransformSystems::Propagate).before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate).run_if(in_state(MatchPhase::Active)));
        }
        if std::env::var("OPNIX_FILM").is_ok() {
            app.init_resource::<Film>()
                .add_systems(Update, film_act.in_set(crate::ClientSet::Input).after(crate::input::DrivePlayer).run_if(in_state(MatchPhase::Active)))
                .add_systems(PostUpdate, film_shoot.before(bevy::transform::TransformSystems::Propagate).before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate).run_if(in_state(MatchPhase::Active)));
        }
        if std::env::var("OPNIX_WAR").is_ok() {
            app.add_systems(Update, war_test.in_set(crate::ClientSet::Input).run_if(in_state(MatchPhase::Active)));
        }
        if std::env::var("OPNIX_SHATTER_CARS").is_ok() {
            app.add_systems(Update, shatter_cars.run_if(in_state(MatchPhase::Active)));
        }
        if std::env::var("OPNIX_FACE_HUSK").is_ok() {
            app.add_systems(Update, face_husk.in_set(crate::ClientSet::Input).after(crate::input::DrivePlayer).run_if(in_state(MatchPhase::Active)));
        }
        if std::env::var("OPNIX_POSE_CAM").is_ok() {
            app.add_systems(Update, pose_cam.after(crate::avatar::AnimateRigs).run_if(in_state(MatchPhase::Active)));
        }
        if std::env::var("OPNIX_ADS").is_ok() {
            app.add_systems(Update, hold_sights.in_set(crate::ClientSet::Input).after(crate::input::DrivePlayer).run_if(in_state(MatchPhase::Active)));
        }
        if std::env::var("OPNIX_KILLCAM_TEST").is_ok() {
            app.add_systems(Update, killcam_test.after(crate::avatar::AnimateRigs).run_if(in_state(MatchPhase::Active)));
        }
    }
}

/// One line of `OPNIX_SCRIPT`: `SECOND COMMAND ARGUMENTS`, separated by `;`.
/// * `pad BUTTON` taps a button of the made controller (names as in `GamepadButton`);
/// * `hold BUTTON` / `free BUTTON` keep one down and let it go;
/// * `move X Y`, `look X Y` set the sticks; `key CODE` taps a key (`KeyV`, `Escape`);
/// * `at X Y Z` puts your player there, `view YAW PITCH` turns it; `shot PATH` takes a picture; `quit`.
fn script(
    time: Res<Time<Real>>,
    mut commands: Commands,
    mut lines: Local<Option<Vec<(f32, Vec<String>)>>>,
    mut lift: Local<Vec<GamepadButton>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut lift_keys: Local<Vec<KeyCode>>,
    mut pads: Query<&mut Gamepad>,
    mut players: Query<(&mut PlayerInput, &mut Transform), With<LocalPlayer>>,
    mut exit: MessageWriter<AppExit>,
) {
    let lines = lines.get_or_insert_with(|| {
        let text = std::env::var("OPNIX_SCRIPT").unwrap_or_default();
        text.split(';').filter_map(|line| {
            let mut words = line.split_whitespace().map(str::to_string);
            Some((words.next()?.parse().ok()?, words.collect()))
        }).collect()
    });
    let Ok(mut pad) = pads.single_mut() else {
        if pads.is_empty() {
            commands.spawn((Gamepad::default(), Name::new("Xbox Controller")));
        }
        return;
    };
    for button in lift.drain(..) {
        pad.digital_mut().release(button);
    }
    for key in lift_keys.drain(..) {
        keys.release(key);
    }
    // One a frame, so each press is seen by itself.
    if lines.first().is_none_or(|(at, _)| *at > time.elapsed_secs()) {
        return;
    }
    let (at, words) = lines.remove(0);
    let number = |i: usize| words.get(i).and_then(|w| w.parse::<f32>().ok()).unwrap_or(0.0);
    let button = || {
        use GamepadButton as B;
        [B::South, B::East, B::North, B::West, B::LeftTrigger, B::RightTrigger, B::LeftTrigger2, B::RightTrigger2, B::Select, B::Start, B::LeftThumb, B::RightThumb, B::DPadUp, B::DPadDown, B::DPadLeft, B::DPadRight]
            .into_iter().find(|b| words.get(1).is_some_and(|w| format!("{b:?}") == *w))
    };
    match words.first().map(String::as_str) {
        Some("pad") => {
            if let Some(button) = button() {
                pad.digital_mut().press(button);
                lift.push(button);
            }
        }
        Some("hold") => {
            if let Some(button) = button() {
                pad.digital_mut().press(button);
            }
        }
        Some("free") => {
            if let Some(button) = button() {
                pad.digital_mut().release(button);
            }
        }
        Some("move") => {
            pad.analog_mut().set(GamepadAxis::LeftStickX, number(1));
            pad.analog_mut().set(GamepadAxis::LeftStickY, number(2));
        }
        Some("look") => {
            pad.analog_mut().set(GamepadAxis::RightStickX, number(1));
            pad.analog_mut().set(GamepadAxis::RightStickY, number(2));
        }
        Some("key") => {
            let key = [KeyCode::KeyV, KeyCode::KeyZ, KeyCode::KeyY, KeyCode::Escape, KeyCode::Tab, KeyCode::Enter, KeyCode::Delete].into_iter().find(|k| words.get(1).is_some_and(|w| format!("{k:?}") == *w));
            if let Some(key) = key {
                keys.press(key);
                lift_keys.push(key);
            }
        }
        Some("view") => {
            for (mut input, _) in &mut players {
                (input.yaw, input.pitch) = (number(1), number(2));
            }
        }
        Some("at") => {
            for (_, mut body) in &mut players {
                body.translation = Vec3::new(number(1), number(2), number(3));
            }
        }
        Some("shot") => { commands.spawn(Screenshot::primary_window()).observe(save_ppm(words.get(1).cloned().unwrap_or_default())); }
        Some("quit") => { exit.write(AppExit::Success); }
        _ => warn!("OPNIX_SCRIPT: {at} {words:?}?"),
    }
    info!("OPNIX_SCRIPT {at} {words:?}");
}

fn war_test(time: Res<Time>, map: Res<Map>, mut state: ResMut<MatchState>, mut me: Query<(&mut Player, &mut Transform, &PlayerInput, &mut Health), With<LocalPlayer>>, mut clock: Local<f32>, mut fx: MessageWriter<FxEvent>, mut commands: Commands) {
    use oz_sim::war::{WORKS, Work, vehicle::ahead};
    let Ok((mut me, mut at, input, mut health)) = me.single_mut() else { return };
    if state.phase != Phase::Live {
        return;
    }
    let was = *clock;
    *clock += time.delta_secs();
    let at_time = |t: f32| was < t && *clock >= t;
    for what in std::env::var("OPNIX_WAR").unwrap_or_default().split(',') {
        match what {
            "rich" if at_time(0.3) => state.war.earn(me.id, 900),
            "works" if at_time(0.4) => {
                let (go, side) = (ahead(input.yaw), Quat::from_rotation_y(input.yaw) * Vec3::X);
                for (i, def) in WORKS.iter().enumerate() {
                    let p = at.translation + go * 11.0 + side * ((i as f32 - 4.0) * 6.0);
                    let id = state.war.next_id();
                    state.war.works.push(Work { id, kind: def.kind, team: me.team, owner: me.id, at: map.ground(p.x, p.z), turn: (input.yaw.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU * 256.0) as i32 as u8, hp: 255, built: 250 });
                    state.war.exact.push((id, def.hp, 0.98));
                }
            }
            "wreck" if at_time(10.0) => {
                if let Some(v) = state.war.vehicles.iter_mut().filter(|v| v.hp > 0.0).min_by(|a, b| a.pos.distance(at.translation).total_cmp(&b.pos.distance(at.translation))) {
                    v.hp *= 0.2;
                }
            }
            // A tank ahead, then its end.
            "pop" if *clock > 1.0 => {
                let ahead = Quat::from_rotation_y(input.yaw) * Vec3::NEG_Z;
                if let Some(v) = state.war.vehicles.iter_mut().find(|v| v.team == me.team && format!("{:?}", v.kind) == "Tank") {
                    if at_time(1.6) {
                        let p = at.translation + ahead * 15.0;
                        (v.pos, v.yaw) = (map.ground(p.x, p.z), input.yaw + 0.9);
                    }
                    if at_time(4.0) {
                        v.hp *= 0.6;
                    }
                    if at_time(6.0) {
                        v.hp = 0.0;
                    }
                }
            }
            // Whatever you sit in, out in the open.
            "field" if at_time(1.6) => {
                if let Some(v) = state.war.vehicles.iter_mut().find(|v| v.seats.contains(&me.id)) {
                    let p = v.pos + Quat::from_rotation_y(v.yaw) * Vec3::NEG_Z * 62.0;
                    v.pos = map.ground(p.x, p.z);
                }
            }
            "burn" if at_time(12.0) => {
                if let Some(v) = state.war.vehicles.iter_mut().find(|v| v.hp > 0.0 && !v.seats.contains(&me.id)) {
                    v.hp = 0.0;
                }
            }
            // An enemy gunship hangs ahead, for a seeker to look at; `flares`: with its flares out.
            "sky" | "flares" if *clock > 1.5 => {
                let ahead = Quat::from_rotation_y(input.yaw) * Vec3::NEG_Z;
                let pilot = state.roster.iter().find(|r| r.team != me.team).map(|r| r.id);
                if let (Some(pilot), Some(v)) = (pilot, state.war.vehicles.iter_mut().find(|v| v.team != me.team && format!("{:?}", v.kind) == "Gunship")) {
                    v.seats[0] = pilot;
                    (v.aloft, v.power, v.vel, v.hp) = (true, 1.0, Vec3::ZERO, 400.0);
                    v.pos = at.translation + ahead * 46.0 + Vec3::Y * 13.0;
                    v.yaw = input.yaw + 1.1;
                    if what == "flares" && v.flares < 14.0 {
                        v.flares = 18.0;
                    }
                }
            }
            // High up, with nothing under your feet.
            "drop" if at_time(1.6) => at.translation.y += 130.0,
            // Hit by something that is nowhere near.
            "bySky" => {
                if at_time(6.0) {
                    let by = state.roster.iter().find(|r| r.team != me.team).map(|r| (r.name.clone(), r.team, r.id));
                    fx.write(FxEvent::Explosion { at: at.translation + Vec3::X, radius: 6.0 });
                    me.last_hit = oz_sim::player::part::BLAST;
                    if let Some((name, team, id)) = by {
                        oz_sim::player::damage_player(&mut health, &mut me, 500.0, Some((&name, team, id)), &mut state, &mut fx);
                    }
                }
            }
            "bySentry" if at_time(2.0) => {
                let by = state.roster.iter().find(|r| r.team != me.team).map_or(1, |r| r.id);
                let p = at.translation + Quat::from_rotation_y(input.yaw) * Vec3::NEG_Z * 22.0;
                health.hp = 60.0;
                commands.spawn((
                    MatchEntity,
                    oz_sim::killstreak::Sentry { owner: by, team: 1 - me.team, life: 40.0, cooldown: 3.0 },
                    oz_sim::killstreak::Aircraft { look: oz_core::content::ShotLook::Sentry, hp: 300.0, team: 1 - me.team, owner: by, radius: 0.8, hit_by: None },
                    Transform::from_translation(map.ground(p.x, p.z) + Vec3::Y * 0.55),
                ));
            }
            _ if what.starts_with("by") && *clock > 1.5 && health.alive() => {
                let name = &what[2..];
                let (name, seat) = name.split_at(name.find(|c: char| c.is_ascii_digit()).unwrap_or(name.len()));
                let team = me.team;
                let by = state.roster.iter().find(|r| r.team != team).map(|r| r.id);
                health.hp = health.hp.min(20.0);
                me.protect = 0.0;
                let spot = at.translation + Quat::from_rotation_y(input.yaw) * Vec3::NEG_Z * 45.0;
                if let (Some(by), Some(v)) = (by, state.war.vehicles.iter_mut().find(|v| v.team != me.team && format!("{:?}", v.kind) == name)) {
                    if at_time(1.7) {
                        (v.pos, v.yaw, v.turret) = (map.ground(spot.x, spot.z), input.yaw + 2.6, input.yaw + 2.6);
                        if v.kind.flies() {
                            (v.aloft, v.power, v.pos.y) = (true, 1.0, v.pos.y + 18.0);
                        }
                    }
                    v.seats = [oz_sim::war::vehicle::EMPTY; oz_sim::war::vehicle::SEATS];
                    v.seats[seat.parse().unwrap_or(0)] = by;
                    if at_time(9.0) {
                        oz_sim::player::damage_player(&mut health, &mut me, 500.0, Some(("BOT", 1 - team, by)), &mut state, &mut fx);
                    }
                }
            }
            "die" if at_time(6.0) => health.hp = 0.0,
            "hurt" if at_time(14.0) => state.war.vehicles.iter_mut().filter(|v| v.team == me.team).for_each(|v| v.hp *= 0.3),
            _ if what.starts_with(char::is_uppercase) && *clock > 1.5 && *clock < 4.0 && state.war.seat(me.id).is_none() => {
                let (name, seat) = what.split_at(what.find(|c: char| c.is_ascii_digit()).unwrap_or(what.len()));
                if let Some(v) = state.war.vehicles.iter_mut().find(|v| format!("{:?}", v.kind) == name && v.team == me.team) {
                    v.seats[seat.parse().unwrap_or(0)] = me.id;
                }
            }
            _ => {}
        }
    }
}

fn shatter_cars(time: Res<Time>, map: Res<Map>, mut state: ResMut<MatchState>, mut clock: Local<f32>) {
    if !matches!(state.phase, Phase::Live | Phase::Night) {
        return;
    }
    *clock += time.delta_secs();
    let at = std::env::var("OPNIX_SHATTER_CARS").ok().and_then(|s| s.parse().ok()).unwrap_or(2.4f32);
    if *clock < at || *clock - time.delta_secs() >= at {
        return;
    }
    for (i, w) in map.windows.iter().enumerate() {
        if w.vehicle.is_some()
            && let Some(pane) = state.panes.get_mut(i)
        {
            *pane = 1;
        }
    }
}

fn autostart(screen: Res<Screen>, state: Res<MatchState>, players: Query<&Player, With<LocalPlayer>>, mut orders: MessageWriter<CommandEvent>, mut asked: Local<f32>, time: Res<Time>) {
    if std::env::var("OPNIX_AUTOSTART").is_err() || state.phase != Phase::Lobby || *screen != Screen::Lobby || state.countdown > 0.0 {
        return;
    }
    let now = time.elapsed_secs();
    if now - *asked < 1.0 {
        return;
    }
    *asked = now;
    if let Ok(me) = players.single() {
        orders.write(CommandEvent { player: me.id, command: PlayerCommand::Lobby(LobbyAction::Start) });
    }
}

/// `OPNIX_UI_SHOT=path.png`: photographs a menu screen, then quits.
/// * `OPNIX_UI_SCREEN=join|settings|controls` opens that screen from the main menu first;
/// * otherwise, once in the lobby, `OPNIX_UI_LOBBY=mode-1,mapkind,size+1,map+1,newmap,copy,page1`
///   steps through those lobby actions (each once the lobby has settled on the last);
/// * the picture is taken `OPNIX_UI_DELAY` seconds (default 3) after the last step.
#[allow(clippy::too_many_arguments)]
fn ui_shot(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut screen: ResMut<Screen>,
    state: Option<Res<MatchState>>,
    players: Query<&Player, With<LocalPlayer>>,
    mut orders: MessageWriter<CommandEvent>,
    mut acts: MessageWriter<crate::ui::ActEvent>,
    mut exit: MessageWriter<AppExit>,
    mut progress: Local<(usize, f32, bool)>,
) {
    let Ok(path) = std::env::var("OPNIX_UI_SHOT") else { return };
    let now = time.elapsed_secs();
    let step = progress.0;
    if progress.2 {
        if now - progress.1 > 2.0 {
            exit.write(AppExit::Success);
        }
        return;
    }
    let delay = std::env::var("OPNIX_UI_DELAY").ok().and_then(|d| d.parse().ok()).unwrap_or(3.0f32);
    let wanted = std::env::var("OPNIX_UI_SCREEN").ok();
    let ready = match wanted.as_deref() {
        Some(name) => {
            let target = match name {
                "join" => Screen::Join,
                "controls" => Screen::Controls,
                _ => Screen::Settings,
            };
            if *screen == Screen::Main && now > 3.0 {
                *screen = target.clone();
                progress.1 = now;
            }
            *screen == target
        }
        None => {
            let settled = state.as_ref().is_some_and(|s| s.phase == Phase::Lobby && s.change_in <= 0.0 && !s.reroll && s.countdown <= 0.0);
            if !(settled && *screen == Screen::Lobby) {
                progress.1 = now;
                return;
            }
            let steps: Vec<String> = std::env::var("OPNIX_UI_LOBBY").unwrap_or_default().split(',').filter(|s| !s.is_empty()).map(str::to_string).collect();
            if step < steps.len() {
                if now - progress.1 > 2.5
                    && let Ok(me) = players.single()
                {
                    let action = match steps[step].as_str() {
                        "mode-1" => Some(LobbyAction::Mode(-1)),
                        "mode+1" => Some(LobbyAction::Mode(1)),
                        "mapkind" => Some(LobbyAction::MapKind),
                        "size-1" => Some(LobbyAction::MapSize(-1)),
                        "size+1" => Some(LobbyAction::MapSize(1)),
                        "map+1" => Some(LobbyAction::Map(1)),
                        "map-1" => Some(LobbyAction::Map(-1)),
                        "newmap" => Some(LobbyAction::NewMap),
                        "copy" => {
                            acts.write(crate::ui::ActEvent(crate::ui::Act::CopyCode));
                            None
                        }
                        "page1" => {
                            acts.write(crate::ui::ActEvent(crate::ui::Act::LobbyPage(1)));
                            None
                        }
                        _ => None,
                    };
                    if let Some(action) = action {
                        orders.write(CommandEvent { player: me.id, command: PlayerCommand::Lobby(action) });
                    }
                    progress.0 += 1;
                    progress.1 = now;
                }
                return;
            }
            true
        }
    };
    if ready && now - progress.1 > delay {
        commands.spawn(Screenshot::primary_window()).observe(save_ppm(path));
        progress.2 = true;
        progress.1 = now;
    }
}

#[derive(Component)]
struct TruthCamera;

/// Saves a screenshot as a plain PPM (no image encoders needed); `path` ends in `.png` for
/// readability and is written as `.ppm` beside it.
pub fn save_ppm(path: String) -> impl FnMut(On<ScreenshotCaptured>) {
    move |trigger| {
        let Ok(image) = trigger.event().image.clone().try_into_dynamic() else { return };
        let rgb = image.to_rgb8();
        let mut bytes = format!("P6\n{} {}\n255\n", rgb.width(), rgb.height()).into_bytes();
        bytes.extend_from_slice(rgb.as_raw());
        let _ = std::fs::write(path.replace(".png", ".ppm"), bytes);
    }
}

#[derive(Default)]
struct Test {
    image: Option<Handle<Image>>,
    last: f32,
    saved: VecDeque<(f32, String)>,
    played: bool,
    replay_last: f32,
    done_at: Option<f32>,
}

#[allow(clippy::too_many_arguments)]
fn killcam_test(
    mut commands: Commands,
    time: Res<Time>,
    state: Res<MatchState>,
    statics: Res<Statics>,
    cam: Res<KillCam>,
    mut images: ResMut<Assets<Image>>,
    mut test: Local<Test>,
    players: Query<(&Player, &Transform, &PlayerInput, &Health, Has<LocalPlayer>)>,
    mut robots: Query<(&Player, &mut Visibility, Has<LocalPlayer>), (With<PlayerRobot>, Without<TruthCamera>)>,
    mut truth: Query<(&mut Transform, &mut Camera), (With<TruthCamera>, Without<Player>)>,
    world: Query<&GlobalTransform, With<crate::view::WorldCamera>>,
    mut exit: MessageWriter<AppExit>,
) {
    let Ok(dir) = std::env::var("OPNIX_KILLCAM_TEST") else { return };
    let now = time.elapsed_secs();
    let log = |line: String| {
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(format!("{dir}/views.csv")) {
            let _ = writeln!(file, "{line}");
        }
    };
    if let Some(at) = test.done_at {
        if now > at {
            exit.write(AppExit::Success);
        }
        return;
    }
    let image = test
        .image
        .get_or_insert_with(|| {
            let size = Extent3d { width: 640, height: 360, depth_or_array_layers: 1 };
            let mut image = Image::new_fill(size, TextureDimension::D2, &[0, 0, 0, 255], TextureFormat::Bgra8UnormSrgb, RenderAssetUsages::default());
            image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
            let handle = images.add(image);
            commands.spawn((
                MatchEntity,
                TruthCamera,
                Camera3d::default(),
                RenderTarget::Image(handle.clone().into()),
                Camera { order: -5, clear_color: ClearColorConfig::Custom(Color::srgb(0.55, 0.6, 0.7)), ..default() },
                Projection::Perspective(PerspectiveProjection { fov: crate::view::BASE_FOV.to_radians(), near: 0.05, far: 600.0, ..default() }),
                Msaa::Off,
                bevy::render::view::Tonemapping::Reinhard,
                Transform::default(),
            ));
            log("kind,t,x,y,z,yaw,pitch,victim_x,victim_y,victim_z".into());
            handle
        })
        .clone();
    let Some(me) = players.iter().find(|(.., local)| *local) else { return };
    let playing = cam.playing();
    let Ok((mut truth_at, mut truth_cam)) = truth.single_mut() else { return };
    truth_cam.is_active = !playing && state.phase == Phase::Live && me.3.alive();

    if playing {
        if !test.played
            && let Some((killer, death)) = cam.replay_subject()
        {
            for (t, p, yaw, pitch) in cam.track(killer).into_iter().filter(|(t, ..)| (*t - death).abs() < 4.0) {
                log(format!("recorded,{t:.3},{:.3},{:.3},{:.3},{yaw:.4},{pitch:.4},,,", p.x, p.y, p.z));
            }
            log(format!("death,{death:.3},,,,,,,,"));
        }
        test.played = true;
        let Some(clock) = cam.replay_clock() else { return };
        if clock - test.replay_last >= 0.1 {
            test.replay_last = clock;
            commands.spawn(Screenshot::primary_window()).observe(save_ppm(format!("{dir}/replay_{clock:08.2}.png")));
            if let Ok(eye) = world.single() {
                let (yaw, pitch, _) = eye.rotation().to_euler(EulerRot::YXZ);
                let p = eye.translation();
                let pov = cam.pov.map_or("none".to_string(), |v| format!("{:.3} {:.3} {:.3} yaw {:.4} pitch {:.4}", v.at.x, v.at.y, v.at.z, v.yaw, v.pitch));
                log(format!("replay,{clock:.3},{:.3},{:.3},{:.3},{yaw:.4},{pitch:.4},pov {pov},,", p.x, p.y, p.z));
            }
        }
        return;
    }
    if test.played {
        test.done_at = Some(now + 1.0);
        return;
    }
    if state.phase != Phase::Live || !me.3.alive() {
        return;
    }
    // The nearest living enemy: the one who will kill us in a 1v1.
    let (my_player, my_at) = (me.0, me.1.translation);
    let Some(enemy) = players.iter().filter(|(p, _, _, h, local)| !local && p.team != my_player.team && h.alive()).min_by(|a, b| a.1.translation.distance(my_at).total_cmp(&b.1.translation.distance(my_at))) else {
        return;
    };
    for (player, mut shown, own) in &mut robots {
        let wanted = if player.id == enemy.0.id { Visibility::Hidden } else if own { Visibility::Inherited } else { continue };
        if *shown != wanted {
            *shown = wanted;
        }
    }
    let eye = oz_sim::player::eye_point(&statics, enemy.1.translation, enemy.2);
    *truth_at = Transform::from_translation(eye).with_rotation(Quat::from_euler(EulerRot::YXZ, enemy.2.yaw, enemy.2.pitch, 0.0));
    if now - test.last >= 0.2 {
        test.last = now;
        let path = format!("{dir}/live_{now:08.2}.png");
        commands.spawn(Screenshot::image(image)).observe(save_ppm(path.clone()));
        log(format!("live,{now:.3},{:.3},{:.3},{:.3},{:.4},{:.4},{:.3},{:.3},{:.3}", eye.x, eye.y, eye.z, enemy.2.yaw, enemy.2.pitch, my_at.x, my_at.y, my_at.z));
        test.saved.push_back((now, path));
        // Only the last few seconds matter.
        while test.saved.front().is_some_and(|(t, _)| *t < now - 6.0) {
            if let Some((_, old)) = test.saved.pop_front() {
                let _ = std::fs::remove_file(old.replace(".png", ".ppm"));
            }
        }
    }
}

#[derive(Component)]
struct PoseCamera;

/// `OPNIX_POSE_CAM=dir`: a camera off to the right of your own robot (and a little
/// ahead, along the look) films it once a second as `dir/pose_<t>.ppm`, so its pose can be
/// judged side on. `OPNIX_POSE_SIDE=-1` films from the left.
fn pose_cam(
    mut commands: Commands,
    time: Res<Time>,
    mut images: ResMut<Assets<Image>>,
    mut image: Local<Option<Handle<Image>>>,
    mut last: Local<f32>,
    me: Query<(&Transform, &PlayerInput), With<LocalPlayer>>,
    mut cams: Query<&mut Transform, (With<PoseCamera>, Without<LocalPlayer>)>,
) {
    let Ok(dir) = std::env::var("OPNIX_POSE_CAM") else { return };
    let handle = image
        .get_or_insert_with(|| {
            let size = Extent3d { width: 640, height: 480, depth_or_array_layers: 1 };
            let mut target = Image::new_fill(size, TextureDimension::D2, &[0, 0, 0, 255], TextureFormat::Bgra8UnormSrgb, RenderAssetUsages::default());
            target.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
            let handle = images.add(target);
            commands.spawn((
                MatchEntity,
                PoseCamera,
                Camera3d::default(),
                RenderTarget::Image(handle.clone().into()),
                Camera { order: -6, clear_color: ClearColorConfig::Custom(Color::srgb(0.55, 0.6, 0.7)), ..default() },
                Projection::Perspective(PerspectiveProjection { fov: 50f32.to_radians(), near: 0.05, far: 300.0, ..default() }),
                Msaa::Off,
                bevy::render::view::Tonemapping::Reinhard,
                Transform::default(),
            ));
            handle
        })
        .clone();
    let mut mine = me.iter();
    let count = mine.len();
    let Some((body, input)) = mine.next() else { return };
    if count != 1 {
        warn_once!("pose cam: {count} local players");
    }
    let side: f32 = std::env::var("OPNIX_POSE_SIDE").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0);
    let look = Quat::from_rotation_y(input.yaw);
    let chest = body.translation + Vec3::Y * 1.0;
    let at = chest + look * Vec3::new(2.6 * side, 0.5, -0.8);
    if let Ok(mut cam) = cams.single_mut() {
        *cam = Transform::from_translation(at).looking_at(chest, Vec3::Y);
    }
    let now = time.elapsed_secs();
    if now - *last >= 1.0 {
        *last = now;
        info!("pose cam at {at} looking at {chest}");
        commands.spawn(Screenshot::image(handle)).observe(save_ppm(format!("{dir}/pose_{now:07.2}.png")));
    }
}

/// `OPNIX_ADS=weapon[:parts]`: aim down the sights of the given gun, kitted as asked. Several,
/// split by `;`, are shown in turn once the match is live, `OPNIX_ADS_SECS` (3) each, and
/// announced in the log (`ADS n`).
#[allow(clippy::too_many_arguments)]
fn hold_sights(
    time: Res<Time<Real>>,
    state: Res<MatchState>,
    mut shown: Local<(f32, usize)>,
    mut controls: ResMut<crate::input::Controls>, mut players: Query<(&mut PlayerInput, &mut Arsenal), With<LocalPlayer>>, mut pulse: Local<u32>,
) {
    let Ok(list) = std::env::var("OPNIX_ADS") else { return };
    let guns: Vec<&str> = list.split(';').collect();
    let secs = std::env::var("OPNIX_ADS_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(3.0f32);
    if state.phase == Phase::Live {
        shown.0 += time.delta_secs();
        let turn = (shown.0 / secs) as usize + 1;
        if turn != shown.1 {
            shown.1 = turn;
            eprintln!("ADS {}", turn - 1);
        }
    }
    let spec = guns[shown.1.saturating_sub(1) % guns.len()];
    let Ok((mut input, mut arsenal)) = players.single_mut() else { return };
    let mut halves = spec.splitn(2, ':');
    let Some(weapon) = halves.next().and_then(|w| w.trim().parse::<usize>().ok()) else { return };
    let parts: Vec<u8> = halves.next().unwrap_or("").split(',').filter_map(|p| p.trim().parse().ok()).collect();
    let Some(state) = arsenal.weapons.get_mut(weapon) else { return };
    state.owned = true;
    for (slot, part) in parts.iter().enumerate().take(oz_core::arsenal::SLOT_COUNT) {
        state.equipped[slot] = *part;
    }
    // `OPNIX_ADS_MODS=arc:3,heavy:2`: those mods fitted, to photograph their hardware.
    if let Ok(list) = std::env::var("OPNIX_ADS_MODS") {
        let mut mods = [None; oz_core::arsenal::MOD_SLOTS];
        for (slot, item) in list.split(',').take(oz_core::arsenal::MOD_SLOTS).enumerate() {
            let mut bits = item.split(':');
            let name = bits.next().unwrap_or("").trim().to_uppercase();
            let level = bits.next().and_then(|l| l.parse().ok()).unwrap_or(1u8);
            if let Some(kind) = oz_core::arsenal::ModKind::ALL.into_iter().find(|k| k.name() == name) {
                mods[slot] = Some((kind, level));
            }
        }
        state.mods = mods;
    }
    arsenal.current = weapon as u8;
    input.weapon = weapon as u8;
    input.pitch = std::env::var("OPNIX_ADS_PITCH").ok().and_then(|p| p.parse().ok()).unwrap_or(0.0);
    // `OPNIX_ADS_FIRE=1`: holding the trigger, to photograph bolts and beams in flight.
    if std::env::var("OPNIX_ADS_FIRE").is_ok() {
        let state = &mut arsenal.weapons[weapon];
        state.ammo = state.ammo.max(60);
        state.reserve = state.reserve.max(300);
        // Pulsed, so semi-automatics fire too.
        *pulse += 1;
        if *pulse % 6 < 3 {
            input.buttons |= buttons::FIRE;
        } else {
            input.buttons &= !buttons::FIRE;
        }
    } else {
        input.buttons &= !buttons::FIRE;
    }
    // `OPNIX_ADS_HIP=1`: the same gun, held at rest instead of down the sights.
    let aim = std::env::var("OPNIX_ADS_HIP").is_err();
    if aim {
        input.buttons |= buttons::AIM;
    } else {
        input.buttons &= !buttons::AIM;
    }
    controls.aim = aim;
}

/// `OPNIX_FACE_HUSK=1`: keeps the local player looking at the nearest husk, so screenshots
/// catch them as they come.
fn face_husk(mut me: Query<(&Transform, &mut PlayerInput), With<LocalPlayer>>, husks: Query<&Transform, (With<Enemy>, Without<LocalPlayer>)>) {
    let Ok((at, mut input)) = me.single_mut() else { return };
    let eye = at.translation + Vec3::Y * 1.6;
    let Some(husk) = husks.iter().map(|t| t.translation + Vec3::Y * 1.0).min_by(|a, b| a.distance(eye).total_cmp(&b.distance(eye))) else { return };
    let dir = (husk - eye).normalize_or(Vec3::NEG_Z);
    input.yaw = f32::atan2(-dir.x, -dir.z);
    input.pitch = dir.y.clamp(-1.0, 1.0).asin();
}

fn down_test(
    time: Res<Time>,
    mut clock: Local<f32>,
    mut victim: Local<Option<Entity>>,
    mut state: ResMut<MatchState>,
    mut me: Query<(&Player, &Transform, &PlayerInput, &mut Health), With<LocalPlayer>>,
    mut others: Query<(Entity, &mut Player, &mut Transform, &mut Health), Without<LocalPlayer>>,
    mut fx: MessageWriter<FxEvent>,
) {
    if state.phase != Phase::Live {
        return;
    }
    state.team_revives = true;
    let Ok((my, mine, input, mut my_health)) = me.single_mut() else { return };
    // The camera has to live through it.
    my_health.hp = my_health.max;
    let (name, team, id) = (my.name.clone(), my.team, my.id);
    let before = *clock;
    *clock += time.delta_secs();
    let ahead = mine.translation + Vec3::new(-input.yaw.sin(), 0.0, -input.yaw.cos()) * 5.0;
    let facing = Quat::from_rotation_y(input.yaw + std::f32::consts::PI);
    if victim.is_none() {
        *victim = others.iter().filter(|(_, p, _, h)| p.team != team && h.alive()).map(|(e, ..)| e).next();
    }
    let Some(target) = *victim else { return };
    let Ok((_, mut player, mut transform, mut health)) = others.get_mut(target) else { return };
    // Held in front of the camera until it is shot down; after that it lies where it fell.
    if *clock < 4.0 && health.alive() {
        transform.translation = ahead;
        transform.rotation = facing;
    }
    for at in [4.0, 7.0] {
        if before < at && *clock >= at {
            let amount = health.hp + 50.0;
            oz_sim::player::damage_player(&mut health, &mut player, amount, Some((&name, team, id)), &mut state, &mut fx);
            info!("down test at {at} s: downed {} alive {}", state.is_downed(player.id), health.alive());
        }
    }
}

fn booth(width: u32, height: u32) -> Image {
    let size = Extent3d { width, height, depth_or_array_layers: 1 };
    let mut target = Image::new_fill(size, TextureDimension::D2, &[0, 0, 0, 255], TextureFormat::Bgra8UnormSrgb, RenderAssetUsages::default());
    target.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
    target
}

fn booth_camera(target: Handle<Image>) -> impl Bundle {
    (
        Camera3d::default(),
        RenderTarget::Image(target.into()),
        Camera { order: -7, clear_color: ClearColorConfig::Custom(Color::srgb(0.62, 0.72, 0.82)), ..default() },
        Projection::Perspective(PerspectiveProjection { fov: 34f32.to_radians(), near: 0.05, far: 300.0, ..default() }),
        AmbientLight { brightness: 700.0, ..default() },
        Msaa::Sample4,
        bevy::render::view::Tonemapping::Reinhard,
        Transform::default(),
    )
}

/// See `OPNIX_GARAGE`.
#[allow(clippy::too_many_arguments)]
fn garage(
    mut commands: Commands,
    (mut images, mut meshes, mut bench): (ResMut<Assets<Image>>, ResMut<Assets<Mesh>>, ResMut<crate::war::Garage>),
    (art, surfaces): (Option<Res<crate::art::Art>>, Option<Res<crate::surfaces::Surfaces>>),
    (time, content): (Res<Time>, Res<Content>),
    mut set: Local<Option<(Handle<Image>, Entity, usize, f32)>>,
    mut exit: MessageWriter<AppExit>,
) {
    use oz_sim::war::vehicle::Kind;
    let (Ok(dir), Some(art), Some(surfaces)) = (std::env::var("OPNIX_GARAGE"), art, surfaces) else { return };
    const ROUND: [(f32, f32, f32); 6] = [(35.0, 16.0, 1.0), (145.0, 18.0, 1.0), (90.0, 5.0, 1.0), (0.0, 8.0, 1.0), (215.0, 50.0, 1.0), (62.0, 10.0, 0.55)];
    // For a poster: one view, without a floor, on black and on white (their difference is what
    // the vehicle covers).
    const POSTER: [(f32, f32, f32); 2] = [(42.0, 11.0, 1.0); 2];
    let poster = std::env::var("OPNIX_GARAGE_POSTER").is_ok();
    let views: &[(f32, f32, f32)] = if poster { &POSTER } else { &ROUND };
    let kinds = std::env::var("OPNIX_GARAGE_KINDS").unwrap_or("Jeep,Tank,Carrier,Nest,FieldGun".into());
    let all = [Kind::Jeep, Kind::Tank, Kind::Carrier, Kind::Nest, Kind::FieldGun, Kind::Scout, Kind::Gunship, Kind::Transport, Kind::Jet];
    // `parts`: every attachment, on its own.
    let mut parts = if kinds == "parts" { portraits(&content) } else { Vec::new() };
    // (`OPNIX_GARAGE_HALF=0|1`: every other one, so two runs share the work.)
    if let Some(half) = std::env::var("OPNIX_GARAGE_HALF").ok().and_then(|h| h.parse::<usize>().ok()) {
        parts = parts.into_iter().skip(half).step_by(2).collect();
    }
    // `guns`: every gun of the catalog instead, with its figures in the log; `streaks`: every killstreak.
    if kinds == "guns" || kinds == "streaks" || kinds == "parts" {
        let streaks: Vec<BlockModel> = oz_sim::killstreak::STREAKS.iter().map(|s| crate::actors::streak_portrait(s.id)).collect();
        let guns: Vec<&WeaponDef> = content.weapons.iter().filter(|w| w.frame.is_some() && std::env::var("OPNIX_GARAGE_ONLY").map_or(true, |o| o.split(',').any(|n| w.name.starts_with(n)))).collect();
        // (West and south of the world, which is then behind the camera.)
        let spot = |i: usize| Vec3::new(-600.0 - i as f32 * 60.0, 300.0, 600.0);
        if set.is_none() {
            let handle = images.add(booth(2560, 1440));
            for (i, model) in streaks.iter().enumerate().filter(|_| kinds == "streaks") {
                let def = &oz_sim::killstreak::STREAKS[i];
                eprintln!("STREAK|{}|{}|{}|{}", def.id, def.name, def.kills, def.blurb);
                let root = commands.spawn(Transform::from_translation(spot(i))).id();
                art.spawn(&mut commands, root, &art.bake(model, &mut meshes));
            }
            for (i, (line, model)) in parts.iter().enumerate() {
                eprintln!("PART|{line}");
                let root = commands.spawn(Transform::from_translation(spot(i))).id();
                art.spawn(&mut commands, root, &art.bake(model, &mut meshes));
            }
            for (i, def) in guns.iter().enumerate().filter(|_| kinds == "guns") {
                let state = WeaponState { equipped: def.defaults, ..default() };
                let r = oz_core::arsenal::resolve(def, &state, &content.attachments);
                eprintln!("GUN|{}|{}|{}|{}|{}|{}|{}|{:.2}|{}|{}|{}|{:.3}|{}|{:?}|{:?}|{}", def.name, def.class.name(), r.damage, def.pellets, def.interval, r.mag, def.reserve, r.reload, r.range, r.splash, def.weight, def.spread, r.recoil, def.action, def.mode, def.blurb);
                let root = commands.spawn(Transform::from_translation(spot(i))).id();
                art.spawn(&mut commands, root, &art.bake(&oz_core::arsenal::assemble(def, &def.defaults), &mut meshes));
            }
            commands.spawn((DirectionalLight { illuminance: 9000.0, ..default() }, Transform::default().looking_to(Vec3::new(-0.7, -0.75, 0.3), Vec3::Y)));
            *set = Some((handle.clone(), commands.spawn(booth_camera(handle)).id(), 0, 3.0));
        }
        let Some((image, cam, n, wait)) = set.as_mut() else { return };
        let shown = if kinds == "parts" { parts.get(*n / 2).map(|p| p.1.clone()) } else if kinds == "streaks" { streaks.get(*n / 2).cloned() } else { guns.get(*n / 2).map(|def| oz_core::arsenal::assemble(def, &def.defaults)) };
        let Some(shown) = shown else {
            if *wait < -3.0 {
                exit.write(AppExit::Success);
            }
            *wait -= time.delta_secs().min(0.1);
            return;
        };
        let (lo, hi) = shown.bounds().unwrap_or_default();
        let middle = spot(*n / 2) + (lo + hi) * 0.5;
        let back = if *n % 2 == 0 { Color::BLACK } else { Color::WHITE };
        // From its right, a little ahead of it and a little above.
        let mut from = Vec3::new(1.0, 0.17, -0.24).normalize() * ((hi.z - lo.z).max((hi.y - lo.y) * 1.7) * 1.12 + 0.12);
        if kinds == "parts" {
            from = Vec3::new(1.0, 0.34, -0.62).normalize() * ((hi - lo).length() * 1.6 + 0.02);
        }
        if kinds == "streaks" {
            let high = oz_sim::killstreak::STREAKS.get(*n / 2).is_some_and(|s| s.id == oz_sim::killstreak::reward::STEALTH);
            from = if high { Vec3::new(0.3, 0.8, -1.0) } else { Vec3::new(0.72, 0.36, -1.0) }.normalize() * ((hi - lo).length() * 1.75);
        }
        commands.entity(*cam).insert(Transform::from_translation(middle + from).looking_at(middle, Vec3::Y));
        commands.entity(*cam).entry::<Camera>().and_modify(move |mut c| c.clear_color = ClearColorConfig::Custom(back));
        let was = *wait;
        *wait -= time.delta_secs().min(0.1);
        if was > 0.0 && *wait <= 0.0 {
            commands.spawn(Screenshot::image(image.clone())).observe(save_ppm(format!("{dir}/g_{:02}.png", *n)));
        }
        if *wait < -0.15 {
            *n += 1;
            *wait = 0.3;
        }
        return;
    }
    let kinds: Vec<(Kind, u8, bool)> = kinds.split(',').filter_map(|n| Some((*all.iter().find(|k| n.starts_with(&format!("{k:?}")))?, u8::from(n.contains('1')), n.contains('!')))).collect();
    let spot = |i: usize| Vec3::new(i as f32 * 60.0, 800.0, 0.0);
    if set.is_none() {
        let handle = images.add(if poster { booth(2560, 1440) } else { booth(1280, 720) });
        for (i, (kind, team, burnt)) in kinds.iter().enumerate() {
            let e = commands.spawn(Transform::from_translation(spot(i))).id();
            crate::war::assemble(&mut commands, &art, &surfaces, &mut meshes, &mut bench, e, *kind, *team, *burnt);
            if poster {
                continue;
            }
            commands.spawn((Mesh3d(art.primitive(oz_core::model::Shape::Cube)), MeshMaterial3d(art.paint(oz_core::model::Paint::Concrete)), Transform::from_translation(spot(i) - Vec3::Y * 0.5).with_scale(Vec3::new(40.0, 1.0, 40.0))));
        }
        commands.spawn((DirectionalLight { illuminance: 9000.0, shadow_maps_enabled: true, ..default() }, bevy::light::CascadeShadowConfigBuilder { maximum_distance: 40.0, ..default() }.build(), Transform::default().looking_to(Vec3::new(-0.6, -0.8, 0.35), Vec3::Y)));
        let cam = commands.spawn(booth_camera(handle.clone())).id();
        *set = Some((handle, cam, 0, 3.0));
    }
    let Some((image, cam, n, wait)) = set.as_mut() else { return };
    let (which, view) = (*n / views.len(), views[*n % views.len()]);
    let Some((kind, ..)) = kinds.get(which) else {
        if *wait < -3.0 {
            exit.write(AppExit::Success);
        }
        *wait -= time.delta_secs().min(0.1);
        return;
    };
    let half = kind.spec().half;
    let middle = spot(which) + Vec3::Y * half.y * 1.1;
    let far = (half.x + half.z) * if kind.flies() { 4.3 } else { 3.1 } * view.2 + 1.2;
    let (yaw, lift) = (view.0.to_radians(), view.1.to_radians());
    commands.entity(*cam).insert(Transform::from_translation(middle + Vec3::new(yaw.sin() * lift.cos(), lift.sin(), -yaw.cos() * lift.cos()) * far).looking_at(middle, Vec3::Y));
    if poster {
        let back = if *n % 2 == 0 { Color::BLACK } else { Color::WHITE };
        commands.entity(*cam).entry::<Camera>().and_modify(move |mut c| c.clear_color = ClearColorConfig::Custom(back));
    }
    let was = *wait;
    *wait -= time.delta_secs().min(0.1);
    if was > 0.0 && *wait <= 0.0 {
        commands.spawn(Screenshot::image(image.clone())).observe(save_ppm(format!("{dir}/g_{:02}.png", *n)));
    }
    if *wait < -0.15 {
        *n += 1;
        *wait = 0.3;
    }
}

/// `OPNIX_STREAK=id,id`: calls each of these killstreaks in, 24 m ahead, six seconds apart.
fn streak_test(
    time: Res<Time>, state: Res<MatchState>, mut clock: Local<f32>, mut done: Local<usize>, mut orders: MessageWriter<oz_sim::state::CommandEvent>,
    mut me: Query<(&mut Player, &Transform, &PlayerInput), With<LocalPlayer>>,
) {
    let Ok((mut me, at, input)) = me.single_mut() else { return };
    if state.phase != Phase::Live {
        return;
    }
    *clock += time.delta_secs();
    me.protect = 9.0;
    let ids = std::env::var("OPNIX_STREAK").unwrap_or_default();
    let ids: Vec<u8> = ids.split(',').filter_map(|i| i.parse().ok()).collect();
    if *clock > 1.0 + *done as f32 * 6.0 && let Some(id) = ids.get(*done).copied() {
        *done += 1;
        me.rewards = [id, 0, 0];
        let spot = at.translation + Quat::from_rotation_y(input.yaw) * Vec3::NEG_Z * 24.0;
        let at = oz_sim::killstreak::uses_target_map(id).then_some(spot.xz());
        eprintln!("STREAKED {id}");
        orders.write(oz_sim::state::CommandEvent { player: me.id, command: oz_sim::state::PlayerCommand::TargetStreak { reward: id, at } });
    }
}

/// Every attachment as (its figures, what it adds to a gun that takes it).
fn portraits(content: &Content) -> Vec<(String, BlockModel)> {
    use oz_core::arsenal::{GunClass, assemble, slot};
    let mut out = Vec::new();
    for (s, variants) in content.attachments.iter().enumerate().take(slot::AMMO) {
        for (v, part) in variants.iter().enumerate().skip(1) {
            let liked = [GunClass::Rifle, GunClass::Shotgun, GunClass::Smg, GunClass::Sniper, GunClass::Pistol];
            let Some(gun) = liked.iter().find_map(|c| content.weapons.iter().find(|w| w.class == *c && w.frame.is_some() && (v == 0 || w.accepts(part.classes)))) else { continue };
            let with = |v: usize| {
                let mut fit = [0; oz_core::arsenal::SLOT_COUNT];
                fit[s] = v as u8;
                assemble(gun, &fit)
            };
            let (model, other) = (with(v), with(if s == slot::STOCK && v > 1 { 1 } else { 0 }));
            let mut own = BlockModel::new();
            own.parts = model.parts.iter().filter(|p| !other.parts.iter().any(|o| o.shape == p.shape && o.paint == p.paint && o.pos.distance(p.pos) < 1e-3 && o.size.distance(p.size) < 1e-3)).copied().collect();
            own.hulls = model.hulls.iter().filter(|h| !other.hulls.contains(h)).cloned().collect();
            if own.parts.is_empty() && own.hulls.is_empty() {
                own = model;
            }
            let m = &part.mods;
            let classes: Vec<&str> = [GunClass::Pistol, GunClass::Smg, GunClass::Rifle, GunClass::Shotgun, GunClass::Sniper, GunClass::Lmg, GunClass::Launcher].iter().filter(|c| content.weapons.iter().any(|w| w.class == **c && w.frame.is_some() && (v == 0 || w.accepts(part.classes)))).map(|c| c.name()).collect();
            out.push((format!("{s}|{v}|{}|{}|{}|{}|{:?}", part.name, part.blurb, part.cost, classes.join(","), m), own));
        }
    }
    out
}

/// See `OPNIX_EYE`.
fn free_eye(
    map: Res<Map>, time: Res<Time<Real>>, target: Res<crate::view::WorldTarget>, mut commands: Commands,
    mut cameras: Query<(&mut Transform, &Children), With<crate::view::WorldCamera>>,
    mut held: Query<&mut Visibility>, mut since: Local<f32>, mut kept: Local<usize>,
) {
    const EACH: f32 = 5.0;
    let spots = std::env::var("OPNIX_EYE").unwrap_or_default();
    let spots: Vec<Vec<f32>> = spots.split(',').map(|v| v.split(':').filter_map(|n| n.parse().ok()).collect()).filter(|v: &Vec<f32>| v.len() == 5).collect();
    let Ok((mut camera, children)) = cameras.single_mut() else { return };
    // (The first few seconds the map is still behind its loading screen.)
    let n = ((*since - 14.0).max(0.0) / EACH) as usize;
    let Some(v) = spots.get(n % spots.len().max(1)) else { return };
    *since += time.delta_secs().min(0.5);
    // (Never under the ground: a height of 0 is a person's.)
    let eye = map.height(v[0], v[2]).max(map.water) + 1.7;
    *camera = Transform::from_xyz(v[0], v[1].max(eye), v[2]).with_rotation(Quat::from_euler(EulerRot::YXZ, v[3].to_radians(), v[4].to_radians(), 0.0));
    for child in children.iter() {
        if let Ok(mut held) = held.get_mut(child) {
            *held = Visibility::Hidden;
        }
    }
    if *kept == n && *since > 14.0 + (n as f32 + 0.9) * EACH && n < spots.len() {
        *kept += 1;
        if let Ok(dir) = std::env::var("OPNIX_EYE_DIR") {
            commands.spawn(Screenshot::image(target.0.clone())).observe(save_ppm(format!("{dir}/eye{n}.ppm")));
        }
    }
}

/// See `OPNIX_CREW`.
fn crew_view(
    time: Res<Time>,
    riding: Res<crate::war::Riding>,
    bodies: Query<(&oz_sim::war::vehicle::VehicleBody, &Transform), Without<crate::view::WorldCamera>>,
    mut cameras: Query<&mut Transform, With<crate::view::WorldCamera>>,
    mut me: Query<&mut Visibility, With<LocalPlayer>>,
    jumper: Query<(&Transform, &crate::avatar::Rig), (With<LocalPlayer>, Without<crate::view::WorldCamera>)>,
    mut since: Local<f32>,
) {
    let seated = riding.seat.and_then(|(id, seat, ..)| bodies.iter().find(|(b, _)| b.id == id).map(|(b, t)| (b, t, seat)));
    // (Or beside you, under a parachute or getting out.)
    let hanging = jumper.single().ok().filter(|(_, rig)| rig.chute > 0.0 || rig.board.is_some() || rig.bail.0 < 1.5);
    let Some((yaw, to)) = seated.map(|(b, t, _)| (b.yaw, b.seat(t, riding.seat.map_or(0, |s| s.2)) + Vec3::Y * 0.9)).or(hanging.map(|(t, _)| (t.rotation.to_euler(EulerRot::YXZ).0, t.translation + Vec3::Y * 2.6))) else { return };
    let Ok(mut camera) = cameras.single_mut() else { return };
    let views = std::env::var("OPNIX_CREW").unwrap_or_default();
    let views: Vec<Vec<f32>> = views.split(',').map(|v| v.split(':').filter_map(|n| n.parse().ok()).collect()).filter(|v: &Vec<f32>| v.len() == 3).collect();
    let Some(v) = views.get((*since / 4.0) as usize % views.len().max(1)) else { return };
    *since += time.delta_secs().min(0.3);
    let (round, lift) = (v[0].to_radians(), v[1].to_radians());
    let off = Quat::from_rotation_y(yaw) * Vec3::new(round.sin() * lift.cos(), lift.sin(), -round.cos() * lift.cos()) * v[2];
    *camera = Transform::from_translation(to + off).looking_at(to, Vec3::Y);
    for mut shown in &mut me {
        *shown = Visibility::Inherited;
    }
}

/// One way into one vehicle: the seat, which side it is got into from, where the camera is (degrees
/// round from its nose, degrees up, metres off), what it looks at (from the vehicle) and the seat
/// they move over to, if that is what is filmed.
type Scene = (oz_sim::war::vehicle::Kind, usize, Vec3, [f32; 3], Vec3, Option<usize>);

fn scene_name((kind, seat, .., to): &Scene) -> String {
    to.map_or(format!("{kind:?}{seat}"), |to| format!("{kind:?}{seat}-{to}"))
}

fn scenes() -> Vec<Scene> {
    use oz_sim::war::vehicle::Kind::*;
    let v = Vec3::new;
    let ways = vec![
        (Jeep, 0, v(-3.4, 0.0, 0.5), [-58.0, 14.0, 5.6], v(-0.7, 0.9, 0.2)),
        (Jeep, 1, v(-3.2, 0.0, -0.8), [-122.0, 14.0, 6.0], v(-0.7, 1.1, 1.0)),
        (Jeep, 2, v(3.4, 0.0, 0.5), [58.0, 14.0, 5.6], v(0.7, 0.9, 0.2)),
        (Tank, 0, v(-4.2, 0.0, 1.0), [-62.0, 16.0, 8.4], v(-1.0, 1.6, 0.2)),
        (Tank, 1, v(4.2, 0.0, 1.0), [118.0, 20.0, 8.4], v(1.0, 1.7, 0.4)),
        (Carrier, 0, v(-4.0, 0.0, 0.2), [-56.0, 16.0, 7.6], v(-0.8, 1.4, -0.8)),
        (Carrier, 1, v(-3.8, 0.0, -1.6), [-112.0, 20.0, 8.0], v(-0.8, 1.7, 0.4)),
        (Carrier, 2, v(-1.2, 0.0, 6.8), [-146.0, 14.0, 6.6], v(-0.4, 1.0, 4.0)),
        (Scout, 0, v(-3.4, 0.0, 0.2), [-56.0, 10.0, 5.6], v(-0.7, 1.1, -0.5)),
        (Scout, 2, v(-3.2, 0.0, -1.2), [-118.0, 12.0, 5.4], v(-0.9, 1.0, 0.2)),
        (Gunship, 0, v(-3.6, 0.0, 0.6), [-60.0, 14.0, 6.8], v(-0.5, 1.5, -0.4)),
        (Gunship, 1, v(-3.6, 0.0, -0.8), [-48.0, 14.0, 6.4], v(-0.5, 1.2, -1.5)),
        (Transport, 0, v(-4.2, 0.0, -1.6), [-52.0, 12.0, 6.8], v(-1.0, 1.4, -2.2)),
        (Transport, 1, v(-4.0, 0.0, -2.6), [-100.0, 12.0, 6.8], v(-1.0, 1.4, -0.5)),
        (Transport, 3, v(-4.0, 0.0, -1.6), [-112.0, 12.0, 6.4], v(-1.1, 1.2, 0.4)),
        (Jet, 0, v(-3.6, 0.0, -1.8), [-52.0, 14.0, 6.6], v(-0.5, 1.2, -2.4)),
    ];
    let other = |(kind, _, from, [round, lift, far], look): (_, usize, Vec3, [f32; 3], Vec3), seat: usize| (kind, seat, from * v(-1.0, 1.0, 1.0), [-round, lift, far], look * v(-1.0, 1.0, 1.0));
    let find = |kind, seat| *ways.iter().find(|w| w.0 == kind && w.1 == seat).expect("a way in");
    let mut all = ways.clone();
    // The seats on the other side, and further along.
    let back = |w: (_, usize, Vec3, [f32; 3], Vec3), seat: usize| (w.0, seat, w.2, w.3, w.4);
    all.extend([other(find(Carrier, 2), 3), back(find(Carrier, 2), 4), other(find(Carrier, 2), 5), other(find(Scout, 0), 1), other(find(Scout, 2), 3)]);
    all.extend([other(find(Transport, 1), 2), other(find(Transport, 3), 4), back(find(Transport, 3), 5), other(find(Transport, 3), 6), other(find(Transport, 0), 7)]);
    let mut all: Vec<Scene> = all.into_iter().map(|(kind, seat, from, view, look)| (kind, seat, from, view, look, None)).collect();
    let over = |kind, a: usize, b: usize, view: [f32; 3], look: Vec3| (kind, a, Vec3::ZERO, view, look, Some(b));
    all.extend([
        over(Jeep, 0, 1, [-62.0, 22.0, 5.2], v(-0.1, 1.2, 0.6)),
        over(Jeep, 0, 2, [-28.0, 24.0, 4.8], v(0.0, 1.0, 0.0)),
        over(Jeep, 2, 1, [62.0, 22.0, 5.2], v(0.1, 1.2, 0.6)),
        over(Tank, 0, 1, [-70.0, 28.0, 6.6], v(0.0, 2.5, 0.5)),
        over(Carrier, 0, 1, [-72.0, 26.0, 6.4], v(-0.3, 2.3, -0.3)),
        over(Scout, 0, 1, [-28.0, 12.0, 4.8], v(0.0, 1.2, -0.7)),
        over(Scout, 0, 2, [-80.0, 12.0, 4.8], v(-0.7, 1.0, -0.2)),
        over(Scout, 2, 3, [-50.0, 14.0, 5.4], v(-0.3, 1.1, -0.3)),
        over(Gunship, 0, 1, [-72.0, 7.0, 5.8], v(-0.3, 1.7, -0.8)),
        over(Transport, 0, 1, [-104.0, 12.0, 5.2], v(-0.4, 1.5, -1.4)),
        over(Transport, 1, 2, [-100.0, 12.0, 5.2], v(0.0, 1.4, -0.8)),
        over(Transport, 3, 4, [-100.0, 12.0, 5.2], v(0.0, 1.4, -0.1)),
    ]);
    let only = std::env::var("OPNIX_FILM_ONLY").unwrap_or_default();
    all.into_iter().filter(|scene| only.is_empty() || only.split(',').any(|o| o == scene_name(scene))).collect()
}

/// See `OPNIX_FILM`.
#[derive(Resource, Default)]
struct Film {
    scenes: Vec<Scene>,
    now: usize,
    /// 0 setting up, 1 about to get in, 2 getting in and sitting, 3 getting out and standing.
    act: u8,
    /// Seconds in this act, and since anything last moved in it.
    clock: f32,
    still: f32,
    frame: usize,
    stage: Option<(Vec3, u16)>,
}

/// Which way a vehicle faces to be filmed: so that the camera, wherever it is round it, has the sun
/// at its back.
fn posed(round: f32) -> f32 {
    (round + 108.0).to_radians()
}

/// The flattest open ground near here.
fn open_ground(map: &Map, statics: &Statics, near: Vec3) -> Vec3 {
    let mut best = (f32::MAX, near);
    for i in 0..60 * 60 {
        let p = near + Vec3::new((i % 60) as f32 - 30.0, 0.0, (i / 60) as f32 - 30.0) * 5.0;
        let (mut lo, mut hi, mut clear) = (f32::MAX, f32::MIN, map.in_bounds(p.x, p.z));
        for k in 0..60 {
            let q = p + Quat::from_rotation_y(k as f32 * 2.4) * Vec3::Z * (k as f32 * 0.17);
            let y = map.height(q.x, q.z);
            (lo, hi) = (lo.min(y), hi.max(y));
            clear &= y > map.water + 0.5 && !statics.blocked(q.x, q.z, y + 0.1, 5.0, 0.6);
        }
        let score = hi - lo + p.distance(near) * 0.002;
        if clear && score < best.0 {
            best = (score, p.with_y(map.height(p.x, p.z)));
        }
    }
    best.1
}

fn film_act(
    time: Res<Time>, map: Res<Map>, statics: Res<Statics>, mut film: ResMut<Film>, mut state: ResMut<MatchState>,
    mut me: Query<(&mut Player, &mut Transform, &mut PlayerInput, &crate::avatar::Rig), With<LocalPlayer>>,
    mut commands: Commands, mut exit: MessageWriter<AppExit>,
) {
    use oz_sim::war::vehicle::EMPTY;
    let Ok((mut me, mut at, mut input, rig)) = me.single_mut() else { return };
    if state.phase != Phase::Live {
        return;
    }
    if film.scenes.is_empty() {
        film.scenes = scenes();
        commands.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(1.0 / 30.0)));
        let spot = open_ground(&map, &statics, at.translation);
        info!("filming at {spot}");
        film.stage = Some((spot, 0));
    }
    me.protect = 9.0;
    let (Some((spot, _)), Some((kind, seat, from, [round, ..], _, over))) = (film.stage, film.scenes.get(film.now).copied()) else {
        exit.write(AppExit::Success);
        return;
    };
    film.clock += time.delta_secs();
    let my = me.id;
    let Some(i) = state.war.vehicles.iter().position(|v| v.kind == kind && v.team == me.team && v.hp > 0.0) else {
        warn!("no {kind:?} to film");
        film.now += 1;
        return;
    };
    let yaw = posed(round);
    let turn = Quat::from_rotation_y(yaw);
    *input = PlayerInput { yaw: yaw + if from.z > 5.0 { 0.0 } else { from.x.signum() * std::f32::consts::FRAC_PI_2 }, weapon: input.weapon, ..default() };
    if film.act >= 2 || over.is_some() {
        input.yaw = yaw;
    }
    let next = |film: &mut Film| (film.act, film.clock, film.still) = (film.act + 1, 0.0, 0.0);
    film.still = if rig.board.is_some() { 0.0 } else { film.still + time.delta_secs() };
    match film.act {
        0 => {
            // Everything else out of the way, this one on its mark.
            let behind = turn * Quat::from_rotation_y(-round.to_radians()) * Vec3::NEG_Z;
            for (n, v) in state.war.vehicles.iter_mut().enumerate() {
                v.seats = [EMPTY; oz_sim::war::vehicle::SEATS];
                if v.kind.mobile() && v.pos.distance(spot) < 60.0 {
                    let p = spot + behind * (30.0 + n as f32 * 9.0);
                    v.pos = map.ground(p.x, p.z);
                }
            }
            let v = &mut state.war.vehicles[i];
            (v.pos, v.yaw, v.turret, v.pitch) = (spot, yaw, yaw, 0.0);
            at.translation = map.ground((spot + turn * from).x, (spot + turn * from).z);
            film.frame = 0;
            if over.is_some() {
                v.seats[seat] = my;
            }
            if film.clock > 1.4 && film.still > 0.3 {
                next(&mut film);
            }
        }
        1 if film.clock > 0.4 => {
            let v = &mut state.war.vehicles[i];
            v.seats[seat] = EMPTY;
            v.seats[over.unwrap_or(seat)] = my;
            next(&mut film);
        }
        2 if film.clock > 0.5 && film.still > 0.8 => {
            let v = &mut state.war.vehicles[i];
            if let Some(to) = over {
                // And back.
                (v.seats[to], v.seats[seat]) = (EMPTY, my);
                next(&mut film);
                return;
            }
            v.seats[seat] = EMPTY;
            let half = v.spec().half;
            let out = if from.z > 5.0 { Vec3::new(-0.5, 0.0, half.z + 1.2) } else { Vec3::new(from.x.signum() * (half.x + 0.7), 0.0, v.spec().seats[seat].at.z.clamp(-half.z, half.z)) };
            let out = spot + turn * out;
            at.translation = map.ground(out.x, out.z);
            next(&mut film);
        }
        3 if film.clock > 0.5 && film.still > 0.7 => {
            info!("filmed {}: {} frames", scene_name(&film.scenes[film.now]), film.frame);
            (film.now, film.act, film.clock) = (film.now + 1, 0, 0.0);
        }
        _ => {}
    }
}

fn film_shoot(
    mut film: ResMut<Film>, target: Res<crate::view::WorldTarget>, mut commands: Commands,
    mut cameras: Query<(&mut Transform, &mut Projection, &Children), With<crate::view::WorldCamera>>,
    mut me: Query<(&mut Visibility, &crate::avatar::Rig), With<LocalPlayer>>,
    mut held: Query<&mut Visibility, Without<LocalPlayer>>,
) {
    let (Some((spot, _)), Some(scene @ (kind, _, _, [round, lift, far], look, _))) = (film.stage, film.scenes.get(film.now).copied()) else { return };
    let (Ok((mut camera, mut lens, children)), Ok((mut shown, rig))) = (cameras.single_mut(), me.single_mut()) else { return };
    let turn = Quat::from_rotation_y(posed(round));
    let (round, lift) = (round.to_radians(), lift.to_radians());
    let to = spot + turn * look;
    *camera = Transform::from_translation(to + turn * Vec3::new(round.sin() * lift.cos(), lift.sin(), -round.cos() * lift.cos()) * far).looking_at(to, Vec3::Y);
    if let Projection::Perspective(lens) = &mut *lens {
        lens.fov = 50f32.to_radians();
    }
    // No hands or gun of the one who is filming.
    for child in children.iter() {
        if let Ok(mut held) = held.get_mut(child) {
            *held = Visibility::Hidden;
        }
    }
    let away = rig.board.is_none() && rig.ride.is_some_and(|(_, seat)| kind.spec().seats[seat].shut);
    *shown = if away { Visibility::Hidden } else { Visibility::Inherited };
    if film.act > 0 {
        if let Ok(dir) = std::env::var("OPNIX_FILM") {
            let dir = format!("{dir}/{}", scene_name(&scene));
            let _ = std::fs::create_dir_all(&dir);
            commands.spawn(Screenshot::image(target.0.clone())).observe(save_ppm(format!("{dir}/{:04}.ppm", film.frame)));
        }
        film.frame += 1;
    }
}
