# Menus, HUDs and how it feels to use them

For whoever makes or changes a screen. [AGENTS.md](../AGENTS.md) says what the owner wants; this page
says how to get there and how to check it. If you find out something about how people use these
screens, or how to test them, write it down here.

**The one question:** can somebody who has never seen this screen, on a sofa, with a controller, do
what they came for without reading twice?

## Which kit

Do not start a new one. Use the one your game has:

| Game | Kit | What a screen is |
|---|---|---|
| Slipstone, Reflex, Ledge, Starbreak, **every new small game** | `oz_arcade::ui`, `shell`, `hud` | a `View`: title, things to choose, words at the side. How it looks, scrolls and answers is done for you |
| Iron Town | `oz_client::ui` | built anew when `Screen` or `UiDirty` changes; buttons carry an `Act` |
| Hush | `oz_engine::canvas` | words and boxes on a grid of large pixels |
| Nightpatch, Gapworks | their own `ui.rs` | a `Page`; a `Pen` |

They share what is generic. Anything else that a second one could use belongs there too:

| | |
|---|---|
| Moving in menus, held directions, prompts by device, rebinding | `oz_input` |
| The right size in any window | `oz_shell::fit` |
| Can this be read? | `oz_core::legible` |
| Leaving, the loading screen, what to call the way out | `oz_shell::{Leave, quit_label}` |

## A screen in ten rules

1. **One thing to do on it**, and it is chosen already when the screen opens. Whoever presses South
   again and again ends up playing.
2. **Seven entries or fewer.** More become tabs, or a page of their own. The usual first, the
   dangerous last, the way out at the very end.
3. **Say what happens, with a verb:** OPEN A ROOM, not NETWORK. No word a player would not use. If it
   needs explaining, one line at the side while it is chosen, not a dialog.
4. **The same way back everywhere:** East, Escape and right click go one step back, never two, and
   what was chosen there is chosen still. Only from the main menu does it leave.
5. **What is chosen can be told by more than its color:** filled *and* edged, or larger, or marked.
   Around one man in twelve cannot tell red from green: teams and warnings need a shape or a
   word as well.
6. **What cannot be chosen says why**, in its place: AFTER LEVEL 4, ONLY THE HOST. Do not hide it.
7. **Ask only before something that cannot be undone,** and name it: DELETE THE COURSE "HILL"? The safe
   answer is the one chosen. Better still: do it, and offer UNDO.
8. **Show that something goes on** when it takes over half a second, and let people leave
   meanwhile. What fails says what to do next, not what went wrong inside.
9. **Nothing is lost.** Settings count at once and are kept without a SAVE. A half-written text is
   there after BACK.
10. **An empty list is an invitation:** NOTHING HERE YET, and the button that changes it.

## Reading

* Screens are drawn for a size (`oz_shell::fit::DRAWN_FOR`, 1280 x 720) and grow with the window. Sizes
  below are in those pixels. Look at every screen at **1280 x 720, 1280 x 800** (a handheld) **and
  something very wide**.
* No writing under **13** (`legible::LEAST_PIXELS`). Words to read 16 to 18, entries 18 to 24, titles 34
  and more. Three sizes on one screen are plenty.
* Contrast of **4.5** for writing, **3** for large letters, bars and edges. Every kit has a test
  (`everything_written_can_be_read`): add your color to it. Do not judge by eye on your own screen.
* Over the world, writing stands on dark glass that keeps out at least 0.7 of it, or has a hard
  shadow. Try it over the brightest sky and the whitest wall.
* CAPITALS for short words. More than two lines read better otherwise, so be short.
* Numbers that change (clock, ammunition, money) stand still: right-aligned, or each digit as wide as
  the next. A HUD that trembles is not read.
* Leave room: words in another player's name, room code or language are longer than yours.

## The HUD

* The middle is for the game. What is needed at a glance stands at the edges, always in the same
  place; what is needed now comes near the middle, and goes again.
* It shows what changes a decision. Health at full and nothing around? It may fade.
* Say it twice where it matters: damage is seen at the edge, heard, and felt. No information only by
  sound, and none only by color.
* A mark over the world is placed in **percent**, from `world_to_ndc`. If you need pixels, divide by
  `UiScale`: the crosshair of Iron Town once showed a wrong spread to all who had made their HUD larger.
* What lies over what has a name: `oz_client::layers`. Never write a bare `GlobalZIndex(37)`.

## Pressing

* Every press is **heard and seen in the same frame**, also the ones that do nothing (a dull sound, the
  reason). If the work takes longer, the button still answers at once.
* A list with things that belong in groups beside it (teams, decks): `View::board` of `oz_arcade::ui` draws columns of cards, and
  the cursor goes over with right or the bumpers. A game fills it with `Game::board`.
* Move with stick, D-pad and arrows (`oz_input::nav` repeats held ones and has the times). From the last
  entry one gets to the first. Left and right change a value where it stands.
* Whoever came by keys or controller finds one thing chosen, on every screen, and on the way back what
  was chosen before. Where the choice is where the pointer is (Gapworks, Nightpatch), it may only be put
  there once the buttons have stopped moving: see `Hops` in `gapworks/src/drive.rs`.
* The mouse chooses by hovering, and the pointer hides while a controller is used. A list must not
  scroll by itself under a pointer that is standing still.
* Something to click is at least 34 high, with a gap to the next.
* Prompts come from the binding, never from a string: people rebind, and SOUTH is A, CROSS or B.
* Text without a keyboard: every field needs letters to pick with the stick. Try to type a name
  with a controller only.
* Holding is for what is dangerous, and shows how long. Whatever has to be held or pressed fast needs
  a setting that makes it a single press.

## Motion

* Opening 0.12 to 0.2 seconds, and it can be used from the first of them. Nobody waits for an
  animation twice.
* Ease out: quick at first, then settling. Closing is quicker than opening.
* One thing moves at a time, to say something: this is new, this is where it went.
* Shake, flashes and big swings obey their settings. Nothing flashes more than three times a second.

## The first five minutes

* From the start of the program to playing: two presses, no account, no question that has a good
  answer already (language, quality, name).
* Teach by letting it happen: one thing, at the moment it is of use, gone as soon as it was done. Text
  before playing is not read. HOW TO PLAY is for looking things up.
* The first failure costs seconds, not minutes, and START OVER is the thing chosen.
* After a win, NEXT is chosen. After a loss, AGAIN.

## Settings

* Every row says in one line what it does **for the player**: "FEWER PIXELS WHILE IT IS SLOW", not "DYNAMIC
  RESOLUTION SCALING".
* It shows its effect at once, behind the menu if it is about the picture.
* A usual value that is right for most people, and one press back to it.
* What has to be there: AGENTS.md, first list. Also: size of writing, shake, flashes, hold or
  press, each volume.

## Checking it

A screen is not done before you have looked at it. Both ways make pictures without hands:

```bash
OZ_SCRIPT="wait 2; shot title; key ArrowDown; key Enter; wait 1; shot next" OZ_SHOTS=/tmp ledge
```

or, for any game, start it on a display of its own and press real keys:

```bash
xdotool key Return; import -window root /tmp/now.png
```

(Give the window the focus first, see [PERFORMANCE.md](PERFORMANCE.md).)

- [ ] Reached, used and left with the controller only; then with the mouse only; then keys only.
- [ ] 1280 x 720, 1280 x 800, 3440 x 1440, and with the size of writing at its largest: nothing cut
      off, nothing over something else.
- [ ] Over the brightest and the darkest place of the game.
- [ ] In gray (`convert now.png -colorspace gray`): is it still clear what is chosen?
- [ ] The longest name, the longest key ("LEFT SHOULDER"), no entries, a hundred entries.
- [ ] With the connection gone, the file missing, the controller pulled out.
- [ ] Every press is heard. BACK goes one step back.

Walking through all games with only the keyboard once found, in an hour: a game without its name on its
first screen, a menu that did not know the arrow keys, and an Enter that worked once and never again.
None of them shows in a test or in a picture of one screen. Press more than one key.

## Known to be wrong

Fix one when you pass it, and take it off the list.

* Slipstone's level editor writes in 9 to 12 pixels; so do a few labels of Iron Town's HUD (supplies, map
  letters, streak keys: 11).
* Gapworks' workbench needs a window 1600 wide, so on a handheld its writing is small (11 pixels). Its bars
  would have to be fewer.
* Nightpatch's HOW TO PLAY is a page of small writing before one has played.
* Gapworks' settings are sentence case, all other games' capitals.
* There are five kits. New work goes to `oz_arcade`; what the others have better should move there.
