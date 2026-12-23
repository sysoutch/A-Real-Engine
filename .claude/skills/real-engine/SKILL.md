---
name: real-engine
description: Build and change a game made with A Real Engine by working in its open editor through the real-engine MCP tools, while the user watches. Use it for anything in a project that has a project.ron - scenes, objects, components, materials, scripts, the look of a level, playing and testing the game, or making a new project.
---

# Working in A Real Engine

The user has the editor open and watches what you do. You work through the
tools of the `real-engine` MCP server, not by editing scene files by hand.
Every tool call that changes the scene shows at once and is one step of undo.

## Start

1. `editor_status`. If no editor is open, `editor_open`.
2. No project yet? `project_create` makes one from a preset (2D or 3D; Empty,
   Jump and run, Shooter, Kart, Blocks, Adventure or Puzzle) and opens it.
   It can be played at once.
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
- `component_describe` shows every field of a component and its choices. Call
  it before using a component for the first time. Do not guess field names:
  a wrong one is refused with the right ones listed.
- Place, rotation and scale have their own arguments: `position` in meters
  with Y up, `rotation` in degrees, `scale`.
- `objects_create` takes many objects in one call. Build a level in a few
  calls, not one call per object. Give `parent` to keep things in groups:
  make an Empty named "Trees" first, then put the trees inside.
- Models and prefabs of the project are placed with `prefab`, such as
  `models/tree.glb`. 3D presets bring `models/figure.glb` (clips Idle, Walk, Run,
  Jump, Cheer, Sit), `kart.glb` and `crate.glb`. `prefab_get` lists them and shows what is in one.

## Prefabs

A prefab is something saved once and used many times, such as a coin.

- `prefab_make` saves an object with everything inside it as a prefab, and
  the object becomes its first use. Do this before placing the same thing
  many times, not after.
- `prefab_replace` makes objects use another prefab or model and keeps their
  places. With `all_alike` it changes every object made from the same one,
  for example all pines to their low-poly version.
- `prefab_unpack` turns an object made from a prefab or model into ordinary
  objects, when one part has to be changed, moved or removed.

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

## The game's interface

Interface parts (Text, Button, Panel, Bar, Slider, List) are on the screen,
not in the world. They have no `position` of the world.

- `interface_get` lists the interface as a tree and says where each part is
  on the screen in pixels. Call it before moving something, and after, to see
  what overlaps or is outside the screen.
- Phones: `ui.size()` tells wide from high screens, `input.touch()` whether there
  are fingers, and `held` and `held_at` of a button make jump buttons and sticks.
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

- A sprite's Z decides what is in front. Sprites that follow the camera a
  little (far) or run against it (close) give depth.
- `Light2d` has the kinds Lamp, Sun and Surroundings, made with the kinds
  "Lamp (2D)", "Sun (2D)" and "Surroundings (2D)". With the first of them,
  sprites are dark where no light is, so add Surroundings too. `unlit: true` in
  `Sprite` keeps skies and things that glow as they are.
- Pictures of characters and things come from 3D models: `sprite_set` makes
  images, normal maps, pixel art and a prefab with animations from a model of
  the project and shows them to you. The recipe stays, so change it, or call
  `sprite_make` after the model changed, instead of editing the images.
- If there is no model, `model_generate` makes one from words or an image with
  URage Now, if that program runs on the user's computer. It takes minutes of
  their graphics card, so ask first, make one at a time, and look at the picture
  that `model_generate_status` shows. Only single things, never ground, hills,
  beaches or water. Build larger things from several models.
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

## Materials and the look

- `material_get` lists materials, or shows one with what its numbers mean.
- `material_set` changes one, or makes a new one, also as a copy of a
  built-in one (`from`: water, grass, bush, "snow and ice", default).
  Colors are linear, not sRGB.
- An object gets a material through `MeshRenderer`, field `material`, with
  the file name, such as `materials/rock.material.ron`.
- `sky_set` gives the scene a ready-made sky with its sunlight: Clear, Fair,
  Overcast, Storm, Golden hour, Sunset, Night, Aurora, Candy. Scripts use
  `sky.set("Night")`. The field `skybox` of the environment has the clouds,
  stars, northern lights and a panorama image.
- `environment_get` and `environment_set` are for the sky, fog, shadows,
  ambient occlusion, reflections and the look of the finished picture.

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
  object with a mistake is pink and black.
- Holes need `transparency: Cutout(0.5)`, glass needs `transparency: Blend`.
- One object gets values of its own with the component `ShaderValues`:
  `{"fill": 0.4}`. Scripts use `self.entity:set_shader("fill", 0.4)` for an object and
  `material.set(material, "fill", 0.4)` for everything with that material.

## Paths, roads and grass

- Kinds for paths: "Straight path", "Path bend", "Path crossing", "Railway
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

Scripts are files in the project's `scripts` folder, in Lua (`.lua`) or C#
(`.cs`). Write them with your normal file tools. The editor notices new and
changed files by itself, also while the game runs. Then give a script to an
object with `scripts` in `objects_create` or `object_change`.

The project's `docs` or the engine's `docs/scripting.md`, `docs/csharp.md`
and `docs/script-api.md` say what scripts can call. Read the script API
before writing a script. Do not invent functions. Two that are easy to miss:
`save.write` and `save.read` keep progress and settings from one game to the
next, and `water.height` tells where the water's surface is, for boats.

## Playing

- `game_start` runs the game inside the editor. The scene cannot be changed
  while it runs.
- `console_read` right after starting: script errors show there.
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

- `project_export` writes the game for Windows into a folder: a program named
  after the game, its files in a pack, and the licenses. It runs without the
  engine. With `target` `web` it writes a page for browsers instead, to upload to a
  website. C# scripts do not run there, so write Lua for a game that is meant for
  the web. Only when the user asks for it.
- It takes the project as it is saved, so `scene_save` first. The game's icon is
  `icon` in `project_settings`, a square image of the project.
- Pass its notes on to the user: a game with C# scripts needs .NET on the
  player's computer, and an editor built from source has no licenses file.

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
