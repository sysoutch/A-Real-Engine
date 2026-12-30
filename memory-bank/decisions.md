# Decisions

| Area | Choice | Reason |
| --- | --- | --- |
| Rendering | `wgpu` 30 | Vulkan, DX12, Metal and web; must match `egui-wgpu` |
| Math | `glam` 0.33 | Must match the version Rapier uses |
| Windowing | `winit` 0.30 | 0.31 is still a beta |
| Game objects | `bevy_ecs` on its own | Mature ECS without taking all of Bevy |
| Physics | `rapier2d`, `rapier3d` | One API over both, fixed timestep |
| Editor | `egui`, not Tauri | Draws in the same renderer as the game view |
| Scripting | Lua, then C# and JavaScript/TypeScript, one shared script API | Lua is small and runs everywhere; C# needs the .NET runtime, so desktop first |
| Name | "A Real Engine", chosen by the user. Crates, folders and the C# namespace stay `real_*` and `RealEngine` | Renaming them has no use for anyone |
| License | MIT, open source | Chosen by the user. Everyone may use it, also in games they sell |
| Website | arealengine.com, on the user's own Vultr server | Static files only, so any web server works. Steps in `moving.md` |
| Texts of the website, clips and release notes | No detailed amounts of anything, such as "19 weapons" or "23 maps" | Chosen by the user |
| Games on the website | Their programs are stored in `sysoutch/A-Real-Engine-Games`, which only ever has one commit. The website's server fetches them from there with each deploy and serves them. GitHub Pages is the backup | Chosen by the user. This repository does not grow with builds and uploads stay small, but games do not depend on GitHub: it allows about 100 GB a month, and browsers of visitors only contact it if the server has no copy |
| C# | .NET 10 inside the program (hostfxr), compiled with the SDK's own `csc` | No MSBuild, NuGet or network needed, and reloading takes about a second. Players will need .NET too until export brings it along (GAME-12, export) |
| Starter games | Downloaded from `games` in this repository when chosen, each file checked by its SHA-256 | Decided by the owner: a smaller installer, and no second copy in a repository of their own |
| Worlds from text | Via, installed by the user with one click, not packed with the engine | It is an alpha version, needs Python and NumPy (about 35 MB), and finished games do not need it |
| Icons | Phosphor, regular style, through `egui-phosphor` (MIT) | Chosen by the user. No emojis in the editor; new icons go through `real_editor/src/icons.rs` |
| Lua runtime | `omnilua` 0.7.6, standard Lua 5.4 in Rust | Works in the browser. `mlua` needs a C compiler for that, and any script error in `luaur` stopped the whole web page. Young, and slow at vector math, so scripts only see our own API and it can be replaced |
| JavaScript runtime | The browser itself on the web, QuickJS-NG through `rquickjs` 0.15 on computers | Small (2.3 MB of source, three crates), MIT, needs only the C compiler that Rust on Windows already links with. Boa is about 60 crates and slower, V8 makes every program 42 MB larger, but runs Bottlefield with 32 drinks about six times faster: it is there as the feature `v8` of `real_script`, and exported games that use three.js get a player built with it (`real_player_fast`). All other games keep the small one. `vendor/rquickjs-sys` is a changed copy, which Clang builds on Windows where it is installed: Microsoft's compiler has no computed gotos. `QUICKJS_WITHOUT_CLANG=1` tries it without. Without its `std` feature, which needs one more crate. For SHIP-10: it brings no bindings for Android and iOS, so those builds need its `bindgen` feature (more crates and libclang) or bindings made once and kept |
| TypeScript | An own reader in `real_script/src/js/parse.rs` takes the types out | The ready-made ones (swc, oxc) are dozens of crates. The result was equal to that of Node for all 3,500 files it accepted. Types are checked by code editors, not by the engine |
| Game UI | Own crate `real_ui`, not `egui` | Players need a look of its own, gamepads and scene files; `egui` is for tools |
| Text | `cosmic-text` 0.19, with the font from `epaint_default_fonts` | Plain Rust, so it works in the browser; handles all scripts and right-to-left text |
| Models | glTF only, a file acts as a prefab | Open format that all tools export; FBX has no good reader in plain Rust |
| Bump textures | Directions come from neighboring pixels, not stored tangents | Works on every mesh, with less memory. Slightly less exact than tangents |
| Cleaning up models | Our own code in `real_engine::clean`. Hidden means that no ray from outside reaches the drawn side of a face. The original always stays, and a clean version refers to its materials | Works in games, in the editor and for generators alike. No library needed, and no code taken from Blender add-ons, whose license (GPL) does not fit MIT |
| Things and figures | Made by the engine from a few numbers and a seed (`real_props`), colored at their corners, without pictures. Games keep them as `.glb` that `game_models` writes | Models of Hunyuan3D may not be used in the EU, the UK and South Korea. Results from own code may be given away everywhere, and change by a setting |
| New models | The window offers what is built in, then models that an assistant builds from parts, and AI models last. Assistants send lists of shapes as data (`model_build`), not scripts | Chosen by the user. Works while the editor is open, without a compiler or Blender; the list can be changed later, and no license of an AI model applies |
| Trees and bushes | Grown by the engine from a few numbers (`real_plants`), trunk and crown as two parts, no models | Chosen by the user: looks better than generated models, any number of variants without files, and fewer triangles |
| Cartoon look | A surface of its own, `Surface::Toon`, and an outline for every solid material: the far side of the mesh once more, moved out along smoothed normals | Chosen by the user to be built in. Works in WebGL, needs no picture of the edges, and costs one more draw only where it is used |
| three.js | A layer of our own with its names: math and shapes in JavaScript, and `renderer.render` hands the scene to the engine (`crates/real_script/src/js/three`) | Players can bring their pages, and Bottlefield can be tried step by step. The real three.js needs WebGL, which computers without a browser do not have, and would draw beside the engine. Shaders in GLSL, HTML and the DOM stay out |
| Scenes | RON text files | Readable and easy to diff |
| Platforms | Windows, web, Android, then Linux, macOS, iOS | Consoles need licensed SDKs |
| Web graphics | WebGPU, with WebGL2 fallback | No compute or storage buffers in core rendering, so both work |
| Blending | In sRGB on every platform | Browsers with WebGPU offer nothing else, and a game should look the same everywhere. Looked at again with HDR (REND-9) and kept, so that see-through things and sprites look as before |
| HDR picture | 16-bit floats that hold light as film would show it, going on above 1 for what is brighter than white. The last step takes that back, applies exposure to the light, and film once | Blending and smooth edges stay the same with and without HDR, and every look and sky keeps its character. The alpha of the picture says how much of a pixel is light, so sprites and plain colors do not glow like lamps |
| Shadow maps | Up to four of the same size, as layers of one 16-bit texture, reaching a ninth, a third, one and three times the shadow distance. They follow the camera in steps of a sixteenth of their width | Sharp close by, and shadows on far hills. Steps of whole pixels keep shadows from crawling, and large steps let them be kept. A map of 4096 pixels needs 128 MB for all four, so only Ultra has it |
| Shadows of still things | Kept in a second texture once something moves in front of them, and copied from there. A number made of all still things in a map tells when they have to be drawn again | Most of a scene stands still. Where nothing moves, a map is not touched at all |
| Resolution by itself | With quality on auto, 3D pictures get smaller in steps down to 60 percent before the level goes down. A larger one is tried after ten fast seconds; one that was too much waits twice as long each time | A smaller picture is seen less than missing effects. Waiting longer each time ends the back and forth. If fewer pixels do not help, the processor is slow, and the picture gets sharp again |
| When HDR is used | Only in 3D, with glow or exposure in the look, glow not off, and a graphics card that can blend and smooth such pictures. It does not go back and forth | Low quality, flat games and weak WebGL2 devices keep the cheap way. Building the shader programs for the other kind takes a browser seconds |
| Volumetrics | Ray marching in fragment shaders, on every platform | No compute shaders, so WebGL2 works with fewer steps |
| Ray tracing | Optional extra after volumetrics, never required | Experimental in `wgpu`, and not available on web or most phones |
| Tests | Short, on behavior that breaks silently | Effort goes into implementation |
| Target | Bottlefield running in this engine. A small shipped game comes first | Decided with the user on 2026-12-22. The small game forces export, crash reports and speed work that Bottlefield needs too |
| Leading platform | The browser. Every feature works there first, desktop gets extras | Bottlefield is a browser game. Ray tracing and the like stay optional |
| Next script language | JavaScript/TypeScript, before C# in the browser | Bottlefield is JavaScript and stays so. The browser runs scripts itself; desktop brings a small JavaScript engine. One script API for all languages, with generated TypeScript types |
| C# in browsers | .NET itself comes with the game, not a conversion to JavaScript | Scripts behave the same everywhere, with all of C# and its libraries. The price is a larger download, only for games with C# |
| Bottlefield | A fresh slice, not a port: the `bar` map, the cola drink with its rifle, waypoint bots | The game is 175,000 lines of plain JavaScript tied to three.js and the DOM. Data tables and ideas carry over, the structure does not. The full game is decided once the slice exists |
| First shipped game | Coin rush as a complete game: five levels, menu, settings for volume and quality, saved progress, win screen. On arealengine.com first, itch.io later | It exists, with a hero, a test bot and a C# twin, so effort goes into shipping |
| Speed target | 60 frames per second at 1080p on integrated laptop graphics with the Low preset | Low-end machines must win too |
| Quality presets | Low, Medium, High, Ultra, with an auto-tune that steps down when frames drop. Low has no mirror images, corner shade or glow, 1024 pixel shadows, a lower render resolution and low-poly variants. It keeps fog, plain shadows and the color part of looks | The same kinds of switches as Bottlefield's. The profiler decides the rest |
| Model variants | `name.glb` and `name_low.glb` are variants of each other. One component shows the right one by distance and by quality preset; the editor's replacer swaps by hand | LODs and the object replacer are the same thing |
| Generated models | One shared `assets/` library. At most 3 MB for the full version, 150 KB for the low-poly one, pictures at most 1024 pixels wide. Remeshed with QuadRemesher | Examples, hub presets and the replacer draw from one place, and the repository stays small |
| Larger things | Put together from models of single parts (door, window, trunk), never made as one | Every part gets its own texture and triangles, so it stays sharp |
| URage Now | Optional add-on. The editor's panel only shows when a server answers | The engine must be complete without it |
| HTML interfaces | The engine's own interface is the standard. On web a game may also lay an HTML page over the game and talk to scripts | Bottlefield's interface is 49,000 lines of HTML and CSS |
| Custom shaders | A small piece of shader code that plugs into the built-in lighting, before the Bottlefield slice | Liquid level, glass and bullet holes need it |
| Shader files | WGSL functions with `value` and `image` lines above them, only for the surface Lit. No bindings, no entry points, no node editor | Light, shadows, fog and quality levels stay the engine's work, and a file goes on working when those change |
| Networking | WebRTC with one player as host, as Bottlefield does it, and nothing more general. After the single-player slice | Build what the game uses |
| Export | Windows: one folder with the program, one packed file of assets, the license texts of all libraries. Web: a folder ready to upload, compressed, with the user name of the computer removed | Both were done by hand on 2026-12-22 |
| Packing | Deflate through `flate2`, each file on its own, and not for images, ogg, mp3 and flac | It was in the engine already, is plain Rust and works in browsers. Saves about a quarter in Coin rush, half in a 3D preset. Sorting the bytes of models first made them larger, and the strongest level saves almost nothing over the usual one, but costs only export time |
| Visual scripting | A language of its own next to Lua and JavaScript: files ending in `.nodes.ron`, run by an interpreter in Rust (`real_script/src/nodes`), not translated to Lua first | Wires can light up and a mistake names its node, on every platform. The same graph can still be shown and saved as Lua or JavaScript, which is one way only |
| Nodes | Come by themselves from `ScriptApi`, with sockets from the TypeScript signatures. Only events, flow, logic, maths, places, texts and lists are written by hand (`builtin.rs`) | A new script function is a node at once, in the words of its help |
| Wires | White ones for what happens next, colored ones for values. An output goes to many inputs, an input takes one. A place taken from an object and a text from anything are turned by themselves | As in Blueprints, but without nodes that only convert |
| Nodes as Markdown | Headings, bullets and formulas (`real_script/src/nodes/markdown`), read and written. All or nothing: if a line is wrong, nothing is made and every wrong line is named. Places of nodes are not in it | An AI writes bullets with far fewer mistakes than a graph with numbers and wires, also one that is not connected to the editor. Lua cannot be read back, because it can do more than nodes |
| Endless loops | A script that takes 1 000 000 steps in one frame is stopped, with the node's name | The editor and the game never hang |
| Node scripts for presets | Only "Jump and run" with one camera, in 2D and 3D. A test plays them next to those in Lua | The others need tables and modules, which would make graphs that nobody can read |
| Going public | On GitHub as `sysoutch/A-Real-Engine`. Made public on 2026-12-22, before Coin rush shipped, because the owner wanted releases built there | One launch with a playable game, the website and the code |
| Updates from within the editor | The editor downloads the setup from the releases on GitHub with `curl`, compares size and SHA-256 with `latest.json` on the website, and lets the setup replace the files. See below | The setup did all of that already. No network library, and no program of our own that patches files |
| Scripts for other engines | They do not compile. There was a layer in the namespace `UnityEngine` in 0.4.0 and 0.5.0; it was removed on 2026-12-26 | The owner does not want scripts with `UnityEngine` in them to run. Do not bring it back |
| Ground to dig in | Our own volume of densities with surface nets, in blocks | Heights alone cannot have caves or arches. Surface nets give smooth ground with few triangles and need no tables. No new library was needed |
| Compressed textures | The engine compresses images itself when a game shows them (`render/blocks`): BC7 and BC5 for computers, ASTC with EAC for phones, ETC2 for older ones. In a window the exact image shows first, and the compressed one takes its place from the background | Blocks in the exported pack would be 3 to 8 times larger than the JPEG and PNG files they come from, and every kind of card needs its own, so a download would grow a lot. Loading does not get longer this way, and no cache takes room on the disk. The price is a few seconds of work in the background after a start in a browser, and that memory falls only then. The quick encoders lose a little more than slow ones: 36 to 43 dB for colors. No crate for it was needed |
| Tilemaps | Maps are text with a sign per tile. Blocks of 64 by 64 tiles are one rectangle each, and the graphics card looks up the tiles | Good to read and compare in git. No lines between tiles at any zoom, few draw calls, and changing a tile sends one small image |
| Edges of tiles | By neighbors, best from 5 cells that are cut into quarters; also 16 or 47 cells | The least to draw for people who make their own tiles |
| Pathfinding | Our own layered grid in tiles of 32 cells, turned into rectangles with openings between them. A* over the rectangles, then the shortest line through the openings. Others are avoided with reciprocal velocities (ORCA) | No new library. A tile is worked out alone, so a door or a tunnel only costs the tiles around it, in the background. Rectangles are simpler than polygons, and the line through the openings hides that they are straight |
| Ground for each size of figure | One mesh for each radius, height, step and slope, made around where agents are and want to go | The distance to walls is already in it, so ways need no checks for width. Games have few sizes |
| Games from the side | No pathfinding for them | They need jumps worked out from the figure's strength, which is another problem |

## What protects updates, and what does not

- Only https, also where GitHub sends on to. The address is built from the version (digits and dots only) and the fixed
  name of the repository. An address in `latest.json` would be ignored.
- The file has to have the size and the SHA-256 that arealengine.com names. It is checked after the download and again right
  before it runs, and stays closed to others in between. What does not match is deleted and never runs.
- Hash and file come from two places. Who takes over only GitHub or only the website cannot make editors run a program of
  their own: a file changed on GitHub does not match, and a changed hash fits no file there. The worst is a wrong text or no
  update. `update.mjs` also stops if GitHub's own count of the hash and the workflow's file disagree.
- Nothing is downloaded or installed without a click. Finished programs know no other server: the variables `REAL_TEST_…`
  exist only in builds with debug assertions, and `installer/build.ps1` stops if it finds them.
- **Not protected:** who controls both GitHub and the website, or the computer that builds and deploys, can give out
  anything. A program that already runs as the user could change the installed files anyway. An older release cannot
  be forced on anyone, but somebody who holds back `latest.json` can hide a new one.
- **No signature.** Windows does not know the publisher and may warn about a setup downloaded with a browser. A
  signature would close the gap above if its key lay in neither place. Two ways: a code signing certificate for
  Windows (a yearly fee or a service such as Azure Trusted Signing, with a checked identity whose name is public), which also
  ends the warning; or a key pair of our own (Ed25519), free: the public half in the editor, the private half offline with
  the owner, who signs `latest.json` by hand for each release. The second needs a small library or Windows' own functions,
  and a plan for a lost key.

## Static batching happens while the game runs, not on export

- Nobody has to mark what is static, and what scripts make takes part too. A look every half a second finds what did not
  move; one group is joined per picture, which takes about a millisecond. Parts keep their components and are only not
  drawn (`Joined`), so a group can come apart in the same picture in which a part moves.
- A group is made only if it stands for at least three calls. Copies of one mesh share a call across the whole scene, and
  a large group is drawn into more shadow maps: with less, Hybrid and Coin rush had more calls than before.
- Large parts still hide what is behind them, because joined meshes have too many triangles for that.
- Leaves that sway stay out: they swing around the foot of their own plant.
- Off in the editor's world, where every object is about to be changed. `Culling::joined` turns it off for measuring.

## Conventions

- Right-handed, Y up, meters, radians. 3D cameras look down -Z.
- 2D uses the same `Transform`; Z is the draw layer.
- Gameplay that affects physics runs in the fixed-update stage.
