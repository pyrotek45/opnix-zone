# `oz_client`

Generated from the source by `cargo run -p api_docs`; do not edit by hand.

## `oz_client`

`oz_client` - everything a player sees, hears and touches.

The client never changes gameplay state directly. It reads the simulation
(`oz_sim`), draws it, and turns keyboard / mouse / gamepad input into
`PlayerInput` and `PlayerCommand`s. Because host and client simulate the
same components, this crate does not care which side of the network it is on.

* [`settings`] - persistent options.
* [`input`] - one `Controls` resource fed by keyboard, mouse and gamepad.
* [`art`] - bakes block models into batched, vertex-coloured meshes.
* [`scene`] - terrain, water, props, sky and the day/night lighting.
* [`actors`] - visuals for enemies, structures, ore, projectiles, players.
* [`view`] - first-person camera, low-resolution render target, viewmodel.
* [`fx`] - tracers, particles and explosions.
* [`punch`] - heavy combat feedback: hit-stop, kill confirms, damage numbers, big blasts.
* [`ui`] - a small widget kit with mouse, keyboard and gamepad focus.
* [`avatar`] - the TV-headed robot operators and their animation rig.
* [`showroom`] - an off-screen stage behind menus, lobby and gunsmith.
* [`objectives`] - domination flags, search and destroy's bomb, rounds and markers.
* [`menu`], [`lobby`], [`naming`], [`loadout`], [`gunsmith`], [`stations`], [`hud`] - the screens.
* [`war`] - the battlefield: vehicles, field works, building and deploying.
* [`retro`] - the ordered-dither post-process.
* [`audio`] - procedural sound playback.
* [`reel`] - a film camera for trailers: shots from a list, frame by frame, with their sound.

```rust
pub enum ClientSet {
    /// Read devices, drive menus, write `PlayerInput`.
    Input,
    /// Spawn and animate visuals from simulation state.
    Present,
}
```

Client-side frame ordering, all of it after the simulation has run.

```rust
pub struct ClientPlugin {
    pub title: String,
}
```

```rust
pub struct GameTitle(pub String);
```


## `oz_client::actors`

Visuals for simulated entities.

The simulation spawns bare gameplay components; this module notices them
(`Added<T>`) and attaches baked models. Because clients reconstruct the
same components from snapshots, the code is identical for host and client.

```rust
pub struct Models { /* private fields */ }
```

Per-match baked models, indexed like the catalog.

```rust
pub struct Motion { /* private fields */ }
```

Animation state on a model root.

```rust
pub struct ActorsPlugin;
```


## `oz_client::ambient`

The living parts of a map that are only for the eyes: grass, the fountain's spray, flags
rippling on the rooftops, and the weather - rain streaking past the camera, grey light for
overcast days, thick fog. (The clouds are in `sky`.)

```rust
pub struct AmbientPlugin;
```


## `oz_client::announcer`

The announcer's voice, if this machine has one.

Nothing ships with the game - it is all code, no recordings - so the voice is
optional: install [Piper](https://github.com/rhasspy/piper) and a voice model and
the announcer reads out callouts ("Enemy radar plane spotted", "Incoming
artillery", "Mission complete"...). It is found by:

* the `piper` program: `OPNIX_PIPER=/path/to/piper`, or `piper` on the `PATH`;
* a voice model: `OPNIX_PIPER_MODEL=/path/to/voice.onnx`, or the first `.onnx`
  file in the game's config folder under `voice/`.

Lines are rendered on a background thread the first time they are needed (the
common ones while the game starts) and kept, so later calls play at once.
Without Piper the callouts still show on screen and the alarm still sounds.

```rust
pub struct AnnouncerPlugin;
```


## `oz_client::art`

Turns block models into GPU meshes.

Performance is the point of this module. A model with thirty parts is
*baked* into at most four meshes (lit body, unlit glow, and two leg
groups), all vertex-coloured so the entire game shares two materials.
Identical models share mesh handles, which lets the renderer batch a horde
of a thousand enemies into a handful of instanced draw calls.

```rust
pub const COAT: f32 = -1.0;
```

Finishes that move with what they are on, unlike the textures of walls and floors (see
`surfaces.wesl`): a camouflaged coat with scratches, the same with mud up its lower half, and
plain wear.

```rust
pub const MUDDY_COAT: f32 = -2.0;
```

```rust
pub const WORN: f32 = -3.0;
```

```rust
pub const MUDDY: f32 = -4.0;
```

```rust
pub const BURNT: f32 = -5.0;
```

```rust
pub fn muddy(baked: &Baked, meshes: &mut Assets<Mesh>)
```

Mud on the lower half of a baked model (whose origin is on the ground).

```rust
pub struct MeshBuilder { /* private fields */ }
```

Accumulates painted primitives into one vertex-coloured mesh.

* `pub fn is_empty(&self) -> bool`
* `pub fn build(self) -> Mesh`
* `pub fn build_fixed(self) -> Option<(Mesh, Aabb)>` - For something that stays where it is and as it is: only the GPU keeps the vertices, so the bounds come with it. None if there is nothing in it.

```rust
pub const NORMAL: MeshVertexAttribute;
```

Normals and colours in half the space (the shaders see the same numbers): a large map has
many millions of vertices.

```rust
pub const COLOR: MeshVertexAttribute;
```

```rust
pub fn small_normal(n: &[f32; 3]) -> [i16; 4]
```

```rust
pub fn small_color(c: &[f32; 4]) -> [u16; 4]
```

```rust
pub fn bounds_of(positions: &[[f32; 3]]) -> Option<Aabb>
```

```rust
pub fn fixed_usage() -> RenderAssetUsages
```

Where the vertices of the fixed world are kept: on the GPU alone (or, for counting them,
here as well).

```rust
pub const KEEP_FOR_BOUNDS: RenderAssetUsages = RenderAssetUsages::all();
```

Meshes that move about keep their vertex data on the CPU as well as the GPU. Bevy can only
compute a mesh's bounding box (used for culling) while that data exists,
and shared meshes are spawned long after they are built: without it,
robots and props were culled while in plain view and flickered in and out.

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
* `pub fn add_box(&self, builder: &mut MeshBuilder, center: Vec3, half: Vec3, paint: Paint, skip: u8)` - An upright box without the faces nobody can see: bit `i` of `skip` leaves out face `i` (+x, -x, +y, -y, +z, -z).
* `pub fn add_triangle(&self, builder: &mut MeshBuilder, [a, b, c, ]: [Vec3; 3], paint: Paint)` - One flat triangle, facing the way it winds (counter-clockwise from the front).
* `pub fn add_hull(&self, builder: &mut MeshBuilder, hull: &Hull, offset: Transform)` - A fused solid: its convex hull, faceted.
* `pub fn add_model(&self, lit: &mut MeshBuilder, unlit: &mut MeshBuilder, model: &BlockModel, offset: Transform)` - Merges a whole model (any paints) into lit and unlit builders at `offset`.
* `pub fn bake(&self, model: &BlockModel, meshes: &mut Assets<Mesh>) -> Baked`
* `pub fn bake_plain(&self, model: &BlockModel, least: f32, meshes: &mut Assets<Mesh>) -> Option<Handle<Mesh>>` - The lit part of a model for seeing from afar: nothing thinner than `least` metres, and no edges taken off. None if nothing is left.
* `pub fn spawn(&self, commands: &mut Commands, root: Entity, baked: &Baked)` - Attaches a baked model's meshes as children of `root`.

```rust
pub struct ArtPlugin;
```


## `oz_client::audio`

Sound playback. Every sound is synthesised by `oz_core::synth`, on background threads while
the game starts (what the menu needs first), so nobody waits for it.

* **Distance:** a sound with a position is panned between the ears, fades as far as it
  carries ([`Sfx::carry`]: feet a dozen metres, guns across the valley), loses its edge on
  the way, and takes its time: a blast 300 m off is seen before it is heard.
* **Place:** a shot is only the shot; what comes back of it ([`Sfx::Tail`]) depends on
  where you stand - a room, a street or open country. A wall in between muffles.
* **Mix:** levels are made in the synthesiser. Blasts and gunfire push the surroundings
  down for a moment, a flashbang or a near miss leaves the ears dull and ringing, and when
  there is more going on than anyone could tell apart, the quietest is left out.
* **Variety:** busy sounds have several takes plus a little random pitch.
* **Ambience:** wind, rain (on the roof, when there is one), surf by the sea, birds by day,
  a machine drone at night, the quiet of rooms - and music in the menus.
* **Sound packs:** any sound can be replaced by recordings. Put WAV files
  in a `sounds` folder (next to the game, in the working directory, or in
  the settings folder) named after the sound - `shot_3.wav`, `step.wav`,
  `step_wood.wav`, `explosion.wav`... - and add `_2`, `_3` for extra takes.
  See [`file_name`] for the names.

```rust
pub struct Engine;
```

A looping sound attached to a moving thing (a rocket's motor, a drone's rotors).

```rust
pub struct AudioFxPlugin;
```

```rust
pub fn file_name(sfx: Sfx) -> String
```

The file name a sound pack uses for a sound: the carbine -> `shot_3`, `StepWood` -> `step_wood`.


## `oz_client::avatar`

Robot operators with television heads.

Every player is a jointed robot: hips, two-part legs, torso, an aiming
rig carrying arms and the gun, and a boxy CRT head whose screen shows a
face. The rig is animated procedurally from a [`Pose`] - run cycles,
crouching, going prone, looking up and down, reloading, sprinting and
falling over - and the face changes with what the robot is doing.

The same rig is used in the world (other players and bots) and in the
showroom (menus, lobby, model lineup).

```rust
pub struct RobotParts { /* private fields */ }
```

```rust
pub struct Pose {
    /// Signed ground speed along the facing direction, m/s.
    pub speed: f32,
    /// Ground speed sideways, m/s (right is positive).
    pub strafe: f32,
    /// Off the ground, and how fast it is rising or falling (m/s).
    pub airborne: bool,
    pub rise: f32,
    /// How fast the body turns on the spot (radians a second, left is positive).
    pub turning: f32,
    /// How long the gun in its hands takes to reload, in seconds (0: unknown).
    pub reload_time: f32,
    pub stance: u8,
    pub pitch: f32,
    pub aiming: bool,
    pub reloading: bool,
    pub sprinting: bool,
    /// On a ladder, and how fast it is climbing (m/s).
    pub climbing: bool,
    pub climb_rate: f32,
    pub dead: bool,
    /// Leaning around cover, -1 (left) to 1 (right), smoothed.
    pub lean: f32,
    /// In cover: how far to turn the body (radians, relative to where the player looks)
    /// so its back is to the wall.
    pub cover: Option<f32>,
    /// Firing blind from cover: the gun held up over the top (or round the edge).
    pub blind: bool,
    /// Force a face (showroom); otherwise the face follows events.
    pub face: Option<usize>,
    /// In a vehicle: 1 sitting in it, 2 standing at its gun; and both hands busy with it.
    pub seated: u8,
    pub unarmed: bool,
    /// Where the boots of somebody sitting are, over their seat's foot.
    pub sole: Option<f32>,
    /// Under a roof too low for antennae (or on the way there).
    pub low: bool,
    /// Which way the vehicle or its gun turns the body, and where it wants the hands: both from
    /// this robot's feet, facing where it looks.
    pub frame: Option<Quat>,
    pub hands: Option<[Vec3; 2]>,
    /// How far the body still is from where it belongs, on its way into or out of a seat.
    pub hop: Vec3,
    /// On the way there hand over hand (with `frame` and `hands`): the soles, how far it leans
    /// forward, and the hips from the body's origin.
    pub climb: Option<Climb>,
    /// Walking somewhere: which way the body faces, from where the player looks.
    pub heading: Option<f32>,
    /// The gun hangs on its back.
    pub slung: bool,
    /// Holding a rocket tube: carried up on the shoulder instead of at the hip.
    pub shoulder: bool,
}
```

What a robot should be doing. Filled from gameplay for players, or set directly in the showroom.

```rust
pub struct Climb {
    pub feet: [Vec3; 2],
    pub lean: f32,
    pub hips: Vec3,
    /// How far the knees point out to the sides.
    pub splay: f32,
}
```

See [`Pose::climb`].

```rust
pub struct Rig {
    /// Parts not drawn: limbs shot off, or blown away on death (see `HIDE_*`).
    pub hidden: u8,
    pub dazed: f32,
    pub angry: f32,
    pub hurt: f32,
    // and private fields
}
```

Joint handles and animation state for one robot.

```rust
pub struct PlayerRobot;
```

Marks a robot that belongs to a player in the world.

```rust
pub struct AvatarPlugin;
```

```rust
pub struct AnimateRigs;
```

Label for the system that poses every robot.

```rust
pub fn bake_robots(
    mut commands: Commands,
    art: Res<Art>,
    mut meshes: ResMut<Assets<Mesh>>,
)
```

Makes [`RobotParts`]. For robots outside a match, add this at startup and [`animate_rigs`] every frame.

```rust
pub fn spawn_robot(
    commands: &mut Commands,
    art: &Art,
    parts: &RobotParts,
    root: Entity,
    team: u8,
    gun: Option<&Baked>,
) -> Rig
```

Builds a robot under `root` and returns its rig. `gun` is placed in its hands.

```rust
pub struct GunCache(HashMap<(u8, [u8; SLOT_COUNT], u8, Mods), Baked>);
```

Third-person gun meshes, baked once per (weapon, parts) combination.

* `pub fn get(&mut self, art: &Art, meshes: &mut Assets<Mesh>, content: &Content, weapon: u8, parts: [u8; SLOT_COUNT]) -> Option<Baked>`
* `pub fn clear(&mut self)`

```rust
pub struct Torch { /* private fields */ }
```

A robot's shoulder lamp: the beam other players see coming round a corner at night.

```rust
pub fn animate_rigs(
    time: Res<Time>,
    mut trace: Local<Option<bool>>,
    mut rigs: Query<(&mut Rig, &Pose)>,
    mut transforms: Query<&mut Transform, Without<Rig>>,
    mut visibility: Query<&mut Visibility, Without<Rig>>,
)
```

Drives every joint from the pose.

Everything is procedural: stance changes blend through weights that ease
in, the hips ride a spring so crouching and popping up have weight, gait
cycles scale with speed, the reload is a sequence of offsets driven by a
timer, and recoil is an impulse on a bouncy spring.


## `oz_client::avatar::death`

The ways a robot can go down.

```rust
pub const CRUMPLE: u8 = 0;
```

Body shot: the knees buckle, then it pitches forward onto its face.

```rust
pub const SLUMP: u8 = 1;
```

Headshot: a stiff jolt, knees go, then it slumps over the way it was hit.

```rust
pub const KNOCKBACK: u8 = 2;
```

Close-range blast or shotgun: thrown back off its feet, twisting as it goes.

```rust
pub const PRONE: u8 = 3;
```

Already down on the ground (downed, or shot while prone): a last shudder, then it
rolls half over and goes still. It never gets up first.

```rust
pub const SPIN: u8 = 4;
```

Body shot from the side: spun round by the hit, staggers a step and topples sideways.

```rust
pub const STAGGER: u8 = 5;
```

Stumbles back two steps, arms flailing, and lands flat on its back.


## `oz_client::bindings`

Remappable keyboard, mouse and gamepad controls.

Every gameplay action reads its key through [`Bindings`], which lives in
the settings file as `bind.<action>=<key>` lines. The CONTROLS screen
(from SETTINGS) lists them; pick one and press the new key or mouse
button. A key already used elsewhere swaps places, so nothing is lost.
Weapon number keys, Escape and the menu keys stay fixed.

```rust
pub enum Action {
    Forward,
    Back,
    Left,
    Right,
    Fire,
    Aim,
    Reload,
    Interact,
    Jump,
    Sprint,
    Crouch,
    Prone,
    Cover,
    Gear,
    Inspect,
    Loadout,
    Scoreboard,
    Chat,
    Killstreak,
    TeamComms,
    Melee,
    Suppressor,
    Flashlight,
    ScopeZoom,
    Field,
}
```

Everything a player can rebind.

* `pub const ALL: [Action; 25]`
* `pub fn title(self) -> &'static str` - Shown on the controls screen.

```rust
pub struct Bindings(pub [Bind; Action::ALL.len()]);
```

The current key for every [`Action`], in [`Action::ALL`] order.

* `pub fn get(&self, action: Action) -> Bind`
* `pub fn label(&self, action: Action) -> String` - Short name of an action's key, for on-screen prompts.
* `pub fn set(&mut self, action: Action, bind: Bind)` - Binds `action` to `bind`; whatever held that key takes the old one.
* `pub fn load_line(&mut self, key: &str, value: &str)` - Reads a `bind.<id>` line from the settings file.
* `pub fn save_lines(&self) -> String`

```rust
pub struct Capture {
    pub action: Option<Action>,
    /// The gamepad job waiting for a new button (index into [`PAD_ROLES`]).
    pub pad: Option<usize>,
    /// The gamepad page is open.
    pub pad_page: bool,
    // and private fields
}
```

The action waiting for a new key, if any.

```rust
pub const PAD_ROLES: [(GamepadButton, &str); 14];
```

What each gamepad button does, by its place on an untouched pad.

```rust
pub struct BindingsPlugin;
```

```rust
pub fn build_controls(
    mut commands: Commands,
    dirty: Res<UiDirty>,
    screen: Res<Screen>,
    settings: Res<Settings>,
    capture: Res<Capture>,
    controls: Res<Controls>,
    phase: Res<State<MatchPhase>>,
)
```

The CONTROLS screen: two columns of actions and their keys.


## `oz_client::bushes`

Bushes: the one piece of cover you can walk into. They hide you, but they
give you away: anyone moving through one makes it shake and rustle loudly
enough to be heard across the street. (They stop no bullets.)

```rust
pub struct Bush {
    /// The bush's resting turn.
    pub yaw: f32,
    pub radius: f32,
    /// How hard it is shaking (decays to 0).
    pub shake: f32,
    /// Seconds until it can rustle again.
    pub heard: f32,
}
```

```rust
pub struct BushesPlugin;
```


## `oz_client::career`

Career: levels, unlocks and rank, kept on this machine.

* **Experience** comes from kills (more for headshots), match wins and clearing a
  terrorist hunt. Levels unlock guns: everyone starts with the basics, the rest
  open up level by level.
* **Weapon mastery**: kills with a gun unlock its attachments, slot by slot - the
  first option in each slot is free, every next one needs more kills with that gun.
* **Rank**: ranked matches move rank points up on a win and down on a loss, through
  bronze, silver, gold, platinum and diamond.

The armory shows what is locked and what it takes; classes only ever use what is
unlocked. Saved next to the settings as `career.txt`.

```rust
pub const XP_KILL: u32 = 100;
```

Experience for each thing you do.

```rust
pub const XP_HEADSHOT: u32 = 50;
```

```rust
pub const XP_WIN: u32 = 500;
```

```rust
pub const XP_MATCH: u32 = 150;
```

```rust
pub const KILLS_PER_PART: u32 = 12;
```

Kills with a gun for each further attachment in a slot.

```rust
pub const DIVISIONS: [&str; 5] = ["BRONZE", "SILVER", "GOLD", "PLATINUM", "DIAMOND"];
```

```rust
pub struct Career {
    pub xp: u32,
    /// Kills with each catalog weapon.
    pub kills: Vec<u32>,
    pub wins: u32,
    pub matches: u32,
    /// Ranked points (0 = bottom of bronze).
    pub rank: u32,
}
```

* `pub fn level(&self) -> u32`
* `pub fn progress(&self) -> f32` - 0..1 through the current level.
* `pub fn kills_with(&self, weapon: u8) -> u32`
* `pub fn gun_unlocked(&self, weapon: u8) -> bool`
* `pub fn part_unlocked(&self, def: &WeaponDef, content: &Content, weapon: u8, slot: usize, variant: u8) -> bool` - Is this attachment (an index in the slot's option list) unlocked on this gun?
* `pub fn part_kills(rank: usize) -> u32` - Kills needed with `weapon` for the option at position `rank` in a slot.
* `pub fn division(&self) -> (&'static str, u32)` - Division name and points into it.
* `pub fn enforce(&self, loadout: &mut Loadout, content: &Content)` - Replaces anything locked in a class with what this career can use.
* `pub fn load() -> Self`
* `pub fn save(&self)`

```rust
pub fn xp_for(level: u32) -> u32
```

Total experience needed to reach `level` (level 1 is free).

```rust
pub fn gun_level(weapon: u8) -> u32
```

The level that unlocks a catalog weapon. The four basics are there from the start;
the rest open one every couple of levels, in catalog order.

```rust
pub struct CareerPlugin;
```


## `oz_client::chat`

Text chat: press T, type, Enter to send, Esc to cancel. Messages travel as
commands to the host, which relays them to everyone; the last few lines
show in the lower left and fade after a while.

```rust
pub struct ChatLog { /* private fields */ }
```

```rust
pub struct ChatPlugin;
```


## `oz_client::clipboard`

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
pub fn paste_all() -> Option<String>
```

The clipboard's text as it is, however long (a map's code may come with line breaks).

```rust
pub fn clean(text: &str) -> String
```

Pasted text on one line: no surrounding whitespace, inner line breaks dropped.


## `oz_client::compass`

The compass along the top of a battlefield: which way you look, in words and degrees to call
out, with the points, what teammates have marked, and your friends by name.

North is up on every map (negative z). A friend is a person on your side, not a bot: they have
a colour of their own here, over their heads, on the minimap and on the field map.

```rust
pub const EDGE: TextShadow;
```

A dark edge for small words: the usual shadow is too far off for them.

```rust
pub fn friend_color(settings: &Settings) -> Color
```

The colour of friends, everywhere.

```rust
pub fn is_friend(them: &Player, me: &Player) -> bool
```

Is that a person on my side?

```rust
pub fn metres(far: f32) -> String
```

Metres as they are said: in fives, and in tens once it is far.

```rust
pub struct Below { /* private fields */ }
```

Something else at the top of the screen, which makes room for the compass.

* `pub fn hud(at: f32) -> Self` - Something in the HUD's root.
* `pub fn screen(at: f32) -> Self` - Something right on the screen.

```rust
pub struct CompassPlugin;
```


## `oz_client::cover`

Snap-to-cover, in the style of the third-person cover shooters.

Press **Take cover** facing a wall within a couple of metres and you snap
onto it, back to the wall, with the camera pulled out over your shoulder.
Left / right moves you along the wall and stops you at its edge. Behind
low cover you crouch. Press it again, or pull away from the wall, to snap off.

Aiming from cover goes back to first person: behind low cover you pop up
over it; at a corner you lean out around it. Let go and you are back behind
the wall. Firing *without* aiming is blind fire: only the gun goes over
the top or round the corner - your head stays safe, your aim does not.
Jump behind low cover (or a window sill) to vault over it.

All of this only shapes the local player's [`PlayerInput`] - movement,
stance and the peek offset (`lean`) - which the simulation already
replicates and uses for hitboxes, so whatever you show of yourself can be
shot, online included.

```rust
pub struct Wall {
    /// Out of the wall, toward the player (horizontal, unit length).
    pub normal: Vec3,
    pub low: bool,
}
```

```rust
pub struct Cover {
    /// Behind this wall right now.
    pub wall: Option<Wall>,
    /// A wall is close enough to take cover against (for the prompt).
    pub available: bool,
    /// Aiming out of cover (first-person view while it lasts).
    pub aiming: bool,
    /// Which edges of the wall are within reach: -1 left, 1 right (along the wall, facing out).
    pub edges: [bool; 2],
    // and private fields
}
```

* `pub fn third_person(&self) -> bool` - The camera should be over the shoulder.

```rust
pub struct CoverPlugin;
```


## `oz_client::debuglog`

A debug log the player can send back when something goes wrong.

Every run writes `debug.log` in the game's config folder (the previous run's log is kept
as `debug.old.log`):

* a header: build, launch arguments, operating system, graphics adapter, settings;
* each match: mode, map, seed and rules;
* warnings and errors from the engine and the game;
* kills, deaths and kill cams as they happen;
* twice a second, a one-line status (frame rate, your position, stance, health, gun, ammo,
  cover, camera) kept in memory for the last 20 seconds.

Press **F8** the moment something looks wrong: an `ISSUE #n` block goes into the log
with the last 20 seconds of status lines, a full snapshot of every player and bot (where
they are, what they are doing, what they are aiming at) and the frame-time history. A
note on screen confirms it and says where the file is. Then describe what you saw
alongside the log.

```rust
pub fn log_path() -> Option<PathBuf>
```

Where this run's log is written.

```rust
pub fn write(text: &str)
```

Appends lines to the log.

```rust
pub fn log_layer(_app: &mut App) -> Option<BoxedLayer>
```

For `LogPlugin::custom_layer`: engine and game warnings and errors (and the game's own
info lines) also go to the debug log.

```rust
pub struct DebugLogPlugin;
```


## `oz_client::devshots`

Developer test hooks driven by environment variables. None of this runs unless asked for.

* `OPNIX_AUTOSTART=1` starts the match from the lobby straight away (host / offline).
* `OPNIX_KILLCAM_TEST=dir` checks the kill cam against the truth: while you are alive a
  second camera rides in the nearest enemy's real eye (their live position, stance, lean
  and aim) and saves what it sees as `dir/live_<t>.png`; when the kill cam plays, each
  replayed moment is saved as `dir/replay_<t>.png` with `t` on the same clock, and both
  are logged to `dir/views.csv` so the camera numbers can be compared too. Quits after
  the first kill cam.
* `OPNIX_ADS=weapon[:o,m,b,u,g,s,a]` holds the local player down the sights of that catalog
  weapon, fitted with those parts (slot variants), looking level (`OPNIX_ADS_PITCH` radians),
  to photograph the sight picture with `OPNIX_SHOTS` (`OPNIX_ADS_HIP=1`: held at rest;
  `OPNIX_ADS_FIRE=1`: trigger held).
* `OPNIX_SHATTER_CARS=secs`: (offline host) every car's windows shatter that many seconds
  into the live match, for photographing the glass going.
* `OPNIX_SCRIPT="3 pad South; 4 shot a.png; 5 quit"`: plays the whole program with a made
  controller, each command at its second (see [`script`]).
* `OPNIX_DOWN_TEST=1`: (offline host, a mode with revives) the nearest other robot is
  brought 5 m in front of you, shot down at 4 s and finished off at 7 s, for checking that
  a robot already down dies where it lies.
* `OPNIX_GARAGE=dir`: pictures of every vehicle from all round, taken in the menus, then quits.
  (`OPNIX_GARAGE_KINDS=Tank,Jeep`; with a `!` it is burnt out, with a `1` on the other side.)
* `OPNIX_CREW=30:20:4,...`: a camera beside whatever you ride in (yaw and lift in degrees, metres
  off), a new one every four seconds.
* `OPNIX_EYE=0:90:200:180:-10,...`: a free camera (x, height, z in metres; yaw and pitch in
  degrees), five seconds at each; the picture just before it moves on is kept as
  `$OPNIX_EYE_DIR/eye<n>.ppm`. For looking at a map and its sky from the air.
* `OPNIX_HOUR=n`: (offline host) the lobby's time of day setting, by number.
* `OPNIX_WAR=what,...`: (offline host, Battlefield) `rich`: supplies to spend; `works`: one of
  every field work in a row ahead of you; `Jeep`, `Tank`, `Carrier` (`Tank1`: the second seat):
  you start in one; `wreck`: the vehicle nearest you
  is badly hurt after ten seconds; `burn`: another burns out; `pop`: a tank ahead of you is hit,
  then blows up; `field`: your vehicle starts out in the open; `die`: you do; `drop`: you fall
  from high up; `byTank`, `byScout1`, `bySentry`, `bySky`: an enemy gets that 45 m ahead and
  you can take one hit, for the kill cam (`OPNIX_CREW` looks at you under your parachute too);
  `friends`: four people (not bots) on your side, for the compass and the rest; `points`: your side holds them all.
* `OPNIX_FILM=dir`: (offline host, Battlefield) films somebody getting into and out of every
  seat of every vehicle, and from seat to seat, as `dir/<vehicle><seat>/<frame>.ppm` at 30 frames a
  second (however long each takes to draw), then quits. (`OPNIX_FILM_ONLY=Tank0,Jeep0-2`)
* `OPNIX_REEL=shots.txt` films a trailer by a list of shots, with sound: see [`crate::reel`].
* `OPNIX_BOARD=0.5`: whoever starts in a vehicle climbs in and out of it over and over, at this
  speed.

```rust
pub struct DevShotsPlugin;
```

```rust
pub fn save_ppm(path: String) -> impl FnMut(On<ScreenshotCaptured>)
```

Saves a screenshot as a plain PPM (no image encoders needed); `path` ends in `.png` for
readability and is written as `.ppm` beside it.


## `oz_client::dizzy`

Little things shared by every rig's animation: the ring of stars that spins over a head
knocked silly by a flash, and the springs that rock a body when it is hit.

```rust
pub const STARS: usize = 4;
```

How many stars circle a dazed head.

```rust
pub fn star_model() -> BlockModel
```

One four-pointed sparkle, flat, facing every way at once (two crossed sheets).

```rust
pub fn spawn_stars(
    commands: &mut Commands,
    art: &crate::art::Art,
    star: &Baked,
    parent: Entity,
    height: f32,
) -> Entity
```

A hidden ring of stars over a head (a child of `parent`, `height` above it), and its stars.

```rust
pub fn spin_stars(
    ring: Entity,
    dazed: f32,
    t: f32,
    transforms: &mut Query<&mut Transform, impl bevy::ecs::query::QueryFilter>,
    visibility: &mut Query<&mut Visibility, impl bevy::ecs::query::QueryFilter>,
)
```

Spins and bobs a ring of stars, shown while `dazed` (seconds left) is above zero; the
ring shrinks away over the last half second.

```rust
pub struct Jolt {
    pub value: f32,
    pub velocity: f32,
}
```

A damped spring toward zero, for the jolt of a hit: kick its velocity, it swings and settles.

* `pub fn kick(&mut self, by: f32)`
* `pub fn update(&mut self, stiffness: f32, damping: f32, dt: f32) -> f32`

```rust
pub fn flash_daze(
    eye: Vec3,
    look: Vec3,
    at: Vec3,
    radius: f32,
    seconds: f32,
    statics: &oz_sim::prelude::Statics,
) -> Option<f32>
```

How dazed a robot or husk at `eye`, looking along `look`, is left by a flash at `at`
(seconds), or none if it was out of range or behind a wall. The same rule the server
uses for bots, so everyone sees stars over the same heads.

```rust
pub struct DizzyPlugin;
```

Stars circling the top of your own screen after a flashbang, fading with the daze.


## `oz_client::extraction_hud`

Extraction on screen: the round, district and contract in the corner, the city's alert
meter, your bag (slots and value), your ability and its cooldown, the three pickups and
where they stand, markers over the pads and the high-value target, and the helicopters
themselves. Between rounds `shop_screen` draws the shop (or the run's summary) in place of
the results.

Everything is read from `MatchState::extract`, so it is the same on a host and on a client.
The ability goes out as `PlayerCommand::Mode(act::ABILITY)` on the killstreak key, and the
shop's buttons as `PlayerCommand::Mode(shop code)`.

```rust
pub struct ExtractionHudPlugin;
```

```rust
pub struct ShopTab(pub usize);
```

Which page of the shop is open.


## `oz_client::frametime`

`OPNIX_FRAMETIME=secs`: a developer's frame-cost probe. Once the match is live it counts
frames for that many seconds (after a 3 s settle) and prints the mean, 95th percentile and
worst frame time, the meshes in the world and how many of their triangles are drawn, for
comparing art passes. With `OZ_TOUR` set the camera visits the same views every run.

```rust
pub struct FrameTimePlugin;
```


## `oz_client::fx`

One-shot effects: tracers, beams, sparks, gibs and explosions.

All particles are unit primitives sharing the palette materials, so even a
full burst batches into a few draw calls. A hard cap keeps worst-case
fights cheap.

```rust
pub struct BulletHole;
```

A bullet hole left in a wall (the oldest are cleared past a cap).

```rust
pub fn fragment(
    commands: &mut Commands,
    art: &Art,
    shape: Shape,
    paint: Paint,
    at: Vec3,
    size: Vec3,
    velocity: Vec3,
    life: f32,
)
```

A loose fragment for other modules (glass, splinters, rubble): flies, falls and shrinks away.

```rust
pub struct Particle { /* private fields */ }
```

```rust
pub struct DeathInfo {
    pub killer: Option<u8>,
}
```

Who last took the local player down, for the death screen and kill-cam.

```rust
pub struct PlaySfx {
    pub sfx: Sfx,
    pub at: Option<Vec3>,
    pub volume: f32,
    /// Seconds to wait before playing (casings landing, a reload's second click).
    pub delay: f32,
    /// Playback speed: above 1 is higher (hit ticks climb as a burst lands).
    pub pitch: f32,
    // and private fields
}
```

Request to play a sound. Consumed by the audio module when it is enabled.

* `pub fn new(sfx: Sfx, at: Option<Vec3>) -> Self`
* `pub fn shot(voice: Voice, quiet: bool, at: Option<Vec3>) -> Self` - A gun going off. (What has no powder in it has nothing for a suppressor to do, and is only fainter.)
* `pub fn ui(sfx: Sfx) -> Self` - A non-positional interface sound.
* `pub fn later(self, delay: f32) -> Self`
* `pub fn quiet(self, volume: f32) -> Self`
* `pub fn pitched(self, pitch: f32) -> Self`

```rust
pub struct FxPlugin;
```


## `oz_client::gunsmith`

The gunsmith: customise a weapon slot by slot while it turns on the
showroom stage. Hovering (or focusing with a pad) any part previews it on
the 3D model and in the stat bars before you commit; picking it sends an
ordinary `EquipPart` command, so the host still validates and charges.

```rust
pub const BARS: [&str; 8];
```

```rust
pub const WEIGHT_BAR: usize = 6;
```

The one bar where longer is worse: weight slows you down.

```rust
pub fn better(index: usize, now: f32, then: f32) -> bool
```

Is going from `now` to `then` on bar `index` an improvement (drawn green)?

```rust
pub struct GunsmithPlugin;
```

```rust
pub fn bars(stats: &Resolved) -> [f32; 8]
```

Each stat as 0..1 for the bars.

```rust
pub fn build_gunsmith(
    mut commands: Commands,
    dirty: Res<UiDirty>,
    screen: Res<Screen>,
    controls: Res<crate::input::Controls>,
    content: Option<Res<Content>>,
    rules: Option<Res<Rules>>,
    state: Option<Res<MatchState>>,
    players: Query<&Arsenal, With<LocalPlayer>>,
)
```


## `oz_client::help`

HOW TO PLAY: what every key does, for whichever device is in your hands, and what the
mode you are in wants from you. F1 opens and closes it from anywhere (menus or mid-match);
it is also on the main menu and the pause menu. Keys are read from the player's own
bindings, so it is never out of date.

```rust
pub struct HelpPlugin;
```

```rust
pub struct HelpBack(pub Screen);
```

The screen HOW TO PLAY was opened from.

```rust
pub type Line = (Vec<String>, &'static str);
```

One line of help: the keys to press and what they do.

```rust
pub fn controls_help(binds: &Bindings, gamepad: bool) -> Vec<(&'static str, Vec<Line>)>
```

Every control, grouped, named for the device in use.

```rust
pub fn key_line(parent: &mut ChildSpawnerCommands, keys: &[String], what: &str)
```

`[KEY] [KEY]  WHAT IT DOES`


## `oz_client::hud`

The heads-up display, drawn as shapes rather than sentences.

Health and beacon integrity are segmented bars, ammunition is a row of
rounds, the day/night cycle is a sun sliding along a track, hostiles and
team scores are bars, and a radar shows what is around you. Numbers only
appear where a count genuinely matters. Every element is a plain coloured
rectangle, updated only when its value changes.

```rust
pub struct Notices(Vec<(String, f32)>);
```

Messages shown mid-screen for a few seconds.

* `pub fn text(&self) -> String`
* `pub fn latest(&self) -> Option<&str>`
* `pub fn push(&mut self, text: String)`

```rust
pub struct HudPlugin;
```

```rust
pub const STRIP_ROWS: usize = 4;
```

What you can do right now, as key chips stacked bottom left above your health: out of
the middle of the screen, where they used to cover what you were shooting at.

```rust
pub struct HandActions(pub Vec<(String, String)>);
```

Context actions other systems offer this frame (vault, cook, stabilize, swap).


## `oz_client::primer`

The controls card: for the first moments of a match, the few keys (or pad buttons) that
matter most, as small key caps down the left side. F2 turns it off for good (and back
on), as does CONTROLS LIST in the HUD settings; F1 opens the full page any time.

```rust
pub struct PrimerPlugin;
```


## `oz_client::input`

Device input. Keyboard, mouse and gamepad all feed one [`Controls`]
resource; nothing else in the client reads devices directly, so rebinding
or adding a device only ever touches this file.

| Action          | Keyboard / mouse        | Gamepad                     |
|-----------------|-------------------------|-----------------------------|
| Move / look     | WASD / mouse            | left / right stick          |
| Fire / aim      | LMB / RMB               | RT / LT                     |
| Reload / use    | R / F                   | X                           |
| Jump / vault    | Space                   | A                           |
| Sprint          | Shift                   | click left stick            |
| Crouch / prone  | C tap / C hold, Z       | B tap / B hold              |
| Stabilize scope | Shift while scoped      | click left stick while scoped |
| Melee           | E                       | click right stick           |
| Weapons         | 1-9, wheel              | Y                           |
| Take / leave cover | Q (near a wall)      | LB                          |
| Gear            | hold G to cook, release to throw, R puts the pin back | hold RB |
| Killstreak      | 8                       | D-pad right                 |
| Inspect weapon  | I                       | D-pad up                    |
| Class / scores  | L / hold Tab            | D-pad down / hold Back      |
| Chat / spectate | T / V                   | -                           |
| Pause / back    | Esc                     | Start / B                   |
| Menus           | arrows or WASD, Enter or Space, Q / E for tabs, mouse (right button goes back) | D-pad or stick, A, B, LB / RB for tabs |
| How to play     | F1                      | pause menu                  |

Everything can be changed in SETTINGS > CONTROLS (see `bindings`). The table lists an Xbox
pad as it comes; `oz_input` remaps buttons and names them for the pad in use.

```rust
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
    // and private fields
}
```

* `pub fn pad(&self, role: GamepadButton) -> String` - What the button doing the job of `role` is called on the pad in the player's hands, remapping included. Prompts always go through this.
* `pub fn menu_pad(&self, button: GamepadButton) -> &'static str` - The same for menus, which no remapping touches.

```rust
pub struct ReadDevices;
```

Label for the system that fills [`Controls`]; UI systems run after it.

```rust
pub struct DrivePlayer;
```

Label for the system that turns controls into the local `PlayerInput`.

```rust
pub struct InputPlugin;
```

```rust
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
```

Scope stabilizing, for the HUD: a robot locks its servos and the sway slows to a stop.

* `pub fn duration(stance_now: u8) -> f32` - How long a lock lasts: longer braced low.


## `oz_client::underfoot`

What a step sounds like where it lands, and whether that is under a roof.

```rust
pub fn underfoot(map: &World, statics: &StaticWorld, feet: Vec3) -> Sfx
```

What a step on this spot sounds like.


## `oz_client::use_action`

Resolve the shared use button once, when the press begins.

```rust
pub const GIVE_UP_SECONDS: f32 = 2.0;
```

```rust
pub enum UseTarget {
    None,
    Door(usize),
    Station(Entity),
    Horde(Interact),
    Reforge,
    ModBench,
    Help,
    Revive(u8),
    Bomb,
    Supply(u32),
    Pickup(Entity),
    Vehicle(u16),
    GetOut,
}
```

```rust
pub struct UseContext {
    pub player: Option<Entity>,
    pub target: UseTarget,
    pub injured: bool,
}
```

```rust
pub fn find(
    mut context: ResMut<UseContext>,
    screen: Res<Screen>,
    rules: Res<Rules>,
    state: Res<MatchState>,
    me: Query<(Entity, &Player, &Transform, &Health, &Arsenal), With<LocalPlayer>>,
    mates: Query<(&Player, &Transform), Without<LocalPlayer>>,
    items: Query<(Entity, &Transform, &Pickup, Option<&oz_sim::net::NetId>)>,
    door: Res<DoorPrompt>,
    station: Res<Nearby>,
    horde: Option<Res<Prompt>>,
    content: Res<Content>,
    placing: Res<crate::stations::Placement>,
    cam: Res<crate::killcam::KillCam>,
    map: Res<Map>,
    statics: Res<Statics>,
    solids: oz_sim::around::Solids,
)
```

```rust
pub struct UsePress { /* private fields */ }
```

* `pub fn route(&mut self, held: bool, pressed: bool, context: &UseContext, pad: bool, zoom: bool, dt: f32, controls: &mut Controls)`


## `oz_client::juice`

Feel-good feedback on top of the plain effects: medal banners for your
kills (double kill, headshot, revenge, first blood...), killstreak
fanfares and call-in announcements, a heartbeat when you are nearly
dead, and a little punch of the view on every kill. Also sends the
killstreak call-in controls and targeting overlay.

```rust
pub struct Banners { /* private fields */ }
```

* `pub fn push(&mut self, title: impl Into<String>, subtitle: impl Into<String>, color: Color)`

```rust
pub struct JuicePlugin;
```

```rust
pub struct Announce(pub String);
```

A line for the announcer to say (see `announcer`; silent without a voice installed).


## `oz_client::killcam`

Kill-cam: after you go down, watch how it happened.

Every machine keeps a short rolling recording of what it saw: every
robot's position, facing, aim, stance and gun, every shot fired and every
kill. When the local player dies to another player, a moment later the last
few seconds play back at full speed through the killer's eyes: stand-in
robots re-enact the moves, the shots fly and sound again, hits flash the
killer's hit marker, and it runs on a beat past the kill. The respawn waits
for it (the host holds it while [`PlayerInput::watching`] is set), so it is
never cut short; Jump / (A) skips it and spawns at once. Nothing else is
sent over the network: it replays what this machine already saw, so it works
the same offline, hosting and joined.

Vehicles are part of it. They go back in time themselves: while a replay runs, `rewind` puts
every vehicle (and the record of who sits where) where it was, just for the drawing of the
frame, and `put_back` returns them before the simulation sees them. So wheels, turrets,
muzzle fire, engines and the camera behind or inside them all work as they do live. A kill by
a gun that shoots by itself is seen from behind that gun; one that came out of the sky, from
over the victim.

It also keeps score of the match for the end screen: every kill is rated
(headshots, multi-kills, long shots, streaks) and the best one is kept as a
clip that plays behind the awards as the play of the match.

```rust
pub struct Past(pub FxEvent);
```

Something of a replay that others show too (blasts, rounds landing).

```rust
pub struct Tally {
    pub id: u8,
    pub kills: u32,
    pub heads: u32,
    pub deaths: u32,
    pub longest: f32,
    pub streak: u32,
    pub best_streak: u32,
    pub best_chain: u32,
    pub blasts: u32,
    // and private fields
}
```

One player's match, as this machine saw it.

```rust
pub struct KillCam {
    /// Everyone's match so far.
    pub tallies: Vec<Tally>,
    pub first_blood: Option<u8>,
    /// The replay is looking down a scope, if one is there: the HUD draws its glass.
    pub scope: Glass,
    /// While a replay runs: the killer's first-person state, which the view draws instead
    /// of the local player's.
    pub pov: Option<Pov>,
    // and private fields
}
```

* `pub fn lets(&self, event: &FxEvent) -> bool` - Should this cue be shown now? While a replay is on screen only its own shots and blasts are.
* `pub fn playing(&self) -> bool` - A replay is on screen.
* `pub fn holds_input(&self) -> bool` - A kill cam (not the play of the match behind the results) is on screen: menus wait.
* `pub fn holds_respawn(&self) -> bool` - We are down and a kill cam is coming or playing: the respawn should wait for it.
* `pub fn replay_subject(&self) -> Option<(u8, f32)>` - Who the replay follows, and when the death was.
* `pub fn track(&self, id: u8) -> Vec<(f32, Vec3, f32, f32)>` - Recorded positions and aim of one robot (for checking the replay against the truth).
* `pub fn replay_clock(&self) -> Option<f32>` - The recorded time the replay is showing.
* `pub fn awards(&self) -> Vec<(&'static str, u8, String)>` - The end-of-match awards: (award, player id, why).
* `pub fn best_play(&self) -> Option<(u8, &str)>` - The play of the match: who made it and what it was.

```rust
pub struct Pov {
    pub at: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub stance: u8,
    pub lean: i8,
    pub aiming: bool,
    pub reloading: bool,
    pub weapon: u8,
    pub parts: [u8; SLOT_COUNT],
    pub shots: u32,
    pub speed: f32,
    /// The seat they had: vehicle, kind and seat.
    pub ride: Option<(u16, Kind, usize)>,
    /// Seen from outside instead: from where, and at what.
    pub watch: Option<(Vec3, Vec3)>,
}
```

One frame of someone's first-person view, from a recording.

* `pub fn look(&self) -> PlayerInput` - Where they looked, as their controls had it.
* `pub fn stand_in(&self, base_arsenal: &Arsenal, base_player: &Player) -> (Transform, PlayerInput, Arsenal, oz_sim::player::Mover, Health, Player)` - Stand-in components shaped like a live player, for the view code to read.

```rust
pub struct KillCamPlugin;
```

```rust
pub struct Rewind;
```

The vehicles are where the replay has them after this.


## `oz_client::layers`

What lies over what on the screen: every `GlobalZIndex` of the shooters, from the back to the
front. Something new goes by the name of what it belongs with, not by a number of its own.

Below zero is what is seen while playing; menus and all that covers the play are above.

```rust
pub const WORLD: i32 = -100;
```

The world itself, when it is drawn smaller than the window.

```rust
pub const SHOWROOM: i32 = -90;
```

The robots and guns behind the menus.

```rust
pub const SCOPE: i32 = -45;
```

The black round a scope: part of the view, so under all writing.

```rust
pub const PLACES: i32 = -43;
```

Marks on places in the world: flags, hills, the bomb.

```rust
pub const NAMES: i32 = -42;
```

Names over heads.

```rust
pub const FRIENDS: i32 = -41;
```

Friends' names, over everybody else's.

```rust
pub const GUN_MARK: i32 = -41;
```

Where a vehicle's gun really points.

```rust
pub const HUD: i32 = -40;
```

The crosshair, health, ammunition.

```rust
pub const MODE: i32 = -39;
```

What a mode adds to it.

```rust
pub const PROMPTS: i32 = -38;
```

What asks for attention now: prompts, progress, warnings.

```rust
pub const LESSONS: i32 = -35;
```

The first lessons.

```rust
pub const NEWS: i32 = -30;
```

Who hit whom, talk, damage numbers.

```rust
pub const FOCUS_FRAME: i32 = -21;
```

The frame round what the crosshair is on, and its name.

```rust
pub const FOCUS_NAME: i32 = -20;
```

```rust
pub const MENU: i32 = 10;
```

Menus.

```rust
pub const TABLE: i32 = 20;
```

Tables of scores and the like, over menus.

```rust
pub const HIT_MARK: i32 = 25;
```

The crosshair's answer to a hit.

```rust
pub const BANNER: i32 = 30;
```

Big words: rounds, medals.

```rust
pub const REPLAY: i32 = 35;
```

The words round a replayed kill.

```rust
pub const STRIKE: i32 = 37;
```

Where a strike that is being called in will land, and what to press for it.

```rust
pub const STRIKE_WORDS: i32 = 38;
```

```rust
pub const HURT: i32 = 40;
```

Red at the edges, and white after a flash.

```rust
pub const CURTAIN: i32 = 41;
```

Black between two pictures, and the stars of who was stunned.

```rust
pub const DEBUG: i32 = 90;
```

Numbers for whoever is mending the game.


## `oz_client::launch`

Command-line shortcuts past the menu, shared by every game binary.

```text
game                      open the main menu
game --solo [--mode N]    jump straight into an offline match
game --host [--mode N]    host a match on the default port
game --join CODE          join a host by the code it shows, or by its address
game --forge [NAME]       build a map: an empty one, or a saved or ready-made one
game --custom NAME        a custom game (`"ARMS RACE"`, `"MOON SNIPERS"`, one of yours)
```
(`--forge SHOWCASE` has one of every prop, to see them all.)
`--forged NAME` plays the custom game on that forged map. `--host` works with both.
`--seed N` fixes the map and `--teams N` sets the team size in versus modes.
`--map NAME` picks a map by name (`CROSSROADS`, `SUBURBS`, `SMALLTOWN`, a horde map...)
and `--size small|medium|large` the random town of that size.

```rust
pub fn launch_from_args(
    mut commands: Commands,
    modes: Res<Modes>,
    settings: Res<Settings>,
    mut pending: ResMut<PendingMatch>,
)
```

Add as a `Startup` system.


## `oz_client::lighting`

The renderer's side of [`oz_core::lighting`]: every map light is spawned from the map's
data, flickers the way its fixture does, comes on at dusk if it is a street lamp, and is
budgeted against the camera so only the lights that matter are lit (fading, never
popping) and only the nearest key lights cast shadows.

```rust
pub struct LightingPlugin;
```


## `oz_client::loadout`

The armory: five classes, each with two weapons and their attachments, a
perk and a piece of gear, edited on one screen with the gun turning
beside the lists.

* **In the lobby** every class can be edited. The five classes are tabs along
  the top (LB / RB, Q / E); below them is everything the class carries, one
  card per slot. Guns are one list, with chips to show only one kind;
  attachments are a card per slot that opens the list of parts that fit,
  each with what it makes better and worse, or a whole build in one press.
  The gun on the stage and the stat bars show whatever the cursor is on
  before you commit. B / Esc / right click goes back a page.
* **During a ranked match** the classes are locked: you can only choose which
  one to spawn with next (L / D-pad down opens the picker).

Classes are saved in the settings file. The chosen class goes to the
authority as an ordinary `Loadout` command, attachments included, so
the host validates it like any other order.

```rust
pub const CLASS_COUNT: usize = 5;
```

```rust
pub const CLASS_NAMES: [&str; CLASS_COUNT];
```

```rust
pub struct Class {
    pub slots: [Loadout; CLASS_COUNT],
    /// The class to spawn with.
    pub active: usize,
    /// The armory's open tab: 0 primary, 1 secondary, 2 perk, 3 gear, 4 killstreaks.
    pub tab: u8,
    /// Which page of the armory is showing.
    pub page: Page,
    /// The kind of gun being browsed (`GunClass` as a number), or [`ALL_KINDS`].
    pub kind: u8,
    /// The attachment slot whose parts are listed.
    pub slot: u8,
    // and private fields
}
```

The player's five classes: which one they spawn with, and the armory's place.

* `pub fn current(&self) -> Loadout` - The class this player spawns with.

```rust
pub enum Page {
    /// Everything the class carries, one card per slot (or, when classes are locked, the
    /// list of classes to spawn with).
    Class,
    /// What can go in a slot.
    Pick,
    /// A gun's attachment slots.
    Parts,
    /// The parts that fit one attachment slot.
    Options,
}
```

Where in the armory we are. B / Esc goes back up.

```rust
pub const BUILDS: [(&str, &str); 4];
```

Ready-made sets of attachments: name, what it is for.

```rust
pub struct LoadoutInput;
```

Label for loadout input; the gunsmith runs after it.

```rust
pub struct LoadoutPlugin;
```

```rust
pub fn class_load(content: &Content, loadout: &Loadout) -> (f32, f32)
```

What a class carries in kilograms, and the movement speed that leaves (perks included).


## `oz_client::lock`

What a seeker shows and sounds like: brackets closing on an aircraft for whoever is aiming
one, the warning for whoever is flying it, and the flares coming off.

```rust
pub struct LockPlugin;
```


## `oz_client::lod`

Drawing less of what is far away.

- [`Lod`]: a mesh with plainer versions of itself, each good for as long as what it leaves
  out is smaller than about a pixel on this screen (so a scope brings everything back);
- [`skip_specks`]: anything at all that would cover less than a pixel or so is not drawn.

None of it can be seen, so it is the same for everyone, whatever their settings.

```rust
pub fn leniency() -> f32
```

Pixels a difference may cover before it matters. (`OPNIX_EXACT` draws everything exactly, to
compare pictures.)

```rust
pub struct Lod {
    pub levels: Vec<(f32, Handle<Mesh>)>,
    pub now: usize,
}
```

A mesh in several versions: what each leaves out or gets wrong (metres), exact one first.

```rust
pub fn pixels(camera: &Camera, lens: &PerspectiveProjection) -> f32
```

Pixels to a metre, one metre away.

```rust
pub struct LodPlugin;
```


## `oz_client::lobby`

The versus lobby and the scoreboard.

The lobby is where every game choice is made (the main menu only hosts, joins
and names you). The lobby code sits at the top right, big, a click to copy; under it
both teams side by side as roster cards. The list on the left starts with the MODE and
everything under it follows from it: the map type (a RANDOM TOWN by size and theme,
with NEW MAP to roll another, or a SET MAP by name; co-op modes play their own set
maps), the team size and a MATCH SETTINGS page with only the settings that mode uses.
Then your own rows: start (host) / ready (guests), class, team, name, leave. Guests see
the host's values read-only. A co-op pick (horde) starts its own match from here and
everyone comes back here afterwards, as after every match. Everything is a `LobbyAction` command,
so it works the same for the host, for guests and offline. Holding Tab
(Back on a pad) during a match shows the scoreboard.

```rust
pub fn hosting_info(host: &oz_sim::net::HostLink) -> String
```

What to tell friends: the LAN address, and the internet address if the router opened the port.

```rust
pub fn host_address(host: &oz_sim::net::HostLink) -> String
```

The host's addresses (the lobby shows its code on its own, big).

```rust
pub const TEAM_NAMES: [&str; 2] = ["TEAL", "CORAL"];
```

```rust
pub const TEAM_COLORS: [Color; 2];
```

```rust
pub struct LobbyPage(pub u8);
```

Which page of the lobby is open: 0 the main list, 1 the match settings.

```rust
pub struct Copied(pub Option<(bool, f32)>);
```

The last click on the lobby code: whether it reached the clipboard, and when.

```rust
pub fn lobby_code(link: &NetLink) -> Option<String>
```

The code friends join this lobby with: the host's own, or the one a guest joined with.

```rust
pub fn spaced_code(code: &str) -> String
```

The host's join code as the lobby shows it: spaced out for reading aloud.

```rust
pub struct LobbyPlugin;
```

```rust
pub fn side_color(team: u8) -> Color
```

The colour of a side: the two teams', or a player's own where everyone is alone.

```rust
pub fn copy_hint(copied: &Copied) -> (&'static str, Color)
```

What the click on the code did.

```rust
pub fn build_lobby(
    mut commands: Commands,
    dirty: Res<UiDirty>,
    screen: Res<Screen>,
    controls: Res<Controls>,
    role: Res<NetRole>,
    link: Res<NetLink>,
    rules: Option<Res<Rules>>,
    state: Option<Res<MatchState>>,
    modes: Res<Modes>,
    players: Query<&Player, With<LocalPlayer>>,
    (observer, observers): (Option<Res<LocalObserver>>, Res<oz_sim::net::ObserverList>),
    (
        page,
        sharing,
        notices,
    ): (Res<LobbyPage>, Res<crate::share_ui::Sharing>, Res<crate::hud::Notices>),
    copied: Res<Copied>,
)
```


## `oz_client::menu`

Front end: main menu, join screen, settings, pause and game over.

The main menu only gets you into a game - PLAY SOLO, HOST GAME, JOIN GAME - and
holds what is yours (name, settings, the model viewer). Both PLAY SOLO and HOST
GAME open the lobby (see `lobby`), where the mode, map and every match setting
are chosen. A game with no versus mode has no lobby, so its main menu keeps a
small GAME section (mode, map, weather, threat) instead.

```rust
pub struct LobbyFirstMenu;
```

Keep the main menu focused on hosting or joining. A game opts in at startup.

```rust
pub struct MenuState {
    pub mode: usize,
    pub biome: usize,
    /// 0 = the map's own weather, then each `Weather` in turn.
    pub weather: usize,
    /// Versus: index into `Layout::VERSUS` (random town or a fixed map).
    pub layout: usize,
    pub threat: usize,
    pub team_size: u8,
    pub status: String,
    // and private fields
}
```

```rust
pub struct EnterMatch;
```

Label for the system that resets the screen when a match starts.

```rust
pub struct MenuActions;
```

Label for the menu's input systems; station input runs before them.

```rust
pub struct BuildScreens;
```

Label for the systems that rebuild screens.

```rust
pub struct MenuPlugin;
```


## `oz_client::naming`

Choosing your name.

EDIT NAME (main menu, settings, join screen and the lobby) opens a small editor: type
on the keyboard, or walk an on-screen keyboard with the d-pad and press (A) on each
letter. DONE keeps it: the name is saved as the callsign and, in a match, sent to the
host, which cleans it up, makes it unique and shows it to everyone.

The same editor names forged maps and saved custom games (see [`Naming`]): whoever opens
it for one of those picks the name up with [`NameEdit::finished`].

```rust
pub enum Naming {
    Callsign,
    Map,
    Variant,
}
```

What is being named.

```rust
pub struct NameEdit {
    pub draft: String,
    /// The map is saved as soon as it has a name.
    pub save: bool,
    // and private fields
}
```

The name being written and the screen to go back to.

* `pub fn begin(&mut self, what: Naming, now: &str, screen: &mut Screen)` - Opens the editor on `now`.
* `pub fn finished(&mut self, what: Naming) -> Option<String>` - The name just given to a `what`, once.

```rust
pub struct NameActions;
```

Label for the system behind the editor's buttons.

```rust
pub struct NamingPlugin;
```

```rust
pub fn build_name(
    mut commands: Commands,
    dirty: Res<UiDirty>,
    screen: Res<Screen>,
    edit: Res<NameEdit>,
    controls: Res<Controls>,
)
```


## `oz_client::objectives`

Objective modes on screen (see `oz_sim::objective`).

* Domination: the A / B / C flags under the score bar in their holders' colours, with
  a capture gauge; a ring and a flag pole at each point in the world.
* Search and destroy: the round clock, who is still standing on each side, what the
  bomb is doing; the bomb itself in the world, ticking once planted.
* Both: markers over every point (letter, colour and distance, seen through walls and
  pinned to the screen edge when off screen), icons on the radar, a plant / defuse /
  capture gauge under the crosshair and the key to hold.

```rust
pub struct ObjectivesPlugin;
```


## `oz_client::pace`

Keeps the game smooth on big screens and small graphics cards: when frames come too slowly the
world is drawn with fewer pixels (the HUD stays sharp), and with more again once there is time
for them. How that is decided is in [`oz_engine::pace`].

```rust
pub struct PacePlugin;
```


## `oz_client::particles`

Draws `oz_core::particles` and feeds it from the game.

Every live particle becomes one camera-facing quad; all of them go into two meshes rebuilt
each frame (glowing ones added on top, plain ones blended), so a screen full of sparks is
two draw calls. The effects come from [`FxEvent`]s (explosions, husks coming apart, bullet
impacts, beams, arcs), from projectiles in flight (trails) and from the map itself (fire
licking up off every brazier).

```rust
pub struct Sparks(pub Particles);
```

The particle pool, for anything in the client that wants to throw some.

```rust
pub struct ParticlesPlugin;
```


## `oz_client::predict`

Client-side shot prediction.

Online, the host decides what a shot hits, but waiting a round trip to
*see* your own gun fire feels awful. When this machine is a client, this
module runs the trigger, fire-rate and burst rules locally and plays the
shot at once: recoil, muzzle flash, sound and tracer, and the ammo counter
drops immediately. The host's echo of your own shot is then ignored (see
`fx`), and the host's shot counter tells us which predictions it has
confirmed, so the ammo display never drifts.

Offline and on the host nothing is predicted: the real simulation runs
right here, so its own effects are already instant.

```rust
pub struct Prediction {
    /// Shots fired locally (predicted), as a running total in the host's numbering.
    pub total: u32,
    /// Predicted shots the host has not confirmed yet; the HUD subtracts these from the magazine.
    pub pending: u16,
    // and private fields
}
```

```rust
pub struct PredictPlugin;
```

```rust
pub struct Ghost;
```

A locally predicted projectile: pure visuals, flown until it would land.


## `oz_client::qol`

Small things that make the game easier to read:

* **Limb health:** a little robot by the health bar - head, body, arms and legs
  tinted from green through amber to red as they take damage, dark once shot off.
* **Hit direction:** red marks round the crosshair pointing at whoever just hit you
  (or the blast that did), fading over a second.
* **Ammo warning:** the round counter turns amber when the magazine runs low and red
  when it is empty.
* **Aim assist (controller only):** with the crosshair on or just beside a visible enemy
  the stick turns 40% slower, and while you steer or move the aim drifts gently with
  them. Modest by design: it helps a thumbstick track, it never aims for you.

```rust
pub struct QolPlugin;
```


## `oz_client::props`

How the breakable parts of a map look: doors on their hinges, window
glass, and street clutter - and what it looks like when they break.
The simulation (`oz_sim::breakables`) decides what breaks; this module
dresses the pieces and plays the moment they go.

```rust
pub struct DoorPrompt(pub Option<(usize, bool)>);
```

The door the player could work right now, for the prompt.

```rust
pub struct PropsPlugin;
```

```rust
pub fn car_paint(index: usize) -> Paint
```

A car's paint, by its place in the map's clutter: every street gets a mix.

```rust
pub fn car_model(body: Paint) -> BlockModel
```

A parked car: a body with a bonnet and boot, a cabin of pillars and roof round open window
openings (the glass is its own breakable pane, see `oz_core::worldgen::CAR_WINDOWS`), seats,
dash and wheel inside, wheels with hubs, bumpers, lights, plates and mirrors.


## `oz_client::punch`

Combat punch: the loud, chunky layer of feedback on top of [`crate::fx`]
and [`crate::juice`]. Everything here is client-side and cosmetic: it only
reads `FxEvent`s and replicated components, so it works the same for the
host, offline and online clients, and never touches the simulation.

* **Hits you land:** a pitched tick that climbs through a burst, sparks and
  scrap in the target's team colours, a soft edge flash, and damage numbers
  that float off the target (rapid hits on one robot add up in one number).
* **Robots flinch:** the torso and head recoil away from each hit, and a
  limb that is hit is knocked back on a spring.
* **Kills:** a short hit-stop (the world view holds for a few frames while
  the game runs on), a big kill-confirm X with a burst and a skull, an XP
  ticker that counts up, sparks, oil smoke and a shockwave ring off the body.
* **Explosions:** an additive fireball that cools from white to red, a black
  smoke column that lingers and drifts, debris trailing smoke and bouncing,
  sparks, a ground shockwave and dust skirt, a flickering light, colour
  fringing up close, and a rumble and crack that arrive at the speed of sound.
* **Guns:** a flash star at every muzzle, short muzzle lights, brass from
  other robots' guns, soft dust puffs where rounds land.

The `EFFECTS` setting picks FULL or REDUCED: reduced spawns about a third
of the particles, never holds the frame, and shakes and flashes less.
Particles are capped (and lights too), so a street full of explosions
stays smooth.

Dev aid: `OZ_JUICE_DEMO=1` sets off explosions in front of the camera and
fakes hits and kills on the nearest robot in view, and logs the frame
rate, so the effects can be checked without aiming.

```rust
pub struct PunchPlugin;
```


## `oz_client::reel`

A film camera for trailers: `OPNIX_REEL=shots.txt` films a match by a list of shots, frame by
frame (however long each takes to draw), with the sounds the game makes, then quits.

Each line of the list is a shot: its name, the second of the fight it starts at, how long it
lasts, and what the camera does:

```text
### Heights are metres above the ground; ways round are degrees from the nose, then up, then metres.
coast 5  4 fly -200:60:100 0:30:40 look 0:10:0 60:4:0
tank  20 4 ride Tank 150:12:9 100:8:7 fov=50
squad 30 3 run 170:10:3.5
gun   36 3 eyes
fight 40 4 fight 0:14:22 60:10:14 slow=0.5 wreck=1.5
```

* `fly FROM TO look AT AT2`: from one place to another, eased;
* `ride KIND FROM TO`: beside the vehicle of that kind that is busiest;
* `run FROM TO`: beside the fighter who is in the thick of it;
* `eyes`: through that fighter's own eyes;
* `fight FROM TO`: round the spot where most is being fired.
* `mob FROM TO`: beside the husk with most of its kind round it that is nearly upon somebody.
* `fov=` degrees; `slow=0.5` half speed; `wreck=1.5`: the vehicle filmed blows up after that many
  seconds; `team=0`: only somebody of that side; `shake=0` a camera on a rail; `near=x:z`: only
  within 150 m of there; `skip=1`: not drawn, only the time it takes goes by, so that the shots
  after it come out as they did with it; `only=40-90`: draws only those of its pictures;
* `build=1.5`: in Forge, the map is taken away before the shot and set down again piece by piece,
  the middle first, within so many seconds.

`$OPNIX_REEL_DIR/<shot>/<frame>.ppm` are the pictures, [`FPS`] a second, and `<shot>.wav` beside
them what is heard; `OPNIX_SIZE=1920x1080` is how large they are, and
`OPNIX_REEL_DRAFT=10` draws only every tenth, to see soon what a list gives.
`OPNIX_REEL_ROUND=9` begins Horde at that round, with a squad that cannot fall.
The screen's words are not in them. Whoever is followed lives to the end of the shot.

```rust
pub const FPS: u32 = 30;
```

Pictures a second.

```rust
pub struct ReelPlugin;
```


## `oz_client::reconnect`

Getting back into a match after the connection drops.

When the host vanishes (not when you choose to leave), the simulation
records a [`LostHost`]. Back on the main menu this module retries the
same address a few times, a couple of seconds apart, with the same
reconnect token, so the host can hand back your seat, team, score and
weapons. If every attempt fails a RECONNECT button stays on the menu.

```rust
pub struct Reconnect { /* private fields */ }
```

* `pub fn status(&self) -> Option<String>` - A line for the main menu while retrying.
* `pub fn gave_up(&self) -> bool`

```rust
pub struct ReconnectPlugin;
```


## `oz_client::retro`

Full-screen ordered colour quantisation, after tonemapping and before UI.

The quantisation is the optional retro look (`Retro::enabled`); the colour grade,
vignette and hit effects always apply.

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
    pub _pad: Vec2,
}
```

Add to a 3D camera to enable the retro pass.

```rust
pub struct RetroPlugin;
```


## `oz_client::scene`

The static world: terrain, sea, props, sky, and the day/night lighting.

Everything here is built once per match from the map recipe. Terrain is
split into chunks and everything standing on it is merged into tiles (see
`statics`), so the whole map costs few draw calls and culls well.

```rust
pub struct Sky {
    pub day: Handle<Image>,
    pub night: Handle<Image>,
    // and private fields
}
```

```rust
pub struct ScenePlugin;
```

```rust
pub struct BuildScene;
```

Label for building the static world at match start.


## `oz_client::sky`

The sky of the open maps and the sea round every map: what they are drawn with (`sky.wesl`)
and how both follow the hour and the weather.

The sky is one triangle behind everything. Its clouds are cut out of a noise picture at a
height above the ground, so they pass overhead when you fly and never run out; below the
horizon it draws the sea on to where the haze takes it. The horde maps keep their own painted
night sky (see `scene` and `dread`), but the sea is this one there too.

```rust
pub const CLOUD_HEIGHT: f32 = 430.0;
```

How high the clouds' undersides hang: above everything that flies.

```rust
pub struct Heavens {
    pub zenith: Vec4,
    pub horizon: Vec4,
    pub water: Vec4,
    pub light: Vec4,
    pub shade: Vec4,
    pub sun: Vec4,
}
```

What the shader needs to know (see `Heavens` in `sky.wesl`).

```rust
pub struct Firmament { /* private fields */ }
```

The two materials of the map being played.

```rust
pub struct SkyPlugin;
```

```rust
pub struct Heights<'w> { /* private fields */ }
```

Puts the sea in, and over an open map the sky.

* `pub fn build(&mut self, commands: &mut Commands, map: &GameMap, slab: Handle<Mesh>, meshes: &mut Assets<Mesh>, images: &mut Assets<Image>)`
* `pub fn paint(&mut self, firmament: &Firmament, heavens: Heavens)` - The hour or the weather has changed.

```rust
pub fn heavens(
    look: &oz_core::worldgen::BiomeLook,
    map: &GameMap,
    day: f32,
    grey: f32,
    sun: Vec3,
) -> Heavens
```

The colours of a map's sky and sea at `day` (0 night, 1 noon), `grey` weather (0 clear, 1 rain).


## `oz_client::settings`

Persistent player options, stored as `key=value` lines in the user's config folder.

```rust
pub struct Settings {
    pub sensitivity: f32,
    /// Look speed multiplier while aiming down sights.
    pub ads_sensitivity: f32,
    /// Horizontal-ish field of view in degrees.
    pub fov: f32,
    /// Your own hands and arms on the gun, not just the gun.
    pub view_arms: bool,
    /// Show frame rate and ping in the corner.
    pub net_stats: bool,
    /// Show the controls at the start of a match (F2 in a match turns it on and off).
    pub show_controls: bool,
    pub invert_y: bool,
    /// Retro look: size of one rendered pixel on screen (1 = off, sharp).
    pub pixel_size: u32,
    /// Share of the screen's resolution the world is drawn at, smoothly enlarged. Lower = faster.
    pub render_scale: f32,
    /// Draws the world with fewer pixels when frames come too slowly.
    pub auto_resolution: bool,
    /// Smooth the stair-steps off edges (FXAA).
    pub antialias: bool,
    /// The graphics were chosen (by the player, or for this machine on its first run).
    pub graphics_chosen: bool,
    pub dither: bool,
    pub shadows: bool,
    /// Corners and contact points darken (screen-space ambient occlusion).
    pub occlusion: bool,
    /// Bloom: lamps, beams, screens and plasma glow into the air around them.
    pub glow: bool,
    pub camera_shake: f32,
    pub head_bob: f32,
    pub dark_flashbangs: bool,
    pub fullscreen: bool,
    pub vsync: bool,
    pub volume: f32,
    pub effects_volume: f32,
    pub ambience_volume: f32,
    pub announcer_volume: f32,
    pub music_volume: f32,
    pub quiet_mix: bool,
    pub sound_captions: bool,
    /// A kill freezes the picture for an instant (off: aiming never skips a frame).
    pub hit_stop: bool,
    /// Combat effects: full (big shakes, every particle) or reduced (calmer, cheaper).
    pub full_effects: bool,
    /// Controller aim assist (slowdown over targets and a gentle pull while moving).
    pub aim_assist: bool,
    /// Right-stick response: dynamic (fine near the centre, quick at the edge) or standard.
    pub dynamic_curve: bool,
    pub move_deadzone: f32,
    pub look_deadzone: f32,
    pub toggle_aim: bool,
    pub reload_mode: ReloadMode,
    pub auto_swap: bool,
    pub vibration: f32,
    pub ui_scale: f32,
    pub hud_inset: u8,
    pub blue_gold_markers: bool,
    pub minimap_size: u8,
    pub minimap_zoom: u8,
    pub minimap_heading: bool,
    /// The compass along the top of a battlefield.
    pub compass: bool,
    pub reduced_debris: bool,
    /// How much grows underfoot on the battlefields: 0 (nothing) to [`Settings::UNDERGROWTH`]'s last.
    pub undergrowth: u8,
    pub crosshair: u8,
    pub callsign: String,
    pub last_address: String,
    pub bindings: crate::bindings::Bindings,
    /// Gamepad buttons moved around by the player.
    pub pad: oz_input::pad::Remap,
    /// Identifies this install to hosts, so a dropped connection can take its seat back.
    pub token: u64,
    /// The five saved classes, encoded by `loadout` (empty = defaults).
    pub classes: Vec<String>,
    /// The last lobby this player hosted: its mode and map choice (`versus::MAPS`), so
    /// PLAY SOLO and HOST GAME open on the same game again.
    pub lobby_mode: u8,
    pub lobby_map: u8,
}
```

* `pub fn load() -> Self`
* `pub fn save(&self)`
* `pub const RELOAD_MODES: [(ReloadMode, &'static str, &'static str); 3]`
* `pub const UNDERGROWTH: [&'static str; 3]` - What [`Settings::undergrowth`] is called, least first.
* `pub const GRAPHICS: [(&'static str, Graphics); 3]` - The graphics presets, cheapest first.
* `pub fn graphics(&self) -> Option<usize>` - The preset these settings amount to, if any.
* `pub fn set_graphics(&mut self, preset: usize)`
* `pub const CROSSHAIRS: [(&'static str, Color); 4]`

```rust
pub struct Graphics { /* private fields */ }
```

What a graphics preset sets (see [`Settings::GRAPHICS`]).

```rust
pub fn sanitize(text: &str, max: usize) -> String
```


## `oz_client::share_ui`

Playing, sending and keeping what players made: the page of one game or map (PLAY, SEND,
COPY, KEEP, DELETE), the list of what friends sent, and codes from the clipboard. Every list
of games and maps opens the same page with MORE.

```rust
pub enum ShareAct {
    /// The page of a saved game, a map of the list, something sent, or what is picked now.
    Game(u16),
    Map(u16),
    Sent(u16),
    Picked,
    /// Read a code from the clipboard.
    Paste,
    /// The list of what friends sent.
    Inbox,
    Play,
    Send,
    Copy,
    Keep,
    /// Asks once more.
    Delete,
}
```

```rust
pub struct Sharing {
    pub sent: Vec<Gift>,
    /// How many of them were not looked at.
    pub fresh: usize,
    /// What the last press did, shown on the page and on the lists.
    pub note: String,
    // and private fields
}
```

The page that is open, and what friends sent.

* `pub fn inbox_label(&self) -> String` - The button to the list of gifts, on every screen that has one.

```rust
pub struct ShareUiPlugin;
```


## `oz_client::shop_ui`

The look every shop and upgrade menu shares: one window with a header band (what this is,
a line under it, your money on the right), optional tabs, and a list of full-width rows,
each reading name and what it does on the left, its level as pips, and the price on the
right. No boxes inside boxes: rows are separated by hairlines and light up when focused.

```rust
pub const GOLD: Color = Color::srgb(1.0, 0.82, 0.25);
```

```rust
pub enum Price {
    /// A price: gold when you can afford it, red when you can't.
    Cost { amount: u32, unit: &'static str, afford: bool },
    /// A word instead (OWNED, EQUIPPED, MAXED...).
    Tag(String, Color),
}
```

What the right-hand column of a row says.

* `pub fn cost(amount: u32, unit: &'static str, wallet: u32) -> Self`

```rust
pub struct Item {
    pub name: String,
    /// A dim word on the same line as the name (a class, a cooldown).
    pub tag: String,
    /// What it does, under the name. Empty for a one-line row.
    pub detail: String,
    /// Level pips: (have, out of).
    pub level: Option<(u8, u8)>,
    pub price: Price,
    pub act: Act,
}
```

One row of a list.

* `pub fn new(name: impl Into<String>, price: Price, act: Act) -> Self`
* `pub fn tag(mut self, tag: impl Into<String>) -> Self`
* `pub fn detail(mut self, detail: impl Into<String>) -> Self`
* `pub fn level(mut self, have: u8, of: u8) -> Self`

```rust
pub fn window(
    commands: &mut Commands,
    width: f32,
    title: &str,
    subtitle: &str,
    wallet: &str,
    body: impl FnOnce(&mut ChildSpawnerCommands),
)
```

The window: a dimmed screen, one sheet `width` wide with the header band, and `body`
filling it.

```rust
pub fn tabs(
    parent: &mut ChildSpawnerCommands,
    order: &mut Order,
    names: &[&str],
    active: usize,
    act: impl Fn(usize) -> Act,
)
```

Tabs across the top of the body: `act(i)` switches to tab `i`.

```rust
pub fn section(parent: &mut ChildSpawnerCommands, title: impl Into<String>)
```

A small heading inside the list.

```rust
pub fn row(parent: &mut ChildSpawnerCommands, order: &mut Order, item: Item)
```

A list row.

```rust
pub fn slim_row(parent: &mut ChildSpawnerCommands, order: &mut Order, item: Item)
```

The same with little room for the price (a word, or nothing).

```rust
pub fn note(parent: &mut ChildSpawnerCommands, text: impl Into<String>, color: Color)
```

A plain line of text under the list (a hint, a status).

```rust
pub fn pips(parent: &mut ChildSpawnerCommands, have: u8, of: u8)
```

Level pips: filled up to `have`, out of `of`.

```rust
pub fn choice_row(
    parent: &mut ChildSpawnerCommands,
    order: &mut Order,
    name: &str,
    detail: &str,
    level: Option<(u8, u8)>,
    choices: Vec<(String, Price, Act)>,
)
```

A row that is not one button but a label with a few choices on the right (+1 / +5).


## `oz_client::showroom`

The showroom: a small lit stage, far above the world, that menus use as
a backdrop. It shows your robot in the main menu, your squad in the lobby,
your class in the loadout screen, a rotating gun in the gunsmith, and a
lineup of every pose for model previews.

It renders to its own low-resolution texture behind the UI. While it is
up, the world camera is switched off, so menus cost no more than the game.

```rust
pub enum Stage {
    Hidden,
    /// One robot, standing to the right of a left-hand menu panel. `weapon` uses the match catalog.
    Operator { team: u8, weapon: Option<(u8, [u8; SLOT_COUNT])> },
    /// A row of robots (lobby). `me` is drawn in the middle.
    Squad { team: u8, count: u8 },
    /// One gun, centred and turning.
    Gun { weapon: u8, parts: [u8; SLOT_COUNT] },
    /// One gun turning in the upper right, beside the armory's lists.
    Armory { weapon: u8, parts: [u8; SLOT_COUNT] },
    /// Every pose side by side, for model previews.
    Lineup,
}
```

What the stage is showing.

```rust
pub struct Turn {
    pub yaw: f32,
    /// Armory inspection: tilt, zoom (0 = whole gun, 1 = right up close) and seconds since
    /// the player last handled it (it turns on its own again after a while).
    pub pitch: f32,
    pub zoom: f32,
    // and private fields
}
```

Current turntable angle and the stage last built.

```rust
pub struct ShowroomPlugin;
```


## `oz_client::spectate`

Spectator camera: watch other players over the shoulder.

Toggle with V (Select on a pad is taken, so V or `--spectate` at launch).
B switches between over the shoulder and through their own eyes
(`--spectate-fp` starts in first person): their gun, recoil, aiming and
reloads, exactly as they see it.
The camera cuts to whoever is in a firefight, holds each shot for a few
seconds, and never clips through walls. Useful for watching bots play,
recording matches, and as the base for kill-cams later.

```rust
pub struct Spectate {
    pub enabled: bool,
    pub target: Option<Entity>,
    pub name: String,
    pub observing: bool,
    /// Through the subject's eyes instead of over the shoulder.
    pub first_person: bool,
    // and private fields
}
```

```rust
pub struct Spectating;
```

Label for the spectator camera; name tags run after it.

```rust
pub struct SpectatePlugin;
```


## `oz_client::dread`

Horde atmosphere: the things that make the dark feel occupied without getting in the way.

* **Ground mist**: big, faint, slow particles breathed out low over open ground around you,
  fading in and out so nothing ever pops. Never thick enough to block aim.
* **Motes**: embers rising off the foundry, spores in the fen, dust over the dunes,
  leaves and snow coming down,
  floating through the light round the camera.
* **Distant sounds**: every so often, far off in the dark, a husk moans, metal creaks or
  something heavy drops. Quiet, spaced out, and never on top of you.

The fog colour and depth for each horde map live in `oz_core::lighting::murk`.

```rust
pub struct DreadPlugin;
```

```rust
pub enum Drift {
    /// Up, as sparks do.
    Rise,
    /// Nowhere in particular, as dust does.
    Hang,
    /// Down, out of the sky only: snow, leaves. How fast, in metres a second.
    Fall { speed: f32 },
}
```

Which way the motes in the air go.

```rust
pub struct Air {
    pub mist: Vec3,
    pub mist_strength: f32,
    pub mote: Paint,
    /// How long and wide the largest is, and how thick, in metres.
    pub mote_size: Vec2,
    pub drift: Drift,
}
```

What a horde map's air carries.

```rust
pub fn air(layout: Layout) -> Air
```

What each horde map's air carries.


## `oz_client::statics`

The static world as drawn: thousands of small pieces merged into meshes the GPU can
skip. What is behind you, too far away to cover a pixel, or buried inside a wall costs
nothing.

Four savings, none of them visible:
- pieces are merged per [`TILE`] rather than all together, so frustum culling works;
- pieces are sorted by how thick they are ([`Tier`]), and a tile of thin ones (grass,
  cables, trims) is hidden once it is narrower than a pixel. Zooming in brings it back;
- on the great battlefields, tiles of thin pieces are only built when somebody comes near
  ([`Stored`]): all of them at once would fill a graphics card;
- the faces of a block that lie inside another block or under the ground are never built.

```rust
pub enum Tier {
    /// Walls, floors, furniture: always there.
    Solid,
    /// The same, but too long for a tile.
    Long,
    /// Posts, beams, sandbags; crates and kerbs: gone when very far away.
    Medium,
    Stout,
    /// Doors, barrels, tables, chimneys.
    Large,
    /// Frames, rails, bottles: gone when far away.
    Small,
    /// Cables, trims, blades of grass: gone sooner, and too thin to cast a shadow.
    Tiny,
}
```

How thick a piece is (its second longest side: a cable is as thin as it is wide).

```rust
pub struct Statics { /* private fields */ }
```

Collects the pieces of the static world, then spawns them.

* `pub fn part(&mut self, part: &Part, transform: Transform)`
* `pub fn model(&mut self, model: &BlockModel, transform: Transform)`
* `pub fn roof(&mut self, roof: &Hull)`
* `pub fn paving(&mut self, triangle: [Vec3; 3], paint: Paint)` - Road and painted ground: flat, so its thickness is its narrow side.
* `pub fn blade(&mut self, foot: Vec3, lean: Quat, height: f32, paint: Paint)` - A blade of grass: three narrow sides leaning to a point. Blades come in tufts, which are seen from further than one blade would be.
* `pub fn blocks(&mut self, map: &Map, drawn: &[Part])` - Every block of the map (as `drawn`: see `World::drawn_blocks`), minus the faces nobody can see.
* `pub fn spawn<M: Material>(self, art: &Art, commands: &mut Commands, meshes: &mut Assets<Mesh>, lit: &Handle<M>, unlit: &Handle<StandardMaterial>, vast: bool)`

```rust
pub struct Detail { /* private fields */ }
```

A tile of thin pieces, drawn only while it is close enough to make out.

```rust
pub struct Stored(Vec<Piece>);
```

The pieces of a tile that is built when it comes into view and let go when it is well out of it.

```rust
pub struct StaticsPlugin;
```


## `oz_client::stations`

Walk-up stations and build placement.

Stand next to a station, press interact, and a window opens. The window is
generated from the catalog: each [`StationPage`] kind knows how to list
its wares, and every button simply sends a `PlayerCommand` to the
authority. Works identically offline, as host, and as a remote client.

```rust
pub struct Nearby(pub Option<(Entity, u16)>);
```

The station the local player can currently use, as (entity, kind).

```rust
pub struct Placement {
    pub kind: Option<u16>,
    /// Battlefield: a field work instead (see `war`), how far it is turned from where you look,
    /// where it would go and why it cannot.
    pub work: Option<oz_sim::war::WorkKind>,
    pub spin: f32,
    pub spot: Option<(Vec3, f32)>,
    pub why: Option<&'static str>,
    /// True for the frame placement was cancelled, so the same key does not also pause.
    pub just_closed: bool,
    // and private fields
}
```

Build mode: a structure ghost follows the crosshair until placed or cancelled.

* `pub fn active(&self) -> bool`

```rust
pub struct Bench { /* private fields */ }
```

Which weapon the attachment and mod pages are showing.

```rust
pub struct StationInput;
```

Label for station input; the gunsmith runs after it so one click is handled once.

```rust
pub struct StationsPlugin;
```

```rust
pub fn build_station(
    mut commands: Commands,
    dirty: Res<UiDirty>,
    screen: Res<Screen>,
    controls: Res<Controls>,
    content: Option<Res<Content>>,
    state: Option<Res<MatchState>>,
    mut bench: ResMut<Bench>,
    players: Query<&Arsenal, With<LocalPlayer>>,
)
```


## `oz_client::surfaces`

Textured surfaces: every [`oz_core::texture::Surface`] baked into two texture arrays
(colour detail and normals, with mipmaps) and drawn by one material.

The static world is still vertex-coloured and merged into a few big meshes. Each vertex
also carries its surface in its first UV channel (`x` = array layer, `y` = tiles per
metre, see [`surface_uv`]); the shader (`surfaces.wesl`) projects that layer onto the
geometry in world space from all three axes and blends by the normal, so boxes, hulls
and terrain need no unwrapping. The paint stays the colour, the texture adds the
brickwork, the rust and the relief. Layer 0 is plain: no texture.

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
}
```

```rust
pub struct Surfaces {
    pub material: Handle<Textured>,
}
```

The world material, for anything static built from painted parts.

```rust
pub fn surface_uv(paint: Paint) -> [f32; 2]
```

UV that selects `paint`'s surface for a vertex (see the module docs).

```rust
pub struct SurfacesPlugin;
```


## `oz_client::theater`

Isolated, disk-backed presentation of an authoritative match archive.

```rust
pub enum TheaterAction {
    Toggle,
    Seek(i8),
    Speed,
    Subject(i8),
    Camera,
}
```

```rust
pub struct Theater { /* private fields */ }
```

* `pub fn open(path: impl AsRef<Path>) -> io::Result<Self>`

```rust
pub struct TheaterPlugin;
```


## `oz_client::tactical`

Tactical HUD and hand state.

* The killstreak stack (bottom right, above the ammo): up to three earned
  rewards, newest on top - that is the one the call-in button uses - and
  how many more kills the next one needs.
* The grenade in your hand: a fuse meter while it cooks, with the keys to
  throw it or put the pin back. The same state drives the first-person
  throwing arm (`view`).
* The scope's stabilizer (servo lock) meter.
* A vault prompt when there is a wall, sill or crate in front to go over.
* Terrorist hunt: hostiles left and the squad's lives.

```rust
pub struct Hands {
    /// Seconds the grenade in hand has been cooking, and its fuse.
    pub cooking: Option<f32>,
    pub fuse: f32,
    /// Whether the held gear goes off when the fuse runs out (frags do, knives do not).
    pub live: bool,
    /// Seconds since the last throw, pin-back or melee (for the arm animations).
    pub since_throw: f32,
    pub since_cancel: f32,
    pub since_melee: f32,
}
```

What the local player's hands are doing besides holding the gun.

```rust
pub struct MinimapPivot;
```

The map scrolls and rotates around the center of the radar.

```rust
pub struct RadarArrow;
```

Your marker in the middle of the radar, turned to where you face.

```rust
pub struct TacticalPlugin;
```

```rust
pub fn held_gear(content: &Content, player: &Player) -> Option<(f32, bool)>
```

The fuse of the local player's gear, if it is something thrown and held.

```rust
pub struct LootSpin;
```

Turns a loot pickup's model slowly (the pickup itself is placed by the network).

```rust
pub struct Lamp {
    pub on: bool,
}
```

The helmet flashlight: on by default (it only matters in the dark).


## `oz_client::tags`

Name tags: teammates' names float over their heads, and an enemy's name
shows when your crosshair is on them and nothing is in the way. In a battle your friends
(people, not bots) show in their own colour however far off they are, through everything.

```rust
pub struct TagsPlugin;
```


## `oz_client::ui`

A tiny widget kit: panels, labels and buttons that work the same with a
mouse, a keyboard or a gamepad.

Screens are rebuilt from scratch whenever [`Screen`] changes or
[`UiDirty`] is set, which keeps every screen a plain function of state.
Buttons carry an [`Act`]; activating one (click, Enter, or A) emits an
[`ActEvent`] that the owning module handles.

```rust
pub const TEXT: Color = Color::srgb(1.0, 0.92, 0.72);
```

```rust
pub const DIM: Color = Color::srgb(0.62, 0.69, 0.68);
```

```rust
pub const ACCENT: Color = Color::srgb(0.45, 0.88, 0.95);
```

```rust
pub const WARN: Color = Color::srgb(1.0, 0.50, 0.41);
```

```rust
pub const GOOD: Color = Color::srgb(0.55, 1.0, 0.65);
```

```rust
pub struct Button;
```

Something to press.

```rust
pub enum Screen {
    Main,
    /// How to play (see `help`).
    Help,
    Join,
    Settings,
    Display,
    Aim,
    HudOptions,
    Audio,
    Accessibility,
    WeaponHandling,
    /// Key bindings.
    Controls,
    None,
    Pause,
    Station { kind: u16, page: usize },
    Reforge,
    /// Horde: the mod bench (fit and level up mods on the gun in hand).
    ModBench,
    /// Battlefield: build, buy, and the map to deploy from (see `war::menu`).
    Field { page: usize },
    /// Versus class editor.
    Loadout,
    /// Versus pre-match lobby.
    Lobby,
    /// Weapon customisation with a 3D preview.
    Gunsmith { weapon: u8, slot: u8, from: Back },
    /// Every robot pose side by side.
    Lineup,
    /// Typing a chat message (the game keeps running behind it).
    Chat,
    Comms,
    GameOver,
    Theater,
    /// Choosing your name: type it, or pick letters with the pad (see `naming`).
    Name,
    /// Forge's prop menu, the settings of what is looked at, and the map menu (see `forge`).
    Props,
    Tune,
    Site,
    /// Custom games, from the main menu: alone or online.
    CustomSetup,
    /// Forged maps to choose from.
    Maps(MapsFor),
    /// Custom games to choose from, and the rules of the one chosen (see `custom_ui`).
    Games,
    RuleBook,
    /// One game or map: play it, send it, keep it; and the list of what friends sent (see
    /// `share_ui`).
    Share,
    Inbox,
}
```

Which full-screen UI is open. `None` means "playing".

```rust
pub enum MapsFor {
    /// From the main menu: to start building.
    Build,
    /// In the lobby: to play on.
    Play,
    /// While building: to go on with another.
    Swap,
}
```

What a forged map is being chosen for.

```rust
pub enum Back {
    Loadout,
    Station { kind: u16, page: usize },
}
```

Where the gunsmith returns to.

```rust
pub enum Setting {
    Sensitivity,
    AdsSensitivity,
    Fov,
    NetStats,
    ShowControls,
    ViewArms,
    InvertY,
    PixelSize,
    RenderScale,
    AutoResolution,
    Antialias,
    Dither,
    Shadows,
    Occlusion,
    HitStop,
    Graphics,
    Glow,
    Fullscreen,
    Vsync,
    Volume,
    EffectsVolume,
    AmbienceVolume,
    AnnouncerVolume,
    MusicVolume,
    DynamicRange,
    SoundCaptions,
    Effects,
    CameraShake,
    HeadBob,
    DarkFlashbangs,
    AimAssist,
    AimCurve,
    MoveDeadzone,
    LookDeadzone,
    AimToggle,
    ReloadMode,
    AutoSwap,
    Vibration,
    UiScale,
    HudInset,
    MarkerPalette,
    MinimapSize,
    MinimapZoom,
    MinimapHeading,
    Compass,
    ReducedDebris,
    Undergrowth,
    Crosshair,
}
```

```rust
pub enum Field {
    Address,
}
```

```rust
pub enum Act {
    Go(Screen),
    Back,
    /// Previous / next tab (bumpers, PageUp / PageDown).
    Tab(i32),
    Solo,
    Host,
    Signal(oz_sim::comms::Signal),
    Connect,
    /// Battlefield: pick a field work to put up.
    Raise(oz_sim::war::WorkKind),
    ConnectSpectator,
    Mode(i32),
    Biome(i32),
    /// Weather choice (0 = the map's own).
    Weather(i32),
    /// Versus map layout choice.
    Layout(i32),
    Difficulty(i32),
    TeamSize(i32),
    Set(Setting, i32),
    Edit(Field),
    Quit,
    Leave,
    /// Pause menu: destroy your own robot (stuck in the map).
    SelfDestruct,
    Order(PlayerCommand),
    Place(u16),
    Page(usize),
    /// Battlefield, while down: back into it, at the place that is chosen.
    DeployNow,
    Weapon(i32),
    Class(u8, i32),
    Deploy,
    /// Choose which of the five classes to edit (lobby) or spawn with (in a match).
    ClassPick(u8),
    /// Primary, secondary, perk or gear.
    ArmoryTab(u8),
    /// Open the guns of one kind (`GunClass` as a number) for the current gun slot.
    ArmoryKind(u8),
    /// Put this weapon / perk / gear (catalog index) in the current tab's slot.
    ArmoryItem(u8),
    /// Open the attachments of the primary (0) or the secondary (1).
    ArmoryParts(u8),
    /// Open the list of parts for this attachment slot.
    ArmorySlot(u8),
    /// Fit this part (slot, variant).
    ArmoryFit(u8, u8),
    /// Fit a whole ready-made build (see `loadout::BUILDS`).
    ArmoryBuild(u8),
    OpenGunsmith(u8, Back),
    GunSlot(u8),
    Part(u8, u8),
    Lobby(LobbyAction),
    /// Lobby page: 0 the main list, 1 the match settings.
    LobbyPage(u8),
    /// Open the name editor (from the menu, settings or the lobby).
    EditName,
    /// Name editor: add this character / delete the last / keep the name.
    NameKey(char),
    NameDel,
    NameDone,
    /// Join a game found on the local network (index into the finder's list).
    JoinFound(usize),
    FindGames,
    ToggleSpectate,
    /// Wait for a new key for this action (index into `bindings::Action::ALL`).
    Rebind(u8),
    ResetBindings,
    /// Controls screen: switch between keys and gamepad buttons.
    PadPage(bool),
    /// Wait for a new gamepad button for this job (index into `bindings::PAD_ROLES`).
    RebindPad(u8),
    SwapSticks,
    /// Try the host we lost again.
    Reconnect,
    /// Lobby: copy the join code to the clipboard.
    CopyCode,
    /// Join screen: fill the code / address field from the clipboard.
    Paste,
    Theater(crate::theater::TheaterAction),
    Forge(crate::forge::ForgeAct),
    Custom(crate::custom_ui::CustomAct),
    Share(crate::share_ui::ShareAct),
}
```

Everything a button can do.

```rust
pub struct FocusRequest(pub Option<Act>);
```

Ask for focus to land on the button with this action once it exists (screens use
it to move the cursor between columns, e.g. back to a list with B).

```rust
pub struct GridPos(pub IVec2);
```

Where a button sits on a screen's grid (column, row), for d-pad / arrow navigation.

```rust
pub struct Editing(pub Option<u32>);
```

The value button being edited (its layout order), if any.

```rust
pub struct Focused(pub Option<Act>);
```

The action of the button that currently has focus (hover, keyboard or pad).

```rust
pub struct ActEvent(pub Act);
```

```rust
pub struct Clickable {
    pub act: Act,
    /// Action for the left arrow on a value button. The right arrow and the row use `act`.
    pub left: Option<Act>,
    // and private fields
}
```

```rust
pub const SETTINGS_PAGES: [(&str, Screen); 7];
```

The pages of the settings, in tab order.

```rust
pub struct ScreenRoot;
```

```rust
pub struct UiInteract;
```

Label for the widget kit's focus and activation system; text entry runs before it.

```rust
pub struct UiDirty(pub bool);
```

Set to rebuild the current screen next frame.

```rust
pub struct Focus(pub usize);
```

Index of the focused button, in layout order.

```rust
pub struct Order(u32);
```

Hands out layout order to buttons as a screen is built.

```rust
pub struct UiKitPlugin;
```

```rust
pub fn clear_screen(
    mut commands: Commands,
    dirty: Res<UiDirty>,
    roots: Query<Entity, With<ScreenRoot>>,
)
```

Removes the old screen. Screen builders run right after this when dirty.

```rust
pub fn finish_rebuild(mut dirty: ResMut<UiDirty>)
```

```rust
pub fn root<'a>(commands: &'a mut Commands, dim: f32) -> EntityCommands<'a>
```

Full-screen centred container. `dim` darkens the game behind it.

```rust
pub fn root_left<'a>(commands: &'a mut Commands, dim: f32) -> EntityCommands<'a>
```

Full-screen container with its content on the left, leaving the right for the showroom.

```rust
pub fn panel(width: f32) -> impl Bundle
```

```rust
pub fn row(gap: f32) -> impl Bundle
```

```rust
pub fn column(gap: f32) -> impl Bundle
```

```rust
pub fn label(
    parent: &mut ChildSpawnerCommands,
    text: impl Into<String>,
    size: f32,
    color: Color,
)
```

```rust
pub fn pad_key(xbox: &'static str) -> &'static str
```

What an Xbox pad's button is called on the pad in hand. Anything else stays as it is.

```rust
pub fn keycap(parent: &mut ChildSpawnerCommands, key: &str, size: f32)
```

A key as it looks on the keyboard or pad, in a little cap.

```rust
pub fn footer(
    root: &mut ChildSpawnerCommands,
    gamepad: bool,
    extra: &[(&'static str, &'static str, &'static str)],
)
```

How to work this screen, along the bottom edge: key caps for the device in use.

```rust
pub fn footer_at(
    root: &mut ChildSpawnerCommands,
    gamepad: bool,
    extra: &[(&'static str, &'static str, &'static str)],
    cornered: bool,
)
```

[`footer`], in the right corner where the left is taken.

```rust
pub fn explain_line(parent: &mut ChildSpawnerCommands)
```

An empty line that says what the focused button does (see [`Act::explain`]).

```rust
pub fn settings_tabs(root: &mut ChildSpawnerCommands, gamepad: bool, here: &Screen)
```

The settings' tab bar. Tabs are for the mouse, Q / E and LB / RB; they take no focus.

```rust
pub fn button(
    parent: &mut ChildSpawnerCommands,
    order: &mut Order,
    text: impl Into<String>,
    act: Act,
)
```

A full-width button.

```rust
pub fn stepper(
    parent: &mut ChildSpawnerCommands,
    order: &mut Order,
    text: impl Into<String>,
    left: Act,
    right: Act,
)
```

A value row with separate mouse targets for both arrows and one controller focus stop.

```rust
pub fn sized_button(
    parent: &mut ChildSpawnerCommands,
    order: &mut Order,
    text: impl Into<String>,
    act: Act,
    left: Option<Act>,
    width: Val,
)
```

```rust
pub fn code_button(
    parent: &mut ChildSpawnerCommands,
    order: &mut Order,
    act: Act,
    title: &str,
    code: &str,
    hint: &str,
    hint_color: Color,
    width: Val,
    cell: IVec2,
)
```

A big button holding a code to read out or copy: a small title, the code in large
high-contrast type, and a hint (e.g. "CLICK TO COPY") under it.

```rust
pub struct StepArrow {
    pub forward: bool,
}
```

One of the two arrows on a value button: the mouse clicks `<` to step back and `>` to
step forward (clicking anywhere else on the row steps forward too).

```rust
pub fn chip(
    parent: &mut ChildSpawnerCommands,
    order: &mut Order,
    text: impl Into<String>,
    act: Act,
    selected: bool,
    width: Val,
)
```

A button that keeps its place in the focus order but paints itself as selected.

```rust
pub struct FlatRow;
```

A row of a shop list: no box of its own, just a hairline under it, and the focus
highlight across its whole width. `build` lays out what it shows.

```rust
pub struct Primary;
```

The main button of a screen (see [`primary`]).

```rust
pub fn list_row(
    parent: &mut ChildSpawnerCommands,
    order: &mut Order,
    act: Act,
    build: impl FnOnce(&mut ChildSpawnerCommands),
)
```

```rust
pub fn flat_button(
    parent: &mut ChildSpawnerCommands,
    order: &mut Order,
    act: Act,
    width: Val,
    build: impl FnOnce(&mut ChildSpawnerCommands),
)
```

A button drawn like a list row (no box until focused), `width` wide.

```rust
pub fn map_button(
    parent: &mut ChildSpawnerCommands,
    left: Val,
    top: Val,
    word: &str,
    color: Color,
    chosen: bool,
    act: Option<Act>,
) -> Entity
```

A place on a map, centred on (`left`, `top`): a small box with a word in it. With an action it
is a button for the mouse (the same choice is in a list for everyone else).

```rust
pub fn primary(
    parent: &mut ChildSpawnerCommands,
    order: &mut Order,
    text: impl Into<String>,
    act: Act,
    width: Val,
    cell: IVec2,
)
```

The one button a screen is really for: larger, and lit even when the cursor is elsewhere.

```rust
pub fn key_row(
    parent: &mut ChildSpawnerCommands,
    order: &mut Order,
    name: &str,
    key: &str,
    act: Act,
    waiting: bool,
    width: Val,
)
```

An action and the key it is on, for the key bindings.

```rust
pub fn card(
    parent: &mut ChildSpawnerCommands,
    order: &mut Order,
    act: Act,
    width: Val,
    build: impl FnOnce(&mut ChildSpawnerCommands),
)
```

A boxed button that lays out its own content, as a column.

```rust
pub fn grid_button(
    parent: &mut ChildSpawnerCommands,
    order: &mut Order,
    text: impl Into<String>,
    act: Act,
    left: Option<Act>,
    width: Val,
    col: i32,
    row: i32,
)
```

A button at a place on the screen's grid (`col`, `row`): the d-pad moves along rows and
between them. `left` makes it a value button (A to edit, then left / right).

```rust
pub fn slim(
    parent: &mut ChildSpawnerCommands,
    order: &mut Order,
    text: impl Into<String>,
    act: Act,
    left: Option<Act>,
    selected: bool,
    width: Val,
)
```

A slim button for long lists (the armory): less padding, smaller type.

```rust
pub fn slim_at(
    parent: &mut ChildSpawnerCommands,
    order: &mut Order,
    text: impl Into<String>,
    act: Act,
    left: Option<Act>,
    selected: bool,
    width: Val,
    cell: Option<IVec2>,
)
```

[`slim`] at a place on the screen's grid (`col`, `row`).

```rust
pub fn disabled(parent: &mut ChildSpawnerCommands, text: impl Into<String>, width: Val)
```

A greyed-out row that cannot be focused.


## `oz_client::custom_hud`

Custom games while they are played: who is ahead, what the round is doing, what you carry,
markers over flags, hills, the core, race gates and the titan, and those things themselves
in the world. The rules behind it all are `oz_sim::custom`.

```rust
pub struct CustomHudPlugin;
```

```rust
pub fn result(
    state: &MatchState,
    variant: Option<&Variant>,
    me: Option<u8>,
) -> (String, Color, String)
```

The results of a game players win by themselves: headline, colour, summary.


## `oz_client::custom_ui`

Custom games in the menus: picking a game (ready-made or saved) and the rules editor.
Both read `oz_sim::custom::OPTIONS`, so a new rule shows up here by itself. They are opened
from the lobby; the host changes the rules, guests read them.

```rust
pub enum CustomAct {
    /// Play this ready-made game.
    Preset(u8),
    /// Play this saved one.
    Saved(u16),
    /// Another game, with its rules as they come.
    Game(i8),
    Step(Opt, i8),
    Tab(u8),
    Reset,
    Save,
}
```

```rust
pub struct Book {
    pub tab: usize,
    pub page: usize,
}
```

Where the two screens are.

```rust
pub struct CustomUiPlugin;
```

```rust
pub fn modes_at(modes: &Modes, forging: bool) -> Option<usize>
```

The game's custom mode, or its Forge.

```rust
pub fn changes(variant: &Variant, most: usize) -> String
```

The rules of a game in one line, the changed ones only.

```rust
pub fn build_games(
    mut commands: Commands,
    sharing: Res<Sharing>,
    role: Res<NetRole>,
    dirty: Res<UiDirty>,
    screen: Res<Screen>,
    book: Res<Book>,
    library: Res<Library>,
    controls: Res<Controls>,
    rules: Option<Res<Rules>>,
    state: Option<Res<MatchState>>,
    focused: Res<ui::Focused>,
    mut request: ResMut<FocusRequest>,
)
```

```rust
pub struct Info;
```

```rust
pub struct InfoLine(u8);
```

```rust
pub fn explain(
    rules: Option<Res<Rules>>,
    state: Option<Res<MatchState>>,
    screen: Res<Screen>,
    focused: Res<ui::Focused>,
    library: Res<Library>,
    mut lines: Query<(&InfoLine, &mut Text)>,
)
```

What the thing under the cursor is: the game's rules, or what a rule does.

```rust
pub fn build_rules(
    mut commands: Commands,
    dirty: Res<UiDirty>,
    screen: Res<Screen>,
    book: Res<Book>,
    role: Res<NetRole>,
    controls: Res<Controls>,
    rules: Option<Res<Rules>>,
    state: Option<Res<MatchState>>,
)
```


## `oz_client::forge`

Forge on this machine: the builder's hands. What is looked at, held and marked, and what
each button does with it; the map itself and everyone's changes are `oz_sim::forge`.

| Does                  | Keyboard / mouse      | Gamepad           |
|-----------------------|-----------------------|-------------------|
| Fly                   | WASD, Space, C, Shift | stick, A, B, L3   |
| Take / place          | fire                  | RT                |
| Drop it / its settings| aim                   | LT                |
| Props                 | use, or Tab           | X                 |
| Copy                  | reload                | LB                |
| Delete                | gear, or Delete       | RB                |
| Turn                  | cover / melee (Q / E) | D-pad left, right |
| Nearer / farther      | wheel                 | D-pad up, down    |
| Mark for a group      | scope zoom            | Back              |
| Undo / redo           | Z / Y                 | R3 / map menu     |
| Walk / fly            | V                     | Y                 |
| Map menu              | Esc                   | Start             |

Drawing is in [`draw`], the flying body in [`warden`], the screens in [`menus`], the lines
over the picture in [`overlay`], files in [`files`].

```rust
pub const SNAPS: [f32; 6] = [0.05, 0.25, 0.5, 1.0, 2.0, 4.0];
```

Grid steps, in metres.

```rust
pub const TURN_STEPS: [u8; 4] = [1, 2, 3, 6];
```

Turning steps, in [`TURNS`]ths of a circle.

```rust
pub enum ForgeAct {
    /// Open this shelf of the prop menu.
    Shelf(u8),
    /// Take this prop in hand.
    Pick(u16),
    /// Change a setting of the object(s) at hand.
    Tune(Knob, i8),
    Copy,
    Delete,
    /// Where its settings were opened: take it to move it.
    Move,
    Unmark,
    Snap(i8),
    TurnStep(i8),
    Undo,
    Redo,
    /// Remove everything (asks once more).
    Clear,
    Save,
    Rename,
    /// Try the map in a custom game.
    Play,
    /// Forge from the main menu: whether friends can join.
    Online,
    /// An empty map on this world (an index into `menus::BASES`).
    New(u8),
    /// Open the map at this place in the library.
    Open(u16),
    /// The lobby: back to the maps that come with the game.
    NoMap,
    /// The lobby: work on the map (or a new one) in Forge.
    Edit,
}
```

What a menu or a settings row asks of the editor.

```rust
pub enum Knob {
    Paint,
    Size,
    Turn,
    Team,
    Channel,
    Gives,
    Power,
    Timer,
    Side,
    Height,
    Depth,
}
```

A setting of an object.

```rust
pub enum Sure {
    Clear,
    Replace,
}
```

A press on something that cannot be taken back has to be made twice.

```rust
pub struct Editor {
    /// What was placed last, with its settings: the next one starts like it.
    pub brush: ForgeObject,
    pub reach: f32,
    pub fits: bool,
    pub looked: Option<u16>,
    pub marked: Vec<u16>,
    pub snap: usize,
    pub turn_step: usize,
    pub shelf: usize,
    /// The objects whose settings are open.
    pub tuning: Vec<u16>,
    pub sure: Option<Sure>,
    /// Changed since it was last saved, and under which name that was.
    pub unsaved: bool,
    pub saved_as: Option<String>,
    /// The main menu's choice: open to friends.
    pub online: bool,
    // and private fields
}
```

* `pub fn idle(&self) -> bool`
* `pub fn away(&self) -> Vec<u16>` - Objects not to be drawn where the map has them.
* `pub fn ghosts(&self) -> Vec<ForgeObject>` - What is held, as it would stand if placed now.
* `pub fn hold_new(&mut self, objects: Vec<ForgeObject>)` - New objects like these, held by the middle of their feet.
* `pub fn hold_moving(&mut self)` - What is held is the map's own, on its way somewhere else.

```rust
pub struct ForgeKeys {
    pub take: bool,
    pub drop: bool,
    pub props: bool,
    pub copy: bool,
    pub delete: bool,
    pub turn: i8,
    pub reach: i8,
    pub mark: bool,
    pub undo: bool,
    pub redo: bool,
    /// Walk, or fly again (also read while walking).
    pub walk: bool,
}
```

Buttons as the editor reads them; `input` fills these while a WARDEN is flown.

```rust
pub struct ForgePlugin;
```

```rust
pub fn object_on(
    objects: &[ForgeObject],
    from: Vec3,
    dir: Vec3,
    max: f32,
) -> Option<(f32, u16)>
```

The object a ray meets first, within `max`.

```rust
pub fn fresh(kind: u16) -> ForgeObject
```

The settings of a fresh prop from the menu: as it comes, but painted like nothing else.


## `oz_client::forge::draw`

Forged objects on screen: those that move, glow or do something while a map is played, all
of them while it is being built, and what the builder holds, looks at and has marked.

```rust
pub struct Looks(HashMap<(u16, u8, u8), Baked>);
```

Baked models by (prop, paint, team where it shows).

* `pub fn get(&mut self, art: &Art, meshes: &mut Assets<Mesh>, object: &ForgeObject) -> Option<&Baked>`

```rust
pub struct Placed;
```

One object of the map as it is drawn.

```rust
pub struct Drawn { /* private fields */ }
```

What is drawn for each object: its entity and how it was when drawn.

```rust
pub fn dress_map(
    mut commands: Commands,
    rules: Res<Rules>,
    art: Res<Art>,
    mut looks: ResMut<Looks>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut drawn: ResMut<Drawn>,
)
```

The start of a match on a forged map: what does not stand still gets its own model.

```rust
pub struct BuiltLamp;
```

A light of an object being built with.

```rust
pub fn follow_map(
    mut commands: Commands,
    forged: Res<Forged>,
    editor: Res<Editor>,
    art: Res<Art>,
    mut looks: ResMut<Looks>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut drawn: ResMut<Drawn>,
    (surfaces, mut garage): (Res<crate::surfaces::Surfaces>, ResMut<crate::war::Garage>),
    lamps: Query<Entity, With<BuiltLamp>>,
    mut lit: Local<Vec<ForgeObject>>,
    mut shown: Query<&mut Visibility, With<Placed>>,
)
```

Draws the map being built: only what changed since the last time is made again.

```rust
pub struct Ghost(usize);
```

```rust
pub struct Frame;
```

```rust
pub struct Tints { /* private fields */ }
```

The see-through paints of what is held.

```rust
pub fn mix_tints(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
)
```

```rust
pub fn ghosts(
    time: Res<Time>,
    mut commands: Commands,
    editor: Res<Editor>,
    art: Res<Art>,
    tints: Res<Tints>,
    mut looks: ResMut<Looks>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut roots: Query<(Entity, &Ghost, &mut Transform)>,
    mut shown: Local<Option<(Vec<(u16, u8, u8)>, bool)>>,
)
```

What the builder holds, drawn see-through where it would go.

```rust
pub fn frames(
    mut commands: Commands,
    editor: Res<Editor>,
    forged: Res<Forged>,
    art: Res<Art>,
    tints: Res<Tints>,
    old: Query<Entity, With<Frame>>,
    mut shown: Local<Vec<(ForgeObject, bool)>>,
)
```

Bars round what is looked at and what is marked.

```rust
pub struct Preview(u16);
```

```rust
pub fn preview(
    time: Res<Time>,
    screen: Res<Screen>,
    focused: Res<Focused>,
    editor: Res<Editor>,
    art: Res<Art>,
    mut commands: Commands,
    mut looks: ResMut<Looks>,
    mut meshes: ResMut<Assets<Mesh>>,
    camera: Query<&Transform, (With<WorldCamera>, Without<Preview>)>,
    mut shown: Query<(Entity, &Preview, &mut Transform)>,
)
```

The prop under the cursor in the prop menu, turning in front of the camera.


## `oz_client::forge::files`

Maps and rule sets kept on this machine: one small text file each, in `forge/` and
`variants/` inside the game's config folder, so they can be backed up or sent to a friend.

```rust
pub struct Library {
    pub maps: Vec<Saved>,
    /// Custom games: the rules, and the forged map they were saved with, if any.
    pub games: Vec<Creation>,
}
```

Everything there is to choose from.

* `pub fn read() -> Self`
* `pub fn refresh(&mut self)` - Reads the folders again.
* `pub fn has_map(&self, name: &str) -> bool` - Is there a saved map of this name (saving would replace it)?
* `pub fn save_map(&mut self, map: &ForgeMap) -> io::Result<()>`
* `pub fn delete_map(&mut self, name: &str)`
* `pub fn save_game(&mut self, what: &Creation) -> io::Result<()>`
* `pub fn has(&self, what: &Creation) -> bool` - Is exactly this saved already?
* `pub fn keep(&mut self, what: &Creation) -> io::Result<String>` - Saves something a friend made, never over anything that is here: a taken name gets a number. A game's map goes to the maps too, to build on. Returns the name it has now.
* `pub fn delete_game(&mut self, name: &str)`

```rust
pub struct Saved {
    pub map: ForgeMap,
    pub from: Source,
}
```

A map that can be opened.

```rust
pub enum Source {
    /// Kept by itself when the last session ended.
    LastTime,
    Mine,
    /// Comes with the game.
    Starter,
}
```

```rust
pub fn keep_last(map: &ForgeMap)
```

Keeps the map being built, whatever happens next.

```rust
pub fn keep_game(what: &Creation)
```

The game last played, and its map, for the next custom game from the main menu.

```rust
pub fn last_game() -> Option<Creation>
```


## `oz_client::forge::menus`

Forge's screens: the shelves of props, one object's settings, the map menu and the list of
maps (which the main menu and the lobby open too).

```rust
pub fn bases() -> Vec<Layout>
```

The worlds a new map can start on: the empty ones, then every town and set map.

```rust
pub struct ListPage(pub usize);
```

The page of the map list that is open.

```rust
pub fn gives(object: &ForgeObject, content: &Content) -> String
```

```rust
pub fn actions(
    mut events: MessageReader<ActEvent>,
    mut screen: ResMut<Screen>,
    mut editor: ResMut<Editor>,
    mut library: ResMut<Library>,
    mut dirty: ResMut<UiDirty>,
    mut notices: ResMut<Notices>,
    mut naming: ResMut<NameEdit>,
    (mut page, mut request): (ResMut<ListPage>, ResMut<FocusRequest>),
    (
        modes,
        settings,
        lobby_first,
    ): (Res<Modes>, Res<Settings>, Option<Res<LobbyFirstMenu>>),
    mut pending: ResMut<PendingMatch>,
    mut menu: ResMut<MenuState>,
    (forged, content): (Option<Res<Forged>>, Option<Res<Content>>),
    local: Query<&Player, With<LocalPlayer>>,
    observer: Option<Res<LocalObserver>>,
    mut orders: MessageWriter<CommandEvent>,
)
```

What every button on these screens does.

```rust
pub fn build_props(
    mut commands: Commands,
    dirty: Res<UiDirty>,
    screen: Res<Screen>,
    editor: Res<Editor>,
    forged: Option<Res<Forged>>,
    controls: Res<Controls>,
    mut request: ResMut<FocusRequest>,
)
```

```rust
pub fn build_tune(
    mut commands: Commands,
    dirty: Res<UiDirty>,
    mut screen: ResMut<Screen>,
    editor: Res<Editor>,
    forged: Option<Res<Forged>>,
    content: Option<Res<Content>>,
    controls: Res<Controls>,
)
```

```rust
pub fn build_site(
    mut commands: Commands,
    dirty: Res<UiDirty>,
    screen: Res<Screen>,
    editor: Res<Editor>,
    forged: Option<Res<Forged>>,
    state: Option<Res<MatchState>>,
    link: Res<NetLink>,
    controls: Res<Controls>,
    (copied, sharing): (Res<crate::lobby::Copied>, Res<Sharing>),
)
```

```rust
pub fn build_maps(
    mut commands: Commands,
    dirty: Res<UiDirty>,
    screen: Res<Screen>,
    editor: Res<Editor>,
    library: Res<Library>,
    (page, sharing, role): (Res<ListPage>, Res<Sharing>, Res<NetRole>),
    (focused, mut request): (Res<ui::Focused>, ResMut<FocusRequest>),
    controls: Res<Controls>,
    menu: Res<MenuState>,
    (rules, state): (Option<Res<Rules>>, Option<Res<MatchState>>),
    phase: Res<State<MatchPhase>>,
)
```


## `oz_client::forge::overlay`

What a builder sees over the picture: the map's name and budget, what the buttons do right
now, what is looked at, and what the game has to say.

```rust
pub enum Line {
    Root,
    Name,
    Spent,
    Fill,
    /// Under the middle of the picture: what is looked at or held.
    At,
    Keys,
    Notice,
    /// Who else is building.
    With,
}
```

```rust
pub fn spawn(mut commands: Commands)
```

```rust
pub fn describe(object: &ForgeObject, content: &Content) -> String
```

What an object is and how it is set, in one line.

```rust
pub fn update(
    screen: Res<Screen>,
    forged: Res<Forged>,
    editor: Res<Editor>,
    controls: Res<Controls>,
    settings: Res<Settings>,
    content: Res<Content>,
    state: Res<MatchState>,
    (notices, link): (Res<Notices>, Res<NetLink>),
    players: Query<&Player, With<LocalPlayer>>,
    mut lines: Query<
        (
            &Line,
            Option<&mut Text>,
            Option<&mut TextColor>,
            Option<&mut Node>,
            Option<&mut Visibility>,
        ),
    >,
)
```


## `oz_client::forge::warden`

The WARDEN: the small flying drone a builder is in Forge. A one-eyed ball with a ring of
lights round it, two fins and four thrusters that burn harder the faster it goes.

```rust
pub struct Parts(Vec<(Baked, Baked, Baked)>);
```

The parts for each colour.

```rust
pub fn bake(mut commands: Commands, art: Res<Art>, mut meshes: ResMut<Assets<Mesh>>)
```

```rust
pub struct Drone { /* private fields */ }
```

A drone in place of a robot's body.

```rust
pub fn dress(
    time: Res<Time>,
    mut commands: Commands,
    art: Res<Art>,
    parts: Res<Parts>,
    players: Query<
        (Entity, &Player, &Transform, &PlayerInput),
        (With<Rig>, Without<Drone>),
    >,
    mut drones: Query<(Entity, &mut Drone, &mut Transform)>,
    mut parts_at: Query<&mut Transform, (Without<Drone>, Without<Player>)>,
)
```

Gives everyone who flies a drone's body, and takes it away when they walk.


## `oz_client::view`

The first-person view: cameras, the world's render target and the viewmodel.

The 3D world is rendered into a texture of its own (see [`render_size`]) under the HUD:
the window's size times the render scale, smoothed as it is enlarged, or, with retro
pixels on, a fraction of it blown up with hard edges.

```rust
pub const BASE_FOV: f32 = 70.0;
```

```rust
pub fn lens(degrees: f32, aspect: f32) -> f32
```

The lens (top to bottom, in radians) for a field of view set in degrees, on a screen
`aspect` times as wide as it is high.

```rust
pub struct WorldCamera;
```

The 3D camera rendering the match into the low-resolution target.

```rust
pub struct UiCamera;
```

The UI camera; it also presents the world texture.

```rust
pub struct Flashlight;
```

```rust
pub struct WorldTarget(pub Handle<Image>);
```

```rust
pub struct ViewState {
    pub ads: f32,
    pub flash: f32,
    pub bob: f32,
    pub hurt: f32,
    /// Flashbang whiteout, in seconds (above 1 is fully white).
    pub blind: f32,
    pub hit: f32,
    pub kill: bool,
    /// Camera shake energy; explosions, hits and recoil add to it.
    pub shake: f32,
    /// 0 = first person, 1 = over the shoulder (in cover).
    pub third: f32,
    /// Which shoulder the cover camera is over: -1 left, 1 right (eased), and how far
    /// out past a wall's end it leans to see round the corner (0..1).
    pub shoulder: f32,
    pub round: f32,
    /// A quick zoom-in on a kill, decaying from 1.
    pub punch: f32,
    /// The last hit marker was a headshot.
    pub head_hit: bool,
    /// Seconds left of the "limb off" marker flare.
    pub limb_hit: f32,
    /// Where the gun's muzzle is, in camera space (tracers start here).
    pub muzzle: Vec3,
    /// Seconds left of the weapon inspect animation.
    pub inspect: f32,
    /// 0..1: how far the gun is pulled back from a wall right in front of you.
    pub tuck: f32,
    /// 0..1: on a ladder (gun slung, hand-over-hand rhythm).
    pub climb: f32,
    /// Scope overlay strength, 0..1 (0 = none, the HUD draws it).
    pub scoped: f32,
    pub scope_kind: oz_core::arsenal::Glass,
    pub scope_power: Option<u8>,
    // and private fields
}
```

Transient first-person feel: recoil, aim blend, damage flash.

* `pub fn for_replay(weapon: u8, shots: u32, eye: f32, aiming: bool) -> Self` - A clean slate for looking through someone else's recorded eyes (a kill cam): none of our own sway, recoil, eye height or damage carries over, and their gun and shot count are taken as already seen, so cutting to them is not a weapon swap or a shot.
* `pub fn after_replay(saved: Self) -> Self` - Back to our own view after a replay: as it was, with the gun in the hands rebuilt.

```rust
pub struct FollowPlayer;
```

Label for the first-person camera; the spectator camera runs after it.

```rust
pub struct ViewPlugin;
```

```rust
pub fn spawn_camera(
    mut commands: Commands,
    map: Res<Map>,
    target: Res<WorldTarget>,
    sky: Res<Sky>,
    art: Res<Art>,
    settings: Res<Settings>,
    mut view: ResMut<ViewState>,
    mut meshes: ResMut<Assets<Mesh>>,
)
```

Spawned by `scene` once the sky exists.

```rust
pub struct ViewSubject(pub Option<Entity>);
```

Whose eyes the first-person view uses: a spectated player, or (None) the local one.

```rust
pub fn held_weapon(input: &PlayerInput, arsenal: &Arsenal) -> u8
```

The weapon to show in the hands: the one the player asked for if they own it
(instant online), otherwise whatever the host says they hold.

```rust
pub fn ads_pose(sight: &SightLine, relief: f32) -> Transform
```

Where the gun sits fully aimed, in camera space (see [`oz_core::handling::aimed`]).


## `oz_client::war`

The battlefield as a player sees it (see `oz_sim::war`): vehicles and field works in the
world, the camera and controls of whoever crews one, and the screens to build, buy and
deploy from.

```rust
pub struct Riding {
    pub seat: Option<(u16, Kind, usize)>,
    /// It is our own seat, not somebody's we are watching.
    pub mine: bool,
    /// Looking at the vehicle from behind.
    pub chase: bool,
    /// Hands on the wheel or a mounted gun: no gun of our own up.
    pub crewing: bool,
    // and private fields
}
```

The seat the camera is in, if it is in one.

* `pub fn leaving(&self) -> bool` - The camera has only just left where it was; or is still on its way to our own eyes.
* `pub fn arriving(&self) -> bool`
* `pub fn gun(&self) -> Option<Gun>`

```rust
pub struct WarPlugin;
```

```rust
pub struct Garage { /* private fields */ }
```

Every vehicle's pieces, baked once per side (and once burnt out).

```rust
pub struct Machine { /* private fields */ }
```

The moving parts of a vehicle, and how they are moving.

```rust
pub fn assemble(
    commands: &mut Commands,
    art: &Art,
    surfaces: &Surfaces,
    meshes: &mut Assets<Mesh>,
    garage: &mut Garage,
    entity: Entity,
    kind: Kind,
    team: u8,
    burnt: bool,
) -> Machine
```

Puts a vehicle together under `entity`.


## `oz_client::war::hud`

The battlefield's own bits of the HUD: supplies, the vehicle you are in, where its gun
really points, what you are about to build, and the key chips for all of it.

```rust
pub struct Chips {
    pub list: Vec<(String, String)>,
    pub only: bool,
}
```

Key chips for the strip on the left; `only`: nothing else applies here.

```rust
pub struct WarHudPlugin;
```


## `oz_client::war::machines`

What vehicles and mounted guns look like, piece by piece.

A vehicle is a list of [`Piece`]s: the hull and what is bolted to it, and everything that
moves on its own - wheels, track links, turret, gun, the barrel that slides in it, hatches,
lamps, aerials. `war::move_parts` moves them. Everything is laid out in the space of what it is
mounted on; for the hull that is the middle of its foot, ahead being -Z.

```rust
pub enum Mount {
    Hull,
    Turret,
    /// What rises and falls with the big gun.
    Gun,
    /// The same for the gun on a tank's roof.
    Roof,
}
```

What a piece is mounted on, and so moves with.

```rust
pub enum Role {
    Fixed,
    Turret,
    Gun,
    Roof,
    /// Slides back by this much of the recoil.
    Barrel(f32),
    /// Rolls as the ground goes by; `steer` of the lock turns it; `sprung`: it rides up and down.
    Wheel { radius: f32, steer: f32, sprung: bool },
    /// Track links sliding along (this far for one link) or round an end (this much).
    Run(Vec3),
    Arc(f32),
    /// The driver's steering wheel (its axis is its own Y).
    Steering,
    /// Swings by `open` radians about its own X as somebody gets in or out of `seats` (a bit each).
    Hatch { open: f32, seats: u8 },
    /// Tips over about one of its long edges, `wide` out from the middle, away from whoever gets
    /// into this seat.
    Canopy { wide: f32, open: f32, seat: usize },
    /// Swings down on this side for whoever climbs in there.
    Ladder { side: f32, seat: usize },
    /// Whips about as the vehicle moves.
    Aerial,
    /// On while someone drives, or while they brake.
    HeadLamp,
    /// On and off while the engine runs.
    Beacon,
    /// Goes round at `rate` radians a second with the engine up: about Y, or a tail's about X.
    Rotor { rate: f32, tail: bool },
    /// A jet's nozzle: down to hang on, back to fly.
    Nozzle,
    /// A leg that folds up by this much once it is flying.
    Leg(f32),
    /// Follows the stick.
    Flap { roll: f32, pitch: f32 },
    /// Fire behind it, at full power.
    Flame,
    BrakeLamp,
}
```

How a piece moves on its mount.

```rust
pub struct Piece {
    pub role: Role,
    pub on: Mount,
    pub at: Vec3,
    pub rot: Quat,
    pub model: BlockModel,
}
```

```rust
pub fn pieces(kind: Kind, team: u8) -> Vec<Piece>
```

Everything of one vehicle.

```rust
pub fn charred(mut model: BlockModel) -> BlockModel
```

Burnt out: the same shapes in soot and rust, tyres gone to the rims.

```rust
pub const STEERING: [f32; 3] = [-0.4, 1.09, -0.4];
```

The hub of the jeep's steering wheel, and its radius: where the driver's hands go.

```rust
pub const RAKE: f32 = 0.95;
```

...and how far back it leans.

```rust
pub const LINK: f32 = 0.17;
```

Metres of track to a link.


## `oz_client::war::menu`

The field menu: put works up, buy kit, and the battle map with everywhere you can deploy.
It opens on its key in play, and on the map by itself while you are down.

```rust
pub const BUILD: usize = 0;
```

```rust
pub const BUY: usize = 1;
```

```rust
pub const MAP: usize = 2;
```

```rust
pub struct Going(pub bool);
```

Down in a battle: has the player said that they want back in?

```rust
pub struct WarMenuPlugin;
```


## `oz_client::war::models`

What field works look like (vehicles and guns are in `machines`).

```rust
pub fn work(kind: WorkKind, team: u8) -> BlockModel
```

A finished work, facing -Z, standing on the origin.


## `oz_client::woods`

Woods and undergrowth: tens of thousands of trees, and grass, ferns and crops wherever
somebody is.

- **Trees** stand in tiles. A tile is drawn as a handful of plain shapes, a tree to each, until
  you come near; then its trees are built whole, and its bushes (see [`crate::bushes`]) with
  them. So a forest to the horizon costs a few thousand triangles.
- **Undergrowth** ([`oz_core::worldgen::World::undergrowth`]) is not kept anywhere: the tiles
  round the camera are grown on threads of their own and let go when it has moved on. A
  quarter of it, the biggest, is seen from further off than the rest.

```rust
pub struct Wood { /* private fields */ }
```

A tile of trees: what stands in it, and what is drawn of it now.

```rust
pub struct Nursery {
    /// The model of a tree in the leaves of this map.
    pub model: fn(&Prop, oz_core::worldgen::Layout) -> BlockModel,
    /// Shared shapes of bush, nearest first.
    pub bushes: Arc<Vec<crate::lod::Lod>>,
}
```

How a prop looks, and how a bush is planted: both `scene`'s own business.

```rust
pub fn grows(kind: PropKind) -> bool
```

Is it a tree, or a bush in a wood?

```rust
pub fn plant(
    commands: &mut Commands,
    art: &Art,
    meshes: &mut Assets<Mesh>,
    map: &oz_core::worldgen::World,
)
```

Sorts what grows on a big map into tiles and draws the plain version of each.

```rust
pub struct WoodsPlugin;
```


## `oz_client::wreck`

Robots coming apart.

* A limb shot off ([`FxEvent::LimbLost`]) drops from the robot as a loose
  part, with sparks; the robot carries on without it.
* A normal kill knocks the robot over the way the shot pushed it and
  throws one more limb off.
* A headshot kill pops the TV head clean off.
* An explosion kill blows the whole robot into tumbling pieces.

Loose parts are cheap debris: they fly, spin, bounce on the ground and
walls with friction, settle, and are cleared after a while. Everything
grows back on respawn.

```rust
pub const HIDE_HEAD: u8 = 16;
```

```rust
pub const HIDE_ALL: u8 = 32;
```

```rust
pub struct Debris { /* private fields */ }
```

```rust
pub struct WreckPlugin;
```


## `oz_client::zombies_hud`

Horde mode on screen: the husks' shambling rigs, the map's furniture (chalk wall buys,
perk machines, the salvage crate, the reforge, the generator, arc grates, relay beacons,
doors and boards), power-ups,
and the HUD - the round in the corner, everyone's points with +10 popups, perk badges,
what Use would do here, and the down / revive bars.

Everything is read from `MatchState::horde` and the map's `HordeLayout`, so it is the same
on a host and on a client. Use is sent as `PlayerCommand::Mode(act::USE)` on the press and
`act::HOLD` while held.

```rust
pub struct HordeHudPlugin;
```

```rust
pub struct Prompt(pub Option<Interact>);
```

What Use would do right now for the local player (shared by the sender and the HUD).

```rust
pub fn game_over(state: &MatchState) -> (String, String)
```

The game-over summary for the horde: rounds survived, and everyone's kills and points.

