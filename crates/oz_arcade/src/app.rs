//! Puts a game together and runs it.

use crate::{
    controls, easel, face,
    game::{Game, game, install},
    hud::{At, Hud, HudPlugin},
    room::{self, Room},
    save::{Profile, Settings},
    script,
    shell::{self, Shell},
    sparks::SparksPlugin,
    speaker::{Speaker, SpeakerPlugin},
    ui,
};
use bevy::{
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PresentMode, PrimaryWindow, WindowMode, WindowResolution},
};

/// A game's own systems for a frame, after hands, room and menus. They run in menus too:
/// add `.run_if(playing)` to those of a round.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct GameSet;

/// A round is on, and not standing still.
pub fn playing(room: Res<Room>) -> bool {
    room.playing() && (room.online() || !room.paused)
}

/// Everything but a window, for tests of a whole game; and with one, for [`run`].
pub fn furnish(app: &mut App) {
    let settings = Settings::load();
    let mut room = Room::default();
    room.leave();
    app.insert_resource(settings)
        .insert_resource(Profile::load())
        .insert_resource(room)
        .insert_resource(ClearColor(Color::BLACK))
        .init_resource::<Shell>()
        .init_resource::<shell::Heard>()
        .init_resource::<controls::Menu>()
        .init_resource::<controls::Play>()
        .init_resource::<controls::Beside>()
        .init_resource::<controls::Shakes>();
}

pub fn run(game: &'static Game, plugin: impl FnOnce(&mut App)) {
    install(game);
    crate::save::KEEPING.store(true, std::sync::atomic::Ordering::Relaxed);
    let settings = Settings::load();
    let size = std::env::var("OZ_SIZE").ok().and_then(|s| {
        let (w, h) = s.split_once('x')?;
        Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?))
    });
    let mut pane = oz_shell::window(game.title);
    if let Some((w, h)) = size {
        pane.resolution = WindowResolution::new(w as u32, h as u32).with_scale_factor_override(std::env::var("OZ_SCALE").ok().and_then(|s| s.parse().ok()).unwrap_or(1.0));
    }
    (pane.mode, pane.present_mode) = (mode(&settings), present(&settings));
    let mut app = App::new();
    app.add_plugins(oz_shell::frame::plugins(pane, default())).add_plugins(oz_shell::ShellPlugin);
    face::install(&mut app);
    furnish(&mut app);
    app.add_plugins((easel::EaselPlugin, SparksPlugin, HudPlugin, SpeakerPlugin))
        .configure_sets(Update, GameSet.after(shell::run))
        .add_systems(Startup, ui::overlay)
        .add_systems(PreUpdate, (room::poll, controls::read).chain().after(oz_shell::Deaf))
        .add_systems(Update, (shell::away.before(shell::run), shell::run, around.after(GameSet), window, ui::scale, ui::slide))
        .add_systems(PostUpdate, controls::shake)
        .add_systems(Last, keep.run_if(on_message::<AppExit>.or_else(on_message::<oz_shell::Leave>)));
    plugin(&mut app);
    script::install(&mut app);
    app.run();
}

fn keep(settings: Res<Settings>, profile: Res<Profile>) {
    settings.save();
    profile.save();
}

fn mode(settings: &Settings) -> WindowMode {
    oz_shell::frame::mode(settings.on("fullscreen"))
}
fn present(settings: &Settings) -> PresentMode {
    if settings.on("vsync") { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync }
}

/// The window's settings as they change, and the pointer held while playing.
fn window(settings: Res<Settings>, shell: Res<Shell>, menu: Res<controls::Menu>, mut windows: Query<(&mut Window, &mut CursorOptions), With<PrimaryWindow>>) {
    let Ok((mut w, mut pointer)) = windows.single_mut() else { return };
    if settings.is_changed() && !settings.is_added() {
        let (m, p) = (mode(&settings), present(&settings));
        if w.mode != m {
            w.mode = m;
        }
        if w.present_mode != p {
            w.present_mode = p;
        }
    }
    let play = !shell.busy() && !shell.desk && !shell.free && w.focused;
    let hold = play && !game().pointer;
    // (A pointer that is played with stays inside, so that the edges can be pushed against.)
    let grab = if hold { CursorGrabMode::Locked } else if play { CursorGrabMode::Confined } else { CursorGrabMode::None };
    let seen = !hold && !menu.device.is_pad();
    if pointer.grab_mode != grab {
        pointer.grab_mode = grab;
    }
    if pointer.visible != seen {
        pointer.visible = seen;
    }
}

/// What every game shows while playing: talk, who is here, a broken line, the song.
fn around(mut hud: ResMut<Hud>, room: Res<Room>, settings: Res<Settings>, play: Res<controls::Play>, mut speaker: ResMut<Speaker>, shell: Res<Shell>, time: Res<Time<Real>>, mut song: Local<(usize, f32)>, mut rate: Local<f32>) {
    speaker.hush = shell.busy();
    let dt = time.delta_secs();
    *rate += (dt - *rate) * 0.05;
    if song.0 != speaker.song {
        *song = (speaker.song, 5.0);
    }
    song.1 -= dt;
    if !room.playing() {
        return;
    }
    if settings.on("show_talk") {
        for (i, (who, what, _)) in room.talk.iter().filter(|t| t.2 < 9.0).rev().take(4).enumerate() {
            hud.word(At::BottomLeft, Vec2::new(24.0, -190.0 - i as f32 * 24.0), 17.0, Vec3::ONE, format!("{who}: {what}"));
        }
    }
    if settings.on("show_song") && song.1 > 0.0 && let Some(s) = game().songs.get(song.0) {
        // (Games with a pointer keep what is pressed down there.)
        let (at, by) = if game().pointer { (At::TopRight, Vec2::new(-14.0, 44.0)) } else { (At::BottomRight, Vec2::splat(-24.0)) };
        hud.write(at, by, 15.0, Vec3::splat(0.8), song.1.min(1.0), s.name, false);
    }
    if settings.on("show_fps") {
        let ping = room.seat(room.me).map_or(0, |s| s.ping);
        hud.word(At::TopRight, Vec2::new(-12.0, 12.0), 13.0, Vec3::splat(0.7), format!("{:.0} FPS  {ping} MS", 1.0 / rate.max(1e-4)));
    }
    if room.mending() {
        hud.loud(At::Middle, Vec2::new(0.0, -60.0), 30.0, Vec3::new(1.0, 0.6, 0.2), "THE LINE BROKE. MENDING IT...");
    }
    if play.held(controls::Do::BOARD) {
        let n = room.seats().len() as f32;
        hud.plate(At::Middle, Vec2::new(-220.0, -30.0 - n * 16.0), Vec2::new(440.0, 40.0 + n * 32.0), Vec3::ZERO, 0.7, 10.0);
        for (i, s) in room.seats().iter().enumerate() {
            let y = i as f32 * 32.0 - n * 16.0 + 6.0;
            hud.word(At::Middle, Vec2::new(-90.0, y), 20.0, room.color(s.id), s.name.clone());
            hud.word(At::Middle, Vec2::new(150.0, y), 16.0, Vec3::splat(0.8), if s.here { format!("{} MS", s.ping) } else { "LINE BROKEN".into() });
        }
    }
}
