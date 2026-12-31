# `oz_input`

Generated from the source by `cargo run -p api_docs`; do not edit by hand.

## `oz_input`

`oz_input` - controllers, keyboards and mice, handled the same way in every game.

Games ask questions about *actions*; this crate knows about devices:

* [`bind`] - keys and mouse buttons with names, for rebinding and prompts.
* [`pad`] - gamepad buttons: what they are called on the pad in the player's hands
  (Xbox, PlayStation or Nintendo names), and a remap that any game can sit on top of.
* [`stick`] - deadzones and response curves.
* [`nav`] - menu movement from stick, D-pad and keys: one step per push, repeating when held.
* [`device`] - which device is in use, without flickering between two.
* [`actions`] - a whole action map (two keys and a pad button per action), rebindable and saved.
* [`rumble`] - short pulses, scaled by the player's setting.
* [`hands`] - all of it gathered once a frame into one resource, for a game that would rather
  ask one place. It also hears a press once when a pad types keys as well (Steam's desktop layout).


## `oz_input::actions`

A game's whole control scheme: for every action up to two keys (or mouse buttons) and a
pad button, all rebindable, saved as text, and named for prompts.

```rust
pub trait Action: Copy + PartialEq + 'static {
    const ALL: &'static [Self];
    /// Name in the settings file.
    fn id(self) -> &'static str;
    /// Name on the controls screen.
    fn title(self) -> &'static str;
    fn default_keys(self) -> [Option<Bind>; 2];
    fn default_pad(self) -> Option<GamepadButton>;
    /// Actions in different groups are never used at the same time and may share buttons.
    fn group(self) -> u8;
}
```

Implement on a plain enum listing what a player can do.

```rust
pub struct ActionMap<A> { /* private fields */ }
```

* `pub fn pressed(&self, action: A, hands: Hands) -> bool`
* `pub fn just_pressed(&self, action: A, hands: Hands) -> bool`
* `pub fn axis(&self, negative: A, positive: A, hands: Hands) -> f32` - -1..1 from two actions.
* `pub fn key(&self, action: A, slot: usize) -> Option<Bind>`
* `pub fn pad(&self, action: A) -> Option<GamepadButton>`
* `pub fn prompt(&self, action: A, device: Device, family: Family) -> String` - What to press, in the words of the device in use.
* `pub fn set_key(&mut self, action: A, slot: usize, bind: Bind)` - Whatever held the key takes the old one, so nothing is left without a control.
* `pub fn set_pad(&mut self, action: A, button: GamepadButton)`
* `pub fn save_lines(&self) -> String` - `key.<id>=W,UP` and `pad.<id>=south` lines.
* `pub fn load_line(&mut self, key: &str, value: &str)`

```rust
pub struct Hands<'a> {
    pub keys: Option<(&'a ButtonInput<KeyCode>, &'a ButtonInput<MouseButton>)>,
    pub pads: &'a [&'a Gamepad],
}
```

The devices one player is holding this frame. In split screen each player gets their own.


## `oz_input::bind`

Keyboard keys and mouse buttons as things a player can bind, name and save.

```rust
pub enum Bind {
    Key(KeyCode),
    Mouse(MouseButton),
}
```

A physical key or mouse button.

* `pub fn pressed(self, keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>) -> bool`
* `pub fn just_pressed(self, keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>) -> bool`
* `pub fn name(self) -> String` - Short name for prompts and the settings file.
* `pub fn parse(text: &str) -> Option<Bind>` - From its name in the settings, or from a longer one that says the same (`MOUSE_LEFT`).

```rust
pub const KEYS: &[(KeyCode, &str)];
```

Keys that can be bound, with their names.


## `oz_input::chord`

A key or mouse button together with Ctrl, Shift or Alt: "CTRL+SHIFT+Z". For editors, which
have more shortcuts than there are keys.

```rust
pub struct Held {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}
```

Which of the holding keys are down. Either side counts, and so does the Mac's command key as Ctrl.

* `pub fn now(keys: &ButtonInput<KeyCode>) -> Self` - What is held right now.

```rust
pub struct Chord {
    pub bind: Bind,
    pub held: Held,
}
```

One key or button, and what has to be held with it.

* `pub fn name(self) -> String` - As saved and shown: "CTRL+Z".
* `pub fn parse(text: &str) -> Option<Self>` - The other way round. None for what is no key.
* `pub fn listen(keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>) -> Option<Self>` - What the player has just pressed, for a screen that asks for a new shortcut. Ctrl, Shift and Alt wait for a key to go with them, and count by themselves when let go alone.


## `oz_input::device`

Which device the player is using right now, for prompts, the cursor and rumble.

```rust
pub enum Device {
    Keyboard,
    Pad(Entity),
}
```

* `pub fn update(self, keyboard: bool, touched_pad: Option<Entity>) -> Self` - The device in use after this frame. The one in use wins a tie.
* `pub fn is_pad(self) -> bool`

```rust
pub fn pad_touched(pad: &Gamepad) -> bool
```

Did the player deliberately touch this pad this frame?

```rust
pub fn keyboard_touched(
    keys: &ButtonInput<KeyCode>,
    mouse: &ButtonInput<MouseButton>,
    motion: Vec2,
) -> bool
```


## `oz_input::hands`

All the devices, gathered once a frame into one resource. HUSH runs on this.

A game on this never reads a device itself. [`InputPlugin`] gathers every keyboard, mouse and
pad into one [`Devices`] resource at the start of the frame, and games ask that for
what they need, usually through an [`ActionMap`] the player can rebind.

What it takes care of, so that no game has to:

* **Sticks** ([`stick`]): a round deadzone at the centre and another at the rim (worn
  sticks never reach 100%), a response curve, and a turn boost for a stick held at the edge.
* **Triggers** fire at a third of their travel, not three quarters.
* **Presses** ([`press`]): remembered for a moment, so a button pressed slightly early
  still counts; taps and holds told apart.
* **Prompts** ([`device`]): which device is really in use (a nudged mouse or a drifting
  stick does not flip them) and what its buttons are called - A on an Xbox pad is CROSS
  on a PlayStation one.
* **Menus** ([`nav`]): D-pad, stick and arrow keys as one, repeating while held.
* **Rebinding** ([`map`]) for keyboard and mouse and for the pad, saved as text.
* **Rumble** ([`rumble`]): one place that mixes it, so a small tick never cuts off a big hit.
* **Losing the window** lets go of everything: no key stays stuck down.

```rust
pub const TRIGGER_ON: f32 = 0.33;
```

Trigger travel that counts as pressed, and the travel it must drop back under.

```rust
pub const TRIGGER_OFF: f32 = 0.22;
```

```rust
pub struct Devices {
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
    // and private fields
}
```

Everything every device is doing this frame.

* `pub fn down(&self, bind: Bind) -> bool`
* `pub fn hit(&self, bind: Bind) -> bool` - Went down this frame.
* `pub fn up(&self, bind: Bind) -> bool` - Was let go this frame.
* `pub fn key(&self, key: KeyCode) -> bool`
* `pub fn is_pad(&self) -> bool`
* `pub fn first_hit(&self, pad: bool) -> Option<Bind>` - The first thing pressed this frame on keyboard or mouse, or on a pad: for rebinding.
* `pub fn anything_down(&self) -> bool`
* `pub fn label(&self, bind: Bind) -> String` - What to call a binding on screen: pad buttons by the name on the pad in hand.
* `pub fn press(&mut self, bind: Bind)` - Fakes a press, for tests and demo runs.
* `pub fn hold(&mut self, bind: Bind)` - Goes on holding what was pressed in an earlier frame.
* `pub fn release(&mut self, bind: Bind)`
* `pub fn let_go(&mut self)` - Lets go of everything at once.

```rust
pub struct GatherInput;
```

The system set that fills [`Devices`], in `PreUpdate`.

```rust
pub struct InputPlugin;
```


## `oz_input::hands::bind`

One physical button: a key, a mouse button or a pad button, with a name for the
settings file and one for the screen.

```rust
pub enum Bind {
    Key(KeyCode),
    Mouse(MouseButton),
    Pad(GamepadButton),
}
```

* `pub fn is_pad(self) -> bool`
* `pub fn name(self) -> String` - Short name for the settings file, the same on every machine.
* `pub fn label(self, family: PadFamily) -> String` - What to call it on screen.
* `pub fn parse(text: &str) -> Option<Bind>`

```rust
pub const KEYS: &[(KeyCode, &str)];
```

Keys that can be bound, with their names.


## `oz_input::hands::device`

Which device the player is using, and whose pad it is.

```rust
pub enum Device {
    Keyboard,
    Pad,
}
```

```rust
pub enum PadFamily {
    Xbox,
    PlayStation,
    Nintendo,
}
```

Whose names to use for the buttons.

* `pub fn of(vendor: Option<u16>, name: &str) -> Self` - By USB vendor, or by name where the driver hides that.
* `pub fn hint(self, text: &str) -> String` - Puts this pad's names into a hint written for an Xbox pad: `(A) SELECT   LB / RB TABS`. Face buttons go in brackets, since A is also a word.

```rust
pub const STICK_WAKES: f32 = 0.4;
```

A stick this far out is a hand on it, not drift.

```rust
pub struct Watch { /* private fields */ }
```

Decides when the player has really changed device.

* `pub fn judge(&mut self, now: Device, typed: bool, mouse: Vec2, pad: bool, dt: f32) -> Device`


## `oz_input::hands::map`

What each button does, and letting the player change it.

```rust
pub trait Action: Copy + PartialEq + Debug + Send + Sync + 'static {
    /// Every action, in the order the settings screen lists them.
    fn all() -> &'static [Self];
    /// Key in the settings file. Never change one: old settings would lose it.
    fn id(self) -> &'static str;
    /// Shown on the settings screen.
    fn title(self) -> &'static str;
    /// Keyboard or mouse, then pad.
    fn defaults(self) -> [Option<Bind>; 2];
}
```

A game's list of things a button can do.

```rust
pub enum Slot {
    Keys = 0,
    Pad = 1,
}
```

The two columns of bindings.

```rust
pub struct ActionMap<A: Action> { /* private fields */ }
```

The current binding of every action: one on keyboard and mouse, one on the pad.

* `pub fn get(&self, action: A, slot: Slot) -> Option<Bind>`
* `pub fn down(&self, d: &Devices, action: A) -> bool`
* `pub fn hit(&self, d: &Devices, action: A) -> bool`
* `pub fn up(&self, d: &Devices, action: A) -> bool`
* `pub fn prompt(&self, d: &Devices, action: A) -> String` - The button to show in a prompt, for the device in hand.
* `pub fn set(&mut self, action: A, bind: Bind)` - Binds `action`; whatever held that button takes the old one, so nothing is lost.
* `pub fn load_line(&mut self, key: &str, value: &str)` - Reads one line of the settings file: `bind.jump=SPACE` or `pad.jump=PAD_SOUTH`.
* `pub fn untangle(&mut self)` - No button does two things: of any two that share one, the later goes back to its usual button if that is free, and to none if it is not. For settings edited by hand, or old.
* `pub fn save_lines(&self) -> String`


## `oz_input::hands::nav`

Menu navigation: arrows, D-pad and left stick as one, one step a press, then repeating
while held.

```rust
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}
```

```rust
pub struct Nav {
    pub step: Option<Direction>,
    pub accept: bool,
    pub back: bool,
    pub tab_prev: bool,
    pub tab_next: bool,
}
```

What a menu should do this frame.

```rust
pub struct Repeat { /* private fields */ }
```

* `pub fn letters(&mut self, d: &Devices, dt: f32) -> Option<Direction>` - The same walk with W, A, S and D. Needs a `Repeat` of its own.
* `pub fn step(&mut self, d: &Devices, dt: f32) -> Nav`


## `oz_input::hands::press`

One button over time: remembered presses, taps and holds.

```rust
pub struct Press { /* private fields */ }
```

Follows a button. Call [`Press::update`] once a frame (or a simulation step).

* `pub fn update(&mut self, down: bool, hit: bool, dt: f32)` - `hit` is a press this frame, even one already over: it is never missed.
* `pub fn held(&self) -> bool`
* `pub fn held_for(&self) -> f32`
* `pub fn waiting(&self, window: f32) -> bool` - A press in the last `window` seconds that nothing has used yet. This is the input buffer: an attack asked for just before the last one ends still comes out.
* `pub fn take(&mut self, window: f32) -> bool` - Uses a waiting press up.
* `pub fn clear(&mut self)` - Forgets the press, used or not.
* `pub fn tapped(&self, limit: f32) -> bool` - Let go this frame, within `limit` seconds.
* `pub fn reached(&self, limit: f32, dt: f32) -> bool` - Has just now been down for `limit` seconds: true for one frame only.


## `oz_input::hands::rumble`

Pad rumble. Games ask for it by strength and length; the strongest going wins.

```rust
pub struct Rumble {
    /// The player's setting, 0..1.
    pub level: f32,
    // and private fields
}
```

* `pub fn kick(&mut self, heavy: f32, light: f32, seconds: f32)` - `heavy` is the slow motor (a blow landing), `light` the quick one (a blade, a click).


## `oz_input::hands::stick`

Turning a stick's raw position into something that feels right.

```rust
pub const RIM: f32 = 0.95;
```

A stick pushed this far counts as pushed all the way: few pads reach 1.0 in every direction.

```rust
pub enum Curve {
    /// Speed is the push itself.
    Linear,
    /// Gentle in the middle: the usual shooter curve.
    Squared,
    /// Finer still in the middle, then steeper: small corrections and quick turns both.
    Dynamic,
}
```

How a push turns into speed. All of them end at the same full speed.

* `pub fn at(self, push: f32) -> f32`

```rust
pub fn shape(raw: Vec2, deadzone: f32) -> Vec2
```

Direction and push with the dead middle and the unreachable rim taken out: 0 at the
deadzone's edge, 1 at the rim, the same in every direction.

```rust
pub struct LookStick {
    pub deadzone: f32,
    pub curve: Curve,
    /// Radians a second at full push.
    pub speed: f32,
    /// Extra share of speed once the stick has been at the edge for a while (0 = off).
    pub boost: f32,
    // and private fields
}
```

A look stick. Held hard over for a moment it turns faster, so turning round is quick
without making aiming twitchy.

* `pub fn turn(&mut self, raw: Vec2, scale: f32, dt: f32) -> Vec2` - Yaw and pitch for this frame, in radians: right and down are positive, as with a mouse.


## `oz_input::nav`

Moving through menus.

```rust
pub struct UiNav {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub accept: bool,
    pub back: bool,
    pub tab_prev: bool,
    pub tab_next: bool,
    /// Right mouse button: steps a value back, or leaves the screen.
    pub alt: bool,
}
```

Menu navigation, valid for exactly one frame.

* `pub fn press(&mut self, direction: Direction)`

```rust
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}
```

```rust
pub struct Repeater { /* private fields */ }
```

One step per push, then repeating while held. Wobble around the edge of a push, or rolling
from the D-pad onto the stick, is still the same push.

* `pub const DIRECTIONS: [Direction; 4]`
* `pub fn step(&mut self, digital: [bool; 4], stick: Vec2, dt: f32) -> Option<Direction>` - `digital`: D-pad or arrow keys, in [`Self::DIRECTIONS`] order.


## `oz_input::pad`

Gamepad buttons: their names on the pad in hand, and remapping.

```rust
pub enum Family {
    Xbox,
    PlayStation,
    Nintendo,
}
```

Whose names are printed on the buttons.

* `pub fn of(pad: &Gamepad, name: Option<&str>) -> Self` - From the USB vendor, or failing that the pad's reported name.
* `pub fn label(self, button: GamepadButton) -> &'static str` - The face buttons are named by *place*: South is A on an Xbox pad, B on a Nintendo one.

```rust
pub const BUTTONS: [(GamepadButton, &str); 16];
```

Every button a player can move, with its name in settings files.

```rust
pub fn button_named(name: &str) -> Option<GamepadButton>
```

The button of that name, or of one of the longer names (`right_trigger`).

```rust
pub fn button_id(button: GamepadButton) -> &'static str
```

```rust
pub struct Remap {
    pub swap_sticks: bool,
    // and private fields
}
```

Moves buttons around underneath a game: it goes on asking for "South" and is answered by
whichever button the player put there. Changing one swaps two, so nothing is ever lost.

Gameplay reads through this. Menus read the real pad, so a strange mapping can never lock
a player out of the screen that fixes it.

* `pub fn physical(&self, role: GamepadButton) -> GamepadButton` - The real button that does the job of `role`.
* `pub fn set(&mut self, role: GamepadButton, button: GamepadButton)`
* `pub fn pressed(&self, pad: &Gamepad, role: GamepadButton) -> bool`
* `pub fn just_pressed(&self, pad: &Gamepad, role: GamepadButton) -> bool`
* `pub fn sticks(&self, pad: &Gamepad) -> (Vec2, Vec2)` - (movement, look)
* `pub fn save_lines(&self) -> String` - `pad.<role>=<button>` lines, only for what was changed.
* `pub fn load_line(&mut self, key: &str, value: &str)`

```rust
pub struct Names {
    pub remap: Remap,
    pub family: Family,
}
```

What to call buttons in prompts: the remap and the kind of pad together.

* `pub fn label(&self, role: GamepadButton) -> &'static str`


## `oz_input::rumble`

Short rumble pulses.

```rust
pub fn pulse(
    requests: &mut MessageWriter<GamepadRumbleRequest>,
    gamepad: Entity,
    strength: f32,
    setting: f32,
    seconds: f32,
)
```

A pulse on one pad. `strength` 0..1 is scaled by the player's `setting` 0..1.


## `oz_input::stick`

Turning raw stick positions into something pleasant to steer with.

```rust
pub struct Tuning {
    /// Movement below this is ignored (worn sticks drift).
    pub deadzone: f32,
    /// Full deflection is reached this far out (many pads never report a full 1.0).
    pub outer: f32,
    /// 0 = straight, 1 = cubic: how gentle the middle is.
    pub curve: f32,
}
```

```rust
pub fn shape(raw: Vec2, tuning: Tuning) -> Vec2
```

Round deadzone, rescaled so motion starts from nothing at its edge, then the curve.

```rust
pub fn deadzone(raw: Vec2, deadzone: f32) -> Vec2
```

[`shape`] with only a deadzone.

