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

## 2. Film it and look for flicker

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

## 3. Does it make sense?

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

## 4. The edge cases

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

## 5. Tests that can be trusted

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

## 6. Several at work at once

- Each has a worktree **and a build folder of its own**. With one shared `CARGO_TARGET_DIR` the copies
  overwrite each other's crates, and one tests the code of another without a sign of it.
- If the build folder has to be shared, whoever comes after another copy touches all of its own sources
  first, or cargo takes the other's crates for its own.
- Two or three builds at a time are the most a small machine takes; more take longer for everybody.
- Whoever changes what is saved or sent adds at the end and says so; the version is raised once, when
  all is put together. After that, everything is tested again: two right halves can be wrong together.
