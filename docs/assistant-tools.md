# The assistant's tools

What an assistant can do in the open editor, through the `real-engine` MCP server. [Working with an assistant](assistant.md) says how to set it up.

This page is written by `cargo run -p real_editor -- --tools docs/assistant-tools.md`.

## editor_status

Says which project and scene the editor shows, whether a prefab is being edited instead of the scene, whether there are unsaved changes, whether the game is running, what is selected, and whether a newer version of the engine is out. Only the user can install that one. Call it first.

## editor_close

Closes the editor. Only when the user asks for it, or when the editor itself has to be built again.

- `unsaved`: What to do with unsaved changes of the open scene, and of a prefab that is open for editing. Needed only if there are some. One of: save, discard.

## project_open

Opens a project in the editor: a folder with a project.ron in it.

- `folder`, needed
- `unsaved`: What to do with unsaved changes of the open scene, and of a prefab that is open for editing. Needed only if there are some. One of: save, discard.

## project_create

Makes a new project from one of the editor's presets (`kind` and `game`), or as a copy of a finished game (`finished_game`), and opens it. The folder must be empty or not exist yet. A preset brings a scene, a player, a camera and scripts that can be played at once. Finished games and Realistic room are downloaded from GitHub the first time (up to about 40 MB, which can take a minute) and work without internet afterwards. It also writes the files an assistant needs: .mcp.json, the real-engine skill and AGENTS.md.

- `angle`: Where a camera that is not in the player's head looks from. The usual one if left out. One of: Free, Sidescroller, Top-down, Isometric.
- `camera`: 3D only. Both if left out: the player changes between them with V. One of: First person, Third person, Both.
- `default_camera`: Which one a game with both cameras starts with. The usual one of the game if left out. One of: First person, Third person.
- `finished_game`: Instead of kind, game and the choices below, except platforms: a complete copy of this game to look into and change. Landscape is an island with grass, water and snow to walk through. Gem digger digs into the ground, and Meltdown melts it with a gun. Coin rush has levels, a menu and enemies. Glyph Mine is 2D and made of ASCII letters. Crate crash has two players at one computer and keys that can be changed. Coin party is played over the network. Sky garden is written with three.js. Custom shaders has materials with shader files of their own. Interface parts shows every ready-made part of an interface. One of: Landscape, Gem digger, Meltdown, Coin rush, Glyph Mine, Crate crash, Race, Coin party, Sky garden, Custom shaders, Interface parts.
- `folder`, needed: The full path of the new project's folder.
- `game`: Empty has a camera, a light and falling boxes, and no scripts. Realistic room is a furnished room with baked bounced light to walk through, only 3D and first person: the start for anything that should look real. It brings about 38 MB of models and textures. One of: Empty, Jump and run, Shooter, Kart, Flying, Blocks, Adventure, Puzzle, Hybrid, Realistic room.
- `kind`: One of: 2D, 3D.
- `name`: The name of the game. The folder's name if left out.
- `platforms`: Desktop if left out. Mobile adds buttons on the screen.
- `scripts`: What the scripts of the preset are made of. Lua if left out. Ask the user which language they know. C# makes a game for browsers about 3.5 MB larger. Nodes are for people who do not write code, so far only for Jump and run. One of: Lua, JavaScript, TypeScript, C#, Nodes.
- `unsaved`: What to do with unsaved changes of the open scene, and of a prefab that is open for editing. Needed only if there are some. One of: save, discard.

## project_settings

Shows the project's settings: name, the icon of the exported game (an image of the project, best square with 256 pixels or more), the version of the game (`version`, such as `1.2.0`) and who makes it (`publisher`), which Windows shows for the exported program, the scene the game starts with, pixel art, whether images on models are compressed on the graphics card (`compress_images`, a quarter of the memory) and which files are left out (`exact_images`, see image_exact), whether it is 2D, how many pictures a second the game draws at most (`most_frames`, `most_frames_in_background` while another window is in front, and `most_frames_in_pause` while its time stands still; 0 is no limit), whether they come without waiting for the display (`free_frames`, V-Sync off: more pictures than the display shows, less delay, and the picture may tear), whether the picture gets cheaper by itself where a computer cannot keep up (`auto_quality`), the fix for mouse jumps in browsers, whether a game in a phone's browser fills the screen from the first touch on (`full_screen_on_phones`), whether the exported game opens on the whole screen (`full_screen`) and whether F11 and Alt+Enter turn that on and off (`full_screen_keys`), whether the exported program compiles JavaScript while it runs (`fast_javascript`: `Auto` only if scripts use three.js, `On` or `Off`; many times faster for much calculation, about 60 MB larger), what the exported game shows before its first scene (`made_with`: `show`, `text`, `logo` for the version of the engine's logo: `Image` of polished gold, `ThreeD` as a clear cut gem that turns, `PixelArt` or `Ascii`, `image` as an image of the project instead of the engine's logo, `background` as sRGB from 0 to 255, `seconds`), the lobby through which players find each other over the internet (`lobby`, the address of a server that runs real_lobby; empty is the computer of the host), whether players only connect over a relay (`relay_only`: nobody learns the network address of another player; the lobby has to hand out a relay, TURN, otherwise nobody can join), and the platforms. Changes them if `change` is given, and saves them. Pixel art applies when the project is opened again.

- `change`: Only the fields to change, for example (name: "Racer", platforms: [Desktop, Web]).

## image_exact

Keeps one image, or all images of a model, exactly as they are on the graphics card instead of compressed, or lets them be compressed again. On models, images are compressed: a quarter of the memory, with a loss that is hard to see. Use it if an image shows blocks or wrong colors, such as a chart or thin writing on a sign. Pixel art, sprites, the interface, images below 128 x 128 pixels and images whose sides cannot be divided by 4 are never compressed. Without a file it only says how much memory the images in the view take and which files are kept exact.

- `exact`: true if left out.
- `file`: An image or model of the project, for example images/sign.png.

## project_files

Lists the project's files that the engine uses: scenes, prefabs, materials, images, models, sounds, scripts, shaders and fonts. Also looks for files that were just written, so call it after adding files to the project folder.

- `kind`: One of: scene, prefab, material, image, model, sound, script, shader, font, sprite, ground, geometry, tilemap, tileset.

## project_export

Exports the project as a game that runs without the engine. For Windows and Linux: a program named after the game, its files in a pack, and the licenses. For Linux from an editor on Windows, all of it in one .tar.gz, which keeps the program startable. For the web: a page with everything it loads, to upload to a website. C# scripts bring .NET along, and exporting them needs the .NET SDK. JavaScript that uses three.js is compiled while the game runs, see `fast_javascript` in project_settings. An installed editor downloads the player for browsers, for fast JavaScript or for another system once, at the first export that needs it. Uses the project as it is saved, so call scene_save first. Answers with the files it wrote and with what to know before giving the game away.

- `folder`, needed: The folder to write the game into. It is created if needed.
- `target`: The system that the editor runs on if left out. One of: windows, linux, web.

## world_build

Builds a world from text with the program Via and puts it into the open scene as one prefab: ground with collisions and a painted picture, water, roads, houses, trees and named places. The text is TOML and lies in worlds/<name>.toml. Give `text` to write it, or leave it out to build the file as it is, which for a new name starts from an example. Building again renews the ground and where things stand, but keeps the materials and the prefabs of the kinds of things in worlds/<name>/, so put a better model into such a prefab once. If Via is not installed, ask the user to install it under File, Worlds: it is a download that only the user can start.

- `name`, needed: Letters, digits, _ and -.
- `text`: The whole world as TOML. See the worlds page of the documentation for its parts.

## project_setup_assistant

Writes the files an assistant needs into the open project, or renews them: .mcp.json gets the path of the engine on this computer, the real-engine skill and the engine's part of AGENTS.md get the newest text, and CLAUDE.md points to AGENTS.md. What the user wrote in them stays, and so do other servers.

## catalog

Lists what the engine brings: the kinds of objects for objects_create, the particle effects, the built-in meshes and materials, and the names of all components.

## component_describe

Shows a component with all its fields and their usual values, as it is written in a scene file, and the choices of fields that have a fixed set of them.

- `name`, needed: Such as MeshRenderer, Collider, RigidBody, Camera, UiText.

## scene_open

Opens another scene of the project.

- `scene`, needed: Such as scenes/level2.scene.ron, or just level2.
- `unsaved`: What to do with unsaved changes of the open scene, and of a prefab that is open for editing. Needed only if there are some. One of: save, discard.

## scene_new

Makes a new scene with a camera and a light, or a copy of another one, saves it and opens it.

- `copy_of`: A scene that the new one begins as, such as `level 1`.
- `name`, needed
- `unsaved`: What to do with unsaved changes of the open scene, and of a prefab that is open for editing. Needed only if there are some. One of: save, discard.

## scene_save

Saves the scene and the materials. Changes are only in the editor until then. While a prefab is open for editing, saves that prefab instead, and it stays open.

## scene_objects

Lists the objects of the open scene as a tree: number, name, components and position. Use the numbers in other tools. While a prefab is open for editing, lists the prefab's own objects.

- `filter`: Only objects whose name contains this.
- `under`: An object of the scene: its number from scene_objects, or its name if only one object has it.

## object_get

Shows one object in full: every component as it is written in the scene file, its place in the world, and the objects inside it. While the game runs, also where it is in the game.

- `object`, needed: An object of the scene: its number from scene_objects, or its name if only one object has it.

## objects_create

Adds objects to the scene, one or many at once. Each is made from a kind (see catalog: Cube, Sphere, Plane, Water, Grass, Fir, Tree, Bush, Sun, Crate, Chest, Person, Point light, Spotlight, 3D camera, Sprite, "Lamp (2D)", Text, Button and more), from a prefab or model file, or from a particle effect, and can get other components right away. Without a position it is at the middle of the scene, or of its parent. The user sees it at once, and one call is one step of undo.

- `objects`, needed

## object_change

Changes one object: its name, its parent, where it is, its components and scripts. Only what is given changes.

- `components`: Components by name, each written as in a scene file, for example {"MeshRenderer": "(mesh: \"sphere\", material: \"water\")", "RigidBody": "()"}. Only the fields that are named change. null removes a component. "Off": "()" switches the object off, with everything inside, until a script sets its `active`. component_describe shows the fields.
- `name`
- `object`, needed: An object of the scene: its number from scene_objects, or its name if only one object has it.
- `parent`: The object it is inside of: a number or a name. In object_change, "none" moves it to the top level.
- `position`: x, y, z in meters, relative to its parent. Y is up.
- `rotation`: Degrees around x, y and z.
- `scale`: One number for all directions, or x, y, z.
- `scripts`: Script files to add, such as scripts/player.lua.

## script_describe

Shows what scripts offer in the inspector: their fields with kinds, values and explanations (the comments at the fields), and the functions that events can call. Give an object to see its scripts and events with the values it has, or a script file.

- `object`: An object of the scene: its number from scene_objects, or its name if only one object has it.
- `script`: A script file of the project, such as scripts/door.lua, or just door.

## script_set

Changes fields of a script on one object, as in the inspector, and what happens on events. A field for an object takes the number or name of another object. A field for an event takes a list of calls, each with an object (itself if left out), a function of one of its scripts, or one of the engine such as object.play and object.visible, and a value (what the event brings if left out). `events` does the same without any script, for on_click, on_touch, on_leave, on_arrive, on_animation_end, on_change, on_toggle, on_choose, on_type, on_submit and on_close.

- `events`: For example {"on_click": [{"object": "Door", "function": "open"}]}. An empty list removes one. To give an object as a value, write {"object": "Player"}.
- `object`, needed: An object of the scene: its number from scene_objects, or its name if only one object has it.
- `script`: Which script, if the object has several.
- `values`: The fields to change, for example {"speed": 5, "target": "Player", "home": [0, 1, 0], "opened": [{"object": "Lamp", "function": "object.visible", "value": true}]}. null brings back what the script says, and for an object it means none.

## objects_delete

Removes objects, and everything inside them.

- `objects`, needed

## objects_duplicate

Copies objects with everything inside them, and can move the copies.

- `objects`, needed
- `offset`: How far to move the copies: x, y, z.

## objects_select

Selects objects in the editor and turns the scene view to them, so that the user sees what is being talked about. Says when something stands between the camera and a single object.

- `look`: Turn the view to them. True if left out.
- `objects`, needed

## prefab_get

Without a name, lists the prefabs and models of the project, how many objects of the scene are made from each, and which model has a low-poly version. With a name, shows the parts that prefab or model is made of.

- `prefab`: Such as prefabs/coin.prefab.ron or models/chest.glb, or just coin.

## prefab_make

Saves an object with everything inside it as a prefab file, and makes the object the first use of it. Use it for things that appear many times, such as a coin or an enemy: more are placed with objects_create and `prefab`. The file is written at once.

- `name`: The name of the file, without folder and ending. The object's name if left out.
- `object`, needed: An object of the scene: its number from scene_objects, or its name if only one object has it.

## model_save

Writes a built-in thing, a figure or what geometry nodes build (an object with a Prop, a Figure or GeometryNodes) as a .glb file into the project's models, with its simple shapes for the low-poly look beside it as name_low.glb. A lid or door is a part of its own in it, and a figure has its bones and movements. For people who want the file, for other programs or to change it by hand. A game does not need it: the component is smaller, and scripts can change its values. The object stays as it is. Materials with a shader or a surface such as water become plain ones in the file.

- `name`: The name of the file, without folder and ending. The object's name if left out.
- `object`, needed: An object of the scene: its number from scene_objects, or its name if only one object has it.

## prefab_open

Opens a prefab to change its own file, and with it every object made from it, in all scenes. The editor shows the prefab's objects instead of the scene, and the tools for objects, materials, the interface, particles and undo work on them as in a scene. The scene waits as it is, unsaved changes included, until prefab_close. To change a single copy, use object_change or prefab_unpack in the scene instead. Can be called again for a prefab inside the open one.

- `prefab`, needed: Such as prefabs/coin.prefab.ron, or just coin. Models cannot be opened.

## prefab_close

Ends editing a prefab: saves it or drops the changes since it was last saved, and goes back to the scene as it was, or to the prefab around it. After saving, says which objects of the scene show the change and which have components of their own that replace the prefab's.

- `unsaved`: Whether to save or drop the changes of the prefab. Needed only if there are some. One of: save, discard.

## prefab_unpack

Makes the parts of an object that is made from a prefab or model ordinary objects of the scene, so that single parts can be changed, moved or removed. One level at a time: a prefab inside it stays a prefab.

- `object`, needed: An object of the scene: its number from scene_objects, or its name if only one object has it.

## prefab_replace

Makes objects use another prefab or model, such as the low-poly version of a chest. Each object keeps its place, its name if it was its own, the objects inside it and the components that were added to it.

- `all_alike`: Also replace every other object of the scene that is made from the same prefab or model.
- `objects`, needed
- `with`, needed: The prefab or model to use instead, such as models/chest_low.glb. prefab_get lists them.

## interface_get

Lists the game's interface as a tree: each part with its number, what it is, its anchor, position and size, and where it is on the screen in pixels. Parts that are hidden or outside the screen are marked. While the game runs, it shows where the parts are right now.

- `screen`: The size of the screen that places are worked out for: [width, height] in pixels. 1280 x 720 if left out. Give the size of a picture of the game to get the places in that picture.
- `under`: An object of the scene: its number from scene_objects, or its name if only one object has it.

## interface_set

Changes one part of the interface: the corner or side it sticks to, how far from there, and how large it is, in pixels, and also its words, its look and whether it is on. Only what is given changes. Answers with where the part is on the screen afterwards.

- `anchor`: The place of the screen, or of the part it is inside of, that it sticks to. A score sticks to a corner, a menu to the center. One of: TopLeft, Top, TopRight, Left, Center, Right, BottomLeft, Bottom, BottomRight.
- `at`: Instead of position: where its left top corner is on the screen, [x, y] from the screen's left top corner. The position is worked out from that.
- `enabled`: Whether it can be used. If not, it is pale.
- `fill`: Adds a part of the surrounding width and height: [1, 0] is as wide as the screen or the part it is inside of.
- `look`: What it is for, which decides its colors in the theme. Gives it a UiStyle. One of: Text, Title, Note, Panel, Window, Inset, Primary, Secondary, Outlined, Plain, Danger, Tab, Item, Field, Box, Switch, Knob, Mark, Bar, Health, Slider.
- `object`, needed: An object of the scene: its number from scene_objects, or its name if only one object has it.
- `on`: Whether a switch, a checkbox, a tab or a row is on.
- `opacity`: From 0 to 1. Also applies to everything inside.
- `order`: Higher ones are on top, and come later in lists.
- `padding`: Empty space inside its edges: [left and right, top and bottom].
- `position`: How far from the anchor, to the right and down: [x, y]. Negative goes left and up.
- `screen`: The size of the screen that places are worked out for: [width, height] in pixels. 1280 x 720 if left out. Give the size of a picture of the game to get the places in that picture.
- `size`: Width and height: [w, h]. 0 is as large as the content.
- `text`: Its words. For a part whose words are in a label inside it, such as a switch, that label is changed.
- `visible`

## interface_theme

Shows the theme of the game's interface: the colors, corners and fonts of all ready-made parts and of everything with a UiStyle. Changes the whole game's at once if `theme` or `change` is given, and saves it with the project. For another look of one window and what is inside it, give that object a UiTheme component instead.

- `change`: Only what is different, for example (accent: (1.0, 0.4, 0.05, 1.0), corner: 20.0, font: Some("fonts/title.ttf")). Colors are linear, not sRGB.
- `theme`: Starts from one of the ready-made themes. One of: Midnight, Daylight, Candy, Terminal, Parchment, Contrast.

## particles_get

Shows the settings of an object's particle effect, one per line with what it means, and how many particles are alive in the editor right now. The values are written as particles_set takes them.

- `object`, needed: An object of the scene: its number from scene_objects, or its name if only one object has it.

## particles_set

Changes single settings of an object's particle effect, and leaves the others alone. Can also start over from one of the ready-made effects, or give the particles an image of the project.

- `effect`: Replaces all settings with a ready-made effect first, such as fire or smoke. catalog lists them. Also gives an object without particles an effect.
- `image`: An image of the project for the particles, such as images/leaf.png, or "none" for the picture in the settings.
- `object`, needed: An object of the scene: its number from scene_objects, or its name if only one object has it.
- `set`: Settings by name, as particles_get shows them, for example {"rate": 60, "lifetime": [0.5, 1.2], "gravity": [0, 2, 0], "shape": "Cone(angle: 0.3, radius: 0.2)", "color": [[0, [1, 0.6, 0.2, 1]], [1, [1, 0, 0, 0]]]}.

## input_get

Shows what players can do in the game and with which keys, buttons and fingers: control schemes, maps, their actions and bindings, mistakes, and keys that do two things. Scripts ask for the actions by name, such as actions.pressed("Jump").

- `controls`: List the names of all controls of a device instead: keyboard, mouse, gamepad, joystick or touch.
- `kinds`: Also list the interactions, processors and composites there are, with their settings.
- `map`: Only this map.

## input_change

Changes actions, their keys, maps and control schemes, all in one step that the user can undo in the tab Input. A running game uses it at once. Call input_get first.

- `changes`, needed: One after the other. Each names one of: action, map, scheme, settings or remove. What does not exist yet is added, and fields that are left out stay as they are.

## input_watch

Shows what the running game receives: devices, players with their control scheme and maps, actions in use, and the last events. The first call begins the list of events, so call it, use game_input, and call it again.

- `action`: Show what each binding of this action says, to find out why it does nothing.

## geometry_get

Shows a model made of geometry nodes as Markdown, with its mistakes, its size and its triangles. Without `file` it lists all of them.

- `file`: Such as models/fence.geometry.ron, or just fence.

## geometry_from_markdown

Makes a 3D model of geometry nodes: steps that build it and that can be changed later, such as a fence along a curve, stairs, a tower or a pipe. Objects that use it can each have other values for its variables, and the points of its curves can be dragged in the scene. For example:

```markdown
# Fence

## Variables
- path: curve = [[0, 0, 0], [4, 0, 1], [8, 0, 0]], shown
- height: number = 1.2, shown

## Steps
- posts = points along(curve: path, apart: 1)
- post = put on ground(shape: box(size: [0.12, height, 0.12]))
- result(shape: paint(shape: place copies(points: posts, shape_1: post), color: "#8a5a2b"))
```

Call it without `markdown` first: it answers with all rules and every node. If something is wrong nothing is made, and the answer says what. Afterwards show it with the component GeometryNodes and look at it with view_picture. Undo does not bring back an older version of a file, so read it with geometry_get before replacing it.

- `file`: Such as models/fence.geometry.ron, or just fence. One that exists is replaced, and all objects that show it change. If left out, a new file is named after the first heading.
- `markdown`: The model. geometry_get shows one that exists.
- `wish`: Without `markdown`: what the model should be.

## nodes_catalog

Lists the nodes that scripts can be made of: events, branches, loops, maths, and one for every function of the engine. Without anything it lists all names by group. With `group` or `search` it shows what each node takes (`with`), gives, and its ways on (`next`).

- `group`: Such as Events, Flow, Physics or Sound.
- `search`: Words of its name or of what it does.

## nodes_get

Shows a script made of nodes: its variables, functions, nodes and wires in short lines, and its mistakes. Or shows the same script as Lua or JavaScript. While the game runs, also what its variables hold for each object, and where it stopped if something went wrong.

- `as`: nodes if left out. markdown can be changed and given to nodes_from_markdown. One of: nodes, markdown, lua, javascript.
- `script`, needed: Such as scripts/player.nodes.ron, or just player.

## nodes_from_markdown

Makes a whole script of nodes from Markdown, which is the easiest way to write one. Bullets are steps, what is indented happens inside, headings become frames, values are written like formulas. For example:

```markdown
# Coin

## Variables
- worth: number = 1, shown

## Is collected
- on touch
  - if other.name == "Player"
    - send(object: other, message: "found", first: worth)
    - this:destroy()
```

Without `markdown` it answers with all rules. The nodes and their sockets are in nodes_catalog. All nodes of a script that exists are replaced, in one step of undo. If lines are wrong nothing is made, and the answer names them.

- `markdown`: The script. nodes_get with `as` markdown shows one that exists.
- `script`: Such as scripts/player.nodes.ron, or just player. The first heading if left out. Made if there is none.

## nodes_change

Makes or changes a script made of nodes, and shows it to the user. Only what is named changes, and one call is one step of undo. It works while the game runs, which goes on with the new script. Nodes without a place are put in order. Answers with the numbers of new nodes and with all mistakes.

- `create`: Make the script if there is none with this name.
- `frames`: Boxes with a title around nodes that belong together.
- `functions`: To add or change. A node `function` with the name in `of` is where it begins. Other scripts call it with `send`.
- `nodes`: By the number of the node, or by any name for a new one, which can be used in the same call to connect it. For example {"begin": {"kind": "on touch", "next": "sound"}, "sound": {"kind": "audio.play", "with": {"sound": "coin"}}}.
- `remove`: Nodes to take away, with their wires.
- `script`, needed: Such as scripts/player.nodes.ron, or just player.
- `tidy`: Put all nodes in order. Happens by itself for a new script.
- `variables`: To add or change. They keep a value for each object.

## nav_agent

Lets objects find their way around walls, up ramps and stairs, through doors, and past each other: enemies, helpers, crowds. Gives them the component NavAgent or changes it. With `follow` they walk after an object at once and without a script; otherwise scripts send them with walk_to. Where they can walk comes from everything solid by itself, and is worked out again where something changes. Not for 2D games seen from the side.

- `acceleration`
- `avoid`: Whether it steps aside for others.
- `follow`: The name of the object to walk after. Empty for none.
- `height`: How low ceilings may be, in meters.
- `objects`, needed: Numbers or names.
- `radius`: How much room it needs to each side, in meters. 0.4 for a new one.
- `slope`: The steepest slope it walks up, in degrees.
- `speed`: In meters per second. 3.5 for a new one.
- `step`: The highest step it walks up, in meters.
- `stop_distance`: How far before the goal it stops, in meters. 0.2 for a new one.
- `turning`: How quickly it turns to where it walks, in degrees per second. 0 leaves its rotation alone, as in 2D.

## nav_link

Leads figures with a NavAgent where there is no ground between: over a gap, down from a ledge, up a ladder. Both ends have to be on ground where they can stand. Agents take it by themselves when it is the shorter way.

- `both_ways`: false: only from the beginning to the end, for jumping down. true if left out.
- `cost`: How many meters longer it counts than it is. More makes agents walk around if they can.
- `from`, needed: Where it begins, on the ground.
- `height`: How high a jump goes above its higher end, in meters.
- `kind`: In an arc, straight up like on a ladder, or straight ahead. jump if left out. One of: jump, climb, walk.
- `name`
- `to`, needed: Where it ends, on the ground.

## nav_show

Shows in the scene view where figures can walk, as a blue layer with lines around it, together with links and the ways of agents, and says how much ground that is. Look at it with view_picture when an agent does not get somewhere. Also while the game runs.

- `agent`: For a figure of its size: a number or a name. That of the first agent if left out.
- `on`: false hides it. true if left out.

## nav_path

Asks for the way between two places: whether there is one, how long it is and around which corners it goes. The scene view shows it. For testing a level: is the key within reach, does the door block the way. Also while the game runs.

- `agent`: For a figure of its size: a number or a name. That of the first agent if left out.
- `from`, needed: An object, by number or name, or a place [x, y, z].
- `to`, needed: An object, by number or name, or a place [x, y, z].

## library_search

Looks into the free asset library of the engine: things that work at once (doors with keys, coins, moving platforms, traps, checkpoints), props, plants, figures, vehicles, effects, materials, sounds and music. Look here before making something common yourself. All of it may be used in games that are sold. Shows what it found in the Library tab.

- `kind`: Ready to play, Systems, Models, Effects, Materials, Sounds or Music. Models has the parts Things, Nature, Figures and Vehicles, which can be asked for alone.
- `text`: One or a few words, such as door or winter. All of a kind if left out.

## library_show

Shows one thing from the asset library to the user, in the Library tab with its picture and what it is, without adding it. For letting them choose.

- `entry`, needed: The name from library_search, such as locked-door.

## library_add

Adds something from the asset library to the project, with everything it needs, into the folder library/<entry>, and puts it into the scene. Materials, sounds and music only come into the project: use them by the name in the answer. Files that are there already are never replaced. Undo takes the object away again.

- `entry`, needed: The name from library_search, such as locked-door.
- `place`: false adds only the files.
- `position`: Where it stands, [x, y, z]. In front of the camera if left out.

## melt_make

Lets objects with a mesh melt: hit by the Melt Gun of the library (library_add with the entry melt-gun), or by the script functions melt.heat and melt.blast, they glow, run down and get holes that one can see and fall through, and cool down to scorched glass. For rocks, walls, pillars, floors and closed models up to about 10 meters. Costs nothing until something is hot. For a new rock, use objects_create with the kind Meltable rock. For a landscape that is dug, use terrain_make.

- `cooling`: How quickly it gets cold again. 1 is usual.
- `detail`: How many cells the longest side has, 16 to 128. 64 if left out. For long walls more.
- `dripping`: How much of it runs down. 1 is usual, 0 for none.
- `glow`: How strong hot places shine. 1 is usual.
- `hardness`: 1 is rock. Less melts sooner.
- `inside`: The color where it broke open.
- `objects`, needed: Numbers or names.
- `solid`: false: what is solid keeps its first shape.
- `spreading`: How quickly heat goes through it. 1 is usual.

## terrain_make

Makes ground of volume: land that can have caves, tunnels, arches and overhangs, and that players can dig in while the game runs. It is solid, and gets rock on walls, sand on ledges near water and grass on flat tops by itself. `arch` is a river with a rock arch over it and two tunnels lit from inside, `cliffs` a river between cliffs, both with water; then `hills` and `flat`. Shape it further with terrain_shape. Take away other flat ground at the same place. For whole landscapes from a description use world_build instead.

- `cell`: How fine it is, in meters. 0.5 if left out. Half of that needs four times the memory and time.
- `height`: From the lowest to the highest place it can reach, in meters. 32 if left out.
- `length`: Along z in meters. 96 if left out.
- `name`
- `parent`: The object to put it inside of: a number or a name.
- `seed`: Another number gives another landscape.
- `shape`, needed: One of: flat, hills, cliffs, arch.
- `width`: Along x in meters. 96 if left out.

## terrain_shape

Digs, adds, paints, smooths and flattens ground made of volume, in the order given, as one step for undo. A ball with `at` and `radius`; with `to`, a tunnel or a ridge from one place to the other; with `size`, a box. Overhangs and arches are made by digging into a wall from the side. Lamps with a warm PointLight make tunnels look good.

- `object`: Needed only if there is more than one: its number or name.
- `steps`, needed

## terrain_get

Says how large ground made of volume is, and shows a map of its heights with marks where caves, tunnels and overhangs are. With `at`, says whether that place is inside of the ground, and all floors above and below it, for putting objects or a player there.

- `at`: x, y, z in the world.
- `object`: Needed only if there is more than one: its number or name.

## tilemap_make

Makes a level painted with tiles, for 2D games: an object with a Tilemap, and a file for its tiles in levels/. Solid tiles are one collider without seams. Without a `tileset` it gets the meadow of the engine, with grass, stone, slopes, planks, water and more. Paint it with tilemap_paint. Use it for the ground, walls and platforms of 2D levels instead of many sprites.

- `layers`: Behind (depth -0.5), Ground (0, solid) and In front (1) if left out.
- `name`: Of the object.
- `parent`: The object to put it inside of: a number or a name.
- `position`: Where the left lower corner of column 0, row 0 is.
- `size`: How wide a tile is, in meters. 1 if left out.
- `tileset`: Its file or its name. tileset_change makes one of an image.

## tilemap_paint

Paints tiles on a Tilemap, in the order given, as one step for undo. Places are [column, row] in whole tiles; rows go up, and tilemap_get says where column 0, row 0 is. `fill` a rectangle from `at` to `to`, or one tile; `erase` the same; a `line`; `same`: everything that hangs together with `at` and has the same tile, or an empty room with walls around it; `rows`: many tiles as a picture of text, which is best for whole levels. Tiles that join choose their edges by themselves, so paint only their name. Add ", mirrored", ", upside down" or ", turned" to a name to turn a tile: "slope" goes up to the right, "slope, mirrored" up to the left.

- `object`: Needed only if there is more than one: its number or name.
- `steps`, needed

## tilemap_get

Says where the tiles of a Tilemap are in the world, which layers and which tiles it has, and shows a layer as rows of characters.

- `from`: [column, row] of the part to show. All of the layer if left out, as far as it fits.
- `layer`: The first solid one if left out.
- `object`: Needed only if there is more than one: its number or name.
- `to`: [column, row]

## tilemap_layer

Changes a layer of a Tilemap, or adds one if none has this name. With `tileset`, the whole map uses other tiles.

- `color`: Multiplied with the pictures. Darker for what is behind.
- `depth`: Higher ones are in front. The figures of 2D presets are at 0.5.
- `layer`
- `name`: Another name for it.
- `object`: Needed only if there is more than one: its number or name.
- `remove`: Takes the layer and its tiles away.
- `shadows`: Whether its tiles hold up 2D light. Usually only at depth 0.
- `shown`
- `solid`: Whether its solid tiles hold figures up. Usually only at depth 0.
- `tileset`

## tileset_change

Says what the tiles of an image are and do, or makes a new tileset of an image of the project. Cells are [column, row] from the left upper corner of the image, from 0. Only what is named changes. An image x.png can have x_pixel.png for the pixel-art style and x_normal.png for 2D lights, laid out the same way.

- `gap`: Pixels between tiles.
- `image`: A file of the project, such as tiles/cave.png.
- `margin`: Pixels around all tiles.
- `tile`: The size of a tile in pixels.
- `tiles`
- `tileset`, needed: Its file or its name. A new name makes a new one, which needs `image`.

## model_build

Builds a 3D model from parts with measurements and colors: boxes with round edges, cylinders and cones, balls, turned shapes such as a vase, tubes along points, outlines with holes, and cut-outs. This is the usual way to a new model: look at the user's picture or think of one, note its proportions, and write its parts from the large ones to the small ones. Look first whether a built-in thing fits (catalog, objects_create). Writes models/<name>.glb, a low-poly version beside it, and the list of parts, and answers with a picture from four sides, next to the original if there is one. Compare, then call it again with `change` until it is right: usually three to six rounds. Meters, Y is up, the front looks to -Z as everywhere in the engine, so its own right side is +X, and it stands on the ground at 0. The model belongs to whoever designed it: never copy points out of somebody's model. With only `model`, shows the list and the picture.

- `about`: What it is, for whoever changes it later.
- `change`: Later calls: parts by `name` with only the fields that change, null takes one away. New names are added.
- `colors`: Colors with a name for the parts, such as {"wood": "#8a5a2b"}. Later calls add to them.
- `groups`: What a game moves by itself, such as a lid, a door or a wheel. Each becomes an object of its own that scripts find by its name.
- `low_poly`: Show the low-poly version.
- `model`, needed: Its name, such as street lamp.
- `parts`: All parts. Replaces the ones that are there.
- `picture`: An image inside the project that it shall look like, such as .references/street lamp.png. It is shown next to the model.
- `remove`: Later calls: names of parts that go.
- `replace`: Replace a model of this name that was not built from parts.
- `seed`: Another number moves uneven parts another way.
- `tilt`: For one large picture: how far from above, in degrees.
- `turn`: For one large picture instead of four: from which side, in degrees. 0 is the front, 90 its own right side (+X), -90 its left one, 180 the back.

## model_generate

Makes a 3D model of one single thing from words or from a picture with URage Now, a program of its own that has to run on the user's computer: a picture, a model from it, a clean mesh, and a low-poly version. Writes models/<name>.glb and models/<name>_low.glb into the project. This keeps the user's graphics card busy for several minutes, so only do it when the user asked for a model or agreed. Tell them before the first one that the license of the AI model in URage Now decides where a game with the result may be released: Hunyuan3D leaves out the European Union, the United Kingdom and South Korea. Answers at once; follow the work with model_generate_status. Only one is made at a time. Never use it for ground, hills, beaches or water: use world_build, or planes with a material.

- `about`: What it is, how it looks and what it is made of, such as: a wooden treasure chest with iron bands, painted by hand. One thing, seen as a whole. Larger things are put together from several models.
- `faces`: 3000 for something simple, 6000 if left out, 12000 for something with many parts.
- `low_faces`: Of the low-poly version. A tenth of `faces` if left out.
- `name`, needed: The name of the model.
- `picture`: An image of the project to make it from, instead of words.
- `replace`: Replace the model of this name that is there.

## model_generate_status

Says how the model that model_generate makes is coming along, and shows the picture it is made from. Look about every 30 seconds. If a step failed, says why; `again` goes on where it stopped.

- `again`: Go on after something failed, without repeating what is finished.
- `cancel`: Give it up.

## model_clean_up

Cleans up a model or objects that were put together from parts, such as something built from many cubes: takes out faces that nobody can see because they are inside, joins corners, and makes one mesh for each material, so that it needs fewer draw calls. Says how many triangles, vertices and draw calls there were before and after. With `model`, writes a clean prefab next to it and keeps the file. With `objects`, they become one object, which edit_undo takes back, and what they were is saved as a prefab. Parts with physics, scripts, lights or other components, and those that an animation or a script names, stay objects of their own. Do it when something is finished, as single parts cannot be changed afterwards. Trees, cars, ships and grounds are made by the engine and need none of it.

- `also`: With `model`: use the clean version for all objects of this scene that are made from it. With `objects`: save what they were as a prefab. True if left out.
- `closed`: Make one closed shape, for 3D printing, melting or other programs: makes every cut, however small. For games leave it out, which leaves cuts out that nobody can see and needs fewer triangles.
- `cut`: Cut triangles where parts cross and join them there, so that only the outside is left. True if left out, but without `closed` faces stay whole where cuts need many more triangles, which the answer then says. False only makes hidden ends shorter, which gives the fewest triangles.
- `edges`: Close tiny gaps where a corner lies on an edge. True if left out.
- `inner`: Take out what nobody can see. True if left out. What shows through glass, holes and open sides stays.
- `join`: One mesh for each material. True if left out.
- `model`: A model or prefab, such as models/chest.glb.
- `objects`: Instead of `model`: objects of the scene, with everything inside them.
- `only_look`: Only say what would come out, and change nothing.
- `plain`: Forget where a picture would lie on parts whose material has none, so that more corners are shared. True if left out. Give false if it gets a texture later.
- `turn`: Turn closed parts that are inside out. False if left out.
- `weld`: Join corners up to so many meters apart. Finds a distance itself if left out or 0.

## sprite_get

Sprites that are made from 3D models, prefabs and objects of a scene. Each is a recipe, sprites/<name>.sprite.ron, that says how it is photographed; the images and a prefab are made from it, again after every change. Without a name, lists the recipes and whether their images are up to date. With a name, shows the recipe with all its values, its files, and the animations it can show.

- `sprite`: Such as hero, or sprites/hero.sprite.ron.

## sprite_set

Turns any 3D object into a sprite for a 2D game: an object of the scene with everything inside it, a prefab or a model. Or changes how a sprite is made. It then takes the pictures and answers with them: the smooth ones above, pixel art below. Writes images/<name>.png and <name>_normal.png for 2D lights, <name>_pixel.png and <name>_pixel_normal.png for pixel art, and sprites/<name>.prefab.ron with the animations set up. Put it into the scene with objects_create and that prefab. A new sprite of a model starts with its first animations, seen from the front: look at the pictures, then set `turn` so that it looks to the right. One of an object stands as it does in the scene. With `directions`, turn it until it looks down (to you) and set `tilt` to about 40: the animations are then named "run down", "run down right", "run right" and so on, and scripts choose one with `play_toward("run", x, y)`. With `views` it becomes fake 3D for a 3D world: pictures from all around, of which the component SpriteViews shows the one that fits to the camera. In a 3D project always use `views` and not `directions`, for few pictures with (sides: 8, heights: 4, highest: 90.0), or heights: 1 if the camera never looks from above: `directions` is only chosen by scripts. A sprite from one side turns to the camera there too. Lights, cameras, sounds, scripts and physics are never in the pictures.

- `change`: Only the fields to change. All of them: (turn: 90.0 degrees, tilt: 0.0 for how far from above, height: 1.8 meters or 0 for its own, cut: 0.0 to 0.95 missing at the bottom, tint: (1.0, 1.0, 1.0), shade: 0.0 to 1.0 of painted light, show: Still | Turn(pictures: 8, pictures_per_second: 10.0) | Animations([(animation: "Run", name: "run", pictures: 8, from: 0.0, to: 1.0, speed: 1.0, looping: true)]) where prefabs also know the animations "Moving ahead" with rolling wheels and "Swaying" in the wind, directions: One | Four | Eight, mirrored: true to take only the right sides of them and show them mirrored for the left ones, for things that are the same on both, views: None | Some((sides: 16 even and 4 to 64, heights: 3 from 1 to 8 between `tilt` and `highest`, highest: 60.0 degrees, mirrored: false)) for fake 3D instead of `directions`, looks: Both | Smooth | PixelArt, pixels_per_meter: 96, pixel_art: (pixels_per_meter: 16, colors: 28, outline: true, brightness: 0.0, palette: Automatic | Ready("PICO-8") | File("palettes/own.hex"), dither: Off | Checks | Pattern | Scattered, dithering: 0.0 to 1.0 how much, calm: true to take away single pixels), by_itself: true to make the images again whenever the object changes).
- `in_its_place`: Also put the sprite where `object` is in the scene, at the same size and with the same name. The 3D object goes; undo brings it back. Only if the user wants that.
- `make`: Take the pictures now. True if left out.
- `model`: A model or prefab of the project, such as models/hero.glb or prefabs/car.prefab.ron. A new sprite needs this or `object`.
- `object`: An object of the scene, by its number or name. If it is more than a prefab or a model, the sprite keeps a copy of it in sprites/<name> 3D.prefab.ron. Call it again with this to follow changes in the scene.
- `palette`: The colors of the pixel art: Automatic, a ready-made palette (PICO-8, Game Boy and others: a wrong name lists them), a file in palettes/, or the path of a picture or a file with colors (.hex, .gpl, .pal, .txt), which is taken into the project.
- `replace`: Also replace images of the same name that the recipe did not make, or that somebody painted on. Only if the user agrees.
- `sprite`, needed: The name of the sprite. A new one is made if there is none.

## sprite_make

Takes the pictures of a sprite again, for example after its model or prefab changed. Without a name, does it for all sprites whose images are not up to date.

- `replace`: Also replace images that somebody painted on. Only if the user agrees.
- `sprite`

## scene_fake_3d

Turns the whole 3D scene into fake 3D (directional sprites, also called impostors): takes pictures from all around of each kind of object once, and lets the objects show them instead of their models. The objects stay as they are, with scripts, physics, names and animations. Ground, water, walls, see-through and very large things stay 3D, and large things far away become a flat picture. Call it with only_look first to see what would become what, then change that with `choices`. Afterwards look at the scene with view_picture. For a single object use sprite_set. In a game, style.set_fake_3d(false) shows the models again, and true the sprites.

- `back`: Takes the sprites off all objects again.
- `choices`: What some things become, by their names from only_look, for example Tower: Stays 3D.
- `look`: Old games is pixel art from 8 sides that changes at once and grows in steps. One of: Smooth, Pixel art, Old games.
- `only_look`: Only say what each object would become and why.
- `show`: Only switches what the editor shows, without changing the scene: true for the sprites, false for the models, to compare them.
- `size`: How large the pictures are. Large ones take more memory. One of: Small, Medium, Large.

## texture_get

Textures of the texture generator. Without a name, lists those of the project, and all kinds, looks and covers there are. With a name, shows its recipe with all values, its images and its material.

- `texture`: Such as Old wall, or textures/Old wall.texture.ron.

## texture_set

Draws a texture that repeats without a seam (grass, bricks, dirt, snow, ice, lava, planks and more), or changes one. No image model and no internet are needed. Writes images/<name>.png with its normal map, surface map (ambient occlusion, roughness, metallic), height map and, for lava, emission map, and materials/<name>.material.ron that uses them. Answers with a picture of it. With `object`, also puts the material on that object, repeated to fit its size. The same recipe always gives the same images. Look at the picture and adjust: colors, density, wear, a cover such as moss or snow.

- `change`: Only the fields to change. All of them: (seed: 1 for another variation, size: 1024 pixels (pixel art: 16 to 128), across: 4 parts side by side, meters: 1.2 for how wide the image is in the world, variety: 0.0 to 1.0 of different colors, gaps: 0.0 to 1.0, relief: 0.0 to 3.0 for how high it is, wear: 0.0 to 1.0, polish: -1.0 dry to 1.0 wet, glow: 1.0 for lava, cover_amount: 0.0 to 1.0, cover_color: Some((0.3, 0.4, 0.2))).
- `colors`: Up to three colors such as #a0522d, in the order that texture_get lists for the kind. null leaves one as it is.
- `cover`: What lies on top of it. One of: Nothing, Moss, Snow, Dirt, Sand, Water, Plaster.
- `kind`: What it shows, such as Bricks, Grass, Cracked earth or Roof tiles. texture_get lists them. A new texture needs this. Another kind starts again with its usual values.
- `look`: Stylized if left out. Choose what fits the game. One of: Realistic, Stylized, Low poly, Pixel art.
- `object`: Also put its material on this object of the scene, by its number or name.
- `replace`: Also replace images of the same name that somebody painted on. Only if the user agrees.
- `texture`, needed: The name of the texture. A new one is made if there is none.

## animation_get

Without an object, lists the animations of the project's models and how long they are. With an object, says which animations it has, which one it starts with in the game, and which one the editor shows right now. Also for sprites with pictures in rows.

- `object`: An object of the scene: its number from scene_objects, or its name if only one object has it.

## animation_play

Plays one animation of an object in the scene view, to look at it with view_picture. This only shows it: the scene stays as it is, unless `keep` is true. Without `clip`, the object shows again what the scene says.

- `at`: Stops at this moment, in seconds from the start of the animation, so a picture shows exactly this pose. animation_get lists the lengths. Not together with `speed`, `looping` or `keep`.
- `clip`: The name of the animation, such as Run. animation_get lists them.
- `keep`: Also make it the animation the object starts with in the game. One step of undo.
- `looping`: Repeats. True if left out.
- `object`, needed: An object of the scene: its number from scene_objects, or its name if only one object has it.
- `speed`: 1 is normal, 0.25 is slow enough to catch a moment in a picture.

## material_get

Without a name, lists the materials of the project and the built-in ones. With a name, shows that material as it is written in its file, what its numbered settings mean, and for one with a shader file the values and images that the file offers, and what is wrong with the file.

- `material`

## material_set

Changes a material, or makes a new one. Only the fields that are given change. Colors are linear, not sRGB. Built-in materials cannot be changed: make a copy with `from`. For a surface with code of its own, write a file such as shaders/glass.wgsl into the project (see the real-engine skill) and name it: (shader: Some("shaders/glass.wgsl"), values: {"fill": 0.5, "tint": (0.8, 0.1, 0.1, 1.0)}, images: {"dirt": "images/dirt.png"}). Values and images that are not named stay as they are, and the answer tells mistakes in the file. For fur on an animal, a hat or a rug: (fur: (length: 0.04)). Give a material to an object with object_change and the component MeshRenderer, field material.

- `change`: As in a material file, for example (color: (0.8, 0.2, 0.1, 1.0), params: (0.4, 1.0, 0.0, 0.0)).
- `from`: For a new material: the material to copy, such as water, grass, fur, "snow and ice", toon or one of the project's.
- `material`, needed: Such as materials/rock.material.ron, or just rock.

## environment_get

Shows the scene's sky, clouds and stars, light from the sky, fog, shadows, ambient occlusion, reflections and the look of the finished picture.

## environment_set

Changes the scene's sky, fog, shadows and look. Only the fields that are given change, also inside `look` and `skybox`. For a whole sky with its light, use sky_set.

- `change`, needed: As shown by environment_get, for example (fog_density: 0.01, look: (bloom: 0.4, saturation: 1.2)). air_light shows beams of the sun and lamps in the air, from 0 to 2. In look, blur is the blur of a camera lens, focus the distance in meters that is sharp (0 looks at the middle of the picture), and adaptation lets the eye get used to dark and bright places.

## light_bake

Finds out how light bounces off everything that stands still, so that rooms are lit by the sun on their floor and shade takes on the colors around it. Needs an object with the component BouncedLight in the middle of the place, with `size` in meters a little larger than it; its `spacing` is how fine the light is. Writes light/<scene>.light into the project and uses it at once. Do it again after things were moved or lights changed. Works in the background: if it is not finished with the answer, ask with `status`.

- `quick`: A rough first look. False if left out.
- `status`: Only say how far it is.

## sky_set

Gives the scene a ready-made sky with clouds, stars or northern lights, and the scene's sun the color, strength and height that belong to it. Adjust it with environment_set, field `skybox`, where a panorama image of the project can be set too. A time of the day that the scene has is taken away, see time_set.

- `sky`, needed: One of: Clear, Fair, Overcast, Storm, Golden hour, Sunset, Night, Aurora, Candy.

## time_set

Gives the scene a time of the day, a season and weather: the sun, the sky, the light, fog, rain and snow follow them. It is the component DayCycle on the scene's sun, which scripts can change too. Only what is given changes. New 3D scenes start with the user's local time.

- `minutes`: How many minutes a whole day takes in the game. 0 stops the time.
- `off`: Takes the time of the day away. The scene has its own sky again.
- `real_time`: Takes the hour and the season from the clock of whoever plays.
- `season`: One of: Spring, Summer, Autumn, Winter.
- `season_days`: After how many days the next season begins. 0 keeps the season.
- `time`: Morning, Day, Evening, Night, or an hour from 0 to 24.
- `weather`: One of: Clear, Fair, Overcast, Rain, Storm, Snow, Fog.
- `weather_hours`: After how many hours of the game another weather comes. 0 keeps the weather.

## view_look

Moves the camera of the scene view, which is the editor's own and not the game's. Looks at an object or a point, from a direction and a distance. Says when something stands in between, such as a tree in front of the camera, and from where the view is free.

- `distance`: How far away from the point, in meters.
- `object`: An object of the scene: its number from scene_objects, or its name if only one object has it.
- `pitch`: Degrees. -90 looks straight down, 0 level.
- `target`: A point to look at: x, y, z.
- `yaw`: Degrees. 0 looks along -Z, 90 along -X, 180 along +Z.

## view_show

Brings a tab of the editor to the front for the user, such as the Game tab before you play. `room` says how much space it gets: `panel` is its usual place beside the others, `window` fills the editor with it, and `screen` covers the whole screen. `interface` shows or hides the game's interface in the scene view. It shows by itself in 2D and in scenes that have nothing else.

- `interface`
- `room`: One of: panel, window, screen.
- `tab`: One of: Scene, Game, Nodes, Input, Hierarchy, Inspector, Assets, Library, Interface, Console.

## view_picture

Takes a picture and returns it. `scene` is the scene view with the editor's camera (with the interface if it shows there, see view_show), `game` is what the game's camera shows with the interface, and `window` is the whole editor as the user sees it. Look at the result after every change that can be seen.

- `height`
- `view`, needed: One of: scene, game, window.
- `width`

## game_start

Starts the game inside the editor, from the open scene. The scene cannot be changed while it runs. For a game over the network, `players` opens windows of their own for more players on this computer, which play the same scene and close with game_stop; what their scripts print is in console_read as `Player 2: …`. `delay`, `jitter` (seconds) and `loss` (0 to 1) make the network between them as bad as wanted. They stay set until they are given again.

- `delay`: How long a message takes each way, such as 0.08.
- `jitter`: By how much that changes, such as 0.02.
- `loss`: The share of messages that gets lost, such as 0.02.
- `players`: All players together. 1 is only the game in the editor.

## game_stop

Stops the game. The scene is as it was before.

## game_status

Says whether the game runs, for how long, and which texts its interface shows right now, such as a score. Also how fast it is: pictures a second, the longest one, the time for scripts and physics, draw calls, triangles and memory of the graphics card. Look at that after adding much to a game.

## quality_set

Shows the scene and the running game as a weaker or stronger computer would, and lists every part of the picture with its choices. Changes nothing without arguments. Use it to see whether a level still looks right on low, and how fast it is there. It is a setting of the editor and not saved with the project: players choose their own, with a script and quality.set.

- `auto`: Whether the picture gets cheaper by itself while a game is slow. Turn it off to measure.
- `level`: One of: lowest, low, medium, high, ultra.
- `parts`: Parts that do not go with the level, for example {"shadows": "low", "soft edges": "off"}. "auto" lets a part go with the level again.
- `textures`: How large images on models are. One of: auto, full, half, quarter.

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

Shows the newest messages of the editor's console: problems in scenes and scripts, and what scripts print, with the object in brackets whose script wrote it.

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
