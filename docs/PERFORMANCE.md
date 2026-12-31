# What a frame costs, and what was learned about it

For whoever changes how something is drawn. Add to it whenever you learn something: a page of
measurements saves the next one a day. The parts themselves are described in
[ARCHITECTURE.md](ARCHITECTURE.md), "Drawing smoothly".

The aim: **everything on, on a weak computer.** The best settings are the usual ones. When a machine
cannot keep up it draws fewer pixels by itself (KEEP IT SMOOTH), and nothing else changes. That is
worth another 15 to 25 % at 1280 x 720; larger windows have more pixels to give up.

## Measuring

```bash
cargo build --release -p opnix_zone --features profile
tools/bench.sh /tmp/before            # every game, or: tools/bench.sh /tmp/before ledge gapworks
```

One line for each game, and in the folder a picture and the whole profile. Then change something,
measure again, and **put the two pictures side by side**: a quicker frame with something missing is
the usual way to be wrong.

* The number to compare is **milliseconds of work**: the time all processors together spent on a
  frame. Without a graphics card that is the drawing too. It hardly minds what else is running;
  the milliseconds "each" do. Readings of the same program differ by up to 5 %.
* `ms on the graphics card` in the logs says which *pass* it is. Look there first. In every game but
  HUSH the drawing was more than nine tenths of the frame, and all systems of the game together
  a few milliseconds.
* The software renderer (lavapipe) is not a graphics card. It makes too much of many triangles and of
  MSAA, and too little of memory: large targets and many passes hurt a laptop's chip more than
  it shows. What helps on both is fewer pixels lit and fewer passes.
* `OPNIX_LIGHT=whole` draws with Bevy's own light, to compare with `swift`. `OPNIX_SHARE=0.5` draws
  the world with half the pixels each way.
* A game that plays a script fakes `Time<Real>` too. Measure with `std::time::Instant`.
* A scene is still loading for ten seconds or more here. `bench.sh` waits until readings agree;
  look at the picture before you believe a number, black ones are quick.

To compare with an older version, use a second checkout with the same target folder, and do not
edit the first while it builds:

```bash
git worktree add --detach ../before <commit>
```

Faster builds while trying things (not for a release):
`CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_INCREMENTAL=true`,
and `mold` as the linker. On a bare Ubuntu it needs `libwayland-dev libasound2-dev libudev-dev
libxkbcommon-dev libxkbcommon-x11-dev`, and to run without a screen `mesa-vulkan-drivers xvfb imagemagick`.

## Where it stands

Milliseconds of work for a frame of 1280 x 720 at the best settings, on four processors and no
graphics card, before and after the first round of this:

| | before | after | what did it |
|---|---|---|---|
| Shelf | 1190 | 540 | lamp shadows take turns, FXAA for MSAA |
| Slipstone, a race | 810 | 480 | FXAA for MSAA, depth first, swift light |
| Reflex | 970 | 600 | the same |
| Ledge | 1810 | 630 | the same |
| Starbreak | 1200 | 450 | the same |
| Nightpatch, GOOD (the usual) | 2470 | 1050 | the same, and lamp shadows take turns |
| Nightpatch, EVERYTHING | 2470 | 2140 | keeps MSAA until the machine falls behind |
| Gapworks | 1500 | 1070 | plainer blur and occlusion that look the same, three cascades for four |
| Iron Town, horde | 910 | 760 | swift light, plainer occlusion, smaller bloom |
| Iron Town, lobby | 720 | 570 | the same |
| Hush | 220 | 220 | nothing changed: it was made for this |
| Faultline, a base at eight minutes | 960 | 775 | depth first, the dark drawn only where it is dark |
| Faultline, LOWEST | 415 | 335 | `Light::Short`, as there are no shadows |

## What was learned

**Light.** Bevy looks up a lamp's shadow before it asks whether the lamp reaches, and works out
highlights of a sun behind the wall. `swift` asks first: a tenth to a quarter off a whole frame for
the same picture. It patches the text of Bevy's shader and has a test that fails when Bevy
changes that text. With clear coat, glass or light maps a material still goes Bevy's slow way, so
do not put a clear coat on what covers the screen.

**Depth first.** `DepthPrepass` on the camera means only what is seen gets lit. Bevy does not
draw solid things from front to back, so without it walls behind walls are lit in full. Large gain
where rooms are full; a loss where there are many triangles and little behind other things (the
shelf goes without). Seen from high above, with little behind anything, it still won a tenth in Faultline:
measure, do not guess. And look whether it is really there: `oz_arcade` asked for it when it started and
took it away with the occlusion a moment later, so for a while no game on it had any.

**MSAA is the dearest setting there is.** Four samples with HDR doubled the main pass, in Nightpatch
nearly tripled it. FXAA costs a tenth of that and looks the same on walls and roofs. Where it
fails: bright lines thinner than a pixel (cables, strips of light) fall into dashes. Make those a
little thicker, or keep MSAA for the best setting and let it go first when the machine falls
behind (`nightpatch::app::edges`). There is no two-sample MSAA everywhere: asking for it crashes.

**Every threshold needs two values.** What is chosen anew each frame (which version of a model, which
few lamps are lit, how small the picture is) flickers when it stands at the limit. `lod` keeps a version
until the thing is a tenth past the edge, lamps fade by how near they are to being left out, and `pace`
waits forty times as long after a step up that failed. In Cold Start that was most of the flicker.
Four-sample MSAA there (SMOOTH EDGES, off by default) took about 13% more on the software renderer,
measured on a busy machine and never on a real GPU.

**Shadows.** Every lamp with shadows draws all it shines on again, a round one six times. `turns`
draws them only when due. For the sun it is cascades times triangles; three were as good as four.
Things that throw no useful shadow should carry `NotShadowCaster`.

**Bloom** is mostly its two largest steps. `swift::glow` makes it from 360 lines instead of 512: a
third off, and no difference to be seen.

**Occlusion (SSAO)** at `Low` looks the same as at `High` in these games, for less than half. A good
part of it is there at any quality, so turning it off is still a saving.

**Depth of field**: `Gaussian` for `Bokeh` is half, and in Gapworks nobody can tell.

**A sheet over everything costs as much where it is clear.** Fog of war was one see-through sheet over
the map: 47 of 260 ms, most of it to blend nothing with nothing. In pieces of 8 tiles, of which only those
with something to show are visible, it is 15, and not a pixel is different. The same goes for tints, water
and haze.

**An image that is touched is sent again.** `Assets::get_mut` marks it as changed even if every
byte is what it was. Work it out beside it, compare, and touch it only when it differs.

**A picture for the world and one for the words.** The small picture has the format windows have
(`Bgra8UnormSrgb`), or every pipeline is made again when it first turns small, and the screen is
black meanwhile. Changing MSAA, HDR or the shadow filter while playing does the same: choose moments.

**Try the automatic part on something really slow.** For long `Pace` took every frame over a quarter
of a second for a hitch, so the slowest machines of all were never helped. The software renderer is
such a machine: start a game as a player would (no script, `vsync=false` in `shared.txt`,
`OPNIX_PROFILE=3 RUST_LOG=warn,oz_engine=debug,oz_client::pace=debug`) and it says what it chooses. Under
Xvfb no window has the focus, and then nothing is judged: `xdotool search --onlyvisible --name . windowfocus`.
It also has to count frames, not only seconds, before it believes a change: at three frames a second
the next ones were asked for before it. And a step has to be large enough to be measured.

**Low settings must be cheaper.** Gapworks' LOW put MSAA on. Look at what each step really does.

**Meshes** are mostly given to the graphics card and gone from memory: asking one for its
vertices then panics. Count on `RenderAssetUsages`.

**A page of words is drawn on the processor**, one point at a time. Full areas are most of it:
`Canvas::rect` fills whole rows at once, which took a quarter off a page of HUSH's guide (now 2.7 ms
at 640 x 360). A page that `covers` the world has the world behind it drawn only now and then.
* Cold Start: a foe that finds no way searches all there is, and did so again every 0.7 s: with a few of them by one
  shut house that was up to 16 ms in a step. Whoever found none now waits 1.8 s. Looking more closely at narrow
  stairs is only cheap because `Places::looks_free` asks once for the whole metre before anybody walks it.

## The thread that makes the pictures: Cold Start

Somebody with a good graphics card called it laggy, and rightly: the card had nothing to do with it. `COLDSTART_GAUGE`
plays without a window at the pace of a clock and says what each picture took on the main thread, part by part, and what was
in the worst ones (`oz_core::cost`, `oz_engine::cost::timed`). It reads the processor time of the thread, so another
program that is busy does not count. `tools/bench.sh OUT coldstart` asks for the usual ones.

Milliseconds of the main thread for a picture (mean / one in a hundred / worst), and pictures over 8 ms:

| | before | after |
|---|---|---|
| standing in the city | 7.7 / 9.5 / 13.2, 194 of 480 | 2.9 / 3.8 / 4.0, none |
| running through it | 10.1 / 21.2 / 27.1, 818 of 900 | 3.1 / 5.1 / 5.9, none |
| a fight with 25 | 9.4 / 21.2 / 32.4, 1296 of 1500 | 4.3 / 8.0 / 11.1, 7 to 21 |
| driving as fast as the car goes | 3.4 / 7.5 / 17.9, 57 of 7200 | 2.8 / 4.6 / 8.1, 1 of 7200 |
| the same, with a guest | 3.3 / 6.9 / 17.5, 9 of 2400 | 2.9 / 4.5 / 5.7, none |
| the same, as the guest | 3.2 / 5.9 / 8.5, 1 of 2400 | 2.9 / 4.0 / 4.6, none |
| the fight, with a guest | 9.7 / 21.6 / 32.0, 1075 of 1200 | 4.2 / 7.0 / 7.7, 0 or 1 |

Measured on a machine with twice as much to do as it has processors for. Even the processor time of one thread grows
then, by a third or more, and now and then every part of a picture takes five times as long at once. In several drives
of three minutes 3 to 8 pictures of 10,800 were over 8 ms, and hardly ever the same ones: look at which come back.

What a graphics card is asked for, on the whole (at most):

| driving | before | after |
|---|---|---|
| given to it for a picture, without words | 227 KB (8.4 MB) | 88 KB (1.2 MB) |
| draws in sight | 268 (797) | 258 (841) |
| triangles in sight, and in shadows | 174k, 266k | 211k, 262k |

The draws and triangles were never too many, and are what they were: more of the land is there in time. One material for
all of the land lets the engine put hundreds of draws into one call. With 25 to fight, a host sends 50 KB a second to
each guest, and a guest 3; before the numbers were packed (`oz_net::small`) both together were 90.

What did it, the largest first:

* **A shape is made once, not to ask something about it.** `touch::draw` built the whole model of everything one can touch
  near by, each picture, to find out that most of them have nothing over them: 4 to 7 ms. Now that is asked by itself.
* **What takes long is done a little at a time.** One search for a way looks at up to 1500 places, about 40
  microseconds each: 10 to 26 ms at once. `path::Search` can be left and gone on with; a step looks at 45 in all
  (`LOOKS_A_STEP`), whoever asked. A foe goes on as before until its way is there.
* **Look up once what one asks several times.** `Places::walk` asked for what stands near by at each quarter of a metre.
* **Land is given to the graphics card bit by bit.** A new piece of land is some hundred meshes, up to 16 MB in one picture.
  They are made on another thread with all their coarser versions, and `oz_engine::lod::Waits` hands them over, the
  nearest first, at most a megabyte a picture. One piece of land a picture is hung up, and the one one drives toward
  comes first. While the screen is black nobody waits: all of it goes at once.
* **Bevy copies a mesh that may still be asked for.** `RenderAssetUsages::RENDER_WORLD` alone moves it instead; its box
  has to be known before then (`Aabb` and `NoAutoAabb`).
* **Writing a save is for another thread** (`saves::Writer`); only putting it together is done at once.
* **A material that is written is sent again**, even if nothing changed in it. The sky wrote five a picture. And a sky
  layer nobody sees still covers every pixel: it is hidden now.
* **The sheet of words is sent in pieces**, those rows that changed: the compass on top and the numbers at the foot
  used to take everything between them along (`present::Picture`).

**The clock is wrong, not the picture.** The time between two pictures is measured up to a millisecond off. On a 240 Hz
screen that is a quarter of a picture, and everything that moves would shiver by that much. `Even` in Cold Start's client
evens it out and still lets a real hitch through; `glide` draws what moves between two steps of the rules. A test goes through 60 to
240 Hz with a clock like that and wants each picture within 5 % of an even walk.

**Watching how a machine keeps up has to stop while something loads** (`Worth::rest`), or a long loading screen is taken
for a slow machine and the best look is gone before anybody saw it.

**A test for speed that a busy machine does not fail** counts work: how often memory is asked for, how many hard things
are asked whether they are in the way, how many models are made (`cost::count`). See `games/coldstart/tests/budget.rs`.

## Ideas not tried yet

* Gapworks: a quarter of the frame is triangles (380,000, drawn five times). `oz_engine::lod` for its
  scenery, or fewer corners on bushes far off.
* Occlusion at half size, for the shooters and Gapworks.
* Nightpatch: a dozen small lamps along the light strip, each for every pixel near it. They could be
  baked, or be fewer.
* `oz_client/src/surfaces.wesl` makes two kinds of noise for each pixel; a texture would do.
* Iron Town's great battlefields draw some 900,000 triangles, each twice (early for the depth, then lit):
  a third is solid walls and floors, which have no plainer version (`statics.rs`, `Tier::Solid`), the rest
  land and large props. `OPNIX_FRAMETIME=5` prints who has how many. It is most of a frame for the
  software renderer; how much for a real card nobody has measured.
* Everything here on a real, weak graphics card.
