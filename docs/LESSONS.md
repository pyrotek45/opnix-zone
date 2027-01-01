# What we have learned

For whoever works here next, person or agent. Everything in here was learned by making a game in this
repository, mostly by getting it wrong first. **Read it before you design, tune, optimize or test. Before you
finish, add what you learned**: that is a rule (see `AGENTS.md`). How to add to it is at the end.

- [What to check](#what-to-check): the list to go through before saying it is done
- [Designing](#designing) · [Feel and clarity](#feel-and-clarity) · [Hard to play is a bug](#hard-to-play-is-a-bug)
- [Edge cases](#edge-cases) · [Testing](#testing) · [Playing together](#playing-together) · [Balance](#balance) · [Speed](#speed) · [Working here](#working-here)

## What to check

Pick what applies; each line has caught something real.

**As somebody who has never seen it**
- [ ] Start it and use only what is on the screen. Is it said, every second, what to do next, and with which key?
- [ ] What does the first minute look like when one does nothing at all? And when one does everything wrong?
- [ ] When something is refused, is it said why, and what to do about it?
- [ ] Is it possible to lose track of what is yours, what is chosen, who is hitting whom?

**Input**
- [ ] A bot can play it through the player's own controls, and gets as far as one that need not.
- [ ] All of it with a pad only. All of it with mouse and keyboard only.
- [ ] The pad is unplugged in the middle; the window loses focus with keys held; both come back.
- [ ] A click where two things lie on each other (a building on its vent), and one with a hand that slips while pressing.
- [ ] Every order once to somebody who has done nothing for half a minute, and to somebody just made.
- [ ] A click a little beside something small and moving still hits it. A box around half of someone takes them.

**Picture**
- [ ] Each new thing went through the table in [CHECKING_A_GAME.md](CHECKING_A_GAME.md), part 2: fits, fonts, aligned, lit,
      clips into nothing, does not float, is not see-through, is hit where it is drawn.
- [ ] 1280 x 720, 1280 x 800, 1920 x 1080 and an ultrawide (2560 x 1080): nothing cut off, nothing popping in at the edges.
- [ ] The darkest corner, the brightest flash, the biggest crowd. Everything on LOW as well.
- [ ] The log has no `ERROR` (a broken shader compiles fine and shows up only there).

**Rules**
- [ ] Each action on: oneself, a friend, an enemy, somebody dead, somebody who dies, hides, leaves or changes sides halfway,
      a place off the map, and while one cannot act oneself.
- [ ] Everything that costs is paid once, only when it happens, and comes back when it does not.
- [ ] Everything said twice, a hundred times in a second, or with nonsense in it.
- [ ] Undo it, redo it, sell it: does anybody end up with more than before?

**Around it**
- [ ] Paused, left, restarted and joined again from everywhere. No screen without a way back.
- [ ] An old save, a broken save, no save. A guest who drops out, and one with another version.
- [ ] Two copies meet by a code: `sudo tools/nat_test.sh` (routers in between) and the real program twice (`open` and `join` in a script).
- [ ] A whole match between two houses with trouble on the line: `OZ_GAME=... OZ_TROUBLE="45:cut 70:port" tools/nat_test.sh guest`.
- [ ] The room, as host and as guest: change teams, look on and come back, more people than places, somebody sent out, the host leaves.
- [ ] After a change to a shared crate, `cargo clippy --workspace --all-targets`: a new field broke four other games that nobody had looked at.
- [ ] The tests, `clippy`, `docs/api` and the documents.

## Designing

- **Lopsided parts, even wholes.** If every unit is even with every other, nothing matters. Each wrecks something and must not
  meet something else; only the whole (a build order, a people, a class) should come out near even.
- **The answer has to be there when the question is asked.** Most of what feels unfair is a good threat that comes a minute
  before its counter. Move the counter forward before you weaken the threat.
- **When something is too strong**: make its answer better, then its cost or its warning felt, and take its strength
  last. Strong things should stay strong.
- **Give each side another way to do the same job**, not other numbers: the peoples of FAULTLINE build by hand, by turning a worker
  into the house, by calling it in, by letting it down from the sky. That is what makes them feel different.
- **Everything has a purpose all through**, or gets one later: an upgrade, a combination, a use when old.
- **Borrow the rules players know, not the look.** Whoever has played the genre brings its rules along (who sees uphill, what
  a right click does). Follow them unless yours is better, and say so where yours differs. Names, shapes and stories are your own.

## Feel and clarity

- **Every hit answers three questions: who, whom, how much.** The shot is seen leaving, somebody flashes, a bar goes down.
- Whoever is chosen carries a ring, whoever would be struck gets another kind of mark *before* the click.
- Light, sound, shake and particles at the same instant are one blow; at different times they are noise.
- Bloom only from what really glows. If everything glows, nobody finds the danger.
- Colors carry the side, shapes carry the kind. Do not let one do the other's work.
- Warnings are rare, short and near to where the eyes are. Two texts in the same place are worse than none:
  let one hide while the other shows.

## Hard to play is a bug

"It was hard to play" nearly always means: *I did not know what to do*, or *I said it and it did not happen*.

- **Say the next useful thing.** FAULTLINE's `advice.rs` looks at the state and names the one thing that is missing (a worker,
  room, a house for soldiers), with its key, and lights up the button. It goes quiet once done, and can be turned off.
  It has to follow along: whoever has done the first half of it is told the second half, not the first again.
- **Orders are promises.** The game does what it takes. A builder sent off without enough money waits there; one that is
  stuck tries from another side; one that cannot at all says why. Dropping an order silently is the worst answer.
- **Do not demand to know what one cannot know.** One may order a building into the dark; whether it fits is found out there,
  and nothing about the dark is given away by asking.
- **Forgive the hand**: more room around small moving things, boxes that take who they touch, a default foe that can be beaten.
- **The first view matters**: everything one needs in the first minute is on the screen without moving it.
- **Never let the way out cost the game**: alone, it pauses when another window comes up or the pad dies (`oz_arcade` does it).

## Edge cases

Think of them as a table: *who* x *does what* x *to whom* x *what happens to those meanwhile*. Then have a program
fill it in (`games/faultline/tests/edges.rs`), with statements that must hold for all: on the map, not in a wall, no more health than whole,
nothing below zero, nothing paid for nothing, no order left about somebody who is gone. Found that way or beside it:

| What was tried | What it did |
|---|---|
| Cancel somebody who is getting up from the dead | Paid out the price of a unit nobody had paid for |
| Order a dug-in gun to walk | Swallowed, and much later it walked off by itself |
| Chase somebody who gets out of sight | Stopped where it stood. It should go on to where they were seen last |
| Right-click your transport onto your soldier | Nothing. Everybody tries it, so it has to work |
| Come out of a transport | Lost its place in the control group, because it had got a new number |
| Use an ability that would change nothing | Cost its energy all the same. It should be refused, and say why |
| Send new workers to a rock that is used up | Stood beside it. They should take the next one |
| Send a group at a flier | Those who cannot shoot up stayed behind. They should come along |
| March a gun up and dig it in | It never fired: idle ones do not shoot far from their post, and the post was where the march had begun |
| Unplug the pad, look at another window | The game went on without its player |

## Testing

- **Bots must play with the player's hands.** A bot that hands its orders to the rules proves the rules, not the game. Ours played thousands of
  battles while a click on a smelter meant the vent below it, and no player could draw flux. In `games/faultline/src/person.rs` a bot carries out
  everything it thinks of with the view, the pointer, both buttons, keys and the card, through the same code as a player, and it is checked that
  *what came out is what was meant*, that it was heard, and that it gets as far. Fifteen whole games take four seconds: keep what reads the
  hands apart from what draws, so that it runs without a window. It found an attack on one's own people on its first day.
- **Put the old bug back in** once the test is written. If the test stays green it tests something else.
- **Rest before you test.** All tests of orders gave them to people who had only just been put there. In the game they had stood about, a
  clock had gone on running meanwhile (*how long has this one been treading on the spot?*), and after 15 s everyone ignored the first order
  they got. No test saw it, the first real player did. *Whatever measures how long, must begin again when there is nothing to measure.*
- **When a player says one thing does not work, try that thing for every kind there is.** Go through the list of all peoples and units, not the
  one that was named (`every_unit_goes_from_waypoint_to_waypoint` and its neighbors in `games/faultline/tests/edges.rs`).
- **A test that cannot fail is worse than none.** Our table of all abilities passed at once, because the targets stood out of
  sight and half the abilities never happened. *Assert that the thing under test took place*, then what it did.
- **Things need a moment.** Sight, paths and counts are often only renewed every few steps. After placing something by hand let the
  world run briefly, or you test a world that does not exist.
- **Whole games between bots** find what no written test does: people stuck in walls, sums that drift, games that never end
  (`tests/soak.rs`). Run them after every change to moving or building.
- **Play the cheat** (`tests/cheats.rs`): others' units, dead targets, twice the same, numbers that are none, a hundred orders a step.
- **Look at pictures.** Scripts drive the real program and take them (`OZ_SCRIPT`, see `oz_arcade::script`). Compiling proves
  nothing about looks. Look at what you did *not* change, too: a shared crate changes every game on it.
- **Do in a script what a newcomer would**, key for key, and read every picture as if you did not know what comes next.
- **What cannot be scripted** (window focus, the frame rate of a real card) goes into a pure function that is told the facts and
  gives the decision; test that. See `Pace` in `oz_engine` and `called_away` in `oz_arcade::shell`.
- **When a test fails, first ask whether the test is right**, and look at the state before guessing. Print it.
- **Say what was not tried.** A sound nobody heard and a pad nobody held are not "working".

## Playing together

How two players find each other: `oz_net::meet` (`Lobby`, `Attempt`) over `oz_net::dht`, the DHT of BitTorrent. Nobody runs a server for us. A
code becomes a number; both sides leave their address under it, and a sealed note with every other address they have. Then both send to
all addresses of the other until something comes through (hole punching). When "it says found it, and then nothing happens":

- **"Found" must mean found.** The joiner read its own address back under the code and took it for the host's. The screen said
  FOUND IT though there was nobody. *Leave yourself out of every list you get back.*
- **One address is not enough.** The DHT sees only the outside of the router. Two in one house, whoever has IPv6, and whoever has a port
  opened (by hand or UPnP) need the other addresses: they are in the note (`Client::tell`, `Host::tell`, call them every frame).
- **Both sides have to try at the same time, and as long.** The host stopped knocking after 30 s while the guest tried for 60. `PUNCH_FOR`
  is longer than an attempt now.
- **What is old must give way.** Codes are used again, and addresses from yesterday stay in the DHT for half an hour. A full list
  that takes nothing new keeps out the one that is right.
- **Do not wait for what may never come.** The nodes known from last time were only asked after names had been looked up, and where those are not
  answered that takes half a minute. Start with what is there.
- **Strict routers can be got through, if only one side has one.** Such a router (hotspots, many providers) gives every line another port, so
  the address in the phone book is not where to knock. `Wire::search_wide`: after four seconds both sides write from 256 sockets at once
  *and* knock at ports by chance. By the birthday sum one of 252 knocks hits; it takes about five seconds. Nobody has to find out who has
  which router. An answer must go out by the same socket the question came in by (`via`).
- **What cannot work:** such a router on *both* sides and nothing opened. That needs a computer in between. Say so on the screen, with what to
  try: another host, another network.
- **A player is a secret number, not an address.** Routers change ports, people go from cable to wireless, and two ways can lead to one host.
  With the address as the name that is a second player, or silence.
- **A line is dead for a while in every evening.** Three things went wrong at once: the search for the host was thrown away when nobody
  answered *just then*, the old line was given up though it would have come back by itself, and trying for a new one stopped its own clock. Keep
  the old line open beside the new attempt, begin again from the start when everybody is silent, let one clock run over all of it.
- **"Connected" is where it starts.** A test that stops there says nothing on the match. Compare the sums of both machines all through
  one, on a line that is slow, loses packets, changes ports and dies for 10 and 20 seconds (`OZ_GAME`, `OZ_TROUBLE` in `nat_test.sh`,
  `hand` and `state` in FAULTLINE's scripts).
- **Order of news:** what was told in the same frame as "the round begins" reached the guests first and was thrown away as belonging to no round.
  It healed itself a second later, so nobody saw it as a bug. *Count how often something has to heal itself.*
- **Both machines work out the same battle**, so nothing in it may use `sin`, `exp` and the like: they differ between Windows and Linux.
- **A room is about who plays with whom.** Teams as columns with a card for each place, and pressing a place sits down there: nobody
  has to be told how. "YOUR TEAM: A" in a list, two pages deep, was not found, and where it was found the rules put it back in silence. If a wish
  cannot be granted as asked, grant what was meant (change places with the other one) or say why not.
- **Show a guest only what a guest can do.** Rows they may not touch are words at the side.
- **Test it with routers.** Two copies on one computer reach each other over the loopback and prove little. `tools/nat_test.sh` builds
  two houses, their routers and a DHT out of network namespaces, and takes seconds. A pretended router has to *drop* what nobody asked for: one
  that takes it for itself holds the port, and a connection fails that would work at home.
- **Whatever is sent or worked out alike changes: raise the game's `version`.** Then an old copy is told so and does not drift apart.

## Balance

- **Let bots play hundreds of games**, all pairs, each plan from both seats, and look at the table rather than at the
  last game you saw. Under about 200 games a pair, 5 points either way are chance.
- Look at three tables together: people against people, plan by plan, and what each unit destroyed for its price. They tell apart
  "this unit is too good", "this plan is too fast" and "the bot does not know how to play this".
- **A weak plan is often a badly played one.** Watch one game (`tale`) before touching a number. A bot that sends its army
  piece by piece loses with any numbers. Several of our weakest plans simply had two soldiers when the first raid came.
- Change one thing, a little (5 to 10 %), and play all pairs again: what helps against one hurts against another.
- Every change to path finding, building or sight moves the balance. Do those first, then balance.
- **The balance table finds bugs.** One gun fell from 1.0 to 0.4 of its price after a change of rules that had nothing to do with
  its numbers. Making it stronger would have hidden that it had stopped shooting. When a number jumps, look for what broke first,
  and keep the old tables to compare with.
- Keep the strange ideas in the test (`odd`: all workers attack, only towers, nothing but one unit). None may win everywhere.

## Speed

- **Measure first, and measure the right thing.** We were asked for a quadtree. The whole battle with 600 fighters took 0.6 ms of a
  50 ms step; all the time went into drawing. Have something that measures each half alone (`examples/crowd.rs` for the
  battle, the script's `bench name frames` for the picture).
- **For many things of a similar size, a flat grid of cells beats a quadtree**: filled again each step in one pass, no tree to walk.
- **Do not draw what is not seen**, nor its shadow (`Easel::seen`). Cut big meshes (`apart`), or a corner of one draws it all.
- **Count triangles by shape** (`bench` prints them). It is always something silly: thousands of tiny round things that were as fine as a boss
  (`Sculpt::coarse`).
- **Wide screens pay by the pixel.** Any layer over the whole screen that is lit costs more than all units. Make it unlit, or
  only as big as it has to be. Smoothing of edges by many samples only where there are pixels to spare.
- **Fewer shadow cascades and lamps** save more than smaller meshes do.
- **Let the program find its own quality** (KEEP IT SMOOTH), slowly, with a wide gap between "too slow" and "room to spare", or it goes back and forth.
- **Sluggish is not always slow.** It can be frames waiting in line: `desired_maximum_frame_latency: 1` answers a frame sooner.
- A drawing made by the processor (as under Xvfb) tells which of two versions is cheaper, not how fast it is on a real card.

## Working here

- Shared crates serve every game. After changing one, run the tests of the others and start at least one.
- Everything in a battle that is reckoned on several machines has to come out alike: no clocks, no order of a `HashMap`, no `sin` or
  `cos`, random numbers only from the world's own. A change to it raises the version.
- Commit small and often; long builds and long games run in the background while you do something else.
- Write down the *why*: the next one sees the what in the code.
- **Build and test with `--workspace`, and choose with `--test name`** (`cargo test --workspace --test walls`). With `-p` one game asks for other
  features of Bevy, and cargo builds nearly everything again: more than nine minutes for what took two seconds.
- **Test on a machine with a graphics driver and on one without.** A model that has gone to the card cannot be read any more
  (`count_vertices` panics), but without a driver it never goes there, and all is green. Note what you need when you make or give it
  (`mesa-vulkan-drivers` makes one in software).
- **What grows with the number of things breaks when there are more of them.** The shelf's view leaned by a share of the way to the chosen game:
  nice with five, and with thirteen the last one was cut off. Give such a thing an end, and a test over all of them.
- **Start every game after bringing branches together**: `tools/playtest/start_all.sh /tmp/starts`. Two branches each added a plugin, and
  Nightpatch ended at once with everything compiled and every test green.
- **A check has to be able to fail.** The first run of that script said "ok" thirteen times while three games at a time shared one display
  and the pictures were of one of them. Open the pictures, and let the script compare them.
- **Tests with a clock in them fail on a busy machine.** Run them alone before you look for the fault; joining friends always.
- **A box that is turned is not the square round it.** `Aabb::min` and `max` are of the square. For how thick something is take `half`: a test
  took a thin turned board for a thick wall that one walks through.

- **Branches that stay apart make the same thing twice.** Four of them, each right alone, had the same things under other
  names (a picture on the HUD, a frame round it, a pad press in a script), and one had taken out three games the others
  went on working on. Merge `origin/main` into yours daily, put what is generic into its crate early, and take nothing
  out that is not yours without asking.
- **After a merge without conflicts nothing is proven.** New fields of `oz_arcade`'s `Game` broke `gos-engine`, which no line of the merge had touched:
  `cargo check --workspace --all-targets`, then all tests, then look.

## Adding to this

After each piece of work, and after each fix somebody had to ask for, ask: *what would have saved me an hour if I had known it this morning?* Put that where it belongs, in one or two
sentences: the rule first, then what happened that proves it. If it is something to look for, put it into
[What to check](#what-to-check). If a crate can now do it for everybody, name the function. Take out what is no
longer true. Nothing about persons, and no notes on what was done when: git has those.
Numbers that were turned, with what each value did, go into [TWEAKS.md](TWEAKS.md).
