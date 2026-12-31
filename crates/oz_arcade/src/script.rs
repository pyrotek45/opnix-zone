//! Drives a game from a script, for pictures and for checking it without hands:
//! `OZ_SCRIPT="wait 1; key Enter; shot title" OZ_SHOTS=dir reflex`. One frame is a thirtieth of
//! a second here however long it takes to draw; with `OZ_REAL=1` the clock on the wall counts (for
//! playing over a real line, which does not hurry with us). A game adds words of its own with [`Words`].

use crate::{easel::Easel, film::Film, options, room::Room, save::Settings, shell::{Page, Shell}};
use bevy::{
    input::{
        InputSystems,
        gamepad::{GamepadConnection, GamepadConnectionEvent, RawGamepadAxisChangedEvent, RawGamepadButtonChangedEvent, RawGamepadEvent},
        keyboard::{Key, KeyboardInput},
        mouse::AccumulatedMouseMotion,
    },
    prelude::*,
    render::view::screenshot::{Screenshot, ScreenshotCaptured},
    time::TimeUpdateStrategy,
};
use oz_input::bind::KEYS;
use std::{collections::VecDeque, path::PathBuf, time::Duration};

/// A game's own words for scripts.
#[derive(Resource, Default)]
pub struct Words(pub Vec<(&'static str, fn(&mut World, &[f32]))>);

#[derive(Resource)]
struct Script {
    steps: VecDeque<Vec<String>>,
    wait: u32,
    /// With the clock on the wall: when to go on.
    until: Option<std::time::Instant>,
    real: bool,
    held: Vec<(KeyCode, u32)>,
    buttons: Vec<(MouseButton, u32)>,
    lift: Vec<(GamepadButton, u32)>,
    glide: (Vec2, u32),
    /// Where the mouse is on its way from and to, and how many of how many pictures are gone.
    hand: Option<(Vec2, Vec2, u32, u32)>,
    dir: PathBuf,
    monkey: (u32, u32),
    pad: Option<Entity>,
    bench: Option<(String, u32, std::time::Instant)>,
}

pub fn install(app: &mut App) {
    app.init_resource::<Words>();
    let Ok(script) = std::env::var("OZ_SCRIPT") else { return };
    let steps = script.split(';').map(|s| s.split_whitespace().map(String::from).collect::<Vec<_>>()).filter(|s| !s.is_empty()).collect();
    let dir = std::env::var_os("OZ_SHOTS").map_or_else(|| PathBuf::from("."), PathBuf::from);
    // (Nobody is looking at the window, but the frames still have to come.)
    app.insert_resource(bevy::winit::WinitSettings { focused_mode: bevy::winit::UpdateMode::Continuous, unfocused_mode: bevy::winit::UpdateMode::Continuous });
    let real = std::env::var_os("OZ_REAL").is_some();
    let step = if real { TimeUpdateStrategy::Automatic } else { TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 30.0)) };
    crate::film::install(app);
    app.insert_resource(Script { steps, wait: 5, until: None, real, held: Vec::new(), buttons: Vec::new(), lift: Vec::new(), glide: (Vec2::ZERO, 0), dir, monkey: (0, 1), pad: None, bench: None, hand: None })
        .insert_resource(step)
        .add_systems(PreUpdate, play.after(InputSystems).before(crate::controls::read).before(bevy::ui::UiSystems::Focus));
}

fn play(world: &mut World) {
    world.resource_scope(|world, mut script: Mut<Script>| step(world, &mut script));
}

fn step(world: &mut World, script: &mut Script) {
    // Drawing is most of the work, and long waits have nobody to look at them.
    let filming = world.resource::<Film>().rolling();
    let draw = script.wait < 8 && script.until.is_none() || script.bench.is_some() || filming;
    for mut camera in world.query::<&mut Camera>().iter_mut(world) {
        if camera.is_active != draw {
            camera.is_active = draw;
        }
    }
    if filming {
        world.resource_scope(|world, mut film: Mut<Film>| film.frame(&mut world.commands()));
        world.flush();
    }
    // What was pressed comes up again.
    for i in (0..script.held.len()).rev() {
        script.held[i].1 = script.held[i].1.saturating_sub(1);
        if script.held[i].1 == 0 {
            world.resource_mut::<ButtonInput<KeyCode>>().release(script.held.remove(i).0);
        }
    }
    for i in (0..script.buttons.len()).rev() {
        script.buttons[i].1 = script.buttons[i].1.saturating_sub(1);
        if script.buttons[i].1 == 0 {
            world.resource_mut::<ButtonInput<MouseButton>>().release(script.buttons.remove(i).0);
        }
    }
    if let Some(pad) = script.pad {
        for i in (0..script.lift.len()).rev() {
            script.lift[i].1 = script.lift[i].1.saturating_sub(1);
            if script.lift[i].1 == 0 {
                let b = script.lift.remove(i).0;
                world.write_message(RawGamepadEvent::Button(RawGamepadButtonChangedEvent::new(pad, b, 0.0)));
            }
        }
    }
    if let Some((from, to, gone, all)) = script.hand {
        let k = (gone + 1) as f32 / all as f32;
        for mut w in world.query::<&mut Window>().iter_mut(world) {
            w.set_cursor_position(Some(from.lerp(to, k * k * (3.0 - 2.0 * k))));
        }
        world.resource_mut::<AccumulatedMouseMotion>().delta = Vec2::ONE;
        script.hand = (gone + 1 < all).then_some((from, to, gone + 1, all));
    }
    if script.glide.1 > 0 {
        script.glide.1 -= 1;
        world.resource_mut::<AccumulatedMouseMotion>().delta += script.glide.0;
    }
    if script.monkey.0 > 0 {
        script.monkey.0 -= 1;
        mash(world, script);
    }
    if let Some(until) = script.until {
        if std::time::Instant::now() < until {
            // (No more often than a screen would ask.)
            std::thread::sleep(Duration::from_millis(12));
            return;
        }
        (script.until, script.wait) = (None, 8);
    }
    if script.wait > 0 {
        script.wait -= 1;
        return;
    }
    if let Some((name, frames, since)) = script.bench.take() {
        eprintln!("BENCH {name}: {:.1} ms a frame", since.elapsed().as_secs_f32() * 1000.0 / frames as f32);
    }
    let Some(step) = script.steps.pop_front() else {
        world.write_message(AppExit::Success);
        return;
    };
    let word = |i: usize| step.get(i).map_or("", String::as_str);
    let number = |i: usize| word(i).parse::<f32>().unwrap_or(0.0);
    match word(0) {
        "wait" if script.real => script.until = Some(std::time::Instant::now() + Duration::from_secs_f32(number(1))),
        "wait" => script.wait = (number(1) * 30.0) as u32,
        // The sky is made on another thread; pictures wait for it.
        "sky" => {
            if !world.resource::<Easel>().sky_ready() {
                std::thread::sleep(Duration::from_millis(30));
                script.steps.push_front(step);
            } else {
                script.wait = 7;
            }
        }
        // `key Enter`, or held: `key KeyW 2`. `hold` does not wait for it to come up.
        "key" | "hold" => match named(word(1)) {
            Some(key) => {
                world.resource_mut::<ButtonInput<KeyCode>>().press(key);
                let frames = (number(2) * 30.0) as u32 + 1;
                script.held.push((key, frames));
                script.wait = if word(0) == "hold" { 0 } else { frames + 1 };
            }
            None => error!("no key called {}", word(1)),
        },
        "click" => {
            let b = match word(1) { "right" => MouseButton::Right, "middle" => MouseButton::Middle, _ => MouseButton::Left };
            world.resource_mut::<ButtonInput<MouseButton>>().press(b);
            script.buttons.push((b, (number(2) * 30.0) as u32 + 1));
        }
        // `mouse 400 300`, there at once; `mouse 400 300 1.5`, on its way for so long.
        "mouse" => {
            let to = Vec2::new(number(1), number(2));
            let frames = (number(3) * 30.0) as u32;
            if frames > 1 {
                let from = world.query::<&Window>().iter(world).find_map(|w| w.cursor_position()).unwrap_or(to);
                script.hand = Some((from, to, 0, frames));
                script.wait = frames;
                return;
            }
            for mut w in world.query::<&mut Window>().iter_mut(world) {
                w.set_cursor_position(Some(to));
            }
            world.resource_mut::<AccumulatedMouseMotion>().delta = Vec2::ONE;
            script.wait = 2;
        }
        // `look 200 0 1`: so many pixels in so long.
        "look" => {
            let n = (number(3) * 30.0).max(1.0);
            script.glide = (Vec2::new(number(1), number(2)) / n, n as u32);
            script.wait = n as u32;
        }
        "type" => {
            let window = world.query_filtered::<Entity, With<Window>>().iter(world).next().unwrap_or(Entity::PLACEHOLDER);
            let mut send = |logical_key: Key| {
                world.write_message(KeyboardInput { key_code: KeyCode::F24, logical_key, state: bevy::input::ButtonState::Pressed, text: None, repeat: false, window });
            };
            for c in word(1).chars() {
                send(Key::Character(c.to_string().into()));
            }
            send(Key::Enter);
            script.wait = 2;
        }
        // `host`, and on the other machine `join 127.0.0.1:27671`; then `begin` on the first.
        "host" => world.resource_scope(|world, mut room: Mut<Room>| {
            room.open(&mut world.resource_mut::<Settings>(), true);
            eprintln!("HOSTING on {:?}", room.port());
        }),
        // As through the menu, for friends elsewhere; the code goes to the log for whoever joins.
        "open" => world.resource_scope(|world, mut room: Mut<Room>| {
            room.open(&mut world.resource_mut::<Settings>(), false);
            world.resource_mut::<Shell>().show(&[Page::Title, Page::Setup]);
            eprintln!("ROOM {}", room.code().unwrap_or("WITHOUT A CODE"));
        }),
        "join" => world.resource_scope(|world, mut room: Mut<Room>| room.join(word(1), &mut world.resource_mut::<Settings>())),
        "begin" => {
            let settings = world.resource::<Settings>().clone();
            let mut room = world.resource_mut::<Room>();
            if room.seats().is_empty() {
                room.alone(&settings);
            }
            room.start(2.5);
        }
        "pad" => {
            let gamepad = world.spawn(Name::new("Xbox pad")).id();
            world.write_message(GamepadConnectionEvent { gamepad, connection: GamepadConnection::Connected { name: "Xbox pad".into(), vendor_id: Some(0x045e), product_id: None } });
            script.pad = Some(gamepad);
            script.wait = 2;
        }
        // The pad's battery ran out; another window came to the front.
        "unplug" => {
            if let Some(gamepad) = script.pad.take() {
                world.write_message(GamepadConnectionEvent { gamepad, connection: GamepadConnection::Disconnected });
                script.wait = 2;
            }
        }
        "away" => {
            let window = world.query_filtered::<Entity, With<Window>>().iter(world).next().unwrap_or(Entity::PLACEHOLDER);
            world.write_message(bevy::window::WindowFocused { window, focused: false });
            script.wait = 2;
        }
        // (`press` goes on at once, so that something else can be pressed meanwhile.)
        "button" | "press" => {
            if let (Some(pad), Some(b)) = (script.pad, oz_input::pad::button_named(word(1))) {
                world.write_message(RawGamepadEvent::Button(RawGamepadButtonChangedEvent::new(pad, b, 1.0)));
                let frames = (number(2) * 30.0) as u32 + 1;
                script.lift.push((b, frames));
                script.wait = if word(0) == "press" { 2 } else { frames + 1 };
            } else {
                error!("no pad, or no button called {}", word(1));
            }
        }
        "stick" | "rstick" => {
            if let Some(pad) = script.pad {
                let axes = if word(0) == "stick" { [GamepadAxis::LeftStickX, GamepadAxis::LeftStickY] } else { [GamepadAxis::RightStickX, GamepadAxis::RightStickY] };
                for (axis, v) in axes.into_iter().zip([number(1), number(2)]) {
                    world.write_message(RawGamepadEvent::Axis(RawGamepadAxisChangedEvent::new(pad, axis, v)));
                }
                script.wait = (number(3) * 30.0) as u32;
            }
        }
        // `set shadows 0`: any setting, by its name in the file.
        "set" => match options::find(word(1)) {
            Some(o) => world.resource_mut::<Settings>().set(o.id, number(2)),
            None => error!("no setting called {}", word(1)),
        },
        "page" => eprintln!("PAGE {}: {}", word(1), world.resource::<Shell>().told()),
        // `monkey 60 7`: a minute of mashing everything, with dice of 7.
        "monkey" => {
            script.monkey = (number(1) as u32 * 30, number(2) as u32 + 1);
            script.wait = number(1) as u32 * 30 + 5;
        }
        // `bench name 60`: how long that many frames really take.
        "bench" => {
            script.bench = Some((word(1).to_string(), number(2).max(2.0) as u32, std::time::Instant::now()));
            script.wait = number(2).max(2.0) as u32;
            crate::easel::tally(world);
        }
        "shot" => {
            // (A plain bitmap: the game itself never needs a picture format.)
            let path = script.dir.join(format!("{}.ppm", word(1)));
            world.spawn(Screenshot::primary_window()).observe(move |shot: On<ScreenshotCaptured>| {
                let Ok(picture) = shot.image.clone().try_into_dynamic() else { return };
                let picture = picture.to_rgb8();
                let mut bytes = format!("P6 {} {} 255\n", picture.width(), picture.height()).into_bytes();
                bytes.extend(picture.as_raw());
                if let Err(e) = std::fs::write(&path, bytes) {
                    error!("{}: {e}", path.display());
                }
            });
            script.wait = 4;
        }
        "film" => world.resource_mut::<Film>().roll(&script.dir, word(1)),
        "cut" => {
            world.resource_mut::<Film>().cut();
            script.wait = 4;
        }
        // `caption 90 GET READY / NOW`: how large, and one or more lines of words.
        "caption" => world.resource_mut::<Film>().say(step.get(2..).unwrap_or_default().join(" "), number(1)),
        // `slow 0.3`: time in the game goes that much slower.
        "slow" => world.resource_mut::<Time<Virtual>>().set_relative_speed(number(1).clamp(0.02, 8.0)),
        other => match world.resource::<Words>().0.iter().find(|w| w.0 == other).map(|w| w.1) {
            Some(f) => {
                let numbers: Vec<f32> = (1..step.len()).map(number).collect();
                f(world, &numbers);
            }
            None => error!("the script has no {other:?}"),
        },
    }
}

fn named(name: &str) -> Option<KeyCode> {
    if name == "Escape" { Some(KeyCode::Escape) } else { KEYS.iter().find(|(k, _)| format!("{k:?}").eq_ignore_ascii_case(name)).map(|(k, _)| *k) }
}

fn mash(world: &mut World, script: &mut Script) {
    let mut roll = |most: usize| {
        script.monkey.1 = script.monkey.1.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (script.monkey.1 >> 16) as usize % most
    };
    if roll(3) == 0 {
        world.resource_mut::<AccumulatedMouseMotion>().delta += Vec2::new(roll(121) as f32 - 60.0, roll(61) as f32 - 30.0);
    }
    if roll(5) == 0 {
        let b = [MouseButton::Left, MouseButton::Left, MouseButton::Right, MouseButton::Middle][roll(4)];
        let long = roll(10) as u32 + 1;
        world.resource_mut::<ButtonInput<MouseButton>>().press(b);
        script.buttons.push((b, long));
    }
    if roll(3) == 0 {
        let (key, long) = (KEYS[roll(KEYS.len())].0, roll(25) as u32 + 1);
        world.resource_mut::<ButtonInput<KeyCode>>().press(key);
        script.held.push((key, long));
    }
}
