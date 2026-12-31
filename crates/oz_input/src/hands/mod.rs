//! All the devices, gathered once a frame into one resource. HUSH runs on this.
//!
//! A game on this never reads a device itself. [`InputPlugin`] gathers every keyboard, mouse and
//! pad into one [`Devices`] resource at the start of the frame, and games ask that for
//! what they need, usually through an [`ActionMap`] the player can rebind.
//!
//! What it takes care of, so that no game has to:
//!
//! * **Sticks** ([`stick`]): a round deadzone at the centre and another at the rim (worn
//!   sticks never reach 100%), a response curve, and a turn boost for a stick held at the edge.
//! * **Triggers** fire at a third of their travel, not three quarters.
//! * **Presses** ([`press`]): remembered for a moment, so a button pressed slightly early
//!   still counts; taps and holds told apart.
//! * **Prompts** ([`device`]): which device is really in use (a nudged mouse or a drifting
//!   stick does not flip them) and what its buttons are called - A on an Xbox pad is CROSS
//!   on a PlayStation one.
//! * **Menus** ([`nav`]): D-pad, stick and arrow keys as one, repeating while held.
//! * **Rebinding** ([`map`]) for keyboard and mouse and for the pad, saved as text.
//! * **Rumble** ([`rumble`]): one place that mixes it, so a small tick never cuts off a big hit.
//! * **Losing the window** lets go of everything: no key stays stuck down.

pub mod bind;
pub mod device;
pub mod map;
pub mod nav;
pub mod press;
pub mod rumble;
pub mod stick;

pub use bind::Bind;
pub use device::{Device, PadFamily};
pub use map::{Action, ActionMap};
pub use nav::{Direction, Nav};
pub use press::Press;
pub use rumble::Rumble;
pub use stick::{Curve, LookStick, shape};

use bevy::{
    input::{
        InputSystems,
        gamepad::{AxisSettings, ButtonSettings, GamepadSettings},
        mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit},
    },
    platform::collections::HashSet,
    prelude::*,
    window::WindowFocused,
};

/// Trigger travel that counts as pressed, and the travel it must drop back under.
pub const TRIGGER_ON: f32 = 0.33;
pub const TRIGGER_OFF: f32 = 0.22;

/// Everything every device is doing this frame.
#[derive(Resource, Default, Debug, Clone)]
pub struct Devices {
    down: HashSet<Bind>,
    hit: HashSet<Bind>,
    up: HashSet<Bind>,
    /// Raw sticks, the furthest-pushed of all pads. Shape them with [`shape`] or [`LookStick`].
    pub left: Vec2,
    pub right: Vec2,
    /// Mouse movement this frame, in counts.
    pub mouse: Vec2,
    /// Wheel movement this frame: +1 up, -1 down.
    pub scroll: f32,
    /// How far each trigger is pulled, 0..1.
    pub triggers: [f32; 2],
    /// The device the player is using, and the kind of pad if it is one.
    pub device: Device,
    pub family: PadFamily,
    /// The pad in use, for rumble.
    pub pad: Option<Entity>,
    /// Menu navigation, valid for this frame.
    pub nav: Nav,
}

impl Devices {
    pub fn down(&self, bind: Bind) -> bool {
        self.down.contains(&bind)
    }

    /// Went down this frame.
    pub fn hit(&self, bind: Bind) -> bool {
        self.hit.contains(&bind)
    }

    /// Was let go this frame.
    pub fn up(&self, bind: Bind) -> bool {
        self.up.contains(&bind)
    }

    pub fn key(&self, key: KeyCode) -> bool {
        self.hit(Bind::Key(key))
    }

    pub fn is_pad(&self) -> bool {
        self.device == Device::Pad
    }

    /// The first thing pressed this frame on keyboard or mouse, or on a pad: for rebinding.
    pub fn first_hit(&self, pad: bool) -> Option<Bind> {
        // One without a name could not be written down.
        self.hit.iter().copied().find(|bind| bind.is_pad() == pad && bind.name() != "?")
    }

    pub fn anything_down(&self) -> bool {
        !self.down.is_empty()
    }

    /// What to call a binding on screen: pad buttons by the name on the pad in hand.
    pub fn label(&self, bind: Bind) -> String {
        bind.label(self.family)
    }

    /// Fakes a press, for tests and demo runs.
    pub fn press(&mut self, bind: Bind) {
        if self.down.insert(bind) {
            self.hit.insert(bind);
        }
    }

    /// Goes on holding what was pressed in an earlier frame.
    pub fn hold(&mut self, bind: Bind) {
        self.down.insert(bind);
    }

    pub fn release(&mut self, bind: Bind) {
        if self.down.remove(&bind) {
            self.up.insert(bind);
        }
    }

    /// Lets go of everything at once.
    pub fn let_go(&mut self) {
        self.up = std::mem::take(&mut self.down);
        self.hit.clear();
        (self.left, self.right, self.mouse, self.scroll) = (Vec2::ZERO, Vec2::ZERO, Vec2::ZERO, 0.0);
        self.triggers = [0.0; 2];
        self.nav = Nav::default();
    }
}

/// The system set that fills [`Devices`], in `PreUpdate`.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct GatherInput;

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Devices>()
            .init_resource::<Rumble>()
            .add_message::<WindowFocused>()
            .add_systems(PreUpdate, (tune_pads, gather).chain().in_set(GatherInput).after(InputSystems))
            .add_systems(Last, rumble::play);
    }
}

/// Bevy cuts a square out of every stick's middle and asks for a deep trigger pull. The
/// round deadzones here do the first job better, and the second makes a sword feel late.
fn tune_pads(mut pads: Query<&mut GamepadSettings, Added<GamepadSettings>>) {
    for mut settings in &mut pads {
        if let Ok(button) = ButtonSettings::new(TRIGGER_ON, TRIGGER_OFF) {
            settings.default_button_settings = button;
        }
        if let Ok(axis) = AxisSettings::new(-1.0, 0.0, 0.0, 1.0, 0.004) {
            settings.default_axis_settings = axis;
        }
    }
}

#[derive(Default)]
struct Memory {
    /// What the wheel has turned that is not yet a notch.
    wheel: f32,
    nav: nav::Repeat,
    who: device::Watch,
    muted: HashSet<Bind>,
    echo: Echo,
}

/// Pixels a trackpad says for what a wheel would call one notch.
const PIXELS_A_NOTCH: f32 = 40.0;
/// Seconds after a pad button in which a key or a click is taken for the same finger.
const SAME_FINGER: f32 = 0.15;
/// Frames a key or a click waits, while a pad is in hand, to see whether a pad button follows.
const TRIAL: u8 = 2;

/// Launchers such as Steam can make a pad press keys and mouse buttons as well as its own:
/// one pull of a trigger is then also a click, and does two things at once. While a pad is
/// in hand, what comes with its buttons is not listened to.
#[derive(Default)]
struct Echo {
    since_pad: f32,
    since_busy: f32,
    waiting: Vec<(Bind, u8)>,
}

impl Echo {
    #[allow(clippy::too_many_arguments)]
    /// Takes the echoes out of what is down and what was pressed, and adds them to `muted`.
    fn hush(&mut self, before: &HashSet<Bind>, down: &mut HashSet<Bind>, quick: &mut HashSet<Bind>, muted: &mut HashSet<Bind>, pad: &PadNow, in_hand: bool, dt: f32) {
        self.since_pad = if pad.pressed { 0.0 } else { self.since_pad + dt };
        let same = self.since_pad < SAME_FINGER;
        let walks = |b: &Bind| matches!(b, Bind::Key(KeyCode::ArrowUp | KeyCode::ArrowDown | KeyCode::ArrowLeft | KeyCode::ArrowRight | KeyCode::KeyW | KeyCode::KeyA | KeyCode::KeyS | KeyCode::KeyD));
        let echo = |b: &Bind| same || pad.trigger && matches!(b, Bind::Mouse(_)) || pad.stick && walks(b);
        let fresh: Vec<Bind> = down.difference(before).chain(quick.iter()).copied().filter(|b| !b.is_pad() && !muted.contains(b) && !self.waiting.iter().any(|w| w.0 == *b)).collect();
        for b in fresh {
            if echo(&b) && (in_hand || pad.pressed) {
                muted.insert(b);
            } else if in_hand && !self.waiting.iter().any(|w| w.0 == b) {
                self.waiting.push((b, TRIAL));
            }
        }
        self.waiting.retain_mut(|(b, left)| {
            if echo(b) {
                muted.insert(*b);
                return false;
            }
            *left -= 1;
            if *left == 0 {
                // Nothing came with it: it was really pressed.
                quick.insert(*b);
                return false;
            }
            down.remove(b);
            quick.remove(b);
            true
        });
    }
}

/// What the pad in hand is doing.
#[derive(Default)]
struct PadNow {
    pressed: bool,
    trigger: bool,
    stick: bool,
}

#[allow(clippy::too_many_arguments)]
fn gather(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    pads: Query<(Entity, &Gamepad, Option<&Name>)>,
    mut focus: MessageReader<WindowFocused>,
    mut devices: ResMut<Devices>,
    mut memory: Local<Memory>,
) {
    let lost = focus.read().any(|event| !event.focused);
    if lost {
        // Whatever was held stays dead until it is really let go and pressed again.
        let held: Vec<Bind> = devices.down.iter().copied().collect();
        memory.muted.extend(held);
        devices.let_go();
        return;
    }
    let d = &mut *devices;
    let mut down: HashSet<Bind> = keys.get_pressed().map(|k| Bind::Key(*k)).chain(mouse.get_pressed().map(|b| Bind::Mouse(*b))).collect();
    // A tap that began and ended between two frames still counts as a press.
    let mut quick: HashSet<Bind> = keys.get_just_pressed().map(|k| Bind::Key(*k)).chain(mouse.get_just_pressed().map(|b| Bind::Mouse(*b))).collect();
    (d.left, d.right, d.triggers) = (Vec2::ZERO, Vec2::ZERO, [0.0; 2]);
    let mut pad_used = None;
    let mut now = PadNow::default();
    // One pad at a time. The same pad can be there twice, once as itself and once as what a
    // launcher makes of it, and the two do not agree about which button is which.
    let busy = |pad: &Gamepad| pad.get_pressed().next().is_some() || pad.get_just_pressed().next().is_some() || pad.left_stick().length().max(pad.right_stick().length()) > device::STICK_WAKES;
    let kept = d.pad.filter(|e| pads.get(*e).is_ok_and(|(_, pad, _)| busy(pad)) || pads.contains(*e) && memory.echo.since_busy < 1.0);
    let hand = kept.or_else(|| pads.iter().find(|(_, pad, _)| busy(pad)).map(|(e, ..)| e)).or(d.pad.filter(|e| pads.contains(*e))).or_else(|| pads.iter().next().map(|(e, ..)| e));
    memory.echo.since_busy += time.delta_secs();
    if let Some((entity, pad, name)) = hand.and_then(|e| pads.get(e).ok()) {
        if busy(pad) {
            memory.echo.since_busy = 0.0;
        }
        down.extend(pad.get_pressed().map(|b| Bind::Pad(*b)));
        quick.extend(pad.get_just_pressed().map(|b| Bind::Pad(*b)));
        (d.left, d.right) = (pad.left_stick(), pad.right_stick());
        d.triggers = [GamepadButton::LeftTrigger2, GamepadButton::RightTrigger2].map(|b| pad.get(b).unwrap_or(0.0));
        let moved = d.left.length().max(d.right.length());
        let fresh = pad.get_just_pressed().next().is_some() || pad.get_pressed().any(|b| !d.down.contains(&Bind::Pad(*b)));
        now = PadNow { pressed: fresh, trigger: d.triggers.iter().any(|t| *t > 0.05), stick: moved > 0.15 };
        if now.pressed || moved > device::STICK_WAKES {
            pad_used = Some((entity, PadFamily::of(pad.vendor_id(), name.map_or("", |n| n.as_str()))));
        }
    }
    d.pad = hand;
    if d.pad.is_none() {
        d.device = Device::Keyboard;
    }
    let memory = &mut *memory;
    memory.echo.hush(&d.down, &mut down, &mut quick, &mut memory.muted, &now, d.device == Device::Pad, time.delta_secs());
    if !memory.muted.is_empty() {
        memory.muted.retain(|bind| down.contains(bind));
        down.retain(|bind| !memory.muted.contains(bind));
        quick.retain(|bind| !memory.muted.contains(bind));
    }
    let typed = quick.iter().any(|b| !b.is_pad());
    let gone: HashSet<Bind> = d.down.difference(&down).copied().chain(quick.difference(&down).copied()).collect();
    d.hit = down.difference(&d.down).copied().chain(quick).collect();
    d.up = gone;
    d.down = down;
    // The same goes for a stick that also moves the pointer, or turns the wheel.
    let still = d.device == Device::Pad && now.stick;
    d.mouse = if still { Vec2::ZERO } else { motion.delta };
    // A fine wheel, or two fingers on a pad, say many small things: only whole notches count.
    let turned = scroll.delta.y / if scroll.unit == MouseScrollUnit::Pixel { PIXELS_A_NOTCH } else { 1.0 };
    if still || memory.wheel * turned < 0.0 {
        memory.wheel = 0.0;
    }
    memory.wheel += if still { 0.0 } else { turned };
    d.scroll = memory.wheel.trunc();
    memory.wheel -= d.scroll;
    if let Some((entity, family)) = pad_used {
        d.pad = Some(entity);
        d.family = family;
    }
    d.device = memory.who.judge(d.device, typed || d.scroll != 0.0, d.mouse, pad_used.is_some(), time.delta_secs());
    d.nav = memory.nav.step(d, time.delta_secs());
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::input::InputPlugin as BevyInput;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, BevyInput, InputPlugin));
        app
    }

    #[test]
    fn a_key_is_hit_once_then_held_then_let_go() {
        let mut app = app();
        let jump = Bind::Key(KeyCode::Space);
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Space);
        app.update();
        let read = |app: &App| {
            let d = app.world().resource::<Devices>();
            (d.hit(jump), d.down(jump), d.up(jump))
        };
        assert_eq!(read(&app), (true, true, false));
        app.update();
        assert_eq!(read(&app), (false, true, false));
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(KeyCode::Space);
        app.update();
        assert_eq!(read(&app), (false, false, true));
    }

    fn pad_press(app: &mut App, pad: Entity, button: GamepadButton, on: bool) {
        let mut pads = app.world_mut().query::<&mut Gamepad>();
        let mut pad = pads.get_mut(app.world_mut(), pad).expect("it is there");
        if on { pad.digital_mut().press(button) } else { pad.digital_mut().release(button) }
    }

    fn hits(app: &App) -> Vec<Bind> {
        let mut all: Vec<Bind> = app.world().resource::<Devices>().hit.iter().copied().collect();
        all.sort_by_key(|b| b.name());
        all
    }

    /// Steam's desktop layout makes a trigger click the mouse, before or after its own button.
    #[test]
    fn a_trigger_that_also_clicks_does_one_thing() {
        let click = Bind::Mouse(MouseButton::Right);
        let pull = Bind::Pad(GamepadButton::LeftTrigger2);
        for early in [-1i32, 0, 1] {
            let mut app = app();
            let pad = app.world_mut().spawn(Gamepad::default()).id();
            pad_press(&mut app, pad, GamepadButton::South, true);
            app.update();
            pad_press(&mut app, pad, GamepadButton::South, false);
            app.world_mut().resource_mut::<Devices>().hit.clear();
            app.world_mut().get_mut::<Gamepad>(pad).expect("a pad").digital_mut().clear();
            // Long enough that the first press has nothing to do with it.
            app.world_mut().resource_mut::<Time<Real>>().advance_by(std::time::Duration::from_secs(1));
            app.update();
            let mut seen = Vec::new();
            for frame in 0..6 {
                if frame == 2 {
                    pad_press(&mut app, pad, GamepadButton::LeftTrigger2, true);
                }
                if frame == 2 + early {
                    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Right);
                }
                app.update();
                app.world_mut().get_mut::<Gamepad>(pad).expect("a pad").digital_mut().clear();
                seen.extend(hits(&app));
                assert!(!app.world().resource::<Devices>().down(click), "a click came through, {early}");
            }
            assert_eq!(seen, vec![pull], "{early}");
        }
    }

    #[test]
    fn someone_who_puts_the_pad_down_can_click() {
        let mut app = app();
        let pad = app.world_mut().spawn(Gamepad::default()).id();
        pad_press(&mut app, pad, GamepadButton::South, true);
        app.update();
        pad_press(&mut app, pad, GamepadButton::South, false);
        app.world_mut().get_mut::<Gamepad>(pad).expect("a pad").digital_mut().clear();
        std::thread::sleep(std::time::Duration::from_millis(200));
        app.update();
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
        let mut seen = Vec::new();
        for _ in 0..4 {
            app.update();
            seen.extend(hits(&app));
        }
        assert_eq!(seen, vec![Bind::Mouse(MouseButton::Left)]);
        assert!(app.world().resource::<Devices>().down(Bind::Mouse(MouseButton::Left)) && !app.world().resource::<Devices>().is_pad());
    }

    #[test]
    fn the_same_pad_twice_is_one_pad() {
        let mut app = app();
        let (a, b) = (app.world_mut().spawn(Gamepad::default()).id(), app.world_mut().spawn(Gamepad::default()).id());
        pad_press(&mut app, a, GamepadButton::LeftTrigger2, true);
        pad_press(&mut app, b, GamepadButton::LeftTrigger, true);
        app.update();
        assert_eq!(hits(&app).len(), 1);
    }

    #[test]
    fn losing_the_window_lets_go_of_everything() {
        let mut d = Devices { left: Vec2::X, ..default() };
        d.press(Bind::Key(KeyCode::KeyW));
        d.let_go();
        assert!(!d.anything_down() && d.left == Vec2::ZERO && d.up(Bind::Key(KeyCode::KeyW)));
    }
}
