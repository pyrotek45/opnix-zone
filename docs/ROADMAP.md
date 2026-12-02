# Roadmap

## Modes

Iron Town's versus modes (team deathmatch, scavenge, ranked, terrorist hunt,
domination, search and destroy) and Horde are all playable. Ember Atoll's
menu still lists these planned co-op modes:

| Mode | Built from | Still needed |
|------|-----------|--------------|
| **Outbreak** - round-based undead survival | wave director, stations as wall buys, perks | door / barrier purchases, mystery crate, new enemy set |
| **Conquest** - large maps, many players | teams, bots, chunked terrain | bigger map layouts, vehicles, squad spawning, interest-managed snapshots |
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
* **Movement is owner-authoritative.** It feels instant but trusts clients;
  there is no anti-cheat.
* **No relay.** Join codes punch through ordinary home routers, but two
  players both behind symmetric NAT need a forwarded UDP port or a VPN. A
  relay fallback would need a public server.
* **Join codes depend on a public board** (ntfy.sh by default). If it is down,
  LAN discovery and IP addresses still work, and `OPNIX_BOARD` can point at
  any ntfy-compatible server.
* **Snapshots are full-state.** They are compact, but very large matches will
  want delta compression and interest management.
* **Mining logistics are abstract.** Drills feed the shared stock directly;
  conveyors, refineries and transport are future work.

## Engine wishlist

More weapon types (charge, melee), per-enemy hit flashes, and a newer Bevy
release.
