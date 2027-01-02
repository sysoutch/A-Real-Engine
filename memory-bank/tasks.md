# Tasks

A 2D and 3D game engine in Rust, built for our own games first and usable by
others. A feature goes in when a game needs it.

Status: `[ ]` to do, `[~]` in progress, `[x]` done and checked.
Task IDs are stable: use them in progress notes and session briefs.

## Release 0.5.0

Decided by the owner on 2026-12-25. The release waits for all of these (numbers from Taskitty):

- [x] New objects from code instead of the models of Hunyuan3D, in the presets and all games, with toppings to choose for platforms (214)
- [x] Visual scripting (185), also from Markdown by an AI (222)
- [x] Clean-up of models: inner faces, welding, fewer draw calls (220)
- [x] 2D images and pixel art of the games taken anew from the new objects (223)
- [x] "Turn into 2D" for any object of a scene, smooth or as pixel art (224)
- [x] "New model" leads from words or a picture to a model that the assistant builds from code; URage Now comes last (218, after 214)
- [x] Updates from within the editor (204)
- [x] Tilemaps (199) and pathfinding (200)
- [x] The six games back on the website (locally), new pictures and clips (221), all tests, release notes, installer

After it, a small 0.5.1 tries the first real update.

## Order of work

Decided on 2026-12-22, see `decisions.md`. Each block is needed by the next.

1. **Speed**: frame profiler (SHIP-3), stress scene (DEMO-3), culling (REND-11),
   model variants for LODs and the object replacer (ASSET-13), static objects,
   quality presets with auto-tune (REND-17). The rest of REND-24 comes later.
2. **Export**: one click for web and Windows (SHIP-1, SHIP-2).
3. **Coin rush shipped** as a complete game (SHIP-9), website online (SHIP-13),
   code public (SHIP-14).
4. **JavaScript and TypeScript scripts** (GAME-13), done.
5. **Custom shaders** (REND-15), done.
6. **Bottlefield slice** (DEMO-4).
7. **Networking** in Bottlefield's shape: done, see `networking.md`. Relays and "Relay only" are there (420). Left are our own lobby and a try over the internet.

After that, when a game needs it: impostors and baked light (REND-24), phones.

## 1. Core

- [x] CORE-1 Workspace, build profiles, compatible dependency versions
- [x] CORE-2 App builder with startup, fixed-update, update and render stages
- [~] CORE-3 Window, resize, minimize, fullscreen, clean exit
- [x] CORE-4 Time: delta, fixed timestep, pause, time scale
- [~] CORE-5 Input: keyboard, mouse, gamepad, named actions
- [x] CORE-6 Transform hierarchy with parent/child propagation
- [ ] CORE-7 Asset store: typed handles, loading, missing-asset fallback
- [ ] CORE-8 Asset hot reload
- [ ] CORE-9 Logging and readable error reports
- [x] CORE-10 Touch input and on-screen controls
- [ ] CORE-11 Suspend and resume, needed on mobile
- [x] CORE-12 Several fingers at once, so that buttons on the screen can be held together, and looking around with a finger

## 2. Renderer

- [x] REND-1 Device setup, surface handling, lost-device recovery
- [x] REND-2 Perspective and orthographic cameras, draw order
- [x] REND-3 Batched sprites: atlas regions, tint, flip, layers
- [x] REND-4 Meshes: built-in shapes, instancing, depth
- [x] REND-5 PBR materials: base color, metallic, roughness, normal, emissive
- [~] REND-6 Directional, point and spot lights
- [x] REND-7 Directional shadow maps, then cascades
- [x] REND-8 glTF import: meshes, materials, textures, node hierarchy
- [x] REND-9 HDR, tone mapping, bloom, anti-aliasing
- [~] REND-10 Skybox and image-based lighting (skies, clouds, panorama pictures with light from them; HDR pictures and blurred mirror images are missing)
- [x] REND-52 Time of the day, seasons and weather (`DayCycle`), new 3D scenes start with the time of the user
- [x] REND-11 Frustum culling and transparent sorting
- [x] REND-12 Tilemaps: layers, edges by neighbors, tiles that move, lamps and shadows, one-way planks, scripts that break walls, see `docs/2d.md` (Taskitty 199)
- [x] REND-13 2D lights and shadows: lamps, sun and surroundings, soft shadows, normal maps, in stylized and pixel art
- [ ] REND-14 Debug lines and shapes
- [x] REND-15 Custom shaders and materials: shader files of the project, see `docs/shaders.md`
- [x] REND-40 Ground made of volume, to dig in, see `docs/terrain.md`
- [x] REND-41 Rock that melts, see `docs/melting.md` (Taskitty 162). The gun that does it is in the asset library since 27 December 2026 (296)
  - [ ] REND-42 Melting, what is missing: holes in saved games, colliders of falling things that follow their holes, large loose pieces that fall, weapons that dig in ground made of volume
- [x] REND-41 Trees and bushes made by the engine, and a toon look
- [x] REND-16 Render to image, used for automated visual checks
- [x] REND-17 Quality levels Low, Medium, High, Ultra with auto-tune (anti-aliasing is the same on all levels so far)

- [x] REND-43 Cameras that draw into an image (`PictureCamera`), layers and drawing order: in the engine, for three.js scripts, in scene files (`CameraPicture`, `Layers`, `DrawOrder`, `OwnLight`), scripts, the editor and its tools
- [ ] REND-18 Camera viewports for split screen
- [x] REND-20 Ambient occlusion from scene depth, with strength and reach settings
- [x] REND-21 Blur for ambient occlusion, so it can reach further without grain
- [x] REND-22 Screen space reflections on smooth surfaces, puddles and water
- [~] REND-24 Speed for big scenes. Done: many copies in one draw, frustum culling, pieces of large meshes, occlusion culling, one low-poly step by distance, quality levels with auto-tune, mipmaps, programs built ahead. Simpler versions by distance, made by the engine. Missing, most useful first:
  - [x] REND-25 Shadows: near and far maps (cascades), and keep the shadows of things that stand still instead of drawing them every frame
  - [x] REND-26 Lower resolution of the 3D picture by itself when a frame takes too long, before other things get worse
  - [x] REND-27 Grass and bushes thin out with distance instead of ending
  - [x] REND-28 Simpler versions of every model from afar, made by the engine while the game runs (`steps.rs`). Edges between colors and seams of textures stay. Impostors are not needed for now: the coarsest step is about as cheap
  - [x] REND-29 Texture sizes by quality, changed while the game runs
  - [x] REND-31 Settings for each part of the picture, antialiasing among them
  - [x] REND-30 Compressed textures (BC on desktop, ASTC and ETC on phones): a quarter of the memory
  - [x] REND-31 Smaller meshes: 16 bit indices, packed normals, order that suits the graphics card's cache (`render/packed.rs`)
  - [x] REND-32 Things that stand still joined into one mesh, while the game runs (static batching, `render/joined.rs`, Taskitty 120)
  - [x] REND-33 Light that bounces off things that stand still (`BouncedLight`, `render/bounce`): a grid that things that move are lit by too (Taskitty 289)
  - [x] REND-44 Light in the air: beams of the sun and of lamps (`air_light`, Taskitty 289)
  - [x] REND-45 A camera like a real one: lens blur, eyes that adapt, light through thin things (Taskitty 289)
  - [ ] REND-46 Smoothing over time, sharper mirror images of rough things, skin and hair (Taskitty 120)
  - [x] REND-47 The renderer and the shaders in folders, one file for each job (Taskitty 295)
- [x] REND-48 The Melt Gun is a system of the asset library, not part of the engine (Taskitty 296)
- [x] REND-49 Games with their own shaders run with WebGL again: at most 16 textures in one program, and the renderer counts them (Taskitty 301)
- [x] REND-50 The clean-up of models as its own crate, `real_clean` (Taskitty 297)
- [x] REND-51 Smaller games for browsers: built for size where speed does not matter (Taskitty 298)
- [x] REND-53 Players choose the graphics library, and scripts can start a game again (Taskitty 412)
- [x] REND-54 Draw on a thread of its own while the next step of the game is worked out (Taskitty 413)
  - [x] REND-34 Many lamps: 256 in one picture instead of 8, sorted into slices of the space around the camera
  - [x] REND-35 Large scenes: measured (Taskitty 121). Culling on the graphics card is not worth it, the processor's share was made smaller instead
  - [x] REND-37 A quick first start with WebGL: smaller programs for the ground and the water (Taskitty 154)
  - [x] REND-38 2D lights that keep their result while nothing moves (Taskitty 152)
  - [x] REND-39 Cheaper programs for Low, for weak computers (Taskitty 161)
  - [x] REND-55 Fur on materials, drawn in layers (Taskitty 429)
  - [x] REND-56 Hair of figures in four looks, beards, and light along strands (Taskitty 430, 431)
  - [x] REND-36 Load models and images in the background while the game runs
- [x] REND-23 Mirror images of what is off screen, from a small picture of the surroundings
- [x] Mirror images of flat things and water from a camera behind them (`mirror.rs`, Taskitty 254)
- [x] REND-19 Texture mipmaps

### Volumetrics

- [x] VOL-1 Scene depth readable by later passes, on WebGL2 too
- [ ] VOL-2 Volumetric sunlight: shafts through gaps, using the shadow map
- [ ] VOL-3 Volumetric fog: height falloff, drifting noise, local fog areas
- [ ] VOL-4 Volumetric light from point and spot lights
- [ ] VOL-5 Volumetric smoke: lit, self-shadowed smoke volumes
- [ ] VOL-6 Half-resolution mode and lower step counts for web and phones

### Ray tracing (optional, desktop graphics cards that support it)

- [ ] RT-1 Detect support, build acceleration structures from the scene
- [ ] RT-2 Ray-traced shadows
- [ ] RT-3 Ray-traced reflections
- [ ] RT-4 Ray-traced ambient light, with noise removal
- [ ] RT-5 Setting to switch it, falling back to normal rendering

### Built-in shader assets

- [x] ASSET-1 Water: waves, fresnel, sun glints, foam
- [x] ASSET-2 Snow and ice: slope blend, sparkle, cracks
- [x] ASSET-3 Stylized grass: wind, color variation
- [x] ASSET-4 Water shoreline foam and refraction from scene depth
- [x] ASSET-5 Grass: color from the ground picture, hue variation, bending around a `Presence`
- [x] ASSET-6 Snow trails: footprints, path, skis, treads, with refill
- [x] ASSET-7 Water: light pattern on the ground below, rings around a `Presence`
- [x] ASSET-8 Underwater look: haze, sway, light beams, surface seen from below
- [x] ASSET-9 Ground: turf and earth detail drawn on a color picture
- [~] ASSET-10 Trees, rocks and props for the landscape example (pine and barrel done, each with a low-poly version; boulder and leafy tree missing)
- [x] ASSET-15 URage Now inside the editor: pictures, models, low-poly versions and sprites, for users and LLMs
- [x] ASSET-21 Models made with URage Now, each remeshed and with a low-poly version: crate, chest, drum, domino, torch, coin, chaser and its face, both blocks, jetty, rock, leafy trees, hero, figure, kart, bush, ice block (pine and barrel before). `games/tools/fit.py` brings them to their places and gives hero and figure bones and animations. Still made in code on purpose: shore, beach, wall, flowers
- [x] ASSET-14 2D sprites and sprite animations rendered from 3D models, smooth and in pixel art, with normal maps. In the editor it is a recipe saved in the project (`sprites/x.sprite.ron`): change the model or a value, and the pictures are made again, with a button or by itself. Works without ComfyUI (crate `real_sprites`)
- [x] ASSET-16 Any object into 2D: "Turn into 2D…" for objects, prefabs and models, smooth and as pixel art, to 1, 4 or 8 sides, with ready-made and own palettes and mixed colors, put in the place of the object if wanted, `play_toward` for scripts, `sprite_set` for assistants
- [x] ASSET-23 Texture generator: ground, walls and floors in four looks, with covers, normal, surface and height maps and a material. Window in the editor, tools `texture_get` and `texture_set` (Taskitty 290)
- [x] EDIT-21 Real terms in the Inspector and the guides, such as Volumetric light, Depth of field and Normal map, each with a short explanation (Taskitty 292)
- [x] EDIT-22 Tooltips, objects and events for the fields of scripts in the Inspector, in all languages (Taskitty 293)
- [x] ASSET-24 Surfaces for vehicles and figures: color, normal, ambient occlusion, roughness, metalness, and heights for decks, all drawn in code (Taskitty 426)
- [x] ASSET-11 Grass in the scene depth, so it gets corner shade and shore foam too
- [x] ASSET-12 Water mirrors the scene and bends what lies below it
- [x] ASSET-15 Two styles for whole games, stylized and low poly, changed while playing
- [x] ASSET-16 Edges of paths, solid and painted: stones, cobblestones, grass, dirt, snow, ice
- [x] ASSET-17 Roads of any material with any edge, path tiles, railway tracks
- [x] ASSET-18 Soft edges: things blend into each other where they touch
- [x] ASSET-19 Relief: ground and height textures look deep close up
- [x] ASSET-20 No dots between blades of grass (they came from mirror images, not from corner shade)
- [x] ASSET-22 Worlds from text with Via: File > Worlds, tool `world_build`, `docs/worlds.md`
- [x] ASSET-13 Model variants: low-poly versions by distance and quality, and the object replacer in the editor

## 3. Physics

- [x] PHYS-1 Shared body and collider components for 2D and 3D
- [x] PHYS-2 Fixed stepping with render interpolation
- [x] PHYS-3 Collision and trigger events, collision layers
- [x] PHYS-4 Raycasts, shape casts, overlap queries
- [x] PHYS-5 Joints
- [x] PHYS-6 Character controllers
- [x] PHYS-7 Mesh and convex colliders
- [ ] PHYS-8 Collider debug drawing
- [x] PHYS-11 Airplanes that fly: lift, drag, stalls, flaps, three wheels, in 3D and in 2D from the side
- [x] PHYS-10 Cars that drive: springs, grip, drifts, jumps, tire marks, in 3D and in 2D from above
- [x] PHYS-9 Characters and things ride on moving platforms, in 2D and 3D

## 4. Particles

- [x] PART-1 One emitter component for 2D and 3D: rate, bursts, lifetime
- [x] PART-2 Shapes: point, circle, sphere, box, cone
- [x] PART-3 Color, size, velocity and rotation over lifetime
- [x] PART-4 Gravity, drag, local or world space
- [x] PART-5 Batched billboards, alpha and additive blending
- [x] PART-6 Textures and flipbook animation
- [x] PART-8 Drawn pictures, tints, soft edges, scene light and twelve effects
- [ ] PART-7 GPU simulation for very large counts, CPU fallback on WebGL2

## 5. Audio

- [x] AUD-1 Sound effects and streamed music
- [x] AUD-2 Volume groups, pitch, looping, fades
- [x] AUD-3 Positional audio for 2D and 3D
- [x] AUD-4 Keep running when there is no audio device
- [x] AUD-5 Streamed music in browsers, and volumes that the page around a game can set

## 6. Scenes

- [x] SCEN-1 Component registry for saving and inspecting
- [x] SCEN-2 Save and load scenes as RON
- [x] SCEN-3 Prefabs with overrides
- [x] SCEN-4 Scene switching and additive loading
- [x] SCEN-5 Versioned files with migration
- [x] SCEN-6 Player save data

## 7. Demos

- [x] DEMO-1 2D platformer: tiles, jumping, pickups, particles, sound
- [x] DEMO-2 3D scene: walk around, knock over objects, shadows, particles
- [~] DEMO-3 Stress scene for sprites, bodies and particles (models done: `cargo run --release -p real_engine --example stress`)
- [x] DEMO-6 Car maker and Ship maker: cars and ships from sliders, two demos. On the website together with Meltdown and Gem digger
- [x] DEMO-7 Car maker and Ship maker: the player drives and sails, or watches the round. On the website after the next build of the games
- [x] DEMO-5 Glyph Mine: a small 2D game made of letters only, also its menus and effects, three levels (`games/glyph_mine`). In `website/play` and on the first page, online with the next deploy
- [x] DEMO-9 Hybrid: one course in every look, and every coin shows the next (`games/hybrid`)
- [~] DEMO-4 Bottlefield slice: list what the engine lacks for it, then one map and one drink, single player. The game stays in JavaScript, so this needs GAME-13

**Milestone 1 is done when DEMO-1 and DEMO-2 are playable.**

## 8. Editor

- [x] EDIT-1 Shell: docked panels, project open and create
- [x] EDIT-2 Live scene view with 2D and 3D navigation
- [x] EDIT-3 Hierarchy: create, rename, reparent, duplicate, delete
- [x] EDIT-4 Inspector generated from the component registry
- [x] EDIT-5 Picking and move, rotate, scale gizmos with snapping
- [x] EDIT-6 Undo and redo for every edit
- [x] EDIT-7 Play, pause, step, and restore on stop
- [x] EDIT-8 Asset browser with import and drag into scene
- [x] EDIT-13 Hub before the editor, with presets for kind, platform, game type, camera and angle
- [x] Presets in JavaScript, TypeScript and C# too (Taskitty 243). Next: a start in Rust (244)
- [x] Presets with worlds of their own in 2D and 3D, pictures of 2D presets from 3D models (Taskitty 252)
- [ ] EDIT-9 Console and profiler panels (console done, profiler missing)
- [x] EDIT-25 A click on a message in the Console selects its object and shows it in the Hierarchy
- [x] EDIT-26 Geometry nodes: models built by a graph that stays editable (Taskitty 345, design in `geometry-nodes.md`). The core `real_geometry` and the component `GeometryNodes` for scenes with its fields in the Inspector, the points of curves in the scene, the tools for assistants and the tab to connect them with the mouse are done, also values from scripts, models to start from in the library, "Save as model", a version with fewer sides for the low-poly look and a guide
- [~] EDIT-10 Tilemap, particle and animation editors (tilemaps done)
- [x] EDIT-11 Autosave and crash recovery
- [x] EDIT-14 Modern look: neutral dark colors, large solid colored icons, folders
  and thumbnails for assets, floating tools in the scene, a status bar
- [x] EDIT-15 New versions from within the editor: found, downloaded, checked and installed with two clicks (Windows installer only;
  elsewhere a link to the release)
- [ ] EDIT-16 Sign the installer and `latest.json`, so that a taken over website or GitHub account cannot send out programs (see `decisions.md`)
- [x] EDIT-17 Hub and editor rest while nothing happens; new projects start with a frame limit and automatic quality
- [x] EDIT-18 A card with the logo while the editor starts, and a loading screen while a project opens
- [x] EDIT-19 Objects that start switched off: an eye in the hierarchy, the component `Off`
- [x] EDIT-20 Game type Hybrid: every look and every camera in one project, changed while playing
- [x] EDIT-23 The interface of a game shows in the Scene tab, and can be selected and moved there
- [x] EDIT-24 Every tab can fill the window (Shift+F11, double-click) and the screen (F11), and a View menu
- [x] SHIP-27 Games with three.js are exported with V8 (`real_player_fast`), with a choice for all others
- [x] EDIT-12 A real icon set (Phosphor) in the whole editor instead of emojis

## 8b. Assistants (LLM first)

The engine is made to be used with an assistant such as Claude, which works in
the open editor while the user watches. Every new feature of the editor gets a
tool.

- [x] AI-1 MCP server `real_mcp` and a door in the editor, on this computer only
- [x] AI-2 Tools for projects, scenes, objects, components, materials, the environment, the view, pictures, play, keys and the console
- [x] AI-3 The skill `real-engine`, and `.mcp.json`, `AGENTS.md` and `CLAUDE.md` in every new project
- [x] AI-4 Guide `docs/assistant.md`, and the tool list written from the code
- [x] AI-5 Clicks in the running game: on interface parts by their text, or at a point (`game_click`)
- [x] AI-6 Tools for prefabs, animations, particles and the interface layout
- [~] AI-7 Build and export through tools (`project_export` for Windows and the web done)
- [x] AI-8 URage Now through tools: pictures, models, low-poly versions (with ASSET-15)
- [x] AI-9 Draw at full speed while an assistant works and the window is behind others
- [ ] AI-10 Checked with assistants other than Claude Code
- [x] AI-11 `view_look` says when something stands between the camera and what it looks at, and from where the view is free
- [x] AI-12 Change a prefab's own file, by hand and through tools (`prefab_open`, `prefab_close`); every copy follows
- [x] AI-13 Stop an animation at a chosen moment for a picture (`at` of `animation_play`)
- [x] AI-14 "Set up for this project" renews what is there and finds the engine on any computer (`--set-up`, `engine.txt`)
- [ ] AI-15 Tools that wait for pictures of sprites do not hold up the editor (`sprite_make`, `sprite_set`, `scene_fake_3d`)

## 9. Gameplay

- [x] GAME-1 Lua scripts attached to entities
- [x] GAME-2 Script hot reload, with errors shown instead of crashing
- [x] GAME-3 Script API: input, transforms, physics, audio, spawning
- [x] GAME-4 Sprite animation
- [x] GAME-5 Skeletal animation with blending
- [x] GAME-6 Animation state machines
- [x] GAME-7 Tweens and timers
- [ ] GAME-15 More animation: shape keys, movement taken from the animation
- [x] GAME-16 Hands and feet that reach (IK): feet on steps and slopes, hands that hold on, heads that look
- [x] GAME-17 Swimming, climbing, and riding a horse made from numbers
- [x] GAME-8 Game UI: text, images, buttons, anchors, gamepad focus
- [x] GAME-16 The same icon set for the interfaces of games
- [x] GAME-17 Letters in the world: `Text2d`, with a color for each letter, pictures made of letters, light and shadows. `UiText` has the colors too, and the engine brings a monospace font
- [x] GAME-14 Ready-made interface parts (29) with six themes, text fields, scrolling and fades
- [x] GAME-16 Visual scripting: scripts made by connecting nodes, like Blueprints in Unreal (`docs/visual-scripting.md`; Taskitty 185), also written by an AI as Markdown (Taskitty 222)
- [x] GAME-9 Navigation and pathfinding (`real_nav`, `docs/walking.md`; Taskitty 200)
- [x] GAME-10 C# scripts on desktop, same script API as Lua
- [x] GAME-11 C# hot reload
- [x] GAME-21 C# scripts written for Unity work as they are: removed again on 2026-12-26, not wanted (Taskitty 272)
- [ ] GAME-12 C# on web and mobile
- [x] GAME-13 JavaScript and TypeScript scripts, same script API, on computers (QuickJS) and in browsers
- [x] GAME-22 Scripts written for three.js run in the engine (`docs/threejs.md`, `games/three_js`)
- [x] GAME-23 three.js: canvases with everything they can do, pictures drawn into textures, skies of six images, turned textures, `depthTest: false`, `renderOrder`, more cameras on top (Taskitty 188)
- [x] GAME-24 three.js: clipping planes, `setViewport` and `setScissor`, `polygonOffset`, `alphaMap`, slanted near planes (Taskitty 192)
- [ ] GAME-25 three.js, what is left for Bottlefield: `depthTexture`, shaders for points, sharp mirror images of baked surroundings, HTML
- [x] GAME-28 A start screen for exported games, "Made with A Real Engine", which developers change or remove (Taskitty 305)
- [x] GAME-29 Input by actions instead of keys: the whole plan is in `memory-bank/input-actions.md` (Taskitty 306)
- [x] GAME-26 three.js: own shaders (`ShaderMaterial`, `onBeforeCompile`), translated from GLSL (Taskitty 257)
- [x] GAME-19 Footprints and dust that fit the ground (`Footsteps`)
- [x] GAME-30 three.js: pages make their own sound with `AudioContext` (Taskitty 324)
- [x] GAME-37 three.js: shaders of a page move and read every image of a material in its own place (Taskitty 416)
- [x] GAME-31 Fake 3D: objects shown by pictures from many sides and heights, moved by their depth (Taskitty 323)
- [x] GAME-32 A whole scene into fake 3D with one button (Taskitty 325)
- [x] GAME-34 True depth for every pixel of fake 3D sprites (Taskitty 333)
- [x] GAME-35 Fake 3D: smooth pictures are compressed on the graphics card (Taskitty 331)
- [x] GAME-36 In a 3D project every sprite turns to the camera, and with 4 or 8 sides shows the one that is seen (Taskitty 334)
- [ ] GAME-33 Fake 3D: a race with sprite cars (328, done), a background taken with its
  depth for a fixed camera (332), and how fast many of them are (329)
- [x] GAME-20 Paths and roads as one object (`Pathway`, crate `real_paths`)
- [x] GAME-27 ASCII for any game, in every style (`style.set_ascii(true)`)
- [x] GAME-18 Vehicles made from code: cars first, then a pirate ship, with settings and a seed, without ComfyUI

## 10. Shipping

- [x] SHIP-1 One-click Windows build with packed assets (File → "Export…", tool `project_export`; the pack is compressed; open: the game's own icon)
- [x] SHIP-2 Web build with one click: a page, the engine and the pack (File → "Export…", For browsers). WebGPU, with WebGL2 fallback. C# scripts bring .NET along (Taskitty 245). Open: a faster first start of 3D games with WebGL2
- [~] SHIP-3 Frame profiler and performance budgets (`FrameStats` and `Renderer::time_frames` done; no panel in the editor, no time per pass on the graphics card)
- [x] SHIP-16 Windows installer of the engine itself, built locally (`installer\build.ps1`, Inno Setup)
- [x] SHIP-18 The editor tells when a newer version is on the website
- [x] SHIP-32 Games for Linux from the editor on Windows, as one packed file (Taskitty 443)
- [x] SHIP-31 Players for browsers, fast JavaScript and other systems are downloaded at the first export, not in the setup (Taskitty 442)
- [ ] SHIP-17 Sign the installer and the programs, so Windows does not warn
- [x] SHIP-4 Crash reports written to disk (`starting.rs`: `%LOCALAPPDATA%\A Real Engine\reports`), and a message when a program cannot start
- [ ] SHIP-5 Checks on NVIDIA, AMD and Intel GPUs
- [ ] SHIP-6 Getting-started guide, API docs, examples
- [x] SHIP-7 Project templates for 2D and 3D (the presets of the hub)
- [x] SHIP-7c Finished games to start from, as copies (Taskitty 327)
- [x] SHIP-7d Finished games and Realistic room are downloaded from this repository when chosen, not in the installer (Taskitty 267)
- [x] SHIP-7b Presets that look good: island, water, plants, stone, a figure, clear pickups and targets, shaded 2D
- [ ] SHIP-8 Automated builds and tests
- [x] SHIP-9 Ship one complete small game: Coin rush with five levels, menus, settings and saved progress (online with the next deploy)
- [ ] SHIP-10 Android build
- [x] SHIP-11 Linux build: from source, and as a package in each release from 0.6.0 on (`installer/linux.sh`). It does not update itself: the editor says how
- [ ] SHIP-12 macOS and iOS builds (need a Mac)
- [x] SHIP-13 Website online at arealengine.com
- [x] SHIP-13b The first page shows working with an assistant: a request, the steps, a real picture of the editor
- [x] SHIP-15 At launch: let search engines and assistants in (takes effect with the next `deploy.ps1 -Setup`)
- [x] SHIP-14 Code public (done: github.com/sysoutch/A-Real-Engine), with the license texts of all libraries in finished games (the installer, and exported games get the installer's `licenses.txt`)
- [x] SHIP-20 Website games: counters, quality and view choices, touch controls for phones
- [x] SHIP-19 GitHub Action that builds the installer and makes a release
- [ ] SHIP-21 3D games start on phones whose driver refuses a large shader: smaller stand-ins
  (built and tested in Firefox and Chrome; the landscape runs on a real phone, open: Coin rush there)
- [x] SHIP-22 2D games are sharp on phones
- [x] SHIP-26 The games of the website are stored in a repository of their own, and the server fetches them from there
- [x] SHIP-25 Website made of things from the games: edges, wooden buttons, slabs and paper; the game in the opening picture plays at once
- [x] SHIP-24 New look of the website: slides with a slow camera at the top, sections as sheets, cards, things that come in while scrolling, light and dust in the background
- [x] SHIP-29 Version and publisher of a project, which Windows shows for the exported program
- [x] SHIP-30 The start screen shows the logo of the engine in gold, in 3D, in pixel art or in ASCII (Taskitty 377)
- [x] SHIP-28 Full screen for every exported game: F11 and Alt+Enter, `display.set_full_screen` in all languages, settings for both
- [x] SHIP-23 Full screen on phones, without the address bar: website games and exported games (`full_screen_on_phones`)

**Production ready means SHIP-5 and SHIP-9 are done, not just the code.**

## 11. Asset library (after 0.5.0)

The plan is in `asset-library.md`.

- [x] LIB-1 Check the licenses of our models, images and sounds, list the first entries
- [x] LIB-2 Format of an entry, checker and builder, ten entries
- [x] LIB-3 Library tab in the editor: search, add with everything that belongs to it, undo
- [x] LIB-4 Tools for assistants, credits in exports
- [x] LIB-5 About 60 entries
- [x] LIB-6 Website of the library, guide
- [x] LIB-7 Repository, server and address (the owner still has to deploy and run `assets_setup.ps1`)
- [x] LIB-9 A shelf for complete systems, with the Melt Gun as the first one
- [x] LIB-12 "Open in A Real Engine" on the page of the library (shows with the next release)
- [x] LIB-11 One shelf for models, with things, nature, figures and vehicles as its parts
- [x] LIB-13 Inventory as a system (Taskitty 315): made, tested and looked at. In the library since 0.7.0
- [ ] LIB-10 More systems, each one tried in the presets: ask the owner which come next
- [ ] LIB-8 Entries by others through pull requests

## Later, if a game needs it

- Clean-up, "Rebuild": a new closed skin around a model whose own faces cannot be saved, through a grid of
  small cells. The volume of the ground (`real_terrain`) has coarse cells and cannot be filled from a mesh yet.
- Rims of cars made from code are wound inside out (`Kit::turned` in `real_vehicles/src/car.rs`, `wheel_at`), so
  their flange was never drawn. Turning them around changes how every car looks: decide with pictures.

Networking, global illumination, VR,
plugin marketplace.
