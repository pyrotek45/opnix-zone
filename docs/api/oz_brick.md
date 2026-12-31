# `oz_brick`

Generated from the source by `cargo run -p api_docs`; do not edit by hand.

## `oz_brick`

`oz_brick` - brick contraptions with real physics, and nothing about how they are drawn.

* [`grid`] - cells and the 24 orientations.
* [`part`], [`catalog`] - what parts are, and every part there is.
* [`build`] - a contraption: placing, linking, wiring, what moves with what.
* [`control`] - the in-game controller and its channels.
* [`level`], [`levels`] - obstacle courses as data.
* [`sim`] - all of it running: rigid bodies, drivetrains, ropes, power, water, triggers.
* [`fighters`] - ready-made robots for battles, and their drivers.
* [`racers`] - ready-made machines for tracks and pitches, and robots that can play every game.
* [`designs`], [`proven`] - reference machines and the drivers that prove each level can be won.


## `oz_brick::build`

A contraption: parts on the grid, what is tied and wired to what, and the questions the
workbench asks about it (does this fit, what moves with what, what is wrong with it).

```rust
pub type PartId = u32;
```

```rust
pub const MOST_PARTS: usize = 600;
```

The most parts a machine can have.

```rust
pub const STICKERS: u8 = 60;
```

How many pictures there are for stickers.

```rust
pub enum Finish {
    Gloss,
    Matte,
    Metallic,
    Clear,
    Neon,
}
```

* `pub const ALL: [Finish; 5]`
* `pub fn name(self) -> &'static str`

```rust
pub struct Sticker {
    pub cell: IVec3,
    pub dir: IVec3,
    pub picture: u8,
    pub turn: u8,
}
```

A sticker on one outside face of one cell, in the part's own directions.

```rust
pub struct Part {
    pub id: PartId,
    pub kind: Kind,
    pub at: IVec3,
    pub rot: u8,
    pub colour: [u8; 3],
    pub material: Material,
    pub finish: Finish,
    pub stickers: Vec<Sticker>,
    /// The device's one setting (see [`Device::tuning`]).
    pub tune: f32,
}
```

* `pub fn new(kind: Kind, at: IVec3, rot: Orient) -> Self`
* `pub fn def(&self) -> &'static PartDef`
* `pub fn orient(&self) -> Orient`
* `pub fn cells(&self) -> impl Iterator<Item = (IVec3, Node)> + '_`
* `pub fn sockets(&self) -> impl Iterator<Item = (IVec3, IVec3, Node)> + '_`
* `pub fn point(&self, local: Vec3) -> Vec3` - A point given in the part's own frame.
* `pub fn centre(&self) -> Vec3`

```rust
pub enum RopeKind {
    Rope,
    /// Stretches and pulls back.
    Bungee,
}
```

```rust
pub struct Rope {
    pub a: PartId,
    pub b: PartId,
    pub kind: RopeKind,
    /// Extra length on top of the distance between the ends.
    pub slack: f32,
}
```

```rust
pub struct Belt {
    pub a: PartId,
    pub b: PartId,
}
```

```rust
pub enum Source {
    /// One of the receiver's channels.
    Channel(u8),
    /// A sensor, timer or gate.
    Part(PartId),
}
```

```rust
pub struct Wire {
    pub from: Source,
    pub to: PartId,
    /// -1 runs it backwards.
    pub gain: f32,
}
```

```rust
pub struct Build {
    pub name: String,
    pub parts: Vec<Part>,
    /// Pairs that touch but are left loose on purpose.
    pub cuts: Vec<(PartId, PartId)>,
    pub ropes: Vec<Rope>,
    pub belts: Vec<Belt>,
    pub wires: Vec<Wire>,
    pub channels: Vec<Channel>,
    pub next: PartId,
}
```

* `pub fn tidy(&mut self) -> bool` - Makes a machine that came from a file, a code or the network safe to use: whatever is out of range goes back into it, and what leads nowhere is left out. False if it is beyond that: far too big, or with parts inside each other.
* `pub fn get(&self, id: PartId) -> Option<&Part>`
* `pub fn get_mut(&mut self, id: PartId) -> Option<&mut Part>`
* `pub fn index(&self, id: PartId) -> Option<usize>`
* `pub fn occupied(&self) -> HashMap<IVec3, (usize, Node)>`
* `pub fn fits(&self, part: &Part, ignore: &[PartId]) -> bool` - Would this part overlap anything (other than the parts in `ignore`)?
* `pub fn is_cut(&self, a: PartId, b: PartId) -> bool`
* `pub fn touching(&self) -> Vec<Contact>` - Every pair of connecting faces that touch, loose or not.
* `pub fn skeleton(&self) -> Skeleton`
* `pub fn joint(&self, i: usize, j: usize) -> JointDef` - Joint `j` of part `i`: one of its own, or the hole of a beam that an axle turns in.
* `pub fn joints_of(&self, i: usize, bodies: usize) -> impl Iterator<Item = JointDef> + '_` - Every joint a part has, given how many entries [`Skeleton::body`] has for it.
* `pub fn skeleton_without(&self, broken: &[bool]) -> Skeleton` - The skeleton once these parts have come loose from everything they touched.
* `pub fn assemblies(&self, s: &Skeleton) -> Vec<usize>` - Which articulated machine (bodies held together by joints) each body is in.
* `pub fn place(&mut self, mut part: Part, onto: Option<PartId>) -> Option<PartId>` - Adds a part. It locks to `onto` first; then to its other neighbours unless that would jam a joint or fuse a moving arm to the frame, in which case those stay loose.
* `pub fn add(&mut self, id: &str, at: [i32; 3], rot: Orient) -> PartId` - Code-side placing: panics if it does not fit.
* `pub fn remove(&mut self, ids: &[PartId])`
* `pub fn toggle_link(&mut self, a: PartId, b: PartId) -> Option<bool>` - Locks two touching parts together, or lets them go. True if they are now loose.
* `pub fn has(&self, test: impl Fn(Device) -> bool) -> bool`
* `pub fn receiver(&self) -> Option<&Part>`
* `pub fn toggle_wire(&mut self, from: Source, to: PartId) -> bool` - Connects a source to a device; doing it again removes it. True if connected.
* `pub fn wire(&mut self, channel: u8, to: PartId, gain: f32)`
* `pub fn toggle_rope(&mut self, a: PartId, b: PartId, kind: RopeKind) -> Option<bool>` - Ties a rope, or unties the one that is there. None if an end takes no rope.
* `pub fn toggle_belt(&mut self, a: PartId, b: PartId) -> Result<bool, &'static str>` - Runs a belt between two pulleys on parallel shafts, or takes it off.
* `pub fn meshes(&self) -> Vec<(usize, usize)>` - Pairs of gears (part indices) whose teeth meet.
* `pub fn bounds(&self) -> Option<(IVec3, IVec3)>`
* `pub fn floor(&self) -> f32` - The lowest point any collider reaches, in build space.
* `pub fn mass(&self) -> f32`
* `pub fn balance(&self) -> Vec3` - Balance point, in build space.
* `pub fn mirrored(&self, part: &Part, plane: i32) -> Part` - The same part on the other side of the middle line: `plane` is twice its z.
* `pub fn mirrored_on(&self, part: &Part, across: usize, plane: i32) -> Part` - Mirrored across world axis `across` (0 swaps front and back, 2 the sides).
* `pub fn mirrored_gain(&self, part: &Part, twin: &Part, across: usize, from: Source, gain: f32) -> f32` - The strength a wire needs on the mirror image of a part, so that the pair works together: both sides drive the same way, and a steering channel turns the machine.
* `pub fn shift(&mut self, by: IVec3)`
* `pub fn power(&self) -> (f32, f32)` - Electricity: (most it can use, how much it has).
* `pub fn strength(&self) -> f32` - How strong everything is at full use: 1 is as written on the parts, less when there is not enough power, more with batteries to spare.
* `pub fn problems(&self) -> Vec<Problem>` - What stands between this machine and working.

```rust
pub struct Contact {
    pub a: (usize, Node),
    pub b: (usize, Node),
    pub cell: IVec3,
    pub dir: IVec3,
}
```

Two halves (part index, node) pressed together at a face.

```rust
pub struct Skeleton {
    /// Body number of every half of every part. A beam that an axle runs through has one more
    /// entry for each of its cells: the shaft in that hole, or the beam itself.
    pub body: Vec<Vec<usize>>,
    pub bodies: usize,
    /// Joints as (part, joint index) that still have two different bodies.
    pub joints: Vec<(usize, usize)>,
    /// Joints with both halves stuck to the same body.
    pub locked: Vec<(usize, usize)>,
}
```

What moves with what.

* `pub fn sizes(&self) -> Vec<usize>` - How many half-parts are in each body.

```rust
pub struct Problem {
    pub text: String,
    pub part: Option<PartId>,
    /// It will not work at all, as opposed to "are you sure".
    pub serious: bool,
}
```

Something the workbench should point out.

```rust
pub const BOOST: f32 = 0.5;
```

The most that spare batteries add to the strength of motors and all else that is powered.

```rust
pub fn strength(need: f32, have: f32, batteries: f32) -> f32
```

How strong everything is that needs `need`, with `have` of power, `batteries` of it from batteries.
The receiver alone only feeds; what a battery has to spare makes everything stronger and faster.

```rust
pub fn collide_mass(part: &Part, c: &Collide) -> f32
```

```rust
pub fn part_mass(part: &Part) -> f32
```


## `oz_brick::catalog`

Every part in the game. Shafts, outputs, hooks and sensors all face local +x.

```rust
pub type Kind = u16;
```

Index into [`all`].

```rust
pub fn all() -> &'static [PartDef]
```

```rust
pub fn def(kind: Kind) -> &'static PartDef
```

```rust
pub fn find(id: &str) -> Option<Kind>
```

```rust
pub fn kind(id: &str) -> Kind
```

For code that names a part itself: panics on a typo.


## `oz_brick::control`

The in-game controller, and the channels that turn it into signals.

```rust
pub enum Ctl {
    LUp,
    LDown,
    LLeft,
    LRight,
    RUp,
    RDown,
    RLeft,
    RRight,
    LT,
    RT,
    LB,
    RB,
    A,
    B,
    X,
    Y,
    DUp,
    DDown,
    DLeft,
    DRight,
}
```

Everything a thumb or finger can push on the in-game controller, one direction each.

* `pub const ALL: [Ctl; 20]`
* `pub fn name(self) -> &'static str`
* `pub fn opposite(self) -> Option<Ctl>` - The other end of the same stick axis or D-pad arm.

```rust
pub struct Pad(pub [f32; 20]);
```

How far each control is pushed, 0 to 1.

* `pub fn get(&self, c: Ctl) -> f32`
* `pub fn set(&mut self, c: Ctl, v: f32)`
* `pub fn with(mut self, c: Ctl, v: f32) -> Self`
* `pub fn pack(&self) -> [u8; 20]` - For the network: a byte each.
* `pub fn unpack(b: [u8; 20]) -> Self`

```rust
pub enum Mode {
    /// On while held.
    Hold,
    /// Press for on, press again for off.
    Toggle,
    /// Moves while held and stays where it was left, like a crane lever.
    Stay,
}
```

* `pub const ALL: [Mode; 3]`
* `pub fn name(self) -> &'static str`
* `pub fn blurb(self) -> &'static str`

```rust
pub struct Channel {
    pub name: String,
    pub plus: Vec<Ctl>,
    pub minus: Vec<Ctl>,
    pub mode: Mode,
    /// How quickly it answers: 1 is at once, small is gentle.
    pub snap: f32,
}
```

* `pub fn new(name: &str, plus: &[Ctl], minus: &[Ctl]) -> Self`
* `pub fn raw(&self, pad: &Pad) -> f32`

```rust
pub const CHANNELS: usize = 8;
```

```rust
pub fn blank_channels() -> Vec<Channel>
```

Named but empty: mapping them is the player's job.

```rust
pub struct Memory {
    pub out: f32,
    // and private fields
}
```

What a channel remembers between ticks.

* `pub fn step(&mut self, channel: &Channel, pad: &Pad, dt: f32) -> f32`


## `oz_brick::designs`

Reference machines, and the drivers that take them through a level. They are built from
ordinary parts with ordinary wires: anything they can do, a player can do.

```rust
pub const DRIVE: u8 = 0;
```

Which channel does what in every reference machine.

```rust
pub const STEER: u8 = 1;
```

```rust
pub const AUX: u8 = 2;
```

```rust
pub const AUX2: u8 = 3;
```

```rust
pub fn along_z(positive: bool) -> Orient
```

```rust
pub fn facing(dir: IVec3) -> Orient
```

```rust
pub fn chassis(name: &str, len: i32, level: u8) -> Build
```

Starts a build with a spine along x at y = 0, z = 0 and the standard channels mapped.

```rust
pub fn driven_axle(
    b: &mut Build,
    x: i32,
    y: i32,
    motor: &str,
    wheel: &str,
) -> [PartId; 2]
```

A motor on each side of the spine with a wheel on it, skid-steered.

```rust
pub fn free_axle(b: &mut Build, x: i32, y: i32, wheel: &str)
```

Wheels that only roll.

```rust
pub struct Rover {
    pub len: i32,
    /// Position along the spine, wheel, and motor (None: free wheels).
    pub axles: Vec<(i32, &'static str, Option<&'static str>)>,
    pub receiver: i32,
    pub weights: Vec<i32>,
    pub batteries: i32,
}
```

The everyday machine: a spine, some axles, a receiver, weights.

* `pub fn build(&self, level: u8) -> Build`

```rust
pub fn pilot(sim: &Sim, machine: usize, throttle: f32) -> Pad
```

Steers towards the middle line and holds the throttle: what any player does.

```rust
pub struct Outcome {
    pub time: Option<f32>,
    /// Furthest the receiver got.
    pub reach: f32,
}
```

```rust
pub const LAPSES: u32 = 5;
```

How often an autopilot may be put back at a checkpoint before it has failed.

```rust
pub fn attempt(
    level: &Level,
    build: &Build,
    limit: f32,
    mut drive: impl FnMut(&Sim) -> Pad,
) -> Outcome
```

Drives one build through a level with `drive` choosing the buttons every tick.

```rust
pub enum Style {
    /// Holds this much throttle all the way.
    Steady(f32),
    /// Waits for moving platforms and gates to be out of the way.
    Patient(f32),
}
```

How the driver behaves.

```rust
pub enum Design {
    Rover(Rover),
    /// Tracks either side of a spine.
    Crawler { long: bool, weights: i32 },
    /// A rover on floats, paddling with its wheels and pushed by propellers if it has any.
    Boat { len: i32, wheel: &'static str, propellers: i32, foam: bool },
    /// A rover whose wheels are driven through 8:24 gears.
    Geared { len: i32, wheel: &'static str },
    /// A rover that hooks the far side and reels itself in.
    Hooker { len: i32, wheel: &'static str },
    /// A rover with magnets reaching down between the wheels.
    Magnetic { wheel: &'static str, magnets: i32 },
}
```

Sample machine families the prover (and the tests) draw from.

* `pub fn name(&self) -> String`
* `pub fn build(&self, level: u8) -> Build`
* `pub fn legal(&self, level: u8) -> bool` - Parts of the design that the story has not handed out at `level`.
* `pub fn pad(&self, style: Style, sim: &Sim, m: usize) -> Pad`


## `oz_brick::fighters`

Ready-made robots for battles, and the drivers inside them. Ordinary parts and ordinary
wires again: a player can take any of them to the bench and improve it.

```rust
pub enum Trigger {
    /// All the time.
    Always,
    /// Again and again while somebody is this close in front.
    Near(f32),
}
```

When the driver uses the weapon.

```rust
pub struct Fighter {
    pub name: &'static str,
    pub blurb: &'static str,
    pub trigger: Trigger,
    // and private fields
}
```

* `pub fn build(&self) -> Build`

```rust
pub fn hunt(sim: &Sim, me: usize, trigger: Trigger) -> Pad
```

Turns towards the nearest machine still in it, drives there and uses the weapon.

```rust
pub fn duel(level: &crate::level::Level, who: &[usize], limit: f32) -> Sim
```

Fights it out: `who[k]` starts at place k. Runs until it is over or `limit` seconds.


## `oz_brick::grid`

The stud grid: whole-number cells, and the 24 ways a part can sit in them.

```rust
pub const DIRS: [IVec3; 6];
```

The six directions a cell has neighbours in.

```rust
pub struct Orient(pub u8);
```

One of the 24 right-angle orientations. 0 is "as designed".

* `pub const COUNT: u8`
* `pub fn axes(self) -> [IVec3; 3]` - Where the part's own x, y and z axes point.
* `pub fn apply(self, v: IVec3) -> IVec3`
* `pub fn applyf(self, v: Vec3) -> Vec3`
* `pub fn quat(self) -> Quat`
* `pub fn turned(self, axis: usize, quarters: i32) -> Self` - This orientation, then a quarter turn about a world axis (0 x, 1 y, 2 z).
* `pub fn after(self, first: Self) -> Self` - `self` applied after `first`.
* `pub fn pointing(self, axis: IVec3, to: IVec3) -> Self` - The orientation whose own `axis` points along `to`, turned as little as possible from `self`.
* `pub fn mirrored_z(self, own: usize) -> Self` - The best stand-in for this orientation seen in a mirror across the z = 0 plane, for a part that is itself symmetric in `own` (0 x, 1 y, 2 z).
* `pub fn mirrored(self, across: usize, own: usize) -> Self` - The same across any world axis: 0 swaps front and back, 2 swaps the sides.

```rust
pub fn turn(v: IVec3, axis: usize) -> IVec3
```

A quarter turn (counter-clockwise looking down the axis).


## `oz_brick::level`

What a level is made of. Machines drive towards +x; y is up; one unit is one stud.

```rust
pub enum Sport {
    /// From the mat to the flag.
    Cross,
    /// Break the others.
    Battle,
    /// Round and round a track.
    Laps,
    /// Most gold studs.
    Gold,
    /// Longest on the hill.
    Hill,
    /// Last one on the table.
    Sumo,
    /// Two teams and a ball.
    Football,
}
```

What is played in a level.

```rust
pub struct Road {
    pub line: Vec<Vec3>,
    pub wide: f32,
    pub laps: u8,
}
```

A racetrack: a line that ends where it begins, a point every [`Road::STEP`] studs. The first
is on the finishing line.

* `pub const STEP: f32`
* `pub fn at(&self, i: i32) -> Vec3` - Any number is a place on the road: it goes round.
* `pub fn way(&self, i: i32) -> Vec3` - The way on, level with the ground.
* `pub fn length(&self) -> f32`

```rust
pub struct Boost {
    pub at: Vec3,
    pub way: Vec3,
}
```

Speeds up whoever drives over it.

```rust
pub enum Place {
    Bedroom,
    Kitchen,
    Garage,
    LivingRoom,
    Mall,
    Backyard,
    Playground,
    Workshop,
    Bathroom,
    Classroom,
    Beach,
    Winter,
    Site,
    Museum,
    Party,
    Attic,
    Moon,
    Lake,
    FrontYard,
    Floor,
}
```

Where a level takes place: sets the scenery, light and music.

* `pub const ALL: [Place; 20]`
* `pub fn name(self) -> &'static str`

```rust
pub enum Ground {
    Wood,
    Carpet,
    Tile,
    Metal,
    Concrete,
    Grass,
    Dirt,
    /// Wet, waxed or frozen.
    Slippery,
    Fabric,
    Paper,
    Rubber,
    Plaster,
    Plastic,
    Glass,
    Sand,
    Brick,
    Stone,
    /// Throws back what lands on it.
    Jelly,
}
```

What a surface is, for grip, looks and sound.

* `pub const ALL: [Ground; 18]`
* `pub fn name(self) -> &'static str`
* `pub fn friction(self) -> f32` - Multiplied with the friction of what touches it.

```rust
pub enum Form {
    Box,
    /// Upright; diameter = size.x, height = size.y.
    Drum,
    Ball,
    /// Full height at +x, nothing at -x: something to drive up.
    Ramp,
}
```

```rust
pub struct Block {
    pub at: Vec3,
    pub size: Vec3,
    pub rot: Quat,
    pub form: Form,
    pub ground: Ground,
    pub colour: u32,
    /// Scenery only: nothing touches it.
    pub ghost: bool,
    /// A conveyor: carries what stands on it along x (studs a second).
    pub flow: f32,
    /// Polished: things slide along it whatever it is made of.
    pub slick: bool,
}
```

* `pub fn span(lo: Vec3, hi: Vec3, ground: Ground, colour: u32) -> Self` - A box given by its lowest and highest corners.
* `pub fn turned(mut self, rot: Quat) -> Self`
* `pub fn form(mut self, form: Form) -> Self`
* `pub fn flowing(mut self, speed: f32) -> Self`
* `pub fn ghost(mut self) -> Self`

```rust
pub struct Prop {
    pub block: Block,
    pub density: f32,
    /// Has to reach the flag as well.
    pub cargo: bool,
}
```

A loose thing.

```rust
pub struct Pin {
    pub a: Option<usize>,
    pub b: usize,
    pub at: Vec3,
    pub axis: Vec3,
}
```

A pin holding a prop to another prop, or to the world.

```rust
pub struct Mover {
    pub block: Block,
    /// How far it goes from where it starts.
    pub by: Vec3,
    /// Seconds one way.
    pub time: f32,
    /// Moves while this button is down; None = back and forth for ever.
    pub button: Option<usize>,
    /// Turns about its middle as well (radians a second).
    pub spin: Vec3,
    /// Hangs from a point this far from its middle and swings there, `time` seconds to and fro;
    /// `spin` is then how far it swings either way. Zero = does not hang.
    pub swing: Vec3,
}
```

```rust
pub struct Check {
    /// On the surface, in the middle of the way.
    pub at: Vec3,
    /// How wide the arch is that has to be driven through.
    pub wide: f32,
}
```

A place to start again from after falling off. The machine is put down with its middle here,
so there has to be room for one.

* `pub fn holds(&self, p: Vec3) -> bool`

```rust
pub struct Wind {
    pub zone: Zone,
    pub blow: Vec3,
}
```

Moving air. Things in it are carried along at up to this speed.

```rust
pub struct Button {
    /// Middle of the top of the plate.
    pub at: Vec3,
    pub size: f32,
    /// Stays on once pressed.
    pub latch: bool,
    /// Which way it faces: up from the floor, down from a ceiling, sideways out of a wall.
    pub way: Vec3,
    /// A target: only a shot switches it.
    pub shot: bool,
    /// Counts for nothing unless that one is on at the same time.
    pub with: Option<usize>,
}
```

A plate that is on while something heavy enough stands on it.

* `pub const PLATE: Self` - An ordinary plate in the floor.
* `pub fn holds(&self, p: Vec3) -> bool` - Whether something at `p` presses it.

```rust
pub struct Limit {
    pub families: &'static [Family],
    pub parts: &'static [&'static str],
    /// This many parts at most; 0 = as many as you like.
    pub most: usize,
    /// The rule in words.
    pub say: &'static str,
}
```

What may not be used, or not so much of it: the rules of a puzzle.

* `pub fn allows(&self, d: &PartDef) -> bool`
* `pub fn refuses(&self, build: &Build) -> Option<String>` - Why a machine may not start here.

```rust
pub struct Zone {
    pub lo: Vec3,
    pub hi: Vec3,
}
```

* `pub fn new(lo: [f32; 3], hi: [f32; 3]) -> Self`
* `pub fn holds(&self, p: Vec3) -> bool`

```rust
pub struct Level {
    pub name: Cow<'static, str>,
    pub place: Place,
    pub blurb: Cow<'static, str>,
    /// Shown after a few failures.
    pub tip: Cow<'static, str>,
    pub blocks: Vec<Block>,
    pub props: Vec<Prop>,
    pub pins: Vec<Pin>,
    pub movers: Vec<Mover>,
    pub buttons: Vec<Button>,
    pub water: Vec<Zone>,
    pub winds: Vec<Wind>,
    /// In the order they come.
    pub checks: Vec<Check>,
    /// Gold studs to pick up on the way. Nobody has to.
    pub coins: Vec<Vec3>,
    /// Where another room begins, and which; before the first it is `place`.
    pub rooms: Vec<(f32, Place)>,
    /// Compared with an ordinary room.
    pub gravity: f32,
    /// Middle of the starting mat, on its surface.
    pub start: Vec3,
    pub goal: Zone,
    /// Fall below this and the run is over.
    pub floor: f32,
    /// Second star: this many parts or fewer.
    pub par_parts: usize,
    /// Third star: this fast or faster.
    pub par_time: f32,
    /// Largest machine that may start (studs).
    pub room: Vec3,
    /// How far from the middle machines start that do not go from here to there; 0 = they do.
    pub ring: f32,
    pub sport: Sport,
    pub road: Road,
    pub boosts: Vec<Boost>,
    /// Football: where the ball has to go for the first and for the second team to be scored on.
    pub nets: Vec<Zone>,
    /// How far from the middle still counts as on the hill.
    pub hill: f32,
    /// Seconds a contest takes.
    pub bell: f32,
    pub limit: Limit,
    /// Blocks that hang from above: no legs under them.
    pub hung: Vec<usize>,
}
```

* `pub fn new(name: impl Into<Cow<'static, str>>, place: Place, blurb: impl Into<Cow<'static, str>>, tip: impl Into<Cow<'static, str>>) -> Self`
* `pub fn length(&self) -> f32` - From the starting mat to the flag, in studs.
* `pub fn stars(&self, time: f32, parts: usize) -> u8`


## `oz_brick::levels`

The hundred levels of the story, twenty places of five, and ten big journeys after them. The
first forty are here.

Every one is won by at least two different reference machines using only parts unlocked by
then: see `tests/winnable.rs`.

```rust
pub fn all() -> &'static [Level]
```

The story, in order. Level numbers shown to players are index + 1.

```rust
pub fn unlocked(number: u8) -> impl Iterator<Item = u16>
```

Parts available when playing story level `number` (1-based).

```rust
pub const STORY: usize = 100;
```

Levels that hand out parts. Those after them are the journeys: long, with checkpoints.

```rust
pub fn after(number: usize) -> usize
```

Which story level one has to have finished before this one opens.

```rust
pub fn means(number: u8) -> u8
```

The story level whose parts are there when this one is played. Journeys open on the way, so
they have to be winnable with less than their number suggests.

```rust
pub fn places(sport: Sport) -> Vec<usize>
```

Numbers of all the places made for a game. Crossings are the story and the journeys.

```rust
pub fn yard() -> &'static Level
```

Level 0: a flat floor with one of everything, for trying things out.

```rust
pub fn number(n: usize) -> &'static Level
```

Level by the number players see; 0 is the test yard, arenas follow far behind the story.


## `oz_brick::levels::arenas`

Places to break each other's machines in. Not part of the story: they are for battles, and
are numbered from [`FIRST`] on.

```rust
pub const FIRST: usize = 201;
```

Number of the first arena; story levels stay far below.

```rust
pub fn all() -> &'static [Level]
```


## `oz_brick::levels::fields`

Places for the games that are neither a crossing, a race nor a battle: gold rush, king of
the hill, sumo and football.

```rust
pub const FIRST: usize = 236;
```

Number of the first field.

```rust
pub fn all() -> &'static [Level]
```


## `oz_brick::levels::puzzles`

Twelve puzzles. Each has a rule or an obstacle that an ordinary car does not get past, and
at least two quite different answers, which stand at the end of this file and are driven by
the tests.

```rust
pub const FIRST: usize = 111;
```

The number of the first one.

```rust
pub fn all() -> &'static [Level]
```

```rust
pub struct Answer {
    /// Which of [`all`], from 0.
    pub puzzle: usize,
    pub name: &'static str,
    pub build: fn() -> Build,
    pub drive: fn(&Sim, usize) -> Pad,
}
```

A machine that solves a puzzle, and how it is driven.

```rust
pub fn answers() -> Vec<Answer>
```


## `oz_brick::levels::tracks`

Racetracks. Each is a handful of points that a smooth line goes through; the road, the
fences, the bridges and the start all follow from it.

```rust
pub const FIRST: usize = 221;
```

Number of the first track.

```rust
pub fn all() -> &'static [Level]
```


## `oz_brick::levels::custom`

Levels players make: a short list of pieces that compiles to a `Level`, and a check that
drives reference machines over it to see whether it can be won.

```rust
pub enum Kind {
    Table,
    Cabinet,
    Board,
    Ramp,
    Log,
    Rock,
    Bridge,
    Pool,
    Belt,
    Roller,
    Turntable,
    Lift,
    Press,
    Gate,
    Fan,
    Crate,
    Ball,
    Skittle,
    Cargo,
    /// Where the flag stands. Every plan has exactly one.
    Finish,
    /// Falling off after it brings a machine back here.
    Check,
    Coin,
    Steps,
    Bumps,
    Rubble,
    Seesaw,
    Sweeper,
    Hammer,
    Tunnel,
    /// From here on it is another room.
    Door,
}
```

* `pub const ALL: [Kind; 30]`
* `pub fn spec(self) -> Spec`

```rust
pub struct Dial {
    pub name: &'static str,
    pub lo: f32,
    pub hi: f32,
    pub step: f32,
}
```

A number the player can change besides place and size.

```rust
pub struct Spec {
    pub name: &'static str,
    pub blurb: &'static str,
    /// Length along the course, height (or thickness, or travel), width.
    pub size: [f32; 3],
    pub least: [f32; 3],
    pub most: [f32; 3],
    /// What the three sizes are called; empty = cannot be changed.
    pub sizes: [&'static str; 3],
    pub dial: Option<(Dial, f32)>,
    pub turns: bool,
    /// `at` is on the surface things drive on, rather than under the piece.
    pub top: bool,
    pub ground: Ground,
    pub colour: u32,
}
```

```rust
pub struct Piece {
    pub kind: Kind,
    /// Middle of the piece; its top or its underside, see `Spec::top`.
    pub at: [f32; 3],
    pub size: [f32; 3],
    /// Degrees about the upright.
    pub turn: i16,
    pub ground: Ground,
    pub colour: u32,
    pub dial: f32,
}
```

* `pub fn new(kind: Kind, at: Vec3) -> Self`
* `pub fn tidy(&mut self)` - Everything back inside what the piece allows.
* `pub fn reach(&self) -> (Vec3, Vec3)` - The box it takes up before turning: lowest and highest corner about its middle.
* `pub fn airy(&self) -> bool` - Mostly air: what is in it is meant before it is.
* `pub fn middle(&self) -> Vec3`
* `pub fn rot(&self) -> Quat`
* `pub fn alone(&self) -> Level` - Nothing but this piece.

```rust
pub const MOST: usize = 400;
```

```rust
pub const FAR: f32 = 1100.0;
```

How far along and to either side pieces can be put.

```rust
pub const ASIDE: f32 = 40.0;
```

```rust
pub struct Plan {
    pub name: String,
    pub by: String,
    pub place: Place,
    /// Percent of ordinary.
    pub gravity: u16,
    pub par_parts: usize,
    pub par_time: f32,
    pub pieces: Vec<Piece>,
    /// Somebody, or one of the reference machines, has reached the flag since the last change.
    pub won: bool,
    /// Which reference machine did (a place in `proven::all`).
    pub winner: Option<usize>,
}
```

* `pub fn tidy(&mut self)` - Makes anything that came from a file or a friend safe to use.
* `pub fn level(&self) -> Level`
* `pub fn problem(&self) -> Option<String>` - Why this cannot be played as it is.
* `pub fn rolled(size: usize, hard: f32, place: Place, seed: u64) -> Self` - A course nobody has seen before. `hard` goes from 0 to 1.
* `pub fn extend(&mut self, hard: f32, seed: u64, check: bool) -> bool` - Puts one more stretch in front of the flag, with a checkpoint after it if asked. False when there is no more room.

```rust
pub const SIZES: [(&str, usize); 4];
```

How long a course the generator makes, in stretches.

```rust
pub struct Win {
    /// Place in `proven::all`.
    pub index: usize,
    pub name: String,
    pub time: f32,
    pub parts: usize,
}
```

```rust
pub struct Check {
    pub tried: AtomicUsize,
    pub of: AtomicUsize,
    pub stop: AtomicBool,
    pub wins: Mutex<Vec<Win>>,
    // and private fields
}
```

How a check is going, readable while it runs.

* `pub fn reach(&self) -> f32`
* `pub fn won(&self) -> Vec<Win>`
* `pub fn run(&self, level: &Level, prepare: impl Fn(&mut Sim) + Sync)` - Lets the reference machines try, on a few threads, until enough of them have won. `prepare` puts up whatever else is solid.


## `oz_brick::part`

What a part is: the cells it fills, the faces that connect, how its halves move, what it
does when powered, how it collides and what it looks like. All data; see [`crate::catalog`].

```rust
pub enum Family {
    Beams,
    Plates,
    Wheels,
    Drive,
    Motors,
    Joints,
    Ropes,
    Control,
    Weights,
    Show,
    Weapons,
    Armour,
}
```

Which drawer of the workbench a part lives in.

* `pub const ALL: [Family; 12]`
* `pub fn name(self) -> &'static str`

```rust
pub enum Material {
    Plastic,
    Wood,
    Steel,
    Rubber,
    Foam,
    Glide,
}
```

What a structural part or wheel is made of.

* `pub const ALL: [Material; 6]`
* `pub fn stuff(self) -> Stuff`
* `pub fn name(self) -> &'static str`
* `pub fn blurb(self) -> &'static str`

```rust
pub struct Stuff {
    /// Mass of one full stud cube. (Water is [`crate::sim::WATER`].)
    pub density: f32,
    pub friction: f32,
    pub bounce: f32,
}
```

The numbers physics uses.

```rust
pub type Node = u8;
```

Which half of a part something belongs to. 0 is always the body.

```rust
pub struct Cell {
    pub at: IVec3,
    /// The half that fills it.
    pub node: Node,
}
```

```rust
pub struct Socket {
    pub cell: IVec3,
    pub dir: IVec3,
    pub node: Node,
}
```

A face that locks to whatever solid face touches it.

```rust
pub enum JointKind {
    /// Turns freely about the axis.
    Spin { drag: f32 },
    /// Turns about the axis between two angles (radians).
    Swing { min: f32, max: f32 },
    /// Slides along the axis between two distances (studs).
    Slide { min: f32, max: f32 },
    /// Slides on a spring.
    Shock { min: f32, max: f32, stiffness: f32, damping: f32 },
    /// Turns every way.
    Ball,
    /// Bends every way but passes the turning on, like a drive shaft's elbow.
    Universal,
    /// Holds fast, until its part lets go.
    Clasp,
}
```

```rust
pub struct JointDef {
    pub a: Node,
    pub b: Node,
    pub at: Vec3,
    pub axis: Vec3,
    pub kind: JointKind,
}
```

```rust
pub struct Gearing(pub &'static [(usize, f32)]);
```

Inside gearing: `sum(factor * turning speed)` of these joints (by index) is held at zero.

```rust
pub enum Solid {
    /// Full size; edges are softened a little.
    Block(Vec3),
    /// A cylinder along local x: radius, width.
    Disc(f32, f32),
    Ball(f32),
    /// A right-angle ramp filling the box: full height at -x, nothing at +x.
    Ramp(Vec3),
}
```

```rust
pub struct Collide {
    pub node: Node,
    pub solid: Solid,
    pub at: Vec3,
    /// Replaces the material's friction (tyres, casters).
    pub friction: Option<f32>,
    /// Weight compared with a solid block of the material.
    pub heft: f32,
}
```

```rust
pub enum Device {
    /// Turns joint 0. Torque falls away as it nears top speed (radians a second).
    Motor { torque: f32, speed: f32 },
    /// Holds joint 0 at an angle; full input is `range` radians (tunable).
    Servo { torque: f32, range: f32, speed: f32 },
    /// Pushes joint 0 out: -1..1 maps to its whole travel, or 0..1 if it `kicks`.
    Piston { force: f32, travel: f32, speed: f32, kicks: bool },
    /// Reels the rope tied to it.
    Winch { force: f32, speed: f32 },
    /// Pushes along local +x.
    Fan { force: f32, water: bool },
    /// Fan that burns once for some seconds.
    Rocket { force: f32, burn: f32 },
    /// Belt that drives whatever it touches (studs a second).
    Tread { force: f32, speed: f32 },
    /// Pulls towards steel within reach of the +x face.
    Magnet { force: f32, reach: f32 },
    /// Grips any surface its +x face touches.
    Sticky { force: f32 },
    /// Fires a hook along +x; hold to reel in, reverse to let go.
    Grapple { reach: f32, force: f32, speed: f32 },
    /// Resists tipping, always on.
    Gyro { torque: f32 },
    /// Pushes off whatever is in front of the +x face; hardest when close.
    Repel { force: f32, reach: f32 },
    /// A heavy wheel inside: turning it one way tips the machine the other. Nose up is positive.
    Flywheel { torque: f32 },
    /// Pulls upwards.
    Lifter { force: f32 },
    /// Lets go of joint 0, once and for all, throwing the halves apart.
    Popper { force: f32 },
    /// Joint 0 turns one way only.
    Ratchet { torque: f32 },
    /// Burns whatever is close in front of +x (damage a second).
    Torch { heat: f32, reach: f32 },
    /// Shoots along +x, then loads again for some seconds.
    Cannon { force: f32, reach: f32, reload: f32 },
    /// Knocks out the power of whatever it hits, for some seconds.
    Jammer { reach: f32, time: f32 },
    /// Patches up the most damaged part of its own machine (repair a second).
    Mender { rate: f32 },
    Light,
    Horn,
    /// Carries the channels; also powers three small motors.
    Receiver,
    Battery { power: f32 },
    /// Signals: 1 while the +x face touches something.
    Bumper,
    /// 1 while something is nearer than the tuned distance in front of +x.
    Eye { reach: f32 },
    /// Nose up is positive, down negative; full at 45 degrees.
    Tilt,
    /// On, off, on, off. Tuned period.
    Timer,
    /// Back and forth smoothly between -1 and 1. Tuned period.
    Wobble,
    /// Each press switches it over.
    Toggle,
    /// Each press says something between -1 and 1, and nobody knows what.
    Dice,
    /// How fast it goes along +x; full at the tuned speed.
    Speedo,
    And,
    Or,
    Not,
}
```

What powering a part does. Input runs from -1 to 1.

* `pub fn draw(self) -> f32` - Units of electricity at full tilt.
* `pub fn supply(self) -> f32`
* `pub fn has_input(self) -> bool` - Takes a wire.
* `pub fn has_output(self) -> bool` - Can be the start of a wire (the receiver's channels are separate).
* `pub fn tuning(self) -> Option<(&'static str, f32, f32, f32)>` - A number the player can set: name, lowest, highest, start.

```rust
pub enum Tint {
    /// The player's choice.
    Main,
    /// The player's choice, darker.
    Shade,
    Metal,
    Dark,
    Tyre,
    Hex(u32),
    /// Shines; brighter while powered.
    Glow(u32),
}
```

Which colour a shape takes.

```rust
pub enum Prim {
    /// Block with softened edges.
    Block(Vec3),
    /// Along x: radius, width.
    Disc(f32, f32),
    /// Tyre along x: radius, width, tread blocks (0 = slick).
    Tyre(f32, f32, u8),
    /// Gear along x: pitch radius, width, teeth.
    Gear(f32, f32, u8),
    /// Pulley along x: radius, width.
    Pulley(f32, f32),
    /// Cone along +x: radius, length.
    Cone(f32, f32),
    Ball(f32),
    /// Tall at -x, nothing at +x.
    Ramp(Vec3),
    /// Spring along y: radius, length.
    Coil(f32, f32),
    /// Beam with pin holes along x: length.
    Holed(f32),
    /// A row of studs filling this many cells on top (x, z).
    Studs(i32, i32),
}
```

```rust
pub struct Look {
    pub node: Node,
    pub prim: Prim,
    pub at: Vec3,
    pub rot: Quat,
    pub tint: Tint,
}
```

```rust
pub enum Rim {
    Gear(f32),
    Pulley(f32),
}
```

Gear teeth on the outside, or a groove for a belt: about local x, centred on `at`.

```rust
pub struct PartDef {
    pub id: &'static str,
    pub name: &'static str,
    pub blurb: &'static str,
    pub family: Family,
    pub cells: Vec<Cell>,
    pub sockets: Vec<Socket>,
    pub nodes: Node,
    pub joints: Vec<JointDef>,
    pub gearing: Vec<Gearing>,
    pub collide: Vec<Collide>,
    pub looks: Vec<Look>,
    pub device: Option<Device>,
    pub rim: Option<Rim>,
    /// Where a rope ties on.
    pub tie: Option<Vec3>,
    /// Fixed mass of a stud cube, for parts whose material is not the player's choice.
    pub density: Option<f32>,
    pub colour: [u8; 3],
    /// Story level (1-based) whose completion hands it over; 0 = from the start.
    pub unlock: u8,
    /// Constant upward push (balloons).
    pub lift: f32,
    /// Area that catches air, facing local y.
    pub sail: f32,
    /// How far the sail leans forward (radians): then speed presses it down.
    pub pitch: f32,
    /// A fin that bends as it is swung: how much it drives forwards (along local x), compared with what it pushes aside.
    pub flex: f32,
    /// Cloth: holds back movement in any direction.
    pub drag: f32,
    /// Replaces the material's bounce when above 0.
    pub bounce: f32,
    /// How much a blow from it hurts, compared with a plain brick.
    pub bite: f32,
    /// How much it hurts while sliding or spinning along something.
    pub cut: f32,
    /// How much it takes to break, compared with a plain part of its size.
    pub tough: f32,
    /// Which of its own axes it looks the same along both ways; used by the mirror tool.
    pub symmetric: usize,
    /// A bare shaft: it turns in the hole of a beam when something is on the other side.
    pub axle: bool,
}
```

* `pub fn material_choice(&self) -> bool` - Can the player pick what it is made of?
* `pub fn is_axle(&self) -> bool` - A bare shaft?
* `pub fn is_holed(&self) -> bool` - Has holes from side to side (along local z) that an axle can turn in?


## `oz_brick::proven`

Machines known to win each level, found by `examples/prove.rs` and checked by
`tests/winnable.rs`. Generated; do not edit by hand.

```rust
pub fn all() -> Vec<(u8, Design, Style)>
```

(level, machine, driver). Every level has at least two.


## `oz_brick::racers`

Ready-made machines for the tracks, and robots at the wheel in every game. Nothing here that
a player could not build and wire as well.

```rust
pub struct Racer {
    pub name: &'static str,
    pub blurb: &'static str,
    // and private fields
}
```

* `pub fn build(&self) -> Build`

```rust
pub fn ready(sport: Sport, k: usize) -> Build
```

A ready-made machine for a game: racers where it is about speed, robots where it is about
pushing.

```rust
pub fn count(sport: Sport) -> usize
```

```rust
pub fn play(sim: &Sim, me: usize, skill: f32) -> Pad
```

What a robot presses in the game that is being played. `skill` runs from 0 to 1.

```rust
pub fn mind(sim: &mut Sim, me: usize)
```

Puts a robot that is stuck, or lies on its back, where it can go on.

```rust
pub fn contest(level: &crate::level::Level, who: usize, limit: f32) -> Sim
```

Plays a whole game with robots only.


## `oz_brick::sim`

Machines running in a level: rigid bodies, drivetrains, ropes, power, wind, water, triggers.

One [`Sim`] is the whole truth of a run. It is stepped at a fixed rate and given the same
inputs it always does the same thing, which is what lets tests prove a level can be won.

Gears and belts are not teeth and rubber rubbing together (no engine does that well at toy
scale). Each is an equation between turning speeds, solved with impulses between physics
steps, so torque really is multiplied and really does push back on the frame.

```rust
pub const PATIENCE: f32 = 12.0;
```

Seconds a machine may sit still.

```rust
pub enum Out {
    /// Its receiver broke.
    Broken,
    /// It fell, sank or was thrown out.
    Gone,
    /// It did not move.
    Still,
}
```

Why a machine is out.

```rust
pub struct Ending {
    pub time: f32,
    /// None: nobody is left.
    pub winner: Option<usize>,
}
```

How a battle ended.

```rust
pub fn toughness(p: &crate::build::Part) -> f32
```

How much damage a part takes before it comes off.

```rust
pub const GRAVITY: f32 = 50.0;
```

Studs per second squared: brisk, like something small.

```rust
pub const WATER: f32 = 0.32;
```

Mass of a stud cube of water.

```rust
pub const RATE: f32 = 60.0;
```

Ticks a second; each is [`SUBSTEPS`] physics steps.

```rust
pub const HOLD: f32 = 0.6;
```

Seconds the receiver must stay at the flag.

```rust
pub struct Pose {
    pub at: Vec3,
    pub rot: Quat,
}
```

Position and rotation of a rigid body.

* `pub const IDENTITY: Pose`
* `pub fn point(&self, local: Vec3) -> Vec3`

```rust
pub enum Event {
    Hit { at: Vec3, force: f32, ground: Option<Ground> },
    Splash { at: Vec3 },
    Button { index: usize, down: bool },
    Finished { machine: usize },
    Fell { machine: usize },
    /// Drove through a checkpoint for the first time.
    Check { machine: usize, at: Vec3 },
    /// Was put back at its last checkpoint.
    Rescue { machine: usize, at: Vec3 },
    Coin { machine: usize, at: Vec3 },
    Grapple { at: Vec3, hit: bool },
    Rocket { at: Vec3 },
    Kick { at: Vec3 },
    Pop { at: Vec3 },
    /// Machines grinding on each other in a battle.
    Spark { at: Vec3, force: f32 },
    /// A part has come off.
    Break { machine: usize, at: Vec3 },
    /// A machine is out of the battle.
    Out { machine: usize, at: Vec3 },
    Shot { from: Vec3, to: Vec3, hit: bool },
    /// Once round the track, in so many seconds.
    Lap { machine: usize, at: Vec3, time: f32 },
    Boost { machine: usize, at: Vec3 },
    /// The ball is in; `team` gets the point.
    Goal { team: usize, at: Vec3 },
    /// A contest is over.
    Whistle,
    /// A jammer's lightning.
    Zap { from: Vec3, to: Vec3 },
}
```

Things worth a sound or a spark.

```rust
pub struct DeviceState {
    /// What it was told, after power loss, -1 to 1.
    pub input: f32,
    /// What it says (sensors and gates).
    pub output: f32,
    /// Servo angle or piston reach being asked for; fuel used; timer phase.
    pub at: f32,
    // and private fields
}
```

A device's memory.

```rust
pub struct RopeView {
    pub a: Vec3,
    pub b: Vec3,
    pub length: f32,
    pub bungee: bool,
}
```

A rope as drawn: its two ends, its length and how hard it pulls.

```rust
pub struct Machine {
    pub build: Build,
    pub pad: Pad,
    /// Where build space started in the world.
    pub spawn: Pose,
    pub finished: Option<f32>,
    pub fell: bool,
    /// Checkpoints passed, times it was put back, and gold studs picked up.
    pub check: usize,
    pub rescues: u32,
    pub coins: u32,
    pub states: Vec<DeviceState>,
    /// Body of each half of each part.
    pub body_of: Vec<Vec<usize>>,
    /// Still joined to the receiver, however far round.
    pub live: Vec<bool>,
    /// Share of the power asked for that the batteries can give.
    pub charge: f32,
    pub wounds: battle::Wounds,
    // and private fields
}
```

* `pub fn mass(&self) -> f32`
* `pub fn channel(&self, c: usize) -> f32`

```rust
pub struct Thing {
    pub prim: Prim,
    pub at: Vec3,
    pub rot: Quat,
    pub ground: Ground,
}
```

A solid thing beside the course: furniture, a mug, the floor of the room.

```rust
pub struct Sim {
    pub level: Level,
    pub machines: Vec<Machine>,
    pub time: f32,
    pub events: Vec<Event>,
    pub pressed: Vec<bool>,
    /// Which gold studs are gone.
    pub taken: Vec<bool>,
    /// Laps, points and the clock of everything that is not about reaching a flag.
    pub contest: Option<contest::Contest>,
    // and private fields
}
```

* `pub fn new(level: Level) -> Self`
* `pub fn surround(&mut self, still: impl IntoIterator<Item = Thing>, loose: impl IntoIterator<Item = (Pose, Vec<Thing>)>)` - Makes the surroundings solid: `still` never moves, each of `loose` is one thing that can be knocked about. A loose thing's parts are placed around its `Pose`.
* `pub fn prop_moved(&self, i: usize) -> bool` - Whether prop `i` may be somewhere else than where it began.
* `pub fn sight(&self, from: Vec3, to: Vec3) -> f32` - How far a straight look from `from` towards `to` gets before something solid that is not a machine: 1 = all the way.
* `pub fn set_bump(&mut self, bump: bool)` - Whether machines added from now on bump into each other.
* `pub fn spawn_pose(level: &Level, build: &Build, lane: f32) -> Pose` - Where a build starts: centred on the start mat, standing on it, turned by nothing.
* `pub fn add_machine(&mut self, build: Build, lane: f32) -> usize` - Puts a machine on the start mat, `lane` studs to the side. Returns its number.
* `pub fn remove_all_machines(&mut self)`
* `pub fn step(&mut self)` - One tick (1/60 s).
* `pub fn run(&mut self, seconds: f32)` - Runs until `seconds` have passed.
* `pub fn rescue(&mut self, machine: usize)` - Puts a machine back in one piece where it last drove through a checkpoint, or on the mat. The clock runs on.
* `pub fn skip_to(&mut self, machine: usize, check: usize)` - Starts from a checkpoint (1 = the first) instead of from the mat.
* `pub fn receiver_at(&self, machine: usize) -> Option<Vec3>` - Middle of the receiver: what counts as "the machine is here".
* `pub fn body_poses(&self, machine: usize) -> impl Iterator<Item = Pose> + '_`
* `pub fn prop_poses(&self) -> impl Iterator<Item = Pose> + '_`
* `pub fn mover_poses(&self) -> impl Iterator<Item = Pose> + '_`
* `pub fn rope_views(&self, machine: usize) -> impl Iterator<Item = RopeView> + '_`
* `pub fn velocity(&self, machine: usize) -> Vec3` - How fast and which way the receiver is going.
* `pub fn joint_speed(&self, machine: usize, part: PartId, joint: usize) -> f32` - Turning speed of a part's joint (for sounds and tests).
* `pub fn worst_gap(&self, machine: usize) -> (f32, Option<PartId>)` - How far the worst joint of a machine is pulled apart, in studs, and which part it is in. Sliding along a rail does not count. Sound machines stay well under half a stud.
* `pub fn point_on(&self, machine: usize, part: PartId, node: Node, local: Vec3) -> Vec3` - World position of a point given in a part's half.
* `pub fn nudge(&mut self, machine: usize, by: Vec3)` - Dev tools: shove a machine.
* `pub fn teleport(&mut self, machine: usize, by: Vec3)` - Dev tools: carry a machine somewhere, stopped.
* `pub fn is_finite(&self) -> bool`


## `oz_brick::sim::contest`

Games that are not about reaching a flag: laps round a track, gold studs, the hill, sumo and
football. Who started where, who has what, and when it is over.

```rust
pub struct Runner {
    /// Gold studs, seconds on the hill, or goals of the team.
    pub points: f32,
    /// How far round, in steps of the road since the line. Below zero: on the grid.
    pub way: i32,
    /// When this lap began, how long the last one took, and the best.
    pub since: f32,
    pub last: f32,
    pub best: f32,
    pub idle: f32,
    /// Laps: the furthest it has been, and for how long.
    pub lag: f32,
    /// For how long it has been lying on its back or side.
    pub tipped: f32,
    /// When it left the table.
    pub lasted: Option<f32>,
    // and private fields
}
```

One machine's part in it.

```rust
pub struct Contest {
    pub bell: f32,
    /// When it ended.
    pub over: Option<f32>,
    pub runners: Vec<Runner>,
    // and private fields
}
```

```rust
pub const HILL: f32 = 30.0;
```

Seconds on the hill that win at once.

```rust
pub const GOALS: f32 = 5.0;
```

Goals that win at once.

```rust
pub fn team(k: usize) -> usize
```

Which team machine `k` plays for.

