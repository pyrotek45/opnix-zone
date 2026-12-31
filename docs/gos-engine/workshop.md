<!-- Made by `cargo run -p gos-engine -- docs` from the code. Change the code, not this. -->

# The workshop

What is made besides nodes. Each is one readable file in the project's folder: `scenes/`, `scripts/`, `models/`, `sprites/`, `sounds/`, `songs/`, `tiles/`.

## Models

Pieces: block, ball, rod, cone, gem, ring, wedge, tower, spun, outline, tube, sheet. Made of: `plain`, `brick`, `concrete`, `corroded`, `sheet`, `tread`, `panel`, `grime`, `planks`, `ground`, `plaster`, `chipped`, `tiles`, `fabric`, `foliage`, `stone`, `sandstone`, `glyphs`, `asphalt`, `sand`, `lino`, `grain`, `enamel`, `soil`, `paper`, `snowpack`, `ice`, `basalt`, `thatch`, `logs`, `cobble`, `marble`, `turf`, `adobe`, `redrock`, `bamboo`, `crag`, `strand`, `litter`, `scree`.

A model can be flat (PAPER): its pieces lie in layers and are seen from the side. A `sheet` is a piece with a sprite on it, cut out along its pixels, and a key of a movement can change which picture of the sprite is seen. PUPPET, where sprites are drawn, makes a flat model of what is drawn apart.

## Sprites

Pixels are written as letters, `0123456789abcdefghijklmnopqrstuvwxyz`, one for each color; a dot is nothing.

## Sounds

A sound is up to a few layers, each with these. To begin with: `coin`, `jump`, `land`, `hit`, `hurt`, `shoot`, `boom`, `step`, `click`, `power`, `win`, `lose`.

| Property | Holds | Usually | |
|---|---|---|---|
| `wave` | "square" \| "saw" \| "sine" \| "triangle" \| "bell" \| "noise" | "square" | What swings: a hollow square, a bright saw, a clean sine, a soft triangle, a struck bell, or noise. |
| `pitch` | number, 20 to 8000 | 440 | How high it starts, in hertz. For noise, where its color is. |
| `slide` | number, -240 to 240 | 0 | How it goes up or down, in half tones a second. |
| `leap` | number, -24 to 24 | 0 | Jumps by so many half tones... |
| `leap_after` | number, 0 to 1 | 0.08 | ...after so many seconds. |
| `after` | number, 0 to 3 | 0 | When it begins, in seconds. |
| `rise` | number, 0 to 2 | 0 | How long it takes to be loud. |
| `hold` | number, 0 to 3 | 0.05 | How long it stays loud. |
| `fade` | number, 0.005 to 4 | 0.2 | How long it takes to be gone. |
| `wobble` | number, 0 to 12 | 0 | How much it trembles, in half tones. |
| `wobble_rate` | number, 0.1 to 40 | 7 | How often a second. |
| `grit` | number, 0 to 1 | 0 | How rough and broken it is. |
| `volume` | number, 0 to 1.5 | 0.6 | How loud. |

## Songs

Eight bars of eighth notes: `1` to `7`, `a` to `g` an octave up, `-` holds, `.` rests.

* Scales: `major`, `lydian`, `minor`, `dorian`, `phrygian`, `mixo`, `harmonic`
* Voices: `saw`, `bell`, `pluck`, `square`, `string`, `organ`, `flute`, `brass`, `marimba`, `chip`
* Drums: `soft`, `house`, `wave`, `half`, `factory`, `trance`, `break`, `funk`, `disco`, `trap`, `drums`
* Under it all: `warm`, `choir`, `organ`, `glass`

## Tiles

Forms: full, half, plate, ramp, post, fence, cross.
