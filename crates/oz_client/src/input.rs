//! Device input. Keyboard, mouse and gamepad all feed one [`Controls`]
//! resource; nothing else in the client reads devices directly, so rebinding
//! or adding a device only ever touches this file.
//!
//! | Action          | Keyboard / mouse        | Gamepad                     |
//! |-----------------|-------------------------|-----------------------------|
//! | Move / look     | WASD / mouse            | left / right stick          |
//! | Fire / aim      | LMB / RMB               | RT / LT                     |
//! | Reload / use    | R / F                   | X                           |
//! | Jump / vault    | Space                   | A                           |
//! | Sprint          | Shift                   | click left stick            |
//! | Crouch / prone  | C tap / C hold, Z       | B tap / B hold              |
//! | Stabilize scope | Shift while scoped      | click left stick while scoped |
//! | Melee           | E                       | click right stick           |
//! | Weapons         | 1-9, wheel              | Y                           |
//! | Take / leave cover | Q (near a wall)      | LB                          |
//! | Gear            | hold G to cook, release to throw, R puts the pin back | hold RB |
//! | Killstreak      | 8                       | D-pad right                 |
//! | Inspect weapon  | I                       | D-pad up                    |
//! | Class / scores  | L / hold Tab            | D-pad down / hold Back      |
//! | Chat / spectate | T / V                   | -                           |
//! | Pause / back    | Esc                     | Start / B                   |
//! | Menus           | arrows or WASD, Enter or Space, Q / E for tabs, mouse (right button goes back) | D-pad or stick, A, B, LB / RB for tabs |
//! | How to play     | F1                      | pause menu                  |
//!
//! Everything can be changed in SETTINGS > CONTROLS (see `bindings`). The table lists an Xbox
//! pad as it comes; `oz_input` remaps buttons and names them for the pad in use.

use crate::{ClientSet, bindings::Action, settings::Settings, ui::Screen};
use oz_input::{device::{self, Device}, nav::Repeater, pad::{Family, Names}, rumble, stick::deadzone as stick_with};
use bevy::{
    input::{
        gamepad::GamepadRumbleRequest,
        mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    },
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use oz_core::arsenal::resolve;
use oz_sim::prelude::*;

pub use oz_input::nav::UiNav;

#[derive(Resource, Clone, Debug, Default)]
pub struct Controls {
    pub movement: Vec2,
    /// Yaw / pitch change for this frame, in radians.
    pub look: Vec2,
    pub fire: bool,
    pub fire_pressed: bool,
    pub aim: bool,
    pub aim_pressed: bool,
    pub zoom_pressed: bool,
    pub reload: bool,
    pub reload_pressed: bool,
    pub jump: bool,
    pub jump_pressed: bool,
    pub sprint: bool,
    pub sprint_pressed: bool,
    /// Crouch button (C / pad B) held: tap and hold mean different things (see `drive_player`).
    pub crouch_held: bool,
    /// Gun-butt strike this frame.
    pub melee: bool,
    /// Take-cover button held.
    pub cover_held: bool,
    /// Screw the suppressor on or off (tap D-pad up / U).
    pub suppressor: bool,
    /// Switch the flashlight (D-pad down / H).
    pub flashlight: bool,
    pub use_target: crate::use_action::UseTarget,
    pub give_up: bool,
    pub give_up_progress: f32,
    pub interact: bool,
    /// Use held down (planting or defusing a bomb).
    pub interact_held: bool,
    /// Toggle crouch this frame.
    pub crouch: bool,
    /// Toggle prone this frame.
    pub prone: bool,
    /// Throw / use equipment (held).
    pub gear: bool,
    pub inspect: bool,
    /// Open the field menu (Battlefield: build, buy, map).
    pub field: bool,
    /// Open the loadout screen (versus modes).
    pub loadout: bool,
    /// Show the scoreboard (held).
    pub scoreboard: bool,
    /// Open text chat.
    pub chat: bool,
    /// Take or leave cover this frame.
    pub cover: bool,
    /// Call in a killstreak reward this frame.
    pub killstreak: bool,
    pub comms_pressed: bool,
    pub comms_held: bool,
    pub weapon_step: i32,
    pub weapon_slot: Option<u8>,
    pub pause: bool,
    /// What a builder in Forge presses (see `forge`); everything about guns is off meanwhile.
    pub forge: crate::forge::ForgeKeys,
    pub ui: UiNav,
    /// The most recently used device, so prompts can show the right button names.
    pub gamepad: bool,
    gamepad_entity: Option<Entity>,
    pad_names: Names,
}

impl Controls {
    /// What the button doing the job of `role` is called on the pad in the player's hands,
    /// remapping included. Prompts always go through this.
    pub fn pad(&self, role: GamepadButton) -> String {
        self.pad_names.label(role).into()
    }

    /// The same for menus, which no remapping touches.
    pub fn menu_pad(&self, button: GamepadButton) -> &'static str {
        self.pad_names.family.label(button)
    }
}

/// Label for the system that fills [`Controls`]; UI systems run after it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReadDevices;

/// Label for the system that turns controls into the local `PlayerInput`.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct DrivePlayer;

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Controls>()
            .init_resource::<crate::use_action::UseContext>()
            .add_systems(OnExit(MatchPhase::Active), |mut context: ResMut<crate::use_action::UseContext>| *context = default())
            .add_systems(Update, crate::use_action::find.before(ReadDevices).in_set(ClientSet::Input).run_if(in_state(MatchPhase::Active)))
            .init_resource::<Steady>()
            .add_systems(Update, (read_devices.in_set(ReadDevices), grab_cursor, drive_player.in_set(DrivePlayer).run_if(in_state(MatchPhase::Active))).chain().in_set(ClientSet::Input))
            .add_systems(Update, shake_pad.in_set(ClientSet::Present).run_if(in_state(MatchPhase::Active)));
    }
}

#[allow(clippy::too_many_arguments)]
fn read_devices(
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    gamepads: Query<(Entity, &Gamepad, Option<&Name>)>,
    screen: Res<Screen>,
    content: Option<Res<Content>>,
    (local, builder, rules): (Query<(&Health, &Arsenal), With<LocalPlayer>>, Query<&Player, With<LocalPlayer>>, Option<Res<Rules>>),
    mut controls: ResMut<Controls>,
    mut pad_nav: Local<Repeater>,
    mut dpad_down: Local<f32>,
    mut aiming_latch: Local<bool>,
    (mut pad_x, mut key_use, context, mut slide): (Local<crate::use_action::UsePress>, Local<crate::use_action::UsePress>, Res<crate::use_action::UseContext>, Local<f32>),
) {
    let was_gamepad = controls.gamepad;
    let mut c = Controls { gamepad: was_gamepad, gamepad_entity: controls.gamepad_entity, pad_names: controls.pad_names, ..default() };
    let remap = settings.pad;
    c.pad_names.remap = remap;
    let tap = |code| keys.just_pressed(code);

    // Keyboard and mouse, through the player's bindings.
    let binds = &settings.bindings;
    let down = |action| binds.get(action).pressed(&keys, &mouse);
    let hit = |action| binds.get(action).just_pressed(&keys, &mouse);
    c.movement = Vec2::new((down(Action::Right) as i8 - down(Action::Left) as i8) as f32, (down(Action::Forward) as i8 - down(Action::Back) as i8) as f32);
    let physically_aiming = down(Action::Aim);
    if settings.toggle_aim && *screen == Screen::None && local.single().is_ok_and(|(health, _)| health.alive()) {
        if hit(Action::Aim) || gamepads.iter().any(|(_, pad, _)| remap.just_pressed(pad, GamepadButton::LeftTrigger2)) {
            *aiming_latch = !*aiming_latch;
        }
    } else {
        *aiming_latch = false;
    }
    let mouse_aiming = if settings.toggle_aim { *aiming_latch } else { physically_aiming };
    let ads_scale = if mouse_aiming { settings.ads_sensitivity } else { 1.0 };
    let forging = rules.is_some_and(|rules| rules.forging) && *screen == Screen::None;
    let mut forge = crate::forge::ForgeKeys {
        take: hit(Action::Fire),
        drop: hit(Action::Aim),
        props: hit(Action::Interact) || tap(KeyCode::Tab),
        copy: hit(Action::Reload),
        delete: hit(Action::Gear) || tap(KeyCode::Delete),
        turn: hit(Action::Melee) as i8 - hit(Action::Cover) as i8,
        reach: (scroll.delta.y > 0.0) as i8 - (scroll.delta.y < 0.0) as i8,
        mark: hit(Action::ScopeZoom),
        undo: tap(KeyCode::KeyZ),
        redo: tap(KeyCode::KeyY),
        walk: tap(KeyCode::KeyV),
    };
    c.look = motion.delta * 0.0022 * settings.sensitivity * ads_scale;
    c.fire = down(Action::Fire);
    c.fire_pressed = hit(Action::Fire);
    c.aim = mouse_aiming;
    c.aim_pressed = hit(Action::Aim);
    c.zoom_pressed = hit(Action::ScopeZoom);
    c.reload = down(Action::Reload);
    c.reload_pressed = hit(Action::Reload);
    c.jump = down(Action::Jump);
    c.jump_pressed = hit(Action::Jump);
    c.sprint = down(Action::Sprint);
    c.sprint_pressed = hit(Action::Sprint);
    c.crouch_held = down(Action::Crouch);
    c.melee = hit(Action::Melee);
    c.cover_held = down(Action::Cover);
    c.suppressor = hit(Action::Suppressor);
    c.flashlight = hit(Action::Flashlight);

    c.crouch = hit(Action::Crouch);
    c.prone = hit(Action::Prone);
    c.gear = down(Action::Gear);
    c.inspect = hit(Action::Inspect);
    c.field = hit(Action::Field);
    c.loadout = hit(Action::Loadout);
    c.scoreboard = down(Action::Scoreboard);
    c.chat = hit(Action::Chat);
    c.cover = hit(Action::Cover);
    c.killstreak = hit(Action::Killstreak);
    c.comms_pressed = hit(Action::TeamComms);
    c.comms_held = down(Action::TeamComms);
    c.pause = tap(KeyCode::Escape);
    c.weapon_step = if scroll.delta.y > 0.0 {
        -1
    } else if scroll.delta.y < 0.0 {
        1
    } else {
        0
    };
    let digits = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6, KeyCode::Digit7, KeyCode::Digit8, KeyCode::Digit9];
    c.weapon_slot = digits.iter().position(|code| tap(*code)).map(|i| i as u8);
    // In the menus WASD, Space, Q / E and Backspace work like the arrows, Enter, the tab keys
    // and Escape, except where you are typing.
    let in_menu = !matches!(*screen, Screen::None | Screen::Comms | Screen::Theater);
    let letters = in_menu && !matches!(*screen, Screen::Name | Screen::Chat | Screen::Join);
    let either = |key, letter| tap(key) || letters && tap(letter);
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    c.ui = UiNav {
        up: either(KeyCode::ArrowUp, KeyCode::KeyW),
        down: either(KeyCode::ArrowDown, KeyCode::KeyS),
        left: either(KeyCode::ArrowLeft, KeyCode::KeyA),
        right: either(KeyCode::ArrowRight, KeyCode::KeyD),
        accept: either(KeyCode::Enter, KeyCode::Space) || tap(KeyCode::NumpadEnter),
        back: either(KeyCode::Escape, KeyCode::Backspace),
        tab_prev: either(KeyCode::PageUp, KeyCode::KeyQ) || tap(KeyCode::Tab) && shift,
        tab_next: either(KeyCode::PageDown, KeyCode::KeyE) || tap(KeyCode::Tab) && !shift,
        alt: in_menu && mouse.just_pressed(MouseButton::Right),
    };
    // Which device is in hand (a drifting stick or a nudged mouse does not count).
    let touched = gamepads.iter().find(|(_, pad, _)| device::pad_touched(pad));
    let before = match (was_gamepad, c.gamepad_entity) {
        (true, Some(pad)) => Device::Pad(pad),
        _ => Device::Keyboard,
    };
    let now = before.update(device::keyboard_touched(&keys, &mouse, motion.delta), touched.map(|(entity, ..)| entity));
    c.gamepad = now.is_pad();
    if let (Device::Pad(entity), Some((_, pad, name))) = (now, touched) {
        c.gamepad_entity = Some(entity);
        c.pad_names.family = Family::of(pad, name.map(Name::as_str));
        crate::ui::PAD_FAMILY.store(c.pad_names.family as u8, std::sync::atomic::Ordering::Relaxed);
    }

    // Gamepads: every connected pad contributes.
    let mut dpad = [false; 4];
    let mut nav_stick = Vec2::ZERO;
    let (mut x_held, mut x_pressed) = (false, false);
    for (_, pad, _) in &gamepads {
        // Movement starts at the lightest touch; the look stick keeps a small deadzone
        // against drift.
        let raw_stick = pad.left_stick();
        let (move_stick, look_stick) = remap.sticks(pad);
        let left = stick_with(move_stick, settings.move_deadzone);
        let right = stick_with(look_stick, settings.look_deadzone);
        // Gameplay goes through the player's remapping; menus (below) read the pad as it is.
        let held = |button| remap.pressed(pad, button);
        let hit = |button| remap.just_pressed(pad, button);
        if left.length() > c.movement.length() {
            c.movement = left;
        }
        let aiming = if settings.toggle_aim { *aiming_latch } else { held(GamepadButton::LeftTrigger2) };
        // Response: dynamic (finer than squared near the centre, the same full speed at the
        // edge, steeper on the way) or the plain squared ramp; slower aiming down sights.
        let r = right.length();
        // (The stick's own length already scales `right`, so standard ends up squared.)
        let response = if settings.dynamic_curve { 0.6 * r + 0.4 * r * r * r } else { r };
        let turn = right * response * 3.4 * settings.sensitivity * if aiming { 0.45 * settings.ads_sensitivity } else { 1.0 } * time.delta_secs();
        c.look += Vec2::new(turn.x, -turn.y);
        c.fire |= held(GamepadButton::RightTrigger2);
        c.fire_pressed |= hit(GamepadButton::RightTrigger2);
        c.aim |= aiming;
        c.aim_pressed |= hit(GamepadButton::LeftTrigger2);
        x_held |= held(GamepadButton::West);
        x_pressed |= hit(GamepadButton::West);
        c.jump |= held(GamepadButton::South);
        c.jump_pressed |= hit(GamepadButton::South);
        c.sprint |= held(GamepadButton::LeftThumb);
        c.sprint_pressed |= hit(GamepadButton::LeftThumb);
        c.gear |= held(GamepadButton::RightTrigger);
        c.cover |= hit(GamepadButton::LeftTrigger);
        c.cover_held |= held(GamepadButton::LeftTrigger);
        c.melee |= hit(GamepadButton::RightThumb);
        c.killstreak |= hit(GamepadButton::DPadRight);
        c.inspect |= hit(GamepadButton::DPadUp);
        c.field |= hit(GamepadButton::DPadUp);
        c.comms_pressed |= hit(GamepadButton::DPadLeft);
        c.comms_held |= held(GamepadButton::DPadLeft);
        // D-pad down, Rainbow-style: tap to screw the suppressor on or off, hold for the flashlight.
        // (The class picker is on the pause menu.)
        if held(GamepadButton::DPadDown) {
            let was = *dpad_down;
            *dpad_down += time.delta_secs();
            if was < 0.4 && *dpad_down >= 0.4 {
                c.flashlight = true;
            }
        } else {
            if *dpad_down > 0.0 && *dpad_down < 0.4 {
                c.suppressor = true;
            }
            *dpad_down = 0.0;
        }
        forge.take |= hit(GamepadButton::RightTrigger2);
        forge.drop |= hit(GamepadButton::LeftTrigger2);
        forge.props |= hit(GamepadButton::West);
        forge.copy |= hit(GamepadButton::LeftTrigger);
        forge.delete |= hit(GamepadButton::RightTrigger);
        forge.turn += hit(GamepadButton::DPadRight) as i8 - hit(GamepadButton::DPadLeft) as i8;
        forge.mark |= hit(GamepadButton::Select);
        forge.undo |= hit(GamepadButton::RightThumb);
        forge.walk |= hit(GamepadButton::North);
        // Held, the object keeps coming (or going).
        *slide = if held(GamepadButton::DPadUp) || held(GamepadButton::DPadDown) { *slide + time.delta_secs() } else { SLIDE_EVERY };
        if *slide >= SLIDE_EVERY && (held(GamepadButton::DPadUp) || held(GamepadButton::DPadDown)) {
            *slide = 0.0;
            forge.reach += held(GamepadButton::DPadUp) as i8 - held(GamepadButton::DPadDown) as i8;
        }
        c.scoreboard |= held(GamepadButton::Select);
        c.pause |= hit(GamepadButton::Start);
        c.weapon_step += hit(GamepadButton::North) as i32;
        // B: tap to crouch, hold to go prone (worked out in `drive_player`).
        c.crouch_held |= held(GamepadButton::East);

        // Combine the devices before latching. A neutral pad must not reset a held direction.
        for (active, button) in dpad.iter_mut().zip([GamepadButton::DPadUp, GamepadButton::DPadDown, GamepadButton::DPadLeft, GamepadButton::DPadRight]) {
            *active |= pad.pressed(button) || pad.just_pressed(button);
        }
        if raw_stick.abs().max_element() > nav_stick.abs().max_element() {
            nav_stick = raw_stick;
        }
        c.ui.accept |= pad.just_pressed(GamepadButton::South);
        c.ui.back |= pad.just_pressed(GamepadButton::East) || pad.just_pressed(GamepadButton::Start);
        c.ui.tab_prev |= pad.just_pressed(GamepadButton::LeftTrigger);
        c.ui.tab_next |= pad.just_pressed(GamepadButton::RightTrigger);
    }
    let zoom_available = x_pressed && c.aim && *screen == Screen::None && content.as_ref().is_some_and(|content| {
        local.single().is_ok_and(|(health, arsenal)| {
            health.alive() && arsenal.reload <= 0.0 && content.weapons.get(usize::from(arsenal.current))
                .zip(arsenal.state()).is_some_and(|(def, weapon)| !resolve(def, weapon, &content.attachments).zoom_steps.is_empty())
        })
    });
    key_use.route(down(Action::Interact), hit(Action::Interact), &context, false, false, time.delta_secs(), &mut c);
    pad_x.route(x_held, x_pressed, &context, true, zoom_available, time.delta_secs(), &mut c);
    // Held arrow keys (and WASD, in the menus) repeat just like the D-pad.
    let held = |code, letter| in_menu && keys.pressed(code) || letters && keys.pressed(letter);
    let steps = [
        dpad[0] || held(KeyCode::ArrowUp, KeyCode::KeyW),
        dpad[1] || held(KeyCode::ArrowDown, KeyCode::KeyS),
        dpad[2] || held(KeyCode::ArrowLeft, KeyCode::KeyA),
        dpad[3] || held(KeyCode::ArrowRight, KeyCode::KeyD),
    ];
    if let Some(direction) = pad_nav.step(steps, nav_stick, time.delta_secs()) {
        c.ui.press(direction);
    }
    c.movement = c.movement.clamp_length_max(1.0);
    if settings.invert_y {
        c.look.y = -c.look.y;
    }
    if forging {
        // The same buttons mean other things: only what moves you, talks or opens a menu stays.
        let flying = builder.single().is_ok_and(|p| p.form == oz_sim::forge::form::WARDEN);
        c = Controls {
            movement: c.movement,
            look: c.look,
            jump: c.jump,
            jump_pressed: c.jump_pressed,
            sprint: c.sprint,
            sprint_pressed: c.sprint_pressed,
            crouch_held: c.crouch_held,
            crouch: c.crouch,
            prone: c.prone && !flying,
            interact: c.interact && !flying,
            interact_held: c.interact_held && !flying,
            use_target: if flying { default() } else { c.use_target },
            flashlight: hit(Action::Flashlight),
            chat: c.chat,
            pause: c.pause,
            ui: c.ui,
            gamepad: c.gamepad,
            gamepad_entity: c.gamepad_entity,
            pad_names: c.pad_names,
            forge: if flying { forge } else { crate::forge::ForgeKeys { walk: forge.walk, ..default() } },
            ..default()
        };
    }
    *controls = c;
}

fn shake_pad(
    controls: Res<Controls>,
    settings: Res<Settings>,
    time: Res<Time<Real>>,
    role: Res<NetRole>,
    local: Query<(&Player, &Transform), With<LocalPlayer>>,
    pads: Query<(), With<Gamepad>>,
    mut events: MessageReader<FxEvent>,
    mut requests: MessageWriter<GamepadRumbleRequest>,
    mut last_at: Local<f32>,
) {
    let (Some(gamepad), Ok((player, transform))) = (controls.gamepad_entity, local.single()) else {
        events.clear();
        return;
    };
    if !controls.gamepad || settings.vibration <= 0.0 || pads.get(gamepad).is_err() {
        events.clear();
        return;
    }
    let strength = events.read().map(|event| match event {
        FxEvent::Hurt { player: victim, strength } if *victim == player.id => crate::fx::hit_weight(*strength) * 0.65,
        FxEvent::Shot { by, local, .. } if *by == player.id && (*role != NetRole::Client || *local) => 0.22,
        FxEvent::Explosion { at, radius } => (1.0 - transform.translation.distance(*at) / (radius * 4.0).max(1.0)).clamp(0.0, 1.0) * 0.8,
        // Placing something in Forge, passing a gate, moving up a gun, a game won.
        FxEvent::Cue { to, .. } if *to == player.id => 0.3,
        FxEvent::Sound { sfx: oz_core::synth::Sfx::Dawn, at: None } => 0.5,
        _ => 0.0,
    }).fold(0.0f32, f32::max);
    let now = time.elapsed_secs();
    if strength > 0.0 && now - *last_at >= 0.055 {
        *last_at = now;
        rumble::pulse(&mut requests, gamepad, strength, settings.vibration, if strength > 0.4 { 0.115 } else { 0.05 });
    }
}

/// The mouse is captured only while actually playing.
fn grab_cursor(
    screen: Res<Screen>, phase: Res<State<MatchPhase>>, target: Res<crate::juice::StreakTarget>,
    controls: Res<Controls>, mut windows: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
) {
    let Ok((window, mut cursor)) = windows.single_mut() else {
        return;
    };
    let playing = *phase.get() == MatchPhase::Active && *screen == Screen::None && window.focused
        && (!target.map_open() || controls.gamepad);
    let wanted = if playing { CursorGrabMode::Locked } else { CursorGrabMode::None };
    if cursor.grab_mode != wanted {
        cursor.grab_mode = wanted;
        cursor.visible = !playing;
    }
}

/// Seconds between steps of a held object while D-pad up or down is held.
const SLIDE_EVERY: f32 = 0.09;

/// Seconds the crouch button must be held to go prone (or, from prone, stand).
const HOLD_FOR_PRONE: f32 = 0.32;

/// Scope stabilizing, for the HUD: a robot locks its servos and the sway slows to a stop.
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct Steady {
    /// Seconds of lock left right now (0 = not stabilizing).
    pub left: f32,
    /// How long this lock lasts in total.
    pub total: f32,
    /// Seconds until the servos can lock again.
    pub cooldown: f32,
    /// 0 = swaying freely, 1 = locked still.
    pub hold: f32,
}

impl Steady {
    /// How long a lock lasts: longer braced low.
    pub fn duration(stance_now: u8) -> f32 {
        [2.5, 4.0, 6.0][(stance_now as usize).min(2)]
    }
}

/// Client-side state behind [`drive_player`]: stance toggles and scope sway.
#[derive(Default)]
struct Body {
    stance: u8,
    hold_fire: bool,
    hold_jump: bool,
    sway_time: f32,
    sway: Vec2,
    /// How long the crouch button has been down, and whether this press already acted.
    crouch_for: f32,
    crouch_done: bool,
    crouch_was: bool,
    crouch_from: u8,
    /// X vaulted: no reload from that same press.
    recoil: oz_sim::player::AimRecoil,
}

/// Stance from the crouch button. Each press does exactly one thing however long it is held,
/// so nothing flickers or repeats:
///
/// | stance when pressed | tap        | hold        |
/// |---------------------|------------|-------------|
/// | standing            | crouch (at once) | prone |
/// | crouching           | stand      | prone       |
/// | prone               | crouch     | stand       |
///
/// The prone key toggles between prone and crouching.
fn stance_from_buttons(body: &mut Body, held: bool, prone_pressed: bool, dt: f32) {
    if held && !body.crouch_was {
        body.crouch_for = 0.0;
        body.crouch_done = false;
        body.crouch_from = body.stance;
        if body.stance == stance::STAND {
            body.stance = stance::CROUCH;
        }
    }
    if held && !body.crouch_done {
        body.crouch_for += dt;
        if body.crouch_for >= HOLD_FOR_PRONE {
            body.crouch_done = true;
            body.stance = if body.crouch_from == stance::PRONE { stance::STAND } else { stance::PRONE };
        }
    }
    if !held && body.crouch_was && !body.crouch_done {
        body.crouch_done = true;
        match body.crouch_from {
            stance::CROUCH => body.stance = stance::STAND,
            stance::PRONE => body.stance = stance::CROUCH,
            _ => {}
        }
    }
    body.crouch_was = held;
    if prone_pressed {
        body.stance = if body.stance == stance::PRONE { stance::CROUCH } else { stance::PRONE };
    }
}

/// Which way a forged spawn point or race gate at `at` faces.
fn start_facing(map: &oz_core::forge::ForgeMap, at: Vec3) -> Option<f32> {
    use oz_core::forge::Role;
    [Role::Spawn, Role::Checkpoint].into_iter().flat_map(|role| map.with_role(role)).find(|o| o.position().distance(at) < 0.7).map(|o| o.yaw())
}

/// Turns [`Controls`] into the local player's [`PlayerInput`].
#[allow(clippy::too_many_arguments)]
fn drive_player(
    time: Res<Time>,
    controls: Res<Controls>,
    screen: Res<Screen>,
    settings: Res<Settings>,
    content: Res<Content>,
    (placing, riding): (Res<crate::stations::Placement>, Res<crate::war::Riding>),
    (map, statics): (Res<Map>, Res<Statics>),
    mut steady: ResMut<Steady>,
    (killcam, spectate): (Res<crate::killcam::KillCam>, Res<crate::spectate::Spectate>),
    (role, prediction, rules): (Res<NetRole>, Res<crate::predict::Prediction>, Res<Rules>),
    mut players: Query<(Entity, &Transform, &mut PlayerInput, &Arsenal, &Health, &mut Mover, &oz_sim::player::Player), With<LocalPlayer>>,
    mut body: Local<Body>,
    (mut whose, mut stood): (Local<Option<Entity>>, Local<Vec3>),
) {
    let Ok((entity, transform, mut input, arsenal, health, mut mover, me)) = players.single_mut() else {
        return;
    };
    // Something on the map turned us round (a teleporter): the view goes along.
    if mover.turned.is_some()
        && let Some(yaw) = mover.turned.take()
    {
        input.yaw = yaw;
    } else if transform.translation.distance(*stood) > 3.0
        && let Some(yaw) = rules.forge.as_ref().and_then(|map| start_facing(map, transform.translation))
    {
        // Put on one of a forged map's starts: looking the way its maker turned it.
        input.yaw = yaw;
        input.pitch = 0.0;
    }
    *stood = transform.translation;
    // Down with a kill cam coming or playing: the host holds our respawn until it is over.
    let watching = !health.alive() && killcam.holds_respawn();
    if input.watching != watching {
        input.watching = watching;
    }
    input.reload_mode = settings.reload_mode;
    if !arsenal.owns(usize::from(input.weapon)) {
        input.weapon = arsenal.current;
        input.zoom_step = 0;
    }
    // A new match (or a rejoin) is a new body: nothing carries over - not a crouch, not a held trigger.
    if *whose != Some(entity) {
        *whose = Some(entity);
        *body = Body { hold_fire: true, hold_jump: true, crouch_was: controls.crouch_held, ..default() };
        *steady = Steady::default();
        input.stance = stance::STAND;
        input.lean = 0;
        input.cover = 0;
    }
    // The pause menu (or settings opened from it): when everyone has it open, the match pauses.
    let paused = matches!(*screen, Screen::Pause) || screen.is_settings();
    if input.paused != paused {
        input.paused = paused;
    }
    if *screen != Screen::None || !health.alive() || killcam.playing() || spectate.enabled {
        // A menu is open (or we are down): stand still, keep looking where we were.
        input.movement = Vec2::ZERO;
        input.buttons = 0;
        input.interact = false;
        // The click that closes a menu must not also fire the gun.
        body.hold_fire = true;
        body.hold_jump = true;
        body.crouch_was = controls.crouch_held;
        if !health.alive() {
            body.stance = stance::STAND;
            input.stance = stance::STAND;
            *steady = Steady::default();
        }
        return;
    }
    if !controls.fire {
        body.hold_fire = false;
    }
    if !controls.jump {
        body.hold_jump = false;
    }
    let dt = time.delta_secs();

    stance_from_buttons(&mut body, controls.crouch_held, controls.prone, dt);
    // Sprinting gets you up.
    if controls.sprint && controls.movement.y > 0.3 && !controls.aim {
        body.stance = stance::STAND;
    }
    // Jump from low: vault whatever is in front if there is something, else stand up.
    let mut jump = controls.jump && !body.hold_jump && body.stance == stance::STAND;
    if controls.jump_pressed && body.stance != stance::STAND && mover.vault.is_none() {
        let wish = Quat::from_rotation_y(input.yaw) * Vec3::new(controls.movement.x, 0.0, -controls.movement.y);
        let dir = if wish.length() > 0.2 { wish } else { Quat::from_rotation_y(input.yaw) * Vec3::NEG_Z };
        if body.stance == stance::CROUCH && oz_sim::player::vault_target(&map, &statics, transform.translation, dir).is_some() {
            jump = true;
        }
        body.stance = stance::STAND;
    }
    if mover.vault.is_some() {
        body.stance = stance::STAND;
    }
    if me.form == oz_sim::forge::form::WARDEN {
        // Flying: jump rises, crouch sinks, both for as long as they are held.
        body.stance = if controls.crouch_held { stance::CROUCH } else { stance::STAND };
        jump = controls.jump;
    }
    input.stance = body.stance;

    // Leaning out is cover's job (see `cover`).
    input.lean = 0;

    input.movement = controls.movement;
    let mut look = controls.look;
    let stats = content.weapons.get(arsenal.current as usize).zip(arsenal.state()).map(|(def, state)| oz_sim::player::tuned(&content, me, def, state));
    let zoom_steps = stats.as_ref().map_or(0, |stats| stats.zoom_steps.len());
    if zoom_steps == 0 {
        input.zoom_step = 0;
    } else if controls.zoom_pressed && controls.aim && arsenal.reload <= 0.0 && input.weapon == arsenal.current {
        input.zoom_step = ((usize::from(input.zoom_step) + 1) % zoom_steps) as u8;
    }
    // Through magnified glass the view turns slower, so higher zoom stays steerable: past
    // a 3x the look scales with the square root of how far the optic narrows the view.
    if controls.aim {
        let zoom = stats.map_or(1.0, |stats| {
            let fov = stats.ads_fov_at(input.zoom_step).clamp(1.0, 34.0);
            ((fov * 0.5).to_radians().tan() / 17f32.to_radians().tan()).sqrt()
        });
        look *= zoom;
    }

    // Apply the weapon's recoil to gameplay aim.
    let shots = if *role == NetRole::Client { prediction.total } else { arsenal.shots };
    look = body.recoil.step(shots, arsenal.current,
        || content.weapons.get(arsenal.current as usize).zip(stats).map(|(def, s)| {
            (def.class, s.with_support(input.brace_support(mover.speed, mover.grounded)).recoil)
        }), input.stance, controls.aim, dt, (look, controls.look.y));

    // Magnified optics sway settles when the operator braces the scope.
    let scoped = controls.aim && stats.is_some_and(|s| s.scope.magnifies()) && arsenal.reload <= 0.0;
    steady.cooldown = (steady.cooldown - dt).max(0.0);
    if scoped {
        if controls.sprint_pressed && steady.left <= 0.0 && steady.cooldown <= 0.0 {
            steady.total = Steady::duration(body.stance);
            steady.left = steady.total;
        }
        if steady.left > 0.0 {
            steady.left -= dt;
            if steady.left <= 0.0 {
                steady.left = 0.0;
                steady.cooldown = 2.0;
            }
        }
        let wanted = if steady.left > 0.0 { 1.0 } else { 0.0 };
        steady.hold += (wanted - steady.hold) * (1.0 - (-dt * 6.0).exp());
        let amplitude = [0.012, 0.006, 0.0025][body.stance.min(2) as usize] * if stats.is_some_and(|s| s.scope == oz_core::arsenal::Glass::Chevron) { 0.5 } else { 1.0 };
        // Slowing the sway's clock (rather than shrinking it) is what keeps the aim from moving.
        body.sway_time += dt * (1.0 - steady.hold);
        let t = body.sway_time;
        let sway = Vec2::new((t * 0.8).sin() + 0.4 * (t * 2.1).sin(), 0.5 * (t * 1.6).sin() + 0.3 * (t * 0.7).cos()) * amplitude;
        look += sway - body.sway;
        body.sway = sway;
    } else {
        body.sway = Vec2::ZERO;
        if steady.left > 0.0 {
            steady.left = 0.0;
            steady.cooldown = 1.0;
        }
        steady.hold = 0.0;
    }
    let holding = scoped;
    input.yaw = (input.yaw - look.x).rem_euclid(std::f32::consts::TAU);
    input.pitch = (input.pitch - look.y).clamp(-1.45, 1.45);

    let building = placing.active();
    let mut held = 0;
    for (on, bit) in [
        (controls.fire && !building && !body.hold_fire, buttons::FIRE),
        (controls.aim && !building, buttons::AIM),
        (controls.reload && !building, buttons::RELOAD),
        (jump, buttons::JUMP),
        // Shift steadies the scope instead of sprinting while aiming.
        (controls.sprint && !holding, buttons::SPRINT),
        (controls.gear && !building, buttons::GEAR),
        (controls.melee && !building, buttons::MELEE),
    ] {
        if on {
            held |= bit;
        }
    }
    input.buttons = held;
    input.interact = controls.interact_held && matches!(controls.use_target, crate::use_action::UseTarget::Revive(_) | crate::use_action::UseTarget::Bomb);

    // Weapon selection only ever lands on owned weapons.
    let before = input.weapon;
    if building || riding.crewing && riding.mine {
        return;
    }
    let owned: Vec<u8> = (0..arsenal.weapons.len() as u8).filter(|i| arsenal.owns(*i as usize)).collect();
    if let Some(slot) = controls.weapon_slot.and_then(|slot| owned.get(slot as usize)) {
        input.weapon = *slot;
    } else if controls.weapon_step != 0 && !owned.is_empty() {
        let at = owned.iter().position(|i| *i == input.weapon).unwrap_or(0) as i32;
        input.weapon = owned[(at + controls.weapon_step).rem_euclid(owned.len() as i32) as usize];
    } else if settings.auto_swap && input.weapon == arsenal.current
        && let Some(backup) = arsenal.backup_on_empty(&content.weapons)
    {
        input.weapon = backup;
    }
    if input.weapon != before {
        input.zoom_step = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pad_x_cycles_zoom_without_reloading_or_using_until_released() {
        let mut x = crate::use_action::UsePress::default();
        let context = crate::use_action::UseContext { player: Some(Entity::PLACEHOLDER), ..default() };
        let mut controls = Controls::default();
        x.route(true, true, &context, true, true, 0.02, &mut controls);
        assert!(controls.zoom_pressed && !controls.reload && !controls.interact);
        let mut controls = Controls::default();
        x.route(true, false, &context, true, false, 0.02, &mut controls);
        assert!(!controls.zoom_pressed && !controls.reload && !controls.interact_held);
        x.route(false, false, &context, true, false, 0.02, &mut controls);
        x.route(true, true, &context, true, false, 0.02, &mut controls);
        assert!(controls.reload && !controls.interact && !controls.zoom_pressed);
    }

    #[test]
    fn pad_menus_emit_one_step_until_the_direction_is_released() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Settings>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<AccumulatedMouseScroll>()
            .init_resource::<Screen>()
            .init_resource::<crate::use_action::UseContext>()
            .init_resource::<Controls>()
            .add_systems(Update, read_devices);
        let pad = app.world_mut().spawn(Gamepad::default()).id();
        app.world_mut().spawn(Gamepad::default());
        let sample = |app: &mut App, value: f32| {
            app.world_mut().get_mut::<Gamepad>(pad).unwrap().analog_mut().set(GamepadAxis::LeftStickY, value);
            app.update();
            app.world().resource::<Controls>().ui.up
        };
        assert!(sample(&mut app, 0.9));
        for value in [0.9, 0.61, 0.64, 0.5, 0.9] {
            assert!(!sample(&mut app, value), "one stick press repeated");
        }
        assert!(!sample(&mut app, 0.0));
        assert!(sample(&mut app, 0.9));
        assert!(!sample(&mut app, 0.0));

        let button = GamepadButton::DPadUp;
        app.world_mut().get_mut::<Gamepad>(pad).unwrap().digital_mut().press(button);
        assert!(sample(&mut app, 0.0));
        app.world_mut().get_mut::<Gamepad>(pad).unwrap().digital_mut().clear_just_pressed(button);
        for _ in 0..20 {
            assert!(!sample(&mut app, 0.9), "the same D-pad press also arrived as stick motion");
        }
        app.world_mut().get_mut::<Gamepad>(pad).unwrap().digital_mut().release(button);
        assert!(!sample(&mut app, 0.0));
        app.world_mut().get_mut::<Gamepad>(pad).unwrap().digital_mut().press(button);
        assert!(sample(&mut app, 0.0));
    }

    fn run(body: &mut Body, frames: usize, held: bool) {
        for _ in 0..frames {
            stance_from_buttons(body, held, false, 1.0 / 60.0);
        }
    }

    #[test]
    fn crouch_taps_and_holds_cycle_without_flicker() {
        let mut body = Body::default();
        // Tap from standing: crouch on the press, stays crouched.
        run(&mut body, 3, true);
        assert_eq!(body.stance, stance::CROUCH);
        run(&mut body, 3, false);
        assert_eq!(body.stance, stance::CROUCH);
        // Hold from a crouch: prone, and it stays prone however long the button stays down.
        run(&mut body, 120, true);
        assert_eq!(body.stance, stance::PRONE);
        run(&mut body, 3, false);
        assert_eq!(body.stance, stance::PRONE);
        // Tap from prone: up to a crouch; tap again: stand.
        run(&mut body, 3, true);
        run(&mut body, 3, false);
        assert_eq!(body.stance, stance::CROUCH);
        run(&mut body, 3, true);
        run(&mut body, 3, false);
        assert_eq!(body.stance, stance::STAND);
        // Hold from standing goes all the way down; holding from prone stands up.
        run(&mut body, 60, true);
        run(&mut body, 2, false);
        assert_eq!(body.stance, stance::PRONE);
        run(&mut body, 60, true);
        run(&mut body, 2, false);
        assert_eq!(body.stance, stance::STAND);
    }
}
