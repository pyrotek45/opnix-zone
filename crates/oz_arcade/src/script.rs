//! Drives a game from a script, for pictures and for checking it without hands:
//! `OZ_SCRIPT="wait 1; key Enter; shot title" OZ_SHOTS=dir reflex`. One frame is a thirtieth of
//! a second here however long it takes to draw; with `OZ_REAL=1` the clock on the wall counts (for
//! playing over a real line, which does not hurry with us). A game adds words of its own with [`Words`].
//!
//! `film name` keeps every picture from then on until `cut`, and what was heard ([`crate::film`]).

use crate::{easel::Easel, film::Film, options, room::Room, save::Settings, shell::{Page, Shell}};
use bevy::{
    input::{
        InputSystems,
        gamepad::{GamepadConnection, GamepadConnectionEvent, RawGamepadAxisChangedEvent, RawGamepadButtonChangedEvent, RawGamepadEvent},
        keyboard::{Key, KeyboardInput},
        ButtonState,
        mouse::{AccumulatedMouseMotion, MouseButtonInput},
    },
    prelude::*,
    render::view::screenshot::{Screenshot, ScreenshotCaptured},
    time::TimeUpdateStrategy,
    window::WindowEvent,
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
    dir: PathBuf,
    monkey: (u32, u32),
    pad: Option<Entity>,
    bench: Option<(String, u32, std::time::Instant)>,
    /// The pointer on its way: from, to, how many frames in all and how many are gone.
    hand: Option<(Vec2, Vec2, u32, u32)>,
    pointer: Vec2,
    typing: VecDeque<char>,
    /// The keys that are held for a letter, that letter, and in how many frames they come up again. They go down
    /// a frame before the letter and up a frame after: whoever listens asks once a frame.
    ctrl: Option<(Vec<Key>, Key, u32)>,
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
    app.insert_resource(Script { steps, wait: 5, until: None, real, held: Vec::new(), buttons: Vec::new(), lift: Vec::new(), glide: (Vec2::ZERO, 0), dir, monkey: (0, 1), pad: None, bench: None, hand: None, pointer: Vec2::ZERO, typing: VecDeque::new(), ctrl: None })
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
    if let Some((from, to, many, gone)) = script.hand {
        let gone = gone + 1;
        let k = gone as f32 / many as f32;
        script.pointer = from.lerp(to, k * k * (3.0 - 2.0 * k));
        point(world, script.pointer);
        script.hand = (gone < many).then_some((from, to, many, gone));
    }
    if let Some((held, letter, left)) = script.ctrl.take() {
        match left {
            0 => held.iter().for_each(|k| send(world, k.clone(), ButtonState::Released)),
            _ => strike(world, letter.clone()),
        }
        script.ctrl = left.checked_sub(1).map(|left| (held, letter, left));
    }
    // (A letter every other frame, as quick as a quick typist.)
    if script.wait.is_multiple_of(2) && let Some(c) = script.typing.pop_front() {
        strike(world, if c == '|' { Key::Enter } else { Key::Character(c.to_string().into()) });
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
            let button = script.buttons.remove(i).0;
            world.resource_mut::<ButtonInput<MouseButton>>().release(button);
            clicked(world, button, ButtonState::Released);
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
            clicked(world, b, ButtonState::Pressed);
            script.buttons.push((b, (number(2) * 30.0) as u32 + 2));
        }
        // `mouse 400 300`, there at once; `mouse 400 300 1.5`, on its way for so long.
        "mouse" => {
            let to = Vec2::new(number(1), number(2));
            let n = (number(3) * 30.0) as u32;
            if n > 1 {
                script.hand = Some((script.pointer, to, n, 0));
                script.wait = n + 1;
                return;
            }
            point(world, to);
            script.pointer = to;
            script.wait = 2;
        }
        // `glide 200 300 0.5`: the pointer goes there as a hand would, in so long.
        "glide" => {
            let n = (number(3) * 30.0).max(1.0) as u32;
            script.hand = Some((script.pointer, Vec2::new(number(1), number(2)), n, 0));
            script.wait = n + 1;
        }
        // `write print("HI")|`: letter by letter; `|` is a new line.
        "write" => {
            script.typing = step[1..].join(" ").chars().collect();
            script.wait = script.typing.len() as u32 * 2 + 2;
        }
        // `with a`: a letter with Ctrl held.
        "with" => {
            send(world, Key::Control, ButtonState::Pressed);
            script.ctrl = Some((vec![Key::Control], Key::Character(word(1).into()), 1));
            script.wait = 5;
        }
        // `press Home`, `press p`: a key for those who read messages, down and up.
        "press" => {
            let keys = [("End", Key::End), ("Home", Key::Home), ("Down", Key::ArrowDown), ("Up", Key::ArrowUp), ("Left", Key::ArrowLeft), ("Right", Key::ArrowRight), ("Esc", Key::Escape), ("Escape", Key::Escape), ("Tab", Key::Tab), ("Back", Key::Backspace), ("Delete", Key::Delete), ("Space", Key::Space), ("Enter", Key::Enter), ("F1", Key::F1), ("F2", Key::F2), ("F3", Key::F3), ("F5", Key::F5), ("F6", Key::F6), ("F7", Key::F7), ("F8", Key::F8), ("F9", Key::F9), ("F10", Key::F10), ("F11", Key::F11), ("F12", Key::F12)];
            // (`Ctrl+K`, `Shift+A`: with others held down.)
            let mut held: Vec<&str> = word(1).split('+').filter(|k| !k.is_empty()).collect();
            let last = held.pop().unwrap_or("+");
            let held: Vec<Key> = held.iter().map(|k| match *k { "Ctrl" => Key::Control, "Alt" => Key::Alt, _ => Key::Shift }).collect();
            let key = keys.into_iter().find(|k| k.0 == last).map_or_else(|| Key::Character(last.into()), |k| k.1);
            held.iter().for_each(|k| send(world, k.clone(), ButtonState::Pressed));
            if held.is_empty() { strike(world, key) } else { script.ctrl = Some((held, key, 1)) }
            script.wait = 3;
        }
        // The mouse is held from `down` to `up`.
        "down" => {
            world.resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
            clicked(world, MouseButton::Left, ButtonState::Pressed);
            script.buttons.push((MouseButton::Left, u32::MAX));
            script.wait = 2;
        }
        "up" => {
            script.buttons.iter_mut().for_each(|b| b.1 = b.1.min(1));
            script.wait = 2;
        }
        // `look 200 0 1`: so many pixels in so long.
        "look" => {
            let n = (number(3) * 30.0).max(1.0);
            script.glide = (Vec2::new(number(1), number(2)) / n, n as u32);
            script.wait = n as u32;
        }
        "type" => {
            for c in word(1).chars() {
                strike(world, Key::Character(c.to_string().into()));
            }
            strike(world, Key::Enter);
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
        // (`tap` goes on at once, so that something else can be pressed meanwhile.)
        "button" | "tap" => {
            if let (Some(pad), Some(b)) = (script.pad, oz_input::pad::button_named(word(1))) {
                world.write_message(RawGamepadEvent::Button(RawGamepadButtonChangedEvent::new(pad, b, 1.0)));
                let frames = (number(2) * 30.0) as u32 + 1;
                script.lift.push((b, frames));
                script.wait = if word(0) == "tap" { 2 } else { frames + 1 };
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
            photograph(world, script.dir.join(format!("{}.ppm", word(1))));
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

/// Keeps what is seen now as a plain bitmap: the game itself never needs a picture format.
fn photograph(world: &mut World, path: PathBuf) {
    world.spawn(Screenshot::primary_window()).observe(move |shot: On<ScreenshotCaptured>| {
        let Ok(picture) = shot.image.clone().try_into_dynamic() else { return };
        let picture = picture.to_rgb8();
        let mut bytes = format!("P6 {} {} 255\n", picture.width(), picture.height()).into_bytes();
        bytes.extend(picture.as_raw());
        if let Err(e) = std::fs::write(&path, bytes) {
            error!("{}: {e}", path.display());
        }
    });
}

fn window(world: &mut World) -> Entity {
    world.query_filtered::<Entity, With<Window>>().iter(world).next().unwrap_or(Entity::PLACEHOLDER)
}

/// The pointer is there.
fn point(world: &mut World, to: Vec2) {
    for mut w in world.query::<&mut Window>().iter_mut(world) {
        w.set_cursor_position(Some(to));
    }
    let window = window(world);
    let moved = CursorMoved { window, position: to, delta: None };
    world.write_message(WindowEvent::from(moved.clone()));
    world.write_message(moved);
    world.resource_mut::<AccumulatedMouseMotion>().delta = Vec2::ONE;
}

/// Tells those who read messages rather than what is held, as the desk of gos-engine does.
fn clicked(world: &mut World, button: MouseButton, state: ButtonState) {
    let window = window(world);
    let pressed = MouseButtonInput { button, state, window };
    world.write_message(WindowEvent::from(pressed));
    world.write_message(pressed);
}

fn send(world: &mut World, logical_key: Key, state: ButtonState) {
    let window = window(world);
    world.write_message(KeyboardInput { key_code: KeyCode::F24, logical_key, state, text: None, repeat: false, window });
}

/// A key goes down and up.
fn strike(world: &mut World, key: Key) {
    send(world, key.clone(), ButtonState::Pressed);
    send(world, key, ButtonState::Released);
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
