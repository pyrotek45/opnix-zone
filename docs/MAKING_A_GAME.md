# Making a game from the parts

What every game must have (controller and mouse, lighting, sound and more) is in
[AGENTS.md](../AGENTS.md). This page is about building a shooter from the shared parts; for any
other kind of game start from `games/slipstone`.

`games/iron_town/src/lib.rs` is the reference: a whole game in one file.

## 1. Describe your content

Return a `Catalog` from a function. Start from the shared kit and change what you need:

```rust
pub fn catalog(_: &Rules) -> Catalog {
    Catalog {
        weapons: oz_core::kit::standard_guns(),
        attachments: standard_attachments(),
        enemies: vec![/* EnemyDef { hp, speed, brain, model, .. } */],
        ..default()
    }
}
```

Models are built in code:

```rust
BlockModel::new()
    .cube(Paint::Steel, [0.0, 0.6, 0.0], [1.0, 0.6, 1.7])
    .pair(Shape::Cube, Paint::Dark, [0.6, 0.3, -0.5], [0.24, 0.6, 0.24], Some(0.0)) // animated legs
    .shard(Paint::Blue, [0.0, 1.2, 0.0], [0.3, 0.3, 0.3]).anim(Anim::Pulse)
```

## 2. Describe your rules

`Rules` picks the map recipe and the engine switches: `pvp`, `team_size`,
`score_limit`, `mining`, `objective_hp`, `day_seconds`, `respawn_seconds`,
starting stock and starter weapons.

## 3. Write a director

A director is a normal Bevy system in `SimSet::Logic`. It reads and writes
`MatchState` and calls engine helpers:

* `spawn_enemy(...)` - enemies from your catalog.
* `oz_sim::bots::spawn_bot(...)` - AI players that use the normal controller.
* `FxEvent::notice(...)`, `FxEvent::Sound { .. }` - feedback on every machine.
* `PlayerCommand::Mode(n)` - your own buttons (declare them in `Catalog::mode_actions`).

## 4. Register and run

```rust
app.insert_resource(Modes(vec![ModeDef { name: "MY MODE", blurb: "...", playable: true, rules, catalog }]))
   .add_systems(Update, my_director.in_set(SimSet::Logic));
```

```rust
App::new()
    .add_plugins((ClientPlugin { title: "MY GAME".into() }, SimPlugin, MyGamePlugin))
    .add_systems(Startup, launch_from_args)
    .run();
```

Menus, hosting, joining, HUD, stations, loadouts, bots and audio all work without further code.
For screens of your own read [`UI_UX.md`](UI_UX.md) first.

Put this in a `pub fn run()` in the library (`client.rs`), with a `main.rs` that only calls it.

A game without `ClientPlugin` starts from `oz_shell::frame::plugins(oz_shell::window("Title"), default())`
and `oz_shell::ShellPlugin` instead of `DefaultPlugins`, leaves with `oz_shell::Leave::Home`, and
takes name, volume and window from `oz_shell::Shared` (see `slipstone::app` and `slipstone::save`).
With `oz_engine`, `start::EnginePlugin` brings the window and the shell; the rest is the same (see
`hush::client`, whose `cover` holds what it shows of itself on the shelf).

## 5. Put it on the shelf

Add the crate to `games/opnix_zone/Cargo.toml` and an entry to `GAMES` in
`games/opnix_zone/src/games.rs`: its name, a line about it, its color, its `run`, its server if
it has one, the sound of picking it, and a function that builds a little scene from its own
models. The menu, the command line and the way back follow from that. Name it in the
`packaging/` scripts and `.github/workflows/release.yml` too, for its own download. A test in
`games/opnix_zone` fails when a folder in `games/` is missing in one of these. The program with all
games is built from the latest of each: see `packaging/latest.sh`.

## 6. Test it headlessly

Copy `games/iron_town/tests/versus.rs`: `MinimalPlugins + StatesPlugin + SimPlugin + YourPlugin`,
a fixed timestep, and assertions on `MatchState`.

Then go through the list in [LESSONS.md](LESSONS.md), and add to it what you learned.

## 7. Bevy comes from one place

Take Bevy with `bevy.workspace = true` (or `{ workspace = true, features = [...] }`), never with a
version of your own. The version stands once, in the `Cargo.toml` at the top, so a new Bevy reaches
every game and every shared crate in one go: change it there, run `cargo test --workspace`, and
start each game once. Bevy does change things without a compile error, so look before trusting it:
compare pictures of the menus and of play from before and after. (UI nodes, for one, moved from
`Transform` to `UiTransform`: a query for the old one still compiles and finds nothing.) Read the log too: shaders (`*.wesl`) are
only compiled when a match is on screen, and a broken one shows up there as an `ERROR`.
`glam` in the same file must be the version Bevy uses.
