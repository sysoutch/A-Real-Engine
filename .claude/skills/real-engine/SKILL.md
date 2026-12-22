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
- If a tree or a wall fills the picture, the view is behind it: turn it with
  another `yaw`, or go closer with a smaller `distance`.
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
- Interface parts (Text, Button, Panel, Bar, List) have no place in the
  world. Their place is in the `UiElement` component.
- Models and prefabs of the project are placed with `prefab`, such as
  `models/tree.glb`. `project_files` lists them.

## Materials and the look

- `material_get` lists materials, or shows one with what its numbers mean.
- `material_set` changes one, or makes a new one, also as a copy of a
  built-in one (`from`: water, grass, bush, "snow and ice", default).
  Colors are linear, not sRGB.
- An object gets a material through `MeshRenderer`, field `material`, with
  the file name, such as `materials/rock.material.ron`.
- `environment_get` and `environment_set` are for the sky, fog, shadows,
  ambient occlusion, reflections and the look of the finished picture.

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
before writing a script. Do not invent functions.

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
  engine. Only when the user asks for it.
- It takes the project as it is saved, so `scene_save` first.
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
