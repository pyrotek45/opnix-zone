# What small games share

It was made for three arcade games that are no longer here; Slipstone is built on parts of it, and a
new small game can take all of it.

## The shell: `crates/oz_arcade`

`oz_client` is built for shooters. Slipstone showed that a different kind of game wants the lower
crates (`oz_core`, `oz_net`, `oz_input`) and a shell of its own. Three more games would mean three
more copies of that shell, so it becomes a crate:

| Part | What it does | Where it comes from |
|---|---|---|
| `face`, `ui`, `clipboard` | lettering, menu screens, copy and paste | moved out of Slipstone, which now uses them from here |
| `sky` | noise, cube maps and the light a sky casts | moved out of Slipstone |
| `song`, `sfx` | the synthesiser behind music and sounds | moved out of Slipstone; each game writes its own songs and sounds |
| `speaker` | plays sounds in the room they happen in, fades songs, lets the drums in as it gets hotter | new |
| `options` | every setting in one table: screen, saving and loading read it | new, in Slipstone's manner |
| `controls` | actions on keys, mouse and pad, all rebindable, prompts for the device in hand | `oz_input` |
| `room` | friends: codes, lobby, ready, chat, one shared clock, lines that mend themselves | `oz_net::meet` |
| `shell` | the menus every game has: title, set-up, room, settings, controls, how to play, pause | new |
| `easel`, `hud`, `sparks` | draw this frame's things, lights, numbers and particles by asking for them | new |
| `script` | drives a game from a line of text, for pictures and for checking screens | in Slipstone's manner |

### How friends play together

The host runs what is shared (keepers, waves, the clock, the result). Each player runs their own
body, so moving, parrying and jumping never wait for the network. Whatever touches a player is
decided on that player's machine: if you saw yourself parry it, you parried it.

Playing alone is hosting with nobody else in the room. There is one path through the rules.

* `say`: a player tells the host something happened (reliable).
* `tell`: the host tells everyone (reliable).
* `pose`: where a player is, 30 times a second, latest only, played back 0.1 s late and smoothed.
* `world`: all the host knows, 10 times a second, latest only. It is always complete, so someone
  who joins in the middle, or comes back after a broken line, needs nothing else.
* `now`: the host's clock on every machine. Shots are a function of the time since they were fired,
  so all of a pattern is one small message and it looks the same everywhere.

### Controls

Every screen works with a mouse, with keys and with a pad, and says which button does what on the
device in hand. Every action has two keys and a pad button, and each can be changed.
