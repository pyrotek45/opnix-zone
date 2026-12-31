# Checking a game

How to find out whether a game is good, and not only whether it compiles. Everything here was written
down because it once found something real. Use it on what you made, and on what is already there.

## 1. Play it

- **From the title**, with a new life, on the way a player goes. Scenes set up by a script hide what is
  wrong between two screens.
- **Without a person**: most games here take keys from a variable, take pictures by number of frame
  (`OPNIX_SHOT`, `OPNIX_FRAMES`, `OPNIX_SIZE`) and some have a bot. COLD START's are listed at the end of
  its README.
- **Prove that it can be won.** A bot that may only do what a player may (no jumping about, no gifts, no
  setting of health) plays from a new life to the ending, with several seeds. A way from the first
  chapter to the last that nobody has walked is broken until shown otherwise.
- **Prove each piece of content.** Every quest, event, enemy, place and item is met, used and ended at
  least once, through its real buttons. Walk the enum (`Thing::ALL`), so that a new one cannot be forgotten.
- **A picture of each** thing that was added, looked at by you: is it lit, readable, inside its box, not
  hidden by its own title, not glowing without a reason?

### What goes wrong with light and looks

- **Near things burn out.** Stand a step from a wall, a foe and a lamp. A light needs a size
  (`SpotLight::radius`, `PointLight::radius`), or what is right beside it is white and all else black.
- **The far edge.** Look along the land: a hill has to end in the colour of the sky behind it. If the fog's
  colour changes, the sky over the horizon has to change with it (`Veil` in COLD START's `sky.rs`).
- **Repeats.** Look along a long wall. What has no courses or boards is `Surface::loose` in
  `oz_core::texture`: the shader then lays it down in shifted patches.
- **Relief on what is flat.** A line in a texture that also changes the height is a rope once a low light falls
  on it.
- **Words** need to be lighter or darker than what they are on, not only of another colour.
- **Shaders** are only made when they are first drawn: one that is wrong shows as things that are missing,
  and as `ERROR` in the log. `cargo test -p oz_engine every_shader` reads them all.

## 2. Look it over, thing by thing

Do this for everything that is new or was changed, one picture each, before you say that it is done. A picture
taken is not a picture looked at: open it, enlarge it, and answer each line. Then write the test, so that nobody has to
look again: the last column names one here to copy.

| | What to look for | How to find out | A test to copy |
|---|---|---|---|
| **It fits** | Nothing is cut off, runs over its box or out of the window; no line breaks in the middle of a word | The longest word, name and key there is, the largest size of writing, 1280 x 720, 1280 x 800 and very wide; with the first and the last of a list chosen, and with as many entries as there will ever be | `every_scene_is_in_view_whichever_is_chosen` (`opnix_zone/src/shelf.rs`), `every_lesson_fits_and_names_real_buttons` (Cold Start `hud.rs`), `every_panel_fits_and_nothing_overlaps` (`oz_rack/tests/all.rs`) |
| **Fonts** | One family, three sizes, none under 13 pixels, every letter there (no empty boxes), sharp and not stretched | Write every sign the game uses, numbers and `%:'!?-` too; enlarge the picture four times | `every_letter_is_there_and_has_an_inside` (`oz_core::letters`) |
| **It can be read** | Contrast 4.5, 3 for large letters, over the brightest and the darkest place | `oz_core::legible`, and the picture in gray | `everything_written_can_be_read_over_the_brightest_sky` (`oz_arcade::ui`) |
| **Alignment** | Edges on one line, the same gap everywhere, icon and word on one height, middle is the middle, columns do not move when numbers change | Lay a line over the picture (`convert a.png -stroke red -draw "line 200,0 200,720" b.png`); compute places from one constant, not each by hand | `every_panel_fits_and_nothing_overlaps` |
| **Nothing over something else** | Two texts, a HUD over what it talks of, a hint under a menu | Everything on at once: hint, message, timer, boss bar, map | the same one: every pair of boxes |
| **Light** | Is there a source, a color, a dark side? Neither black nor burnt out? A thing at night and at noon, near and far? | One step from the lamp, from the wall, in the darkest corner; turn each lamp off once and see whether it did anything | see *What goes wrong with light and looks* above |
| **Clipping** | A hand in a wall, a foot in the floor, a hat through a roof, a gun through a chest, a branch through a window, the camera inside something | In every pose, at **every moment** of a motion, not only at its ends; the thickest armor, the tallest player; back up to a wall | `arms_do_not_go_through_chest_or_head`, `nothing_goes_into_the_ground_and_who_lies_there_lies_on_it` (Cold Start `sheet.rs`), `nobody_goes_through_anything_getting_in_or_out` (`rides_tests.rs`), `nobody_clips_into_it` (`oz_client/src/war/board.rs`) |
| **Floating** | A gap under a foot, a lamp, a chair; a shadow that begins beside its thing | Look along the ground, from the side, low | `what_is_laid_on_a_wall_stays_on_it` (`oz_engine::lod`), `walkable_structures_meet_the_ground` (`oz_core::worldgen`) |
| **See-through** | A wall that is not there from the other side, a hole at a corner, the inside of a body when one stands close, sky through a floor, glass that hides what is behind it | Walk round it, go inside it, look up and down and from very near; put it before something bright red | `box_faces_wind_outward` (`oz_client::art`), `the_ground_has_no_cracks_and_the_roads_are_level` (Cold Start `world.rs`) |
| **Flicker** | Two faces in one plane, things that jump between two states | Moving, near and far (part 3) | `no_map_flickers`, `no_gun_flickers` (`oz_core::flush`) |
| **Hitboxes** | Shots hit what is **drawn**, and a hand's width beside it they miss; in every pose, for every kind, also seen from above and behind | Lines at random from all sides at the drawn triangles **and** at the hitbox: both have to say the same. Draw the boxes over the picture once | `everybody_is_hit_where_they_are_drawn_and_nowhere_else` (Cold Start `shapes.rs`), `a_head_is_where_the_rules_say` (`shown.rs`), `head_spheres_are_fair` (`oz_sim::weapons`) |
| **What is hard is seen** | No wall of air, nothing one walks through, nothing one is stuck in | Every solid needs something drawn, and what looks like a wall a solid; put somebody inside everything and see that they get out | `what_looks_like_a_wall_is_one` (`oz_core/tests/walls.rs`), `what_is_hard_is_seen_and_what_is_seen_is_hard`, `whoever_is_inside_something_gets_out_again` (Cold Start `tests/loose.rs`) |
| **Size** | A door is taller than a head, a step can be climbed, a chair fits its table, a gun its hand | Put a person beside it in the picture. One unit is one metre, everywhere | `every_body_stands_on_the_ground_and_is_as_tall_as_it_should_be` (Cold Start `bodies.rs`), `every_house_can_be_walked_through_to_the_roof` (`places.rs`) |
| **Direction** | Left is left, forward is forward, writing is not mirrored, wheels turn the right way, the thing faces who it looks at | From the front and from behind, and once turned by 90 degrees | `drum_magazine_faces_point_along_the_weapon_on_factory_and_fitted_drums` (`oz_core::arsenal`) |
| **It is heard** | Each action once, not twice, from where it is, and it ends | The log of what was played (`film` in `oz_arcade::script` keeps what was heard) | |
| **Sanity** | Would somebody who has never seen this ask "why is that?" | Say aloud what is in the picture. What needs an excuse is a fault | |

**Then play it**, ten minutes from the title without a script, or let a bot do it with the player's own keys, and
write down *everything* that is odd, small things too. Only then begin to repair: whoever repairs at once forgets the rest.

**This table grows with every fault that got past it.** When somebody has to ask for a fix, find the line that should have caught
it and add it or make it sharper, in the same commit (see "Every fix somebody asks for" in [AGENTS.md](../AGENTS.md)).

If you cannot see (no display, no picture came out), say so. "It should look right" is not a check.

## 3. Film it and look for flicker

```bash
COLDSTART_BOT=7 COLDSTART_SEED=44 COLDSTART_SHOW=title COLDSTART_HOME=/tmp/home DISPLAY=:7 \
  tools/playtest/record.sh /tmp/town 1200 target/debug/coldstart
python3 tools/playtest/flicker.py heat /tmp/town 400 460
```

The first line films a bot and lists the frames where most pixels went away and came straight back; the
second paints red where. Causes met so far: two faces in one plane (the most common by far, and never allowed:
see "Never two faces in the same place" in [AGENTS.md](../AGENTS.md)), lights or shadows that change places
in a short list, a level of detail without two different limits, things made anew each frame, things
drawn at the last step of the rules and not between two, transparent things sorted by distance.
Compare before and after with the same seed and the same detail.

## Friends really get in

Two copies on one computer reach each other directly and prove little. `sudo tools/nat_test.sh` builds two homes,
their routers and a phone book on this computer and lets one join the other by code; `sudo tools/nat_test.sh game
coldstart` does it with the game itself (give your game a `tests/doors.rs` with a `one_side_of_two_houses`, as
COLD START has). It takes seconds. Then the real program twice, from the title. Known traps:

- **Leave yourself out of every list you get back.** Our own address lies under the code too, and is not the host's.
- **One address is not enough.** Two behind one router, or somebody with an open port or IPv6, need the others:
  `Client::tell` and `Host::tell`, every frame (`Lobby` and `Attempt` do it).
- **Both sides knock as long as the other tries**, nothing is asked only once, and nobody waits for a name to be looked up.
- **Say on the screen whether the code works** (`Lobby::reach`), and why it failed.
- **A router that gives every line another port**, on both sides and with nothing opened, cannot be got through.
- **Change what is sent, raise the version.** And always build with the newest `oz_net` there is.

## 4. Does it make sense?

Go through what is there with the eyes of somebody who sees it for the first time.

- **Roofs and walls**: rain, snow, smoke, light, warmth, sound, blasts, sight, bullets and blows. What
  should stop there does; ask where the thing is, not where the player is. The same for cars and trains.
- **What is seen is hard, and nothing else is.** No invisible walls, nothing to walk through.
- **Nothing floats, sinks or stands in something else.** Doors open onto a floor, stairs lead somewhere.
- **A light has a lamp, a sound has a source**, and both end with what made them.
- **Words are true**: whatever a text says of a gun, a perk, an event, a time, a direction or a key is
  what the code does. Change one, look at the other.
- **Everybody senses only what they could**: the blind do not see, the deaf do not hear, a head is where
  the picture has it.
- **The story remembers**: nobody says what is over, waits for who has come, or thanks you from a box.

## 5. The edge cases

Ask these of every item, event, page and mode, and answer with a test over all of them, not from memory.

| | |
|---|---|
| **How many** | none, one, exactly enough, one too few, the most, one more than the most, a full bag, a full screen of text |
| **When** | twice quickly, both at once, half way, cancelled, the page left open, at night, at dawn, while the other thing runs, after ten minutes of nothing |
| **What you are doing** | driving, sitting, falling, down, dead, asleep, reloading, swinging, in a menu, in a tower |
| **Where** | slope, ice, water, rails, doorway, in a car, in somebody, at an edge between two pieces of land, where no land is loaded, very far out |
| **Who** | alone, a guest, a guest far from the host, two who answer differently, somebody who leaves in the middle, somebody who asks for more than is fair |
| **Then** | saved and loaded, an older save, the target killed by somebody else, the way blocked, the helper stuck, the last one used up |

What has to hold every time: nothing is lost or won twice, it ends in a known time, its foes, marks,
sounds, lights and lines on the screen go with it, nothing panics, and **somebody who cannot do
something is told why** in one short line.

## 6. Tests that can be trusted

- **See it fail first.** Put the old fault back, or break the rule, and watch the test find it. One test
  here "helped a friend up", and passed; they had bled to death and come back.
- Test what a player would notice, through the way they do it, not the function you have just written.
- Wait for a thing to happen, with a limit; do not count on the speed of the machine.
- Random worlds: several seeds, named in the message when it fails.
- A long one is `#[ignore]`d with its reason and has a short one beside it that always runs.

### Laws, and somebody who plays at random

A test for one feature finds what its writer thought of. What players run into is the rest: somebody dead
who hangs in the air, a robot inside a car, a friend who sits in another seat on your screen. For that:

- **Write down what must hold always**, for every step of every game: the dead lie on something, nobody is
  inside a wall, a car or somebody else, one seat has one body, nobody jumps, two machines show the same.
  COLD START has them in `games/coldstart/src/laws.rs`; each has a patience, for a stumble is no fault.
- **Let hands at random play against them** (`tests/laws.rs`): one who keeps the world and two guests over a
  line that is slow and loses things. They press everything, but mean it for a second or two, or they get
  nowhere. Put what is rare in their way: cars, every kind of creature, somebody who goes down.
- **Count that the rare things happened** (rides, downs, fights, the dark) and fail when they did not. A
  green light after an hour of standing about says nothing.
- **Say seed and step** of what is found, so that it can be played again; and break each law on purpose in
  a test of its own, to see that it is seen.
- **When a player tells of something, ask which law it broke**, and write the law before the cure.
- What is drawn has laws too: both hands on the gun, no part of a body through a part of a car, feet that
  do not slide. Check the parts as they are drawn, in every pose and at every moment of it, not numbers
  that stand beside them. A game of skill is judged by what was on the screen in that very picture.

The first run of this took 14 seconds and found two things a player had complained of the day before.

## 7. Several at work at once

- Each has a worktree **and a build folder of its own**. With one shared `CARGO_TARGET_DIR` the copies
  overwrite each other's crates, and one tests the code of another without a sign of it.
- If the build folder has to be shared, whoever comes after another copy touches all of its own sources
  first, or cargo takes the other's crates for its own.
- Two or three builds at a time are the most a small machine takes; more take longer for everybody.
- Whoever changes what is saved or sent adds at the end and says so; the version is raised once, when
  all is put together. After that, everything is tested again: two right halves can be wrong together.
