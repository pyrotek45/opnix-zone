# `oz_core`

Generated from the source by `cargo run -p api_docs`; do not edit by hand.

## `oz_core`

`oz_core` - engine-agnostic building blocks for Opnix Zone shooters.

Nothing in here depends on Bevy. Everything is plain data plus pure
functions, so it can be unit-tested headlessly and shared between the
authoritative simulation, the client, and any future tooling.

* [`rng`], [`noise`] - deterministic randomness.
* [`body`] - what creatures are built like.
* [`collide`] - static collision boxes for walls, floors and props.
* [`model`] - block models: every visual asset is a list of painted primitives.
* [`robot`] - the robot with a television for a head.
* [`worldgen`] - procedural maps (heightfield, props, ore, spawn points): co-op
  archipelagos, themed random towns, and fixed maps indoors and out.
* [`arsenal`] - weapons, attachments, mods and the stat pipeline.
* [`content`] - enemy / structure / upgrade definitions and the [`content::Catalog`].
* [`cost`] - what each part of a program costs.
* [`history`] - undo with branches.
* [`kit`] - a ready-made arsenal games can reuse.
* [`economy`] - shared stock and costs.
* [`forge`] - maps players build: the prop catalogue and the map format.
* [`synth`] - procedural sound effects.
* [`letters`] - letters to read, as fonts; [`strokes`] - letters for show; [`ttf`] - font files.
* [`named`] - names for what was a bare number, still one byte in saves.
* [`launcher`] - how a game knows the launcher started it.
* [`legible`] - whether writing can be read on what is behind it.
* [`lighting`] - light behaviours, sky rigs, flares and the light budget.


## `oz_core::arsenal`

Weapons as kits of parts.

A gun is a [`WeaponDef`] - stats, handling, and a [`GunFrame`] describing
its shape - plus a [`WeaponState`] recording what is fitted. Seven slots
(optic, muzzle, barrel, underbarrel, magazine, stock and ammunition) each
change both the numbers ([`resolve`]) and the geometry ([`assemble`]).
Any frame accepts any part its [`GunClass`] allows, so a new gun is one
struct and every attachment already fits it.

```rust
pub const SLOT_COUNT: usize = 7;
```

```rust
pub const SLOTS: [&str; SLOT_COUNT];
```

```rust
pub enum GunClass {
    Pistol,
    Smg,
    Rifle,
    Shotgun,
    Sniper,
    Lmg,
    Launcher,
    /// Tools such as the mining laser; takes no attachments.
    Tool,
}
```

* `pub const fn secondary(self) -> bool` - Goes in a class's secondary slot (a sidearm, or a launcher carried as one); everything else is a primary. A class carries one of each, never two primaries.
* `pub const fn bit(self) -> u16`
* `pub fn name(self) -> &'static str`
* `pub fn kick(self) -> f32` - How hard this kind of gun kicks, on top of the gun's own recoil figure: pistols and SMGs are light (SMGs lightest per round, they fire so many), rifles moderate, LMGs, shotguns and sniper rifles strong.
* `pub fn falloff_floor(self) -> f32` - What is left of a round's punch once it is far past its effective range (see [`falloff`]): buckshot is spent, pistol rounds and SMGs fade, rifles carry, sniper rounds barely notice and blasts do not care.
* `pub fn hip_width(self) -> f32` - How much wider than the listed spread hip fire is. SMGs and pistols are built to be fired from the hip; a shotgun's listed spread *is* its hip pattern (the sights squeeze it); long guns spray.
* `pub fn bloom_weight(self) -> f32` - How much of the movement bloom this kind of gun suffers: run-and-gun guns (shotguns, SMGs, pistols) keep their cone on the move.
* `pub fn lethal_headshot(self) -> bool` - A head hit from this kind of gun kills outright, whatever the range, armour or parts.

```rust
pub fn falloff(class: GunClass, range: f32, distance: f32) -> f32
```

Damage multiplier at `distance` for a round with effective `range`: full damage out to
the range, then easing linearly down to the class's [`GunClass::falloff_floor`] by
three times it.

```rust
pub fn pellet_offset(i: u8, n: u8, spin: f32, jitter: (f32, f32)) -> (f32, f32)
```

Where pellet `i` of `n` goes, as an offset in units of the spread (the pattern's outer
edge is at 1): one down the middle, an inner ring at [`PELLET_INNER`] and an outer ring
at the edge, turned by `spin`. `jitter` (each in -1..1) nudges a pellet's angle and
radius a little so no two shots look printed, but the pattern never opens holes:
aimed centre mass, the middle and the inner ring land together.

```rust
pub const PELLET_INNER: f32 = 0.45;
```

Radius of a shotgun pattern's inner ring, as a fraction of the spread.

```rust
pub const RECOIL_RADIANS: f32 = 0.0062;
```

Aim climb per unit of [`shot_kick`], in radians. The camera's visible kick is drawn from
the same units, so what you see the gun do is what it does to your aim.

```rust
pub const ADS_RECOIL: f32 = 0.78;
```

Aiming down the sights braces the gun against the shoulder.

```rust
pub const MAX_KICK: f32 = 4.5;
```

The hardest single kick any gun can give (in units), so even the heaviest stays usable.

```rust
pub fn shot_kick(class: GunClass, recoil: f32, brace: f32, aiming: bool) -> f32
```

One shot's kick, in recoil units: the gun's recoil after attachments (grips, stocks,
compensators...), times its class, times `brace` (the stance: crouched and prone kick
less), times [`ADS_RECOIL`] when aiming. Multiply by [`RECOIL_RADIANS`] for the aim climb.

```rust
pub const GUNS: u16 = 0x7f;
```

Every class that takes attachments.

```rust
pub const fn only(classes: &[GunClass]) -> u16
```

Bitmask of the listed classes.

```rust
pub const fn except(classes: &[GunClass]) -> u16
```

Every class except the listed ones (tools never take parts).

```rust
pub enum Caliber {
    Pistol,
    Rifle,
    Shell,
    Magnum,
    Rocket,
    Energy,
    None,
}
```

Decides which ammunition a weapon can load.

```rust
pub enum Action {
    Auto,
    Semi,
    /// Fires this many rounds per trigger pull.
    Burst(u8),
    /// Bolt worked by hand after every shot.
    Bolt,
    /// Pump worked by hand after every shot.
    Pump,
}
```

How the trigger and the action behave. Also picks the firing animation.

```rust
pub enum ReloadStyle {
    /// Swap the whole magazine (`reload` is the full time).
    Magazine,
    /// One round at a time (`reload` is per round); firing interrupts it.
    Single,
    /// Open the lid and lay in a belt.
    Belt,
}
```

How the weapon reloads. Also picks the reload animation.

```rust
pub enum FireMode {
    /// Instant ray.
    Hitscan,
    /// Spawns a simulated projectile (rockets, grenades, plasma).
    Projectile { speed: f32, gravity: f32 },
    /// Continuous short-range beam; also the mining tool.
    Beam,
}
```

```rust
pub enum MagShape {
    Box,
    /// Banana magazine that curves towards the muzzle.
    Curved,
    Drum,
    /// Shotgun tube under the barrel.
    Tube,
    /// Ammunition box under the receiver with the belt running into its side.
    Belt,
    /// Energy cell.
    Cell,
    /// Big launcher canister.
    Canister,
    /// Lies flat along the top of the receiver, feeding down (personal defence weapons).
    Top,
    /// A revolving cylinder around the bore, in an open frame.
    Cylinder,
    /// Fixed internal magazine: only a floorplate shows.
    Internal,
}
```

```rust
pub enum StockShape {
    None,
    Fixed,
    Skeleton,
    Heavy,
    /// Triangular polymer stock on a hinge.
    Folding,
    /// A sweeping stock with a hole for the thumb behind the grip.
    Thumbhole,
    /// A classic wooden stock that drops away from the bore line.
    Sloped,
    /// Adjustable stock on a buffer tube.
    Tube,
    /// A solid chassis stock: flat comb, cheek piece and a tall, square butt.
    Precision,
}
```

```rust
pub enum GunLayout {
    Conventional,
    /// Action and magazine behind the grip, in the butt: a full barrel in a short gun.
    Bullpup,
}
```

Where the action sits relative to the trigger.

```rust
pub enum ReceiverShape {
    Box,
    /// Stepped upper with sloped nose and tail, and a wedge handguard.
    Angular,
    /// A tube, like old stamped and machined guns.
    Round,
    /// Tall, with a deep lower and a raked front.
    Slab,
    /// Smooth hump and swept nose.
    Sleek,
}
```

The cross-section and outline of the receiver (and the handguard that follows it).

```rust
pub enum BarrelShape {
    Plain,
    /// Vented cooling jacket.
    Shroud,
    /// Thick barrel with grooves.
    Fluted,
    /// Six barrels round a spindle.
    Rotary,
    /// Twin rails with glowing coils.
    Rails,
    /// Long and thin, ending in a ported brake.
    Brake,
    /// Revolver barrel with a full underlug and top rib.
    Lug,
    /// Two barrels side by side under a flat rib (double-barrel shotguns).
    Twin,
    /// Vented rib along the top and a bead at the muzzle.
    Rib,
}
```

```rust
pub enum GripShape {
    Pistol,
    /// Steeply raked with a rounded butt.
    Raked,
    /// No pistol grip: the stock's wrist runs down from the receiver.
    Wrist,
    /// A wrist with a lever loop under it (moves with the action).
    Lever,
    /// A grip joined to the stock below, leaving a hole for the thumb.
    Thumbhole,
}
```

```rust
pub enum Foregrip {
    None,
    Vertical,
    Angled,
    /// A small hand stop at the front of the handguard.
    Stop,
}
```

Built-in furniture under the barrel; hidden when an underbarrel part is fitted.

```rust
pub struct GunFrame {
    pub body: Paint,
    pub accent: Paint,
    pub furniture: Paint,
    /// Receiver width, height and length in metres (the part ahead of the grip on a bullpup).
    pub width: f32,
    pub height: f32,
    pub receiver: f32,
    /// Barrel length beyond the receiver, and its diameter.
    pub barrel: f32,
    pub bore: f32,
    pub mag: MagShape,
    /// Magazine length multiplier (stick magazines, flush ones).
    pub mag_len: f32,
    pub stock: StockShape,
    pub handguard: bool,
    pub layout: GunLayout,
    pub shape: ReceiverShape,
    pub barrel_shape: BarrelShape,
    pub grip: GripShape,
    pub fore: Foregrip,
    /// A carry handle over the receiver; sights and optics sit on top of it.
    pub carry: bool,
    /// A folded-down bipod near the muzzle.
    pub bipod: bool,
    /// Accessory rails along the handguard.
    pub rails: bool,
}
```

The shape of a gun. Attachments read these numbers to find their mounts.

* `pub const RIFLE: GunFrame` - A plain conventional rifle frame to build others from with struct-update syntax.

```rust
pub struct WeaponDef {
    pub name: &'static str,
    pub blurb: &'static str,
    pub price: Cost,
    pub class: GunClass,
    pub caliber: Caliber,
    pub action: Action,
    pub reload_style: ReloadStyle,
    pub mag: u16,
    /// Reserve ammo granted on purchase. Ignored when `infinite_reserve`.
    pub reserve: u16,
    pub infinite_reserve: bool,
    /// Credits for one refill pack of `mag * 2` rounds.
    pub ammo_price: u32,
    pub damage: f32,
    /// Seconds between shots (between rounds inside a burst).
    pub interval: f32,
    pub reload: f32,
    pub pellets: u8,
    /// Hip-fire cone half-angle in radians.
    pub spread: f32,
    /// Spread multiplier while aiming down sights.
    pub ads_spread: f32,
    pub range: f32,
    pub splash: f32,
    pub recoil: f32,
    pub mode: FireMode,
    pub ads_fov: f32,
    /// Ore units per second when aimed at a deposit. 0 = cannot mine.
    pub mining: f32,
    /// What it sounds like.
    pub sound: Voice,
    /// Shape for modular guns. `None` uses `model` as-is (tools, oddities).
    pub frame: Option<GunFrame>,
    /// Parts fitted when the weapon is first acquired (e.g. a sniper's scope).
    pub defaults: [u8; SLOT_COUNT],
    pub model: BlockModel,
    /// Muzzle distance for frameless weapons.
    pub length: f32,
    /// Bare weight in kilograms; attachments add to it (see [`carried_weight`]).
    pub weight: f32,
    pub warhead: Warhead,
}
```

* `pub fn shoulder_fired(&self) -> bool` - A rocket tube: carried and fired from on top of the shoulder (a grenade launcher's lobbed rounds are fired from the hip like a rifle).
* `pub fn auto(&self) -> bool`
* `pub fn accepts(&self, classes: u16) -> bool` - Does this attachment (or ammo) fit this gun?

```rust
pub enum Warhead {
    Plain,
    /// A shaped charge: armour comes apart.
    Shaped,
    /// Follows aircraft, once it has a lock on one.
    Seeker,
}
```

What a launcher sends off.

```rust
pub struct ZoomStep {
    pub power: u8,
    pub fov: f32,
}
```

One selectable magnification and its configured field of view.

```rust
pub enum Bracing {
    None,
    Bipod,
    GripPod,
}
```

The sort of rest an attachment can use.

```rust
pub enum BraceSupport {
    None,
    Crouched,
    Firm,
}
```

The rest available to an operator who is holding aim and staying still.

```rust
pub struct StatMods {
    pub damage: f32,
    pub capacity: f32,
    pub reload: f32,
    pub recoil: f32,
    /// Spread in every stance.
    pub spread: f32,
    /// Extra spread multiplier for hip fire only.
    pub hipfire: f32,
    pub range: f32,
    pub fov: f32,
    /// Aim-down-sights and swap speed.
    pub handling: f32,
    /// Kilograms the part adds to the gun (negative when it replaces something heavier).
    pub weight: f32,
    /// Hides the shooter from enemy radar and muffles the report.
    pub quiet: bool,
    /// Visible muzzle flash size as a percentage of the bare muzzle.
    pub muzzle_flash: u8,
    pub scope: Glass,
    /// First entry is the optic's default power.
    pub zoom_steps: &'static [ZoomStep],
    pub bracing: Bracing,
}
```

What one attachment does. Multipliers default to 1; `fov` overrides when non-zero.

* `pub const NONE: StatMods`

```rust
pub struct Attachment {
    pub name: &'static str,
    pub blurb: &'static str,
    pub cost: u32,
    pub mods: StatMods,
    /// Classes that accept it (see [`only`] / [`except`]).
    pub classes: u16,
}
```

```rust
pub type AttachmentTable = Vec<Vec<Attachment>>;
```

`table[slot][variant]` for the six hardware slots; variant 0 is always the standard part.

```rust
pub struct AmmoDef {
    pub name: &'static str,
    pub blurb: &'static str,
    pub cost: u32,
    pub damage: f32,
    pub range: f32,
    pub spread: f32,
    pub splash: f32,
    /// Overrides the pellet count (slugs).
    pub pellets: Option<u8>,
    /// Punches through one thin wall at reduced damage.
    pub pierce: bool,
    /// Burn damage per second for a few seconds.
    pub burn: f32,
    pub tracer: Paint,
}
```

A kind of ammunition. Picked per weapon from its caliber's list.

```rust
pub fn ammo_for(caliber: Caliber) -> &'static [AmmoDef]
```

Ammunition a caliber can load. Index 0 is the default.

```rust
pub fn options(
    def: &WeaponDef,
    table: &AttachmentTable,
    slot: usize,
) -> Vec<(usize, &'static str, &'static str, u32)>
```

A slot's options for one weapon: (variant index, name, blurb, cost), only those that fit.

```rust
pub fn part_cost(
    def: &WeaponDef,
    table: &AttachmentTable,
    slot: usize,
    variant: usize,
) -> Option<u32>
```

Price of a part, and whether it fits at all.

```rust
pub enum ModKind {
    Arc,
    Frost,
    Venom,
    Scavenger,
    Repair,
    Heavy,
    Split,
    Capacitor,
    /// Rounds set husks alight.
    Blaze,
    /// A bigger magazine.
    Drum,
    /// Faster reloads.
    Quickdraw,
}
```

* `pub const ALL: [ModKind; 11]`
* `pub fn name(self) -> &'static str`
* `pub fn blurb(self) -> &'static str`
* `pub fn paint(self) -> Paint`
* `pub fn cost(self, level: u8) -> Cost` - Price of installing (level 0 -> 1) or upgrading to `level + 1`.

```rust
pub const MOD_SLOTS: usize = 3;
```

```rust
pub const MOD_MAX_LEVEL: u8 = 3;
```

```rust
pub struct WeaponState {
    pub owned: bool,
    pub ammo: u16,
    pub reserve: u16,
    /// Fitted variant per slot.
    pub equipped: [u8; SLOT_COUNT],
    /// Bitmask of purchased variants per slot (the standard part is always owned).
    pub purchased: [u16; SLOT_COUNT],
    pub mods: [Option<(ModKind, u8)>; MOD_SLOTS],
    pub progression: Option<crate::weapon_progression::WeaponProgression>,
    /// The horde's Hair Trigger: works as if it had at least two levels of capacitor and one of
    /// heavy, whatever its mod slots hold.
    pub hair: bool,
}
```

What one player owns and has fitted on one weapon.

* `pub fn fresh(def: &WeaponDef) -> Self` - A not-yet-owned weapon with its default parts fitted.
* `pub fn has_part(&self, slot: usize, variant: usize) -> bool`
* `pub fn mod_level(&self, kind: ModKind) -> u8`
* `pub fn add_mod(&mut self, kind: ModKind) -> bool` - Installs or upgrades a mod. Fails when maxed or when all slots hold other mods.

```rust
pub struct Resolved {
    pub damage: f32,
    pub pellets: u8,
    pub mag: u16,
    pub interval: f32,
    pub reload: f32,
    pub recoil: f32,
    /// Hip-fire spread.
    pub spread: f32,
    /// Spread multiplier while aiming.
    pub ads_spread: f32,
    pub range: f32,
    pub splash: f32,
    pub ads_fov: f32,
    /// Grip to muzzle, in metres.
    pub length: f32,
    /// Height of the sight line above the grip, for lining up aim-down-sights.
    pub sight: f32,
    pub handling: f32,
    /// Kilograms, with the fitted parts.
    pub weight: f32,
    pub quiet: bool,
    pub muzzle_flash: u8,
    pub scope: Glass,
    pub zoom_steps: &'static [ZoomStep],
    pub pierce: bool,
    pub burn: f32,
    pub tracer: Paint,
    /// Fraction of damage chained to a second target.
    pub arc: f32,
    /// Seconds of slow applied per hit.
    pub frost: f32,
    /// Damage per second of poison applied per hit.
    pub venom: f32,
    /// Bonus credits per hit.
    pub scavenge: f32,
    /// Objective repair per hit.
    pub repair: f32,
    pub bracing: Bracing,
}
```

Final numbers for one weapon after attachments, ammunition and mods.

* `pub fn brace_bonus(&self, support: BraceSupport) -> Option<(f32, f32)>`
* `pub fn with_support(mut self, support: BraceSupport) -> Self`
* `pub fn zoom_at(&self, step: u8) -> Option<ZoomStep>`
* `pub fn ads_fov_at(&self, step: u8) -> f32`

```rust
pub fn resolve(
    def: &WeaponDef,
    state: &WeaponState,
    table: &AttachmentTable,
) -> Resolved
```

```rust
pub const LOAD_REFERENCE: f32 = 5.5;
```

Kilograms a soldier carries at the normal pace: a rifle, a sidearm and a couple of grenades.

```rust
pub const LOAD_PER_KG: f32 = 0.025;
```

Pace lost (or gained) per kilogram away from [`LOAD_REFERENCE`].

```rust
pub const LOAD_FASTEST: f32 = 1.05;
```

The pace limits: a pistol and knives at the top, a rotary cannon at the bottom.

```rust
pub const LOAD_SLOWEST: f32 = 0.78;
```

```rust
pub fn load_speed(kg: f32) -> f32
```

Movement speed multiplier for carrying `kg` (walk, sprint and aim alike).

```rust
pub fn carried_weight(
    def: &WeaponDef,
    equipped: &[u8; SLOT_COUNT],
    table: &AttachmentTable,
) -> f32
```

Kilograms of one gun with these parts fitted.

```rust
pub fn standard_attachments() -> AttachmentTable
```

The shared attachment catalogue. Works for every framed gun. New parts go at the
end of their slot so saved classes keep their picks.

```rust
pub fn stretch(class: GunClass) -> f32
```

How much longer than their frames say guns are drawn ahead of the grip (receiver and
barrel; the stock stays put): seen from behind, a long gun should reach well out in
front of the shooter, not look stubby against its own stock.

```rust
pub fn muzzle_distance(def: &WeaponDef, equipped: &[u8; SLOT_COUNT]) -> f32
```

Grip to muzzle, including any muzzle device.

```rust
pub fn sight_height(def: &WeaponDef, equipped: &[u8; SLOT_COUNT]) -> f32
```

Height of the sight line above the grip.

```rust
pub struct SightLine {
    /// Where the eye looks from: the top of the rear notch, or the back end of the optic, on its axis.
    pub rear: Vec3,
    /// What sits on the target: the tip of the front post, the red dot, or the centre of the lens.
    pub aim: Vec3,
    /// An optic (true) or iron sights.
    pub optic: bool,
}
```

A gun's sight picture in its model space (+Y up, -Z forward, origin at the grip).

* `pub fn dir(&self) -> Vec3` - The direction the sights look along (unit length).

```rust
pub fn sight_line(def: &WeaponDef, equipped: &[u8; SLOT_COUNT]) -> SightLine
```

The sight line of the gun as [`assemble`] builds it with these parts: the rear notch and
front post with iron sights, or the fitted optic's aim mark and axis.

```rust
pub struct GripPlace {
    pub at: Vec3,
    pub rake: f32,
    pub half: glam::Vec2,
    pub trigger: Vec3,
}
```

Where a gun is gripped: the middle of the grip, how it is raked (degrees about X), half of how wide and
how deep it is, and the trigger blade. Must match what [`assemble`] builds; a test checks it does.

```rust
pub fn grip_place(def: &WeaponDef) -> GripPlace
```

The grip of the gun as [`assemble`] builds it.

```rust
pub fn post_grip(
    def: &WeaponDef,
    equipped: &[u8; SLOT_COUNT],
) -> Option<(Vec3, glam::Vec2)>
```

The post a left hand closes round, if one stands out under the barrel: its middle, and half its width and depth.

```rust
pub const fn back() -> f32
```

Where the receiver ends and the stock begins, along any gun.

```rust
pub fn front(def: &WeaponDef) -> f32
```

Where the receiver ends and the barrel begins, along the gun.

```rust
pub fn assemble(def: &WeaponDef, equipped: &[u8; SLOT_COUNT]) -> BlockModel
```

Builds the gun as a block model, fitted with its parts. Magazines are
tagged [`Anim::Mag`] and moving actions [`Anim::Slide`] so viewmodels can
animate them separately. Energy weapons (see [`energy_dressing`]) wear coils, cells
and an emitter on top.

```rust
pub fn assemble_enhanced(
    def: &WeaponDef,
    equipped: &[u8; SLOT_COUNT],
    appearance: u8,
) -> BlockModel
```

Fits the small visual pieces that indicate a weapon's Horde enhancement tier.

```rust
pub fn mod_dressing(
    model: BlockModel,
    def: &WeaponDef,
    equipped: &[u8; SLOT_COUNT],
    mods: &[Option<(ModKind, u8)>; MOD_SLOTS],
) -> BlockModel
```

Every installed mod's hardware on the gun, more of it at each level, so a modded gun
looks it: coils round the barrel (arc), frost fins (frost), venom canisters, scrap
magnets at the muzzle (scavenger), red armour plates and a shroud (heavy), a split muzzle
(split), capacitor cells on the receiver (capacitor), a repair cross (repair).


## `oz_core::arsenal::slot`

Slot indices.

```rust
pub const OPTIC: usize = 0;
```

```rust
pub const MUZZLE: usize = 1;
```

```rust
pub const BARREL: usize = 2;
```

```rust
pub const UNDER: usize = 3;
```

```rust
pub const MAGAZINE: usize = 4;
```

```rust
pub const STOCK: usize = 5;
```

```rust
pub const AMMO: usize = 6;
```


## `oz_core::body`

What a creature is built like. The rules may ask (how tall is it, can it be tripped), and
`oz_engine::skeleton` gives each of them bones.

```rust
pub enum Body {
    /// Two arms, two legs, a head: everything that used to be somebody.
    Man,
    /// Long and thin, robed: no legs to be seen.
    Robe,
    /// On four legs.
    Beast,
    /// Two wings and a hanging body.
    Moth,
    /// A drifting light, with trailing arms if it is given any.
    Wisp,
    /// Broad, on many small legs, with a shell.
    Crab,
    /// On four long legs, taller than a man.
    Stag,
    /// A box with a lid for a head, a tongue, and feet.
    Chest,
    /// Nothing much: a shape cut out of the dark.
    Hole,
    /// As `Man`, half the size.
    Child,
}
```

The shapes creatures are built on.

* `pub fn upright(self) -> bool` - Goes on two legs, or would.
* `pub fn four_legged(self) -> bool`


## `oz_core::collide`

Static collision: every wall, floor, stair and prop as an axis-aligned box,
bucketed in a coarse grid so movement, line-of-sight and bullets only test
the handful of boxes near them.

```rust
pub const STEP: f32 = 0.45;
```

How high a walker can step up without jumping (stairs, kerbs, low rubble).

```rust
pub struct Aabb {
    pub center: Vec3,
    pub half: Vec3,
    pub yaw: f32,
}
```

A box, upright, turned `yaw` radians about the vertical (0 for almost everything: walls
and furniture on a street grid). `half` is along its own sides.

* `pub fn new(center: Vec3, half: Vec3) -> Self`
* `pub fn span(a: Vec3, b: Vec3) -> Self` - From two opposite corners, in any order.
* `pub fn turned(self, yaw: f32) -> Self` - The same box turned by `yaw` about its own middle.
* `pub fn reach(&self) -> Vec3` - Half its extent along the world's axes.
* `pub fn closest(&self, p: Vec3) -> Vec3` - The point of the box nearest `p`.
* `pub fn min(&self) -> Vec3`
* `pub fn max(&self) -> Vec3`
* `pub fn top(&self) -> f32`
* `pub fn bottom(&self) -> f32`
* `pub fn local(&self, x: f32, z: f32) -> Vec2` - (x, z) in the box's own frame, from its middle.
* `pub fn face_normal(&self, contact: Vec3) -> Vec3` - Outward normal of the face at a ray's contact point.
* `pub fn touches(&self, x: f32, z: f32, radius: f32) -> bool` - Does the footprint (XZ) come within `radius` of a point?
* `pub fn side_normal(&self, x: f32, z: f32) -> Vec2` - Which way out of the footprint is nearest from (x, z): the normal of the side there.
* `pub fn ray(&self, origin: Vec3, dir: Vec3, max: f32) -> Option<(f32, f32)>` - Ray entry and exit distances, if the ray hits within `max`.
* `pub fn overlaps(&self, other: &Aabb) -> bool` - Do two boxes overlap? (Exact for turned ones too.)

```rust
pub fn turned(v: Vec2, yaw: f32) -> Vec2
```

`(x, z)` turned by `yaw` the way a body turned by it is (as `Quat::from_rotation_y`).

```rust
pub struct Ramp {
    pub min: Vec2,
    pub max: Vec2,
    pub bottom: f32,
    pub top: f32,
    /// Each plane as (dh/dx, dh/dz, height at x = z = 0).
    pub planes: Vec<Vec3>,
    /// How far the whole of it (`min`, `max` and the planes as given) is turned about the middle
    /// of its footprint, as [`Aabb::yaw`].
    pub yaw: f32,
}
```

A smooth walkable slope over a rectangular footprint: a pitched roof, walked as drawn
rather than as the stair steps under it that carry its other collision. Its surface is
the lowest of its planes, capped at `top`. Boxes it covers (tops from `bottom` up to
`top`, inside the footprint) are no longer stood on: their corners would poke through.

* `pub fn height(&self, x: f32, z: f32) -> f32` - Surface height at (x, z), taken at the nearest point of the footprint.
* `pub fn touches(&self, x: f32, z: f32, radius: f32) -> bool` - Does the footprint come within `radius` of (x, z)?

```rust
pub struct StaticWorld { /* private fields */ }
```

* `pub fn new(half_extent: f32) -> Self`
* `pub fn len(&self) -> usize`
* `pub fn is_empty(&self) -> bool`
* `pub fn boxes(&self) -> &[Aabb]`
* `pub fn add(&mut self, aabb: Aabb)`
* `pub fn add_surface(&mut self, aabb: Aabb, material: Material)`
* `pub fn truncate(&mut self, len: usize)` - Takes away every box from number `len` on: what was put up since (field works, say).
* `pub fn add_ramp(&mut self, ramp: Ramp)` - Adds a smooth slope to stand on (see [`Ramp`]), after the boxes it covers. A map has a few dozen at most, so they are not bucketed.
* `pub fn near(&self, x: f32, z: f32, radius: f32, mut visit: impl FnMut(usize, &Aabb))` - Visits boxes whose cells overlap the circle (x, z, radius). A box may be visited more than once.
* `pub fn blocked(&self, x: f32, z: f32, feet: f32, height: f32, radius: f32) -> bool` - Would a body (feet height, `height` tall, `radius` wide) overlap a box it cannot step onto?
* `pub fn slide(&self, at: Vec2, step: Vec2, feet: f32, height: f32, radius: f32, others: &[Aabb]) -> Option<Vec2>` - A step (x, z) of a body that a wall standing at an angle is in the way of, turned to run along that wall. `None` when only square walls are near: those are slid along by moving one axis at a time.
* `pub fn support(&self, x: f32, z: f32, feet: f32) -> f32` - Highest walkable top under (x, z) that is no more than a step above `feet`.
* `pub fn support_within(&self, x: f32, z: f32, feet: f32, radius: f32) -> f32` - Like [`Self::support`], for a body `radius` wide: a robot whose body is over the edge of a ledge stands on it rather than sliding down into it. A ramp counts only under the body's centre, so a body on a slope stands on the slope, not up on its uphill side or on a neighbouring wing's roof edge. With the centre off every ramp, one still under the body holds it up like any other ledge: half over a gable end, it does not drop down beside the wall.
* `pub fn roof_over(&self, x: f32, z: f32, feet: f32) -> Option<f32>` - If a body with its feet here is inside a pitched roof (in the steps under its slope, which hold nobody up), the height of the slope over it.
* `pub fn tops_at(&self, x: f32, z: f32) -> Vec<f32>` - Tops of every box under (x, z): the surfaces something could stand on there.
* `pub fn overlaps(&self, center: Vec3, half: Vec3, except: Option<Vec3>) -> bool` - Does any box intersect this volume? `except` skips boxes centred within 0.6 m of a point.
* `pub fn aabb(&self, index: usize) -> Option<&Aabb>` - A box by index (as returned by [`StaticWorld::raycast`]).
* `pub fn material(&self, index: usize) -> Option<Material>`
* `pub fn raycast(&self, origin: Vec3, dir: Vec3, max: f32) -> Option<(f32, usize)>` - First box along a ray: (distance, box index).
* `pub fn raycast_except(&self, origin: Vec3, dir: Vec3, max: f32, excluded: Option<usize>) -> Option<(f32, usize)>`
* `pub fn thickness(&self, index: usize, origin: Vec3, dir: Vec3) -> f32` - How far the ray travels inside box `index` (for bullets punching through thin walls).


## `oz_core::content`

Content definitions and the [`Catalog`] that a game hands to the engine.

The engine crates never hard-code a weapon, enemy or building. A game
builds a `Catalog` and both the simulation and the client read from it.

```rust
pub enum Brain {
    /// Walks up and hits things.
    Melee,
    /// Keeps its distance and lobs projectiles.
    Ranged { range: f32, shot_speed: f32 },
    /// Hovers at `altitude` and strafes.
    Flyer { altitude: f32, range: f32, shot_speed: f32 },
}
```

How an enemy fights.

```rust
pub enum Prefers {
    Objective,
    Players,
    Structures,
}
```

What an enemy goes for first.

```rust
pub struct EnemyDef {
    pub name: &'static str,
    pub hp: f32,
    pub speed: f32,
    /// Hit sphere radius; its centre sits `radius` above the feet.
    pub radius: f32,
    pub damage: f32,
    pub attack_interval: f32,
    pub reward: u32,
    /// Spawn budget cost; also gates how early the enemy can appear.
    pub threat: u32,
    pub first_wave: u32,
    pub brain: Brain,
    pub prefers: Prefers,
    pub boss: bool,
    pub gibs: Paint,
    pub model: BlockModel,
}
```

```rust
pub enum StructureKind {
    Turret { range: f32, damage: f32, interval: f32 },
    /// Extracts ore per second from the deposit it is built on.
    Drill { rate: f32 },
    Wall,
}
```

```rust
pub struct StructureDef {
    pub name: &'static str,
    pub blurb: &'static str,
    pub cost: Cost,
    pub hp: f32,
    /// Collision half-extents.
    pub half: Vec3,
    pub kind: StructureKind,
    pub model: BlockModel,
}
```

```rust
pub enum UpgradeEffect {
    DrillRate,
    MiningPower,
    ObjectiveHull,
    TurretDamage,
    PlayerArmor,
}
```

```rust
pub struct UpgradeDef {
    pub name: &'static str,
    pub blurb: &'static str,
    pub cost: Cost,
    pub max_level: u8,
    pub effect: UpgradeEffect,
    /// Added to the effect's multiplier for every level.
    pub per_level: f32,
}
```

```rust
pub enum StationPage {
    Weapons,
    Attachments,
    Mods,
    Build,
    Upgrades,
    Mission,
}
```

One tab in a station window. The client knows how to draw each kind from the catalog.

* `pub fn title(self) -> &'static str`

```rust
pub struct StationDef {
    pub name: &'static str,
    pub blurb: &'static str,
    pub accent: Paint,
    pub pages: Vec<StationPage>,
    pub model: BlockModel,
}
```

A walk-up terminal: stand next to it, press interact, a window opens.

```rust
pub struct ModeAction {
    pub name: &'static str,
    pub blurb: &'static str,
    pub cost: Cost,
}
```

A mode-specific button on a station's mission page (e.g. "call nightfall").
Sent to the authority as `PlayerCommand::Mode(index)`; the mode's director applies it.

```rust
pub enum ShotLook {
    Rocket = 0,
    Acid = 1,
    Bolt = 2,
    /// Thrown fragmentation grenade.
    Grenade = 3,
    Knife = 4,
    /// Smoke canister.
    Canister = 5,
    /// A placed proximity mine.
    Mine = 6,
    /// A killstreak attack drone.
    Drone = 7,
    /// The airstrike jet.
    Jet = 8,
    /// The recon UAV: a radar plane circling the map.
    RadarPlane = 9,
    /// A bomb falling from the jet.
    Bomb = 10,
    /// An artillery shell coming down.
    Shell = 11,
    /// A killstreak sentry gun on its tripod.
    Sentry = 12,
    FlashCanister = 13,
    /// A shaped charge: made for armour.
    Warhead = 14,
    /// A missile that follows aircraft.
    Missile = 15,
    /// A killstreak attack helicopter.
    Heli = 16,
    /// The stealth bomber: a black flying wing.
    Bomber = 17,
}
```

Visual flavour of a simulated projectile.

* `pub fn from_index(i: u8) -> Self`
* `pub fn paint(self) -> Paint`
* `pub fn against_vehicle(self, aloft: bool) -> f32` - How much more (or less) it does to a vehicle than to anything else.
* `pub fn is_air(self) -> bool` - Killstreak aircraft and what they drop: drawn as full models, not a dart.
* `pub fn scale(self) -> [f32; 3]` - Size of the projectile's mesh.
* `pub fn is_grenade(self) -> bool`

```rust
pub enum PerkEffect {
    /// Movement speed multiplier.
    Speed(f32),
    /// Extra maximum health.
    Health(f32),
    /// Reload time multiplier.
    Reload(f32),
    /// Spread multiplier.
    Spread(f32),
    /// Kills refill a magazine's worth of reserve ammo.
    Scavenger,
    /// Never shows on enemy radar, even when firing loud.
    Ghost,
    /// Explosive damage multiplier.
    FlakJacket(f32),
    /// Aim-down-sights and swap speed multiplier.
    Handling(f32),
    /// Hip-fire spread multiplier.
    Hipfire(f32),
    /// Footsteps barely carry: other players hear them faintly, bots hardly at all.
    Quiet,
    /// This many extra pieces of gear every life.
    ExtraGear(u8),
    /// Health comes back sooner and faster: the regeneration rate multiplier (the wait shrinks by it too).
    Regen(f32),
    /// Every killstreak needs one kill fewer.
    Hardline,
    /// Enemies on their feet within [`TRACKER_RANGE`] show on your radar (unless they move silently).
    Tracker,
    /// Vaults and ladder climbs this much faster.
    Climber(f32),
    /// Once a life a killing blow puts you down instead: crawl, fight on with your sidearm
    /// while your systems fail, and get back up if a teammate reaches you in time.
    SecondChance,
    /// A kill gives this much health back at once.
    KillHeal(f32),
    /// Head hits do this much more.
    Headhunter(f32),
    /// Magazines hold this many times more (not launchers or doubles: see [`PerkEffect::magazine`]).
    Magazine(f32),
    /// The gun kicks this much less (a multiplier).
    Recoil(f32),
    /// Sentries, drones, attack helicopters and drone swarms do not see you.
    ColdBlooded,
    /// Rockets, grenades and mines do this much more damage.
    Demolition(f32),
    /// Drops a live grenade when killed.
    Martyr,
    /// Sentries last twice as long, field works go up twice as fast, friendly vehicles near you mend.
    Engineer,
}
```

A passive bonus chosen with a loadout.

* `pub fn magazine(self, mag: u16) -> u16` - Rounds a magazine of `mag` holds with this perk.
* `pub fn weight(self) -> f32` - Kilograms the perk adds to the load: armour plates are heavy.

```rust
pub const TRACKER_RANGE: f32 = 30.0;
```

How far [`PerkEffect::Tracker`] hears enemies coming.

```rust
pub struct PerkDef {
    pub name: &'static str,
    pub blurb: &'static str,
    pub effect: PerkEffect,
}
```

```rust
pub enum GearKind {
    /// Thrown explosive.
    Frag { damage: f32, radius: f32 },
    /// Instant self-heal.
    Stim { heal: f32 },
    /// Thrown canister: a cloud that blocks sight for a while.
    Smoke { radius: f32, seconds: f32 },
    /// Thrown stun: blinds and deafens anyone facing it.
    Flash { radius: f32, seconds: f32 },
    /// Thrown proximity mine: arms, then blows when an enemy comes close.
    Mine { damage: f32, radius: f32 },
    /// Thrown blade: fast, silent, lethal on a direct hit.
    Knife { damage: f32 },
    /// Refills reserves for you and teammates close by.
    Ammo { radius: f32 },
}
```

Throwable or usable equipment chosen with a loadout.

* `pub fn thrown(&self) -> bool` - Thrown gear flies as a projectile; the rest takes effect at once.

```rust
pub struct GearDef {
    pub name: &'static str,
    pub blurb: &'static str,
    pub kind: GearKind,
    /// Uses per life.
    pub count: u8,
    /// Kilograms per item carried.
    pub weight: f32,
}
```

```rust
pub struct Catalog {
    pub weapons: Vec<WeaponDef>,
    pub attachments: AttachmentTable,
    pub mods: Vec<ModKind>,
    pub enemies: Vec<EnemyDef>,
    pub structures: Vec<StructureDef>,
    pub upgrades: Vec<UpgradeDef>,
    pub stations: Vec<StationDef>,
    pub mode_actions: Vec<ModeAction>,
    pub perks: Vec<PerkDef>,
    pub gear: Vec<GearDef>,
    /// Model shown for the objective / beacon core.
    pub objective_model: BlockModel,
    /// Horde: the map's wonder weapon (catalog index), built from parts found about the map.
    pub wonder: Option<usize>,
}
```

* `pub fn load(&self, guns: &[(usize, [u8; SLOT_COUNT])], perk: u8, gear: u8, gear_count: u8) -> f32` - Kilograms carried: guns (catalog index and fitted parts), the perk's armour and `gear_count` pieces of gear. Feeds [`crate::arsenal::load_speed`].
* `pub fn bonus(&self, levels: &[u8], effect: UpgradeEffect) -> f32` - Multiplier for an effect given the team's upgrade levels: `1 + sum(level * per_level)`.


## `oz_core::cost`

What each part of a program costs, for whoever makes it quicker: name a part with [`part`], begin with
[`watch`], and [`take`] what was spent. As long as nobody watches, a part costs next to nothing.

Time is that of the processor, for the thread that asks, where the system tells it (Linux): what else
the computer is doing does not count. Elsewhere it is the wall clock's.

```rust
pub fn watch(on: bool)
```

From now on parts are counted, or no longer.

```rust
pub fn is_watched() -> bool
```

Whether anybody counts.

```rust
pub fn thread_ms() -> f64
```

Milliseconds this thread has had of a processor so far.

```rust
pub fn thread_ms() -> f64
```

Milliseconds since the first time this was asked.

```rust
pub struct Part(Option<(&'static str, f64)>);
```

A part of the work that goes on until this is dropped.

```rust
pub fn part(name: &'static str) -> Part
```

Begins a part. Parts may be in one another: each has all that happened in it.

```rust
pub fn add(name: &'static str, ms: f64)
```

Counts so many milliseconds for a part of this thread's.

```rust
pub fn count(what: &'static str, many: u64)
```

Counts work instead of time: so much more of something this thread did. A busy machine does not change it, and so a
test can say how much of it there may be.

```rust
pub fn counted() -> Vec<(&'static str, u64)>
```

What this thread counted since the last time, and forgets it.

```rust
pub fn take() -> Vec<(&'static str, f64)>
```

What this thread spent on each part since the last time, and forgets it.

```rust
pub struct Ledger { /* private fields */ }
```

Many pictures, and what each part took of them.

* `pub fn picture(&mut self, whole: f64, parts: Vec<(&'static str, f64)>)` - Writes down one picture: how long all of it took, and its parts.
* `pub fn whole(&self) -> Sum` - All pictures together.
* `pub fn over(&self, ms: f64) -> usize` - How many took longer than this.
* `pub fn parts(&self) -> Vec<(&'static str, Sum)>` - Each part, the dearest first.
* `pub fn worst(&self, many: usize) -> Vec<(usize, f64, Vec<(&'static str, f64)>)>` - The worst pictures: which, how long, and what took most of it.

```rust
pub struct Sum {
    pub mean: f64,
    /// One in a hundred is worse than this.
    pub p99: f64,
    pub worst: f64,
}
```

What so many readings come to, in milliseconds.

* `pub fn of(all: impl Iterator<Item = f64>) -> Self`


## `oz_core::economy`

Shared team stock and prices.

```rust
pub enum Ore {
    Iron = 0,
    Copper = 1,
    Aether = 2,
}
```

Ore types. Indexes into [`Stock::ore`] and [`Cost::ore`].

* `pub const ALL: [Ore; 3]`
* `pub fn name(self) -> &'static str`
* `pub fn from_index(i: u8) -> Ore`

```rust
pub struct Cost {
    pub credits: u32,
    pub ore: [u32; 3],
}
```

* `pub const FREE: Cost`
* `pub const fn credits(credits: u32) -> Self`
* `pub const fn new(credits: u32, iron: u32, copper: u32, aether: u32) -> Self`
* `pub fn scaled(self, level: u32) -> Self` - Price after `level` previous purchases: +60% per level.
* `pub fn label(&self) -> String` - Short label such as `$120 · 20 IRON`.

```rust
pub struct Stock {
    pub credits: u32,
    pub ore: [u32; 3],
}
```

What the team owns. Shared between all players in co-op modes.

* `pub fn can_afford(&self, cost: &Cost) -> bool`
* `pub fn pay(&mut self, cost: &Cost) -> bool` - Deducts `cost` if affordable. Returns whether the purchase happened.
* `pub fn add_ore(&mut self, ore: Ore, amount: u32)`


## `oz_core::flush`

Faces that lie in one plane. Two overlapping faces of different paint at the same depth
flicker against each other as the camera moves (z-fighting): neither is in front.
[`fights`] finds every such pair in a set of parts, and [`separate`] settles them, by
growing the smaller piece (the plate on the casing, the cap on the barrel, the trim on
the wall) just far enough that it is drawn in front.

Everything drawn goes through here: guns, robots and props when they are baked, and a
map's blocks, dressing and props together before they are merged into tiles.

```rust
pub const MODEL_GAP: f32 = 0.0004;
```

How far apart faces of a hand-held model are kept (metres): enough for the depth buffer
at arm's length and across a street, too little to see.

```rust
pub const WORLD_GAP: f32 = 0.0012;
```

The same for a map, seen from much further away.

```rust
pub fn fights(parts: &[Part], gap: f32) -> Vec<(usize, usize)>
```

Every pair of parts with faces that would flicker against each other.

```rust
pub fn separate(parts: &mut [Part], gap: f32)
```

Moves faces that share a plane `gap` apart: the smaller of the two comes forward.

```rust
pub fn settled(model: &BlockModel) -> Vec<Part>
```

A model ready to be drawn: no two faces of different paint in one plane.


## `oz_core::forge`

Maps players build themselves: a catalogue of props ([`props`]), a map as a base world
with a list of placed objects ([`ForgeMap`]), and how those objects collide and are drawn.

Everything about an object is small whole numbers, so a map is cheap to send, compares
exactly and is the same on every machine. An object turns in steps of 15 degrees; what it
collides with stays axis-aligned boxes like the rest of the world (see [`crate::collide`]):
at quarter turns they are exact, in between a box is cut into thin slices that follow it.

```rust
pub const MAX_OBJECTS: usize = 1500;
```

Most objects one map holds.

```rust
pub const BUDGET: u32 = 6000;
```

What a map may spend on objects (see [`Prop::cost`]).

```rust
pub const UNIT: f32 = 0.05;
```

Positions are whole steps of this many metres.

```rust
pub const TURNS: u8 = 24;
```

Turns in a full circle.

```rust
pub const QUARTER: u8 = TURNS / 4;
```

A quarter turn, in turns.

```rust
pub const CEILING: f32 = 70.0;
```

How high above the sea things may be built.

```rust
pub const SIZES: [f32; 9] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0, 4.0];
```

The sizes an object comes in.

```rust
pub const FULL_SIZE: u8 = 3;
```

The index of full size in [`SIZES`].

```rust
pub const CHANNELS: u8 = 10;
```

Channels teleporters pair up on, and the most checkpoints in a race.

```rust
pub const NAME_MAX: usize = 20;
```

Longest map name.

```rust
pub const NEUTRAL: u8 = 2;
```

The team of an object that belongs to nobody.

```rust
pub const TIMERS: [f32; 8] = [10.0, 20.0, 30.0, 45.0, 60.0, 90.0, 120.0, 0.0];
```

Seconds before a pad gives again, by its timer setting; 0 = once a round.

```rust
pub const POWERS: [f32; 6] = [0.6, 0.8, 1.0, 1.25, 1.6, 2.0];
```

How strong a jump pad, cannon or lift is, by its power setting.

```rust
pub enum Category {
    Blocks,
    Floors,
    Walls,
    Cover,
    Nature,
    /// What grows and lies low.
    Undergrowth,
    Industry,
    Town,
    Alien,
    Lights,
    Vehicles,
    Gameplay,
}
```

The menu's shelves.

* `pub const ALL: [Category; 12]`
* `pub fn title(self) -> &'static str`

```rust
pub enum Role {
    Scenery,
    /// Where a team starts and comes back (a neutral one is for anybody).
    Spawn,
    /// Where a team's flag stands and is brought home to.
    Flag,
    /// Ground to hold.
    Hill,
    /// Where the hot core appears.
    Core,
    /// A race gate; its channel is its place in the order.
    Checkpoint,
    /// Where a bomb may be planted.
    BombSite,
    /// Gives the weapon in its setting.
    Weapon,
    Ammo,
    Health,
    /// Extra armour.
    Shield,
    /// More damage for a while.
    Power,
    /// More speed for a while.
    Haste,
    Gear,
    /// Throws whoever steps on it straight up.
    JumpPad,
    /// Throws whoever steps on it up and the way it points.
    Cannon,
    /// A column of air that carries up.
    Lift,
    /// Speeds along the way it points.
    Booster,
    /// Goes to the next one on the same channel.
    Teleporter,
    /// Destroys whoever enters.
    Kill,
    /// Where a vehicle stands, and comes back to once it is lost.
    Vehicle(VehicleKind),
}
```

What an object does besides standing there.

* `pub fn has_team(self) -> bool` - Whether its team means anything.
* `pub fn has_channel(self) -> bool` - Whether its channel pairs it up (teleporters) or orders it (race gates).
* `pub fn has_timer(self) -> bool` - Whether it gives something and then needs a while.
* `pub fn has_power(self) -> bool`

```rust
pub struct Slope {
    pub min: Vec2,
    pub max: Vec2,
    pub low: f32,
    pub high: f32,
    /// The way up, in quarter turns from -Z (as [`turned`] turns them).
    pub up: u8,
}
```

A slope to walk up, in the prop's own space: a rectangle rising from `low` to `high`
toward one of its sides.

```rust
pub struct Lamp {
    pub at: Vec3,
    /// `None`: the colour the object is painted.
    pub paint: Option<Paint>,
    pub intensity: f32,
    pub range: f32,
    pub flicker: Flicker,
    /// Burning: flames lick up from here.
    pub flame: bool,
}
```

A light a prop carries.

```rust
pub enum Fixture {
    /// (bottom centre, width, height) of a doorway along the prop's X axis.
    Door(Vec3, f32, f32),
    /// The same for a window pane.
    Window(Vec3, f32, f32),
    /// (foot, height, out from the wall)
    Ladder(Vec3, f32, Vec2),
    Clutter(ClutterKind),
}
```

Something in the shared world systems a prop turns into when the map is played.

```rust
pub struct Prop {
    /// Never changes: saved maps name props by it.
    pub id: &'static str,
    pub name: &'static str,
    pub category: Category,
    pub cost: u8,
    pub role: Role,
    pub model: BlockModel,
    /// Solid boxes in the prop's own space, with what they are made of.
    pub boxes: Vec<(Aabb, Paint)>,
    pub slopes: Vec<Slope>,
    pub lamps: Vec<Lamp>,
    pub fixtures: Vec<Fixture>,
    /// The paint a repaint replaces.
    pub main: Paint,
    /// Turns only a quarter at a time (slopes, doors and the like need square corners).
    pub square: bool,
}
```

One entry of the catalogue.

* `pub fn lively(&self) -> bool` - Does it move or glow by itself, so it is drawn on its own rather than merged in?
* `pub fn bounds(&self) -> (Vec3, Vec3)` - The middle and half size of everything it is, in its own space.
* `pub fn painted(&self, paint: u8) -> BlockModel` - The model with its main paint swapped for `paint` (0 = as it comes).

```rust
pub fn paint_of(setting: u8) -> Option<Paint>
```

The paint an object's paint setting means (0: the prop's own).

```rust
pub struct ForgeObject {
    /// Unique in its map; it stays the same while the object is moved and changed.
    pub id: u16,
    /// Index into [`catalogue`].
    pub kind: u16,
    /// In steps of [`UNIT`].
    pub at: [i16; 3],
    /// Steps of a [`TURNS`]th of a circle, counter-clockwise from above.
    pub turn: u8,
    /// Index into [`SIZES`].
    pub size: u8,
    /// 0 = as it comes, else one more than an index into [`Paint::ALL`].
    pub paint: u8,
    /// 0 teal, 1 coral, [`NEUTRAL`].
    pub team: u8,
    /// Teleporter channel or race order.
    pub channel: u8,
    /// A weapon (weapon pads) or an index into [`POWERS`].
    pub value: u8,
    /// Index into [`TIMERS`].
    pub timer: u8,
}
```

One placed object.

* `pub fn new(kind: u16, at: Vec3) -> Self`
* `pub fn prop(&self) -> Option<&'static Prop>`
* `pub fn position(&self) -> Vec3`
* `pub fn place(&mut self, at: Vec3)`
* `pub fn scale(&self) -> f32`
* `pub fn yaw(&self) -> f32`
* `pub fn rotation(&self) -> Quat`
* `pub fn forward(&self) -> Vec3` - The way it points: -Z in its own space.
* `pub fn out(&self, local: Vec3) -> Vec3` - A point in its own space, in the world.
* `pub fn sane(mut self) -> Option<Self>` - Puts every setting back in range, so nothing read from a file or the network can point past the end of a list. `None` for a prop that does not exist.
* `pub fn power(&self) -> f32`
* `pub fn bounds(&self) -> (Vec3, Vec3)` - The box round it as it stands: (middle, half size), square to the world.
* `pub fn shape(&self) -> Shape` - Everything solid about it, in the world.
* `pub fn lights(&self) -> impl Iterator<Item = MapLight> + '_` - The lights it carries, in the world.
* `pub fn ladders(&self) -> impl Iterator<Item = Ladder> + '_`

```rust
pub fn turned(p: Vec3, turn: u8) -> Vec3
```

Turns a point `turn` steps counter-clockwise (seen from above). Quarter turns are exact.

```rust
pub struct Shape {
    pub boxes: Vec<(Aabb, Paint)>,
    pub ramps: Vec<Ramp>,
}
```

What an object adds to the world's collision.

```rust
pub struct ForgeMap {
    pub name: String,
    /// The world it is built on.
    pub recipe: WorldRecipe,
    pub objects: Vec<ForgeObject>,
}
```

A player-made map.

* `pub fn blank(name: &str, recipe: WorldRecipe) -> Self`
* `pub fn spent(&self) -> u32` - What its objects cost together.
* `pub fn has_room(&self, kind: u16) -> bool`
* `pub fn free_id(&self) -> Option<u16>` - An id nothing in the map has. `None` once they have all been used up at once.
* `pub fn get(&self, id: u16) -> Option<&ForgeObject>`
* `pub fn get_mut(&mut self, id: u16) -> Option<&mut ForgeObject>`
* `pub fn with_role(&self, role: Role) -> impl Iterator<Item = &ForgeObject>` - Objects with a job, in the order they were placed.
* `pub fn sane(mut self) -> Self` - Makes anything read from a file or the network safe to use: unknown props, objects off the map and those over the budget are dropped, settings are put in range, ids made unique, and the world is one of the ones a map may be built on.
* `pub fn add_solids(&self, statics: &mut StaticWorld)` - Adds every object's collision to a world's.
* `pub fn build_into(&self, world: &mut World)` - Builds the map into the world generated from its recipe, so everything that reads a world - collision, navigation, drawing, doors, lights - finds it there. Objects that move or do something are left for the client to draw on their own ([`Prop::lively`]).
* `pub fn advice(&self) -> Vec<String>` - What is missing before every game can be played well on it, worst first.

```rust
pub fn placed_part(part: &Part, object: &ForgeObject) -> Part
```

A part of a model as it stands in the world.

```rust
pub const CANVASES: [Layout; 4];
```

The empty worlds made for building.

```rust
pub fn is_canvas(layout: Layout) -> bool
```

```rust
pub fn base_allowed(layout: Layout) -> bool
```

May a map be built on this layout?

```rust
pub fn canvas(layout: Layout) -> WorldRecipe
```

An empty world to build on.

```rust
pub fn clean_title(raw: &str) -> String
```

A map's name as it is kept: capitals, digits and a little punctuation.


## `oz_core::forge::file`

Forged maps as text files: one line per setting, then one line per object.

Props and paints are written by name and everything unknown is skipped, so a map made with
one version opens in the next, and a file someone sends you is safe to open whatever is
in it (see [`ForgeMap::sane`]).

```rust
pub fn write(map: &ForgeMap) -> String
```

The map as text.

```rust
pub fn read(text: &str) -> Option<ForgeMap>
```

Reads [`write`]. `None` when it is not a map at all.

```rust
pub fn showcase() -> ForgeMap
```

Everything in the catalogue, side by side on an empty field: for looking the props over.


## `oz_core::forge::props`

The prop catalogue: everything that can be placed in Forge, made from primitives.

One line of [`all`] is one prop. A prop's place in the list is what travels over the
network and may change between versions; saved maps use its `id`, which must not.
Models stand on y = 0, point toward -Z and are drawn exactly where they collide.

```rust
pub fn catalogue() -> &'static [Prop]
```

Every prop there is, in menu order.

```rust
pub fn prop(id: &str) -> Option<u16>
```

The place of the prop called `id` in [`catalogue`].


## `oz_core::forge::starters`

Maps to start from: played as they are, or opened in Forge and taken apart to see how a
map with every kind of place in it is made.

```rust
pub fn starters() -> Vec<ForgeMap>
```

Every starter map.


## `oz_core::handling`

How two hands hold a gun and work it: where the grip, the fore end, the magazine and the bolt of any
gun are, where each hand is at every moment of a shot and a reload, how a gun kicks and comes back,
and where it sits when the eye looks down its sights. One's own hands and those of a friend across the
street ask the same functions, so the two cannot differ.

Everything is in the space of the gun's model (+Y up, -Z ahead, the grip at the origin) unless it says
otherwise.

```rust
pub const VIEW_SCALE: f32 = 0.62;
```

A gun in one's own hands is drawn smaller than life, so that it frames the view and does not fill it.

```rust
pub const HIP: Vec3 = Vec3::new(0.21, -0.19, -0.50);
```

Where a gun is held before the eye, and where a tube is: up on the right shoulder.

```rust
pub const SHOULDER: Vec3 = Vec3::new(0.27, -0.1, -0.24);
```

```rust
pub const NEAR_CLEAR: f32 = 0.125;
```

Nearest the eye any part of a gun may come down the sights while still in view: just
past the camera's 0.1 m near plane, so nothing is sliced open across the screen.

```rust
pub const EYE_RELIEF: [f32; 2] = [0.24, 0.28];
```

How close iron sights and an optic come to the eye when the gun allows it.

```rust
pub const VIEW_DEGREES: f32 = 70.0;
```

Degrees seen from top to bottom at the hip, for which guns are laid out.

```rust
pub struct Placed {
    pub at: Vec3,
    pub turn: Quat,
}
```

A place, and how what is there is turned.

* `pub const IDENTITY: Placed`
* `pub fn new(at: Vec3, turn: Quat) -> Self` - There, and turned like that.
* `pub fn at(at: Vec3) -> Self` - There, as it is.
* `pub fn point(self, p: Vec3) -> Vec3` - Where a point of it is.
* `pub fn then(self, on: Placed) -> Self` - Something placed on this.
* `pub fn toward(self, to: Placed, k: f32) -> Self` - So far on the way to another place.

```rust
pub enum Grasp {
    /// Round the grip, a finger at the trigger.
    Trigger,
    /// All the fingers round something that stands up: a grip, a magazine, the other hand.
    Post,
    /// Under something, the fingers up its far side and the thumb along the near one.
    Under,
    /// Over the top of something.
    Over,
    /// Something small between thumb and fingers: a round, the knob of a bolt.
    Pinch,
}
```

What a hand does with what it holds.

```rust
pub struct Held {
    pub grasp: Grasp,
    pub half: Vec2,
    pub place: Placed,
}
```

A hand that holds something: `half` is half of how wide that is, and half of how deep.

```rust
pub struct Holds {
    /// The right hand, and where its finger finds the trigger, as the hand sees it.
    pub grip: Held,
    pub trigger: Vec3,
    /// The left hand while the gun is only held.
    pub fore: Held,
    /// The left hand on the magazine, and where a single round goes in.
    pub mag: Held,
    pub port: Vec3,
    /// What the hand works that readies the next round: the right one on a bolt, the left one over a slide.
    pub action: Held,
    /// What a lever turns about, and what the barrels of a gun that breaks open do.
    pub hinge: Vec3,
    /// How far ahead of the eye the sights are when aimed.
    pub relief: f32,
}
```

Where a gun is taken hold of, found once for each gun.

* `pub fn of(def: &WeaponDef, equipped: &[u8; SLOT_COUNT], model: &BlockModel, sight: &SightLine) -> Self` - Those of the gun that `model` was assembled for.

```rust
pub fn breaks_open(def: &WeaponDef) -> bool
```

Whether this one is loaded by breaking it open.

```rust
pub fn has_lever(def: &WeaponDef) -> bool
```

Whether a lever under the grip works it.

```rust
pub fn worked_by_hand(def: &WeaponDef) -> bool
```

Whether somebody has to work it by hand after every shot.

```rust
pub fn has_slide(def: &WeaponDef) -> bool
```

Whether a hand over the top of it pulls it back: a pistol, but no revolver.

```rust
pub fn pieces(def: &WeaponDef, model: &BlockModel) -> [BlockModel; 4]
```

The pieces of a gun that move by themselves: what stands still, the magazine, the action, and the barrels
of one that [`breaks_open`].

```rust
pub fn past_the_cheek(def: &WeaponDef, model: &BlockModel) -> BlockModel
```

The gun as whoever holds it sees it: without the stock, which goes past the cheek. A stock that is drawn
all the same is what one looks at down the sights, and hides the hand at the grip. (What is a tube or
has its magazine in its butt stays as it is.)

```rust
pub fn breech(def: &WeaponDef) -> f32
```

Where the barrels of a gun begin, along it.

```rust
pub const MAG_OUT: f32 = 0.12;
```

When, as a share of a reload, the magazine is out, the new one is home, and the action is let go.

```rust
pub const MAG_IN: f32 = 0.70;
```

```rust
pub const RACKED: f32 = 0.86;
```

```rust
pub const ROUND_IN: f32 = 0.62;
```

The share of a single round's time at which it is in.

```rust
pub const WORKED: f32 = 0.22;
```

The share of the time between two shots at which a pump or a bolt is heard.

```rust
pub struct Works {
    /// How far the gun is brought round to be loaded, 0 to 1, and how it is tipped, lowered and rolled for it.
    pub reload_pose: f32,
    pub tilt: f32,
    pub dip: f32,
    pub roll: f32,
    /// How far the magazine is out, and whether it is out of sight.
    pub mag: Vec3,
    pub mag_hidden: bool,
    /// How far the action is back, and how far a lever is down.
    pub slide: Vec3,
    pub lever: f32,
    /// How far barrels are dropped open.
    pub open: f32,
    /// A round on its way in.
    pub shell: Option<Vec3>,
}
```

Where everything that moves about a gun is, at a moment of a shot or a reload.

* `pub fn action(&self, holds: &Holds) -> Placed` - The action as it stands, about its hinge.
* `pub fn barrels(&self, holds: &Holds) -> Placed` - The barrels of a gun that breaks open, about theirs.

```rust
pub fn works(def: &WeaponDef, reload: Option<f32>, empty: bool, cycle: f32) -> Works
```

The mechanics of a gun: `reload` is how far a reload is (0 to 1), `empty` whether it was begun with
nothing in the gun, and `cycle` goes from 1 at a shot to 0 when the next can be fired.

```rust
pub fn left_hand(
    def: &WeaponDef,
    holds: &Holds,
    w: &Works,
    reload: Option<f32>,
    empty: bool,
) -> Held
```

Where the left hand is at that moment.

```rust
pub fn right_hand(
    def: &WeaponDef,
    holds: &Holds,
    w: &Works,
    reload: Option<f32>,
    empty: bool,
    cycle: f32,
) -> Held
```

Where the right hand is: on the grip, unless there is a bolt to work, a lever or the handle of an empty gun.

```rust
pub struct Kick {
    /// How far back and up the gun is thrown.
    pub recoil: f32,
    /// Twisted, in radians, and shoved aside, in metres.
    pub roll: f32,
    pub side: f32,
    /// How far the view widens.
    pub wide: f32,
    /// 1 at a shot, and 0 when the next one can be fired.
    pub cycle: f32,
}
```

What a shot does to a gun in the hands, and how it dies away. Every shot is a little different.

* `pub fn shot(&mut self, strength: f32, count: u32)` - The `count`-th shot goes off, as hard as [`crate::arsenal::shot_kick`] says.
* `pub fn settle(&mut self, dt: f32, interval: f32)` - It dies away for `dt` seconds; `interval` lies between two shots of this gun.

```rust
pub struct Climb { /* private fields */ }
```

Where the aim goes while a gun fires: each shot climbs, a burst climbs harder and wanders to the sides in a
way that can be learned, and what was not pulled down by hand comes back partly by itself.

* `pub fn shot(&mut self, kick: f32, seed: f32)` - A shot that kicks so hard; `seed` tells one gun's way of wandering from another's.
* `pub fn step(&mut self, dt: f32) -> Vec2` - How far the aim moves in the next `dt` seconds: to the side and up, in radians.
* `pub fn pulled(&mut self, down: f32)` - Whoever aims pulled it down by so much themself.

```rust
pub fn eye_relief(model: &BlockModel, sight: &SightLine) -> f32
```

How far ahead of the eye a gun's rear sight (or optic) sits when aimed: as close as
[`EYE_RELIEF`] wants unless some part of it (a stock's comb, a carry handle, a charging
handle) would then come nearer the eye than [`NEAR_CLEAR`] inside the view; then just
far enough out that it does not. A stock passes below and behind the eye; on screen it
must not be cut off by the near plane.

```rust
pub fn aimed(sight: &SightLine, relief: f32) -> Placed
```

Where the gun sits fully aimed, in camera space: its sight line (the rear notch and the
front post, or the optic's axis) along the camera's forward axis, so the post's tip, the
dot or the lens centre is on the screen centre and the barrel runs straight away from
the eye, with the rear sight `relief` metres ahead of it (see [`eye_relief`]).


## `oz_core::history`

Undo that never forgets: going back and doing something else starts a new branch, and the
old one stays there to return to.

```rust
pub const KEEP: usize = 300;
```

Steps kept unless told otherwise.

```rust
pub struct History<T> { /* private fields */ }
```

A tree of states, with one of them current. The current one may still be changing: it is
written down when it is left.

* `pub fn new(state: T) -> Self` - Starts with one state and nothing to undo.
* `pub fn keeping(state: T, keep: usize) -> Self` - The same, with room for `keep` steps.
* `pub fn begin(&mut self, now: &T)` - Call before a change, with the state as it is now: a new step begins, as a branch of its own if this one was left before.
* `pub fn take_back(&mut self)` - Forgets the step just begun, when nothing came of it: its state is as before.
* `pub fn can_undo(&self) -> bool` - Is there anything before this?
* `pub fn can_redo(&self) -> bool` - Is there anything after this?
* `pub fn undo(&mut self, now: &T) -> Option<T>` - One step back: gives the state to show instead of `now`.
* `pub fn redo(&mut self, now: &T) -> Option<T>` - One step on, along the branch that was taken last.
* `pub fn go(&mut self, now: &T, number: u64) -> Option<T>` - Straight to a step, on whatever branch it is.
* `pub fn look<'a>(&'a self, now: &'a T, number: u64) -> Option<(&'a T, Option<&'a T>)>` - The state of a step and of the one before it. `now` stands in for the current one.
* `pub fn branches(&self) -> usize` - How many ends there are; more than one means something was undone and done differently.
* `pub fn rows(&self) -> Vec<Row>` - Every step, newest first, each in the lane of its branch.

```rust
pub struct Row {
    /// For [`History::go`].
    pub number: u64,
    /// The step it came from.
    pub parent: Option<u64>,
    /// Which column to draw it in; 0 is the branch that is current.
    pub lane: usize,
    /// It is the current one.
    pub here: bool,
    /// It lies between the beginning and the current one.
    pub on_path: bool,
}
```

A step as a list of branches shows it, newest first.


## `oz_core::inside`

How far one solid thing is in another: for tests that want nobody's knee in a door. Both are the parts
models are made of, as they are drawn, so that what is tested is what is seen.

```rust
pub fn depth(a: &Part, b: &Part) -> f32
```

Metres one of them would have to be moved to be clear of the other; nothing or less when it is.

```rust
pub fn deepest(a: &[Part], b: &[Part]) -> Option<(usize, usize, f32)>
```

The two that are deepest in each other, of all the pairs of two things, and how deep that is.


## `oz_core::kit`

A ready-made arsenal any game can start from.

Every gun here is a [`GunFrame`] plus numbers, so every attachment in
[`crate::arsenal::standard_attachments`] fits it automatically. Games are
free to tweak prices and reserves, or to add their own frames.

```rust
pub fn blank_weapon() -> WeaponDef
```

A neutral template to build weapon definitions from with struct-update syntax.

```rust
pub fn standard_guns() -> Vec<WeaponDef>
```

Every kit gun, in [`gun`] index order.


## `oz_core::kit::gun`

Index of each kit gun in [`standard_guns`].

```rust
pub const PISTOL: usize = 0;
```

```rust
pub const SMG: usize = 1;
```

```rust
pub const SHOTGUN: usize = 2;
```

```rust
pub const CARBINE: usize = 3;
```

```rust
pub const LANCE: usize = 4;
```

```rust
pub const LAUNCHER: usize = 5;
```

```rust
pub const MINIGUN: usize = 6;
```

```rust
pub const SNIPER: usize = 7;
```

```rust
pub const BURST: usize = 8;
```

```rust
pub const REVOLVER: usize = 9;
```

```rust
pub const DMR: usize = 10;
```

```rust
pub const BREACHER: usize = 11;
```

```rust
pub const PDW: usize = 12;
```

```rust
pub const BATTLE_RIFLE: usize = 13;
```

```rust
pub const BULLPUP: usize = 14;
```

```rust
pub const MACHINE_PISTOL: usize = 15;
```

```rust
pub const DRUM_SMG: usize = 16;
```

```rust
pub const CQB: usize = 17;
```

```rust
pub const LEVER: usize = 18;
```

```rust
pub const ANTI_MATERIEL: usize = 19;
```

```rust
pub const ROTARY: usize = 20;
```

```rust
pub const SCOUT: usize = 21;
```

```rust
pub const MARKSMAN: usize = 22;
```

```rust
pub const DOUBLE: usize = 23;
```

```rust
pub const AUTO_SHOTGUN: usize = 24;
```

```rust
pub const HAND_CANNON: usize = 25;
```

```rust
pub const LIGHT_LMG: usize = 26;
```

```rust
pub const STINGER: usize = 27;
```


## `oz_core::letters`

Letters to read: capitals, small letters and the accents of most of Europe, each drawn as a few
lines and arcs and made into a real font here. [`Face`] says how: as wide as they are for words,
or all as wide as each other for code. ([`crate::strokes`] is lettering for show.)

```rust
pub const LETTERS: &[(char, &str)];
```

Paths, parted by ` / `. Within one: `x,y` a point; `@cx,cy,rx,ry,a,b` an arc from angle `a`
to `b` in degrees, going on from the point before; `&x0,y0,x1,y1,r` a box with round corners;
`!x,y,r` a full circle. A path that begins with `#` is filled. Capitals are 640 high, small
letters 460.

```rust
pub const ACCENTS: &[(&str, &str, char)];
```

Small letters and capitals with something above or below: (letters, on what, mark).

```rust
pub fn mark(kind: char) -> &'static str
```

A mark above or below, around `x = 0`; `y` counts from the top of its letter, or from the
baseline for those below.

```rust
pub struct Path {
    /// Where it goes.
    pub points: Vec<Vec2>,
    /// Whether it is a shape rather than a line.
    pub filled: bool,
}
```

A path, and whether it is filled.

```rust
pub fn read(text: &str) -> Vec<Path>
```

The paths of one letter, as they are written in [`LETTERS`]. What makes no sense is left out.

```rust
pub type Contour = Vec<(i16, i16)>;
```

A closed outline in font units.

```rust
pub fn outline(paths: &[Path], half: f32, by: Vec2) -> Vec<Contour>
```

The outlines around paths, as wide as twice `half`, moved `by`.

```rust
pub struct Face {
    /// How wide its lines are, in thousandths of its size.
    pub weight: f32,
    /// How wide a line lying down is, against one that stands.
    pub flat: f32,
    /// The air on either side of an upright line, in thousandths of its size.
    pub air: f32,
    /// How wide everything is, against how it is drawn.
    pub wide: f32,
    /// All as wide as each other, as code wants them.
    pub even: bool,
    /// The size, in pixels, at which every letter is a whole number of them wide, or 0. There all
    /// upright lines can be sharp and all gaps even at once.
    pub sharp_at: f32,
}
```

How a font is made of the letters here.

* `pub const PLAIN: Self` - For words.
* `pub const HEAVY: Self` - For headings and what is meant to stand out.
* `pub const CODE: Self` - For code.
* `pub fn build(&self, family: &str) -> Vec<u8>` - The font file.


## `oz_core::legible`

Whether writing can be read on what is behind it. A game's colors are tested with this, so a
pretty gray that nobody can read is found by `cargo test` and not on somebody's sofa.

```
use oz_core::{glam::Vec3, legible::{WRITING, contrast}};
assert!(contrast(Vec3::ONE, Vec3::ZERO) > 20.0);
assert!(contrast(Vec3::splat(0.5), Vec3::splat(0.4)) < WRITING);
```

```rust
pub const WRITING: f32 = 4.5;
```

The least contrast for writing one has to read. (The measure and the numbers are those of the
Web Content Accessibility Guidelines, level AA.)

```rust
pub const LARGE: f32 = 3.0;
```

Enough for large letters, icons, bars and the edge of what is chosen.

```rust
pub const LARGE_PIXELS: f32 = 24.0;
```

From here on letters count as large, in pixels of a window 720 high.

```rust
pub const LEAST_PIXELS: f32 = 13.0;
```

Nothing is written smaller, in the same pixels: from a sofa it is only gray.

```rust
pub fn brightness(color: Vec3) -> f32
```

How bright it seems, 0..1, for a color as it is written in code (sRGB, 0..1).

```rust
pub fn contrast(one: Vec3, other: Vec3) -> f32
```

How far two colors are apart: 1 for the same, 21 for black and white.

```rust
pub fn over(panel: Vec3, alpha: f32, behind: Vec3) -> Vec3
```

What is seen of a panel that lets `1 - alpha` of what is behind it through.

```rust
pub fn contrast_on_glass(writing: Vec3, panel: Vec3, alpha: f32) -> f32
```

The worst contrast of writing on a see-through panel, whatever the world behind it does.


## `oz_core::lighting`

Lighting: how every light in the game looks and behaves, apart from any renderer.

* [`Flicker`] - what a fixture does over time (steady, fire, failing tubes, guttering
  torches, buzzing neon, a slow pulse), as a pure function of time and a seed.
* [`Rig`] - a map's sky light: sun or moon, ambient fill, fog and sky brightness, blended
  from night to noon and through the weather; the horde maps have their own murk.
* [`Flare`] - short lights thrown by shots, blasts and plasma, with one fade curve.
* [`budget`] - which of a map's lights are worth lighting for a viewer, with a soft fade
  so they never pop, and which of them may cast shadows.
* [`kelvin`] - colour temperatures, so lamps, sun and moon share one palette.

The client spawns real lights from this; tests and tools can reason about it headless.

```rust
pub enum Flicker {
    /// Holds still.
    Steady,
    /// A furnace or brazier: a slow breath with a quick shiver.
    Fire,
    /// A failing tube: mostly on, now and then it stutters and blacks out.
    Failing,
    /// A torch or lantern in a draught: a fast, uneven gutter.
    Gutter,
    /// Neon or a ballast: a faint fast hum, with a rare blink.
    Buzz,
    /// A warning or machine light breathing slowly up and down.
    Pulse,
}
```

What a light does over time.

* `pub fn level(self, t: f32, seed: u32) -> f32` - The light's strength at time `t` (seconds) as a fraction of its full strength. `seed` keeps two lamps of a kind out of step.

```rust
pub fn hash(a: u32, b: u32) -> f32
```

A steady pseudo-random number in 0..1 for a seed and a moment.

```rust
pub fn kelvin(k: f32) -> [f32; 3]
```

The colour of a black body at `k` kelvin (1000-12000), linear-ish RGB normalised to 1.

```rust
pub fn light_colour(paint: Paint) -> [f32; 3]
```

The colour a fixture of this paint throws. Warm paints read as lamps of that warmth;
the rest keep their own colour, lifted so a dark paint still lights.

```rust
pub struct Rig {
    /// The sun by day, the moon by night.
    pub sun: [f32; 3],
    pub sun_lux: f32,
    /// Whether the sun or moon is worth its shadows.
    pub sun_shadows: bool,
    pub ambient: [f32; 3],
    pub ambient_brightness: f32,
    /// Fog colour (linear) and its near and far edges.
    pub fog: [f32; 3],
    pub fog_start: f32,
    pub fog_end: f32,
    /// How bright the skybox is drawn, and whether it is the night sky.
    pub sky_brightness: f32,
    pub night_sky: bool,
    /// How wet the ground is (0 dry, 1 soaked): rain, fog damp, a swamp or a sea isle.
    pub wetness: f32,
    /// The glow the fog takes on looking toward the sun or moon (colour times strength).
    pub glare: [f32; 3],
}
```

A map's sky light at one moment.

```rust
pub fn rig(layout: Layout, daylight: f32, weather: Weather, haze: [f32; 3]) -> Rig
```

The sky light of `layout` at `daylight` (0 night, 1 noon) in `weather`. `haze` is the
map's own daytime haze colour (linear).

```rust
pub struct Grade {
    pub shadows: [f32; 3],
    pub highlights: [f32; 3],
    pub saturation: f32,
    pub contrast: f32,
    pub grain: f32,
}
```

A colour grade for the final picture: shadows and highlights tinted apart, saturation,
contrast and a film grain. Neutral is ones, ones, 1, 1, 0.

* `pub const NEUTRAL: Grade`

```rust
pub fn grade(layout: Layout, daylight: f32, weather: Weather) -> Grade
```

Each map's grade at `daylight` in `weather`: a cool night and a warm low sun on the open
maps, and a look of its own for every horde map.

```rust
pub fn wetness(layout: Layout, weather: Weather) -> f32
```

How wet a map's surfaces are in `weather`.

```rust
pub struct Murk {
    pub fog: Vec3,
    pub start: f32,
    pub end: f32,
    pub moon: [f32; 3],
    pub fill: [f32; 3],
}
```

A horde map's night: fog colour and edges, the moon's tint and the ambient fill.

```rust
pub fn murk(layout: Layout) -> Option<Murk>
```

The horde maps' nights, none for the others.

```rust
pub fn mood(layout: Layout) -> Flicker
```

How each map's own fixtures behave when the map left them steady.

```rust
pub fn strike(since: f32) -> Option<f32>
```

A storm's lightning strike `since` seconds after it began: on, off, on brighter, fading.
`None` once it is over.

```rust
pub fn torch_scale(distance: f32) -> f32
```

How far a hand-held lamp is turned down with a surface `distance` metres ahead, so a
wall in the face is lit, not bleached white.

```rust
pub enum Flare {
    /// A gun going off.
    Muzzle,
    /// A robot's chest cracking open.
    Spark,
    /// A shell or grenade going off.
    Blast,
    /// A plasma bolt bursting.
    Plasma,
}
```

The kinds of short light the action throws.

* `pub fn spec(self, scale: f32) -> FlareSpec` - This flare at `scale` (blast radius over 4 m, or shot strength).

```rust
pub struct FlareSpec {
    pub intensity: f32,
    pub range: f32,
    pub life: f32,
    pub flicker: f32,
    /// Colour when the caller has none of its own.
    pub colour: [f32; 3],
}
```

A flare's shape: peak strength (candela-ish), reach, life and how hard it flickers.

```rust
pub fn flare_level(left: f32, life: f32, flicker: f32, t: f32, phase: f32) -> f32
```

A flare's strength with `left` of its `life` to go: a fast square fade with a shiver.

```rust
pub fn relevance(at: Vec3, range: f32, intensity: f32, eye: Vec3) -> f32
```

How much a light at `at` with `range` and `intensity` matters to a viewer at `eye`:
zero out of its reach (with a margin), else its strength over distance.

```rust
pub fn budget(
    lights: &[(Vec3, f32, f32)],
    eye: Vec3,
    max: usize,
    shadows: usize,
) -> Vec<(f32, bool)>
```

The lights worth lighting for a viewer: each light's target strength in 0..1, at most
`max` of them above zero (the most relevant), and the `shadows` most relevant of those
near enough flagged to cast shadows.


## `oz_core::material`

Surface properties shared by map collision and combat.

```rust
pub enum Material {
    Masonry,
    Wood,
    Metal,
    Vegetation,
    Armored,
}
```

* `pub const fn from_paint(paint: Paint) -> Self`
* `pub const fn surface(self) -> Surface`
* `pub fn pierce(self, thickness: f32) -> Option<f32>` - Damage retained after one successful penetration, based on the full path through the surface. A resistance cost of one exhausts a piercing round.

```rust
pub struct Surface {
    pub resistance: f32,
    pub ignition_seconds: f32,
}
```


## `oz_core::model`

Block models: every visual asset in the game is a list of painted primitives.

A [`BlockModel`] is pure data. The client turns it into meshes; nothing is
ever loaded from disk. Parts can carry an [`Anim`] tag so the client can
animate them procedurally (walking legs, spinning rotors, recoiling barrels).

```rust
pub enum Shape {
    Cube,
    /// Faceted low-poly sphere; the signature "rock / crystal" primitive.
    Shard,
    Cylinder,
    Cone,
}
```

```rust
pub enum Paint {
    Dark,
    Metal,
    Gold,
    Wood,
    Teal,
    Coral,
    Purple,
    Shell,
    Bone,
    Steel,
    Rock,
    Leaf,
    LeafLight,
    Concrete,
    Rust,
    Sand,
    Iron,
    Copper,
    Glow,
    Spark,
    Red,
    Green,
    Blue,
    Violet,
    Aether,
    White,
    /// A dark, faintly glowing display surface (robot faces, terminals).
    Screen,
    /// Honey-coloured floorboards.
    Planks,
    /// Pale blue-grey floor and wall tiles (kitchens, bathrooms).
    Tile,
    /// Deep wine carpet (bedrooms, offices).
    Carpet,
    /// Sea-green linoleum (shops, halls).
    Lino,
    /// Red-brown brick.
    Brick,
    /// Dark blue-grey stone and slate.
    Slate,
    /// Warm off-white trim, linen and paint.
    Cream,
    /// Dark navy fabric (sofas, upholstery, awnings).
    Navy,
    /// Mustard yellow (cushions, signs, playground paint).
    Mustard,
    /// Pale weathered sandstone (tombs and pyramids).
    Sandstone,
    /// Sandstone carved with glyphs.
    Glyph,
    /// Mid-brown joinery: tables, shelves, doors.
    Oak,
    /// Dark polished joinery.
    Walnut,
    /// Glazed white: baths, sinks, fridges.
    Porcelain,
    /// Oatmeal cloth: bedding, lampshades, curtains.
    Linen,
    /// Pale painted plaster: ceilings and walls.
    Ivory,
    /// Grey-green wallpaper.
    Sage,
    /// Dusty pink wallpaper.
    Blush,
    /// Pale blue wallpaper.
    Haze,
    /// Upholstery: deep blue-green, ochre and dusty rose cloth.
    Petrol,
    Ochre,
    Rose,
    /// Blued steel.
    Gunmetal,
    /// Matt black plastic.
    Polymer,
    /// Desert tan coating.
    Tan,
    /// Olive drab coating.
    Olive,
    /// Green armour coat, in woodland camouflage.
    Armour,
    /// The same in sand and brown.
    ArmourSand,
    /// What is left of armour after a fire: soot, ash and rust.
    Burnt,
    /// Tyres, track pads, hoses.
    Rubber,
    /// Tarpaulins, packs and seat covers.
    Canvas,
    /// Dark glass: periscopes, sights, lamps that are off.
    Glass,
    /// Snow by night: blue, and never quite white.
    Snow,
    /// The inside of something.
    Flesh,
    /// The backs of old books.
    Spines,
    /// Striped canvas, long faded.
    Awning,
    /// Trodden, and wet.
    Mud,
    /// Molten rock and embers (unlit).
    Ember,
    /// Snow by day.
    Frost,
    /// Lake ice.
    Ice,
    /// Black volcanic rock.
    Basalt,
    /// Straw roofs.
    Thatch,
    /// Log walls.
    Logs,
    /// Grey paving stones.
    Cobble,
    /// White marble.
    Marble,
    /// Moss and lawn.
    Moss,
    /// Mud walls, sun-dried.
    Adobe,
    /// Red desert rock.
    RedRock,
    /// Yellow canes.
    Bamboo,
    /// Dusty green, of a dry country.
    Scrub,
    /// Cherry blossom.
    Blossom,
    /// Maple in autumn.
    Maple,
    /// Birch in autumn.
    Amber,
}
```

Shared palette. Keeping colours here gives every game the same look by default.

* `pub const ALL: [Paint; 80]`
* `pub fn hex(self) -> u32` - sRGB colour as `0xRRGGBB`.
* `pub fn rgb(self) -> [f32; 3]`
* `pub fn contrast(self, other: Paint) -> f32` - How far apart two paints look: distance between their sRGB colours (0..=441).
* `pub fn surface(self) -> crate::texture::Surface` - The finish drawn on this paint (see [`crate::texture`]). Glowing paints have none.
* `pub fn unlit(self) -> bool` - Unlit paints ignore lighting and read as glowing, even at night.

```rust
pub enum Anim {
    None,
    /// Swings back and forth while the owner moves; `phase` offsets the cycle (0..1).
    Leg { phase: f32 },
    /// Continuous spin around local Y, radians per second.
    Spin { speed: f32 },
    /// Gentle scale pulse, used for cores and eyes.
    Pulse,
    /// Vertical hover wobble.
    Bob,
    /// Kicks back along +Z when the owner attacks.
    Recoil,
    /// A weapon's magazine: removed and replaced during reloads.
    Mag,
    /// A weapon's moving action: slide, bolt, pump or charging handle.
    Slide,
}
```

Procedural animation hint for a part. Interpreted by the client only.

```rust
pub struct Part {
    pub shape: Shape,
    pub paint: Paint,
    pub pos: Vec3,
    pub size: Vec3,
    pub rot: Quat,
    pub anim: Anim,
}
```

```rust
pub struct Hull {
    pub paint: Paint,
    pub points: Vec<Vec3>,
    pub anim: Anim,
}
```

A solid wrapped tight round a cloud of points (OpenSCAD's `hull()`): the way to fuse
boxes and cylinders that meet at odd angles into one clean piece, with no gaps or
notches where they join. Drawn faceted, in one paint.

```rust
pub struct BlockModel {
    pub parts: Vec<Part>,
    /// Fused solids (see [`BlockModel::hull`]).
    pub hulls: Vec<Hull>,
}
```

A list of parts in model space: +Y up, -Z forward, origin at the feet.

* `pub fn new() -> Self`
* `pub fn part(mut self, shape: Shape, paint: Paint, pos: [f32; 3], size: [f32; 3]) -> Self`
* `pub fn cube(self, paint: Paint, pos: [f32; 3], size: [f32; 3]) -> Self`
* `pub fn shard(self, paint: Paint, pos: [f32; 3], size: [f32; 3]) -> Self`
* `pub fn cylinder(self, paint: Paint, pos: [f32; 3], size: [f32; 3]) -> Self`
* `pub fn cone(self, paint: Paint, pos: [f32; 3], size: [f32; 3]) -> Self`
* `pub fn segment(mut self, paint: Paint, from: [f32; 3], to: [f32; 3], thickness: f32) -> Self` - A box stretched between two points, like a limb or a strut.
* `pub fn plate(self, paint: Paint, x: f32, from: [f32; 2], to: [f32; 2], width: f32, thick: f32) -> Self` - A flat bar in the side (YZ) plane at `x`, from `from` to `to` (each `[y, z]`), `width` across and `thick` deep. The way to draw sloped faces, raked stocks and struts.
* `pub fn bounds(&self) -> Option<(Vec3, Vec3)>` - The model's bounding box in model space (min, max), if it has anything in it.
* `pub fn filtered(&self, keep: impl Fn(Anim) -> bool) -> BlockModel` - Keeps only the parts whose animation tag passes `keep`.
* `pub fn hull(mut self, count: usize) -> Self` - Fuses the last `count` parts into one solid shrink-wrapped round them, in the first one's paint (like OpenSCAD's `hull()`). Use it where pieces meet at an angle and leave a gap or a notch - a stock's comb and toe, a grip and its frame. Only fuse parts that never move apart: an animated magazine or slide must stay a part of its own.
* `pub fn hull_points(mut self, paint: Paint, points: &[[f32; 3]]) -> Self` - A hull through the given points directly.
* `pub fn ball(self, paint: Paint, pos: [f32; 3], size: [f32; 3]) -> Self` - A ball, or an egg if its three sizes differ.
* `pub fn rotated(mut self, degrees: [f32; 3]) -> Self` - Rotates the most recently added part (XYZ Euler, degrees).
* `pub fn anim(mut self, anim: Anim) -> Self` - Tags the most recently added part with an animation.
* `pub fn pair(mut self, shape: Shape, paint: Paint, pos: [f32; 3], size: [f32; 3], anim: Option<f32>) -> Self` - Adds a mirrored pair (±x) of the same part; `phase` staggers leg animation.
* `pub fn merged(mut self, other: &BlockModel, offset: [f32; 3]) -> Self` - Appends another model with an offset; handy for composing attachments.
* `pub fn scaled(mut self, factor: f32) -> Self`

```rust
pub fn part_points(part: &Part) -> Vec<Vec3>
```

Corner points of a part, in model space (a cylinder's rims, a ball's extremes).

```rust
pub fn convex_hull(points: &[Vec3]) -> Vec<[Vec3; 3]>
```

Outward-facing triangles of the convex hull of `points` (empty if they are flat).


## `oz_core::named`

Names in place of numbers: [`named_bytes!`](crate::named_bytes) makes an enum that is still a
single byte in saves and on the wire, so a bare `u8` can be given names without a new version.

```rust
pub fn forgiving<'de, D: Deserializer<'de>, T: TryFrom<u8> + Default>(
    from: D,
) -> Result<T, D::Error>
```

For a settings file: a number nobody knows becomes the usual choice, where otherwise the whole
file would be refused. `#[serde(deserialize_with = "oz_core::named::forgiving")]`


## `oz_core::noise`

Smooth chance: value noise over a plane ([`value`], [`fbm`]) and through space ([`value3`]),
and [`smooth`], the curve under it.

```rust
pub fn smooth(t: f32) -> f32
```

From 0 to 1 with no corner at either end.

```rust
pub fn value(seed: u64, x: f32, z: f32) -> f32
```

Value noise in `[-1, 1]`, one feature per unit.

```rust
pub fn fbm(seed: u64, x: f32, z: f32, octaves: u32) -> f32
```

Fractal noise in roughly `[-1, 1]`.

```rust
pub fn hash3(x: i32, y: i32, z: i32) -> f32
```

Chance from 0 to 1 that is always the same for the same cell: for scattering what is only
looked at.

```rust
pub fn value3(p: Vec3) -> f32
```

Value noise in `[-1, 1]` through space, one feature per unit.


## `oz_core::quick`

Mathematics for what is asked a million times a second: sound above all.

On ordinary processors `floor`, `round`, `fract`, `exp` and `log` are not instructions but calls
to a library, twenty to fifty times as slow as an addition, and the compiler cannot work on
four of them at once. These are a handful of additions each. Programs are built for every
processor there is, so this holds on a new machine as well as on an old one.

```rust
pub fn floor(x: f32) -> f32
```

`x.floor()` of anything below two thousand million.

```rust
pub fn exp2(x: f32) -> f32
```

Two to the power of `x`, right to a few parts in ten million.

```rust
pub fn log2(x: f32) -> f32
```

The logarithm to base two of something above nought, right to a few hundred-thousandths.

```rust
pub fn gone(x: f32) -> f32
```

`1 - e^-x` of something not negative: how much of the way anything that fades goes.

```rust
pub fn tan(x: f32) -> f32
```

The tangent, for anything up to nearly a quarter turn, right to a hundred-thousandth.

```rust
pub trait Quick: Sized {
    /// `floor`.
    fn down(self) -> Self;
    /// `fract`.
    fn part(self) -> Self;
    /// `round`.
    fn near(self) -> Self;
}
```

The same, to be written where the slow ones would be.

```rust
pub trait Power {
    /// Two to the power of it.
    fn two(self) -> Self;
    /// `e` to the power of it.
    fn fade(self) -> Self;
}
```

Powers, where a sound is made of them.


## `oz_core::rng`

Small, fast, deterministic RNG (splitmix64). Same seed, same world - on every machine.

```rust
pub struct Rng(u64);
```

* `pub fn new(seed: u64) -> Self`
* `pub fn next_u64(&mut self) -> u64`
* `pub fn unit(&mut self) -> f32` - Uniform in `[0, 1)`.
* `pub fn range(&mut self, lo: f32, hi: f32) -> f32` - Uniform in `[lo, hi)`.
* `pub fn below(&mut self, n: usize) -> usize` - Uniform integer in `[0, n)`. Returns 0 when `n == 0`.
* `pub fn chance(&mut self, p: f32) -> bool`
* `pub fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T>`
* `pub fn fork(&mut self) -> Rng` - Derive an independent stream, e.g. one per map layer.


## `oz_core::robot`

The robot with a television for a head, as painted parts.

The same robot for every game that has one (Iron Town's operators): each moves the joints its
own way. A part is drawn around the joint it hangs from: +Y up, -Z ahead.

```rust
pub const HIP: f32 = 0.92;
```

```rust
pub const THIGH: f32 = 0.42;
```

```rust
pub const NECK: f32 = 0.56;
```

```rust
pub const SHOULDER: f32 = 0.44;
```

```rust
pub const GRIP: Vec3 = Vec3::new(0.1, -0.12, -0.36);
```

Where the gun's grip sits relative to the shoulder line.

```rust
pub fn team_paint(team: u8) -> Paint
```

Team colours for the robot's casing and plates; 2 = neutral (menus).

```rust
pub fn face_model(expression: usize) -> BlockModel
```

The face layer drawn on the TV screen, in neck-pivot space.

```rust
pub fn team_light(team: u8) -> Paint
```

The glowing team colour: unlit, so it reads in shade, at dusk and at range.

```rust
pub const LOOKS: usize = 3 + SOLO_LIGHTS.len();
```

How many robots differ in color.

```rust
pub fn look_of(team: u8) -> usize
```

Which of those a team wears.

```rust
pub fn head_model(team: Paint, light: Paint) -> BlockModel
```

```rust
pub fn aerial_model(light: Paint) -> BlockModel
```

Rabbit-ear antennae, and a team marker floating over the head, readable across the map: from
where they stand on the head, for they slide in under a low roof.

```rust
pub const AERIAL: Vec3 = Vec3::new(0.0, 0.31, 0.0);
```

Where the antennae stand, from the neck.

```rust
pub fn torso_model(team: Paint, light: Paint) -> BlockModel
```

```rust
pub fn arm_model(team: Paint, light: Paint, right: bool) -> BlockModel
```

```rust
pub fn thigh_model(team: Paint) -> BlockModel
```

```rust
pub fn shin_model(light: Paint) -> BlockModel
```

```rust
pub fn hips_model(light: Paint) -> BlockModel
```

```rust
pub const ARM: f32 = 0.27;
```

How long the two halves of a free arm are.

```rust
pub fn upper_arm_model(team: Paint) -> BlockModel
```

The upper half of an arm that swings freely, hanging from the shoulder.

```rust
pub fn forearm_model(team: Paint, light: Paint) -> BlockModel
```

The lower half with the hand, hanging from the elbow.


## `oz_core::robot::face`

Facial expressions, in the order they are baked.

```rust
pub const SMILE: usize = 0;
```

```rust
pub const ANGRY: usize = 1;
```

```rust
pub const HURT: usize = 2;
```

```rust
pub const DEAD: usize = 3;
```

```rust
pub const BLINK: usize = 4;
```

```rust
pub const DIZZY: usize = 5;
```

Knocked silly by a flash: spiral eyes and a wobbly mouth.

```rust
pub const COUNT: usize = 6;
```


## `oz_core::sights`

Checks a gun's sight picture as it is actually built, block by block.

[`sight_line`](crate::arsenal::sight_line) says where the sights are; the viewmodel
turns that line onto the view axis when aiming. [`sight_faults`] reads the sights back out
of the assembled [`BlockModel`] (the rear notch, the front post and its glowing tip, a
red dot or a scope's lens) and checks the picture a player gets through them: the sights
level and on the view axis after the aim-down-sights rotation, the posts in plain view,
and nothing on the gun (barrel, shroud, muzzle device, magazine, carry handle, mods)
poking up into the line between them or into the view past the front post.

```rust
pub const LEVEL_TOLERANCE: f32 = 1e-4;
```

How far the rear and front sights may differ in height, or sit off the view axis,
once aimed (metres in model space): a tenth of a millimetre.

```rust
pub fn sight_builds(def: &WeaponDef, table: &AttachmentTable) -> Vec<[u8; SLOT_COUNT]>
```

Every build of a gun worth checking: every sight it takes, with each barrel and muzzle
device (they move the front post and stand in front of it), and with each underbarrel
part, magazine and stock.

```rust
pub fn sight_faults(
    def: &WeaponDef,
    equipped: &[u8; SLOT_COUNT],
    model: &BlockModel,
) -> Vec<String>
```

Everything wrong with the sight picture of `model`, which must be `def` built with
`equipped` (it may carry extra dressing on top, such as mods or enhancement hardware).
Empty when the sights are right:

* the rear notch's two posts are the same height, either side of the front post, and the
  front post (or the optic's dot or lens) and the rear sight are level with each other
  and on the view axis once turned by the aim-down-sights rotation, with no cant;
* looking from the eye, the front post's tip and both rear posts are in plain view;
* nothing but the sights themselves touches the line between the rear sight and the
  front post (or through the optic), and nothing pokes up into the sight picture above
  that line or past the front post, out to the muzzle and beyond.


## `oz_core::spread`

Shares a big job out over the processor's cores.

```rust
pub fn spread<T: Send>(n: usize, make: impl Fn(usize) -> T + Sync) -> Vec<T>
```

`make(0), make(1), ... make(n - 1)`, in that order, worked out on every core at once.


## `oz_core::spring`

A spring for what is held or worn: it goes to where it should be, and may go a little past.

```rust
pub struct Spring {
    pub value: f32,
    pub velocity: f32,
}
```

How far something is from its rest, and how fast it is going.

* `pub fn update(&mut self, target: f32, stiffness: f32, damping: f32, dt: f32) -> f32` - Goes on for `dt` seconds. `stiffness` sets the speed, `damping` below 1 overshoots a little.


## `oz_core::strokes`

Lettering drawn as strokes on a small grid: thickened into a real font here, or drawn
straight onto a picture by whoever needs small signs and labels.

```rust
pub const STROKES: &[(char, &str)];
```

Paths of points on a grid, two digits each (`x` 0-4, `y` 0-6 up from the baseline,
`a` = one below it), parted by spaces.

```rust
pub const SMALL: &[(char, &str)];
```

Small letters, and signs only code has: [`build_plain`] uses them.

```rust
pub fn paths(ch: char) -> Option<impl Iterator<Item = Vec<Vec2>>>
```

A letter's strokes on the grid, for whoever draws letters without a font. Small letters are
the same as capitals; an unknown one is `None`.

```rust
pub fn width(ch: char) -> f32
```

How far a letter reaches to the right on the grid.

```rust
pub fn long(text: &str, weight: f32) -> f32
```

How wide words are, for letters one unit tall, in the font [`build`] makes with that weight.

```rust
pub fn build(family: &str, weight: f32, lean: f32) -> Vec<u8>
```

`weight`: stroke width in font units. `lean`: sideways per unit of height.

```rust
pub fn build_plain(family: &str, weight: f32, even: bool) -> Vec<u8>
```

Letters for reading rather than for show: small ones too. `even`: all as wide as each other,
as code wants them.


## `oz_core::swing`

How a blow with something in the hand goes through the air, as whoever swings it sees it:
drawn back, through what it hits, and home again, by the same clock the rules strike by.

```rust
pub enum Way {
    /// From the right, or from the left, across.
    Right,
    Left,
    /// Down from above, and down with everything one has.
    Over,
    Slam,
    Up,
    Thrust,
    /// Once round.
    Spin,
}
```

The way a blow goes.

```rust
pub struct Pose {
    pub at: Vec3,
    /// Yaw (left), pitch (up), and roll of the wrist, in degrees.
    pub turn: Vec3,
}
```

Where a hand is before the eye, and how what it holds is turned. The thing points along -Z.

* `pub fn to(self, other: Self, t: f32) -> Self` - Part of the way to another one.
* `pub fn mirror(self) -> Self` - The same, by the other hand.
* `pub fn quat(self) -> Quat` - How it is turned.

```rust
pub const fn pose(x: f32, y: f32, z: f32, yaw: f32, pitch: f32, roll: f32) -> Pose
```

A pose from its parts.

```rust
pub const DRAWS: f32 = 0.58;
```

The share of the wind-up spent drawing back; the rest of it is the blow coming.

```rust
pub fn blow(way: Way, long: bool) -> [Pose; 3]
```

Drawn back, where it lands, and where it ends. A long thing is drawn back farther.

```rust
pub fn swing(
    home: Pose,
    [back,
    mid,
    end,
    ]: [Pose; 3],
    t: f32,
    wind: f32,
    rest: f32,
) -> Pose
```

Where it is `t` seconds into a blow that takes `wind` seconds to land and `rest` to be over.


## `oz_core::synth`

Procedural sound effects. No audio files ship with the game.

[`render_in`] makes a [`Clip`]; [`Clip::wav`] wraps it in a WAV container so any audio
backend can decode it. The recipes are kept by what they are: [`guns`], [`foley`] (hands,
feet and things), [`voices`], [`signals`] (what the game says), [`places`] (loops) and
[`engines`], all made with the tools in [`kit`]. Each sound is then brought to the level
[`Sfx::level`] gives it, which is where the mix is made.

```rust
pub fn loudness(samples: &[f32], rate: u32, channels: usize) -> f32
```

How loud it seems (dB): the loudest twentieth of a second, without what small speakers and
ears let go of.

```rust
pub const SAMPLE_RATE: u32 = 44_100;
```

```rust
pub enum Sfx {
    /// Weapon report, as `WeaponDef::sound` has it.
    Shot(Voice),
    /// The same with a suppressor on.
    ShotQuiet(Voice),
    /// What the surroundings give back of a shot or a blast: a small gun's, a rifle's, a big
    /// gun's, an explosion's (0..=3).
    Tail(u8),
    Reload,
    DryFire,
    Hit,
    Kill,
    Explosion,
    EnemyShot,
    EnemyDeath,
    Hurt,
    UiMove,
    UiAccept,
    UiDeny,
    Buy,
    Build,
    Mine,
    OreGet,
    Horn,
    /// Won (or morning): brass, opening out.
    Dawn,
    /// Lost: brass, going down.
    Dusk,
    Alarm,
    /// A step on grass or earth.
    Step,
    /// Heavy landing after a jump or fall.
    Land,
    /// Weapon swap.
    Swap,
    /// A distant machine call in the dark.
    Growl,
    /// Headshot kill: a bright metallic ding.
    Headshot,
    /// Killstreak earned: a rising fanfare.
    Streak,
    /// Medal popup (double kill, revenge...): a short chime.
    Medal,
    /// A jet screaming overhead (airstrike).
    Jet,
    /// Low health.
    Heartbeat,
    /// Recon drone / UAV online.
    Radar,
    /// Crouched or careful steps.
    StepSoft,
    /// What a sprint adds to a step: weight, and kit bouncing.
    StepHeavy,
    /// Steps on boards.
    StepWood,
    /// Steps on roads, paving and concrete.
    StepStone,
    /// Steps on plate and grating.
    StepMetal,
    /// Wading.
    StepWater,
    /// Crawling while prone.
    Crawl,
    Jump,
    /// Gear and cloth rustle (aiming, changing stance).
    Cloth,
    /// Pushing through a bush: loud enough to give you away.
    Rustle,
    MagOut,
    MagIn,
    /// Bolt / charging handle racked.
    Bolt,
    /// A spent casing tinkling on the ground.
    Shell,
    /// A round passing close by.
    Whizz,
    ImpactDirt,
    ImpactConcrete,
    ImpactWood,
    /// A round hitting a robot.
    ImpactMetal,
    Ricochet,
    PinPull,
    Throw,
    SmokeHiss,
    /// Ears ringing after a flashbang.
    FlashRing,
    Shatter,
    /// Metal tearing as a limb comes off.
    LimbOff,
    /// Parts clattering down.
    Debris,
    Thunder,
    DoorOpen,
    DoorBreak,
    /// Loops.
    Surf,
    NightDrone,
    Rain,
    /// The same rain from under a roof.
    RainRoof,
    Wind,
    /// The quiet of a room.
    RoomTone,
    /// The menu's music.
    Theme,
    /// A rocket's motor (loop).
    RocketFly,
    /// A killstreak drone's rotors (loop).
    DroneBuzz,
    /// A bird somewhere (one-shot).
    Birds,
    /// A crisp metallic tick for each hit you land.
    HitTick,
    /// A heavy thunk and a bright chime: you got the kill.
    KillConfirm,
    /// The low, rolling body of a big explosion.
    Rumble,
    /// The sharp crack and crackle of an explosion close by.
    Crack,
    /// Kill confirm for a headshot: the thunk, then a high ringing ping.
    KillHeadshot,
    /// A grenade or canister skipping off the ground.
    Clink,
    /// A robot's systems winding down as it dies.
    PowerDown,
    /// A heavy metal body hitting the ground.
    BodyFall,
    /// A quiet crackle from heat on a player.
    BurnSizzle,
    /// A cartridge seats under the loading gate.
    ShellInsert,
    /// A spitter hawking up acid, and the glob bursting.
    Spit,
    /// A shrieker's scream: a torn, warbling siren.
    Shriek,
    /// A leaper coiling to pounce: a hiss of hydraulics.
    Pounce,
    /// Far off in the dark: a husk's long, broken moan.
    Moan,
    /// Old metal creaking in the wind.
    Creak,
    /// Something heavy dropped somewhere out of sight.
    Clang,
    /// Seeing stars: a twitter of little chirps, round and round.
    Dizzy,
    /// A dead husk's TV screen going off: a falling whine and a pop.
    ScreenOff,
    /// Metal dragged along the floor: a crawler hauling itself, a limper's foot.
    Scrape,
    /// A husk's idle voice: a wet, clicking mechanical burble.
    HuskGrowl,
    /// A husk's bark as it swings.
    HuskScream,
    /// A husk's dying cry: a voice box winding down.
    HuskDeath,
    /// A tank or field gun going off.
    CannonShot,
    /// The next shell rammed home and the breech shut.
    Breech,
    /// A heavy hatch or car door.
    Hatch,
    /// A seeker looking, one that has found something, and what a pilot hears of it.
    SeekerTick,
    SeekerLock,
    LockWarning,
    Flares,
    /// Engines (loops, three takes: ticking over, working, flat out): a car's four cylinders, a
    /// carrier's diesel, a tank's. See [`engines`].
    EngineLight,
    EngineDiesel,
    EngineTank,
    /// Track links slapping down one after another (loop).
    Tracks,
    /// Rotors (loops): a small one buzzing round, a big one beating the air; and a jet's roar.
    RotorLight,
    RotorHeavy,
    JetEngine,
    /// A parachute snapping open.
    ChuteOpen,
    /// An engine turned over until it catches: a car's, a big diesel's.
    StartLight,
    StartHeavy,
}
```

* `pub fn looping(self) -> bool`
* `pub fn musical(self) -> bool` - A tune or a tone: always at its own pitch and level.
* `pub fn footfall(self) -> bool` - Feet, whatever is under them.
* `pub fn loud(self) -> bool` - Guns and bombs: what drowns out everything else.
* `pub fn all() -> Vec<Sfx>` - Every sound effect, what is needed first at the front.
* `pub fn variants(self) -> u32` - How many differently seeded takes to render, so repeats never sound identical.
* `pub fn takes(self, space: Space) -> u32` - And how many of them in `space`: further off they are harder to tell apart, and longer.
* `pub fn spaces(self) -> &'static [Space]` - The places it is made for: where it is heard changes how it sounds.
* `pub fn carry(self) -> f32` - How far it carries: metres to where it is down to about half. Feet stay close, guns are heard across the valley.
* `pub fn level(self) -> f32` - How loud it is made ([`loudness`], dB). This is the mix: everything else only turns it down.

```rust
pub enum Space {
    /// Outdoors, nearby.
    Open,
    /// Between houses.
    Street,
    /// Indoors.
    Room,
    /// Across the street or behind a wall: the edge is gone and the echo has caught up.
    Mid,
    /// Far away: dull, softer, with a long rolling tail.
    Far,
}
```

Where a sound is heard, which changes how it sounds.

* `pub fn next_best(self) -> Option<Self>` - What to make do with when a sound is not made for this place.

```rust
pub struct Clip {
    pub samples: Vec<f32>,
    pub rate: u32,
    /// 2: left and right in turn.
    pub channels: u16,
}
```

A finished sound.

* `pub fn wav(&self) -> Vec<u8>` - 16-bit WAV file bytes.

```rust
pub fn render_in(sfx: Sfx, take: u32, space: Space) -> Clip
```

One take of a sound in a given place.

```rust
pub fn stereo_wav(samples: &[f32], rate: u32) -> Vec<u8>
```

Left and right by turns, as a file that anything can play.


## `oz_core::synth::engines`

Engines, rotors, jets and tracks, modelled on how they make their noise.

An engine is its cylinders: each lets go a pulse of hot gas once in two turns, a little
differently every time, into the exhaust of its bank. The pipe sends part of every pulse back
up and rings with it, the silencer and the hull take the edge off, and over that come the
knock of the injection, the breath of the intake and the turbo. What makes an engine sound
like *that* engine is what does not change with its speed (pipe, hull, knock), so one sound
played faster and slower is never right: every engine is made at three speeds ([`Rig::rpm`]),
and the game blends from one to the next.

```rust
pub const SAMPLE_RATE: u32 = 22_050;
```

(Nothing an engine does is up where a higher one would show.)

```rust
pub struct Rig {
    /// Turns a minute of its three recordings: ticking over, working, flat out.
    pub rpm: [f32; 3],
    // and private fields
}
```

What an engine is.

* `pub fn blend(&self, rpm: f32) -> [(f32, f32); 3]` - How its recordings make up the sound at `rpm`: how fast each plays, and how loud.

```rust
pub fn rig(sfx: Sfx) -> Rig
```

The engine behind a sound.

```rust
pub struct Gearbox {
    pub rpm: f32,
    /// 0 coasting or idling, 1 pulling for all it is worth.
    pub load: f32,
    // and private fields
}
```

The gears of something on wheels or tracks, and how fast its engine turns.

* `pub fn new(rig: &Rig) -> Self`
* `pub fn step(&mut self, rig: &Rig, gears: usize, k: f32, push: f32, turn: f32, dt: f32)` - `k`: how fast it goes, of what it can do; `push`: how hard it speeds up, 0..=1; `turn`: how hard it turns on its tracks.


## `oz_core::particles`

A small CPU particle system: data-driven emitters, a fixed-capacity pool, and nothing
engine-specific, so it runs (and is tested) without a renderer. The client draws the pool
as camera-facing quads in two batched meshes (glowing and plain); see
`oz_client::particles`.

An [`Emitter`] describes one kind of puff (sparks, flame, smoke, acid, dust...): how many,
how fast and which way, how long they live, how big and what colour at birth and at death,
gravity and drag. [`Particles::burst`] spawns a burst of one at a point, aimed along a
direction; [`Particles::step`] moves everything on.

```rust
pub enum Blend {
    /// Adds light: sparks, fire, beams, energy.
    Glow,
    /// Covers what is behind it: smoke, dust, goo.
    Plain,
}
```

How a particle is blended when drawn.

```rust
pub struct Emitter {
    /// Particles per burst (min, max).
    pub count: (u16, u16),
    /// Launch speed in m/s (min, max).
    pub speed: (f32, f32),
    /// Half-angle of the launch cone round the burst direction, in radians (PI = all round).
    pub cone: f32,
    /// Spawn anywhere within this radius of the burst point.
    pub spread: f32,
    /// Seconds (min, max).
    pub life: (f32, f32),
    /// Quad size in metres at birth and at death.
    pub size: (f32, f32),
    /// Linear RGBA at birth and at death (glow colours can go past 1).
    pub color: ([f32; 4], [f32; 4]),
    /// Acceleration along +Y in m/s² (negative falls, positive rises).
    pub gravity: f32,
    /// Fraction of speed lost per second.
    pub drag: f32,
    /// Bounce off the floor (`floor` passed to [`Particles::burst`]) instead of sinking.
    pub bounce: bool,
    pub blend: Blend,
    /// Fraction of its life spent fading in from clear (0: born at full strength).
    pub fade_in: f32,
}
```

One kind of particle burst.

```rust
pub struct Particle {
    pub pos: Vec3,
    pub vel: Vec3,
    pub age: f32,
    pub life: f32,
    pub size: (f32, f32),
    pub color: ([f32; 4], [f32; 4]),
    pub gravity: f32,
    pub drag: f32,
    pub floor: Option<f32>,
    pub blend: Blend,
    pub fade_in: f32,
    /// A per-particle random in 0..1 (for spin and flicker).
    pub seed: f32,
}
```

One live particle.

* `pub fn t(&self) -> f32` - 0 at birth, 1 at death.
* `pub fn size_now(&self) -> f32`
* `pub fn color_now(&self) -> [f32; 4]`

```rust
pub struct Particles {
    pub live: Vec<Particle>,
    pub capacity: usize,
    // and private fields
}
```

The pool. Oldest particles give way when it is full.

* `pub fn new(capacity: usize) -> Self`
* `pub fn burst(&mut self, emitter: &Emitter, at: Vec3, dir: Vec3, scale: f32, floor: Option<f32>)` - Spawns one burst of `emitter` at `at`, aimed along `dir`, scaled by `scale` (count and size). `floor`: a height to bounce on (or sink into) if the emitter bounces.
* `pub fn line(&mut self, emitter: &Emitter, from: Vec3, to: Vec3, per_metre: f32)` - Spawns particles along a line (a beam, a trail): `per_metre` bursts' worth.
* `pub fn step(&mut self, dt: f32)` - Moves everything on by `dt` seconds and drops the dead.


## `oz_core::particles::preset`

Ready-made emitters.

```rust
pub const SPARKS: Emitter;
```

Hot metal sparks that arc down and bounce.

```rust
pub const IMPACT: Emitter;
```

A small puff of sparks where a bullet hits a wall.

```rust
pub const FIREBALL: Emitter;
```

Rolling fire at the heart of an explosion.

```rust
pub const EMBERS: Emitter;
```

Embers thrown out of an explosion or a fire.

```rust
pub const FLAME: Emitter;
```

A brazier's flame: short tongues licking up.

```rust
pub const ZAP: Emitter;
```

Electric crackle (arc chains, volt bursts, tesla weapons).

```rust
pub const BEAM: Emitter;
```

Shed along a laser beam.

```rust
pub const SOLAR: Emitter;
```

Solar motes for the sun staff.

```rust
pub const PLASMA: Emitter;
```

Violet plasma (graviton orbs, reforged shots).

```rust
pub const ACID: Emitter;
```

Glowing green acid droplets.

```rust
pub const SMOKE: Emitter;
```

Smoke rising off a blast.

```rust
pub const SCRAP: Emitter;
```

Scrap, oil and grit thrown off a husk as it comes apart.

```rust
pub const MIST: Emitter;
```

A bank of low ground mist: huge, faint, slow, fading in and out.

```rust
pub const DUST: Emitter;
```

Dust kicked up off the floor (landings, pounces, rubble).


## `oz_core::texture`

Procedural surface textures: brick, concrete, corrugated sheet, tread plate, planks,
sandstone blocks and the rest, generated in code like everything else (no image files).

A [`Surface`] is a kind of finish. Every [`crate::model::Paint`] picks one (see
`Paint::surface`), so a game gets textured walls just by painting them. Each surface is a
tileable square of [`SIZE`] pixels covering [`Surface::tile`] metres, made of two maps:

* **detail**: a colour *multiplier* (128 = unchanged), so one brick texture serves red
  brick and grey brick alike; the paint stays the colour, the texture adds the courses,
  the stains and the chips;
* **normal**: a tangent-space normal map built from the same height field, so mortar
  lines, rivets and plank gaps catch the light;
* **gloss** (the detail map's alpha): how polished each texel is, so glazed tiles, bare
  metal, varnished boards, wet mud and puddles in the asphalt catch the lamps while
  grout, rust and dry dirt stay matt.

The client projects them in world space (triplanar), so nothing needs UV coordinates:
any box, hull or terrain chunk can be textured.

```rust
pub const SIZE: usize = 128;
```

Pixels along each side of a surface texture.

```rust
pub enum Surface {
    Plain,
    Brick,
    Concrete,
    /// Painted metal eaten by rust.
    Corroded,
    /// Corrugated sheet metal.
    Sheet,
    /// Diamond tread plate.
    Tread,
    /// Bolted panels with seams and rivets.
    Panel,
    /// Grimy dark metal, scratched.
    Grime,
    Planks,
    Ground,
    Plaster,
    /// Painted surfaces, chipped and scuffed.
    Chipped,
    Tiles,
    Fabric,
    Foliage,
    /// Rough-cut stone blocks.
    Stone,
    /// Great sandstone blocks, weathered.
    Sandstone,
    /// Sandstone carved with glyphs.
    Glyphs,
    Asphalt,
    /// Wind-rippled sand.
    Sand,
    /// Speckled vinyl flooring, scuffed and polished.
    Lino,
    /// Planed, varnished joinery: a fine grain, no gaps.
    Grain,
    /// Glazed enamel and porcelain.
    Enamel,
    /// Papered or painted walls: a faint stripe.
    Paper,
    /// Fine soil, trodden and stony in patches: quiet enough to be seen from high above.
    Soil,
    /// Snow packed by the wind, with a crust.
    Snowpack,
    /// Lake ice: smooth, cracked, bubbles under it.
    Ice,
    /// Cooled lava: a black crust broken into plates.
    Basalt,
    /// Straw or palm leaves laid in rows.
    Thatch,
    /// Round logs, one on the other.
    Logs,
    /// Rounded paving stones, no two alike.
    Cobble,
    /// Polished stone with veins.
    Marble,
    /// Short grass and moss.
    Turf,
    /// Mud plaster with straw in it, smoothed by hand.
    Adobe,
    /// Desert rock in bands, worn by the wind.
    RedRock,
    /// Canes side by side, with their joints.
    Bamboo,
    /// Bare rock of a hillside: slabs and splits, no two alike.
    Crag,
    /// Fine sand the sea has washed flat, with shells and wrack in it.
    Strand,
    /// Fallen leaves, needles and twigs over dark earth.
    Litter,
    /// Loose stones of every size.
    Scree,
}
```

A kind of finish. Layer 0 ([`Surface::Plain`]) means "no texture".

* `pub const ALL: [Surface; 40]`
* `pub fn layer(self) -> u32` - Its layer in the texture array.
* `pub fn tile(self) -> f32` - Metres one tile of the texture covers.
* `pub fn loose(self) -> bool` - It has no courses, boards or seams: pieces of it may lie anywhere, so that no two places have the same stain. What is laid in rows has to stay in them.

```rust
pub struct SurfaceMaps {
    pub detail: Vec<[u8; 4]>,
    pub normal: Vec<[u8; 4]>,
}
```

One generated surface: `detail` and `normal`, each `SIZE * SIZE` RGBA texels, rows first.

```rust
pub fn generate(surface: Surface) -> SurfaceMaps
```

Generates one surface's detail and normal maps.

```rust
pub fn downsample(src: &[[u8; 4]], size: usize, normals: bool) -> Vec<[u8; 4]>
```

Halves a square RGBA image (box filter); normals are renormalised.


## `oz_core::ttf`

Writes TrueType fonts, so a game can draw its own lettering in code.

```rust
pub const EM: u16 = 1000;
```

Font units per em.

```rust
pub struct Glyph {
    pub advance: u16,
    /// Closed outlines in font units, y up from the baseline, each going clockwise.
    /// They may overlap.
    pub contours: Vec<Vec<(i16, i16)>>,
}
```

One character's outline.

* `pub fn from_rects(advance: u16, rects: &[(i16, i16, i16, i16)]) -> Self` - From rectangles (x0, y0, x1, y1).

```rust
pub fn build(family: &str, glyphs: &[Glyph], mut map: Vec<(u16, u16)>) -> Vec<u8>
```

A font file. `glyphs[0]` is what missing characters show; `map` is (character, glyph).


## `oz_core::weapon_progression`

Repeatable weapon upgrades with finite gameplay multipliers.

```rust
pub const MAX_APPEARANCE: u8 = 10;
```

The last distinct look an upgraded gun reaches (see [`WeaponProgression::appearance`]).

```rust
pub enum UpgradeTrack {
    Firepower,
    Capacity,
    Reload,
    Handling,
    Cadence,
    Accuracy,
}
```

* `pub const ALL: [Self; 6]`
* `pub const fn name(self) -> &'static str`
* `pub fn multiplier(self, level: u32) -> f32`

```rust
pub struct WeaponProgression { /* private fields */ }
```

* `pub fn level(self, track: UpgradeTrack) -> u32`
* `pub fn total(self) -> u32`
* `pub fn appearance(self) -> u8` - A small set of model variants covers all possible levels: the gun keeps changing look for a long while, up to [`MAX_APPEARANCE`].
* `pub fn multiplier(self, track: UpgradeTrack) -> f32`
* `pub fn quote(self, track: UpgradeTrack, count: u8) -> Option<UpgradeQuote>` - Quotes an atomic purchase at today's price, including each successive stage.

```rust
pub struct UpgradeQuote {
    pub after: WeaponProgression,
    pub cost: u32,
}
```


## `oz_core::worldgen`

Procedural maps.

A [`World`] is generated from a [`WorldRecipe`] and is fully deterministic:
host and clients only exchange the recipe, never geometry. [`Layout`] picks
the generator: archipelagos (one home island, outlying islets joined by
sandbars) for co-op, and towns for versus - the random town, which rolls a
[`Theme`] from its seed (suburbs, desert outpost, farmland, industrial
town, woods park) so everything on the map belongs together, and the fixed
maps (Crossroads, Dockyard, Office Tower, Space Station, Mountainside), and
the small and medium street-grid towns ([`MapSize`] groups them for the lobby).
Every generator fills in the same [`World`] struct to work with the rest of
the engine.

The pieces live in submodules: `shapes` (building shapes, roofs,
silos, towers, fences, furniture), `themes` (the random town per theme),
`office`, `station` and `mountain` (the big fixed maps).

```rust
pub struct Finding {
    pub rule: &'static str,
    pub at: Vec2,
    pub what: String,
}
```

One broken placement rule.

```rust
pub struct Pose {
    pub from: Vec2,
    pub to: Vec2,
    pub yaw: f32,
}
```

Where something drawn at `from` on the drawing board stands, and how far it is turned.

* `pub fn world(&self, p: Vec2) -> Vec2`
* `pub fn plan(&self, p: Vec2) -> Vec2`

```rust
pub struct Stroke {
    pub a: Vec2,
    pub b: Vec2,
    pub r: f32,
    pub s: f32,
}
```

A stroke of open ground from `a` to `b`, `r` to either side at `a` and `s` at `b` (a round
clearing when they meet).

* `pub fn distance(&self, p: Vec2) -> f32` - How far outside it `p` is (negative inside).

```rust
pub struct Land {
    pub ground: f32,
    /// How high the cliffs stand, and how thick the land is round everything cut into it.
    pub cliff: f32,
    pub thick: f32,
    pub beyond: Beyond,
    /// Raggedness of the edges, in metres.
    pub rough: f32,
    /// Open ground, and how high it rolls.
    pub open: Vec<Stroke>,
    pub humps: f32,
    /// Where husks wait and walk in, behind the windows.
    pub pockets: Vec<Stroke>,
    pub shores: Vec<Shore>,
    /// Footprints of buildings: (rectangle on the board, pose).
    pub sites: Vec<((f32, f32, f32, f32), Pose)>,
    /// Kept level: whatever stands in the open, (where, how far round it).
    pub level: Vec<(Vec2, f32)>,
    /// Crags and hills on top of the cliffs, (where, how far they spread, how high).
    pub peaks: Vec<(Vec2, f32, f32)>,
    /// Gullies through the cliffs under the bridges, (where, how high the ground may be).
    pub gullies: Vec<(Stroke, f32)>,
    /// Trodden paths.
    pub trails: Vec<Stroke>,
    /// Colours (sRGB): open ground, trodden paths, bare rock, what grows on top, the shore.
    pub colors: [[f32; 3]; 5],
}
```

The shape of a horde map's ground (see the module's notes).

* `pub fn depth(&self, seed: u64, p: Vec2) -> f32` - How far into the rock `p` is: 0 or less on open ground.
* `pub fn color(&self, depth: f32, p: Vec2, y: f32, up: f32, water: f32) -> [f32; 3]` - What the ground looks like at `p`, `y` up with its normal's upward part `up`.
* `pub fn height(&self, seed: u64, water: f32, p: Vec2) -> f32`

```rust
pub struct Lane {
    pub a: Vec2,
    pub b: Vec2,
    pub width: f32,
    pub paint: Paint,
    pub lines: bool,
}
```

A road as [`World::road`] asked for it, kept until the map is paved.

* `pub fn along_x(&self) -> bool`
* `pub fn rect(&self) -> (Vec2, Vec2)` - The paved rectangle, (low corner, high corner).
* `pub fn pavement(&self) -> bool` - A pavement: a narrow concrete strip, drawn raised a kerb's height.
* `pub fn carriageway(&self) -> bool` - Wide enough to drive and park on.
* `pub fn covers(&self, p: Vec2, r: f32, slack: f32) -> bool` - Does a disc at `p` of radius `r` reach more than `slack` onto it?

```rust
pub enum Theme {
    Suburbs,
    DesertOutpost,
    Farmland,
    Industrial,
    WoodsPark,
    /// Extraction's neon city (see `city`). Never rolled for a random town: only
    /// [`super::Layout::Metropolis`] builds it.
    Metropolis,
}
```

The look of a random town.

* `pub const ALL: [Theme; 5]`
* `pub fn from_seed(seed: u64) -> Theme` - The theme a random town's seed rolls.
* `pub fn title(self) -> &'static str`
* `pub fn blurb(self) -> &'static str`

```rust
pub const SILL: f32 = 1.0;
```

Window openings: sill and top above the floor, and width.

```rust
pub struct HordeZone {
    pub name: &'static str,
    /// Its rooms: rectangles, (x0, x1, z0, z1), each as it was drawn and how it stands.
    pub rooms: Vec<((f32, f32, f32, f32), Pose)>,
    /// Its open ground.
    pub open: Vec<Stroke>,
    /// The heights it spans, (bottom, top), when it is a storey of a building.
    pub levels: Option<(f32, f32)>,
    /// Long walls that its open ground stops at, (from, to, which way is out).
    pub fronts: Vec<(Vec2, Vec2, Vec2)>,
}
```

A place that opens as a whole: a building (or a storey of one), a yard, a clearing, a path.
Zone 0 is where the squad starts.

* `pub fn distance(&self, p: Vec2) -> f32` - How far outside this zone's floor plan `p` is (0 or less inside).
* `pub fn contains(&self, p: Vec2) -> bool` - Is `p` over this zone's floor plan (at any height)?
* `pub fn within(&self, p: Vec2, margin: f32) -> bool` - Is `p` over this zone or within `margin` of it?
* `pub fn roofed(&self, p: Vec2) -> bool` - Is `p` in one of its rooms?
* `pub fn point(&self, across: f32, along: f32) -> Vec2` - The point a fraction (0..1) of the way across the zone, both ways (of its room, else across its open ground stroke by stroke, and along each).
* `pub fn holds(&self, p: Vec3) -> bool` - Is `p` in this zone: over its floor plan, and on its storey?

```rust
pub struct HordeDoor {
    /// What blocks the doorway while it is shut.
    pub aabb: Aabb,
    pub zones: (u8, u8),
    pub price: u32,
    /// Rubble rather than a steel shutter.
    pub debris: bool,
    /// The wall it sits in runs along X (else Z).
    pub along_x: bool,
}
```

A buyable door or pile of rubble between two zones.

* `pub fn normal(&self) -> Vec2` - Straight through the doorway, one way.

```rust
pub struct HordeWindow {
    /// Middle of the opening at floor level, in the middle of the wall.
    pub center: Vec3,
    pub along_x: bool,
    /// How far the wall is turned from that.
    pub yaw: f32,
    /// Unit vector out of the building (horizontal, x/z).
    pub out: Vec2,
    /// Where a husk stands inside once through, and outside while tearing at the boards.
    pub inside: Vec3,
    pub outside: Vec3,
    pub zone: u8,
    /// Where husks for this window turn up: out of sight, well outside every zone, with a
    /// clear straight walk in to `outside`.
    pub spawn: Vec3,
    /// How far either side of `spawn` (along the wall) is clear too.
    pub spread: f32,
}
```

A window husks tear their way in through. Players board it back up.

* `pub fn blocker(&self) -> Aabb` - What stops players climbing out (and nothing else).

```rust
pub struct WallBuy {
    /// On the wall face, at chest height.
    pub pos: Vec3,
    /// Out of the wall.
    pub normal: Vec2,
    /// Catalog weapon index (see [`crate::kit::gun`]).
    pub weapon: u8,
    pub price: u32,
    pub zone: u8,
}
```

A chalk outline on a wall: buy the gun, or ammo for it once you own it.

```rust
pub const CHALK_FRAME: Vec2 = Vec2::new(1.6, 0.8);
```

The chalk frame drawn round every wall gun: width along the wall, and height (centred on
[`WallBuy::pos`]).

```rust
pub fn chalk_fit(lo: Vec3, hi: Vec3) -> (f32, Vec3)
```

How to draw a gun model inside its chalk frame: the uniform scale, and the model-space
point that goes at the frame's centre. `lo`/`hi` are the model's bounds (+Y up, -Z the
muzzle; length along Z goes along the wall). Long guns shrink to fit; small ones grow a
little, but not past 1.6 times life size.

```rust
pub struct HordeMachine {
    /// Floor point in front of the machine, where you stand to use it.
    pub pos: Vec3,
    /// The way the machine faces (towards whoever uses it).
    pub facing: Vec2,
    pub zone: u8,
    /// Which perk, for perk machines.
    pub kind: u8,
}
```

A machine standing against a wall:a perk dispenser, a crate spot, the reforge, the switch.

```rust
pub struct HordeTrap {
    /// The live floor, (x0, x1, z0, z1).
    pub floor: (f32, f32, f32, f32),
    /// The switch panel.
    pub panel: HordeMachine,
    pub zone: u8,
    /// The floor is turned this far about its middle.
    pub yaw: f32,
}
```

An arc grate: a floor of live bars husks fry on while it runs, switched on (for points,
once the power is on) at a panel on the wall beside it, then cooling down for a while.

* `pub fn covers(&self, p: Vec2) -> bool`

```rust
pub struct HordeLayout {
    pub name: &'static str,
    pub zones: Vec<HordeZone>,
    pub doors: Vec<HordeDoor>,
    pub windows: Vec<HordeWindow>,
    pub buys: Vec<WallBuy>,
    pub perks: Vec<HordeMachine>,
    /// Where the salvage crate can be; it starts at the first.
    pub crates: Vec<HordeMachine>,
    pub forge: Option<HordeMachine>,
    /// The gun bench in the starting room: endless upgrades for any gun, no power needed.
    pub bench: Option<HordeMachine>,
    /// The mod bench beside it: fit and level up weapon mods.
    pub mod_bench: Option<HordeMachine>,
    /// The generator: crank it (hold Use) to bring the power back.
    pub power: Option<HordeMachine>,
    pub traps: Vec<HordeTrap>,
    /// Relay beacons: switch every one on (a side job) for points and a power-up.
    pub relays: Vec<HordeMachine>,
    /// The three parts of the map's wonder weapon, lying about in far-flung rooms
    /// (`kind` is the part's number).
    pub parts: Vec<HordeMachine>,
    /// Where the wonder weapon is put together once every part is found.
    pub altar: Option<HordeMachine>,
    /// The map's secret: three little curios tucked on shelves and crates in far-apart rooms.
    /// Shoot all three and the map gives something back (see `oz_sim::zombies`).
    pub curios: Vec<Vec3>,
    /// A lighthouse lamp, whose beam the client sweeps round.
    pub beacon: Option<Vec3>,
    /// Ground height of the play area.
    pub ground: f32,
}
```

Everything the horde mode needs to know about a map besides its blocks.

* `pub fn zone_at(&self, p: Vec2) -> Option<u8>` - The zone over a point of the floor plan, if any (the lowest storey, where zones stack).
* `pub fn shut_off(&self, p: Vec3, open: u64) -> bool` - Whether a point is well inside an area whose way in is still closed, with doors `open`.
* `pub fn zone_of(&self, p: Vec3) -> Option<u8>` - The zone a point is in, storey and all.
* `pub fn machines(&self) -> impl Iterator<Item = &HordeMachine>` - Every machine on the map: perks, crate spots, the reforge, the generator, trap panels and relays.
* `pub fn open_zones(&self, open: u64) -> u64` - Zones that are open with doors `open` (a bitmask of door indices) open.

```rust
pub enum Biome {
    EmberAtoll,
    BlackwaterCaldera,
    FrostbiteStation,
    IronShoals,
    SunkenReach,
}
```

* `pub const ALL: [Biome; 5]`
* `pub fn look(self) -> BiomeLook`

```rust
pub struct BiomeLook {
    pub title: &'static str,
    pub blurb: &'static str,
    pub sand: [f32; 3],
    pub grass: [f32; 3],
    pub high: [f32; 3],
    pub horizon: [f32; 3],
    pub zenith: [f32; 3],
    pub water: [f32; 3],
    pub fog: [f32; 3],
    pub palms: usize,
    pub ruins: usize,
}
```

Colours and flavour for a biome. All colours are sRGB in `0..1`.

```rust
pub enum Layout {
    /// A home island ringed by ore-rich islets joined by sandbars.
    Archipelago,
    /// The random town: a big map (about 220 m across) whose [`Theme`] - suburbs, desert
    /// outpost, farmland, industrial town or woods park - is rolled from the seed and sets the
    /// buildings, colours, cover and street pattern. Different every seed.
    Town,
    /// Fixed map: three lanes between the bases - a tight alley, the main street through
    /// the fountain plaza, and a long market lane watched by a three-storey tower.
    Crossroads,
    /// Fixed map: a container yard - corridors of stacked shipping containers, a big
    /// warehouse in the middle, offices on the flanks.
    Dockyard,
    /// Fixed indoor map: a four-storey office block round an atrium - cubicles, glass-walled
    /// offices, meeting rooms, a lobby - with four stairwells, a roof and a plaza outside.
    OfficeTower,
    /// Fixed indoor map: an enclosed station - a hangar and a cargo bay at the ends, airlocks
    /// and corridors to a ring round a two-level hub, labs, quarters and a reactor.
    SpaceStation,
    /// Fixed map on a slope: terraces joined by a switchback road and stairs, cliffs to hold,
    /// a village in the valley and a lodge and radio station on the summit.
    Mountainside,
    /// Horde map: an abandoned foundry at night - a courtyard, a warehouse, offices with the
    /// generator, a furnace hall and a loading dock (see `zombie_maps`).
    CinderWorks,
    /// Horde map: a swamp research station in thick fog - a landing pad, a boardwalk, a
    /// greenhouse, a specimen lab, a pump house and a cold store.
    Blackfen,
    /// A working quay, cargo ships and crane gantries over a tidal channel.
    Shipyard,
    /// A passenger terminal, railcar interiors and two elevated crossings.
    TrainStation,
    /// The small random town (the original Iron Town map): a 5 x 5 grid of lots round a
    /// fountain plaza on an island about 116 m across. Different every seed.
    SmallTown,
    /// The medium random town: the same street grid at 7 x 7 lots, about 175 m across.
    /// Different every seed.
    MediumTown,
    ShipyardSmall,
    ShipyardLarge,
    TrainStationSmall,
    TrainStationLarge,
    /// Horde map: a stepped pyramid in the desert at dusk - a sunken courtyard of sphinxes,
    /// colonnades and tomb halls round it, terraces climbing its faces and the burial chamber
    /// inside (see `zombie_maps`).
    Necropolis,
    /// Horde map: a derelict three-storey hospital on a fog-bound hill (see
    /// `zombie_maps::hospital`).
    Hospital,
    /// Horde map: a big, fog-bound pirate island - a walled harbour town, a beached ghost
    /// galleon, a fort, a manor, a lighthouse and a cavern (see `zombie_maps::island`).
    Isle,
    /// Extraction: a random neon city of skyscrapers on a street grid, with a few towers you
    /// can climb, landing pads for the pickups and an insertion point (see `themes`).
    /// Different every seed.
    Metropolis,
    /// Iron Valley, the battlefield: one set map 600 m across (see `battlefield`).
    Battlefield,
    /// A battlefield six times the size, by the sea: a city, a harbour, towns and a railway.
    BrokenCoast,
    /// A great battlefield (see `battlefield::theatre`): snowbound, split by mountains with
    /// three passes, fjords cutting in from both ends.
    WhiteRidge,
    /// A great battlefield: desert, a white salt pan in a ring of red table mountains.
    DustBasin,
    /// A great battlefield: a black horseshoe round a bay, a volcano pouring lava into it.
    CinderBay,
    /// A great battlefield: a wreath of palm islands round a lagoon, a green peak in the middle.
    CoralRing,
    /// A great battlefield: two cities in autumn woods, a winding channel between them.
    TwinCities,
    /// Forge: a flat square of grass with nothing on it but two bases.
    ProvingField,
    /// Forge: one enormous empty hall with a steel floor, walls and a roof.
    Hangar,
    /// Forge: a raft in the middle of deep water. Whoever falls in is gone.
    OpenSea,
    /// Forge: a flat green meadow, for villages and woods.
    Meadow,
    /// Wild: a river gorge through a red desert plateau, a cliff village and bridges over it.
    RedGorge,
    /// Wild: a fishing village round a horseshoe bay, a lighthouse on the point.
    GullCove,
    /// Wild: a marble quarry, stepping down round a turquoise pool.
    OldQuarry,
    /// Wild: a monastery on top of a peak in the mist, bamboo and terraces below.
    CloudAbbey,
    /// Wild: a research station on a frozen lake in a bowl of snow.
    FrostHollow,
    /// Wild: a stepped temple in a flooded jungle.
    SunkenTemple,
    /// Wild: windmills on rolling downs, lavender and wheat between hedges.
    MillersDowns,
    /// Wild: a power works among basalt columns and streams of lava.
    EmberHollow,
    /// Extraction: two holiday isles round a lagoon, a hotel and a fairground still lit.
    LostResort,
    /// Extraction: a city the forest has taken back, a river down its avenue.
    Greenfall,
    /// Extraction: a dark crater where giant mushrooms glow, a fallen ship in the middle.
    GlowcapDeep,
    /// Horde: a travelling fair left standing in an autumn wood.
    HollowFair,
    /// Horde: a mountain hotel cut off by the snow, round a frozen lake.
    WhiteoutLodge,
}
```

Which generator builds the map.

* `pub fn is_town(self) -> bool` - Built as a town (flat ground, streets, team bases).
* `pub const HORDE: [Layout; 7]` - Horde (round survival) maps.
* `pub const WAR: [Layout; 7]` - The Battlefield mode's maps.
* `pub fn is_war(self) -> bool` - Whether this is one of the Battlefield mode's maps.
* `pub fn stone(self) -> Paint` - What loose rocks and crags are made of here.
* `pub fn leaves(self, roll: i32) -> [Paint; 2]` - The leaves of a tree or bush here, light and dark; `roll` (any whole number) picks one of the kinds that grow together.
* `pub fn floor(self) -> Floor` - What is underfoot here, and so what grows.
* `pub const WILD: [Layout; 8]` - The small maps made as open country: organic ground, winding paths, woods and undergrowth.
* `pub const ROAM: [Layout; 3]` - The open country of Extraction (which has its city besides): wild too, and larger.
* `pub const EXTRACT: [Layout; 4]` - Extraction's maps.
* `pub fn brightest(self) -> f32` - The most daylight there ever is here (1 is noon): some places are always in the dark.
* `pub fn water_glow(self) -> [f32; 3]` - The light the water gives off by itself, where something lives in it.
* `pub fn is_wild(self) -> bool` - Whether this is one of [`Layout::WILD`] or [`Layout::ROAM`].
* `pub fn is_country(self) -> bool` - Whether the map is open country with a coast, roads that wind and things that grow: the battlefields and the small wild maps.
* `pub fn is_great(self) -> bool` - The battlefields four kilometres across.
* `pub fn horde_maps() -> impl Iterator<Item = Self>` - Every horde map, or just the one named in `OZ_MAP` (for testing one while working on it).
* `pub fn is_horde(self) -> bool`
* `pub const VERSUS: [Layout; 22]` - Versus map choices: the random town, then the fixed maps, then the smaller random towns.
* `pub fn transport_size(self, size: MapSize) -> Option<Self>`
* `pub fn is_grid_town(self) -> bool` - The random street-grid towns (a new town every seed, no theme).
* `pub fn size(self) -> MapSize` - Which size class the map belongs to.
* `pub fn title(self) -> &'static str`
* `pub fn blurb(self) -> &'static str` - What a map is like, in a line, for menus. (Empty where the name says it all.)
* `pub fn drowns(self) -> bool` - Deep water all round that nobody can wade: falling in is the end of you.
* `pub fn is_indoor(self) -> bool` - Indoor maps: a roof over nearly all of the play area.

```rust
pub enum MapSize {
    /// About 116 m of play area: the small town, Crossroads, Dockyard.
    Small,
    /// About 145-175 m: the medium town, Office Tower, Space Station.
    Medium,
    /// About 224 m: the themed random towns and Mountainside.
    Large,
}
```

How big a versus map is: the lobby's MAP SIZE setting picks from the maps of one size.

* `pub const ALL: [MapSize; 3]`
* `pub fn title(self) -> &'static str`

```rust
pub enum Weather {
    Clear,
    Overcast,
    Rain,
    Fog,
}
```

Sky and air for a map; purely visual.

* `pub const ALL: [Weather; 4]`
* `pub fn from_seed(seed: u64) -> Weather` - A seed's natural weather (mostly clear).
* `pub fn name(self) -> &'static str`

```rust
pub struct WorldRecipe {
    pub seed: u64,
    pub biome: Biome,
    /// The map spans `[-half_extent, half_extent]` on X and Z.
    pub half_extent: f32,
    /// Terrain grid resolution in metres.
    pub cell: f32,
    pub main_radius: f32,
    pub islets: usize,
    pub layout: Layout,
    pub weather: Weather,
}
```

Everything needed to rebuild a map. This is what travels over the network.

* `pub fn archipelago(seed: u64, biome: Biome) -> Self`
* `pub fn town(seed: u64, biome: Biome) -> Self` - The random town: a big square of land about 230 m across, themed by its seed.
* `pub fn extraction(layout: Layout, seed: u64, weather: Weather) -> Self` - One of [`Layout::EXTRACT`].
* `pub fn metropolis(seed: u64, weather: Weather) -> Self` - Extraction's neon city: new streets and towers every seed.
* `pub fn themed(seed: u64, biome: Biome, theme: Theme) -> Self` - The random town with a chosen theme: the first seed from `seed` on that rolls it.
* `pub fn grid_town(layout: Layout, seed: u64, biome: Biome) -> Self` - A random street-grid town of the given layout ([`Layout::SmallTown`] or [`Layout::MediumTown`]): new streets every seed.
* `pub fn arena(&self) -> f32` - Half the side of the square the fighting happens in (see [`World::arena`]).
* `pub fn battlefield(biome: Biome, weather: Weather) -> Self` - The battlefield, always the same ground.
* `pub fn war(layout: Layout, biome: Biome, weather: Weather) -> Self` - One of the [`Layout::WAR`] maps.
* `pub fn horde(layout: Layout) -> Self` - A horde map with its own look: the foundry under a low night sky, the fen in fog.
* `pub fn preset(layout: Layout, biome: Biome, weather: Weather) -> Self` - A fixed map: the same streets every time (its own seed), in any biome and weather.

```rust
pub struct Island {
    pub center: Vec2,
    pub radius: f32,
    // and private fields
}
```

```rust
pub enum PropKind {
    Palm,
    Rock,
    Ruin,
    Pylon,
    Crate,
    /// A broadleaf tree: trunk and a blocky crown.
    Tree,
    /// A fir: tiers of boughs, snow on them where it lies.
    Pine,
    /// A tree with nothing left on it.
    Bare,
    /// A mushroom as tall as a tree, light under its cap.
    Mushroom,
    /// Waist-high shrubs: hide in them, they stop nothing.
    Bush,
    /// A lamp post.
    Lamp,
}
```

```rust
pub struct Prop {
    pub kind: PropKind,
    /// Ground position.
    pub pos: Vec3,
    pub yaw: f32,
    pub scale: f32,
}
```

* `pub fn solid_half(&self) -> Option<Vec3>` - Axis-aligned collision half-extents, centred at `pos + half.y`. `None` = no collision.

```rust
pub struct Block {
    pub aabb: Aabb,
    pub paint: Paint,
    pub solid: bool,
    /// Not drawn: the stair steps under a sloped roof, which are walked on (and shot, and
    /// hidden behind) but drawn as the smooth roof over them instead.
    pub hidden: bool,
}
```

A piece of architecture: a wall, floor, stair, railing or trim. Solid blocks
are also collision; the rest is decoration. Rendering and collision both
come from this one list, so they can never disagree - except under a sloped
roof (see [`World::roofs`]).

* `pub fn drawn(&self) -> Aabb` - The box as drawn: grown by [`draw_margin`], so a trim, plinth, sign or stripe laid flush on a wall or floor always shows in front of it instead of flickering against it. Collision uses [`Block::aabb`].

```rust
pub fn draw_margin(thickness: f32, paint: Paint) -> f32
```

How much a block `thickness` thick is grown when drawn: a few millimetres, the thinner
the more, so wherever two faces would lie in one plane the thinner piece (the trim on
the wall, the stripe on the floor) is drawn just in front. Thickness picks a 1.5 mm
step; paint picks a 0.05 mm notch within it, so two pieces of different paint never
end up in one plane again.

```rust
pub struct DoorSpec {
    /// Bottom centre of the opening.
    pub center: Vec3,
    /// The wall runs along X (else Z).
    pub along_x: bool,
    pub width: f32,
    pub height: f32,
    /// How far the whole building is turned about the vertical (as [`Aabb::yaw`]).
    pub yaw: f32,
}
```

A doorway that holds a door (it can be opened, closed and blown off).

* `pub fn ways(&self) -> (Vec3, Vec3)` - Which way the wall runs, and which way leads through the door.
* `pub fn squared(&self, p: Vec3) -> Vec3` - Where `p` would be if the building stood square to the world, turned about this door.
* `pub fn placed(&self, p: Vec3) -> Vec3` - The other way round: from the square building to where it really is.

```rust
pub struct WindowSpec {
    pub center: Vec3,
    pub along_x: bool,
    pub width: f32,
    pub height: f32,
    /// The car (an index into [`World::clutter`]) this is a window of, if it is one.
    pub vehicle: Option<u16>,
    /// How far what it is in is turned about the vertical (as [`Aabb::yaw`]).
    pub yaw: f32,
}
```

A glazed window opening.

* `pub fn hit_box(&self, clutter: &[Clutter]) -> (Vec3, Vec3)` - The box a shot must pass through to break this pane: the glass, and for a car's window everything between the glass and the car's skin on that side (a round that hits the car over the bonnet goes on into the windscreen). (Turned about its own middle by [`Self::yaw`].)
* `pub fn ways(&self) -> (Vec3, Vec3)` - Which way the wall runs, and which way leads through the window.

```rust
pub const CAR_WINDOWS: [([f32; 3], bool, f32, f32); 6];
```

A car's windows in its own frame (+Y up, -Z forward, origin at its feet): (bottom centre,
runs along X, width, height) - windscreen, rear window, and two each side.

```rust
pub enum ClutterKind {
    Bin,
    /// Explodes when destroyed.
    Barrel,
    Bench,
    Mailbox,
    /// A parked car: big cover, and it blows up.
    Car,
    Crates,
}
```

Street furniture that can be shot up, knocked over or blown apart.

* `pub fn half(self) -> Vec3` - Collision half-extents along its own axes (unrotated), centred `half.y` above the ground.
* `pub fn health(self) -> f32` - Damage it takes before it breaks.
* `pub fn blast(self) -> Option<(f32, f32)>` - (damage, radius) of the blast when it goes, if it explodes.

```rust
pub struct Clutter {
    pub kind: ClutterKind,
    pub pos: Vec3,
    /// Turned a quarter: its X and Z extents swap.
    pub turned: bool,
    /// Turned besides that about the vertical (as [`Aabb::yaw`]).
    pub yaw: f32,
}
```

* `pub fn half(&self) -> Vec3` - Collision half-extents, before [`Self::yaw`].
* `pub fn center(&self) -> Vec3`

```rust
pub struct Ladder {
    /// Ground point at its foot.
    pub foot: Vec3,
    /// Height of the roof it reaches.
    pub top: f32,
    /// Horizontal direction from the wall out to the climber.
    pub out: Vec2,
}
```

A ladder up an outside wall to a roof.

```rust
pub struct Deposit {
    pub pos: Vec3,
    pub ore: Ore,
    pub amount: f32,
}
```

```rust
pub struct MapLight {
    pub at: Vec3,
    pub paint: Paint,
    pub intensity: f32,
    pub range: f32,
    /// What it does over time; a steady light takes the map's [`crate::lighting::mood`].
    pub flicker: crate::lighting::Flicker,
    /// Whether it may cast shadows when it is one of the nearest (key lights only).
    pub key: bool,
    /// A street lamp: it comes on at dusk and is dark by day.
    pub dusk: bool,
}
```

A static environmental light placed by a map.

```rust
pub struct TerrainChunk {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 4]>,
    /// What lies on it, and how it goes from one into another (see [`cover::code`]).
    pub covers: Vec<[f32; 2]>,
}
```

Flat vertex data for one terrain chunk (non-indexed triangle list, linear RGB colours).

```rust
pub enum AreaKind {
    /// A square or open court people gather in: roads may end here, furniture may stand here.
    Plaza,
    /// A car park, forecourt or driveway: cars park here (lined up with its long side),
    /// roads end here, furniture keeps off.
    Parking,
    /// The landing at the top or foot of a flight of steps, or a ramp: kept clear.
    Steps,
    /// A team base's pad.
    Base,
}
```

What an [`Area`] is for.

```rust
pub struct Area {
    pub lo: Vec2,
    pub hi: Vec2,
    pub kind: AreaKind,
}
```

A rectangle of ground set aside for something (see [`AreaKind`]).

* `pub fn contains(&self, p: Vec2, margin: f32) -> bool`

```rust
pub struct World {
    pub recipe: WorldRecipe,
    pub water: f32,
    pub islands: Vec<Island>,
    pub props: Vec<Prop>,
    pub blocks: Vec<Block>,
    /// Sloped roofs and round caps, drawn smooth over the hidden stair steps that carry
    /// their collision (render only; each just covers its steps' outer corners).
    pub roofs: Vec<Hull>,
    /// The same roofs as walked: smooth slopes over their steps (see [`Ramp`]).
    pub ramps: Vec<Ramp>,
    /// Roads, pavements and painted ground: triangles laid on the terrain (render only).
    pub paving: Vec<(Paint, [Vec3; 3])>,
    /// Small render-only detail in world space - rugs, cushions, books, trims, frames, wires,
    /// flowers, lamps, signs: anything too thin or small to collide with or hide behind. Any
    /// primitive at any angle, merged into the static meshes like the blocks.
    pub dressing: Vec<Part>,
    pub deposits: Vec<Deposit>,
    /// Offshore points around the home island where sea creatures surface.
    pub landings: Vec<Vec2>,
    /// Where the objective (beacon core, flag, payload...) sits.
    pub core: Vec2,
    pub spawn: Vec2,
    /// Flat spots around the core for stations and other mode furniture.
    pub pads: Vec<Vec2>,
    /// Spawn points per team for versus modes (empty on co-op maps).
    pub team_spawns: [Vec<Vec2>; 2],
    /// Exact spots for team spawns that do not stand on the ground (player-built maps).
    pub raised_spawns: Vec<Vec3>,
    pub lights: Vec<MapLight>,
    pub doors: Vec<DoorSpec>,
    pub windows: Vec<WindowSpec>,
    pub ladders: Vec<Ladder>,
    /// Horde maps: zones, buyable doors, barricaded windows, wall buys and machines.
    pub horde: Option<Box<HordeLayout>>,
    /// The battlefield's objectives and vehicles.
    pub war: Option<Box<battlefield::WarLayout>>,
    /// Tufts of grass (render only).
    pub grass: Vec<Vec3>,
    /// The top of the fountain's spout, if the map has one.
    pub fountain: Option<Vec3>,
    /// Open flames (braziers, torches): the client keeps fire particles licking up off them.
    pub flames: Vec<Vec3>,
    /// Flag pole tops (flags wave in the wind).
    pub flags: Vec<Vec3>,
    /// Breakable street furniture.
    pub clutter: Vec<Clutter>,
    /// Places worth going to on the indoor maps - rooms, corridors, upper floors, the roof -
    /// where bots sweep and hostiles hold posts (empty elsewhere: anywhere in the arena will do).
    pub waypoints: Vec<Vec3>,
    /// What the places worth holding are called and where they are (on the wild maps; the
    /// battlefields' are in [`WarLayout::points`]).
    pub places: Vec<(&'static str, Vec2)>,
    /// The random town's theme (`None` on every other layout).
    pub theme: Option<Theme>,
    /// Extraction: where the helicopters set down, in the order they come (the early pickup,
    /// the main one, the last chance). Empty on every other layout.
    pub landing_zones: Vec<Vec3>,
    /// Open ground with a purpose - squares, car parks, driveways, forecourts, stair landings,
    /// base pads: where a road may end, where cars may park (car parks and driveways), and
    /// what street furniture keeps off (landings, driveways).
    pub areas: Vec<Area>,
    /// Street furniture laid as dressing (lamp posts, hydrants, signs, planters, bikes,
    /// bollards, booths, vending machines, billboards, stalls): kind, ground point, radius.
    pub street_items: Vec<(&'static str, Vec2, f32)>,
    /// Half the side of the square the fighting happens in: bots sweep it, hostiles hold posts
    /// in it, loot lies in it.
    pub arena: f32,
    /// Maps cut into the land (see `land`): its shape, how far into the rock each ground point
    /// is, and how many cells at a time each square of ground is drawn in (0: one by one).
    pub land: Option<Box<Land>>,
    // and private fields
}
```

* `pub fn generate(recipe: WorldRecipe) -> World`
* `pub fn drawn(&self) -> &[Part]` - Everything of the map as it is drawn: a part per block, in order, then the dressing, with no two faces of different paint in one plane (see [`crate::flush`]). Worked out once; the background loader does it before the map is needed.
* `pub fn lanes(&self) -> &[Lane]` - Every road, path and pavement laid on the map.
* `pub fn on_lane(&self, p: Vec2, r: f32) -> bool` - Is a disc at `p` (radius `r`) on a road or path (pavements do not count)?
* `pub fn points(&self) -> &[(&'static str, Vec2)]` - The places worth holding, wherever the map has names for them: what they are called and where they are.
* `pub fn height(&self, x: f32, z: f32) -> f32` - Ground height, interpolated exactly like the rendered triangles.
* `pub fn solids(&self) -> impl Iterator<Item = Aabb> + '_` - Every collision box on the map: solid architecture plus props.
* `pub fn surfaces(&self) -> impl Iterator<Item = (Aabb, Material)> + '_`
* `pub fn statics(&self) -> StaticWorld` - Static collision for the whole map: [`Self::solids`] and the roof [`Self::ramps`].
* `pub fn foliage(&self) -> Vec<(Vec3, f32)>` - Leaves that hide what is behind them (but stop no bullets): tree crowns and bushes, as spheres (centre, radius).
* `pub fn molten(&self, p: Vec2) -> Option<f32>` - The surface of the lava at `p`, if there is any: whoever is below it burns.
* `pub fn ground(&self, x: f32, z: f32) -> Vec3`
* `pub fn spawn_feet(&self, at: Vec2) -> Vec3`
* `pub fn allows_spawn(&self, feet: Vec3, headroom: f32) -> bool`
* `pub fn ashore(&self, p: Vec2) -> Vec2` - Which way the nearest shore lies from out in deep water, as the bed of it rises.
* `pub fn offshore(&self, p: Vec2) -> f32` - How far out from the shore of a great battlefield `p` is (0 ashore, and on other maps).
* `pub fn surf(&self, x: f32, z: f32) -> f32` - How much of the open sea's surf reaches the water here: none up a river or on a lake, little over a harbour's wide shallows.
* `pub fn in_bounds(&self, x: f32, z: f32) -> bool`
* `pub fn walkable(&self, x: f32, z: f32) -> bool` - Can a walking character stand here? (Sea creatures ignore this.)
* `pub fn raycast(&self, origin: Vec3, dir: Vec3, max: f32) -> f32` - Distance along a ray until it dips below the terrain, or `max`.
* `pub fn chunks_per_side(&self, chunk_cells: usize) -> usize` - Number of terrain chunks along one axis for a given chunk size (in cells).
* `pub fn chunk(&self, cx: usize, cz: usize, chunk_cells: usize) -> TerrainChunk` - Flat-shaded, vertex-coloured triangles for one chunk of terrain.
* `pub fn plain_chunk(&self, cx: usize, cz: usize, chunk_cells: usize, step: usize) -> (TerrainChunk, f32)` - The same in squares of `step` cells (which has to divide the chunk), for the distance, and how far it is off anywhere. With `step` cells to spare at the map's edge it falls back to single ones.

```rust
pub const WATER_LEVEL: f32 = -0.35;
```

```rust
pub const COVER_HEIGHT: f32 = 1.2;
```

Height of low cover (walls, barriers, parapets): above a crouching robot's head, below a vault.

```rust
pub const WINDOW_SILL: f32 = 1.15;
```

Window sills: crouch below one to hide; vault through it.

```rust
pub const DOOR_WIDTH: f32 = 1.7;
```

A doorway: wide enough for a robot, and a door that swings in it.

```rust
pub const DOOR_HEIGHT: f32 = 2.35;
```

Doorway height.

```rust
pub const DOOR_KEEP_DEPTH: f32 = 1.5;
```

How far out from a doorway, on both sides, furniture is kept clear (see `clear_doorways`).

```rust
pub const DOOR_KEEP_SIDE: f32 = 0.35;
```

How far past each side of a doorway that clear zone reaches.

```rust
pub const STOREY: f32 = 3.2;
```

Storey height of every building: eleven stair steps of 0.29 m.

```rust
pub const WADE_DEPTH: f32 = 0.65;
```

How deep a player may wade before the sea pushes back.

```rust
pub const SWIM_DEPTH: f32 = 1.15;
```

How deep a swimmer hangs in the water.

```rust
pub const MEDIUM_TOWN_SCALE: f32 = 1.5;
```

The medium town is the small town's island and bases, this much further out.

```rust
pub fn srgb_to_linear(c: f32) -> f32
```

```rust
pub fn sky_cubemap(look: &BiomeLook, night: bool, size: u32) -> Vec<u8>
```

RGBA8 sRGB pixels for a skybox cubemap, faces in +X, -X, +Y, -Y, +Z, -Z order: a graded
sky, a glowing sun or a moon and stars, and soft banks of cloud. The faces are painted on a
thread each.


## `oz_core::worldgen::cover`

What lies on the ground: turf, sand, bare rock, fallen leaves. Every corner of the ground has a
share of each, and what is drawn goes from one to the next by degrees, the grass thinning out
into the sand and the rock coming up through both.

```rust
pub const KINDS: usize = 6;
```

How many kinds of cover a map has.

```rust
pub type Shares = [f32; KINDS];
```

How much of each of a map's kinds lies on one spot: what it is mostly, what lies in patches on
that, what is under the trees, what is on the beach, the rock of its slopes, and ice.

```rust
pub const CODED: f32 = 1000.0;
```

A cover's code starts here, so that it is not taken for one texture alone.

```rust
pub const PER_LAYER: u32 = 64;
```

A code is this many times the one texture's layer, and the other's.

```rust
pub fn kinds(layout: Layout, biome: Biome) -> [Surface; KINDS]
```

The six kinds of cover of a map.

```rust
pub fn code(kinds: &[Surface; KINDS], corners: &[Shares; 3]) -> [[f32; 2]; 3]
```

The three corners of a face as the shader reads them: which two kinds it is made of (the same
at all three), and how much of the second there is.


## `oz_core::worldgen::battlefield`

Iron Valley: the battlefield. One fixed map, an island 600 m across, made for big teams and vehicles.

A river runs down the middle and splits round a hill with a ruined fort on it. The two
headquarters are at the west and east ends of the main road, which crosses the river on two
bridges and climbs over the hill through the fort. Four more objectives lie half way out:
the farm and the village on the west side, the factory and the radio station on the east,
each side's pair mirroring the other's (turn the map half round about its middle and the
distances come out the same). Between them: trench lines, shell craters, wire, wrecks,
watchtowers, a crashed transport in the north and an old abbey in the south. It is an
island: beaches, bluffs, rocks and the open sea are where it ends (see [`shore`]).

The ground is worked out by [`Ground`], everything on it by [`World::battlefield`].

```rust
pub const HALF_EXTENT: f32 = 400.0;
```

```rust
pub const ARENA: f32 = 272.0;
```

```rust
pub const CELL: f32 = 1.25;
```

```rust
pub const POINT_REACH: f32 = 14.0;
```

How near an objective's flag you must be to take it.

```rust
pub const POINTS: [(&str, Vec2); 5];
```

The objectives, A to E.

```rust
pub enum VehicleKind {
    /// Four seats, a machine gun on a ring, quick.
    Jeep,
    /// A driver-gunner's cannon and a machine gunner; slow, armoured.
    Tank,
    /// A troop carrier: room for a squad behind armour, autocannon.
    Carrier,
    /// Helicopters: a small quick one, a gunship and a big one for a whole squad.
    Scout,
    Gunship,
    Transport,
    /// A jump jet.
    Jet,
}
```

What a vehicle parked on the map is.

```rust
pub struct VehiclePad {
    pub kind: VehicleKind,
    pub at: Vec2,
    pub yaw: f32,
    pub team: u8,
    /// Which objective it goes with (its index), if any: whoever holds that has it.
    pub post: Option<u8>,
}
```

```rust
pub struct Bridge {
    pub a: Vec2,
    pub b: Vec2,
    pub width: f32,
    pub deck: f32,
}
```

A great map's bridge: from and to, how wide, and how high its deck lies.

* `pub fn along(&self, p: Vec2, slack: f32) -> Option<(Vec2, f32)>` - Where on its middle line somebody at `p` is and how far to the side of it, if they are on it or within `slack` metres of either end.

```rust
pub struct WarLayout {
    /// Objectives in order (A..E): name and flag.
    pub points: Vec<(&'static str, Vec2)>,
    /// Where each team's vehicles stand.
    pub pads: Vec<VehiclePad>,
    /// The great maps' bridges.
    pub bridges: Vec<Bridge>,
}
```

What a battle is fought over and with.


## `oz_core::worldgen::battlefield::coast`

The Broken Coast: a battlefield a mile across, six times the size of Iron Valley.

It is an island (see [`super::shore`]): long shallows to the north, beaches and high bluffs on
the other three sides. A lake in the south
feeds two rivers, which run north either side of a city of skyscrapers and out past a
harbour. West of them lie a farm and a suburb, east of them a railway yard and a factory,
and the radio station looks down on all of it from a hill in the south. The two
headquarters, each with a runway, face each other from the west and east ends of the main
road. An old fort holds the isthmus between the city and the lake.

The big places are whole maps of their own (see [`World::annex`]) or the set pieces of
Iron Valley put down somewhere new ([`World::plot`]); the country between them is made here.

```rust
pub const HALF_EXTENT: f32 = 880.0;
```

```rust
pub const ARENA: f32 = 700.0;
```

```rust
pub const POINTS: [(&str, Vec2); 7];
```

The objectives, A to G.


## `oz_core::worldgen::battlefield::picture`

A battlefield from straight above, for the lobby and for telling the maps apart: drawn from
the lie of the land alone, without building anything.

```rust
pub fn picture(layout: Layout, size: usize) -> Vec<[u8; 3]>
```

`size` by `size` dots (sRGB, row by row from the north) of one of the [`Layout::WAR`] or [`Layout::WILD`] maps.

```rust
pub fn view(layout: Layout, middle: Vec2, half: f32, size: usize) -> Vec<[u8; 3]>
```

The same of the part of it that lies up to `half` metres from `middle`.


## `oz_core::worldgen::battlefield::theatre`

The great battlefields: islands four kilometres across, no two alike.

A [`Design`] says how the land lies (a function each for its height and its coast), what
places there are and which are joined by road. The rest is found by going over that ground:
roads look for the easiest way through the hills and bridge what they cannot go round
(`routes`), towns grow outward along streets that branch off them (`settle`), and then it is
all built, every house facing its own street (`build`). Nothing stands on a grid.

The maps themselves are in `maps`.

```rust
pub struct Scale {
    /// Half the width of the map, and of what is fought over, in metres.
    pub half_extent: f32,
    pub arena: f32,
    /// The size of a square of its ground.
    pub cell: f32,
    /// Fought over with vehicles: motor posts, trenches, craters and beach defences.
    pub battle: bool,
    // and private fields
}
```

How far apart things are on a map: a great battlefield is driven across, a small one walked.

```rust
pub enum Floor {
    Meadow,
    Snow,
    Desert,
    Ash,
    Jungle,
    Autumn,
    /// Bare pale rock with thyme and dry grass in its cracks.
    Stone,
    /// Dark ground where mushrooms grow, and glow.
    Glow,
}
```

What is underfoot in a kind of country, and so what grows there.

```rust
pub fn sky(layout: Layout) -> Option<(f32, [f32; 3])>
```

The noon sun's warmth in kelvin and the colour of the air on one of these maps.

