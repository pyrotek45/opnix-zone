# `oz_arcade`

Generated from the source by `cargo run -p api_docs`; do not edit by hand.

## `oz_arcade`

`oz_arcade` - everything a small game needs around its rules.

A game describes itself in one [`game::Game`] (its name, controls, settings, songs, sounds and
a few pages of its own), adds its rules as Bevy systems, and calls [`app::run`]. It gets the
menus, settings, rebinding, rooms with friends, music, sound in space, lights, particles and
numbers on the screen from here.

* [`game`] - what a game says about itself.
* [`options`], [`save`] - settings in one table, and what is kept between sessions.
* [`controls`] - this frame's hands: keys, mouse and pad as named actions.
* [`room`] - playing together, or alone: the same path through the rules.
* [`shell`], [`ui`] - the screens.
* [`easel`], [`sparks`], [`hud`] - ask each frame for what should be seen.
* [`speaker`], [`song`], [`sfx`] - what is heard.
* [`sky`], [`face`] - pictures and letters made in code.
* [`script`] - drives a game without hands.
* [`pair`] - a host and a guest in one test.


## `oz_arcade::app`

Puts a game together and runs it.

```rust
pub struct GameSet;
```

A game's own systems for a frame, after hands, room and menus. They run in menus too:
add `.run_if(playing)` to those of a round.

```rust
pub fn playing(room: Res<Room>) -> bool
```

A round is on, and not standing still.

```rust
pub fn furnish(app: &mut App)
```

Everything but a window, for tests of a whole game; and with one, for [`run`].

```rust
pub fn run(game: &'static Game, plugin: impl FnOnce(&mut App))
```


## `oz_arcade::bricks`

Walls of blocks: big shapes whose faces each show one of many small pictures, and that carry
their own light. What lamps give is worked out beforehand, corner by corner, and so is how much
of the sky gets there: a cave is dark although the sun shines above it. The sun and the lamps of
the [`Easel`](crate::easel::Easel) come on top, as everywhere.

```rust
pub struct Sheets {
    /// Pixels along each side; a power of two.
    pub side: usize,
    /// Each from its upper left corner, as on the screen; what is not opaque is not there.
    pub sheets: Vec<Vec<[u8; 4]>>,
}
```

Small pictures of one size, by number. Number 0 stands for a plain color, see [`Bricks::plain`].

```rust
pub enum Through {
    /// Not at all.
    Solid,
    /// Where its pictures have holes.
    Holes,
    /// All of it, a little: water, glass.
    Sheer,
}
```

How a wall is seen through.

* `pub const ALL: [Through; 3]` - All of them.

```rust
pub struct Bricks { /* private fields */ }
```

The faces of a wall.

* `pub fn is_empty(&self) -> bool` - Whether there is nothing.
* `pub fn triangles(&self) -> usize` - How many triangles there are.
* `pub fn plain(color: Vec3) -> Vec2` - Where on picture 0 a plain color is.
* `pub fn face(&mut self, sheet: usize, normal: Vec3, corners: [Corner; 4])` - A face with four corners, against the clock, that looks this way.
* `pub fn triangle(&mut self, sheet: usize, normal: Vec3, corners: [Corner; 3])` - Three corners.

```rust
pub struct Corner {
    /// Where it is.
    pub at: Vec3,
    /// Where it is on the picture, from its upper left corner.
    pub uv: Vec2,
    /// How dark it is for sitting in a corner, 1 is not at all; above 1 it shines by itself.
    pub shade: f32,
    /// What lamps give it.
    pub lamps: Vec3,
    /// How much of the sky gets there, 0 to 1.
    pub sky: f32,
}
```

One corner of a face.

```rust
pub type BrickMaterial = ExtendedMaterial<StandardMaterial, BrickSheets>;
```

What walls are made of.

```rust
pub struct BrickSheets { /* private fields */ }
```

The pictures of a wall.


## `oz_arcade::clipboard`

Copy and paste, for share codes and invites.

```rust
pub fn copy(text: &str) -> bool
```

```rust
pub fn paste() -> Option<String>
```


## `oz_arcade::controls`

This frame's hands. Every game walks, looks, pauses and talks the same way; the rest are the
game's own [`crate::game::Deed`]s, numbered on from [`Do::first`].

```rust
pub struct Do(pub u8);
```

An action, by number.

* `pub const FORWARD: Do`
* `pub const BACK: Do`
* `pub const LEFT: Do`
* `pub const RIGHT: Do`
* `pub const PAUSE: Do`
* `pub const TALK: Do`
* `pub const BOARD: Do`
* `pub const fn first(n: u8) -> Do` - The game's nth own action.

```rust
pub struct Play {
    /// Right, forward: as long as the stick is pushed, at most 1.
    pub step: Vec2,
    /// Radians this frame: right, up.
    pub look: Vec2,
    /// The left and the right stick as they are pushed, for games that point with them.
    pub sticks: [Vec2; 2],
    // and private fields
}
```

What the player does this frame. Nothing while a menu is open or something is typed.

* `pub fn of(hands: Hands, settings: &Settings, before: &Play, dt: f32) -> Play` - What one pad does, or everything somebody has in their hands. `before` is what they did a frame ago, and `dt` how long that was.
* `pub fn held(&self, action: Do) -> bool`
* `pub fn hit(&self, action: Do) -> bool` - Pressed this frame.
* `pub fn off(&self, action: Do) -> bool` - Let go this frame.
* `pub fn press(&mut self, action: Do)` - For tests and bots.
* `pub fn hold(&mut self, action: Do)`
* `pub fn lift(&mut self, action: Do)` - It comes up again this frame.

```rust
pub struct Menu {
    pub nav: UiNav,
    /// West and North on a pad (F and R on a keyboard).
    pub extra: bool,
    pub other: bool,
    pub start: bool,
    pub device: Device,
    pub family: Family,
    // and private fields
}
```

Menu input this frame, and how to talk about buttons.

* `pub fn accept(&self) -> String`
* `pub fn back(&self) -> String`
* `pub fn extra(&self) -> String`
* `pub fn other(&self) -> String`
* `pub fn turners(&self) -> (String, String)`
* `pub fn prompt(&self, settings: &Settings, action: Do) -> String` - What to press for this, on what is in hand.

```rust
pub struct Beside(pub Vec<Entity>);
```

Pads that others hold who play on this same machine. They move nobody else, but every pad
still steers the menus. The game reads them with [`Play::of`].

```rust
pub struct Shakes(pub Vec<(f32, f32)>);
```

Ask for a shake of the pad in hand: strength 0..1, seconds.

```rust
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
)
```

```rust
pub fn shake(
    mut shakes: ResMut<Shakes>,
    menu: Res<Menu>,
    settings: Res<Settings>,
    mut out: MessageWriter<GamepadRumbleRequest>,
)
```


## `oz_arcade::easel`

Drawing by asking. Games build shapes once ([`Sculpt`]), then say each frame what stands
where ([`Easel::put`]) and what shines ([`Easel::lamp`]); entities are reused behind it.
What does not move is built into the scene once ([`Easel::build`]). The one camera is
[`Eye`], and [`Easel::air`] says what sky, sun and haze it looks through.

```rust
pub struct Picture {
    /// How many pixels it is wide.
    pub wide: u32,
    /// Its pixels from the top left, as on the screen; what is not opaque is not there.
    pub pixels: Vec<[u8; 4]>,
}
```

A small picture made in code, for faces that show one: each pixel stays a sharp square.

```rust
pub struct Sculpt {
    /// Everything added is placed in here first.
    pub at: Transform,
    // and private fields
}
```

A shape put together from simple ones, each with a color, a surface, or its own light.

* `pub fn new() -> Self`
* `pub fn coarse() -> Self` - For games that look on from far above: small round things get only as many corners as can be told apart from there, which is a fraction of the work.
* `pub fn of(&mut self, surface: Surface) -> &mut Self` - What follows is made of this.
* `pub fn metal(&mut self, surface: Surface) -> &mut Self` - What follows is made of this, and polished: it takes its color from what is around it.
* `pub fn wet(&mut self, surface: Surface) -> &mut Self` - The same, but wet, or polished: lamps are mirrored in it.
* `pub fn glow(&mut self, power: f32) -> &mut Self` - What follows shines this many times as bright as white.
* `pub fn over(&mut self, holders: Holders) -> &mut Self` - All of it is a skin over bones: it bends when it is put with [`Easel::put_bent`].
* `pub fn plain(&mut self) -> &mut Self` - What follows is plain and does not shine.
* `pub fn skin(&mut self, mesh: Mesh, at: Transform) -> &mut Self` - Something with colors of its own, a triangle at a time.
* `pub fn face(&mut self, picture: &Arc<Picture>, corners: [Vec3; 4], part: Rect, tint: Vec3) -> &mut Self` - A face with a part of a picture on it. Its corners go around against the clock from the lower left one; `part` is the part's upper left and lower right corner, as shares.
* `pub fn wall(&mut self, sheets: &Arc<Sheets>, through: Through, bricks: Bricks) -> &mut Self` - A wall that shows these pictures and carries its own light.
* `pub fn faces_of_walls(&self) -> usize` - How many triangles its walls have, two and two.
* `pub fn net(&mut self, places: Vec<[f32; 3]>, normals: Vec<[f32; 3]>, colors: Vec<[f32; 4]>, triangles: Vec<u32>) -> &mut Self` - Bare triangles: places, the way each looks, a color each, and which three belong together.
* `pub fn add(&mut self, mesh: Mesh, at: Transform, tint: Vec3) -> &mut Self`
* `pub fn pool(&mut self, centre: Vec3, normal: Vec3, long: Vec3, wide: f32, tint: Vec3) -> &mut Self` - A soft patch of light on something: bright in the middle, nothing at the edge. It lies across `normal`, and is `long` in one direction and `wide` in the other.
* `pub fn shaft(&mut self, from: Vec3, to: Vec3, r0: f32, r1: f32, tint: Vec3) -> &mut Self` - The light one sees in the air under a lamp, fading on its way.
* `pub fn lit(&mut self, corners: [(Vec3, Vec3); 4]) -> &mut Self` - A four-cornered piece of light, each corner as bright as it says.
* `pub fn block(&mut self, centre: Vec3, size: Vec3, tint: Vec3) -> &mut Self`
* `pub fn block_at(&mut self, at: Transform, size: Vec3, tint: Vec3) -> &mut Self`
* `pub fn ball(&mut self, centre: Vec3, radii: Vec3, tint: Vec3) -> &mut Self`
* `pub fn gem(&mut self, centre: Vec3, radii: Vec3, tint: Vec3) -> &mut Self` - Few corners, for things that are small or far.
* `pub fn rod(&mut self, from: Vec3, to: Vec3, r0: f32, r1: f32, tint: Vec3) -> &mut Self` - A round bar from one point to another, as thick at each end as said.
* `pub fn ring(&mut self, centre: Vec3, axis: Vec3, radius: f32, thick: f32, tint: Vec3) -> &mut Self`
* `pub fn parts<'a>(&mut self, parts: impl IntoIterator<Item = &'a oz_core::model::Part>) -> &mut Self` - Parts painted the way Opnix Zone's other games paint them.
* `pub fn plate(&mut self, corners: &[Vec3], tint: Vec3) -> &mut Self` - A flat plate in the plane of these corners, seen from both sides.
* `pub fn both(&mut self, make: impl Fn(&mut Sculpt)) -> &mut Self` - The same shape on the other side of the YZ plane too.
* `pub fn portrait(&self, size: usize, turn: f32) -> Image` - A small picture of it with nothing behind, for buttons and lists: seen from in front, above and one side, `turn` radians round. Drawn without the graphics chip.
* `pub fn pieces(&self) -> Vec<(Mesh, bool)>` - What it is made of so far as plain meshes, and which of them shine: to put it into another.

```rust
pub type Holders = Arc<dyn Fn(Vec3) -> [(u16, f32); 4] + Send + Sync>;
```

Says of a place which bones hold it and how much each: four at most, the shares make 1.

```rust
pub enum Paint {
    /// As it was made.
    Own,
    /// As it was made, times this; above 1 it burns.
    Tint(Vec3),
    /// All of it this light, seen from any side.
    Light(Vec3),
    /// Light you can see through.
    Haze(Vec3),
    /// Like polished metal.
    Metal(Vec3),
}
```

How a shape is colored when it is put somewhere.

```rust
pub fn deep(c: Vec3) -> Vec3
```

The color light needs to still look like `c` on the screen: what is bright washes out, so it
starts out deeper, and very bright light is held back a little.

```rust
pub type Sky = Arc<dyn Fn(Vec3) -> Vec3 + Send + Sync>;
```

What is seen in a direction: how much of each light comes from there.

```rust
pub struct Air {
    /// Two skies with the same name are the same; they are kept by it. Those whose first word is the
    /// same are one that goes on changing: it is not waited for.
    pub name: String,
    pub sky: Sky,
    pub sun_from: Vec3,
    pub sun: Vec3,
    pub lux: f32,
    /// How much light comes from all of the sky.
    pub fill: f32,
    pub fog: Vec3,
    pub fog_far: f32,
    pub shadow_far: f32,
}
```

What the world is seen through and lit by.

```rust
pub struct Eye;
```

```rust
pub struct Built;
```

Whatever belongs to the place being played in; goes when a new one is built.

```rust
pub struct Easel {
    /// Darkens corners and where things touch, at the highest quality.
    pub corners: bool,
    pub air: Option<Air>,
    /// Where the camera is.
    pub eye: Transform,
    /// Sideways, in degrees; from the settings unless a game widens it.
    pub wider: f32,
    /// How tall the view is now, in radians.
    pub fov: f32,
    /// 0..1: brightness of the picture, for fades.
    pub dim: f32,
    /// The part of the window the world is drawn in, as shares of it: its corner and its size.
    /// None is all of it.
    pub frame: Option<Rect>,
    /// So many metres from top to bottom and nothing smaller with distance, as on a drawing.
    /// None sees as eyes do.
    pub flat: Option<f32>,
    /// How much is seen through what is put from now on, until this is set again: 0 is solid, 1 is
    /// not there. For what stands in the way. Its shadow stays.
    pub sheer: f32,
    /// How much is missing of the light on what is put from now on, until this is set again: 0 is
    /// nothing, 1 is all of it. For what stands in a cave. What shines by itself still does.
    pub gloom: f32,
    /// What is put down from now on throws no shadow: what somebody holds before their own eyes.
    pub airy: bool,
    /// How many times as wide as tall the window is.
    pub aspect: f32,
    /// The eye is far from everything: no shadows are kept finer for what is right before it.
    pub aloof: bool,
    // and private fields
}
```

* `pub fn shape(&mut self, name: impl Into<String>, sculpt: Sculpt)` - Gives a shape a name. Do this once.
* `pub fn knows(&self, name: &str) -> bool`
* `pub fn forget(&mut self, name: &str)` - This shape is not needed any more.
* `pub fn put(&mut self, name: &str, at: Transform, paint: Paint)` - This frame, that shape stands here.
* `pub fn put_light(&mut self, name: &str, at: Transform, paint: Paint)` - The same without a shadow, for small or bright things.
* `pub fn put_bent(&mut self, name: &str, at: Transform, bones: Vec<Transform>, paint: Paint, shadow: bool)` - This frame, a skin made with [`Sculpt::over`] stands here, and each bone is turned and moved so from where it is at rest.
* `pub fn beam(&mut self, from: Vec3, to: Vec3, thick: f32, paint: Paint)` - A bar of light between two points.
* `pub fn lamp(&mut self, at: Vec3, color: Vec3, power: f32, reach: f32)` - This frame, light comes from here. The strongest near the camera are kept.
* `pub fn spot(&mut self, at: Vec3, to: Vec3, color: Vec3, power: f32, reach: f32, wide: f32)` - A floodlight that throws shadows, from here to there, `wide` in radians. The first two asked for are lit.
* `pub fn clear(&mut self)` - Takes down what was built before.
* `pub fn build(&mut self, sculpt: Sculpt)` - Puts something up to stay.
* `pub fn sweep(&mut self) -> usize` - Throws away what waits to be drawn and says how many things that were: for weighing a game where there is no screen.
* `pub fn seen(&self, at: Vec3, size: f32) -> bool` - Whether something this large could be in the picture (or its shadow, with some room added).
* `pub fn sky_ready(&self) -> bool`

```rust
pub fn apart(mesh: Mesh, piece: f32) -> Vec<Mesh>
```

Cuts a large mesh into squares as seen from above, so that what is out of sight costs nothing.

```rust
pub fn still(
    draw: impl FnOnce(&mut Easel),
    root: Entity,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
)
```

Stands up what `draw` puts, once and for good, under `root`: for a look at a game's own things
from outside of the game.

```rust
pub fn around(n: usize) -> impl Iterator<Item = (f32, Vec3)>
```

Points around a circle, for building round things.

```rust
pub fn facing(at: Vec3, way: Vec3) -> Transform
```

Turned to face along a direction (-Z forward, as cameras do).

```rust
pub fn turn(from: f32, to: f32) -> f32
```

The shorter way round from one angle to another.

```rust
pub struct EaselPlugin;
```


## `oz_arcade::film`

Films a game from a script (see [`crate::script`]): `film name` writes every frame from then on
to `name.rgb` and everything heard to `name.txt`, `cut` ends it, `caption WORDS` puts words over
the picture. Frames are as many pixels as the window, three bytes each, thirty a second; a pipe
of that name works too, so a film need not fit on the disk before it is made small.

```rust
pub struct Film { /* private fields */ }
```

What is being filmed, and the words over it.

* `pub fn rolling(&self) -> bool`
* `pub fn roll(&mut self, dir: &Path, name: &str)` - Starts a film in this folder.
* `pub fn cut(&mut self)`
* `pub fn say(&mut self, words: String, size: f32)` - Words over the picture from now on; none takes them away.


## `oz_arcade::face`

The lettering of the arcade games: strokes on a small grid, thickened and leaned over in code.

```rust
pub struct Faces {
    pub text: Handle<Font>,
    /// Heavy and leaning: titles and clocks.
    pub loud: Handle<Font>,
}
```

```rust
pub fn long(text: &str, tall: f32, loud: bool) -> f32
```

How wide words are in one of the two faces, when they are this tall.

```rust
pub fn install(app: &mut App)
```


## `oz_arcade::game`

What a game says about itself. One at a time: the shelf may run several, one after another.

```rust
pub struct Deed {
    /// Its name in the settings file.
    pub id: &'static str,
    /// And on the controls screen.
    pub title: &'static str,
    /// What it is good for, on the page that teaches the game. Empty: not taught.
    pub about: &'static str,
    pub keys: [Option<Bind>; 2],
    pub pad: Option<GamepadButton>,
}
```

One thing a player can do.

```rust
pub struct Noise {
    pub seconds: f32,
    pub make: fn(&mut Mix),
    pub wet: f32,
    pub tail: f32,
}
```

One sound: how it is made, how much of the place comes back with it, and for how long.

```rust
pub struct Game {
    pub title: &'static str,
    /// Folder of its settings, and what the local network is asked for.
    pub id: &'static str,
    pub tagline: &'static str,
    pub port: u16,
    /// Goes up when old and new games would not understand each other.
    pub version: u16,
    /// The world goes on for good: there is no round to start again or to end from the pause menu.
    pub endless: bool,
    /// Players in a room.
    pub most: usize,
    pub accent: Vec3,
    /// Walking, pausing and talking: [`crate::controls::COMMON`], or the same seven on other keys.
    pub common: &'static [Deed; 7],
    /// The mouse stays a pointer while playing (a game seen from above) instead of turning the view.
    pub pointer: bool,
    /// What the game does, beside the [`crate::controls`] every game has.
    pub deeds: &'static [Deed],
    /// Its own settings; tab 0 is theirs.
    pub options: &'static [Opt],
    /// The first plays in the menus.
    pub songs: &'static [Song],
    pub sounds: &'static [Noise],
    /// Sounds that never stop, heard as loud as [`crate::speaker::Speaker::hum`] says.
    pub hums: &'static [Noise],
    /// Indices into `sounds` for the menus: move, accept, back, deny.
    pub clicks: [usize; 4],
    /// Colors a player can wear.
    pub colors: &'static [Vec3],
    /// What is chosen before playing (mode, level, ...), changed by whoever hosts.
    pub setup: fn(&World) -> Vec<Item<Act>>,
    /// What each player chooses alone, in the same place (a ship, ...).
    pub own: fn(&World) -> Vec<Item<Act>>,
    /// Words about what is chosen.
    pub brief: fn(&World) -> Vec<Line>,
    /// Who plays with whom, as columns of cards beside the list; none: a game without teams.
    pub board: fn(&World) -> Vec<(crate::ui::Column, Vec<Item<Act>>)>,
    /// Pages of its own, by number.
    pub page: fn(&World, u8) -> View<Act>,
    /// More things on the title page.
    pub extras: &'static [(&'static str, Act)],
    /// A choice on one of its pages was pressed (`by` = 0) or turned.
    pub act: fn(&mut World, u16, i32),
    /// The choices as they are sent to everyone in a room, and taken over from there.
    pub pack: fn(&World) -> Vec<u8>,
    pub unpack: fn(&mut World, &[u8]),
}
```

```rust
pub fn install(game: &'static Game)
```

Call before anything else here, each time a game begins.

```rust
pub fn game() -> &'static Game
```

```rust
pub fn deed(action: Do) -> Option<&'static Deed>
```


## `oz_arcade::hud`

Words, numbers and bars over the picture. Ask for them every frame; what stays the same
costs nothing. Laid out for 1280 by 720, and grows with the window.

```rust
pub enum At {
    TopLeft,
    Top,
    TopRight,
    Left,
    Middle,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
    /// A share of the screen, 0..1 each way.
    Share(Vec2),
}
```

Where a thing hangs; its offset goes right and down from there.

```rust
pub struct Pixels {
    /// How many are side by side, and how many rows there are.
    pub size: UVec2,
    /// Red, green, blue and how much each covers, as on the screen.
    pub all: Vec<[u8; 4]>,
}
```

Pixels of a picture, a row after another, from the top down.

```rust
pub struct Hud {
    /// Size of the area in the units everything is given in.
    pub area: Vec2,
    /// The part of the window it is laid over, as shares of it; none is all of it.
    pub frame: Option<Rect>,
    // and private fields
}
```

* `pub fn blank(area: Vec2) -> Self` - An empty one for a window of this size, as it is before anything is drawn: for tests.
* `pub fn grow(&self) -> f32` - How much larger everything is drawn than it is asked for. Things hung from an [`At::Share`] are not, so whoever hangs them multiplies by this.
* `pub fn inward(&self, at: At, point: Vec2) -> Vec2` - Where a point of the window is, counted from where things hang that hang there.
* `pub fn over(&self, at: At, off: Vec2, size: Vec2, point: Vec2) -> bool` - Is this point of the window over that area? In the units of [`Hud::area`].
* `pub fn on_page(&mut self)` - What follows this frame belongs to the page that is open: it is shown with it, and is not made larger or fainter by the settings for the numbers.
* `pub fn word(&mut self, at: At, off: Vec2, size: f32, ink: Vec3, text: impl Into<String>)`
* `pub fn loud(&mut self, at: At, off: Vec2, size: f32, ink: Vec3, text: impl Into<String>)`
* `pub fn write(&mut self, at: At, off: Vec2, size: f32, ink: Vec3, alpha: f32, text: impl Into<String>, loud: bool)`
* `pub fn lean(&mut self, at: At, off: Vec2, size: f32, ink: Vec3, alpha: f32, text: impl Into<String>, loud: bool, lean: f32)` - The same, but leaning as asked: 0 grows to the right, 0.5 both ways, 1 to the left.
* `pub fn plate(&mut self, at: At, off: Vec2, size: Vec2, ink: Vec3, alpha: f32, round: f32)` - A filled shape by its top left corner.
* `pub fn picture(&mut self, at: At, off: Vec2, size: Vec2, alpha: f32, key: u64, paint: impl FnOnce() -> Pixels)` - A picture of pixels by its top left corner. It is made only the first time its key is seen, so what is different needs another key: a hash of what is on it.
* `pub fn rim(&mut self, at: At, off: Vec2, size: Vec2, ink: Vec3, alpha: f32, round: f32, thick: f32)` - The edge of a shape by its top left corner, this thick.
* `pub fn rise(&mut self)` - What is asked for from now on lies over everything so far, words too.
* `pub fn disc(&mut self, at: At, off: Vec2, radius: f32, ink: Vec3, alpha: f32, ring: f32)` - A circle by its middle: filled, or a ring this thick.
* `pub fn diamond(&mut self, at: At, off: Vec2, radius: f32, ink: Vec3, alpha: f32)` - A square standing on its corner, by its middle.
* `pub fn tick(&mut self, at: At, off: Vec2, size: Vec2, ink: Vec3, alpha: f32, turn: f32)` - A bar by its middle, turned.
* `pub fn bar(&mut self, at: At, off: Vec2, size: Vec2, k: f32, ink: Vec3)`
* `pub fn image(&mut self, at: At, off: Vec2, size: Vec2, image: &Handle<Image>, ink: Vec3, alpha: f32)` - A picture by its top left corner, its colors times `ink`.
* `pub fn spot(&self, at: At, off: Vec2) -> Vec2` - Where on the screen (in the units of [`Hud::area`]) a thing hung there begins, for the mouse.
* `pub fn grown(&self) -> f32` - How much larger than written everything is drawn: the player's setting.
* `pub fn flash(&mut self, ink: Vec3, strength: f32)` - The whole screen lights up for a moment.
* `pub fn toast(&mut self, text: impl Into<String>, ink: Vec3)` - A line that stays a few seconds in the middle of the screen.
* `pub fn hush(&mut self)`
* `pub fn find(&self, eye: &Transform, fov: f32, p: Vec3) -> Option<Vec2>` - Where a point of the world is on the screen, 0..1; none if it is behind.
* `pub fn toward(&self, eye: &Transform, fov: f32, p: Vec3) -> (Vec2, bool)` - The same for something to walk to: where it is on the screen and true, or where at the rim one has to turn to and false.

```rust
pub struct HudPlugin;
```


## `oz_arcade::options`

Every setting there is, in one table: the settings screen, saving and loading all read it.

```rust
pub enum Shape {
    /// Lowest, highest, step.
    Slide(f32, f32, f32),
    Switch,
    Pick(&'static [&'static str]),
}
```

```rust
pub struct Opt {
    /// Its name in the settings file and in the code.
    pub id: &'static str,
    pub tab: usize,
    pub title: &'static str,
    pub about: &'static str,
    pub shape: Shape,
    pub usual: f32,
}
```

* `pub fn shown(&self, s: &Settings) -> String`
* `pub fn along(&self, s: &Settings) -> Option<f32>` - 0..1 along its range, for a bar.
* `pub fn slide_to(&self, s: &mut Settings, k: f32)`
* `pub fn step(&self, s: &mut Settings, by: i32)` - One step up or down; switches and picks go round.
* `pub fn fit(&self, v: f32) -> f32`

```rust
pub const TABS: [&str; 7];
```

```rust
pub const fn slide(
    id: &'static str,
    tab: usize,
    title: &'static str,
    range: (f32, f32, f32),
    usual: f32,
    about: &'static str,
) -> Opt
```

```rust
pub const fn switch(
    id: &'static str,
    tab: usize,
    title: &'static str,
    usual: bool,
    about: &'static str,
) -> Opt
```

```rust
pub fn all() -> impl Iterator<Item = &'static Opt>
```

```rust
pub fn find(id: &str) -> Option<&'static Opt>
```


## `oz_arcade::pair`

Two machines in one test: the rules of a game run on a host and a guest who talk over real
sockets, without windows, and much faster than life.

```rust
pub struct Pair {
    pub host: World,
    pub guest: World,
    /// Seconds a frame.
    pub step: f32,
}
```

* `pub fn new(game: &'static Game, dress: impl Fn(&mut World)) -> Self` - Both in one room, set up by `dress` (which adds the game's resources), and a round begun.
* `pub fn until(&mut self, frames: u32, mut frame: impl FnMut(&mut World), done: impl Fn(&Self) -> bool)` - Runs `frame` on each until `done`; fails after so many frames.

```rust
pub fn once<M>(world: &mut World, system: impl IntoSystem<(), (), M>)
```

Runs one system of a game.


## `oz_arcade::robot`

Iron Town's robot for any arcade game: its shapes, and how it runs, leaps, slides and waves.

[`shapes`] once, then [`draw`] with a [`Stance`] each frame. The casing and the lights take the
player's own color.

```rust
pub enum Piece {
    Hips,
    Thigh,
    Shin,
    Torso,
    Head,
    Arm,
    Hand,
}
```

```rust
pub fn shapes(easel: &mut Easel)
```

```rust
pub struct Stance {
    pub hip: f32,
    /// The whole robot, tipped over around its hips.
    pub tip: f32,
    pub lean: f32,
    pub twist: f32,
    /// Thigh and shin, left then right.
    pub legs: [(f32, f32); 2],
    /// Upper arm forward, out to the side, and the elbow's bend.
    pub arms: [(f32, f32, f32); 2],
    pub nod: f32,
    pub face: usize,
}
```

How the joints stand. Angles are around X: forward is positive for legs and arms.

* `pub fn run(p: f32, k: f32) -> Self` - Running: `p` turns once in two steps, `k` is 0 standing and 1 at full speed.
* `pub fn leap(rising: bool) -> Self`
* `pub fn slide() -> Self`
* `pub fn hang(kick: f32) -> Self`
* `pub fn fall(t: f32) -> Self`
* `pub fn wave(t: f32) -> Self`

```rust
pub fn piece(easel: &mut Easel, piece: Piece, at: Transform, color: Vec3, shadow: bool)
```

One loose piece, for hands seen by their owner.

```rust
pub fn crown(place: Transform, s: &Stance) -> Transform
```

The top of its head when it stands like that, for hats. Looks along -Z.

```rust
pub fn draw(
    easel: &mut Easel,
    place: Transform,
    s: &Stance,
    color: Vec3,
) -> [Transform; 2]
```

Draws it with its feet at `place`; gives back where its hands are, left then right.


## `oz_arcade::room`

Playing together, straight from one computer to another - or alone, which is hosting with
nobody else in the room. A game never asks which: it [`Room::say`]s what its player did,
the host [`Room::hear`]s it, [`Room::tell`]s everyone what came of it, and
[`Room::publish`]es all it knows a few times a second.

```rust
pub struct Seat {
    pub id: u8,
    pub name: String,
    pub color: u8,
    pub ready: bool,
    /// False while their line is broken.
    pub here: bool,
    /// Milliseconds there and back.
    pub ping: u16,
}
```

```rust
pub trait Blend: Clone {
    fn blend(&self, to: &Self, k: f32) -> Self;
}
```

Can be shown between two moments.

```rust
pub struct Room {
    pub me: u8,
    /// Alone and in a menu: the clock stands still.
    pub paused: bool,
    /// Who said what, and how long ago.
    pub talk: Vec<(String, String, f32)>,
    /// Something to tell the player.
    pub note: Option<String>,
    pub found: Vec<Found>,
    // and private fields
}
```

* `pub fn hosting(&self) -> bool` - This machine runs what is shared.
* `pub fn online(&self) -> bool`
* `pub fn joining(&self) -> bool`
* `pub fn seats(&self) -> &[Seat]`
* `pub fn seat(&self, id: u8) -> Option<&Seat>`
* `pub fn here(&self) -> impl Iterator<Item = u8>` - Those whose line holds, me too.
* `pub fn name(&self, id: u8) -> String`
* `pub fn color(&self, id: u8) -> Vec3`
* `pub fn round(&self) -> u32` - Goes up with every start; a game sets everything out anew when it changes.
* `pub fn playing(&self) -> bool`
* `pub fn time(&self) -> f64` - Seconds since this round began, the same for everybody. Below zero: not yet.
* `pub fn say<T: Serialize>(&mut self, what: &T)` - Something my player did that others must know.
* `pub fn hear<T: DeserializeOwned>(&mut self) -> Vec<(u8, T)>` - The host: what players said since last time.
* `pub fn tell<T: Serialize>(&mut self, what: &T)` - The host: to everyone, me too.
* `pub fn news<T: DeserializeOwned>(&mut self) -> Vec<T>`
* `pub fn pose<T: Serialize>(&mut self, what: &T)` - Where my player is. Call every frame; it is sent as often as it needs to be.
* `pub fn newest<T: DeserializeOwned>(&self) -> Vec<(u8, T)>` - The last that each of the others sent with [`Room::pose`], as it came.
* `pub fn others<T: Blend + DeserializeOwned>(&self) -> Vec<(u8, T)>` - Everyone else, smoothed.
* `pub fn publish<T: Serialize>(&mut self, all: impl FnOnce() -> T)` - The host: all there is to know. Asked for only when it is time to send it.
* `pub fn learn<T: DeserializeOwned>(&mut self) -> Option<(f32, T)>` - A guest: the newest of those, once each, and how old it is.
* `pub fn alone(&mut self, settings: &Settings)`
* `pub fn open(&mut self, settings: &mut Settings, local: bool) -> bool` - `local`: only this computer (tests).
* `pub fn join(&mut self, target: &str, settings: &mut Settings)`
* `pub fn code(&self) -> Option<&str>`
* `pub fn port(&self) -> Option<u16>`
* `pub fn progress(&self) -> Option<&'static str>` - How joining gets on.
* `pub fn look_around(&mut self)`
* `pub fn leave(&mut self)`
* `pub fn set_up(&mut self, setup: Vec<u8>)` - The host changed what will be played. Everyone has to be ready anew.
* `pub fn setup(&self) -> &[u8]`
* `pub fn ready(&mut self, yes: bool)`
* `pub fn am_ready(&self) -> bool`
* `pub fn all_ready(&self) -> bool` - Everyone else said they are.
* `pub fn dress(&mut self, settings: &Settings)`
* `pub fn start(&mut self, wait: f64)` - The host: begin, so many seconds from now.
* `pub fn finish(&mut self)` - The host: back to the room, everybody.
* `pub fn send_away(&mut self, id: u8)` - The host: sends somebody out of the room.
* `pub fn chat(&mut self, text: &str)`
* `pub fn poll(&mut self, dt: f32, settings: &Settings)`
* `pub fn settled(&self) -> bool` - The clock is right (a guest needs a moment to find out).
* `pub fn mending(&self) -> bool`

```rust
pub fn poll(mut room: ResMut<Room>, settings: Res<Settings>, time: Res<Time<Real>>)
```


## `oz_arcade::save`

What is kept between sessions: settings, and how far a player has got. Plain text files, each
replaced whole so a crash never leaves half of one.

```rust
pub fn home() -> Option<PathBuf>
```

`OPNIX_HOME` moves everything (tests, screenshots, a USB stick).

```rust
pub struct Settings {
    pub name: String,
    pub color: u8,
    /// The code of the room opened here, kept so friends can use it again, and the last joined.
    pub room_code: String,
    pub last_room: String,
    /// Who this is to a host, so a broken line finds its seat again.
    pub token: u64,
    pub controls: ActionMap<Do>,
    // and private fields
}
```

* `pub fn fresh() -> Self`
* `pub fn get(&self, id: &str) -> f32`
* `pub fn on(&self, id: &str) -> bool`
* `pub fn pick(&self, id: &str) -> usize`
* `pub fn set(&mut self, id: &'static str, v: f32)`
* `pub fn reset(&mut self, tab: usize)` - A whole tab back to how it came.
* `pub fn shown_name(&self) -> String`
* `pub fn write(&self) -> String`
* `pub fn read(text: &str) -> Self`
* `pub fn load() -> Self`
* `pub fn save(&self)`

```rust
pub fn clean_name(name: &str) -> String
```

```rust
pub struct Profile(BTreeMap<String, i64>);
```

Numbers a game keeps: best times, what is open, what was met.

* `pub fn get(&self, key: &str) -> i64`
* `pub fn has(&self, key: &str) -> bool`
* `pub fn set(&mut self, key: &str, v: i64)`
* `pub fn most(&mut self, key: &str, v: i64) -> bool` - Keeps the higher one; true if this is news.
* `pub fn least(&mut self, key: &str, v: i64) -> bool` - Keeps the lower one; true if this is news.
* `pub fn load() -> Self`
* `pub fn save(&self)`


## `oz_arcade::script`

Drives a game from a script, for pictures and for checking it without hands:
`OZ_SCRIPT="wait 1; key Enter; shot title" OZ_SHOTS=dir reflex`. One frame is a thirtieth of
a second here however long it takes to draw; with `OZ_REAL=1` the clock on the wall counts (for
playing over a real line, which does not hurry with us). A game adds words of its own with [`Words`].

`film name` keeps every picture from then on until `cut`, and what was heard ([`crate::film`]).

```rust
pub struct Words(pub Vec<(&'static str, fn(&mut World, &[f32]))>);
```

A game's own words for scripts.

```rust
pub fn install(app: &mut App)
```


## `oz_arcade::sfx`

What sound effects are made of: decaying tones, bells, moving noise, and the place they
are heard in.

```rust
pub struct Mix {
    pub out: Vec<f32>,
    pub rng: Rng,
}
```

* `pub fn new(seconds: f32) -> Self`
* `pub fn each(&mut self, from: f32, f: impl Fn(f32, f32) -> f32)`
* `pub fn strike(&mut self, from: f32, gain: f32, tones: &[(f32, f32, f32)])` - A struck thing: tones dying at their own speeds.
* `pub fn bell(&mut self, from: f32, hz: f32, gain: f32, decay: f32)`
* `pub fn sweep(&mut self, from: f32, gain: impl Fn(f32) -> f32, centre: impl Fn(f32) -> f32, ring: f32)` - Noise through a moving window: `centre(t)` in hertz.

```rust
pub fn space(dry: &[f32], wet: f32, tail: f32) -> Vec<f32>
```

Where a sound happens: the first echoes off what is near, then a short tail, wider than it began.

```rust
pub const C5: f32 = 523.25;
```

```rust
pub fn semis(n: f32) -> f32
```


## `oz_arcade::shell`

The screens around a game: title, rooms, settings, controls, pause. Each is a [`View`] made
anew every frame from what is true, and drawn again only when it came out different.

```rust
pub enum Page {
    Title,
    /// What will be played, and with whom.
    Setup,
    Online,
    Typing(Field),
    /// By tab; the last two are the keys and the buttons.
    Settings(usize),
    HowTo,
    Pause,
    /// Asks once more before something that cannot be taken back: see [`Shell::sure`].
    Sure,
    /// One of the game's own.
    Game(u8),
}
```

```rust
pub enum Field {
    Name,
    Code,
    Chat,
    /// Something the game asked for; it finds what was typed in [`Shell::written`].
    Own(u8),
}
```

```rust
pub enum Act {
    None,
    Go(Page),
    Back,
    /// Alone, choosing what to play.
    Alone,
    Open,
    Rejoin,
    Found(usize),
    LookAround,
    Copy,
    Begin,
    Ready,
    Leave,
    Color,
    Restart,
    EndRound,
    Opt(usize),
    Reset(usize),
    Bind(u8, bool),
    Key(char),
    Erase,
    Done,
    Quit,
    /// What the page before asked about: yes.
    Yes,
    /// One of the game's own, handed to [`crate::game::Game::act`].
    Own(u16),
}
```

```rust
pub struct Shell {
    /// A page of the game's own that comes up when this round is over.
    pub results: Option<u8>,
    /// What was typed for the game: which field, and the words. For it to take.
    pub written: Option<(u8, String)>,
    /// What a field of the game's own is called.
    pub asks: String,
    pub accent: Vec3,
    /// A desk with buttons of its own is open: the pointer stays free, and no page comes up here.
    pub desk: bool,
    /// While playing there is something to click on.
    pub free: bool,
    /// BACK and the letters of the keyboard are the game's own just now; START still pauses.
    pub claims: bool,
    // and private fields
}
```

* `pub fn busy(&self) -> bool` - Something is open: hands are for the menu.
* `pub fn covers(&self) -> bool`
* `pub fn page(&self) -> Option<Page>`
* `pub fn go(&mut self, page: Page)`
* `pub fn close(&mut self)`
* `pub fn show(&mut self, pages: &[Page])` - These, one behind the other.
* `pub fn back(&mut self)`
* `pub fn say(&mut self, note: impl Into<String>)`
* `pub fn sure(&mut self, question: impl Into<String>, about: impl Into<String>, act: Act)` - Asks before it does something that cannot be taken back: `act` is done after a yes.
* `pub fn cursor(&self) -> usize` - Which thing on the page is under the cursor, so a page can say more about it.
* `pub fn at(&self) -> usize` - Which choice of the page is marked: for pages that tell more about it.
* `pub fn told(&self) -> String` - For scripts: where we are and what is on it.

```rust
pub const START_IN: f64 = 2.5;
```

Everyone gets this long to look around before a round begins.

```rust
pub fn away(
    mut focus: MessageReader<WindowFocused>,
    mut pads: MessageReader<GamepadConnectionEvent>,
    menu: Res<Menu>,
    room: Res<Room>,
    settings: Res<Settings>,
    mut shell: ResMut<Shell>,
)
```

Nobody loses a game because a message came up or a battery ran out: alone, it pauses.
(With others it cannot: there the line goes on and so does the game.)

```rust
pub fn run(world: &mut World)
```

All of it, once a frame.

```rust
pub struct Heard(bevy::ecs::message::MessageCursor<KeyboardInput>);
```

How far text events have been read.

```rust
pub const TAB_ACT: u16 = u16::MAX;
```

A game's page with tabs hears of them as its act 65535: `by` is ±101 for the next or last, or
the tab's number plus one.

```rust
pub const EXTRA_ACT: u16 = u16::MAX - 1;
```

A game's page whose `foot` names [`Menu::extra`] or [`Menu::other`] hears of those buttons as
these acts; `by` is which thing is under the cursor.

```rust
pub const OTHER_ACT: u16 = u16::MAX - 2;
```


## `oz_arcade::sky`

Skies and what they are made of: noise, stars, cube maps to look at and the light they cast.
A game says what is seen in a direction ([`sky_maps`]); everything else follows.

```rust
pub fn color(v: Vec3) -> Color
```

```rust
pub fn hash(p: IVec3, seed: u32) -> f32
```

```rust
pub fn noise(p: Vec3, seed: u32) -> f32
```

```rust
pub fn fbm(mut p: Vec3, seed: u32, octaves: u32) -> f32
```

```rust
pub fn step(a: f32, b: f32, x: f32) -> f32
```

```rust
pub fn stars(d: Vec3, density: f32) -> Vec3
```

```rust
pub fn cube(size: usize, at: &(dyn Fn(Vec3) -> Vec3 + Sync)) -> Vec<Vec<Vec3>>
```

All six faces, worked out side by side.

```rust
pub fn look_up(cube: &[Vec<Vec3>], size: usize, d: Vec3) -> Vec3
```

```rust
pub struct SkyMaps {
    pub sky: Image,
    pub specular: Image,
    pub diffuse: Image,
}
```

```rust
pub fn sky_maps(sky: &(dyn Fn(Vec3) -> Vec3 + Sync), size: usize) -> SkyMaps
```

The sky to look at, and the light it casts, sharp to blurred.

```rust
pub fn with_mips(mut pixels: Vec<u8>, size: usize, format: TextureFormat) -> Image
```

Makes smaller and smaller copies, so far-off tiles do not shimmer.


## `oz_arcade::song`

The synthesiser behind the music. A [`Song`] is written as a tune, chords and a way of
playing; [`render`] turns it into two layers that play together: the tune, and the drive
(drums and bass) that swells when things get hot.

```rust
pub const RATE: u32 = 44_100;
```

```rust
pub struct Song {
    pub name: &'static str,
    /// Where it is played: each game numbers its own places.
    pub home: u8,
    pub bpm: f32,
    /// Midi note of the key.
    pub key: i32,
    pub scale: [i32; 7],
    /// Scale degree of each bar's chord (1-7).
    pub chords: [i32; 8],
    /// Eight bars of eighth notes: 1-7, a-g an octave up, `-` hold, `.` rest.
    pub tune: [&'static str; 8],
    pub lead: Lead,
    pub arp: [usize; 8],
    pub arp_voice: Lead,
    pub beat: Beat,
    /// 0..1: how hard the bass bites.
    pub grit: f32,
    /// Offbeat bass, or a driving run of eighths.
    pub pump: bool,
    pub seed: u64,
    /// A second tune and its chords, four bars played twice. (Songs without one go up high instead.)
    pub other: Option<([i32; 4], [&'static str; 4])>,
    pub pad: Pad,
    /// 0..1: how late the notes between the beats come.
    pub swing: f32,
}
```

```rust
pub const PLAIN: Song;
```

What a song has unless it says otherwise.

```rust
pub enum Pad {
    Warm,
    Choir,
    Organ,
    Glass,
}
```

```rust
pub enum Lead {
    Saw,
    Bell,
    Pluck,
    Square,
    /// A plucked string.
    String,
    Organ,
    Flute,
    Brass,
    Marimba,
    Chip,
}
```

```rust
pub enum Beat {
    Soft,
    House,
    Wave,
    Half,
    Factory,
    Trance,
    /// Fast and broken up.
    Break,
    Funk,
    Disco,
    Trap,
    Drums,
}
```

```rust
pub const MAJOR: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
```

```rust
pub const LYDIAN: [i32; 7] = [0, 2, 4, 6, 7, 9, 11];
```

```rust
pub const MINOR: [i32; 7] = [0, 2, 3, 5, 7, 8, 10];
```

```rust
pub const DORIAN: [i32; 7] = [0, 2, 3, 5, 7, 9, 10];
```

```rust
pub const PHRYGIAN: [i32; 7] = [0, 1, 3, 5, 7, 8, 10];
```

```rust
pub const MIXO: [i32; 7] = [0, 2, 4, 5, 7, 9, 10];
```

```rust
pub const HARMONIC: [i32; 7] = [0, 2, 3, 5, 7, 8, 11];
```

```rust
pub fn render(song: &Song) -> [Vec<f32>; 2]
```

The tune and the drive, each as interleaved stereo.

```rust
pub fn render_round(song: &Song) -> [Vec<f32>; 2]
```

Only the eight bars as they are written, going round: what somebody who writes them wants to
hear, and made in a fraction of the time.

```rust
pub fn blend(layers: &[Vec<f32>; 2], drive: f32) -> Vec<f32>
```

Both layers as one, with so much of the drive (0..1).

```rust
pub fn strike(song: &Song, voice: Lead, steps: &[i32]) -> Vec<f32>
```

A few notes of the scale at once, as one of its players plays them: 0 is the first step.

```rust
pub fn wav(samples: &[f32], channels: u16) -> Vec<u8>
```

A sound file of 16-bit samples.


## `oz_arcade::sparks`

Sparks, smoke, rings, streaks and lightning: thousands of small things as one mesh.

```rust
pub struct Spark {
    pub at: Vec3,
    pub vel: Vec3,
    pub color: Vec3,
    pub size: f32,
    /// How much it grows over its life (1: to twice the size).
    pub grow: f32,
    pub life: f32,
    pub fall: f32,
    pub drag: f32,
    /// Drawn out along its way: seconds of it.
    pub tail: f32,
    /// Covers what is behind it instead of adding light.
    pub smoke: bool,
}
```

```rust
pub struct Sparks {
    pub rng: Rng,
    // and private fields
}
```

* `pub fn way(&mut self) -> Vec3`
* `pub fn add(&mut self, s: Spark)`
* `pub fn burst(&mut self, at: Vec3, color: Vec3, count: usize, speed: f32)` - Flies apart in all directions.
* `pub fn spray(&mut self, at: Vec3, way: Vec3, color: Vec3, count: usize, speed: f32, wide: f32)` - Along a direction, in a cone.
* `pub fn puff(&mut self, at: Vec3, color: Vec3, count: usize, size: f32)`
* `pub fn flash(&mut self, at: Vec3, color: Vec3, size: f32, life: f32)` - A ball of light, there and gone.
* `pub fn blast(&mut self, at: Vec3, color: Vec3, size: f32)` - Fire, smoke and pieces.
* `pub fn hoop(&mut self, at: Vec3, axis: Vec3, color: Vec3, reach: f32, life: f32)` - A circle running outwards.
* `pub fn line(&mut self, from: Vec3, to: Vec3, color: Vec3, width: f32)` - Only this frame: a soft line.
* `pub fn mark(&mut self, at: Vec3, reach: f32, color: Vec3, strength: f32)` - Only this frame: a stain on level ground that fades towards its edge. `strength` 1 covers it.
* `pub fn bolt(&mut self, from: Vec3, to: Vec3, color: Vec3, width: f32)` - Only this frame: a crooked one.
* `pub fn clear(&mut self)`

```rust
pub struct SparksPlugin;
```


## `oz_arcade::speaker`

What is heard: sounds where they happen, a few that never stop, and songs that fade into
each other with drums that come in as it gets hot.

```rust
pub struct Trial {
    pub wav: Vec<u8>,
    /// Goes round until something else is tried out in its place.
    pub round: bool,
    /// How loud, of what the player's own volume allows.
    pub volume: f32,
}
```

Something tried out in an editor: a file as [`wav`] makes it.

```rust
pub const TRIALS: usize = 2;
```

So many things can be tried out beside each other: a song, and the note one adds to it.

```rust
pub struct Speaker {
    /// Which of the game's songs, and how much of its drums (0..1).
    pub song: usize,
    pub drive: f32,
    /// Quieter under menus.
    pub hush: bool,
    /// How far a sound carries, in metres, at half its loudness.
    pub carry: f32,
    // and private fields
}
```

* `pub fn learn(&mut self, sound: usize, wav: Vec<u8>)` - A sound made while the game runs, as the file [`wav`] makes. Numbers from the end of the game's own list on; one learnt again is another from now on.
* `pub fn learn_song(&mut self, song: usize, what: Song)` - A song made while the game runs, or changed.
* `pub fn audition(&mut self, place: usize, what: Trial)` - Tries something out, in place of what is tried out there now. Only the player's volume has a say in how loud it is, and not how loud they want music or sounds in a game.
* `pub fn hold(&mut self, place: usize)` - Ends what is tried out there.
* `pub fn heard(&self, place: usize) -> Option<f32>` - Where what is tried out there has got to, in seconds since it began; none when nothing is.
* `pub fn lost(&self) -> bool` - Nothing can be heard at all: there is nothing in this computer to play it.
* `pub fn play(&mut self, sound: usize)`
* `pub fn play_as(&mut self, sound: usize, volume: f32, pitch: f32)`
* `pub fn at(&mut self, sound: usize, at: Vec3, volume: f32, pitch: f32)` - Somewhere: quieter far off, and from its side.
* `pub fn hum(&mut self, n: usize, volume: f32, pitch: f32)` - How loud and how high one of the game's endless sounds is, from now on.
* `pub fn quiet(&mut self)`

```rust
pub fn clip(noise: &Noise) -> Vec<u8>
```

One sound as a WAV file, for whoever plays it without this game's [`Speaker`].

```rust
pub struct SpeakerPlugin;
```

```rust
pub fn check(game: &crate::game::Game)
```

For a game's tests: every sound is heard, none breaks up, and songs are written right.


## `oz_arcade::ui`

Draws a [`View`]: a title, things to choose from and a panel of words. Screens describe what
they show; how it looks, scrolls and answers the mouse is all here.

```rust
pub struct Button;
```

Something to press.

```rust
pub const INK: Vec3 = Vec3::ONE;
```

```rust
pub const DIM: Vec3 = Vec3::new(0.67, 0.72, 0.79);
```

What matters less, and what is locked. Still to be read (see the test).

```rust
pub enum Shape {
    /// One under the other.
    List,
    /// Cards, this many across.
    Cards(usize),
    /// Round swatches, this many across.
    Swatches(usize),
    /// An on-screen keyboard.
    Keys(usize),
}
```

* `pub fn across(self) -> usize`

```rust
pub struct Item<A> {
    pub label: String,
    /// On the right of a list row (between arrows if left and right change it), or small on a card.
    pub value: String,
    pub turns: bool,
    /// How far along a slider it is.
    pub along: Option<f32>,
    pub locked: bool,
    /// A dot, or the swatch itself.
    pub color: Option<Vec3>,
    pub marked: bool,
    /// A word in the corner of a card: YOU, READY.
    pub tag: String,
    pub act: A,
}
```

* `pub fn new(label: impl Into<String>, act: A) -> Self`
* `pub fn value(mut self, value: impl Into<String>) -> Self`
* `pub fn turns(mut self, value: impl Into<String>) -> Self` - Left and right change it.
* `pub fn along(mut self, k: Option<f32>) -> Self`
* `pub fn lock(mut self, locked: bool) -> Self`
* `pub fn color(mut self, color: Vec3) -> Self`
* `pub fn tag(mut self, tag: impl Into<String>) -> Self`
* `pub fn mark(mut self, marked: bool) -> Self`

```rust
pub struct Column {
    pub title: String,
    pub note: String,
    pub color: Vec3,
    /// How many cards are in it.
    pub cards: usize,
}
```

One column of a board: cards that belong together, such as the places of a team.

```rust
pub struct Line {
    pub text: String,
    /// Sits at the right edge of the same line.
    pub right: String,
    pub size: f32,
    pub color: Vec3,
    pub loud: bool,
    /// 0..1: a bar instead of words.
    pub bar: Option<f32>,
    /// A picture instead of words, as tall as `size`.
    pub image: Option<Handle<Image>>,
}
```

* `pub fn color(mut self, color: Vec3) -> Self`
* `pub fn size(mut self, size: f32) -> Self`

```rust
pub fn line(text: impl Into<String>) -> Line
```

```rust
pub fn big(text: impl Into<String>, size: f32, color: Vec3) -> Line
```

```rust
pub fn pair(left: impl Into<String>, right: impl Into<String>) -> Line
```

```rust
pub fn gap() -> Line
```

```rust
pub fn bar(k: f32, color: Vec3) -> Line
```

```rust
pub fn image(picture: Handle<Image>, size: f32) -> Line
```

A square picture among the words.

```rust
pub struct View<A> {
    pub title: String,
    pub sub: String,
    pub tabs: Vec<(String, bool)>,
    /// What goes to the tab before and the one after.
    pub turners: (String, String),
    pub shape: Shape,
    pub items: Vec<Item<A>>,
    /// Beside a list: its last items as cards in columns, with the words below them.
    pub board: Vec<Column>,
    pub side: Vec<Line>,
    /// (button, what it does)
    pub foot: Vec<(String, String)>,
    pub accent: Vec3,
    /// The logo instead of a heading.
    pub logo: bool,
    /// Leave the picture behind clear (choosing marbles, results).
    pub clear: bool,
    /// The words at the bottom right, leaving room above them.
    pub low: bool,
    /// Big sub-heading: what is being typed.
    pub big_sub: bool,
    /// Buttons and what they do, instead of things to choose.
    pub caps: Vec<(String, String, String)>,
}
```

* `pub fn new(title: impl Into<String>, accent: Vec3) -> Self`
* `pub fn listed(&self) -> usize` - How many of the items are in the list; the others are on the board.
* `pub fn mine(&self) -> usize` - The card that is mine, or the first.
* `pub fn walk(&self, cursor: usize, x: i32, y: i32) -> usize` - Where the cursor goes from here.

```rust
pub struct Sheet;
```

```rust
pub struct Choice(pub usize);
```

The nth thing of the view on show.

```rust
pub enum Press {
    /// One less or more of the nth thing.
    Step(usize, i32),
    /// The nth thing's slider: to where the mouse is.
    Slide(usize),
    Tab(usize),
    /// The tab before or after.
    Turn(i32),
    /// The nth hint at the bottom does what it says.
    Foot(usize),
    /// Further up or down the list.
    More(i32),
}
```

Everything else the mouse can press.

```rust
pub fn first(was: usize, cursor: usize, count: usize, loose: bool) -> usize
```

The first thing of a long list to show. Keys keep the cursor in sight with one to spare; the
mouse moves the list only with the wheel, never by pointing.

```rust
pub struct Overlay;
```

Draws over everything, whatever the 3D cameras do.

```rust
pub fn overlay(mut commands: Commands)
```

```rust
pub fn scale(windows: Query<&Window>, mut scale: ResMut<UiScale>)
```

Everything is laid out for [`DRAWN_FOR`] and grows with the window.

```rust
pub fn paint(v: Vec3, a: f32) -> Color
```

```rust
pub fn text(
    faces: &Faces,
    words: impl Into<String>,
    size: f32,
    color: Vec3,
    loud: bool,
) -> impl Bundle
```

```rust
pub fn cap(row: &mut ChildSpawnerCommands, faces: &Faces, button: &str, what: &str)
```

A key cap and what it does.

```rust
pub const SHOWN: usize = 11;
```

```rust
pub struct Slide(pub f32);
```

A new page slides in.

```rust
pub fn slide(mut pages: Query<(&mut Slide, &mut Node)>, time: Res<Time<Real>>)
```

```rust
pub fn draw<A>(
    commands: &mut Commands,
    faces: &Faces,
    view: &View<A>,
    cursor: usize,
    first: usize,
    camera: Entity,
    new: f32,
)
```

```rust
pub fn words(to: &mut ChildSpawnerCommands, faces: &Faces, l: &Line)
```

```rust
pub fn walk(shape: Shape, count: usize, cursor: usize, x: i32, y: i32) -> usize
```

Where the cursor goes from here: (across, down) steps, wrapping in a list.


## `oz_arcade::prelude`

What most files of a game want.

