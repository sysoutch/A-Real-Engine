# The assistant's tools

What an assistant can do in the open editor, through the `real-engine` MCP server. [Working with an assistant](assistant.md) says how to set it up.

This page is written by `cargo run -p real_editor -- --tools docs/assistant-tools.md`.

## editor_status

Says which project and scene the editor shows, whether the scene has unsaved changes, whether the game is running, and what is selected. Call it first.

## editor_close

Closes the editor. Only when the user asks for it, or when the editor itself has to be built again.

- `unsaved`: What to do with unsaved changes of the open scene. Needed only if there are some. One of: save, discard.

## project_open

Opens a project in the editor: a folder with a project.ron in it.

- `folder`, needed
- `unsaved`: What to do with unsaved changes of the open scene. Needed only if there are some. One of: save, discard.

## project_create

Makes a new project from one of the editor's presets and opens it. The folder must be empty or not exist yet. The preset brings a scene, a player, a camera and scripts that can be played at once. It also writes the files an assistant needs: .mcp.json, the real-engine skill and AGENTS.md.

- `angle`: Where a camera that is not in the player's head looks from. The usual one if left out. One of: Free, Side, Top down, Isometric.
- `camera`: 3D only. The usual one of the game if left out. One of: First person, Third person, Both.
- `folder`, needed: The full path of the new project's folder.
- `game`, needed: Empty has a camera, a light and falling boxes, and no scripts. One of: Empty, Jump and run, Shooter, Kart, Blocks, Adventure, Puzzle.
- `kind`, needed: One of: 2D, 3D.
- `name`: The name of the game. The folder's name if left out.
- `platforms`: Desktop if left out. Mobile adds buttons on the screen.
- `unsaved`: What to do with unsaved changes of the open scene. Needed only if there are some. One of: save, discard.

## project_files

Lists the project's files that the engine uses: scenes, prefabs, materials, images, models, sounds, scripts and fonts. Also looks for files that were just written, so call it after adding files to the project folder.

- `kind`: One of: scene, prefab, material, image, model, sound, script, font.

## project_export

Exports the project as a game for Windows that runs without the engine: a program named after the game, its files in a pack, and the licenses. Uses the project as it is saved, so call scene_save first. Answers with the files it wrote and with what to know before giving the game away.

- `folder`, needed: The folder to write the game into. It is created if needed.

## project_setup_assistant

Writes the files an assistant needs into the open project: .mcp.json, the real-engine skill and AGENTS.md. Renews the skill if the engine brings a newer one. Never changes an AGENTS.md or CLAUDE.md that exists.

## catalog

Lists what the engine brings: the kinds of objects for objects_create, the particle effects, the built-in meshes and materials, and the names of all components.

## component_describe

Shows a component with all its fields and their usual values, as it is written in a scene file, and the choices of fields that have a fixed set of them.

- `name`, needed: Such as MeshRenderer, Collider, RigidBody, Camera, UiText.

## scene_open

Opens another scene of the project.

- `scene`, needed: Such as scenes/level2.scene.ron, or just level2.
- `unsaved`: What to do with unsaved changes of the open scene. Needed only if there are some. One of: save, discard.

## scene_new

Makes a new scene with a camera and a light, saves it and opens it.

- `name`, needed
- `unsaved`: What to do with unsaved changes of the open scene. Needed only if there are some. One of: save, discard.

## scene_save

Saves the scene and the materials. Changes are only in the editor until then.

## scene_objects

Lists the objects of the open scene as a tree: number, name, components and position. Use the numbers in other tools.

- `filter`: Only objects whose name contains this.
- `under`: An object of the scene: its number from scene_objects, or its name if only one object has it.

## object_get

Shows one object in full: every component as it is written in the scene file, its place in the world, and the objects inside it. While the game runs, also where it is in the game.

- `object`, needed: An object of the scene: its number from scene_objects, or its name if only one object has it.

## objects_create

Adds objects to the scene, one or many at once. Each is made from a kind (see catalog: Cube, Sphere, Plane, Water, Grass, Bush, Sun, Point light, 3D camera, Sprite, Text, Button and more), from a prefab or model file, or from a particle effect, and can get other components right away. Without a position it is at the middle of the scene, or of its parent. The user sees it at once, and one call is one step of undo.

- `objects`, needed

## object_change

Changes one object: its name, its parent, where it is, its components and scripts. Only what is given changes.

- `components`: Components by name, each written as in a scene file, for example {"MeshRenderer": "(mesh: \"sphere\", material: \"water\")", "RigidBody": "()"}. Only the fields that are named change. null removes a component. component_describe shows the fields.
- `name`
- `object`, needed: An object of the scene: its number from scene_objects, or its name if only one object has it.
- `parent`: The object it is inside of: a number or a name. In object_change, "none" moves it to the top level.
- `position`: x, y, z in meters, relative to its parent. Y is up.
- `rotation`: Degrees around x, y and z.
- `scale`: One number for all directions, or x, y, z.
- `scripts`: Script files to add, such as scripts/player.lua.

## objects_delete

Removes objects, and everything inside them.

- `objects`, needed

## objects_duplicate

Copies objects with everything inside them, and can move the copies.

- `objects`, needed
- `offset`: How far to move the copies: x, y, z.

## objects_select

Selects objects in the editor and turns the scene view to them, so that the user sees what is being talked about.

- `look`: Turn the view to them. True if left out.
- `objects`, needed

## material_get

Without a name, lists the materials of the project and the built-in ones. With a name, shows that material as it is written in its file, and what its numbered settings mean.

- `material`

## material_set

Changes a material, or makes a new one. Only the fields that are given change. Colors are linear, not sRGB. Built-in materials cannot be changed: make a copy with `from`. Give a material to an object with object_change and the component MeshRenderer, field material.

- `change`: As in a material file, for example (color: (0.8, 0.2, 0.1, 1.0), params: (0.4, 1.0, 0.0, 0.0)).
- `from`: For a new material: the material to copy, such as water, grass, "snow and ice" or one of the project's.
- `material`, needed: Such as materials/rock.material.ron, or just rock.

## environment_get

Shows the scene's sky, light from the sky, fog, shadows, ambient occlusion, reflections and the look of the finished picture.

## environment_set

Changes the scene's sky, fog, shadows and look. Only the fields that are given change, also inside `look`.

- `change`, needed: As shown by environment_get, for example (fog_density: 0.01, look: (bloom: 0.4, saturation: 1.2)).

## view_look

Moves the camera of the scene view, which is the editor's own and not the game's. Looks at an object or a point, from a direction and a distance.

- `distance`: How far away from the point, in meters.
- `object`: An object of the scene: its number from scene_objects, or its name if only one object has it.
- `pitch`: Degrees. -90 looks straight down, 0 level.
- `target`: A point to look at: x, y, z.
- `yaw`: Degrees. 0 looks along -Z, 90 along -X, 180 along +Z.

## view_picture

Takes a picture and returns it. `scene` is the scene view with the editor's camera, `game` is what the game's camera shows with the interface, and `window` is the whole editor as the user sees it. Look at the result after every change that can be seen.

- `height`
- `view`, needed: One of: scene, game, window.
- `width`

## game_start

Starts the game inside the editor, from the open scene. The scene cannot be changed while it runs.

## game_stop

Stops the game. The scene is as it was before.

## game_status

Says whether the game runs, for how long, and which texts its interface shows right now, such as a score.

## game_input

Holds keys down in the running game for a while and answers when they are released. Use it to try the game: walk, jump, shoot. Keys have the names scripts use: letters, digits, left, right, up, down, space, enter, escape, shift, ctrl. Menus work with keys too: the first arrow or enter only chooses a button, the next enter presses it.

- `keys`, needed
- `seconds`: 0.25 if left out, 10 at most.

## game_click

Clicks in the running game with the left mouse button: on a part of its interface, such as a button, or at a point. game_status lists the texts that are on screen.

- `at`: Instead: a point of the game's picture in pixels, x from the left and y from the top.
- `button`: The text on a part of the interface, such as Play, or its name or number in the scene.
- `seconds`: How long the button stays down. 0.1 if left out. Longer drags a slider.

## console_read

Shows the newest messages of the editor's console: problems in scenes and scripts, and what scripts print.

- `clear`: Empty the console afterwards.
- `count`: 40 if left out.
- `level`: One of: all, warnings, errors.
- `libraries`: Also show warnings of graphics and sound libraries. They are left out otherwise, because drivers write many that say nothing about the game.

## edit_undo

Takes back the last changes of the scene. Each tool call that changed it is one step.

- `steps`

## edit_redo

Does again what was taken back.

- `steps`

## say

Shows a short line in the editor's bar, to tell the user what is being done.

- `text`, needed
