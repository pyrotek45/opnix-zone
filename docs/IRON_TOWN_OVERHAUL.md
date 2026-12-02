# Iron Town overhaul

Baseline revision `dcf309c` on `claude/bold-darwin-5003em`. Iron Town supplies game modes, catalogs, and rules. The shared OPNIX crates own simulation, transport, rendering, and presentation. Changes to shared systems need coverage from Ember Atoll as well as Iron Town.

## Repository audit and dependencies

| Area | Current implementation | Remaining work and acceptance checks |
| --- | --- | --- |
| Match lifecycle and objectives | The simulation creates a new world and navigation map on relaunch. `MatchEntity` controls entity teardown. Connected seats and lobby settings can carry over, and host snapshots carry a relaunch epoch. Existing tests cover timed rematches and host/guest map and mode changes. | Inventory application, session, lobby, match, and round state. Audit system-local caches and presentation resources across shutdown and repeated relaunches. Check replacement versus reconnect semantics and preserve preferences and connected seats. Test delayed packets across epoch changes. [Session](../crates/oz_sim/src/session.rs), [versus tests](../games/iron_town/tests/versus.rs) |
| Multiplayer and lobby | The UDP transport has reliable and latest-only lanes. The simulation has interpolation, lag compensation, predicted local shots, reconnect tokens, and loopback integration tests. Lobby actions flow through simulation commands and presentation refreshes when dirty. | Measure input-to-feedback and authoritative acknowledgment separately. Audit message ordering and epoch coverage beyond snapshots. Exercise packet loss, reconnect, late joins, and mode switches. Keep protocol compatibility or version the wire format explicitly if it changes. [Transport](../crates/oz_net/src/lib.rs), [replication](../crates/oz_sim/src/net.rs), [lobby](../crates/oz_client/src/lobby.rs) |
| Damage, revival, and combat physics | The shared simulation provides hit resolution, projectile movement, collision, breakables, and a Horde downed/revive path. | Establish shared authoritative damage and revival rules before expanding to other modes. Measure material and physics costs and test consistent collision, effects, and replicated outcomes. [Combat](../crates/oz_sim/src/combat.rs), [breakables](../crates/oz_sim/src/breakables.rs), [Horde](../crates/oz_sim/src/zombies.rs) |
| Weapons, equipment, progression, and presentation | The shared arsenal has data-driven guns and attachment slots. Guns are procedural, and the client already has a gunsmith, viewmodels, optics, and career unlocks. Killstreak and equipment logic already exists in the simulation. | Baseline range, spread, damage, reload, and time-to-kill before tuning classes. Separate competitive tuning from Horde scaling. Settle weapon and attachment data contracts before rebuilding handling, animation, and cosmetics. Check first-person, remote, spectator, and replay views against those contracts. [Weapon kit](../crates/oz_core/src/kit.rs), [arsenal](../crates/oz_core/src/arsenal.rs), [gunsmith](../crates/oz_client/src/gunsmith.rs), [killstreaks](../crates/oz_sim/src/killstreak.rs) |
| Bots, maps, and Horde | Bots write the common player input type. Navigation already supports layered geometry, ladders, and a per-frame search budget. Iron Town has both procedural and fixed maps, and mode-specific Horde catalogs and layouts. | Measure pathfinding and line-of-sight cost in crowded matches. Establish bot POV and input timing before higher-level teamwork changes. Verify connectivity and spawn safety on each map, then cover bot-only, mixed, and Horde matches. [Bots](../crates/oz_sim/src/bots.rs), [navigation](../crates/oz_sim/src/nav.rs), [world generation](../crates/oz_core/src/worldgen.rs), [Iron Town Horde](../games/iron_town/src/zombies.rs) |
| Cover, accessibility, HUD, and social features | The client has cover movement, controller bindings, an objective HUD, game menus, chat, and a lobby driven by the replicated roster. Audio is procedural. | Profile UI rebuilds before changing refresh strategy. Check keyboard and controller focus, remapping, visibility, audio, and feedback in and out of combat. Design party and player identity ownership alongside the lifecycle and lobby work. [Cover](../crates/oz_client/src/cover.rs), [bindings](../crates/oz_client/src/bindings.rs), [HUD](../crates/oz_client/src/hud.rs), [chat](../crates/oz_client/src/chat.rs) |
| Spectators, killcams, and replay | Spectator cameras and local killcam playback exist. The killcam keeps a rolling nine-second buffer of sampled frames and shots. | Full replay needs a shared, versioned state and event format with match identity. Establish that contract around the lifecycle and replication work. Validate recorded versus live outcomes, POV fidelity, memory bounds, seeking, and repeated match transitions. [Spectator](../crates/oz_client/src/spectate.rs), [killcam](../crates/oz_client/src/killcam.rs) |

## Confirmed defects and first fixes

- Horde's catalog adds a reforged copy of every base weapon. Starter loadout initialization visited all catalog slots and shifted a 32-bit mask by indices of 32 or greater. Six Horde tests panicked at match startup. Initialization now checks the representable range of the starter mask and still creates weapon state for the entire catalog. The existing mask and serialized rules are preserved. [Session](../crates/oz_sim/src/session.rs), [Horde catalog](../games/iron_town/src/zombies.rs)
- Match teardown despawned owned entities and reset network clocks but left pending simulation events, noise, blast data, and a relaunch request alive in application resources. Cleanup now clears these at the match boundary. The repeated restart test injects stale data and verifies that two new town seeds start from fresh lobbies. [Session](../crates/oz_sim/src/session.rs), [versus tests](../games/iron_town/tests/versus.rs)

## Performance baseline

Measured before changes in Codex Cloud on an AMD EPYC 9V74 with a four-vCPU quota, Linux x86-64, Rust 1.100.1, and the optimized dev/test profile. Each run used an isolated test process, a 4v4 roster with one scripted human seat, town seed 3, and 90 seconds of simulated time at 30 Hz. Compilation time is excluded.

```sh
SOAK_SECONDS=90 SOAK_SEEDS=3 cargo test --locked -p iron_town --test soak soak_random_towns -- --exact --nocapture --test-threads=1
```

| Measure | Result |
| --- | --- |
| Test wall time | 1.73 s, 1.70 s, 1.63 s. Median 1.70 s. |
| Simulated ticks and verified shots | 2,701 ticks and 1,080 shots in each run |
| Baseline workspace tests | 128 passed, 6 Horde startup failures |
| Rendering and networking | Before and after the fixes, both clients rendered frames under software Vulkan and a loopback guest joined a live Iron Town match. Hardware frame pacing and WAN latency remain unmeasured. |

After the fixes, the same soak completed in 1.83 s, 1.79 s, and 2.17 s, with a median of 1.83 s and identical tick and shot counts. More controlled trials are needed to determine whether the timing difference is reproducible. The workspace suite passed all 135 tests, including the seven Horde tests and the new restart regression.

Soak time includes bot simulation, map startup, and test assertions. It provides an end-to-end comparison for this scenario. Profile navigation rebuilds and A* searches, simulation grid rebuilds and sight queries, lobby UI reconstruction, procedural mesh baking, rendering, and replay allocations separately before prioritizing optimization. Capture frame-time percentiles and peak memory on low-end hardware with the map, graphics settings, resolution, and bot count recorded.

The effects demo emits frame-time percentiles with `OZ_JUICE_DEMO=1`. An exploratory Xvfb run at 1280×720 with Mesa software Vulkan, seed 3, and a 2v2 roster observed a median five-second-window p95 of 434 ms for Balanced and 270 ms for Potato across the first four logged windows. These windows largely covered lobby and startup while a release build was using the same machine. A stable live-match run and hardware measurements remain open.

At the post-playtest checkpoint, the same 90-second simulation took 5.39 s, 5.73 s, and 6.53 s across three runs. It processed 2,701 ticks and verified 1,414 shots each time. This workload includes dynamic respawns and authoritative replay recording. The timing is above the baseline and the combat workload changed. Profiling is still needed to attribute the cost and measure frame pacing during live matches.

With the Horde swipe changes, three uninstrumented runs took 4.94 s, 5.18 s, and 4.43 s with the same tick and shot counts as the post-playtest checkpoint. Set `OZ_SIM_PROFILE=1` with the soak command to sample wall time for five simulation stages. On the same scenario, the median across twelve windows of 240 active updates was 0.66 ms at p50, 1.13 ms at p95, and 2.82 ms at p99 overall. Game logic accounted for the largest stage, with 0.38 ms at p50, 0.67 ms at p95, and 2.22 ms at p99. These spans include scheduler work and waiting. Navigation, physics, and bot decision costs still need to be measured individually.

The protocol 22 working source completed the same seed-3 soak in 3.22 s, 3.25 s, and 3.50 s, with 2,701 ticks and 1,342 verified shots on each run. The workload changed with shared recoil and reload behavior. The result measures the full headless scenario. Live GPU performance remains a separate acceptance check.

## Weapon balance measurements

Run `cargo run --locked -p iron_town --example weapon_balance` for a CSV of the standard kit, competitive weapons, and Horde variants. It resolves default attachments and samples a centered torso target with stationary aim at 5, 15, and 30 metres in game units. The nominal time to kill starts at the first hit and models expected damage and fire cadence. It omits reload gaps, headshots, movement, cover, perks, and projectile travel. Blank time values require more than one magazine or use a different fire mode.

| Weapon | Predicted ADS damage per round at 5 m | Nominal time to kill at 5 m |
| --- | ---: | ---: |
| Ranger Carbine | 30.0 → 30.0 | 330 → 330 ms |
| Reef SMG | 20.0 → 22.0 | 300 → 300 ms |
| Wasp PDW | 14.0 → 17.0 | 350 → 250 ms |
| Foxhole SMG | 22.0 → 25.0 | 380 → 285 ms |
| Tide Shotgun | 134.3 → 200.0 | One round in the expected-damage model |
| Breacher | 52.8 → 56.9 | 240 → 240 ms |
| Mauler Double | 114.8 → 132.9 | One round in the expected-damage model |
| Riptide Auto-12 | 100.7 → 107.4 | One round in the expected-damage model |

The slower Tide now has 200 points of potential pellet damage per shot and the faster Breacher has 112, with a 240 ms cycle and a 12-round magazine. The Mauler's two-round capacity comes with high burst damage and a longer follow-up than before. These comparisons guide the initial competitive tuning. Human playtests and fitted attachment comparisons still need coverage.

## Milestones

- [x] Audit the existing system boundaries and capture a repeatable simulation baseline.
- [x] Restore Horde startup and clear queued simulation work on match teardown.
- [x] Reset spectator target, camera pose, and shot history at match exit while retaining the selected spectator mode.
- [x] Scope replicated input, commands, rules, private state, snapshots, and effects to the current match epoch. Clients and servers need the same protocol revision.
- [x] Keep reconnect recovery within the current match. A guest who misses a relaunch joins with fresh combat state.
- [x] Process lobby clicks after UI interaction and reuse the generated world for a mode switch on the same map recipe. Navigation, collision, and presentation are still rebuilt. Mode-change latency, focus continuity, and mode-specific settings still need verification.
- [x] Preserve per-mode team size, score limit and respawn time across lobby mode changes. Keep reliable effects and settings queued after a welcome or relaunch. Use the equipped weapon in the roster and third-person rigs. Initialize injury, cover and flashlight state from the first remote snapshot.
- [x] Add Horde help requests, give-up controls, and one assigned bot rescuer per downed teammate.
- [x] Offer opt-in team revives for supported casual versus modes. Keep the incapacitated player alive, limit movement to crawling, accept help and give-up requests, and defer kill credit until death. The Horde and casual modes still have their own balance and downed-state implementations.
- [x] Make the throwing knife release on press, drop quickly and spin. A direct hit downs an unprotected opponent in the current competitive rules. Horde uses catalog damage for enemies.
- [x] Add a competitive weapon comparison harness and a first SMG/shotgun tuning pass. Keep the Horde catalog and assault rifles on their prior values.
- [x] Add graphics presets and independent camera shake, head bob and dark flashbang controls. Extend the optional effects demo with frame-time percentiles.
- [x] Put Host Lobby and Join Lobby on Iron Town's main screen. Keep setup and offline play behind Host Lobby. Make Join Lobby code-first, with direct-address support and no public lobby list.
- [x] Separate End Match from Close Lobby. The versus host can end a match and return connected guests to the lobby.
- [x] Use acceleration-limited look input for versus and Horde bots. Require both horizontal and vertical alignment before firing. First-person playtesting remains part of bot acceptance.
- [x] Remove night and thermal vision code, bindings, and replicated state. Replace the old thermal attachment at its existing index with the Compact 4X.
- [x] Add tap-to-ping and a hold-to-open team comms wheel on N and D-pad left. The host chooses the marker position, validates requests, and sends them to the requester's team. Bots can respond to Follow, Move Here, and Hold.
- [x] Add shared static materials for penetration, impact cues, and burning. A piercing round can cross one eligible surface and only loses damage beyond the entry. Incendiary rounds can ignite eligible surfaces and fighters. Fires have a twelve-patch limit and bounded propagation. Verified host damage and replication of fire appearance, propagation, and expiry in a loopback match.
- [x] Capture an authoritative replay timeline with bounded frames and timestamped events. Send a death clip to the victim. Use recorded equipment, injury, orientation, and movement for the killcam. Team signals and personal cues stay out of the clip. Full match recording, theater playback, and the live-world effects visible during a killcam remain open.
- [x] Add Shipyard and Train Station to the versus map rotation. Spawn and navigation checks cover both maps, including ship decks above deep water and rail station footbridges.
- [x] Randomize respawns in Team Deathmatch and Scavenge using navigation, cover, enemy distance and sightlines, recent deaths and explosions, exits, and active fire. Standard and ranked team modes use the same server-side selection for bots and humans. Domination, Search and Destroy, and Terrorist Hunt retain their own spawn rules.
- [x] Move map and mode selection into the host's private lobby. The same connection can run Horde or versus. Tests cover changing to Blackfen, starting and ending a Horde run, then returning to Shipyard with the guest's seat preserved.
- [x] Provide a Linux x86-64 playtest AppImage of the protocol 12 checkpoint. The checkpoint passed 155 workspace tests. The packaged client and bundled server connected by code on loopback. Both binaries require symbols through GLIBC 2.30. The release AppImage remains a separate acceptance item.
- [x] Repeat killstreak rewards after the final selected threshold. Score all kills while limiting reward advancement to qualifying kills. Confirm rewards with the firing control and use the minimap to place artillery. Keep supply ropes attached to their crate and swaying canopy. Guided drone missiles still need work.
- [x] Add saved menu settings for interface size, crosshair tint, aim hold or toggle, separate controller deadzones, vibration intensity, and reduced debris. The workspace tests pass with these settings. Physical controller and hardware accessibility checks remain open.
- [x] Add six repeatable stat tracks at a powered Reforge with one-level and five-level purchases. The host checks that the selected weapon is equipped and the player is within reach, then applies the quoted price and stats in a single transaction. Visual grades carry into first-person, third-person, and killcam rigs. Special modification progression and class-specific model redesign remain open.
- [x] Synchronize the Horde swipe animation with the host's damage window. The attack commits to one target and checks distance, height, static walls, and closed doors on impact. The headless regression records a single hit at impact and observes the recovery finish.
- [x] Put Horde pickups on reachable ground, check cover during pickup collection, and show the living enemy count. Before each wave, let the connected survivors ready up and show a summary of the wave just finished.
- [x] Treat one controller direction press as one menu step. Keep arrow buttons individually clickable while preserving a single keyboard and controller focus stop for their setting.
- [x] Keep mode and map choices in the private lobby's pending settings. The loopback test verifies that editing those settings preserves the existing world and network epoch. Pressing Start applies the chosen rules, and switching back restores the mode's map.
- [x] Separate burn damage from individual hit cues. Burning starts a short quiet sizzle and a light warm tint. The loopback fire test verifies continued damage and replicated ignition and expiry without emitting shot feedback on each burn tick.
- [ ] Verify the Armory's long stat bars and perk details below the left selection list in the updated client at multiple interface scales.
- [ ] Verify the centered, level iron sights in the updated client, including the Prairie Lever during action cycling.
- [ ] Verify the Helios Rocket Launcher, cylindrical silos, redesigned pickups, and procedural town size selection in the playtest build.
- [ ] Play the recorded game camera from the last five seconds of the killer's view. A native loopback trial delivered 23 rendered frames from the shooter to the victim. Complete playback verification, bot POV recording, audio and variable network conditions.
- [ ] Finish lifecycle ownership across session, lobby, match, round, and client presentation. Exercise repeated map changes, disconnect, rematch, and stale operations.
- [ ] Measure and improve multiplayer synchronization and lobby responsiveness. Define replay-compatible state and event boundaries alongside protocol work.
- [ ] Complete shared damage, incapacitation, revival, combat physics, and materials.
- [ ] Balance weapons and handling, then update attachments, progression, models, animation, and cosmetics.
- [ ] Improve bot input, POV, and teamwork, then maps, spawning, Horde, equipment, and cover.
- [ ] Improve HUD, accessibility, audio, and quality of life. Validate keyboard and controller flows.
- [ ] Complete spectator and bot-only workflows, implement replay and killcam playback, and finish social and menu work.
- [ ] Verify performance and stability on hardware, stress-test multiplayer and resets, and record final results.
- [ ] Package and smoke-test the completed Iron Town release as a downloadable Linux x86-64 AppImage.

The workspace suite passed 155 tests at the protocol 12 playtest checkpoint. Loopback tests covered private team comms, revives and kill attribution, replicated fires, delivery of an authoritative killcam recording to its victim, and switching between versus and Horde while staying connected. Native menu testing verified the Host and Join actions, persistence of the Potato preset, and code entry using a local HTTP rendezvous board and dedicated server. WAN reachability and the experience across independent consumer networks still need verification.

The first playtest AppImage has SHA-256 `fde843aa02960f4bc4a1f9ce84bc31cd291e3766cce42f0dc2374a29c97cafe7`. The working build subsequently passed 158 workspace tests after the killstreak, accessibility, and Reforge changes, then passed 160 after the Horde swipe changes.

## Playtest 2

`IronTown-Playtest-2-x86_64.AppImage` uses protocol 21 and has SHA-256 `3ffe3f27b50ce4d58cb64e16117a9d5da150e3303aea1cc0cdcebe4c9688cf07`. The ZIP contains the executable AppImage and passed an archive integrity and byte-for-byte hash check. The packaged client launched under Xvfb and joined the bundled server through its code using a local rendezvous board.

A native offline match recorded 51 live frames of an actual bot kill, including the final shot at 5,000 ms. The victim's screen played the clip through a two-second respawn. The playback deadline could close the overlay before the final image appeared when the shot landed at the exact end of the clip. The standalone dedicated server still needs bot camera support. The recording captures game video and has no audio track.

The build also includes the aligned default iron sights, corrected drum magazines, longer Armory stat bars and information beneath the selection list, Gear and Streaks details, menu Back controls, controller navigation and mouse arrow fixes, the Helios, procedural Town size settings, and quieter burn feedback. The all-catalog iron sight pass used 29 default Iron Town configurations. Alternate attachments, movement, recoil, and additional resolutions still need coverage.

## Final killcam frame verification

Playback now displays the last captured image for at least one recording frame period. The five-second recording retains its final image even when a forced capture exceeds the normal frame budget. In an offline native match, bot 200 killed the local player and the overlay displayed the actual image at 5,000 ms. Comparing the screenshot with the recorded footage gave a mean absolute difference of 2.3 per 255 channel values against the final frame, compared with 35.7 against the middle frame. The overlay closed at 5.10 seconds on the test clock.

In a player-hosted loopback match, a live bot killed a remote guest using an ACOG-equipped carbine. The remote guest received 26 actual rendered frames over five seconds, including the scoped final shot at 5,000 ms. The current renderer uses the same first-person weapon parts and reload mechanics as the player view. WAN latency and loss, multiple active bot capture subjects and dedicated-server bot recordings remain open.

`IronTown-Playtest-3-x86_64.AppImage` contains the verified playback and bot presentation fixes. It uses protocol 21 and has SHA-256 `531c3b86eaeb9e39c6567308b11f9ec124684239f0b4cd39856209fd1d0828c2`. The packaged client launched and joined by code on loopback. All 173 workspace tests passed, including the final-frame playback and capture-budget checks. The ZIP passed an integrity check and the served download matched its checksum.

## Weapon handling and variable optics

The working source uses protocol 22 and replay format 3. Each operator's reload preference travels with their input. The authority applies reload timing, ammo transfer and interruption, and the guest receives the resulting magazine and reload progress. Offline and loopback trials exercised all three modes and confirmed that a held semi-automatic trigger did not fire when the reload completed. A tube-reload test interrupted the next shell with a shot, kept the already inserted shell, and verified that holding reload did not start the animation again.

Weapon Handling is reachable from Settings. A native test changed all three modes with the mouse arrows, navigated Back with the mouse and keyboard, and reloaded persisted settings after restarting. In a native sniper test using mouse aim and the X key, the variable optic cycled from 12x to 6x to 8x and back to 12x. The same test verified that auto-switch left a weapon equipped when reserve ammo was available and selected a backup after the magazine and reserve were exhausted.

All 179 workspace tests passed. Coverage includes retaining a legacy X binding, routing controller X between scope and ordinary actions, and receiving a host's scope selection, aim and flashlight in a guest snapshot. The native scope check confirmed the magnification readout was synchronized with the camera and clear of the bottom controls hint.

## Combined branch and killcam

The last distributed AppImage was built on `dcf309c`, the tip shared by `claude/bold-darwin-5003em` and `claude/happy-hypatia-t8o3i4`. The combined working build uses `6094ccb` from `claude/trusting-albattani-0yuxf8`. Its history includes all four remote branches and 53 newer commits, including immediate reactions to incoming fire, remembered death locations, cover and choke-point tactics, loot and purchases, expanded Horde maps, rounded roads, roof navigation, and the rejoin and lobby return changes. The earlier overhaul patch was applied on top of that branch.

The host and join entry points open a private lobby or accept its code. The combined lobby keeps Claude's random and set map choices and Small, Medium and Large selection. The private lobby stages the selection until the host starts. Ending a match returns players to the same session. Closing the lobby is a separate host action from the lobby screen.

Killcam frames use the actual rendered camera dimensions and lossless WebP. A bot camera follows the host's scene render dimensions. Human scope display and magnification travel with the recorded frame. The playback channel carries timestamped stereo game sounds, including the terminal shot, with a short tail over the last frame. It uses the victim's effects volume. Continuous ambience and engine loops are outside the audio capture. The UDP transport has a separate bounded reliable stream for recordings so commands and current world snapshots can arrive while footage is in flight. A large clip can sample fewer complete frames to fit the transfer budget. This leaves the captured pixels intact. The combined source uses game protocol 24 and transport version 2.

Match cleanup discards expired recording requests and keeps in-flight readback entities available for the renderer to finish. The client regression test delivers a GPU completion after match reset and checks that it inserts no old frames into the new recording history.

`IronTown-Playtest-4-x86_64.AppImage` has SHA-256 `790f479a86f16cbe04c86a919f745e7b7b089eb5d07ab7175a0966653894b9f6`. Its ZIP contains the executable and matched the checksum of the ZIP served for download. Both included game binaries require glibc 2.30 at most. Under Xvfb, the packaged client joined by code using a local rendezvous board. In a separate run it started a match and returned to the lobby via End Match in the pause menu.

The workspace run passed 254 tests and had two failures. The three-per-team Search and Destroy soak reached bomb sites without planting. The CinderWorks squad stalled in round five. The 51 versus tests passed, including private-code joining, changing modes, and returning host and guests to the same lobby.

## Work since Playtest 4

- The replay decoder keeps three upcoming frames on a worker queue. The client suspends live world rendering while video is visible and keeps the original image dimensions and timestamps. Capture targets 60 FPS. Player and bot histories expire after five seconds, and static cameras release their old frames too. Bots share the recording camera and recent opponents receive more samples. Local clips have a 112 MiB limit, with a 160 MiB total rolling-history budget. Online clips keep the existing 16 MiB transfer limit.
- A native offline bot test with a 60 Hz simulation clock and a 320×180 render target captured 214 frames at 42.7 FPS. It played for 5.28 seconds with stereo sound. The last image timestamp was 4,983 ms. The shot cue matched the clip's end timestamp.
- Reloads bring the weapon and working hand into view and show a progress bar below the crosshair. Magazine and belt reloads have separate release, insertion and chambering cues. A tube or internal magazine plays one seating sound for each round the simulation adds. The authority emits the sound, including the last round.
- The reload sound comparison used three deterministic takes at 22.05 kHz, with WAV previews exported at gain 0.56. The shell insertion cue was 106 ms. Its peak was 0.663–0.767 and RMS was 0.098–0.101 before the game volume. No take clipped. These measurements cover the procedural samples and the shell timing test.
- Precomputing a reload cue took a median of 163 μs in a pinned-CPU run. Magazine release, insertion, bolt and shell cues took 231, 124, 187 and 117 μs respectively. The prior release, insertion and bolt cues took 164, 100 and 130 μs. The game caches these samples in its sound bank.
- Each transport map has three sizes. The map size control keeps Shipyard or Train Station selected, and a private lobby starts the new map at kickoff. Large layouts extend the cargo yard or rail approaches with more cover and landmarks. Space Station adds bay, corridor and hub lighting and uses authored interior volumes for spawn validation. Other set maps have added fixtures or route details.
- Horde bots now use one controller for look, movement, recoil and weapon input. The new frag damage is 205 over an 11.5 m radius. Game protocol 25 covers the new map variants and shell sound event.

Playtest 5 launched from the packaged Linux AppImage and joined a private lobby by code on loopback. The archive contained the executable and passed a byte-for-byte check against the ZIP served for download. The AppImage SHA-256 is `c149fde76cbc7582bd295c66079653d9e83b6a8df53a390f734ba9145d503bba`. Both Horde squads reached wave six. All 36 Space Station respawns stayed inside the playable volumes in the scripted test. The longer Search and Destroy run still completed without a plant, and the map tests reported fixture placement issues on the mountain stairs and the train platform.

## Bot tactics, capture and targeting verification

- A 53-bot Space Station Hunt fixture ran 2,400 measured simulation updates after warmup. In an isolated run, the Playtest 5 source measured 1.69 ms at p50, 4.27 ms at p95 and 9.50 ms at p99, with 2,034 shots. The working tactics and navigation build measured 1.81 ms, 4.58 ms and 9.81 ms at those percentiles, with 2,722 shots. A repeat under a busy compiler load gave substantially higher times. These figures measure the headless simulation.
- The bot update tries nearby sightlines first, reuses the A* frontier and gives invalid destinations a short retry interval. Rays stop terrain marching at the first solid. Bots retreat from a peek after taking damage and move to a new position if the same cover keeps exposing them. Search and Destroy shares a site change across the attacking squad. Horde bots check their escape routes around closing husks.
- A native test recorded 220 lossless images at 320×180 and about 43.9 FPS with a 60 Hz simulation clock. The last image and shot cue both landed at the clip endpoint of 4,983 ms. The decoded clip played for 5.28 seconds and its stereo track reached the audio sink. The client test with a later image completing out of order confirmed the clip contains the killing frame and shares its encoded bytes with the ring buffer.
- The native streak panel placed a mouse-selected airstrike at `(30.80, 10.78)`. Clicking the map moved the marker without spending it. Keyboard cancellation preserved the reward, and the arrow keys and Enter placed a subsequent strike. The previews use the simulation's blast radii and show each bomb in an airstrike. Sentry and Supply Drop share their ground placement calculation with the client marker.
- A simulated controller moved the strike marker with the left stick and placed the strike at `(-17.30, -7.82)` with A. The brighter Space Station pass rendered all 26 fixtures. The weapon HUD displayed the per-shell reload indicator in that scene.
- Pickup models are shared across pickups, held equipment and flight where applicable. Smoke and flashbangs have different finishes, and ammo, armor and gear have separate ground markers. Game protocol 26 distinguishes the flashbang canister on clients.
- The workspace checkpoint passed 261 tests. That includes 15 soak cases, 53 versus cases and 19 Horde cases. Scavenge anchors move when reports leave them out of engagement range, and the Crossroads staircase now checks head clearance before stepping up under a balcony.
- The native pickup scene showed separate ammunition, armor, smoke, frag, flash, mine and knife silhouettes. Looking at the frag displayed its name above the item. Pickup names are limited to nearby items in the player's line of sight.
- The Audio page has master, effects, ambience and announcer levels. Night mix lowers peaks for loud combat and weather cues while preserving soft footsteps. The stereo replay mix test verifies the same reduction and panning. An Accessibility option enables captions for nearby sounds and their direction during play.
- Spectating supports manual player changes with arrows or the D-pad, and first-person or shoulder views with B or Y. Eliminated players in one-life rounds can cycle through living teammates. Manual spectator seats in the online lobby remain open.

Run the 53-bot fixture with `OZ_SIM_PROFILE=1 cargo test --locked -p iron_town --test soak profile_hunt_with_53_bots -- --ignored --nocapture` when the workspace has no other CPU-heavy jobs.

Playtest 6 packages the killing-frame fix, streak targeting, equipment models and the initial bot tactics pass. Its AppImage SHA-256 is `ffda682e0359d1a3fcdb13e053a9439877c8f593055ab8bb269dbccb85cb38ee`. The packaged client joined by private code, and the archive served for download matched the verified ZIP. The Scavenge pacing adjustment, brighter station fixtures, optional captions and separate audio controls are in the subsequent working build.

Playtest 7 adds the Scavenge pacing adjustment, brighter Space Station fixtures, optional captions, separate audio controls, nearby pickup labels and manual camera switching. All 261 workspace tests passed. The packaged client joined by private code and returned to its lobby after End Match. The ZIP served for download matched the verified ZIP. The AppImage SHA-256 is `c114ebfaf7f28a708a3aabf2e72b2a3ee97b11dba24b1d5f65b5691dd4ddb5ba`.

Direct GPU texture readback skips the extra screenshot render target. A GPU probe returned all 120 sample images with matching pixels and capture timestamps at 317×181. In a single-bot native fixture at 320×180, the screenshot path returned 223 frames and the direct path returned 300 over the same 4,983 ms, from 44.6 to 60.0 FPS. Both produced byte-identical final images and stereo tracks and played for 5.28 seconds on the victim's screen. These capture-cadence checks used a 60 Hz simulation clock and a software renderer. Full-lobby capture cadence and GPU frame time still need separate measurement.

Playtest 8 packages direct capture, faster reactions to failed cover, nearby teammate aim-lane avoidance, and Watch as Spectator inside the host lobby. All 15 soak cases passed. Offline and hosted loopback tests verified observer seats and returning to the same lobby with the same guest seats. The packaged client joined by private code. The AppImage SHA-256 is `68363014d5067ce0c8bf20192ec0f8e7dfde08d3dbf65a77391a9bd604e5ef91`.

The next checkpoint passed 267 workspace tests. That includes four objective cases, 15 soak cases, 55 versus cases and 20 Horde cases. Four bots filled the squad when the host watched Horde, and each map's squad cleared two waves. The Search and Destroy test now checks the planted state directly. A traced round recorded a successful plant before the last defender fell.

The native test of the new results screen first played a 300-frame killcam with the final image and audio at 4,983 ms. It then used Watch Play of the Match to open the saved first-person recording. Highlights use the same decoder and stereo replay path as the killcam. The client no longer maintains a parallel set of ghost poses or reconstructs first-person clips from body transforms.

Two paired 53-bot simulation trials used the same processor affinity and 2,400 measured updates each. Both builds fired 2,496 shots in each trial. Reusing bot contact and sound buffers changed the p99 from 4.57–4.68 ms to 3.02–3.85 ms. Median time was 0.98–1.10 ms before and 0.95–1.04 ms afterward. The benchmark covers headless updates, and larger rendered matches need separate measurements.

Playtest 9 packages the recorded Play of the Match, the four-bot Horde squad and the bot simulation updates. All 267 workspace tests passed. The AppImage launched and joined by private code. Its SHA-256 is `41f8c35709f1325e793e2235008648a2fca2c1c82e561b5c021a074f3c80d99b`.

Playtest 10 packages the adjustable minimap, dedicated bot camera and match archive writer. All 270 workspace tests passed. The packaged client joined by code and the packaged recording server started a match without a display. In a separate native run, an off-screen server sent a connected guest 194 lossless 320×180 frames and 22 audio cues after a bot kill. The terminal frame and gun report both landed at 4,983 ms. The server also saved two completed matches for replay inspection. The Playtest 10 AppImage SHA-256 is `5df44c7bafa8bebb785a288bf21cb1a64351b25919759a17564444a19c946313`.

Playtest 11 packages guest spectator seats and replay theater. The 272-test workspace run covered two guest observers, role changes and ranked restrictions. The AppImage joined by private code as a spectator, then took a combat slot. It also opened a file recorded by Playtest 10. A native theater run verified a ten-second jump while paused, a new subject, shoulder view, 1.5× speed and returning to the main menu. Splitting the simulation-only server entry point from the recording renderer reduced the AppImage from 43.4 MB to 26.3 MB. The Playtest 11 AppImage SHA-256 is `410e5afd3cd0447ed221fbdf7543e7bc926ebb635f50139c5497a2808e3af17c`.

Playtest 12 adds an adjustable HUD safe area, Blue and Gold team markers, rotatable airstrike paths and bot avoidance of squadmates' firing lanes. The native targeting test used simulated controller input to rotate the flight path 15 degrees and deploy. An authoritative test matched the selected path to the actual airstrike. All 272 tests passed, the AppImage joined by code, and the no-window recorder entered play. The AppImage SHA-256 is `0a03371dc1853507863106cccd6a652c2123fc5c145e4b8bedf7c006e7f9fb85`.

The six-bot native capture test recorded 51 lossless frames and 99 stereo cues over 4,983 ms at 320×180. The killing picture and explosion shared a timestamp, and the victim's screen played the clip for 5.28 s. In a separate test, two simultaneous bot camera requests returned distinct terminal frames at the requested simulation timestamp. A duplicate request shared its camera's image.

Playtest 13 packages those simultaneous camera captures and extends match archives to include Horde enemies and pickups. All 273 workspace tests passed. The packaged client joined by code and read archives from both formats. A native theater run sought into a recorded Cinder Works match and attached the correct enemy rigs and ammo model. The AppImage SHA-256 is `f6c809f9360725f0fcfc9222ba95434535fa36858f56af8389410c2beab1aabf`.

## Attachment audit

These decisions cover the shared catalog and the retired thermal optic. The remaining fit, balance and presentation checks apply to the parts being kept as well as the parts being revised.

| Slot | Keep | Improve | Redesign or remove |
| --- | --- | --- | --- |
| Optic | Reflex, Holographic, ACOG 3X, Sniper Scope 8X, Marksman 6X | Iron Sights, Variable 12X, Compact 4X, Hybrid 4X | Thermal Scope removed |
| Muzzle | None, Suppressor, Heavy Suppressor, Choke | Compensator, Muzzle Brake | Flash Hider reduces visible flash by 75% |
| Barrel | Standard Barrel, Long Barrel, Short Barrel, Heavy Barrel, Match Barrel, Sawn-Off | Check fit and muzzle placement on each supported frame | |
| Underbarrel | None, Vertical Grip, Angled Grip, Hand Stop | Tactical Laser | Bipod and Grip Pod need a distinct braced behavior |
| Magazine | Standard Mag, Extended Mag, Fast Mag | Drum Mag, Quad Stack | |
| Stock | Standard Stock, No Stock, Padded Stock, Tactical Stock | Marksman Stock | |
| Ammunition | Standard, FMJ, Match Grade, Buckshot, High Explosive, Standard Cell, Hollow Point, Armor Piercing, Slug, Flechette, Thermobaric | Incendiary, Explosive, Dragon's Breath, Napalm, Overcharge | |

- The Hybrid 4X model has a canted dot. The current optic applies an aiming overlay and a hip-fire modifier. It still needs a usable secondary sight.
- The Flash Hider has a slotted shroud and cuts the flash dimensions to a quarter. First- and third-person muzzle effects and light use the reduced strength. The authoritative shot keeps the standard report and radar visibility. Compensator and Muzzle Brake remain distinct stability options.
- The Bipod and Grip Pod currently apply recoil and spread modifiers across stances. Their bracing animations, activation conditions, and sustained-fire feedback still need work.
- Magazine reviews must check fitting, capacity changes, and reload movement on the actual receiver and feed type. The corrected drum orientation is shared across view models.
- Special ammunition reviews must compare its stated effect with impact behavior and replication. This includes matching the Overcharge description to its penetration behavior and checking visuals for fire and splash effects.

## Hit and burn feedback

Rendered the built-in 22.05 kHz mono effects using fixed take indices. At the configured gain of 0.26, the three burn sizzle takes are 224–238 ms with peak amplitude 0.078–0.087, RMS 0.0121–0.0126, and no clipping. The old Hurt take was 220 ms with peak 0.765 and RMS 0.173. The new impact takes are 157–161 ms with peak 0.663–0.678 and RMS 0.128–0.129. The cue gain is applied before the player's effects volume. These measurements cover the individual cues. Listening and balance against gunfire remain playtest checks.

The [remaining-work checklist](IRON_TOWN_REMAINING.md) maps the verified work and open items to all 38 sections of the original prompt.

Forge is future work. Keep game modes and content data-driven where the current overhaul benefits.
