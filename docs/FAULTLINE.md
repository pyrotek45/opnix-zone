# FAULTLINE

Real-time strategy for one to six, with room for others to look on: five peoples at a crack in the world, and what comes out of it.
The crate is `games/faultline`; it runs on `oz_arcade`.

```bash
cargo run --release -p faultline
```

## Playing

**Ways to play.** One against one, two against two, three against three, everyone against bots,
holding out together against waves, stories, and maps of your own. Empty places are filled with
bots: EASY, MEDIUM, HARD, BRUTAL, and UNFAIR, which gathers 40% more. Friends join with a code.

**Practice** is the one place where a build order stands beside the picture, step by step. Take the bot
away under **BOTS** (NONE) to have the field to yourself; nothing ends then until you leave.

**Troops with nothing to do** shoot at what comes near, and go to help when somebody beside them is hit. Whoever is
told to HOLD stays where they are.

**The room.** Each team is a column with a card for every place, and whoever looks on has a column of their own.
Press an empty place or a bot's to sit there (a bot changes places with you, so the sides stay even), or turn **YOUR TEAM**.
Your own card, or **YOUR PEOPLE**, opens the five peoples with what each is like, and your color. The host presses a
bot for how good it is, its people and build order; a friend to put them on another team, let them look on or send them out;
**SHUFFLE THE TEAMS** and **BOTS** (NONE to UNFAIR) do it for all at once. START says who is not ready yet. The bumpers, or
the key shown below, go from the list to the teams and back.

**Looking on.** Press **LOOK ON** and somebody else, a friend or a bot, gets the place; whoever joins a full
room looks on by themselves. Alone it is a game between bots. Onlookers see the whole field or what one player
sees, both armies on a pair of scales, everyone's income, and one of four books: armies, what is in the works, what was
lost, what was learned. The view follows the fighting until you move it. All of it is on the order card, with keys.

**The peoples** share no unit and no way of building:

* **Anvil** are the crews. Workers build together and mend machines; guns dig in; the yard can lift off
  and walk. Strong where they stand, slow to be somewhere else.
* **Bloom** hatch everything from the eggs of the hive. A worker *becomes* the building. They run faster and heal on their
  own growth. Cheap, many, everywhere.
* **Lattice** carry shields that come back, and project units next to any node, so the army
  arrives where the node is. Few and dear.
* **The Toll** are the dead of the first war, still at their posts. Who falls lies there as a cinder and gets up once
  more unless somebody puts it out. The worker goes down with the first stone and comes up when the house stands. Slow to
  start, stubborn, and stronger the more have fallen: the belfry collects a tithe for them, the bellringer
  calls echoes, and whoever the Last King cuts down fights for him.
* **The Gale** are towns under balloons. Houses are let down on ropes near a mast, and no worker is kept from the
  ore for it. Sails: the longer they run, the harder the first blow. Ropes that slow, a piper that throws a crowd
  back, a foghorn, lightning, and ships over all of it.

**UNITS AND STORIES** in the menu has every one of them with its numbers, its story, what it is for
in the whole of a match, whom it beats and who beats it. **BUILD ORDERS** has more than thirty openings: pick one
in practice and it is shown step by step while you play. The bots play the same ones.

### Mouse and keyboard

| | |
|---|---|
| Left button | choose; drag a box; twice, or with Ctrl: all of that kind; Shift: add or take away |
| Right button | go there, strike, gather, mend: what fits. Drag: stand in a line |
| Q W E R T, A S D F G, Z X C V B | the fifteen places of the order card, as they lie on the keyboard |
| A, S, D, F | attack on the way, stop, hold, patrol (with units chosen) |
| Ctrl with an attack | also on one's own and friends; without it, a click beside them means the place |
| Shift with an order | afterwards, not now; with a building chosen: the next place it sends its people through |
| 1 to 9 | groups: Ctrl sets, Shift adds, twice goes there |
| F1, F2, Tab, Backspace, Space | an idle worker (or one from the ore), whole army, next kind, next base, where the alarm was |
| Edge of the screen, arrow keys, middle button, wheel, the small map | the view |

### Controller

Left stick moves the pointer, right stick the view. South chooses (hold: a box), West orders, East
drops it. Hold **R2** for the order card and **L2** for groups. L1 is "afterwards, not now", R1
attacks where the pointer is, North is the whole army. Everything, the map
maker too, can be done without a mouse.

All of it can be changed in the settings.

### Building, and what one can see

Buildings can be ordered anywhere, in the dark too and before the ore for them is there: a pale shape stands where it
will be, and the worker goes, waits a while if it must, and tries from another side when something is in the way.
Nobody on the ground sees up a cliff; who flies does. Whoever shoots from out of sight is seen for a moment as a shape in the haze.

**SAY WHAT IS MISSING** names the one thing to do next, with its key, against easy and medium bots.

### On slower machines

**KEEP IT SMOOTH** (on from the start) lowers sharpness and quality by itself while the picture stutters, and raises them again when there is
room. **PAUSE WHEN AWAY** stops a game played alone while another window is in front.

### Who is chosen, who is struck

Whoever is chosen stands on a bright ring with a faint disc in it, and the kind whose orders the card
shows is brightest; fliers have theirs at the height they fly at. While a box is drawn, everyone it would
take is already marked. Health just lost stays pale on the bar for a moment. Shots leave a streak in the
color of whoever fired them, and red corners stand around everybody the chosen units are shooting at:
**MARK WHO IS SHOT AT** in the settings turns those off. An order to strike blinks around the one it is
meant for.

## The map maker

Paint three levels of ground, ramps and the fault; set starts, bases, ore, vents, units and
regions; mirror while you paint; undo and redo. **RULES** say *when this, then that*: when somebody walks into a
region, when a time has passed, when something falls: show words, send a wave, give ore, win, lose. **UNITS WITH OTHER NUMBERS** changes any
unit's strength, price and speed for that map only. **TRY IT** plays it at once and comes back. Maps are
files in `opnix-zone/faultline/maps`, can be passed on, and are sent to everyone in a room by themselves.

## How it is made

**The battle is a sum that comes out alike everywhere.** `world.rs` steps twenty times a second and knows
nothing of screens. Machines send each other only orders, all carry them out in the same
step, and now and then compare a checksum; one that has drifted, or joins late, is sent the whole
state. So: no clocks, no `HashMap` order, no `sin` or `cos` in the sum (they differ
between systems), and random numbers only from the world's own.

| File | Holds |
|---|---|
| `data.rs` | every unit, building, weapon and study with all its numbers and its story |
| `plans.rs` | the build orders |
| `world.rs`, `path.rs`, `land.rs`, `rules.rs` | what happens, finding ways, the ground, what it is about |
| `mind.rs` | bots; they see only what a player would, and send the same orders |
| `odds.rs`, `proving.rs` | who beats whom, and battles fought only to find out |
| `round.rs`, `table.rs` | keeping machines in step, replays, the lobby |
| `desk.rs`, `panel.rs`, `pages.rs` | the player's hands, what stands around the picture, menus |
| `stage.rs`, `actors.rs`, `models.rs`, `toll.rs`, `gale.rs`, `heard.rs` | ground and light, everybody on it, their shapes, sounds and songs |
| `editor.rs` | the map maker |

## Keeping it fair

```bash
cargo run --release -p faultline --example balance duels
```

lets every unit fight every other for the same price. `games 2` has the bots play every build order, twice against each
people (some minutes). `mirror` plays each build order against itself to see whether a seat or a corner is better.
`watch 0 1 1 2` tells one game as it goes. `games 5 AG` plays only the Anvil against the Gale (A, B, L, T, G).

What it is tuned for: **no build order far from even over all, but single duels lopsided.** A unit that is
even with everything is dull. Each should have something it wrecks and something it must not
meet, and the answers must be there at the same time as the question. When something is too strong, first
make its answer better or its cost felt; take from its strength last.

### Holding the rules

```bash
cargo run --release -p faultline --example balance levels  # does each strength of bot beat the one below?
cargo run --release -p faultline --example balance odd 3
cargo run --release -p faultline --example balance tale 0 1 2 1
cargo test -p faultline --test cheats
cargo test --release -p faultline --test soak
```

`odd` lets players with one strange idea (`oddities.rs`: all workers into their base, towers at their
door, nothing but one unit, only growing) meet a real bot of every people: 3 is BRUTAL. No line should say
WON three times. `tale people idea people plan` tells one such game every twenty seconds, both purses and
all buildings, and why the bot could not do what it wanted.

`tests/cheats.rs` plays the cheat: orders for others' units, orders for things that are not there or not seen,
being paid back twice, looking through the dark by trying to build, and so on. A new order or skill
belongs in there. `tests/edges.rs` has every unit take every order and use every skill on friend and foe who stay, die, hide, leave
or change sides halfway; `tests/builders.rs` sends workers into the dark, without money and behind walls. `tests/soak.rs` plays whole games between bots and looks for anyone stuck, in a wall, or with
numbers that cannot be. What the rules say on what is not a matter of taste:

* An order counts only for one's own, living, finished units, only at what one can see, and at most
  128 of them in a step (`round.rs`). Everything in it is checked by `Cmd::tidy` first.
* Whoever has no main building left, and cannot build one soon, is shown to everybody: nobody can hide
  one hut in a corner.
* Four minutes in which nobody mines, makes, builds or loses anything end in a draw, with a warning a
  minute before.
* A sentry needs a house with a crew near it, as a spine needs growth and a beamer a node.
* Whoever chases somebody out of sight goes on to where they were last. A gun that is dug in stays until it is told to get up.
* Energy is spent when the thing happens, never before, and not at all if it would change nothing.
* What was paid comes back whole from a queue and to three quarters from a building site. Those who get up from the dead were not paid for.
* A builder may be sent into the dark and without enough ore: it goes there, waits, tries another side, and says so when it gives up.
* On board nobody can be hit, but they take room, their guns load, and half of them are lost with the transport.
* What does not hold: every machine works out the whole battle, so a changed program could show its
  player the map without the dark. It cannot do anything the others' machines would not allow.

### Keeping it quick

`cargo run --release -p faultline --example crowd` measures the battle alone, with up to 2000 fighters; the script's
`bench name frames` measures the picture and lists what the triangles went into. See [LESSONS.md](LESSONS.md).

## Filming it

`OZ_SCRIPT` (see `oz_arcade::script`) with `film name` and `cut` around what should be filmed. On top of
that `staging.rs` knows: `stage` (an empty field), `put kind owner many x y`, `go`, `charge` and `cast` for
one side's units, `project`, `hurt`, `begun`, `mend`, `eye x y far tilt turn` and `glide … seconds` for
the camera, `bare` for a picture without panels, `auto level plan` (a bot plays the first seat, with its panels
showing), `skip seconds`, `take kind`, `hand` (draws the mouse) and `free`. Kinds are numbers, as in `Kind::ALL`.
