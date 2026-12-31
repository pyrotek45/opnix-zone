//! This frame's hands. Every game walks, looks, pauses and talks the same way; the rest are the
//! game's own [`crate::game::Deed`]s, numbered on from [`Do::first`].

use crate::{
    game::{Deed, deed},
    save::Settings,
    shell::Shell,
};
use bevy::{
    input::{
        gamepad::{GamepadButton as G, GamepadRumbleRequest},
        mouse::AccumulatedMouseMotion,
    },
    prelude::*,
};
use oz_input::{
    actions::{Action, Hands},
    bind::Bind,
    device::{Device, keyboard_touched, pad_touched},
    nav::{Repeater, UiNav},
    pad::Family,
    rumble, stick,
};
use std::collections::HashMap;

/// An action, by number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Do(pub u8);

const fn key(k: KeyCode) -> Option<Bind> {
    Some(Bind::Key(k))
}

/// What every game has, on the keys most of them use.
pub static COMMON: [Deed; 7] = [
    Deed { id: "forward", title: "FORWARD", about: "", keys: [key(KeyCode::KeyW), key(KeyCode::ArrowUp)], pad: None },
    Deed { id: "back", title: "BACK", about: "", keys: [key(KeyCode::KeyS), key(KeyCode::ArrowDown)], pad: None },
    Deed { id: "left", title: "LEFT", about: "", keys: [key(KeyCode::KeyA), key(KeyCode::ArrowLeft)], pad: None },
    Deed { id: "right", title: "RIGHT", about: "", keys: [key(KeyCode::KeyD), key(KeyCode::ArrowRight)], pad: None },
    Deed { id: "pause", title: "PAUSE", about: "", keys: [key(KeyCode::Escape), key(KeyCode::KeyP)], pad: Some(G::Start) },
    Deed { id: "talk", title: "CHAT", about: "", keys: [key(KeyCode::KeyT), None], pad: Some(G::DPadUp) },
    Deed { id: "board", title: "WHO IS PLAYING", about: "", keys: [key(KeyCode::Tab), None], pad: Some(G::Select) },
];

impl Do {
    pub const FORWARD: Do = Do(0);
    pub const BACK: Do = Do(1);
    pub const LEFT: Do = Do(2);
    pub const RIGHT: Do = Do(3);
    pub const PAUSE: Do = Do(4);
    pub const TALK: Do = Do(5);
    pub const BOARD: Do = Do(6);

    /// The game's nth own action.
    pub const fn first(n: u8) -> Do {
        Do(COMMON.len() as u8 + n)
    }
}

/// (As many as fit in the masks below.)
const MOST: usize = 64;
static EVERY: [Do; MOST] = {
    let mut all = [Do(0); MOST];
    let mut i = 0;
    while i < MOST {
        all[i] = Do(i as u8);
        i += 1;
    }
    all
};

impl Action for Do {
    const ALL: &'static [Self] = &EVERY;
    fn id(self) -> &'static str {
        deed(self).map_or("-", |d| d.id)
    }
    fn title(self) -> &'static str {
        deed(self).map_or("", |d| d.title)
    }
    fn default_keys(self) -> [Option<Bind>; 2] {
        deed(self).map_or([None; 2], |d| d.keys)
    }
    fn default_pad(self) -> Option<GamepadButton> {
        deed(self).and_then(|d| d.pad)
    }
}

/// What the player does this frame. Nothing while a menu is open or something is typed.
#[derive(Resource, Default, Clone, Debug)]
pub struct Play {
    /// Right, forward: as long as the stick is pushed, at most 1.
    pub step: Vec2,
    /// Radians this frame: right, up.
    pub look: Vec2,
    /// The left and the right stick as they are pushed, for games that point with them.
    pub sticks: [Vec2; 2],
    held: u64,
    hit: u64,
    off: u64,
}

impl Play {
    /// What one pad does, or everything somebody has in their hands. `before` is what they did a
    /// frame ago, and `dt` how long that was.
    pub fn of(hands: Hands, settings: &Settings, before: &Play, dt: f32) -> Play {
        let map = &settings.controls;
        let (mut held, mut hit) = (0u64, 0u64);
        for action in Do::ALL.iter().filter(|a| deed(**a).is_some()) {
            held |= (map.pressed(*action, hands) as u64) << action.0;
            hit |= (map.just_pressed(*action, hands) as u64) << action.0;
        }
        let walk = Vec2::new(map.axis(Do::LEFT, Do::RIGHT, hands), map.axis(Do::BACK, Do::FORWARD, hands)).normalize_or_zero();
        let stick = push(hands.pads, settings, false);
        let right = push(hands.pads, settings, true);
        let look = right * Vec2::new(3.6 * settings.get("look_x"), 2.6 * settings.get("look_y") * if settings.on("look_flip") { -1.0 } else { 1.0 }) * dt;
        Play { step: if walk.length() > stick.length() { walk } else { stick }, look, sticks: [stick, right], held, hit, off: before.held & !held }
    }
    pub fn held(&self, action: Do) -> bool {
        self.held >> action.0 & 1 == 1
    }
    /// Pressed this frame.
    pub fn hit(&self, action: Do) -> bool {
        self.hit >> action.0 & 1 == 1
    }
    /// Let go this frame.
    pub fn off(&self, action: Do) -> bool {
        self.off >> action.0 & 1 == 1
    }
    /// For tests and bots.
    pub fn press(&mut self, action: Do) {
        self.held |= 1u64 << action.0;
        self.hit |= 1u64 << action.0;
    }
    pub fn hold(&mut self, action: Do) {
        self.held |= 1u64 << action.0;
    }
    /// It comes up again this frame.
    pub fn lift(&mut self, action: Do) {
        self.held &= !(1u64 << action.0);
        self.off |= 1u64 << action.0;
    }
}

/// Menu input this frame, and how to talk about buttons.
#[derive(Resource, Default)]
pub struct Menu {
    pub nav: UiNav,
    /// West and North on a pad (F and R on a keyboard).
    pub extra: bool,
    pub other: bool,
    pub start: bool,
    pub device: Device,
    pub family: Family,
    repeat: Repeater,
}

impl Menu {
    fn name(&self, pad: G, keys: &str) -> String {
        if self.device.is_pad() { self.family.label(pad).into() } else { keys.into() }
    }
    pub fn accept(&self) -> String {
        self.name(G::South, "ENTER")
    }
    pub fn back(&self) -> String {
        self.name(G::East, "ESC")
    }
    pub fn extra(&self) -> String {
        self.name(G::West, "F")
    }
    pub fn other(&self) -> String {
        self.name(G::North, "R")
    }
    pub fn turners(&self) -> (String, String) {
        (self.name(G::LeftTrigger, "Q"), self.name(G::RightTrigger, "E"))
    }
    /// What to press for this, on what is in hand.
    pub fn prompt(&self, settings: &Settings, action: Do) -> String {
        settings.controls.prompt(action, self.device, self.family)
    }
}

/// Pads that others hold who play on this same machine. They move nobody else, but every pad
/// still steers the menus. The game reads them with [`Play::of`].
#[derive(Resource, Default, Clone, Debug)]
pub struct Beside(pub Vec<Entity>);

/// Ask for a shake of the pad in hand: strength 0..1, seconds.
#[derive(Resource, Default)]
pub struct Shakes(pub Vec<(f32, f32)>);

fn tuning(settings: &Settings, look: bool) -> stick::Tuning {
    stick::Tuning { deadzone: settings.get(if look { "look_deadzone" } else { "move_deadzone" }), curve: if look { settings.get("look_curve") } else { 0.2 }, ..default() }
}

/// How far the left or the right stick is pushed, on whichever pad it is pushed the most.
fn push(pads: &[&Gamepad], settings: &Settings, right: bool) -> Vec2 {
    let t = tuning(settings, right);
    let right = right != settings.on("swap_sticks");
    pads.iter().map(|p| stick::shape(if right { p.right_stick() } else { p.left_stick() }, t)).max_by(|a, b| a.length().total_cmp(&b.length())).unwrap_or_default()
}

pub fn read(
    mut menu: ResMut<Menu>,
    mut play: ResMut<Play>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    pads: Query<(Entity, &Gamepad, Option<&Name>)>,
    settings: Res<Settings>,
    shell: Res<Shell>,
    beside: Option<Res<Beside>>,
    time: Res<Time<Real>>,
    mut families: Local<HashMap<Entity, Family>>,
) {
    use KeyCode as K;
    let touched = pads.iter().find(|(_, p, _)| pad_touched(p));
    menu.device = menu.device.update(keyboard_touched(&keys, &mouse, motion.delta), touched.map(|(e, ..)| e));
    if let Some((e, pad, name)) = touched {
        menu.family = *families.entry(e).or_insert_with(|| Family::of(pad, name.map(|n| n.as_str())));
    }
    let all: Vec<&Gamepad> = pads.iter().map(|(_, p, _)| p).collect();
    // Menus.
    let mut nav = UiNav::default();
    let digital = [(G::DPadUp, K::ArrowUp, K::KeyW), (G::DPadDown, K::ArrowDown, K::KeyS), (G::DPadLeft, K::ArrowLeft, K::KeyA), (G::DPadRight, K::ArrowRight, K::KeyD)].map(|(b, a, w)| all.iter().any(|p| p.pressed(b)) || keys.any_pressed([a, w]));
    if let Some(direction) = menu.repeat.step(digital, push(&all, &settings, false), time.delta_secs()) {
        nav.press(direction);
    }
    let just = |b: G| all.iter().any(|p| p.just_pressed(b));
    nav.accept = just(G::South) || keys.any_just_pressed([K::Enter, K::Space, K::NumpadEnter]);
    nav.back = just(G::East) || keys.any_just_pressed([K::Escape, K::Backspace]);
    nav.tab_prev = just(G::LeftTrigger) || keys.any_just_pressed([K::KeyQ, K::PageUp]);
    nav.tab_next = just(G::RightTrigger) || keys.any_just_pressed([K::KeyE, K::PageDown]);
    menu.extra = just(G::West) || keys.just_pressed(K::KeyF);
    menu.other = just(G::North) || keys.just_pressed(K::KeyR);
    menu.start = just(G::Start);
    menu.nav = nav;
    // Playing.
    if shell.busy() {
        *play = Play { off: play.held, ..default() };
        return;
    }
    let mine: Vec<&Gamepad> = pads.iter().filter(|(e, ..)| beside.as_ref().is_none_or(|b| !b.0.contains(e))).map(|(_, p, _)| p).collect();
    let mut now = Play::of(Hands { keys: Some((&keys, &mouse)), pads: &mine }, &settings, &play, time.delta_secs());
    now.look += motion.delta * Vec2::new(0.0022, if settings.on("mouse_flip") { 0.0022 } else { -0.0022 }) * settings.get("mouse_speed");
    *play = now;
}

pub fn shake(mut shakes: ResMut<Shakes>, menu: Res<Menu>, settings: Res<Settings>, mut out: MessageWriter<GamepadRumbleRequest>) {
    for (strength, seconds) in shakes.0.drain(..) {
        if let Device::Pad(pad) = menu.device {
            rumble::pulse(&mut out, pad, strength, settings.get("rumble"), seconds);
        }
    }
}
