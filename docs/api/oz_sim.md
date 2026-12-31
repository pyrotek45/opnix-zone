# `oz_sim`

Generated from the source by `cargo run -p api_docs`; do not edit by hand.

## `oz_sim`

`oz_sim` - the authoritative, headless game simulation.

This crate knows nothing about rendering, windows or audio. It runs the
same way inside a single-player game, a listen server ("host"), a
dedicated server, or a unit test. Clients run it too, but with
[`NetRole::Client`]: the authority systems switch off and entities are
driven by snapshots instead.

Games compose a shooter out of these parts:

* [`bots`] - AI players that drive the very same controller as humans.
* [`player`] - input, first-person movement, health and respawn.
* [`weapons`] - data-driven firing: hitscan, projectiles, beams, mods.
* [`combat`] - hits, splash, projectiles and the spatial grid.
* [`enemy`] - catalog-driven AI (melee, ranged, flyers).
* [`structures`] - turrets, walls, drills and ore deposits.
* [`orders`] - every purchase / build / upgrade is a validated [`state::PlayerCommand`].
* [`lagcomp`] - host-side rewind so remote players hit what they saw.
* [`nav`] - walkability grid and A* pathfinding for AI.
* [`versus`] - lobby, teams, bot backfill, scoring and rematches.
* [`objective`] - domination points and search and destroy's bomb and rounds.
* [`net`] - host/client replication on top of `oz_net`.
* [`session`] - starting and tearing down a match.
* [`zombies`] - the horde mode: rounds of husks, points, perks, doors, downs and revives.
* [`custom`] - custom games: twelve games, every rule on a dial, pads on forged maps.
* [`forge`] - building maps together, live, flying or on foot.
* [`share`] - giving custom games and maps to each other, in a lobby or as text.
* [`extraction`] - loot a neon city and get out by helicopter, round after round.

A game mode is "a catalog + rules + a director plugin" (see `games/iron_town`).

```rust
pub enum SimSet {
    /// Receive network traffic.
    Receive,
    /// Authority: process player commands (purchases, builds).
    Orders,
    /// Authority: mode directors, AI, weapons, structures.
    Logic,
    /// Authority: apply hits, deaths, rewards.
    Resolve,
    /// Send snapshots / inputs.
    Send,
}
```

Frame ordering for everything that touches the simulation.

```rust
pub fn authority(role: Res<state::NetRole>) -> bool
```

Run condition: true on machines that own the simulation (offline, host, dedicated).

```rust
pub fn sim_dt(time: &Time) -> f32
```

Clamped frame delta so a hitch never tunnels entities through the world.

```rust
pub struct SimPlugin;
```


## `oz_sim::around`

What stands near a place: things of a map sorted into squares, so that on a map with
thousands of doors, cars and crates nobody has to look at all of them.

```rust
pub struct Cells<T> { /* private fields */ }
```

Things sorted by the squares they stand in.

* `pub fn insert(&mut self, (from, to): (IVec2, IVec2), thing: T)` - Puts `thing` in every square between two corners.
* `pub fn near(&self, at: Vec2, reach: f32) -> impl Iterator<Item = T> + '_` - Everything within `reach` of `at`, and some that is a little further off. (What stands in several squares comes several times.)
* `pub fn along(&self, from: Vec2, dir: Vec2, range: f32) -> impl Iterator<Item = T> + '_` - Everything a ray may touch, nearest squares first, and some that it does not. (What stands in several squares comes several times.)

```rust
pub fn squares_of(b: &Aabb, slack: f32) -> (IVec2, IVec2)
```

The squares a box stands in.

```rust
pub struct SolidGrid { /* private fields */ }
```

Every [`Solid`] of the match by where it stands. Kept by [`track_solids`].

* `pub fn along(&self, from: Vec3, dir: Vec3, range: f32) -> Vec<Entity>` - The solid things a ray may touch, each once.
* `pub fn near(&self, at: Vec3, reach: f32) -> Vec<Entity>` - The solid things about a place, each once.

```rust
pub fn track_solids(
    mut grid: ResMut<SolidGrid>,
    moved: Query<(Entity, &Transform, &Solid), Or<(Changed<Transform>, Changed<Solid>)>>,
    mut gone: RemovedComponents<Solid>,
    solids: Query<(), With<Solid>>,
)
```

Every machine, first thing: sorts in what is new or has moved.

```rust
pub struct Solids<'w, 's, F: QueryFilter + 'static = ()> { /* private fields */ }
```

The solid things of a kind, to be asked for by place. Use this and not a bare query for
anything a player, bot or shot does.

* `pub fn near(&self, at: Vec2, reach: f32) -> impl Iterator<Item = Aabb> + '_` - What stands within `reach` of a place, and some that is a little further off.
* `pub fn along(&self, from: Vec3, dir: Vec3, range: f32) -> impl Iterator<Item = Aabb> + '_` - What a ray may touch, and some that it does not.


## `oz_sim::bots`

AI-controlled players.

A bot is an ordinary player entity plus a [`Bot`] brain. The brain only
ever writes [`PlayerInput`] - the same struct a keyboard or a remote client
fills in - so bots move, crouch, shoot, reload and die through exactly the
same code as humans. They travel with the [`Nav`] pathfinder and fight
with ranges that suit the weapon in their hands.

```rust
pub enum Plan {
    /// Head for where the enemy was last seen or heard.
    Hunt,
    /// No idea where they are: sweep the likely places.
    Search,
    /// Hold a spot, crouched, watching the way they will come (`face` is the yaw to watch).
    Camp { face: f32 },
    /// Come at a known enemy from the side instead of head on.
    Flank,
    /// Stay with the squad leader, in a loose formation.
    Follow,
    /// Hurt: fall back toward friends before fighting again.
    Retreat,
}
```

What a versus bot is up to when it has no one in its sights.

```rust
pub enum Role {
    /// Pushes straight at contacts.
    Rusher,
    /// Holds angles and watches the squad's back.
    Anchor,
    /// Swings wide round contacts.
    Flanker,
}
```

A bot's habits in a group.

```rust
pub struct Bot {
    pub plan: Plan,
    pub role: Role,
    /// Terrorist hunt: a sentry holds a post, sees only what is in front of it, and
    /// reacts to what it hears instead of always knowing where everyone is.
    pub sentry: bool,
    /// A sentry that guards its post (indoors, mostly) rather than patrolling: it turns
    /// watchful at gunfire but only leaves the post for a fight right on top of it.
    pub guard: bool,
    pub post: Vec3,
    /// Objective modes: the point it is going for, and whether to hold it (defend)
    /// rather than take it.
    pub objective: Option<(u8, bool)>,
    /// Holding Use (planting or defusing).
    pub hold_use: bool,
    /// Extraction: a squadmate makes for this point (a pickup) when it has nobody to fight.
    pub rally: Option<Vec3>,
    /// Extraction: no room left in its bag, so valuables are not worth going for.
    pub bag_full: bool,
    // and private fields
}
```

* `pub fn focus_target(&self) -> Option<Entity>`
* `pub fn danger(&self, now: f32) -> Option<(Vec3, usize)>`
* `pub fn describe(&self) -> String` - A one-line account of what the bot is up to, for debugging tests.
* `pub fn under_fire(&self, now: f32, seconds: f32) -> bool` - Under fire within the last `seconds`.
* `pub fn threat_at(&self, now: f32, seconds: f32) -> Option<Vec3>` - The spot it believes it was last shot from, if recent.
* `pub fn sentry(post: Vec3, guard: bool) -> Self` - A terrorist-hunt hostile holding `post`: guarding it, or patrolling round it.
* `pub fn holding(&self) -> bool` - Holding still on purpose: fighting, at cover, camping, planting or defusing, holding a point, or standing guard.

```rust
pub fn gun_value(class: GunClass) -> f32
```

How much use a gun of this class is in a fight (sidearm 1).

```rust
pub fn loot_wish(
    content: &Content,
    player: &Player,
    health: &Health,
    arsenal: &Arsenal,
    feet: Vec3,
    pickups: &[(Vec3, crate::loot::Loot)],
    reach: f32,
) -> Option<(Vec3, f32, bool)>
```

What a bot would most like to pick up of what lies about, and how much it wants it:
ammo when running dry, a better gun when holding a weak one, armour, gear. Returns
(where, value less the walk, whether it means swapping the gun in hand for it).

```rust
pub const SENTRY_GUARD_REACH: f32 = 14.0;
```

Terrorist hunt: how close a noise must be for a guard / a patrol to leave its post and
go to look (further off, it only puts them on their guard).

```rust
pub const SENTRY_PATROL_REACH: f32 = 35.0;
```

```rust
pub struct Noise {
    pub at: Vec3,
    /// Heard by anyone within this distance.
    pub radius: f32,
    /// Who made it. Enemies of this team react to it...
    pub team: u8,
    /// ...unless it is a shout: then this team's own bots hear it (a callout of where an enemy is).
    pub shout: bool,
}
```

Something a bot might hear this frame: gunfire, footsteps, a body falling, a shout.

```rust
pub struct Noises(pub Vec<Noise>);
```

Noises made since the bots last listened (authority only).

```rust
pub fn leaves_between<'a>(
    foliage: impl IntoIterator<Item = &'a (Vec3, f32)>,
    from: Vec3,
    to: Vec3,
) -> bool
```

Does a line of sight pass through leaves? Leaves around the looker do not count:
you can see out of the bush you are hiding in.

```rust
pub fn footstep_radius(stance_now: u8, speed: f32) -> f32
```

How far footsteps carry for a given stance and speed.

```rust
pub const UNSTICK_SIDESTEP: f32 = 1.3;
```

Seconds without headway before a stuck bot steps aside, backs off, and gives up on where it was going.

```rust
pub const UNSTICK_BACK_OFF: f32 = 2.2;
```

```rust
pub const UNSTICK_GIVE_UP: f32 = 3.0;
```

```rust
pub fn unstick(wish: Vec2, stuck: f32, side: f32) -> Vec2
```

Which way a bot that has been getting nowhere for `stuck` seconds tries to move instead of
`wish`: straight on at first, then sideways (`side` picks which), then backwards.

```rust
pub const FIRST_BOT_ID: u8 = 128;
```

First player id used by bots; humans stay below it.

Half of the numbers are people's, and half are bots': enough for two teams of 64 however many
of them are bots. The last number of all is nobody's (`objective::NOBODY`).

```rust
pub const LAST_BOT_ID: u8 = 254;
```

```rust
pub fn spawn_bot(
    commands: &mut Commands,
    ids: &mut NetIds,
    content: &Content,
    rules: &Rules,
    map: &Map,
    rng: &mut SimRng,
    id: u8,
    team: u8,
) -> Entity
```

Spawns a bot on `team` with a random class and random attachments.

```rust
pub struct TeamIntel([Option<(Vec3, f32)>; 2]);
```

The last place each team saw (or heard) an enemy, and when.


## `oz_sim::breakables`

The parts of a map that change as you play: doors, glass and street
clutter.

* **Doors** open and close (walk up and press Use; bots shoulder through
  them) and can be shot or blown off their hinges.
* **Windows** are glass: any bullet or blast through one shatters it - house windows and
  car windows alike (a car's glass goes with the car, too).
* **Clutter** - bins, benches, mailboxes, crate stacks, parked cars and
  barrels - is cover until it is shot apart; barrels and cars explode,
  and one blast can set off the next.

The state of every piece lives in [`MatchState`] (`doors`, `panes`,
`clutter`), so every machine - and anyone joining late - agrees on it.
Each machine spawns the pieces from the map and keeps their collision in
step with that state; only the authority changes it.

```rust
pub const DOOR_REACH: f32 = 2.2;
```

How close you must be to work a door.

```rust
pub struct Door {
    pub index: usize,
    pub hp: f32,
}
```

```rust
pub struct Pane {
    pub index: usize,
}
```

```rust
pub struct ClutterPiece {
    pub index: usize,
    pub hp: f32,
    /// Shot to pieces but still standing: burning down to the bang (seconds left, who did it).
    pub fuse: Option<(f32, u8)>,
}
```

```rust
pub const BURNING: u8 = 1;
```

The clutter state value that means "burning, about to blow" (see [`MatchState::clutter`]).

```rust
pub const COOK_OFF: f32 = 3.5;
```

How long a wrecked car or barrel smokes and burns before it goes up.

```rust
pub struct Trace {
    pub origin: Vec3,
    pub dir: Vec3,
    pub reach: f32,
    pub damage: f32,
    pub by: u8,
}
```

A bullet's path through the world, for breaking what it passes.

```rust
pub fn door_pose(spec: &DoorSpec, open: bool) -> (Vec3, Vec3)
```

Where a door panel sits (bottom centre) and its half extents, closed or swung open.

(The panel is turned with the building it is in, by [`DoorSpec::yaw`].)

```rust
pub fn door_leaf(spec: &DoorSpec, status: u8) -> (Vec3, Vec3)
```

Where a door panel sits and its half extents for a door state: closed across the doorway,
or swung a quarter turn to whichever side it opened to.

```rust
pub fn body_overlaps(
    feet: Vec3,
    height: f32,
    radius: f32,
    bottom: Vec3,
    half: Vec3,
) -> bool
```

Does a body (feet at `feet`, `height` tall, `radius` round) overlap a box standing on
`bottom` (its bottom centre) with half extents `half`?

```rust
pub fn swing_for(spec: &DoorSpec, from: Vec3, bodies: &[Vec3]) -> u8
```

Which way a door should swing open: away from whoever opens it (`from`), unless that
would put the leaf into somebody - then the other way, if that side is clear. Bodies
left overlapping it anyway are pushed clear by the movement code (see
[`crate::player::move_players`]).

```rust
pub fn spawn_breakables(
    mut commands: Commands,
    map: Res<Map>,
    mut state: ResMut<MatchState>,
)
```

Every machine: make the pieces from the map, and size the shared state for them.

```rust
pub fn sync_breakables(
    mut commands: Commands,
    map: Res<Map>,
    state: Res<MatchState>,
    mut doors: Query<
        (Entity, &Door, &mut Transform, Option<&mut Solid>),
        Without<ClutterPiece>,
    >,
    clutter: Query<(Entity, &ClutterPiece), With<Solid>>,
    added: Query<(), Or<(Added<Door>, Added<ClutterPiece>)>>,
    mut last: Local<(Vec<u8>, Vec<u8>)>,
)
```

Every machine: keep collision in step with the shared state.

```rust
pub struct Openings { /* private fields */ }
```

The doors and windows of the map by where they are: neither ever moves.

```rust
pub fn work_doors(
    map: Res<Map>,
    mut state: ResMut<MatchState>,
    mut orders: MessageReader<CommandEvent>,
    players: Query<(&Player, &Transform, &Health, Has<crate::bots::Bot>)>,
    mut fx: MessageWriter<FxEvent>,
    mut openings: Local<Openings>,
)
```

Authority: Use on a door near you opens or closes it; bots push through closed doors.

```rust
pub struct Blasts(pub Vec<(Vec3, f32)>);
```

Explosions this frame, gathered for [`break_things`] (which also causes some).

```rust
pub fn collect_blasts(mut events: MessageReader<FxEvent>, mut blasts: ResMut<Blasts>)
```

```rust
pub fn break_things(
    time: Res<Time>,
    map: Res<Map>,
    statics: Res<crate::session::Statics>,
    content: Res<Content>,
    grid: Res<Grid>,
    mut state: ResMut<MatchState>,
    mut traces: MessageReader<Trace>,
    mut pending: ResMut<Blasts>,
    mut doors: Query<(&mut Door, &Transform, &Solid), Without<ClutterPiece>>,
    mut clutter: Query<(&mut ClutterPiece, &Transform, &Solid), Without<Door>>,
    mut players: Query<
        (&Transform, &mut Health, &mut Player),
        (
            Without<crate::combat::Projectile>,
            Without<crate::structures::Structure>,
            Without<Door>,
            Without<ClutterPiece>,
        ),
    >,
    mut hits: MessageWriter<crate::combat::Hit>,
    mut fx: MessageWriter<FxEvent>,
    (solids, mut openings): (Res<SolidGrid>, Local<Openings>),
)
```

Authority: bullets break what they pass through or stop on; blasts break what is near.


## `oz_sim::breakables::door`

```rust
pub const CLOSED: u8 = 0;
```

```rust
pub const OPEN: u8 = 1;
```

Swung open to the doorway's +across side.

```rust
pub const BROKEN: u8 = 2;
```

```rust
pub const OPEN_BACK: u8 = 3;
```

Swung open the other way, to the -across side.

```rust
pub fn is_open(status: u8) -> bool
```

Open either way.


## `oz_sim::combat`

Hits, splash damage, projectiles, collision solids and the spatial grid.

```rust
pub struct Solid {
    pub half: Vec3,
    /// Turned about the vertical (as [`Aabb::yaw`]): the shut doors of a map whose walls bend.
    pub yaw: f32,
}
```

A collision box standing on the entity's origin (its base sits at `translation.y`).

* `pub fn new(half: Vec3) -> Self` - One square to the world.
* `pub fn aabb(&self, transform: &Transform) -> Aabb`
* `pub fn center(&self, transform: &Transform) -> Vec3`

```rust
pub struct Hit {
    pub target: Entity,
    pub amount: f32,
    /// Player to credit, if any.
    pub by: Option<u8>,
    pub frost: f32,
    pub venom: f32,
    pub arc: f32,
    pub scavenge: f32,
    pub repair: f32,
}
```

Damage request. Everything that hurts an enemy goes through here so that
rewards, mods and death effects live in exactly one place.

* `pub fn plain(target: Entity, amount: f32, by: Option<u8>) -> Self`

```rust
pub struct Burst {
    pub at: Vec3,
    pub radius: f32,
    pub damage: f32,
    /// Who set it off (255: nobody), and their team.
    pub by: u8,
    pub team: u8,
    pub look: ShotLook,
}
```

An explosion, for what is neither a player nor an enemy: field works and vehicles.

```rust
pub struct GridItem {
    pub entity: Entity,
    pub pos: Vec3,
    pub radius: f32,
}
```

```rust
pub struct Grid {
    pub count: usize,
    // and private fields
}
```

Uniform grid over the map holding every enemy. Rebuilt once per frame, it
keeps neighbour queries (separation, splash, turret targeting, hitscan)
proportional to local density instead of total unit count.

* `pub fn new(half_extent: f32) -> Self`
* `pub fn clear(&mut self)`
* `pub fn insert(&mut self, item: GridItem)`
* `pub fn items(&self) -> Vec<GridItem>` - Every item, in no particular order.
* `pub fn for_each_near(&self, center: Vec3, radius: f32, mut visit: impl FnMut(&GridItem))` - Visits every item whose cell overlaps the circle (x, z, radius).
* `pub fn nearest(&self, center: Vec3, radius: f32, skip: Option<Entity>) -> Option<GridItem>` - Closest item (surface distance) within `radius`, optionally skipping one entity.
* `pub fn raycast(&self, origin: Vec3, dir: Vec3, max: f32) -> Option<(f32, GridItem)>` - First item hit by a ray, as (distance, item). Walks only the cells under the ray.

```rust
pub fn rebuild_grid(
    mut grid: ResMut<Grid>,
    content: Res<Content>,
    enemies: Query<(Entity, &Transform, &Enemy)>,
)
```

```rust
pub fn ray_sphere(origin: Vec3, dir: Vec3, center: Vec3, radius: f32) -> Option<f32>
```

```rust
pub fn ray_box(
    origin: Vec3,
    dir: Vec3,
    center: Vec3,
    half: Vec3,
    max: f32,
) -> Option<f32>
```

```rust
pub type Barriers = Or<
    (
        With<Structure>,
        With<crate::breakables::Door>,
        With<crate::breakables::ClutterPiece>,
        With<crate::zombies::DoorBlock>,
        With<crate::war::vehicle::VehicleBody>,
    ),
>;
```

Everything that stands in a bullet's way besides the map itself: structures, doors, loose
props, and the doors of a horde map nobody has paid for. (Not the boards on its windows:
there are gaps to shoot through.)

```rust
pub fn clear_shot<F: bevy::ecs::query::QueryFilter + 'static>(
    map: &crate::session::Map,
    statics: &oz_core::collide::StaticWorld,
    solids: &crate::around::Solids<F>,
    a: Vec3,
    b: Vec3,
) -> bool
```

Could a shot from `a` reach `b`? Nothing solid in between: no wall, no rock, no shut door.
Every bot, sentry and drone asks this before it takes someone for a target.

```rust
pub struct Projectile {
    pub velocity: Vec3,
    pub gravity: f32,
    pub damage: f32,
    pub splash: f32,
    pub look: ShotLook,
    /// `Some(player)` = friendly, hurts enemies. `None` = hostile, hurts players, structures, objective.
    pub owner: Option<u8>,
    /// The owner's team in versus modes; shots never hurt their own team.
    pub team: u8,
    pub life: f32,
    /// What happens where it lands.
    pub effect: Impact,
}
```

A simulated shot: rockets from players, acid and bolts from enemies.

* `pub fn stronger(mut self, scale: f32) -> Self` - The same shot with a blast `scale` times as strong.

```rust
pub enum Impact {
    /// Damage on a direct hit, plus `splash` if set.
    Blast,
    /// A cloud that blocks sight.
    Smoke { radius: f32, seconds: f32 },
    /// Blinds and stuns anyone facing it within `radius`.
    Flash { radius: f32, seconds: f32 },
    /// Becomes a proximity mine where it lands.
    Mine { damage: f32, radius: f32 },
    /// Burning jelly: a pool of fire where it lands.
    Burn { damage: f32, radius: f32, seconds: f32 },
}
```

What a projectile does when it lands.

```rust
pub fn bounces(shot: &Projectile) -> bool
```

Thrown grenades and canisters bounce and roll until their fuse runs out instead of
going off where they first land.

```rust
pub fn bounce_step(
    map: &oz_core::worldgen::World,
    statics: &oz_core::collide::StaticWorld,
    at: Vec3,
    shot: &mut Projectile,
    dt: f32,
) -> Vec3
```

One step of a bouncing throw: falls, glances off walls, skips along the ground and
rolls to a stop. Returns the new position. Shared by the host and predicted copies.

```rust
pub fn throw(
    kind: &oz_core::content::GearKind,
    dir: Vec3,
) -> Option<(Vec3, Projectile)>
```

How a piece of thrown gear flies: its launch velocity along `dir` and a
template projectile (owner and team still to fill in). Shared by the host
and by clients predicting their own throws.

```rust
pub struct SmokeCloud {
    pub radius: f32,
    pub time: f32,
}
```

A sight-blocking cloud. Exists on every machine (clients make theirs from the effect event).

```rust
pub fn smoke_between<'a>(
    smokes: impl IntoIterator<Item = (&'a Transform, &'a SmokeCloud)>,
    a: Vec3,
    b: Vec3,
) -> bool
```

Does anything in `smokes` sit across the line from `a` to `b`?

```rust
pub fn smoke_scale(time_left: f32) -> f32
```

Clouds swell in over a second and thin out over their last two.

```rust
pub struct Mine {
    pub owner: u8,
    pub team: u8,
    pub damage: f32,
    pub radius: f32,
    /// Seconds until it arms.
    pub arm: f32,
    pub life: f32,
}
```

A placed proximity mine.

```rust
pub struct Stunned(pub f32);
```

A bot blinded by a flashbang (seconds left).

```rust
pub fn blast_scale(content: &Content, player: &Player) -> f32
```

Explosive damage multiplier from a victim's perk.

```rust
pub fn sheltered(statics: &oz_core::collide::StaticWorld, at: Vec3, feet: Vec3) -> bool
```

Damages players caught in a blast (versus), with falloff and Flak Jacket.
Is a robot standing at `feet` completely behind solid walls as seen from a
blast at `at`? Blasts do not go through buildings.

```rust
pub fn blast_players<F: bevy::ecs::query::QueryFilter>(
    statics: &oz_core::collide::StaticWorld,
    content: &Content,
    state: &mut MatchState,
    fx: &mut MessageWriter<FxEvent>,
    players: &mut Query<(&Transform, &mut Health, &mut Player), F>,
    at: Vec3,
    radius: f32,
    damage: f32,
    team: u8,
    owner: u8,
    skip: Option<u8>,
    from_above: bool,
)
```

```rust
pub fn blast_damage(damage: f32, radius: f32, distance: f32) -> f32
```

What a blast of `damage` and `radius` does to a robot whose middle is `distance` from it
(before Flak Jacket): everything up close, falling off linearly to 30% at the edge.

```rust
pub fn splash(
    grid: &Grid,
    hits: &mut MessageWriter<Hit>,
    at: Vec3,
    radius: f32,
    damage: f32,
    by: Option<u8>,
    skip: Option<Entity>,
)
```

Damages every enemy within `radius`, with linear falloff.

```rust
pub fn fly_projectiles(
    time: Res<Time>,
    map: Res<Map>,
    statics: Res<crate::session::Statics>,
    (
        rules,
        motors,
        content,
    ): (Res<Rules>, Res<crate::war::parking::Motors>, Res<Content>),
    grid: Res<Grid>,
    mut state: ResMut<MatchState>,
    mut ids: ResMut<crate::net::NetIds>,
    mut commands: Commands,
    mut shots: Query<
        (Entity, &mut Transform, &mut Projectile, Has<crate::killstreak::GuidedMissile>),
    >,
    mut players: Query<
        (&Transform, &mut Health, &mut Player),
        (Without<Projectile>, Without<Structure>),
    >,
    mut structures: Query<
        (&Transform, &Solid, &mut Health),
        (With<Structure>, Without<Projectile>, Without<Player>),
    >,
    bots: Query<
        (Entity, &Transform, &crate::player::PlayerInput),
        (With<crate::bots::Bot>, Without<Projectile>),
    >,
    props: crate::around::Solids<
        (
            Or<
                (
                    With<crate::breakables::Door>,
                    With<crate::breakables::ClutterPiece>,
                    With<crate::zombies::DoorBlock>,
                    With<crate::war::vehicle::VehicleBody>,
                ),
            >,
            Without<Projectile>,
            Without<Structure>,
            Without<Player>,
        ),
    >,
    mut hits: MessageWriter<Hit>,
    (mut fx, mut bursts): (MessageWriter<FxEvent>, MessageWriter<Burst>),
)
```

```rust
pub fn run_mines(
    time: Res<Time>,
    content: Res<Content>,
    grid: Res<Grid>,
    statics: Res<crate::session::Statics>,
    mut state: ResMut<MatchState>,
    mut commands: Commands,
    mut mines: Query<(Entity, &Transform, &mut Mine)>,
    mut players: Query<
        (&Transform, &mut Health, &mut Player),
        (Without<Projectile>, Without<Structure>),
    >,
    mut hits: MessageWriter<Hit>,
    (mut fx, mut bursts): (MessageWriter<FxEvent>, MessageWriter<Burst>),
)
```

Mines arm, wait, and go off when an enemy comes within reach.

```rust
pub fn tick_smoke(
    time: Res<Time>,
    mut commands: Commands,
    mut smokes: Query<(Entity, &mut SmokeCloud)>,
)
```

Clouds drift apart; on every machine.

```rust
pub fn spawn_projectile(
    commands: &mut Commands,
    ids: &mut crate::net::NetIds,
    at: Vec3,
    projectile: Projectile,
) -> Entity
```

Spawns a projectile entity. Used by weapons and enemies alike.

```rust
pub fn resolve_hits(
    mut events: MessageReader<Hit>,
    grid: Res<Grid>,
    content: Res<Content>,
    mut state: ResMut<MatchState>,
    mut enemies: Query<(&Transform, &mut Enemy, &mut Health)>,
    mut commands: Commands,
    mut fx: MessageWriter<FxEvent>,
    mut bonus_credits: Local<f32>,
)
```

Applies queued hits: damage, mod effects, kills, rewards.


## `oz_sim::comms`

Team communication. The authority chooses the marker position and audience.

```rust
pub enum Signal {
    Ping,
    EnemySpotted,
    Follow,
    MoveHere,
    Hold,
    Ammo,
    Assistance,
    Revive,
    Thanks,
}
```

* `pub const WHEEL: [Self; 8]`
* `pub fn label(self) -> &'static str`

```rust
pub struct TeamSignals { /* private fields */ }
```

```rust
pub fn send_signals(
    time: Res<Time>,
    state: Res<MatchState>,
    (map, rules): (Res<Map>, Res<Rules>),
    statics: Res<Statics>,
    players: Query<(&Player, &Transform, &PlayerInput, &Health)>,
    solids: crate::around::Solids,
    mut commands: MessageReader<CommandEvent>,
    mut effects: MessageWriter<FxEvent>,
    mut signals: ResMut<TeamSignals>,
)
```


## `oz_sim::custom`

Custom games: twelve games, every rule of them on a dial, and ready-made mixes.

A [`Variant`] is one set of rules: a game and one setting for each [`Opt`]. The table
[`OPTIONS`] says what each option is called, what it can be and which games it is for;
menus, saved files and the rules themselves all read it, so a new option is one line there
and one place that uses it. [`Law`] is the variant turned into numbers for the systems
that need them every frame.

The games themselves run in [`play`], what lies about on forged maps in [`pads`].

```rust
pub const NAME_MAX: usize = 20;
```

Longest name of a saved variant.

```rust
pub const SOLO: u8 = 3;
```

Free-for-all: everyone is a team of one, numbered from here (2 means a draw elsewhere).

```rust
pub enum Game {
    TeamBattle,
    FreeForAll,
    Flag,
    Hill,
    Core,
    Infection,
    ArmsRace,
    Titan,
    LastStanding,
    Race,
    Domination,
    Demolition,
}
```

The games.

* `pub const ALL: [Game; 12]`
* `pub fn title(self) -> &'static str`
* `pub fn blurb(self) -> &'static str`
* `pub fn id(self) -> &'static str` - What a saved file calls it. Never changes.

```rust
pub enum Tab {
    Match,
    Players,
    Weapons,
    Objective,
}
```

Where in the rules editor an option is found.

* `pub const ALL: [Tab; 4]`
* `pub fn title(self) -> &'static str`

```rust
pub enum Opt {
    Score,
    Time,
    Rounds,
    Teams,
    Respawn,
    Lives,
    Friendly,
    Streaks,
    Health,
    Regen,
    Damage,
    Vampire,
    HeadsOnly,
    Speed,
    Gravity,
    Jump,
    Radar,
    Loadout,
    Ammo,
    Gear,
    MapGuns,
    Vehicles,
    FlagHome,
    FlagReturn,
    CarrierSpeed,
    CarrierGun,
    HillMove,
    FirstInfected,
    InfectedSpeed,
    InfectedHealth,
    TitanHealth,
    TitanDamage,
    Setback,
    Laps,
}
```

Every rule that can be set. The order is the order in [`OPTIONS`].

```rust
pub struct OptDef {
    pub opt: Opt,
    /// What a saved file calls it. Never changes.
    pub id: &'static str,
    pub name: &'static str,
    pub help: &'static str,
    pub tab: Tab,
    /// What it can be: how it reads, and the number behind it.
    pub values: &'static [(&'static str, f32)],
    pub default: u8,
    /// The games it means something in; empty for all.
    pub games: &'static [Game],
}
```

* `pub fn shown(&self, variant: &Variant) -> bool` - Does this option do anything in these rules?

```rust
pub struct Variant {
    pub name: String,
    pub game: Game,
    // and private fields
}
```

One custom game: which game it is and how every rule is set.

* `pub fn of(game: Game) -> Self` - A game as it comes.
* `pub fn sane(mut self) -> Self` - Puts anything read from a file or the network back in range.
* `pub fn index(&self, opt: Opt) -> usize`
* `pub fn label(&self, opt: Opt) -> &'static str`
* `pub fn value(&self, opt: Opt) -> f32`
* `pub fn is_on(&self, opt: Opt) -> bool`
* `pub fn step(&mut self, opt: Opt, step: i8)` - Moves a rule along its values, going round at the ends.
* `pub fn is_default(&self, opt: Opt) -> bool`
* `pub fn solo(&self) -> bool` - Everyone against everyone.
* `pub fn tallied(&self) -> bool` - Points belong to players rather than to two fixed teams.
* `pub fn score_limit(&self) -> u32`
* `pub fn time_limit(&self) -> f32`
* `pub fn round_time(&self) -> f32` - Infection: how long the survivors have to last.
* `pub fn apply(&self, rules: &mut Rules)` - Writes the variant into the rules every other system reads.
* `pub fn weapons(&self) -> Weapons`
* `pub fn law(&self) -> Law`
* `pub fn changes(&self) -> Vec<String>` - The rules that differ from the game as it comes, for a line under its name.
* `pub fn to_text(&self) -> String` - As text, one setting a line, by names that stay the same between versions.
* `pub fn from_text(text: &str) -> Option<Self>` - Reads [`Self::to_text`]; what it does not know is left as it comes. `None` without a game.

```rust
pub enum Weapons {
    Own,
    Only(GunClass),
    Hands,
    Random,
    Scavenge,
    /// Arms race: the gun the player has got to.
    Ladder,
}
```

What everyone carries.

```rust
pub struct Law {
    pub on: bool,
    pub solo: bool,
    /// A kill is a point for the team.
    pub kills_score: bool,
    /// 0: nobody can be hurt at all.
    pub damage: f32,
    pub heads_only: bool,
    pub friendly: bool,
    pub vampire: f32,
    pub titan_damage: f32,
}
```

What a hit does under these rules; kept in [`CustomState`] so whatever deals damage has it
at hand. The default changes nothing.

```rust
pub fn presets() -> Vec<Variant>
```

Ready-made games, one for every mood.

```rust
pub struct Mark {
    /// See [`mark`].
    pub kind: u8,
    /// Whose it is, or who holds it ([`crate::objective::NEUTRAL`] for nobody).
    pub team: u8,
    pub at: Vec3,
    /// Where it belongs (a flag's or the core's stand).
    pub home: Vec3,
    pub state: u8,
    pub holder: Option<u8>,
    /// Hills: how far they reach. Dropped things: seconds until they go home.
    pub size: f32,
    /// Which way a gate faces.
    pub yaw: f32,
}
```

A place or a thing the game is about, for everyone to see.

```rust
pub struct Boost {
    pub player: u8,
    pub kind: u8,
    pub left: f32,
}
```

```rust
pub struct Fallen {
    pub victim: u8,
    pub by: Option<u8>,
    pub melee: bool,
}
```

Someone went down: what the games score by. Authority only.

```rust
pub struct CustomState {
    pub marks: Vec<Mark>,
    /// Points by player (free for all and the like), arms race guns, race gates passed.
    pub tally: Vec<(u8, u16)>,
    /// 1-based; 0 before the first.
    pub round: u8,
    /// Seconds left in an infection round, until a hill moves, or until the next round.
    pub timer: f32,
    /// The round is decided and the next has not begun.
    pub resting: bool,
    pub wins: [u8; 2],
    /// Last one standing: lives left by player.
    pub lives: Vec<(u8, u8)>,
    pub boosts: Vec<Boost>,
    /// The titan.
    pub titan: Option<u8>,
    /// Who won, where a player does and not a team.
    pub champion: Option<u8>,
    /// The rules of a hit (every machine works it out from the rules).
    pub law: Law,
    pub fallen: Vec<Fallen>,
    /// Repairs owed by [`Law::vampire`]: (player, how much).
    pub owed: Vec<(u8, f32)>,
    /// Guns in an arms race: whoever has made this many points is down to bare hands.
    pub rungs: u16,
    /// The hit being dealt right now is a melee strike.
    pub melee: bool,
}
```

The state of a custom game, sent with every snapshot.

* `pub fn points(&self, player: u8) -> u16`
* `pub fn boosted(&self, player: u8, kind: u8) -> bool`
* `pub fn carrying(&self, player: u8) -> Option<&Mark>`
* `pub fn leader(&self) -> Option<(u8, u16)>` - The best player so far, and by how much they lead. `None` when nobody has a point.

```rust
pub fn speed(rules: &Rules, state: &MatchState, player: u8, team: u8) -> f32
```

How fast a player moves under the rules, over what they would.

```rust
pub fn health(
    rules: &Rules,
    state: &MatchState,
    player: u8,
    team: u8,
    base: f32,
) -> f32
```

How much a player can take under the rules.

```rust
pub fn may_shoot(rules: &Rules, state: &MatchState, player: u8, team: u8) -> bool
```

May this player fire (their hands may be full)?

```rust
pub fn foes(state: &MatchState, team: u8, other: u8) -> bool
```

Is `other` someone a player on `team` can hurt?


## `oz_sim::custom::pads`

The objects of a forged map that do something: pads that throw, lift, speed up and move
people about, pads that give things, and fields that kill.

Moving is worked out by whichever machine moves the player (as all movement is), from the
same list everywhere; giving and killing belong to the authority.

```rust
pub struct Pad {
    pub role: Role,
    pub at: Vec3,
    pub forward: Vec3,
    pub power: f32,
    pub channel: u8,
    /// Half its footprint, square to the world.
    pub half: Vec2,
}
```

Something on the map that acts on whoever is there.

```rust
pub struct Pads {
    pub list: Vec<Pad>,
    pub ladders: Vec<Ladder>,
    // and private fields
}
```

Every pad on the map, and (while building) its ladders, which the world does not know of.

* `pub fn read(map: &ForgeMap, building: bool) -> Self`
* `pub fn kills(&self, feet: Vec3) -> bool` - Is someone at `feet` in a kill field?
* `pub fn fastest(&self) -> Vec2` - The fastest any pad here sends anybody: along the ground, and up, in m/s.
* `pub fn sends(&self, from: Vec3, to: Vec3) -> bool` - Whether a teleporter near `from` leads to `to` (give or take a step on either side).
* `pub fn holds_up(&self, feet: Vec3) -> bool` - Whether a lift may be holding somebody up at `feet`.
* `pub fn act(&self, feet: Vec3, mover: &mut Mover, dt: f32) -> Option<(Vec3, f32)>` - Lets the pad under a player act on them. Returns where a teleporter took them, with the way they come out facing.

```rust
pub fn read_pads(mut commands: Commands, rules: Res<Rules>, pads: Option<Res<Pads>>)
```

Every machine: reads the pads whenever a match on another forged map starts. (While
building, `forge` keeps them up to date instead.)

```rust
pub fn gives(rules: &Rules) -> bool
```

Do these rules have pads that give things?

```rust
pub fn place_offers(
    mut commands: Commands,
    rules: Res<Rules>,
    statics: Res<Statics>,
    state: Res<MatchState>,
    spots: Query<(), With<LootSpot>>,
)
```

Authority: puts a stock on every pad that gives something, once a match.

```rust
pub fn hear_pads(
    time: Res<Time>,
    pads: Option<Res<Pads>>,
    players: Query<(&Player, &Transform, &Health)>,
    mut fx: MessageWriter<FxEvent>,
    mut heard: Local<Vec<(u8, f32)>>,
)
```

Authority: everyone hears a pad go off, and it counts as noise nobody has to have made.


## `oz_sim::custom::play`

Runs the custom games: who is on which side, flags, hills, the core, infection, the
titan, lives and rounds, arms race guns, race gates, and who has won.

Everything here is the authority's; clients draw [`CustomState`]. Rounds and points are
decided from [`Fallen`], which the one place that deals damage fills in.

```rust
pub const HILL_RADIUS: f32 = 5.0;
```

Hills reach this far, at an object's full size.

```rust
pub const GATE_HALF: f32 = 3.4;
```

Half the way between the posts of a race gate, at full size.

```rust
pub fn custom(rules: Option<Res<Rules>>) -> bool
```

```rust
pub fn read_law(
    rules: Res<Rules>,
    content: Res<Content>,
    mut state: ResMut<MatchState>,
)
```

Every machine: keeps the rules of a hit next to the state that is hit with them.

```rust
pub fn seat_players(
    rules: Res<Rules>,
    state: Res<MatchState>,
    mut players: Query<(&mut Player, Has<Bot>)>,
    mut was_one: Local<bool>,
)
```

Puts everyone on the side the picked game wants: a team each, one squad, or two teams.

```rust
pub struct Places { /* private fields */ }
```

Where things go on this map for this game: forged objects first, else good spots found
the way the objective modes find theirs.

```rust
pub fn ladder(content: &Catalog) -> Vec<u8>
```

The guns of an arms race, in order: a couple of each kind, sidearms last. After the last
one come bare hands.

```rust
pub fn equip(
    rules: &Rules,
    state: &MatchState,
    content: &Catalog,
    player: &mut Player,
    arsenal: &mut Arsenal,
)
```

Gives a player what the rules say they carry. Called on every new life and class.

```rust
pub fn spawn_spot(
    rules: &Rules,
    state: &MatchState,
    map: &GameMap,
    player: &Player,
    enemies: &[Vec3],
    friends: &[Vec3],
) -> Option<Vec3>
```

Where a custom game brings a player back, unless anywhere will do (then `None`).

```rust
pub fn may_return(rules: &Rules, state: &MatchState, player: u8) -> bool
```

May a downed player come back yet?

```rust
pub struct Field<'w, 's> { /* private fields */ }
```

Everything needed to put people somewhere.

```rust
pub fn run_games(
    time: Res<Time>,
    mut field: Field,
    mut state: ResMut<MatchState>,
    mut players: Fighters,
    mut fx: MessageWriter<FxEvent>,
    mut places: Local<Places>,
    mut second: Local<f32>,
)
```

```rust
pub fn on_hill(hill: &Mark, feet: Vec3) -> bool
```

Is someone at `feet` on the hill?

```rust
pub fn tend(
    time: Res<Time>,
    rules: Res<Rules>,
    content: Res<Content>,
    map: Res<Map>,
    pads: Option<Res<super::pads::Pads>>,
    mut state: ResMut<MatchState>,
    mut players: Query<(&mut Player, &mut Health, &Transform, &mut Arsenal)>,
    mut fx: MessageWriter<FxEvent>,
)
```

Every frame of a match: spares that never run out, repairs owed, boosts running down, the
radar as the rules want it, and what kills by being touched.

```rust
pub fn give_boost(state: &mut MatchState, player: u8, kind: u8, seconds: f32)
```

Gives a player a boost, or starts the one they have over.

```rust
pub fn hit_scale(
    state: &MatchState,
    attacker: Option<u8>,
    victim: u8,
    head: bool,
    bullet: bool,
) -> f32
```

How hard a player's hits count, and whether a hit counts at all.

```rust
pub struct Errand {
    pub at: Vec3,
    /// Close enough: hold here and look round.
    pub near: f32,
    /// Go right there, whatever the squad does.
    pub straight: bool,
}
```

Something for a bot to do for the game it is in.

```rust
pub fn errand(
    rules: &Rules,
    state: &MatchState,
    me: &Player,
    feet: Vec3,
    enemies: &[Vec3],
) -> Option<Errand>
```

What the game asks of a bot right now; `None` leaves it to hunt as in any match.


## `oz_sim::custom::mark`

What a [`Mark`] is.

```rust
pub const FLAG: u8 = 0;
```

```rust
pub const HILL: u8 = 1;
```

```rust
pub const CORE: u8 = 2;
```

```rust
pub const GATE: u8 = 3;
```

```rust
pub const HOME: u8 = 0;
```

Where a flag or the core is.

```rust
pub const CARRIED: u8 = 1;
```

```rust
pub const DROPPED: u8 = 2;
```

```rust
pub const CONTESTED: u8 = 3;
```

A hill more than one side stands on.


## `oz_sim::custom::boost`

Boosts from pads ([`Boost::kind`]).

```rust
pub const POWER: u8 = 0;
```

```rust
pub const HASTE: u8 = 1;
```


## `oz_sim::enemy`

Catalog-driven enemy AI.

Thinking (target selection) is staggered so a horde never thinks on the
same frame; acting (steering, attacking) is a tight per-frame loop that
only touches the spatial grid.

```rust
pub enum Target {
    None,
    Objective,
    Player(Entity),
    Structure(Entity),
}
```

```rust
pub struct Enemy {
    pub kind: u16,
    pub target: Target,
    pub target_pos: Vec3,
    /// How close the surface of the target is considered "in reach".
    pub target_radius: f32,
    pub think: f32,
    pub cooldown: f32,
    /// Seconds of slow remaining.
    pub slow: f32,
    pub venom: f32,
    pub venom_time: f32,
    pub venom_by: Option<u8>,
    /// Incremented on every attack; replicated so clients can animate it.
    pub attacks: u8,
    /// Horde swipe progress from windup through recovery. Zero means idle.
    pub melee_progress: u8,
    /// What a horde husk is doing, for its animation (see [`pose`]). Replicated.
    pub pose: u8,
    /// Limbs a horde husk has had shot off (the player `limb` bits). Replicated.
    pub limbs: u8,
}
```

```rust
pub fn spawn_enemy(
    commands: &mut Commands,
    ids: &mut NetIds,
    content: &Content,
    kind: u16,
    at: Vec3,
    hp_scale: f32,
    rng: &mut SimRng,
) -> Entity
```

```rust
pub fn think(
    time: Res<Time>,
    map: Res<Map>,
    content: Res<Content>,
    state: Res<MatchState>,
    mut enemies: Query<(&Transform, &mut Enemy)>,
    players: Query<(Entity, &Transform, &Health), With<Player>>,
    structures: Query<(Entity, &Transform, &crate::combat::Solid), With<Structure>>,
)
```

Picks targets. Each enemy re-thinks a few times per second.

```rust
pub fn act(
    time: Res<Time>,
    map: Res<Map>,
    content: Res<Content>,
    grid: Res<Grid>,
    mut state: ResMut<MatchState>,
    mut rng: ResMut<SimRng>,
    mut ids: ResMut<NetIds>,
    mut commands: Commands,
    mut enemies: Query<
        (Entity, &mut Transform, &mut Enemy),
        (Without<Player>, Without<Structure>),
    >,
    mut players: Query<(&Transform, &mut Health, &mut Player), Without<Structure>>,
    mut structures: Query<&mut Health, (With<Structure>, Without<Player>)>,
    mut hits: MessageWriter<Hit>,
    mut fx: MessageWriter<FxEvent>,
)
```

Steering, separation, status effects and attacks.


## `oz_sim::enemy::pose`

Bits of [`Enemy::pose`]: what a husk is busy with, so every client animates it alike.

```rust
pub const CRAWL: u8 = 1;
```

Down on its hands, dragging itself along.

```rust
pub const COIL: u8 = 2;
```

Crouched, coiling for a pounce.

```rust
pub const LEAP: u8 = 4;
```

In the air, mid-pounce.

```rust
pub const CLIMB: u8 = 8;
```

Hauling itself up onto something, or through a window.

```rust
pub const TEAR: u8 = 16;
```

Tearing the boards off a window.

```rust
pub const CAST: u8 = 32;
```

Its special: a spitter hawking up acid, a shrieker screaming.

```rust
pub const DAZED: u8 = 64;
```

Blinded by a flash: reeling, stars round its head.

```rust
pub const FRENZY: u8 = 128;
```

Whipped into a frenzy by a shriek.


## `oz_sim::extraction`

Extraction: a squad of up to four (bots fill the empty seats) is set down by helicopter in
a neon city held by patrolling hostiles (the terrorist hunt's sentries), scavenges it for
valuables, and has to get out on one of the pickups to keep what it carries. What gets out
is banked; between rounds the squad spends it on guns, upgrades, armour, a bigger bag and an
ability, picks the next contract, and goes in again - to a new city, harder each time, for
as long as the squad keeps getting out.

* **No timer, a rising alert.** The city's alert climbs over time, with every hostile
  killed and with every helicopter that comes in: CALM, then ALERT (patrols start hunting
  the squad), HUNTED (reinforcements arrive) and LOCKDOWN (everyone converges, and more
  reinforcements). Stay quiet and quick and it stays calm longer.
* **Three pickups.** An early helicopter (four minutes in), the main one (nine) and a last
  chance (fourteen), each on its own landing pad. Each one flies in (twenty seconds), sets
  down and waits thirty seconds for the squad to hold the pad, then lifts off with whoever
  is aboard - early, as soon as everyone still in the city is on the pad. Anyone left when
  the last one goes is lost.
* **Loot at risk.** Valuables go in your bag, which only holds so much. Downed robots can be
  revived; the dead drop their bag for a teammate to pick up. Only what gets out is
  banked, shared out across the crew. Nobody out means the run is over.
* **Endless and fair.** Hostiles grow in number, accuracy and toughness every round, the
  loot is worth more, and the shop's prices creep up; the squad grows stronger with what it
  earns.

Everything here is authority-side; the state the HUD and the shop need rides in
[`MatchState::extract`].

```rust
pub fn extraction(rules: Option<Res<Rules>>) -> bool
```

Is this an extraction match?

```rust
pub const SHOP_SECONDS: f32 = 75.0;
```

Seconds of shopping between rounds (cut short once every human is ready).

```rust
pub const RUN_OVER: f32 = 20.0;
```

Seconds the run's summary stays up once nobody got out.

```rust
pub const INSERTION: f32 = 9.0;
```

Seconds the insertion helicopter hangs over the drop before it leaves.

```rust
pub const BAG_SLOTS: [u8; 4] = [6, 8, 10, 13];
```

Bag slots at each bag level.

```rust
pub const ARMOUR_HP: [f32; 4] = [0.0, 25.0, 50.0, 80.0];
```

Extra health at each armour level.

```rust
pub const ARMOUR_PRICE: [u32; 3] = [1200, 2400, 4000];
```

Prices of the levelled items, before the round's mark-up.

```rust
pub const BAG_PRICE: [u32; 3] = [800, 1800, 3200];
```

```rust
pub const AMMO_PRICE: [u32; 3] = [600, 1200, 2000];
```

```rust
pub const GEAR_PRICE: [u32; 2] = [700, 1600];
```

```rust
pub const ABILITY_PRICE: u32 = 1500;
```

```rust
pub const ABILITY_LEVEL_PRICE: [u32; 2] = [1500, 3000];
```

```rust
pub struct Kit {
    pub id: u8,
    /// Credits to spend.
    pub cash: u32,
    /// Catalog guns owned (bits), besides the pistol everyone has.
    pub guns: u32,
    /// The gun carried in, beside the pistol.
    pub primary: u8,
    /// Upgrades bought for each owned gun.
    pub upgrades: Vec<(u8, WeaponProgression)>,
    pub armour: u8,
    pub bag: u8,
    pub ammo: u8,
    pub gear: u8,
    pub gear_extra: u8,
    pub ability: u8,
    pub ability_level: u8,
    /// Over the whole run.
    pub kills: u32,
    pub extracted: u32,
    pub value: u32,
}
```

One crew member's kit and money, carried from round to round.

* `pub fn new(id: u8) -> Self`
* `pub fn owns(&self, gun: u8) -> bool`
* `pub fn progression(&self, gun: u8) -> WeaponProgression`
* `pub fn slots(&self) -> u8`
* `pub fn cooldown(&self) -> f32`

```rust
pub struct Run {
    /// 1-based (0 reads as 1).
    pub round: u16,
    pub crew: Vec<Kit>,
    /// Everything ever banked.
    pub banked: u32,
    /// This round's contract modifiers.
    pub contract: u8,
    pub district: u8,
}
```

The run so far: kept in [`Rules::run`] from round to round, and in the match state while
a round is played.

* `pub fn round(&self) -> u16`
* `pub fn kit(&self, id: u8) -> Option<&Kit>`
* `pub fn kit_mut(&mut self, id: u8) -> &mut Kit`
* `pub fn markup(&self) -> f32` - The shop's mark-up this round.
* `pub fn worth(&self) -> f32` - What loot is worth this round.

```rust
pub struct Zone {
    pub at: Vec3,
    /// Seconds after the insertion it starts coming in.
    pub opens: f32,
    pub state: u8,
    /// Seconds left in the state.
    pub timer: f32,
}
```

A pickup's landing pad and helicopter.

* `pub fn heli(&self) -> Vec3` - Where the helicopter is now (for riders and the client's model).

```rust
pub struct Bag {
    pub id: u8,
    pub value: u32,
    pub used: u8,
    pub items: u8,
}
```

What a crew member carries in their bag this round.

```rust
pub struct Charge {
    pub id: u8,
    pub cooldown: f32,
    /// Seconds of cloak left.
    pub cloak: f32,
}
```

An ability's state for one crew member.

```rust
pub struct Offer {
    pub mods: u8,
    pub district: u8,
}
```

One of the next round's contracts on offer.

```rust
pub struct ExtractState {
    pub run: Run,
    /// 0 to just under 4: the level is the whole part (see [`alert::NAMES`]).
    pub alert: f32,
    /// Seconds since the insertion.
    pub clock: f32,
    pub insertion: f32,
    pub zones: Vec<Zone>,
    pub bags: Vec<Bag>,
    pub charges: Vec<Charge>,
    /// Who got out this round, and on which pickup.
    pub out: Vec<(u8, u8)>,
    /// Who was lost this round (dead, or left behind).
    pub lost: Vec<u8>,
    /// Value got out this round.
    pub haul: u32,
    /// Shopping between rounds: the next round's contracts, the one picked, and who is ready.
    pub shopping: bool,
    pub offers: Vec<Offer>,
    pub pick: u8,
    pub ready: Vec<u8>,
    /// Nobody got out: the run is over.
    pub run_over: bool,
    /// The high-value target (player id), while it stands.
    pub hvt: Option<u8>,
    /// The vault's place, until its alarm goes off.
    pub vault: Option<Vec3>,
    /// Authority bookkeeping.
    pub started: bool,
    pub placed: bool,
    pub hunt_tick: f32,
    pub reinforce_tick: f32,
    pub reinforced: u16,
}
```

Extraction's replicated state.

* `pub fn level(&self) -> usize`
* `pub fn bag(&self, id: u8) -> Bag`
* `pub fn charge(&self, id: u8) -> Charge`
* `pub fn is_out(&self, id: u8) -> bool`
* `pub fn hidden(&self, id: u8) -> bool` - Out of the fight: aboard a helicopter, or cloaked. Hostiles do not see them.
* `pub fn stash(&mut self, id: u8, kind: u8, value: u16, slots: u8) -> Option<String>` - Takes a valuable into a bag if it fits. Returns what was taken.

```rust
pub fn price(catalog: &Catalog, run: &Run, kit: &Kit, item: u8) -> Option<u32>
```

Is the shop item for sale to this kit, and at what price? `None` if not.

```rust
pub fn gun_price(class: GunClass) -> u32
```

```rust
pub fn buy(
    catalog: &Catalog,
    run: &mut Run,
    id: u8,
    item: u8,
) -> Result<String, &'static str>
```

Buys a shop item for a kit. Returns what was bought, or why not.

```rust
pub fn bot_shopping(catalog: &Catalog, run: &mut Run, id: u8)
```

How a bot spends its credits: a real gun first, then armour, the bag, an ability,
ammo and upgrades - the cheapest useful thing each time, until it runs out.

```rust
pub fn offers(rng: &mut oz_core::rng::Rng, round: u16) -> Vec<Offer>
```

The next round's contracts: a standard job, and two with modifiers.

```rust
pub fn next_rules(rules: &Rules, run: Run, seed: u64) -> Rules
```

The rules for the next round of a run: where its contract says, harder.

```rust
pub fn hostile_health(round: u16) -> f32
```

How tough a hostile is this round.

```rust
pub fn hostile_scale(rules: &Rules) -> f32
```

How many hostiles hold the city: the hunt's count, more every round and under heavy patrols.

```rust
pub fn hostile_skill(round: u16) -> f32
```

How well hostiles aim and react this round (multiplies the lobby's threat).

```rust
pub struct ExtractionPlugin;
```

```rust
pub fn valuable_loot(kind: u8, worth: f32) -> Loot
```

A valuable worth `worth` times its base.

```rust
pub const JET_LIFT: f32 = 12.5;
```

How hard a jump jet throws, m/s.


## `oz_sim::extraction::act`

`PlayerCommand::Mode` codes for extraction. Shop items are [`shop`] codes below 200.

```rust
pub const READY: u8 = 200;
```

Done shopping.

```rust
pub const ABILITY: u8 = 201;
```

Use your ability.

```rust
pub const CONTRACT: u8 = 210;
```

Pick contract 0, 1 or 2 for the next round (host only).


## `oz_sim::extraction::shop`

What the shop sells, as `Mode` codes.

```rust
pub const GUN: u8 = 0;
```

`GUN + catalog index`: buy that gun (or carry it, if you already own it).

```rust
pub const UPGRADE: u8 = 40;
```

`UPGRADE + track`: one level of an upgrade track on the gun you carry.

```rust
pub const ARMOUR: u8 = 50;
```

```rust
pub const BAG: u8 = 51;
```

```rust
pub const AMMO: u8 = 52;
```

```rust
pub const GEAR_EXTRA: u8 = 53;
```

```rust
pub const GEAR: u8 = 60;
```

`GEAR + catalog gear index`: carry that gear (free).

```rust
pub const ABILITY: u8 = 70;
```

`ABILITY + ability`: buy that ability (it replaces the one you had).

```rust
pub const ABILITY_LEVEL: u8 = 80;
```

A level of your ability (shorter cooldowns).


## `oz_sim::extraction::ability`

Abilities: one each, used with the killstreak key.

```rust
pub const NONE: u8 = 0;
```

```rust
pub const SCAN: u8 = 1;
```

Every hostile shows on the squad's radar for a few seconds.

```rust
pub const CLOAK: u8 = 2;
```

Hostiles cannot see you for a few seconds.

```rust
pub const MEDIC: u8 = 3;
```

Patches up you and everyone round you.

```rust
pub const JUMP_JET: u8 = 4;
```

A burst of thrust straight up: onto awnings, ledges and low roofs.

```rust
pub const COUNT: u8 = 5;
```

```rust
pub const NAMES: [&str; COUNT as usize];
```

```rust
pub const BLURBS: [&str; COUNT as usize];
```

```rust
pub const COOLDOWN: [f32; COUNT as usize] = [0.0, 45.0, 50.0, 55.0, 14.0];
```

Seconds between uses at level 0.


## `oz_sim::extraction::valuable`

What a pickup holds when it is a valuable (see [`Loot::Valuable`]).

```rust
pub const SHARD: u8 = 0;
```

```rust
pub const CASH: u8 = 1;
```

```rust
pub const GOLD: u8 = 2;
```

```rust
pub const CHIP: u8 = 3;
```

```rust
pub const CORE: u8 = 4;
```

```rust
pub const BAG: u8 = 5;
```

A fallen robot's bag: everything it held.

```rust
pub const NAMES: [&str; 6];
```

```rust
pub const SLOTS: [u8; 6] = [1, 2, 2, 1, 3, 0];
```

Bag slots each takes up.

```rust
pub const BASE: [f32; 6] = [120.0, 300.0, 450.0, 350.0, 1100.0, 0.0];
```

What each is worth in round 1.


## `oz_sim::extraction::contract`

Contract modifiers (bits).

```rust
pub const NIGHT: u8 = 1;
```

```rust
pub const STORM: u8 = 2;
```

```rust
pub const HEAVY: u8 = 4;
```

```rust
pub const HVT: u8 = 8;
```

A high-value target: an armoured hostile carrying a prototype core.

```rust
pub const VAULT: u8 = 16;
```

A vault of the best loot, wired to an alarm.

```rust
pub const NAMES: [(u8, &str, &str); 5];
```

```rust
pub const DISTRICTS: [&str; 11];
```

```rust
pub fn layout(district: u8) -> Layout
```

The map a district is on.

```rust
pub fn district_on(layout: Layout) -> u8
```

The first district on a map.

```rust
pub fn bonus(mods: u8) -> f32
```

How much more the loot is worth under these modifiers.

```rust
pub fn describe(mods: u8) -> String
```

Modifier names, joined.


## `oz_sim::extraction::alert`

Alert levels.

```rust
pub const NAMES: [&str; 4] = ["CALM", "ALERT", "HUNTED", "LOCKDOWN"];
```

```rust
pub const CLIMB: f32 = 200.0;
```

Seconds of quiet for the alert to climb one level by itself.

```rust
pub const PER_KILL: f32 = 0.04;
```

Alert from each hostile killed.

```rust
pub const PER_HELI: f32 = 0.25;
```

Alert from each helicopter coming in.


## `oz_sim::extraction::zone`

Pickup timetable and states.

```rust
pub const OPENS: [f32; 3] = [240.0, 540.0, 840.0];
```

Seconds after the insertion each helicopter starts coming in.

```rust
pub const INBOUND: f32 = 20.0;
```

```rust
pub const WAIT: f32 = 30.0;
```

Seconds a helicopter waits on the pad.

```rust
pub const LEAVING: f32 = 10.0;
```

```rust
pub const RADIUS: f32 = 10.0;
```

How close to the pad's middle counts as aboard.

```rust
pub const SHUT: u8 = 0;
```

```rust
pub const COMING: u8 = 1;
```

```rust
pub const DOWN: u8 = 2;
```

```rust
pub const LEAVING_STATE: u8 = 3;
```

```rust
pub const GONE: u8 = 4;
```

```rust
pub const NAMES: [&str; 3] = ["EARLY PICKUP", "MAIN PICKUP", "LAST CHANCE"];
```


## `oz_sim::fire`

Authoritative surface fires. Their position and lifetime travel with match state.

```rust
pub struct Ignition {
    pub collider: usize,
    pub at: Vec3,
    pub owner: u8,
    pub team: u8,
    pub damage: f32,
}
```

```rust
pub struct FirePatch {
    pub at: Vec3,
    pub seconds: f32,
    /// How far from `at` it burns.
    pub radius: f32,
    // and private fields
}
```

* `pub fn pool(at: Vec3, radius: f32, seconds: f32, damage: f32, owner: u8, team: u8) -> Self` - A pool of something that burns by itself (napalm), wherever it lies.

```rust
pub fn ignite_player(player: &mut Player, damage: f32, seconds: f32, owner: u8)
```


## `oz_sim::forge`

Forge: building a map together, live.

The map being built is [`Forged`]. It starts from `Rules::forge` and every machine holds
the same copy: builders send [`ForgeOrder`]s, the authority checks and applies them, and
what changed goes out as [`Change`]s (the whole map to whoever joins). Collision and pads
follow at once, so a builder can walk about in what they just made.

Builders fly as a WARDEN, a small drone nothing stops, or walk as their own robot to try
the place out.

```rust
pub const FLY_SPEED: f32 = 11.0;
```

How fast a WARDEN flies, and with SPRINT held, in metres a second.

```rust
pub const FLY_FAST: f32 = 30.0;
```

```rust
pub const GROUP_MAX: usize = 128;
```

Most objects one order may change (a whole group moved or copied at once).

```rust
pub enum ForgeOrder {
    /// New objects (their ids are given out here).
    Place(Vec<ForgeObject>),
    /// Objects as they should now be, by id.
    Change(Vec<ForgeObject>),
    Remove(Vec<u16>),
    /// Takes back, or does again, this builder's own last change.
    Undo,
    Redo,
    /// Host: everything gone, or another map's objects in their place.
    Clear,
    Load(ForgeMap),
    Rename(String),
    /// Fly as a WARDEN, or walk.
    Fly(bool),
}
```

Something a builder asks for.

```rust
pub enum Change {
    All(ForgeMap),
    Set(Vec<ForgeObject>),
    Gone(Vec<u16>),
    Name(String),
}
```

What every machine is told after an order went through.

```rust
pub struct Forged {
    pub map: ForgeMap,
    /// Goes up with every change; what draws and collides follows it.
    pub version: u32,
    // and private fields
}
```

The map being built.

* `pub fn new(map: ForgeMap, bare: StaticWorld) -> Self`
* `pub fn statics(&self) -> StaticWorld` - Collision with everything in it.
* `pub fn statics_without(&self, ids: &[u16]) -> StaticWorld` - Collision with everything but these objects (which a builder is moving).
* `pub fn take(&mut self, change: Change)` - Takes a change as it came from the host (or from an order that passed).
* `pub fn order(&mut self, by: u8, order: ForgeOrder) -> Result<(), &'static str>` - Carries out one order. `Err` says why not.

```rust
pub fn forging(rules: Option<Res<Rules>>) -> bool
```

```rust
pub fn starting_map(rules: &Rules) -> ForgeMap
```

The empty map to start from when the rules bring none.

```rust
pub fn run_forge(
    mut orders: MessageReader<CommandEvent>,
    mut forged: ResMut<Forged>,
    mut players: Query<(&mut Player, &mut Transform)>,
    statics: Res<Statics>,
    map: Res<Map>,
    mut fx: MessageWriter<FxEvent>,
)
```

Authority: carries out the builders' orders.

```rust
pub fn follow_changes(
    forged: Res<Forged>,
    mut statics: ResMut<Statics>,
    mut commands: Commands,
    mut seen: Local<u32>,
)
```

Every machine: collision and pads follow the map.

```rust
pub fn send_changes(mut forged: ResMut<Forged>, mut link: ResMut<NetLink>)
```

Authority: tells everyone what changed, and newcomers everything.

```rust
pub fn fly(at: Vec3, input: &PlayerInput, push: &mut Vec3, fast: bool, dt: f32) -> Vec3
```

Flies a WARDEN one frame: where it looks is where it goes, JUMP rises, crouching sinks,
and it glides to a stop.


## `oz_sim::forge::form`

What a player is walking about as ([`Player::form`]).

```rust
pub const ROBOT: u8 = 0;
```

```rust
pub const WARDEN: u8 = 1;
```


## `oz_sim::homing`

Launchers that look for aircraft. Point one at something enemy in the sky and hold it there:
once it has a lock the missile will go, and it follows. Pilots are told, and can throw
flares: whatever is after them loses its way, and nothing can lock on until they are out.

```rust
pub const LOCK_SECONDS: f32 = 1.3;
```

Seconds on target for a lock, how far off, and how far from the middle of the view (more
once it has begun).

```rust
pub const LOCK_REACH: f32 = 340.0;
```

```rust
pub const MISSILE_SPEED: f32 = 150.0;
```

A missile gathers speed after it has left the tube, up to this; how sharply it turns.

```rust
pub const FLARE_WAIT: f32 = 18.0;
```

Seconds between two lots of flares, and how long one lot burns.

```rust
pub const FLARE_BURN: f32 = 3.0;
```

```rust
pub enum Prey {
    Vehicle(u16),
    /// Killstreak aircraft, by net id.
    Craft(u32),
}
```

```rust
pub struct Lock {
    pub by: u8,
    pub on: Prey,
    /// Where that is, for whoever is not showing it (killstreak planes fly high).
    pub at: Vec3,
    /// 0..=1.
    pub t: f32,
}
```

Somebody is aiming a seeker at something. Sent with every snapshot: the shooter sees how far
along it is, the pilot that it is happening.

* `pub fn ready(&self) -> bool`

```rust
pub struct Seeker(pub Option<Prey>);
```

On a missile in the air: what it follows (nothing once it has been fooled).

```rust
pub fn seeks(def: &WeaponDef) -> bool
```

```rust
pub fn aim_locks(
    time: Res<Time>,
    (map, statics, content): (Res<Map>, Res<Statics>, Res<Content>),
    mut state: ResMut<MatchState>,
    players: Query<(&Player, &Health, &Transform, &PlayerInput, &Arsenal)>,
    bodies: Query<(&VehicleBody, &Transform), Without<Player>>,
    craft: Query<(&NetId, &Aircraft, &Transform), Without<Player>>,
    solids: crate::around::Solids<
        (crate::combat::Barriers, Without<Player>, Without<VehicleBody>),
    >,
    smokes: Query<(&Transform, &crate::combat::SmokeCloud), Without<Player>>,
    missiles: Query<&Seeker>,
)
```

Authority: who is holding a seeker on what.

```rust
pub fn steer_seekers(
    time: Res<Time>,
    mut state: ResMut<MatchState>,
    mut missiles: Query<(&mut Projectile, &Transform, &mut Seeker)>,
    bodies: Query<(&VehicleBody, &Transform)>,
    craft: Query<(&NetId, &Aircraft, &Transform)>,
    pilots: Query<(&Player, &PlayerInput)>,
    mut fx: MessageWriter<FxEvent>,
)
```

Authority: flares go out, missiles follow what they were sent after.


## `oz_sim::killstreak`

Killstreaks (versus modes).

Each class picks up to three of these; kills without dying earn them:

| Kills | Reward | What it does |
|------:|--------|--------------|
| 3 | Smoke screen | a wall of smoke across the spot you mark |
| 3 | Recon UAV | 30 s of every enemy showing on your team's radar |
| 4 | Supply drop | your whole team healed and rearmed, gear included |
| 4 | Mortar team | six quick shells on one spot |
| 4 | Counter UAV | the enemy's radar shows nothing for 30 s |
| 5 | Airstrike | a jet drops a line of bombs where you are aiming |
| 7 | Attack drone | launches a guided missile, then shoots enemies it can see |
| 5 | Drone strike | a kamikaze drone dives on the enemy nearest where you aim |
| 6 | Heavy armor | a 150-point plate shield on you |
| 6 | Sentry gun | a turret set down in front of you that guards the spot for 45 s |
| 7 | Napalm strike | a line of fire that burns for 12 s |
| 8 | EMP | the enemy team's radar and minimap go dark for 20 s; their aircraft and sentries drop |
| 9 | Artillery barrage | shells rain down around where you aim for several seconds |
| 9 | Stealth bomber | a long line of 14 bombs, and the enemy is not warned |
| 10 | Attack helicopter | circles where you mark for 35 s, shooting what it sees |
| 10 | Advanced UAV | 40 s of every enemy on your radar - Ghosts too - from too high for most guns |
| 11 | Drone swarm | six kamikaze drones, each after a different enemy |
| 20 | Tactical nuke | ten seconds later every enemy is gone |

The Hardline perk takes one kill off every streak.

Earned rewards go on a stack of at most three; calling one in (a key /
button that sends [`PlayerCommand::UseStreak`]) uses the newest first.
Streaks reset on death; earned rewards wait until used. Reward kills count
on the scoreboard and do not earn replacements.

```rust
pub struct StreakDef {
    pub kills: u16,
    pub id: u8,
    pub name: &'static str,
    pub blurb: &'static str,
}
```

```rust
pub const STREAKS: [StreakDef; 18];
```

Every reward, cheapest first.

```rust
pub enum Load {
    Bombs,
    /// Artillery: shells scattered around the mark over several seconds.
    Shells,
    /// A mortar's quick, close group.
    Mortar,
    Napalm,
    /// The stealth bomber's long line.
    Carpet,
    /// Smoke canisters in a line.
    Smoke,
}
```

What a strike from the sky brings, and how it comes down.

* `pub fn flown(self) -> bool` - Flown in by a jet that drops them in a line (otherwise fired from out of sight).

```rust
pub const NAPALM_SECONDS: f32 = 12.0;
```

```rust
pub const JAM_SECONDS: f32 = 30.0;
```

```rust
pub const ARMOR_PLATES: f32 = 150.0;
```

On top of everyone's health.

```rust
pub const HELI_SECONDS: f32 = 35.0;
```

```rust
pub const HELI_HP: f32 = 620.0;
```

```rust
pub const SWARM_SIZE: usize = 6;
```

```rust
pub const NUKE_SECONDS: f32 = 10.0;
```

```rust
pub const MAX_FOOTPRINTS: usize = 14;
```

The most circles [`target_footprints`] gives.

```rust
pub struct Nuke {
    pub team: u8,
    pub by: u8,
    pub seconds: f32,
}
```

The nuke on its way.

```rust
pub const DEFAULT_STREAKS: [u8; 3] = [reward::UAV, reward::AIRSTRIKE, reward::DRONE];
```

The three streaks a class carries when it does not choose.

```rust
pub const STACK: usize = 3;
```

How many rewards can wait to be used.

```rust
pub fn def(id: u8) -> Option<&'static StreakDef>
```

```rust
pub fn name(id: u8) -> &'static str
```

```rust
pub fn kills_needed(def: &StreakDef, hardline: bool) -> u16
```

Kills in a row a streak takes; Hardline takes one off (never below two).

```rust
pub fn hardline(content: &oz_core::content::Catalog, player: &Player) -> bool
```

Does this player carry the Hardline perk?

```rust
pub fn earned_at(
    choices: &[u8; 3],
    progress: u16,
    hardline: bool,
) -> impl Iterator<Item = &'static StreakDef>
```

What a kill earns: every chosen streak that takes just this many.

```rust
pub fn next_reward(
    choices: &[u8; 3],
    progress: u16,
    hardline: bool,
) -> Option<(&'static StreakDef, u16)>
```

```rust
pub fn chosen(streaks: [u8; 3]) -> [u8; 3]
```

A class's chosen streaks, made valid: known ids, no repeats, at least one.

```rust
pub fn next(rewards: &[u8; STACK]) -> Option<&'static StreakDef>
```

The reward the next call-in will use: the newest one earned.

```rust
pub fn push(rewards: &mut [u8; STACK], id: u8)
```

Puts a freshly earned reward on top of the stack; a full stack drops its oldest.

```rust
pub fn pop(rewards: &mut [u8; STACK]) -> Option<u8>
```

Takes the newest reward off the stack.

```rust
pub struct Aircraft {
    pub look: oz_core::content::ShotLook,
    pub hp: f32,
    pub team: u8,
    pub owner: u8,
    /// Hit sphere radius.
    pub radius: f32,
    /// Who hurt it last (for the shoot-down notice).
    pub hit_by: Option<u8>,
}
```

Killstreak aircraft are real things in the sky: drawn, replicated, and shootable by the
other team. Destroying one ends the reward early (a downed jet drops nothing more, a
downed radar plane takes the UAV with it).

```rust
pub struct Recon {
    pub life: f32,
    pub angle: f32,
    /// The advanced UAV: flies higher, sees everyone (and shrugs off an EMP).
    pub advanced: bool,
    /// The counter UAV: shows its side nothing, but blinds the other's radar.
    pub jammer: bool,
}
```

The recon UAV's radar plane, circling the town.

```rust
pub struct Sentry {
    pub owner: u8,
    pub team: u8,
    pub life: f32,
    pub cooldown: f32,
}
```

A killstreak sentry gun: stands where it was set down and shoots enemies it can see.

```rust
pub struct Homing {
    pub target: u8,
    pub speed: f32,
    /// Radians per second it can turn.
    pub turn: f32,
}
```

A drone strike: steers its projectile onto `target` (a player id).

```rust
pub const ARTILLERY_RADIUS: f32 = SHELL_SPREAD + BOMB_RADIUS;
```

```rust
pub const SENTRY_SECONDS: f32 = 45.0;
```

```rust
pub const SENTRY_RANGE: f32 = 38.0;
```

```rust
pub const SENTRY_HEIGHT: f32 = 0.9;
```

The sentry's gun sits this high above its feet (also the centre of its hit sphere).

```rust
pub const EMP_SECONDS: f32 = 20.0;
```

```rust
pub const SWEEP_SECONDS: f32 = 40.0;
```

```rust
pub fn uses_target_map(reward: u8) -> bool
```

```rust
pub fn is_line(reward: u8) -> bool
```

Does it come down in a line that can be turned on the target map?

```rust
pub fn line_direction(reward: u8, look: Vec2) -> Vec2
```

Which way a line runs for someone looking along `look`: smoke goes across, the rest away.

```rust
pub fn target_footprints(reward: u8) -> impl Iterator<Item = (f32, f32)>
```

The ground footprints shown by the client before it sends a call-in.

```rust
pub fn aim_point(
    map: &Map,
    statics: &Statics,
    transform: &Transform,
    input: &PlayerInput,
) -> Vec3
```

```rust
pub fn placement(
    reward: u8,
    map: &Map,
    statics: &Statics,
    feet: Vec3,
    yaw: f32,
) -> Option<Vec3>
```

Ground contact for a reward placed relative to the operator.

```rust
pub const DRONE_SHOOTER: u8 = crate::objective::NOBODY;
```

A sentinel shooter id for drone tracers, so the owner's client does not
mistake them for its own predicted shots.

```rust
pub struct Airstrike {
    pub at: Vec3,
    pub dir: Vec3,
    pub owner: u8,
    pub team: u8,
    pub timer: f32,
    pub flown: bool,
    pub dropped: u8,
    pub load: Load,
}
```

```rust
pub struct Drone {
    pub owner: u8,
    pub team: u8,
    pub life: f32,
    pub cooldown: f32,
    /// Where it circles, around the owner.
    pub orbit: f32,
    /// An attack helicopter: the spot it circles (a drone circles its owner).
    pub guard: Option<Vec3>,
    // and private fields
}
```

```rust
pub struct GuidedMissile;
```

The player can nudge a descending drone missile with their current aim.

```rust
pub struct Cargo {
    pub at: Vec3,
    pub dir: Vec3,
    pub team: u8,
    pub owner: u8,
    pub dropped: bool,
}
```

A cargo plane on its way to drop supplies at `at`.

```rust
pub struct SupplyCrate {
    pub team: u8,
    pub ground: f32,
    pub used: Vec<u8>,
}
```

A supply crate: falls under its parachute, then resupplies each teammate who reaches it once.

```rust
pub const CRATE_USES: u8 = 2;
```

Resupplies in one crate: press Use at it to take one.

```rust
pub fn run_supply(
    time: Res<Time>,
    content: Res<Content>,
    mut commands: Commands,
    mut ids: ResMut<NetIds>,
    mut planes: Query<
        (Entity, &mut Cargo, &mut Transform),
        (Without<SupplyCrate>, Without<Player>),
    >,
    mut crates: Query<
        (
            Entity,
            &crate::net::NetId,
            &mut SupplyCrate,
            &mut Transform,
            &mut crate::loot::Pickup,
        ),
        (Without<Cargo>, Without<Player>),
    >,
    mut players: Query<
        (&Transform, &mut Player, &mut Health, &mut Arsenal),
        (Without<Cargo>, Without<SupplyCrate>),
    >,
    mut orders: MessageReader<CommandEvent>,
    mut fx: MessageWriter<FxEvent>,
)
```

Authority: flies cargo planes, drops their crates, lands them and hands out supplies.

```rust
pub fn use_streaks(
    mut orders: MessageReader<CommandEvent>,
    rules: Res<Rules>,
    map: Res<Map>,
    statics: Res<Statics>,
    mut state: ResMut<MatchState>,
    mut ids: ResMut<NetIds>,
    mut commands: Commands,
    mut players: Query<
        (&mut Player, &Transform, &PlayerInput, &mut Health, Has<crate::bots::Bot>),
    >,
    mut aircraft: Query<(&mut Aircraft, Option<&Recon>)>,
    content: Res<Content>,
    mut fx: MessageWriter<FxEvent>,
)
```

Authority: turns call-in commands into rewards.

```rust
pub fn run_streaks(
    time: Res<Time>,
    content: Res<Content>,
    map: Res<Map>,
    statics: Res<Statics>,
    mut state: ResMut<MatchState>,
    mut commands: Commands,
    mut strikes: Query<
        (Entity, &mut Airstrike, Option<&mut Transform>),
        (Without<Drone>, Without<Player>, Without<Recon>, Without<Sentry>),
    >,
    mut recons: Query<
        (Entity, &mut Recon, &mut Transform),
        (Without<Drone>, Without<Player>, Without<Airstrike>, Without<Sentry>),
    >,
    mut ids: ResMut<NetIds>,
    mut drones: Query<
        (Entity, &mut Drone, &mut Transform),
        (Without<Player>, Without<Airstrike>, Without<Recon>, Without<Sentry>),
    >,
    mut sentries: Query<
        (Entity, &mut Sentry, &mut Transform),
        (Without<Player>, Without<Airstrike>, Without<Recon>, Without<Drone>),
    >,
    mut players: Query<
        (&Transform, &mut Health, &mut Player, &PlayerInput),
        (
            Without<crate::combat::Projectile>,
            Without<crate::structures::Structure>,
            Without<Drone>,
            Without<Sentry>,
        ),
    >,
    smokes: Query<
        (&Transform, &SmokeCloud),
        (
            Without<Player>,
            Without<Drone>,
            Without<Airstrike>,
            Without<Recon>,
            Without<Sentry>,
        ),
    >,
    solids: crate::around::Solids<
        (
            crate::combat::Barriers,
            Without<Player>,
            Without<Drone>,
            Without<Airstrike>,
            Without<Recon>,
            Without<Sentry>,
        ),
    >,
    mut fx: MessageWriter<FxEvent>,
)
```

Authority: UAV timers, falling bombs and hunting drones.

```rust
pub fn steer_strikes(
    time: Res<Time>,
    mut shots: Query<(&mut crate::combat::Projectile, &Transform, &Homing)>,
    players: Query<(&Player, &Transform, &Health)>,
)
```

Authority: steers drone strikes onto their targets (straight on once a target is gone).

```rust
pub fn martyrs(
    content: Res<Content>,
    rules: Res<Rules>,
    mut fx: MessageReader<FxEvent>,
    players: Query<(&Player, &Transform)>,
    mut ids: ResMut<NetIds>,
    mut commands: Commands,
)
```

Authority: a Martyr lets go of a live grenade as they fall.

```rust
pub fn steer(velocity: Vec3, to: Vec3, speed: f32, max_turn: f32) -> Vec3
```

Turns `velocity` toward `to` by at most `max_turn` radians, at `speed`.

```rust
pub fn bots_call_in(
    state: Res<MatchState>,
    bots: Query<(&Player, &PlayerInput, &Health), With<crate::bots::Bot>>,
    mut orders: MessageWriter<CommandEvent>,
)
```

Authority: bots call in what they earn - strikes while they are in a firefight, the rest
as soon as they have it (a sentry where they stand, an EMP or a radar plane any time).

```rust
pub fn bot_streaks(rng: &mut oz_core::rng::Rng) -> [u8; 3]
```

A bot's killstreak picks: three different ones, cheapest first.

```rust
pub fn shoot_down(
    mut commands: Commands,
    mut state: ResMut<MatchState>,
    shots: Query<(Entity, &Transform, &crate::combat::Projectile), Without<Aircraft>>,
    mut aircraft: Query<(Entity, &Transform, &mut Aircraft, Option<&Recon>)>,
    mut fx: MessageWriter<FxEvent>,
)
```

Authority: rockets and grenades that reach an enemy aircraft hurt it (bullets are handled in
`weapons`), and anything shot down falls out of the sky.


## `oz_sim::killstreak::reward`

Reward ids (0 = none).

```rust
pub const UAV: u8 = 1;
```

```rust
pub const SUPPLY: u8 = 2;
```

```rust
pub const AIRSTRIKE: u8 = 3;
```

```rust
pub const DRONE: u8 = 4;
```

```rust
pub const ARTILLERY: u8 = 5;
```

```rust
pub const DRONE_STRIKE: u8 = 6;
```

```rust
pub const SENTRY: u8 = 7;
```

```rust
pub const EMP: u8 = 8;
```

```rust
pub const ADVANCED_UAV: u8 = 9;
```

```rust
pub const SMOKE: u8 = 10;
```

```rust
pub const MORTAR: u8 = 11;
```

```rust
pub const COUNTER_UAV: u8 = 12;
```

```rust
pub const ARMOR: u8 = 13;
```

```rust
pub const NAPALM: u8 = 14;
```

```rust
pub const STEALTH: u8 = 15;
```

```rust
pub const HELICOPTER: u8 = 16;
```

```rust
pub const SWARM: u8 = 17;
```

```rust
pub const NUKE: u8 = 18;
```


## `oz_sim::lagcomp`

Lag compensation.

Remote players see everyone else slightly in the past: snapshots take
time to arrive and are then played back with a small interpolation delay.
Without correction, a shot that was dead-on for the shooter would miss on
the host, because the target has moved on since.

The host therefore records where every player was each frame
([`LagHistory`]). Each client input carries the server time of the world
it was looking at ([`ViewTime`]). When that client fires, the weapon code
asks the history where everyone was *at that moment* and tests the shot
against those poses - so if it was on your screen, it hits. Rewinds are
capped at [`MAX_REWIND`] so very laggy players cannot shoot far into the past.

In co-op the same goes for enemies: while guests are connected the host
also keeps every enemy's hit sphere per frame, and a guest's hitscan and
beam shots test against the swarm as that guest saw it.

```rust
pub const MAX_REWIND: f32 = 0.35;
```

The furthest back a shot can be rewound, in seconds.

```rust
pub struct Pose {
    pub entity: Entity,
    pub feet: Vec3,
    pub stance: u8,
    pub yaw: f32,
    pub alive: bool,
    /// Where leaning moved the head (see [`crate::player::lean_offset`]).
    pub lean: Vec3,
    /// Crouched in cover, hunkered down.
    pub hunker: bool,
    /// Firing blind: where the exposed gun arm was, relative to the feet.
    pub blind: Option<Vec3>,
}
```

Where one player was at one moment.

```rust
pub struct LagHistory { /* private fields */ }
```

* `pub fn record(&mut self, time: f32, poses: Vec<Pose>)`
* `pub fn record_with_enemies(&mut self, time: f32, poses: Vec<Pose>, enemies: Vec<GridItem>)`
* `pub fn len(&self) -> usize`
* `pub fn is_empty(&self) -> bool`
* `pub fn pose_at(&self, time: f32, entity: Entity) -> Option<Pose>` - Where `entity` was at `time`, interpolated between recorded frames.
* `pub fn enemy_raycast(&self, time: f32, origin: Vec3, dir: Vec3, max: f32) -> Option<Option<(f32, GridItem)>>` - The first enemy a ray hits, with every enemy where it was at `time`. `None` when nothing was recorded for then (fall back to the live grid).
* `pub fn clamp(&self, now: f32, view: f32) -> f32` - Clamps a requested rewind time to what is allowed and available.

```rust
pub struct ViewTime(pub f32);
```

The server time of the world a remote player was looking at when they sent their latest input.

```rust
pub fn record_history(
    time: Res<Time>,
    statics: Res<crate::session::Statics>,
    link: Res<crate::net::NetLink>,
    grid: Res<Grid>,
    mut history: ResMut<LagHistory>,
    players: Query<
        (Entity, &Transform, &PlayerInput, &Health, Has<Remote>),
        With<Player>,
    >,
)
```

Authority: records every player as the world sees them this frame - the very
transforms (and stances) that go out in this frame's snapshot. For players
connected from elsewhere that is their played-back position, not their latest
report: guests are shown the host's copy, so that is what they aim at.

```rust
pub fn hunkered(input: &PlayerInput) -> bool
```

Crouched in cover and not aiming over it: hunkered lower.

```rust
pub fn blind_arm(
    statics: &oz_core::collide::StaticWorld,
    feet: Vec3,
    input: &PlayerInput,
) -> Vec3
```

Where a blind-firing player's gun arm sticks out.


## `oz_sim::loader`

Builds worlds off the main thread, so changing the map or the mode never freezes the
screen: the lobby (or the results) stays up and running until the next world is ready.

Only windowed clients ask for it ([`WorldLoader::background`]); dedicated servers and
tests build in place, which keeps them deterministic frame by frame.

```rust
pub struct WorldLoader { /* private fields */ }
```

* `pub fn background() -> Self`
* `pub fn loading(&mut self, recipe: &WorldRecipe) -> bool` - Is this world still being built? Starts it if nothing else is under way. Always false without background loading: the caller builds it itself.
* `pub fn take_ways(&mut self, map: &Arc<GameMap>) -> (Option<StaticWorld>, Option<Nav>)` - The collision and the paths of this world, if they were worked out with it.
* `pub fn take_roads(&mut self, map: &Arc<GameMap>) -> Option<Roads>`
* `pub fn keep_nav(&mut self, map: &Arc<GameMap>, mut nav: Nav)` - The match is over; the next is quite likely on the same ground.
* `pub fn take(&mut self, recipe: &WorldRecipe) -> Option<Arc<GameMap>>` - The finished world, if this is the one that was built.

```rust
pub fn build_ahead(
    mut loader: ResMut<WorldLoader>,
    rules: Res<Rules>,
    state: Res<MatchState>,
)
```

While the host is still choosing, the chosen map is already being built: START is instant.


## `oz_sim::loot`

Scavenge: everyone spawns with a pistol and a spare magazine; everything else is
found. Weapons (with whatever parts they come with), ammo, gear and armour lie
around the town and come back a while after they are taken. Anyone who goes down
drops their gun and some ammo, so the fighting keeps everyone supplied.

Walk over ammo, gear and armour to take them. Walk over a gun to take it while a
hand is free (you carry two); with both full, press Use to swap the gun you are
holding for it - yours drops where you stand.

Every spot is somewhere both teams can walk to from their spawns (the nav grid decides,
ladders included): never inside anything, on a roof with no way up or under water. Better
guns are harder to find: each spot has a [`Tier`] - the riskier the spot (upper floors, the
middle of the map, between the bases), the rarer what lies there. Pistols, SMGs and
shotguns turn up everywhere; rifles and marksman rifles mostly at the riskier spots; sniper
rifles, machine guns, launchers and the costliest attachments only at the riskiest.

The other versus modes have no loot, but the fallen there sometimes drop a box of
ammo (always when their killer is running dry), so nobody is left with an empty gun.

```rust
pub enum Tier {
    Common,
    Uncommon,
    Rare,
}
```

How rare what lies at a loot spot is, by how risky the spot is to reach.

* `pub fn of(def: &WeaponDef) -> Tier` - The tier a gun belongs to: sidearms, SMGs and shotguns are common, rifles (and the marksman rifles among them) uncommon, sniper rifles, machine guns and launchers rare.

```rust
pub enum Loot {
    Weapon { index: u8, parts: [u8; SLOT_COUNT], ammo: u16, reserve: u16 },
    Ammo,
    /// A catalog gear index.
    Gear(u8),
    Armor,
    /// A killstreak supply crate (`killstreak::SupplyCrate`): not taken like loot.
    Supply { team: u8, uses: u8 },
    /// Extraction: something worth credits, taking up bag slots (see `extraction::valuable`).
    Valuable { kind: u8, value: u16, slots: u8 },
    /// Forged maps: full repair.
    Health,
    /// Forged maps: a while of double damage or speed (see `custom::boost`).
    Boost { kind: u8, seconds: u8 },
}
```

What a pickup gives.

```rust
pub struct Offer {
    pub role: oz_core::forge::Role,
    /// Which gun, or which gear.
    pub value: u8,
    pub every: f32,
}
```

What a pad on a forged map always holds, and how long it stays empty (0: for good).

```rust
pub const BOOST_SECONDS: u8 = 20;
```

How long a boost from a pad lasts, in seconds.

```rust
pub fn pad_guns(content: &Catalog) -> Vec<u8>
```

The guns a weapon pad can hold, in the order its setting steps through them.

```rust
pub struct Pickup {
    pub loot: Loot,
    /// Dropped by a fallen player: gone after this many seconds. Placed loot does not expire.
    pub life: Option<f32>,
}
```

Something lying on the ground to take.

```rust
pub struct LootSpot {
    pub at: Vec3,
    pub tier: Tier,
    pub wait: f32,
    pub stocked: Option<Entity>,
    /// A pad on a forged map: always the same thing.
    pub offer: Option<Offer>,
}
```

A place loot appears, and when it comes back after being taken.

```rust
pub struct Dropped;
```

Marks a downed player whose gun has already been dropped.

```rust
pub const ARMORED: f32 = 150.0;
```

Armour raises maximum health to this.

```rust
pub fn scavenge(rules: Option<Res<Rules>>) -> bool
```

Loot runs in scavenge, and in terrorist hunt (fallen hostiles drop their guns and ammo).

```rust
pub fn lying_about(rules: Option<Res<Rules>>) -> bool
```

Is there anything to pick up: scavenged loot, or pads on a forged map?

```rust
pub const GUN_ODDS: [[f32; 3]; 3];
```

Chance a gun at a spot of each tier is of each tier: (common, uncommon, rare).

```rust
pub fn roll(content: &Catalog, rng: &mut Rng, tier: Tier) -> Loot
```

What appears at a spot: mostly guns (with a random set of parts), then ammo, gear, armour.
The spot's tier sets how good a gun it holds and how many and how costly its parts.

```rust
pub fn loot_spots(
    map: &GameMap,
    statics: &StaticWorld,
    nav: &crate::nav::Nav,
    rng: &mut SimRng,
    count: usize,
) -> Vec<(Vec3, Tier)>
```

Where loot lies on a map: `count` spots both teams can walk to from their spawns, each
with its tier - the riskiest fifth rare, the next third uncommon, the rest common.

```rust
pub fn place_spots(
    mut commands: Commands,
    map: Res<Map>,
    statics: Res<Statics>,
    nav: Option<Res<crate::nav::Nav>>,
    mut rng: ResMut<SimRng>,
    spots: Query<(), With<LootSpot>>,
    state: Res<MatchState>,
    rules: Res<Rules>,
)
```

Authority: lays the loot spots out once per match (after the lobby).

```rust
pub fn strip(
    content: &oz_core::content::Catalog,
    player: &mut Player,
    arsenal: &mut Arsenal,
)
```

Puts the kit for scavenge on a player: a pistol, one spare magazine, no gear.

```rust
pub fn run_loot(
    time: Res<Time>,
    content: Res<Content>,
    mut state: ResMut<MatchState>,
    mut rng: ResMut<SimRng>,
    mut ids: ResMut<NetIds>,
    mut commands: Commands,
    mut spots: Query<&mut LootSpot>,
    mut full_told: Local<Vec<(u8, f32)>>,
    mut pickups: Query<(Entity, &Transform, &mut Pickup)>,
    mut players: Query<
        (
            Entity,
            &mut Player,
            &Transform,
            &mut PlayerInput,
            &mut Arsenal,
            &mut Health,
            Has<Dropped>,
        ),
        Without<Pickup>,
    >,
    mut orders: MessageReader<CommandEvent>,
    mut fx: MessageWriter<FxEvent>,
    rules: Res<Rules>,
)
```

Authority: restocks spots, ages dropped guns, drops the guns of the fallen, and hands
out whatever players walk over (or ask for with Use).

```rust
pub fn low_on_ammo(content: &Content, arsenal: &Arsenal) -> bool
```

Is a gun carried running dry: less than a spare magazine left behind the one loaded?
(Sidearms with endless reserve do not count: nobody wants to be left with only those.)

```rust
pub fn ammo_drops(rules: Option<Res<Rules>>) -> bool
```

Versus modes without loot: the fallen sometimes drop ammo.

```rust
pub const AMMO_DROP_CHANCE: f32 = 0.25;
```

Chance someone killed drops an ammo box when their killer is not short of ammo.

```rust
pub fn drop_ammo(
    content: Res<Content>,
    state: Res<MatchState>,
    mut rng: ResMut<SimRng>,
    mut ids: ResMut<NetIds>,
    mut commands: Commands,
    mut kills: MessageReader<FxEvent>,
    players: Query<(&Player, &Transform, &Arsenal)>,
    boxes: Query<(Entity, &Pickup)>,
)
```

Authority, versus modes without loot: a kill sometimes leaves an ammo box where the
victim fell, always when the killer is low on ammo. Never more than a few at once:
past that the oldest one goes.

```rust
pub fn take_dropped_ammo(
    time: Res<Time>,
    content: Res<Content>,
    mut commands: Commands,
    mut boxes: Query<(Entity, &Transform, &mut Pickup)>,
    mut players: Query<(&Player, &Transform, &mut Arsenal, &Health)>,
    mut fx: MessageWriter<FxEvent>,
)
```

Authority, versus modes without loot: ages the dropped ammo boxes and hands them to
whoever walks over one with room for it.

```rust
pub fn nearest_gun<'a>(
    from: Vec3,
    pickups: impl Iterator<Item = (&'a Transform, &'a Pickup)>,
) -> Option<Vec3>
```

Where a bot with empty hands should go: the nearest gun on the ground.

```rust
pub fn encode(loot: &Loot) -> (u8, u8, u32)
```

Packs loot for a snapshot: (sub, aux, 24 bits of parts).

```rust
pub fn decode(sub: u8, aux: u8, packed: u32) -> Loot
```


## `oz_sim::nav`

Navigation for AI on every floor: a layered walkability grid built from
the map and its static collision, A* search, and line-of-sight path
smoothing.

Each half-metre column of the map holds one node per surface you can
stand on there: the ground, a stair step, an upper floor, a rooftop.
Neighbouring nodes connect when the height difference is a step you can
walk, so stairs join floors and walls with a floor above them do not.

The grid is built once per match on the authority. Searches reuse scratch
buffers (generation-stamped, so nothing is cleared between searches) and a
per-frame budget keeps a crowd of bots from all searching at once.

```rust
pub struct Nav { /* private fields */ }
```

* `pub fn build(map: &GameMap, statics: &StaticWorld) -> Nav`
* `pub fn shut_off(&mut self, works: Vec<oz_core::collide::Aabb>)` - Closes the ground these boxes stand on (and opens what the last lot did): walkers and waypoints go round them.
* `pub fn reach_floors(&self, from: Vec3) -> ReachGrid` - For every column, every floor anyone standing at `from` can walk to there: the floors a crowd on foot can reach. Horde uses it to keep players off perches nothing could ever climb up to.
* `pub fn walkable_cells(&self) -> usize`
* `pub fn reaches(&self, from: Vec3, to: Vec3) -> bool` - Can someone standing at `from` walk (and climb ladders) to stand right at `to`: a surface under it within a step, and a way there? False for a roof with no way up, a pocket walled off, or a point in the air or inside something.
* `pub fn walkable(&self, p: Vec3) -> bool` - Is there a surface to stand on near this point (at about its height)?
* `pub fn line_clear(&self, a: Vec3, b: Vec3) -> bool` - Can you walk straight from `a` to `b` (staying on walkable ground, stepping only up and down steps)?
* `pub fn path_toward(&self, scratch: &mut NavScratch, from: Vec3, to: Vec3, climb: f32) -> Option<Vec<Vec3>>` - A path to `to`, or when nothing walks right up to it (someone up on a crate or a machine with no way onto it), to the floor beside it that `from` can get to: as close as possible, and no more than `climb` below it if there is such a floor.
* `pub fn path(&self, scratch: &mut NavScratch, from: Vec3, to: Vec3) -> Option<Vec<Vec3>>` - A* from `from` to `to`, then smoothed to as few straight legs as possible.

```rust
pub struct ReachGrid { /* private fields */ }
```

Every walkable floor reachable in each half-metre column (see [`Nav::reach_floors`]): the
ground, and on maps with storeys, each floor above it.

* `pub fn highest_near(&self, p: Vec2, radius: f32) -> f32` - The highest reachable floor within `radius` metres of `p` (`NEG_INFINITY` if none).
* `pub fn any_near(&self, p: Vec2, radius: f32, low: f32, high: f32) -> bool` - Is there a reachable floor within `radius` metres of `p`, between heights `low` and `high`?
* `pub fn highest_below(&self, p: Vec3, radius: f32) -> f32` - The highest reachable floor within `radius` metres of `p` that is no higher than `p` itself (`NEG_INFINITY` if none): the storey someone standing at `p` is on.

```rust
pub struct NavScratch { /* private fields */ }
```

Reusable A* buffers.

```rust
pub struct NavBudget(pub u32);
```

Searches allowed this frame; refilled every frame.

```rust
pub fn refill_budget(
    mut budget: ResMut<NavBudget>,
    bots: Query<(), With<crate::bots::Bot>>,
)
```

The more bots there are, the more searches they share: none waits long for its way.


## `oz_sim::net`

Host/client replication.

The model is deliberately simple and cheap:

* The host owns the simulation. Clients send their input (and their own
  position - movement is owner-authoritative so it feels instant) plus
  [`PlayerCommand`]s for anything that changes shared state. What cannot be is not
  taken (see [`crate::referee`]).
* The host broadcasts quantised [`Snapshot`]s (17 bytes per entity) at
  20 Hz, dropping to 10 Hz for very large battles. Slow-changing entities
  (structures, ore) only travel in periodic "full" snapshots or when the
  set changes.
* Every snapshot is stamped with the host's clock. Clients keep a
  [`ServerClock`] and play remote entities back [`INTERPOLATION`] seconds
  behind it from a small buffer, which is smooth even with jitter. Inputs
  carry that playback time, so the host can rewind for lag compensation
  (see [`crate::lagcomp`]).
* Quick taps between input sends are latched so no shot is ever lost, and
  both sides drop connections that go silent.
* One-shot effects travel as [`FxEvent`] batches, so clients replay the
  exact same tracers, explosions and sounds as the host.

Clients spawn the same components the host has (`Enemy`, `Structure`,
...), so the presentation layer does not know or care which side it is on.

```rust
pub const PROTOCOL: u32 = 48;
```

```rust
pub const REJOIN_WINDOW: f32 = 600.0;
```

How long the host remembers someone who dropped, so they can reconnect into the same seat.

```rust
pub const INTERPOLATION: f32 = 0.1;
```

How far behind the host's clock clients play back remote entities.

```rust
pub struct NetId(pub u32);
```

Stable identity of a replicated entity across machines.

```rust
pub struct NetIds { /* private fields */ }
```

* `pub fn next(&mut self) -> NetId`

```rust
pub struct Remote {
    /// Where playback last put the entity (see [`smooth_remote`]); on the host, anything
    /// else having moved a remote player since means the authority teleported them.
    pub placed: Option<Vec3>,
    /// Host: whether what a guest reports can be (see [`crate::referee`]).
    pub trail: crate::referee::Trail,
    // and private fields
}
```

Recent positions of an entity driven over the network: (time, position, yaw), oldest first.

* `pub fn at(time: f32, pos: Vec3, yaw: f32) -> Self`
* `pub fn push(&mut self, time: f32, pos: Vec3, yaw: f32)`
* `pub fn latest(&self) -> Option<(Vec3, f32)>`
* `pub fn reset(&mut self, time: f32, pos: Vec3, yaw: f32)` - Forgets every sample: the entity is at `pos` from `time` on (a teleport).
* `pub fn push_look(&mut self, time: f32, look: Look)`
* `pub fn look_at(&self, time: f32) -> Option<Look>` - The pose in force at `time`: the newest one sent no later than then.
* `pub fn sample(&self, time: f32) -> Option<(Vec3, f32)>` - Position and yaw at `time`, interpolated between the samples around it.

```rust
pub struct Look {
    pub flags: u8,
    pub pitch: i8,
    pub aux: u8,
    pub limbs: u8,
    pub extra: u8,
}
```

A remote player's pose bits from a snapshot (see [`EntState`]).

```rust
pub struct Warp {
    pub seq: u16,
    pub at: Vec3,
    /// The last number the guest has confirmed.
    pub acked: u16,
}
```

Host: authority moves of a remote player (respawns, round resets, team swaps). Owners
move themselves, so without this the guest's next position report would drag them
straight back to where they were (where they died). Each move gets a number; the guest
jumps there on hearing it and echoes the number back, and until then its reports are ignored.

* `pub fn new(at: Vec3) -> Self`
* `pub fn pending(&self) -> bool`

```rust
pub fn remote_seat(now: f32, spawn: Vec3) -> impl Bundle
```

Host: what a player connected from elsewhere carries on top of [`player_bundle`].

```rust
pub struct ServerClock {
    pub offset: f32,
    pub synced: bool,
}
```

Client: estimate of the host's clock (`host time = local time + offset`).

* `pub fn now(&self, local: f32) -> f32`
* `pub fn view(&self, local: f32) -> f32` - The moment of the world a client is currently showing.

```rust
pub struct Ping(pub u16);
```

Round-trip time to the host in milliseconds (clients), for display.

```rust
pub enum JoinRole {
    Player,
    Spectator,
}
```

```rust
pub enum C2S {
    /// `token` identifies this install across reconnects (0 = none).
    Hello { protocol: u32, name: String, token: u64 },
    /// `view` is the server time of the world the client is showing (for lag compensation).
    /// `warp` is the last [`Warp`] the client has jumped to; `pos` only counts once it is current.
    Input { epoch: u32, input: PlayerInput, pos: Vec3, view: f32, warp: u16 },
    Command { epoch: u32, command: PlayerCommand },
    /// `sent` comes back in a pong; `rtt` reports the last measured round trip in ms.
    Ping { sent: f32, rtt: u16 },
    SpectatorHello { protocol: u32, name: String, token: u64 },
    WatchSubject { epoch: u32, fighter: Option<u8> },
}
```

```rust
pub enum S2C {
    /// `epoch` counts the host's relaunches; snapshots from any other epoch are stale.
    Welcome { seat: Seat, role: JoinRole, rules: Rules, epoch: u32 },
    /// The lobby is reloading on new rules (a new mode or map, or the rematch): drop this
    /// match, build the world from `rules` and carry on as `team`, on the same connection.
    Relaunch { rules: Rules, team: u8, role: JoinRole, epoch: u32 },
    /// The host changed a setting that needs no new world (score limit, bots, ...).
    Rules { epoch: u32, rules: Rules },
    Refused(String),
    Snapshot(Snapshot),
    You { epoch: u32, private: Private },
    Fx { epoch: u32, effects: Vec<FxEvent> },
    Pong { sent: f32 },
    LobbySeat { epoch: u32, seat: Seat, role: JoinRole },
    Observers { epoch: u32, names: Vec<String> },
    ObserverGear { epoch: u32, frame: ObserverGear },
    /// Forge: something was built, changed or taken away.
    Forge { epoch: u32, change: crate::forge::Change },
    /// A custom game or a map someone sent, or the one asked for.
    Gift(crate::share::Gift),
}
```

```rust
pub struct ObserverGear { /* private fields */ }
```

One watched fighter's equipment at a snapshot timestamp.

```rust
pub struct EntState {
    pub id: u32,
    pub kind: u8,
    /// Player id, enemy kind, projectile look, structure kind or ore type.
    pub sub: u8,
    /// Whole steps of [`Quant`], and what they leave over of x and z in sixteenths of a step (four
    /// bits each): on a map four kilometres across a step is six centimetres, too much to walk in.
    pub pos: ([i16; 3], u8),
    pub yaw: u8,
    /// Look pitch (players), quantised to i8.
    pub pitch: i8,
    /// Health fraction, 0..=255.
    pub hp: u8,
    /// Kind-specific byte: attack / shot counters, current weapon.
    pub aux: u8,
    /// Players: presentation flags (stance, aiming, reloading...).
    pub flags: u8,
    /// Players: limbs shot off (`player::limb` bits).
    pub limbs: u8,
    /// Players: bit 0 = flashlight on, upper bits = optic zoom step.
    pub extra: u8,
    /// Players: their team, and what they are about as (`forge::form`).
    pub team: u8,
    pub form: u8,
}
```

21 bytes on the wire.

```rust
pub struct Snapshot {
    /// The host's clock when this snapshot was taken.
    pub time: f32,
    /// Which relaunch of the match this belongs to (see [`S2C::Welcome`]).
    pub epoch: u32,
    /// Full snapshots also carry static entities and prune ones that vanished.
    pub full: bool,
    pub state: MatchState,
    pub entities: Vec<EntState>,
}
```

```rust
pub struct Private {
    pub health: Health,
    pub arsenal: Arsenal,
    pub respawn: f32,
    pub team: u8,
    pub gear_left: u8,
    /// Which gear the class carries.
    pub gear: u8,
    /// Killstreak progress and earned rewards.
    pub streak: u16,
    pub streak_progress: u16,
    pub rewards: [u8; crate::killstreak::STACK],
    pub streaks: [u8; 3],
    /// Limbs shot off, and how much each has left (0..255 of `LIMB_HP`).
    pub lost: u8,
    pub limbs: [u8; 4],
    /// The active perk, for client-side prediction and presentation.
    pub perk: u8,
    /// The latest authority move of this player ([`Warp`]): its number and where to.
    pub warp: u16,
    pub warp_at: Vec3,
    pub form: u8,
}
```

State only its owner needs.

```rust
pub struct HostLink {
    pub host: Host<C2S, S2C>,
    /// Peer -> player id, once they have said hello.
    pub peers: HashMap<PeerId, u8>,
    /// The port players connect to.
    pub port: u16,
    /// Automatic router port forwarding, if attempted.
    pub router: Option<Arc<Mutex<PortStatus>>>,
    /// Join-code matchmaking by code (internet hosts only).
    pub rendezvous: Option<Rendezvous>,
    /// Seconds a dropped player's robot waits for them before it is taken out of the match.
    pub grace: f32,
    /// Relaunches so far (see [`S2C::Relaunch`]).
    pub epoch: u32,
    // and private fields
}
```

* `pub fn resend_soon(&mut self)` - Send a full snapshot on the next frame.
* `pub fn router_status(&self) -> Option<PortStatus>`
* `pub fn join_code(&self) -> Option<String>` - The code friends type to join, if this host is reachable that way.
* `pub fn public_addr(&self) -> Option<std::net::SocketAddr>` - Our address as the internet sees it.

```rust
pub const ORPHAN_GRACE: f32 = 12.0;
```

How long a dropped guest's robot stays in the match by default.

```rust
pub fn announce_relaunch(host: &mut HostLink, rules: &Rules, teams: &[(u8, u8)])
```

Host: tells every guest the lobby is reloading on `rules`, with the team each will be on.

```rust
pub fn spectators_allowed(rules: &Rules) -> bool
```

```rust
pub struct ClientLink {
    pub client: Client<S2C, C2S>,
    pub player: u8,
    pub role: JoinRole,
    /// Where we connected and who we are, for reconnecting.
    pub address: String,
    /// The join code used, if any (reconnects go through it again).
    pub code: Option<String>,
    pub name: String,
    pub token: u64,
    /// The host's relaunch count this client is in step with.
    pub epoch: u32,
    // and private fields
}
```

* `pub fn watch_subject(&mut self, fighter: Option<u8>)`

```rust
pub enum NetLink {
    None,
    Host(HostLink),
    Client(ClientLink),
}
```

* `pub fn remote_players(&self) -> usize`
* `pub fn remote_guests(&self) -> usize`

```rust
pub fn host_setup(
    rules: Rules,
    player_name: impl Into<String>,
    addr: &str,
    dedicated: bool,
) -> std::io::Result<MatchSetup>
```

Opens a listen server and returns a setup ready for [`PendingMatch`].
Loopback-only hosts (tests, local experiments) skip LAN discovery and router setup.

```rust
pub fn default_board() -> Boards
```

The message boards that join codes also go through (see [`Boards::chosen`]).

```rust
pub fn host_setup_with(
    rules: Rules,
    player_name: impl Into<String>,
    addr: &str,
    dedicated: bool,
    board: Option<impl Into<Boards>>,
) -> std::io::Result<MatchSetup>
```

Like [`host_setup`], with an explicit board for join codes (`None` = no code).

```rust
pub struct Joining { /* private fields */ }
```

A connection that is waiting for the host's welcome.

```rust
pub struct LostHost {
    pub address: String,
    pub code: Option<String>,
    pub name: String,
    pub token: u64,
    pub role: JoinRole,
}
```

Set when a client loses its host unexpectedly: where to reconnect.

```rust
pub struct ObserverList(pub Vec<String>);
```

Lobby spectators are kept separate from the simulation's fighter roster.

```rust
pub enum JoinStatus {
    Idle,
    Connecting,
    /// Joining by code; the text says how far it got.
    Finding(String),
    Failed(String),
}
```

Outcome of the last join attempt, for menus to display.

```rust
pub fn join(commands: &mut Commands, addr: &str, name: impl Into<String>)
```

```rust
pub fn join_as(
    commands: &mut Commands,
    addr: &str,
    name: impl Into<String>,
    token: u64,
)
```

Joins with a reconnect token: a host that remembers the token gives back the same seat, team and score.

```rust
pub fn join_as_role(
    commands: &mut Commands,
    addr: &str,
    name: impl Into<String>,
    token: u64,
    role: JoinRole,
)
```

```rust
pub fn join_code(
    commands: &mut Commands,
    code: &str,
    name: impl Into<String>,
    token: u64,
)
```

Joins with a code from the host's lobby: finds the host through the public
board, then both sides punch through their routers.

```rust
pub fn join_code_role(
    commands: &mut Commands,
    code: &str,
    name: impl Into<String>,
    token: u64,
    role: JoinRole,
)
```

```rust
pub fn join_code_with(
    commands: &mut Commands,
    code: &str,
    name: impl Into<String>,
    token: u64,
    board: impl Into<Boards>,
)
```

```rust
pub fn join_code_with_role(
    commands: &mut Commands,
    code: &str,
    name: impl Into<String>,
    token: u64,
    role: JoinRole,
    board: impl Into<Boards>,
)
```

```rust
pub fn poll_joining(
    time: Res<Time>,
    joining: Option<ResMut<Joining>>,
    mut pending: ResMut<PendingMatch>,
    mut commands: Commands,
)
```

```rust
pub fn host_receive(
    (time, real): (Res<Time>, Res<Time<Real>>),
    mut link: ResMut<NetLink>,
    content: Res<Content>,
    (map, statics, pads): (Res<Map>, Res<Statics>, Option<Res<Pads>>),
    rules: Res<Rules>,
    modes: Res<crate::session::Modes>,
    state: Res<MatchState>,
    mut ids: ResMut<NetIds>,
    mut commands: Commands,
    mut players: Query<
        (Entity, &mut Player, &mut PlayerInput, &mut Remote, &Arsenal, Option<&mut Warp>),
    >,
    everyone: Query<(&Player, Has<crate::bots::Bot>), Without<Remote>>,
    mut orders: MessageWriter<CommandEvent>,
    mut fx: MessageWriter<FxEvent>,
)
```

Host: accept players, apply their input, forward their commands.

```rust
pub fn host_send(
    time: Res<Time>,
    real: Res<Time<Real>>,
    mut link: ResMut<NetLink>,
    rules: Res<Rules>,
    state: Res<MatchState>,
    players: Query<
        (
            &NetId,
            &Player,
            &Transform,
            &Health,
            &Arsenal,
            &PlayerInput,
            &crate::player::Mover,
            Option<&Warp>,
        ),
    >,
    enemies: Query<(&NetId, &Enemy, &Transform, &Health)>,
    (
        shots,
        mines,
        drones,
        pickups,
    ): (
        Query<(&NetId, &Projectile, &Transform)>,
        Query<(&NetId, &crate::combat::Mine, &Transform)>,
        Query<(&NetId, &crate::killstreak::Aircraft, &Transform)>,
        Query<(&NetId, &crate::loot::Pickup, &Transform)>,
    ),
    structures: Query<(&NetId, &Structure, &Transform, &Health)>,
    ores: Query<(&NetId, &OreNode, &Transform)>,
    changed: Query<(), Or<(Added<Structure>, Added<OreNode>)>>,
    mut removed: RemovedComponents<Structure>,
    mut fx: MessageReader<FxEvent>,
)
```

Host: broadcast snapshots, private state and effects.

```rust
pub fn client_receive(
    time: Res<Time>,
    mut clock: ResMut<ServerClock>,
    mut ping: ResMut<Ping>,
    mut net: ResMut<NetLink>,
    content: Res<Content>,
    mut rules: ResMut<Rules>,
    mut state: ResMut<MatchState>,
    mut commands: Commands,
    mut local: Query<
        (
            Entity,
            &mut Health,
            &mut Arsenal,
            &mut Player,
            &mut Transform,
            Option<&mut crate::player::Mover>,
        ),
        With<LocalPlayer>,
    >,
    mut remotes: Query<
        (
            &mut Remote,
            Option<&mut Health>,
            Option<&mut Enemy>,
            Option<&mut Structure>,
            Option<&mut OreNode>,
            Option<&mut PlayerInput>,
            Option<&mut Player>,
        ),
        Without<LocalPlayer>,
    >,
    mut fx: MessageWriter<FxEvent>,
    mut next: ResMut<NextState<MatchPhase>>,
    mut pending: ResMut<PendingMatch>,
    (
        map,
        mut observers,
        mut forged,
    ): (Res<Map>, ResMut<ObserverList>, Option<ResMut<crate::forge::Forged>>),
)
```

Client: apply snapshots, private state and effects.

```rust
pub fn client_send(
    time: Res<Time>,
    real: Res<Time<Real>>,
    clock: Res<ServerClock>,
    mut link: ResMut<NetLink>,
    local: Query<(&PlayerInput, &Transform), With<LocalPlayer>>,
    mut orders: MessageReader<CommandEvent>,
)
```

Client: send input at a fixed rate, and commands immediately.

```rust
pub fn smooth_remote(
    time: Res<Time>,
    role: Res<NetRole>,
    clock: Res<ServerClock>,
    mut remotes: Query<
        (&mut Transform, &mut Remote, Option<&mut PlayerInput>, Option<&mut Player>),
    >,
)
```

Plays networked entities back from their sample buffers, a little in the past.
On clients, other players' stance, aim and flags play back on the same clock, so the
body you see (and shoot at) is the one the host had at that moment - which is exactly
what lag compensation rewinds to (see [`crate::lagcomp`]).

```rust
pub fn detect_warps(
    time: Res<Time>,
    mut players: Query<(&Transform, &mut Remote, &mut Warp, &Player, &Health)>,
)
```

Host: notices the simulation moving a remote player (a respawn, a round reset, a team
swap) and turns it into a [`Warp`] the guest has to acknowledge. Until it does, playback
holds them where the authority put them.

```rust
pub fn print_join_code(link: Res<NetLink>, mut said: Local<(bool, bool)>)
```

Dedicated servers: prints the join code, and the public address once it is known.


## `oz_sim::objective`

Objective modes on top of the versus plumbing in [`crate::versus`].

* Domination (`Rules::domination`): three points, A by team 0's base, B in the middle
  and C by team 1's. Stand in one to take it - faster with friends, frozen while an
  enemy stands in it too. Every point a team holds scores for it every few seconds;
  kills score nothing.
* Search and destroy (`Rules::bomb`): rounds with one life each. The attackers pick
  the bomb up at their base, carry it to site A or B by the defenders' base and plant
  it (hold Use); the defenders defuse it (hold Use) before the fuse runs out. A round
  is won by wiping out the other side, by the blast, by a defuse, or (defenders) by
  running out the clock. Sides swap at half time; `score_limit` is rounds to win.

Everything a client needs to draw is in [`Objective`], replicated inside
[`MatchState`]. Points and sites are placed on the authority from the map's bases,
its waypoints (indoor maps) and the navigation grid, so every one can be walked to.

```rust
pub const NEUTRAL: u8 = 2;
```

No team: an untaken point.

```rust
pub const NOBODY: u8 = 255;
```

No player.

```rust
pub const LETTERS: [&str; 16];
```

```rust
pub fn letter(index: usize) -> &'static str
```

The letter of objective number `index`.

```rust
pub const TEAM_NAMES: [&str; 2] = ["TEAL", "CORAL"];
```

```rust
pub const POINT_RADIUS: f32 = 5.5;
```

Domination: how far from a point's centre you can stand and still be taking it.

```rust
pub const CAPTURE_SECONDS: f32 = 7.0;
```

Domination: seconds for one player to take a point (more players are faster).

```rust
pub const SCORE_EVERY: f32 = 2.0;
```

Domination: every held point scores one point this often.

```rust
pub const SITE_RADIUS: f32 = 3.5;
```

Search and destroy: how close to a site's centre the bomb can be planted.

```rust
pub const PLANT_SECONDS: f32 = 4.0;
```

```rust
pub const DEFUSE_SECONDS: f32 = 6.0;
```

```rust
pub const FUSE_SECONDS: f32 = 40.0;
```

```rust
pub const ROUND_SECONDS: f32 = 120.0;
```

```rust
pub const ROUND_BREAK: f32 = 6.0;
```

Pause between a decided round and the next.

```rust
pub const PICKUP_REACH: f32 = 1.6;
```

Walk within this of the bomb to pick it up; stand within this of a planted one to defuse.

```rust
pub const DEFUSE_REACH: f32 = 2.0;
```

```rust
pub const BLAST_RADIUS: f32 = 16.0;
```

The blast: everyone this close is caught, the nearest worst.

```rust
pub struct Point {
    pub at: Vec3,
    /// The team holding it, or [`NEUTRAL`].
    pub owner: u8,
    /// The team taking it ([`NEUTRAL`] for nobody) and how far along they are (0-1).
    pub taking: u8,
    pub progress: f32,
    /// Both teams are standing in it.
    pub contested: bool,
    /// How far from its centre you can stand and still be taking it.
    pub radius: f32,
}
```

A domination point or a bomb site.

* `pub fn new(at: Vec3) -> Self`
* `pub fn wide(at: Vec3) -> Self` - A Battlefield point: wide enough to fight over with a squad, slower to take.
* `pub fn holds(&self, feet: Vec3) -> bool` - Is someone standing at `feet` inside the point?
* `pub fn tick(&mut self, present: [usize; 2], dt: f32) -> Option<u8>` - One frame of capturing, given how many of each team stand in the point. Returns the team that just took it.

```rust
pub fn in_site(site: Vec3, feet: Vec3) -> bool
```

Search and destroy: is `feet` inside a bomb site?

```rust
pub struct Objective {
    /// See [`kind`].
    pub kind: u8,
    /// Domination: A, B, C. Search and destroy: sites A and B.
    pub points: Vec<Point>,
    /// Domination: seconds towards the next payout.
    pub tally: f32,
    /// Search and destroy: 1-based round number (0 before the first).
    pub round: u8,
    /// The attacking team this round.
    pub attackers: u8,
    /// See [`stage`].
    pub stage: u8,
    /// Seconds left in the round while playing; until the next round once it is over.
    pub clock: f32,
    /// See [`bomb`].
    pub bomb: u8,
    /// Where the bomb is (its carrier's feet while carried).
    pub bomb_at: Vec3,
    /// Who carries it - or, once planted, who planted it.
    pub carrier: u8,
    /// Seconds until a planted bomb goes off.
    pub fuse: f32,
    /// The site it is planted at; before that, the site the attacking bots are heading for.
    pub site: u8,
    /// Who is planting or defusing, and how far along (0-1).
    pub actor: u8,
    pub progress: f32,
    /// Players still standing on each team.
    pub alive: [u8; 2],
    /// Last round's winner and why, for the HUD.
    pub last_winner: u8,
    pub last_reason: String,
}
```

The objective state of the match, sent to every client with the rest of [`MatchState`].

* `pub fn defenders(&self) -> u8`
* `pub fn tick_bomb(&mut self, agents: &[Agent], dt: f32) -> Vec<BombEvent>` - One frame of the bomb: pick-ups, drops, planting, defusing and the fuse.
* `pub fn round_winner(&self, alive: [usize; 2]) -> Option<(u8, &'static str)>` - Who has won the round, and how, given how many of each team are standing.

```rust
pub struct Agent {
    pub id: u8,
    pub team: u8,
    pub at: Vec3,
    pub alive: bool,
    /// Holding Use.
    pub using: bool,
}
```

Someone on the field, as the objective sees them.

```rust
pub enum BombEvent {
    PickedUp(u8),
    Dropped,
    Planted { site: u8, by: u8 },
    Defused { by: u8 },
    Exploded,
}
```

What happened to the bomb this frame.

```rust
pub fn objective_mode(rules: Option<Res<Rules>>) -> bool
```

Run condition: a versus match with an objective.

```rust
pub fn battle_is_over(points: usize, now: f32) -> Option<usize>
```

On the largest maps, where the two sides could go a long time without meeting: the point the
battle is over just now. Half of each side's bots lean toward it, whoever has it.

```rust
pub fn drawn_to(i: usize, points: usize, who: u8, now: f32) -> f32
```

How much nearer (metres) that point seems to bot `who`.

```rust
pub fn domination_points(
    map: &GameMap,
    statics: &StaticWorld,
    nav: Option<&Nav>,
    scratch: &mut NavScratch,
) -> Vec<Vec3>
```

Domination's three points: A on team 0's side, B in the middle, C on team 1's side.

```rust
pub fn bomb_sites(
    map: &GameMap,
    statics: &StaticWorld,
    nav: Option<&Nav>,
    scratch: &mut NavScratch,
    defenders: u8,
) -> Vec<Vec3>
```

Search and destroy's two sites, A and B: side by side in front of the defenders' base.

```rust
pub fn bomb_home(
    map: &GameMap,
    statics: &StaticWorld,
    nav: Option<&Nav>,
    scratch: &mut NavScratch,
    attackers: u8,
) -> Vec3
```

Where the bomb waits at the start of a round: the middle of the attackers' base.

```rust
pub fn domination_spawn(
    map: &GameMap,
    statics: &StaticWorld,
    team: u8,
    id: u8,
    points: &[Point],
    enemies: &[Vec3],
) -> Vec3
```

Domination respawns: by a point your team holds when no enemy is near it, else the
safest spot in your base.

```rust
pub struct Placed { /* private fields */ }
```

Where the points and sites go on the current map, worked out once per match.

```rust
pub fn run_objectives(
    time: Res<Time>,
    rules: Res<Rules>,
    content: Res<Content>,
    (map, statics, nav): (Res<Map>, Res<Statics>, Option<Res<Nav>>),
    mut scratch: ResMut<NavScratch>,
    mut state: ResMut<MatchState>,
    mut rng: ResMut<SimRng>,
    mut players: Query<
        (&mut Player, &mut Health, &mut Transform, &mut Arsenal, &mut PlayerInput),
    >,
    mut fx: MessageWriter<FxEvent>,
    mut placed: Local<Placed>,
)
```

Authority: runs domination and search and destroy.


## `oz_sim::objective::kind`

Which objective mode is running ([`Objective::kind`]).

```rust
pub const NONE: u8 = 0;
```

```rust
pub const DOMINATION: u8 = 1;
```

```rust
pub const BOMB: u8 = 2;
```


## `oz_sim::objective::bomb`

Where the bomb is ([`Objective::bomb`]).

```rust
pub const HOME: u8 = 0;
```

Lying at the attackers' base at the start of a round.

```rust
pub const CARRIED: u8 = 1;
```

```rust
pub const DROPPED: u8 = 2;
```

On the floor where its carrier went down.

```rust
pub const PLANTED: u8 = 3;
```

```rust
pub const DEFUSED: u8 = 4;
```

```rust
pub const EXPLODED: u8 = 5;
```


## `oz_sim::objective::stage`

Search and destroy round stages ([`Objective::stage`]).

```rust
pub const WAITING: u8 = 0;
```

```rust
pub const PLAYING: u8 = 1;
```

```rust
pub const OVER: u8 = 2;
```

The round is decided: a short pause before the next one.


## `oz_sim::orders`

Validates and applies [`PlayerCommand`]s. Purchases, builds and upgrades
all pass through here on the authority, so single-player and online play
share one code path and clients can never grant themselves anything.

```rust
pub const BUILD_REACH: f32 = 10.0;
```

```rust
pub const DRILL_SNAP: f32 = 3.5;
```

```rust
pub fn process_commands(
    mut events: MessageReader<CommandEvent>,
    content: Res<Content>,
    map: Res<Map>,
    statics: Res<crate::session::Statics>,
    rules: Res<Rules>,
    mut state: ResMut<MatchState>,
    mut ids: ResMut<NetIds>,
    mut commands: Commands,
    mut players: Query<(&mut Player, &Transform, &mut Arsenal, &mut Health)>,
    solids: Query<(Entity, &Transform, &Solid)>,
    structures: Query<&Structure>,
    ores: Query<(Entity, &Transform), With<OreNode>>,
    stations: Query<&Transform, With<Station>>,
    mut fx: MessageWriter<FxEvent>,
)
```


## `oz_sim::player`

Players: input, stances, first-person movement over terrain and
buildings, health, burning and respawn.

```rust
pub const EYE: f32 = 1.68;
```

Standing eye height above the feet.

```rust
pub const WALK_SPEED: f32 = 5.4;
```

```rust
pub const SPRINT_SPEED: f32 = 8.2;
```

```rust
pub const CHUTE_FALL: f32 = 6.0;
```

How fast a parachute comes down, metres a second.

```rust
pub const BODY_RADIUS: f32 = 0.3;
```

```rust
pub const LADDER_STANDOFF: f32 = 0.45;
```

How far out from its rungs a climber's body hangs: enough to clear the
wall and the floor slabs that stick out of it.

```rust
pub const LEAN_REACH: f32 = 0.6;
```

How far the head moves out when leaning around cover.

```rust
pub const LEAN_ROLL: f32 = 0.3;
```

Body roll at full lean, in radians (for presentation).

```rust
pub fn lean_offset(statics: &StaticWorld, feet: Vec3, input: &PlayerInput) -> Vec3
```

Where leaning puts the eye relative to standing straight: sideways,
cut short by any wall in the way. Nothing while prone.

```rust
pub fn eye_point(statics: &StaticWorld, feet: Vec3, input: &PlayerInput) -> Vec3
```

The point a player sees and shoots from.

```rust
pub fn shot_origin(statics: &StaticWorld, feet: Vec3, input: &PlayerInput) -> Vec3
```

Where shots start. Normally the eye; when firing blind from cover, the gun
held out round the corner (`lean` set) or up over the top of low cover.

```rust
pub const PERCH: f32 = 1.3;
```

Horde: the highest a robot may stand above the floors the husks can walk to. Anything a
husk can claw up at or climb onto is fine; a perch above that (a truck cab, a stack of
crates, a wall top) would leave the squad out of reach for good, so you slide off it.

```rust
pub const CLAW: f32 = 1.1;
```

Horde: how far from a floor husks can walk to a robot may stand (a husk's claws reach that far).

```rust
pub struct Perches {
    pub reach: crate::nav::ReachGrid,
    /// The map's ground: anything up to [`PERCH`] above it is always fine.
    pub ground: f32,
}
```

Horde: where the husks can get to, for [`PERCH`].

* `pub fn limit(&self, p: Vec3) -> f32` - The highest a robot may stand at `p`.
* `pub fn allows(&self, p: Vec3) -> bool` - May a robot stand at `p`: no perch, and no nook out of every husk's reach either?
* `pub fn way_down(&self, map: &GameMap, statics: &StaticWorld, feet: Vec3) -> Option<Vec2>` - The shortest way off a perch that is too high: a direction that walks off the edge (with nothing in the way at this height) down to somewhere allowed.

```rust
pub const VAULT_HIGH: f32 = 1.4;
```

Highest obstacle a body can vault (or climb onto), above the feet.

```rust
pub struct Vault {
    pub from: Vec3,
    pub to: Vec3,
    /// Height of the obstacle's top (the arc clears it).
    pub top: f32,
    pub t: f32,
    pub duration: f32,
}
```

A vault in progress: hands on the obstacle, body over it.

```rust
pub fn vault_target(
    map: &GameMap,
    statics: &StaticWorld,
    feet: Vec3,
    dir: Vec3,
) -> Option<(Vec3, f32)>
```

Is there something to vault over (or climb onto) straight ahead along `dir`?
Returns where the body lands and the top of what it goes over: a low wall,
a window sill, a crate, the lip of a ledge.

```rust
pub struct Player {
    pub id: u8,
    pub name: String,
    /// 0 or 1 in versus modes; everyone is team 0 in co-op.
    pub team: u8,
    /// Seconds until respawn; 0 while alive.
    pub respawn: f32,
    /// Seconds the respawn has been held past its delay while this player watches their
    /// kill cam (see [`PlayerInput::watching`]).
    pub watch_hold: f32,
    /// The same for deciding where to come back (see [`PlayerInput::choosing`]).
    pub choice_hold: f32,
    /// Seconds since last damage (for regeneration).
    pub calm: f32,
    /// Seconds since the last (re)spawn.
    pub life: f32,
    pub kills: u16,
    pub deaths: u16,
    /// One incapacitation is available per life in modes with team revives.
    pub down_used: bool,
    /// Carries the Second Chance perk (kept up to date from the catalog by [`vitals`]).
    pub second_chance: bool,
    /// Lobby: ready to start.
    pub ready: bool,
    /// Index into `Catalog::perks`.
    pub perk: u8,
    /// Index into `Catalog::gear`, and uses left this life.
    pub gear: u8,
    pub gear_left: u8,
    pub gear_latch: bool,
    /// Loadout to apply at the next spawn.
    pub loadout: Option<Loadout>,
    /// Burn damage per second, seconds left, and who lit it.
    pub burn: f32,
    pub burn_time: f32,
    pub burn_by: Option<u8>,
    /// See [`flags`].
    pub flags: u8,
    /// Round trip to the host in ms, as the client reports it.
    pub ping: u16,
    /// Seconds of spawn protection left (versus). Firing ends it early.
    pub protect: f32,
    /// Seconds spent in the enemy base (versus): after a short grace it hurts.
    pub trespass: f32,
    /// Kills since the last death (versus killstreaks).
    pub streak: u16,
    pub streak_progress: u16,
    /// Earned, unused killstreak rewards, oldest first (ids of `killstreak::reward`, 0 = empty).
    pub rewards: [u8; crate::killstreak::STACK],
    /// The killstreaks this player's class carries.
    pub streaks: [u8; 3],
    /// Which part the hit being applied right now struck (see [`part`]), for kill credits.
    pub last_hit: u8,
    /// Health left in each limb: left arm, right arm, left leg, right leg.
    pub limb_hp: [f32; 4],
    /// Limbs shot off this life (see [`limb`]).
    pub lost: u8,
    /// Seconds a grenade has been cooking in hand (pin pulled), if one is.
    pub cooking: Option<f32>,
    /// Seconds until the next melee strike, and the button state last frame.
    pub melee: f32,
    pub melee_latch: bool,
    /// A reload press can start a reload or put a grenade pin back once.
    pub reload_held: bool,
    /// What they are walking (or flying) about as: see [`crate::forge::form`].
    pub form: u8,
}
```

* `pub fn new(id: u8, name: impl Into<String>, team: u8) -> Self`
* `pub fn stance(&self) -> u8`

```rust
pub const LIMB_HP: f32 = 45.0;
```

How much a limb can take before it comes off.

```rust
pub fn wound_limb(
    player: &mut Player,
    part: u8,
    amount: f32,
    by: u8,
    fx: &mut MessageWriter<FxEvent>,
) -> bool
```

Applies damage to a limb; returns true if it just came off.

```rust
pub struct Loadout {
    pub primary: u8,
    pub secondary: u8,
    pub perk: u8,
    pub gear: u8,
    /// Attachments for the primary and secondary. `None` keeps whatever the weapons have fitted.
    pub parts: Option<[[u8; oz_core::arsenal::SLOT_COUNT]; 2]>,
    /// Up to three killstreaks (ids of `killstreak::reward`; zeros = the defaults).
    pub streaks: [u8; 3],
}
```

A versus-mode class: two weapons with their attachments, a perk and a piece of gear.

```rust
pub fn perk(catalog: &Catalog, player: &Player) -> Option<PerkEffect>
```

Looks up the active perk's effect, if any.

```rust
pub fn carried(catalog: &Catalog, player: &Player, arsenal: &Arsenal) -> f32
```

Kilograms a player carries right now: the gun in hand, one gun slung (the heaviest
other one owned, so a shop game's whole armoury never counts), the gear still left and
the perk's armour. Runs wherever movement does - on the host for bots, in prediction
for the local player - from replicated state, so both agree.

```rust
pub fn load_factor(catalog: &Catalog, player: &Player, arsenal: &Arsenal) -> f32
```

Movement speed multiplier for what a player carries (see [`oz_core::arsenal::load_speed`]).

```rust
pub fn apply_loadout(
    catalog: &Catalog,
    player: &mut Player,
    arsenal: &mut Arsenal,
    loadout: Loadout,
)
```

Equips a loadout: exactly the two chosen weapons, full ammo, fresh gear.

```rust
pub fn refill(catalog: &Catalog, player: &mut Player, arsenal: &mut Arsenal)
```

Full magazines, full reserves and fresh gear, as on every spawn.

```rust
pub fn tuned(
    catalog: &Catalog,
    player: &Player,
    def: &oz_core::arsenal::WeaponDef,
    state: &oz_core::arsenal::WeaponState,
) -> oz_core::arsenal::Resolved
```

A gun's numbers with its parts and what the player's perk does to them.

```rust
pub fn demolition(catalog: &Catalog, player: &Player) -> f32
```

How much harder this player's grenades and mines hit.

```rust
pub fn cold(catalog: &Catalog, player: &Player) -> bool
```

Unseen by anything that aims itself.

```rust
pub fn gear_count(catalog: &Catalog, player: &Player) -> u8
```

Pieces of gear a player starts each life with: the gear's own count, plus Bandolier's.

```rust
pub fn footstep_volume(catalog: &Catalog, perk_index: u8) -> f32
```

How far this player's footsteps carry, as a fraction: Dead Silence all but mutes them.

```rust
pub fn climb_speed(catalog: &Catalog, player: &Player) -> f32
```

Vault and ladder speed multiplier (Free Runner).

```rust
pub fn regen(catalog: &Catalog, player: &Player) -> (f32, f32)
```

Seconds out of a fight before health comes back, and how fast it does (per second).

```rust
pub const REGEN_DELAY: f32 = 5.0;
```

Health regeneration: it starts this long after the last hit, at this rate.

```rust
pub const REGEN_RATE: f32 = 9.0;
```

```rust
pub fn damage_player(
    health: &mut Health,
    victim: &mut Player,
    amount: f32,
    attacker: Option<(&str, u8, u8)>,
    state: &mut MatchState,
    fx: &mut MessageWriter<FxEvent>,
) -> bool
```

Hurts a player and handles the kill: score, feed, hit marker. Returns true on a kill.
`attacker` is (name, team, id).

```rust
pub struct LocalPlayer;
```

The player entity controlled by this machine's keyboard / gamepad.

```rust
pub enum ReloadMode {
    OnEmpty,
    OnTrigger,
    Manual,
}
```

```rust
pub struct PlayerInput {
    /// x = strafe right, y = forward; length <= 1.
    pub movement: Vec2,
    pub yaw: f32,
    pub pitch: f32,
    pub buttons: u8,
    /// Desired weapon slot.
    pub weapon: u8,
    /// See [`stance`].
    pub stance: u8,
    /// Leaning around cover: -1 left, 0 upright, 1 right.
    pub lean: i8,
    /// In cover (presentation): 0 = no; otherwise 1 + 2 x the direction out of the wall in
    /// eighths of a turn (see [`cover_yaw`]). Others see your back against the wall.
    pub cover: u8,
    /// Flashlight on: everyone sees the beam (and hostiles see you further off in the dark).
    pub light: bool,
    /// Use held down (planting or defusing a bomb).
    pub interact: bool,
    /// Down and watching the kill cam: the respawn waits for it to end (or be skipped), for
    /// at most [`KILLCAM_HOLD`] seconds past the respawn delay.
    pub watching: bool,
    /// Down in a battle and still deciding where to come back: the respawn waits for that, for
    /// at most [`CHOICE_HOLD`] seconds past the respawn delay.
    pub choosing: bool,
    pub reload_mode: ReloadMode,
    /// Magnification selection on optics with more than one setting.
    pub zoom_step: u8,
    /// The pause menu is open. When every human in the match has it open, the match pauses.
    pub paused: bool,
}
```

What a player wants to do this frame. Produced by the client's input layer
(or a bot), replicated to the host, consumed by movement and weapons.

* `pub fn brace_support(&self, speed: f32, grounded: bool) -> oz_core::arsenal::BraceSupport`
* `pub fn held(&self, button: u8) -> bool`
* `pub fn look(&self) -> Quat`
* `pub fn aim_dir(&self) -> Vec3`
* `pub fn eye(&self) -> f32`

```rust
pub struct AimRecoil { /* private fields */ }
```

Mechanical aim movement from firing. Controllers apply this to their look
input before sending the next frame of yaw and pitch.

* `pub fn step(&mut self, shots: u32, weapon: u8, strength: impl FnOnce() -> Option<(oz_core::arsenal::GunClass, f32)>, stance: u8, aiming: bool, dt: f32, (mut look, pull_down): (Vec2, f32)) -> Vec2`

```rust
pub fn everyone_paused(
    mut state: ResMut<MatchState>,
    players: Query<(&PlayerInput, Has<crate::bots::Bot>)>,
)
```

Authority: the match pauses while every human in it has the pause menu open (bots never
pause, and a match with nobody in it never does).

```rust
pub const KILLCAM_HOLD: f32 = 8.0;
```

Longest a respawn waits past its delay for a kill cam to finish.

```rust
pub const CHOICE_HOLD: f32 = 60.0;
```

Longest somebody can take to decide where to come back in a battle, past the respawn delay.
Their own game sends them off by itself before that; this is for one that does not.

```rust
pub fn cover_yaw(code: u8) -> Option<f32>
```

The facing (yaw) of a body with its back to the wall, from [`PlayerInput::cover`].

```rust
pub fn cover_code(normal: Vec3) -> u8
```

[`PlayerInput::cover`] for a wall whose face points along `normal` (horizontal).

```rust
pub struct Mover {
    pub vertical: f32,
    /// Coming down on a parachute.
    pub chute: bool,
    pub grounded: bool,
    /// Horizontal speed last frame (for footsteps and view bob).
    pub speed: f32,
    /// Going over an obstacle right now.
    pub vault: Option<Vault>,
    /// Where the body was last frame (to measure remote players' speed on the host).
    pub last: Vec3,
    /// On a ladder right now (for the climbing animation).
    pub climbing: bool,
    /// The stance in force and how long it has held: changes are rate limited so a body
    /// cannot flicker up and down to dodge shots (see [`limit_stance`]).
    pub stance_was: u8,
    pub stance_age: f32,
    /// Seconds before the next jump is allowed (no bunny hopping).
    pub jump_cd: f32,
    /// Speed a pad threw this body at (or a WARDEN is flying at); wears off.
    pub push: Vec3,
    /// Seconds before a teleporter takes this body again.
    pub pad_rest: f32,
    /// A teleporter turned this body to face this way; whoever steers it takes it from here.
    pub turned: Option<f32>,
    /// The last spot it stood with room round it, and how long it has been jammed since (see
    /// [`Jam`]).
    pub safe: Option<Vec3>,
    pub jammed: f32,
    pub safe_check: f32,
    pub last_at: Vec3,
}
```

Kinematic body state for a walking character.

```rust
pub const STANCE_HOLD: f32 = 0.3;
```

Seconds a stance must hold before it can change again.

```rust
pub fn limit_stance(
    time: Res<Time>,
    state: Res<MatchState>,
    mut players: Query<(&mut PlayerInput, &mut Mover, &Health, &Player)>,
)
```

Rate limits stance changes for everyone (on the authority this covers remote players
too): a change inside [`STANCE_HOLD`] of the last one is held back until it is allowed.

```rust
pub fn measure_remote_speed(
    time: Res<Time>,
    mut players: Query<(&Transform, &mut Mover), (Without<LocalPlayer>, Without<Bot>)>,
)
```

Authority: remote players move on their own machines, so measure how fast they are going
here (hip-fire bloom and footsteps depend on it).

```rust
pub struct Health {
    pub hp: f32,
    pub max: f32,
}
```

* `pub fn full(max: f32) -> Self`
* `pub fn alive(&self) -> bool`
* `pub fn fraction(&self) -> f32`

```rust
pub struct Arsenal {
    /// One entry per catalog weapon.
    pub weapons: Vec<WeaponState>,
    pub current: u8,
    pub cooldown: f32,
    /// The gun last put away before it could fire again, and the seconds it still needs.
    pub resting: (u8, f32),
    /// Seconds of reload remaining; 0 = not reloading.
    pub reload: f32,
    /// Total length of the reload in progress (for animation).
    pub reload_total: f32,
    /// The reload started on an empty gun (the action must be worked).
    pub reload_empty: bool,
    /// Rounds left in the current burst.
    pub burst: u8,
    /// Trigger was held last frame (semi-auto gating).
    pub trigger: bool,
    /// Total shots fired; the client watches this to play recoil and action animations.
    pub shots: u32,
    /// Seconds an unsuppressed shot keeps you on enemy radar.
    pub loud: f32,
}
```

A player's weapons and firing state.

* `pub fn state(&self) -> Option<&WeaponState>`
* `pub fn owns(&self, weapon: usize) -> bool`
* `pub fn backup_on_empty(&self, defs: &[WeaponDef]) -> Option<u8>` - The next usable owned weapon if the current one has no ammunition anywhere.
* `pub fn reload_progress(&self) -> Option<f32>`

```rust
pub fn can_stand(
    map: &GameMap,
    statics: &StaticWorld,
    solids: &crate::around::Solids<Without<Player>>,
    x: f32,
    z: f32,
    feet: f32,
    height: f32,
) -> bool
```

Can a body of `height` with its feet at `feet` stand at (x, z)?

```rust
pub fn afloat(map: &GameMap, statics: &StaticWorld, feet: Vec3) -> bool
```

Out of its depth: whoever came down in the sea (nobody walks in this far) has to swim.

```rust
pub fn depenetrate(
    map: &GameMap,
    statics: &StaticWorld,
    solids: &crate::around::Solids<Without<Player>>,
    feet: Vec3,
    height: f32,
) -> Option<Vec3>
```

If a body at `feet` overlaps a solid (a door leaf that just swung onto it, say), the
nearest spot just clear of that solid's faces where it can stand. `None` when it is
already free (or there is nowhere better).

```rust
pub const DEPENETRATE_SPEED: f32 = 6.0;
```

How fast (m/s) a body overlapping something is pushed out of it.

```rust
pub fn ground_under(
    map: &GameMap,
    statics: &StaticWorld,
    x: f32,
    z: f32,
    feet: f32,
) -> f32
```

What a walker stands on at (x, z): terrain, shallow sea floor, or a floor / step / crate.

```rust
pub fn enforce_headroom(
    statics: Res<Statics>,
    mut players: Query<(&Transform, &mut PlayerInput, &Health)>,
)
```

Applies [`headroom`] to stances chosen after movement (bots decide later
in the tick), so nobody shoots or is drawn standing with their head in a ceiling.

```rust
pub const BODY_GAP: f32 = BODY_RADIUS * 2.0 + 0.06;
```

How close two robots' middles may come (a little more than two bodies, so they never
stand inside each other).

```rust
pub fn separate_robots(
    time: Res<Time>,
    map: Res<Map>,
    statics: Res<Statics>,
    rules: Res<Rules>,
    mut robots: Query<
        (
            Entity,
            &mut Transform,
            &Health,
            Option<&Mover>,
            Has<crate::bots::Bot>,
            Has<LocalPlayer>,
            &Player,
        ),
    >,
    state: Res<MatchState>,
    mut bodies: Local<Vec<(Entity, Vec3)>>,
)
```

Robots are solid to one another: the ones this machine moves are eased apart from every
other standing robot they overlap (never into a wall or a cliff), so squadmates no longer walk into,
through or on top of each other. Bots give way fully; a player is only nudged.

```rust
pub fn move_players(
    time: Res<Time>,
    map: Res<Map>,
    statics: Res<Statics>,
    content: Res<Content>,
    mut players: Query<
        (&mut Transform, &mut PlayerInput, &mut Mover, &Health, &Player, &Arsenal),
        Or<(With<LocalPlayer>, With<Bot>)>,
    >,
    solids: crate::around::Solids<Without<Player>>,
    state: Res<MatchState>,
    perches: Option<Res<Perches>>,
    rules: Res<Rules>,
    pads: Option<Res<crate::custom::pads::Pads>>,
)
```

```rust
pub fn presentation_flags(
    mut players: Query<(&mut Player, &PlayerInput, &Arsenal, &Mover)>,
)
```

Authority: what everyone else should see this player doing.

```rust
pub fn vitals(
    time: Res<Time>,
    map: Res<Map>,
    rules: Res<Rules>,
    content: Res<Content>,
    mut state: ResMut<MatchState>,
    mut players: Query<
        (&mut Player, &mut Health, &mut Transform, &mut Arsenal, &mut PlayerInput),
    >,
    mut fx: MessageWriter<FxEvent>,
    mut noises: ResMut<crate::bots::Noises>,
    statics: Res<crate::session::Statics>,
    (
        nav,
        mut spawn_history,
        mut rng,
    ): (
        Res<crate::nav::Nav>,
        ResMut<crate::spawning::SpawnHistory>,
        ResMut<crate::state::SimRng>,
    ),
    solids: crate::around::Solids<Without<Player>>,
)
```

Authority: regeneration, burning, death and respawn.

```rust
pub fn respawn(
    content: &Catalog,
    map: &GameMap,
    rules: &Rules,
    state: &MatchState,
    player: &mut Player,
    health: &mut Health,
    transform: &mut Transform,
    arsenal: &mut Arsenal,
    input: &mut PlayerInput,
)
```

Brings a player back at their spawn with a fresh life.

```rust
pub const BASE_RADIUS: f32 = 14.0;
```

How far round a team's spawn points its base reaches (versus).

```rust
pub fn base_centre(map: &GameMap, team: u8) -> Option<Vec2>
```

Middle of a team's base.

```rust
pub fn in_enemy_base(map: &GameMap, team: u8, at: Vec3) -> bool
```

Is `at` inside the base of `team`'s enemies?

```rust
pub fn safest_spawn(map: &GameMap, team: u8, enemies: &[Vec3]) -> Vec3
```

The team spawn point furthest from the nearest enemy.

```rust
pub fn clear_spawn(
    map: &GameMap,
    team: u8,
    id: u8,
    enemies: &[Vec3],
    friends: &[Vec3],
) -> Vec3
```

The team spawn point furthest from the nearest enemy that nobody is standing on.
Enemies further off than [`SAFE_DISTANCE`] all count the same, so with nobody near a
player's base, players spread over its spots (by id) instead of stacking on one.

```rust
pub const SAFE_DISTANCE: f32 = 70.0;
```

Enemies at least this far from a spawn spot make it as safe as it gets.

```rust
pub const BASE_HEALTH: f32 = 100.0;
```

Everyone's health before armour and perks: what regeneration brings you back to once a
shield is spent.

```rust
pub fn max_health(catalog: &Catalog, state: &MatchState, player: &Player) -> f32
```

```rust
pub fn spawn_point(map: &GameMap, id: u8, team: Option<u8>) -> Vec3
```

Spawn positions: a team base in versus modes, otherwise a fan around the map's spawn.


## `oz_sim::player::buttons`

Bit flags for [`PlayerInput::buttons`].

```rust
pub const FIRE: u8 = 1;
```

```rust
pub const AIM: u8 = 2;
```

```rust
pub const RELOAD: u8 = 4;
```

```rust
pub const JUMP: u8 = 8;
```

```rust
pub const SPRINT: u8 = 16;
```

```rust
pub const GEAR: u8 = 32;
```

Throw / use equipment. Held to cook a grenade, released to throw it.

```rust
pub const MELEE: u8 = 64;
```

Melee strike (gun butt).

```rust
pub const BLIND: u8 = 128;
```

Firing blind from cover: only the gun shows past the edge; wild aim.


## `oz_sim::player::stance`

How a body is holding itself. Stored in [`PlayerInput::stance`].

```rust
pub const STAND: u8 = 0;
```

```rust
pub const CROUCH: u8 = 1;
```

```rust
pub const PRONE: u8 = 2;
```

```rust
pub fn eye(stance: u8) -> f32
```

Eye height for a stance.

```rust
pub fn height(stance: u8) -> f32
```

Headroom a stance needs.

```rust
pub fn speed(stance: u8) -> f32
```

Movement speed multiplier: crouching is slow, crawling slower.

```rust
pub fn steadiness(stance: u8) -> f32
```

Spread multiplier: steadier when low, steadiest prone.

```rust
pub fn recoil(stance: u8) -> f32
```

Recoil multiplier: braced positions kick less.


## `oz_sim::player::flags`

Presentation bits in [`Player::flags`], replicated so others see what you are doing.

```rust
pub const STANCE: u8 = 3;
```

Two bits of stance.

```rust
pub const AIMING: u8 = 4;
```

```rust
pub const RELOADING: u8 = 8;
```

```rust
pub const SPRINTING: u8 = 16;
```

```rust
pub const LOUD: u8 = 32;
```

Fired an unsuppressed weapon recently: shows on enemy radar.

```rust
pub const LEAN_LEFT: u8 = 64;
```

```rust
pub const LEAN_RIGHT: u8 = 128;
```

```rust
pub fn lean(bits: u8) -> i8
```

The lean direction (-1, 0, 1) encoded in a flags byte.


## `oz_sim::player::part`

Where a hit landed.

```rust
pub const HEAD: u8 = 0;
```

```rust
pub const TORSO: u8 = 1;
```

```rust
pub const LEFT_ARM: u8 = 2;
```

```rust
pub const RIGHT_ARM: u8 = 3;
```

```rust
pub const LEFT_LEG: u8 = 4;
```

```rust
pub const RIGHT_LEG: u8 = 5;
```

```rust
pub const BLAST: u8 = 6;
```

Not a body part: an explosion.

```rust
pub fn multiplier(part: u8) -> f32
```

Damage multiplier for a hit on this part.


## `oz_sim::player::limb`

Bits of [`Player::lost`].

```rust
pub const LEFT_ARM: u8 = 1;
```

```rust
pub const RIGHT_ARM: u8 = 2;
```

```rust
pub const LEFT_LEG: u8 = 4;
```

```rust
pub const RIGHT_LEG: u8 = 8;
```

```rust
pub const ARMS: u8 = LEFT_ARM | RIGHT_ARM;
```

```rust
pub const LEGS: u8 = LEFT_LEG | RIGHT_LEG;
```

```rust
pub fn of_part(part: u8) -> Option<u8>
```

The limb bit for a [`super::part`], if it is a limb.

```rust
pub fn aim_penalty(lost: u8) -> f32
```

Spread multiplier from missing arms.

```rust
pub fn speed_penalty(lost: u8) -> f32
```

Movement multiplier from missing legs.


## `oz_sim::referee`

The host's referee: what a guest's machine says is only taken if a body could have done it.

Guests move themselves, so that it feels instant (see `player::move_players`), and tell the
host where they are. Somebody with a changed program could say anything: that they stand
behind the enemy, in the middle of a wall or fifty metres up. [`Trail`] follows each guest
and turns such reports down; the host then puts them back where they last honestly were.

It is generous wherever honest guests differ from what the host sees: after a hiccup of the
line a second of running arrives at once, and vehicles, pads and the sea carry people along.
What it lets through is worth little to a cheat; what it stops is what ruins a match.

```rust
pub struct Field<'a> {
    pub map: &'a GameMap,
    pub statics: &'a StaticWorld,
    /// Pads that throw people about, on a forged map.
    pub pads: Option<&'a Pads>,
    /// Horde: the doors that have been paid for.
    pub doors: u64,
}
```

The world as the referee needs it.

```rust
pub struct Pace {
    /// The fastest they get along on their own feet, m/s.
    pub run: f32,
    /// What else may be carrying them along (a vehicle against them), m/s.
    pub carried: f32,
    /// How long a jump can keep them up under the rules, against the usual.
    pub float: f32,
}
```

How a guest may move just now.

* `pub fn of(content: &Catalog, rules: &Rules, state: &MatchState, player: &Player, at: Vec3) -> Self` - How `player` may move just now, standing at `at`.

```rust
pub struct Trail { /* private fields */ }
```

Where a guest has honestly been, and how far they may have got since.

* `pub fn reset(&mut self, at: Vec3)` - The authority put them at `at` (or something it moves itself carried them there).
* `pub fn hear(&mut self, now: f32)` - Something came from them that says nothing of where they are on foot (they are aboard a vehicle, or have yet to hear where they were put): a silence counts from here.
* `pub fn last(&self) -> Vec3` - Where they last honestly were.
* `pub fn accepts(&mut self, field: Field, pace: Pace, now: f32, at: Vec3) -> bool` - Whether the guest can be at `at` now. Taken down if so.

```rust
pub fn tidy(input: PlayerInput) -> PlayerInput
```

A guest's input as a pad or a mouse could have made it. Nothing further on has to wonder
about numbers that are none, or a stick pushed to ten times its reach.

```rust
pub struct Tap { /* private fields */ }
```

Lets through so many a second and no more, with some in hand for a quick row of them.

* `pub fn full(now: f32, in_hand: f32) -> Self`
* `pub fn take(&mut self, now: f32, per_second: f32, in_hand: f32) -> bool` - Takes one, if there is one.


## `oz_sim::replay`

Bounded, versioned recordings taken from the authoritative simulation.

```rust
pub const FORMAT_VERSION: u16 = 6;
```

```rust
pub const SAMPLE_INTERVAL: f32 = 1.0 / 20.0;
```

```rust
pub const HISTORY_SECONDS: f32 = 9.0;
```

```rust
pub struct FighterFrame {
    pub id: u8,
    pub team: u8,
    pub feet: Vec3,
    /// Latest network position used by the server's lag compensation.
    pub rewind_feet: Vec3,
    pub world_delay: f32,
    pub velocity: Vec3,
    pub input: PlayerInput,
    pub grounded: bool,
    pub speed: f32,
    pub health: Health,
    pub downed: bool,
    pub limbs_lost: u8,
    pub limb_health: [f32; 4],
    pub flags: u8,
    pub equipped_slot: u8,
    pub equipped: Option<WeaponState>,
    pub shots: u32,
    pub reload: f32,
    pub reload_total: f32,
    pub reload_empty: bool,
    pub perk: u8,
    pub gear: u8,
    pub gear_left: u8,
}
```

* `pub fn interpolate(self, next: Self, fraction: f32) -> Self` - Smooth the recorded position and aim across two adjacent samples. Keep discrete state at the earlier sample and never blend across a respawn.

```rust
pub struct ProjectileFrame {
    pub id: u32,
    pub at: Vec3,
    pub velocity: Vec3,
    pub look: u8,
    pub owner: Option<u8>,
    pub team: u8,
}
```

```rust
pub struct Frame {
    pub time: f32,
    pub fighters: Vec<FighterFrame>,
    pub projectiles: Vec<ProjectileFrame>,
    pub state: MatchState,
}
```

```rust
pub struct EventAt {
    pub time: f32,
    pub event: FxEvent,
}
```

```rust
pub struct Clip { /* private fields */ }
```

* `pub fn version(&self) -> u16`
* `pub fn match_number(&self) -> u32`
* `pub fn rules(&self) -> &Rules`
* `pub fn frames(&self) -> &[Frame]`
* `pub fn events(&self) -> &[EventAt]`
* `pub fn frame_at(&self, time: f32) -> Option<&Frame>`
* `pub fn fighter_at(&self, id: u8, time: f32) -> Option<FighterFrame>` - Samples a fighter using only recorded state. A teleport, death or respawn holds the earlier pose until the next recorded frame.
* `pub fn fighter_seen_at(&self, id: u8, time: f32, delay: f32) -> Option<FighterFrame>` - The pose the viewer could aim at, with the hit or death applied at its recorded time.

```rust
pub struct Recorder { /* private fields */ }
```

* `pub fn clip(&self, from: f32, to: f32) -> Option<Clip>`


## `oz_sim::replay::archive`

Stream an authoritative match to a replay file on a background writer.

```rust
pub const ARCHIVE_FORMAT_VERSION: u16 = 9;
```

Format 7: horde state gained boss rounds, special rounds and map quests. Older
recordings no longer decode.

```rust
pub struct Header {
    pub format: u16,
    pub rules: Rules,
    pub started_at: f32,
}
```

```rust
pub struct EnemyFrame {
    pub id: u32,
    pub kind: u16,
    pub position: Vec3,
    pub rotation: Quat,
    pub health: Health,
    pub attacks: u8,
    pub melee_progress: u8,
}
```

```rust
pub struct PickupFrame {
    pub id: u32,
    pub position: Vec3,
    pub rotation: Quat,
    pub pickup: Pickup,
}
```

```rust
pub struct EnemyLook {
    pub pose: u8,
    pub limbs: u8,
}
```

What a horde husk was doing and which limbs it had lost (`Enemy::pose`, `Enemy::limbs`),
one per entry of `SceneFrame::enemies`.

```rust
pub struct SceneFrame {
    pub frame: Frame,
    pub enemies: Vec<EnemyFrame>,
    pub pickups: Vec<PickupFrame>,
    /// Stored beside the scene (see `Packet::Posed`) so older replays still read.
    pub looks: Vec<EnemyLook>,
}
```

```rust
pub enum Packet {
    Frame(Frame),
    Events(Vec<EventAt>),
    End(Phase),
    Scene(SceneFrame),
    /// A scene with each husk's pose and lost limbs (format 6 on).
    Posed(SceneFrame, Vec<EnemyLook>),
}
```

```rust
pub struct ArchiveCapture { /* private fields */ }
```

Optional full-match export from this authority.

* `pub fn new(directory: PathBuf) -> Self`
* `pub fn from_args() -> Option<Self>`

```rust
pub struct ArchiveReader {
    pub header: Header,
    // and private fields
}
```

Reads one packet at a time with bounded memory.

* `pub fn open(path: impl AsRef<Path>) -> io::Result<Self>`
* `pub fn next_packet(&mut self) -> io::Result<Option<Packet>>`

```rust
pub struct ArchiveTimeline {
    pub phase: Phase,
    // and private fields
}
```

A disk-backed presentation timeline. The index holds timestamps and file
offsets, so seeking does not keep an entire match's state in memory.

* `pub fn open(path: impl AsRef<Path>) -> io::Result<Self>`
* `pub fn header(&self) -> &Header`
* `pub fn range(&self) -> (f32, f32)`
* `pub fn frame_index(&self, time: f32) -> usize`
* `pub fn frame(&mut self, index: usize) -> io::Result<Option<SceneFrame>>` - Read an indexed frame. Reading the next index gives the interpolation endpoint.
* `pub fn events_between(&mut self, after: f32, through: f32) -> io::Result<Vec<EventAt>>`


## `oz_sim::revival`

Optional teammate revives for casual matches. The authority owns the timer,
line-of-sight check and final score. Clients use the same crawl restrictions.

```rust
pub const BLEED_SECONDS: f32 = 18.0;
```

```rust
pub const LAST_STAND_SECONDS: f32 = 12.0;
```

Second Chance with nobody on the team to come for you: a short last stand.

```rust
pub struct Downed {
    pub player: u8,
    pub seconds: f32,
    pub progress: f32,
    // and private fields
}
```

```rust
pub fn supported(rules: &Rules) -> bool
```

```rust
pub fn can_reach(
    map: &Map,
    statics: &Statics,
    solids: &crate::around::Solids,
    feet: Vec3,
    patient: Vec3,
) -> bool
```

```rust
pub fn constrain_input(
    state: Res<MatchState>,
    content: Res<Content>,
    mut players: Query<(&Player, &mut PlayerInput, &Arsenal)>,
)
```

Down: crawling, out of cover, nothing but the sidearm - aim, fire and reload it (a
downed player without one can only crawl).

```rust
pub fn sidearm(content: &Content, arsenal: &Arsenal) -> Option<u8>
```

The pistol a downed player fights on with: the first one they own.

```rust
pub fn tick(
    time: Res<Time>,
    map: Res<Map>,
    statics: Res<Statics>,
    mut state: ResMut<MatchState>,
    mut players: Query<
        (&mut Player, &Transform, &mut Health, &PlayerInput, Option<&Bot>),
    >,
    solids: crate::around::Solids,
    mut commands: MessageReader<CommandEvent>,
    mut effects: MessageWriter<FxEvent>,
)
```


## `oz_sim::session`

Starting and ending matches, and the registry of game modes.

```rust
pub struct Content(pub Arc<Catalog>);
```

The active game's content. Cheap to clone, shared with background tasks if needed.

```rust
pub struct Map(pub Arc<GameMap>);
```

The generated map for the current match.

```rust
pub struct Statics(pub Arc<StaticWorld>);
```

Every static collision box: architecture, props, stations, the objective
and ore. Built identically on every machine from the map recipe.

```rust
pub const STATION_REACH: f32 = 3.4;
```

How near a station somebody has to stand to use it, metres.

```rust
pub const STATION_HALF: Vec3 = Vec3::new(0.75, 1.1, 0.75);
```

Station footprint, shared by collision and placement checks.

```rust
pub struct MatchEntity;
```

Everything that belongs to one match; despawned when it ends.

```rust
pub struct Station {
    pub kind: u16,
}
```

A walk-up terminal. `kind` indexes `Catalog::stations`.

```rust
pub struct ModeDef {
    pub name: &'static str,
    pub blurb: &'static str,
    /// Planned modes are listed in the menu but cannot be started yet.
    pub playable: bool,
    pub rules: fn(seed: u64) -> Rules,
    pub catalog: fn(&Rules) -> Catalog,
}
```

A game mode as the engine sees it: a name, default rules, and content.
Its behaviour comes from a director plugin that the game registers separately.

```rust
pub struct Modes(pub Vec<ModeDef>);
```

```rust
pub struct MatchSetup {
    pub rules: Rules,
    pub role: NetRole,
    pub link: NetLink,
    pub player_name: String,
    /// Player id of this machine's player; `None` for a dedicated server.
    pub local_player: Option<u8>,
    pub local_team: u8,
    /// Set when a lobby reloads on new rules (see [`relaunch`]): who stays, and the
    /// lobby's settings. `None` for a fresh match.
    pub carry: Option<Carry>,
}
```

* `pub fn offline(rules: Rules, player_name: impl Into<String>) -> Self`

```rust
pub struct Seat {
    pub id: u8,
    pub name: String,
    pub team: u8,
}
```

A human who keeps their seat through a relaunch (bots are made afresh for the new rules).

```rust
pub struct LocalObserver(pub Seat);
```

This machine's lobby seat while observing. It has no combat entity.

```rust
pub struct Carry {
    /// Remote humans, spawned by the authority straight into their old ids.
    pub seats: Vec<Seat>,
    pub observing: bool,
    pub time_mode: crate::versus::Hours,
    pub weather_mode: crate::versus::Skies,
    /// Back from a co-op match: the host's co-op pick (mode, map) the lobby still shows.
    pub pick: Option<(u8, u8)>,
    pub countdown: f32,
}
```

What a lobby keeps when it reloads on new rules or a new map.

```rust
pub struct Loading {
    pub waited: f32,
}
```

Authority: a guest who kept their seat through a relaunch and is still building the new
world. The lobby will not start until everyone is in (or [`LOADING_WAIT`] runs out).

```rust
pub const LOADING_WAIT: f32 = 20.0;
```

Longest the host's START waits for a guest still loading in.

```rust
pub fn announce_arrival(
    link: Res<NetLink>,
    local: Query<&Player, With<LocalPlayer>>,
    mut orders: MessageWriter<crate::state::CommandEvent>,
)
```

Client: tells the host this machine has built the world of the latest relaunch.

```rust
pub fn mark_arrived(
    mut commands: Commands,
    time: Res<Time<Real>>,
    link: Res<NetLink>,
    mut orders: MessageReader<crate::state::CommandEvent>,
    mut loading: Query<(Entity, &Player, &mut Loading)>,
)
```

Authority: a guest is in once they say so for this relaunch; nobody waits forever.

```rust
pub struct PendingMatch(pub Option<MatchSetup>);
```

Put a setup here and the next frame starts that match.

```rust
pub struct Relaunch(pub Option<Rules>);
```

Authority: put rules here to reload the lobby on them - a new mode or map, or the
rematch after a match. The connection and every human (id, name, team) carry over;
the world, bots, scores and everything else start fresh.

```rust
pub struct Relaunched(pub bool);
```

True while the current match came from a relaunch (menus stay in the lobby).

```rust
pub fn relaunch(
    mut request: ResMut<Relaunch>,
    mut link: ResMut<NetLink>,
    role: Res<NetRole>,
    old: Res<Rules>,
    state: Res<MatchState>,
    players: Query<(&Player, Has<LocalPlayer>, Has<crate::bots::Bot>)>,
    mut pending: ResMut<PendingMatch>,
    mut next: ResMut<NextState<MatchPhase>>,
    mut back: ResMut<crate::versus::LobbyReturn>,
    observer: Option<Res<LocalObserver>>,
    mut loader: ResMut<crate::loader::WorldLoader>,
)
```

Authority: tears the match down and queues it again on the requested rules, keeping the
connection and the humans. Guests are told first, so they rebuild the same world.

```rust
pub fn new_arsenal(catalog: &Catalog, rules: &Rules) -> Arsenal
```

```rust
pub fn player_bundle(
    catalog: &Catalog,
    rules: &Rules,
    map: &GameMap,
    id: u8,
    name: String,
    team: u8,
) -> impl Bundle
```

The components every player entity has, on every machine.

```rust
pub fn start_pending_match(
    time: Res<Time>,
    mut pending: ResMut<PendingMatch>,
    modes: Res<Modes>,
    mut commands: Commands,
    mut next: ResMut<NextState<MatchPhase>>,
    current: Res<State<MatchPhase>>,
    previous: (Option<Res<Rules>>, Option<Res<Map>>),
    mut loader: ResMut<crate::loader::WorldLoader>,
)
```

```rust
pub fn end_match(next: &mut NextState<MatchPhase>)
```

Ends the current match and returns to the idle state (menus).

```rust
pub fn cleanup_match(
    mut commands: Commands,
    entities: Query<Entity, With<MatchEntity>>,
    mut orders: ResMut<Messages<crate::state::CommandEvent>>,
    mut effects: ResMut<Messages<crate::state::FxEvent>>,
    mut hits: ResMut<Messages<crate::combat::Hit>>,
    mut traces: ResMut<Messages<crate::breakables::Trace>>,
    mut ignitions: ResMut<Messages<crate::fire::Ignition>>,
    mut blasts: ResMut<crate::breakables::Blasts>,
    mut noises: ResMut<crate::bots::Noises>,
    mut relaunch: ResMut<Relaunch>,
    mut signals: ResMut<crate::comms::TeamSignals>,
    mut recording: ResMut<crate::replay::Recorder>,
    mut spawn_history: ResMut<crate::spawning::SpawnHistory>,
    (
        map,
        nav,
        mut loader,
    ): (Option<Res<Map>>, Option<ResMut<Nav>>, ResMut<crate::loader::WorldLoader>),
)
```


## `oz_sim::share`

Giving custom games and forged maps to each other.

A [`Creation`] is a game's rules, a forged map, or both together. It travels three ways:
picked in the lobby by anyone ([`crate::state::CustomOrder::Bring`]), sent to everyone
there ([`ShareOrder::Send`]; whoever joins later gets it too), or as text ([`Creation::code`])
through any chat, with nobody online. Every way in goes through [`Creation::sane`].

```rust
pub struct Creation {
    pub game: Option<Variant>,
    pub map: Option<ForgeMap>,
}
```

Something a player made: rules, a map, or a game with its map.

* `pub fn game(variant: Variant) -> Self`
* `pub fn map(map: ForgeMap) -> Self`
* `pub fn of(rules: &Rules) -> Self` - What is picked in a lobby or being played.
* `pub fn is_empty(&self) -> bool`
* `pub fn sane(self) -> Option<Self>` - Safe to use, whoever it came from. `None` when nothing is in it.
* `pub fn title(&self) -> String`
* `pub fn kind(&self) -> &'static str` - What it is, in a word or two.
* `pub fn to_text(&self) -> String`
* `pub fn from_text(text: &str) -> Option<Self>` - Reads [`Self::to_text`], or a file with only a map or only rules in it.
* `pub fn code(&self) -> String` - As one word of text to paste into a chat.
* `pub fn from_pasted(text: &str) -> Option<Self>` - Reads a code anywhere in what was pasted (line breaks and all), or the text of a file.

```rust
pub enum ShareOrder {
    /// Give this to everyone here.
    Send(Creation),
    /// The game and map that are picked, to keep (guests only know the map's name until the
    /// match loads).
    Ask,
}
```

What a player asks the host for.

```rust
pub struct Gift {
    pub from: String,
    pub what: Creation,
    /// Asked for with [`ShareOrder::Ask`]: it goes onto the page that waits for it.
    pub asked: bool,
}
```

Something arrived for the player at this machine.

```rust
pub struct Shelf { /* private fields */ }
```

The host's copy of everything sent in this lobby. It stays with the connection, so it
outlasts every change of map.

```rust
pub fn hand_round(
    time: Res<Time<Real>>,
    mut orders: MessageReader<CommandEvent>,
    rules: Res<Rules>,
    state: Res<MatchState>,
    forged: Option<Res<crate::forge::Forged>>,
    mut link: ResMut<NetLink>,
    mut gifts: MessageWriter<Gift>,
    mut fx: MessageWriter<FxEvent>,
    mut last: Local<HashMap<u8, f32>>,
)
```

Authority: hands gifts round, to newcomers too.

```rust
pub fn take_gifts(mut link: ResMut<NetLink>, mut gifts: MessageWriter<Gift>)
```

Guests: what came in from the host.

```rust
pub fn put_on(what: Creation, rules: &mut Rules)
```

The rules with this game, and on this map, if it brings one.


## `oz_sim::spawning`

Safe, varied respawns for free-roaming team matches.

```rust
pub struct SpawnHistory { /* private fields */ }
```


## `oz_sim::state`

Shared match state, rules, commands and presentation events.

```rust
pub enum NetRole {
    /// Single player: authority, no sockets.
    Offline,
    /// Authority that also accepts remote players.
    Host,
    /// Remote player: receives snapshots, sends input.
    Client,
}
```

Who owns the simulation on this machine.

```rust
pub enum MatchPhase {
    None,
    Active,
}
```

```rust
pub enum Phase {
    /// Calm: build, mine, shop.
    Day,
    /// Under attack.
    Night,
    Won,
    Lost,
    /// Versus: gathering in the lobby before a match.
    Lobby,
    /// Versus: the match is being played.
    Live,
}
```

```rust
pub struct Rules {
    /// Index into the registered [`crate::session::Modes`].
    pub mode: u8,
    pub recipe: WorldRecipe,
    /// Length of the calm phase; 0 disables it (pure horde).
    pub day_seconds: f32,
    /// Hit points of the defended objective; 0 = no objective, only players can lose.
    pub objective_hp: f32,
    /// Spawn ore deposits and allow mining.
    pub mining: bool,
    /// Enemy health / damage / count multiplier.
    pub difficulty: f32,
    pub start_stock: Stock,
    /// Bitmask of catalog weapons every player starts with.
    pub starter_weapons: u32,
    pub respawn_seconds: f32,
    /// Team-versus-team: players damage the other team, bots fill empty slots.
    pub pvp: bool,
    /// Players per team in versus modes (humans first, bots for the rest).
    pub team_size: u8,
    /// Team score that wins a versus match.
    pub score_limit: u32,
    /// Terrorist hunt: team 0 clears a map held by a crowd of team-1 bots that
    /// do not respawn, see and hear like sentries, and react to noise.
    pub hunt: bool,
    /// Ranked playlist: wins and losses move each player's rank (kept on their own machine).
    pub ranked: bool,
    /// Scavenge: spawn with a pistol, find everything else on the map (see `loot`).
    pub loot: bool,
    /// Versus: seconds a match lasts before the higher score wins (0 = no time limit).
    pub time_limit: f32,
    /// Versus: no bots on the teams, only humans (terrorist hunt keeps its hostiles).
    pub no_bots: bool,
    /// Versus map choice for a random town: 0 any theme, 1.. one `Theme` (see `versus::MAPS`).
    /// Fixed layouts are known from the recipe.
    pub map: u8,
    /// Domination: three points (A, B, C) to take and hold; held points score over time.
    /// Kills score nothing (see [`crate::objective`]).
    pub domination: bool,
    /// Search and destroy: rounds, one life each, attackers plant a bomb at site A or B and
    /// defenders stop them; `score_limit` is rounds to win (see [`crate::objective`]).
    pub bomb: bool,
    /// Horde: round-based co-op survival against husks (see `zombies`).
    pub horde: bool,
    /// Casual team matches can let teammates revive incapacitated players.
    pub team_revives: bool,
    /// Allow the shared lobby to switch between versus and Horde modes.
    pub lobby_all_modes: bool,
    /// Extraction: a terrorist hunt in a neon city where the squad loots and gets out on a
    /// helicopter, round after round (see `extraction`). Set together with `hunt`.
    pub extract: bool,
    /// Battlefield: a very large map, big teams, five wide points, field works, vehicles and
    /// supplies to spend (see `war`). Set together with `domination`.
    pub battle: bool,
    /// Only the host picks the custom game or forged map; otherwise any guest can bring one of
    /// their own to the lobby.
    pub host_picks: bool,
    /// Extraction: the run so far, carried from round to round.
    pub run: crate::extraction::Run,
    /// The forged map these rules play on; its recipe is `recipe`. (Snapshots carry it without
    /// its objects: see `net::host_send`.)
    pub forge: Option<std::sync::Arc<oz_core::forge::ForgeMap>>,
    /// Forge: everyone builds, nobody fights (see [`crate::forge`]).
    pub forging: bool,
    /// A custom game (see [`crate::custom`]).
    pub custom: Option<crate::custom::Variant>,
}
```

Match configuration. Chosen in the menu, sent to joining clients verbatim.

* `pub fn takes_forge(&self) -> bool` - Can this mode be played on a forged map?

```rust
pub struct MatchState {
    pub phase: Phase,
    /// 1-based day / wave counter.
    pub day: u32,
    /// Seconds left in the day, or seconds elapsed in the night.
    pub timer: f32,
    /// 1 = full daylight, 0 = deep night. Smoothed by the director; drives lighting.
    pub daylight: f32,
    pub enemies_left: u32,
    pub objective_hp: f32,
    pub objective_max: f32,
    pub stock: Stock,
    /// One level per `Catalog::upgrades` entry.
    pub upgrades: Vec<u8>,
    pub kills: u32,
    /// Team scores in versus modes.
    pub scores: [u32; 2],
    /// Winning team once `phase` is `Won`.
    pub winner: u8,
    /// Everyone in the match, for lobbies, scoreboards and names.
    pub roster: Vec<RosterEntry>,
    pub team_revives: bool,
    /// Everyone in the match has the pause menu open: the host stops the clock, and so does
    /// every guest when it hears.
    pub paused: bool,
    pub downed: Vec<crate::revival::Downed>,
    /// Versus: players per team (humans first, bots fill the rest).
    pub team_size: u8,
    /// Seconds until the lobby launches the match; 0 = not counting down.
    pub countdown: f32,
    /// Seconds of recon UAV left per team: everyone on the other team shows on radar.
    pub uav: [f32; 2],
    /// Seconds of advanced UAV left per team: every enemy shows, Ghost or not, facing and all.
    pub sweep: [f32; 2],
    /// Seconds each team's electronics stay jammed by the other team's EMP: no radar, no minimap.
    pub emp: [f32; 2],
    /// Seconds each team's radar stays blind under the other team's counter UAV (the map still works).
    pub jam: [f32; 2],
    /// A tactical nuke counting down.
    pub nuke: Option<crate::killstreak::Nuke>,
    /// Operators with a drone missile in flight.
    pub missile_guidance: Vec<u8>,
    /// The weather right now (it can change mid-match).
    pub weather: oz_core::worldgen::Weather,
    /// Versus lobby settings.
    pub time_mode: crate::versus::Hours,
    pub weather_mode: crate::versus::Skies,
    /// Seconds into the day/night cycle.
    pub clock: f32,
    /// Breakables (see `breakables`): each door's state, each window (0 intact, 1 shattered),
    /// and each piece of clutter's health (255 full, 0 wrecked).
    pub doors: Vec<u8>,
    pub panes: Vec<u8>,
    pub clutter: Vec<u8>,
    pub fires: Vec<crate::fire::FirePatch>,
    pub burning_players: Vec<u8>,
    /// Terrorist hunt: respawns the squad has left, and hostiles still standing.
    pub lives: u16,
    pub hostiles: u16,
    /// Versus: seconds left in a timed match.
    pub time_left: f32,
    /// The private lobby's selection while the current world stays loaded.
    pub lobby_rules: Option<Rules>,
    /// The mode and map picked by the host. Standalone lobbies apply the choice after `change_in`.
    pub next_mode: u8,
    pub next_map: u8,
    pub reroll: bool,
    pub change_in: f32,
    /// Co-op match from the lobby, once it is over: seconds until everyone goes back to it.
    pub back_in: f32,
    /// Domination points, or search and destroy's sites, bomb and rounds.
    pub obj: crate::objective::Objective,
    /// Horde mode: rounds, points, perks, doors, barricades, the crate (see `zombies`).
    pub horde: crate::zombies::HordeState,
    /// Extraction: the alert, the pickups, bags, abilities and the shop (see `extraction`).
    pub extract: crate::extraction::ExtractState,
    /// Custom games: flags, hills, points by player, rounds (see [`crate::custom`]).
    pub custom: crate::custom::CustomState,
    /// Battlefield: works, vehicles, supplies (see `war`).
    pub war: crate::war::WarState,
    /// Player ids owed a kill this frame. Authority bookkeeping, never sent.
    pub credits: Vec<u8>,
    /// Reward kills count for the scoreboard, without awarding further streaks.
    pub support_credits: Vec<u8>,
}
```

The replicated heart of a match. Small enough to send with every snapshot.

* `pub fn selected_rules<'a>(&'a self, loaded: &'a Rules) -> &'a Rules`
* `pub fn is_downed(&self, player: u8) -> bool`
* `pub fn over(&self) -> bool`
* `pub fn damage_objective(&mut self, amount: f32)`

```rust
pub struct RosterEntry {
    pub id: u8,
    pub name: String,
    pub team: u8,
    pub bot: bool,
    pub ready: bool,
    pub alive: bool,
    pub kills: u16,
    pub deaths: u16,
    /// Round trip to the host in ms (0 for the host and bots).
    pub ping: u16,
    /// What they are holding, so everyone sees their real attachments.
    pub weapon: u8,
    pub parts: [u8; oz_core::arsenal::SLOT_COUNT],
    /// A guest still building the world after the lobby reloaded (see `session::Loading`).
    pub loading: bool,
    /// Their perk, so every machine can tell who is silent (Dead Silence) or off radar (Ghost).
    pub perk: u8,
    pub weapon_appearance: u8,
    /// The mods on the gun in hand, so everyone sees its hardware.
    pub weapon_mods: [Option<
        (oz_core::arsenal::ModKind, u8),
    >; oz_core::arsenal::MOD_SLOTS],
}
```

```rust
pub struct SimRng(pub Rng);
```

Gameplay randomness (authority only). Presentation uses its own RNG.

```rust
pub enum PlayerCommand {
    BuyWeapon(u8),
    BuyAmmo(u8),
    /// Buys (if needed) and equips an attachment.
    EquipPart { weapon: u8, slot: u8, variant: u8 },
    BuyMod { weapon: u8, kind: ModKind },
    Build { kind: u16, x: f32, z: f32, yaw: f32 },
    Upgrade(u8),
    /// Versus modes: choose weapons, perk and gear for the next spawn.
    Loadout(crate::player::Loadout),
    /// Mode-specific action, interpreted by the mode's director (e.g. "call nightfall").
    Mode(u8),
    /// Versus lobby controls.
    Lobby(LobbyAction),
    /// A line of text chat.
    Chat(String),
    /// Versus: call in the oldest earned killstreak reward.
    UseStreak,
    /// Confirm the currently selected reward. Artillery also carries a point on the minimap.
    TargetStreak { reward: u8, at: Option<Vec2> },
    /// Purchase one or five levels for the equipped reforged weapon.
    EnhanceWeapon {
        weapon: u8,
        track: oz_core::weapon_progression::UpgradeTrack,
        count: u8,
    },
    /// Horde: fit (or level up) a mod on the gun in hand at the mod bench, for points.
    FitMod { weapon: u8, kind: oz_core::arsenal::ModKind },
    /// Open or close the door with this index (see `breakables`).
    Door(u16),
    /// Scavenge: swap the gun in hand for the one on the floor here.
    Pickup,
    /// Change your name (cleaned up and made unique by the authority).
    Rename(String),
    /// A guest has built the world of the host's relaunch `epoch` and is in (see `session::Loading`).
    Arrived(u32),
    /// Send a signal to the player's team, anchored by the authority.
    Signal(crate::comms::Signal),
    /// Confirm death from the incapacitated state.
    GiveUp,
    /// Confirm an airstrike and the flight path shown on the targeting map.
    TargetAirstrike { at: Vec2, direction: Vec2 },
    /// Open the supply crate selected when Use was pressed.
    Resupply(u32),
    /// Battlefield: build, buy, get in or out, choose where to deploy (see `war`).
    War(crate::war::WarOrder),
    /// Destroy your own robot, whatever state it is in: the way out when stuck in the map.
    SelfDestruct,
    /// Custom games and forged maps. The host's, but for [`CustomOrder::Bring`].
    Custom(CustomOrder),
    /// Give a custom game or a map to the others, or ask for theirs (see [`crate::share`]).
    Share(crate::share::ShareOrder),
    /// Forge: build something.
    Forge(crate::forge::ForgeOrder),
}
```

Everything a player can ask the authority to do. Validated in [`crate::orders`].

```rust
pub enum CustomOrder {
    /// In the lobby: play these rules.
    Variant(crate::custom::Variant),
    /// In the lobby: play on this forged map (`None`: back to the game's own maps).
    Map(Option<oz_core::forge::ForgeMap>),
    /// In any lobby: play this game, on this map, whichever of the two it has. Guests can too,
    /// unless [`Rules::host_picks`].
    Bring(crate::share::Creation),
    /// From the lobby into Forge, with the map that is picked.
    Edit,
    /// From Forge to the lobby, to play on what was built.
    Play,
}
```

```rust
pub enum LobbyAction {
    ToggleReady,
    /// Host only: launch the match.
    Start,
    SwitchTeam,
    /// Host only: change players per team.
    TeamSize(i8),
    /// Host only: step the time of day setting.
    TimeOfDay(i8),
    /// Host only: step the weather setting.
    Weather(i8),
    /// Host only: step the game mode.
    Mode(i8),
    /// Host only: step the map within its kind (the large random town's themes, or the set maps).
    Map(i8),
    /// Host only: a random town: step its size (small, medium, large).
    MapSize(i8),
    /// Host only: switch between a random town and a set (hand-built) map.
    MapKind,
    /// Host only: a random town rolls new streets.
    NewMap,
    /// Host only: step the score limit.
    ScoreLimit(i8),
    /// Host only: step the time limit.
    TimeLimit(i8),
    /// Host only: step how well bots aim and react.
    BotSkill(i8),
    /// Host only: bots fill the teams, or humans only.
    Bots,
    /// Host only: step the respawn delay.
    Respawn(i8),
    /// Host only, in a co-op match started from the lobby: everyone back to the lobby.
    BackToLobby,
    /// Host only, during any match started from the lobby: end it now and take everyone
    /// (guests and bots too) back to the same lobby.
    EndMatch,
    /// Host only: end the current versus match and keep the lobby open.
    ReturnToLobby,
    /// Host only: toggle teammate revives in a casual team match.
    TeamRevives,
    /// Host only: may guests pick a custom game or a map of their own?
    HostPicks,
    /// Local host only, in a casual lobby: switch between playing and observing.
    Observe,
}
```

```rust
pub struct CommandEvent {
    pub player: u8,
    pub command: PlayerCommand,
}
```

```rust
pub enum FxEvent {
    /// A shot or beam. `by` is a player id, or 255 for turrets.
    /// `local` marks a shot the client predicted itself; the host never sets it.
    Shot {
        by: u8,
        sound: Voice,
        from: Vec3,
        to: Vec3,
        beam: bool,
        tracer: Paint,
        quiet: bool,
        /// Visible muzzle flash size as a percentage of the bare muzzle.
        muzzle_flash: u8,
        local: bool,
    },
    /// `victim` was taken down by `by` (a player id).
    /// `head`: finished with a headshot. `blast`: finished by an explosion.
    Killed { victim: u8, by: u8, head: bool, blast: bool },
    /// The nuke went off; nobody but `team` is left.
    Nuke { team: u8 },
    /// `player` reached a killstreak and earned `reward` (see `killstreak::reward`).
    Streak { player: u8, reward: u8 },
    /// Someone on `team` called in `reward`.
    StreakUsed { name: String, team: u8, reward: u8 },
    /// A jet screams over the map (airstrike).
    Flyby { from: Vec3, to: Vec3 },
    /// A smoke cloud appeared (clients build their own cloud from this).
    Smoke { at: Vec3, radius: f32, seconds: f32 },
    /// A flashbang went off; each machine blinds its own player if they saw it.
    Flash { at: Vec3, radius: f32, seconds: f32 },
    /// Grenade handling: 0 pin pulled (cooking), 1 thrown, 2 pin put back.
    Gear { by: u8, stage: u8 },
    /// A melee strike; `hit` if it connected.
    Melee { by: u8, hit: bool },
    /// A line of chat from a player.
    Chat { name: String, text: String },
    Explosion { at: Vec3, radius: f32 },
    EnemyDied { at: Vec3, kind: u16 },
    StructureLost { at: Vec3 },
    Arc { from: Vec3, to: Vec3 },
    Mined { at: Vec3, ore: u8 },
    /// `head`: the hit was a headshot (the marker says so).
    HitMarker { player: u8, kill: bool, head: bool },
    /// A robot lost a limb (see `player::limb`); `by` shot it off.
    LimbLost { player: u8, limb: u8, by: u8 },
    Hurt {
        player: u8,
        /// Damage as a fraction of full health, in 0..=255.
        strength: u8,
    },
    Sound { sfx: Sfx, at: Option<Vec3> },
    /// A UI sound for one player only.
    Cue { to: u8, sfx: Sfx },
    /// `to` = one player id, or 255 for everyone.
    Notice { to: u8, text: String },
    TeamSignal { team: u8, by: u8, signal: crate::comms::Signal, at: Vec3 },
}
```

One-shot presentation cues. Emitted by the authority, replayed on every client.

* `pub fn notice(text: impl Into<String>) -> Self`
* `pub fn tell(player: u8, text: impl Into<String>) -> Self`


## `oz_sim::structures`

Player-built structures (turrets, drills, walls) and ore deposits.

```rust
pub struct Structure {
    pub kind: u16,
    pub cooldown: f32,
    /// The deposit a drill is extracting from.
    pub node: Option<Entity>,
    /// Fractional ore not yet banked.
    pub carry: f32,
    /// Incremented per shot; replicated for client animation.
    pub shots: u8,
}
```

* `pub fn new(kind: u16, node: Option<Entity>) -> Self`

```rust
pub struct OreNode {
    pub ore: Ore,
    pub amount: f32,
    pub max: f32,
}
```

```rust
pub fn oriented_half(half: Vec3, yaw: f32) -> Vec3
```

Collision box for a structure placed at `yaw`. Yaw snaps to quarter turns,
so the box stays axis-aligned and only swaps its X/Z extents.

```rust
pub fn snap_yaw(yaw: f32) -> f32
```

```rust
pub fn run_structures(
    time: Res<Time>,
    content: Res<Content>,
    grid: Res<Grid>,
    mut state: ResMut<MatchState>,
    mut commands: Commands,
    mut structures: Query<(Entity, &mut Transform, &mut Structure, &Health)>,
    mut ores: Query<&mut OreNode>,
    mut hits: MessageWriter<Hit>,
    mut fx: MessageWriter<FxEvent>,
)
```


## `oz_sim::versus`

Team-versus plumbing any mode can switch on with `Rules::pvp`:
a pre-match lobby, team balancing, bot backfill, the score limit, and
returning to the lobby for a rematch. Also keeps [`MatchState::roster`]
up to date for every mode, which is where names and scoreboards come from.

```rust
pub const MAX_TEAM: u8 = 6;
```

```rust
pub const SCORE_LIMITS: [u32; 16];
```

Lobby setting steps. A score limit of 0 means none (a time limit or nothing ends the match).

```rust
pub const TIME_LIMITS: [f32; 7] = [0.0, 180.0, 300.0, 480.0, 600.0, 900.0, 1200.0];
```

Time limits in seconds; 0 = none.

```rust
pub const RESPAWNS: [f32; 7] = [1.0, 2.0, 3.0, 4.0, 5.5, 8.0, 10.0];
```

```rust
pub const BOT_SKILLS: [(&str, f32); 4];
```

Bot skill: a name and the `Rules::difficulty` it sets.

```rust
pub const SETTLE: f32 = 0.9;
```

How long the host's mode / map pick has to sit still before the lobby reloads on it.

```rust
pub const NAME_MAX: usize = 14;
```

Longest player name.

```rust
pub const MAPS: u8 = 1 + Theme::ALL.len() as u8 + (Layout::VERSUS.len() - 1) as u8;
```

Versus map choices: the random town (any theme), the town in each theme, then the other
layouts in [`Layout::VERSUS`] (the fixed maps and the small and medium random towns).

```rust
pub fn choice_layout(choice: u8) -> Layout
```

The layout a map choice builds.

```rust
pub fn choice_size(choice: u8) -> MapSize
```

How big a map choice is: the themed towns are large, every other layout has its own size.

```rust
pub fn map_size(rules: &Rules) -> MapSize
```

How big the map these rules play is (the lobby's MAP SIZE).

```rust
pub fn maps_of_size(size: MapSize) -> Vec<u8>
```

The map choices of one size, the random town of that size first.

```rust
pub fn is_random_map(choice: u8) -> bool
```

The lobby's two kinds of map: a random town rolls new streets every seed (by size, and
for the large town by theme); a set map is hand-built and the same every time.

```rust
pub fn random_maps_of_size(size: MapSize) -> Vec<u8>
```

The random towns of one size: the large one in any theme first, then each theme.

```rust
pub fn set_maps() -> Vec<u8>
```

Every set (hand-built) versus map, smallest first.

```rust
pub fn other_kind(choice: u8) -> u8
```

The other kind of map at about the same size: a set map for a random town, the random
town of that size for a set map.

```rust
pub fn step_map(choice: u8, step: i8) -> u8
```

The next map of the same kind: through the themes of the large random town, or through
the set maps.

```rust
pub fn theme_title(choice: u8) -> &'static str
```

The lobby's name for a large random town's theme.

```rust
pub fn team_cap(size: MapSize) -> u8
```

Most players a team should have on a map of this size (spawns and lanes stay sensible).

```rust
pub const COOP_SQUAD: u8 = 4;
```

Co-op modes in the lobby: at most this many in the squad.

```rust
pub const BATTLE_MAP: u8 = 200;
```

Battlefield has set maps of its own ([`Layout::WAR`], from this number on); they are not
among the versus [`MAPS`].

```rust
pub fn is_battle_map(choice: u8) -> bool
```

```rust
pub const EXTRACT_MAP: u8 = 230;
```

Extraction's maps ([`Layout::EXTRACT`]) are counted from here on.

```rust
pub fn is_extract_map(choice: u8) -> bool
```

Whether a map choice is one of Extraction's.

```rust
pub const BATTLE_TEAM: u8 = 64;
```

Most players a Battlefield team can have.

```rust
pub fn army(layout: Layout) -> u8
```

How large a team is by default on a Battlefield map: the larger the ground, the larger the
armies. (Not the most there can be: every bot costs the host's machine something.)

```rust
pub fn seats(rules: &Rules) -> u8
```

Most players a team should have under these rules.

```rust
pub fn map_choice(rules: &Rules) -> u8
```

Which of the [`MAPS`] these rules play.

```rust
pub fn map_title(choice: u8) -> &'static str
```

```rust
pub fn map_recipe(choice: u8, seed: u64, biome: Biome) -> WorldRecipe
```

The world for a map choice. Towns roll their streets from `seed`; fixed maps only take
their weather from it.

```rust
pub fn rolls_streets(choice: u8) -> bool
```

Does this map choice roll new streets from its seed (the random towns)?

```rust
pub fn skill_name(difficulty: f32) -> &'static str
```

The name of the bot skill closest to `difficulty`.

```rust
pub fn clean_name(raw: &str) -> String
```

A name as everyone will see it: upper case, letters, digits and a little punctuation,
single spaces, at most [`NAME_MAX`] characters.

```rust
pub fn unique_name(name: &str, taken: &[&str]) -> String
```

`name`, or with a number on the end if someone already has it.

```rust
pub fn versus_modes(modes: &Modes) -> Vec<u8>
```

The versus modes: the ones that play out in a lobby.

```rust
pub fn lobby_modes(modes: &Modes) -> Vec<u8>
```

Every mode the lobby offers: the versus modes, then the co-op ones (which start straight
from the lobby and come back to it). Empty when the game has no versus mode to hold a
lobby in.

```rust
pub fn coop_mode(modes: &Modes, mode: u8) -> Option<&ModeDef>
```

A playable co-op mode: picked in the lobby, it starts its own match when the host starts.

```rust
pub fn battle_mode(modes: &Modes, mode: u8) -> bool
```

Is this mode the Battlefield?

```rust
pub fn extract_mode(modes: &Modes, mode: u8) -> bool
```

Is this mode Extraction?

```rust
pub fn one_squad(modes: &Modes, mode: u8) -> bool
```

Every human plays on one squad in this mode: co-op, or a terrorist hunt.

```rust
pub fn coop_maps(def: &ModeDef) -> u8
```

How many maps a co-op mode offers: its horde maps, or a biome for its islands.

```rust
pub fn coop_map_title(def: &ModeDef, choice: u8) -> &'static str
```

```rust
pub fn coop_rules(
    modes: &Modes,
    mode: u8,
    map: u8,
    squad: u8,
    threat: f32,
    seed: u64,
) -> Option<Rules>
```

The rules a co-op pick starts: the mode's own, on the chosen map, with the lobby's squad
size and its bot skill as the threat.

```rust
pub struct SavedLobby {
    pub rules: Rules,
    pub pick: (u8, u8),
    pub teams: Vec<(u8, u8)>,
}
```

The lobby a co-op match was started from: its rules, the host's co-op pick (mode, map)
and every human's team, so everyone comes back to the same lobby.

```rust
pub struct LobbyReturn(pub Option<SavedLobby>);
```

The authority keeps the lobby it left for a co-op match, to come back to afterwards.

```rust
pub const COOP_RESULTS: f32 = 15.0;
```

Seconds the results of a co-op match stay up before everyone goes back to the lobby.

```rust
pub fn rules_for_mode(
    modes: &Modes,
    mode: u8,
    current: &Rules,
    humans: [usize; 2],
) -> Option<Rules>
```

The rules for switching the lobby to `mode`: that mode's own defaults, on the same map,
keeping the host's bot, time-limit choices, with room for every human already here.

```rust
pub struct LobbyModeSettings(bevy::platform::collections::HashMap<u8, ModeSettings>);
```

Match choices that a host can revisit when switching lobby modes.

```rust
pub fn hunt_hostiles(rules: &Rules, squad: u8) -> usize
```

Terrorist hunt: how many hostiles hold the map for a squad of `squad`. Smaller outdoor
maps get fewer (the indoor ones stack their floors, so they keep the full count).

```rust
pub const HUNT_SAFE: f32 = 26.0;
```

Terrorist hunt: the squad's base is a safe zone this wide (metres from its first
spawn). Hostiles never post, wander or chase into it and cannot target anyone in it,
so they cannot camp the respawn.

```rust
pub const HUNT_GUARDS_OF_FIVE: u8 = 3;
```

Terrorist hunt: how many hostiles in every five guard a post indoors (the rest patrol).

```rust
pub fn hunt_base(map: &crate::session::Map) -> Vec2
```

The middle of the squad's safe zone.

```rust
pub const HUNT_LIVES: u16 = 5;
```

Respawns the squad shares in a terrorist hunt.

```rust
pub fn hunt_post(
    map: &crate::session::Map,
    statics: &oz_core::collide::StaticWorld,
    rng: &mut SimRng,
    indoor: bool,
) -> Vec3
```

A guard post for a hostile: somewhere to stand on the far side of the map from the
squad's base - in the streets, in a building, or up on an upper floor.
`indoor`: a guard's post, under a roof if there is one to be found.

```rust
pub fn versus(rules: Option<Res<Rules>>) -> bool
```

```rust
pub fn update_roster(
    content: Res<Content>,
    rules: Option<Res<Rules>>,
    mut state: ResMut<MatchState>,
    mut players: Query<
        (&mut Player, &mut Health, &mut Arsenal, Has<Bot>, Has<crate::session::Loading>),
    >,
    mut fx: MessageWriter<FxEvent>,
)
```

Authority: rebuilds the roster and hands out kill credits. Runs in every mode.

```rust
pub fn team_for_newcomer(players: impl Iterator<Item = (u8, bool)>) -> u8
```

Picks a team for a newly joining human: whichever has fewer humans.

```rust
pub const PARTY: usize = 8;
```

People who come to a battle together stay on one side up to this many; more go to the other.

```rust
pub fn team_with_friends(people: impl Iterator<Item = u8>) -> u8
```

Picks a side of a battle for somebody new: where most of the others are, until that is a full
party. (Bots are the rest of both sides, so it is no less even for it.)

```rust
pub fn fill_teams(
    rules: Res<Rules>,
    content: Res<Content>,
    map: Res<Map>,
    state: Res<MatchState>,
    mut rng: ResMut<SimRng>,
    mut ids: ResMut<NetIds>,
    mut commands: Commands,
    players: Query<(Entity, &Player, Has<Bot>)>,
    statics: Res<crate::session::Statics>,
)
```

Authority: keeps each team at `team_size` by adding or removing bots.

```rust
pub fn run_versus(
    time: Res<Time>,
    mut rules: ResMut<Rules>,
    content: Res<Content>,
    map: Res<Map>,
    mut state: ResMut<MatchState>,
    mut orders: MessageReader<CommandEvent>,
    mut players: Query<
        (
            &mut Player,
            &mut Health,
            &mut Transform,
            &mut Arsenal,
            &mut PlayerInput,
            Option<&Bot>,
        ),
    >,
    mut fx: MessageWriter<FxEvent>,
    loading: Query<(), With<crate::session::Loading>>,
    observer: Option<Res<crate::session::LocalObserver>>,
    (
        modes,
        mut rng,
        mut relaunch,
        mut back,
        mut mode_settings,
        forged,
    ): (
        Res<Modes>,
        ResMut<SimRng>,
        ResMut<Relaunch>,
        ResMut<LobbyReturn>,
        ResMut<LobbyModeSettings>,
        Option<Res<crate::forge::Forged>>,
    ),
)
```

Authority: lobby commands, the countdown, the score limit and the rematch.

```rust
pub fn lobby_rules(rules: &Rules) -> Rules
```

The rules to go back to the lobby with: the same mode, but an extraction run starts over
(its progress would otherwise carry the next round straight in).

```rust
pub fn back_to_lobby(
    time: Res<Time>,
    mut orders: MessageReader<CommandEvent>,
    rules: Res<Rules>,
    modes: Res<Modes>,
    mut state: ResMut<MatchState>,
    mut relaunch: ResMut<Relaunch>,
    back: Res<LobbyReturn>,
    mut armed: Local<bool>,
)
```

Authority, co-op matches: the host takes everyone back to the lobby they left (or a fresh
one on the first versus mode), and when the match is lost (or won) everyone goes back on
their own once the results have been up for [`COOP_RESULTS`] seconds.


## `oz_sim::war`

Battlefield: supplies, field works, garrisons and vehicles, on top of the five wide points
of [`crate::objective`].

* **Supplies** come from kills, captures and the ground your side holds, and are spent on
  what you put up in the field and on kit (plates, launchers, strikes).
* **Works** are sandbags, walls, wire, traps, crates, bunkers and garrisons. Anyone can put
  them up almost anywhere; bullets chip them, blasts wreck them. A **garrison** is a tent the
  team can come back at.
* **Vehicles** ([`vehicle`]) wait at each headquarters, and come back when lost. A machine
  gun nest or a field gun is a vehicle that never moves. Bots crew them ([`crew`]).

Everything is in [`WarState`], sent with the rest of [`MatchState`]; every machine keeps the
same collision from it ([`sync_works`], [`vehicle::sync_vehicles`]).

```rust
pub enum WorkKind {
    Sandbags,
    Wall,
    Wire,
    TankTrap,
    Crate,
    Nest,
    FieldGun,
    Bunker,
    Garrison,
}
```

Something that can be put up in the field.

* `pub fn def(self) -> &'static WorkDef`

```rust
pub type Part = (Vec3, Vec3);
```

A solid box of a work: its middle (from the work's foot, before turning) and half extents.

```rust
pub struct WorkDef {
    pub kind: WorkKind,
    pub name: &'static str,
    pub blurb: &'static str,
    pub cost: u16,
    pub hp: f32,
    /// Seconds to go up.
    pub build: f32,
    /// Half the ground it takes up (across, along).
    pub foot: Vec2,
    pub parts: &'static [Part],
}
```

```rust
pub const WORKS: [WorkDef; 9];
```

Every work, in menu order. A work faces -Z (the way its builder looked).

```rust
pub const TEAM_WORKS: usize = 28;
```

Works a team can have standing at once, and garrisons.

```rust
pub const TEAM_GARRISONS: usize = 3;
```

```rust
pub const PLACE_AHEAD: f32 = 1.4;
```

How far in front of you a work goes up.

```rust
pub const CRATE_REACH: f32 = 7.0;
```

A supply crate looks after everyone this close.

```rust
pub struct Work {
    pub id: u16,
    pub kind: WorkKind,
    pub team: u8,
    pub owner: u8,
    /// The middle of its foot.
    pub at: Vec3,
    /// 256 to the circle.
    pub turn: u8,
    /// 0..=255 of its health.
    pub hp: u8,
    /// 0..=255: how far up it is.
    pub built: u8,
}
```

* `pub fn yaw(&self) -> f32`
* `pub fn boxes(&self) -> impl Iterator<Item = Aabb> + '_`
* `pub fn ready(&self) -> bool`
* `pub fn covers(&self, p: Vec3, margin: f32) -> bool` - Is a foot at `p` on the ground it covers?

```rust
pub fn boxes(kind: WorkKind, at: Vec3, yaw: f32) -> impl Iterator<Item = Aabb>
```

```rust
pub struct WarState {
    pub works: Vec<Work>,
    pub vehicles: Vec<Vehicle>,
    /// Supplies: (player, how many).
    pub funds: Vec<(u8, u16)>,
    /// Where players want to come back: (player, [`deploy`] choice).
    pub deploy: Vec<(u8, u16)>,
    /// Seekers being held on something, and what has a missile after it.
    pub locks: Vec<crate::homing::Lock>,
    pub hunted: Vec<crate::homing::Prey>,
    /// Health and construction to the decimal, by work id (the authority's own).
    pub exact: Vec<(u16, f32, f32)>,
    // and private fields
}
```

Everything about the battle that is not a point or a player. Sent with every snapshot.

* `pub fn funds(&self, id: u8) -> u16`
* `pub fn earn(&mut self, id: u8, amount: u16)`
* `pub fn spend(&mut self, id: u8, amount: u16) -> bool`
* `pub fn seat(&self, id: u8) -> Option<(&Vehicle, usize)>` - The vehicle and seat `id` is in.
* `pub fn vehicle(&self, id: u16) -> Option<&Vehicle>`
* `pub fn deploy_choice(&self, id: u8) -> u16`
* `pub fn next_id(&mut self) -> u16`
* `pub fn in_wire(&self, feet: Vec3) -> Option<&Work>` - Slowed by wire here?

```rust
pub const RAM: u8 = 254;
```

The "team" of a tank shouldering its way through something: anybody's works give way to it.

```rust
pub struct Mate {
    pub id: u8,
    pub team: u8,
    pub at: Vec3,
}
```

Somebody who can be deployed beside: a person (not a bot) who is up.

```rust
pub struct Landing {
    pub at: Vec3,
    /// Straight into this vehicle's seat, beside a friend who is in it.
    pub aboard: Option<(u16, usize)>,
    /// The friend they came back with.
    pub with: Option<u8>,
}
```

Where somebody comes back.

```rust
pub fn friends(
    state: &MatchState,
    team: u8,
    me: u8,
) -> impl Iterator<Item = &crate::state::RosterEntry>
```

The people (not bots) on `team`, without `me`.

```rust
pub enum Kit {
    Ammo,
    Medkit,
    Plates,
    Repair,
    Launcher,
    AntiAir,
    Recon,
    Supply,
    Sentry,
    Artillery,
    Airstrike,
}
```

What supplies buy that is not a work.

```rust
pub struct KitDef {
    pub kit: Kit,
    pub name: &'static str,
    pub blurb: &'static str,
    pub cost: u16,
}
```

```rust
pub const KITS: [KitDef; 11];
```

```rust
pub enum WarOrder {
    /// Put a work up at a spot, turned this way.
    Build { kind: WorkKind, at: Vec3, turn: u8 },
    Buy(Kit),
    /// Get into this vehicle.
    Enter(u16),
    Leave,
    /// Move to the next free seat.
    Shift,
    Deploy(u16),
    /// Take down a work of your own team's that you put up, for half its price.
    Salvage(u16),
}
```

```rust
pub const START_FUNDS: u16 = 100;
```

```rust
pub const MOST_FUNDS: u16 = 999;
```

```rust
pub fn site(
    kind: WorkKind,
    map: &GameMap,
    statics: &StaticWorld,
    war: &WarState,
    team: u8,
    at: Vec2,
    near: f32,
    yaw: f32,
) -> Result<Vec3, &'static str>
```

Where a work would stand, or why it cannot: the same answer on the machine showing the ghost
and on the host.

```rust
pub fn deploy_spot(
    choice: u16,
    map: &GameMap,
    statics: &StaticWorld,
    state: &MatchState,
    team: u8,
    id: u8,
    enemies: &[Vec3],
) -> Option<Vec3>
```

Where a deployment choice puts a player down, if it can be used right now.

```rust
pub fn deploy_beside(
    friend: Mate,
    map: &GameMap,
    statics: &StaticWorld,
    state: &MatchState,
    enemies: &[Vec3],
) -> Option<Landing>
```

Beside a friend (or in a free seat of what they are in), if that can be done right now: nobody
of the other side on top of them, and firm ground to stand on.

```rust
pub fn deploy_choices(state: &MatchState, team: u8) -> Vec<u16>
```

Every choice a team could have now, best (nearest the fighting) first.

```rust
pub fn respawn_at(
    map: &GameMap,
    statics: &StaticWorld,
    state: &MatchState,
    team: u8,
    id: u8,
    enemies: &[Vec3],
    mates: &[Mate],
) -> Landing
```

Where someone comes back: where they asked to, else as near the fighting as is safe. Who asked
for a friend that cannot be reached comes back with another one, else as near them as can be.

```rust
pub fn battle(rules: Option<Res<Rules>>) -> bool
```

Run condition.

```rust
pub fn motorised(motors: Res<parking::Motors>) -> bool
```

Run condition: there may be vehicles in this match (every battle; elsewhere those the map
or the custom game brings).

```rust
pub fn war_orders(
    mut orders: MessageReader<CommandEvent>,
    (map, statics, content, rules): (Res<Map>, Res<Statics>, Res<Content>, Res<Rules>),
    mut state: ResMut<MatchState>,
    mut players: Query<
        (
            &mut Player,
            &mut Health,
            &Transform,
            &mut Arsenal,
            &mut crate::player::PlayerInput,
            Has<crate::bots::Bot>,
        ),
    >,
    mut fx: MessageWriter<FxEvent>,
)
```

Authority: what players ask for.

```rust
pub fn burn(
    time: Res<Time>,
    map: Res<Map>,
    mut state: ResMut<MatchState>,
    mut players: Query<(&mut Player, &mut Health, &Transform)>,
    mut fx: MessageWriter<FxEvent>,
)
```

Authority: nobody stands in lava for long, on whatever map it runs.

```rust
pub fn run_war(
    time: Res<Time>,
    (content, rules, motors): (Res<Content>, Res<Rules>, Res<parking::Motors>),
    mut state: ResMut<MatchState>,
    mut traces: MessageReader<Trace>,
    mut bursts: MessageReader<Burst>,
    mut players: Query<
        (&mut Player, &mut Health, &Transform, &mut Arsenal, &crate::player::PlayerInput),
    >,
    mut fx: MessageWriter<FxEvent>,
    mut rested: Local<f32>,
)
```

Authority: works go up, are shot to pieces and look after people; supplies come in.

```rust
pub struct Raised { /* private fields */ }
```

How many of the map's own boxes come before the works in [`Statics`].

```rust
pub fn sync_works(
    state: Res<MatchState>,
    mut statics: ResMut<Statics>,
    nav: Option<ResMut<Nav>>,
    mut raised: Local<Raised>,
)
```

Every machine: the works are part of the solid world, for walking on, hiding behind and
vaulting over like any wall; and (where there is one) of the bots' map of it.

```rust
pub fn crush(
    state: Res<MatchState>,
    mut blasts: ResMut<Blasts>,
    mut since: Local<f32>,
    time: Res<Time>,
)
```

Keeps [`Blasts`] (what breaks doors and crates) told of tanks shouldering through things.


## `oz_sim::war::air`

Flying: helicopters and the jump jet.

Everything flies towards where its pilot looks. A **helicopter** turns its nose there, goes
forward, back and sideways with the movement keys, and up and down with its own two. The
**jet** hovers like one while it is slow; past [`STALL`] its wings carry it and it goes
where its nose points, climbing and diving with the view.

Hitting something hurts by how hard; with nobody at the stick a helicopter comes down
fast on its freewheeling rotor, and a jet falls. Runs on the host, and on the machine of a
guest at the stick.

```rust
pub struct Air {
    pub climb: f32,
    /// Sideways, metres a second.
    pub slide: f32,
    /// Half the rotor or the wings, and how high up they are.
    pub span: f32,
    pub high: f32,
    pub jet: bool,
}
```

How something flies.

```rust
pub const CEILING: f32 = 115.0;
```

Nothing flies higher than this (above the water).

```rust
pub fn ceiling(map: &GameMap) -> f32
```

How high machines can climb on a map.

```rust
pub const STALL: f32 = 24.0;
```

Below this speed a jet hangs on its nozzles.

```rust
pub const CRUISE: f32 = 42.0;
```

What it cruises at with the throttle left alone.

```rust
pub struct Stick {
    pub throttle: f32,
    pub side: f32,
    /// Up (above zero) or down.
    pub lift: f32,
    pub yaw: f32,
    pub pitch: f32,
}
```

What the pilot asks for. `None` in [`Vehicle::fly`]: nobody is at the stick.

* `pub fn from_input(i: &crate::player::PlayerInput) -> Self`

```rust
pub fn fixed_aim(kind: Kind, yaw: f32, nose: Vec2, look: f32) -> (f32, f32)
```

Where a fixed gun points: with the nose, but a helicopter's are on mounts that follow the
pilot's eyes some way up and down.

```rust
pub fn attitude(yaw: f32, nose: Vec2) -> Quat
```

How it sits in the air.

```rust
pub fn skyline(map: &GameMap, statics: &StaticWorld, p: Vec2) -> f32
```

The highest thing (land or built) within a few metres of `p`.


## `oz_sim::war::crew`

Bots in a battle: at the wheel, on the guns, putting up works, and going after armour.

Runs after [`crate::bots::drive_bots`] and takes over the bots it has business with: whoever
sits in a vehicle, whoever is walking to one, and whoever has a launcher and a tank to use
it on. Everybody else is left to fight on foot.

```rust
pub struct Roads { /* private fields */ }
```

Where something as wide as a tank can go: a coarse grid, and which neighbours each cell can
be driven to from.

* `pub fn survey(map: &GameMap, statics: &StaticWorld) -> Self`
* `pub fn route(&self, from: Vec2, to: Vec2, closed: &[(Vec2, f32)]) -> Option<Vec<Vec2>>` - The way from `from` to near `to`, going round `closed` (middle, radius).

```rust
pub struct Crews { /* private fields */ }
```

```rust
pub fn crew_bots(
    time: Res<Time>,
    (
        map,
        statics,
        content,
        rules,
    ): (Res<Map>, Res<Statics>, Res<Content>, Res<crate::state::Rules>),
    state: Res<MatchState>,
    mut rng: ResMut<SimRng>,
    bodies: Query<(Entity, &VehicleBody, &Transform), Without<Player>>,
    mut players: Query<
        (
            Entity,
            &Player,
            &Health,
            &Transform,
            &mut PlayerInput,
            &Arsenal,
            Option<&mut Bot>,
            &crate::player::Mover,
        ),
    >,
    solids: crate::around::Solids<(crate::combat::Barriers, Without<Player>)>,
    smokes: Query<(&Transform, &crate::combat::SmokeCloud), Without<Player>>,
    mut orders: MessageWriter<CommandEvent>,
    mut crews: Local<Crews>,
    mut loader: ResMut<crate::loader::WorldLoader>,
)
```

```rust
pub fn exposed(state: &MatchState, id: u8) -> bool
```

Is this seat somewhere a bot (or anyone) can be shot at?


## `oz_sim::war::parking`

Where vehicles stand at the start of a match, in every mode: the motor pools and posts of
a battlefield, the places marked in Forge, and those a custom game asks for by the bases.

```rust
pub struct Place {
    pub kind: Kind,
    pub at: Vec3,
    pub yaw: f32,
    pub team: u8,
    /// The objective it belongs to, if any: then it is for whoever holds that.
    pub post: Option<u8>,
    /// Seconds until a lost one is replaced.
    pub again: f32,
}
```

One place a vehicle stands, and comes back to.

* `pub fn vehicle(&self, id: u16) -> Vehicle` - The vehicle that stands here.

```rust
pub struct Motors {
    pub places: Vec<Place>,
    // and private fields
}
```

Every place for a vehicle in this match.

* `pub fn any(&self) -> bool` - May there be vehicles at all?

```rust
pub fn find_places(
    rules: Res<Rules>,
    map: Res<Map>,
    statics: Res<Statics>,
    mut motors: ResMut<Motors>,
)
```

Every machine: works the places out again for other rules or another map.


## `oz_sim::war::vehicle`

Vehicles: jeeps, tanks and troop carriers, and the guns that never move.

The host drives them from their crews' ordinary [`PlayerInput`] (forward and back, steer,
aim, fire); the whole set travels in [`super::WarState`]. Every machine keeps one
[`VehicleBody`] entity per vehicle, moved smoothly and solid to everything else. The guest
at the wheel runs the same driving code on its own copy and is eased towards the host's, so
steering answers at once.

```rust
pub const EMPTY: u8 = 255;
```

Nobody in the seat.

```rust
pub const SEATS: usize = 8;
```

```rust
pub enum Kind {
    Jeep,
    Tank,
    Carrier,
    Nest,
    FieldGun,
    /// A small open helicopter: a pilot with miniguns, three riding along.
    Scout,
    /// A gunship: rockets for the pilot, an autocannon under the chin for the gunner.
    Gunship,
    /// A big one: a gun at each door and five more seats.
    Transport,
    /// A jump jet.
    Jet,
}
```

* `pub fn spec(self) -> &'static Spec`
* `pub fn flies(self) -> bool`
* `pub fn second_gun(self) -> Option<usize>` - The seat of a second gun with its own mount: on a tank's roof, at the other door.
* `pub fn arc(self, seat: usize) -> Option<(f32, f32)>` - How far a seat's gun swings: the middle (from straight ahead) and how far either way.
* `pub fn mobile(self) -> bool`

```rust
pub enum Gun {
    /// Nothing at all.
    None,
    /// The rider's own weapon.
    Own,
    MachineGun,
    Autocannon,
    /// A shell: damage, seconds to load.
    Cannon(f32, f32),
    /// Fixed to point where the nose does: miniguns, rockets by the dozen, a jet's cannon (and
    /// its bombs, let go with the grenade key).
    Minigun,
    Rockets,
    Strafe,
}
```

What a seat fires.

* `pub fn fixed(self) -> bool`
* `pub fn magazine(self) -> Option<(u8, f32)>` - How many it fires before it has to be loaded again, and how long that takes.

```rust
pub struct Seat {
    /// The sitter's feet, from the middle of the vehicle's foot (x right, -z ahead).
    pub at: Vec3,
    /// Behind armour: out of sight, and nothing small gets in.
    pub shut: bool,
    pub gun: Gun,
    /// Where that gun's barrel ends, turned with it: (from the pivot) and the pivot itself.
    pub muzzle: Vec3,
    pub pivot: Vec3,
    pub name: &'static str,
}
```

```rust
pub struct Spec {
    pub name: &'static str,
    pub half: Vec3,
    pub hp: f32,
    pub speed: f32,
    pub reverse: f32,
    pub accel: f32,
    /// Radians a second at the wheel.
    pub turn: f32,
    /// Turns on the spot.
    pub tracks: bool,
    /// What gets through of a bullet.
    pub armour: f32,
    /// Which seat swings the turret, and how fast (radians a second).
    pub turret: usize,
    pub swing: f32,
    /// Lowest and highest the gun points.
    pub elevation: (f32, f32),
    pub seats: &'static [Seat],
    /// Seconds until a lost one is replaced.
    pub replace: f32,
    /// Supplies for destroying one.
    pub bounty: u16,
    /// For what flies.
    pub air: Option<super::air::Air>,
}
```

```rust
pub struct Vehicle {
    pub id: u16,
    pub kind: Kind,
    pub team: u8,
    /// The middle of its foot, on the ground.
    pub pos: Vec3,
    pub yaw: f32,
    pub speed: f32,
    /// Where its gun points: yaw (in the world) and pitch.
    pub turret: f32,
    pub pitch: f32,
    /// Below zero: gone, waiting to be replaced. Zero: a burning wreck.
    pub hp: f32,
    pub seats: [u8; SEATS],
    /// Shots its main gun has fired, for the recoil, and those of a second gun on the roof.
    pub shots: u8,
    pub roof_shots: u8,
    /// The work it belongs to (a nest, a field gun); 0 for one that drives.
    pub work: u16,
    /// 0..=1: how ready the big gun is (or how much is left of what it fires by the dozen).
    pub loaded: f32,
    /// Flying: metres a second, nose up and roll, off the ground, how far the rotor has run up.
    pub vel: Vec3,
    pub nose: Vec2,
    pub aloft: bool,
    pub power: f32,
    /// Seconds until it has flares again (see [`crate::homing`]).
    pub flares: f32,
    /// What flying into something has cost, not taken off yet.
    pub crash: f32,
    pub rounds: u8,
    pub cooldown: [f32; SEATS],
    /// Seconds with nobody in it, burning down, or since it was lost.
    pub idle: f32,
    pub burning: f32,
    pub calm: f32,
    /// Seconds more it counts as pushing at something: ahead (above zero) or behind (below).
    pub ramming: f32,
    /// How long it has been struggling to get away from `stood`, and the last two places it had
    /// all the room it needed.
    pub jam: f32,
    pub stood: Vec3,
    pub roomy: [Option<(Vec3, f32)>; 2],
    pub fall: f32,
    pub hurt_by: u8,
    pub leaving: Vec<u8>,
    pub home: Option<(Vec3, f32, u8)>,
    /// The objective it goes with: whoever holds that has it.
    pub post: Option<u8>,
    /// Anybody's while nobody is in it: one parked for no team.
    pub open: bool,
    /// Seconds from its end until another stands in its place.
    pub again: f32,
}
```

* `pub fn new(id: u16, kind: Kind, team: u8, pos: Vec3, yaw: f32) -> Self`
* `pub fn spec(&self) -> &'static Spec`
* `pub fn forward(&self) -> Vec3`
* `pub fn crewed(&self) -> bool`
* `pub fn solid(&self) -> Aabb`
* `pub fn reachable(&self, feet: Vec3) -> bool` - Close enough to climb in?
* `pub fn free_seat(&self, from: usize) -> Option<usize>` - The next free seat from `from` on, going round.
* `pub fn seat_beside(&self, feet: Vec3) -> Option<usize>` - The seat somebody standing at `feet` gets into: the wheel if nobody has it, else whatever is free nearest to them.
* `pub fn drive(&mut self, map: &GameMap, statics: &StaticWorld, others: &[Aabb], throttle: f32, steer: f32, brake: bool, dt: f32)` - One step of driving. Runs on the host, and on the machine of the guest at the wheel.
* `pub fn swing(&mut self, yaw: f32, pitch: f32, dt: f32)` - Swings the gun towards where its gunner looks.

```rust
pub fn ahead(yaw: f32) -> Vec3
```

```rust
pub fn attitude(
    map: &GameMap,
    statics: &StaticWorld,
    half: Vec3,
    pos: Vec3,
    yaw: f32,
) -> Quat
```

How a vehicle standing at `pos` sits on the ground.

```rust
pub struct VehicleBody {
    pub id: u16,
    pub kind: Kind,
    pub team: u8,
    pub yaw: f32,
    pub speed: f32,
    pub turret: f32,
    pub pitch: f32,
    pub hp: f32,
    pub vel: Vec3,
    pub nose: Vec2,
    pub aloft: bool,
    pub power: f32,
    // and private fields
}
```

A vehicle as this machine shows it, and as things bump into it: exact on the host, smoothed
on guests. The entity's [`Transform`] is the vehicle's foot and how it sits on the ground.

* `pub fn seat(&self, transform: &Transform, seat: usize) -> Vec3`
* `pub fn muzzle(&self, transform: &Transform, seat: usize, yaw: f32, pitch: f32) -> Vec3` - Where a seat's gun fires from, pointing along (yaw, pitch).

```rust
pub fn chase(kind: Kind, seat: usize) -> bool
```

Does this seat look at its vehicle from behind and above it?

```rust
pub fn viewpoint(
    map: &GameMap,
    statics: &StaticWorld,
    body: &VehicleBody,
    transform: &Transform,
    seat: usize,
    yaw: f32,
    pitch: f32,
) -> Vec3
```

Where a crew member looks from: over the vehicle from behind for those inside or at the
wheel, else from their own eyes. Shared with the host, so that a shot goes where the
crosshair was.

```rust
pub type Loose = Or<
    (With<crate::breakables::Door>, With<crate::breakables::ClutterPiece>),
>;
```

Everything loose a vehicle bumps into.

```rust
pub fn drive_vehicles(
    time: Res<Time>,
    role: Res<NetRole>,
    (map, statics): (Res<Map>, Res<Statics>),
    mut state: ResMut<MatchState>,
    mut commands: Commands,
    mut bodies: Query<
        (Entity, &mut VehicleBody, &mut Transform, &mut Solid),
        Without<Player>,
    >,
    mut players: Query<
        (
            &mut Player,
            &Health,
            &mut Transform,
            &mut PlayerInput,
            Option<&mut Mover>,
            Option<&mut Remote>,
            Has<LocalPlayer>,
            Has<crate::bots::Bot>,
        ),
    >,
    loose: crate::around::Solids<(Loose, Without<VehicleBody>, Without<Player>)>,
)
```

Every machine: vehicles move, their bodies follow, and their crews go with them.

```rust
pub fn wear_vehicles(
    time: Res<Time>,
    (map, statics, content): (Res<Map>, Res<Statics>, Res<Content>),
    mut state: ResMut<MatchState>,
    mut traces: MessageReader<Trace>,
    (
        mut bursts,
        mut rams,
    ): (ParamSet<(MessageReader<Burst>, MessageWriter<Burst>)>, Local<Vec<Burst>>),
    mut players: Query<
        (&Transform, &mut Health, &mut Player),
        (Without<Projectile>, Without<crate::structures::Structure>),
    >,
    mut moves: Local<Vec<(u8, Vec3)>>,
    mut fx: MessageWriter<FxEvent>,
)
```

Authority: getting out, being shot at, blowing up, running people over, coming back.

```rust
pub fn set_down(
    mut state: ResMut<MatchState>,
    mut players: Query<(&mut Player, &mut Transform, Option<&mut Mover>)>,
)
```

Puts down whoever just got out.

```rust
pub const BOMB_DROP: f32 = 14.0;
```

How fast a bomb picks up speed on its way down.

```rust
pub fn loft(far: f32) -> f32
```

How far to raise a shell to land `far` metres away.

```rust
pub fn fire_guns(
    time: Res<Time>,
    (map, statics): (Res<Map>, Res<Statics>),
    history: Res<LagHistory>,
    mut state: ResMut<MatchState>,
    mut rng: ResMut<SimRng>,
    (mut ids, mut commands): (ResMut<NetIds>, Commands),
    bodies: Query<(&VehicleBody, &Transform), Without<Player>>,
    mut players: Query<
        (Entity, &mut Player, &mut Health, &Transform, &PlayerInput, Option<&ViewTime>),
    >,
    solids: crate::around::Solids<(crate::combat::Barriers, Without<Player>)>,
    mut noises: ResMut<crate::bots::Noises>,
    (mut traces, mut fx): (MessageWriter<Trace>, MessageWriter<FxEvent>),
)
```

Authority: mounted guns.


## `oz_sim::war::deploy`

Deployment choices.

```rust
pub const AUTO: u16 = 0;
```

```rust
pub const HQ: u16 = 1;
```

```rust
pub const POINT: u16 = 10;
```

Point `i` is `POINT + i`.

```rust
pub const GARRISON: u16 = 10_000;
```

Garrison (work id) and carrier (vehicle id).

```rust
pub const CARRIER: u16 = 20_000;
```

```rust
pub const FRIEND: u16 = 30_000;
```

Beside a friend: `FRIEND + ` their player id.

```rust
pub fn friend(choice: u16) -> Option<u8>
```

Whose side (literally) a choice is, if it is a friend's.


## `oz_sim::weapons`

Data-driven weapon firing for every player the authority knows about:
humans, remote clients and bots alike.

```rust
pub fn beam_range(def: &WeaponDef) -> f32
```

How far a beam weapon reaches: a mining tool's short beam, or a combat laser's range.

```rust
pub fn shot_look(def: &WeaponDef) -> ShotLook
```

What a fired projectile looks like: energy weapons throw glowing orbs, the rest rockets.

```rust
pub const MAX_RANGE: f32 = 400.0;
```

Rounds fly until they hit something or leave the map: past a gun's effective range they
only lose punch.

```rust
pub const HIP_WIDTH: f32 = 1.6;
```

Hip fire is a spray: this much wider than a long gun's listed spread before parts and
perks (run-and-gun classes are tighter: see [`GunClass::hip_width`]).

```rust
pub const PELLET_HEAD: f32 = 1.5;
```

A single pellet to the head counts this much (a slug or bullet gets the full
[`crate::player::part::multiplier`]): buckshot to the face kills up close because most of
the pattern lands, not because one stray pellet from a far spray got lucky.

```rust
pub const BLIND_SPREAD: f32 = 3.2;
```

Firing blind from cover throws shots this much wider, and never tighter than the minimum
(the tangent of the widest stray).

```rust
pub const BLIND_MIN_SPREAD: f32 = 0.045;
```

```rust
pub fn damage_falloff(distance: f32, effective_range: f32) -> f32
```

Hitscan damage stays full through effective range and falls to 55% at triple range.

```rust
pub fn bloom(speed: f32, grounded: bool, aiming: bool) -> f32
```

How much moving opens the cone: walking nearly doubles it, sprinting about triples it,
in the air worse still. Aiming down the sights barely blooms.

```rust
pub fn shot_cone(
    class: GunClass,
    stats: &Resolved,
    aiming: bool,
    hip_perk: f32,
    stance_now: u8,
    speed: f32,
    grounded: bool,
) -> f32
```

The cone a shot can land in (the tangent of the widest stray), as the simulation fires
it and the crosshair draws it: the gun's spread after parts, the hip-fire width for its
class (or the sights' squeeze), stance, and movement bloom weighted by class.
`hip_perk` is the hip-fire perk's multiplier (1 without it).

```rust
pub fn player_damage(
    class: GunClass,
    damage: f32,
    range: f32,
    distance: f32,
    pellets: u8,
    part: u8,
    hp: f32,
) -> f32
```

Damage one round or pellet deals to a player `distance` away: the falloff for its class
and range, the body part's multiplier (pellets capped at [`PELLET_HEAD`] on the head)
and, for classes with [`GunClass::lethal_headshot`], a head hit always takes all of `hp`.

```rust
pub const MELEE_DAMAGE: f32 = 100.0;
```

A gun-butt strike: one puts a standard robot down (armour perks survive it).

```rust
pub fn obstruction<F: bevy::ecs::query::QueryFilter + 'static>(
    map: &Map,
    statics: &StaticWorld,
    solids: &crate::around::Solids<F>,
    origin: Vec3,
    dir: Vec3,
    range: f32,
) -> f32
```

How far a ray gets before something solid stops it.

```rust
pub struct BulletPath {
    pub reach: f32,
    pub surface: Option<usize>,
    // and private fields
}
```

```rust
pub fn bullet_path(
    map: &Map,
    statics: &StaticWorld,
    solids: impl Iterator<Item = Aabb>,
    origin: Vec3,
    dir: Vec3,
    range: f32,
    pierce: bool,
) -> BulletPath
```

A piercing round can cross one sufficiently thin static surface. Terrain
and moving cover remain solid. Damage loss applies only beyond the entry.

```rust
pub fn fire_weapons(
    time: Res<Time>,
    map: Res<Map>,
    statics: Res<Statics>,
    (rules, history): (Res<Rules>, Res<LagHistory>),
    content: Res<Content>,
    grid: Res<Grid>,
    mut state: ResMut<MatchState>,
    mut rng: ResMut<SimRng>,
    mut ids: ResMut<NetIds>,
    mut commands: Commands,
    mut players: Query<
        (
            Entity,
            &mut Player,
            &Transform,
            &PlayerInput,
            &mut Arsenal,
            &mut Health,
            Option<&ViewTime>,
            Option<&crate::player::Mover>,
            Option<&crate::net::Remote>,
        ),
    >,
    solids: crate::around::Solids<(crate::combat::Barriers, Without<OreNode>)>,
    mut ores: Query<(&Transform, &mut OreNode)>,
    (
        mut hits,
        mut traces,
        mut noises,
        mut aircraft,
    ): (
        MessageWriter<Hit>,
        MessageWriter<crate::breakables::Trace>,
        ResMut<crate::bots::Noises>,
        Query<(Entity, &Transform, &mut crate::killstreak::Aircraft), Without<Player>>,
    ),
    (mut fx, mut ignite): (MessageWriter<FxEvent>, MessageWriter<crate::fire::Ignition>),
    mut ore_carry: Local<[f32; 3]>,
)
```

```rust
pub fn can_reload(def: &WeaponDef, stats: &Resolved, weapon: &WeaponState) -> bool
```

```rust
pub fn top_up(arsenal: &mut Arsenal, defs: &[WeaponDef])
```

Fills every owned weapon's reserve back to at least its starting amount.

```rust
pub fn grant_weapon(arsenal: &mut Arsenal, defs: &[WeaponDef], index: usize)
```

Gives a player a weapon with its default parts, a full magazine and its starting reserve.


## `oz_sim::zombies`

Horde: round-based co-op survival against husks - scrap robots that gather out in the
dark and claw their way in through the barricaded windows (the only way in).

The squad (humans, plus bots for any empty seats) starts in one zone of a horde map
(`worldgen::HordeLayout`) with a pistol and 500 points. Points come from hits and kills
(more for headshots and melee) and from boarding windows back up, and buy everything:
guns chalked on the walls (and ammo for them), doors and rubble into the rest of the map,
perks from machines once the power is on, a gamble at the salvage crate, a trip through
the reforge for a much better gun, and arc grates that fry husks for a while.

The power is off at the start: someone has to crank the generator back to life (hold Use
on it for a few seconds) before the perk machines, the reforge and the grates work. Relay
beacons are dotted round each map: switch every one of them on for a bonus.

Rounds escalate: more husks, tougher ones, faster ones, brutes every fifth round, volt husks
that burst when scrapped from the sixth, and husks that lose their legs keep coming on
their hands. The last few of a round break into a run. Kills now and then (and surely,
every so many) drop power-ups. A player who
goes down crawls with a pistol until a teammate holds Use on them, or bleeds out and sits
out the round. When everyone is down at once, the run is over.

Everything the clients need to draw it travels in [`MatchState::horde`]; the husks are
ordinary replicated `Enemy` entities whose kind picks the model.

```rust
pub const HORDE_MODS: [ModKind; 9];
```

The mods the mod bench sells (repair and scavenger belong to the other game).

```rust
pub fn mod_price(level: u8) -> u32
```

Points for the next level of a mod already at `level` (0: fitting it).

```rust
pub const BOSS_EVERY: u16 = 10;
```

Every this many rounds, the juggernaut comes.

```rust
pub const SLAM_RADIUS: f32 = 4.5;
```

The juggernaut's slam: how far it reaches, what it does at the middle, and how often.

```rust
pub const SLAM_DAMAGE: f32 = 55.0;
```

```rust
pub const BOSS_BONUS: u32 = 1500;
```

What every survivor earns when a juggernaut falls.

```rust
pub const SPECIAL_ROUND: u16 = 8;
```

The first round a special round can be.

```rust
pub const RITUAL_SECONDS: f32 = 45.0;
```

How long the ritual takes with someone at the altar, and how near they must stand.

```rust
pub const RITUAL_RADIUS: f32 = 5.0;
```

```rust
pub const BLESSING_POINTS: u32 = 5000;
```

What the blessing pays each survivor.

```rust
pub const LEAPER_ROUND: u16 = 3;
```

The round each special husk first turns up.

```rust
pub const SPITTER_ROUND: u16 = 4;
```

```rust
pub const SHRIEKER_ROUND: u16 = 7;
```

```rust
pub const ACID_RADIUS: f32 = 1.8;
```

A spitter's glob: how far its splash reaches, and what it does.

```rust
pub const ACID_DAMAGE: f32 = 26.0;
```

```rust
pub const SHRIEK_RADIUS: f32 = 14.0;
```

A shriek: how far it carries, and how long the frenzy lasts.

```rust
pub const FRENZY_SECONDS: f32 = 6.0;
```

```rust
pub const POUNCE_RANGE: (f32, f32) = (3.0, 8.5);
```

A leaper's pounce: from how far, and its claws on landing.

```rust
pub const VOLT_RADIUS: f32 = 3.2;
```

A volt husk's burst: reach, and what it does to robots and to other husks.

```rust
pub const VOLT_PLAYER_DAMAGE: f32 = 45.0;
```

```rust
pub const VOLT_HUSK_DAMAGE: f32 = 900.0;
```

```rust
pub const START_POINTS: u32 = 500;
```

```rust
pub const CRATE_PRICE: u32 = 950;
```

```rust
pub const SALE_PRICE: u32 = 10;
```

The crate's price while a clearance runs.

```rust
pub const FORGE_PRICE: u32 = 5000;
```

```rust
pub const UPGRADED_AMMO: u32 = 2500;
```

```rust
pub const PLANKS: u8 = 6;
```

```rust
pub const CRANK_SECONDS: f32 = 5.0;
```

Seconds of holding Use on the generator to bring the power back.

```rust
pub const TRAP_PRICE: u32 = 1000;
```

Arc grates: price, how long one runs, how long it then needs to cool down, and what it
does to a husk standing on it (per second).

```rust
pub const TRAP_SECONDS: f32 = 25.0;
```

```rust
pub const TRAP_COOLDOWN: f32 = 45.0;
```

```rust
pub const TRAP_DPS: f32 = 2500.0;
```

```rust
pub const RELAY_POINTS: u32 = 250;
```

Relay beacons: points for switching one on, and for everyone once all of them are.

```rust
pub const RELAY_BONUS: u32 = 1500;
```

```rust
pub const BLEED: f32 = 30.0;
```

Seconds a downed robot lasts without help.

```rust
pub const READY_COUNTDOWN: f32 = 2.0;
```

```rust
pub const MOVES: u8 = 255;
```

Crate roll result meaning "it moves".

```rust
pub const NOBODY: u8 = 255;
```

```rust
pub struct Survivor {
    pub id: u8,
    pub points: u32,
    pub kills: u16,
    pub headshots: u16,
    pub downs: u16,
    pub revives: u16,
    /// Bitmask of [`perk`] ids.
    pub perks: u8,
    pub down: bool,
    /// Seconds of bleeding left while down.
    pub bleed: f32,
    /// Revive progress, 0..1, and who is doing it.
    pub revive: f32,
    pub reviver: u8,
    /// Bled out: back next round.
    pub out: bool,
    /// Patch-up alone: seconds until the robot gets itself up.
    pub self_revive: f32,
    pub self_revives: u8,
    /// Weapon in hand when it went down, and whether the pistol it was given is borrowed.
    pub held: u8,
    pub borrowed: bool,
    /// The gun the spare socket holds (lost with the perk).
    pub third: Option<u8>,
    /// Points from boarding windows this round (capped).
    pub repaired: u32,
    /// Ready to finish preparing and start the next wave.
    pub ready: bool,
    /// Limbs shot off husks, for the run's summary.
    pub limbs: u16,
    /// Blessed by the map's ritual: room for one more perk.
    pub blessed: bool,
}
```

One player's run: points, stats, perks and whether they are down.

* `pub fn new(id: u8) -> Self`
* `pub fn has(&self, perk: u8) -> bool`
* `pub fn perk_room(&self) -> u32` - How many perks this survivor has room for.

```rust
pub struct Drop {
    pub kind: u8,
    pub at: Vec3,
    pub ttl: f32,
}
```

A power-up lying where a husk fell.

```rust
pub struct WaveSummary {
    pub number: u16,
    pub husks: u16,
    pub seconds: u32,
}
```

```rust
pub struct HordeState {
    pub round: u16,
    /// Seconds until the next round (between rounds); 0 while one is on.
    pub rest: f32,
    /// Husks still to come this round plus those standing.
    pub left: u16,
    pub survivors: Vec<Survivor>,
    /// Bitmask of opened doors.
    pub doors: u64,
    /// Boards left on each window.
    pub planks: Vec<u8>,
    pub power: bool,
    pub crate_at: u8,
    pub crate_phase: u8,
    pub crate_timer: f32,
    pub crate_weapon: u8,
    pub crate_for: u8,
    pub forge_phase: u8,
    pub forge_timer: f32,
    /// The upgraded weapon being made (catalog index).
    pub forge_weapon: u8,
    pub forge_for: u8,
    pub drops: Vec<Drop>,
    /// Seconds of double points and of one-hit kills left.
    pub double: f32,
    pub insta: f32,
    /// Seconds of the crate on clearance left.
    pub sale: f32,
    pub kills: u32,
    /// How far the generator has been cranked (0..1) while the power is still off.
    pub charge: f32,
    /// Per arc grate: seconds of running left (> 0), of cooling down (< 0), or ready (0).
    pub traps: Vec<f32>,
    /// Bitmask of relay beacons switched on.
    pub relays: u8,
    /// Bitmask of the wonder weapon's parts picked up.
    pub parts: u8,
    /// Bitmask of the map's hidden curios shot so far.
    pub curios: u8,
    pub cleared: Option<WaveSummary>,
    /// This round's twist (see [`special`]).
    pub special: u8,
    /// Where the map's quest stands (see [`quest`]), and the ritual's progress (0..1).
    pub quest: u8,
    pub ritual: f32,
    /// The juggernauts' health left, together (0..1), while any is up; 0 otherwise.
    pub boss: f32,
    /// Juggernauts scrapped this run.
    pub bosses: u16,
}
```

The replicated horde state (part of [`MatchState`]).

* `pub fn survivor(&self, id: u8) -> Option<&Survivor>`
* `pub fn survivor_mut(&mut self, id: u8) -> Option<&mut Survivor>`
* `pub fn is_down(&self, id: u8) -> bool`
* `pub fn door_open(&self, index: usize) -> bool`
* `pub fn relay_on(&self, index: usize) -> bool`
* `pub fn trap(&self, index: usize) -> (bool, f32)` - An arc grate's state: (running, seconds left of running or cooling).
* `pub fn crate_price(&self) -> u32` - What the salvage crate costs right now.
* `pub fn earn(&mut self, id: u8, base: u32)` - Points, doubled while the power-up lasts.

```rust
pub fn horde(rules: Option<Res<Rules>>) -> bool
```

Run condition: a horde match is on.

```rust
pub fn upgraded(catalog: &Catalog, weapon: usize) -> Option<usize>
```

The upgraded twin of a base weapon (catalogs for this mode hold the base guns, then their
reforged versions in the same order).

```rust
pub fn is_upgraded(catalog: &Catalog, weapon: usize) -> bool
```

```rust
pub fn base_of(catalog: &Catalog, weapon: usize) -> usize
```

The base gun of a weapon (itself if it is not upgraded).

```rust
pub fn round_size(round: u16, players: usize) -> u32
```

How many husks a round sends, for `players` in the squad.

```rust
pub fn husk_health(round: u16) -> f32
```

A husk's health in a round.

```rust
pub enum Phase2 {
    /// Walking up to a window from outside.
    Approach { window: u8 },
    /// Tearing boards off a window.
    Tear { window: u8 },
    /// Climbing in through a window.
    Climb { window: u8, t: f32 },
    /// Inside: after the nearest robot.
    Hunt,
}
```

What a husk is doing.

```rust
pub const SWIPE_IMPACT: f32 = 0.6;
```

The fraction of the swipe animation where the claws hit.

```rust
pub struct Husk {
    pub phase: Phase2,
    pub speed: f32,
    pub crawl: bool,
    /// Seconds of frenzy left (a shrieker's scream): faster, and swinging sooner.
    pub frenzy: f32,
    /// Seconds reeling, blinded by a flash.
    pub daze: f32,
    pub idle: f32,
    // and private fields
}
```

A husk's brain (authority only; clients see an `Enemy`).

```rust
pub const HUSK_LUNGE: f32 = 7.0;
```

Seconds a husk may get nowhere before it is helped: with a robot close by, it goes over
whatever is between them; far off, it comes in again elsewhere. So no husk is ever stuck for
good (a round always ends), and no corner of a map is out of their reach.

```rust
pub const HUSK_GIVE_UP: f32 = 13.0;
```

```rust
pub const HUSK_WAIT: f32 = 50.0;
```

The same for one outside, tearing at a window (others may be ahead of it).

```rust
pub const HUSK_CLIMB: f32 = 1.5;
```

Highest thing a husk hauls itself up onto, above its feet (a little more than a robot
can vault, so wherever a robot can climb, a husk can follow).

```rust
pub const HUSK_STEP: f32 = 0.65;
```

Tallest step a husk walks straight up, the same as the nav grid's (so every path it plans,
it can walk).

```rust
pub struct HordeBot { /* private fields */ }
```

A bot squadmate's brain (alongside the engine's `Bot`, whose inputs it overrides).

```rust
pub struct DoorBlock(pub usize);
```

Where a closed door stands (on every machine), and the boards on a window.

```rust
pub struct WindowBlock(pub usize);
```

```rust
pub struct HordeNav {
    pub nav: Nav,
    pub doors: u64,
    // and private fields
}
```

The husks' navigation grid, rebuilt as doors open (authority).

* `pub fn build(map: &GameMap, layout: &HordeLayout, doors: u64) -> Self`
* `pub fn path(&mut self, from: Vec3, to: Vec3) -> Option<Vec<Vec3>>`
* `pub fn hunt(&mut self, from: Vec3, to: Vec3) -> Option<Vec<Vec3>>` - A husk's path: right to its robot, or when its robot is up on something nothing walks onto, to the floor beside it, close enough to climb up or claw.

```rust
pub fn special_counts(round: u16, size: u32) -> [(u16, u32); 3]
```

The special husks a round sends, by kind: none before each one's first round, then a
growing share of the round.

```rust
pub struct Horde { /* private fields */ }
```

Authority bookkeeping that never leaves the host.

* `pub fn hold(&mut self, id: u8)` - A bot holding Use (bots have no keyboard).

```rust
pub struct HordePlugin;
```

```rust
pub fn body_spheres(enemy: &Enemy, transform: &Transform) -> [(Vec3, f32); 3]
```

A husk's hit spheres: legs, chest, head (centre, radius), following what its body is
doing (the client draws it the same way): crouched to pounce, hopping on one leg, or
down on its hands.

```rust
pub enum Interact {
    WallBuy(usize),
    Door(usize),
    Perk(usize),
    Crate,
    CrateTake,
    Forge,
    ForgeTake,
    /// The gun bench: endless upgrades for the gun in hand.
    Bench,
    /// The mod bench: fit and level up mods on the gun in hand.
    ModBench,
    /// Hold: crank the generator.
    Power,
    /// Switch an arc grate on.
    Trap(usize),
    /// Switch a relay beacon on.
    Relay(usize),
    /// Pick up a part of the wonder weapon.
    Part(usize),
    /// Put the wonder weapon together (or take another), at the altar.
    Wonder,
    /// Start the map's ritual at the altar (once its curios are woken).
    Ritual,
    /// Hold: board a window back up.
    Repair(usize),
    /// Hold: get a downed teammate up.
    Revive(u8),
}
```

Something to use, near a player.

* `pub fn held(self) -> bool`

```rust
pub fn interaction(
    layout: &HordeLayout,
    state: &HordeState,
    me: u8,
    feet: Vec3,
    look: Vec3,
    downed: &[(u8, Vec3)],
) -> Option<Interact>
```

The thing a player at `feet` looking along `look` would use, if any. Shared by the host
(to act on Use) and the client (to show the prompt). `downed`: teammates that are down.

```rust
pub fn describe(
    layout: &HordeLayout,
    state: &HordeState,
    catalog: &Catalog,
    me: u8,
    arsenal: &Arsenal,
    what: Interact,
    names: impl Fn(u8) -> String,
) -> (String, Option<u32>)
```

What the prompt says for an interaction, and its price (if it costs anything).

```rust
pub fn give_weapon(
    catalog: &Catalog,
    survivor: &mut Survivor,
    arsenal: &mut Arsenal,
    weapon: usize,
)
```

Puts a gun in a robot's hands, dropping the one held if its hands are full.

```rust
pub const CURIO_BONUS: u32 = 2000;
```

What every survivor earns for waking a map's curios.

```rust
pub fn curio_lines(map: &str) -> (&'static str, &'static str)
```

What each map whispers as its curios are shot, and what it says when the last one goes.

```rust
pub fn blessing_line(map: &str) -> &'static str
```

What each map says when its ritual is done.

```rust
pub const WONDER_PRICE: u32 = 2500;
```

What building the wonder weapon costs (once every part is found).

```rust
pub const PART_NAMES: [&str; 3] = ["THE CORE", "THE FOCUS", "THE GRIP"];
```

What the three parts of every wonder weapon are called.

```rust
pub fn owns_wonder(catalog: &Catalog, arsenal: &Arsenal) -> bool
```

Whether a robot already carries the map's wonder weapon (or its reforged twin).

```rust
pub const VOLT_ROUND: u16 = 6;
```

The first round volt husks come in.

```rust
pub fn volt_count(round: u16, size: u32) -> u32
```

How many of a round's husks are volt husks: none before [`VOLT_ROUND`], then a growing
share (a fifth at most).

```rust
pub fn pick_spawn(
    layout: &HordeLayout,
    state: &HordeState,
    targets: &[Vec3],
    rng: &mut SimRng,
) -> Option<(Phase2, Vec3)>
```

Where the next husk comes from: out in the open beyond a window of an open zone (never
inside; every husk has to tear its way in), favouring windows near the squad.

```rust
pub const FLASH_DAZE: f32 = 12.0;
```

Seconds a husk right beside a flashbang stays dazed (heavies half that, the boss a quarter).

```rust
pub fn drop_every(round: u16) -> u32
```

Kills between sure power-ups: often early on, less so as the rounds swell.


## `oz_sim::zombies::perk`

Perks: ids, names and prices. The effects live in [`perk_effects`] and around the module.

```rust
pub const COUNT: usize = 7;
```

```rust
pub const NAMES: [&str; COUNT];
```

```rust
pub const BLURBS: [&str; COUNT];
```

```rust
pub const PRICES: [u32; COUNT] = [2500, 3000, 2000, 1500, 2000, 4000, 2500];
```

```rust
pub const SHORT: [&str; COUNT] = ["IH", "QF", "HT", "PU", "FF", "SS", "SM"];
```

Two-letter badges for the HUD.

```rust
pub const COLORS: [Paint; COUNT];
```

```rust
pub const MAX: u32 = 4;
```

Most perks one robot can hold.


## `oz_sim::zombies::act`

`PlayerCommand::Mode` codes the horde director understands.

```rust
pub const USE: u8 = 40;
```

Use whatever you are at: buy, open, take, switch on.

```rust
pub const HOLD: u8 = 41;
```

Use is held (sent a few times a second): revive, rebuild boards.

```rust
pub const GIVE_UP: u8 = 42;
```

Downed survivor ends their current life.

```rust
pub const READY: u8 = 43;
```

Toggle readiness for the next wave.


## `oz_sim::zombies::kind`

Catalog enemy indices the horde mode expects.

```rust
pub const HUSK: u16 = 0;
```

```rust
pub const BRUTE: u16 = 1;
```

```rust
pub const CRAWLER: u16 = 2;
```

```rust
pub const VOLT: u16 = 3;
```

Overcharged: sprints, and bursts when scrapped (hurting robots and husks close by).

```rust
pub const LEAPER: u16 = 4;
```

Lanky and quick: climbs anything, and pounces from a few metres out.

```rust
pub const SPITTER: u16 = 5;
```

Hangs back and lobs globs of burning acid.

```rust
pub const SHRIEKER: u16 = 6;
```

Its scream whips every husk near it into a frenzy.

```rust
pub const JUGGERNAUT: u16 = 7;
```

The boss every tenth round: a hulking armoured husk with a screen for a weak point,
that slams the floor when robots crowd it.

```rust
pub const COUNT: u16 = 8;
```

How many kinds the horde mode knows.

```rust
pub const NAMES: [&str; COUNT as usize];
```

Names for the HUD.

```rust
pub fn heavy(kind: u16) -> bool
```

The big, heavy kinds: no stagger, hard to shove, slow to swing.


## `oz_sim::zombies::special`

Special rounds: now and then from round 8, a round with a twist (never two in a row,
never on a brute or boss round).

```rust
pub const NONE: u8 = 0;
```

```rust
pub const BLACKOUT: u8 = 1;
```

The lights fail: darker than ever.

```rust
pub const SWARM: u8 = 2;
```

Half as many again, all leapers and crawlers, frailer.

```rust
pub const VOLTAGE: u8 = 3;
```

Every husk is a volt husk.

```rust
pub const FRENZY: u8 = 4;
```

They come in already frenzied.

```rust
pub const COUNT: u8 = 5;
```

```rust
pub const NAMES: [&str; COUNT as usize] = ["", "BLACKOUT", "SWARM", "VOLTAGE", "FRENZY"];
```

```rust
pub const BLURBS: [&str; COUNT as usize];
```


## `oz_sim::zombies::quest`

The map's quest, after its curios are woken: a ritual at the altar, held against the
horde, that blesses the squad.

```rust
pub const CURIOS: u8 = 0;
```

Curios still sleeping.

```rust
pub const ALTAR: u8 = 1;
```

Curios woken: the altar waits for someone to start the ritual.

```rust
pub const RITUAL: u8 = 2;
```

The ritual is running: stand by the altar until it fills.

```rust
pub const DONE: u8 = 3;
```

Blessed.


## `oz_sim::zombies::drop`

Power-ups husks drop.

```rust
pub const AMMO: u8 = 0;
```

```rust
pub const DOUBLE: u8 = 1;
```

```rust
pub const INSTA: u8 = 2;
```

```rust
pub const NUKE: u8 = 3;
```

```rust
pub const LOCKDOWN: u8 = 4;
```

Every window boarded up again, and points for the trouble.

```rust
pub const HAUL: u8 = 5;
```

Points for everyone.

```rust
pub const CLEARANCE: u8 = 6;
```

The salvage crate for next to nothing, for a while.

```rust
pub const FLASH: u8 = 7;
```

Flashbangs instead of frags, for the rest of the round: husks caught facing one reel about dazed.

```rust
pub const COUNT: u8 = 8;
```

```rust
pub const NAMES: [&str; COUNT as usize];
```

```rust
pub const BLURBS: [&str; COUNT as usize];
```

What each does, for the pickup notice.

```rust
pub const WEIGHTS: [u32; COUNT as usize] = [4, 3, 2, 2, 2, 2, 1, 3];
```

How often each turns up (relative).


## `oz_sim::zombies::crate_phase`

Crate phases.

```rust
pub const IDLE: u8 = 0;
```

```rust
pub const ROLLING: u8 = 1;
```

```rust
pub const OFFER: u8 = 2;
```

```rust
pub const LEAVING: u8 = 3;
```


## `oz_sim::zombies::forge_phase`

Reforge phases.

```rust
pub const IDLE: u8 = 0;
```

```rust
pub const WORKING: u8 = 1;
```

```rust
pub const OFFER: u8 = 2;
```


## `oz_sim::prelude`

