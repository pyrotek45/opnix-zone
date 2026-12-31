//! Puts the program together: one window, drawn anew only when something changes.

use crate::{
    act,
    cli::{self, Order},
    clip,
    desk::Desk,
    draw::{self, Areas, Calm, Moving, Root, el, fit, hue},
    drive::{self, Reach},
    engine::{Engine, room::{Cmd, Phase, Target}},
    face::{self, Faces},
    home,
    options::Options,
    overs, room, shots, sound,
    water::{self, Flow},
};
use bevy::{
    ecs::system::NonSendMarker,
    input::gamepad::GamepadRumbleRequest,
    prelude::*,
    window::{PresentMode, PrimaryWindow, WindowCloseRequested},
    winit::{UpdateMode, WINIT_WINDOWS, WinitSettings},
};
use oz_input::{device::Device, rumble};
use oz_shell::Leave;
use std::{path::PathBuf, time::Duration};

/// What to do right after the start.
#[derive(Resource, Default)]
struct First {
    files: Vec<PathBuf>,
    join: Option<Target>,
}

/// Runs until it is left. The words on the command line are read here, so `sluice film.mkv`
/// opens a room with the film in it.
pub fn run() {
    let first = match cli::read(std::env::args().skip(1)) {
        Order::Window { files, join } => First { files, join },
        order @ (Order::Send(_) | Order::Get(..) | Order::Help) if std::env::args().nth(1).is_some_and(|a| a.eq_ignore_ascii_case("sluice")) => {
            // `opnix_zone sluice send ...`
            cli::run(order, Options::load().setup());
            return;
        }
        _ => First::default(),
    };
    window(first);
}

fn window(first: First) {
    let options = Options::load();
    let mut app = App::new();
    let mut window = oz_shell::window("Sluice");
    window.resize_constraints = WindowResizeConstraints { min_width: 480.0, min_height: 420.0, ..default() };
    if let Some((w, h)) = shots::size() {
        window.resolution = bevy::window::WindowResolution::new(w, h).with_scale_factor_override(1.0);
    }
    app.add_plugins(oz_shell::frame::plugins(window, default())).add_plugins(oz_shell::ShellPlugin);
    face::install(&mut app);
    water::install(&mut app);
    draw::install(&mut app);
    sound::install(&mut app);
    app.insert_resource(ClearColor(hue::NIGHT))
        .insert_resource(options)
        .insert_resource(first)
        .init_resource::<Desk>()
        .init_resource::<Reach>()
        .add_systems(Startup, begin)
        .add_systems(Update, (keep_up, drive::drive, drive::pointer, describe, apply).chain())
        .add_systems(PostUpdate, (leave, report))
        .add_systems(Last, pace);
    #[cfg(target_os = "linux")]
    crate::landing::install(&mut app);
    shots::install(&mut app);
    app.run();
    clip::forget();
}

fn begin(mut commands: Commands, mut desk: ResMut<Desk>, options: Res<Options>, first: Res<First>) {
    commands.spawn((Camera2d, Msaa::Off));
    commands.spawn((Root, Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }));
    match Engine::start(options.setup()) {
        Ok(engine) => {
            if let Some(target) = &first.join {
                engine.tell(Cmd::Join(target.clone()));
            }
            desk.engine = Some(engine);
            if !first.files.is_empty() {
                act::share(&mut desk, first.files.clone());
            }
        }
        Err(e) => desk.toast(sound::Fx::Trouble, format!("Could not start: {e}")),
    }
    desk.look_at_clipboard();
}

fn keep_up(time: Res<Time<Real>>, mut desk: ResMut<Desk>, mut options: ResMut<Options>, windows: Query<&Window, With<PrimaryWindow>>, mut slow: Local<(f32, f32, bool)>) {
    let dt = time.delta_secs();
    let mut own = options.clone();
    desk.catch_up(&mut own, dt);
    if own != *options {
        *options = own;
    }
    slow.0 += dt;
    if slow.0 >= 1.0 {
        slow.0 = 0.0;
        desk.plot();
    }
    // A code someone copied is offered as soon as they come back to the window.
    let focused = windows.single().is_ok_and(|w| w.focused);
    slow.1 += dt;
    if desk.view.phase == Phase::Out && focused && (!slow.2 || slow.1 > 2.0) {
        slow.1 = 0.0;
        desk.look_at_clipboard();
    }
    slow.2 = focused;
}

/// Says what the window looks like now, and puts it there.
fn describe(world: &mut World) {
    let Ok(root) = world.query_filtered::<Entity, With<Root>>().single(world) else { return };
    let faces = world.resource::<Faces>().clone();
    let scale = world.resource::<UiScale>().0;
    let size = world.query_filtered::<&Window, With<PrimaryWindow>>().single(world).map(|w| w.size() / scale).unwrap_or(Vec2::new(1280.0, 720.0));
    let mut reach = Vec::new();
    let page = world.resource_scope(|world, mut desk: Mut<Desk>| {
        world.resource_scope(|world, mut images: Mut<Assets<Image>>| {
            let (options, areas) = (world.resource::<Options>(), world.resource::<Areas>());
            desk.size = size;
            let main = if desk.is_in() { room::screen(&mut desk, options, areas, &mut images) } else { home::screen(&desk, options) };
            let desk = &*desk;
            let mut water = el().full().tall().at(Val::ZERO, Val::ZERO);
            water.water = true;
            let overs: Vec<_> = desk.overs.iter().map(|o| overs::over(desk, o, options, areas)).collect();
            let door = overs::door(desk);
            let toasts = overs::toasts(desk);
            // Only the topmost window can be used, and what stands over all of them.
            gather(overs.last().unwrap_or(&main), &mut reach);
            for more in door.iter().chain([&toasts]) {
                gather(more, &mut reach);
            }
            vec![water, el().full().tall().at(Val::ZERO, Val::ZERO).kid(main), el().full().tall().at(Val::ZERO, Val::ZERO).kids(overs), el().full().at(Val::ZERO, Val::ZERO).maybe(door), toasts, el().full().tall().at(Val::ZERO, Val::ZERO).above(50).maybe(overs::drop(desk))]
        })
    });
    // (An empty sheet over everything would be in the way of nothing: only what is pressed blocks.)
    world.resource_mut::<Reach>().0 = reach;
    fit(world, root, &page, &faces);
}

fn gather(from: &draw::El, to: &mut Vec<act::Act>) {
    to.extend(from.act.clone());
    from.kids.iter().for_each(|k| gather(k, to));
}

/// What was set takes effect at once, and is kept.
#[allow(clippy::too_many_arguments)]
fn apply(
    options: Res<Options>,
    desk: Res<Desk>,
    time: Res<Time<Real>>,
    mut calm: ResMut<Calm>,
    mut scale: ResMut<UiScale>,
    mut flow: ResMut<Flow>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut told: Local<Option<Options>>,
    mut unsaved: Local<Option<f32>>,
) {
    let Ok(mut window) = windows.single_mut() else { return };
    // Everything is laid out for 1280 by 720 and grows with large windows; small ones show less.
    let fits = (window.width() / 1280.0).min(window.height() / 720.0).clamp(1.0, 3.0);
    let s = (fits * options.zoom as f32 / 100.0).min(window.width() / 470.0).min(window.height() / 400.0).max(0.5);
    if (scale.0 - s).abs() > 0.001 {
        scale.0 = s;
    }
    calm.0 = options.calm;
    let speed = desk.view.down + desk.view.up;
    flow.level = match desk.overall {
        _ if !desk.is_in() => 0.30,
        Some((done, _)) => 0.10 + 0.72 * done,
        None => 0.10,
    };
    // (Tenfold as fast looks one step livelier.)
    flow.rush = if speed > 5_000.0 { ((speed.log10() - 3.0) / 5.5).clamp(0.1, 1.0) } else { 0.0 };
    let title = if oz_shell::launched() { format!("{}  Opnix Zone", desk.title()) } else { desk.title() };
    if window.title != title {
        window.title = title;
    }
    if told.as_ref() != Some(&*options) {
        let first = told.is_none();
        if !first && let Some(engine) = &desk.engine {
            engine.tell(Cmd::Setup(options.setup()));
        }
        let mode = oz_shell::frame::mode(options.shared.fullscreen);
        if window.mode != mode && !first {
            window.mode = mode;
        }
        let present = if options.shared.vsync { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync };
        if window.present_mode != present {
            window.present_mode = present;
        }
        *told = Some(options.clone());
        if !first {
            *unsaved = Some(0.6);
        }
    }
    // A moment after the last change, not with every letter.
    if let Some(left) = &mut *unsaved {
        *left -= time.delta_secs();
        if *left <= 0.0 {
            options.save();
            *unsaved = None;
        }
    }
}

fn leave(mut desk: ResMut<Desk>, options: Res<Options>, mut leaves: MessageWriter<Leave>, mut closing: MessageReader<WindowCloseRequested>, mut exits: MessageReader<AppExit>) {
    if closing.read().next().is_some() || exits.read().next().is_some() {
        options.save();
        desk.engine = None;
    }
    if std::mem::take(&mut desk.exit) {
        options.save();
        // (Friends see at once that we left; the curtain hides the moment that takes.)
        desk.engine = None;
        leaves.write(Leave::Home);
    }
}

/// The controller shakes and the taskbar calls, when something happened.
fn report(mut desk: ResMut<Desk>, options: Res<Options>, mut requests: MessageWriter<GamepadRumbleRequest>, windows: Query<(Entity, &Window), With<PrimaryWindow>>, _main: NonSendMarker) {
    if let Some((strength, seconds)) = desk.rumble.take()
        && let Device::Pad(pad) = desk.device
    {
        rumble::pulse(&mut requests, pad, strength, options.rumble, seconds);
    }
    if std::mem::take(&mut desk.calls)
        && let Ok((entity, window)) = windows.single()
        && !window.focused
    {
        WINIT_WINDOWS.with_borrow(|all| {
            if let Some(window) = all.get_window(entity) {
                window.request_user_attention(Some(winit::window::UserAttentionType::Informational));
            }
        });
    }
}

/// Frames come as fast as something moves, and seldom when nothing does: an open room costs next
/// to nothing while one does something else.
fn pace(mut moving: ResMut<Moving>, desk: Res<Desk>, curtain: Option<Res<oz_shell::curtain::Curtain>>, mut settings: ResMut<WinitSettings>, mut still: Local<u32>, script: Option<Res<shots::Script>>) {
    let moves = std::mem::take(&mut moving.0) || curtain.is_some_and(|c| !c.open()) || !desk.heard.is_empty();
    *still = if moves { 0 } else { still.saturating_add(1) };
    let waits = matches!(desk.view.phase, Phase::Looking(_) | Phase::Connecting(_) | Phase::Knocking(_));
    let wait = if desk.typing.is_some() || waits || desk.overall.is_some() { 0.1 } else { 0.2 };
    let (focused, unfocused) = if script.is_some() {
        (UpdateMode::Continuous, UpdateMode::Continuous)
    } else if *still < 8 {
        // (Not without end where nobody waits for the screen.)
        (UpdateMode::reactive(Duration::from_millis(8)), UpdateMode::reactive_low_power(Duration::from_millis(33)))
    } else {
        (UpdateMode::reactive(Duration::from_secs_f32(wait)), UpdateMode::reactive_low_power(Duration::from_millis(250)))
    };
    if settings.focused_mode != focused || settings.unfocused_mode != unfocused {
        (settings.focused_mode, settings.unfocused_mode) = (focused, unfocused);
    }
}
