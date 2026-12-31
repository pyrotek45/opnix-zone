# Roadmap

## Modes

Iron Town's versus modes (team deathmatch, scavenge, ranked, terrorist hunt,
domination, search and destroy), custom games, Forge and Horde are all playable. These
co-op modes are planned:

| Mode | Built from | Still needed |
|------|-----------|--------------|
| **Outbreak** - round-based undead survival | wave director, stations as wall buys, perks | door / barrier purchases, mystery crate, new enemy set |
| **Conquest** - large maps, many players | teams, bots, chunked terrain | (maps, vehicles and 64 v 64 are in) snapshots that leave out what is far away |
| **Bastion** - tower defense | structures, turrets, wave director | fixed lanes, path following, tower upgrade trees |

## Iron Town: open work

* **Weapons and attachments:** a full pass over every gun's damage, range,
  recoil, handling and time to kill; weapon-specific reload animations
  (empty and partial, moving magazines, bolts and shells); checking every
  attachment's fit, clipping and effect in first and third person.
* **Bots:** better use of height, equipment and doorways, and checks across
  more team sizes and map seeds.
* **Maps:** more irregular layouts, landmarks and vertical routes; each new
  set piece checked for navigation, spawns, cover and the minimap.
* **Cover:** keep the aim steady through entering, leaving, peeking and
  switching shoulders, and on irregular walls.
* **Forge:** moving and switched objects (doors, platforms), a list of maps and
  games by everyone to browse, and redo on a pad button of its own.
* **Horde:** recovery for stuck or out-of-bounds enemies, perk machine
  presentation, shared purchases and a solo pause.
* **Killstreaks:** a timing and balance audit of every reward, and missile
  controls checked online and on a controller.
* **Kill cam:** gunfire from the live match can still be heard and seen
  while a replay plays.
* **HUD:** a redesign of health, limbs, ammo, gear and objective information,
  with opacity settings.
* **Lobby and social:** invites, parties, host transfer, map and rematch
  voting, mute and AFK handling.
* **Cosmetics:** colours, patterns, heads and armour that never change
  hitboxes or stats.
* **Performance:** profiling frame time on low-end GPUs at 30 and 60 FPS,
  and very large bot counts.

## Known limitations

* **Thrown gear is predicted, not reconciled.** Your own grenades and rockets
  fly at once on your screen; the host's copy decides where they land, and
  the two can differ slightly when spread or a moving target is involved.
* **Movement is owner-authoritative.** It feels instant. The host turns down what
  cannot be (`oz_sim::referee`), but small gains, say running a few per cent too
  fast, slip under its tolerance.
* **Guests are told where everybody is.** Their machines need it to draw them, so a
  changed program could show enemies through walls, and one that aims by itself looks
  like a good shot. Nothing here can tell.
* **No relay.** Join codes punch through ordinary home routers, but two
  players both behind symmetric NAT (one alone is fine) need a forwarded UDP port or a VPN. A
  relay fallback would need a public server. IPv6 helps there, when both have it.
* **Join codes can take a while without the boards.** The DHT needs nobody's
  service, but searching it can take several seconds. Networks that block it fall
  back on the public boards, a direct invite, an IP address or the same LAN.
* **Snapshots are full-state.** They are compact, but very large matches will
  want delta compression and interest management.
* **Mining logistics are abstract.** Drills feed the shared stock directly;
  conveyors, refineries and transport are future work.

## Engine wishlist

More weapon types (charge, melee) and per-enemy hit flashes. The menus still use Bevy's
`Interaction`, which Bevy 0.20 marks as on its way out: move them to `Hovered` and `Pressed`
before the next Bevy update (`#![allow(deprecated)]` in `oz_client`, `slipstone`, `gapworks` and `sluice` marks them).
