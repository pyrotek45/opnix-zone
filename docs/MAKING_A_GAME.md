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

## 8. Tips for building things

What saves the next one time. Add yours, and correct what turns out wrong.

**The order of work**
- **Play it ugly first.** One room, one foe, one thing to do, gray boxes, but with the real controls, the way out and
  the restart. If it is no fun like that, no lamp will make it so.
- **One of everything before ten of anything.** One foe with its sound, light, hitbox, death and test shows what the
  other nine need. Then make a table of them, and let tests walk the table (`Thing::ALL`).
- **Finish what you begin.** Half a feature that can be reached from the menu is a fault. Leave it out or leave it off.
- **Look at the old way first**: search for the word, look into the `docs/api` page of the crate. Most of it is there.
- Commit when it works, before you make it better. Then there is something to go back to.

**Models and places**
- One unit is one metre. A person is about 1.8, a door 2.1 high and 0.9 wide, a table 0.75, a stair 0.2; look up how high a step your game's body can take.
- Build from the ground up with the origin where it stands or turns (feet, hinge, grip), not in the middle: then it
  neither floats nor has to be corrected wherever it is used.
- **Drawn and hit come from the same numbers.** Take the hitbox from the model's own parts, never from a second list
  beside it: that is right until somebody moves an arm.
- Let parts go 1 to 2 cm into each other at joints. Ending exactly at each other's edge gives gaps, in the same plane flicker.
- Give walls a thickness. One single sheet is not there from behind; `cull_mode: None` is for leaves, cloth and flags. If one sees into a body, look at the order of the corners before anything else.
- What is see-through is sorted by its middle: large glass before large glass comes out in the wrong order. Keep it
  small, or cut holes with `AlphaMode::Mask`, which has no order.
- Break up what repeats, with size, turn and color from the place's own number (`oz_core::noise`), never from a clock.

**Light**
- First the one light that tells the story of the place, then the dark, then as few others as will do. If it needs
  more than about four in one view, the first is wrong.
- Make the lamp and its light in one function. Then none is left when the lamp is shot.
- If something cannot be seen, change what is **behind** it before you make it glow.

**Screens**
- Write down what the screen is for in one sentence. Then the words, then the boxes round them.
- All gaps from one constant, all sizes from three. What is placed by hand is crooked at the next size of window.
- Make it with the longest text there will ever be, not with "TEST".

**Rules and feel**
- What the rules do and what is drawn are two things: rules at a fixed step, the picture between two steps.
- Everything with a time has a beginning, a middle and an end that are different, and says before it strikes.
- For feel, change in this order: how soon it answers, sound, motion, light, shake. The first two do most of it.
- Every number you turn goes into [TWEAKS.md](TWEAKS.md), with what it was and what it did.

**When it does not work**
- Make it smaller until it works, then add back. Print the state; do not guess twice.
- What is missing in the picture is mostly one of: a shader that failed (`ERROR` in the log), faces the wrong way round,
  a size of 0, behind the camera, in another layer, the same color as what is behind it.
- What works alone and not in the program with all games was left over by the last game: a resource, a thread, a camera.
