# Architecture

| Crate | Owns |
| --- | --- |
| `real_engine` | App loop, time, input, transforms, assets, renderer |
| `real_input` | Actions between devices and the game: bindings, composites, processors, interactions, maps, schemes, players, changed keys |
| `real_physics` | Rapier 2D and 3D behind shared components |
| `real_particles` | Emitters; writes `Billboards` every frame |
| `real_net` | Connections between players (WebRTC, WebSocket), the lobby where they find each other, and the session with its host and guests. Knows nothing of scenes: `real_runtime/src/net` sends objects through it |
| `real_lobby` | The lobby as a program for a server. `cloudflare` in it is the same lobby for Cloudflare Workers |
| `real_nav` | Where figures can walk, the ways there, and agents that make room for each other. Knows no physics: `real_runtime/src/nav` hands it what is solid |
| `real_paths` | Paths and roads along a few points, cut out of the ground's own triangles, for both looks |
| `real_vehicles` | Cars and sailing ships from a few numbers, whose wheels roll and which rock on waves |
| `real_props` | Things (crates, chests, doors, rocks) and figures with bones from a few numbers, also as `.glb` |
| `real_plants` | Trees and bushes from a few numbers; a component hook grows trunk and crown |
| `real_animation` | Plays, blends and switches animations by moving entities; sprite animation |
| `real_audio` | Sound effects, music, positional audio |
| `real_scene` | Component registry, RON scenes, prefabs |
| `real_script` | Script API, Lua, JavaScript, C#, the `Scripts` component |
| `real_terrain` | Ground made of volume: shape, brushes, meshes, grass on it, its files |
| `real_tiles` | 2D levels painted with tiles: maps, tilesets, edges by neighbors, solid shapes |
| `real_geometry` | Geometry nodes: graphs that build models, their check, their file, and a cache for each node. Also uses `real_clean`. Scenes show them with the component in `real_runtime/src/geometry.rs`. See `geometry-nodes.md` |
| `real_clean` | Cleans up models made of parts: joins corners, takes out what is hidden, fewer triangles and draw calls |
| `real_melt` | Things that melt: heat in a small grid, the meshes of craters and holes |
| `real_ui` | Text, layout and input of game interfaces; writes `Overlay` every frame |
| `real_sprites` | Turns 3D models into pictures: photos, normal maps, pixel art. Not on the web |
| `real_textures` | Texture generator: images that repeat without a seam, from a recipe. Only the editor uses it |
| `real_runtime` | Project folders and their files; plays a project |
| `real_editor` | The editor. Desktop only, empty on the web |
| `real_demos` | Small games that show and test the engine; uses all crates |
| `games/lighthouse` | The project with its own Rust from `docs/rust.md`: a component, script functions, its own editor and player |

Each feature crate exposes `pub fn plugin(app: &mut App)`, used as
`app.add_plugin(real_physics::plugin)`. Feature crates depend on `real_engine`,
never on each other. `real_runtime` puts them all together, and `real_editor`
builds on that.

Editor: `Document` is the scene being edited and the only thing that is changed,
saved and undone. `Live` is a world that follows it, so systems never write back.
Undo keeps whole documents, which share unchanged parts. Playing uses a second
`Live` that is thrown away on stop. The inspector is built from the component
registry, so a registered component needs no editor code.

Tiles: a `Tilemap` shows a map (`levels/x.tilemap.ron`, rows of signs) with a tileset
(`tiles/x.tileset.ron`). `real_tiles` puts all pictures of a tileset into one image with a cell per
shape (`looks.rs`), and cuts each layer into blocks of 64 by 64 tiles. A block is one rectangle: an image
of 64 by 64 pixels says which cell is where, and `fs_tiles` in `shaders/surfaces/tiles.wgsl` looks it up, so there are no edges
between tiles for lines to show at. `solids.rs` joins solid tiles into large shapes for the
physics and for 2D shadows. Scripts change a copy, never the file.

Melting: `real_melt` keeps heat and rock in a grid per object (`heat.rs`, `body.rs`),
only made at the first hit, and works on blocks that are hot. Until rock is gone the
object keeps its mesh and gets heat per corner (`Mesh::heat`). Then its mesh is
swapped for blocks (`shape.rs`, surface nets) on `Generated` objects below it, with the
surface `Melt` (`render/shaders/surfaces/melt.wgsl`). Handing meshes over (`cells.rs`) is shared with
the ground made of volume. `real_runtime/src/melt` has what needs several crates: hot
pieces that fall, colliders from the blocks, and `melt.*` for scripts. The gun that melts is not part of the engine: it is
an entry of the asset library made of Lua, a shader, models and sounds, written by `games/tools/library/melt_gun.py`
(models and sounds by `cargo run -p real_props --example melt_gun`). Meltdown has the same files.

Files of the editor: what belongs to one tab or window is in a folder named after it, one file per topic, such as `panels/hierarchy.rs`, `workspace/files.rs`, `inspector/material.rs`, `nodes/canvas/wires.rs`
and `sprites/window/preview.rs`. The file next to the folder (`panels.rs`) holds what they share.

Hub: `real_editor/src/hub` is shown while no project is open. It only decides
what to open or make; `Editor` does it. Its colors and widgets are in
`theme.rs` and `widgets.rs`, and it remembers where it drew things (`spots`), so
that tests and pictures can click them. Presets are in `real_editor/src/templates`
and know nothing about the hub: `files(recipe)` gives all files of a project as
text, which tests run without a disk. A game type says where things are
(`games/*.rs`), `build.rs` makes them for 2D and 3D, `looks.rs` has their
materials and colors, and `figure.rs` the player and the kart. Around that, `theme.rs` has the light,
sky and plants of each game, `land.rs` the shape of its island, `things.rs` and `scenery.rs` what stands there in 3D, and
`flat.rs` the grounds of tiles, the backdrop and the pictures of 2D. `art.rs` takes those pictures from 3D models:
`real_editor --shot crates/real_editor/templates/pictures art [start of a name]`, then build again.

Scripts: `ScriptApi` lists every function scripts can call, with its help, and
knows nothing about the languages, so other languages use the same list. `real_script` has
the functions for the core; `real_runtime` adds physics, sound and particles in
`script.rs`, and the interface in `interface.rs`. `prelude.lua` holds vectors, objects, timers and reloading. Removing
objects and changing scenes wait until all scripts have run. After changing the
API, run `cargo run -p real_runtime --example script_api` to update the docs, and
add the C# version to `real_script/csharp/Api.cs` (a test in `real_demos` finds
what is missing).

C#: `dotnet.rs` finds .NET, calls its compiler directly and starts it inside the
program. `csharp.rs` and `csharp/Host.cs` are the two halves of the connection:
one function in each direction, and one `Raw` value type. The world is lent to C#
only while it runs. Every world has its own copy of the scripts, so the editor and
the playing game do not share static fields. Compiled files are kept in the user's
cache folder and reused. Calls between languages are `Letters`, because neither
can run inside of the other.

In browsers, .NET and the engine have a memory each. What is the same everywhere is in `csharp.rs` and `Host.cs`; the wire
between them is `csharp/native.rs` and `Native.cs` on computers, and `csharp/browser.rs` and `Browser.cs` in browsers,
where values are written as bytes and the editor's `web_csharp.js` copies them. The page starts .NET before the
game. `BrowserStart.cs` registers the functions by hand, which .NET's own generator would do otherwise.

Fields: `real_script/src/fields`. `about.rs` finds the comment that explains a field, `links.rs` finds objects by names such as `House/Door` (the nearest one counts, in a running game and in the
editor alike), `events.rs` has the component `Events` and calls of the engine's own functions. In the editor, `fields/mod.rs` shows them and `fields/follow.rs` changes them when objects get another name.

Input: the window reports to `real_engine::input::Input`, whose changes `real_input` takes in order, once for each frame, before the fixed steps. `real_runtime/src/actions` joins it with the project's file, the interface
(which leads its focus by actions, and lets the game's maps rest), saves and scripts. Design in `input-actions.md`.

Nodes: `real_script/src/nodes`. `graph.rs` is the file, `kind.rs` and `catalogue.rs` make a
node of every script function, `builtin.rs` has those for flow and maths, `compile.rs` turns a graph
into steps and finds mistakes, `run.rs` runs them, `text.rs` writes Lua and JavaScript, and
`markdown` reads and writes what an AI can write. The
resource `NodeWatch` tells the editor what happened for the object it looks at. The tab is in
`real_editor/src/nodes`: `mod.rs` holds a `Page` for each open file with its undo, `canvas.rs`
draws and handles the mouse, `palette.rs` is the list, `tidy.rs` puts nodes in order,
`text.rs` and `markdown.rs` show the script beside the graph.

JavaScript: `js/prelude.js` holds everything that scripts see and runs on every
platform. Only `Host` differs: `browser.rs` lets the browser run the code,
`v8.rs` has V8 for computers, with the feature `v8` of `real_script` (it uses neither `maths.rs` nor `shapes.rs`, as browsers).
`quickjs.rs` has QuickJS for computers (built from `vendor/rquickjs-sys`), and `shapes.rs` does there what pages do with
all points of a shape. `maths.rs` does the same for matrices, whole trees of objects and comparing materials. The world is lent like to C#. `js/parse.rs`
reads the whole language once, takes out types and turns `import` and `export`
into calls, so that files load at once and the same everywhere, and lines stay
where they are. Files run as functions that get the engine's names as arguments,
so nothing of the page is replaced. `js/types.rs` has a type for every function
and writes the `.d.ts` file; a test in `real_demos` finds missing ones.

Interface: elements are entities with `UiElement`. `arrange` measures and places
them in `PostUpdate`, and `interact` uses those places in the next `PreUpdate`.
Letters and icons are drawn once into one shared image; icons are letters of two
fonts in `real_ui/icons`, and `icon_names.rs` has their names. The renderer draws `Overlay` after
all cameras, but not for the editor's scene view. The editor calls `arrange` for
the scene being edited, which never runs.

A picture has two halves. `Renderer::begin_game` reads the world and collects what is seen (`Rest` in `render/gpu/frame.rs`), and
`go_on_with` sends it to the graphics card, encodes it and shows it. In a window with Vulkan or DirectX 12, `drawing.rs` gives the whole
renderer to a thread for the second half while the game takes its next step, and takes it back before the next picture. So nothing is shared,
and nothing of the second half may need the world. `REAL_DRAW_ASIDE=0` turns it off. Browsers, OpenGL, the editor and tests do one after the other.

Ground: a `Volume` holds how deep each half meter is inside of the ground, in
blocks of 32 along each side that copies share, so undo and playing cost little.
Only blocks near the surface are kept. Changed blocks are meshed anew in the same frame,
on several threads, so that no gap opens between them. In simpler meshes for the
distance, points that a neighbor shares stay where they are. `TerrainPart`s are the meshes, and `real_runtime` makes
collisions from them. What was dug is text (`changes`) against the asset. The images
of rock, sand and turf are made by `render/terrain.rs`, and `shaders/surfaces/terrain.wgsl` lays them
on from three sides.

Compressed images: `render/blocks` turns pixels into the blocks of BC, ASTC and ETC2, and
`Family::of` picks what the card reads. `prepare_image` in `render/gpu/images.rs` decides: only images of
materials, not of pictures, sprites or the interface, and none that scripts change. With a window
`arrive.rs` packs them one after another once nothing else is waiting; without one they are packed
at once on all processors. `ImageCompression` holds what a project leaves out.

Clean-up: `real_clean` has pure functions on meshes (join corners, close gaps along
edges, cut where parts cross, take out what no ray from outside reaches, one mesh for each
material, cut by a plane). `CleanUp::light()` is for games, `CleanUp::exact()` for closed shapes.
`real_vehicles/src/clean.rs` runs it on a background thread and swaps the meshes when they are
ready. `real_clean/src/shorten.rs` moves hidden ends of triangles along their own edges. `fewer.rs` takes needless corners out after cutting. In the editor, `clean/plan.rs` decides which objects may become one, `clean/window.rs`
shows it, and `assistant/cleaning.rs` is the tool.

Surfaces of vehicles and figures: `real_vehicles/src/picture.rs` draws one sheet for each material, where small things (leather, rubber, signs)
lie in bands of one sheet, and `shape.rs` lays them on the meshes. `real_props/src/figure/dress.rs` puts all stuffs of figures into one picture, and
gives each triangle its place in it, so a figure has as many draw calls as without. All sheets are equally light (`LIGHT`), and materials or corners
make up for it, so chosen colors stay. The surface picture holds ambient occlusion in red, roughness in green and metalness in blue, which the numbers of
the material are multiplied with. Only decks have a height map: in a sheet of several stuffs, depth would pull the neighbor into view. Browsers draw them half as large.

Models: `real_engine::model` reads a glTF file without knowing scenes.
`real_runtime::add_model` turns it into the prefab "models/x.glb" and assets named
"models/x.glb#part", so scenes, scripts and the editor need no code of their own
for models.

Animation: a clip moves nodes by name, so it fits every model with the same names.
Bones are ordinary entities. `Rest` keeps where a part was before it was moved.
A mesh with a `Skin` finds its bones by name (`render/skin.rs`), and stays in the
model's space, so picking, bounds and colliders work without knowing bones. All bone
matrices of a frame are in one texture, because WebGL2 has no storage buffers.

The renderer is the folder `render/gpu`. `frame.rs` draws one picture from start to end and reads like a list of steps.
`collect` turns the scene into lists of draws for every camera: `scene.rs` reads the world, `solid.rs` picks versions of
models and leaves out what is hidden, `shadows.rs` is for the shadow maps, `flat.rs` for everything drawn from back to
front. `programs.rs` builds shader programs ahead, `reflections.rs` draws what is mirrored, `targets.rs` has the images
that are drawn into, and `uniforms.rs` the numbers for the shaders. The files see each other through `use super::*`.

The shaders are the folder `render/shaders`, one file for each job: `surfaces` for materials, `screen` for passes over the
finished picture, `own` for what surrounds shader files of projects. `shaders/mod.rs` joins them into one text, so every
file can use what is in the others and their order does not matter. A new file has to be added there; a test looks for
files that are left out. The numbers in `frame.wgsl` and `gpu/uniforms.rs` belong together.

A 3D scene with glow or exposure is drawn into 16-bit floats that keep true light
(`store_light` in `shaders/helpers.wgsl`), and `fs_finish` makes the picture for the screen of
it. The maps for the sun's shadows lie in `render/shadow.rs`, which also decides
which of them have to be drawn anew. `render/tune.rs` makes the picture cheaper when
a game is slow.

Pipelines are built when a material first needs them (`render/pipelines.rs`).
Browsers on Windows may use the old shader compiler FXC, which copies every
function to every place that calls it and gets slow very fast. After larger
changes to a shader, run a demo with `WGPU_BACKEND=dx12` and
`WGPU_DX12_COMPILER=fxc`: it should start within a few seconds. `noise` and
`hash2` read a small picture, and what only some need goes behind an `override`
like `SHOWS_RELIEF`.

Shader files of a project (`Shader` in `render/own_shader.rs`) are small functions,
`surface` and `vertex`, that the engine puts between its own code: the engine's `shaders`,
`own/surface.wgsl`, then `own/surface_picture.wgsl` or `own/surface_depth.wgsl`, then what is made for
the values and images, and the file last. Names of the author get `own_` in front and
the engine's glue is called `glue_`, so neither can meet the other. The file is checked
when it is loaded, on every platform, so mistakes name the author's line. What only a
graphics card or browser refuses shows up when the program is built. Until a program is
known to be good it is not drawn with. Values that objects have of their own
(`ShaderValues`) become one bind group for all with the same ones, so they are still drawn
together. A lit surface with a shader file uses 16 images, which is all that WebGL2
allows for corners and pixels together: a new one in the engine's own group needs one of them back.

Shaders of three.js pages (`Shader::whole`) are whole programs instead. `three/programs.js` puts the GLSL together from the pieces in
`three/chunks.js`, `js/glsl` in `real_script` translates it in one pass, and `own/program.wgsl` with `own/program_picture.wgsl` or `own/program_depth.wgsl`
gives it light, fog, shadows and mirror images. They think as three.js does: the camera looks along -Z, and what they return is a display color.
Values travel as numbers of the material (`Material.numbers`), so a change of them builds nothing anew. Numbers of corners are `Mesh.extras`.

Updates: `real_editor::updates` is one object that the hub and the open project share. `look.rs` reads `latest.json`,
`download.rs` runs `curl` in a thread and checks the file, `install.rs` hands over to the setup, `view.rs` draws the sign
and its card. The other half is `[Code]` in `installer/real-engine.iss`: it says that it runs, waits until the editor
closed, renames programs that cannot be replaced (`real_mcp.exe` runs once for every assistant), and opens the
editor with `--updated`. If it fails, it puts the old files back and opens the old editor. `real_mcp::Update` is the note
between the two editors, and what `real_mcp` tells an assistant in the meantime. An old `real_mcp` goes on with
the new editor, so what the two say to each other at the door may only grow. Try it: `installer/test-update.ps1`.

Assistants: `real_editor::assistant` opens a "door", a TCP port on this computer
only, and writes where it is and its key to `<temp>/a-real-engine/editors`.
`real_mcp` is the MCP server an assistant starts. It finds the door of the
editor that has its project open and passes every tool call through. The tools
(all listed in `assistant/tools/list.rs`; those for prefabs, the interface, particles,
animations and blocked views in files next to it) run in the editor's own thread
between frames
(`Shell::about_to_wait`), and change the `Document` like the panels do, so undo,
autosave and the live view need nothing extra. Pictures are taken after a frame
was drawn. `real_mcp` is its own small crate because an open editor locks its
program file, and the server must stay usable while the editor is rebuilt.

Editing a prefab: `Workspace::open_prefab` (`workspace/prefab.rs`) puts the state
of the scene (document, undo, selection, camera) on the stack `opened` and makes the
prefab the `Document`, so every panel and tool works on it unchanged. A prefab inside
it is one more level. `settle` keeps everything below one first object. Saving writes
the file, gives the waiting documents the materials it needs and lets their live
objects be made anew. `Prefabs::contains` refuses circles. The recovery file holds
the scene and all open prefabs.

Letters in the world: `Text2d` (`real_ui/src/text_2d.rs`) becomes one flat sprite
for each letter that the camera sees, written anew for every picture into entities
marked `Generated`. Scenes do not save those and the editor does not list them.
Letters are painted at the size they have on the screen, so they are always sharp.

Sprites from models: a `SpriteRecipe` (`real_sprites`) is a file in the project
that games never load. `Studio` has a renderer of its own, which
`real_editor::sprites::worker` runs on a thread, so the editor never waits. The
fingerprint of recipe and model tells whether the images are up to date, and
those of the images whether somebody painted on them (`sprites/files.rs`).
The source is a model or a prefab. An object of a scene that is neither is
written as `sprites/x 3D.prefab.ron` (`sprites/source.rs`), which the recipe
follows, not the object. `real_sprites::source` loads such a prefab with all it
names and leaves out what no picture shows: new components of that kind go into
its list `LEFT_OUT`. An export leaves out what only recipes use
(`sprites/export.rs`).

Textures: a `TextureRecipe` (`real_textures`) is the file `textures/x.texture.ron`, which games never load. A kind
(`kinds/`) paints on a `Canvas` with noise that repeats, `cover.rs` lays moss or snow on it, and `looks.rs` turns it into
low poly or pixel art. `real_editor::textures::worker` draws on a thread: a small preview at once, then a sharper one.
Saving writes the images and a material (`textures/files.rs`); fingerprints tell whether somebody painted on them.

Models from parts: `real_props::recipe` turns a list of shapes with measurements
into a model and its low-poly version, with cut-outs (`cut.rs`), without hidden
faces and with darker corners. `real_editor::built` writes `models/x.glb`,
`models/x_low.glb` and the list `models/x.parts.json`, and keeps pictures to
build after in `.references`; exports contain neither of the last two. The tool
`model_build` (`assistant/building.rs`) shows the result from four sides beside
the original.

The window "New model" (`real_editor::new_model`) has three ways: what is built
in (`kinds.rs` finds it by words), a request for the assistant (`request.rs`), and
URage Now. Words, picture and name are shared and kept in `urage::Form`.

Models from URage Now: `real_editor::urage` speaks HTTP with that program, on
this computer only (`http.rs`). `work.rs` does the four steps on a thread, one
after the other, and waits while URage Now has another job. What is finished is
kept, so a failed step can be done again alone. `fake.rs` stands in for the
program in tests and pictures, so nothing is ever generated there.

Worlds: `real_editor::via` starts the program Via, reads its build folder
(`via-build-1`: `manifest.json` and NumPy files; x east, y north, z up) and
writes files into `worlds/<name>`. `program.rs` finds, installs and runs it,
`built.rs` reads, `make.rs` writes. Via is not part of the engine or of games.

The editor's views: `interface_frame.rs` puts the interface into the Scene tab. It is
laid out once a frame for the screen of the game, and its rectangles are scaled into a
frame (`Eye::overlay`). `alone.rs` gives a tab the whole window or screen: a second
`DockState` with the tabs of its panel shows instead of all panels, and `Shell` follows
`Room::Screen` with a window over the whole screen.

Exported games: `real_editor::export` copies `real_player.exe`, which lies next
to the editor, under the game's name, and writes the project's files into a
pack with the same name (`real_runtime::pack`). Games that use three.js get
`real_player_fast.exe` instead, which runs JavaScript with V8 (`export/fast.rs`).
The two are separate programs because one build has one kind of JavaScript. An installed
editor only has `real_player`. The others are files of their own in its release, packed by
`installer/pack_players.mjs`, and `export/players.rs` fetches them at the first export into
`players` beside the library's files. `players.json` next to the editor has their checksums, and
without it (built from source) the editor looks next to itself and in `dist`. On
Windows, a game for Linux becomes one `.tar.gz` (`export/archive.rs`), which keeps the program startable. Started without a folder, the
player opens `<its own name>.pack` next to itself. Nothing is compiled, so the
user needs no Rust. The format of the pack is described at the top of
`real_runtime/src/pack.rs`. Version 2 has contents and a list of files that point
to them, so what is the same is there once. Contents are compressed with deflate if
that saves a twentieth, except images, ogg, mp3 and flac, and a checksum at the end
finds damage. Packs of version 1 still open. A pack holds `project.ron` and every file
that `Project::assets` knows; hidden folders and other files stay out. A `.gltf` stays
apart from its textures and data (`parts.rs`), which are marked as parts, and
`read_pack` puts them together. An image that only models use is a part and no file
of its own, unless the editor was started with a game's own Rust (`run` instead of
`run_alone`), which could ask for it. C# cannot be loaded from memory, so
`real_script::dotnet::export` compiles the scripts into a folder `csharp` next
to the game (`Game.dll`, `RealEngine.dll` and its settings), and
`dotnet::use_compiled` makes the player take them from there instead of
compiling: the computer then needs the .NET Runtime, not the SDK. A game that
cannot start says why in a message box, because it has no console.
For browsers, `dotnet::export_web` compiles them against .NET for browsers and packs them with
the libraries that they use, which `Libraries.Needed` in `Native.cs` finds by following the references. `System.Text.Json`
is left out unless a script uses `JsonUtility`, because it is large.
`licenses.txt` is copied from next to the editor, where the installer puts it.

Several sessions may work in this folder at once:

- Do not commit, switch branches or discard changes. The main session commits.
- Change only your own crate. Ask before touching `real_engine`.
- Build and test with `-p <crate>`.
- Write notes to `memory-bank/progress-<crate>.md`, not to shared files.

Limbs and movements (`real_runtime`): `limbs.rs` bends arms and legs after the animation with `Limb` of `real_animation::ik`. `moves` turns
the velocity that a walk script sets into swimming, climbing or riding, in `FixedPost` between `PhysicsSet::Drive` and `PhysicsSet::Step`: a y that the script
changed counts as a wish, the rest is ours. A rider loses their controller, collider and body until they get off (`Riding` keeps them), and
sits on the bone "Body" of the horse, whose places are `HORSE_PLACES`. In `PostUpdate`: values for the animation, `Animate`, `PhysicsSet::Show`,
`climb::hold` and `ride::settle`, `BendLimbs`, transforms.

Stage order: `Startup`, then per frame `FixedUpdate` and `FixedPost` (zero or
more times), `PreUpdate`, `Update`, `PostUpdate`, draw. Physics writes smooth
positions in `PreUpdate`, and in `PostUpdate` (`PhysicsSet::Show`, before the transforms)
for what scripts or animations move in every frame. `GlobalTransform` is written in `PostUpdate` by
`EngineSet::Transforms`; run after that set to read it.
