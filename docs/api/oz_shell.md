# `oz_shell`

Generated from the source by `cargo run -p api_docs`; do not edit by hand.

## `oz_shell`

What makes Opnix Zone one program: every game and the shelf share one window ([`frame`]),
one loading screen between them ([`curtain`]), one lettering for both ([`typeface`]) and the
settings that are about the player rather than a game ([`shared`]).

A game started by itself uses the same code; it then has no shelf to go back to.


## `oz_shell::card`

What draws the picture: a graphics card of its own, one that is part of the processor, an old
one, or no card at all. A game knows from it how much to ask for before the first frame.

```rust
pub enum Card {
    /// One with memory of its own.
    Big,
    /// Part of the processor.
    Small,
    /// One from before Vulkan, spoken to in OpenGL.
    Old,
    /// None at all: the processor draws every pixel by itself.
    None,
}
```

What the graphics card is, as far as it matters.

* `pub fn of(info: Option<&RenderAdapterInfo>) -> (Self, String)` - The card that is drawn with, and what it is called. Says so in the log.
* `pub fn pixels(self) -> f32` - How many pixels to begin with, before anything was watched (for `oz_engine::pace::Share::new`).
* `pub fn is_weak(self) -> bool` - Better begun with the least a game can show.

```rust
pub fn layers(many: usize) -> usize
```

How many layers a `D2Array` picture of so many should be given. Spoken to in OpenGL a picture is
taken for a flat one if it has a single layer, and for the sides of cubes if they come in sixes,
whatever it says: then nothing is seen of it. One layer more, never looked at, tells it apart.


## `oz_shell::curtain`

The way from one place to the next: the picture goes dark, the loading screen says where to,
and it opens again once everything there can be drawn. The same screen stands on both sides
of the change, so it reads as one.

```rust
pub enum Leave {
    /// Back to the shelf; the end where there is none.
    Home,
    To(Place),
    Quit,
}
```

How to leave a place. Games write this and never `AppExit`.

```rust
pub struct Deaf;
```

While the curtain is closed nothing is pressed: runs in `PreUpdate`, right after the devices
are read. Whatever reads them in `PreUpdate` as well goes after this.

```rust
pub struct Curtain { /* private fields */ }
```

* `pub fn open(&self) -> bool` - Nothing in the way of playing.

```rust
pub struct ShellPlugin;
```


## `oz_shell::fit`

An interface laid out for one size of window, and right in every other.

Sizes in `Val::Px` are in the pixels a screen was drawn for; `UiScale` turns them into the
window's. What was measured in the window (the pointer, a place in the world seen through the
camera) has to be divided by `UiScale` before it becomes a `Val::Px`, or be given in percent.

```rust
pub const DRAWN_FOR: Vec2 = Vec2::new(1280.0, 720.0);
```

What most screens here are drawn for. (A handheld has 1280 x 800.)

```rust
pub fn fit(window: &Window, drawn_for: Vec2) -> f32
```

How much larger everything has to be than drawn, so that all of it fits and fills the window.

```rust
pub fn set_scale(scale: &mut ResMut<UiScale>, wanted: f32)
```

Sets it, if that would be seen. (Everything is laid out anew when it changes.)


## `oz_shell::frame`

The one window, and what is in it now.

```rust
pub struct Place {
    /// For [`note`]; empty for the shelf.
    pub id: &'static str,
    pub title: &'static str,
    /// On the loading screen (sRGB).
    pub accent: [f32; 3],
    /// Builds its app and runs it.
    pub run: fn(),
}
```

Somewhere the window can show: the shelf or a game.

```rust
pub fn open_at(home: Place)
```

The shelf says that games can come back to it.

```rust
pub fn launched() -> bool
```

Whether there is a shelf to go back to.

```rust
pub fn quit_label() -> &'static str
```

The last entry of a game's main menu: where leaving the game leads.

```rust
pub const NOTE: &str = "OPNIX_ZONE_NOTE";
```

Set for the program with the window: a file that holds the game being played, so whoever
started it can tell what stopped.

```rust
pub fn console()
```

A Windows program without a console of its own prints nowhere, not even when started from
one. Before anything is printed this borrows the caller's, if there is one.

```rust
pub fn mode(fullscreen: bool) -> WindowMode
```

```rust
pub fn window(title: &str) -> Window
```

The window a game asks for. With a shelf it is the one that is already there, under its one
name; `title` is for a game started by itself.

```rust
pub fn plugins(window: Window, log: LogPlugin) -> PluginGroupBuilder
```

Bevy's plugins with this window. The log can only be set up once, by whichever is first.


## `oz_shell::outside`

Handing things to the system: opening a file with its program, showing it in its folder, an
address in the browser. Never through a shell, so a strange name is only ever a name.

```rust
pub fn open(path: &Path) -> bool
```

Opens a file or folder with whatever the system has for it. Programs must not come here.

```rust
pub fn show(path: &Path) -> bool
```

Shows it in its folder.

```rust
pub fn browse(address: &str) -> bool
```

Opens an address of the web in the browser; one that is not `http` or `https` is refused.


## `oz_shell::profile`

Where a frame's time goes, in any game: `cargo run --release -p opnix_zone --features profile
-- slipstone` with `OPNIX_PROFILE=5` prints, every five seconds, what each system, render pass
and wait took of each frame. `OPNIX_PROFILE_TOP=n` prints only the first n of them.

The first line also says what all processors together spent on a frame. Without a graphics
card (lavapipe) that is the number to compare: it counts the drawing too, and hardly minds
what else the computer is doing.

Bevy marks these for itself when it is built with `trace`; this adds them up, so nothing
else has to be installed. Times are of the wall clock, and systems run beside one another:
they do not add up to a frame.

```rust
pub fn work() -> f32
```

Milliseconds all processors together have spent on this program so far (nought where the
system does not say).


## `oz_shell::shared`

What a player sets once for every game: their name, how loud it is, and the window.

Each game still shows these in its own settings. It lays them over its own file when it
loads, and puts them back when it saves.

```rust
pub struct Shared {
    /// Empty until the player chose one.
    pub name: String,
    /// 0 to 1, over everything.
    pub volume: f32,
    pub fullscreen: bool,
    pub vsync: bool,
}
```

* `pub fn load() -> Self` - Before there was a shared file, each game kept its own: the first one found counts.
* `pub fn kept() -> Option<Self>` - The same, or nothing where nothing was ever set.
* `pub fn save(&self)`
* `pub fn name_or(&self, own: &str, most: usize) -> String` - A game's own field for the name may be shorter (`most`) and starts out as `own`.
* `pub fn rename(&mut self, name: &str, own: &str, most: usize)` - Takes a name back from such a field. One that was only cut short stays as long as it was.

```rust
pub fn config_dir() -> Option<PathBuf>
```

Opnix Zone's folder in the user's config directory.


## `oz_shell::typeface`

The game's own typeface, built in code like everything else.

Each glyph is drawn below as a 7-row pixel grid (`#` = ink). At startup the
grids are turned into a real TrueType font - square pixels merged into
runs, one rectangle contour per run - and swapped in as Bevy's default
font, so every label in every screen uses it without naming it.
Lower-case letters share the capitals: the game speaks in capitals.

```rust
pub fn build() -> Vec<u8>
```

A TrueType file for the glyphs above.

```rust
pub const LETTERING: Handle<Font>;
```

The same typeface under a name of its own, for where a game has made another the default.

```rust
pub struct TypefacePlugin;
```

