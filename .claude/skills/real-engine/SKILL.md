---
name: real-engine
description: Build and change a game made with A Real Engine by working in its open editor through the real-engine MCP tools, while the user watches. Use it for anything in a project that has a project.ron - scenes, objects, components, materials, scripts, the look of a level, playing and testing the game, or making a new project.
---

# Working in A Real Engine

The user has the editor open and watches what you do. You work through the
tools of the `real-engine` MCP server, not by editing scene files by hand.
Every tool call that changes the scene shows at once and is one step of undo.

## Start

1. `editor_status`. If no editor is open, `editor_open`. It also says when a
   newer version of the engine is out: tell the user once, and leave installing
   it to them. While they do, the editor is closed for about a minute;
   `editor_open` waits for it.
2. No project yet? `project_create` makes one from a preset (2D or 3D; Empty,
   Jump and run, Shooter, Kart, Flying, Blocks, Adventure, Puzzle, Realistic room, which is a
   furnished room with baked bounced light to walk through in first person, or Hybrid, which changes
   between 3D, low poly, 2D and pixel art, each with or without ASCII, and between all cameras while it is
   played) and opens it.
   It can be played at once. `scripts` chooses what it is written in: Lua,
   JavaScript, TypeScript, C# or Nodes. 3D games come with a first and a third
   person camera, and V changes between them; `default_camera` says which one
   it starts with, and `camera` makes it only one. Ask the user if you do not know which one
   they like. C# makes a game for browsers about 3.5 MB larger.
   Realistic room and finished games are downloaded from GitHub the first time, which can take a
   minute; everything else works without internet.
   Instead of a preset, `finished_game` copies a complete demo, whose scenes and scripts
   are good examples to read: Landscape (water, grass, snow with trails, a road,
   reflections), Gem digger (digging into ground), Meltdown (melting rock with a gun),
   Coin rush (levels, menu, enemies, music), Glyph Mine (2D, ASCII letters), Crate crash (two
   players at one computer, keys that can be changed), Race (opponents, laps, cars as sprites from all around), Coin party (over the network), Sky garden
   (three.js; its script makes the world, so the scene is almost empty), Custom shaders (comic dots, hologram,
   portal, planet, shield, burning away, glass, liquid: read its `.wgsl` files before writing one), and
   Interface parts. Take one if the user wants to begin with a whole game or something
   close to it. It has no `game`, `camera`, `angle` or `scripts` to choose.
3. `scene_objects` shows the scene as a tree. Objects have a number and a
   name. Tools take either; use the number when names repeat.
4. `catalog` lists the kinds of objects, particle effects, meshes, materials
   and components the engine brings.

## The loop

Change something, look at it, then go on.

- `view_picture` with `scene` shows the scene view, with `game` what the
  game's camera sees, with `window` the whole editor. Look after every change
  that can be seen. Do not say something looks right without a picture.
- `view_look` says when something stands between the camera and what it
  looks at, such as a tree, and from which `yaw` the view is free. Use that
  direction, or go closer with a smaller `distance`, before taking a picture.
- `view_show` brings a tab to the front, and `room` lets it fill the editor or
  the whole screen. With `interface` the scene view shows the game's interface,
  which it does by itself in 2D.
- `view_look` moves the scene view. Point it at what you are working on, so
  the user sees it too. `objects_select` does the same and selects.
- `say` puts a short line into the editor's bar. Use it before a larger step,
  so the user knows what is coming.
- `scene_save` when a piece of work is finished. Until then the changes are
  only in the editor. `edit_undo` takes steps back.

## Objects and components

An object has a name, maybe a parent, a place, and components. Components are
written as in a scene file, which is RON:

```
"components": {
  "MeshRenderer": "(mesh: \"sphere\", material: \"water\")",
  "Collider": "(shape: Sphere(radius: 0.5))",
  "RigidBody": "()"
}
```

- Only the fields you name change. `"()"` adds a component with its usual
  values. `null` removes it.
- `"Off": "()"` switches an object off, with everything inside: the game starts
  without it, and it is not drawn in the editor. `null` switches it on, and in the game
  a script does that with `object.active = true`. `find` does not find what is off, so
  keep its parent on and use `parent.children`, or get it before switching it off. What is off is
  loaded ahead of time, so a script can switch whole worlds without a stop.
- `component_describe` shows every field of a component and its choices. Call
  it before using a component for the first time. Do not guess field names:
  a wrong one is refused with the right ones listed.
- Place, rotation and scale have their own arguments: `position` in meters
  with Y up, `rotation` in degrees, `scale`.
- `objects_create` takes many objects in one call. Build a level in a few
  calls, not one call per object. Give `parent` to keep things in groups:
  make an Empty named "Trees" first, then put the trees inside.
- Trees and bushes are built in, so never generate or import models for them.
  Use the kinds Fir, "Snowy fir", Tree, "Autumn tree", "Blossoming tree" and
  Bush, and change the component `Plant` (kind, seed, height, width, leaf_color,
  snow, blossoms and more). For rows and forests use three or four different
  `seed`s, and turn and scale each object a little.
- Cars and sailing ships are built in too: "Go-kart", "Small car", "Sports car", "Off-roader",
  "Pickup", "Van", "Pirate ship", "Sailing ship" and "Sloop". Change the component `Car` (kind,
  seed, length, width, height, wheels, color, accent, stripes, spoiler, rack, solid) or `Ship`
  (seed, length, width, masts, cannons, sails, pirate, rocking, colors, solid). Front is -Z.
  Just move the object: wheels roll and steer by themselves, and a ship rocks on the waves of
  the water below it. Put a ship at the height of the water. One can walk on the decks of a ship.
  Vehicles and figures bring their surfaces (paint, rubber, leather, cloth, fur, wood), which their colors tint. They need no material.
- To let a car drive, add `CarPhysics` (`"()"` is enough, it brings a `RigidBody`) and `TireMarks`, and call
  `entity:drive(throttle, steer, handbrake)` in `fixed_update`, throttle and steer from -1 to 1. Never set the
  velocity of such a car. It has springs, slides, drifts and jumps. Read `entity.car_speed`,
  `entity.sliding` and `entity.grounded`. Tune `top_speed`, `acceleration`, `grip`, `drift`, `help`, `stiffness`,
  `travel` and `lean`. A collider of your own must end above the ground, because the wheels carry the car. In a 2D
  game from above use `Dimension` `D2` and `gravity_scale: 0`.
- Airplanes are built in: "Airplane", "Stunt plane", "Biplane" and "Jet". Change the component `Airplane` (kind
  Trainer, Stunt, Biplane or Jet, length, span, color, accent, stripes, solid). To let one fly, add `PlanePhysics`
  (`"()"` is enough) and call `entity:fly(throttle, pitch, roll, yaw, flaps, brake)` in `fixed_update`: throttle, flaps
  from 0 to 1, pitch from -1, nose down, to 1, nose up, roll and yaw from -1, left, to 1, right. Never set its velocity
  while it flies. It needs speed to carry its weight, so it takes off from a runway, turns by leaning and stalls when it is
  too slow. Read `entity.air_speed`, `climb`, `bank`, `stalled` and `grounded`. Tune `top_speed`, `stall_speed`,
  `acceleration`, `roll`, `pitch`, `help` (1 is easy, 0 real) and `limit` (0 allows loops). Propeller, rudders, flaps and
  wheels move by themselves. Loop the sounds "propeller" or "jet engine" with `entity:tune`. In a 2D game from the side
  put the `Airplane` into an object with `Dimension` `D2`, turned by -90 degrees around Y and with `solid: false`.
- Models and prefabs of the project are placed with `prefab`, such as
  `models/chest.glb`. `prefab_get` lists them and shows what is in one.
- A file that ends in `.geometry.ron` is a graph of geometry nodes, which builds a model, such as a fence along a curve.
  The component `GeometryNodes` shows it: `(file: "models/fence.geometry.ron", material: "default", settings: {"length": Number(8.0)})`.
  `settings` gives the variables of the graph other values for this object: `Number`, `Bool`, `Text`, `Vector` or `Curve((points: [...]))`.
  Scripts change them while the game runs: `entity:set_geometry("height", 2)`, without a value it is as in the file again, and
  `entity:get_geometry("height")`. A curve is a list of vectors, a color is text. Use this for what changes its form, such as something
  that grows or reaches to a place, and `scale` for what only gets larger.
  Add `MeshCollider` to make it solid. Write such a graph with `geometry_from_markdown`: call it without `markdown` first, which
  answers with the rules and every node, and read one with `geometry_get`. Use it for what follows a line or repeats, such as
  fences, railings, stairs, pipes and towers, and for shapes that should stay easy to change. Give what differs from place to
  place a variable with `, shown`. The user drags the points of its curves in the scene, so leave curves as variables.
  The library has some to start from (`library_search` for "geometry nodes"). For the low-poly look the graph is built again with fewer sides on what is round.
  The user sees and changes the same graph in the tab Nodes, beside the model that it builds. So read it with `geometry_get` again before you change it.
- Things for games are built in and need no model file: "Crate", "Chest", "Barrel", "Metal drum", "Rock",
  "Grass block", "Snow block", "Earth platform", "Stone platform", "Wooden platform", "Ice block", "Coin", "Torch", "Fire bowl", "Door", "Window", "Spikes", "Ruin", "Bare tree", "Raft",
  "Jetty" and "Domino". Look there before building a model. Change the component `Prop` (kind, seed, size,
  color, accent, parts, bands, metal, wear, moss, broken, open, filled, solid); a wrong kind of thing is
  worse than a changed color, and `parts` counts boards, bricks or logs. They stand on the ground at their
  object and look to negative Z. Lids, doors, shutters and spikes move by themselves when a script sets `open`:
  `door:set("Prop", { open = 1 })`. They bring their own collision, which an object with a `Collider` of
  its own does not get. Platforms are the kind Block: set `body` (Bricks, Stone, Earth, Wood, Ice)
  and `top` (Bare, Grass, Snow, Sand, Earth, Moss, Slabs, Planks, Ice, Lava, Leaves), `top_color`, `thick`, `hang`, `uneven`,
  `litter` (Usual, Grass, Flowers, Pebbles, Leaves, Mushrooms, Icicles, Crystals) and `tufts` for how much of it. The same
  toppings lie on Rock, Jetty, Raft, Ruin and IceBlock, and footsteps know them. Change `size` and never the scale, and set
  `join_left`, `join_right`, `join_front` or `join_back` where another block goes on side by side. Give a `RigidBody` to let one fall. Embers have no flame: add a fire effect and a light.
- People and enemies: "Person", "Explorer", "Hiker", "Farmer", "Wizard", "Strong person", "Barber", "Child", "Crab", "Horse", "Horse to ride" and "Spiky ball".
  Change the component `Figure` (kind Person, Crab, Horse or Chaser, height, width, head, color, accent, hair
  None/Short/Long/Tail/Curly/Bob/Bun/Quiff, hair_look Cartoon/Stylized/Realistic/LowPoly, beard None/Stubble/Mustache/Goatee/Sideburns/Full/Long/Braided (in the color and look of the hair), hair_color, hat None/Cap/Straw/Pointed/Goggles, hat_color, shirt, sleeves, trousers,
  shoes, boots, vest, vest_color, scarf, scarf_color, bag None/Backpack/Satchel, bag_color, eyes, freckles). They bring their movements: an `AnimationPlayer` or `AnimationStates` on the same object
  has `model: "Person"` (Idle, Walk, Run, Jump, Cheer, Sit, Wave, Swim, Float, Climb, Ride), `model: "Crab"` (Idle, Walk, Snap) or
  `model: "Horse"` (Idle, Walk, Trot, Gallop, Jump, Graze). For a horse, `freckles` are spots, `accent` its socks, `hair_color` its mane, `vest`
  a saddle and `scarf_color` its blanket.
  They have no collision of their own. 3D presets use a Person called `Figure` inside `Player`.
- Swimming, climbing and riding need no scripts for the movement: put `Swimming` and `Climbing` on a player with a
  `CharacterController`, `Climbable` on a wall or ladder with a collider (`rungs` in meters, `sideways: false` for ladders), and `Mount`
  on an animal with a `CharacterController`. The walk script goes on setting the velocity. Get on with `player:ride(horse)`
  and off with `player:get_off()`. Ask for `entity.swimming`, `climbing` and `riding`; the rules in `AnimationStates` know them as values. Give a
  rule for jumping the conditions that these are below 0.5. The players of 3D presets have all of it.
- `Limbs` beside the `AnimationPlayer` puts feet on steps and slopes. Hands hold on with `figure:reach("Hand right", object, { at = vec(..) })`
  until `let_go`, and `figure:watch(object)` turns the head. For something held all the time, set `reach` in the component. The scene view does
  not show it, only the running game.
- First person: show the player's arms on the tool. As children of the camera, the tool and a person with `Figure: (arms_only: true)`, about 1.3 m below the camera, and
  `Limbs: (feet: false, fade: 0, reach: [(part: "Hand right", to: "Tool", at: (..)), (part: "Hand left", to: "Tool", at: (..))])`. The closed hands go along when a script moves the tool.
- `model_save` writes a thing, a figure or what geometry nodes build as a `.glb`, only for people who want the file.
- The Kart preset lets players choose one of six cars, each a `Car` inside `Player`. Their
  sizes, `CarPhysics` and extras are the table `KINDS` in `scripts/garage.lua`, and `kart.lua` drives (`Kinds` in `Garage.cs` in C#).
  A script changes a car with `car:set("Car", {...})`. Give the sizes along with a new `kind`,
  because it keeps those it had.

## The library: look there first

Before you build something common yourself, call `library_search` with one or two words (`door`, `winter`, `coin`) or a
`kind`. There are finished models (`Models`, or only its parts `Things`, `Nature`, `Figures` and `Vehicles`), effects, materials, sounds and songs, and under `Ready to play`
things that already work: `locked-door`, `key`, `coin`, `treasure-chest`, `moving-platform`, `lift`, `crumbling-stone`,
`spring`, `spike-trap`, `checkpoint`, `portal`. Under `Systems` are whole features of several files:
`melt-gun` is a stand from which the player takes a gun that melts rock in four ways, with crosshair, buttons for fingers and both
camera views. `library/melt-gun/gun.prefab.ron` is the gun alone, for a player who has it from the start.
`inventory` is a window with slots and a quick bar, with things on the ground to pick up (`inventory-typescript.prefab.ron` for TypeScript). All of it may be used in games that are sold.

- `library_show` with an `entry` shows it to the user with its picture and adds nothing, for when they should choose.
- `library_add` with the `entry` and a `position` copies the files into `library/<entry>/` and puts the thing there, with all it
  needs. Its answer names the files and the new object. Materials, sounds and songs only come into the project: use the name from the answer.
- The ready-made scripts look for an object named `Player`. Set `who` in the object's `Scripts` values for another one.
- A door stays shut while an object with the name in `key` is in the scene. Coins count in a `UiText` named `Coins`. Spikes call
  `hurt(damage)` in the scripts of whoever they hit: write that function into the player. A portal needs `to` or `scene`.
- Inventory: each object in `library/inventory/items.prefab.ron` is an item, its name is the item's name, and its values of `item.lua` say the rest (`icon`,
  `color`, `most` per slot, `does` and `amount`, `used_up`, `pickup`). Never write a second one, add items there. `Use` calls the function
  named in `does` in the scripts of `Player`, such as `heal(amount, item)`: write it. Scripts use `find("Inventory"):script("inventory")` with
  `add(item, count)`, which gives how many had no room, `remove`, which takes all or none, `count`, `drop(slot)` and `clear()`; other languages
  `send("add", ...)`. The player hears `on_inventory(item, count)` and `on_hold_item(item)`. Things to find are the pickups there, or `pickup.lua` on any prefab. It saves
  once `save_as` has a name.
- The files belong to the project afterwards: change them there. Adding again never replaces them.
- Exports write who made what into `library-credits.txt` by themselves.

## Models from parts

`model_build` makes a model from shapes with measurements, and shows it from four sides. It
is the usual way to anything that is not built in: a lamp, a robot, a bird house, furniture,
a weapon, a machine. The user's window "New model" copies a request for it. Ground and
landscapes are made with `terrain_make` and `world_build` instead.

1. Look at the picture, if there is one (also with your own tools for reading images). Note the
   outline, the proportions (how many times as tall as wide, where each part begins), the colors
   and materials, and think of what the picture hides. Without a picture, decide these first.
2. Call it with `model`, `about`, `picture`, named `colors` and all `parts`, the large ones first.
   Sizes are in meters, Y is up, it stands on y = 0, and its front looks to -Z.
3. Compare the pictures with the original, which is shown beside them. Name what is off, and send
   only that with `change` (parts by `name`) and `remove`. Do at least three rounds: proportions,
   then shapes, then small parts and colors. The first try is never good enough.
4. Look closely with `turn` and `tilt`, and once with `low_poly: true`.

What makes it look good:

- Few large shapes that are right, before many small ones. Exaggerate a little: thick edges, wide feet.
- Let parts go into each other by a centimeter or two. Surfaces in the same place flicker, and
  gaps look broken. What is hidden inside is taken out by itself.
- `turned` for vases, feet, bells, wheels and barrels, `tube` with `smooth` for handles, hoses and
  bent iron, `outline` for boards with a curve, gears, leaves, blades and walls with windows.
- `mirror` and `copies` instead of the same part many times: spokes, planks, rivets, legs.
- `uneven` 0.2 to 0.5 for what is made by hand, 0 for machines. `round` larger for toys.
- Three to five colors, one of them bright and small. `skin` for the material, `lamp` for what shines.
- Rivets, seams and thin lines get `fine_only: true`.
- What a game moves is a group with `at` on its hinge or axle. A script finds it by its name.
- Do not copy a design that belongs to somebody else, such as a figure from a film.

```json
{"model": "stool", "about": "A three-legged stool with a cushion",
 "colors": {"wood": "#8a5a2b", "red": "#b5382e"},
 "parts": [
  {"name": "Seat", "shape": "round", "height": 0.05, "radius": 0.19, "at": [0, 0.42, 0], "color": "wood", "skin": "wood"},
  {"name": "Cushion", "shape": "ball", "size": [0.36, 0.1, 0.36], "at": [0, 0.46, 0], "color": "red", "skin": "soft"},
  {"name": "Leg", "shape": "round", "height": 0.44, "radius": 0.018, "top": 0.026, "at": [0, 0.21, -0.14], "turn": [12, 0, 0],
   "color": "wood", "skin": "wood", "copies": [{"count": 3, "around": "y", "angle": 360}]}]}
```

Then, for example, `{"model": "stool", "change": [{"name": "Seat", "radius": 0.22}]}`. The parts
are kept in `models/stool.parts.json`: read that file before you change a model of an earlier day.

## Prefabs

A prefab is something saved once and used many times, such as a coin.

- `prefab_make` saves an object with everything inside it as a prefab, and
  the object becomes its first use. Do this before placing the same thing
  many times, not after.
- `prefab_replace` makes objects use another prefab or model and keeps their
  places. With `all_alike` it changes every object made from the same one,
  for example all crates to their low-poly version.
- `prefab_unpack` turns an object made from a prefab or model into ordinary
  objects, when one part of this object alone has to be changed, moved or
  removed. It no longer follows its prefab afterwards.
- `prefab_open` opens the prefab itself, `prefab_close` leaves it again.

Change the prefab or only a copy? Ask who should show the change:

| Wanted | Do |
| --- | --- |
| Every coin gets larger, brighter or a new part, in all scenes | `prefab_open`, change it, `prefab_close` |
| One coin stands elsewhere, or is larger | `object_change` on that object: place, turn and size are its own |
| One lamp shines red, the others stay | `object_change` on that object. The component you change is then its own and no longer follows the prefab, the others do |
| One stall has no roof | `prefab_unpack` that object, then change its parts |
| Some coins are a second kind, used often | Unpack one copy, change it, and `prefab_make` it under a new name |

Editing a prefab:

- After `prefab_open` the scene waits as it is, unsaved changes included.
  `scene_objects` lists the prefab's own objects, and the tools for objects,
  materials, the interface, particles, pictures and undo work on them. The
  numbers of the scene's objects do not count until you are back.
- Everything stays below the prefab's first object. It cannot be removed. Its
  own components reach every copy, except those a copy has replaced. A copy has
  a place, turn and size of its own, so to make all copies larger, change the
  objects inside, not the first one.
- `prefab_close` with `unsaved` `save` writes the file, goes back and says which
  objects show the change and which keep their own. With `discard` it drops
  what was not saved. `edit_undo` in the scene does not take a saved prefab
  back: undo while the prefab is open, or open it again.
- For a prefab inside the open one, call `prefab_open` again. `prefab_close`
  goes back one step at a time. A prefab can never contain itself, not
  through another one either.
- The game cannot be started, and the sky and worlds cannot be changed, while
  a prefab is open. The light in the picture is only for editing.
- Always go back to the scene when you are done, and look at a picture of a
  copy there. The scene has to be saved on its own.
- Models (`.glb`) cannot be opened, they come from a modeling program. Leave a
  world's own prefab alone too: change its text, the next build overwrites it.

## Worlds from text

`world_build` makes a whole landscape from a text: ground with hills, streams,
fords, lanes, houses along them and woods. It uses the program Via.

- For a new name, leave out `text` once. You get a small example that works.
  Read `worlds/<name>.toml`, then change it and send it back as `text`.
- x goes east and y goes north there. In the scene, north is -Z and the middle
  of the world is at zero.
- Place your own things next to the world, never inside its prefab: the next
  build overwrites that. Materials and the prefabs of single kinds, such as
  `worlds/<name>/tree_oak.prefab.ron`, are kept, so better models go there.
- An error names the line of the text. Fix it and build again.
- If Via is missing, the user installs it under File, Worlds. Some worlds have
  steps that run programs. Those are skipped unless the user trusts them in a
  terminal. Never do either for them.

## Ground to dig in

`terrain_make` makes ground of volume, with caves, tunnels, arches and
overhangs. Use it when players shall dig, or a flat floor is not enough.

- Start from the nearest `shape`: flat, hills, cliffs (a river between cliffs)
  or arch (a river, a rock arch, tunnels). Then change it with `terrain_shape`.
- `terrain_get` says how high the ground is and what it is made of. Ask it
  before you place things, and put them on the heights it gives.
- A 3D preset has an island of such ground already, in the folder `terrain`. Shape that one. Before making other ground, delete it with
  its sea and the group `Scenery`. Rivers lie below zero, so nothing flat at height zero may cover them.
- Rock, sand and grass come from slope and height. Paint only the exceptions.
  Its colors are in its material: copy "terrain" with `material_set`.
- Caves are dark. Put a warm PointLight in each, and look at a picture. Up to
  256 lamps shine in one picture. Keep their range small: it is what they cost.
- Keep holes at least 1 meter in radius and walls 1 meter thick.
- Scripts dig with `terrain.dig(place, radius, rough)`, ask with
  `terrain.is_solid`, and keep progress with
  `save.write("dug", terrain.changes())` and `terrain.restore`.
- The underside is open: do not let players dig below the lowest meter.

## Figures that find their way

`nav_agent` lets enemies, helpers and crowds walk around walls, up ramps and
stairs, through doors and past each other. Where they can walk comes from
everything solid by itself, also after digging, melting and opening doors.
Never write your own search for ways, and do not move enemies straight at the
player.

- With `follow`, they walk after an object without a script. Otherwise
  `entity:walk_to(player)` or `entity:walk_to(place)` once, not every frame.
  `on_arrive()` is called at the goal.
- `nav_show` shows the ground in blue: look at it when somebody gets stuck.
  `nav_path` says whether a place can be reached, so test levels with it: is
  the key, the exit, every room within reach?
- Give figures that are alike the same radius, height, step and slope. Each
  other size costs ground of its own.
- Enemies that wander: `nav.random(home, 8)`. To put somebody on the ground:
  `nav.nearest(place)`. Whether one can walk straight there:
  `nav.ray(from, to) == nil`.
- Gaps, ledges and ladders need `nav_link`, with both ends on blue ground.
- A curtain gets `NavObstacle` with `blocks: Nothing`, a fan or a lift that
  always moves `blocks: Avoid`.
- In 2D this is for games seen from above. In a jump and run, let enemies walk
  to and fro between two places.

## Screens, maps and mirrors

- The kind "Camera for a screen" (component `CameraPicture`) draws into an image named
  `camera:` and its `name`. Show it with the kind "Screen", in `UiPanel(image:
  Some("camera:Map"))`, or as the texture of a material. Give `size` the shape of what shows it.
- Each draws the scene again, so keep them small and few: `times_per_second: 15.0` is enough
  for a map, `once: true` for a portrait, which `camera.draw("Portrait")` in a script renews.
- A map: `projection: Orthographic(height: 80.0)`, rotation `[-90, 0, 0]`, not higher
  above the ground than needed, or fog makes it pale.
- `Layers(numbers: [2])` on a marker and `Layers(numbers: [1, 2])` on the camera of the map
  let only the map show it. It counts for everything inside of the object. Things and
  cameras without it are on layer 1.
- `OwnLight` on a camera gives portraits a light of their own. `on_top: true` in a material shows
  something through walls, and `DrawOrder` decides between several of those.
- The guide is `docs/cameras.md`.

## Rock that melts

`melt_make` lets objects melt. The gun for it is in the library: `library_add` with
the entry `melt-gun` adds a stand with it, for a game with a `Player`. It shoots
as heat beam, laser, plasma and thermite, in every view, also with fingers.

- For single things: boulders, walls, pillars, doors, closed models. Ground
  that is dug is `terrain_make`, and the gun does not change it.
- Large things need more `detail`: a cell should be about 5 cm. Better split
  a wall of 20 meters into some pieces.
- It costs nothing until something is hot, and rests again when it is cold.
- Things fall into the holes and walk through them. Dynamic bodies are the
  exception: they keep the shape that they had for collisions.
- Without the gun: `melt.heat(place, radius, heat)` every frame, with the
  heat times `dt`, or `melt.blast(place, radius)` once.
  With `melt.blast(hit.point, radius, 1, hit.normal * 6)` hot pieces fly off.
- `melt.gone(object)` says how much is gone, for doors that open or goals.
  `melt.reset()` makes everything whole again. Saves do not keep holes.
- Only the gun, for a turret, an enemy or a hand of your own: the prefab
  `library/melt-gun/weapon.prefab.ron`. Its script `fire` has the settings `kind`, `aim`
  (`"view"`, `"mouse"`, `"forward"`), `by_player`, `firing`, `power`, `size` and `range`. Other scripts call
  `gun:script("fire")` and then `:choose("laser")`, `:hold(on)`, `:shoot()`, `:aim_at(place)` or `:clear()`,
  and read `.target`.
- Fingers look around, so give them a button: `gun:script("fire"):hold(button.held)`.
  `gun.prefab.ron` brings such buttons along.

## The game's interface

Interface parts (Text, Button, Panel, Bar, Slider, List) are on the screen,
not in the world. They have no `position` of the world.

- Start from ready-made parts: `objects_create` with `part`, such as `Main
  button`, `Switch`, `Text field`, `Scroll list`, `Dialog`, `Pause menu` or
  `Settings window`. `catalog` lists all. They work with mouse, fingers, keys and a
  gamepad, and consist of normal objects that you can change.
- `interface_theme` shows and changes the colors, corners and fonts of all parts
  at once. Choose a theme that fits the game first. Do not color single parts:
  give them another `look` with `interface_set`. `Primary` is for the one button
  that most players want.
- `interface_set` also changes `text`, `look`, `on` and `enabled`.
- Menus need no script to open and close: `UiOpen` on a button names the object
  to show, and `closes: true` closes its window. Scripts hear `on_click`,
  `on_change`, `on_toggle`, `on_choose`, `on_type`, `on_submit` and `on_close`.
- `UiList` with `wrap: true` and a width starts new rows, for phones. What does
  not fit goes into a `UiScroll` with a size.
- `interface_get` lists the interface as a tree and says where each part is
  on the screen in pixels. Call it before moving something, and after, to see
  what overlaps or is outside the screen.
- Phones: `ui.size()` tells wide from high screens, `input.touch()` whether there
  are fingers. A button with `TouchControl` (`control: "jump"`, or `stick: true` for a direction) is a control
  `touch/jump` that actions use like a key.
- `interface_set` places a part: `anchor` is the corner or side it sticks to,
  `position` the distance from there, `size` its width and height. Or give
  `at`, the place of its left top corner on the screen. A score sticks to a
  corner, so that it stays there on every screen. Do not write position and
  size into `UiElement` by hand.
- Places are for a screen of 1280 x 720 pixels. To match a picture of another
  size, give `screen` its width and height.
- Parts inside a List are placed by the list, one after the other.
- Texts, colors and what a button does stay in the components `UiText`,
  `UiPanel`, `UiButton` and `UiBar`, changed with `object_change`.

## Particle effects

- `objects_create` with `effect` makes one of the ready-made effects (fire,
  smoke, sparks, …; `catalog` lists them).
- `particles_get` shows every setting of an effect with what it means.
  `particles_set` changes single ones, such as
  `{"rate": 60, "lifetime": [0.5, 1.2], "gravity": [0, 2, 0]}`. Start from the
  effect that is closest, then change a few settings and look at a picture.
- Do not write the `ParticleEmitter` component by hand.

## Animations

- `animation_get` says which animations a model has. Models that were made
  with animations play one by themselves when they are placed.
- `animation_play` plays one in the scene view, to look at it with a few
  pictures. `at` stops it at a moment, in seconds, to check a pose. This does
  not change the scene unless `keep` is true.
- What plays in the game is the component `AnimationPlayer` (field `clip`), or
  the rules in `AnimationStates`, or a script.

## 2D: depth, light and two looks

- A sprite's Z decides what is in front. The component `Parallax` lets a background
  follow the camera a little (`follow: (0.7, 0.4)`), or something close run against it
  (below 0), which gives depth without a script.
- A sprite with the component `Standing` stands in a 3D world on its lower edge, turned to the
  camera, lit and with a shadow (`turns: false` keeps its own rotation, `lean` from 0 to 1 tilts it
  back under a camera from above). `SpriteMoves` works with it. For a game that changes between looks,
  put what belongs to each look into a group, start the others with `Off`, and switch `group.active`, `style.set`
  and `camera:set("Camera", …)` in a script: `hybrid` in a new Hybrid project does that.
- Fake 3D (directional sprites, impostors): `sprite_set` with
  `change: "(views: Some((sides: 16, heights: 3, highest: 60.0)))"` takes pictures from all around, and the prefab
  gets `SpriteViews`, which shows the one that fits to the camera and to how the object is turned. Turn and
  move it like a 3D object. Light, normal maps and shadows work. `tilt` is the lowest height, `mirrored: true` halves the
  pictures of symmetric things, and `Animations` work too. For a camera at a fixed angle use `heights: 1` and set `tilt`
  to that angle. The depth in the alpha of the normal map lets
  it turn without jumps. With few sides (4 or 8) and `smooth: false`, `squeeze: 1.0` fits the width of the picture to where
  it is seen from, so the outline does not jump. `turns: false` in `Standing` keeps it as the object is turned, front and
  back only. For the look of old games set `smooth: false`, `blend: 0.0` and `size_steps: 6` in `SpriteViews` and
  keep its other fields as sprite_make wrote them, since a component is replaced as a whole. All pictures have to fit
  into an image of 4096 pixels: with an error, take fewer pixels per meter, sides or heights.
- A whole 3D scene as fake 3D: `scene_fake_3d` with `only_look: true` lists what each kind of object would become and why, then
  call it with `look` and `choices`. It takes the pictures once per kind. The objects stay with scripts, physics and animations and get the
  component `Fake3d`, which hides the model and shows the sprite. `show: false` compares with the models, `back: true` or
  edit_undo takes it back. In a game `style.set_fake_3d(on)` switches. Call it again after adding objects: only new pictures are taken.
  The answer says how much memory the pictures take: use `size: "Small"` for browsers and phones. Smooth pictures are compressed there, pixel art is not. Large platforms stay 3D, and in pixel art everything that figures stand on.
- `Light2d` has the kinds Lamp, Sun and Surroundings, made with the kinds
  "Lamp (2D)", "Sun (2D)" and "Surroundings (2D)". With the first of them,
  sprites are dark where no light is, so add Surroundings too. `unlit: true` in
  `Sprite` keeps skies and things that glow as they are.
- Pictures of characters and things come from 3D objects: `sprite_set` turns an
  `object` of the scene, a prefab or a model into images, normal maps, pixel art and
  a prefab with animations, and shows them to you. The recipe stays, so change it, or
  call `sprite_make` after the object changed, instead of editing the images.
  `in_its_place` swaps the object for its sprite, only if the user wants that. For
  2D games from above use `directions: Eight` and `tilt: 40.0`, and `self.entity:play_toward("run", x, y)` in the script. `mirrored: true`
  then takes one side only and mirrors it for the other, for figures that are the same left and right (not with text on them or a sword in one hand).
  In a 3D project use `views: Some((sides: 8, heights: 4, highest: 90.0))`: it turns to the camera and shows the side seen from there. In 2D, the component `SpriteMoves` does without a script:
  it plays `idle`, `run` and `jump` to the right side by how the object moves. In worlds from above, give figures, trees and things the same Z and `SpriteFoot`
  (`below`: meters from the middle to the foot), so that who stands lower is in front. Give all sprites of a pixel art
  game the same `palette` and pixels per meter.
- If there is no model and nothing built in fits, build one with `model_build`, see "Models
  from parts".
- `model_generate` makes a model with an AI model in URage Now, if that program runs on the
  user's computer. Only when the user asks for this way: the license of the AI model decides
  where a game with the result may be released, and Hunyuan3D leaves out the European Union,
  the United Kingdom and South Korea. Say so before the first one. It takes minutes of
  their graphics card, so make one at a time, and look at the picture that
  `model_generate_status` shows. Only single things, never ground, hills, beaches or water.
- `model_clean_up` takes out faces that nobody sees, cuts and joins them where
  parts meet, and makes one mesh for each material. Use it on things built from many shapes, and first with
  `only_look: true`, which changes nothing and gives the numbers. Parts with a
  body, a script or another component stay objects of their own, and the original
  is kept. Different things that stand still are joined by the running game if their materials are the same or differ only in color. Copies of one mesh are drawn together already: clean one, do not join
  all. `closed: true` is for 3D printing, melting and other programs.
- Ground, walls and platforms of a level from the side or from above are tiles, not many
  sprites. See the next part.
- `Shadow2d` stops the light. Without `size` it is as large as the sprite.
- `Text2d` is text in the world, and pictures made of letters (ASCII art), with the
  kinds "Text (2D)" and "Letter picture". For pictures set `font` to `monospace`
  and `column` to 0.5, and lay out `colors` like the text (`0`-`9`, `a`-`z` stand for
  the colors of the `palette`). Several pictures go below each other in one text, with
  `rows` as the height of one; scripts show another with `entity.picture = 1` and
  change the words with `entity.text`. A whole wall can be one object: only
  letters in view are drawn. The game `games/glyph_mine` is made this way.
- The engine pairs images by name: `x_normal.png` shapes the light on `x.png`,
  and `x_pixel.png` is shown after `style.set("pixel art")`.
- Pixel art in 2D: set `pixels_per_meter` of the Camera to the pixels per meter of the art (16 in the presets).
  The scene is then drawn one to one and enlarged by a whole number, so all pixels are equally large and nothing
  flickers while the camera moves. The orthographic `height` is met as closely as that allows. 0 is off.
  `style.set_ascii(true)` shows any game, 2D or 3D, as colored letters, in whatever style it has.
  Letters keep their size: a larger window shows more of them.

## 2D levels painted with tiles

- `tilemap_make` makes one, with a meadow of grass, stone, slopes, planks, water and
  plants if you name no `tileset`. 2D presets have one already: seen from the side
  with these, and from above with `tiles/island.tileset.ron` (grass, sand, path, road, slabs, snow, planks, water, wall, barrier, plants).
- `tilemap_paint` with `do: rows` paints a level as a picture of text. Look at it with
  `view_picture`, then add details with `fill`, `line` and `erase`. Ask `tilemap_get`
  before you change a map that somebody painted, and where things stand on it.
- A tile fills from its column to the next one: ground in row -1 has its top at row 0,
  which is y 0 if the map is at 0 and its tiles are 1 m.
- Grass, stone, planks and walls choose their edges by themselves. Paint them as whole areas.
- "slope" goes up to the right, "slope, mirrored" up to the left. Put grass below slopes
  and next to them. For longer ones, "slope low" and then "slope high".
- Paint plants, signs and dark walls on "Behind", and water or grass that covers the
  player on "In front". Solid tiles belong on "Ground".
- Jumps: check with a playing game that every platform can be reached.
- `tileset_change` names the tiles of an image of the project and says what they do.
- Scripts break walls with `tiles.remove(place, radius)`, ask with `tiles.get` and
  `tiles.is_solid`, find painted things with `tiles.find("crystal")`, and keep changes
  with `tiles.changes` and `tiles.restore`.

## Materials and the look

- `material_get` lists materials, or shows one with what its numbers mean.
- `material_set` changes one, or makes a new one, also as a copy of a
  built-in one (`from`: water, grass, bush, "snow and ice", toon, fur, "fur curly", default).
  Colors are linear, not sRGB.
- For a cartoon look, give things copies of `toon`, "toon smooth", "toon bands",
  "toon dots" or "toon hatching" in their own colors, and plants `toon: true`.
  The field `outline` draws a line around things, also with ordinary materials.
- `anisotropy` (0 to 1) of an ordinary material lets light run across fine strands that go down the texture: hair, silk, brushed metal.
- Fur for animals, hats and rugs: the field `fur` of an ordinary material (surface Lit), such as
  `fur: (length: 0.04, density: 8, curl: 0, tufts: 0.3, lay: (0, -0.5, 0))`. `lay` is which way it is combed. `strands: 0.3` lets hairs of that length lie along the UVs (in meters), for hair on heads. An image
  `fur_texture` keeps places bare (black). It costs much more than a smooth surface, so not for a whole landscape.
- `texture_set` draws textures for ground, walls and floors (grass, dirt, sand, snow, ice, lava, bricks, stone, planks,
  tiles and more) with normal, surface and height maps and a material, and puts them on an `object`. `texture_get`
  lists the kinds, looks (Realistic, Stylized, LowPoly, PixelArt) and covers (moss, snow, plaster and so on). Use the
  look of the game, look at the picture it returns, and change the recipe instead of painting over the images.
- An object gets a material through `MeshRenderer`, field `material`, with
  the file name, such as `materials/rock.material.ron`.
- Images on models are compressed on the graphics card, in a quarter of the memory.
  If one shows blocks or wrong colors, such as thin writing on a sign, `image_exact`
  keeps that image, or all images of a model, as they are. Give new textures sides
  that can be divided by 4, best 512, 1024 or 2048, or they are not compressed.
- `sky_set` gives the scene a ready-made sky with its sunlight: Clear, Fair,
  Overcast, Storm, Golden hour, Sunset, Night, Aurora, Candy. Scripts use
  `sky.set("Night")`. The field `skybox` of the environment has the clouds,
  stars, northern lights and a panorama image.
- `time_set` gives the scene a time of the day, a season and weather instead: Morning, Day,
  Evening, Night or an hour, and Clear, Fair, Overcast, Rain, Storm, Snow or Fog. It is the
  component `DayCycle` on the sun, with `hour`, `minutes` (how long a day takes, 0 stops the
  time), `real_time` (the player's clock), `season`, `season_days`, `weather` and
  `weather_hours`. Scripts read and change it: `sun:set("DayCycle", { weather = "Rain" })`.
  It writes the sky, the fog and the sun every frame, so do not set those by hand as well.
  `sky_set` and `sky.set` take it away. New 3D scenes start with the user's local time.
- `environment_get` and `environment_set` are for the sky, fog, shadows,
  ambient occlusion, reflections and the look of the finished picture.
- `ObjectShadow(casts: Nothing)` on an object and all inside of it takes its shadow away,
  `casts: OnlyShadow` hides the object and keeps the shadow, `casts: Shadow` on a part goes back to
  normal. For 3D only, also for sprites with `Standing`.
- For realistic rooms: an object with `BouncedLight` in the middle, `size` a little larger than the
  room, then `light_bake` (again after moving things or lamps). `air_light` in the environment (0.2 a
  clear morning, 1 a dusty hall) shows beams through windows. In `look`, `blur` 0.1 to 0.3 blurs like a
  lens, `focus` 0 looks at the middle of the picture, `adaptation` 0.5 gets used to the dark. Use real
  sizes, rounded edges, wall colors below 0.8, one strong light and few others. In the `extra` of a Lit
  material the second number lets light through, for curtains and leaves.

## Fast on every computer

- After building something large, start the game, let it run for some seconds and call
  `game_status`: pictures a second, the longest one, the time for scripts and physics, draw
  calls, triangles and memory. Tell the user if it got slow, and why.
- `quality_set` shows the scene and the game as a weaker computer would, from `lowest` to
  `ultra`, or sets single parts such as `shadows` and `water`. Look at a level once on `low`:
  it still has to be readable. Set it back afterwards. It is not saved with the project.
- Players choose for themselves. Give a game a settings menu with `quality.set("low")`,
  `quality.set_part("shadows", "off")`, `quality.set_resolution(0.7)`, `quality.textures("half")` and `quality.auto(true)`,
  which makes the picture cheaper by itself while a game is slow.
- The engine does by itself: simpler versions of models far away, leaving out what is behind
  something else or outside of the picture, drawing equal things together, joining
  different ones that stand still, and keeping their shadows. Do not write scripts for that.
- What helps: the same model and material many times instead of many different ones, `destroy`
  for what is no longer needed, such as bullets, and no searching for objects in every frame:
  find them once in `start`.
- A model `tree_low.glb` next to `tree.glb` is its version for the low-poly style
  (`style.set("low poly")`), with the same number of parts.

## Shader files

For a surface that the settings of a material cannot make (a liquid in a glass, glass
that bends what is behind it, bullet holes, cloth, force fields), write a `.wgsl` file
into the project's `shaders` folder. Light, shadows and fog are added by the engine.
`docs/shaders.md` has all of it. In short:

```wgsl
value fill: f32 = 0.7 in 0.0..1.0;   // Help for the inspector
value tint: color = #c0182a;         // also vec2, vec3, vec4: = (0, 1)
image scratches;                     // scratches(at.uv); `: data` for normal maps

fn surface(at: Place, look: Look) -> Look {
    var out = look;                  // color, alpha, normal, metal, roughness, shade, glow, behind
    out.color = mix(look.color, tint.rgb, step(at.world.y, fill));
    return out;
}

fn vertex(point: Point) -> Point {   // optional: position, normal, local, uv, color, origin, time
    return point;
}
```

- `at` has world, local, normal, uv, view, distance, origin, color, pixel, front and
  time. There are `noise(vec2)`, `fbm(vec2)`, `hash2(vec2)`, `bumped(at, direction)`,
  `behind(at, bend)` and `on_screen(direction)`. No `@group`, no entry points.
- Give it to a material with `material_set`: `shader: Some("shaders/x.wgsl")`, `values`
  and `images`. The answer lists what the file offers, and mistakes with their line. An
  object with a mistake is pink and black. The surfaces Lit and Toon can have one. On
  Toon, metal and roughness do nothing, and moved corners take away the outline.
- Holes need `transparency: Cutout(0.5)`, glass needs `transparency: Blend`.
- One object gets values of its own with the component `ShaderValues`:
  `{"fill": 0.4}`. Scripts use `self.entity:set_shader("fill", 0.4)` for an object and
  `material.set(material, "fill", 0.4)` for everything with that material.

## Paths, roads and grass

- Prints and dust below feet: `Footsteps` (`"()"` is enough) on whoever walks, next to
  its `Collider` or with `below`. The color and kind come from the ground by themselves,
  so never play "dust" in a script for steps and landings.
- A path or road over any ground is one object with `Pathway`. Kinds: "Footpath",
  "Cobbled path", "Gravel path", "Sandy path", "Snowy path", "Road", "Race track", "Pavement".
  Give it `points` as seen from the object (their height does not matter, it lies
  on the ground), `width`, `surface` (Earth, Concrete, Asphalt, Cobblestones,
  Gravel, Sand, Snow, Ice), `sides` (None, Stones, Cobblestones, Grass, Dirt,
  Snow, Ice, or Curbs: red and white stones in the bends of a race track), `lines` (None, Middle, MiddleAndSides) and `closed: true` for a
  loop. It looks right in both styles. Use this first. It has no collider: the
  ground below it is what players stand on.
- Square pieces for games on a grid: "Straight path", "Path bend", "Path crossing", "Railway
  track" and "Railway bend". Each is a square of 8 by 8 meters. Put them 8
  meters apart and turn them in steps of 90 degrees, so that they meet.
- To change what a path is made of, copy its material with `material_set`
  (`from`: path, "path bend" or "path crossing"), and give the copy to the
  pieces. `material_get` says which numbers are the road (concrete,
  cobblestones, sand, …) and its edge (stones, grass, snow, …). Every road goes
  with every edge. Use the same path width for pieces that meet.
- Railway pieces are only rails and sleepers. Lay them on path pieces of the
  same shape, with gravel as the road.
- A few "Grass tufts" here and there look better than "Grass" everywhere, and
  players see coins and enemies more easily.

## Scripts

Scripts are files in the project's `scripts` folder, in Lua (`.lua`),
JavaScript (`.js`), TypeScript (`.ts`), C# (`.cs`) or made of nodes (`.nodes.ron`, see
below). Use the language that the
project already uses. All of them run in browsers too. A C# file is named like
its class: `scripts/BigEnemy.cs` has the class `BigEnemy`. Write them with your normal file tools. The editor notices new and
changed files by itself, also while the game runs. Then give a script to an
object with `scripts` in `objects_create` or `object_change`.

Scripts written for three.js run too: a `.js` file that imports `three` and has no
`export default` is a page that runs from top to bottom, on any object of the
scene. Use this when the user has such a game or asks for three.js, not for a
new game otherwise, because what a page makes is not in the scene and cannot be
edited. Its GLSL shaders run (`ShaderMaterial`, `onBeforeCompile`), with the limits in
that guide. Such a page can also calculate its own sound with `AudioContext`, as in a browser. Work that takes
long belongs into `new Worker("file.js")`, a script of the project without `import`, scene and engine functions. HTML text, more than one sun and effects besides bloom do not work, and functions of the engine not after an `await` (put them into
`setTimeout`). The console says what has no effect. `docs/threejs.md` has the rest.

Fields of a script appear in the inspector. Write what each is for behind it or right above
it as a comment: that is its tooltip. Do not search for objects by name in `start` when the
user could choose them, and do not write a script only to pass something on:

- Lua `door = object()` and `pressed = event()` in the table, JavaScript and TypeScript the
  same as fields of the class, C# `public Entity Door;` and `public Event Pressed;`, nodes
  a variable of the kind object or event that is shown. `self.pressed:fire()`,
  `this.pressed.fire()`, `Pressed.Fire()` or the node Fire calls what was chosen.
- `script_describe` shows the fields and functions of a script or of an object's scripts,
  `script_set` changes them: `{"object": "Button", "values": {"door": "Door", "pressed":
  [{"object": "Lamp", "function": "object.visible", "value": true}]}}`.
- `events` in `script_set` works without any script (component `Events`), for example
  `{"on_click": [{"object": "Door", "function": "open"}]}` on a button of the interface, or
  `on_touch` on a sensor. Functions with `object.` in front are the engine's own.
- Fields keep names such as `Door` or `House/Door`, and the nearest one counts. The editor
  changes them when an object gets another name.

The project's `docs` or the engine's `docs/scripting.md`, `docs/javascript.md`,
`docs/csharp.md` and `docs/script-api.md` say what scripts can call. Read the
script API before writing a script. Do not invent functions. Three that are easy to
miss: `save.write` and `save.read` keep progress and settings from one game to
the next, `water.height` tells where the water's surface is, for boats, and
`loading.start("level_2")` loads a scene, prefab, model or image early. Only what
the first scene shows is loaded before the game starts. `scene.load` goes on with
the old scene until the new one is loaded, so nothing after it may expect the new
scene at once. `scene.add("room", vec(0, 0, 20))` keeps this scene and puts the objects of
another one into it at once, and `scene.names()` lists all scenes, for a choice of levels.
`scene_new` with `copy_of` begins a new level as a copy of another one.

What is there, so that you do not build it anew: `audio.play` and `audio.music` for sounds,
`audio.set_volume` for a settings menu, `physics.raycast`, `physics.near` and `physics.sweep` to
find things, `camera.ray` and `camera.mouse` for what is under the mouse, `particles.play` for
fire, smoke, sparks and explosions, `time.set_speed` for slow motion and pause, `input.lock_mouse` to look
around, `nav.path` and `walk_to` for figures that find their way, and `quality.set` for slow computers.

Move platforms and lifts in `fixed_update`, with a kinematic Rigid Body. What stands on
them goes along by itself, so never write code for that into the player's script.

C# scripts for other engines do not compile here. When the user brings some, translate them: a class is based on
`Script`, `Start()` and `Update(float dt)` are overridden, and only the functions of this engine are used. Forward is -Z.

In JavaScript, names are written `input.keyPressed` and `entity.lookAt`, vectors
are added with `a.plus(b)` and `a.times(2)`, and `this.task(function* () { yield
1; })` waits, not `await`. TypeScript only has its types taken out, so no `enum`,
`namespace` or decorators. `.editor/real-engine.d.ts` in the project lists
everything with its types.

### Scripts made of nodes

For people who do not write code: nodes that are connected with wires in the editor's
Nodes tab. Use them when the project already has `.nodes.ron` files or when the user asks
for nodes, blocks or something without code. They run everywhere, also in browsers.

- Never write these files by hand. The easiest way is Markdown: write the script as below
  and give it to `nodes_from_markdown`, which makes the nodes, puts them in order, shows
  them to the user and names every wrong line. `nodes_get` with `as: "markdown"` reads one,
  so that you can change it and give it back.
- `nodes_change` changes single nodes and leaves all others where the user put them. Use it
  for small changes to a script that the user has arranged. `nodes_get` also shows a script
  as nodes with their numbers, as Lua or as JavaScript.
- Look nodes up with `nodes_catalog` first (`search`, or `group` such as Flow). It gives
  the names of sockets (`with`), results and ways on (`next`). Do not invent any.
- White wires say what happens next, and begin at an event: `on start`, `on frame`,
  `on step` (for bodies and characters), `on touch`, `on key`, `on message`. Colored
  wires carry values: `"with": {"a": {"from": "speed"}, "b": 2}`. Name an `output` if
  a node gives several.
- A socket for an object that is left empty means the script's own object.
- `glide` changes something smoothly over seconds, `wait` waits, `once` lets through
  the first time only. Loops of a platform: lead the way `done` back to the first glide.
- Variables keep a value for each object. With `shown` they are settings in the inspector, and
  `shown: "Who hears it"` gives them a tooltip. The kinds object and event can be shown too;
  `fire rung` calls what was chosen for the event `rung`.
- Scripts of all languages talk with `send` and `on message`. In Lua that is
  `other:send("got_coin")`, and a function `got_coin` in a Lua script hears a `send` node.
- Put `frames` with a short title around groups, so that the user finds their way.

```markdown
# Lift

## Variables
- height: number = 3, shown
- low: place = [0, 0, 0]

## Goes up and down
- on start
  - low = this.position
  - up = glide(seconds: 2)
    - this.position = low + [0, height * part, 0]
  - wait(seconds: 1)
  - glide(seconds: 2)
    - this.position = low + [0, height * (1 - part), 0]
  - wait(seconds: 1)
  - go to up

## Carries only the player
- on touch
  - if other.name == "Player"
    - audio.play(sound: "lift", volume: 0.5)
  - else
    - print(value: other.name + " is too heavy")
```

- Bullets at the margin are events. Steps are inside of them, one after the other. `if` and
  loops hold their steps inside, and the next step at the same level follows after them.
- `x = value` sets a variable from `## Variables`; any other name stands for a result or a
  value, which is worked out anew each time it is used. `x += 1` adds.
- Inside of an event or a loop, what it gives has its own name: `seconds`, `other`, `number`,
  `part`. If a node gives several values, choose one: `hit.place`.
- `other.position`, `this.velocity = [0, 5, 0]`, `other:destroy()`; formulas with
  `+ - * / %`, `== != > < >= <=`, `and or not`.
- `nodes_from_markdown` without `markdown` answers with all rules.
- `Set variable of another` reaches the variables of other scripts made of nodes. If several
  on the object have one of that name, put the script first: `follow.active`.
- While the game runs `nodes_get` also shows what variables hold and where it stopped.

### What the player does

Scripts ask for actions, never for keys: `actions.pressed("Jump")`, `actions.held("Sprint")`,
`actions.vector("Move")` (x is right, y is up or forward), `actions.vector("Look")` (degrees for this frame). So
keyboard, gamepad and fingers work, and players can change them.

- `input_get` lists the actions of the project first. Add missing ones with `input_change`, with a key, a gamepad button
  and, for phones, a `touch/…` control each. It says when a key does two things.
- A vehicle or another way to play is a map of its own: `actions.switch_to("Vehicle")`. Maps for the game rest
  by themselves while a window is open, so no script has to check for the pause menu.
- `self.entity:hear_action("Jump")` calls `on_perform(action, value, player)`, and without a name also
  `on_input(what, player, more)` for devices, players and changed keys.
- Hold, tap and double tap are interactions of a binding, dead zones and sensitivity its processors: do not build
  them in scripts. `input_get` with `kinds` lists them.
- Write `actions.prompt("Jump")` on the screen, not "Space".
- A settings window uses `actions.rebind`, `actions.controls`, `actions.save` and `actions.reset`. Several
  players: `actions.start_joining(4)`, and the player's number as the last argument everywhere.
- Nothing happens in the running game? `input_watch` shows what arrives, and which binding counts.

### Playing together over the network

One player is the host and decides, the others join with a code. `docs/multiplayer.md` has the rest.

- `net.host({ name = "Ada", players = 6 })` and `net.join(code, { name = "Ben" })`. Every script hears
  `on_net(what, player, text)`: "hosting" (text is the code), "joined", "player joined", "player left", "ended" (text says why).
- The component `Networked` on everything that moves or changes. `moved_by`: "Player" for figures, "Host" for crates and
  enemies, "Nobody" for things that only share values or send messages. Fixed parts of the level do not need it.
- Only the host spawns and destroys such objects: `if net.is_host() then` (also true for somebody who plays alone). It sets
  `figure.player = number`, and the figure's script begins with `if not self.entity.is_mine then return end`.
- `object:share("health", 70)` and `object:shared("health")` for what all have to know, also those who join later.
  `object:net_send(name, value)` for what happens once, heard as `on_net_message(name, value, player)`: from the host to
  all, from a guest to the host only. Who takes a coin or gets hit is decided by the host.
- Objects with Networked reach a guest a moment after the scene, so check what `find` returns.
- Test it with `game_start` and `{"players": 2, "delay": 0.08, "loss": 0.02}`: one more window opens, and what its scripts say is in
  `console_read` as "Player 2: …". You cannot click in that window, so let a test script join by itself, or ask the user.
- Over the internet a lobby is needed, and its address in `lobby` of `project_settings`. Do not make up an address. Two ways, both in `docs/multiplayer.md`: the folder
  `crates/real_lobby/cloudflare` of the engine's code on Cloudflare Workers (`npm install`, `npm run dev`, `npm run check`, then the user signs in with `npx wrangler login`, and
  `npm run deploy`, only when the user says so), or the program `real_lobby` on a server of their own. Keys and passwords never go into the project.
- Players see each other's IP address, unless `relay_only` of `project_settings` is true, or `relay_only = true` in the options of `net.host` and `net.join` for one
  player: then everything goes over a relay (TURN). The lobby has to hand one out (`TURN_KEY_ID` and the secret `TURN_KEY_API_TOKEN` at Cloudflare, or `--turn` of `real_lobby`, once for each way: UDP, TCP and TLS),
  otherwise `on_net` hears "ended" with the reason. Without `relay_only`, a relay is only used where players cannot reach each other directly.

## Playing

- `game_start` runs the game inside the editor. The scene cannot be changed
  while it runs.
- `console_read` right after starting: script errors show there, with the object they are from.
  In the editor, the user clicks a message to select that object in the Hierarchy.
- `game_click` clicks a button of the game's interface by its text, such as
  `Play`, or a point of the picture. Many games start with a menu.
- `game_input` holds keys for a while (`w`, `a`, `s`, `d`, `space`, `left`,
  …). `game_status` shows the texts of the interface, such as a score.
  `view_picture` with `game` shows what the player sees.
- A menu in the game works with keys: the first arrow or `enter` chooses a
  button, the next `enter` presses it. Look at a picture to see which.
- `object_get` says where an object is in the running game.
- `game_stop` when done. Test what you built before saying it works.

## Giving the game away

- `project_export` writes the game into a folder, for the system of the editor or with `target` `windows` or `linux`: a program named
  after the game, its files in a pack, and the licenses. It runs without the
  engine. For Linux from Windows, it is one `.tar.gz` with all of that, to give away as it is and not repacked as `.zip`. With `target` `web` it writes a page for browsers instead, to upload to a
  website. All script languages run there. Only when the user asks for it.
- An installed editor downloads the player for browsers, for fast JavaScript or for another system at the first
  export that needs it, which takes a while and internet. After that it is there. If it fails, the answer names the file to get by hand.
- A program with JavaScript or TypeScript that calculates much gets several times faster with
  `fast_javascript: On` in `project_settings`, and about 40 MB larger. `Auto` does it only for
  scripts that import `three`. Browsers always compile JavaScript, and **Play** in the editor never does.
- Where scripts bring shaders (`three`), playing writes `shaders.list` into the project. An exported game builds those
  shaders while its menu is open, so visit each level once in **Play** before `project_export`. Leave the file in the project.
- New projects draw at most about 60 pictures a second (72 on a 144 Hz screen, so that each stays equally long), 15 while another window is in front,
  30 while paused (after `time.set_speed(0)`), and get a cheaper picture by themselves on slow computers: `most_frames`,
  `most_frames_in_background`, `most_frames_in_pause` (0 is no limit) and `auto_quality` in `project_settings`. With `free_frames` they do not wait
  for the display (V-Sync off), and scripts change it with `quality.set_wait_for_display(false)`.
  Projects from before have no limit until they are set. For a menu, scripts have
  `quality.frame_limit()` and `quality.set_frame_limit(120)`. A game that pauses while its time goes on, such as a three.js page, calls
  `quality.set_resting(true)`. Not while the settings are open, or changes there seem to do nothing. Players choose the graphics
  library (Vulkan, DirectX 12, OpenGL, WebGPU, WebGL) from `quality.graphics_choices()` with `quality.set_graphics(name)`. It
  counts after `restart()`, so ask first. Never count frames for time:
  use `dt`.
- In a phone's browser the game fills the screen from the first touch on, without the
  address bar. `full_screen_on_phones: false` in `project_settings` turns that off.
- Players of an exported game turn the whole screen on and off with F11 or Alt+Enter, so
  write no script for these keys. `full_screen: true` in `project_settings` opens the game
  that way, and `full_screen_keys: false` frees the keys. For a line in a settings menu, use
  `display.full_screen()` and `display.set_full_screen(on)`. Read it anew each time, because
  the player can change it without the menu. Browsers allow it only right after a click or a key.
- Before its first scene the game shows "Made with A Real Engine" for a moment. Change it
  in `project_settings` with all its fields, for example `(made_with: (text: "A game by",
  image: "images/studio.png", background: (10, 12, 20), seconds: 2.5))`, or remove it with
  `(made_with: (show: false))`. Without an image it shows the engine's logo: `logo: Image` is polished gold,
  `ThreeD` a clear cut gem that turns, `PixelArt` one of few large pixels, `Ascii` one of letters. Pressing Play in the editor does not show it.
- It takes the project as it is saved, so `scene_save` first. The game's icon is
  `icon` in `project_settings`, a square image of the project. `version: "1.2.0"` and
  `publisher: "A studio"` there are what Windows shows in the program's properties. Raise the
  version before an export that others get, and ask the user for the publisher's name.
- Pass its notes on to the user: a game with C# scripts needs .NET on the
  player's computer, and an editor built from source has no licenses file.
- Images that only `.gltf` models use are left out as images of their own. If the
  game needs one by its name, write the whole name into a script or scene.

## Rules

- Never edit `.scene.ron` or `.material.ron` files by hand while the editor
  has the project open. Its unsaved state would overwrite them.
- Other files are yours to write: scripts, images, models, sounds. Call
  `project_files` afterwards so the editor lists them.
- If a tool says the editor asks the user something, tell the user to answer
  the dialog. Do not try to get around it.
- Tools that leave a scene with unsaved changes want to know what to do with
  them. Ask the user unless they already said.
- Tell the user in plain words what you changed, what you looked at, and
  what you did not test.
