# gos-engine: make a game

gos-engine is the game engine of Opnix Zone, and the program to make games with it, in the spirit of Godot: a tree of nodes, an inspector, a
script editor, and tools for models, sprites, sounds and songs, all in one window. What it makes
runs on Opnix Zone's own parts, so every made game has pause menus, settings, rebinding,
controller prompts, lighting, music and rooms with a join code before its maker writes a line.

    cargo run --release -p gos-engine            # the editor
    cargo run --release -p gos-engine -- play coin_dash
    cargo run --release -p gos-engine -- play lanternwood crypt   # begins in one of its scenes
    cargo run -p gos-engine -- docs              # writes docs/gos-engine from the code

[`docs/gos-engine`](gos-engine/README.md) is the reference for whoever makes a game. It is generated.

## Six decisions

**1. Everything is a node with properties.** A scene is a tree of nodes; a scene can stand inside
another. A kind of node (`Walker`, `Zone`, `Lamp`, `Camera`...) is *one entry* in
`gos_core::kinds`: its properties, their types, ranges and defaults, and what it signals. The
inspector, the files, the scripts, the network and the manual all read that entry.

**2. The documentation is part of the type.** Properties, signals and every function a script can
call are declared with a `///` line that the macro *requires*: leave it out and gos-engine does not
compile. The types shown are the Rust types themselves (`gos_core::doc::Word`). Hovering, F1, the
HELP tab, completion while typing, and `docs/gos-engine` are views of that one table, and a test fails
when the written pages are behind. Scripts work the same way: `export("speed", 5, "How fast it
swims")` *is* the inspector's slider and its help, and a `---` line over a function documents it
to everybody else who uses that script.

**3. Scripts are Luau.** Lua as people know it, with types, `+=` and real vectors; it runs in a
sandbox (no files, no network, a script that never ends is stopped), so a stranger's game is safe
to open. Anything but `tick` may simply `wait(2)`. A script's
`preview` runs in the editor, on a thread of its own (`gos_core::preview`), as `@tool` does in Godot: a
world that a script builds is seen while it is made, and nothing of it is saved.

**4. Every game is a co-op game.** The host runs the one true `Stage`; the others send what their
hands do and are shown what came of it. Whoever writes a game never sees this: `Start` puts one
player scene in for each person, `player:held("jump")` reads that person's buttons, wherever they
sit. Playing alone is hosting with nobody else there, so there is no second path. A guest's own
walker is moved at once on their machine and corrected gently. Friends need not own the game: it
is sent to them when they join. Extra controllers on one machine are more players on one screen.

**5. An edit is a message.** Whatever changes a project is an `Edit`, and applying one gives the
edit that undoes it. That one idea is undo, redo, and changing a game while it runs. (Building one
game together in a room could be the same messages sent to friends; that is not made yet.)

**6. No screen in the core.** `gos-engine/core` knows nothing of Bevy: projects, nodes, physics,
scripts, co-op. Whole games are played through in tests. `gos-engine/editor` draws it and is the editor.

## What is where

```
gos-engine/core   no Bevy
  doc       what a documented thing is; the words for types
  value     what a property can hold
  kinds     every kind of node
  scene     nodes and trees;  project - everything a game consists of, and its folder
  assets    models, sprites, sounds, songs and tiles, as data
  edit      edits, undo, redo
  stage     a game that runs: nodes, physics, players, timers
  api       every function a script can call;  script - the engine that runs them
  net       what goes between host and guests
  debug     stops in the middle of a line, steps, and what everything is there
  guide     what the manual tells: first steps, workspaces, how things are done
  book      the manual, made from all of the above
gos-engine/editor       the program
  draw      a stage or a scene, drawn with oz_arcade's easel
  player    a project as an oz_arcade game: menus, rooms, settings
  desk      where games are made (code and text are the script editor, debug the debugger): tree, inspector, view, script, model, sprite, sound, song, help
  session   who plays, hears and sees what;  shapes, look, tune - models, light and sound of it
  shelf     how it stands among all games
  demos     the games it comes with, each to show a different side of it
  export    a game as one program of its own, for this and other systems
```

## Any kind of game

| A game of this kind | is made from |
|---|---|
| 3D platformer, adventure | `Walker` (moves: free), `Camera` (behind), `Zone`, `Mover` |
| Platformer from the side | `Sky.flat`, `Walker` (moves: side), `Grid`, `Camera` (side), sprites |
| First person | `Walker` (moves: look), `Camera` (eyes), `world.ray` |
| Seen from above, twin stick | `Walker` (moves: free), `Camera` (above) |
| Physics toy, racing, bowling | `Body`, `Joint`, `body:push` |
| Puzzle, board, cards | nodes moved by `node:tween`, `Choices`, `wait` |
| Building, voxels | `Grid`, `grid:put`, `grid:take` |
| Tower defence, survival | `Spawner`, `walker:go` (finds its way), groups; a `Camera` that `points` and `player:over` to build with the mouse |

## The games it comes with

Open them from the desk's first page, change them, take them apart. A bot plays each of them in
the tests, all but two of them until it is won.

| Game | Kind | Shows |
|---|---|---|
| `brightholm` | block world | an island of 288,000 cells to dig and build in, light in caves, day and night, water, a bag, making things, chests, creatures of the dark, a goal, building freely, saving |
| `coin_dash` | 3D platformer | players, zones, movers, co-op |
| `lanternwood` | open world role-playing game | quests, talking, shops, a bag, levels, spells, a crypt, a boss, saving |
| `emberhop` | pixel side-scroller | sprites, a flat world, tiles |
| `papertrail` | paper side-scroller | flat models with limbs, puppets of sprites, tile layers, a main menu, a talk and a book of widgets |
| `wyrmgate` | action role-playing game | models with bones, movements of a hero and a dragon, a castle, a story |
| `last_watch` | first-person shooter | `view: eyes`, a rifle, waves, enemies that find their way |
| `hearthroad` | tower defence | a camera whose mouse is a pointer (`points`, `player:over`), a hand that goes from place to place with a pad, towers that grow, waves, everything in one script with nodes used again |
| `swarm` | hundreds against you | crowds, one script for many, choosing what grows |
| `topple` | physics toy | bodies, towers, a cannon |
| `moonboxes` | puzzle | a board of cells, taking back, no physics |
| `dust_rally` | racing | land with a road, cars, rivals |

## Good to know

* `wait` works anywhere but in `tick` and what `tick` calls: say `run(function() ... end)` there.
* A placed scene *is* its top node: its script, its properties and its variables are reached
  through the node that stands there. A function of another node (`door:open()`) runs on its own,
  so it may wait and does not hold up who called it.
* What stands in a `Camera` with `view: eyes` goes along with the eye: a rifle, a lamp, a cockpit.
* A `Camera` with `view: behind` stops at walls, but looks through what is thin, such as a trunk,
  and draws it see-through. `through: false` turns that off.
* `save.put` takes tables, so a whole bag or a map of quests is one line. `ask` puts a question
  with choices to one player and waits for the answer.
* A model in a walker plays its own `idle`, `run`, `walk` and `jump` when they exist; clips melt
  into each other. `Land` draws a road along points and flattens the ground under it.

## Models, rigs and movements

MODEL makes figures and things in a few steps, and each step can be done again later:

1. **Shapes.** Drag them over the model: a piece lies against whatever is under the pointer. READY
   PARTS has heads, hands, wheels, doors. DRAW draws a tube in space; THE gos-engine and THE OUTLINE turn
   and cut a line you draw. Pieces cut holes, go round in rings, melt together as CLAY. BOTH makes
   everything on the other side as well.
2. **Color.** PAINT brushes over whatever is there; every piece has a color, a surface and a glow.
3. **Limbs.** Choose the pieces of an arm, HANG IT ON A LIMB, and put its joint where it bends. A
   READY rig knows people, birds and beasts.
4. **Movements.** `+ MOVEMENT` makes such a rig walk, run, wave or strike at once. Then pull a hand
   where it should be: the arm bends with it, and that is a key. GHOSTS shows the pictures before and
   after, FEET STAY keeps feet on the ground, a CUE tells a script when a step or a blow lands.

**Flat models.** PAPER (or the starters *paper hero* and *paper bird*) turns the bench to the side:
pieces are cut out of paper and lie in layers (`[` and `]`), with the same limbs and movements. A piece
can be a sprite, and a key can change its PICTURE: a blink, an open mouth. Draw the pieces of a figure
apart on one sprite and press PUPPET to get them as pieces of a new flat model.

From a script, all of it is a line each: `self:play("attack", "arm_right")`, `self:reach("hand_left",
lever.at)`, `self:aim("head", player.at)`, `self:bend("tail", ...)`; see [Model](gos-engine/scripts.md).

## Tile maps

TILES says what a tile is: a form and a color, or a sprite (`picture`), which gets an edge where no tile is beside
it. Choose a `Grid` to lay them: LAY, BOX, FILL, TAKE, PICK, and STAMP, which lifts a piece of a map
and sets it down elsewhere; R turns what is in hand. LAYER BEHIND adds a grid to look at only.

**Whole worlds.** Turn on `lit`, and a grid is drawn piece by piece on threads of their own, with nothing made that
nobody can see, and with light of its own: a tile that `casts` lights the cells around it, the sky shines down
shafts, and caves are dark. It then holds hundreds of thousands of cells, and digging one costs next to nothing. A tile
can have another picture on `top` and `under`, be `sheer` like glass, or `wet` to swim in. A script raises such a world with
`fill` and `vein`, looks for things in it with `ray`, `top`, `light` and `all`, and keeps only what players
changed with `mark` and `pack`. A `Sky` whose look is `hours` goes from morning to night with its `hour`.
`brightholm` shows all of it.

## Menus and what is on the screen

SCREEN in the scene's bar lays them out on the picture of the game itself. READY MADE has a main menu,
options, a pause menu, a bag, a shop, a talk, bars and counters, to be changed like anything else. A `Slots` that is
`quick` is a hotbar: number keys, the wheel and the shoulder buttons move along it while one plays. They are made of `Menu`,
`Stack`, `Button`, `Switch`, `Slider`, `Field`, `Tabs`, `Slots`, `Dial`, `Radar`, `Bar`, `Label` and `Picture`, all
listed in [nodes](gos-engine/nodes.md). `{coins}` in a text is the variable of the script around it. Every menu
works with a controller, keys and mouse by itself.

## Making a program of a game

gos-engine > MAKE A PROGRAM OF IT writes one file for this computer, for Windows (`.exe`) or for Linux
(`.AppImage`), whichever of them you are on, and says first what would go wrong: a script with a
mistake, a level nobody can begin in. The same without the desk, for a script of yours:

```bash
gos-engine make path/to/game windows
```

Such a program is gos-engine for that system with the game behind it. The one for another system is looked
for beside gos-engine, in `dist/`, and in the folder `bases` of gos-engine's own; FETCH gets it from the
releases of this repository. It has to know the same files (`VERSION` in `gos-engine/core/src/project.rs`), or it is
not taken. To build them yourself: `packaging/build-windows.sh gos-engine`, `packaging/build-appimage.sh gos-engine`.
A program has the icon of gos-engine, and is not signed: Windows asks before it starts one it has not seen.

## Keys, and getting around fast

The keys are those of Godot wherever there is the same to do. **Ctrl+/** shows all of them, and one
can look for one there; they stand in one table, `gos-engine/editor/src/desk/keys.rs`, from which the
sheet, the search and the tips are made. The ones one uses most:

| Keys | |
|---|---|
| F5, F6, F8 | plays the game, plays this scene, stops |
| Ctrl+Shift+P | finds anything: scenes, scripts, nodes, what can be done, the manual; Godot's names too. Tab looks at one sort only |
| F1 | the page about what is chosen; once more leads back |
| Alt+Left, Alt+Right | back to where you were, ahead again; also the arrows at the top |
| Ctrl+A, F2, Ctrl+D, Del | adds, names, doubles and removes a node |
| Ctrl+Up, Ctrl+Down | up and down in the tree |
| Q W E R, M, F | choose, move, turn, size; measure; show what is chosen |
| Ctrl+F2 to Ctrl+F9 | the workspaces |
| Ctrl+Tab, Ctrl+Shift+W | the next open scene, close it |

* The **line at the top** says where one is, from the scene down to the chosen node; each part of it
  can be clicked, and the first opens another scene, script or model.
* The **manual** is under Help. Its chapters are in `gos_core::guide`: a new one needs a name, a line
  about it, and the words somebody would look for. Words between backticks become links, and a test
  runs every example and fails when a link leads nowhere. *Give it to* puts an example on the chosen
  node, *Add it to the scene* on a new one.
* Scenes that are open stand as **tabs** over the view, and are there again the next time.
* The **right button** in the view shows all that lies there, one behind the other, and what can be
  done with it. Escape, or the right button, puts back what is being pulled.
* The arrow beside Undo lists all **steps** by name; one click goes back to any of them.
* The tree is searched by name, kind or group. Shift+click chooses all in between, Left and Right
  close and open branches, and several can be dragged at once.
* The inspector finds a property by some of its letters, shows only what is not as usual, and
  copies one value or all of them with the right button on a name.

All controls are the desk's own (`parts.rs`, `theme.rs`). After changing one, look at the sheet with
all of them, at rest, under the hand, pressed and off: `OZ_SCRIPT="wait 1;demo 1;gallery 0;shot a"`.

## Writing scripts

The SCRIPT workspace colors, completes (while typing, or Ctrl+Space), closes brackets and blocks,
shows what a function wants while its brackets are open, and says at the end of a line what is wrong
with it. A name that is made nowhere gets a yellow wave and the name that was probably meant.
Everything is in the EDIT menu and in the menu of the right button too.

| Keys | |
|---|---|
| Ctrl+Alt+F, Ctrl+L | goes to a function or script by name, to a line |
| F12, or Ctrl+click | where a name is made; Alt+Left goes back |
| Alt+F1 | what a word means |
| Ctrl+F, Ctrl+R, Ctrl+Shift+F | find, change, find in all scripts; F3 the next |
| Ctrl+K, Tab, Shift+Tab | a remark or not, further in, further out |
| Alt+Up, Alt+Down, Ctrl+Alt+Down, Ctrl+Shift+K | moves, doubles and removes lines |
| F9, Ctrl+., Ctrl+, | stop here, the next stop, the one before |
| Ctrl+Tab, Ctrl+W, Ctrl+Shift+T | the next open script, close it, open it again |
| Ctrl+wheel, Ctrl++, Ctrl+- | larger and smaller letters |

## Finding out what is wrong

PLAY in the SCRIPT workspace shows the game beside its script. Click beside the number of a line (or
press F9) and the game stops there, in the middle of a step, with everything as it is at that moment:

* **What everything is** stands at the end of each line, in the panel, and under the pointer. What
  has changed since the last stop is lit. Click a value to change it.
* **F10** goes to the next line, **F11** into what this line calls, **Shift+F11** out of the function,
  **F5** on. While it runs, F10 stops at the next line there is.
* **Who called whom** is listed, across scripts; click one to see what was what there.
* **WATCHED** shows anything you write, each time it stops. **TRY A LINE** runs one right there.
* The right button beside a line's number makes a stop count **only if** something is so, or makes it
  only **say** something and not stop.
* A script error stops the game where it happens too, before anything is lost. STOPS turns that off.

Stops stay with their lines while you write, and are kept with watches and open scripts in
`desk.json` in the game's folder. A changed script counts at once, also while the game runs; if the
game stands still, as soon as it goes on. Only games played in the desk can be stopped. In our
measurements that made a step of the heaviest demo no slower than 0.01 ms, and `coin_dash` by 0.08 ms.

How it is done: a watched game runs on a stack of its own (`corosensei`), so that it can be left in
the middle of a line, whatever called what, while the desk goes on drawing. `gos_core::debug` has it.

## What it can carry

The games it comes with are weighed one by one with `cargo run --release -p gos-engine --example weigh`:
how long until one can play, a step, and saying what is to be drawn (`WHEN=1` names the slowest
moments).

Measured with `cargo run --release -p gos_core --example weigh_step`, in milliseconds for one step of
1/60 s (there are 16.7 of them) on one core of a rented server. This is the game itself: physics,
scripts, finding the way. The picture comes on top, and has only been seen without a real
graphics card so far.

| | ms a step |
|---|---|
| 3000 blocks that stand still | 0.5 |
| 1000 boxes falling into a heap | 2.5 (the slowest twentieth: 3.5 and up) |
| 1000 boxes apart, at rest | 0.5 |
| 300 walkers hunting a player by script | 2.7 (3.5 when they have all reached them) |
| 2000 coins, each turned by its own script | 7.7 |
| a lit world of 400,000 cells, one dug or laid every step | 0.2 (raising it: 80 once) |

What makes it so: blocks that stand still cost next to nothing, bodies fall
asleep, a walker who stands still does not feel around, and no step goes over all nodes to find
the few that have something to do.

## Using it with a controller

The desk is dense, as such programs are, so a controller drives a pointer: the left stick moves
it, South clicks, East goes back or opens a menu, the bumpers change the workspace, the right
stick scrolls or turns the view, and a keyboard comes up on the screen where text is wanted.
West is the right mouse button: over a script it opens the menu with everything that can be done
there, over the number of a line what a stop depends on. Stepping is on buttons beside the script.
Holding the right stick down is SHIFT: a click with it held chooses one more thing.

## Keeping what people made

* Renaming a scene, model, script or sprite follows it wherever a project names it, except inside
  the text of scripts (`world.spawn("old")`), which only its writer can judge.
* A file that cannot be read is said and left where it is, never written over or removed.
* A save that is damaged in one place gives back the rest. A number no file can hold (0 / 0) is
  refused where the script asks for it.
* Everybody in a room has to have the same version of gos-engine (`VERSION` in `gos-engine/editor/src/player.rs`).

## Filming it

`oz_arcade::script` plays scripts for pictures (`OZ_SCRIPT`, `OZ_SHOTS`, `OZ_SIZE`). `film a` writes
every picture from there on to `a.rgb`, three bytes a pixel and thirty pictures a second whatever
the machine can do, with an `a.txt` that says frame by frame what was heard; `cut` ends it, and
`caption` puts words over it (`oz_arcade::film`).
