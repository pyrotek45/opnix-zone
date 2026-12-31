# Architecture

```
crates/
  oz_core     pure Rust, no Bevy   data + algorithms: worldgen, collision, block models, modular arsenal, content, synth
  oz_net      pure Rust, no Bevy   host/client message transport (framed TCP)
  oz_rack     pure Rust, no Bevy   modular synthesizer: modules, their panels, and the engine that plays them
  oz_input    Bevy input           controllers, keys and mouse as named actions, prompts for each
  oz_sound    pure Rust, no Bevy   instruments, songs, sound effects, the mixer
  oz_engine   Bevy                 the picture, creatures, words on the screen, sound out loud, tools for testing
  oz_shell    Bevy window          one window, loading screen, typeface and player settings for every game
  oz_sim      Bevy ECS, headless   the authoritative simulation + replication
  oz_brick    rapier3d, no Bevy    machines made of brick parts: catalog, building, physics, levels, autopilots that prove them
  oz_client   Bevy render/UI       everything seen, heard and touched
  oz_arcade   on oz_net + oz_core  the shell small games share: rooms, menus, settings, drawing by asking, songs, scripts
gos-engine/    the game engine to make games with instead of Rust (docs/GOS_ENGINE.md)
  core         `gos_core`, rapier3d + Luau, no Bevy: projects, nodes, scripts, the stage they run on, co-op, the manual
  editor       `gos-engine`, on oz_arcade: the program to make such games with, and to play them
games/
  iron_town    content + deathmatch director
  slipstone    a marble racing game of its own on oz_core, oz_net, oz_input, oz_shell and oz_arcade
  nightpatch   a shared music studio on oz_rack (its synthesizer), oz_core, oz_net, oz_input and oz_shell
  reflex, ledge, starbreak, ripcord   each: rules without a screen, a round that ties them to a room, a scene, a board, sounds
  faultline    real-time strategy on oz_arcade: an exact simulation run alike on every machine, bots, a map maker
  hush         a first-person co-op roguelike on oz_core, oz_sound, oz_input, oz_net, oz_shell and oz_engine
  coldstart    an endless co-op survival RPG on oz_core, oz_sound, oz_input, oz_net, oz_shell and oz_engine
  gapworks     build a machine and drive it over the gap, on oz_brick, oz_net, oz_input and oz_shell
  opnix_zone   every game in one program, and the shelf to pick them from
tools/
  sluice       rooms for sharing files; on the shelf like a game (its README says how it works)
vendor/
  bevy_winit   Bevy's own, plus handing the window from one app to the next
```

Dependencies only point upward in that list. [`AGENTS.md`](../AGENTS.md) says where new code goes, and
[`docs/api`](api/README.md) what each crate offers. The rest of this page is about the shooter half.

## One program for all games

`opnix_zone` links every game as a library and shows them all in **one window that never
closes**. `oz_shell` is what they share:

* **The window** (`frame`). When an app ends, the next one takes over its window and the event
  loop. Bevy cannot do that, so `vendor/bevy_winit` is Bevy's own crate with a small addition
  (its README says what and why).
* **The curtain** (`curtain`). Games never write `AppExit`; they write `oz_shell::Leave::Home`.
  The picture and the sound fade, a loading screen names where it goes, and it opens once the
  shaders there are ready. Nothing can be pressed meanwhile.
* **What is about the player** (`shared`): name, volume, fullscreen and vsync are one file,
  `shared.txt`. Each game lays it over its own settings on loading and puts it back on saving.
* **What draws** (`draw`, `card`): the card is chosen here for every game. One from before Vulkan is
  spoken to in OpenGL, without the glow round lamps, where before the processor drew it all.
  `card::Card::of` says what kind it is, for a game to begin with the right settings;
  a picture of many layers takes `card::layers` of them.
* A game on `oz_engine` has all of this from `start::EnginePlugin`; it only has to leave with
  `Leave::Home`, and to put `oz_input`'s `GatherInput` after `oz_shell::Deaf`.
* `launched()` and `quit_label()`: whether there is a shelf to go back to, and what to call the
  way out.

The program without arguments (`keeper`) starts itself as the one with the window and waits. If
a game crashes, it opens the shelf again, which says what stopped. `games.rs` is the list;
everything else follows from it.

An app that ends in here does not end the process: threads and sockets have to stop when what
owns them is dropped, and a `static` keeps its value for the next time.

## The three rules

1. **The simulation never renders, the client never decides.** `oz_sim` runs
   identically in single-player, on a host, on a dedicated server and in tests.
   `oz_client` only reads simulation state and emits input.
2. **Everything a player changes is a command.** Purchases, upgrades
   and classes are `PlayerCommand`s validated in `oz_sim::orders`. Offline and
   online play share that one code path.
3. **Content is data.** Weapons, enemies, upgrades, perks
   and gear live in a `Catalog` supplied by the game. Engine crates never name
   a specific gun or monster.

## A frame

```
ClientSet::Input    read devices -> Controls -> PlayerInput / CommandEvent, menus
SimSet::Receive     network in (host: inputs, client: snapshots)
  movement          owner-controlled players and bots
SimSet::Orders      authority: validate and apply commands
SimSet::Logic       authority: director, bots, weapons, AI, projectiles
SimSet::Resolve     authority: apply hits, kills, rewards
SimSet::Send        network out (host: snapshots + effects, client: input)
ClientSet::Present  attach/animate visuals, effects, HUD, camera
```

## Networking

Listen-server model: the host owns the simulation and also plays.

* Clients send `PlayerInput` 30 times a second plus their own position
  (movement is owner-authoritative so it always feels instant), and
  `PlayerCommand`s for shared-state changes. Buttons pressed between sends are
  latched into the next one, so a one-frame tap still arrives.
* **The host takes nothing on trust** (`oz_sim::referee`): sticks are clamped, and a
  position is only taken if a body could have got there - no teleports, no running
  faster than possible, no walking through walls, no flying, no areas still closed.
  What cannot be is answered with a `Warp` back to the last honest place. It is
  generous about lag, falls, pads, vehicles and the sea: `games/iron_town/tests/cheats.rs`
  shows it every step of bots in matches on every map, and not one may be turned down.
  A new way to move (a grapple, say) has to be known to `Pace` or `Trail::accepts`.
  Orders are checked where they are carried out (distance, price, alive, host only),
  and nobody can send more than a few a second.
* The host broadcasts quantised snapshots (`EntState`, 17 bytes each),
  stamped with the host clock. Fast entities go in every snapshot; slow ones
  only in periodic full snapshots or when the set changes.
* Clients keep a `ServerClock` and play every remote entity back
  `INTERPOLATION` (0.1 s) behind it from a small sample buffer (`Remote`).
* **Lag compensation** (`oz_sim::lagcomp`): the host records every player's
  true pose each frame. Inputs carry the client's playback time; when a remote
  player fires, `weapons` tests the shot against everyone rewound to that
  time (capped at 0.35 s). Poses include the lean offset. While guests are
  connected, co-op enemies' hit spheres are recorded too and rewound the
  same way.
* **Prediction** (`oz_client::predict`): on a client, the trigger, fire rate
  and bursts run locally so your shots, recoil and ammo count are instant. The
  host's shot counter confirms them; the host's echo of your own shots is
  dropped. Rockets and thrown gear spawn a local `Ghost` projectile; the
  host's replicated copy (tagged with its owner) stays hidden for you.
* **Reconnecting**: `C2S::Hello` carries a per-install token. The host keeps a
  departed player's seat (id, team, score, class, arsenal) for ten minutes and
  restores it on a hello with the same token, kicking any stale connection
  that still holds it. Clients record a `LostHost` when the host vanishes and
  `oz_client::reconnect` retries it.
* One-shot effects travel as `FxEvent` batches, so every machine replays the
  same tracers, explosions and sounds.
* Snapshots, private state and pings use the latest-only lane; everything
  else is reliable.
* Pings run once a second; silent connections are dropped (6 s on a client,
  10 s on the host).
* `oz_net::lan` adds LAN discovery (UDP broadcast on 27651) and UPnP port
  forwarding on a background thread.
* The map is never sent: host and clients generate it from the same `WorldRecipe`.

`oz_net` hides the wire: one UDP socket per side with a reliable ordered lane
(segments, cumulative + selective acks, RTT-based resends) and a latest-only
lane (fragmented, never resent, stale messages dropped). Players find
each other under a join code through `oz_net::dht`, the BitTorrent DHT, which
nobody runs; it also reports the socket's internet address. Nothing there is done only once: nodes
leave and packets get lost, so an address is left again until a node confirms it, and a friend who
stays listed is handed out again (they may be on their second try).
Beside the address lies a sealed, signed note (BEP 44) with every other address of that side: at home, IPv6, a port
that was opened. `tools/nat_test.sh` tries it with routers in between.
What went wrong before is in [LESSONS.md](LESSONS.md#playing-together). When only one side has a router that changes ports, `Wire::search_wide`
opens many sockets and knocks at many ports until the two meet.
In one house `oz_net::house` finds the other side without any of that, and `oz_net::doorway`
watches the ways in for whoever holds the socket (Sluice does, QUIC and all). It asks the DHT's IPv6 half too, and its `reach` says
whether friends elsewhere would really find us. Beside the DHT, `oz_net::rendezvous`
(encrypted posts on public message boards) and `oz_net::stun` (which address do we have?) are a
second way that is quicker and covers networks that block it; either way alone is enough.
`OPNIX_BOARD` and `OPNIX_STUN` name others, or `none`. `Host::punch` then opens
the host's router toward the joiner. New games should use `oz_net::meet`:
`Lobby::open` and `Attempt::join` do all of this behind one `poll` each, and
`Lobby::invite` gives an address to paste that looks nothing up anywhere.
Gameplay code never sees any of it.

## Collision and movement

`oz_core::collide::StaticWorld` holds every wall, floor, stair step, crate and
prop as an axis-aligned box in a 4 m grid. It answers three questions: is a
body blocked here, what floor is under this point (so stairs and upper
storeys work), and where does this ray first hit (bullets, line of sight,
grenades).

The battlefields are islands. `worldgen/battlefield/shore.rs` turns a list of circles (`COAST`
in `battlefield.rs` and `coast.rs`) into a ragged coastline and lets the ground fall away to the
sea there. Move or add circles to change the outline; the test `the_big_maps_are_islands` says
if a road, base or trench ends up in the surf. `World::ashore` and `afloat` in `oz_sim`'s
`player.rs` carry swimmers back.

The sky and the sea are one shader, `oz_client/src/sky.wesl`, fed by `sky.rs`: clouds are cut
through in slices at a height of their own, so they hold up from an aircraft, and sea and sky
end in the same haze.

The great battlefields, the wild maps and Extraction's open country are each a `Design` under
`worldgen/battlefield/theatre` - a coast, hills, roads, places (`Kind`) and what grows - which
`build.rs` and `settle.rs` turn into a world. Buildings that stand at an angle are built square on
a plot of their own and turned as they are set down (`turn.rs`). What lies on the ground is
`cover.rs`. `World::undergrowth` answers what grows underfoot in a square, the same every time, so
the client grows it round the camera and keeps none of it; `yards.rs` does so for towns and
horde maps, and plants the thickets there.

Buildings come from `worldgen` as a list of `Block`s - walls cut around doors
and windows, floor slabs with stairwells, stairs, railings, furniture, roofs
and decorative trims. The same list drives rendering and collision.

## Bots

`oz_sim::nav` builds a layered half-metre grid from the map and collision at
match start: each column holds one node per surface you can stand on (the
ground, every stair step, upper floors, roofs), and neighbours connect when
the height change is walkable, so stairs join floors. A* runs over the nodes
and the result is smoothed into straight legs that never jump floors. Bots
(`oz_sim::bots`) only ever write `PlayerInput`, exactly like a human: they
travel by path, engage at ranges that suit their weapon, crouch or go prone
for long shots, peek out from cover when an enemy is only visible that way,
are stunned by flashbangs and blind behind smoke, and have reaction time and
aim error scaled by difficulty.
Searches are limited per frame so a full lobby never spikes.

## Cover and killstreaks

`oz_client::cover` is purely client-side: it finds a wall face with a few
rays, walks the player into it, then shapes the local `PlayerInput` -
movement along the wall, crouching behind low cover, and the peek offset
(`lean`) when aiming at an edge. The simulation already replicates stance and
lean and uses them for hitboxes and lag compensation, so cover needed no
network changes. The view pulls back over the shoulder while in cover.

`oz_sim::killstreak` counts kills per life, grants rewards at 3 / 5 / 7 and
runs them on the authority: a team UAV timer in `MatchState` (radar reads
it), airstrike entities that drop bombs after a delay, and drones that
replicate as projectiles and fire through the normal damage path.

## Versus

`oz_sim::versus` is switched on by `Rules::pvp`. It runs the lobby (ready,
start countdown, switch team, team size), keeps teams full with bots,
counts kills toward the score limit, and returns everyone to the lobby for a
rematch. `MatchState::roster` carries names, teams, ready flags and K/D to
every machine; it feeds the lobby, the scoreboard and remote players' names.

## Custom games

`oz_sim::custom` is one list, `OPTIONS`: each rule's name, help, values, default and the
games it belongs to. A `Variant` is a game and a value for each rule; `Law` is that turned
into numbers. The rules editor (`oz_client::custom_ui`), the saved files, the network and
the systems all read the list, so **a new rule is one entry there and one place that uses
it**. `custom::play` runs the games and `custom::pads` what a map's pads do.

`Rules::custom` carries the variant to every machine. `MatchState::custom` is what the game
is doing: marks (flags, hill, core, gates), points, rounds, lives, boosts. The client draws
it from there (`custom_hud`); nothing about a game is worked out twice. In games without
sides every player gets a team of their own from `custom::SOLO` up: never index an array
of two with a team, use `lobby::side_color` and `avatar::look_of`.

## Forge

A `ForgeMap` (`oz_core::forge`) is a base world (a recipe) and a list of small objects: a prop
from the catalogue (`forge/props.rs`), a place, a turn and settings. **A new prop is one entry
in the catalogue**: its model, solids, price and shelf; the menu and the files find it. Props
are saved by name, so the catalogue can be put in another order.

`Rules::forge` holds the map, and every machine builds the same world from it. While building
(`Rules::forging`) `oz_sim::forge::Forged` holds the live map: a `ForgeOrder` from a builder is
checked by the host (budget, bounds), applied, kept for undo, and sent on; only the objects
that changed are sent. The builder is a player in the form `form::WARDEN`, which flies and
cannot be hurt. Building never pauses the clock, or orders would wait.

On the client `forge/mod.rs` is what the hands do, `draw.rs` keeps the world's models in step
with the map, `menus.rs` has the screens and `files.rs` the saved maps and rules. Maps come from
strangers: `ForgeMap::sane` makes any of them safe before it is used.

### Friends and the compass in Battlefield

A friend is a person on your side: an id under `bots::FIRST_BOT_ID`, on your team
(`compass::is_friend` for the client, `war::friends` for the roster). There is no list of
friends; whoever is in the game came through its lobby. `versus::team_with_friends` puts
somebody new where most people are, until that is a `PARTY` of eight; `Dealing::Parties` does the
same when the lobby switches to Battlefield.

`war::deploy::FRIEND + id` is a deployment choice like the others. `war::respawn_at` tries that
friend (`deploy_beside`), then any other, then the open choices from the one nearest to them.

`oz_client::compass` lists `Mark`s, the most important first, and `arrange` gives each its place:
names have two rows and never write over each other, and one without room is left out. Anything
else at the top centre of the screen carries `compass::Below`, and moves down while there is a
compass. `OPNIX_WAR=friends` makes four friends for pictures.

### Vehicles outside Battlefield

`oz_sim::war::parking::Motors` lists where vehicles stand in the match at hand, whatever the
game: the pads of a battlefield, the `Role::Vehicle` props of a forged map, or a few beside each
base when a custom game asks for them (`Opt::Vehicles`). Every system that drives, draws or shoots
vehicles runs while that list has anything in it, not while the mode is Battlefield. What only
Battlefield has (supplies, building works, the board of objectives) asks `rules.battle`.

## A hundred and twenty-eight players

`oz_sim::around` sorts bodies and walls into squares once a tick, so that asking "who is near?"
does not go through everyone; use its `Solids` wherever something asks that for every player.
Bots think in turns and have a budget for finding their way. Snapshots go out less often the
more there are to tell of (`SNAPSHOT_EVERY`, `_BUSY`, `_SWARM`), and vehicles only when they
have changed.

## Sharing games and maps

`oz_sim::share::Creation` is a game's rules, a forged map, or both; it is what a saved game
file holds and what travels between players:

- **Picked by anyone.** `CustomOrder::Bring` puts any lobby on a creation, from whatever mode
  it was on. Guests may use it unless `Rules::host_picks`; every other `CustomOrder` stays the
  host's.
- **Sent.** `ShareOrder::Send` goes to the host, who checks it and hands it on as a `Gift`. The
  host's `Shelf` lives in the connection, so it outlasts a change of map and newcomers get what
  was sent before them.
- **Asked for.** Snapshots leave a picked map's objects out, so a guest only knows its name
  until the match loads; `ShareOrder::Ask` gets all of it.
- **As text.** `Creation::code` packs the file's text into one word for a chat;
  `from_pasted` finds it in a whole message and refuses anything broken or oversized.

Whole maps go over the bulk stream, so play does not stutter behind them. On the client
`share_ui` has the page every list opens with MORE, and the list of what friends sent.

## Players as robots

Every player and bot is drawn as a jointed robot with a CRT head
(`oz_client::avatar`). A `Pose` (speed, stance, look pitch, aiming,
reloading, sprinting, dead) drives a procedural rig: run cycle, crouch,
prone, aiming up and down, reload tilt, falling over, and the face on the
screen. Stance, aim and reload state travel in each snapshot's `flags` byte,
and look pitch in its `pitch` byte, so everyone sees what everyone is doing.

## Assets from code

* **Models** are `BlockModel`s: lists of painted primitives with optional
  animation tags. `oz_client::art` bakes each into at most four meshes.
  Guns are assembled from their frame and fitted parts by `arsenal::assemble`.
  How they are held, aimed, loaded, worked and thrown about is in `oz_core::handling`, for every
  shooter: where the grip, the fore end, the magazine and the bolt of any gun are (`Holds`), where
  each hand is at any moment of a reload or a shot (`works`, `left_hand`, `right_hand`), and what a
  shot does to the gun (`Kick`) and to the aim (`Climb`). The sounds of a reload come at `MAG_OUT`,
  `MAG_IN` and `RACKED` of it, so what is heard is what is seen.
* **Maps** come from `oz_core::worldgen` (`Layout::Archipelago`, `Layout::Town`).
  A new generator only has to fill in the `World` struct.
* **Sounds** come from `oz_core::synth`, rendered to WAV in memory on
  background threads at startup and mixed by `oz_client::audio`.
* **Sky** is a generated cubemap; day/night is a blend driven by `MatchState::daylight`.

## HUSH character models

`hush::client::beings::anatomy` builds six parts for each creature. Guardian
equipment in `beings/regalia.rs` follows the part it joins. The grip and
weapon share the held vertices used by the animator. The cuff belongs to
the arm and overlaps the palm at the wrist. The game counts triangles on
both lit and glowing surfaces before accepting a model in its body test.

The portrait and the other players in a session use the same delver model.
Its face comes from `heads`, which also builds the townspeople. Weapon fittings
are part of `steel::weapon` before equipment effects are applied.

`oz_engine` provides `Shape::patch` for continuous surfaces such as faces and
coat panels. Adjacent cells share vertices. The row tangent crossed with the
column tangent gives the outward normal, so reverse one axis for a lining.

## Menus and HUDs

How screens are to look, answer and be checked is in [`UI_UX.md`](UI_UX.md). What all of them share:
`oz_input` (moving, prompts), `oz_shell::fit` (the size, in any window), `oz_core::legible` (whether
writing can be read; every kit has a test that uses it). In the shooters, what lies over what has a
name in `oz_client::layers`.

## Drawing smoothly, at any size of screen

These parts of `oz_engine` keep a game quick on a weak machine and on a very wide screen. How to
measure, what each thing costs and what was learned is in [`PERFORMANCE.md`](PERFORMANCE.md).

There are two ways to go. HUSH takes all of the picture into its own hands (`present`, `lean`,
`retro`, `lod`). Every other game is drawn with Bevy's cameras and `StandardMaterial`, and gets
`swift`, `small`, `turns` and `frugal`:

* **`swift`**: puts a quicker function in the place of Bevy's `apply_pbr_lighting`, which every
  `StandardMaterial` and every material that extends one goes through. The picture is the same.
  `Light::Short` is a plainer one for the lowest quality. `swift::glow` is bloom for less.
* **`small`**: the world drawn with fewer pixels than the window, and Bevy's UI over it sharp. A
  world camera carries `Small`, the UI belongs to a camera made with `small::words`, `Share` says
  how small, and `keep_pace` lets the machine decide. Pointer and world still speak of the same
  places; a `Viewport` has to be counted in `small::Pixels`. The shooters do the same in `oz_client::view`, with their own picture and `pace::Pace`.
* **`turns`**: a lamp's shadows are drawn only when something moved in its light, and only `Turns`
  lamps in each frame. For lamps, not for suns.

These are HUSH's, or for both:

* **`present`**: the world is drawn to a small image, and that image and what
  lies over it go on the screen in a single pass, so each screen pixel is
  written once. `PresentPlugin` is for a game that draws its own sheet of words
  (HUSH): `Picture::lay` sends only the rows that have changed.
  `PresentOverPlugin` is for one whose words are Bevy UI (none so far:
  they use `small`): `present::over` makes the camera the UI belongs to.
* **`pace`**: `Worth::watch` is told how long each frame took. When a machine
  falls behind what its screen can show it lowers the level of detail, then
  makes the pixels larger; it goes back up warily once there is time to spare.
  `Pace` never touches the detail, only the number of pixels, and stops when
  that does not help: this is what `small` and the shooters follow.
* **`lod`**: each mesh gets plainer copies of itself, made on other threads,
  and is drawn with the one that suits how large it is on the screen. What is
  smaller than a pixel is not drawn. Meshes that are rewritten as the game runs
  must carry `AsItIs`.
* **`frugal`**: draws directly and sorts lights on the processor, which is
  cheaper than Bevy's way for scenes of this size. `LodPlugin` adds it; every
  other game adds it itself.
* **`warmup`**: says when every pipeline has been made, so that nothing is
  shown, photographed or timed too soon.
* **`lod`, for whoever makes the meshes**:
  `MeshBuilder::build` says each corner once however many triangles share it;
  `build_parts` (or `lod::split`) cuts something as big as a house into pieces,
  so that what is behind the player is skipped and what is far off is plainer.
  `Closely` holds back the plainer copies of things made of thin pieces.
* **`lean`**: one short lighting shader for every `StandardMaterial`, in place
  of Bevy's. It asks nothing of a lamp that does not reach, or of what the fog
  hides. It has no roughness or occlusion pictures, no glass,
  clear coat or light maps: a game that wants those must not add
  `SurfacesPlugin`. It finds baked light (`IrradianceVolume`) by itself, because
  Bevy loses it according to how many lamps are lit; a lamp that is in there already and has the
  `radius` `GLEAM` gives only its highlights. `finish` says at a mesh's corners what they are made
  of, so that a thing of many materials is drawn in one go.
* **`pace::Share`**: how large a picture a game can have, found out while it runs; full size first.
* **`retro`**: put a `Palette` in as a resource to hold the picture to a few
  colours. The nearest of them to every colour is worked out once, on loading.

To see where a frame goes, build with `--features profile` and run any game with
`OPNIX_PROFILE=5`: every five seconds it prints what each system and each pass
on the graphics card took (`oz_shell::profile`). `tools/bench.sh` does that for all games.

## Filming a trailer

`oz_client::reel` turns a match into film without a fast machine: every picture is a thirtieth of a
second of the game, however long it takes to draw. A list says where the camera is in each shot
(a flight, beside a tank, through somebody's eyes, round the hottest fight); the pictures come out
numbered, with a sound file of what was heard. The format stands at the top of `reel.rs`.

```bash
OPNIX_AUTOSTART=1 OPNIX_REEL=shots.txt OPNIX_REEL_DIR=/tmp/film OPNIX_SIZE=1920x1080 OPNIX_HOUR=1 \
  cargo run -p iron_town -- --solo --mode 8 --map "BROKEN COAST" --teams 64 --seed 7
```

Try a list with `OPNIX_REEL_DRAFT=10` first. The same list with the same seed gives the same fight, so
what is not wanted can then be marked `skip=1` or `only=40-90` and the rest drawn in full. What a shot
stages: whoever is followed cannot fall, `wreck=` blows a vehicle up on time, and
`build=` lets a Forge map go up piece by piece.
