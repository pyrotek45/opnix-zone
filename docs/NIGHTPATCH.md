# Nightpatch: the plan

A studio you share. Build a room, fill it with racks, desks, tape machines and plants, patch it
all together with cables, and make real music in it with friends. An original game on the Opnix
Zone framework; players are Iron Town's television-headed robots.

## What decides everything else

1. **Everybody runs the whole studio.** Only what people *do* goes over the network (a knob, a
   plug, a key, a placed sofa), never audio. Each machine makes all the sound itself, at full
   quality, and mixes it for its own player's ears.
2. **Everything that makes or takes sound is a module with jacks.** A filter in a rack, a mixer
   on a desk, a tape machine and a loudspeaker are the same kind of thing (`oz_rack::Def`), so any
   jack can be patched to any other, across the room.
3. **Sound only leaves through the air or a pair of headphones.** Loudspeakers and acoustic
   instruments stand somewhere, face somewhere and are heard from where you stand. Headphones
   plugged into a headphone station carry exactly what that station is fed.
4. **The host decides.** Changes are `Op`s the host checks, numbers and passes on. Your own hand
   on a knob or key is heard at once.
5. **Adding a module is one entry.** Its panel, jacks, lights, label and help come from the entry.

## Parts

| Where | What |
|---|---|
| `crates/oz_rack` | Pure Rust, no Bevy, no sound card: module catalogue, DSP, patch graph, tape reels, speakers in a room, headphones |
| `games/nightpatch/src/studio.rs` | The studio as data: room, things, cables, players; every change is an `Op` |
| `games/nightpatch/src/lead.rs` | Cables in the hand: taken out of a jack, plugged in, put back or taken away |
| `games/nightpatch/src/session.rs` | Hosting, joining by code, late joiners |
| `games/nightpatch/src/sound.rs` | The sound card and what the engine is told |
| `games/nightpatch/src/things.rs` | The catalogue: adding a piece of furniture is one line here and a shape in `build.rs` or `more.rs` |
| `games/nightpatch/src/{panel,build,more,room}.rs` | Panels, furniture, the room |
| `games/nightpatch/src/outside.{rs,wesl}` | The nine places outside: shapes, and a shader for sky, city, ground, water and leaves |
| `games/nightpatch/src/show.rs` | Living pictures (televisions, boards, the dance floor), stage lights, the mirror ball |
| `crates/oz_rack/src/time.rs` | Which modules have a tempo and a play button, SYNC jacks, following a clock that is only a voltage |
| `crates/oz_rack/src/{score,modules/computer}.rs` | A song: patterns, tracks and what they do to their notes, and the box of jacks that plays it |
| `games/nightpatch/src/computer.rs` | The studio computer's screen and working at it. Every button is an entry in `buttons()`: drawn from it and hit by it |
| `games/nightpatch/src/shared.rs` | What people do together at one thing: a song, a game, a cabinet, and whose turn it is |
| `games/nightpatch/src/{tables,together}.rs` | Rules of the board, card and dice games and darts; sitting at them |
| `games/nightpatch/src/{cabinet,arcade}.rs` | Rules of the arcade games and pinball; playing them, alone or by twos |
| `games/nightpatch/src/tumble.rs` | What is solid: furniture that moves over, and things that fall, bounce and come to rest |
| `games/nightpatch/src/shots.rs` | Drives the game from a script, for pictures |
| `games/nightpatch/src/pad.rs` | Controllers: buttons become the keys and clicks the rest listens to; focus in menus; keys given other jobs |
| `games/nightpatch/src/midi.rs` | MIDI keyboards and controllers, and what they are linked to (saved beside the studio as `.midi`) |
| `games/nightpatch/src/showcase.rs` | The corner of a studio on the shelf with all games |
| `games/nightpatch/src/hands.rs` | Pointing, turning, plugging, playing, placing |

Signals are volts, as on real racks: audio about 5 V each way, pitch 1 V per octave from C4,
gates 0 or 8 V.

## Time and power

There is no clock for the whole room. Every module that has a tempo has a `Beat` of its own in the
engine, set by `Op::Run` (one machine) or `Op::Play` (all that have power, from the top, in one go).
A cable in SYNC or CLOCK hands over the beat of what it comes from, exactly, down a chain; ticks from
anything else are counted. `Studio::starter` says whose play button counts for a thing. The host sends
where the beats are twice a second (`Down::Beats`) and guests lean a little faster or slower.

`Op::Switch` is power: 12 ms of fading, then the module costs nothing. Modules hang on the switch of
their case (`Studio::powered`).

## The studio computer

It makes no sound. Its box has MIDI, PITCH, GATE and MOVE for each of eight tracks, and CLOCK and
START. What a cable goes to is what a track is: its name, its drums, and its knobs, which the screen
turns with the same `Op::Param` a hand uses. The song is `score::Song`, worked out tick by tick by
everybody's own engine; edits are `Say::Song`. One person has the mouse (the first in the queue).

The screen is 1280 x 800 points. `Screen::paint` paints a part again only when what it shows has
changed, and hands back the rectangles that did: only those go to the picture on the monitor, on
televisions and on projectors. To look at the pages without the game:

```bash
NIGHTPATCH_SHOTS=/some/folder cargo test -p nightpatch pictures -- --ignored
```

## Solid things

`tumble::solids` gives the boxes a thing is made of; a table is only its top, so chairs go under.
Carried furniture is pushed aside until it is clear (`make_room`). What is light (`tumble::light`)
is thrown with `Op::Fly`: everybody works out the same flight to look at, and whoever let go says
with `Op::Rest` where it ended up. Two things that are both in the air do not meet.

## Outside

`outside.rs` makes shapes (terrain, towers, trees of leaf cards) and `outside.wesl` works out every
point of them: rooms behind the windows of the city, traffic, clouds, grass, waves, craters. One
[`Scene`] per place holds the sun, the sky's three colours, the clouds and how far one sees; a new
place is one line in `look()`, one arm in `raise()` and, if its ground is new, one in `ground()`.
Outside is on a render layer of its own, so the catalogue's little photo studio never draws it.

## Pictures

The game drives itself from a script. A frame is a thirtieth of a second however long it takes:

```bash
NIGHTPATCH_START=1 NIGHTPATCH_SIZE=1280x720 NIGHTPATCH_SHOTS=out \
NIGHTPATCH_SCRIPT="look -4.6 1.75 3.4 35 -4 80; wait 1.5; shot lounge" \
cargo run --release -p nightpatch
```

Steps: `pad south 0.5`, `stick lx ly rx ry` (a made-up controller), `midi 176 21 90`, `wait`, `ready` (until everything
is there to be drawn: use it before a picture or `bench`), `bench 20 name`, `look x y z turn tilt width`, `free`, `key`, `hold`, `type`, `move`, `press`, `release` (`press right`), `jack 3` (up to a jack with a cable in it; `jack 3 out`),
`shot`, `start 1` (into another of the first studios, from inside this one). `NIGHTPATCH_START` picks one of the first studios, `NIGHTPATCH_OUTSIDE` a place to look at
from an empty room, and `NIGHTPATCH_WGSL` a shader file to try without building again.

## Fast enough for anybody

What was slow, and what is done instead. Measure with the `bench` step in `shots.rs`,
`OPNIX_PROFILE=2` (feature `profile`), and `how_hard_the_sound_works` and
`how_many_modules_there_can_be` in `sound.rs`. **GOOD has to look as it always did**: lay a picture of
before beside one of after, and take nothing away that can be seen.

* **A picture of its own size** (`picture.rs`). The world is drawn to a picture that is as large as
  the machine keeps up with, and laid under words and menus that are always sharp. SHARPNESS is
  AUTO or a share of the window. If the fewest pixels are still too many, QUALITY goes to LIGHT by
  itself. The settings say what draws and how fast.
* **Light worked out beforehand** (`light.rs`). Lamps, ceiling, strip, sky and sun are worked out
  on a grid, with shadows and what the walls give back, on other threads whenever something that
  matters changes. Only a few screens and stage lights shine for real. What is shiny asks the lamps as well, for
  their highlights alone (`oz_engine::lean::GLEAM`). With EVERYTHING they all do all of it.
* **The outside painted once** (`panorama.rs`): six pictures from the middle of the room. Rain, snow
  and fish still move. With EVERYTHING it is really there.
* **One go for each thing** (`shape.rs`). Matt, satin, gloss, metal and wood share a mesh: every corner
  says what it is made of (`oz_engine::lean::finish`), so a rack is drawn once and not five times.
* **Old cards** (`oz_shell::draw`, `oz_shell::card`). Without Vulkan the picture is drawn with OpenGL,
  begun with LIGHT and few pixels. The glow round lamps is left out there. Try it with `WGPU_BACKEND=gl`.
* **Simple shading** (`oz_engine::lean`) and **less of what is far** (`oz_engine::lod`).
* **Sound on many processors** (`oz_rack::crew`). Each module plays a whole buffer in one go, and
  those that do not hear one another play at the same time once a patch is heavy; cables in a circle
  keep their modules together. It is the same to the last bit however many help, and there is a
  test for that. A thousand modules is the most a studio takes (`oz_rack::SLOTS`).
* **Sound that rests** (`oz_rack::graph`). What is silent, with nothing coming in, or hangs on
  nothing one can hear or see, runs eight times coarser until something comes in. Never call `exp`,
  `exp2`, `tan` or `floor` for every frame of sound: `oz_core::quick` has quick ones. The settings
  say how much of its time the sound takes.
* What is across the room or behind one's back is looked after less often.

## Not there yet

* Voice chat.
* Going outside: the places are for looking at.
* Real MIDI devices and controllers of every make: the code for them is tested with made-up ones.
* Frame rates have only been measured on a processor that draws by itself, never on a real graphics card.
