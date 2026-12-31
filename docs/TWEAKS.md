# What was tried with the numbers

The record of tuning: how fast, how strong, how bright, how large, how near. **Whenever you change a number (or
a color, a size, a curve) to make something feel, look, sound, run or balance better, write it down here, in the
same commit.** The next one who finds it too slow then sees that somebody has been there, what the other values
did, and does not walk the same circle. What did **not** work is worth as much as what did.

- *What was learned* from it, as a rule for other games, goes into [LESSONS.md](LESSONS.md); what a frame costs into
  [PERFORMANCE.md](PERFORMANCE.md). Here stand the numbers themselves.
- Read the part of your game before you turn anything.

## How to write it down

One line for each thing, the newest first in its table:

| Column | What goes in |
|---|---|
| **What** | the name in the code, so that it can be searched for (`Pike` `every`), and its unit |
| **From, to** | every value that was tried, in order; the one that stayed is **bold** |
| **Why** | what was wrong, as a player would say it |
| **Seen how** | what you looked at: games between bots and how many, a picture, a film, a person. "By eye" is fine, "not looked at" too, if it is true |
| **What came of it** | what got better, what got worse, and what to try next if it is still wrong |

## How to turn a number

1. **Write down how it is now** (a picture, a table, a time) before you touch it. Without a before there is no better.
2. **One thing at a time.** Two at once, and nobody knows which one did it.
3. **Go too far on purpose** first: double it, halve it. You see at once what it does, and whether it does anything.
   Then come back half way, and half of that. Only balance between sides goes by 5 to 10 %.
4. **Same seed, same place, same light, same moment** for both pictures, or you compare the weather.
5. **Look for who else reads it.** Search its name: bots, texts for players, tests, saves and other machines may
   count on it. A text that says 30 % is wrong once the number is 25.
6. **When it no longer helps, put it back.** A number that changed nothing goes back to what it was, and that is
   written down as well.
7. **If a number has gone up and down twice, it is not that number.** Look at what stands behind it: something
   that never happens, a bot that does not use it, a clock that counts frames.
8. Give it a name and a unit in the code; say there only why it is that, not its whole history: that is here.

## All games

| What | From, to | Why | Seen how | What came of it |
|---|---|---|---|---|
| Wait of a foe with no way to its prey (Cold Start), s | 0.7, **1.8** | up to 16 ms in one step with a few of them by one shut house | time of a step | gone |
| Lines the glow is made from (`swift::glow`) | 512, **360** | bloom is mostly its two largest steps | both pictures side by side | a third cheaper, no difference to be seen |
| Occlusion (SSAO) quality | High, **Low** | dear | both pictures side by side | looks the same here for less than half |
| Sun shadow cascades | 4, **3** | cascades times triangles | pictures | just as good |
| How long both sides go on knocking (`oz_net` `PUNCH_FOR`), s | 30, **90** | the host had stopped while the guest still tried for 60 | `tools/nat_test.sh` | the host now outlasts every attempt |

## FAULTLINE

Always with `cargo run --release -p faultline --example balance` ([FAULTLINE.md](FAULTLINE.md)): under about 200 games
a pair, 5 points either way are chance.

| What | From, to | Why | Seen how | What came of it |
|---|---|---|---|---|
| Pike `every`, s between shots | 0.62, 0.66, 0.71, **0.68** | not written down | not written down | up by 0.05, and soon after half of that taken back |
| Pike `hp` | 50, 45, **43** | not written down | not written down | |
| Pike `braced`, damage added against whoever charges it | 0, 4, **6** | "pikes are set against the wind": to be the answer to chargers | not written down | |
| Bulwark `every`, s between flames | 1.4, **1.6** | Anvil still won two games in three against the Bloom | games between bots | |
| Bulwark `hp` | 125, 115, 105, **115** | not written down | not written down | down twice, then half way back up, after its flame had become slower |

(These were put together from git afterwards. Look how much is missing: several rounds of balancing, and nobody can say any
more what 0.71 did wrong. That is what this page is for.)
