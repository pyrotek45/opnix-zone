# Gapworks: the plan

Build a brick contraption on a workbench, wire it up yourself, map it to a
controller, then drive it across desks, kitchens, garages and gardens.

## The loop

```
pick a level -> look at the obstacle -> workbench -> wire motors -> map the controller
      ^                                                                     |
      +---- stars, new parts <---- finish <---- drive it, fail, tweak <-----+
```

Failure is cheap: one key flips between bench and level, and the machine comes
back exactly as it was built.

## What comes from the engine, and what is new

| Piece | Source |
|---|---|
| Windowing, ECS, PBR rendering | Bevy 0.20, as the other games |
| Procedural surface textures, noise, RNG, WAV encoding | `oz_core` |
| UDP transport, join codes, invites, LAN | `oz_net::meet` |
| Sticks, dead zones, menu stepping, pad names (Xbox / PS / Nintendo) | `oz_input` |
| Window, loading screen, way back to the shelf, name and volume for all games, config folder | `oz_shell` |
| Clipboard | `oz_client` |
| **Bricks, joints, drivetrains, wiring, levels, physics** | **new crate `oz_brick`** (pure Rust, headless, Rapier 3D underneath) |
| **The game** | **new `games/gapworks`** |

The first rule of the engine still holds: `oz_brick` never renders, the game
never decides. The same `oz_brick::Sim` runs in the game, on a multiplayer
host and in the tests that prove the levels.

## How parts connect

Everything sits on a cube grid (one cell = one stud) in any of 24 orientations.

* **Touching solid faces lock together.** No glue step. Click a joint between
  two parts with the link tool to make it *loose* so they can slide past.
* **Moving parts have two or more halves** (a motor's case and its shaft).
  Whatever touches the shaft turns with it. Building groups parts into rigid
  bodies by flood fill, with a real physics joint at each moving part.
* **The editor never locks a mechanism by accident**: a new part that touches
  both sides of a hinge attaches to the side you clicked and stays loose on
  the other.
* **Gears mesh by being next to each other** (8, 24, 40 teeth: radii 0.5, 1.5
  and 2.5 studs, so every pair meets on whole-stud spacing). Belts join any
  two pulleys and slip when overloaded; gears never slip.
  Trains may be as long as one likes: each gear on the axle of the one before.
  The whole drivetrain, its motors too, is worked out exactly after every step
  of the physics (`sim::drivetrain`), so 15,625 to 1 turns at 15,625 to 1.
* **Axles turn in the holes of beams** when something is on both sides of the
  beam. An axle that nothing holds falls out, as it should.
* **Ropes, bungees and springs** join any two rope eyes. A winch reels.

That gives the interesting combinations: motor > gears > axle (torque for
speed), winch > rope > boom (crane), servo > hinge > flap (ramp), piston >
slider (reach), differential > two axles, grapple > winch (climb).

## Control: you wire it

* A **receiver** has eight channels. Drag a wire from it to a motor, servo,
  piston, winch, fan, magnet or light.
* Each channel is mapped on the **in-game controller**: pick the channel, then
  press the key, stick or button you want. Modes: *hold*, *toggle*, *stay*
  (like a crane lever). Speed, reverse and smoothing per channel.
* **Sensors** (bumper, distance, tilt), timers and logic gates are signal
  sources too, so a machine can react without the driver.
* **Batteries** set how much power is shared: overload them and all sags
  (the receiver alone feeds four ordinary motors). What they have to spare makes
  everything powered stronger and faster, up to half as strong again
  (`build::strength`).

## Parts, by family (286)

bricks, beams, plates and slopes | wheels, treads, skis, casters | axles,
gears, pulleys, differential, worm drive | motors, servos, pistons, winches,
fans, rockets | hinges, ball joints, sliders, shocks | ropes, hooks, magnets,
grapples, sticky pads | receiver, batteries, sensors, logic | weights,
balloons, floats | weapons: saws, drums, hammers, axes, flippers, catapults,
pushers, boxing gloves, jaws, spikes, rams, torches, cannons | armour: plates, wedges, bumpers, shields, cages,
menders | seats, lights, stickers and other show parts.

Structure and wheels can be made of **plastic, wood, steel, rubber, foam or
glide**: weight, grip, bounce and float are all real physics numbers. Every
piece can have its own colour, finish and stickers.

## Levels

A hundred levels in twenty furnished places five levels long, from the bedroom
desks to the party table, the moon, the lake, the front yard and the
living-room floor. The set (`scenery.rs`) never
reaches into the driving lane, and it is solid: a machine that falls lands on
what is there. Obstacles: gaps, steps, steep and slippery slopes, low ceilings,
rubble, swinging bridges, moving lifts, fans and wind, conveyors, buttons and
doors, cargo, water, walls.

Three stars: finish; finish light (part count); finish fast.

**Proof that every level can be won.** `oz_brick::designs` holds reference
machines built from ordinary parts. For every level, a test takes only parts
the story has unlocked by then, builds, wires and drives real machines through
the real simulation, and must reach the flag. At least two different
machines must win each level, so there is never one right answer.

**Proof that every part works** (`crates/oz_brick/tests`):

* `jobs.rs` puts each of the 286 parts to its job and measures it: motors reach
  their speed, servos their angle, pistons their length, winches lift, fans push,
  sensors say the right thing, weapons hurt more than a bare nose, batteries
  gain more than they weigh. A new part that nobody measures fails the test.
* `gears.rs`: every pair of gears at its ratio, trains up and down, belts, axles.
* `edges.rs`: machines nobody would build, machines somebody has tampered with,
  levels made of nothing but trouble, thirty cars in one spot. `Build::tidy` and
  `Plan::tidy` put right whatever comes from a file, a code or the network.
  `TRIES=2000` runs more of them.
* `games/gapworks/src/monkey.rs`: random hands on the bench and in the level editor,
  and every button on every screen. `MONKEYS=500` runs more of them.
* `stress.rs`: every face connects, every part runs alone, pairs of parts, and
  machines of random parts in chains and heaps, all switched on. Joints must
  hold. `PAIR_STEP=1` takes every one of the 81,796 pairs and `MAD=1500` more
  machines; do that after touching the physics (three minutes).

After a change to the physics some of the winners in `proven.rs` may need other
driving: `cargo run --release -p oz_brick --example mend` says which, and with
`-- --write` puts it right.

**Big journeys** (levels 101 to 110, `levels/journeys.rs`) open after every tenth
level and run 500 to 1150 studs through several rooms (`Level.rooms`,
`scenery::rooms`). A checkpoint (`Level.checks`) puts a fallen machine back on
the road; gold studs (`Level.coins`) are for picking up. An autopilot may be put
back up to `designs::LAPSES` times, and wins here have to hold from two slightly
different places.

## Making levels

"Make your own levels" opens an editor with the same mouse and controller moves
as the workbench. "Can it be won?" sends reference machines over the level in
the real simulation. A level is shared as text through the clipboard, or
played by a whole room at once: the host's own level is sent to everyone.

For long courses: "Add a stretch" (N) puts one more made-up stretch before the
flag, "Or make me one" makes a whole course (`Plan::rolled`), "With all behind it"
moves a piece and everything after it, the "Go to" buttons jump between
checkpoints, and Shift+Space drives from the last checkpoint. A doorway changes
the room from there on. Room for 400 pieces over 1100 studs.

**Puzzles** (levels 111 to 122, `levels/puzzles.rs`) have all parts but a rule
(`Level.limit`: families, parts or a number that is not allowed) or an obstacle
of their own: a `Button` can sit on a wall (`way`), have to be shot (`shot`) or
only work together with another (`with`). Blocks in `Level.hung` hang from
above. `answers()` holds two machines and drivers for each puzzle; tests drive
them, also through the furnished room, and check that an ordinary car solves
none. `cargo run -p oz_brick --example puzzles` prints how each goes.

## Modes

Story, Creative (everything unlocked, any level), puzzles, games against robots,
and the online lobby.

**Games** are told apart by `Level.sport`. `Cross` is getting over the gap;
`Battle` has rules of its own (below); `Laps`, `Gold`, `Hill`, `Sumo` and
`Football` share `oz_brick::sim::contest`, which keeps a `Runner` for each
machine (points, laps, how long it has been stuck) and says when it is over and
who won. In these, motors roll out instead of braking hard, or a light machine
would land on its nose when the throttle is let go.

* Tracks are levels 221 to 230 (`levels/tracks.rs`): a list of points becomes a
  closed road, and fences, bridges, jumps and boosts are laid along it. A test
  checks that no bend is too sharp and the road stays on its floor. Fields are
  236 to 247 (`levels/fields.rs`).
* `racers.rs` has six ready-made racers and the robots' driving for every game.
  `cargo run -p oz_brick --example laps` prints each racer's best lap on every
  track; look at it after changing either.
* In the game: `Screen::Games` picks the game, place, machine and robots,
  `Screen::Standings` is the table afterwards, `scene::road` draws the road.
* Pictures: `GAPWORKS_WIDE=1` takes them from above, `GAPWORKS_AT=6` that many
  seconds into the game.

**Battles** (`oz_brick::sim::battle`). Two to eight machines in an arena, and the
last one standing wins. How hard two parts meet, and how fast a blade turns,
decides the damage; every part can take so much, then it breaks off together
with whatever only it held on. A machine is out when its receiver breaks, when it
leaves the arena, or when it has not moved for twelve seconds. There are twelve
arenas, twelve ready-made robots (`fighters.rs`) to fight or to take apart, and
all parts are unlocked. Battles run alone against robots or in online rooms.
`cargo run --release -p oz_brick --example arena` prints a tournament.

A room has eight seats. The host picks the game, level (or a surprise), rounds,
times and rules; robots can fill seats, so it can be played alone too. Everyone
gets the same level and parts and a build timer, then all machines drive in one
world on the host, starting together on "Go". A score table follows each round
and a final table the match. Players can talk, send quick cheers, watch others
once they are over, and rejoin the last room.
Co-op: the team wins when everyone is across, so machines can tow each other.

## Sound

No sound files: `tunes.rs` makes every effect and song when the game starts and
`sound.rs` plays them. `GAPWORKS_TUNES=folder cargo test -p gapworks songs`
writes them as wav files to listen to.

## Editor controls

These are the keys as they come. Every one, mouse buttons and controller buttons
included, can be changed in Settings, Keys (`controls.rs`: one table of jobs, each
with two keys and a button). Help texts and keycaps name what is really bound.

| | Mouse / keys | Controller |
|---|---|---|
| Orbit / pan / zoom | right drag / middle drag / wheel | right stick / LB + right stick / triggers |
| Pointer | mouse | left stick |
| Place, select | left click | A |
| Rotate | R (T, Y other axes) | LB, RB |
| Remove what is under the pointer | right click | X |
| Delete the selection | X, Delete | X |
| Undo, redo | Ctrl Z, Ctrl Y | D-pad left, right |
| History: every step and branch | Ctrl H | left stick click |
| Copy, duplicate | Ctrl C / V, Ctrl D | buttons |
| Mirror sides, mirror ends | M, Shift M | Back button; button |
| Mirror line through a part; by half studs | H; buttons | buttons |
| Fill the missing side | N | button |
| Another one, as far on as the last | E | button |
| Ready pieces and your own | K | button |
| Shorter, longer | [ ] | buttons |
| Flip ends, flip sides | J, Shift J | buttons |
| Move the selection by a stud | arrows, Page Up / Down | buttons |
| Move parts, select many | Select tool: drag a part, drag a box | hold A and move |
| From the front, side, top, corner | numpad 1, 3, 7, 0 | buttons |
| Copy the part under the pointer | Q | |
| Find a part | Ctrl F | |
| Row of parts | drag while placing | |
| Test drive | Space / F5 | Start menu / Y |

A controller moves a real pointer, so nothing is mouse only. In menus the
D-pad and the arrow keys also step between buttons.

Driving: R restarts, C changes the camera (chase, side on, high, on board,
fixed), Tab goes back to the bench. Your best run drives along as a glass
ghost. F12 opens the dev panel.

`bench.rs` holds all of this without a pixel, so tests drive it. Mirroring asks
`Build::mirrored_gain` how a wire has to pull on the twin: both sides drive the
same way, a steering channel turns. The mirror stands in the middle of the machine,
not of the mat (`Bench::middle`: the plane most parts have a twin across), and the
first part on an empty mat is the middle. A twin is joined as its original is; one that
would touch nothing is not placed. Ready pieces are in `pieces.rs`.

**Blueprints** are saved machines. `save::share` squeezes one into a code
(`GAPWORKS2:` and signs no chat makes bold), 300 to 600 letters long for most; `unshare`
puts up with line breaks and words around it and refuses damaged codes and
machines the game could not have made. Old `GAPWORKS1:` codes still open. In a
room `Say::Blueprint` hands one to everybody.

## Order of work

1. `oz_brick`: parts, build model, physics compile, drivetrain, control. Tests.
2. Levels, reference machines, solver, proof tests.
3. Game: rendering, workbench, driving, menus, saves, settings, tutorial.
4. Sound and music. 5. Multiplayer. 6. Dev mode, docs, screenshots.

## Looking at it

`GAPWORKS_SHOTS=folder gapworks 1 26 51` (`GAPWORKS_AT=0.6`: that far along) photographs a winning machine on each
of those levels in the real renderer and leaves.
