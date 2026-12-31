//! Playing with a controller. Its buttons are turned into the keys and clicks the rest of the
//! game listens to, whatever is being done at the moment ([`outs`]); in menus it moves the
//! pointer from one button to the next. Keys that were moved elsewhere are put right here too.

use crate::{
    hands::{Grip, Me, keyboard},
    menu::{Dial, Menu},
    reach::Hit,
    save::Settings,
    session::Session,
    sound::Sound,
    ui::{Button, Fill, Scrolls, Slides},
};
use oz_rack::face::Spot;
use bevy::{
    input::{ButtonState, InputSystems, gamepad::{GamepadButton as G, GamepadRumbleRequest}, keyboard::KeyboardInput, mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll}},
    math::DVec2,
    prelude::*,
    ui::UiGlobalTransform,
    window::PrimaryWindow,
};
use oz_input::{
    bind::Bind,
    device::{Device, keyboard_touched, pad_touched},
    nav::{Direction, Repeater},
    pad::{BUTTONS, Family, Remap},
    rumble,
    stick::{self, Tuning},
};
use std::collections::HashMap;

/// Keys that can be put somewhere else, and what they do.
pub const KEYS: [(KeyCode, &str); 27] = {
    use KeyCode::*;
    [
        (KeyW, "WALK FORWARD"), (KeyS, "WALK BACK"), (KeyA, "WALK LEFT"), (KeyD, "WALK RIGHT"), (ShiftLeft, "RUN, FINER"), (Space, "JUMP"), (KeyC, "CROUCH"),
        (KeyE, "USE, SIT"), (KeyF, "PLAY AN INSTRUMENT"), (KeyB, "CATALOGUE"), (KeyG, "MOVE A THING"), (KeyN, "ONE MORE"), (KeyV, "COLOUR"), (KeyX, "TAKE AWAY"), (KeyK, "TURN IT ROUND"),
        (KeyP, "PLAY AND STOP"), (KeyR, "RECORD"), (BracketLeft, "SLOWER"), (BracketRight, "FASTER"), (KeyM, "LINK A MIDI KNOB"),
        (KeyH, "HEADPHONES"), (KeyL, "CABLES"), (KeyT, "TALK"), (KeyQ, "POINT"), (Tab, "POINTER"), (F5, "SEE YOURSELF"), (F2, "PHOTO"),
    ]
};

#[derive(Resource, Default)]
pub struct Pad {
    pub device: Device,
    family: Family,
    map: Remap,
    keys: Vec<(KeyCode, KeyCode)>,
    /// Where the left stick pushes: right, forward.
    pub walk: Vec2,
    /// Close at a panel ([`crate::close`]): the way to the next control, the next piece of gear,
    /// how fast what is chosen turns, one step of it, slowly, and away from there. This frame only.
    pub hop: Option<Direction>,
    pub gear: i8,
    pub twist: f32,
    pub flick: i8,
    pub fine: bool,
    pub leave: bool,
    /// The left bumper is down: buttons do their other job.
    pub more: bool,
    flicks: Repeater,
    down: Vec<(Entity, G, Vec<Out>)>,
    /// The stick as arrow keys, for games in the game.
    ways: [bool; 4],
    repeat: Repeater,
    focus: Option<Entity>,
    /// Where the focus was: pages are often made again.
    spot: Option<Vec2>,
    sliding: bool,
    /// The arrow keys choose in the menu, until the mouse is moved again.
    keyed: bool,
    /// Enter holds the chosen button down.
    entered: bool,
    families: HashMap<Entity, Family>,
    moved: Vec<(KeyCode, KeyCode)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Out {
    Key(KeyCode),
    Mouse(MouseButton),
    /// The wheel, by this many clicks.
    Wheel(i8),
    /// To the gear beside this, and a step back from it.
    Gear(i8),
    Leave,
}

/// What the hands are doing, as far as buttons are concerned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Free,
    Knob,
    /// Close at a panel, with free hands and with a cable.
    Close,
    Wire,
    Cable,
    Carry,
    Arcade,
    /// A pointer on a screen or a board.
    Desk,
    Keys,
    Pads,
    Menu,
}

/// What a button does. `more`: the left bumper is held; `sharp`: the left trigger is.
pub fn outs(b: G, way: Way, more: bool, sharp: bool) -> Vec<Out> {
    use KeyCode::*;
    use Out::{Key, Mouse, Wheel};
    let left = Mouse(MouseButton::Left);
    let right = Mouse(MouseButton::Right);
    match way {
        Way::Menu => match b {
            G::South => vec![left],
            G::East | G::Start => vec![Key(Escape)],
            _ => vec![],
        },
        Way::Arcade => match b {
            G::South | G::RightTrigger2 => vec![Key(Space)],
            G::East | G::Start => vec![Key(Escape)],
            G::DPadUp => vec![Key(KeyW)],
            G::DPadDown => vec![Key(KeyS)],
            G::DPadLeft => vec![Key(KeyA)],
            G::DPadRight => vec![Key(KeyD)],
            // (Flippers.)
            G::LeftTrigger | G::LeftTrigger2 => vec![Key(KeyA)],
            G::RightTrigger => vec![Key(KeyD)],
            _ => vec![],
        },
        Way::Desk => match b {
            G::South => vec![left],
            G::West => vec![right],
            G::East | G::Start => vec![Key(Escape)],
            G::North => vec![Key(KeyF)],
            G::Select | G::RightTrigger2 => vec![Key(Space)],
            G::LeftTrigger => vec![Key(PageUp)],
            G::RightTrigger => vec![Key(PageDown)],
            G::LeftTrigger2 => vec![Key(KeyT)],
            G::LeftThumb => vec![Key(KeyR)],
            G::RightThumb => vec![Key(ControlLeft), Key(KeyZ)],
            G::DPadUp => vec![Key(ArrowUp)],
            G::DPadDown => vec![Key(ArrowDown)],
            G::DPadLeft => vec![Key(ArrowLeft)],
            G::DPadRight => vec![Key(ArrowRight)],
            _ => vec![],
        },
        Way::Keys | Way::Pads => {
            let row = [G::DPadLeft, G::DPadDown, G::DPadUp, G::DPadRight, G::West, G::South, G::North, G::East, G::LeftTrigger, G::RightTrigger, G::LeftTrigger2, G::RightTrigger2];
            let n = row.iter().position(|r| *r == b);
            match (b, n) {
                (G::Start | G::Select, _) => vec![Key(Escape)],
                (_, Some(n)) if way == Way::Pads => vec![Key([KeyZ, KeyX, KeyC, KeyV, KeyA, KeyS, KeyD, KeyF, KeyQ, KeyW, KeyE, KeyR][n])],
                (G::LeftTrigger, _) => vec![Key(ArrowLeft)],
                (G::RightTrigger, _) => vec![Key(ArrowRight)],
                (G::RightTrigger2, _) => vec![Key(ShiftLeft)],
                // A scale from C to C; with the trigger, the black key above each.
                (_, Some(n)) if n < 8 => vec![Key(if sharp { [KeyS, KeyD, KeyV, KeyG, KeyH, KeyJ, Comma, KeyL] } else { [KeyZ, KeyX, KeyC, KeyV, KeyB, KeyN, KeyM, Comma] }[n])],
                _ => vec![],
            }
        }
        Way::Carry => match b {
            G::South | G::RightTrigger2 => vec![left],
            G::East => vec![right],
            G::LeftTrigger => vec![Key(KeyQ)],
            G::RightTrigger => vec![Key(KeyR)],
            G::North => vec![Key(KeyV)],
            G::West => vec![Key(KeyF)],
            G::RightThumb | G::DPadUp => vec![Key(KeyX)],
            G::DPadDown => vec![Key(KeyG)],
            G::LeftTrigger2 | G::LeftThumb => vec![Key(ShiftLeft)],
            G::DPadLeft => vec![Wheel(1)],
            G::DPadRight => vec![Wheel(-1)],
            _ => vec![],
        },
        Way::Cable => match b {
            G::South | G::RightTrigger2 => vec![left],
            G::East | G::Start => vec![Key(Escape)],
            G::West => vec![Key(KeyX)],
            G::North => vec![Key(KeyV)],
            G::LeftTrigger2 => vec![right],
            G::LeftThumb => vec![Key(ShiftLeft)],
            G::RightThumb => vec![Key(KeyK)],
            G::DPadLeft => vec![Wheel(-1)],
            G::DPadRight => vec![Wheel(1)],
            _ => vec![],
        },
        Way::Close => match b {
            G::South => vec![left],
            G::RightTrigger2 => vec![Key(ShiftLeft), left],
            G::East => vec![Out::Leave],
            G::North => vec![Mouse(MouseButton::Middle)],
            G::West => vec![Key(KeyK)],
            G::LeftTrigger => vec![Out::Gear(-1)],
            G::RightTrigger => vec![Out::Gear(1)],
            G::Select => vec![Key(KeyF)],
            G::Start => vec![Key(Escape)],
            G::LeftThumb => vec![Key(KeyP)],
            G::RightThumb => vec![Key(ControlLeft), Key(KeyZ)],
            _ => vec![],
        },
        Way::Wire => match b {
            G::South | G::RightTrigger2 => vec![left],
            G::East | G::Start => vec![Out::Leave],
            G::North => vec![Key(KeyV)],
            G::West => vec![Key(KeyX)],
            G::LeftTrigger => vec![Out::Gear(-1)],
            G::RightTrigger => vec![Out::Gear(1)],
            G::LeftThumb => vec![Wheel(1)],
            G::RightThumb => vec![Key(KeyK)],
            _ => vec![],
        },
        Way::Knob => match b {
            G::LeftTrigger2 | G::LeftThumb => vec![Key(ShiftLeft)],
            _ => vec![],
        },
        Way::Free => match (b, more) {
            (G::South, true) => vec![Key(KeyG)],
            (G::West, true) => vec![Key(KeyX)],
            (G::North, true) => vec![Key(KeyN)],
            (G::East, true) => vec![Key(KeyV)],
            (G::RightTrigger2, true) => vec![Key(ShiftLeft), left],
            (G::RightTrigger, true) => vec![Key(KeyM)],
            (G::DPadUp, true) => vec![Key(BracketRight)],
            (G::DPadDown, true) => vec![Key(BracketLeft)],
            (G::DPadLeft, true) => vec![Key(ControlLeft), Key(KeyY)],
            (G::DPadRight, true) => vec![Key(KeyL)],
            (G::Select, true) => vec![Key(KeyT)],
            (G::LeftThumb, true) => vec![Key(Space)],
            (G::RightThumb, true) => vec![Key(KeyK)],
            (G::Start, true) => vec![Key(F5)],
            (G::South | G::RightTrigger2, _) => vec![left],
            (G::West, _) => vec![Key(KeyE)],
            (G::North, _) => vec![Key(KeyB)],
            (G::East, _) => vec![Key(KeyC)],
            (G::LeftTrigger2, _) => vec![right],
            (G::RightTrigger, _) => vec![Key(KeyQ)],
            (G::DPadUp, _) => vec![Key(KeyP)],
            (G::DPadDown, _) => vec![Key(KeyH)],
            (G::DPadLeft, _) => vec![Key(ControlLeft), Key(KeyZ)],
            (G::DPadRight, _) => vec![Key(KeyR)],
            (G::Select, _) => vec![Key(KeyF)],
            (G::Start, _) => vec![Key(Escape)],
            (G::LeftThumb, _) => vec![Key(ShiftLeft)],
            (G::RightThumb, _) => vec![Mouse(MouseButton::Middle)],
            _ => vec![],
        },
    }
}

/// What a button is for, in settings.
pub const JOBS: [(G, &str); 16] = [
    (G::South, "STEP UP, PRESS, PLUG"), (G::East, "CROUCH, NEVER MIND"), (G::West, "USE, SIT"), (G::North, "CATALOGUE"), (G::RightTrigger2, "GRAB, PLUG, PRESS"), (G::LeftTrigger2, "ZOOM, FINER"), (G::LeftTrigger, "HOLD FOR MORE"), (G::RightTrigger, "POINT"),
    (G::DPadUp, "PLAY AND STOP"), (G::DPadDown, "HEADPHONES"), (G::DPadLeft, "TAKE BACK"), (G::DPadRight, "RECORD"), (G::Select, "PLAY AN INSTRUMENT"), (G::Start, "MENU"), (G::LeftThumb, "RUN"), (G::RightThumb, "KNOB AS IT CAME"),
];

impl Pad {
    /// Only to say what buttons are called.
    pub fn of(s: &Settings, family: Family) -> Self {
        let mut pad = Self { family, ..Self::default() };
        learn(&mut pad, s);
        pad
    }

    pub fn label(&self, b: G) -> &'static str {
        self.family.label(self.map.physical(b))
    }

    /// What to press for a key, on what is in the player's hands.
    pub fn key(&self, key: &str) -> String {
        if !self.device.is_pad() {
            let Some(Bind::Key(k)) = Bind::parse(key) else { return key.into() };
            return self.keys.iter().find(|m| m.1 == k).map_or(key.into(), |m| Bind::Key(m.0).name());
        }
        let more = |b: G| format!("{} + {}", self.label(G::LeftTrigger), self.label(b));
        match key {
            "E" => self.label(G::West).into(),
            "F" => self.label(G::Select).into(),
            "B" => self.label(G::North).into(),
            "Q" => self.label(G::RightTrigger).into(),
            "P" => self.label(G::DPadUp).into(),
            "R" => self.label(G::DPadRight).into(),
            "H" => self.label(G::DPadDown).into(),
            "ESC" | "ENTER" => self.label(G::Start).into(),
            "G" => more(G::South),
            "N" => more(G::North),
            "V" => more(G::East),
            "X" => more(G::West),
            "L" => more(G::DPadRight),
            "T" => more(G::Select),
            "M" => more(G::RightTrigger),
            "K" => more(G::RightThumb),
            "SHIFT" => self.label(G::LeftTrigger2).into(),
            "SHIFT + CLICK" => more(G::RightTrigger2),
            "CLICK" => self.label(G::South).into(),
            "RIGHT CLICK" => self.label(G::East).into(),
            "MIDDLE CLICK" => self.label(G::RightThumb).into(),
            "WHEEL" | "ARROWS" => format!("{} {}", self.label(G::LeftTrigger), self.label(G::RightTrigger)),
            other => other.into(),
        }
    }

    /// A line of help ("E: SIT   G: MOVE") for what is in the player's hands.
    pub fn say(&self, line: &str, holding: bool) -> String {
        line.split("   ")
            .map(|part| {
                let pad = self.device.is_pad();
                let a = self.label(G::South);
                match part {
                    "DRAG OR WHEEL" if pad => return format!("{a}: STEP UP TO IT"),
                    "HOLD" | "HOLD AND MOVE: PLAY" if pad => return part.replacen("HOLD", &format!("HOLD {a}"), 1),
                    "CLICK" if pad => return a.into(),
                    "K: TURN IT ROUND" if pad && holding => return format!("{}: TURN IT ROUND", self.label(G::RightThumb)),
                    "ESC: NEVER MIND" | "ESC: PUT IT BACK" if pad => return part.replacen("ESC", self.label(G::East), 1),
                    "X: TAKE IT AWAY" if pad && holding => return format!("{}: TAKE IT AWAY", self.label(G::West)),
                    "WHEEL: WHICH OF THEM" if pad => return format!("{} {}: WHICH OF THEM", self.label(G::DPadLeft), self.label(G::DPadRight)),
                    "V: COLOUR" if pad && holding => return format!("{}: COLOUR", self.label(G::North)),
                    _ if pad && part.starts_with("(OR PLUG") => return part.into(),
                    _ => {}
                }
                match part.split_once(": ") {
                    Some((key, what)) if pad && key.starts_with("DRAG") => format!("HOLD {a}: {what}"),
                    Some((key, what)) => format!("{}: {what}", self.key(key)),
                    None if pad => part.replace("LET GO OR CLICK", &format!("LET GO OR {a}")).replace("DRAG A CABLE", &format!("HOLD {a}: A CABLE")).replace("CLICK", a),
                    None => part.into(),
                }
            })
            .collect::<Vec<_>>()
            .join("   ")
    }
}

pub fn install(app: &mut App) {
    app.init_resource::<Pad>()
        .add_systems(PreUpdate, (moved_keys, read, focus).chain().after(InputSystems).after(oz_shell::Deaf).before(bevy::ui::UiSystems::Focus))
        .add_systems(Update, shake);
}

/// Settings changed: the way buttons and keys are laid out, taken from their text.
fn learn(pad: &mut Pad, s: &Settings) {
    pad.map = Remap::default();
    s.pad_map.lines().filter_map(|l| l.split_once('=')).for_each(|(k, v)| pad.map.load_line(k, v));
    pad.keys = s.key_map.iter().filter_map(|(role, now)| match (Bind::parse(role), Bind::parse(now)) { (Some(Bind::Key(r)), Some(Bind::Key(n))) => Some((n, r)), _ => None }).collect();
}

/// Which key does the job of `role`.
pub fn key_of(s: &Settings, role: KeyCode) -> KeyCode {
    let name = Bind::Key(role).name();
    s.key_map.iter().find(|m| m.0 == name).and_then(|m| Bind::parse(&m.1)).map_or(role, |b| match b { Bind::Key(k) => k, _ => role })
}

/// Gives a job to another key; the one that had it takes over what the other did.
pub fn set_key(s: &mut Settings, role: KeyCode, key: KeyCode) {
    let old = key_of(s, role);
    let other = KEYS.iter().map(|k| k.0).find(|r| key_of(s, *r) == key);
    let mut put = |role: KeyCode, key: KeyCode| {
        let name = Bind::Key(role).name();
        s.key_map.retain(|m| m.0 != name);
        if role != key {
            s.key_map.push((name, Bind::Key(key).name()));
        }
    };
    put(role, key);
    if let Some(other) = other.filter(|o| *o != role) {
        put(other, old);
    }
}

pub fn set_button(s: &mut Settings, role: G, button: G) {
    let mut map = Remap::default();
    s.pad_map.lines().filter_map(|l| l.split_once('=')).for_each(|(k, v)| map.load_line(k, v));
    map.set(role, button);
    s.pad_map = map.save_lines();
}

/// Keys that were given another job, and the player choosing one.
fn moved_keys(mut pad: ResMut<Pad>, mut settings: ResMut<Settings>, me: Res<Me>, mut menu: ResMut<Menu>, mut typed: MessageReader<KeyboardInput>, mut keys: ResMut<ButtonInput<KeyCode>>, mut mouse: ResMut<ButtonInput<MouseButton>>, mut pads: Query<&mut Gamepad>) {
    let pad = &mut *pad;
    if settings.is_changed() {
        learn(pad, &settings);
    }
    if let Some((on_pad, role)) = menu.binding {
        let stop = keys.just_pressed(KeyCode::Escape) || mouse.just_pressed(MouseButton::Left);
        let mut done = stop;
        if on_pad {
            if let Some(b) = pads.iter().flat_map(|p| p.get_just_pressed()).find(|b| BUTTONS.iter().any(|x| x.0 == **b)).copied() {
                set_button(&mut settings, JOBS[role % JOBS.len()].0, b);
                done = true;
            }
        } else if !stop && let Some(k) = keys.get_just_pressed().find(|k| Bind::Key(**k).name() != "?").copied() {
            set_key(&mut settings, KEYS[role % KEYS.len()].0, k);
            done = true;
        }
        if done {
            menu.binding = None;
            settings.save();
            keys.reset_all();
            mouse.reset_all();
            pads.iter_mut().for_each(|mut p| p.digital_mut().clear());
        }
        typed.clear();
        return;
    }
    let all: Vec<_> = typed.read().filter(|e| !e.repeat).map(|e| (e.key_code, e.state)).collect();
    if pad.keys.is_empty() && pad.moved.is_empty() {
        return;
    }
    let busy = menu.typing.is_some() || menu.busy() || me.play.is_some();
    // First every key that means something else is taken out, then what they mean is put in.
    for (k, state) in &all {
        if *state == ButtonState::Pressed && !busy && pad.keys.iter().any(|m| m.0 == *k) {
            keys.reset(*k);
        }
    }
    for (k, state) in all {
        match state {
            ButtonState::Pressed => {
                if let Some(m) = pad.keys.iter().find(|m| m.0 == k).filter(|_| !busy) {
                    keys.press(m.1);
                    pad.moved.push(*m);
                }
            }
            ButtonState::Released => pad.moved.retain(|m| m.0 != k || { keys.release(m.1); false }),
        }
    }
}

/// How fast the right stick looks about, in the mouse's terms: pixels a second.
const LOOK: f32 = 1150.0;
const TURN: f32 = 230.0;

#[allow(clippy::too_many_arguments)]
fn read(
    time: Res<Time<Real>>, mut pad: ResMut<Pad>, settings: Res<Settings>, mut me: ResMut<Me>, mut menu: ResMut<Menu>, session: Res<Session>, pads: Query<(Entity, &Gamepad, Option<&Name>)>, mut keys: ResMut<ButtonInput<KeyCode>>, mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut motion: ResMut<AccumulatedMouseMotion>, mut wheel: ResMut<AccumulatedMouseScroll>,
) {
    let pad = &mut *pad;
    let dt = time.delta_secs().min(0.05);
    let touched = pads.iter().find(|p| pad_touched(p.1));
    pad.device = pad.device.update(keyboard_touched(&keys, &mouse, motion.delta), touched.map(|p| p.0));
    if let Some((e, p, name)) = touched {
        pad.family = *pad.families.entry(e).or_insert_with(|| Family::of(p, name.map(|n| n.as_str())));
    }
    if matches!(pad.device, Device::Pad(e) if !pads.contains(e)) {
        pad.device = Device::Keyboard;
    }
    (menu.pad, menu.family) = (pad.device.is_pad(), pad.family);
    menu.turn = 0;
    (pad.hop, pad.gear, pad.twist, pad.flick, pad.fine, pad.leave) = (None, 0, 0.0, 0, false, false);

    // Let go: whatever it did, that ends.
    let send = |o: &Out, on: bool, keys: &mut ButtonInput<KeyCode>, mouse: &mut ButtonInput<MouseButton>| match (o, on) {
        (Out::Key(k), true) => keys.press(*k),
        (Out::Key(k), false) => keys.release(*k),
        (Out::Mouse(b), true) => mouse.press(*b),
        (Out::Mouse(b), false) => mouse.release(*b),
        (Out::Wheel(_) | Out::Gear(_) | Out::Leave, _) => {}
    };
    let map = pad.map;
    let in_menu = menu.busy();
    pad.down.retain(|(e, b, all)| {
        let still = pads.get(*e).is_ok_and(|p| p.1.pressed(*b));
        if !still {
            all.iter().for_each(|o| send(o, false, &mut keys, &mut mouse));
        }
        still
    });
    if !pad.device.is_pad() {
        pad.walk = Vec2::ZERO;
        for (n, k) in WAYS.into_iter().enumerate() {
            if std::mem::take(&mut pad.ways[n]) {
                keys.release(k);
            }
        }
        // In menus the arrow keys and Enter do what a controller does.
        if std::mem::take(&mut pad.entered) {
            mouse.release(MouseButton::Left);
        }
        let paged = in_menu && menu.page.is_some();
        let arrows = [KeyCode::ArrowUp, KeyCode::ArrowDown, KeyCode::ArrowLeft, KeyCode::ArrowRight].map(|k| paged && keys.pressed(k));
        menu.step = pad.repeat.step(arrows, Vec2::ZERO, dt);
        pad.keyed = paged && (menu.step.is_some() || pad.keyed && motion.delta == Vec2::ZERO && mouse.get_just_pressed().next().is_none());
        menu.keyed = pad.keyed;
        // (Where something is being typed, Enter ends that. A search ends in what was chosen.)
        if pad.keyed && matches!(menu.typing, None | Some(crate::menu::Field::Search)) && keys.clear_just_pressed(KeyCode::Enter) {
            mouse.press(MouseButton::Left);
            pad.entered = true;
        }
        return;
    }
    (pad.keyed, menu.keyed) = (false, false);
    let Device::Pad(e) = pad.device else { return };
    let Ok((_, p, _)) = pads.get(e) else { return };
    let way = if in_menu { Way::Menu } else if me.arcade.is_some() { Way::Arcade } else if me.desk.is_some() { Way::Desk } else if let Some(id) = me.play {
        if session.studio.things.get(&id).and_then(|t| keyboard(&t.key)).is_some_and(|k| k.2) { Way::Pads } else { Way::Keys }
    } else if me.close.is_some() {
        if matches!(me.grip, Grip::Cable(_)) { Way::Wire } else { Way::Close }
    } else {
        match me.grip { Grip::Carry(_) => Way::Carry, Grip::Cable(_) => Way::Cable, Grip::None => Way::Free, _ => Way::Knob }
    };
    let (more, sharp) = (map.pressed(p, G::LeftTrigger), map.pressed(p, G::LeftTrigger2));
    pad.more = more && way == Way::Free;
    let mut clicks = 0;
    for (role, _) in BUTTONS {
        // (Menus go by the real buttons, so no mapping can lock anybody out of them.)
        let b = if way == Way::Menu { role } else { map.physical(role) };
        if !p.just_pressed(b) {
            continue;
        }
        if way == Way::Menu {
            menu.turn += (role == G::RightTrigger) as i8 - (role == G::LeftTrigger) as i8;
        }
        let all = outs(role, way, more, sharp);
        for o in &all {
            send(o, true, &mut keys, &mut mouse);
            match o { Out::Wheel(n) => clicks += n, Out::Gear(n) => pad.gear += n, Out::Leave => pad.leave = true, _ => {} }
        }
        pad.down.push((e, b, all));
    }
    if clicks != 0 {
        *wheel = AccumulatedMouseScroll { unit: bevy::input::mouse::MouseScrollUnit::Line, delta: Vec2::new(0.0, clicks as f32) };
    }

    // Sticks.
    let tuning = Tuning { deadzone: settings.pad_dead, ..default() };
    let (a, b) = map.sticks(p);
    let (walk, look) = (stick::shape(a, tuning), stick::shape(b, tuning));
    pad.walk = if way == Way::Menu { Vec2::ZERO } else { walk };
    let push = [walk.y > 0.45, walk.y < -0.45, walk.x < -0.45, walk.x > 0.45];
    for (n, k) in WAYS.into_iter().enumerate() {
        let on = way == Way::Arcade && push[n];
        if on != pad.ways[n] {
            pad.ways[n] = on;
            send(&Out::Key(k), on, &mut keys, &mut mouse);
        }
    }
    let close = me.close.is_some() && !matches!(way, Way::Menu | Way::Desk | Way::Arcade);
    if close {
        me.free = false;
        pad.walk = Vec2::ZERO;
        // (Up and right both turn it up, whichever is pushed more.)
        pad.twist = if look.x.abs() > look.y.abs() { look.x } else { look.y };
        pad.fine = way == Way::Close && sharp;
        pad.flick = match pad.flicks.step([false; 4], b, dt) { Some(Direction::Up | Direction::Right) => 1, Some(_) => -1, None => 0 };
    } else if way != Way::Menu && way != Way::Desk {
        me.free = false;
        let turning = matches!(me.grip, Grip::Knob { .. } | Grip::Air { .. });
        // Slower over something small, and in a close look: easier to hit.
        let near = matches!(me.look, Some((_, Hit::Spot { spot: Spot::Param(_) | Spot::In(_) | Spot::Out(_), .. })));
        let speed = if turning { TURN } else { LOOK * settings.pad_look / settings.mouse.max(0.1) * if near { 0.5 } else { 1.0 } };
        let flip = if !turning && settings.pad_flip != settings.upside_down { -1.0 } else { 1.0 };
        motion.delta += Vec2::new(look.x, -look.y * flip) * speed * dt;
    }
    // (While playing, the D-pad is notes.)
    let digital = [G::DPadUp, G::DPadDown, G::DPadLeft, G::DPadRight].map(|b| p.pressed(b) && !(close && me.play.is_some()));
    let step = pad.repeat.step(digital, walk, dt);
    menu.step = step.filter(|_| way == Way::Menu);
    pad.hop = step.filter(|_| close);
}

const WAYS: [KeyCode; 4] = [KeyCode::KeyW, KeyCode::KeyS, KeyCode::KeyA, KeyCode::KeyD];

/// Which of `all` is next that way from `from`: the nearest, and rather straight on than aside.
pub fn next(from: Rect, all: impl Iterator<Item = (usize, Rect)>, way: Direction) -> Option<usize> {
    let gap = |a: (f32, f32), b: (f32, f32)| (b.0 - a.1).max(a.0 - b.1).max(0.0);
    all.filter_map(|(n, r)| {
        let d = r.center() - from.center();
        let (along, aside) = match way {
            Direction::Up => (-d.y, gap((from.min.x, from.max.x), (r.min.x, r.max.x))),
            Direction::Down => (d.y, gap((from.min.x, from.max.x), (r.min.x, r.max.x))),
            Direction::Left => (-d.x, gap((from.min.y, from.max.y), (r.min.y, r.max.y))),
            Direction::Right => (d.x, gap((from.min.y, from.max.y), (r.min.y, r.max.y))),
        };
        let off = match way { Direction::Up | Direction::Down => d.x.abs(), _ => d.y.abs() };
        (along > 4.0).then_some((n, along + aside * 4.0 + off * 0.1))
    })
    .min_by(|a, b| a.1.total_cmp(&b.1))
    .map(|b| b.0)
}

/// In a menu the pointer sits on one button after another; scrolling follows it.
#[allow(clippy::type_complexity)]
fn focus(
    mut pad: ResMut<Pad>, menu: Res<Menu>, mut mouse: ResMut<ButtonInput<MouseButton>>, buttons: Query<(Entity, &ComputedNode, &UiGlobalTransform, Option<&Slides>), With<Button>>, above: Query<&ChildOf>,
    mut rolls: Query<(&mut ScrollPosition, &ComputedNode, &UiGlobalTransform), With<Scrolls>>, fills: Query<(&Fill, &Node)>, mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    let pad = &mut *pad;
    if std::mem::take(&mut pad.sliding) {
        mouse.release(MouseButton::Left);
    }
    if !(pad.device.is_pad() || pad.keyed) || !menu.busy() || menu.page.is_none() {
        (pad.focus, pad.spot) = (None, None);
        return;
    }
    let Ok(mut window) = windows.single_mut() else { return };
    let all: Vec<(Entity, Rect, Option<Dial>)> = buttons.iter().filter(|b| b.1.size().min_element() > 1.0).map(|(e, n, at, s)| (e, Rect::from_center_size(at.translation, n.size()), s.map(|s| s.0))).collect();
    let inside = |e: Entity| above.iter_ancestors(e).any(|a| rolls.contains(a));
    let mut now = pad.focus.and_then(|f| all.iter().position(|a| a.0 == f));
    if now.is_none() {
        // The page is a new one: the nearest to where it was, or the first there is.
        let near = |to: Vec2, only: bool| all.iter().enumerate().filter(|(_, a)| !only || inside(a.0)).min_by(|a, b| (a.1.1.center() - to).length().total_cmp(&(b.1.1.center() - to).length())).map(|a| a.0);
        now = match pad.spot { Some(s) => near(s, false), None => rolls.iter().next().and_then(|r| near(r.2.translation - r.1.size() * 0.5, true)).or_else(|| near(Vec2::ZERO, false)) };
    }
    let Some(mut n) = now else { return };
    let share = |d: Dial| fills.iter().find(|f| f.0.0 == d).map_or(0.0, |f| if let Val::Percent(p) = f.1.width { p / 100.0 } else { 0.0 });
    let mut slid = None;
    if let Some(way) = menu.step {
        match (all[n].2, way) {
            (Some(d), Direction::Left | Direction::Right) => slid = Some((share(d) + if way == Direction::Right { 0.04 } else { -0.04 }).clamp(0.0, 1.0)),
            _ => {
                let from = all[n].1;
                n = next(from, all.iter().enumerate().filter(|(k, _)| *k != n).map(|(k, a)| (k, a.1)), way).unwrap_or(n);
            }
        }
    }
    let (e, r, dial) = all[n];
    pad.focus = Some(e);
    // Rolled into sight.
    if inside(e) && let Some((mut at, node, place)) = rolls.iter_mut().next() {
        let view = Rect::from_center_size(place.translation, node.size());
        let room = 14.0f32.min(view.height() * 0.1);
        let by = if r.max.y + room > view.max.y { r.max.y + room - view.max.y } else if r.min.y - room < view.min.y { r.min.y - room - view.min.y } else { 0.0 };
        let k = node.inverse_scale_factor();
        let most = (node.content_size().y - node.size().y).max(0.0) * k;
        let to = (at.0.y + by * k).clamp(0.0, most);
        if (to - at.0.y).abs() > 0.5 {
            at.0.y = to;
        }
    }
    let x = match dial { Some(d) => r.min.x + r.width() * slid.unwrap_or_else(|| share(d)).clamp(0.002, 0.998), None => r.center().x };
    let to = Vec2::new(x, r.center().y);
    pad.spot = Some(r.center());
    if window.physical_cursor_position().is_none_or(|c| c.distance(to) > 0.5) {
        window.set_physical_cursor_position(Some(DVec2::new(to.x as f64, to.y as f64)));
    }
    if slid.is_some() {
        mouse.press(MouseButton::Left);
        pad.sliding = true;
    }
}

/// What is plugged, pressed and put down is felt.
fn shake(pad: Res<Pad>, settings: Res<Settings>, mut sound: ResMut<Sound>, mut out: MessageWriter<GamepadRumbleRequest>) {
    let felt = std::mem::take(&mut sound.felt);
    if let (Device::Pad(e), true) = (pad.device, felt > 0.02) {
        rumble::pulse(&mut out, e, felt, settings.rumble, 0.09);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_needs_a_keyboard() {
        let ways = [(Way::Free, false), (Way::Free, true)];
        let all: Vec<Out> = BUTTONS.iter().flat_map(|b| ways.iter().flat_map(|w| outs(b.0, w.0, w.1, false))).collect();
        // (Walking is the stick; the pointer is for mice, and photos have a tripod.)
        let but = [KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD, KeyCode::Tab, KeyCode::F2];
        for (k, what) in KEYS.iter().filter(|k| !but.contains(&k.0)) {
            assert!(all.contains(&Out::Key(*k)), "{what} is on no button");
        }
        assert!(outs(G::East, Way::Close, false, false) == [Out::Leave] && outs(G::East, Way::Wire, false, false) == [Out::Leave]);
        for way in [Way::Menu, Way::Arcade, Way::Desk, Way::Keys, Way::Pads, Way::Close] {
            assert_eq!(outs(G::Start, way, false, false), [Out::Key(KeyCode::Escape)], "{way:?} cannot be left");
        }
        assert!(JOBS.iter().all(|j| BUTTONS.iter().any(|b| b.0 == j.0)));
    }

    #[test]
    fn a_key_given_another_job_swaps() {
        let mut s = Settings::default();
        set_key(&mut s, KeyCode::KeyE, KeyCode::KeyF);
        assert_eq!((key_of(&s, KeyCode::KeyE), key_of(&s, KeyCode::KeyF)), (KeyCode::KeyF, KeyCode::KeyE));
        set_key(&mut s, KeyCode::KeyE, KeyCode::KeyE);
        assert!(s.key_map.is_empty());
        set_key(&mut s, KeyCode::KeyE, KeyCode::KeyK);
        assert_eq!(key_of(&s, KeyCode::KeyF), KeyCode::KeyF);
        let mut pad = Pad::default();
        learn(&mut pad, &s);
        assert_eq!(pad.say("E: SIT   G: MOVE", false), "K: SIT   G: MOVE");
    }

    #[test]
    fn the_next_button_is_the_one_a_person_means() {
        let at = |x: f32, y: f32| Rect::from_center_size(Vec2::new(x, y), Vec2::new(80.0, 30.0));
        let all = [at(0.0, 0.0), at(100.0, 0.0), at(200.0, 0.0), at(0.0, 50.0), at(100.0, 50.0)];
        let go = |from: usize, way| next(all[from], all.iter().copied().enumerate().filter(|a| a.0 != from), way);
        assert_eq!(go(0, Direction::Right), Some(1));
        assert_eq!(go(1, Direction::Down), Some(4));
        assert_eq!(go(4, Direction::Up), Some(1));
        assert_eq!(go(0, Direction::Left), None);
        assert_eq!(go(2, Direction::Down), Some(4));
    }

    #[test]
    fn help_names_what_is_in_the_hands() {
        let mut pad = Pad::default();
        assert_eq!(pad.say("E: SIT   G: MOVE", false), "E: SIT   G: MOVE");
        pad.device = Device::Pad(Entity::PLACEHOLDER);
        assert_eq!(pad.say("E: SIT   G: MOVE", false), "X: SIT   LB + A: MOVE");
        pad.family = Family::PlayStation;
        assert_eq!(pad.say("DRAG: PULL IT OUT", false), "HOLD CROSS: PULL IT OUT");
    }
}
