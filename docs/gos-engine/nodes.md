<!-- Made by `cargo run -p gos-engine -- docs` from the code. Change the code, not this. -->

# Nodes

A scene is a tree of these. Scripts read and change every property by its name: `lamp.power = 400`.

## What every node has

| | Holds | |
|---|---|---|
| `at` | vector | Where it is in the world, in metres. Change it to move it at once. |
| `turn` | vector | How it is turned in the world, in degrees around x, y and z. |
| `scale` | vector | How large it is; 1 is as it was made. A single number will do. |
| `own_at` | vector | Where it is, seen from the node it stands in. |
| `own_turn` | vector | How it is turned, seen from the node it stands in. |
| `velocity` | vector | How fast a walker or a body goes, in metres a second. Change it to throw it. |
| `turning` | vector | How a body turns, in degrees a second around x, y and z. |
| `hidden` | boolean | Not drawn, and nothing in it either. A hidden zone notices nobody. |
| `name` | string | What it is called. |
| `kind` | string | What it is: "Walker", "Zone"... Can only be read. |
| `parent` | Node? | The node it stands in. Can only be read. |
| `alive` | boolean | Whether it is still there. Nothing else can be asked of one that is gone. Can only be read. |
| `player` | Player? | Whose it is, for everything in a player's scene. Can only be read. |
| `grounded` | boolean | For walkers: it stands on something. Can only be read. |
| `swims` | boolean | For walkers: it is in water, or in another tile that is `wet`. Can only be read. |
| `ahead` | vector | The way it looks, 1 long. Can only be read. |
| `scene` | string | The scene it was made from. Can only be read. |
| `clock` | number | Seconds since its movement or its time began. Can only be read. |

## Group

Holds other nodes together. Move it and they all move.

*In Godot: Node3D.*

## Scene

Puts another scene here, as often as you like: a tree, an enemy, a room.

*In Godot: PackedScene.*

| Property | Holds | Usually | |
|---|---|---|---|
| `scene` | name of a scene | none | Which scene. |

## Sky

Air, light and sound of the place, and the rules of its world. One to a scene.

*In Godot: WorldEnvironment.*

| Property | Holds | Usually | |
|---|---|---|---|
| `look` | "day" \| "dusk" \| "night" \| "space" \| "storm" \| "toxic" \| "candy" \| "snow" \| "own" \| "hours" | "day" | What is seen overhead, and the light that comes from it. `own` takes the colors below; `hours` goes by `hour`, from day to night. |
| `hour` | number, 0 to 24 | 9 | With `hours`: the time of day. The sun rises at 6, stands highest at 12 and sets at 18; then the moon comes. Scripts let it pass. |
| `top` | color | `#2a5ab0` | With `own`: the color straight up. |
| `rim` | color | `#c8dcf0` | With `own`: the color where the sky meets the ground. The haze has it too. |
| `sun` | number, 0 to 3 | 1 | How bright the sun or moon is, against what is usual for this look. |
| `sun_height` | number, 2 to 90 | 48 | How high the sun stands, in degrees. Low is long shadows. |
| `sun_turn` | number, 0 to 360 | 35 | The direction the sun comes from, in degrees around. |
| `fill` | number, 0 to 3 | 1 | How much light comes from all of the sky. Less is darker shadows. |
| `haze` | number, 8 to 2000 | 260 | How far one can see through the haze, in metres. |
| `song` | name of a song | none | The music here. |
| `heat` | number, 0 to 1 | 0.4 | How much of the song's drums and bass is heard at first. Scripts change it with `sound.heat`. |
| `gravity` | number, -60 to 60 | 22 | How strongly everything falls, in metres a second, every second. |
| `flat` | boolean | false | A flat world, for games seen from the side: nothing leaves the plane it stands on. |
| `floor` | number, -1000 to 1000 | -30 | Below this height things are gone, and players come back to their start. |

## Model

Shows a model, and plays its movements.

*In Godot: MeshInstance3D + AnimationPlayer.*

| Property | Holds | Usually | |
|---|---|---|---|
| `model` | name of a model | none | Which model. |
| `color` | color | `#ffffff` | What its colors are multiplied by. |
| `glow` | number, 0 to 12 | 0 | How brightly it shines by itself. |
| `airy` | boolean | false | It is only light in the air: one sees through it, and it throws no shadow. For beams and ghosts. |
| `clip` | string | none | The movement it makes, from the model's own list. |
| `pace` | number, 0 to 8 | 1 | How fast it makes it. |
| `shadow` | boolean | true | Whether it throws a shadow. |
| `limb` | string | none | The limb of the model it stands in that it goes along with: a sword in `arm_right`. |
| `pose` | string | none | How its limbs are held, which scripts write with `reach`, `aim` and `bend`: `hand_right reach 1 2 3 \| head look 0 1 5`. |

A function of one of these names in its script is called when it happens; others listen with `node:on("name", function)`.

* `clip_done(clip: string)` - A movement that does not go round has ended.
* `cue(name: string, clip: string)` - A moment marked in a movement was passed: a foot came down, a blow landed.

## Sprite

Shows a picture made of pixels, standing in the world. Give it thickness and it is a toy.

*In Godot: AnimatedSprite2D / Sprite3D.*

| Property | Holds | Usually | |
|---|---|---|---|
| `sprite` | name of a sprite | none | Which sprite. |
| `clip` | string | none | The movement it makes, from the sprite's own list. Empty shows the first picture. |
| `pixels` | number, 1 to 128 | 16 | How many of its pixels make a metre. |
| `thick` | number, 0 to 16 | 1 | How thick it is, in pixels. 0 is paper. |
| `facing` | "still" \| "camera" \| "upright" | "still" | Which way it looks: as it was turned, always at the camera, or at it but upright. |
| `flip` | boolean | false | Mirrored, left and right. |
| `color` | color | `#ffffff` | What its colors are multiplied by. |
| `glow` | number, 0 to 12 | 0 | How brightly it shines by itself. |

## Words

Words that stand in the world.

*In Godot: Label3D.*

| Property | Holds | Usually | |
|---|---|---|---|
| `text` | string | "HELLO" | What they say. |
| `tall` | number, 0.05 to 20 | 0.5 | How tall a letter is, in metres. |
| `color` | color | `#ffffff` | Their color. |
| `glow` | number, 0 to 12 | 1 | How brightly they shine by themselves. |
| `facing` | "still" \| "camera" \| "upright" | "still" | Which way they look. |

## Lamp

Light from one place. Put it where something seems to shine.

*In Godot: OmniLight3D.*

| Property | Holds | Usually | |
|---|---|---|---|
| `color` | color | `#ffc47a` | Its color. |
| `power` | number, 0 to 5000 | 160 | How strong it is. A candle is 20, a street lamp 400. |
| `reach` | number, 0.5 to 200 | 14 | How far it reaches, in metres. |
| `flicker` | number, 0 to 1 | 0 | How much it flickers, like a flame. |

## Sparks

Sparks, smoke, rain: many small things that come from here.

*In Godot: GPUParticles3D.*

| Property | Holds | Usually | |
|---|---|---|---|
| `look` | "sparks" \| "fire" \| "smoke" \| "magic" \| "dust" \| "fountain" \| "rain" \| "snow" \| "bubbles" | "sparks" | What they are like. |
| `color` | color | `#ffffff` | Their color. White leaves each look the color it has. |
| `rate` | number, 0 to 400 | 30 | How many a second. |
| `scale` | number, 0.1 to 10 | 1 | How large they are. |
| `speed` | number, 0 to 10 | 1 | How fast they fly. |
| `spread` | number, 0 to 60 | 0.2 | How wide the place is they come from, in metres. |
| `on` | boolean | true | Whether they come at all. |

## Land

The land: hills from a number, with a flat place in the middle to build on if you like.

*In Godot: Terrain3D.*

| Property | Holds | Usually | |
|---|---|---|---|
| `wide` | number, 8 to 600 | 120 | How far it reaches from one side to the other, in metres. |
| `high` | number, 0 to 120 | 9 | How high the hills go, in metres. |
| `apart` | number, 4 to 300 | 42 | How far apart they are, in metres. |
| `seed` | number, 0 to 9999 | 1 | Another number is another land. |
| `flat` | number, 0 to 300 | 12 | How far from the middle it stays flat, in metres. |
| `road` | {vector} | none | A road: it goes from place to place, and the ground is as high there as these are.  It may go back on itself, for a crossing. |
| `road_wide` | number, 0.5 to 40 | 3 | How wide the road is, in metres. |
| `road_color` | color | `#a88c62` | The color of the road. |
| `low` | color | `#4f8a3c` | Its color low down. |
| `top` | color | `#b8b0a0` | Its color on top. |
| `water` | number, -200 to 120 | -200 | How high water stands. Below the lowest ground there is none. |
| `surface` | "plain" \| "brick" \| "concrete" \| "corroded" \| "sheet" \| "tread" \| "panel" \| "grime" \| "planks" \| "ground" \| "plaster" \| "chipped" \| "tiles" \| "fabric" \| "foliage" \| "stone" \| "sandstone" \| "glyphs" \| "asphalt" \| "sand" \| "lino" \| "grain" \| "enamel" \| "soil" \| "paper" \| "snowpack" \| "ice" \| "basalt" \| "thatch" \| "logs" \| "cobble" \| "marble" \| "turf" \| "adobe" \| "redrock" \| "bamboo" \| "crag" \| "strand" \| "litter" \| "scree" | "ground" | What it is made of, as far as one can see. |

## Sound

A sound that is heard from here.

*In Godot: AudioStreamPlayer3D.*

| Property | Holds | Usually | |
|---|---|---|---|
| `sound` | name of a sound | none | Which sound. |
| `now` | boolean | true | Plays it as soon as it is there. |
| `again` | number, 0 to 120 | 0 | Seconds until it plays again; 0 plays it once. |
| `volume` | number, 0 to 2 | 1 | How loud. |
| `pitch` | number, 0.3 to 3 | 1 | How high. 2 is an octave up. |
| `everywhere` | boolean | false | Heard everywhere, not only from here. |

## Solid

A wall, a floor, a crate that does not move. A script may move it, and then it carries what stands on it.

*In Godot: StaticBody3D / AnimatableBody3D.*

| Property | Holds | Usually | |
|---|---|---|---|
| `shape` | "box" \| "ball" \| "can" \| "capsule" \| "ramp" \| "model" | "box" | Its form for bumping into things. `model` takes the box around its model. |
| `size` | vector | 1, 1, 1 | Its measures in metres, before the node's own size is counted. |
| `model` | name of a model | none | A model to show instead of the plain form. |
| `color` | color | `#ffffff` | Its color, or what its model's colors are multiplied by. |
| `surface` | "plain" \| "brick" \| "concrete" \| "corroded" \| "sheet" \| "tread" \| "panel" \| "grime" \| "planks" \| "ground" \| "plaster" \| "chipped" \| "tiles" \| "fabric" \| "foliage" \| "stone" \| "sandstone" \| "glyphs" \| "asphalt" \| "sand" \| "lino" \| "grain" \| "enamel" \| "soil" \| "paper" \| "snowpack" \| "ice" \| "basalt" \| "thatch" \| "logs" \| "cobble" \| "marble" \| "turf" \| "adobe" \| "redrock" \| "bamboo" \| "crag" \| "strand" \| "litter" \| "scree" | "plain" | What it is made of, as far as one can see. |
| `glow` | number, 0 to 12 | 0 | How brightly it shines by itself. 0 is not at all; above 1 it burns. |
| `airy` | boolean | false | It is only light in the air: one sees through it, and it throws no shadow. For beams, ghosts  and force fields. |
| `shadow` | boolean | true | It throws a shadow. |
| `grip` | number, 0 to 2 | 0.7 | How much it holds on to what slides over it. 0 is ice. |
| `bounce` | number, 0 to 1.5 | 0 | How much it throws back what hits it. 1 gives back everything. |
| `one_way` | boolean | false | Can be jumped through from below, and stood on. |

A function of one of these names in its script is called when it happens; others listen with `node:on("name", function)`.

* `touch(other: Node)` - Something ran into it, or stands on it.

## Mover

A solid that moves along its path by itself: a lift, a platform, a saw.

*In Godot: AnimatableBody3D + PathFollow3D.*

| Property | Holds | Usually | |
|---|---|---|---|
| `shape` | "box" \| "ball" \| "can" \| "capsule" \| "ramp" \| "model" | "box" | Its form for bumping into things. `model` takes the box around its model. |
| `size` | vector | 1, 1, 1 | Its measures in metres, before the node's own size is counted. |
| `model` | name of a model | none | A model to show instead of the plain form. |
| `color` | color | `#ffffff` | Its color, or what its model's colors are multiplied by. |
| `surface` | "plain" \| "brick" \| "concrete" \| "corroded" \| "sheet" \| "tread" \| "panel" \| "grime" \| "planks" \| "ground" \| "plaster" \| "chipped" \| "tiles" \| "fabric" \| "foliage" \| "stone" \| "sandstone" \| "glyphs" \| "asphalt" \| "sand" \| "lino" \| "grain" \| "enamel" \| "soil" \| "paper" \| "snowpack" \| "ice" \| "basalt" \| "thatch" \| "logs" \| "cobble" \| "marble" \| "turf" \| "adobe" \| "redrock" \| "bamboo" \| "crag" \| "strand" \| "litter" \| "scree" | "plain" | What it is made of, as far as one can see. |
| `glow` | number, 0 to 12 | 0 | How brightly it shines by itself. 0 is not at all; above 1 it burns. |
| `airy` | boolean | false | It is only light in the air: one sees through it, and it throws no shadow. For beams, ghosts  and force fields. |
| `shadow` | boolean | true | It throws a shadow. |
| `grip` | number, 0 to 2 | 0.7 | How much it holds on to what slides over it. 0 is ice. |
| `bounce` | number, 0 to 1.5 | 0 | How much it throws back what hits it. 1 gives back everything. |
| `path` | {vector} | none | The places it goes to, counted from where it stands. |
| `speed` | number, 0 to 60 | 2.5 | Metres a second. |
| `rest` | number, 0 to 30 | 0.5 | Seconds it waits at each place. |
| `way` | "there and back" \| "round" \| "once" | "there and back" | There and back, round and round, or once. |
| `soft` | boolean | true | Starts and stops softly. |
| `spin` | vector | 0, 0, 0 | How fast it turns, in degrees a second around each axis. |
| `on` | boolean | true | Whether it goes. |
| `one_way` | boolean | false | Can be jumped through from below, and stood on. |

A function of one of these names in its script is called when it happens; others listen with `node:on("name", function)`.

* `arrive(place: number)` - It has come to one of its places.
* `touch(other: Node)` - Something ran into it, or stands on it.

## Body

Falls, rolls, tips over and is pushed about.

*In Godot: RigidBody3D.*

| Property | Holds | Usually | |
|---|---|---|---|
| `shape` | "box" \| "ball" \| "can" \| "capsule" \| "ramp" \| "model" | "box" | Its form for bumping into things. `model` takes the box around its model. |
| `size` | vector | 1, 1, 1 | Its measures in metres, before the node's own size is counted. |
| `model` | name of a model | none | A model to show instead of the plain form. |
| `color` | color | `#ffffff` | Its color, or what its model's colors are multiplied by. |
| `surface` | "plain" \| "brick" \| "concrete" \| "corroded" \| "sheet" \| "tread" \| "panel" \| "grime" \| "planks" \| "ground" \| "plaster" \| "chipped" \| "tiles" \| "fabric" \| "foliage" \| "stone" \| "sandstone" \| "glyphs" \| "asphalt" \| "sand" \| "lino" \| "grain" \| "enamel" \| "soil" \| "paper" \| "snowpack" \| "ice" \| "basalt" \| "thatch" \| "logs" \| "cobble" \| "marble" \| "turf" \| "adobe" \| "redrock" \| "bamboo" \| "crag" \| "strand" \| "litter" \| "scree" | "plain" | What it is made of, as far as one can see. |
| `glow` | number, 0 to 12 | 0 | How brightly it shines by itself. 0 is not at all; above 1 it burns. |
| `airy` | boolean | false | It is only light in the air: one sees through it, and it throws no shadow. For beams, ghosts  and force fields. |
| `shadow` | boolean | true | It throws a shadow. |
| `grip` | number, 0 to 2 | 0.7 | How much it holds on to what slides over it. 0 is ice. |
| `bounce` | number, 0 to 1.5 | 0 | How much it throws back what hits it. 1 gives back everything. |
| `mass` | number, 0.01 to 10000 | 10 | How heavy it is, in kilograms. |
| `drag` | number, 0 to 20 | 0.05 | How soon it stops flying by itself. |
| `turn_drag` | number, 0 to 20 | 0.3 | How soon it stops turning by itself. |
| `weight` | number, -4 to 4 | 1 | How much of the world's gravity it feels. |
| `upright` | boolean | false | Never tips over. |
| `quick` | boolean | false | Looks more often where it is, so that it never flies through a wall. For small quick things. |

A function of one of these names in its script is called when it happens; others listen with `node:on("name", function)`.

* `touch(other: Node, speed: number)` - It has hit something: what, and how hard, in metres a second.

## Walker

Someone who walks, runs and jumps: a player or an enemy. Moves by itself if you say how.

*In Godot: CharacterBody3D.*

| Property | Holds | Usually | |
|---|---|---|---|
| `moves` | "script" \| "free" \| "side" \| "look" \| "drive" \| "fly" | "free" | Who moves it: nobody but the script, or its player: in all directions, only from side  to side, where one looks (first person), like a car, or flying. |
| `speed` | number, 0 to 60 | 6 | Metres a second. |
| `snap` | number, 0.5 to 40 | 12 | How quickly it gets there and stops. Low is ice. |
| `jump` | number, 0 to 40 | 2 | How high it jumps, in metres. 0: it cannot. |
| `jumps` | number, 1 to 9 | 1 | How many jumps before it has to land. |
| `air` | number, 0 to 1 | 0.6 | How much of its speed it can change in the air. |
| `weight` | number, -4 to 4 | 1 | How much of the world's gravity it feels. |
| `tall` | number, 0.2 to 20 | 1.7 | How tall it is, in metres. |
| `wide` | number, 0.05 to 10 | 0.35 | How far it reaches to each side, in metres. |
| `step` | number, 0 to 3 | 0.4 | The highest step it takes without a jump, in metres. |
| `faces` | boolean | true | Turns to where it goes. |
| `jump_with` | string | "jump" | The button that makes it jump. |
| `push` | number, 0 to 10 | 1 | How hard it pushes bodies it runs into. |
| `ghost` | boolean | false | Others can walk through it. |

A function of one of these names in its script is called when it happens; others listen with `node:on("name", function)`.

* `jumped()` - It has left the ground with a jump.
* `landed(speed: number)` - It has come down: how fast it fell, in metres a second.
* `touch(other: Node)` - It ran into something.
* `arrived()` - It is where `walker:go` sent it.
* `fell()` - It fell off the world.

## Zone

A place that notices who comes in and goes out: a coin, a door, a finish line.

*In Godot: Area3D.*

| Property | Holds | Usually | |
|---|---|---|---|
| `shape` | "box" \| "ball" \| "can" \| "capsule" \| "ramp" \| "model" | "box" | Its form for bumping into things. `model` takes the box around its model. |
| `size` | vector | 1, 1, 1 | Its measures in metres, before the node's own size is counted. |
| `only` | string | none | Only notices things of this group. Empty notices all. |
| `walls` | boolean | false | Notices walls and floors too. For arrows and shots, which are zones that fly. |

A function of one of these names in its script is called when it happens; others listen with `node:on("name", function)`.

* `enter(other: Node)` - Something came in.
* `leave(other: Node)` - Something went out.

## Grid

A world of cells, painted with tiles: levels from the side, houses, whole block worlds.

*In Godot: GridMap / TileMapLayer.*

| Property | Holds | Usually | |
|---|---|---|---|
| `tiles` | name of a tile set | none | The set of tiles it is laid with. Empty is the set every project has. |
| `cell` | number, 0.1 to 16 | 1 | How large one cell is, in metres. |
| `cells` | cells | none | What is laid. Paint it in the view. |
| `ghost` | boolean | false | Is only seen: nobody bumps into it. For what lies behind or in front. |
| `lit` | boolean | false | Light falls into it from above, and shines from tiles that cast it, but not through what is dense: caves  are dark. For worlds of blocks; these may be very large, too. Tiles can be seen through here, and be crossed pictures. |
| `far` | number, 0 to 2000 | 0 | When it is `lit`: what is further away than this is not drawn, in metres. 0 draws all of it. |
| `color` | color | `#ffffff` | What its colors are multiplied by. Darker is farther away. |

## Joint

Holds two bodies together, and may be a motor.

*In Godot: HingeJoint3D, ....*

| Property | Holds | Usually | |
|---|---|---|---|
| `how` | "hinge" \| "ball" \| "spring" \| "slide" \| "rope" \| "stiff" | "hinge" | How they are held: turning like a wheel, swinging any way, on a spring, sliding, on a rope, or stiff. |
| `a` | name of a node | none | The first body. Empty is the node this one hangs under. |
| `b` | name of a node | none | The second body. Empty is the world itself. |
| `axis` | vector | 0, 0, 1 | The direction of the axle, or the way it slides. |
| `length` | number, 0 to 100 | 1 | How far apart, for a spring or a rope, in metres. |
| `power` | number, 0 to 10000 | 200 | How strong the spring or the motor is. |
| `motor` | number, -100 to 100 | 0 | How fast the motor turns or slides. 0 with no power turns freely. |

## Robot

A jointed robot that runs, jumps and falls by itself when it stands in a walker. Wears its player's color.

| Property | Holds | Usually | |
|---|---|---|---|
| `color` | color | `#ffffff` | Its color. White is the color of its player. |
| `pose` | "auto" \| "wave" \| "fall" \| "slide" \| "sit" | "auto" | What it does. `auto` follows what its walker does. |
| `face` | number, 0 to 7 | 0 | The face on its screen. |

## Start

Where players come in. Each gets the scene, on a place of their own beside the others.
 Who stands here while you build is only shown: change them in that scene.

*In Godot: MultiplayerSpawner.*

| Property | Holds | Usually | |
|---|---|---|---|
| `scene` | name of a scene | none | What a player is: a scene, usually with a `Walker` on top. |
| `apart` | number, 0 to 20 | 1.2 | How far apart they stand, in metres. |
| `team` | number, 0 to 8 | 0 | Only for players of this team. 0 is for all. |

## Spawner

Puts a scene in, again and again: enemies, meteors, customers.

| Property | Holds | Usually | |
|---|---|---|---|
| `scene` | name of a scene | none | Which scene. |
| `every` | number, 0.05 to 600 | 3 | Seconds between two. |
| `most` | number, 1 to 500 | 5 | How many there may be at once. |
| `total` | number, 0 to 10000 | 0 | How many altogether. 0 never ends. |
| `spread` | number, 0 to 200 | 0 | How far from here they may appear, in metres. |
| `on` | boolean | true | Whether it works. |

A function of one of these names in its script is called when it happens; others listen with `node:on("name", function)`.

* `spawned(node: Node)` - It has put one in.
* `empty()` - The last one is in, and gone.

## Camera

The eye. One that stands in a player's scene is that player's own.

*In Godot: Camera3D + SpringArm3D.*

| Property | Holds | Usually | |
|---|---|---|---|
| `view` | "still" \| "follow" \| "behind" \| "eyes" \| "side" \| "above" | "still" | How it looks: from where it stands; after somebody; from behind, turned by hand;  out of their eyes; from the side; from above. What stands in the camera is seen by those  who look out of their eyes too: a gun, a torch. |
| `after` | name of a node | none | Whom it looks after. Empty is the player, or all players together. |
| `far` | number, 0 to 200 | 7 | How far away, in metres. |
| `lift` | number, -20 to 50 | 1.4 | How far above their feet it looks, in metres. |
| `wide` | number, 20 to 130 | 80 | How much is seen from side to side, in degrees. |
| `flat` | boolean | false | Nothing gets smaller with distance, as on a drawing. Good from the side and above. |
| `soft` | number, 0 to 2 | 0.12 | How softly it comes after. 0 is stuck to them. |
| `ahead` | number, 0 to 20 | 0 | How far it looks ahead of someone who runs, in metres. |
| `through` | boolean | true | What stands between it and whom it looks after turns see-through: trees, posts, roofs.  Walls that can be walked into still push it nearer from behind. |
| `points` | boolean | false | The mouse is a pointer while one plays, for games of building and choosing: `player:over` says  what it points at, and buttons and quick `Slots` on the screen can be clicked without a menu. |
| `on` | boolean | true | Used now. The first that is on is taken. |

## Timer

Counts down, and says when it is over.

*In Godot: Timer.*

| Property | Holds | Usually | |
|---|---|---|---|
| `seconds` | number, 0.01 to 3600 | 1 | How long, in seconds. |
| `again` | boolean | true | Starts again when it is over. |
| `on` | boolean | true | Whether it runs. |

A function of one of these names in its script is called when it happens; others listen with `node:on("name", function)`.

* `done()` - The time is over.

## Label

Words on the screen.

*In Godot: Label.*

| Property | Holds | Usually | |
|---|---|---|---|
| `anchor` | "top left" \| "top" \| "top right" \| "left" \| "middle" \| "right" \| "bottom left" \| "bottom" \| "bottom right" | "top left" | The corner, side or middle of the screen it hangs from. |
| `offset` | vector | 24, 24, 0 | How far right and down from there, on a screen 1280 wide and 720 high. |
| `text` | string | "SCORE {score}" | What they say. `{score}` shows the variable `score` of this node, or of one it stands in;  `[jump]` shows the key or the pad button that is `jump` for whoever reads it. |
| `tall` | number, 8 to 200 | 26 | How tall they are. |
| `color` | color | `#ffffff` | Their color. |
| `loud` | boolean | false | The heavy, leaning letters. |
| `cover` | number, 0 to 1 | 1 | How much they cover. |

## Bar

A bar that is more or less full: health, fuel, time.

*In Godot: ProgressBar.*

| Property | Holds | Usually | |
|---|---|---|---|
| `anchor` | "top left" \| "top" \| "top right" \| "left" \| "middle" \| "right" \| "bottom left" \| "bottom" \| "bottom right" | "top left" | The corner, side or middle of the screen it hangs from. |
| `offset` | vector | 24, 24, 0 | How far right and down from there, on a screen 1280 wide and 720 high. |
| `shows` | string | none | Which variable of this node, or of one it stands in, it shows. Empty shows `full`. |
| `full` | number, 0 to 1000000 | 1 | How full it is, from 0 to `most`. |
| `most` | number, 0.001 to 1000000 | 1 | When it is full. |
| `measure` | vector | 220, 14, 0 | How long and how high. |
| `color` | color | `#a4f03c` | Its color. |

## Panel

A plain plate behind other things on the screen.

*In Godot: Panel.*

| Property | Holds | Usually | |
|---|---|---|---|
| `anchor` | "top left" \| "top" \| "top right" \| "left" \| "middle" \| "right" \| "bottom left" \| "bottom" \| "bottom right" | "top left" | The corner, side or middle of the screen it hangs from. |
| `offset` | vector | 24, 24, 0 | How far right and down from there, on a screen 1280 wide and 720 high. |
| `measure` | vector | 260, 80, 0 | How wide and how high. |
| `color` | color | `#0a0e18` | Its color. |
| `cover` | number, 0 to 1 | 0.7 | How much it covers. |
| `round` | number, 0 to 100 | 10 | How round its corners are. |

## Picture

A sprite on the screen.

*In Godot: TextureRect.*

| Property | Holds | Usually | |
|---|---|---|---|
| `anchor` | "top left" \| "top" \| "top right" \| "left" \| "middle" \| "right" \| "bottom left" \| "bottom" \| "bottom right" | "top left" | The corner, side or middle of the screen it hangs from. |
| `offset` | vector | 24, 24, 0 | How far right and down from there, on a screen 1280 wide and 720 high. |
| `sprite` | name of a sprite | none | Which sprite. |
| `clip` | string | none | The movement it makes. Empty shows the first picture. |
| `scale` | number, 1 to 40 | 4 | How large each of its pixels is. |
| `times` | string | "1" | How often it is shown side by side, as for lives. A variable's name works as well. |

## Choices

Things to choose from, with a controller, the keys or the mouse. Everybody waits while it is open.

*In Godot: VBoxContainer of Buttons.*

| Property | Holds | Usually | |
|---|---|---|---|
| `anchor` | "top left" \| "top" \| "top right" \| "left" \| "middle" \| "right" \| "bottom left" \| "bottom" \| "bottom right" | "top left" | The corner, side or middle of the screen it hangs from. |
| `offset` | vector | 24, 24, 0 | How far right and down from there, on a screen 1280 wide and 720 high. |
| `items` | string | "YES \| NO" | What there is to choose, parted by `\|`. |
| `title` | string | none | What is written above. |
| `words` | string | none | Words between the title and the choices, as long as you like. |
| `open` | boolean | true | Whether it is on the screen. |
| `color` | color | `#ffc43c` | Its color. |

A function of one of these names in its script is called when it happens; others listen with `node:on("name", function)`.

* `choose(index: number, item: string, player: Player)` - Somebody chose: which one, counted from 1, its words, and who.

## Stack

Puts what is in it side by side, under each other or in rows, so that nothing has to be placed by hand.

*In Godot: VBoxContainer / HBoxContainer / GridContainer.*

| Property | Holds | Usually | |
|---|---|---|---|
| `anchor` | "top left" \| "top" \| "top right" \| "left" \| "middle" \| "right" \| "bottom left" \| "bottom" \| "bottom right" | "top left" | The corner, side or middle of the screen it hangs from. |
| `offset` | vector | 24, 24, 0 | How far right and down from there, on a screen 1280 wide and 720 high. |
| `way` | "down" \| "across" \| "rows" | "down" | Under each other, side by side, or in rows of so many. |
| `columns` | number, 1 to 20 | 3 | With `rows`: how many stand side by side. |
| `gap` | number, 0 to 200 | 10 | How far they are from each other. |
| `pad` | number, 0 to 200 | 18 | How far they stay away from its edge. |
| `line` | "start" \| "middle" \| "end" \| "fill" | "fill" | Where each stands if there is more room than it needs, or that it takes all of it. |
| `title` | string | none | Written above them. |
| `measure` | vector | 0, 0, 0 | How wide and how high it is at least. |
| `color` | color | `#0a0e18` | The color of the plate behind them. |
| `cover` | number, 0 to 1 | 0.85 | How much the plate covers. 0 is no plate. |
| `round` | number, 0 to 100 | 14 | How round its corners are. |
| `accent` | color | `#ffc43c` | The color of the title, and of what is lit in it. |

## Menu

A page with buttons and more in it, for a controller, the keys or the mouse: a main menu, a
 shop, settings. Set `open` and it comes up.

*In Godot: CanvasLayer with Controls.*

| Property | Holds | Usually | |
|---|---|---|---|
| `anchor` | "top left" \| "top" \| "top right" \| "left" \| "middle" \| "right" \| "bottom left" \| "bottom" \| "bottom right" | "top left" | The corner, side or middle of the screen it hangs from. |
| `offset` | vector | 24, 24, 0 | How far right and down from there, on a screen 1280 wide and 720 high. |
| `way` | "down" \| "across" \| "rows" | "down" | Under each other, side by side, or in rows of so many. |
| `columns` | number, 1 to 20 | 3 | With `rows`: how many stand side by side. |
| `gap` | number, 0 to 200 | 10 | How far they are from each other. |
| `pad` | number, 0 to 200 | 18 | How far they stay away from its edge. |
| `line` | "start" \| "middle" \| "end" \| "fill" | "fill" | Where each stands if there is more room than it needs, or that it takes all of it. |
| `title` | string | none | Written above them. |
| `measure` | vector | 0, 0, 0 | How wide and how high it is at least. |
| `color` | color | `#0a0e18` | The color of the plate behind them. |
| `cover` | number, 0 to 1 | 0.85 | How much the plate covers. 0 is no plate. |
| `round` | number, 0 to 100 | 14 | How round its corners are. |
| `accent` | color | `#ffc43c` | The color of the title, and of what is lit in it. |
| `open` | boolean | true | Whether it is on the screen. |
| `stops` | "everybody" \| "me" \| "nobody" | "everybody" | Who stands still while it is open: everybody, the player who has it open, or nobody. |
| `key` | string | none | The button of the game that brings it up, by its name in GAME: a bag, a map. Empty: none. |
| `back` | boolean | true | It goes away when BACK is pressed. |
| `dim` | number, 0 to 1 | 0.45 | How dark all behind it gets. |

A function of one of these names in its script is called when it happens; others listen with `node:on("name", function)`.

* `closed(player: Player)` - Somebody left it with BACK.

## Button

Something to press in a `Menu`.

*In Godot: Button.*

| Property | Holds | Usually | |
|---|---|---|---|
| `anchor` | "top left" \| "top" \| "top right" \| "left" \| "middle" \| "right" \| "bottom left" \| "bottom" \| "bottom right" | "top left" | The corner, side or middle of the screen it hangs from. |
| `offset` | vector | 24, 24, 0 | How far right and down from there, on a screen 1280 wide and 720 high. |
| `tall` | number, 8 to 120 | 20 | How tall its letters are. |
| `color` | color | `#1c2434` | Its color. |
| `ink` | color | `#ffffff` | The color of its words. |
| `round` | number, 0 to 100 | 8 | How round its corners are. |
| `text` | string | "PLAY" | What is written on it. `{gold}` shows a variable, as in a Label. |
| `sprite` | name of a sprite | none | A sprite in front of the words. |
| `measure` | vector | 220, 44, 0 | How wide and how high at least. |
| `on` | boolean | true | Whether it can be pressed. If not it is faint. |
| `does` | "only tells" \| "go" \| "again" \| "open" \| "shut" | "only tells" | What it does by itself, without a script: goes to another scene, begins this one anew,  opens another menu, or shuts the one it is in. |
| `scene` | name of a scene | none | With `go`: which scene. |
| `menu` | name of a node | none | With `open`: which menu. The one it is in stays behind it. |

A function of one of these names in its script is called when it happens; others listen with `node:on("name", function)`.

* `press(player: Player)` - Somebody pressed it.

## Switch

On or off, in a `Menu`.

*In Godot: CheckButton.*

| Property | Holds | Usually | |
|---|---|---|---|
| `anchor` | "top left" \| "top" \| "top right" \| "left" \| "middle" \| "right" \| "bottom left" \| "bottom" \| "bottom right" | "top left" | The corner, side or middle of the screen it hangs from. |
| `offset` | vector | 24, 24, 0 | How far right and down from there, on a screen 1280 wide and 720 high. |
| `tall` | number, 8 to 120 | 20 | How tall its letters are. |
| `color` | color | `#1c2434` | Its color. |
| `ink` | color | `#ffffff` | The color of its words. |
| `round` | number, 0 to 100 | 8 | How round its corners are. |
| `text` | string | "SOUND" | What is written beside it. |
| `on` | boolean | true | Whether it is on. |
| `measure` | vector | 220, 40, 0 | How wide and how high at least. |

A function of one of these names in its script is called when it happens; others listen with `node:on("name", function)`.

* `change(on: boolean, player: Player)` - Somebody switched it.

## Slider

A number to be pulled up and down, in a `Menu`.

*In Godot: HSlider.*

| Property | Holds | Usually | |
|---|---|---|---|
| `anchor` | "top left" \| "top" \| "top right" \| "left" \| "middle" \| "right" \| "bottom left" \| "bottom" \| "bottom right" | "top left" | The corner, side or middle of the screen it hangs from. |
| `offset` | vector | 24, 24, 0 | How far right and down from there, on a screen 1280 wide and 720 high. |
| `tall` | number, 8 to 120 | 20 | How tall its letters are. |
| `color` | color | `#1c2434` | Its color. |
| `ink` | color | `#ffffff` | The color of its words. |
| `round` | number, 0 to 100 | 8 | How round its corners are. |
| `text` | string | "VOLUME" | What is written above it. |
| `value` | number, -1000000 to 1000000 | 5 | The number. |
| `low` | number, -1000000 to 1000000 | 0 | The lowest it goes. |
| `high` | number, -1000000 to 1000000 | 10 | The highest. |
| `step` | number, 0.001 to 1000000 | 1 | How far it goes at once. |
| `measure` | vector | 220, 48, 0 | How wide and how high. |

A function of one of these names in its script is called when it happens; others listen with `node:on("name", function)`.

* `change(value: number, player: Player)` - Somebody pulled it.

## Field

A line to write into, in a `Menu`. With a controller up and down go through the letters.

*In Godot: LineEdit.*

| Property | Holds | Usually | |
|---|---|---|---|
| `anchor` | "top left" \| "top" \| "top right" \| "left" \| "middle" \| "right" \| "bottom left" \| "bottom" \| "bottom right" | "top left" | The corner, side or middle of the screen it hangs from. |
| `offset` | vector | 24, 24, 0 | How far right and down from there, on a screen 1280 wide and 720 high. |
| `tall` | number, 8 to 120 | 20 | How tall its letters are. |
| `color` | color | `#1c2434` | Its color. |
| `ink` | color | `#ffffff` | The color of its words. |
| `round` | number, 0 to 100 | 8 | How round its corners are. |
| `text` | string | "YOUR NAME" | What stands in it while it is empty. |
| `value` | string | none | What was written. |
| `most` | number, 1 to 60 | 12 | How many letters it takes. |
| `measure` | vector | 260, 44, 0 | How wide and how high. |

A function of one of these names in its script is called when it happens; others listen with `node:on("name", function)`.

* `change(value: string, player: Player)` - Somebody has written something and is done.

## Tabs

Pages behind each other, in a `Menu`: the first tab shows the first thing in it, the second the second.

*In Godot: TabContainer.*

| Property | Holds | Usually | |
|---|---|---|---|
| `anchor` | "top left" \| "top" \| "top right" \| "left" \| "middle" \| "right" \| "bottom left" \| "bottom" \| "bottom right" | "top left" | The corner, side or middle of the screen it hangs from. |
| `offset` | vector | 24, 24, 0 | How far right and down from there, on a screen 1280 wide and 720 high. |
| `tall` | number, 8 to 120 | 20 | How tall its letters are. |
| `color` | color | `#1c2434` | Its color. |
| `ink` | color | `#ffffff` | The color of its words. |
| `round` | number, 0 to 100 | 8 | How round its corners are. |
| `items` | string | "ITEMS \| MAP \| QUESTS" | What is written on them, parted by `\|`. |
| `at` | number, 1 to 20 | 1 | Which is open, counted from 1. |
| `measure` | vector | 120, 36, 0 | How wide and how high each tab is. |

A function of one of these names in its script is called when it happens; others listen with `node:on("name", function)`.

* `choose(index: number, item: string, player: Player)` - Somebody opened another.

## Slots

Rows of places with things in them: a bag, a hotbar, a shop. In a `Menu` they can be chosen.

*In Godot: GridContainer of TextureButtons.*

| Property | Holds | Usually | |
|---|---|---|---|
| `anchor` | "top left" \| "top" \| "top right" \| "left" \| "middle" \| "right" \| "bottom left" \| "bottom" \| "bottom right" | "top left" | The corner, side or middle of the screen it hangs from. |
| `offset` | vector | 24, 24, 0 | How far right and down from there, on a screen 1280 wide and 720 high. |
| `tall` | number, 8 to 120 | 20 | How tall its letters are. |
| `color` | color | `#1c2434` | Its color. |
| `ink` | color | `#ffffff` | The color of its words. |
| `round` | number, 0 to 100 | 8 | How round its corners are. |
| `items` | string | none | What is in them, parted by `\|`: names of sprites, with how many. `sword \| potion*3 \| \| key`. With a minus in front it is faint. `{bag}` shows a variable. |
| `many` | number, 1 to 100 | 8 | How many places there are. |
| `columns` | number, 1 to 20 | 4 | How many stand side by side. |
| `large` | number, 16 to 200 | 56 | How large each is. |
| `gap` | number, 0 to 60 | 6 | How far they are from each other. |
| `at` | number, 0 to 100 | 0 | The place that is lit, counted from 1; 0 for none. For a hotbar. |
| `quick` | boolean | false | Not in a `Menu`: while one plays, `at` is moved with the number keys, the wheel and the  shoulder buttons of a controller. `choose` tells of it. |

A function of one of these names in its script is called when it happens; others listen with `node:on("name", function)`.

* `choose(index: number, item: string, player: Player)` - Somebody chose one: which place, what is in it, and who.
* `look(index: number, item: string, player: Player)` - The light went to a place in a `Menu`: which, what is in it, and whose it is. For words about it.

## Dial

A ring that is more or less full: a clock, a charge, what is left until it can be used again.

*In Godot: TextureProgressBar (radial).*

| Property | Holds | Usually | |
|---|---|---|---|
| `anchor` | "top left" \| "top" \| "top right" \| "left" \| "middle" \| "right" \| "bottom left" \| "bottom" \| "bottom right" | "top left" | The corner, side or middle of the screen it hangs from. |
| `offset` | vector | 24, 24, 0 | How far right and down from there, on a screen 1280 wide and 720 high. |
| `shows` | string | none | Which variable of this node, or of one it stands in, it shows. Empty shows `full`. |
| `full` | number, 0 to 1000000 | 1 | How full it is, from 0 to `most`. |
| `most` | number, 0.001 to 1000000 | 1 | When it is full. |
| `large` | number, 16 to 600 | 80 | How large it is from side to side. |
| `thick` | number, 1 to 100 | 12 | How thick the ring is. |
| `color` | color | `#4ae0ff` | Its color. |
| `sprite` | name of a sprite | none | A sprite in the middle. |

## Radar

A small map from above, with a dot for everything of some groups. The player is in the middle.

*In Godot: SubViewport minimap.*

| Property | Holds | Usually | |
|---|---|---|---|
| `anchor` | "top left" \| "top" \| "top right" \| "left" \| "middle" \| "right" \| "bottom left" \| "bottom" \| "bottom right" | "top left" | The corner, side or middle of the screen it hangs from. |
| `offset` | vector | 24, 24, 0 | How far right and down from there, on a screen 1280 wide and 720 high. |
| `groups` | string | "enemy red \| coin gold" | What is shown: a group and its color, parted by `\|`. `enemy red \| coin gold`. |
| `reach` | number, 1 to 1000 | 30 | How far it sees, in metres. |
| `measure` | vector | 150, 150, 0 | How wide and how high. |
| `round` | number, 0 to 300 | 75 | How round its corners are. |
| `turns` | boolean | true | It turns with the player: ahead is up. |
| `color` | color | `#0e1a22` | Its color. |
| `cover` | number, 0 to 1 | 0.75 | How much it covers. |

