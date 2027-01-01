# Working on Opnix Zone

For every agent and contributor, whether you fix one thing or make a new game. Read this
first, then [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md); for a new game also
[docs/MAKING_A_GAME.md](docs/MAKING_A_GAME.md), and before you call anything finished
[docs/CHECKING_A_GAME.md](docs/CHECKING_A_GAME.md). [docs/LESSONS.md](docs/LESSONS.md) holds what was learned about
designing, testing, balancing and speeding up games here: read it before you do any of that. [docs/TWEAKS.md](docs/TWEAKS.md) holds
what was tried with the numbers.

## What the owner wants in every game

These hold without being asked for. A game, mode or screen that lacks one is not finished.

**Controller, mouse and keyboard, all first class.**
- Everything can be done with a controller alone, and everything with mouse and keyboard
  alone: menus, text fields, editors and settings too. Nobody ever has to switch.
- Menus: stick and D-pad move, held directions repeat, South accepts, East goes back, bumpers
  change tabs. With the mouse, everything can be hovered, clicked and scrolled, and right
  click goes back.
- Prompts name the device in hand, and the buttons as printed on that pad (Xbox, PlayStation,
  Nintendo). They change by themselves. The pointer hides while a pad is used.
- Keys and pad buttons can be changed in settings. There are settings for sensitivity,
  inverted look, stick deadzone and rumble. Important moments rumble.
- All of this exists in `oz_input`. Use it; do not read pads by hand.

**Lighting that makes the place.**
- Lights have a source you can see, a color and a reason. Contrast between warm and cool,
  light and dark; never one flat white light on everything.
- Shadows, HDR with bloom so only real light sources glow, tone mapping, fog or haze with
  depth, reflections on what is shiny. A match for the mood of each map.
- It stays readable: players, dangers and the way on stand out in the darkest corner.
- The shooters' lights are in `oz_core::lighting` and `oz_client::lighting`; for physically
  based materials and a sky that lights the scene see `slipstone::look` and
  `slipstone::stage`.
- A texture stays on what it is on. With `oz_engine::surfaces`, what moves is drawn with
  `Surfaces::moving`, what stands still with `Surfaces::material`.

**Never two faces in the same place.** Two surfaces that lie on each other fight over every pixel:
they flicker and cut through one another as soon as somebody moves.
- What lies on something else (a sign on a wall, a stripe on a car, a road, a rug, a puddle, blood)
  stands off from it. `oz_core::flush` has the least that works (`MODEL_GAP`, `WORLD_GAP`); give more to
  what is large or seen from far away.
- `oz_core::flush` also finds such pairs and moves them apart: `fights` for a test, `settled` and `separate`
  for a model or a map before it is baked. Whatever is built from parts goes through it.
- Parts that touch either share an edge or go clearly into each other. Never end two boxes in the same
  plane where both can be seen, and never put a thing in the world twice at the same place.
- A face that is hidden by another is left out, not left underneath.
- Do not cure it with a depth bias alone: that only moves it to another distance.
- Look at it **moving**, near and far, with `tools/playtest/flicker.py`; one still picture never shows it. Have a test
  that runs `fights` over every model and place of the game and wants none.

**Sound for everything, and music.**
- Every action, hit, pickup, menu step and success is heard; sounds vary, come from where they
  happen and suit the surface. Places have ambience. Music fits the mood and can be chosen.
- Separate volume settings. Nothing clips, clicks or goes on when the window is not in front.
- Made in code: `oz_core::synth`, `slipstone::sound`, `slipstone::music`. Long pieces are made
  on a thread of their own, never on the engine's.

**It feels good.** Input answers at once. Hits, landings and wins have weight: particles, a
little shake and zoom, light, sound and rumble together. Motion eases, nothing pops. Shake,
flashes and the like can be turned down in settings.

**Menus are clear.** Few entries, plain words, the same way back everywhere, readable from a
sofa and at 1280 x 800. The game can be paused, left and restarted from anywhere. No screen
is a dead end. Progress and settings are kept. **Read [docs/UI_UX.md](docs/UI_UX.md) before you make or
change a screen or a HUD**, and go through its list before you call it done.

**Play together.** Where a game allows it: friends join with a short code, with no server,
account or port forwarding (`oz_net`), bots fill empty places, and players can share one screen.

**Runs on weak machines, at its best settings.** Everything on has to be affordable: it is the
default. A machine that cannot keep up draws fewer pixels by itself (KEEP IT SMOOTH), and the
rest stays as it was set. Read [docs/PERFORMANCE.md](docs/PERFORMANCE.md) before you add an effect, a
camera or a light, measure with `tools/bench.sh` before and after, and **write down there what
you learned**.

**Everything is made in code.** No asset files: models, textures, fonts, maps, sounds and
music are generated. (The icons in `packaging/` are the exception.) No copied names, art or
music from other games.

**It is part of one program.** The shelf and all games feel like one thing: one window that never
closes, one loading screen, one name, volume and fullscreen setting for all. Use `oz_shell` for the
window, leaving (`Leave::Home`, never `AppExit`) and these settings. **BACK TO ALL GAMES** is in the
main menu and the pause menu.

**It is on the shelf.** Every game is an entry in `games/opnix_zone/src/games.rs`, with a
scene of its own made from its real models, and so runs from the one `opnix_zone` program.

**The program with all games is always built from the latest of every game.** Whoever builds Opnix Zone
(an AppImage, an EXE, a release, or only to send it to somebody) first does `git fetch origin` and
`git merge origin/main`, and builds with the scripts in `packaging/`. These run `packaging/latest.sh`,
which stops when something on main is missing and names the branches whose games are not merged yet:
pass that on to whoever asked for the build. Never send an old file out of `dist/`. Do not go round it with
`OPNIX_ALLOW_OLD=1` unless an old version is what was asked for.

## Reuse before you write

| You need | It is in |
|---|---|
| Actions, rebinding, prompts, menu movement, rumble, keys with Ctrl and Shift (`chord`) | `crates/oz_input` |
| The window, loading screen, leaving a game, shared settings | `crates/oz_shell` |
| Random numbers, noise, block models, textures, particles, synth, fonts, maps, undo with branches (`history`) | `crates/oz_core` |
| Join codes, hole punching, LAN, transport | `crates/oz_net` |
| The picture, creatures, words on the screen, frame pacing, levels of detail, testing by picture | `crates/oz_engine` |
| How any gun is held, aimed, loaded, worked and thrown about, for one's own hands and for others | `oz_core::handling` |
| The right size in any window; whether writing can be read; names for what would be bare numbers | `oz_shell::fit`, `oz_core::legible`, `oz_core::named` |
| Quicker light, a smaller world under sharp words, lamp shadows that take turns | `oz_engine::{swift, small, turns}` |
| Instruments, songs, sound effects, the mixer | `crates/oz_sound` |
| Shooter simulation, bots, weapons, replay | `crates/oz_sim` |
| Shooter rendering, HUD, menus, settings, audio | `crates/oz_client` |
| Everything a small game needs around its rules: rooms, menus, settings, HUD, drawing by asking, songs, scripts for pictures and films | `crates/oz_arcade` |
| A game that is not a shooter, start to finish | `games/slipstone`; on `oz_arcade`: `games/ledge`, and with a town, folk and a story: `games/ripcord`; on `oz_engine`: `games/hush` |
| A game made of nodes and scripts instead of Rust; what a node, a script word or a tool for one can do | `gos-engine/core`, `gos-engine/editor`, [docs/GOS_ENGINE.md](docs/GOS_ENGINE.md) |
| The smallest whole game | `crates/oz_engine/examples/first_game.rs` |

[`docs/api`](docs/api/README.md) lists every public item of every crate, generated from the source
by `cargo run -p api_docs`; run it after changing one, for a test compares them.

**If it is not there and it is generic, add it to a crate, not to your game.** Generic means that a
game about something else could use it as it is: no names, story or numbers of your game beside it.

Dependencies point downward only: `games -> oz_client -> oz_sim -> oz_core / oz_net`. If a
second game needs something, move it into a crate rather than copying it. Bevy's version stands
once, in the top `Cargo.toml`.

A game is a library with `run()`, and a `main.rs` that only calls it. It never assumes it is
the only game in the program or that the process ends with it (threads and sockets stop when
dropped), and keeps its files in a folder of its own under
`opnix-zone/` in the user's config folder.

## Look at what you made

Code that compiles and tests that pass do not show a crooked menu. For **everything** you make or change, take a
picture, open it, and go through this. How to find out, and a test to copy for each, is in
[docs/CHECKING_A_GAME.md](docs/CHECKING_A_GAME.md), part 2.

- [ ] **It fits**: nothing cut off, over its box or out of the window, with the longest text, at 1280 x 720, 1280 x 800 and very wide.
- [ ] **Fonts**: every letter is there, none under 13 pixels, sharp, readable over the brightest and darkest place.
- [ ] **Alignment**: edges on one line, equal gaps, centered is centered, nothing lies over something else.
- [ ] **Light**: it has a source and a color; nothing burnt out up close or lost in black.
- [ ] **Clipping**: no hand, foot, gun, hat or camera inside something else, at every moment of every motion.
- [ ] **Nothing floats or sinks**, and everything has the size of the real thing beside a person.
- [ ] **Nothing is see-through** that should not be: from behind, from inside, from very near, at the corners.
- [ ] **Hitboxes**: hit where it is drawn, missed a hand's width beside it, in every pose; no walls of air.
- [ ] **Flicker**: filmed while moving, near and far.
- [ ] **Sanity**: would somebody who sees it for the first time ask "why is that?"
- [ ] **Played**: ten minutes from the title, with everything odd written down before the first repair.

What you find and do not repair goes on a list where the next one finds it: "Known limitations" in
[docs/ROADMAP.md](docs/ROADMAP.md), or "Known to be wrong" in [docs/UI_UX.md](docs/UI_UX.md).

## Write down what you learned

Your memory ends with your session; this repository is the only one the next agent has. In the same commit as the work:

| What | Where |
|---|---|
| A number, color or curve you turned: from, to, why, seen how, what came of it, **also when it did not help** | [docs/TWEAKS.md](docs/TWEAKS.md) |
| A rule that would have saved you an hour | [docs/LESSONS.md](docs/LESSONS.md) |
| A trick for building models, places, screens, light | [docs/MAKING_A_GAME.md](docs/MAKING_A_GAME.md), part 8 |
| What a frame costs, before and after | [docs/PERFORMANCE.md](docs/PERFORMANCE.md) |
| A fault somebody had to tell you of, or you found by luck | the table in [docs/CHECKING_A_GAME.md](docs/CHECKING_A_GAME.md), and a test |

**Before you turn a number, read what has been tried with it** in TWEAKS.md. **Before you make something**, read the
tips in MAKING_A_GAME.md, part 8.

## Every fix somebody asks for makes the checklist better

When a player or the owner has to say that something is wrong, the checklist did not catch it. So a fix has two halves, and
both go into the same commit, without being asked for:

1. **Mend it, and everything like it.** Look for the same fault in every other thing, screen and game, not only in the one that was named.
2. **Ask which line should have caught it.**
   - There is none: add one to the list above, or to the table in part 2 of [docs/CHECKING_A_GAME.md](docs/CHECKING_A_GAME.md),
     in words that find the *kind* of fault ("a hat goes through a low roof"), not this one case.
   - There is one, and it was passed over: make it sharper. Say where to stand, which size, which moment, what to compare.
   - It can be tested: write the test, see it fail with the fault still in, and name it in the table.
3. **Is it asked for a second time?** Then the line is not enough: it becomes a test or a law, or moves to the top.
4. What somebody *likes* or wants different everywhere is a rule for all games: it goes under "What the owner wants in every game".

Keep the list short enough to be used: put lines together that find the same thing, and take out what a test now always catches.
Tell whoever asked which line you added or changed. Nothing about persons goes in, only the fault.

## Before you say it is done

1. `cargo test -p <crate>` for what you touched, and
   `cargo clippy -p <crate> --all-targets`. Add a test for what you fixed or made; where it is
   something that must never be, make it a law and let hands at random play against it
   ([docs/CHECKING_A_GAME.md](docs/CHECKING_A_GAME.md), part 6).
2. **Run it and look.** Compiling proves little: shaders are only compiled when they are on
   screen. Without a display:

   ```bash
   Xvfb :7 -noreset -screen 0 1280x720x24 &
   DISPLAY=:7 WAYLAND_DISPLAY= cargo run -p opnix_zone -- slipstone
   ```

   `tools/playtest/start_all.sh /tmp/starts` does that for every game at once and fails for one that stops, logs an `ERROR` or shows
   nothing. Run it after every change to a crate and after bringing branches together, then open the pictures.

   Begin at the title and play from there, as a player does, not only in a scene set up by a
   script: what is wrong between two screens shows nowhere else. Take pictures of what changed
   and look at them: is it lit, readable, inside its box? Read
   the log for `ERROR`. Slipstone plays scripts (`SLIPSTONE_SCRIPT`, see `shots.rs`), the
   shooters take pictures with the variables in `oz_client::devshots`.
3. **Bots in tests use the player's controls** (pointer, buttons, keys, menus), not a way of their own into the rules: only so do they find
   what a player would (`games/faultline/src/person.rs`). Go through it once with only a controller in mind and once with only a mouse.
4. Go through [docs/CHECKING_A_GAME.md](docs/CHECKING_A_GAME.md) and **What to check** in [docs/LESSONS.md](docs/LESSONS.md)
   for what you made: does it make sense, how does it handle every edge case, does it flicker, can it be won? They say how to find out.
5. Update the README and `docs/` for what changed for players or for the next contributor.
6. **Leave the guide better than you found it** (the table above says where what goes), and correct what turned
   out wrong. This is part of the work, not an extra:
   every agent does it, so that the next one starts further along.
7. Say plainly what you could not try: how it sounds, a real controller, a real GPU, Windows.

## Style

- No magic numbers: a number that means something has a name and a unit (`reload_seconds`).
  Which of several kinds something is, is an enum, not a `u8`. If it is saved or sent as a byte,
  `oz_core::named_bytes!` gives it names without changing the format. Numbers that only shape
  something (the points of a model, the notes of a sound) may stand where they are used, with a
  comment on what they make.
- Data carries what it is: a gun's struct holds all there is to know of that gun, with named
  fields; nothing elsewhere asks "is it number 7?". An enum rather than several bools.
- Every public item and module of a crate has a line of documentation.
- When what goes over the wire or into a save changes, raise its version.
- Comments and docs in plain words, saying why. Each file starts with a `//!` line on what it
  holds. Descriptive names; few abbreviations.
- Bad files, lost connections and missing devices are normal: never panic on them.
- Text for players is short, in capitals as elsewhere, and says what to do.
- No personal details, secrets or private links in the repository.
