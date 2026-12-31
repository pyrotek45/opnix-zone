# `oz_engine`

Generated from the source by `cargo run -p api_docs`; do not edit by hand.

## `oz_engine`

`oz_engine` - what any game here is built on: a window, a fast picture, sculpted and jointed
creatures, words and sound. It knows nothing of any game, nor of shooting: the shooters' kit is
`oz_client`.

Begin with [`start::EnginePlugin`].

Making things to look at, all of them from code:
* [`art`] - block models and hand-built meshes ([`art::MeshBuilder`]).
* [`net`] - closed forms: turned, cut out, drawn, bent, painted, and cut into one another.
* [`sculpt`] - soft bodies, cloth, blades and rope, shaped rather than put together.
* [`rig`], [`skeleton`] - creatures in six pieces, given two dozen springy joints and poses.
* [`surfaces`] - one material for every kind of ground, wall and metal.
* [`canvas`], [`typeface`] - words, bars and maps drawn in real pixels; [`omens`] - what says that somebody is about to strike.

Showing them, quickly:
* [`eye`] - a camera that looks after its own size and detail.
* [`present`] - a small picture of the world, and what lies over it, on the screen in one go.
* [`lean`] - the light on everything; [`retro`] - few colours, grain and outlines.
* [`swift`] - Bevy's own light for less, in every game that is drawn with `StandardMaterial`.
* `small` (feature `ui`) - the world drawn with fewer pixels, under words that stay sharp.
* [`lod`], [`pace`] - no more detail than can be seen, or than the machine can manage.
* [`gauge`] - how fast it all goes, and what holds it up.
* [`frugal`] - what the graphics card is spared; [`warmup`] - when everything can be drawn.

And:
* [`speaker`] - what `oz_sound` makes, to the ears.
* [`files`], [`clipboard`] - what is the user's.
* [`cost`] - what each system takes, for whoever makes it quicker.
* [`capture`] - pictures and timings. Where a frame goes: `oz_shell`'s feature `profile`.


## `oz_engine::art`

Turns block models into GPU meshes.

Performance is the point of this module. A model with thirty parts is
*baked* into at most four meshes (lit body, unlit glow, and two leg
groups), all vertex-coloured so the entire game shares two materials.
Identical models share mesh handles, which lets the renderer batch a horde
of a thousand enemies into a handful of instanced draw calls.

```rust
pub struct MeshBuilder { /* private fields */ }
```

Accumulates painted primitives into one vertex-coloured mesh.

* `pub fn is_empty(&self) -> bool`
* `pub fn corner(&mut self, at: Vec3, normal: Vec3, paint: Paint, tint: f32)` - One corner as it is, for whoever shapes a mesh by hand: every three make a triangle, wound counter-clockwise from the front. `tint` darkens or lightens the paint.
* `pub fn corner_on(&mut self, at: Vec3, normal: Vec3, paint: Paint, tint: f32, surface: Surface)` - The same in the colour of a paint, but made of something else than it usually is.
* `pub fn build(self) -> Mesh`
* `pub fn build_parts(self) -> Vec<Mesh>` - A thing as big as a house, in several pieces (see [`crate::lod::split`]).

```rust
pub fn redraw(mesh: &mut Mesh, mut positions: Vec<[f32; 3]>, mut colors: Vec<[f32; 4]>)
```

Fills a mesh again with loose triangles that light does not fall on, three corners to each:
for sparks, smoke and all else that is somewhere new in every frame. Put
[`AsItIs`](crate::lod::AsItIs) on whatever wears it. Colours are linear.

```rust
pub const KEEP_FOR_BOUNDS: RenderAssetUsages = RenderAssetUsages::all();
```

Meshes keep their vertex data on the CPU as well as the GPU. Bevy can only
compute a mesh's bounding box (used for culling) while that data exists,
and shared meshes are spawned long after they are built: without it,
robots and props were culled while in plain view and flickered in and out.

```rust
pub fn seated(part: &Part) -> Part
```

A model's box grown a fraction of a millimetre, the thinner the more (never more than
a third of its thickness), so a plate or stripe laid flush on a casing is drawn just in
front of it instead of flickering against it. The model-sized cousin of
[`oz_core::worldgen::draw_margin`].

```rust
pub fn linear(paint: Paint) -> [f32; 4]
```

```rust
pub struct Baked {
    pub lit: Option<Handle<Mesh>>,
    pub unlit: Option<Handle<Mesh>>,
    /// Leg parts, split by gait phase so each group swings as one entity.
    pub legs: [Option<Handle<Mesh>>; 2],
    pub extras: Vec<Part>,
}
```

A model ready to spawn: shared mesh handles plus the few parts that animate on their own.

```rust
pub struct LegGroup(pub usize);
```

One half of an enemy's legs. Animated by `actors`.

```rust
pub struct AnimPart {
    pub anim: Anim,
    pub base: Transform,
}
```

A part that animates on its own (spinning drill bit, pulsing core).

```rust
pub struct Art {
    /// White materials: vertex colours carry all the colour.
    pub lit: Handle<StandardMaterial>,
    pub unlit: Handle<StandardMaterial>,
    // and private fields
}
```

* `pub fn glowing(&self) -> impl Iterator<Item = (Paint, &Handle<StandardMaterial>)>` - The self-lit paints' materials, with their paints.
* `pub fn primitive(&self, shape: Shape) -> Handle<Mesh>`
* `pub fn paint(&self, paint: Paint) -> Handle<StandardMaterial>` - Solid-colour material for stand-alone primitives (particles, tracers, animated parts).
* `pub fn add_part(&self, builder: &mut MeshBuilder, part: &Part, offset: Transform)`
* `pub fn add_triangle(&self, builder: &mut MeshBuilder, [a, b, c, ]: [Vec3; 3], paint: Paint)` - One flat triangle, facing the way it winds (counter-clockwise from the front).
* `pub fn add_hull(&self, builder: &mut MeshBuilder, hull: &Hull, offset: Transform)` - A fused solid: its convex hull, faceted.
* `pub fn add_model(&self, lit: &mut MeshBuilder, unlit: &mut MeshBuilder, model: &BlockModel, offset: Transform)` - Merges a whole model (any paints) into lit and unlit builders at `offset`.
* `pub fn bake(&self, model: &BlockModel, meshes: &mut Assets<Mesh>) -> Baked`
* `pub fn spawn(&self, commands: &mut Commands, root: Entity, baked: &Baked)` - Attaches a baked model's meshes as children of `root`.

```rust
pub struct ArtPlugin;
```


## `oz_engine::canvas`

Everything flat is drawn here, on one sheet of real pixels laid over the world: bars,
words, maps, marks. One size of pixel for all of it, whatever the window.

```rust
pub type Ink = [u8; 4];
```

```rust
pub const BLACK: Ink = [8, 8, 12, 255];
```

```rust
pub const SHADE: Ink = [8, 8, 12, 205];
```

```rust
pub const DEEP: Ink = [18, 18, 26, 255];
```

```rust
pub const LINE: Ink = [66, 62, 70, 255];
```

```rust
pub const DIM: Ink = [138, 130, 128, 255];
```

```rust
pub const PALE: Ink = [226, 216, 196, 255];
```

```rust
pub const AMBER: Ink = [240, 172, 84, 255];
```

```rust
pub const RED: Ink = [158, 34, 32, 255];
```

```rust
pub const GREEN: Ink = [126, 150, 108, 255];
```

```rust
pub const BLUE: Ink = [96, 130, 158, 255];
```

```rust
pub const VIOLET: Ink = [172, 134, 212, 255];
```

```rust
pub fn fade(ink: Ink, share: f32) -> Ink
```

```rust
pub fn mix(a: Ink, b: Ink, t: f32) -> Ink
```

```rust
pub fn width(text: &str) -> i32
```

How wide words are, in pixels, at a size of 1.

```rust
pub fn wrap(text: &str, wide: i32) -> Vec<String>
```

Breaks words into lines no wider than this.

```rust
pub const LEAD: i32 = 11;
```

How far a line reaches from its height: 7 of ink and 4 of air.

```rust
pub struct Canvas {
    pub w: i32,
    pub h: i32,
    pub data: Vec<u8>,
}
```

* `pub fn fit(&mut self, w: i32, h: i32)`
* `pub fn dot(&mut self, x: i32, y: i32, ink: Ink)` - Lays ink over what is there.
* `pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, ink: Ink)`
* `pub fn lay(&mut self, other: &Canvas, (x, y): (i32, i32))` - Lays another sheet over this one, with its corner there.
* `pub fn frame(&mut self, x: i32, y: i32, w: i32, h: i32, ink: Ink)`
* `pub fn plate(&mut self, x: i32, y: i32, w: i32, h: i32, ink: Ink, edge: Ink)` - A dark plate with a thin edge and its corners cut.
* `pub fn line(&mut self, (x0, y0): (i32, i32), (x1, y1): (i32, i32), ink: Ink)`
* `pub fn ring(&mut self, x: f32, y: f32, radius: f32, thick: f32, ink: Ink)` - The edge of a circle, so many pixels thick.
* `pub fn disc(&mut self, x: i32, y: i32, radius: i32, ink: Ink)`
* `pub fn text(&mut self, x: i32, y: i32, size: i32, ink: Ink, text: &str) -> i32` - Words, from their top left corner. Says where they end.
* `pub fn bold(&mut self, x: i32, y: i32, size: i32, ink: Ink, text: &str)` - Words over the world: with a dark edge, so they read on anything.
* `pub fn centred(&mut self, x: i32, y: i32, size: i32, ink: Ink, text: &str)`
* `pub fn right(&mut self, x: i32, y: i32, size: i32, ink: Ink, text: &str)`
* `pub fn block(&mut self, x: i32, y: i32, wide: i32, ink: Ink, text: &str) -> i32` - Words on as many lines as they need. Says where the next line would be.
* `pub fn sprite(&mut self, x: i32, y: i32, size: i32, rows: &[&str], ink: impl Fn(u8) -> Ink)` - A picture made of letters: each letter has an ink, a dot has none.
* `pub fn bar(&mut self, x: i32, y: i32, w: i32, h: i32, share: f32, ink: Ink)`


## `oz_engine::capture`

Pictures and timings, for checking a game without somebody there to look. Nothing happens
unless it is asked for:

* `OPNIX_SHOT=file.png` takes a picture and closes. `OPNIX_FRAMES=40,60,80` says after how many
  frames, and may name several; each frame is then a thirtieth of a second of the game, however
  long it takes to draw. `40-400` is every one of them, for a film, and `OPNIX_FPS=60` makes each a
  sixtieth. With `OPNIX_HEAR=film.wav` what is heard meanwhile is written down, in step with them.
* `OPNIX_BENCH=60` times that many frames, prints what was in them and closes. With
  `OPNIX_BENCH_WHO=1` it says what weighs most.
* `OPNIX_SIZE=1920x1080` is how large the window begins.

A game decides what is on the screen by then: see `client/dev.rs` in HUSH for one way.

```rust
pub struct CapturePlugin;
```

```rust
pub fn window_size() -> (u32, u32)
```

How large the window begins: `OPNIX_SIZE=1920x1080`, or a size that suits most.

```rust
pub fn save_ppm(path: String) -> impl FnMut(On<ScreenshotCaptured>)
```

Saves a screenshot as a plain PPM (no image encoders needed); `path` ends in `.png` for
readability and is written as `.ppm` beside it.

```rust
pub struct Rolling(pub bool);
```

Whether a film is being made just now: from its first picture to its last.

```rust
pub fn pictures_a_second() -> f64
```

How many frames of the game make a second while pictures are taken.


## `oz_engine::clipboard`

The system clipboard (copy the lobby code, paste it into JOIN). Never fatal: with no
clipboard to talk to (a headless box, a sandbox) copying reports failure and pasting
finds nothing.

```rust
pub fn copy(text: &str) -> bool
```

Puts `text` on the clipboard; false if there is none.

```rust
pub fn paste() -> Option<String>
```

The clipboard's text, trimmed of whitespace and line breaks (`None` if empty or missing).

```rust
pub fn clean(text: &str) -> String
```

Pasted text on one line: no surrounding whitespace, inner line breaks dropped.


## `oz_engine::cost`

[`oz_core::cost`] for systems: [`timed`] around one, and what it takes is counted under a name.

```rust
pub struct Timed(&'static str);
```

See [`timed`].

```rust
pub fn timed<M, S: IntoSystem<(), (), M>>(
    name: &'static str,
    system: S,
) -> IntoAdapterSystem<Timed, S>
```

A system whose time is counted, for as long as somebody watches. What its commands take when they are
carried out is not in it.


## `oz_engine::eye`

A camera for the world that looks after itself. Spawn [`WorldEye`] and turn it as you like:
its picture is made, kept the right size and shown by [`crate::present`]; how much detail
there is follows what the machine can manage ([`crate::pace`]), and what cannot be seen from
it is not drawn ([`crate::lod`]).

HUSH and the shooters have settings of their own for all of this and do it by hand.

```rust
pub struct WorldEye {
    /// About how many rows of pixels to draw; 0 is as many as the window has.
    pub rows: u32,
    /// How much detail, 0 to 2, if the player has chosen. Otherwise it is found out.
    pub detail: Option<usize>,
}
```

The camera the world is seen through. There may be one.

```rust
pub struct EyePlugin;
```


## `oz_engine::files`

Where a game keeps what is the user's: a folder of its own in this one.


## `oz_engine::frugal`

What Bevy hands to the graphics card that these games are better off without.

Sorting lights into clusters and culling meshes on the graphics card pays for itself with
hundreds of lights and tens of thousands of meshes. With a few dozen of the one and a few
hundred of the other it is work for the weakest part of a weak machine, and the processor
does both in a fraction of a millisecond.

```rust
pub struct FrugalPlugin;
```

```rust
pub fn meshes() -> PbrPlugin
```

Bevy's meshes, as [`crate::start::EnginePlugin`] adds them.


## `oz_engine::gauge`

How fast the game runs, and what holds it up: the processor, the thread that draws, or the
graphics card. Costs next to nothing, so it can always be there: for a game to go by, for the
player to look at, and in a file for whoever has to find out why it is slow on another machine.

```rust
pub struct GaugePlugin;
```

```rust
pub struct Reading {
    /// Pictures a second.
    pub rate: f32,
    /// The longest frame, and how many took more than twice as long as the usual one.
    pub worst: f32,
    pub hitches: u32,
    /// How long the game itself was busy with a frame, and the thread that hands it to the card.
    pub game: f32,
    pub draw: f32,
    /// How long the card was. None if it does not tell.
    pub card: Option<f32>,
}
```

Of the last second or so, in thousandths of a second.

* `pub fn slowest(&self) -> &'static str` - What takes longest: that is what has to become less.

```rust
pub struct Gauge {
    pub now: Reading,
    /// Goes up with every new reading.
    pub turn: u32,
    /// How long the card was busy with the last frame it told of, in seconds.
    pub card: Option<f32>,
    // and private fields
}
```


## `oz_engine::lean`

The light on everything, for as little as it can be had.

Bevy's own shader can do glass, clear coats and brushed metal, and asks every pixel about all
of them. Nothing here is made of those, and on a small graphics card the light is most of a
frame. So `lean.wesl` works out what is left, the same to look at, and takes the place of
Bevy's under every `StandardMaterial` ([`LeanPlugin`]) and under [`crate::surfaces`].
A material of one's own imports `oz_engine::lean::painted` for its light.

A lamp's `radius` is how soft its middle is: nothing nearer than that gets much brighter.
One below nothing ([`GLEAM`]) is for a lamp whose light is in an irradiance volume already: it then
gives no more than its highlight, and costs next to nothing on what is dull.

A picture of bumps needs no tangents on the mesh.

What it leaves out: roughness and occlusion pictures on a `StandardMaterial`,
transmission, clear coat, anisotropy and light maps. Irradiance volumes it has, and of an
`EnvironmentMapLight` on the eye what shiny things mirror (never what it gives to dull ones).

```rust
pub fn finish(rough: f32, metallic: f32, pictured: bool) -> f32
```

The alpha of a mesh's corner (`Mesh::ATTRIBUTE_COLOR`) that says what it is made of there, in place
of the material: so a thing of wood, metal and plastic is one mesh, and drawn in one go. `rough`
is held between 0.05 and 0.95. `pictured`: the material's picture is meant for it too. All corners
of a triangle say the same. For materials nobody sees through; an alpha of 0 to 1 is what it always was.

```rust
pub const GLEAM: f32 = -0.05;
```

The `radius` of a lamp that only shows in what is shiny.

```rust
pub struct LeanPlugin;
```


## `oz_engine::lod`

Drawing no more than can be seen.

Things are sculpted as finely as they look from arm's length, and most of them are never
that near. So each mesh gets coarser versions of itself, made on other threads the first
time it is used; every few frames each thing takes the one that suits how many pixels it
covers, and what the fog has or what is smaller than a pixel is not drawn at all.

Add [`LodPlugin`], and run [`make`] and then [`choose`] each frame, after everything has been
put in its place. [`crate::pace`] says how generous to be.

```rust
pub struct LodPlugin;
```

```rust
pub struct Reach(pub f32);
```

Not drawn at all from further off than this.

```rust
pub struct Fine { /* private fields */ }
```

The versions of one thing, finest first.

```rust
pub struct Waits { /* private fields */ }
```

The versions of one thing that nobody else wears, finest first. They stay here, and are given to the graphics card
one at a time, when they are first wanted: what comes into sight far off is a few triangles, and what is never gone
near to costs nothing but its place in memory. Spawn it with an [`Aabb`], and without a [`Mesh3d`].

* `pub fn new(mesh: Mesh, most: usize) -> Option<(Self, Aabb)>` - For a mesh, with its box and up to `most` coarser versions of it. Takes a while: it is for other threads.

```rust
pub struct Gives {
    pub bytes: usize,
    /// How many wanted a version and had to wait, when it was last asked.
    pub waiting: usize,
}
```

How many bytes of [`Waits`] are given to the graphics card in one picture: a little at a time, so that no picture
waits for land that is still far off. The nearest goes first.

```rust
pub const GIVES: usize = 1_000_000;
```

A sixtieth of what a slow machine's bus carries in a second is a hundred times this.

```rust
pub fn bytes(mesh: &Mesh) -> usize
```

What a mesh takes on the graphics card, in bytes.

```rust
pub fn give(
    mut commands: Commands,
    eye: Res<Looked>,
    mut gives: ResMut<Gives>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut turn: Local<u32>,
    mut asks: Local<Vec<(f32, Entity, usize)>>,
    mut all: Query<
        (
            Entity,
            &GlobalTransform,
            &Aabb,
            &mut RenderLayers,
            &mut Waits,
            Option<&Reach>,
            Option<&AtMost>,
        ),
        Without<Elsewhere>,
    >,
)
```

Gives each of those that [`Waits`] the version it needs from here, as far as there is room for it in this picture.

```rust
pub struct AtMost(pub usize);
```

No coarser than this one of its versions, however far off.

```rust
pub struct Closely(pub f32);
```

Looked at this many times more closely than the rest: for what is made of thin pieces, which
come apart sooner than round things do.

```rust
pub struct AsItIs;
```

Leaves things as they are.

```rust
pub struct Looked {
    pub at: Vec3,
    /// How wide one pixel is, a metre away.
    pub pixel: f32,
    /// Nothing is seen beyond this.
    pub end: f32,
    /// How much of its [`Reach`] each thing is given.
    pub reach: f32,
    /// What is further off than this is on some other stage, and is left alone.
    pub other: f32,
}
```

From where, and how closely, everything is looked at. The game says so each frame.

```rust
pub struct Elsewhere;
```

Of what is not looked at from [`Looked`], and is no business of this.

```rust
pub struct Works { /* private fields */ }
```

* `pub fn busy(&self) -> bool`
* `pub fn keep(&mut self, all: [&Handle<Mesh>; CELLS.len() + 1])` - Versions made by hand, finest first: one of them for each of [`CELLS`], and one before.

```rust
pub fn make(
    mut commands: Commands,
    mut works: ResMut<Works>,
    mut meshes: ResMut<Assets<Mesh>>,
    fresh: Query<
        (Entity, &Mesh3d, Option<&AtMost>),
        (Without<Fine>, Without<AsItIs>, Without<Waits>),
    >,
    all: Query<&Fine>,
    mut since: Local<u32>,
)
```

Whatever has appeared gets its coarser versions, as soon as there are any.

```rust
pub fn choose(
    eye: Res<Looked>,
    mut turn: Local<u32>,
    mut all: Query<
        (
            Entity,
            &GlobalTransform,
            &Aabb,
            &mut RenderLayers,
            Option<(&mut Fine, &mut Mesh3d)>,
            Option<&Reach>,
            Has<SkinnedMesh>,
            Option<&AtMost>,
            Option<&Closely>,
        ),
        (Without<Camera>, Without<Elsewhere>, Without<Waits>),
    >,
)
```

Each thing as fine as it needs to be from here.

```rust
pub fn joined(mesh: &Mesh) -> Mesh
```

The same mesh with no corner in it twice.

```rust
pub fn split(mesh: &Mesh, most: usize, least: f32) -> Vec<Mesh>
```

One big mesh as several, each of no more than so many triangles or no more than `least` metres
long: what is behind one's back is then not drawn, and what is far off is drawn coarser, which
it never is while the eye stands inside the box around all of it.

```rust
pub fn coarser(mesh: &Mesh, cell: f32) -> Option<Mesh>
```

Corners that share a cell and face the same way become one.


## `oz_engine::net`

Closed forms made of triangles, and what can be done to them: turned on a lathe, cut out of a
sheet, drawn as a tube, rounded, bent, painted, and cut into one another.

A [`Net`] is worked on as plain data, so this needs no window and no renderer; [`Net::mesh`]
hands it over when it is done.

```rust
pub struct Net {
    /// The corners, in metres.
    pub at: Vec<Vec3>,
    /// Which way each corner faces.
    pub normal: Vec<Vec3>,
    /// The color at each corner.
    pub color: Vec<Vec3>,
    /// Which three corners belong together.
    pub index: Vec<[u32; 3]>,
}
```

Triangles with a color at every corner. They are wound so that they look outward.

* `pub fn of(skin: &crate::sculpt::Skin) -> Self` - A skin of clay as it came from the fire.
* `pub fn solid(faces: &[Vec<Vec3>]) -> Self` - Of flat faces, each with its corners the way round that looks outward.
* `pub fn block(size: Vec3, round: f32) -> Self` - A block of these measures; `round` is how far in from its edges it is rounded off, in metres.
* `pub fn spun(line: &[Vec2], sides: usize) -> Self` - Turned on a lathe: a line of (how far from the middle, how high), spun around the upright axis in so many steps. Where it does not end in the middle it is closed.
* `pub fn ball(size: Vec3) -> Self` - An egg inside a box of these measures.
* `pub fn ring(size: Vec3) -> Self` - A ring lying in a box of these measures, as thick as the box is high.
* `pub fn pushed(outline: &[Vec2], thick: f32, bevel: f32) -> Self` - Cut out of a sheet: a closed outline, so thick, with its edges broken by `bevel` metres.
* `pub fn tube(path: &[(Vec3, f32)], sides: usize) -> Self` - A tube through these places, so thick (from its middle) at each, with round ends.
* `pub fn painted(mut self, color: Vec3) -> Self` - All of one color.
* `pub fn moved(mut self, turn: Quat, by: Vec3) -> Self` - Turned, then moved.
* `pub fn bend(&mut self, by: impl Fn(Vec3) -> Mat4)` - Each corner turned and moved by what is said of its place: a skin over bones.
* `pub fn scaled(mut self, by: Vec3) -> Self` - Made larger along each axis.
* `pub fn join(&mut self, other: &Net)` - With another one.
* `pub fn shaped(mut self, f: impl Fn(Vec3) -> Vec3) -> Self` - Pushed into another form: `f` says where each place goes. Faces turn with it.
* `pub fn finer(mut self, want: impl Fn(Vec3, Vec3) -> f32) -> Self` - Cut finer: `want` says how long an edge between two places may be.
* `pub fn bounds(&self) -> (Vec3, Vec3)` - The lowest and the highest corner of the box around it.
* `pub fn hit(&self, from: Vec3, way: Vec3) -> Option<(f32, Vec3)>` - How far along a ray it is met first from outside, and which way it faces there.
* `pub fn holds(&self, p: Vec3) -> bool` - Whether a place is inside.
* `pub fn carve(&mut self, by: &Net)` - Takes away what is inside of another. The new walls have the color of what cut them.
* `pub fn mesh(&self) -> Mesh` - As the renderer takes it.

```rust
pub fn area(line: &[Vec2]) -> f32
```

Twice how much is inside of an outline; below zero if it goes round clockwise.

```rust
pub fn ears(line: &[Vec2]) -> Vec<[usize; 3]>
```

An outline as triangles, by its corners' numbers. It may have dents, but must not cross itself.

```rust
pub fn curve(points: &[Vec3], closed: bool, steps: usize) -> Vec<Vec3>
```

A soft line through all of these places, with so many steps from one to the next. A closed one
comes back to where it began (that place is not there twice).

```rust
pub fn simple(points: &[Vec3], off: f32) -> Vec<Vec3>
```

A line drawn by hand with only the places that matter: none of those left out was further than
`off` from what is left.

```rust
pub fn beside(line: &[Vec2], p: Vec2) -> f32
```

How far a place is from an outline; below zero inside of it.


## `oz_engine::omens`

The mark over somebody's head who is about to strike: its shape says how the blow comes, and so what answers it;
what closes on it says when.

```rust
pub enum Omen {
    /// A straight blow: a shield stops it.
    Ring,
    /// A grab or a thrust: through any shield. Dodge.
    Diamond,
    /// It hits everything round it. Get out, or dodge.
    Triangle,
    /// Something will leave it and fly.
    Dart,
}
```

How a blow comes.

* `pub fn ink(self) -> Ink` - The colour it has until it is about to land.

```rust
pub const NOW: f32 = 0.17;
```

Seconds before a blow lands from which its mark is white: this is when to answer it.

```rust
pub fn mark(
    c: &mut Canvas,
    x: f32,
    y: f32,
    omen: Omen,
    along: f32,
    left: f32,
    size: f32,
)
```

Draws one with its middle there: `along` from 0 to 1 is how far the blow is, `left` how many seconds there are.
`size` is 1 where a dot is a dot, 2 where everything is drawn twice as large.

```rust
pub fn aside(
    c: &mut Canvas,
    x: f32,
    y: f32,
    way: (f32, f32),
    omen: Omen,
    left: f32,
    size: f32,
)
```

The same for one that cannot be seen: an arrow there, that points that way (up is -1).


## `oz_engine::pace`

How much a machine can be asked to draw, found out by watching it.

[`Worth::watch`] is told how long each frame took. A machine that cannot keep up is asked
for less: first for less detail, and when that is not enough, for larger pixels. One that
has kept up easily for a good while is asked for more, more warily each time it was wrong.

[`Pace`] is the other way to go about it: what is drawn stays as it was chosen, and only the
number of pixels follows the machine, for as long as that helps. ([`crate::small`] draws so.)

```rust
pub struct Worth {
    pub level: usize,
    // and private fields
}
```

How much is worth drawing just now: nought is least and two is most.

* `pub fn at(level: usize) -> Self` - One that begins there.
* `pub fn screens<'a>(&mut self, all: impl Iterator<Item = &'a Monitor>)` - A screen that shows fifty pictures a second is not a machine that cannot keep up.
* `pub fn rest(&mut self)` - Forgets how it went of late: something was loaded, which says nothing of what can be drawn.
* `pub fn coarser(&self) -> u32`
* `pub fn lights(&self) -> usize`
* `pub fn moon_shadows(&self) -> bool`
* `pub fn lamp_shadows(&self) -> bool` - The hand lamp's shadows are what makes a corridor frightening. They go last.
* `pub fn mist(&self) -> usize`
* `pub fn watch(&mut self, ask: Option<usize>, dt: f32) -> bool` - `ask` is what somebody has chosen, 0 to 2; with nothing chosen the frame decides. Says whether anything is different.

```rust
pub struct Pace {
    pub share: f32,
    // and private fields
}
```

The share of the wanted resolution the world is drawn at, each way.

* `pub fn fit(&mut self, size: f32)` - A window of `size` pixels, all told.
* `pub fn rest(&mut self)` - Nothing worth measuring is drawn just now: a pause, or another window in front.
* `pub fn frame(&mut self, dt: f32, goal: f32)` - One frame that took `dt` seconds, when `goal` seconds would do.

```rust
pub struct Share { /* private fields */ }
```

How large a share of the screen's pixels the world is drawn with, each way, found out by watching.
For a game that fills the window smoothly from any size (`present::Picture::each` nought).

Best told how long the graphics card itself was busy ([`card_time`]): that says at once how many
pixels it can do. How long whole frames take says much less. A screen that waits shows a frame that
is a hair late a whole picture later, so one of 18 ms and one of 30 look the same, and drawing
fewer pixels seems not to help until it suddenly does.

* `pub fn new(window: UVec2, pixels: f32) -> Self` - Begins with about so many pixels, for a window of so many.
* `pub fn share(&self) -> f32`
* `pub fn least(&self) -> bool` - It is as small as it gets.
* `pub fn watch(&mut self, dt: f32, card: Option<f32>, goal: f32) -> bool` - `dt`: how long this frame took; `card`: how long the graphics card was busy with one, if it says so; `goal`: how long one may take. Says whether the size is another.

```rust
pub const SHARES: [f32; 10];
```

The sizes a picture can have; going from one to the next is hardly seen.

```rust
pub fn card_time(told: &bevy::diagnostic::DiagnosticsStore) -> Option<f32>
```

How long the graphics card was busy with the last frame it told of, in seconds. Needs Bevy's
`RenderDiagnosticsPlugin`; None where cards do not tell (OpenGL, Metal).

```rust
pub fn goal(monitors: &Query<&Monitor>) -> f32
```

Seconds a frame may take: as many frames as the screen shows, within reason. (The least of
several screens': the window may be on any of them.)


## `oz_engine::present`

What is drawn small is shown large, in one go.

Add [`PresentPlugin`], draw the world to a small image ([`fit`] says how small,
[`target_image`] makes one), put that in [`Picture`], and [`Picture::lay`] whatever is
drawn over it. No other camera should look at the window.

The world, the sheet of words and whatever is inset are each a small picture. Laid out as a page
by the engine they would be painted over one another at the full size of the screen and
then copied, four or five times over every pixel there is; on a wide screen that costs
more than the world does. Here every pixel of the screen is written once, straight to it.

A game whose words are Bevy's own UI lays no sheet: it puts [`Over`] on the 2D camera the UI
belongs to ([`over`] makes one), and what that camera draws is the sheet.

```rust
pub struct Over;
```

On a 2D camera whose picture is laid over the world, and which puts nothing on the screen by itself.

```rust
pub fn over(order: isize) -> impl Bundle
```

A camera for the UI, with the world under it.

```rust
pub struct Picture {
    /// The world, drawn small, and how many of the window's pixels each of its own covers.
    /// Nought: it fills the window whatever its size, smoothly and not in squares.
    /// While it is no image at all there is only `ClearColor`.
    pub world: Handle<Image>,
    pub each: u32,
    /// The same for the sheet over it.
    pub sheet_each: u32,
    /// One more small picture over both, and where in the window: left, top, width, height.
    pub inset: Option<(Handle<Image>, [i32; 4])>,
    // and private fields
}
```

Everything there is to show. All of it belongs to the game; this only puts it on the screen.

* `pub fn lay(&mut self, wide: u32, data: &[u8])` - Lays a sheet of straight-alpha sRGB pixels, `wide` across, over the world. Only the rows that are not as they were are sent to the graphics card; a sheet that is the same costs nothing at all.
* `pub fn sends(&self) -> usize` - Bytes the last sheet sent to the graphics card, if it was laid just now.

```rust
pub fn target_image(width: u32, height: u32) -> Image
```

A small texture a camera can draw to, shown again with hard-edged pixels.

```rust
pub fn resize(images: &mut Assets<Image>, picture: &Handle<Image>, size: UVec2)
```

Makes a picture this large, if it is not. The camera that draws to it takes no notice.

```rust
pub fn fit(window: UVec2, rows: u32, coarser: u32) -> (u32, UVec2)
```

How large to draw the world for about so many `rows` (0: every one there is), so that each
of its pixels covers the same whole number of the window's. Gives that number, and the size.

```rust
pub struct PresentPlugin;
```

```rust
pub struct PresentOverPlugin;
```

The same, for a game with an [`Over`] camera and no sheet.


## `oz_engine::retro`

Full-screen ordered colour quantisation, after tonemapping and before UI.

The world camera renders to a low-resolution target (see `view`), so this
pass runs on very few pixels and the chunky look is nearly free.

```rust
pub struct Retro {
    pub enabled: f32,
    pub levels: f32,
    pub strength: f32,
    /// Colour fringing at the screen edges, 0..1 (a big hit or a blast nearby; see `punch`).
    pub aberration: f32,
    /// A coloured glow washing in from the screen edges (`edge_a` = strength).
    pub edge_r: f32,
    pub edge_g: f32,
    pub edge_b: f32,
    pub edge_a: f32,
    /// The colour grade (see `oz_core::lighting::Grade`): shadow and highlight tints,
    /// saturation, contrast, film grain, and the clock that moves the grain.
    pub shadows: Vec3,
    pub saturation: f32,
    pub highlights: Vec3,
    pub contrast: f32,
    pub grain: f32,
    pub time: f32,
    /// How many of `palette` are in use; none leaves the even steps of `levels`.
    pub colours: f32,
    /// How closely it keeps to them, 0..1.
    pub keep: f32,
    /// Brightness, 1 being as it was made.
    pub lift: f32,
    pub _pad: Vec3,
}
```

Add to a 3D camera to enable the retro pass.

```rust
pub struct Palette(pub &'static [u32]);
```

The only colours the picture may have (`0xRRGGBB`), while [`Retro::colours`] is not nothing.
Dithered between, like an old card. One palette for all cameras.

```rust
pub struct RetroPlugin;
```


## `oz_engine::rig`

A creature in six sculpted pieces, before it is given bones by [`crate::skeleton`].

```rust
pub struct Limb {
    pub at: Vec3,
    pub shape: Shape,
}
```

A piece of a body, and where the joint it hangs from is.

```rust
pub struct Rig {
    pub parts: [Limb; 6],
    pub scale: f32,
}
```

Six limbs, and how much larger than it was drawn it stands.

```rust
pub const TRUNK: usize = 0;
```

```rust
pub const HEAD: usize = 1;
```

```rust
pub const LEFT: usize = 2;
```

```rust
pub const RIGHT: usize = 3;
```

```rust
pub const LEG_L: usize = 4;
```

```rust
pub const LEG_R: usize = 5;
```


## `oz_engine::sculpt`

Clay: bodies, cloth and iron shaped by hand rather than put together from blocks.

A [`Clay`] is a heap of soft forms, pressed together and cut into; [`Clay::fire`] walks a
grid through it and leaves a skin, grimed and shaded where it folds. What is too thin for
clay (blades, ribs, rags, rope) is drawn out by [`Shape`] itself.

```rust
pub const fn v(x: f32, y: f32, z: f32) -> Vec3
```

```rust
pub struct Stain(pub u32, pub f32);
```

A colour, and how filthy it is.

* `pub fn dim(self, k: f32) -> Stain`

```rust
pub struct Skin { /* private fields */ }
```

* `pub fn is_empty(&self) -> bool`
* `pub fn places(&self) -> impl Iterator<Item = (Vec3, bool)> + '_` - Every corner of it, and whether it is held.
* `pub fn faces(&self) -> impl Iterator<Item = [u32; 3]> + '_` - The three corners of each face, by their place in [`Skin::places`].
* `pub fn skinned(&self, by: &[[(usize, f32); 4]]) -> Option<Mesh>`
* `pub fn mesh(&self) -> Option<Mesh>` - As the renderer takes it; none if there is nothing to it.

```rust
pub struct Shape {
    pub lit: Skin,
    pub glow: Skin,
    // and private fields
}
```

Something finished: what takes the light, and what gives it.

* `pub fn bake(&self, meshes: &mut Assets<Mesh>) -> Baked`
* `pub fn rim(&self, thick: f32, meshes: &mut Assets<Mesh>) -> Option<Handle<Mesh>>` - An outline for it, `thick` metres wide, to be drawn in one bright colour that takes no light.
* `pub fn join(&mut self, other: &Shape, by: Transform)`
* `pub fn carried(&self) -> Shape` - The same, marked as something carried rather than grown.
* `pub fn moved(&self, by: Transform) -> Shape`
* `pub fn reach(&self) -> f32` - How far it goes toward -z.
* `pub fn corners(&self) -> Vec<(Vec3, Vec3)>` - Every corner of it and which way that faces.
* `pub fn paint(&mut self, mut f: impl FnMut(Vec3, Vec3) -> (Stain, f32))` - Colours it over: `f` is given where, which way that faces, and how much of a colour is to go on it and which.
* `pub fn alight(&self, hex: u32) -> Shape` - The same, giving light instead of taking it.
* `pub fn front(&self, x: f32, y: f32) -> Vec3` - The nearest place to the front of a face, `x` across and `y` up.
* `pub fn many(&self) -> usize` - How many triangles there are to it.
* `pub fn patch(&mut self, cols: usize, rows: usize, sample: impl Fn(f32, f32) -> (Vec3, Stain))` - Sample a smooth patch on the unit square. The row direction crossed with the column direction points out. Neighbouring cells share vertices.
* `pub fn tube(&mut self, path: &[(Vec3, f32)], sides: usize, stain: Stain) -> &mut Self` - A tube through these places, so thick at each.
* `pub fn bow(&mut self, a: Vec3, b: Vec3, c: Vec3, from: f32, to: f32, stain: Stain) -> &mut Self` - A tube bent through three places.
* `pub fn blade(&mut self, path: &[(f32, f32, f32, f32)], stain: Stain, nicks: f32) -> &mut Self` - A blade along -z, its edges up and down: at each place how far each edge is from the middle, and how thick it is there. `nicks`: how hard a life it has had.
* `pub fn rag(&mut self, top: &[Vec3], drop: Vec3, tear: f32, stain: Stain) -> &mut Self` - Cloth hung from a line of places, falling along `drop`, torn at the hem. `tear` is how much of its length may be gone.
* `pub fn sheet(&mut self, top: &[Vec3], foot: &[Vec3], stain: Stain) -> &mut Self` - Cloth stretched between two lines of as many points.
* `pub fn mantle(&mut self, line: &[Vec3], fall: Fall, stain: Stain) -> &mut Self` - Cloth that hangs from a line across the back and widens as it goes, in folds: a cape.
* `pub fn skirt(&mut self, at: Vec3, wide: f32, deep: f32, drop: Vec3, flare: f32, tear: f32, stain: Stain) -> &mut Self` - Cloth hung from a ring.
* `pub fn chain(&mut self, a: Vec3, b: Vec3, sag: f32, stain: Stain) -> &mut Self` - Links from one place to another, hanging a little.
* `pub fn rivet(&mut self, at: Vec3, stain: Stain) -> &mut Self` - The head of a rivet, standing out toward -z.
* `pub fn eye(&mut self, at: Vec3, r: f32, white: Stain, pupil: Stain, hex: u32) -> &mut Self` - An eye with a lid round it, and something burning low in the middle.
* `pub fn ember(&mut self, at: Vec3, size: f32, hex: u32) -> &mut Self` - A small light with no shape to speak of.
* `pub fn flame(&mut self, at: Vec3, tall: f32) -> &mut Self` - A flame standing on a wick.

```rust
pub struct Fall {
    /// Metres from the line it hangs from to its foot.
    pub drop: f32,
    /// Metres its foot is behind that line.
    pub back: f32,
    /// How much wider it is at the foot, for each metre it falls.
    pub flare: f32,
    /// How much of its length is torn off here and there, 0 to 1.
    pub tear: f32,
}
```

How a [`Shape::mantle`] falls.

```rust
pub struct Clay { /* private fields */ }
```

Soft forms, one after another: each pressed onto, or cut out of, what was there.

* `pub fn new(soft: f32, rough: f32) -> Self`
* `pub fn soft(&mut self, soft: f32) -> &mut Self` - How softly what comes next runs into the rest.
* `pub fn ball(&mut self, at: Vec3, r: Vec3, s: Stain) -> &mut Self`
* `pub fn egg(&mut self, at: Vec3, r: Vec3, turn: Quat, s: Stain) -> &mut Self`
* `pub fn bone(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, s: Stain) -> &mut Self`
* `pub fn slab(&mut self, at: Vec3, half: Vec3, round: f32, turn: Quat, s: Stain) -> &mut Self`
* `pub fn lathe(&mut self, at: Vec3, line: &[(f32, f32)], deep: f32, s: Stain) -> &mut Self`
* `pub fn turned(&mut self, at: Vec3, turn: Quat, line: &[(f32, f32)], deep: f32, s: Stain) -> &mut Self`
* `pub fn robe(&mut self, at: Vec3, line: &[(f32, f32)], deep: f32, folds: f32, many: f32, s: Stain) -> &mut Self`
* `pub fn own(&mut self, felt: impl Fn(Vec3) -> f32 + Send + Sync + 'static, low: Vec3, high: Vec3, s: Stain) -> &mut Self` - Anything that can be felt: how far a place is from it, below zero inside. It is all in the box from `low` to `high`.
* `pub fn cut(&mut self) -> &mut Self` - The last form is taken away instead of added, and leaves its own colour in the hole.
* `pub fn fire(&self, cell: f32, into: &mut Shape)` - Walks a grid of this size through it, and adds its skin to `into`.


## `oz_engine::skeleton`

Bodies that bend. A sculpted rig is skinned over two dozen joints, every joint is a spring,
and a [`Pose`] only says where the joints would like to be: weight, lag and follow-through
come from the springs, and the feet find the floor by themselves.

```rust
pub enum Manner {
    /// As flesh does: every joint gives, and the bones stay on each other.
    Limp,
    /// As bones, armour and stone do: every piece falls by itself. Wants a hide made to come
    /// apart, see [`super::Hide::parts`].
    Apart,
    /// As shadows do: into the middle of itself, and gone.
    Drawn,
    /// It stays as it is, and is only worn away.
    Still,
}
```

How something ends.

```rust
pub type Thud = (Vec3, f32);
```

Something that landed: where (in the space of the body), and how hard in metres a second.

```rust
pub struct Fallen { /* private fields */ }
```

A body on its way down, and after.

* `pub fn new(doll: &Puppet, manner: Manner, pace: Vec3, blow: Vec3, ground: f32, size: f32, seed: u32) -> Self` - Lets go of a body as it stands. `pace` is how it was moving and `blow` what it was given on top, both in metres a second as the body sees them (turned with it); `ground` is how far below its feet the floor is, and `size` how much larger the world sees it than it was made.
* `pub fn age(&self) -> f32` - The seconds since it was let go.
* `pub fn middle(&self) -> Vec3` - Where its middle is now, in the space of the body.
* `pub fn go(&mut self, dt: f32, open: impl Fn(Vec3) -> bool, thuds: &mut Vec<Thud>)` - Goes on for `dt` seconds. `open` says whether a place, in the space of the body, is not inside a wall. What landed hard is put into `thuds`.
* `pub fn put(&self, doll: &Puppet, worn: f32, edges: &mut Vec<Vec3>, mut put: impl FnMut(Entity, Transform))` - Puts the joints where they are. `worn` from 0 to 1 is how much of it is no longer there: the ends of it go first. Where it is going just now is put into `edges`.

```rust
pub const JOINTS: usize = 24;
```

How many joints everything has; what it has no use for stays where it is.

```rust
pub const HIPS: usize = 0;
```

```rust
pub const WAIST: usize = 1;
```

```rust
pub const CHEST: usize = 2;
```

```rust
pub const NECK: usize = 3;
```

```rust
pub const HEAD: usize = 4;
```

```rust
pub const JAW: usize = 5;
```

```rust
pub const ARM: [usize; 2] = [6, 9];
```

Left and right: shoulder, elbow, wrist.

```rust
pub const LEG: [usize; 2] = [12, 16];
```

Left and right: hip, knee, ankle, and a fourth for those with four a side.

```rust
pub const HEM: usize = 20;
```

Cloth from the hips down.

```rust
pub const HEM2: usize = 21;
```

```rust
pub const TAIL: usize = 22;
```

```rust
pub const TAIL2: usize = 23;
```

```rust
pub struct Frame {
    pub body: Body,
    pub at: [Vec3; JOINTS],
    // and private fields
}
```

Where the joints of a body are, standing at rest.

```rust
pub struct Hide {
    pub scale: f32,
    /// How high its back is, in metres before it is scaled: what it would lie on, turned over.
    pub back: f32,
    /// The same skin cut at the joints, lit and glowing, for what comes apart: see [`Hide::cut`].
    pub parts: Option<[Option<Handle<Mesh>>; 2]>,
    // and private fields
}
```

A rig with its skin on, shared by everyone who looks like that.

* `pub fn cut(mut self, rig: &Rig, meshes: &mut Assets<Mesh>) -> Self` - Makes the skin that comes apart too: every face of it goes with one joint alone.

```rust
pub fn hide(
    rig: &Rig,
    body: Body,
    meshes: &mut Assets<Mesh>,
    poses: &mut Assets<SkinnedMeshInverseBindposes>,
) -> Hide
```

Hangs a rig's skin on its bones.

```rust
pub struct Pose {
    /// Pitch, yaw and roll for each joint. Pitch forward is up and out for a limb, back for a spine.
    pub turn: [Vec3; JOINTS],
    /// The hips, from where they stand.
    pub shift: Vec3,
    /// The whole of it, tipped about its feet: backward, and to the side.
    pub tip: Vec2,
    /// How quickly it gets there, and how little it overshoots.
    pub fast: f32,
    pub firm: f32,
    /// Let the hips down until something touches the floor.
    pub plant: bool,
}
```

Where a body would like to be.

* `pub fn set(&mut self, j: usize, x: f32, y: f32, z: f32)`
* `pub fn add(&mut self, j: usize, x: f32, y: f32, z: f32)`
* `pub fn arms(&mut self, x: f32, spread: f32, elbow: f32, wrist: f32)` - The same for both arms, mirrored: shoulder pitch, spread, elbow, wrist.
* `pub fn arm(&mut self, s: usize, x: f32, y: f32, z: f32, elbow: f32, wrist: f32)`
* `pub fn leg(&mut self, s: usize, hip: f32, knee: f32, out: f32)` - Hip, knee; the ankle keeps the foot level.
* `pub fn blend(&mut self, to: &Pose, k: f32)` - Toward another pose, all of it.

```rust
pub struct Puppet {
    pub root: Entity,
    pub skins: Vec<(Entity, bool)>,
    pub scale: f32,
    /// As [`Hide::back`].
    pub back: f32,
    // and private fields
}
```

Somebody standing in the world, moved by [`Puppet::drive`].

* `pub fn new(commands: &mut Commands, hide: &Hide, skin: &Handle<StandardMaterial>, art: &Art) -> Self` - Hangs a hide on joints of its own. Its [`Puppet::root`] is hidden until you place it and give it `Visibility::Inherited`, so that it is never seen for a moment where it is not.
* `pub fn like(&mut self, other: &Puppet)` - Takes up standing exactly as another stood, so that a change of coat is not a change of place.
* `pub fn kick(&mut self, j: usize, by: Vec3)` - Knocks a joint: it swings, and comes back by itself.
* `pub fn drive(&mut self, want: &Pose, dt: f32, mut put: impl FnMut(Entity, Vec3, Quat))` - Goes on by `dt` seconds toward `want`; `put` is given each joint's place and turn.
* `pub fn lean(&self) -> Quat` - How the whole of it is tipped.

```rust
pub fn stride(p: &mut Pose, phase: f32, swing: f32, knee: f32, crouch: f32)
```

Legs going: `phase` in radians, how far they swing and how much the knee gives.

```rust
pub fn sprint(p: &mut Pose, phase: f32, k: f32)
```

Legs at a run: driven up in front, folded behind, and both off the ground between one and the next.
Running flat out: `k` from 0 to 1 is how much of it is a run.

```rust
pub fn check(rig: &Rig, body: Body)
```

Panics where some of its skin hangs on nothing. For the tests of games that sculpt their own.


## `oz_engine::small`

The world drawn smaller than the window, and the words over it still sharp.

What a pixel costs is most of a frame on a weak graphics card, and the world bears being drawn
with fewer of them far better than words do. For games with Bevy's UI: put [`Small`] on the
cameras that draw the world and [`Words`] on the 2D camera the UI belongs to ([`words`] makes
one), and set [`Share`]. At a share of one the cameras draw straight to the window, and nothing
of this costs anything.

The small picture is said to be as large as the window, only coarser. So `world_to_viewport`
and `viewport_to_world` go on speaking of the same places as the pointer and the UI, and no
game has to know how small its world is just now.

[`keep_pace`] changes the share by itself, for as long as the frames come too slowly.
`OPNIX_SHARE=0.5` draws every game's world so, whatever is set: to look at it, and to measure.

```rust
pub struct Small;
```

A camera that draws the world, and may draw it small.

```rust
pub struct Words;
```

The camera the UI belongs to.

```rust
pub struct Share {
    /// What somebody chose.
    pub chosen: f32,
    /// Fewer pixels while the machine cannot keep up. Off: always as chosen.
    pub auto: bool,
}
```

How large the world is drawn, each way, against the window.

```rust
pub struct Pixels(pub UVec2);
```

How many pixels the world has just now, each way. For games that share it out among several
cameras: a `Viewport` counts in these, not in the window's.

```rust
pub fn words(order: isize) -> impl Bundle
```

A camera for the UI, over whatever other cameras draw on the window. (With a picture of its own
that is blended over theirs, so theirs may be smoothed and hers need not.)

```rust
pub fn keep_pace(
    time: Res<Time<Real>>,
    curtain: Option<Res<oz_shell::curtain::Curtain>>,
    share: Res<Share>,
    windows: Query<&Window, With<PrimaryWindow>>,
    monitors: Query<&Monitor>,
    mut pace: ResMut<Pace>,
)
```

Watches the frames, and draws fewer pixels while there is no time for all of them. A game runs
this only while it is being played: a loading level says nothing about pixels. (Behind the
curtain it waits by itself.)

```rust
pub struct SmallPlugin;
```


## `oz_engine::speaker`

`oz_sound` to the ears: [`start`] the mixer once and tell it everything through the channel it
gives. With `OPNIX_HEAR=film.wav` it goes into that file instead, in step with the pictures
[`crate::capture`] takes.

```rust
pub struct SpeakerPlugin;
```

```rust
pub struct Live(Mutex<Option<Mixer>>);
```

The mixer, waiting to be taken up by whatever plays sound here.

```rust
pub struct Stream(Option<Mixer>);
```

```rust
pub fn spare_threads() -> usize
```

Threads that may be spent on making sound: half of what there is, and never many.

```rust
pub fn start(commands: &mut Commands, live: &mut Assets<Live>) -> Sender<Command>
```

Begins to play, once, when the game starts. The instruments are made on other threads and come
in when they are ready: there is no music for the first second or so.


## `oz_engine::start`

What every game begins with: the one window of Opnix Zone, its loading screen, and the engine's
own drawing. Leave with `oz_shell::Leave`, never with `AppExit`.

```rust
pub struct EnginePlugin {
    /// What the window is called when the game is started by itself.
    pub title: String,
    /// Waits for the screen, so that no picture is torn.
    pub vsync: bool,
    pub fullscreen: bool,
    /// No window is opened and nothing is drawn: to measure or to test what else there is.
    pub unseen: bool,
    /// Where else what is logged should go.
    pub log: fn(&mut App) -> Option<BoxedLayer>,
}
```

Bevy with the engine's own drawing on top of it, and a window: the shelf's, when it was picked there. Add one of
[`crate::present::PresentPlugin`] and [`crate::present::PresentOverPlugin`] to it, and
`oz_input`'s `InputPlugin`.

* `pub fn new(title: impl Into<String>) -> Self` - With the window as the player likes it in every game.

```rust
pub fn present_mode(vsync: bool) -> PresentMode
```


## `oz_engine::surfaces`

Textured surfaces: every [`oz_core::texture::Surface`] baked into two texture arrays
(colour detail and normals, with mipmaps) and drawn by one material.

The static world is still vertex-coloured and merged into a few big meshes. Each vertex
also carries its surface in its first UV channel (`x` = array layer, `y` = tiles per
metre, see [`surface_uv`]); the shader (`surfaces.wesl`) projects that layer onto the
geometry in world space from all three axes and blends by the normal, so boxes, hulls
and terrain need no unwrapping. The paint stays the colour, the texture adds the
brickwork, the rust and the relief. Layer 0 is plain: no texture. A quarter over the number of the
layer says that it may be laid down in shifted patches, for what would show that it repeats.

What moves is drawn with [`Surfaces::moving`] instead: the same, laid on in the thing's own
space. With the other one the texture stays where it is while the thing goes through it.

```rust
pub type Textured = ExtendedMaterial<StandardMaterial, SurfaceMaps>;
```

The textured world material: the standard PBR material plus the surface arrays.

```rust
pub struct SurfaceMaps {
    pub detail: Handle<Image>,
    pub normal: Handle<Image>,
    /// x: how strongly the colour detail shows (0..1), y: relief strength, z: how far (m)
    /// the detail stays at full strength before fading toward the plain paint.
    pub strength: Vec4,
    /// x: 1 if the texture goes with the thing it is on, 0 if it is laid on in the world.
    pub moves: Vec4,
}
```

```rust
pub struct Surfaces {
    /// For what stands still: the texture is laid on in the world, without a seam between pieces.
    pub material: Handle<Textured>,
    /// For what moves: the texture is laid on the thing and goes with it.
    pub moving: Handle<Textured>,
}
```

The textured materials, for anything built from painted parts.

* `pub fn both(&self) -> [&Handle<Textured>; 2]` - Both, for a game that changes how they look.

```rust
pub fn surface_uv(paint: Paint) -> [f32; 2]
```

UV that selects `paint`'s surface for a vertex (see the module docs).

```rust
pub fn uv_of(surface: Surface) -> [f32; 2]
```

UV that selects a surface whatever the paint is.

```rust
pub fn ground_uv(layout: oz_core::worldgen::Layout) -> [f32; 2]
```

UV for a terrain vertex: rippled sand in the desert, earth everywhere else.

```rust
pub struct SurfacesPlugin;
```


## `oz_engine::swift`

Bevy's own light, without the work nobody sees.

Every lit surface in every game goes through one function of Bevy's, `apply_pbr_lighting`:
`StandardMaterial` and every material that extends it. It looks up the shadow of a lamp before it
asks whether the lamp reaches, and works out the highlight of a sun that is behind the wall. This
puts another in its place that comes to the same picture ([`Light::Swift`], for every quality),
or a plainer and quicker one ([`Light::Short`], for computers with hardly a graphics card).

Unlike [`crate::lean`], which draws less, this keeps everything a `StandardMaterial` can have:
normal and roughness pictures, skies that light the scene, baked light, occlusion. What few
things have (clear coats, glass, brushed metal, light maps) still goes through Bevy's own.

What it knows nothing of, because no game has it: rectangular lights, pictures thrown by a lamp,
contact shadows. A game that wants one of those sets [`Light::Whole`].

It is done on the text of Bevy's shader. Should a new Bevy have changed that, nothing is put in
place, a warning says so, and all that is lost is speed; the tests here say so sooner.

```rust
pub enum Light {
    /// As Bevy does it, to compare with.
    Whole,
    /// The same picture for less work.
    Swift,
    /// No shadows, and highlights only on what is smooth: about half the work again.
    Short,
}
```

How the light on things is worked out. Change it whenever; what is drawn with it is made anew.

```rust
pub fn glow(strength: f32) -> Bloom
```

The soft shine around what glows, for less: made of a third fewer lines, which nobody can tell
from more of them, for it is all blur.

```rust
pub struct SwiftPlugin;
```

For every game that is drawn with `StandardMaterial`, or with something that extends it.
(`OPNIX_LIGHT=whole` keeps Bevy's own, to compare pictures and times.)


## `oz_engine::turns`

Lamps draw their shadows only when these change, and then one after the other.

Bevy draws everything a lamp shines on again for every shadow in every frame, though a room mostly
stands still. With this, a lamp's shadows are drawn when something moves in its light, when it
turns itself, and now and then in any case; and when many are due, only a few in each frame,
those that have waited longest first. A shadow that comes a frame or two late is not seen.

For round lamps and spots. A sun's shadows follow the eye, so they are new in every frame.
Things that a shader moves (grass in the wind) are not noticed to have moved; with many of those
in a lamp's light, do without this.

```rust
pub struct Turns(pub usize);
```

How many lamps may draw their shadows in one frame.

```rust
pub struct TurnsPlugin;
```

For games whose lamps throw shadows. [`Turns`] says how many in one frame.


## `oz_engine::typeface`

The game's own typeface, built in code like everything else.

Each glyph is drawn below as a 7-row pixel grid (`#` = ink). At startup the
grids are turned into a real TrueType font - square pixels merged into
runs, one rectangle contour per run - and swapped in as Bevy's default
font, so every label in every screen uses it without naming it.
It is also what `crate::canvas` writes with. Lower-case letters share the capitals: the game speaks in capitals.

```rust
pub fn rows(letter: char) -> Option<&'static [&'static str]>
```

The rows of a letter (`#` is ink), for whoever draws them on pixels of their own.

```rust
pub fn font_file() -> Vec<u8>
```

A TrueType file for the glyphs above.

```rust
pub struct TypefacePlugin;
```

For games whose words are Bevy's UI (`ui` in the features of this crate).


## `oz_engine::warmup`

Whether the renderer has everything it needs. Bevy compiles its pipelines on other
threads and draws nothing with one that is not finished, so for the first moments (longer
on a slow machine) the picture is black or has holes in it.

Add [`WarmupPlugin`] and ask [`Warmup::is_done`] before a loading screen goes away, a
picture is taken or a frame is timed.

```rust
pub struct Warmup { /* private fields */ }
```

Shared between the game and the renderer, which runs on its own schedule.

* `pub fn is_done(&self) -> bool` - Everything asked for so far can be drawn.

```rust
pub struct WarmupPlugin;
```


## `oz_engine::volume`

Light worked out beforehand, on a grid of boxes: how it is packed for the graphics card.

Each box knows how much light, of which colour, falls on a surface that faces each of the six
ways, and [`crate::lean`] looks between the boxes. What it costs to draw is the same however
many lamps there are, so whatever does not move is better off in here. How the light is worked
out is each game's own affair.

```rust
pub type Six = [Vec3; 6];
```

Light on what faces x, -x, y, -y, z and -z. In candela to the square metre, for something white.

```rust
pub const SIDES: [Vec3; 6];
```

Which way each of the six looks.

```rust
pub fn squeeze(c: Vec3) -> u32
```

Three colours and what they are all times, in four bytes.

```rust
pub fn picture(size: [usize; 3], light: impl Fn(usize, usize) -> Vec3) -> Vec<u8>
```

A grid of `size` boxes (across, up, deep) as the renderer keeps it: six blocks, two high and
three deep. `light`: of the box with this number, x first and then y, which way.

```rust
pub fn image(size: [usize; 3], data: Vec<u8>) -> Image
```

The same as an image, for an `IrradianceVolume`.

