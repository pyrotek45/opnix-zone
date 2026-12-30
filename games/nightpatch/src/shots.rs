//! Drives the game from a script, for pictures and for checking things without hands:
//! `NIGHTPATCH_SCRIPT="wait 1; look 0 1.6 2 0 -5; shot room" NIGHTPATCH_SHOTS=dir nightpatch`.
//! A frame is a thirtieth of a second here however long it takes to draw.

use bevy::{
    input::{ButtonState, InputSystems, keyboard::{Key, KeyboardInput}},
    prelude::*,
    render::view::screenshot::{Screenshot, ScreenshotCaptured},
    time::TimeUpdateStrategy,
};
use oz_rack::face::Spot;
use std::{collections::VecDeque, path::PathBuf, time::Duration};

#[derive(Resource)]
pub struct Script {
    steps: VecDeque<Vec<String>>,
    wait: u32,
    held: Vec<(KeyCode, u32)>,
    /// Buttons of a made-up controller, and for how many frames more.
    pads: Vec<(GamepadButton, u32)>,
    dir: PathBuf,
    /// Where the camera is nailed: place, turn, tilt, how wide it sees.
    pub nailed: Option<(Vec3, f32, f32, f32)>,
    left: u32,
}

pub fn wanted() -> bool {
    std::env::var_os("NIGHTPATCH_SCRIPT").is_some()
}

pub fn install(app: &mut App) {
    let Ok(script) = std::env::var("NIGHTPATCH_SCRIPT") else { return };
    let steps = script.split(';').map(|s| s.split_whitespace().map(String::from).collect::<Vec<_>>()).filter(|s| !s.is_empty()).collect();
    let dir = std::env::var_os("NIGHTPATCH_SHOTS").map_or_else(|| PathBuf::from("."), PathBuf::from);
    app.insert_resource(bevy::winit::WinitSettings { focused_mode: bevy::winit::UpdateMode::Continuous, unfocused_mode: bevy::winit::UpdateMode::Continuous });
    app.insert_resource(Script { steps, wait: 5, held: Vec::new(), pads: Vec::new(), dir, nailed: None, left: 0 })
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 30.0)))
        .init_resource::<Bench>()
        .add_systems(PreUpdate, (settle, play).chain().after(InputSystems).before(oz_shell::Deaf))
        .add_systems(Last, measure);
}

/// How long frames take from here, said after so many of them: `bench 60 name`.
#[derive(Resource, Default)]
struct Bench {
    name: String,
    left: u32,
    took: Vec<f32>,
    last: Option<std::time::Instant>,
}

/// Says how long the frames took, and all that is there to be drawn.
fn measure(mut b: ResMut<Bench>, meshes: Res<Assets<Mesh>>, seen: Query<(&Mesh3d, &ViewVisibility)>, all: Query<Entity>, moved: Query<Entity, Changed<GlobalTransform>>, points: Query<(&PointLight, &ViewVisibility)>, spots: Query<&SpotLight>, words: Query<&Text>, nodes: Query<&Node>, materials: Res<Assets<StandardMaterial>>, drawn: Query<&MeshMaterial3d<StandardMaterial>>, (modules, eyes, inside, bodies, session): (Query<&crate::panel::Module>, Query<&ViewVisibility>, Query<(Entity, &Mesh3d, &ViewVisibility, Option<&ChildOf>)>, Query<(&crate::stage::Body, Option<&ChildOf>)>, Res<crate::session::Session>), up: Query<&ChildOf>) {
    let now = std::time::Instant::now();
    let Some(last) = b.last.replace(now) else { return };
    if b.left == 0 {
        return;
    }
    b.left -= 1;
    b.took.push((now - last).as_secs_f32() * 1000.0);
    if b.left > 0 {
        return;
    }
    let mut took = std::mem::take(&mut b.took);
    took.sort_by(f32::total_cmp);
    let (mut many, mut corners, mut hidden) = (0, 0, 0);
    let mut kinds = std::collections::HashSet::new();
    for (m, v) in &seen {
        if v.get() {
            many += 1;
            kinds.insert(m.0.id());
            corners += meshes.get(&m.0).map_or(0, |m| m.try_indices().map_or(0, |i| i.len() / 3));
        } else {
            hidden += 1;
        }
    }
    let lit = points.iter().filter(|p| p.0.intensity > 0.0).count();
    let skins: std::collections::HashSet<_> = drawn.iter().map(|m| m.0.id()).collect();
    let on = |e: Entity| eyes.get(e).is_ok_and(|v| v.get()) as usize;
    let mut parts = [0; 7];
    for m in &modules {
        for k in &m.knobs {
            parts[match k.part { crate::panel::Part::Knob => 0, crate::panel::Part::Slider(_) => 1, crate::panel::Part::Button => 2, crate::panel::Part::Step => 3 }] += on(k.entity);
        }
        parts[4] += m.leds.iter().map(|l| on(l.0)).sum::<usize>();
        parts[5] += m.words.iter().map(|l| on(l.1)).sum::<usize>();
        parts[6] += m.keys.iter().map(|l| on(l.1)).sum::<usize>();
    }
    println!("PARTS seen: {} knobs, {} sliders, {} buttons, {} steps, {} lights, {} words, {} keys", parts[0], parts[1], parts[2], parts[3], parts[4], parts[5], parts[6]);
    // Which things ask for the most goes of drawing.
    let mut by: std::collections::BTreeMap<String, (usize, std::collections::HashSet<AssetId<Mesh>>)> = default();
    for (e, m, _, _) in inside.iter().filter(|m| m.2.get()) {
        let mut at = e;
        let mut name = "THE ROOM".to_string();
        loop {
            if let Ok((b, _)) = bodies.get(at) {
                name = session.studio.things.get(&b.id).map_or("?".into(), |t| t.key.clone());
                break;
            }
            match up.get(at) { Ok(p) => at = p.0, Err(_) => break }
        }
        let e = by.entry(name).or_default();
        e.0 += 1;
        e.1.insert(m.0.id());
    }
    let mut by: Vec<_> = by.into_iter().map(|(k, v)| (v.1.len(), v.0, k)).collect();
    by.sort_by(|a, b| b.cmp(a));
    println!("KINDS {}", by.iter().take(45).map(|b| format!("{} {}/{}", b.2, b.0, b.1)).collect::<Vec<_>>().join(", "));
    println!("BENCH {}: {:.1} ms in the middle, {:.1} at worst | {many} meshes of {} kinds seen, {hidden} not, {}k triangles | {lit} lamps of {}, {} spots | {} entities, {} moved | {} words, {} nodes | {} materials, {} used", b.name, took[took.len() / 2], took[took.len() - 1], kinds.len(), corners / 1000, points.iter().count(), spots.iter().count(), all.iter().count(), moved.iter().count(), words.iter().count(), nodes.iter().count(), materials.len(), skins.len());
}

/// `ready` goes on once shaders, light, the outside and all the simpler shapes are there: until then
/// a picture has holes in it and a frame costs next to nothing.
fn settle(mut script: ResMut<Script>, warm: Res<oz_engine::warmup::Warmup>, works: Res<oz_engine::lod::Works>, outside: Res<crate::panorama::Panorama>, light: Res<crate::light::Rays>, mut calm: Local<u32>) {
    if script.steps.front().is_none_or(|s| s[0] != "ready") {
        return;
    }
    *calm = if warm.is_done() && !works.busy() && !outside.busy() && !light.busy() { *calm + 1 } else { 0 };
    if *calm > 10 {
        *calm = 0;
        script.steps.pop_front();
    }
}

fn play(mut commands: Commands, mut script: ResMut<Script>, mut keys: ResMut<ButtonInput<KeyCode>>, mut mouse: ResMut<ButtonInput<MouseButton>>, mut exit: MessageWriter<AppExit>, mut windows: Query<(Entity, &mut Window)>, mut typed: MessageWriter<KeyboardInput>, midi: Res<crate::midi::Midi>, mut pads: Query<&mut Gamepad>, mut bench: ResMut<Bench>, mut sound: ResMut<crate::sound::Sound>, mut session: ResMut<crate::session::Session>, mut me: ResMut<crate::hands::Me>) {
    for mut p in &mut pads {
        for b in script.pads.iter_mut().filter_map(|b| { b.1 = b.1.saturating_sub(1); (b.1 == 0).then_some(b.0) }) {
            p.digital_mut().release(b);
        }
    }
    script.pads.retain(|b| b.1 > 0);
    let mut up = Vec::new();
    for (key, left) in &mut script.held {
        *left = left.saturating_sub(1);
        if *left == 0 {
            up.push(*key);
        }
    }
    script.held.retain(|h| h.1 > 0);
    up.into_iter().for_each(|k| keys.release(k));
    if script.wait > 0 {
        script.wait -= 1;
        return;
    }
    let Some(step) = script.steps.pop_front() else {
        script.left += 1;
        if script.left > 12 {
            exit.write(AppExit::Success);
        }
        return;
    };
    let num = |n: usize| step.get(n).and_then(|s| s.parse::<f32>().ok());
    match step[0].as_str() {
        // (See `settle`, which takes it away.)
        "ready" => script.steps.push_front(step),
        "wait" => script.wait = (num(1).unwrap_or(1.0) * 30.0) as u32,
        "look" => script.nailed = Some((Vec3::new(num(1).unwrap_or(0.0), num(2).unwrap_or(1.6), num(3).unwrap_or(0.0)), num(4).unwrap_or(0.0).to_radians(), num(5).unwrap_or(0.0).to_radians(), num(6).unwrap_or(65.0).to_radians())),
        "bench" => {
            let n = num(1).unwrap_or(30.0) as u32;
            (bench.left, bench.name) = (n, step.get(2).cloned().unwrap_or_default());
            script.wait = n + 1;
            sound.paused = true;
        }
        "free" => script.nailed = None,
        // (From inside the one before, as the menu does it.)
        "start" => if let Some((_, make)) = crate::starts::ALL.get(num(1).unwrap_or(0.0) as usize) { session.enter(make(), 0, &mut sound) },
        "key" | "hold" => {
            let key = oz_core_key(step.get(1).map_or("", |s| s));
            keys.press(key);
            if key == KeyCode::Enter && let Some((window, _)) = windows.iter().next() {
                typed.write(KeyboardInput { key_code: key, logical_key: Key::Enter, state: ButtonState::Pressed, text: None, repeat: false, window });
            }
            let long = (num(2).unwrap_or(0.0) * 30.0) as u32 + 2;
            script.held.push((key, long));
        }
        "move" => {
            if let Some((_, mut w)) = windows.iter_mut().next() {
                w.set_cursor_position(Some(Vec2::new(num(1).unwrap_or(0.0), num(2).unwrap_or(0.0))));
            }
        }
        "type" => {
            let Some((window, _)) = windows.iter().next() else { return };
            let words = step[1..].join(" ");
            typed.write_batch(words.chars().map(|c| KeyboardInput { key_code: KeyCode::F24, logical_key: if c == ' ' { Key::Space } else { Key::Character(c.to_string().into()) }, state: ButtonState::Pressed, text: None, repeat: false, window }));
        }
        // A controller: `pad south 0.5`, `stick lx ly rx ry`. The first of them plugs it in.
        "pad" | "stick" => {
            let Ok(mut p) = pads.single_mut() else {
                commands.spawn(Gamepad::default());
                script.steps.push_front(step);
                return;
            };
            if step[0] == "pad" {
                if let Some(b) = step.get(1).and_then(|b| oz_input::pad::button_named(b)) {
                    p.digital_mut().press(b);
                    script.pads.push((b, (num(2).unwrap_or(0.0) * 30.0) as u32 + 2));
                }
            } else {
                for (n, a) in [GamepadAxis::LeftStickX, GamepadAxis::LeftStickY, GamepadAxis::RightStickX, GamepadAxis::RightStickY].into_iter().enumerate() {
                    p.analog_mut().set(a, num(n + 1).unwrap_or(0.0));
                }
            }
        }
        // Three bytes from a MIDI keyboard or controller.
        "midi" => midi.pretend(&[1, 2, 3].map(|n| num(n).unwrap_or(0.0) as u8)),
        "press" => mouse.press(if step.get(1).is_some_and(|b| b == "right") { MouseButton::Right } else { MouseButton::Left }),
        "release" => mouse.release(if step.get(1).is_some_and(|b| b == "right") { MouseButton::Right } else { MouseButton::Left }),
        // Walks up to a jack with a cable in it, counted from 0 (`jack 3 out`: where that cable comes from), and looks at it.
        "jack" => {
            script.nailed = None;
            let at = session.studio.cables.iter().nth(num(1).unwrap_or(0.0) as usize).and_then(|(to, c)| {
                let (id, spot) = if step.get(2).is_some_and(|s| s == "out") { (c.from.0, Spot::Out(c.from.1 as usize)) } else { (to.0, Spot::In(to.1 as usize)) };
                crate::reach::jack(&session.studio, id, spot)
            });
            if let Some((p, out)) = at {
                me.at = (p + out * 0.9).with_y(0.0);
                let d = p - me.eyes();
                (me.yaw, me.pitch) = (d.x.atan2(-d.z), (d.y / d.length()).asin());
            }
        }
        // Walks up to a machine and looks at its switch, its play button or the middle: `gear boomer play`.
        "gear" => {
            script.nailed = None;
            let key = step.get(1).cloned().unwrap_or_default();
            let place = session.studio.things.iter().find(|t| t.1.key == key).and_then(|(id, t)| {
                let p = crate::reach::place(&session.studio, *id)?;
                let f = &crate::reach::faces()[crate::things::find(&t.key)?.module()?];
                let want = match step.get(2).map(|s| s.as_str()) { Some("play") => Some(Spot::Play), Some("power") => Some(Spot::Power), _ => None };
                Some((*id, p, want.filter(|w| f.places.iter().any(|q| q.spot == *w))))
            });
            if let Some((id, p, want)) = place {
                let at = want.and_then(|w| crate::reach::jack(&session.studio, id, w)).map_or(p.translation, |j| j.0);
                let back = p.rotation * Vec3::Z;
                me.at = (at + back.with_y(0.0).normalize_or_zero() * num(3).unwrap_or(0.7)).with_y(0.0);
                let d = at - me.eyes();
                (me.yaw, me.pitch) = (d.x.atan2(-d.z), (d.y / d.length()).asin());
            }
        }
        "shot" => {
            let path = script.dir.join(format!("{}.png", step.get(1).map_or("shot", |s| s)));
            script.wait = 3;
            commands.spawn(Screenshot::primary_window()).observe(move |shot: On<ScreenshotCaptured>| {
                match shot.image.clone().try_into_dynamic() {
                    Ok(image) => if let Err(e) = image.to_rgb8().save(&path) { warn!("no picture at {}: {e}", path.display()) },
                    Err(e) => warn!("no picture: {e}"),
                }
            });
        }
        other => warn!("the script says {other:?}, whatever that is"),
    }
}

fn oz_core_key(name: &str) -> KeyCode {
    use KeyCode::*;
    match name {
        "Tab" => Tab, "Escape" => Escape, "Enter" => Enter, "Space" => Space, "Up" => ArrowUp, "Down" => ArrowDown, "Left" => ArrowLeft, "Right" => ArrowRight,
        "A" => KeyA, "B" => KeyB, "C" => KeyC, "D" => KeyD, "E" => KeyE, "F" => KeyF, "G" => KeyG, "H" => KeyH, "M" => KeyM, "K" => KeyK, "L" => KeyL, "N" => KeyN, "O" => KeyO, "P" => KeyP, "Q" => KeyQ, "R" => KeyR, "S" => KeyS, "T" => KeyT, "V" => KeyV, "W" => KeyW, "X" => KeyX, "Z" => KeyZ,
        "F1" => F1, "F2" => F2, "F5" => F5, "1" => Digit1, "2" => Digit2, _ => F24,
    }
}
