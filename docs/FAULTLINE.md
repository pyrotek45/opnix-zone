# FAULTLINE

Real-time strategy for one to six: three peoples at a crack in the world, and what comes out of it.
The crate is `games/faultline`; it runs on `oz_arcade`.

```bash
cargo run --release -p faultline
```

## Playing

**Ways to play.** One against one, two against two, three against three, everyone against bots,
holding out together against waves, stories, and maps of your own. Empty places are filled with
bots: EASY, MEDIUM, HARD, BRUTAL, and UNFAIR, which gathers 40% more. Friends join with a code.

**The peoples** share no unit and no way of building:

* **Anvil** are the crews. Workers build together and mend machines; guns dig in; the yard can lift off
  and walk. Strong where they stand, slow to be somewhere else.
* **Bloom** hatch everything from the eggs of the hive. A worker *becomes* the building. They run faster and heal on their
  own growth. Cheap, many, everywhere.
* **Lattice** carry shields that come back, and project units next to any node, so the army
  arrives where the node is. Few and dear.

**UNITS AND STORIES** in the menu has every one of them with its numbers, its story, what it is for
in the whole of a match, whom it beats and who beats it. **BUILD ORDERS** has nineteen openings: pick one
before a battle and it is shown step by step while you play. The bots play the same ones.

### Mouse and keyboard

| | |
|---|---|
| Left button | choose; drag a box; twice, or with Ctrl: all of that kind; Shift: add or take away |
| Right button | go there, strike, gather, mend: what fits. Drag: stand in a line |
| Q W E R T, A S D F G, Z X C V B | the fifteen places of the order card, as they lie on the keyboard |
| A, S, D, F | attack on the way, stop, hold, patrol (with units chosen) |
| Shift with an order | afterwards, not now |
| 1 to 9 | groups: Ctrl sets, Shift adds, twice goes there |
| F1, F2, Tab, Backspace, Space | idle worker, whole army, next kind, next base, where the alarm was |
| Edge of the screen, arrow keys, middle button, wheel, the small map | the view |

### Controller

Left stick moves the pointer, right stick the view. South chooses (hold: a box), West orders, East
drops it. Hold **R2** for the order card and **L2** for groups. L1 is "afterwards, not now", R1
attacks where the pointer is, North is the whole army. Everything, the map
maker too, can be done without a mouse.

All of it can be changed in the settings.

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
| `stage.rs`, `actors.rs`, `models.rs`, `heard.rs` | ground and light, everybody on it, their shapes, sounds and songs |
| `editor.rs` | the map maker |

## Keeping it fair

```bash
cargo run --release -p faultline --example balance duels
```

lets every unit fight every other for the same price. `games 2` has the bots play every build order, twice against each
people (some minutes). `mirror` plays each build order against itself to see whether a seat or a corner is better.
`watch 0 1 1 2` tells one game as it goes.

What it is tuned for: **no build order far from even over all, but single duels lopsided.** A unit that is
even with everything is dull. Each should have something it wrecks and something it must not
meet, and the answers must be there at the same time as the question. When something is too strong, first
make its answer better or its cost felt; take from its strength last.
