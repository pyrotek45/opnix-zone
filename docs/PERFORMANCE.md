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
