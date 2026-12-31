# Engine API

Generated from the source by `cargo run -p api_docs`; do not edit by hand.
Look here before writing anything: if the engine has it, use it. If it does not and another
game could want it, add it to the engine (see `AGENTS.md`).

## [`gos_core`](gos_core.md)

`gos_core` - the heart of gos-engine, the program games are made with: projects, nodes, physics,
scripts and co-op, without a screen. The design is in `docs/GOS_ENGINE.md`.

* [`gos_core::api`](gos_core.md#gos_coreapi): Every function a script can call. **A new one is one entry here**: its `///` lines, its arguments and what it gives, in Rust's own types, and what it does. The manual, the help in the editor and completion while typing are made of the same entries.
* [`gos_core::assets`](gos_core.md#gos_coreassets): What is made besides nodes, as data: sprites, sounds, songs and tiles; models are in [`crate::model`]. How they are drawn and played is the program's business; how they move and what they measure is here.
* [`gos_core::book`](gos_core.md#gos_corebook): The manual, made from the same entries the program runs on: every kind of node with its properties and signals, every function, and what a script can hold. Hovering, F1, the HELP tab, completion while typing and `docs/gos-engine` are all views of [`entries`].
* [`gos_core::debug`](gos_core.md#gos_coredebug): Stopping a game in the middle of a line and looking around in it: where to stop, going on line by line, who called whom, and what everything is right there.
* [`gos_core::doc`](gos_core.md#gos_coredoc): What a documented thing is. Nothing a maker of games can use exists without its line of explanation: the macros that declare properties, signals and functions ask for one.
* [`gos_core::edit`](gos_core.md#gos_coreedit): Changes to a project, as messages. Making one gives the ones that take it back, which is undo; sending them to friends is building together.
* [`gos_core::eye`](gos_core.md#gos_coreeye): What each player sees the world from: follows whoever a camera follows, softly, and never from inside a wall.
* [`gos_core::guide`](gos_core.md#gos_coreguide): The part of the manual that is told rather than listed: how to begin, what each workspace is for, and how things are done that nearly every game needs. Its examples are run by a test, so what stands here works.
* [`gos_core::kinds`](gos_core.md#gos_corekinds): Every kind of node there is. **A new kind is one entry here**, and code in [`crate::stage`] or in the drawing that does something with it: the inspector, the files, the scripts, the network and the manual read the entry.
* [`gos_core::land`](gos_core.md#gos_coreland): The shape of the land, the same for whoever draws it and whoever walks on it.
* [`gos_core::act`](gos_core.md#gos_coreact): How a model stands at a moment of a game: the movement it makes, others played over it on some of its limbs, and limbs that are held by scripts.
* [`gos_core::model`](gos_core.md#gos_coremodel): Models, as data: pieces of simple form that are shaped, repeated, painted and cut into one another, hung on limbs, and moved along a line of time.
* [`gos_core::kit`](gos_core.md#gos_corekit): What models are put together from besides plain forms: stuffs to make a piece of, ready parts such as eyes, legs, wheels and windows, and whole models to begin with. All of it is made of ordinary pieces and limbs, and can be changed like anything else.
* [`gos_core::laid`](gos_core.md#gos_corelaid): What a grid is laid with: cells in pieces of 16 to a side, so that a world of a million of them can change in one place without anybody looking at the rest. And the light in it, which falls from the sky and from what shines, around corners and into caves, and gets less with every cell.
* [`gos_core::moves`](gos_core.md#gos_coremoves): Movements that make themselves: a model's limbs are known by their names, so it can be made to walk, fly or strike without a single key set by hand. What comes out are keys like any others.
* [`gos_core::net`](gos_core.md#gos_corenet): What goes between the host and guests: a guest's hands one way, and the other way a report of everything that is no longer as the scene was made. A guest opens the same scene, so what never moved is never sent.
* [`gos_core::preview`](gos_core.md#gos_corepreview): What scripts build before a game begins, for whoever makes it: a script that has a function `preview` runs it at the desk, by itself and beside everything else, and what it spawned and laid stands in the view. It is only shown: nothing of it gets into the project.
* [`gos_core::project`](gos_core.md#gos_coreproject): A whole game as data, and the folder it is kept in: one readable file for each scene, model, sound and script, so that other editors and version control get on with it.
* [`gos_core::scene`](gos_core.md#gos_corescene): Nodes, and the trees they stand in.
* [`gos_core::script`](gos_core.md#gos_corescript): The engine that gives a stage its mind. Each node with a script has a world of its own in which the script runs: `self` is the node, and what it writes without `local` can be read and called by others as `node.name` and `node:name()`.
* [`gos_core::stage`](gos_core.md#gos_corestage): A game that runs: its nodes, what is solid, who plays. [`crate::script`] gives it its mind; without scripts it still walks, falls, rolls and notices.
* [`gos_core::stride`](gos_core.md#gos_corestride): How a walker gets from one place to the next: slides along walls, goes up steps and slopes, stays on the ground downhill. It keeps a hair's breadth from everything ([`SKIN`]), because whoever touches the ground exactly is caught by it.
* [`gos_core::value`](gos_core.md#gos_corevalue): What a property can hold.
* [`gos_core::way`](gos_core.md#gos_coreway): Finding the way on foot: a search over half-metre squares, each as high as the ground there. It looks at the world while it searches, so doors that opened and walls that were built are simply so.

## [`oz_arcade`](oz_arcade.md)

`oz_arcade` - everything a small game needs around its rules.

* [`oz_arcade::app`](oz_arcade.md#oz_arcadeapp): Puts a game together and runs it.
* [`oz_arcade::bricks`](oz_arcade.md#oz_arcadebricks): Walls of blocks: big shapes whose faces each show one of many small pictures, and that carry their own light. What lamps give is worked out beforehand, corner by corner, and so is how much of the sky gets there: a cave is dark although the sun shines above it. The sun and the lamps of the [`Easel`](crate::easel::Easel) come on top, as everywhere.
* [`oz_arcade::clipboard`](oz_arcade.md#oz_arcadeclipboard): Copy and paste, for share codes and invites.
* [`oz_arcade::controls`](oz_arcade.md#oz_arcadecontrols): This frame's hands. Every game walks, looks, pauses and talks the same way; the rest are the game's own [`crate::game::Deed`]s, numbered on from [`Do::first`].
* [`oz_arcade::easel`](oz_arcade.md#oz_arcadeeasel): Drawing by asking. Games build shapes once ([`Sculpt`]), then say each frame what stands where ([`Easel::put`]) and what shines ([`Easel::lamp`]); entities are reused behind it. What does not move is built into the scene once ([`Easel::build`]). The one camera is [`Eye`], and [`Easel::air`] says what sky, sun and haze it looks through.
* [`oz_arcade::film`](oz_arcade.md#oz_arcadefilm): Films a game from a script (see [`crate::script`]): `film name` writes every frame from then on to `name.rgb` and everything heard to `name.txt`, `cut` ends it, `caption WORDS` puts words over the picture. Frames are as many pixels as the window, three bytes each, thirty a second; a pipe of that name works too, so a film need not fit on the disk before it is made small.
* [`oz_arcade::face`](oz_arcade.md#oz_arcadeface): The lettering of the arcade games: strokes on a small grid, thickened and leaned over in code.
* [`oz_arcade::game`](oz_arcade.md#oz_arcadegame): What a game says about itself. One at a time: the shelf may run several, one after another.
* [`oz_arcade::hud`](oz_arcade.md#oz_arcadehud): Words, numbers and bars over the picture. Ask for them every frame; what stays the same costs nothing. Laid out for 1280 by 720, and grows with the window.
* [`oz_arcade::options`](oz_arcade.md#oz_arcadeoptions): Every setting there is, in one table: the settings screen, saving and loading all read it.
* [`oz_arcade::pair`](oz_arcade.md#oz_arcadepair): Two machines in one test: the rules of a game run on a host and a guest who talk over real sockets, without windows, and much faster than life.
* [`oz_arcade::robot`](oz_arcade.md#oz_arcaderobot): Iron Town's robot for any arcade game: its shapes, and how it runs, leaps, slides and waves.
* [`oz_arcade::room`](oz_arcade.md#oz_arcaderoom): Playing together, straight from one computer to another - or alone, which is hosting with nobody else in the room. A game never asks which: it [`Room::say`]s what its player did, the host [`Room::hear`]s it, [`Room::tell`]s everyone what came of it, and [`Room::publish`]es all it knows a few times a second.
* [`oz_arcade::save`](oz_arcade.md#oz_arcadesave): What is kept between sessions: settings, and how far a player has got. Plain text files, each replaced whole so a crash never leaves half of one.
* [`oz_arcade::script`](oz_arcade.md#oz_arcadescript): Drives a game from a script, for pictures and for checking it without hands: `OZ_SCRIPT="wait 1; key Enter; shot title" OZ_SHOTS=dir reflex`. One frame is a thirtieth of a second here however long it takes to draw; with `OZ_REAL=1` the clock on the wall counts (for playing over a real line, which does not hurry with us). A game adds words of its own with [`Words`].
* [`oz_arcade::sfx`](oz_arcade.md#oz_arcadesfx): What sound effects are made of: decaying tones, bells, moving noise, and the place they are heard in.
* [`oz_arcade::shell`](oz_arcade.md#oz_arcadeshell): The screens around a game: title, rooms, settings, controls, pause. Each is a [`View`] made anew every frame from what is true, and drawn again only when it came out different.
* [`oz_arcade::sky`](oz_arcade.md#oz_arcadesky): Skies and what they are made of: noise, stars, cube maps to look at and the light they cast. A game says what is seen in a direction ([`sky_maps`]); everything else follows.
* [`oz_arcade::song`](oz_arcade.md#oz_arcadesong): The synthesiser behind the music. A [`Song`] is written as a tune, chords and a way of playing; [`render`] turns it into two layers that play together: the tune, and the drive (drums and bass) that swells when things get hot.
* [`oz_arcade::sparks`](oz_arcade.md#oz_arcadesparks): Sparks, smoke, rings, streaks and lightning: thousands of small things as one mesh.
* [`oz_arcade::speaker`](oz_arcade.md#oz_arcadespeaker): What is heard: sounds where they happen, a few that never stop, and songs that fade into each other with drums that come in as it gets hot.
* [`oz_arcade::ui`](oz_arcade.md#oz_arcadeui): Draws a [`View`]: a title, things to choose from and a panel of words. Screens describe what they show; how it looks, scrolls and answers the mouse is all here.
* [`oz_arcade::prelude`](oz_arcade.md#oz_arcadeprelude): What most files of a game want.

## [`oz_brick`](oz_brick.md)

`oz_brick` - brick contraptions with real physics, and nothing about how they are drawn.

* [`oz_brick::build`](oz_brick.md#oz_brickbuild): A contraption: parts on the grid, what is tied and wired to what, and the questions the workbench asks about it (does this fit, what moves with what, what is wrong with it).
* [`oz_brick::catalog`](oz_brick.md#oz_brickcatalog): Every part in the game. Shafts, outputs, hooks and sensors all face local +x.
* [`oz_brick::control`](oz_brick.md#oz_brickcontrol): The in-game controller, and the channels that turn it into signals.
* [`oz_brick::designs`](oz_brick.md#oz_brickdesigns): Reference machines, and the drivers that take them through a level. They are built from ordinary parts with ordinary wires: anything they can do, a player can do.
* [`oz_brick::fighters`](oz_brick.md#oz_brickfighters): Ready-made robots for battles, and the drivers inside them. Ordinary parts and ordinary wires again: a player can take any of them to the bench and improve it.
* [`oz_brick::grid`](oz_brick.md#oz_brickgrid): The stud grid: whole-number cells, and the 24 ways a part can sit in them.
* [`oz_brick::level`](oz_brick.md#oz_bricklevel): What a level is made of. Machines drive towards +x; y is up; one unit is one stud.
* [`oz_brick::levels`](oz_brick.md#oz_bricklevels): The hundred levels of the story, twenty places of five, and ten big journeys after them. The first forty are here.
* [`oz_brick::levels::arenas`](oz_brick.md#oz_bricklevelsarenas): Places to break each other's machines in. Not part of the story: they are for battles, and are numbered from [`FIRST`] on.
* [`oz_brick::levels::fields`](oz_brick.md#oz_bricklevelsfields): Places for the games that are neither a crossing, a race nor a battle: gold rush, king of the hill, sumo and football.
* [`oz_brick::levels::puzzles`](oz_brick.md#oz_bricklevelspuzzles): Twelve puzzles. Each has a rule or an obstacle that an ordinary car does not get past, and at least two quite different answers, which stand at the end of this file and are driven by the tests.
* [`oz_brick::levels::tracks`](oz_brick.md#oz_bricklevelstracks): Racetracks. Each is a handful of points that a smooth line goes through; the road, the fences, the bridges and the start all follow from it.
* [`oz_brick::levels::custom`](oz_brick.md#oz_bricklevelscustom): Levels players make: a short list of pieces that compiles to a `Level`, and a check that drives reference machines over it to see whether it can be won.
* [`oz_brick::part`](oz_brick.md#oz_brickpart): What a part is: the cells it fills, the faces that connect, how its halves move, what it does when powered, how it collides and what it looks like. All data; see [`crate::catalog`].
* [`oz_brick::proven`](oz_brick.md#oz_brickproven): Machines known to win each level, found by `examples/prove.rs` and checked by `tests/winnable.rs`. Generated; do not edit by hand.
* [`oz_brick::racers`](oz_brick.md#oz_brickracers): Ready-made machines for the tracks, and robots at the wheel in every game. Nothing here that a player could not build and wire as well.
* [`oz_brick::sim`](oz_brick.md#oz_bricksim): Machines running in a level: rigid bodies, drivetrains, ropes, power, wind, water, triggers.
* [`oz_brick::sim::contest`](oz_brick.md#oz_bricksimcontest): Games that are not about reaching a flag: laps round a track, gold studs, the hill, sumo and football. Who started where, who has what, and when it is over.

## [`oz_client`](oz_client.md)

`oz_client` - everything a player sees, hears and touches.

* [`oz_client::actors`](oz_client.md#oz_clientactors): Visuals for simulated entities.
* [`oz_client::ambient`](oz_client.md#oz_clientambient): The living parts of a map that are only for the eyes: grass, the fountain's spray, flags rippling on the rooftops, and the weather - rain streaking past the camera, grey light for overcast days, thick fog. (The clouds are in `sky`.)
* [`oz_client::announcer`](oz_client.md#oz_clientannouncer): The announcer's voice, if this machine has one.
* [`oz_client::art`](oz_client.md#oz_clientart): Turns block models into GPU meshes.
* [`oz_client::audio`](oz_client.md#oz_clientaudio): Sound playback. Every sound is synthesised by `oz_core::synth`, on background threads while the game starts (what the menu needs first), so nobody waits for it.
* [`oz_client::avatar`](oz_client.md#oz_clientavatar): Robot operators with television heads.
* [`oz_client::avatar::death`](oz_client.md#oz_clientavatardeath): The ways a robot can go down.
* [`oz_client::bindings`](oz_client.md#oz_clientbindings): Remappable keyboard, mouse and gamepad controls.
* [`oz_client::bushes`](oz_client.md#oz_clientbushes): Bushes: the one piece of cover you can walk into. They hide you, but they give you away: anyone moving through one makes it shake and rustle loudly enough to be heard across the street. (They stop no bullets.)
* [`oz_client::career`](oz_client.md#oz_clientcareer): Career: levels, unlocks and rank, kept on this machine.
* [`oz_client::chat`](oz_client.md#oz_clientchat): Text chat: press T, type, Enter to send, Esc to cancel. Messages travel as commands to the host, which relays them to everyone; the last few lines show in the lower left and fade after a while.
* [`oz_client::clipboard`](oz_client.md#oz_clientclipboard): The system clipboard (copy the lobby code, paste it into JOIN). Never fatal: with no clipboard to talk to (a headless box, a sandbox) copying reports failure and pasting finds nothing.
* [`oz_client::compass`](oz_client.md#oz_clientcompass): The compass along the top of a battlefield: which way you look, in words and degrees to call out, with the points, what teammates have marked, and your friends by name.
* [`oz_client::cover`](oz_client.md#oz_clientcover): Snap-to-cover, in the style of the third-person cover shooters.
* [`oz_client::debuglog`](oz_client.md#oz_clientdebuglog): A debug log the player can send back when something goes wrong.
* [`oz_client::devshots`](oz_client.md#oz_clientdevshots): Developer test hooks driven by environment variables. None of this runs unless asked for.
* [`oz_client::dizzy`](oz_client.md#oz_clientdizzy): Little things shared by every rig's animation: the ring of stars that spins over a head knocked silly by a flash, and the springs that rock a body when it is hit.
* [`oz_client::extraction_hud`](oz_client.md#oz_clientextraction_hud): Extraction on screen: the round, district and contract in the corner, the city's alert meter, your bag (slots and value), your ability and its cooldown, the three pickups and where they stand, markers over the pads and the high-value target, and the helicopters themselves. Between rounds `shop_screen` draws the shop (or the run's summary) in place of the results.
* [`oz_client::frametime`](oz_client.md#oz_clientframetime): `OPNIX_FRAMETIME=secs`: a developer's frame-cost probe. Once the match is live it counts frames for that many seconds (after a 3 s settle) and prints the mean, 95th percentile and worst frame time, the meshes in the world and how many of their triangles are drawn, for comparing art passes. With `OZ_TOUR` set the camera visits the same views every run.
* [`oz_client::fx`](oz_client.md#oz_clientfx): One-shot effects: tracers, beams, sparks, gibs and explosions.
* [`oz_client::gunsmith`](oz_client.md#oz_clientgunsmith): The gunsmith: customise a weapon slot by slot while it turns on the showroom stage. Hovering (or focusing with a pad) any part previews it on the 3D model and in the stat bars before you commit; picking it sends an ordinary `EquipPart` command, so the host still validates and charges.
* [`oz_client::help`](oz_client.md#oz_clienthelp): HOW TO PLAY: what every key does, for whichever device is in your hands, and what the mode you are in wants from you. F1 opens and closes it from anywhere (menus or mid-match); it is also on the main menu and the pause menu. Keys are read from the player's own bindings, so it is never out of date.
* [`oz_client::hud`](oz_client.md#oz_clienthud): The heads-up display, drawn as shapes rather than sentences.
* [`oz_client::primer`](oz_client.md#oz_clientprimer): The controls card: for the first moments of a match, the few keys (or pad buttons) that matter most, as small key caps down the left side. F2 turns it off for good (and back on), as does CONTROLS LIST in the HUD settings; F1 opens the full page any time.
* [`oz_client::input`](oz_client.md#oz_clientinput): Device input. Keyboard, mouse and gamepad all feed one [`Controls`] resource; nothing else in the client reads devices directly, so rebinding or adding a device only ever touches this file.
* [`oz_client::underfoot`](oz_client.md#oz_clientunderfoot): What a step sounds like where it lands, and whether that is under a roof.
* [`oz_client::use_action`](oz_client.md#oz_clientuse_action): Resolve the shared use button once, when the press begins.
* [`oz_client::juice`](oz_client.md#oz_clientjuice): Feel-good feedback on top of the plain effects: medal banners for your kills (double kill, headshot, revenge, first blood...), killstreak fanfares and call-in announcements, a heartbeat when you are nearly dead, and a little punch of the view on every kill. Also sends the killstreak call-in controls and targeting overlay.
* [`oz_client::killcam`](oz_client.md#oz_clientkillcam): Kill-cam: after you go down, watch how it happened.
* [`oz_client::layers`](oz_client.md#oz_clientlayers): What lies over what on the screen: every `GlobalZIndex` of the shooters, from the back to the front. Something new goes by the name of what it belongs with, not by a number of its own.
* [`oz_client::launch`](oz_client.md#oz_clientlaunch): Command-line shortcuts past the menu, shared by every game binary.
* [`oz_client::lighting`](oz_client.md#oz_clientlighting): The renderer's side of [`oz_core::lighting`]: every map light is spawned from the map's data, flickers the way its fixture does, comes on at dusk if it is a street lamp, and is budgeted against the camera so only the lights that matter are lit (fading, never popping) and only the nearest key lights cast shadows.
* [`oz_client::loadout`](oz_client.md#oz_clientloadout): The armory: five classes, each with two weapons and their attachments, a perk and a piece of gear, edited on one screen with the gun turning beside the lists.
* [`oz_client::lock`](oz_client.md#oz_clientlock): What a seeker shows and sounds like: brackets closing on an aircraft for whoever is aiming one, the warning for whoever is flying it, and the flares coming off.
* [`oz_client::lod`](oz_client.md#oz_clientlod): Drawing less of what is far away.
* [`oz_client::lobby`](oz_client.md#oz_clientlobby): The versus lobby and the scoreboard.
* [`oz_client::menu`](oz_client.md#oz_clientmenu): Front end: main menu, join screen, settings, pause and game over.
* [`oz_client::naming`](oz_client.md#oz_clientnaming): Choosing your name.
* [`oz_client::objectives`](oz_client.md#oz_clientobjectives): Objective modes on screen (see `oz_sim::objective`).
* [`oz_client::pace`](oz_client.md#oz_clientpace): Keeps the game smooth on big screens and small graphics cards: when frames come too slowly the world is drawn with fewer pixels (the HUD stays sharp), and with more again once there is time for them. How that is decided is in [`oz_engine::pace`].
* [`oz_client::particles`](oz_client.md#oz_clientparticles): Draws `oz_core::particles` and feeds it from the game.
* [`oz_client::predict`](oz_client.md#oz_clientpredict): Client-side shot prediction.
* [`oz_client::qol`](oz_client.md#oz_clientqol): Small things that make the game easier to read:
* [`oz_client::props`](oz_client.md#oz_clientprops): How the breakable parts of a map look: doors on their hinges, window glass, and street clutter - and what it looks like when they break. The simulation (`oz_sim::breakables`) decides what breaks; this module dresses the pieces and plays the moment they go.
* [`oz_client::punch`](oz_client.md#oz_clientpunch): Combat punch: the loud, chunky layer of feedback on top of [`crate::fx`] and [`crate::juice`]. Everything here is client-side and cosmetic: it only reads `FxEvent`s and replicated components, so it works the same for the host, offline and online clients, and never touches the simulation.
* [`oz_client::reel`](oz_client.md#oz_clientreel): A film camera for trailers: `OPNIX_REEL=shots.txt` films a match by a list of shots, frame by frame (however long each takes to draw), with the sounds the game makes, then quits.
* [`oz_client::reconnect`](oz_client.md#oz_clientreconnect): Getting back into a match after the connection drops.
* [`oz_client::retro`](oz_client.md#oz_clientretro): Full-screen ordered colour quantisation, after tonemapping and before UI.
* [`oz_client::scene`](oz_client.md#oz_clientscene): The static world: terrain, sea, props, sky, and the day/night lighting.
* [`oz_client::sky`](oz_client.md#oz_clientsky): The sky of the open maps and the sea round every map: what they are drawn with (`sky.wesl`) and how both follow the hour and the weather.
* [`oz_client::settings`](oz_client.md#oz_clientsettings): Persistent player options, stored as `key=value` lines in the user's config folder.
* [`oz_client::share_ui`](oz_client.md#oz_clientshare_ui): Playing, sending and keeping what players made: the page of one game or map (PLAY, SEND, COPY, KEEP, DELETE), the list of what friends sent, and codes from the clipboard. Every list of games and maps opens the same page with MORE.
* [`oz_client::shop_ui`](oz_client.md#oz_clientshop_ui): The look every shop and upgrade menu shares: one window with a header band (what this is, a line under it, your money on the right), optional tabs, and a list of full-width rows, each reading name and what it does on the left, its level as pips, and the price on the right. No boxes inside boxes: rows are separated by hairlines and light up when focused.
* [`oz_client::showroom`](oz_client.md#oz_clientshowroom): The showroom: a small lit stage, far above the world, that menus use as a backdrop. It shows your robot in the main menu, your squad in the lobby, your class in the loadout screen, a rotating gun in the gunsmith, and a lineup of every pose for model previews.
* [`oz_client::spectate`](oz_client.md#oz_clientspectate): Spectator camera: watch other players over the shoulder.
* [`oz_client::dread`](oz_client.md#oz_clientdread): Horde atmosphere: the things that make the dark feel occupied without getting in the way.
* [`oz_client::statics`](oz_client.md#oz_clientstatics): The static world as drawn: thousands of small pieces merged into meshes the GPU can skip. What is behind you, too far away to cover a pixel, or buried inside a wall costs nothing.
* [`oz_client::stations`](oz_client.md#oz_clientstations): Walk-up stations and build placement.
* [`oz_client::surfaces`](oz_client.md#oz_clientsurfaces): Textured surfaces: every [`oz_core::texture::Surface`] baked into two texture arrays (colour detail and normals, with mipmaps) and drawn by one material.
* [`oz_client::theater`](oz_client.md#oz_clienttheater): Isolated, disk-backed presentation of an authoritative match archive.
* [`oz_client::tactical`](oz_client.md#oz_clienttactical): Tactical HUD and hand state.
* [`oz_client::tags`](oz_client.md#oz_clienttags): Name tags: teammates' names float over their heads, and an enemy's name shows when your crosshair is on them and nothing is in the way. In a battle your friends (people, not bots) show in their own colour however far off they are, through everything.
* [`oz_client::ui`](oz_client.md#oz_clientui): A tiny widget kit: panels, labels and buttons that work the same with a mouse, a keyboard or a gamepad.
* [`oz_client::custom_hud`](oz_client.md#oz_clientcustom_hud): Custom games while they are played: who is ahead, what the round is doing, what you carry, markers over flags, hills, the core, race gates and the titan, and those things themselves in the world. The rules behind it all are `oz_sim::custom`.
* [`oz_client::custom_ui`](oz_client.md#oz_clientcustom_ui): Custom games in the menus: picking a game (ready-made or saved) and the rules editor. Both read `oz_sim::custom::OPTIONS`, so a new rule shows up here by itself. They are opened from the lobby; the host changes the rules, guests read them.
* [`oz_client::forge`](oz_client.md#oz_clientforge): Forge on this machine: the builder's hands. What is looked at, held and marked, and what each button does with it; the map itself and everyone's changes are `oz_sim::forge`.
* [`oz_client::forge::draw`](oz_client.md#oz_clientforgedraw): Forged objects on screen: those that move, glow or do something while a map is played, all of them while it is being built, and what the builder holds, looks at and has marked.
* [`oz_client::forge::files`](oz_client.md#oz_clientforgefiles): Maps and rule sets kept on this machine: one small text file each, in `forge/` and `variants/` inside the game's config folder, so they can be backed up or sent to a friend.
* [`oz_client::forge::menus`](oz_client.md#oz_clientforgemenus): Forge's screens: the shelves of props, one object's settings, the map menu and the list of maps (which the main menu and the lobby open too).
* [`oz_client::forge::overlay`](oz_client.md#oz_clientforgeoverlay): What a builder sees over the picture: the map's name and budget, what the buttons do right now, what is looked at, and what the game has to say.
* [`oz_client::forge::warden`](oz_client.md#oz_clientforgewarden): The WARDEN: the small flying drone a builder is in Forge. A one-eyed ball with a ring of lights round it, two fins and four thrusters that burn harder the faster it goes.
* [`oz_client::view`](oz_client.md#oz_clientview): The first-person view: cameras, the world's render target and the viewmodel.
* [`oz_client::war`](oz_client.md#oz_clientwar): The battlefield as a player sees it (see `oz_sim::war`): vehicles and field works in the world, the camera and controls of whoever crews one, and the screens to build, buy and deploy from.
* [`oz_client::war::hud`](oz_client.md#oz_clientwarhud): The battlefield's own bits of the HUD: supplies, the vehicle you are in, where its gun really points, what you are about to build, and the key chips for all of it.
* [`oz_client::war::machines`](oz_client.md#oz_clientwarmachines): What vehicles and mounted guns look like, piece by piece.
* [`oz_client::war::menu`](oz_client.md#oz_clientwarmenu): The field menu: put works up, buy kit, and the battle map with everywhere you can deploy. It opens on its key in play, and on the map by itself while you are down.
* [`oz_client::war::models`](oz_client.md#oz_clientwarmodels): What field works look like (vehicles and guns are in `machines`).
* [`oz_client::woods`](oz_client.md#oz_clientwoods): Woods and undergrowth: tens of thousands of trees, and grass, ferns and crops wherever somebody is.
* [`oz_client::wreck`](oz_client.md#oz_clientwreck): Robots coming apart.
* [`oz_client::zombies_hud`](oz_client.md#oz_clientzombies_hud): Horde mode on screen: the husks' shambling rigs, the map's furniture (chalk wall buys, perk machines, the salvage crate, the reforge, the generator, arc grates, relay beacons, doors and boards), power-ups, and the HUD - the round in the corner, everyone's points with +10 popups, perk badges, what Use would do here, and the down / revive bars.

## [`oz_core`](oz_core.md)

`oz_core` - engine-agnostic building blocks for Opnix Zone shooters.

* [`oz_core::arsenal`](oz_core.md#oz_corearsenal): Weapons as kits of parts.
* [`oz_core::arsenal::slot`](oz_core.md#oz_corearsenalslot): Slot indices.
* [`oz_core::body`](oz_core.md#oz_corebody): What a creature is built like. The rules may ask (how tall is it, can it be tripped), and `oz_engine::skeleton` gives each of them bones.
* [`oz_core::collide`](oz_core.md#oz_corecollide): Static collision: every wall, floor, stair and prop as an axis-aligned box, bucketed in a coarse grid so movement, line-of-sight and bullets only test the handful of boxes near them.
* [`oz_core::content`](oz_core.md#oz_corecontent): Content definitions and the [`Catalog`] that a game hands to the engine.
* [`oz_core::cost`](oz_core.md#oz_corecost): What each part of a program costs, for whoever makes it quicker: name a part with [`part`], begin with [`watch`], and [`take`] what was spent. As long as nobody watches, a part costs next to nothing.
* [`oz_core::economy`](oz_core.md#oz_coreeconomy): Shared team stock and prices.
* [`oz_core::flush`](oz_core.md#oz_coreflush): Faces that lie in one plane. Two overlapping faces of different paint at the same depth flicker against each other as the camera moves (z-fighting): neither is in front. [`fights`] finds every such pair in a set of parts, and [`separate`] settles them, by growing the smaller piece (the plate on the casing, the cap on the barrel, the trim on the wall) just far enough that it is drawn in front.
* [`oz_core::forge`](oz_core.md#oz_coreforge): Maps players build themselves: a catalogue of props ([`props`]), a map as a base world with a list of placed objects ([`ForgeMap`]), and how those objects collide and are drawn.
* [`oz_core::forge::file`](oz_core.md#oz_coreforgefile): Forged maps as text files: one line per setting, then one line per object.
* [`oz_core::forge::props`](oz_core.md#oz_coreforgeprops): The prop catalogue: everything that can be placed in Forge, made from primitives.
* [`oz_core::forge::starters`](oz_core.md#oz_coreforgestarters): Maps to start from: played as they are, or opened in Forge and taken apart to see how a map with every kind of place in it is made.
* [`oz_core::handling`](oz_core.md#oz_corehandling): How two hands hold a gun and work it: where the grip, the fore end, the magazine and the bolt of any gun are, where each hand is at every moment of a shot and a reload, how a gun kicks and comes back, and where it sits when the eye looks down its sights. One's own hands and those of a friend across the street ask the same functions, so the two cannot differ.
* [`oz_core::history`](oz_core.md#oz_corehistory): Undo that never forgets: going back and doing something else starts a new branch, and the old one stays there to return to.
* [`oz_core::inside`](oz_core.md#oz_coreinside): How far one solid thing is in another: for tests that want nobody's knee in a door. Both are the parts models are made of, as they are drawn, so that what is tested is what is seen.
* [`oz_core::kit`](oz_core.md#oz_corekit): A ready-made arsenal any game can start from.
* [`oz_core::kit::gun`](oz_core.md#oz_corekitgun): Index of each kit gun in [`standard_guns`].
* [`oz_core::letters`](oz_core.md#oz_coreletters): Letters to read: capitals, small letters and the accents of most of Europe, each drawn as a few lines and arcs and made into a real font here. [`Face`] says how: as wide as they are for words, or all as wide as each other for code. ([`crate::strokes`] is lettering for show.)
* [`oz_core::legible`](oz_core.md#oz_corelegible): Whether writing can be read on what is behind it. A game's colors are tested with this, so a pretty gray that nobody can read is found by `cargo test` and not on somebody's sofa.
* [`oz_core::lighting`](oz_core.md#oz_corelighting): Lighting: how every light in the game looks and behaves, apart from any renderer.
* [`oz_core::material`](oz_core.md#oz_corematerial): Surface properties shared by map collision and combat.
* [`oz_core::model`](oz_core.md#oz_coremodel): Block models: every visual asset in the game is a list of painted primitives.
* [`oz_core::named`](oz_core.md#oz_corenamed): Names in place of numbers: [`named_bytes!`](crate::named_bytes) makes an enum that is still a single byte in saves and on the wire, so a bare `u8` can be given names without a new version.
* [`oz_core::noise`](oz_core.md#oz_corenoise): Smooth chance: value noise over a plane ([`value`], [`fbm`]) and through space ([`value3`]), and [`smooth`], the curve under it.
* [`oz_core::quick`](oz_core.md#oz_corequick): Mathematics for what is asked a million times a second: sound above all.
* [`oz_core::rng`](oz_core.md#oz_corerng): Small, fast, deterministic RNG (splitmix64). Same seed, same world - on every machine.
* [`oz_core::robot`](oz_core.md#oz_corerobot): The robot with a television for a head, as painted parts.
* [`oz_core::robot::face`](oz_core.md#oz_corerobotface): Facial expressions, in the order they are baked.
* [`oz_core::sights`](oz_core.md#oz_coresights): Checks a gun's sight picture as it is actually built, block by block.
* [`oz_core::spread`](oz_core.md#oz_corespread): Shares a big job out over the processor's cores.
* [`oz_core::spring`](oz_core.md#oz_corespring): A spring for what is held or worn: it goes to where it should be, and may go a little past.
* [`oz_core::strokes`](oz_core.md#oz_corestrokes): Lettering drawn as strokes on a small grid: thickened into a real font here, or drawn straight onto a picture by whoever needs small signs and labels.
* [`oz_core::swing`](oz_core.md#oz_coreswing): How a blow with something in the hand goes through the air, as whoever swings it sees it: drawn back, through what it hits, and home again, by the same clock the rules strike by.
* [`oz_core::synth`](oz_core.md#oz_coresynth): Procedural sound effects. No audio files ship with the game.
* [`oz_core::synth::engines`](oz_core.md#oz_coresynthengines): Engines, rotors, jets and tracks, modelled on how they make their noise.
* [`oz_core::particles`](oz_core.md#oz_coreparticles): A small CPU particle system: data-driven emitters, a fixed-capacity pool, and nothing engine-specific, so it runs (and is tested) without a renderer. The client draws the pool as camera-facing quads in two batched meshes (glowing and plain); see `oz_client::particles`.
* [`oz_core::particles::preset`](oz_core.md#oz_coreparticlespreset): Ready-made emitters.
* [`oz_core::texture`](oz_core.md#oz_coretexture): Procedural surface textures: brick, concrete, corrugated sheet, tread plate, planks, sandstone blocks and the rest, generated in code like everything else (no image files).
* [`oz_core::ttf`](oz_core.md#oz_corettf): Writes TrueType fonts, so a game can draw its own lettering in code.
* [`oz_core::weapon_progression`](oz_core.md#oz_coreweapon_progression): Repeatable weapon upgrades with finite gameplay multipliers.
* [`oz_core::worldgen`](oz_core.md#oz_coreworldgen): Procedural maps.
* [`oz_core::worldgen::cover`](oz_core.md#oz_coreworldgencover): What lies on the ground: turf, sand, bare rock, fallen leaves. Every corner of the ground has a share of each, and what is drawn goes from one to the next by degrees, the grass thinning out into the sand and the rock coming up through both.
* [`oz_core::worldgen::battlefield`](oz_core.md#oz_coreworldgenbattlefield): Iron Valley: the battlefield. One fixed map, an island 600 m across, made for big teams and vehicles.
* [`oz_core::worldgen::battlefield::coast`](oz_core.md#oz_coreworldgenbattlefieldcoast): The Broken Coast: a battlefield a mile across, six times the size of Iron Valley.
* [`oz_core::worldgen::battlefield::picture`](oz_core.md#oz_coreworldgenbattlefieldpicture): A battlefield from straight above, for the lobby and for telling the maps apart: drawn from the lie of the land alone, without building anything.
* [`oz_core::worldgen::battlefield::theatre`](oz_core.md#oz_coreworldgenbattlefieldtheatre): The great battlefields: islands four kilometres across, no two alike.

## [`oz_engine`](oz_engine.md)

`oz_engine` - what any game here is built on: a window, a fast picture, sculpted and jointed
creatures, words and sound. It knows nothing of any game, nor of shooting: the shooters' kit is
`oz_client`.

* [`oz_engine::art`](oz_engine.md#oz_engineart): Turns block models into GPU meshes.
* [`oz_engine::canvas`](oz_engine.md#oz_enginecanvas): Everything flat is drawn here, on one sheet of real pixels laid over the world: bars, words, maps, marks. One size of pixel for all of it, whatever the window.
* [`oz_engine::capture`](oz_engine.md#oz_enginecapture): Pictures and timings, for checking a game without somebody there to look. Nothing happens unless it is asked for:
* [`oz_engine::clipboard`](oz_engine.md#oz_engineclipboard): The system clipboard (copy the lobby code, paste it into JOIN). Never fatal: with no clipboard to talk to (a headless box, a sandbox) copying reports failure and pasting finds nothing.
* [`oz_engine::cost`](oz_engine.md#oz_enginecost): [`oz_core::cost`] for systems: [`timed`] around one, and what it takes is counted under a name.
* [`oz_engine::eye`](oz_engine.md#oz_engineeye): A camera for the world that looks after itself. Spawn [`WorldEye`] and turn it as you like: its picture is made, kept the right size and shown by [`crate::present`]; how much detail there is follows what the machine can manage ([`crate::pace`]), and what cannot be seen from it is not drawn ([`crate::lod`]).
* [`oz_engine::files`](oz_engine.md#oz_enginefiles): Where a game keeps what is the user's: a folder of its own in this one.
* [`oz_engine::frugal`](oz_engine.md#oz_enginefrugal): What Bevy hands to the graphics card that these games are better off without.
* [`oz_engine::gauge`](oz_engine.md#oz_enginegauge): How fast the game runs, and what holds it up: the processor, the thread that draws, or the graphics card. Costs next to nothing, so it can always be there: for a game to go by, for the player to look at, and in a file for whoever has to find out why it is slow on another machine.
* [`oz_engine::lean`](oz_engine.md#oz_enginelean): The light on everything, for as little as it can be had.
* [`oz_engine::lod`](oz_engine.md#oz_enginelod): Drawing no more than can be seen.
* [`oz_engine::net`](oz_engine.md#oz_enginenet): Closed forms made of triangles, and what can be done to them: turned on a lathe, cut out of a sheet, drawn as a tube, rounded, bent, painted, and cut into one another.
* [`oz_engine::omens`](oz_engine.md#oz_engineomens): The mark over somebody's head who is about to strike: its shape says how the blow comes, and so what answers it; what closes on it says when.
* [`oz_engine::pace`](oz_engine.md#oz_enginepace): How much a machine can be asked to draw, found out by watching it.
* [`oz_engine::present`](oz_engine.md#oz_enginepresent): What is drawn small is shown large, in one go.
* [`oz_engine::retro`](oz_engine.md#oz_engineretro): Full-screen ordered colour quantisation, after tonemapping and before UI.
* [`oz_engine::rig`](oz_engine.md#oz_enginerig): A creature in six sculpted pieces, before it is given bones by [`crate::skeleton`].
* [`oz_engine::sculpt`](oz_engine.md#oz_enginesculpt): Clay: bodies, cloth and iron shaped by hand rather than put together from blocks.
* [`oz_engine::skeleton`](oz_engine.md#oz_engineskeleton): Bodies that bend. A sculpted rig is skinned over two dozen joints, every joint is a spring, and a [`Pose`] only says where the joints would like to be: weight, lag and follow-through come from the springs, and the feet find the floor by themselves.
* [`oz_engine::small`](oz_engine.md#oz_enginesmall): The world drawn smaller than the window, and the words over it still sharp.
* [`oz_engine::speaker`](oz_engine.md#oz_enginespeaker): `oz_sound` to the ears: [`start`] the mixer once and tell it everything through the channel it gives. With `OPNIX_HEAR=film.wav` it goes into that file instead, in step with the pictures [`crate::capture`] takes.
* [`oz_engine::start`](oz_engine.md#oz_enginestart): What every game begins with: the one window of Opnix Zone, its loading screen, and the engine's own drawing. Leave with `oz_shell::Leave`, never with `AppExit`.
* [`oz_engine::surfaces`](oz_engine.md#oz_enginesurfaces): Textured surfaces: every [`oz_core::texture::Surface`] baked into two texture arrays (colour detail and normals, with mipmaps) and drawn by one material.
* [`oz_engine::swift`](oz_engine.md#oz_engineswift): Bevy's own light, without the work nobody sees.
* [`oz_engine::turns`](oz_engine.md#oz_engineturns): Lamps draw their shadows only when these change, and then one after the other.
* [`oz_engine::typeface`](oz_engine.md#oz_enginetypeface): The game's own typeface, built in code like everything else.
* [`oz_engine::warmup`](oz_engine.md#oz_enginewarmup): Whether the renderer has everything it needs. Bevy compiles its pipelines on other threads and draws nothing with one that is not finished, so for the first moments (longer on a slow machine) the picture is black or has holes in it.
* [`oz_engine::volume`](oz_engine.md#oz_enginevolume): Light worked out beforehand, on a grid of boxes: how it is packed for the graphics card.

## [`oz_input`](oz_input.md)

`oz_input` - controllers, keyboards and mice, handled the same way in every game.

* [`oz_input::actions`](oz_input.md#oz_inputactions): A game's whole control scheme: for every action up to two keys (or mouse buttons) and a pad button, all rebindable, saved as text, and named for prompts.
* [`oz_input::bind`](oz_input.md#oz_inputbind): Keyboard keys and mouse buttons as things a player can bind, name and save.
* [`oz_input::chord`](oz_input.md#oz_inputchord): A key or mouse button together with Ctrl, Shift or Alt: "CTRL+SHIFT+Z". For editors, which have more shortcuts than there are keys.
* [`oz_input::device`](oz_input.md#oz_inputdevice): Which device the player is using right now, for prompts, the cursor and rumble.
* [`oz_input::hands`](oz_input.md#oz_inputhands): All the devices, gathered once a frame into one resource. HUSH runs on this.
* [`oz_input::hands::bind`](oz_input.md#oz_inputhandsbind): One physical button: a key, a mouse button or a pad button, with a name for the settings file and one for the screen.
* [`oz_input::hands::device`](oz_input.md#oz_inputhandsdevice): Which device the player is using, and whose pad it is.
* [`oz_input::hands::map`](oz_input.md#oz_inputhandsmap): What each button does, and letting the player change it.
* [`oz_input::hands::nav`](oz_input.md#oz_inputhandsnav): Menu navigation: arrows, D-pad and left stick as one, one step a press, then repeating while held.
* [`oz_input::hands::press`](oz_input.md#oz_inputhandspress): One button over time: remembered presses, taps and holds.
* [`oz_input::hands::rumble`](oz_input.md#oz_inputhandsrumble): Pad rumble. Games ask for it by strength and length; the strongest going wins.
* [`oz_input::hands::stick`](oz_input.md#oz_inputhandsstick): Turning a stick's raw position into something that feels right.
* [`oz_input::nav`](oz_input.md#oz_inputnav): Moving through menus.
* [`oz_input::pad`](oz_input.md#oz_inputpad): Gamepad buttons: their names on the pad in hand, and remapping.
* [`oz_input::rumble`](oz_input.md#oz_inputrumble): Short rumble pulses.
* [`oz_input::stick`](oz_input.md#oz_inputstick): Turning raw stick positions into something pleasant to steer with.

## [`oz_net`](oz_net.md)

`oz_net` - a small host/client message transport over UDP.

* [`oz_net::doorway`](oz_net.md#oz_netdoorway): Finding each other for programs that bring their own transport.
* [`oz_net::fetch`](oz_net.md#oz_netfetch): A large file from the web, onto the disk, on a thread of its own.
* [`oz_net::lan`](oz_net.md#oz_netlan): Finding games and getting reachable without any cloud service.
* [`oz_net::meet`](oz_net.md#oz_netmeet): Everything it takes for two players to find each other, in one place: a game opens a [`Lobby`] or an [`Attempt`], polls it every frame, and is handed a working connection.
* [`oz_net::rendezvous`](oz_net.md#oz_netrendezvous): Join codes, and the message boards that are their second way to work.
* [`oz_net::small`](oz_net.md#oz_netsmall): Messages that say much in few bytes, for what is sent many times a second.

## [`oz_rack`](oz_rack.md)

`oz_rack` - a modular studio as plain Rust: no engine, no sound card, no window.

* [`oz_rack::crew`](oz_rack.md#oz_rackcrew): Many processors on one patch.
* [`oz_rack::def`](oz_rack.md#oz_rackdef): What a module is.
* [`oz_rack::dsp`](oz_rack.md#oz_rackdsp): The pieces modules are made of.
* [`oz_rack::face`](oz_rack.md#oz_rackface): Where everything sits on a panel. Nobody places a knob by hand: the entry says what there is and in what order, and it is laid out the same way every time: name, lights, screen, knobs, then inputs, then outputs at the bottom.
* [`oz_rack::graph`](oz_rack.md#oz_rackgraph): A patch and what plays it.
* [`oz_rack::modules`](oz_rack.md#oz_rackmodules): Every module there is. Adding one is one entry in the file of its kind: its panel, jacks, lights, help and place in the catalogue all come from it.
* [`oz_rack::reel`](oz_rack.md#oz_rackreel): Recordings. The sound thread writes and reads them while other threads draw, save or send them: every sample is its own atomic, so nobody ever waits.
* [`oz_rack::score`](oz_rack.md#oz_rackscore): Songs as the studio computer keeps them: eight tracks, sixteen patterns, and the order the patterns come in. Where in a song the music is follows from the shared clock alone, so everybody in a studio is always at the same note.
* [`oz_rack::space`](oz_rack.md#oz_rackspace): Sound in a room, heard by one person. Every loudspeaker reaches the ears straight and off each wall, a little later at the far ear, duller from behind or through a wall, and feeds the room's own ringing, which is long in a bare room and short in one full of sofas and foam.

## [`oz_shell`](oz_shell.md)

What makes Opnix Zone one program: every game and the shelf share one window ([`frame`]),
one loading screen between them ([`curtain`]), one lettering for both ([`typeface`]) and the
settings that are about the player rather than a game ([`shared`]).

* [`oz_shell::card`](oz_shell.md#oz_shellcard): What draws the picture: a graphics card of its own, one that is part of the processor, an old one, or no card at all. A game knows from it how much to ask for before the first frame.
* [`oz_shell::curtain`](oz_shell.md#oz_shellcurtain): The way from one place to the next: the picture goes dark, the loading screen says where to, and it opens again once everything there can be drawn. The same screen stands on both sides of the change, so it reads as one.
* [`oz_shell::fit`](oz_shell.md#oz_shellfit): An interface laid out for one size of window, and right in every other.
* [`oz_shell::frame`](oz_shell.md#oz_shellframe): The one window, and what is in it now.
* [`oz_shell::outside`](oz_shell.md#oz_shelloutside): Handing things to the system: opening a file with its program, showing it in its folder, an address in the browser. Never through a shell, so a strange name is only ever a name.
* [`oz_shell::profile`](oz_shell.md#oz_shellprofile): Where a frame's time goes, in any game: `cargo run --release -p opnix_zone --features profile -- slipstone` with `OPNIX_PROFILE=5` prints, every five seconds, what each system, render pass and wait took of each frame. `OPNIX_PROFILE_TOP=n` prints only the first n of them.
* [`oz_shell::shared`](oz_shell.md#oz_shellshared): What a player sets once for every game: their name, how loud it is, and the window.
* [`oz_shell::typeface`](oz_shell.md#oz_shelltypeface): The game's own typeface, built in code like everything else.

## [`oz_sim`](oz_sim.md)

`oz_sim` - the authoritative, headless game simulation.

* [`oz_sim::around`](oz_sim.md#oz_simaround): What stands near a place: things of a map sorted into squares, so that on a map with thousands of doors, cars and crates nobody has to look at all of them.
* [`oz_sim::bots`](oz_sim.md#oz_simbots): AI-controlled players.
* [`oz_sim::breakables`](oz_sim.md#oz_simbreakables): The parts of a map that change as you play: doors, glass and street clutter.
* [`oz_sim::breakables::door`](oz_sim.md#oz_simbreakablesdoor): 
* [`oz_sim::combat`](oz_sim.md#oz_simcombat): Hits, splash damage, projectiles, collision solids and the spatial grid.
* [`oz_sim::comms`](oz_sim.md#oz_simcomms): Team communication. The authority chooses the marker position and audience.
* [`oz_sim::custom`](oz_sim.md#oz_simcustom): Custom games: twelve games, every rule of them on a dial, and ready-made mixes.
* [`oz_sim::custom::pads`](oz_sim.md#oz_simcustompads): The objects of a forged map that do something: pads that throw, lift, speed up and move people about, pads that give things, and fields that kill.
* [`oz_sim::custom::play`](oz_sim.md#oz_simcustomplay): Runs the custom games: who is on which side, flags, hills, the core, infection, the titan, lives and rounds, arms race guns, race gates, and who has won.
* [`oz_sim::custom::mark`](oz_sim.md#oz_simcustommark): What a [`Mark`] is.
* [`oz_sim::custom::boost`](oz_sim.md#oz_simcustomboost): Boosts from pads ([`Boost::kind`]).
* [`oz_sim::enemy`](oz_sim.md#oz_simenemy): Catalog-driven enemy AI.
* [`oz_sim::enemy::pose`](oz_sim.md#oz_simenemypose): Bits of [`Enemy::pose`]: what a husk is busy with, so every client animates it alike.
* [`oz_sim::extraction`](oz_sim.md#oz_simextraction): Extraction: a squad of up to four (bots fill the empty seats) is set down by helicopter in a neon city held by patrolling hostiles (the terrorist hunt's sentries), scavenges it for valuables, and has to get out on one of the pickups to keep what it carries. What gets out is banked; between rounds the squad spends it on guns, upgrades, armour, a bigger bag and an ability, picks the next contract, and goes in again - to a new city, harder each time, for as long as the squad keeps getting out.
* [`oz_sim::extraction::act`](oz_sim.md#oz_simextractionact): `PlayerCommand::Mode` codes for extraction. Shop items are [`shop`] codes below 200.
* [`oz_sim::extraction::shop`](oz_sim.md#oz_simextractionshop): What the shop sells, as `Mode` codes.
* [`oz_sim::extraction::ability`](oz_sim.md#oz_simextractionability): Abilities: one each, used with the killstreak key.
* [`oz_sim::extraction::valuable`](oz_sim.md#oz_simextractionvaluable): What a pickup holds when it is a valuable (see [`Loot::Valuable`]).
* [`oz_sim::extraction::contract`](oz_sim.md#oz_simextractioncontract): Contract modifiers (bits).
* [`oz_sim::extraction::alert`](oz_sim.md#oz_simextractionalert): Alert levels.
* [`oz_sim::extraction::zone`](oz_sim.md#oz_simextractionzone): Pickup timetable and states.
* [`oz_sim::fire`](oz_sim.md#oz_simfire): Authoritative surface fires. Their position and lifetime travel with match state.
* [`oz_sim::forge`](oz_sim.md#oz_simforge): Forge: building a map together, live.
* [`oz_sim::forge::form`](oz_sim.md#oz_simforgeform): What a player is walking about as ([`Player::form`]).
* [`oz_sim::homing`](oz_sim.md#oz_simhoming): Launchers that look for aircraft. Point one at something enemy in the sky and hold it there: once it has a lock the missile will go, and it follows. Pilots are told, and can throw flares: whatever is after them loses its way, and nothing can lock on until they are out.
* [`oz_sim::killstreak`](oz_sim.md#oz_simkillstreak): Killstreaks (versus modes).
* [`oz_sim::killstreak::reward`](oz_sim.md#oz_simkillstreakreward): Reward ids (0 = none).
* [`oz_sim::lagcomp`](oz_sim.md#oz_simlagcomp): Lag compensation.
* [`oz_sim::loader`](oz_sim.md#oz_simloader): Builds worlds off the main thread, so changing the map or the mode never freezes the screen: the lobby (or the results) stays up and running until the next world is ready.
* [`oz_sim::loot`](oz_sim.md#oz_simloot): Scavenge: everyone spawns with a pistol and a spare magazine; everything else is found. Weapons (with whatever parts they come with), ammo, gear and armour lie around the town and come back a while after they are taken. Anyone who goes down drops their gun and some ammo, so the fighting keeps everyone supplied.
* [`oz_sim::nav`](oz_sim.md#oz_simnav): Navigation for AI on every floor: a layered walkability grid built from the map and its static collision, A* search, and line-of-sight path smoothing.
* [`oz_sim::net`](oz_sim.md#oz_simnet): Host/client replication.
* [`oz_sim::objective`](oz_sim.md#oz_simobjective): Objective modes on top of the versus plumbing in [`crate::versus`].
* [`oz_sim::objective::kind`](oz_sim.md#oz_simobjectivekind): Which objective mode is running ([`Objective::kind`]).
* [`oz_sim::objective::bomb`](oz_sim.md#oz_simobjectivebomb): Where the bomb is ([`Objective::bomb`]).
* [`oz_sim::objective::stage`](oz_sim.md#oz_simobjectivestage): Search and destroy round stages ([`Objective::stage`]).
* [`oz_sim::orders`](oz_sim.md#oz_simorders): Validates and applies [`PlayerCommand`]s. Purchases, builds and upgrades all pass through here on the authority, so single-player and online play share one code path and clients can never grant themselves anything.
* [`oz_sim::player`](oz_sim.md#oz_simplayer): Players: input, stances, first-person movement over terrain and buildings, health, burning and respawn.
* [`oz_sim::player::buttons`](oz_sim.md#oz_simplayerbuttons): Bit flags for [`PlayerInput::buttons`].
* [`oz_sim::player::stance`](oz_sim.md#oz_simplayerstance): How a body is holding itself. Stored in [`PlayerInput::stance`].
* [`oz_sim::player::flags`](oz_sim.md#oz_simplayerflags): Presentation bits in [`Player::flags`], replicated so others see what you are doing.
* [`oz_sim::player::part`](oz_sim.md#oz_simplayerpart): Where a hit landed.
* [`oz_sim::player::limb`](oz_sim.md#oz_simplayerlimb): Bits of [`Player::lost`].
* [`oz_sim::referee`](oz_sim.md#oz_simreferee): The host's referee: what a guest's machine says is only taken if a body could have done it.
* [`oz_sim::replay`](oz_sim.md#oz_simreplay): Bounded, versioned recordings taken from the authoritative simulation.
* [`oz_sim::replay::archive`](oz_sim.md#oz_simreplayarchive): Stream an authoritative match to a replay file on a background writer.
* [`oz_sim::revival`](oz_sim.md#oz_simrevival): Optional teammate revives for casual matches. The authority owns the timer, line-of-sight check and final score. Clients use the same crawl restrictions.
* [`oz_sim::session`](oz_sim.md#oz_simsession): Starting and ending matches, and the registry of game modes.
* [`oz_sim::share`](oz_sim.md#oz_simshare): Giving custom games and forged maps to each other.
* [`oz_sim::spawning`](oz_sim.md#oz_simspawning): Safe, varied respawns for free-roaming team matches.
* [`oz_sim::state`](oz_sim.md#oz_simstate): Shared match state, rules, commands and presentation events.
* [`oz_sim::structures`](oz_sim.md#oz_simstructures): Player-built structures (turrets, drills, walls) and ore deposits.
* [`oz_sim::versus`](oz_sim.md#oz_simversus): Team-versus plumbing any mode can switch on with `Rules::pvp`: a pre-match lobby, team balancing, bot backfill, the score limit, and returning to the lobby for a rematch. Also keeps [`MatchState::roster`] up to date for every mode, which is where names and scoreboards come from.
* [`oz_sim::war`](oz_sim.md#oz_simwar): Battlefield: supplies, field works, garrisons and vehicles, on top of the five wide points of [`crate::objective`].
* [`oz_sim::war::air`](oz_sim.md#oz_simwarair): Flying: helicopters and the jump jet.
* [`oz_sim::war::crew`](oz_sim.md#oz_simwarcrew): Bots in a battle: at the wheel, on the guns, putting up works, and going after armour.
* [`oz_sim::war::parking`](oz_sim.md#oz_simwarparking): Where vehicles stand at the start of a match, in every mode: the motor pools and posts of a battlefield, the places marked in Forge, and those a custom game asks for by the bases.
* [`oz_sim::war::vehicle`](oz_sim.md#oz_simwarvehicle): Vehicles: jeeps, tanks and troop carriers, and the guns that never move.
* [`oz_sim::war::deploy`](oz_sim.md#oz_simwardeploy): Deployment choices.
* [`oz_sim::weapons`](oz_sim.md#oz_simweapons): Data-driven weapon firing for every player the authority knows about: humans, remote clients and bots alike.
* [`oz_sim::zombies`](oz_sim.md#oz_simzombies): Horde: round-based co-op survival against husks - scrap robots that gather out in the dark and claw their way in through the barricaded windows (the only way in).
* [`oz_sim::zombies::perk`](oz_sim.md#oz_simzombiesperk): Perks: ids, names and prices. The effects live in [`perk_effects`] and around the module.
* [`oz_sim::zombies::act`](oz_sim.md#oz_simzombiesact): `PlayerCommand::Mode` codes the horde director understands.
* [`oz_sim::zombies::kind`](oz_sim.md#oz_simzombieskind): Catalog enemy indices the horde mode expects.
* [`oz_sim::zombies::special`](oz_sim.md#oz_simzombiesspecial): Special rounds: now and then from round 8, a round with a twist (never two in a row, never on a brute or boss round).
* [`oz_sim::zombies::quest`](oz_sim.md#oz_simzombiesquest): The map's quest, after its curios are woken: a ritual at the altar, held against the horde, that blesses the squad.
* [`oz_sim::zombies::drop`](oz_sim.md#oz_simzombiesdrop): Power-ups husks drop.
* [`oz_sim::zombies::crate_phase`](oz_sim.md#oz_simzombiescrate_phase): Crate phases.
* [`oz_sim::zombies::forge_phase`](oz_sim.md#oz_simzombiesforge_phase): Reforge phases.
* [`oz_sim::prelude`](oz_sim.md#oz_simprelude): 

## [`oz_sound`](oz_sound.md)

`oz_sound` - everything heard, made from nothing while the game runs. No recordings, no
Bevy: `oz_engine::speaker` plays it.

* [`oz_sound::band`](oz_sound.md#oz_soundband): Who plays the music: each instrument drawn once at a few pitches, and played from there.
* [`oz_sound::mixer`](oz_sound.md#oz_soundmixer): Where it all comes together, live: voices placed left and right and behind walls, the room they are in, and the music, which is played note by note as it is needed.
* [`oz_sound::score`](oz_sound.md#oz_soundscore): Music that is played as the game runs. A [`Piece`] says who plays, what they play, and how much has to be going on before they come in; a [`Deck`] plays it, a little differently every time, as notes for the [`crate::mixer`].
* [`oz_sound::shelf`](oz_sound.md#oz_soundshelf): Sounds that are made when they are first wanted, on other threads, so that nothing has to be waited for. A game says what its sounds are ([`Cue`]) and how each is made.
* [`oz_sound::tone`](oz_sound.md#oz_soundtone): Making sound out of nothing: noise, strings, struck things, and throats. Everything the game plays is drawn here, a sample at a time, onto a [`Tape`]. There are no recordings.
