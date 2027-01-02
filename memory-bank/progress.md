# Progress

Newest first. Task IDs refer to `tasks.md`. Feature crates keep their own
`progress-<crate>.md`.

## 2027-01-02: Games for Linux from the editor on Windows

- The editor on Windows exports for Linux too (Taskitty 443, SHIP-32). It writes one file, `My game.tar.gz` (`export/archive.rs`), because folders of Windows cannot keep that a file is a program. On Linux it stays a folder. The player is downloaded like the others.
- GitHub packs the players for Linux in the same job as the others, so the setup for Windows waits for the programs for Linux now. If those fail, the release comes without them, and the editor says that the player is missing.
- `licenses.txt` of both editors has the licenses of both systems, because each exports for the other.
- Windows and Linux have their own logos in the window of the export.
- Checked: Coin rush with C# scripts, exported on Windows, unpacked and started in WSL with a player from an earlier build: the menu shows, with the scene behind it. The packing for both systems. Not checked: a real Linux desktop with a graphics card, sound there, fast JavaScript on Linux from a game exported on Windows, and GitHub's changed build, which runs with the next push.

## 2027-01-02: The setup is much smaller

- The players for browsers and with fast JavaScript are no longer in the setup, and the package for Linux leaves out the one for Windows too (Taskitty 442, SHIP-31). The editor downloads each at the first export that needs it (`export/players.rs`), shows how far it is, and keeps it until a newer version brings another. The window of the export shows the size beforehand. Without internet, the file from the release can be put next to the editor.
- `installer/pack_players.mjs` packs them as files of their own for a release, and writes `players.json` with their checksums, which goes next to the editor. GitHub packs them once, in the job "Players to download", so that both editors know the same ones.
- The setup of 0.7.0 packed this way has 49 MB and not 86. It removes the players that older versions installed.
- The next release is the first with these files: say it in its notes. An editor from a build between releases names files that no release has, and cannot download them.
- GitHub's first build of it failed: a helper for pictures only existed in builds for tests. `cargo check --release` belongs to the checks before a push now.
- Checked: exports for browsers and with three.js by an editor with an empty folder for downloads, a second time without the file, and without a connection to it; a download from a release on GitHub, which sends on to another server; the setup over an older one, and its removal; the packing for Linux in WSL with small files in place of the programs. Not checked: GitHub's changed build, which runs with the next push, and the whole way with a real release.

## 2027-01-02: Rust 1.101.0, and a smaller package for Linux

- Built with Rust 1.101.0 now, as on GitHub. Its warnings and the new hints of Clippy are fixed (Taskitty 440): mostly `chunks_exact` with a fixed size, which is `as_chunks` now. So older versions than 1.88 no longer build the engine.
- The package for Linux is a `.tar.xz` and no longer a `.tar.gz`: the editor and the players contain the same engine, which is now stored once. The players in it no longer bring the names of their functions (Taskitty 441). The same kind of files took 120 MB before and 61 MB now.
- The website's download button takes both kinds, and `latest.json` holds the name of the file.
- Checked: the packing script in WSL with small files in place of the programs. Not checked: the real package, which only GitHub builds.

## 2027-01-02: Version 0.7.0 is released

- Released on GitHub from the tag `v0.7.0`, with the installer and the package for Linux of the run that had tested the same commit (Taskitty 439). The website's changelog and what editors read about new versions name it.
- All browser games and the player rebuilt with it and played in Chrome with WebGPU and WebGL.
- The library has the inventory and models of geometry nodes, which only editors from 0.7.0 on offer (Taskitty 387).
- Not checked: the installer of 0.7.0 on a computer, the update from 0.6.0 within the editor, real phones.

## 2027-01-02: Films take a seventh of the time

- Films go straight to ffmpeg (`render/film.rs`, `Film`) instead of a file for each picture, and the website's scripts make their clips from that one file, in which nothing is lost (Taskitty 438).
- `Renderer::for_pictures()` is for programs that take pictures. Unlike a game, it builds no shader programs ahead for what is not shown: that happened one for each picture, and each picture waited for it. `capture_next` lets what mirrors show follow from picture to picture instead of drawing all sides each time.
- The scripts of the website build everything without naming crates, so the engine is no longer built anew between them.
- The pictures of the guide "projects", with the kart and the flight, took 10:55 minutes before and 1:33 now.
- Pictures and clips of the website with cars, figures and the editor are new (Taskitty 428). Sprites in the guide about 2D were too dark in them, because sprites of 3D projects stand in the light of the scene since 28 December, and that scene had none.

## 2027-01-01: What GitHub's checks found

- Ground looked slightly different from program to program with FXC, the older compiler of Direct3D, which computers without Vulkan use. The code for the surroundings that pages for three.js mirror was in the programs of ground, which never needs it, and FXC then worked out other parts differently. `MIRRORS_PICTURE` leaves it out for ground, terrain and snow.
- The editor for Linux contained the path of the folder it was built in, from `pictures/docs.rs`, so the package was refused. It uses the folder it is started in now.
- Checked: both ground tests with FXC in Windows' software renderer, without any difference. Not checked: a real computer without Vulkan, and the package for Linux, which only GitHub builds.

## 2027-01-01: The sidebar of a new project

- Camera, default camera, angle and scripts of a preset are in the sidebar at the right of the hub, in even columns. "Create project" stays at its foot while the rest scrolls, and the picture gets lower in low windows. Narrow windows have no sidebar and keep them below the game types (Taskitty 434). Seen with `--shot <folder> hub` in five window sizes, clicked through for every game type.
- The progress page has the run `web` for all browser games.
- All browser games and the player rebuilt and played in Chrome with WebGPU and WebGL. Fur, hair in its four looks and beards seen there too. The full test run passed. Not checked: real phones, and how fast realistic hair is on weak computers.

## 2027-01-01: Pictures made anew, and keys held at the start

- The models of Coin rush, the sprites of the Platformer, of 2D presets, Hybrid and Race, and all previews of presets show the new cars, figures and hair (Taskitty 432). Race and Hybrid were played for pictures.
- `Input` only noted changes from the first `take_changes` on, so a key pressed before the first picture was never heard: in the race, the car stood until W was pressed again. The first call now gives what is held. That moves, but presses no button (Taskitty 433). Tests in `input.rs` and `real_input`.

## 2027-01-01: Hair

- Taskitty 430, `real_props/src/figure/hair.rs`. A hairstyle is a list of locks, which are lines over the head, and `Figure.hair_look` says what each becomes: Cartoon (one smooth shape that ends in a point, the usual one),
  Stylized (strips with strands on them), Realistic (thin locks with hairs in layers, the fur approach) or LowPoly (few flat sides, which the low-poly look of a game always shows). New styles: Bob, Bun, Quiff. The object "Barber".
- Hairs of fur can lie along the surface and follow its image (`Fur.strands`), and materials have `anisotropy`: light that runs across strands, after Kajiya and Kay. Both are in the Inspector and the assistant's tools.
- Below hats only what comes out shows, and goggles press the hair down. A figure saved as `.glb` has the realistic locks without their hairs, as glTF knows no fur.
- Beards (Taskitty 431, `figure/beard.rs`) are made of the same locks and come in the same looks: `Figure.beard`. They hang on the bone of the head, so a long one goes through the chest when somebody looks far down.
- Pictures of everything: the example `hair`. Checked: all styles and beards in all looks from four sides, below goggles, cap and straw hat, the Inspector in three sizes, played in the editor.

## 2027-01-01: Fur

- Taskitty 429. A material with the surface Lit can have fur (`Material.fur`, `render/fur.rs`, `shaders/surfaces/fur.wgsl`): length, density, thickness, which way it is combed, curls, tufts, wind, shade, shine and a color at the tips,
  and an image that says how long it is at each place. It is drawn in layers over the mesh (shells). Hairs grow in cells of space over the mesh at rest, so it needs no UVs, has no seams and stays in place on figures that move.
- The number of layers follows the size on the screen and the quality, mirror images get half. From afar, fewer and thicker hairs stand for many, and they melt into one color, so nothing glitters. No fur in the low-poly look,
  on see-through things and with a shader file. Hairs throw no shadow and are not in the scene depth.
- Ready-made materials `fur` and `fur curly`, settings in the Inspector, a word about it in the assistant's tools. Horses have a short coat and hairs on mane and tail. A horse saved as `.glb` has none, as glTF knows no fur.
- Checked: the example `fur` from near, afar and in every quality; the Inspector with the mouse in three sizes (`--shot <folder> fur`), played in the editor. RTX 3090 at 1600 by 900: a screen full of fur takes 2 to 4 ms more, from afar 0.2 ms.
- Not checked: a weak computer, a real phone.

## 2027-01-01: Surfaces for vehicles and figures

- Taskitty 426. Cars, planes, ships and figures had only colors at their corners and looked like plastic. Now paint has fine flakes and some dust low down, tires a tread and side walls, and there is
  brushed and cast metal, leather, fabric, riveted panels, planks, sail cloth, number plates, a mesh behind the grille and glass of lamps. Figures wear woven cloth, denim, knitwear and leather, with strands in hair, fur, and shells.
  All of it is drawn in code. Chosen colors stay as light as before, the low-poly look stays plain.
- Each surface has a color and a normal map, and a picture with ambient occlusion (red), roughness (green) and metalness (blue), as glTF has them. Metal is only where metal is, such as the mesh, bolts and rims.
  Only decks have a height map: several stuffs share the other sheets, where depth would pull a neighbor into view.
- A figure has as many draw calls as before, as all its stuffs are in one picture. Vehicles share their materials. Drawing takes about 0.1 s for figures and 0.3 s for a car, once, on all processors. Browsers draw them half as large.
- Plates in front no longer hide in the bumper. A saved figure only contains the parts of the picture it shows. `hero`, `chaser` and `chaser_face` are written anew and larger for it.
- Worktrees that share `target` can get each other's crates, as Cargo only compares times: pictures showed old code once. `touch` the `lib.rs` of the crates before building if somebody else built meanwhile.
- Checked: every kind from near, far and against the light, in motion and in both looks, beside pictures of the old ones (example `surfaces`). The maps themselves, by eye and with tests of what each channel holds. Car maker on the computer
  and in Chrome with WebGPU and WebGL. Coin rush with the new models, and climbing, swimming and riding (`moves`). The menu pictures of the editor. All tests of `real_vehicles` and `real_props`, Clippy for them and `real_runtime`.
- Not checked: a real phone, the other games in browsers, the Inspector of the editor with the mouse, the full tests of all crates.
- Still with the plain look, as they are pictures or builds of their own: the sprites of Race and of the presets, the builds for browsers, the pictures and clips of the website and the guides.

## 2027-01-01: Large scenes are faster, and the front page is in groups

- Taskitty 121. Measured with the example `stress` (trees and barrels up to the horizon, 1920 by 1080): the mirror images and the processor's preparation cost the most, not what the graphics card
  draws. So culling on the card (REND-35) would gain little there, and something else was done: the models of a world are read once for the mirror images and the picture, the flat mirror only collects what its part of the
  picture can show, what neither shows nor shades is left out at the start, and each pair of mesh and material is prepared once.
- Old and new by turns: High 86 to 90 ms before, 52 to 54 ms now. Medium 39 to 40 ms before, 30 to 31 ms now. Both programs had stopwatches in them, which are gone again.
- Checked: the tests and Clippy of `real_engine`. Pictures before and after: `stress`, the landscape and Coin rush are the same, in Quiet room 3 pixels differ a little. Not checked: browsers, a weaker computer, and the
  tests of the other crates.
- Still slow there: reading the models (about 11 ms) and choosing among them (about 6 ms per view).
- Taskitty 427. The website's front page has its features in groups with buttons (models, nature, light, 2D, movement, whole games) and all games in one place. New on it: geometry nodes, day and weather, beams of light,
  depth of field, the library, three.js, cameras, input. What only the next version has is marked `<!-- from 0.7.0 -->`, and `update.mjs` takes the mark out once that version is released.

## 2027-01-01: A page that shows how far tests and builds are

- Taskitty 425. `tools/progress/run.mjs` runs the full test run, the tests of some crates, the games in Chrome or a build for browsers step by step, and writes what it reads of their output for the page
  `target/progress/index.html`: the running step, what it does, how much is done, how long it took the last time, what went wrong, pictures of the games and earlier runs.
  `serve.mjs` shows the same page at an address, because the app's Browser pane does not let a page from the disk read files beside it.
- The browser games are built again with the new shaders. Checked with it in Chrome, with WebGPU and WebGL: the games of the website, and Sky garden, Race, Custom shaders, Crate crash and Quiet room. Not checked: real phones, Firefox and Safari.

## 2027-01-01: Normal maps, sharp reflections, and the rest of geometry nodes

- Taskitty 419. Normal maps of three.js pages with `flipY = false`, as all models have them, and a negative `normalScale.y` bent the wrong way: `Material.bump_scale` has a number for each direction now.
  Bumpy surfaces had dots along the edges of triangles, as the bend was worked out from places outside of them. New comparison page `bumps`.
- Taskitty 371 and 304. Smooth things in three.js pages mirror the surroundings themselves, rough ones blurred. `three/mirror.rs` turns the small scene that a page bakes, or an image of the surroundings, into a picture with
  five steps of roughness, and `own_picture` in `lighting.wgsl` reads it. `RoomEnvironment` is a real room now. More than 4000 triangles are still mirrored as three colors. The highlight of the sun on very smooth things
  is as bright as in three.js, for pages only: the other games keep their look.
- Taskitty 372: the lying stripes of the curtain in Chrome are errors in the shadow of three.js, which does not know the waves. Ours are the folds. Nothing to change.
- Taskitty 404. Figures and vehicles keep their shape from afar. Their simple one is for the low-poly look only.
- Geometry nodes. Taskitty 408: the low-poly look builds a version with fewer sides on round things, in the same places. 407: "Save as model" in the Inspector and the Hierarchy writes a `.glb`. 409: the guide `docs/geometry-nodes.md`.
  406: a fence, a wall, stairs, a pipe, a rope bridge and a tower for the library, described in `games/tools/library/geometry`. They wait on the branch `inventory-for-0.7.0` of the library, as they need 0.7.0.
- Checked: tests of the touched crates, Clippy for everything, the pages `bumps`, `shine`, `shaders` and `models` beside three.js in Chrome, pictures of "Save as model" in four window sizes, of the library models in both looks.
- Not checked: in browsers (the games have to be built anew for that, as shaders changed), Bottlefield with the new reflections, and the low-poly version in a running game.

## 2027-01-01: Models that scripts change no longer blink

- Taskitty 405. Two fences of geometry nodes that scripts let grow, in a real window: the tall one and the lid of a chest were gone in some pictures. Large meshes come to the graphics card little by little and
  are not drawn until then, while the model before was already away. Tests and tools have no `Uploads`, so they never showed it. `Uploads::hurry` sends the meshes of a model that takes the place of another one at once.
  Geometry nodes, props, plants and vehicles use it. Roads and ground write into the meshes they show, which never had a hole.
- "Wait for the display" was cut off in the Inspector and is now called "V-Sync". The hints of the frame limits say what they are about. `--shot <folder> frames` uses "While paused" with the mouse.
- Checked: a test of the renderer with and without it; the fences, a tree and a chest in a window, 40 pictures in a row before (one with holes) and after (none); a ball rolls through where the fence is not yet and stops
  at it later. Memory of each alone levels off: what is kept has a limit. "While paused" in three window sizes.
- Not checked: in browsers and on phones, and vehicles in a window (only the same code). A very large model that changes with every step now costs its time in that one picture.

## 2027-01-01: Relays also over TCP and TLS

- Taskitty 422. Exported games reach a relay over UDP, over TCP (`turn:…?transport=tcp`) and encrypted (`turns:`), for networks that let nothing else out. `link/relays.rs` asks over UDP first, half a second later
  also over the next way, and keeps the first one that gives a place. `link/pipe.rs` is the connection, with threads of its own. A certificate that the system does not trust, or of another name, ends it with the reason.
- The relay for tests takes TCP and TLS now, and with the variable `NO_UDP` nothing over UDP. It changed its nonce in the middle of a browser's first question, which browsers do not repeat: it takes the one before too.
- Checked: tests with only TCP, only TLS, a certificate that is not trusted and one of another name. `web/relay.mjs` in Chrome with and without UDP: two browsers, and a browser with a program on the computer. Clippy, and the tests of the crates that use it.
- Not checked: a real relay at Cloudflare or coturn, two computers, a real network that blocks UDP, relays reached only over IPv6 by UDP.

## 2027-01-01: The lake of the race gives every car back

- Taskitty 421. A car at the shore of the pond, with its tail under water, stayed there: only deep water counted. Now standing in the water counts too, also with one end, in the starter game Kart (all languages) and in Race.
  In Race the player comes back onto the road where the car left it (`put_on_road` of `race.lua`, also used by the opponents), so the lake is no shortcut.
- Checked: tests with a deep and a shallow place and the shore, in every language for the starter game, and a race to its end. Pictures of a drive into the lake and back on the road.
- Taskitty 423. All games for browsers were built anew after it and played in Chrome with WebGPU and WebGL. Those of the website are uploaded. Race is not on the website.

## 2027-01-01: Relays, and players who do not see each other's address

- Taskitty 420. A relay (TURN) passes a match on between players who cannot reach each other directly. With `relay_only` in the project ("Relay only" in the editor) or in the options of `net.host` and `net.join`,
  everything goes over it and no address of a computer is told. Without a relay such a match ends with the reason, never in a direct way.
- On computers the client is our own (`real_net/src/link/turn.rs`, over UDP), browsers bring theirs. Lobbies hand out logins that end after a day: `real_lobby --turn` for coturn, and the one for Cloudflare with a TURN key.
  Older games and lobbies still understand each other. Pages of three.js can use relays too (`iceServers`, `iceTransportPolicy`).
- Found on the way: what the host sent to a player in "player joined" got lost, because that player still loaded the scene. It waits now.
- Checked: tests with a small relay of our own, also one that refuses, one that is silent and none at all; both lobbies with `check.mjs`, without and with a relay (Cloudflare's login service was pretended);
  `web/relay.mjs` in Chrome: two browsers, and a browser with a program on the computer, meet only over the relay and tell no other address. Pictures of the field in the editor in two widths.
- Not checked: a real relay at Cloudflare or coturn, two computers, Firefox and Safari.

## 2027-01-01: Still shadows are ready with the first picture

- On a slow computer (GitHub's Linux check) the second picture of a game could wait for the program that copies the shadows of still things. The first picture waits for it now, as for everything else it needs.
  Checked: the tests of `real_engine` and Clippy on Windows. Linux shows it after the next push.
- Taskitty 415. All games for browsers and the web player built anew, and played in Chrome with WebGPU and WebGL: all good. `node web/choice.mjs <pictures>` is new: a small game chooses WebGPU or WebGL,
  starts again and is opened again, and the choice counts each time. The page `places` (moved places of images, GAME-37) looks the same with both. In a Chrome that never saw them, its large shaders take about
  two seconds with WebGPU, and the things appear then. Not checked: Firefox, Safari, phones. Nothing uploaded.
- `web/check.mjs` plays games without touch controls of their own with the keyboard when they are not on the website's page (Platformer).

## 2027-01-01: Pictures of one sprite all have the same detail

- The test `objects_become_pictures` failed in the full run: a mesh with fewer triangles arrived from its thread while the pictures of a car were taken, so the first ones had all triangles and the later ones a third.
  The studio of `real_sprites` now always draws the full mesh. Two runs give the same pixels. Everything else in the full run passed, with Clippy and formatting.

## 2027-01-01: A lobby for Cloudflare Workers

- Taskitty 418. `crates/real_lobby/cloudflare` is the same lobby as `real_lobby`, for Cloudflare Workers: one Durable Object, which sleeps while its connections stay open. Games need no change, only the address.
  The guide `multiplayer.md` shows how to put it online, with tips (free plan, own address, limits by game, secrets), and links the post on urage.net.
- `check.mjs` asks a lobby everything that games ask. It passes with both lobbies. Two games found each other through the one for Cloudflare and played on (`REAL_LOBBY=ws://… cargo quick -p real_runtime -- the_same_for_two_players`).
  A guest joined after the lobby had nothing to do for half a minute. All of it ran on this computer with `wrangler dev`.
  Not checked: online at Cloudflare itself, and a game in a browser through it.

## 2027-01-01: Shaders of three.js pages find each image in its own place

- GAME-37, Taskitty 416. Bottlefield's holes in walls looked plain on Ultra, because their shader was refused: it moves `vNormalMapUv`, which the engine did not know. Now a page can read and move the places of the
  normal, glow, roughness, metalness and ambient occlusion images (`three/chunks.js`), and read those images itself, also what a normal map keeps in its alpha (the depth of a hole).
- Checked: a test with moved places, and the new page `places` next to the real three.js in Chrome, where both pictures look the same. Marks of every kind on walls of Bottlefield on Ultra, in a window with Vulkan, from the front and from the side.
  Not checked: browsers. The games for browsers have to be built again before an upload, then `web/check.mjs`.
- Left: a usual material without a shader of its own bends the light the other way than three.js if its normal map has `flipY = false` and a positive `normalScale.y`.

## 2027-01-01: Games draw on a thread of their own

- REND-54, Taskitty 413. A picture has two halves: `begin_game` collects what is seen from the world, `go_on_with` sends, encodes and shows it. In a window with Vulkan or DirectX 12, `drawing.rs` gives the renderer to a
  thread for the second half, while the game takes its next step. The game still waits for the window before it reads the keys and the mouse. `REAL_DRAW_ASIDE=0` turns it off, to compare.
- Measured in Bottlefield (Yard, 32 drinks, High, 1280 by 720, RTX 3090), turned on and off every second within one match: 10.6 ms for a picture instead of 12.5.
  Separate matches differ too much for such a comparison.
- Checked: a test that changes the world while the other thread draws, and compares the pictures. Bottlefield in a window with Vulkan and DirectX 12: other sizes, full screen, quality up and down, a restart, and a graphics card that goes away.
  Not checked: Linux. Browsers, OpenGL and the editor draw as before.

## 2027-01-01: Players choose the graphics library

- Taskitty 412, Bottlefield 3823. `quality.graphics_choices()`, `graphics()`, `wanted_graphics()`, `set_graphics(name)` and `restart()` in all script languages (`graphics_choice.rs`). On computers: automatic, Vulkan, DirectX 12, OpenGL.
  In browsers: WebGPU or WebGL. The choice is kept and counts from the next start. One that does not work on the computer is given up (`starting.rs`). `restart()` closes the window and starts the program again, or loads the page anew.
- Bottlefield's settings show how fast the game runs, and a paused match no longer rests at 30 pictures a second under them: before, nothing that one set there seemed to change anything. V-Sync always switched at once.
- "Graphics: Low" in Bottlefield was as fast as Ultra, because the processor sets the pace there. It now also takes the game's own savings for the processor. Yard, 16 drinks, 2540 by 1300, RTX 3090, ten changes back and forth:
  5.6 ms instead of 6.0 (180 and 165 pictures a second). Of a step with 32 drinks, 3.5 ms are the game, 1.6 ms handing the scene to the engine, and then 2 ms drawing, one after the other.
- Fixed: a game that draws pictures into images (a portrait, a portal) ended when the quality of shadows went up during a match. Each picture kept its shadows of resting things with the old number of maps
  (`leave_old_shadows` in `render/gpu/shadows.rs`). A new test ended with the same error before.
- Looked at in a window: all of it, and the restart from Vulkan to DirectX 12. Not checked: the choice in a browser, Linux, a library that fails in a real window (only in a test).

## 2027-01-01: Paused games draw less, and more of the picture can be set

- Taskitty 410. Paused games draw at most 30 pictures a second in new projects: "While paused" in the project settings (`most_frames_in_pause`), `quality.set_paused_frame_limit`. It counts once time has stood still for a quarter of a second, so short stops do not stutter. Games that pause in their own way, such as three.js pages, say so with `quality.set_resting(true)`. Bottlefield in a match at 180, paused at 30, and 180 again after going on.
- Bottlefield 3821, 3822: `quality.set_resolution(share)` from 0.25 to 2. For three.js pages `GTAOPass` and `SSAOPass` use the engine's ambient occlusion, and `scene.userData.edgeBlend` softens where things meet.
- Fixed for three.js pages: how far shadows reach was measured from what the sun looks at. Where a page lets the area of its shadows follow the camera, a smaller area did not help. Now it counts from the middle of that area.
- Looked at in Bottlefield: every quality setting from one place, shadows and contact shadows, soft edges on grass, resolution, antialiasing.
- Taskitty 411. The interface of a three.js page, drawn with an `OrthographicCamera` over the world, stays sharp at any resolution (`Camera::on_window`, `render/gpu/on_window.rs`). The world is made to fit first, and the interface is drawn over it at the size of the window.
  Small pictures that a game draws into images, such as the portrait in Bottlefield, keep all their pixels too. Large ones, such as the view through a portal, go with the resolution.
  The interface is still drawn into the smaller picture with ASCII, in pixel art, while its programs are being made, and when something copies the screen with the interface in it.
- Not checked: browsers, Linux, phones.

## 2027-01-01: Scripts change geometry nodes

- Taskitty 405. `object:set_geometry(name, value)` and `object:get_geometry(name)` in Lua, JavaScript, TypeScript, C# and script nodes: numbers, text, yes or no, places and curves as lists of places. Mistakes name the variables there are.
- A value that changed in every frame never showed until it stood still, because what was built was always out of date by then. Now the newest that is done shows on the way, and objects take turns. It was the same while a slider was pulled in the editor.
- An object that a script makes has its own values from the first picture.

## 2027-01-01: Geometry nodes are connected with the mouse

- Taskitty 345, EDIT-26. The tab Nodes opens geometry nodes too: a graph to connect, a list of variables with their first values, and the model beside it, which is built while one works. It can be turned, made larger, hidden, and can show what the selected node makes. Pills show what came out of each node, and wires made of dashes carry values that differ for each place.
- New ones come from Add in the Assets tab, the Inspector and the tab itself, which offers a few beginnings. "To the scene" puts the model in front of the camera. As text shows it as Markdown, and takes what an AI wrote.
- What an assistant or another program writes shows up in the open tab, and can be undone there. Models that an assistant makes get their nodes put in order.
- In narrow windows the last buttons of the bar were cut off, for scripts too. They are in a menu now.
- Looked at with the mouse and keys (`--shot <folder> "geometry nodes"`): from nothing to a model, values, curves, mistakes, a file that cannot be read, undo, pasting nodes of the other kind, four window sizes. The pictures of script nodes look as before.
- Not checked: Linux, very large models in the picture, dropping a material onto the graph.

## 2027-01-01: Curves of geometry nodes are shaped in the scene

- Taskitty 345, EDIT-26. The points of a curve can be dragged in the Scene tab, added with a plus and taken away with Delete. A chosen point has arrows, also upwards, and its row in the Inspector is marked.
- Fixed for paths too: pressing Delete twice could take away the whole object once a path had only two points left. Escape lets go of a chosen point.
- Assistants build such models with `geometry_from_markdown` and read them with `geometry_get`. A part of the guide "3D models" tells about it.
- Checked: tests with the mouse for paths and curves, a test of the tools, all tests of `real_editor`, Clippy, and pictures (`--shot <folder> geometry`): hovering, arrows, raised, dragged, closed, seen level, a small window, many points, a turned and squeezed object, 2D.
- Not checked: a model that a real assistant writes, Linux. The guide has no picture of it yet.

## 2027-01-01: Props keep their bands and colors from afar

- Taskitty 330. All kinds of props looked at near and 26 times their size away. From there they changed to the simple shapes of the low-poly look, which have no pictures: barrels, chests and ice jumped to another color, rocks to another shape, and moss went away.
  Now those shapes are only for the low-poly look. From afar the renderer shows the full shape with fewer triangles (`render/steps.rs`). Right at that distance these are up to a few times as many as the simple shapes had for some kinds (chest, rock, coin), fewer for others (block, raft). Further away most kinds have fewer.
- These versions got better for every model: open rims and painted edges count on their own, so a large surface around a small dot no longer hides that the dot goes away. A turned normal counts for the whole area it lights. Before, the domino lost its dots, the drum had a dark smear and the chest had holes.
  They are as exact as they say now, so a model keeps more triangles a little longer.
- Spikes keep all triangles (`AllTriangles`): a rougher plate covered their painted strokes.
- The example `props_far` takes the pictures and says how far the colors are apart.
- Checked: the pictures of every kind in its usual settings, the tests of `real_engine`, `real_props` and `real_runtime`, Clippy, pictures of Coin rush.
- Not checked: other settings of each kind, browsers, how much the extra triangles cost in large games. The browser games of today were built before this: build them again before an upload. Figures and vehicles still change to simple shapes from afar.

## 2027-01-01: Browser games and the web player built anew

- Taskitty 403. All games for browsers and the player for exported games are built from 68cb7fb6, with the new depth and stencil format (in `dist`, not in the website's folder yet).
- Checked in Chrome, one after the other, with WebGPU and with WebGL, pictures looked at: every game with `web/check.mjs`; Platformer and Landscape in a copy of the website with the new files, because the check needs the page's touch buttons; Coin party, Crate crash and Knockdown only started. An exported project with scripts in every language (`web/fields.mjs`).
- Next, when an upload is wanted: `tools/games.py` of the website, `publish_games.py`, then a deploy. Once `games.py` has run, a deploy stops until the games are uploaded.
- Not checked: Firefox, Safari, real phones.

## 2026-12-31: Shaders are built while the menu is open

- Taskitty 402. A game whose scripts bring shaders keeps a list of those it needed (`shaders.list`, `render/ahead.rs` and `real_runtime/src/shader_list.rs`). **Play** writes it into the project, an export brings it along, and the game builds them on threads from its start on, after everything the scene needs.
  What a player's game meets besides is kept next to its saves, for the next start. Browsers do without.
- Shaders with the same text now count as the same, whichever material made them (`Shader::identity`).
- Measured in Bottlefield's window with 32 drinks, from the click to the first match on a computer whose graphics driver knows nothing of the game: 7.2 and 7.4 s without the list, 3.0 s both times with it, after 17 and 9 seconds in the menu. The menu had one picture over 20 ms in both, right at its start. 50 to 80 MB more memory in the match.
- The list of all maps of Bottlefield has 39 KB. `tools/real-engine/shaders.mjs` there records it.
- For measuring first starts: a program under a new name starts itself a second time and ends (`starting.rs`), so set `REAL_GRAPHICS_TRY=0`. The graphics driver keeps what it built by the name of the program.
- Checked: the tests of all touched crates, also with V8, Clippy, the compile check for browsers, and the page `stencil` beside Chrome.
- Not checked: graphics cards of other makers, Linux, a start with a click on Play within the first seconds.

## 2026-12-31: Matches load faster, stencil buffer, unlimited frame rate

- Taskitty 398, loading. Measured in Bottlefield's own window with 32 drinks, from the click to the match: 4.6 to 6.3 s before, 3.2 to 3.4 s now. For a program that the graphics driver has never seen, it was over 10 s and is 7.6 s now.
  - Threads that make programs of the graphics card have a line of jobs now (`render/crew.rs`), up to eight threads on large processors, half of the processor at most. Before, each picture gave them a few, so they had nothing to do while a script was busy. What a picture waits for comes first, and one thread is kept free for that.
  - All new shaders of a page that one `compile` asks for are translated at the same time on threads (`js/three/ahead.rs`). In browsers, which have no such threads, nothing changed.
  - Still 1.4 s for building the map and 32 drinks, and 1.2 s for the warm-up. A first match after an update of the game or the driver waits mostly for the driver.
- Taskitty 397, outlines. three.js can number pixels in a stencil buffer and draw elsewhere only where the number fits. The engine has this now (`render/stencil.rs`), so the outline of a drink is around it and not over it. The page `stencil` of `three_pages` compares it with the real three.js.
- Taskitty 399. `free_frames` of a project and `quality.set_wait_for_display(false)` turn V-Sync off. With no frame limit, the menu of Bottlefield went from 180 to 1068 pictures a second, a match with 32 drinks from about 109 to 142. Browsers always wait for the display.
- Taskitty 401. A material that was not shown for a minute was forgotten by the engine, but its note still said that nothing had changed. So it stayed invisible when it came back, such as the crosshair in the scope of a rifle. Test: `forgotten_materials_are_described_again`.
- Pages: `before`, `after`, `insertBefore`, siblings, `firstElementChild`, `lastElementChild`, `childElementCount`.
- Not checked: the games in browsers with the new depth and stencil format (rebuild them and run `web/check.mjs` before the next release), Linux, graphics cards of other makers.

## 2026-12-31: Long pauses of scripts can be caught

- Taskitty 396, cause not found. A match with 32 drinks stood still for 2.7 seconds once and for 1.7 seconds another time, both with the version before V8 compiled everything while loading.
- With the feature `profile`, `REAL_PROFILE_SLOW=<milliseconds>` now tells about calls that take longer: in which functions the script is while it goes on, and afterwards for how much of the time its thread worked (Windows only). The rest it waited, or other programs had the processor (`js/v8/slow.rs`).
- Nothing over 68 ms in eight matches of 28 seconds and one of 144 seconds, two of the short ones with `--flush-bytecode`. Windows reported nothing at the time of the longer pause. It is not the graphics card directly: the steps of `three_play` that are counted never use it.
- The match with the longer pause was slower as a whole (13 instead of about 10 ms), which speaks for something else that kept the computer busy, but does not prove it.

## 2026-12-31: V8 compiles the scripts of a game while it loads

- Taskitty 395. V8 compiled each function when it was first called, so the first shot or kill of a match took 35 to 40 ms. Now it compiles whole scripts while the game loads, and does not forget functions that were not called for a while (`When`, `KEEP_FUNCTIONS` in `js/v8.rs`).
  Workers still compile when something is called. Players without V8 are not changed.
- Measured in Bottlefield with 32 drinks, in turns, two matches each without recording: 46 and 237 pictures over 17 ms before, 29 and 21 now. Over 33 ms: 1 and 9 before, none now. The slowest is 30 ms. Loading takes as long as before (2.7 to 2.9 s), memory about 15 MB more.
- A recording that ends takes 50 to 60 ms itself: the slow picture at 26.3 s in runs with `REAL_PROFILE` is not of the game.
- Open: twice a match of the version before stood still for 1.7 and 2.7 seconds, see above.

## 2026-12-31: Rays in pages go by boxes, and Bottlefield's bots set out one after the other

- Taskitty 394. Where JavaScript is compiled, a ray looked at every triangle of a shape. Now a shape that is looked at again has a box around every 16 triangles, and a ray that misses the box skips them (`boxesOf` in `three/core.js`).
  They are made anew when the points or the order of the corners change. QuickJS still asks Rust.
- Bottlefield looks for the place of a sticker on each gun with thousands of rays: 93 ms in the first seconds of a match, up to 31 ms in one picture. Now it is about 2 ms in all.
- In Bottlefield's repository: after the count, the first bots set out singly and the others four in each step (`crowd.js`), and ways and glances are rehearsed while loading (`warm.js`). Before, the first look of all of them came in one step: 24 to 26 ms, now 10 at most.
- Not solved: with 32 drinks some pictures still take 40 to 50 ms. They are the first shot, kill and kill camera, where V8 compiles functions when they are first called. To try: compile the whole script while loading.
- Not checked: how much longer a match loads through the rehearsal, and the total of slow pictures on an idle computer.
- Tried and left out: letting V8 compile everything sooner (`--always-sparkplug`). It did not make fewer slow pictures.

## 2026-12-31: Bottlefield: the kill camera and returning bots

- Taskitty 388. Building a whole drink took 5 to 9 ms in the middle of a match. Three quarters of it were the expressions of its face, made and merged anew for each drink.
- The adapter in Bottlefield's repository (`tools/real-engine/faces.js`) makes them once for each kind of drink and shares their shapes. The game's own scripts and the engine did not change.
- Measured in a match with 32 drinks: 4.7 to 8.9 ms before, 1.0 to 1.3 ms now. The slowest pictures of that match are still 49 ms: those come from bots that look for their way and from shots that dent something, not from building drinks.
- Tried in the packed Windows build: menu, match, killed and back. Not checked: other computers, and every expression of every drink by eye.

## 2026-12-31: The first match does not stand still for new shaders

- Taskitty 392. The first time a game is played, the driver has to build each shader. Threads do that and the thing shows up a moment later, but two cases still stopped the whole game, each time for half a second to more than one:
  something new that also needed a shader for its shadow or depth, and more than six new looks at once, as in a fight.
- Now a picture only waits for everything if most of it is missing (more than a quarter of its things, or the sky and the like), so at the start of a scene. Else what is missing is left out, and its shadow too (`Beside::deadline` in `pipelines.rs`,
  `leave_out` in `gpu/programs.rs`). Shadow maps of still things are drawn again as long as one is missing, or they would never get it.
- A picture waits 12 ms for something new, not 30. Shaders that the driver knows are mostly there within 8 ms.
- What is left out now counts as `missing` in `FrameStats`. Before, `compileAsync` of a page could be done too early.
- Measured in Bottlefield with 32 drinks, with shaders that no driver had seen (a build that changes a number in each of them): before, five pictures of 1050 to 1411 ms in a match, now none over 35 ms. With known shaders the slowest is 23 ms.
- Tests: something new with a shadow while threads never finish, the shadow comes later, and which pictures wait. The first fails without each of the two parts of the fix.
- Not changed: loading a match for the first time waits about 2 s for shaders, before it begins. Not checked: Direct3D, graphics cards of others, slower computers. Browsers have a way of their own.

## 2026-12-31: Drawing takes the processor less

- Taskitty 391. It began with "8 ms for each picture outside the scripts", which was wrong: V8's profiler takes 1.6 s to begin, and the evaluation had spread that over all pictures. Between the scripts of a step there is about 1.2 ms,
  most of it probably the sound, which only a run without a sound device calculates there.
- `three_play` never drew its steps. With `5:draw` it now draws each one as a window does, and tells what that takes the processor and the graphics card. Bottlefield with 32 drinks, 1280 by 720: about 3 ms and 4 ms, beside 11 ms for the step.
- What changes in many pictures is written into the buffers that are there, instead of making new ones (`render/filled.rs`): the points, triangles and extra numbers of meshes, and the color and other numbers of materials, which
  also got a new bind group each time. Triangles that stayed are not sent at all.
- Tables that are searched for every object (meshes, materials, images, programs) use `rustc-hash`, which other libraries had brought along already.
- Measured: drawing took the processor 2.9 to 3.1 ms for half of the pictures before, 2.5 to 2.7 ms now. In parts: meshes 0.59 to 0.33, finding what is seen 0.22 to 0.13, encoding 0.19 to 0.12, submitting 0.93 to 0.70. Materials
  stayed at 0.55, most of it for images that the game draws anew.
- Not clear: the steps themselves came out up to 0.7 ms slower with the new build in some runs and faster in others. Other programs kept the computer busy meanwhile, and several runs were three times as slow. Measure once more when it is idle.
- Checked: a new test changes a shape and a material again and again and compares with new ones (it fails if triangles are left over), all tests of `real_engine`, Clippy, and that it builds for browsers. Not checked: speed in browsers, Linux, phones.
- Left: 392, the first match ever may stand still for a second while the graphics driver makes programs.

## 2026-12-31: Games with three.js hand over less

- Taskitty 386. What stayed the same since the last picture is now told apart faster (`js/three/render.js`). Copies (`InstancedMesh`) and things with a function of the page (`onBeforeRender`, `onAfterRender`) were described
  anew in every picture and now go the short way too. A material that only fades is not looked through twice any more. V8 compares materials with written-out names instead of looking them up from a list.
- Two faults on the way, only with QuickJS: a thing at rest that got an `onBeforeRender` later never had it called, and after shadows were switched the engine's own short way was not taken any more.
- Measured in Bottlefield with 32 drinks and V8, old and new in turns. Whole runs, two each: half of the steps within 10.8 and 11.8 ms before, 10.4 and 10.3 ms now; steps longer than 17 ms: 101 and 90 before, 55 and 27 now.
  The part that hands over the scene took 2.65 to 3.09 ms before and 2.54 to 2.92 ms now, so that alone is a small gain: most of what is left really changes in every picture (tracers, smoke, figures).
- Checked: the test for things at rest now also covers copies, functions of the page and fading. All tests of `real_script` with QuickJS and with V8, Clippy. Six pages of `three_pages` are the same before and after, to the pixel.
- Not checked: speed in browsers, Linux, phones, other maps.

## 2026-12-31: Ground with the older compiler of Direct3D

- Taskitty 390. After the push, two tests of the ground failed on GitHub. On Windows it was a real fault: without Vulkan, wgpu uses Direct3D, and without `dxcompiler.dll` its older shader compiler FXC. That one drew no
  borders of paths and ragged patches in snow, because `find_near` in `ground_relief.wgsl` set one part of an entry of a list in a loop. Entries are set as a whole now. The fault is older than the test that found it.
- FXC also broke off ("compilation aborted unexpectedly") at the program for ground without a border, which still worked out stones of one from empty values. It leaves that out now, and nothing looks different.
- On Linux it was only rounding: graphics drawn by the processor had 3 of 65536 values of a sandy ground further apart than 2. The test now counts how many are, instead of looking at the worst one.
- To see it here: `WGPU_BACKEND=dx12`, `WGPU_DX12_COMPILER=fxc` and, for a moment, `force_fallback_adapter: true` in `render/gpu/open.rs` draw like GitHub's Windows.
- Checked: the ground tests with FXC and DXC in Windows' own software renderer and with Vulkan on the card, and all tests of `real_engine` on Windows and on Linux (WSL). The games were built
  again and played in Chrome with WebGPU and WebGL; Landscape is as fast as before. Not checked: a real computer without Vulkan.

## 2026-12-31: The new shaders in browsers

- Taskitty 389. The games of the website, Race, Sky garden and Custom shaders were built again and played in Chrome as a phone, with WebGPU and with WebGL: no complaints, and their pictures were looked at.
- None of these games copies the screen, so they do not try the new shader for that (`render/picture.rs`). The page `copies.js` of `games/tools/three_pages`, exported with a new web player, does: with WebGPU and WebGL it shows the
  same as three.js, except for edges.
- With WebGL, things with new shaders are missing for the first seconds of such a page, and water is flat for up to 16 seconds. Both come by themselves. The water was so before; the page was not compared with an older build.
- Not checked: Firefox, Safari, real phones, sound in browsers by ear. The website still has the builds of 30 December: `games.py` copies the new ones there before an upload.

## 2026-12-31: Fewer hitches in games with three.js

- Taskitty 385. **Sounds that ended sleep** (`real_audio/src/graph/wires.rs`). Pages only tell that they forgot a sound when their memory is cleaned up, and with V8 that is seldom. After 20 seconds of a match with 32 drinks, 11,182
  nodes were calculated for each bit of sound, nearly all of them over for long. Forgetting 11,056 of them at once then took 108 ms, because each looked for its connections in all others. Now what cannot be heard is not calculated,
  nodes know where their sound goes, and they are thrown away a few at a time. With a sound device this ran on the sound's own thread, where such a stop is a gap in the sound. Without one it was part of the game's step.
- **V8 cleans up bit by bit** (`work_a_little` in `js/v8.rs`). It does so in hundreds of small steps, and the engine ran all of them after one call: 25 to 48 ms in one picture every few seconds. Now half a millisecond, and the
  rest follows after the next calls.
- The profiler also writes how long each call took (`<file>.calls`), because an average hides the few slow ones. `REAL_V8_FLAGS="--trace-gc"` shows when V8 cleans up. `three_play` counts slow steps and says when the slowest
  were, and `6:count` begins to measure there. It has no sound device.
- Bottlefield (its own repository): dropped guns, the small bottles and the glass of the kill camera are made while the match loads, bots that need a way at the same moment take turns, and looking for a free place to spawn is faster.
- Measured with `three_play` (the Yard, 32 drinks, 28 s of play, three pairs): the slowest step took 115, 201 and 186 ms before and 29, 34 and 37 ms now. Steps longer than 25 ms: 15 to 16 before, 2 to 3 now. Half of the steps
  are within 9.2 to 9.9 ms, before within 12.1 to 12.8 ms.
- Checked: 24 random webs of sounds (loops, delays, echoes, filters, late starts, forgetting) sound the same as before except for rounding. Tests of `real_audio`, and of `real_script` with QuickJS and with V8, Clippy, pictures.
- A match of 45 s in a real window with a sound device ran without a fault (66 and 77 pictures per second at the end). Hitches were not counted there.
- Not checked: by ear, browsers (they have their own V8 and sound), Linux, phones, other maps.
- Left: building a whole drink takes 5 to 9 ms, when the kill camera begins or a bot comes back as another one.

## 2026-12-31: The inventory, looked at and improved

- Taskitty 315, LIB-13. Keys are small signs that follow keyboard, gamepad or fingers, numbers no longer lie on icons, a picture says that nothing is chosen, and narrow windows have their buttons in a row. A click on another
  item chooses it instead of swapping. Stacks can be pulled with a finger: a picture of them goes along above it, and the slot below is marked.
- `held_over` and `focused` of buttons for scripts in all languages. Parts that a script adds while playing in the editor lay below the texts of the scene, because objects of scenes had higher numbers than new ones: fixed
  in `real_ui`. The line around what a gamepad chose is no longer cut in scrolling lists, and less than a pixel is nothing to scroll.
- An entry of the library can say `pictured: true`: its pictures come from a game and stay. Those of the inventory: `--shot <folder> "library-inventory <the library>"`.
- Checked: tests in Lua, TypeScript and C# (also with a finger, on three phone sizes) and pictures of six themes, three window sizes, a phone both ways, first person, a gamepad and 2D.
- Not checked: a real phone, browsers, an exported game. The entry needs engine 0.7.0, so it is not pushed to the repository of the assets yet.

## 2026-12-31: Geometry nodes, fields in the Inspector

- EDIT-26, Taskitty 345. Each variable marked `shown` has a field (`real_editor/src/fields/geometry.rs`): numbers, yes or no, places, texts with a color, a material or choices, and curves with a list of places. A button goes back
  to the value of the file. Messages for a missing file, a graph without values and values that the graph lost.
- Checked: tests of `real_geometry` and `real_editor`, Clippy, and pictures of all states in windows from 900 to 2560 wide: `cargo run --bin real_editor -- --shot <folder> geometry`. The fields of scripts share code with it, `fields` looks as before.
- Not checked: other computers and browsers, large graphs while a value is dragged.
- Open: handles for curves in the scene, setting values from scripts, the tab with the graph, tools for assistants, a guide.

## 2026-12-31: The screen is copied and not drawn twice; a profiler for V8

- Taskitty 381. `ScreenCopy` on a `PictureCamera` puts the picture of the screen, or a part of it, into its image between two cameras (`render/picture.rs`). `copyFramebufferToTexture`
  uses it. Before, the whole scene was drawn once more for each copy: Bottlefield does that in every picture while drops are on the screen, and through the scope. What other cameras drew
  over the picture is in the copy now. If the page goes on with the same camera or another picture after a copy, it is still drawn once more.
- The feature `profile` of `real_script` writes what V8 spends its time on, for Chrome's tools: `REAL_PROFILE=<file>,<calls to skip>,<calls to watch>`.
- Bottlefield, Yard with 32 drinks in a window of 1280x720 (RTX 3090), a copy in every picture: 11.3 to 11.7 ms instead of 14.6 in play (three runs), 12.0 to 13.3 instead of 15.5 to 18.6 in the kill camera. Without drops and
  scope nothing changes. `sync_audio` is only slow without a sound device, as in `three_play`.
- Checked: tests of `real_engine` and `real_script`, new ones with and without edge smoothing, Bottlefield in a window. Not checked: browsers, Linux, phones, the scope in a window.

## 2026-12-31: Geometry nodes in scenes

- EDIT-26, Taskitty 345. The component `GeometryNodes` (`real_runtime/src/geometry.rs`) shows the model of a `.geometry.ron` file, with its own values for the variables. The first time it is built at once, later changes in the
  background. Same values share their meshes, a mistake keeps the last model, and `MeshCollider` makes it solid.
- In the editor: a folder in the assets, dragging into the scene, selecting it by its picture, a list of files in the Inspector, playing. Exported games bring the files along.
- Checked: tests of `real_runtime`, `real_scene` and `real_editor` without a graphics card (own values, solid, saving, changed files, mistakes, late materials, switched off, background, dragged and played in the editor), Clippy of the three.
- Not checked: pictures of a model, browsers, an exported game, large graphs while a game runs.
- Open: fields for the variables in the Inspector, setting them from scripts, the tab with the graph, tools for assistants, a guide.

## 2026-12-31: Geometry nodes, the core

- EDIT-26, Taskitty 345. New crate `real_geometry`: a graph of nodes makes a model, on the processor. Files are called `<name>.geometry.ron` and look like those of node scripts, with the same Markdown form for assistants.
  Design and list of nodes: `geometry-nodes.md`.
- Nodes for shapes, changing them, curves, points and copies, looks and math. Mistakes such as wrong wires and circles name their node and socket. What did not change is taken from a cache.
- A number, place or color can differ for each place (position, normal, noise, random, stored values), and the same math nodes work with it. One noise can make some rocks larger and darker.
- Checked: only tests of the crate, without a graphics card: every node, mistakes, the cache, seeds, files and Markdown there and back, closed shapes stay closed, a fence along a curve and a field of rocks. Clippy for the crate.
- Not checked: how the models look, as nothing draws them yet, how fast large graphs are, browsers, Linux, the whole workspace.
- Open: a component for scenes, its fields in the Inspector, the tab with the graph, tools for assistants, a guide.

## 2026-12-31: Painted bands stay from afar

- Taskitty 330. The drum of the kart starter lost its stripe from about 23 meters on. That is where a prop shows its own simple shape, and there the wall between the ribs was not
  recognized as wall, so it was never painted. Same triangles as before, now with the stripe (`real_props/src/metal.rs`). It also shows in the low-poly look, where it was missing too.
- The simpler versions that the renderer makes (`render/steps.rs`) kept the drum's stripe already, but on flat surfaces painted edges could slide away without counting as an error. Edges between colors, also
  where they blend, and seams of textures now count like an open rim. Different materials are different meshes, whose rims were held before.
- All props together, triangles before and after: 45460 and 45512 in the finest version, 19685 and 20280 in the next, 16225 and 17670 in the coarsest. Some lose their coarsest version, such as the crate.
  Meshes of one color without seams come out the same, bit for bit.
- Checked: tests of `real_engine` and `real_props` (a drum with different ribs in all versions, bands and signs on tubes and flat walls, seams, one color), clippy of both.
  `cargo quick -p real_props versions_of_all_kinds -- --ignored --nocapture` prints all kinds. In a picture of the kart starter in the editor, distant drums show their stripe.
  Not checked: pictures from near and of other props, the time that simplifying takes in a game, textured models from files.

## 2026-12-31: An inventory for the asset library

- Taskitty 315, LIB-13. Entry `inventory` of the kind Systems: slots with stacks, a quick bar, picking up, dropping, moving, splitting, using, saving. Items are objects in `items.prefab.ron` with
  the fields of `item.lua`, no code. Sources in `games/tools/library/inventory`, its prefabs come from `inventory.py`.
- In Lua and TypeScript, in the entry, and in C# only in this repository: the library refuses `.cs` files, because C# can reach everything on a computer. C# games can use the others with `Send`.
- Engine: while a window that blocks is open, the mouse is free, also if a camera script holds it in every frame. Closing gives it back (`free_mouse` in `real_runtime/src/actions`). So the entry needs 0.7.0.
- Checked: `real_runtime/tests/inventory.rs` plays it without a window in Lua, TypeScript and C#: stacks, mouse, keys, gamepad, saving, 2D, and that all parts lie inside the window from phones to wide screens. Tests and Clippy of
  `real_runtime` and `real_editor`. The builder wrote the entry into an empty folder, and all files that it names are there.
- Not checked: nothing of it was seen on a screen. Its pictures, all themes, a real gamepad, a real phone, browsers and the checker of the library (`--library`) are still to do.

## 2026-12-30: Time of the day, seasons and weather

- Taskitty 378. Component `DayCycle` on the sun (`real_runtime/src/day.rs`): hour, minutes per day, the player's clock, season, days per season, weather, hours per weather. The colors for every
  hour, season and weather are in `real_engine/src/render/day.rs`, the clock of the computer in `clock.rs` (Windows, Linux, browsers).
- New 3D scenes start with the hour and season of the user's clock. Projects from presets, old scenes and 2D scenes keep their own sky.
- "Time and weather" in the scene's settings: Morning, Day, Evening, Night with one click, and all the rest. Tool `time_set` for assistants. `sky.set` and a ready-made sky take the time away.
- It writes the environment, the sun's rotation and light only when they change, and never the document of the editor. Rain and snow are one emitter that follows the camera, also indoors.
- Checked: tests of the colors, the clock and the component, pictures of a new scene, all four times, all weathers and seasons, a game with time running, three window widths. Not checked: browsers, Linux, a phone.

## 2026-12-30: A message in the Console leads to its object

- Taskitty 335. Everything that scripts, events and node scripts print or do wrong carries its object (`real_script/src/speaker.rs`). A click selects it, and the Hierarchy scrolls there and lights it up.
  Arrow keys, Ctrl+C, Escape, a menu to copy. `console_read` names the object too.
- Checked: tests of `real_script`, and clicked and walked through with keys in windows of 900, 1600 and 2560 (`--shot <folder> console`).

## 2026-12-30: Three.js: a scene hears of each view, and lenses show the picture

- Taskitty 382 and 383. `scene.onBeforeRender` and `onAfterRender` are called before and after each view, as three.js does. Bottlefield fills its instances there, so its pickups and stations were missing.
  `copyFramebufferToTexture` also works after another camera has drawn over the picture, which the sniper scope does.
- Checked: a new test, and Bottlefield on several maps: pickups and stations show, the scope shows its picture. It costs no time (3.3 ms a step instead of 3.2 with V8).

## 2026-12-30: No colored lines at the edge of a box

- The owner does not want them, nor other parts of that science fiction look (cut corners, neon headings). The chosen entry of the hub is filled, axis fields are tinted and have their letter, tiles of
  assets are tinted in the color of their kind, and the bar of an open prefab is tinted as a whole. The engine's website had none. Bottlefield's HUD in the engine lost the line of its
  weapon box; Bottlefield's own website stays as it is.

## 2026-12-30: The start screen shows the logo in gold, in 3D, in pixel art or in ASCII

- Taskitty 377. `made_with.logo` in the settings of a project: `Image` (the default, also for old projects), `ThreeD`, `PixelArt` or `Ascii`. In the Inspector it is part of "Start picture", beside the images of the project.
- The gem is a solid (`made_with/gem.rs`), drawn on the processor into a picture. So it looks the same in 2D games, in browsers and in the editor and needs nothing of the scene that loads behind it. It takes a third of the
  time at most, and fewer pixels on slow computers. In 3D it is clear: light is followed through it, with refraction, reflection inside and a color that gets deeper on the way.
- The default is polished metal now instead of flat colors, as the user asked: the same solid mirrors a bright hall, and a gleam runs over it once. The flat gem stays the logo elsewhere (icons, editor, website).
- Pixel art (`made_with/pixels.rs`): the gem and the name in large pixels, each the same whole number of pixels on the screen, with few colors, a dark outline and a star that blinks. The small text above it, also a developer's own one, is written with letters of pixels too (`letters.txt`). If it has others, such as Japanese ones, it takes the font as before.
- ASCII (`made_with/ascii.rs`): the same gem as real text, a color for each side and lines along its edges. The letters appear bit by bit, and the name is typed.
- The small picture in the settings moves while the mouse is over it.
- `cargo run --example made_with -- <folder> [project] [logo]` makes pictures of all versions on dark and light backgrounds in four sizes.
- Checked: the tests of `real_runtime` and `real_editor`, Clippy, pictures of all versions, the settings in three window sizes, and Coin rush exported with each version in Chrome with WebGPU and, as large as a phone, WebGL.
  Not checked: Linux, a real phone, an exported Windows program in its own window. The user looked at the clear 3D version and keeps it.

## 2026-12-30: Games have a version and a publisher

- Taskitty 380. `version` and `publisher` in the settings of a project, in the Inspector and for the assistant. The exported program for Windows names them in its properties (`dress.rs`). Before, every game was 1.0.0.0
  without a publisher. The text stays as written, and Windows also gets four numbers: `1.2.0-beta` is 1.2.0.0. Old projects are 1.0.0.
- Linux and browsers have no place for them.
- Checked: the tests of `real_editor` and `real_runtime`, Clippy; Coin rush exported with `1.2.3-beta` and a publisher, and read back from the program with Windows: both names and the numbers 1.2.3.0 are there.

## 2026-12-30: Escape gives the mouse back in games made with three.js

- Taskitty 379. A page that holds the mouse (pointer lock) usually pauses when it is gone. Browsers take it away with Escape, and a window on a computer did not, so Escape did nothing in a match of Bottlefield. Now
  `page.js` gives it back, and does not pass that key on, as in Chrome.
- Checked: the tests of `real_script` with a new one, Clippy for that crate. Bottlefield's own notes say how it was played.

## 2026-12-30: Full screen for every exported game

- Taskitty 373. F11 and Alt+Enter turn between a window and the whole screen (`ScreenKeys` in `real_engine/src/window.rs`). The game hears F11 too: if it turns the screen itself, the engine leaves it alone. Alt+Enter stays
  hidden from the game, so that no menu takes it for Enter.
- `display.full_screen()` and `display.set_full_screen(on)` in all languages and as nodes. Settings of the project: `full_screen` (opens that way) and `full_screen_keys` (on).
- Browsers: the whole page fills the screen instead of only the canvas, and the engine follows what the player and the page do (Esc, the first touch on phones). A refusal is noticed after a second. A script that asks
  when a finger comes down is refused, so the engine asks again when it is lifted. A game that wants a window is not brought back by the next touch.
- Pages of three.js know when the keys turned the screen (`document.fullscreenElement`).
- In the editor, a playing script gives the Game tab the whole screen. F11 of the editor and a script that hears the same key do not undo each other.
- Checked: the tests of `real_engine`, `real_script`, `real_runtime` and `real_editor` with new ones for each part, Clippy; a real window on Windows with F11, Alt+Enter, the function, the keys turned off, opening on the whole
  screen, and a page that handles F11 itself; exported games in a Chrome with a window, as a computer and as a phone. Chrome without a window never grants full screen, and two early runs with one were refused as well.
  That did not come back in five runs, but why is not known.
- Not checked: Linux, Firefox, Safari, a real phone. Games on the website get it with their next build.

## 2026-12-30: What surrounds the scripts of three.js games takes less time

- Profiled Bottlefield with 32 drinks by function, with the inspector of V8 on the thread of the game only (`--prof` samples all workers and chokes the start). The rules of the game have no single expensive part left:
  hundreds of small functions share 4 to 5 ms a picture.
- Rays against triangles: with V8 and in browsers every triangle made new objects, also when it was missed. Now only those that are met do (`rayHere` in `three/core.js`). QuickJS had this from the engine already.
- Materials whose color or opacity changes, such as things that fade, send only that (`tint`), not all of their fields. What shaders read of each copy is copied without a call for every number.
- Bottlefield (its own repository): its small map was drawn into one canvas and then into a second one. Now the first is shown.
- Measured with the profiler, scripts per picture with 32 drinks, old and new: Yard 9.7 to 7.5 ms, Fridge 13.7 to 11.9 ms (busy computer) and 10.5 to 8.3 ms. The parts that were changed account for 1.2 to 2 ms of that, the rest
  is chance. Whole pictures: the Fridge got 1.2 to 1.8 ms shorter in all three pairs. On the Yard two pairs were shorter and others were not, as the same player alone differs by 3 ms from run to run.
- Checked: the tests of `real_script` with QuickJS and those of three.js with V8, two new ones among them, Clippy, the eleven pages of `three_pages` (as before except pixels on edges), a match in pictures.
- Not checked: browsers, which get the changes with the next build.

## 2026-12-30: Shaders of three.js pages are prepared while loading

- Cause of the short stops in Bottlefield's matches, measured: nearly all were shaders seen for the first time, such as a drink's first bullet hole. Translating one takes 10 to 14 ms, reading it 7 to 9 and
  building its program for the graphics card 5 to 19, often for two at once.
- `renderer.compile` did nothing. Now it makes the shaders of all things of a scene, also hidden ones, without showing them: at once where the engine listens, else in the next pictures, a few milliseconds each. `compileAsync` does
  it too and also waits for the programs of the graphics card (`FrameStats::preparing`). Programs that no picture needs yet are made on all free threads instead of one per picture.
- Bottlefield (its own repository) uses the warm-up of the game again in builds with V8: all drinks of the match through their first holes, killstreaks, and what mode and drinks bring along.
- Measured with 32 drinks, the same match before and after: the slowest hundredth of the pictures from 46 to 51 down to 26 to 30 ms on the Fridge and the Yard, the slowest one from 91 to 114 down to 56 to 64 ms.
  No shader is made during that match any more, before it were 15 to 20. Loading takes 4.4 to 5.1 s instead of 2.3 to 2.5 s.
- `ShaderMaterial` without one of its shaders gets the usual one, as in three.js.
- Checked: the tests of `real_script` and `real_engine`, those of three.js with V8, Clippy, the eleven pages of `three_pages` (as before except pixels on edges), a match alone and one of two players over the network in pictures.
- Not checked: browsers, which get `compile` with the next build (one new shader per picture there), and loading on slower computers. `three_play` only draws for pictures, so a page that waits for `compileAsync` needs
  many of them there.

## 2026-12-30: Crowded matches of Bottlefield take less time

- Measured with 32 drinks at 1280x720: the Fridge is not slower than other maps by itself. A picture costs about 15 ms of the processor on all of them (the game 6 to 7, its HUD 3 to 4, handing over the scene 3 to 4,
  drawing 4), and the graphics card waits.
- Canvas: a picture that is drawn much smaller than it is comes from halves of it that are made once and kept (`canvas/smaller.rs`), as with mipmaps, and turned pictures have a loop of their own (`Way::Turned`).
  Bottlefield's small map does both in every drawing.
- three.js layer: with V8 and in browsers, a material that stayed the same is now recognized at once, which only QuickJS had. Values of shaders are written without throwaway lists.
- Measured with the shipping player, old and new in turn, matches with the same start and fixed steps (they drift apart later, so runs differ by about 1 ms): 13.8 to 12.8 ms a picture on average over the Yard and
  the Fridge, and the slowest twentieth from 26 to 21 ms. Single free matches differ by more than that and prove nothing.
- Checked: the tests of `real_script` with QuickJS and those of three.js with V8, Clippy, the eleven pages of `three_pages` before (QuickJS) and after (V8): only a few pixels on thin lines differ. A match looks the same.
- Not checked: the browser builds, which get the same changes with the next build, and a comparison with three.js in Chrome.
- Not done: the 6 to 7 ms of the game's own scripts, and short stops when something is shown for the first time (up to about 0.1 s).

## 2026-12-30: V8 in exports, the interface in the Scene tab, tabs in full screen

- 374: games that use three.js are exported with `real_player_fast`, the player whose JavaScript is compiled by V8. The project settings (`fast_javascript`: Auto, On, Off) and the export window have the choice,
  which shows only if a project has scripts in JavaScript or TypeScript. The installer and the packages for Linux bring the program, and `licenses.txt` the texts of V8 and its parts (`installer/v8_licenses.json`).
  The player for Windows in the package for Linux comes from the build on Windows, as there is no V8 for MinGW.
- 375: the Scene tab left out the interface, so a project that has nothing else showed an empty scene. Now it shows in a frame that is the players' screen (`interface_frame.rs`), in 2D and in scenes with
  nothing else by itself, over 3D scenes with a button. Click, drag, right-click, F and dropping parts work there. Buttons from prefabs count as interface now: before, they got handles of the world.
- 376: every tab can fill the window (Shift+F11, a double-click on the tab, or a button at the end of its row) and the whole screen (F11). The Game tab in full screen is only the game. A menu View has it all,
  and assistants have the tool `view_show`. A key or click counts once even if egui lays the panels out twice in a frame.
- The tools above a narrow scene stand in two rows. The last ones were cut off before.
- The first picture of a scene could lack a few objects for a moment on slow processors: how long to wait for programs of the graphics card was decided anew with every one that was finished,
  and the last few counted as something small that a game goes on without. Now it is decided once.
- Checked: every way to give a tab room and to use the interface in the Scene tab, clicked through at 900x640, 1600x900 and 2560x1440 (`--shot <folder> room`), F11 in a real window on Windows, all tests of
  the four touched crates, Clippy. The player with V8 was built with the flags of the installer (no other runtime libraries, no user name). Exported with it, Sky garden and Bottlefield start and show their picture.
  On Linux it builds and starts under WSL.
- Not checked: the whole installer and the packages for Linux with the new program, the changed build on GitHub, full screen of the editor on Linux, and more than one monitor.

## 2026-12-30: V8 for JavaScript on computers, as a choice when building

- 360: `real_script` has the feature `v8`. `js/v8.rs` offers the same `Host` as `quickjs.rs` and `browser.rs`. V8 compiles scripts while they run. QuickJS stays what builds use without it.
- Measured in a window, Yard, 32 drinks, without turbo, one after the other with the same game: 10.5 pictures a second with QuickJS, 65 to 81 with V8 in seven of eight measurements. The second
  start of the new program had 36: the likely reason is the driver, which still prepared shaders. The very first start took longer than the script waited.
- The player grows from 55 to 97 MB. It is not in the installer, the editor or the players for exported games yet: whether it should be is the owner's decision.
- Stops as with QuickJS: calls that take too long (a thread of its own looks every 50 ms), too deep calls, more than 1 GB of objects.
- V8 overwrites the limit of the stack that new isolates get, so `v8.rs` calls `v8::Isolate::SetStackLimit` before every call.
- The finished V8 needs the runtime of C as part of the program. The installer's builds have that already. Others need `--config .cargo/v8.toml`.
- Before it is given away: the licenses of V8 and ICU in `installer/licenses.mjs`, and the player for Windows in the Linux package stays with QuickJS, as there is no V8 for MinGW.
- Checked: all tests of `real_script` with V8 and Clippy. The exported Bottlefield starts without errors. Pictures of Yard, High Street,
  Yacht and Checkout, and a match of two players over a lobby on this computer. The tests of JavaScript with QuickJS still pass. Not checked: Linux, a build with the static runtime of C as the
  installer's, the editor with V8, the other maps, a weak computer.

## 2026-12-30: Matches of Bottlefield with 32 drinks, and full screen for three.js pages

- 360: things of a page that stay the same are compared in Rust (`Still` in `js/maths.rs`). Before, a fifth of the time went into that.
- `requestFullscreen`, `exitFullscreen`, `fullscreenElement` and `fullscreenchange` work in three.js pages. Before, they did nothing, so Bottlefield's switch for it had no effect.
- In Bottlefield (its `tools/real-engine/crowd.js`): when a picture takes longer than one step of the game, bots think and walk once for up to three steps. Their guns keep every step.
- Measured in a window, Yard, 32 drinks, without turbo: 7 pictures a second before, 10 to 12 now. In full screen (2560 x 1440) 9.5. With 12 drinks in a window 38. Most of the time
  is the game's own JavaScript, which is not compiled on computers. 60 pictures a second with 32 drinks need that, or fewer drinks.
- Measure in a window (`real_player`): steps of `three_play` leave out drawing and always are 1/60 s, so they show too little.
- Checked: 20 s of a fight in the old and the new way with three steps to a picture: the same shots, the same way walked, nobody in a wall. Pictures of Yard, Lane and Bar. The tests of the
  three.js layer with new ones. The engine compiles for browsers. Not checked: full screen in browsers, a match over the network with the new steps, the other maps in a window.

## 2026-12-30: The games in browsers with the shaders of 0.7.0, and Glyph Mine at full speed again

- 370: all website games, the race, the showcase of shaders, Sky garden and the player for browsers are built again. The games lie in the website's folder, not uploaded.
- Found and fixed: `prepare_image` asked for the limits of the graphics card and for the time with every letter, sprite and particle of every picture. Browsers take long to
  answer both. Glyph Mine had 40 to 49 pictures a second with WebGPU and now has 144. The renderer remembers `largest_image`, and asks for the time only when an image changed.
- With WebGL, the full look of water and rock comes 8 to 16 seconds after the start. Until then a simpler shader shows them.
- Checked: each of them in Chrome at the size of a phone, with WebGPU and WebGL. Bottlefield's Yacht in Chrome with both, whose sea looks as on the desktop. The render tests.
  Not checked: a real phone, other browsers.

## 2026-12-30: Animations of elements in three.js pages end at their time

- Pages may call `element.animate(…)`. Elements are not shown, so nothing moves, but `onfinish` and `finished` come when it is over (`Animation` in `three/page.js`), with `pause`, `cancel`,
  `finish` and `getAnimations`. Before, the call failed: in Bottlefield that spoiled a picture whenever somebody was healed.
- Checked: the tests of the three.js layer with a new one. Not checked: browsers.

## 2026-12-30: Water, light and fog of three.js pages as in three.js

- 369: found with the new maps of Bottlefield, which came out differently than in Chrome.
- Water and glass that copy the picture so far with `blitFramebuffer` get the engine's own picture of what is behind them (`page_behind` in `shaders/own`, `_behind` in `three/render.js`).
- `AdditiveBlending` adds light with every material (`Material::adds`). Before, black in images was made clear instead, so dim light darkened what was behind it. That imitation is gone.
- Fog of pages grows with the depth ahead of the camera, not with the distance, which had put too much of it at the edges of the view (`fog_share` in `fog.wgsl`). The engine's own fog stays as it was.
- `fog: false` works for plain materials (`Material::no_fog`). Things of pages no longer mirror each other on the screen, which three.js never does.
- Checked: the tests of the three.js layer with three new ones, the drawing tests, Clippy for the three crates, every map of Bottlefield played briefly on the desktop, the Rooftop and the Yacht
  beside the original in Chrome, pictures of Sky garden. Not checked: browsers with the changed shaders (WebGPU, WebGL), phones, Linux, the pages in `games/tools/three_pages`.

## 2026-12-30: Sprites of pages always look at the camera

- 368: a sprite of a three.js page that stayed the same took the short way for unchanged objects, which did not turn it. From behind it was gone, such as the letters above
  the zones of Bottlefield. The short way turns sprites now (`facing` in `three/render.js`).
- Checked: the tests of the three.js layer with a new one, and Domination in Bottlefield. Not checked: browsers, other games.

## 2026-12-30: Bottlefield on the desktop runs faster

- 360: a match on the desktop was slow because of JavaScript, not because of a limit, vertical sync or the graphics card. QuickJS does not compile it. The worst part:
  the game looks for places for its stickers with rays against every triangle of a gun, in its idle time. That took 100 to 250 ms per picture, and the game then tried to catch up.
- `maths.rs` does in Rust what a page does most: copying, multiplying and inverting matrices, following a whole tree of objects (`updateMatrixWorld`), looking for what a camera sees,
  comparing materials, and writing uniforms. `shapes.rs` finds the triangles on a ray. Each says no to anything unusual, and then JavaScript does it, as always in browsers.
- A material that stayed the same is known at once (`isWhole` in `three/render.js`). Everything that a page can change without `needsUpdate` has to be in `ALL` or in `noteWhole`.
- Clang builds QuickJS by what runs most in a game (`games.profdata`, how to renew it: `vendor/rquickjs-sys/quickjs/profile.md`). About a sixth faster in a small test.
- Windows of games make programs for the graphics card on threads now, as the editor did. Something new appears a moment later, instead of stopping the picture (`render_game` in `gpu/frame.rs`,
  `Without` in `pipelines.rs`). Only the start of a scene waits. Drivers remember programs, so this is about the first time on a computer.
- Measured in the Yard, everyone for themselves, a window of 1280 by 720, release build, on the fast cores, turbo off, one run each. Mean time of a picture, before and after:
  2 drinks 23.8 and 11.6 ms, 8 drinks 291 and 26 ms, 12 drinks 218 and 33 ms. Matches differ from run to run. Longest wait for drawing in a match on a first run: 1342 and 46 ms.
  At 2560 by 1440 the graphics card needs 11 ms when each picture is waited for.
- The original in Chrome, same map and number of drinks: 2.9, 4.5 and 3.7 ms for a picture. Chrome compiles JavaScript.
- What is left is spread evenly over the game and the layer, no function has more than a tenth. Much more needs an engine that compiles JavaScript, such as V8. That is for the owner to decide.
- Checked: all tests of `real_engine`, `real_script` and `real_runtime`, three of them new (both ways give the same matrices, places and rays; materials that change after a rest; a game goes on while
  something new gets its program), those of `real_script` also without Clang, Clippy for everything, format, pictures of Bottlefield and Sky garden before and after, Sky garden in Chrome with WebGPU and WebGL.
  Not checked: a real full screen window, other maps and modes, Linux, phones, a slower computer, the editor, the other games, the tests of other crates.

## 2026-12-30: Browsers translate only the ground that a scene shows

- 364: the program for realistic ground knew every road, edge and path. Chrome with WebGL needs time out of proportion for so much code. Now each kind of ground has a program
  that knows its choices: `GroundParts` in `render/features.rs`, in the bits of `PARTS` above the others (still one constant, see below). Shaders ask `ground_road()`,
  `ground_border()`, `ground_path()` and `ground_has_image()`, never the material. Dry ground without ice is always matt, so it leaves out mirror images and clouds.
- Only in browsers. Elsewhere all ground shares one program, as before.
- When ground gets wet, it keeps its detail and only mirrors the sky once the new program is there (`wet_or_dry` in `pipelines.rs`).
- Measured in Chrome with WebGL, on the same fast core: 15 to 16 s before, now 4 to 5 s for dry ground, 6.5 s with puddles, 8 s with ice. In Coin rush, one run each:
  24.3 s before, now two programs of 5.6 s each, and the detailed ground is there in the menu already.
- Open loop limits changed nothing: the loops were not the reason.
- Checked: all tests of `real_engine`, two of them new (every road, all edges and shapes against the shared program, without any difference; ground that gets wet), Clippy, format,
  Coin rush in Chrome with WebGL and WebGPU. Not checked: phones, the other games (none is rebuilt yet), `web/check.mjs`, tests of other crates.

## 2026-12-30: QuickJS is built with Clang on Windows

- 367: `vendor/rquickjs-sys` is a changed copy of the library with QuickJS, put in place by `[patch.crates-io]`. On Windows its `build.rs` looks for `clang-cl.exe` and takes it.
  Without one, Microsoft's compiler builds it as before. Every change is in its `CHANGES.md`. `QUICKJS_WITHOUT_CLANG=1` builds without Clang, to compare.
- Its `DIRECT_DISPATCH` (each instruction jumps straight to the next one) works with Clang on Windows now. Numbers with a fraction are compared at once, not in a slow function.
- Start of a match of Bottlefield in the Yard, slowest step. Debug build, two runs each: Microsoft 6.8 and 7.4 s, Clang 6.1 to 6.5 s, with the comparisons 5.6 and 6.1 s.
  Release build: 6.5 and 6.6 s before (measured the day before), now 5.6, 5.7 and 5.8 s. That is about an eighth, less than the 20 to 28 percent of the small test: a part of the start is no JavaScript.
- Garbage collection is not the cause: it took 5 ms in all of it. The time is spread over the interpreter, with no single place that stands out.
- `installer/licenses.mjs` lists copies in `vendor` like other libraries.
- Checked: all tests of `real_script` with Clang, one of them new for comparisons; Clippy, format, the picture of the match, the list of licenses. The same tests
  without Clang, and the match played with it. On Linux only the copy itself was built. Not checked: the engine on Linux, whether GitHub's Windows machines have Clang (they fall back if not), the installer, all other tests. Browsers do not use QuickJS.

## 2026-12-29: Pages work on whole shapes outside JavaScript on computers

- 366: a match of Bottlefield began with a standstill, behind its loading picture. All of it is the game's own JavaScript building the map, spread over many functions. QuickJS does not
  compile it. `shapes.rs` now does the loops over all points of a shape in Rust: moving, normals, bounds, `toNonIndexed`, `mergeVertices`, and what is handed to the engine.
  `$engine.shapes` returns `false` for what JavaScript has to do itself, as always in browsers. A test compares both ways.
- `prelude.js` looks for imports without a pattern over all of the code.
- Bottlefield's `slice.js` joins corners with `mergeVertices` (only where nothing compiles scripts) and tests boxes with its sums done once.
- Measured in the Yard, release build, two undisturbed runs each: the long step 7.9 and 8.7 s before, 6.5 and 6.6 s after, the picture after it 0.9 s or more before, 0.6 s after.
- What would help next: QuickJS built with clang and its `DIRECT_DISPATCH`, which the C compiler of Microsoft cannot do. In a test of its own that was 20 to 28 percent
  faster in all JavaScript. It needs a changed copy of `rquickjs-sys` in the repository, and the Microsoft compiler as a fallback.
- When measuring, give the program several cores: a worker that shares the only one makes the page look slower.
- Checked: all tests of `real_script`, Clippy, format, a picture of the match on the desktop, 20 seconds of match in Chrome with WebGL without a mistake.
  Not checked: WebGPU, phones, Linux, the games of the website, `web/check.mjs`, all other tests.

## 2026-12-29: Web workers for pages

- 365: `new Worker("file.js")` works in pages. In browsers it is the browser's own worker, started with the script from the project (`three/workers.js`). On computers it
  is a thread with a QuickJS of its own (`worker.rs`, `three/worker.js`), with timers, `importScripts`, `OffscreenCanvas` for flat pictures, `fetch` and `WebSocket`.
- Messages are copied as in browsers (`three/packets.js`): lists, objects, maps, dates, bytes, also what leads to itself. The page hears of them in its next frame.
  Mistakes reach `onerror` with file and line. `terminate` and the end of the page also stop a worker that never ends by itself.
- `Blob` and `URL.createObjectURL` exist on computers now, as far as workers need them. Events are in `three/events.js` and canvases in `canvasOf` of `three/canvas.js`,
  because pages and workers both have them.
- Bottlefield brings `skin-paint.js` along and paints its ready-made skins in the menu again. In Chrome, one run with WebGL and one with WebGPU, 20 seconds of match each: the worker painted
  all skins without a mistake, and after the first 1.5 seconds of the match only one picture took longer than 90 ms (96 and 99 ms, about when the measuring ended).
- On the desktop a skin takes 1.7 to 4 seconds, because JavaScript is not compiled there. This happens beside the game now.
- Checked: all tests of `real_script`, Clippy, pictures of the match in Chrome and on the desktop. Not checked: phones, Firefox and Safari, Linux, `web/check.mjs`, all other tests.

## 2026-12-29: New shaders of pages take turns

- 362: the pauses during a match in the Plant were new effects (splashes, crushed cans). The shader of each was read, checked, read again for shadows
  and handed over up to four times, for all that were new in one picture.
- In browsers a picture now has time for one new shader (`three/programs.js`). What waits comes with one of the next pictures, also if the page draws only once.
  `compileAsync` waits for it, and pictures that are taken once, such as icons, never leave anything out.
- `OwnModules` in `pipelines.rs` makes a program only when something asks for it, so what casts no shadow is not read a second time.
- Measured in Chrome with WebGL, one run each: after choosing the map 0.25 s instead of 1.4 s of standstill, right after Play at most 165 ms instead of 292 ms, and
  later 4 pauses over 90 ms instead of about 13. With WebGPU 4 of them after the start.
- What is left: the game paints the skins of weapons in a web worker, which pages here do not have, so it paints them in between (up to 0.3 s).
- Checked: tests of `real_engine` and `real_script`, Clippy, pictures of the menu and the match. Not checked: phones, the games of the website, `web/check.mjs`, all other tests.

## 2026-12-29: Starter games are downloaded

- 267: the finished games and the files of the preset Realistic room are not in the editor any more (`templates/starters.rs`). `build.rs` writes down their names, sizes
  and checksums. When a project is made from one, the editor gets the files from the folder `games` of this repository on GitHub: from the tag of its version, else from
  `main`. No repository of their own, so nothing exists twice (decided by the owner). The debug editor went from 177 to 96 MB.
- In the hub the size is on the picture, the button says "Download and create", the opening screen shows how much has arrived and can be cancelled. What arrived
  is kept with the files of the library, so the next time needs no internet. An editor built from source takes the files from `games` next to it.
- The tool `project_create` waits for the download without stopping the editor.
- `curl --parallel` got stuck in a test, so files come one after the other over one connection. A download that brings nothing for 25 seconds is ended.
- Pictures of the editor wait until the views are drawn. Since views stay empty until their programs are made, the first picture of a large scene was empty.
- Checked: all `real_editor` tests, Clippy and format. In a copy of the editor outside the repository with an empty store: Race and Realistic room chosen, downloaded, cancelled, downloaded, opened, played and made
  again, in four window sizes, and without a connection. All files of all starters are the same on GitHub. Not checked: Linux, a slow connection, the download
  through `project_create`, the release build.

## 2026-12-29: Shaders of pages leave out what the scene does not have

- 363: most of the time that Chrome needs for a large shader of a page went into clouds, water, mirror images and bounced light, also where there are none. In one of
  them, leaving out these four took it from about 2.9 to 1.0 seconds. The lamps alone, which the entry below suspected, are about 0.9 of the 2.9.
- `render/features.rs` says what a scene has, and `PARTS` in `shaders/frame.wgsl` leaves the rest out. When something comes later, the old program is shown until the
  new one is there (test `a_page_learns_about_clouds_when_they_come`). Only in browsers, and only for programs of pages.
- `PARTS` has to be a single constant: wgpu's cache of programs for WebGL takes several of them in random order, so the same program was made two to four times.
- Not for the engine's own programs: they begin during the start screen, before sky and water are loaded. Landscape made many of them twice, and its snow and water got
  their full look later (by 31 instead of by 22 seconds). Now it makes as many as before.
- The Plant in Chrome with WebGL, one run each: the countdown came between 7.3 and 9.6 seconds after Play, with the player before between 10.7 and 12.9.
- Checked: `real_engine` 151 and `real_script` 88 tests, Clippy and format, the Plant with WebGL and WebGPU, Landscape with WebGL. Not checked: phones, the games on the
  website, `web/check.mjs`, all tests of the workspace (before the next push).
- Open: the realistic ground still takes Chrome 22 to 32 seconds, with its simple look until then.

## 2026-12-29: Large maps of Bottlefield load faster

- After Play the page stood still for 13 seconds in Chrome with WebGL. That was the limit of ten seconds for programs from earlier that day: the program of
  `Surface::Ground` takes Chrome 22 to 32 seconds, and taking it before it is done makes the page wait for the rest. The limit is out of `aside.rs`. Until a program is
  done, the ground shows its simple one, as before.
- Canvases of pages paint row by row (`js/canvas/rows.rs`): pictures in their own size or only stretched, gradients along a line, plain areas. Shadows blur only their
  opacity. `real_script` is built for size in browsers, so such loops must need little for each pixel. A test compares all brushes, four ways to mix, covers and
  clips with the way pixel by pixel: at most one step of 255 apart.
- The Plant in Chrome with WebGL, old and new player right after each other: the longest standstill after Play 19.1 and now 2.4 seconds, the countdown is seen after about 31 and
  now 14 seconds. In profiles, the game's own start took 4.8 and now 2.6 seconds, painting 2.6 and now 0.75 of them.
- Checked: `real_script` 88 and `real_engine` 150 tests, Clippy and format, the Yard with WebGL, the Plant with WebGPU. Not checked: phones, the games on the website,
  all tests of the workspace (before the next push).
- Open: about 9 of the 14 seconds are waiting for some ten shaders of the page, which take Chrome 7 to 9 seconds each while they are made at the same time. In one of them, leaving out `shade` (the light of lamps)
  saved more than half, and no other function helped (a rough measurement, one run each).

## 2026-12-29: Why matches never began, and game shaders without unused engine code

- 359: the limit of ten seconds in the entry below was not the cure. Two runs that stayed at "Getting the match ready" were caught with a player that names what it
  waits for: bottles of glass with a full shadow. They cast it like a solid thing, and `gpu/stats.rs` asked whether the program for the solid look is ready, which
  is never shown and so never made. While such a bottle moved, something was missing in every picture. Now the program counts that the shadow is drawn with.
  The new test `what_only_a_shadow_uses_is_not_missing_for_long` failed before, with one missing in each picture. The limit itself did harm and is out again, see the entry above.
- 361: `shaders/needed.rs` leaves out of a game's shader what it does not use of the engine. On Windows, reading one takes 11 to 15 ms instead of 38,
  and those for depth 4 to 5 ms.
- Checked in Chrome, one match after the other: four of the Plant and three of the Yard with WebGL all began, two of the Plant with WebGPU too. Memory of the Plant with
  WebGL is 610 to 650 MB (before up to 890). Its longest pause in the match was 0.26 to 0.81 seconds in three runs (at noon 0.7 and 0.9, at the start 3.2).
  `real_engine` 150 tests, Clippy and format are fine.
- Open: pauses of up to 0.8 seconds in which no program was made, so their cause is another one. The speed of this computer differs much between runs: with WebGPU
  the Plant had 91 to 140 pictures a second in the morning and 12 to 90 now, and the older player was slower still a minute before. Compare only runs made right after each other.
- Not checked: phones, the games on the website with the new player, all tests of the workspace (before the next push).

## 2026-12-29: Shorter pauses with WebGL, and matches that never began

Bottlefield's Bottling Plant in Chrome with WebGL stood still for up to 3.2 seconds when new things came into view. Causes, all in the engine:

- The memory of a browser game grew 64 KB at a time, and each step costs Chrome milliseconds in a large game. `memory.rs` lets it grow in large steps.
- With WebGL, each shader file was read five times, now twice. Of those that nothing shows yet, one per picture (`own_shader.rs`, `pipelines.rs`, `gpu/programs.rs`).
- The light of the sky was calculated anew whenever something without a sky was drawn in between, such as the portrait. It is remembered now (`gpu/surroundings.rs`).
- Found on the way: a match sometimes stayed at "Getting the match ready" forever. Chrome kept answering that a program is not finished, and `aside.rs` waited without a limit. After 10 seconds it takes the program anyway, one at a time.

Checked in Chrome: in two runs of the Plant the longest pause was 0.7 and 0.9 seconds, and the slowest two seconds had 24 and 9 pictures a second (before: 3.2 seconds, 5 a second). With a Chrome that always answers "not finished", the old player hangs and the new one starts. The Yard runs with WebGL, the Plant with WebGPU too. `real_engine` 147 tests, Clippy and format are fine.

Not checked: phones, the games on the website with the new player, all tests of the workspace (before the next push). Why Chrome answers that way is not known: it was only seen in runs with more than 100 pictures a second. About six seconds with short pauses are left in the Plant, while new shaders arrive.

## 2026-12-29: Several maps for Bottlefield, and copies of scenes

- Scripts: `scene.names` lists the scenes of a game, `scene.add` puts the objects of another scene into the one that runs, in all languages and nodes.
- Editor: a right-click on a scene under Assets offers "Make a copy…", and the tool `scene_new` has `copy_of`. Names in dialogs can be typed at once,
  without a click into the field first. Pictures: `--shot <folder> copy`.
- Bottlefield (its task 3796): every map is a scene of its own, chosen in the game's menu. A copy of one that is changed in the editor is a map too, also over
  the network: a guest gets the map of the host. In are the Recycling Yard, the Bottling Plant, the Back Bar, the Fridge and the Cellar.
- Checked without a window: each of these maps has the same walls, pickups and hiding places from its scene as from the game. A match in the Plant, the Bar and an arena
  made in the editor, two players on that arena, the menu on low and on narrow screens, and that changed scenes stay when the project is built again.
- Found in Chrome and fixed (357): any removed object with a script emptied the page of the three.js script that still ran, so the small portrait filled
  the screen. Now only what belongs to the script that goes is taken away. Played after that in Chrome: the Yard with WebGPU and WebGL, and the
  Plant chosen in the menu with both. With WebGL the Plant stood still for seconds at times (WebGPU: over 100 pictures a second), see the entry above.
  Not checked: phones, the other three maps in browsers, two players in browsers.

## 2026-12-29: A whole new map for Bottlefield, and HTML of pages

- Bottlefield (its task 3794): the scene also has the floor (size and material), the fence, start places of teams, and the crane's hook. A script on
  the group of start places says whether drinks who play alone start anywhere. More materials to build with, such as grass and tiles.
- Engine (356): `innerHTML` of a page in `three/page.js` makes elements, once somebody looks at them. Before, scripts that change the first or last child
  stopped with an error. In Bottlefield a team match froze as soon as one could hop on a rolling teammate. Its hint shows in the match now.
- Checked without a window: the unchanged Yard is as before, with the same start places. A small arena of grass made in the editor, played alone and in
  teams with bots. The tests of the three.js layer. Not checked: browsers (their player has to be built again), phones, a network match on such a map.

## 2026-12-29: Bottlefield's map is a scene

- In Bottlefield's repository (its task 3793): `tools/real-engine/build.mjs` writes the Yard as a scene, with a prefab for each part, and the game builds its
  map from it. Boxes can be moved, turned, copied, resized and deleted, parts everything but resized, and the Sun turns the game's sun too.
  What blocks the way turns in quarter turns. A changed scene stays when the project is built again (`BOTTLEFIELD_FRESH_MAP=1` gets the original back),
  and players only meet others with the same map. The moving crane, the floor and the places where drinks start stay in the game's code.
- Checked: walls, breakables and pickups are where they were, to a centimeter. A map changed in the editor, played there without a window, and in Chrome
  with WebGPU and WebGL. Not checked: other maps, phones, a network match on a changed map, how bots find their way on one, turning the Sun.

## 2026-12-29: Bottlefield's menu chooses the mode

- In Bottlefield's repository (its task 3791): the menu of the Yard has the mode (free-for-all or teams) and how many drinks play, by mouse and
  keyboard, and keeps the choice. Teams are two mixed sides. The game's other modes need their markers in `hud.js` first (3792).
- Checked without a window: host and guest in one team match up to the win and its end card, alone against bots, the menu at five sizes.
  Not checked: this menu in browsers, on phones, and a win of one's own side.

## 2026-12-29: 0.7.0 is prepared, not released

- Taskitty 354: the version number, `.github/release-notes.md`, a card about fake 3D on the front page, and all website games built with 0.7.0.
  Still to do, each with the owner's OK: push both repositories, upload the games (`publish_games.py`), the tag `v0.7.0`, `update.mjs` after the release, a deploy.
- Bottlefield (its repository, 3789): host and guests wait until the whole map shows, and the bar at the top shows sides in team matches.
- Checked: every website game, the race and the showcase of shaders in Chrome at the size of a phone, with WebGPU and WebGL. All tests and Clippy.
  Not checked: the installer, a real phone, other browsers.
- Found and fixed (355): things with shaders of their own were black or white in browsers for seconds at a first start. The small stand-in did not
  know the shader file. Now `fs_own_simple` runs its `surface` with simple light until the large one is ready. A test acts like a browser, and Chrome
  shows all colors from the first picture on, with WebGPU and WebGL. A shader that a driver refuses still gets the magenta squares.

## 2026-12-29: Games can wait until everything shows

- Bottlefield began in Chrome while its ground and houses were still missing. `FrameStats.missing` counts what the picture leaves out for now:
  things whose shaders are made ready, and large meshes and images on their way to the graphics card.
- `renderer.compileAsync()` of three.js pages waits until it is 0. The assistant's report about speed says it too.
- Scripts can run several times between two pictures, for example after a long load. So it counts pictures of the screen (`FrameStats.pictures`), not frames of the page and not pictures that cameras draw onto images.
- Checked: tests for all of it, and Bottlefield in Chrome with WebGPU and WebGL: a loading picture until the whole map is there, then the countdown.
  Not checked: phones, other browsers, and players who join over the network (the game does not wait there).

## 2026-12-29: Tone mapping also for things without light, in three.js pages

- Bottlefield's bullet holes, signs and sparks were too bright: `MeshBasicMaterial` ignored the tone mapping of the page. Now `toneMapped` counts
  there too (`tone_mapped` of a material), also with shaders of the page. Games of the engine itself look as before.
- Bottlefield (its repository): a scoreboard while Tab is held (3782), and its interface fits narrow windows.
- Checked: `fades`, a new page in `games/tools/three_pages`, has the colors of Chrome within a few steps of 255. A match played: aim, shoot,
  reload, change the gun, pause, leave. Tests of the engine, scripts and runtime.

## 2026-12-29: One side of a 2D sprite can be the other one mirrored

- 352: **Mirrored** also for 4 and 8 sides in 2D projects: only the right sides are photographed, and the clips of the left ones show them
  mirrored (`mirrored` of a clip). Sprites from before stay up to date. Fake 3D had it already.
- Checked: tests, both sides in the window, smooth, normal map and pixel art. Not checked: in a played game.

## 2026-12-29: Sprites with few sides look right from above

- 351: in 3D projects, 4 and 8 sides also take pictures from three heights above, up to straight above. Before, a car that was seen from above
  showed its front as if it stood upright. Sprites made before get them with a click on **8 sides**.
- `squeeze` moves the lower edge too, so they do not seem to float. "4 sides" and "8 sides" stay chosen when they are mirrored.
- Checked: a car beside its model from fifteen views, tests of the engine and the editor. Not checked: browsers.

## 2026-12-29: Sprites with several sides can stand still, and squeeze between their sides

- Taskitty 349: `turns: false` of `Standing` was ignored by sprites with `SpriteViews`. Now they stay as the object is turned and show
  their front, from behind their back, and throw the shadow of a flat picture.
- 350: `squeeze` of `SpriteViews` fits the width of the picture (and its height with several heights) to where it is seen from. New sprites with
  4 or 8 sides start with it. Not with `smooth`, which moves everything already.
- The selection frame of such sprites is as large as the object.
- Checked: tests, pictures from eight angles, frame, switch and slider in the open editor. Not checked: browsers (a shader changed: rebuild the games).

## 2026-12-29: Cars come back from the water

- Taskitty 348: a car of the kart starter that sinks makes a splash and is back on land after a moment, where it stood about a second before.
  Before, it went on under water, and phones had no button for it. `kart` in Lua, TypeScript, JavaScript and C#, with the field `sinks`.
- The race keeps its count of the way when a car is put somewhere else, also with Restart.
- Checked: karts in the pond in Lua, JavaScript and C#, the race to its end with a dip, pictures of driving into the sea. Not checked: again in a browser.

## 2026-12-29: The website games with the new shaders

- Taskitty 347: all games of the website are built again and lie in its folder. Not uploaded.
- `web/check.mjs` can drive the race too. `web/chrome.mjs` waits until Chrome let go of its folder: 360 of them had stayed in the temporary folder.
- Checked: each game, the race and the showcase of shaders in Chrome at the size of a phone, with WebGPU and WebGL. Not checked: a real phone, other browsers.
- Found: a car that drives into the water stays there (Taskitty 348).

## 2026-12-29: A guide for contributors

- Taskitty 346: `CONTRIBUTING.md`, linked in the README. Contributors test only the crates they changed, GitHub tests on Linux, we test on Windows.

## 2026-12-29: Pull request 2 is merged locally

- Taskitty 344. The three conflicts: smooth cameras (`shell.rs`, `window.rs`) and the depth of fake 3D sprites (`pipelines.rs`) are now
  inside the new structure. The wait for the display is in one place, `wait_for_turn` in `window.rs`, and also counts for Linux.
- Checked on Windows: tests of the editor (without those of the presets), the runtime and the engine, the editor with a kart project,
  playing, "Import" while the window for files is open, an export and its game, the repaired path in `.mcp.json`. On Linux: it compiles.
  Not checked: running on Linux after the merge, macOS, browsers.

## 2026-12-28: Much less waiting for builds

- Taskitty 343. After a small change the editor is ready in about 20 seconds instead of over 6 minutes. What it was:
  - Every `-p` builds the libraries and the whole engine again with other features. So programs are built without `-p` (`cargo build --bin real_editor`).
  - Incremental builds had been switched off by the assistant, and its builds had the priority "Idle" (`nice -n 15` in Git Bash), which Windows holds back.
  - `cargo test --workspace` also builds all examples, which have no tests. `cargo quick` (in `.cargo/config.toml`) leaves them out.
  - The linker that comes with Rust joins programs faster (`rust-lld.exe`, same file).
- Checked: builds on Windows. Not checked: the installer and GitHub with the new linker.

## 2026-12-28: The race, a showcase of shaders, textures to compare

- Taskitty 328: `games/race`, three laps against others in which every car, tree and rock is a sprite with pictures from all around. L or the buttons at the top change
  between smooth, the looks of old games, and the models. The editor makes it from the starter Kart (`--shot <folder> "race project"`), then
  `python games/tools/race/build.py <folder>` copies it and writes the list of files in `real_demos/src/race.rs`. It is a finished game in the hub.
  Fans and rocks are flat pictures: from all around they took most of the memory.
- Taskitty 341: `games/custom_shaders` has two places now. The new one shows comic dots, crossed lines, a planet, a portal, a hologram, a statue that burns away, foil
  and a shield with rings where it is hit. The bar stayed. New scripts `shield.lua`, `statue.lua`, `buttons.lua`. The guide explains three of them.
- Taskitty 342: the front page compares the textures as pixel art, stylized and realistic, with two lines to drag. The example `balls` draws pixel art from
  images of 32 pixels, or one did not see the pixels.
- Checked: the race from start to end by a bot, all three looks, pause and result. The shaders in a wide and in a phone's window, with clicks. The page in the
  widths of a computer and a phone, and dragging. Not checked: a browser with the new games, a real phone, the smooth cameras in a window by hand.

## 2026-12-28: Smooth cameras, pixel-perfect 2D, curbs, chipped paint, roofs of sprites

- Taskitty 339, choppy cameras. 60 pictures on a display with 143 Hz stayed on it for two or three of its turns, never equally long. The frame limit is now the
  nearest even fraction of the display's rate (`pace.rs`, `even_rate`), games step in even times (`Steady`), and on Windows a picture waits for the display.
  The editor drew only 30 and then 5 pictures a second while a key was held, stopped at the edge of the screen, and started and stopped at once. Now the mouse is
  caught while the view turns, its raw movement counts, and flying speeds up and slows down softly (`camera.rs`). The orbit camera of the presets glides too (`softness`).
- Taskitty 340, pixel-perfect 2D: `Camera.pixels_per_meter`. The scene is drawn one to one and enlarged by a whole number (`PixelGrid` in `render/scene.rs`,
  `fs_finish`). The camera stands on whole pixels of the art, and the enlarged picture moves by pixels of the window. `Camera::in_window` tells scripts and texts what
  is really shown. The 2D presets have 16. In ASCII and in the scene view of the editor it does not count.
- Taskitty 337: the red and white stones beside the kart track were boxes that overlapped. Roads have the sides `Curbs` now, one strip that follows the bends.
- Taskitty 338: chipped paint of drums was raised instead of deeper, so the light fell on its wrong side (`Shape::bare_spot`).
- Taskitty 336: roofs of fake 3D sprites had holes in front of water. A picture taken from another angle said "nothing here" along its outline with full trust (`views.wgsl`).
- At a sharp bend the inside of the road is one corner now (`Row::inside`). Its rows were cut off one by one, which left a slit with grass in it.
- Checked: tests for the frame rate, the pixel grid and the curbs, and pictures of each. Not checked: the cameras in a window by hand, a browser, a phone.

## 2026-12-28: Sprites turn to the camera in 3D projects

- Taskitty 334: sprites made with 1, 4 or 8 sides were for 2D games only. In a 3D scene they stood still, and nothing chose their side.
  Now **4 sides** and **8 sides** in a 3D project are `views` from one height, and a new sprite from 1 side gets the component `Standing`.
  Sprites made before that keep what they are: choose the sides again and make the images.
- Up to 8 sides change at once (`FEW_SIDES`), because blending bent them. They have no shadow of their own on themselves, which was a hard patch.
- Checked: a van with 1, 4 and 8 sides, chosen with the mouse and put in its place, seen from four sides
  (`cargo run -p real_editor -- --shot <folder> "fake 3d few"`). Not checked: a browser, a phone.

## 2026-12-28: The pictures of fake 3D are compressed

- Taskitty 331: smooth sheets of sprites from all around were compressed on the graphics card only if their size happened to divide by 4. Now each
  picture is as wide and high as a multiple of 4 (`BLOCK` in `real_sprites/src/studio.rs`), so all of them are, and no block mixes two pictures.
- Their normal map, with the depth in alpha, is never compressed (`Purpose::Depth`): blocks were off by up to an eighth of the depth at edges.
  It has a quarter of the pixels, so a sprite takes two fifths of the memory. Pixel art stays exact.
- The window and the tool `scene_fake_3d` estimate the memory for that. Sprites made before have to be made again to get smaller.
- Checked: a real sheet, original and compressed on top of each other. Render tests for the memory, and that a sprite shows the right picture and
  faces the camera from all sides and from above (Taskitty 334).
  The jump and run starter as Small takes 104 MB of images while it plays. Its sheets alone would be 234 MB without compression, and are 93.
  Not checked: a browser, a phone.

## 2026-12-28: Fake 3D sprites have true depth

- Taskitty 333: every pixel of a sprite from all around gets the depth of the place it shows (`frag_depth` in `surfaces/views.wgsl`), in the
  picture, the scene depth and the shadow map. So things stand on sprites, stick into them, and throw shadows on the right place of them.
  The sprite no longer moves toward the camera. `before_ground` keeps its lower edge out of the ground it stands on.
- Pixel art keeps depth in the alpha of its normal map now too. Its pictures are shown as they are, so what one stands on stays 3D in
  Pixel art and Old games, and platforms over 5 m in every look (`Group::suit`, `STANDABLE_LARGE`).
- Sprites seen from close by are no longer cut off so early (`MOST_GROWN`).
- Checked: a figure, a barrel and a coin on a platform from four heights, smooth and as pixel art, beside the models. A render test. Chrome with
  WebGPU and WebGL (`"fake 3d web"`). 60 sprites over each other took as long as without depth on this computer.
  Not checked: a phone. The games of the website were not built again with this shader, which has to happen before the next upload.

## 2026-12-28: Desktops on Linux no longer say that a busy game or editor does not respond

- An exported game was silent for seconds at every start, because its first scene is built in one go, and at the first start also
  because of the programs of the graphics card. The editor was the same with a large project.
- On Linux, the window has a thread of its own now (`window/front.rs`). It hears what the system says and passes it on. All else stays on
  the main thread, because scripts belong to one thread. `Front` is what stands behind a window: the game's `Runner` and the editor's
  `Shell`. On Windows, macOS and in browsers, both hear the system themselves as before.
- An editor that closes while programs are still being made takes its window away first and ends when they are done.
- What it does not change: a large scene takes as long as before, and the start screen stands still meanwhile.
- Checked: on Hyprland, Landscape and Crate crash exported, first and later starts, closing while busy, keys, fullscreen, also on X11.
  Landscape in the editor: first start, playing, the window for Export, an export, closing early. Longest silence 1.5 seconds, which is
  how often the system asks. The programs for Windows and browsers compile.
  `two_players_talk_both_ways_and_one_leaves` of `real_net` fails now and then here, in code that this does not touch.
  Not checked: running on Windows, on macOS and in browsers.

## 2026-12-28: The editor answers while a window of the system is open, and projects find the engine

- "Export…" opened the window for the folder on the thread that also answers the system. After about five seconds Hyprland said that
  the editor does not respond, although it only waited. All six buttons that open such a window go through `choosing.rs` now: the
  editor goes on drawing, and says that something has to be chosen in the other window.
- The export itself runs beside the editor too, which matters with C# scripts. So do `project_export` and `world_build` of an assistant.
  Still on that thread: `sprite_make`, `sprite_set` and `scene_fake_3d`, which wait for the pictures.
- The first start after an update, or with a new graphics driver, made all programs of the graphics card in one frame. One alone took 12
  seconds here. `Renderer::hurry` lets threads make them: a picture waits 60 ms for them, and is left out as in browsers if that is not
  enough (`is_waiting`). The picture of the project stays until the scene is ready. Only the editor does that. Pictures for assistants and exports wait for everything, as before.
- "Set up for this project" renews what is there: the path in `.mcp.json`, and the engine's part of `AGENTS.md`, which has a beginning
  and an end now. Old notes that nobody changed are recognized and replaced. What the user wrote stays.
- A project from another computer gets the path of this one when it is opened. `real_editor --set-up <project folder>` does what the
  menu does, and `engine.txt` in the settings folder says where the editor is, so that an assistant can repair it alone.
- Checked: on Hyprland with a project of a user, before and after. With the window for the folder open for 20 seconds, and at a first
  start with an empty store of graphics programs, the system no longer asks. Playing right after it, an export for Linux, `--set-up`
  twice, a project with the path of a Windows computer. All tests but one, clippy, fmt. `objects_become_pictures` of `real_sprites`
  fails now and then on this graphics card, also without these changes: 345 pixels differ, and 287 may.
  Not checked: Windows and macOS.

## 2026-12-28: A whole scene as fake 3D

- Taskitty 325: **File**, **Scene to fake 3D…** (tool `scene_fake_3d`) lists what is in the scene, those that look alike in one line, suggests
  sprite, flat picture or 3D for each and says why, and takes the pictures. Smooth, Pixel art or Old games. Code: `sprites/scene`.
- The objects stay. Each gets the component `Fake3d` (`real_runtime/src/fake_3d.rs`): its meshes get the marker `Unshown`, and the sprite is a child
  without a name, or `find("Car")` in a script found the sprite. If a script rebuilds the model, the model is shown again.
  `style.set_fake_3d(on)` switches in a game, and a button above the scene view in the editor.
- Plants that differ only in size share pictures. Small things get fewer pixels. The memory is estimated before, and large scenes begin with
  Small. The starters adventure, platformer and kart needed 156, 193 and 348 MB as Small, against about 10 as 3D, and had a quarter to a half of
  the triangles. That was measured before platforms and other things one stands on stayed 3D, which takes less memory and leaves more triangles.
- Things one can stand on stayed 3D at first. See the entry above.
- Checked: a village and three starters before and after, also played. The window from 430 to 2560 wide. Undo, going back, switching, all looks.
  Not checked: a browser or a phone, and whether it is really faster there (329).
- Not in it: a background taken with its depth for a fixed camera (332).

## 2026-12-28: Fake 3D

- Taskitty 323: **Turn into 2D…** has **Fake 3D** beside 1, 4 and 8 sides. It takes pictures from all around and from several heights,
  also of animations, and the prefab gets the component `SpriteViews` (`render/views.rs`), which shows the fitting one. Smooth or in hard
  steps, pixel art, mirrored sides, with sun, lamps and a shadow. `sprite_set` has `views` for assistants.
- How: the alpha of the normal map holds the depth of each picture. `surfaces/views.wgsl` follows the line of sight through up to four
  pictures until it meets the object. The steps are only taken inside the box around the object. In even steps over the whole depth
  they jumped over corners, and the outline had notches.
- `object_change` replaces a component as a whole, so `SpriteViews` needs all its fields there. Scripts change single fields.
- Limits: an image is at most 4096 pixels wide, the first camera decides the view, no reflections, two of them cannot stick into each
  other, and what no picture shows (under a car, between the legs of a runner) is guessed and looks soft from close.
- Checked: beside the real van from all sides, close, at night with a lamp, as pixel art, mirrored, with hard steps, and exported in Chrome
  with WebGPU and WebGL. The window from 430 to 2560 wide. Not checked: how fast many of them are, a phone.
- Missing: the race with sprite cars (GAME-33).

## 2026-12-28: Start from a finished game

- Taskitty 327: the page for a new project has **Start from**: a preset or a finished game. A finished game is a copy of a folder in
  `games`: Landscape, Gem digger, Meltdown, Coin rush, Glyph Mine, Crate crash, Coin party, Sky garden, Custom shaders, Interface parts.
  `build.rs` puts them into the editor (about 20 MB). Assistants use `finished_game` of `project_create`.
- Landscape is new as a project (`games/landscape`, written by the example `landscape_files`). The one on the website is still the
  Rust example `shaders`.
- Not offered, because they are written in Rust and not projects: Car maker, Ship maker, Knockdown, Platformer.
- Checked: each was made and played in the editor, and a test copies and runs them all. The hub from 640 to 2560 wide. Landscape in both
  styles, its menu, and as a phone both ways. Not checked: exporting these copies, a real phone.

## 2026-12-28: Pages for three.js make their own sound

- Taskitty 324, for Bottlefield (3778), which calculates all its sounds. `AudioContext` and its nodes are in `three/sounds.js` (names of
  browsers) and `real_audio/src/graph` (the work, in the thread of the device). Its rows of numbers are explained in `graph/mod.rs` and
  must fit `sounds.js`. In browsers, the page gets the browser's own, which only follows the page's volume and ends with the game.
- Missing: `AudioWorklet`, microphones, `<audio>` elements inside a context, `HRTF`.
- Checked: every sound of Bottlefield calculated here and in Chrome. Filtered noise is the same to a few percent, and all but two are
  as loud within 1 dB (the largest difference 1.9 dB). One sample at full volume before a planned change made a click: fixed. Tones begin up to 3 ms differently, because Chrome lets a changed value begin only
  with its next 128 samples. 25 sounds a second cost about 7% of one core in a debug build. A match of the Yard played without a
  window, and exported in Chrome with WebGPU and WebGL. A quiet tone ran three seconds on the real device without falling behind.
  Nobody has listened to it by ear yet. Not tried on a phone or on Linux with sound.

## 2026-12-28: The realistic room is a starter project

- Taskitty 321: game type "Realistic room" in the hub and for assistants, only in 3D and first person, in every written language. It is
  the room of Quiet room (`build.rs` puts its files into the editor, which gets about 37 MB larger), with `walk` and `first_person`.
- Taskitty 322, a bug of 0.6.0: bounced light was missing while a game played in the editor, because `Live::play` did not hand
  its files on. Exported games were right. A test plays the room and looks for its light.
- Checked: made and played in the open editor, walked in Lua, JavaScript, TypeScript and C# by tests, phone both ways, the hub in 2D
  and 3D, exported for browsers with the installed 0.6.0 and walked in Chrome with WebGPU and WebGL. Exported for Windows, but that
  program was not started. Not tried on a real phone.

## 2026-12-27: The website has a repository of its own

- Taskitty 311. A-Real-Engine-Website, in the folder `a-real-engine-website` next to this one: `site/` goes online, `tools/` has the
  scripts. It begins with one commit; what was before is in the history here, which was not changed. So a full clone is as large as before.
- `docs/` and the README show their pictures from arealengine.com. The fonts of the editor and the icon for Linux are in the engine now.
- Checked: all pages built there are the same as before, except for dates. All links and pictures of the main pages load in Chrome. The
  scripts that draw write the same pictures. `deploy.ps1 -Check` works. `docs_pictures.py` was run for one guide. Not run from there: a real deploy, `pictures.py`, `clips.py`.
- Found on the way: the thumbnail of the guide about input was missing. `update.mjs` now stops when one is.

## 2026-12-27: The installer names nobody's folders again

- The new library for encryption (aws-lc, for networking) is partly in C, and its error messages held the folder it was built in, with
  the Windows user name. `installer/build.ps1` tells Microsoft's compiler to leave it out (`/d1trimfile`), as `players.sh` does on Linux.
- Checked: the whole installer built and packed on this computer. Not checked: on GitHub, which needs a push.

## 2026-12-27: Playing together over the network

- Taskitty 31. One player is the host, the others join with a code, directly from player to player. Component `Networked`, `net.*` in all languages,
  `object:share`, `object:net_send`, the events `on_net` (all scripts hear it) and `on_net_message`, and nodes for them. Pages get `fetch`, `WebSocket` and `RTCPeerConnection`.
- The editor plays with up to four windows and with a bad network (menu next to Play), the console shows what the other windows say, and the project has a field for the lobby.
  An assistant does the same with `game_start`.
- `games/coin_party` is a small game with it, `docs/multiplayer.md` the guide. `cargo run -p real_demos --example coin_party -- --tour <folder>` lets two players meet.
- Crate crash: the button "Player 2 leaves" did nothing, because a script only hears the buttons inside of its own object. It works through Events now.
- Bottlefield plays a whole online match between two copies in the engine (its repository, task 3781).
- Checked: two programs on one computer, also with delay and loss.
  Not checked: two computers, the real internet, STUN with a real server, macOS.

## 2026-12-27: A package for Linux in each release

- Taskitty 312, SHIP-11. `installer/linux.sh` packs the editor, the players for Linux, Windows and browsers, the licenses, a README and `menu.sh`,
  which puts the editor into the menu of the desktop. `build.yml` builds it on Ubuntu 22.04, so it runs on systems from about 2022 on,
  exports a game with it, and `release.yml` attaches it. A problem on Linux does not hold up a release for Windows.
- The website changes to "Download for Linux" by itself when the newest release has the file. The editor on Linux says how to get a new version.
- Checked in Ubuntu 24.04 (WSL): built, packed, unpacked into a folder with spaces and signs, the menu entry, exported Coin rush for all three
  systems, started the packed editor and the exported game in a window. The website with a pretended release at 430 and 1280.
- Not checked: the workflow on GitHub (needs a push), a computer with a real desktop and graphics card, other kinds of Linux.
- Networking is planned in `networking.md` and waits for an OK to use a library for WebRTC.

## 2026-12-27: Bottlefield starts faster, and large scripts always start

- Taskitty 256. The Yard begins after 9 to 13 s instead of 34. Its repository paints the textures in Chrome when the project is built
  (`tools/real-engine/paint.mjs` there). What is left is the game building its map in JavaScript.
- Found on the way: a script that takes longer than a second to read was stopped, and nobody said so. The game then stayed black,
  in about every third start. Reading may take ten seconds now, and being stopped is always reported.
- Checked: twelve starts in a row, a test with a slow file, an endless loop in an imported file. Not checked: browsers.

## 2026-12-27: Things that stand still are joined (static batching)

- Taskitty 120, REND-32, `render/joined.rs`. Why it is made this way is in `decisions.md`.
- Measured with `cargo run -p real_runtime --example joined -- <project> [folder] [scene]`, which compares both ways: a town of
  different things needs half the draw calls (4001, then 2119; a picture takes 3.5 ms instead of 5.1), Quiet room a third (440, then 157).
  Coin rush, Hybrid and Meltdown stay as they were: they mostly show copies, plants and ground.
- Checked: a test compares pictures joined and apart while parts move, are hidden, go away and change shape. Pictures of the
  games differ in at most 0.4 % of the pixels. Not checked: phones, and browsers until the games are built again.

## 2026-12-27: Linux on the website

- Taskitty 313. Both download buttons have "Build it on Linux" beside them, and Common questions says how. The table of platforms and the pages
  for agents no longer say that Linux does not work. A ready download for Linux is Taskitty 312, for 0.6.0.
- Checked in Chrome at 430, 1280 and 1920. Not deployed yet.

## 2026-12-27: Small fixes for 0.6.0

- Sprites made from sprites and tilemaps keep their normal maps (Taskitty 230). `real_sprites` lights the picture with 2D suns from four sides, so turned and mirrored tiles are right too. The source now also reads `x_normal.png` of its images, which nothing names.
- Component `ObjectShadow` (Taskitty 255): an object and all inside of it casts a shadow, none, or only its shadow. In the Inspector, scenes, scripts, the guide about landscapes and the skill. Standing sprites can do it too.
- After a failed start the slower graphics are not kept for good (Taskitty 232): after some good starts the first way gets another chance, and the wait doubles if it fails again.
- The rims of cars were inside out (Taskitty 227), and the note beside "Edit prefab" goes below the button when there is no room (Taskitty 231).
- The rare crash of the editor (Taskitty 294) did not come back in six more runs of the same job. Most likely the computer.
- Checked: pictures of cars before and after, of the Inspector at 900 and 1280, of the shadows; tests for each. Not checked: a computer whose first way to the graphics card really fails.

## 2026-12-27: One slider for smooth, pixel art and ASCII

- Taskitty 310. The two cards "One model, smooth or as pixel art" and "Models as letters" of the front page are one: three pictures of the same scene on top of each other, with two lines to drag. A line that meets the other pushes it along. `js/pictures.js` takes any slider with one or two lines, `made.py` draws the three pictures.
- The test `deep_calls_have_the_room_that_the_thread_has` failed on GitHub's Linux. The test was wrong, not the engine: Linux gives a new thread the larger stack of one that has ended.
- Checked in Chrome at 1280, 2560, 768 and as a phone: dragging with mouse and finger, pushing, keys, the large window, and the slider with one line. Not checked: a real phone, Firefox, Safari.

## 2026-12-27: The website's games with input actions and the canvas fix

- Taskitty 309. All games of the website are built again. Uploaded and deployed; checked on the live site too, like the redirect of assets.arealengine.com.
- Checked in Chrome as a phone, with WebGPU and WebGL: every game starts, takes two fingers and complains about nothing. Hybrid also walks and pauses with keys. Not checked: a real phone, Firefox, Safari.

## 2026-12-27: One page for the library

- Taskitty 308. `assets.arealengine.com` sends people to `arealengine.com/library/`, and only serves `index.json` and `entries` for the page and editors. The page no longer has code for two addresses.
- Takes effect when the owner runs `website\tools\assets_setup.ps1`; a deploy does not change that address.

## 2026-12-27: Input actions instead of keys

- Taskitty 306, design and the whole request in `input-actions.md`. A crate of its own, `real_input`: devices, bindings, composites, processors, interactions, maps with priority and context, control schemes, several players with their own devices,
  changing keys while playing, plugging in and out, files with a version and checks. Games, scripts in all languages, nodes, events of objects and the interface use it (`real_runtime/src/actions`, `real_ui` `UiControls`).
- The editor has a tab **Input**: actions and keys, adding a key by pressing it, warnings about keys used twice, undo, and **Watch**, which shows devices, actions and events of the running game. The assistant has `input_get`, `input_change` and `input_watch`.
- All presets ask for actions, in every language and as nodes. A new project gets the actions that its scripts use (`templates/input.rs`). Fields for keys of the preset scripts are gone, and `mouse_speed` and `stick_speed` became `look_speed`.
  Projects made before keep their scripts and play as before.
- `games/crate_crash`: one or two players push crates off an island, with a menu for keys. New guide "Keys, gamepads and fingers".
- Checked: the presets play as before with keys, and with simulated fingers for shooters and blocks, in Lua, JavaScript and C#; Hybrid from start to end; Crate crash with a simulated second gamepad and simulated fingers, at phone sizes too; the tab with mouse and keys
  from 900x600 to 2560x1440; Crate crash in Chrome with WebGPU, and as a phone with WebGL: walking, pause, a changed key that is still there after loading again. All tests, clippy. Not checked: a real gamepad, a real phone, Firefox, Safari.
- Tables of the guides fit on phones: long names of functions break at dots and brackets.
- When rustc ends with 0xc0000005 at the same crate every time, a file in `target` was damaged by an earlier crash: touch the crates that were built last, and build again.

## 2026-12-27: Pictures of the website to compare and to look at closely

- Taskitty 307. Two pictures of the same view lie on top of each other, with a line to drag by mouse, finger or arrow keys: bounced light (also on the front page), 2D looks, paths, vehicles, lamps, shadows, both styles of Coin rush, and models
  smooth or as pixel art. In a guide they are two pictures in one line. `docs_pictures.py` and `made.py` save them as pairs.
- A click on a picture of the front page, a guide, or any other page of the website opens it in a window: its caption, the pictures before and after it, full size, swiping, Escape and the Back button of a phone. Without JavaScript the links still lead to the files (`website/js/pictures.js`).
- `update.mjs` stops when a guide has a picture that it cannot read.
- Checked in Chrome like a visitor at 390, 768, 1280, 1920 and 2560 pixels and on a phone on its side: dragging, scrolling over a comparison, keys, next, swiping, full size, closing in every way. Not checked: a real phone, Firefox, Safari.

## 2026-12-27: A start screen for games, "Made with A Real Engine"

- Taskitty 305. Exported games show it before their first scene, which is loaded meanwhile. Any key, click or touch ends it early. Text, picture, color and time are in the settings of the project, with a small picture of it, and it can be turned off
  (`real_runtime/src/made_with`, `made_with` in `project.ron`, also for the assistant). Projects from before show it too when they are exported again. Play in the editor does not, and neither do the games of the website, which start from Rust.
- Fixed on the way, for all games in browsers with WebGPU: when a new scene needed programs for the graphics card that the browser was still making, the picture was black until then (up to a second). The engine asked for the canvas and left it empty.
  Now it asks only when there is something to draw (`WindowSurface::draw_world`), and the last picture stays. The games of the website have it after they are built again.
- Checked: pictures in the game (dark, light, own logo; phone upright and on its side, wide), of the settings in all states, an exported Coin rush in Chrome with WebGPU and as a phone with WebGL, without a black picture. Not checked: a real phone, Firefox, Safari.

## 2026-12-27: Bottlefield's Yard with shooting and one bot

- Taskitty 303, and 3777 in Bottlefield's workspace. `tools/real-engine` in Bottlefield's repository builds the slice: a match against one bot with the game's own code, and a small HUD in place of its HTML interface.
- New for pages with three.js: numbers of their own for the copies of an `InstancedMesh` and `InstancedBufferGeometry`, `copyFramebufferToTexture` for lenses, cameras of another shape than the window, `PMREMGenerator.fromScene` lights and mirrors in three
  colors (above, horizon, below), deep calls, `getElementById` for removed elements, and up to 10 seconds for one step of a page. Materials that did not change are skipped.
- A mistake of the engine: a mesh that lost all its triangles kept showing the old ones. Drops of a blown-up drink hung in the air because of it.
- `three_play` plays such a project without a window. Two more pages to compare with three.js: `copies` and `shine`.
- GitHub's tests on Linux ended while drawing with the driver for computers without a graphics card in Ubuntu 26.04. In Ubuntu 24.04 with its older driver they pass, so the tests run there now. What is wrong in the newer driver is not known.
- Checked: whole matches played without a window with the real textures: shooting, a kill, reloading, the sniper's scope, being killed, its replay, coming back, and the end. New tests for each part above, all tests and clippy. Half of the steps took 8 to 18 ms with a debug build
  running beside it. Not checked: by hand in a window, in a browser, with a gamepad, and the tests on GitHub's Linux computers, which run with the next push. There is no sound in the slice yet.

## 2026-12-27: Tests on Linux, and faster builds on GitHub

- The first run on GitHub's Linux computers found a mistake in the engine (Taskitty 282): a script in C# that used something that is `null` could end the whole game. .NET notices `null` with a signal, which ran on the 8 KB that Rust gives
  each thread for that. Processors with AVX-512 or AMX save more there, so it overflowed. Threads that run C# get 128 KB now (`real_script/src/dotnet/signals.rs`).
- Two tests of the editor need a graphics card. GitHub's Linux computers get Mesa's driver that draws in software.
- Builds on GitHub (Taskitty 239): a release takes the installer that the push of the same commit to `main` made, instead of testing and building everything again. The tests are in five parts instead of three (`tests.yml`, for both systems), and
  each part says everything that fails. Linux keeps its libraries between runs too, and builds the editor and the three players for exports at the same time.
- Checked in Ubuntu on this computer: all tests of all crates except the games, with the software driver. The crash happens every time with 1 KB less room, and no longer with 6 KB less. The new commands of `linux.yml` for the editor, the player for Linux and the export for
  Linux. Not checked: the new workflows on GitHub, which run with the next push, how long they take, and a processor with AVX-512.

## 2026-12-27: The longest files of the editor in smaller ones

- Taskitty 299. The assistant's tools, the panels, the open project, the Inspector, the canvas of nodes, the window for sprites and the pictures of the editor are each split by topic. The functions `material` and `environment` of the
  Inspector are one function per topic now. Nothing works differently.
- Checked: the code before and after compared line by line, all tests of the editor, clippy, and the same pictures from the editor before and after: panels, nodes, sprites, hub, fields and shaders. They only differ in folders, addresses in
  the console and which picture of an animation is shown. Still long, and left alone: `real_physics/backend.rs`, `render/scene.rs` and the scripts' `three.rs` of the engine, and `pictures/docs.rs`.

## 2026-12-27: All games of the website built again

- With the engine of today and the settings for size (Taskitty 291). Every program is smaller than before. Not uploaded yet: `publish_games.py`, then a deploy.
- Checked: `node web/check.mjs` started each game as a phone in Chrome on this computer, with WebGPU and WebGL, and touched its controls. No complaints, no black pictures. With WebGL in a new browser, Landscape and Meltdown
  show simpler water, ground and rocks for the first seconds, until all shaders are ready. The build before did the same with Landscape. Not checked: real phones, Firefox, Safari, and whole levels.

## 2026-12-27: Tooltips, objects and events for the fields of scripts

- In all languages (Taskitty 293, EDIT-22). The comment behind a field, or right above it, is its tooltip in the Inspector. A field can hold another object (Lua and JavaScript `object()`, C# `public Entity`), and an event: a list
  of what to call, on which object and with which value (`event()`, `public Event`, and `fire`). In nodes, variables of the kinds object and event can be shown, and the node Fire is new.
- The component Events does the same without a script, for what happens to an object: pressed, touched, arrived, a slider moved and so on.
- Events call functions of scripts in any language, and what the engine does itself with an object: names with `object.` in front, such as `object.visible`.
- A field keeps the name of an object (`Door`, `House/Door`, `Coin#2`), and the nearest one counts, so copies of a prefab find their own parts. When an object gets another name or moves, the editor changes the fields that lead to it.
- The Inspector: a list of all objects with a search, drag and drop from the Hierarchy, functions with their explanations, and red marks for what is missing. Tools `script_describe` and `script_set`, the skill, and the guides.
- Checked: tests in all four languages, `--shot <folder> fields` does everything with the mouse and plays it, in four window sizes. In a browser: see the next lines.
- Checked in Chrome on this computer, with WebGPU and WebGL (Taskitty 302): an exported game with a script each in Lua, JavaScript, TypeScript, C# and nodes. Every script holds an object and fires an event that calls the script of
  the next language, and a button with the component Events calls all of them. Not checked: Firefox, Safari, phones.

## 2026-12-27: Smaller games for browsers

- `web/small.toml`, which `web/build.ps1` and `installer/players.sh` use, builds what takes no noticeable time in a game for size, and each crate in one piece (Taskitty 298, REND-51). The player for exports: 26.0 MB instead of 30.3, and 8.5 MB
  instead of 9.6 as browsers load it (gzip). The games of the website shrink by the same amount when they are built anew.
- Measured and left out: full link-time optimization (23.2 MB, 8.2 with gzip, but minutes longer in every build and release), thin link-time optimization (larger than before). Leaving out parts of the
  engine: props, vehicles, 2D physics, paths, tiles, terrain, melting, plants and ways to walk are about a quarter of the program together. That would save at most about 2 MB as loaded, and every
  mix needs a player of its own in the installer. Not worth it now.
- Checked: time of the processor for a picture in Meltdown, Coin rush and Gem digger, the same as before; three games exported from the editor, Meltdown and Hybrid in Chrome, with WebGPU and WebGL
  between them. Not checked: phones, a game with C#.

## 2026-12-27: The clean-up of models is a crate of its own

- `real_engine::clean` is now the crate `real_clean` (Taskitty 297, REND-50). Nothing else changed. Crates and vehicles use it in games too, so this tidies the engine but does not make games smaller.
- Checked: clippy, all tests.

## 2026-12-27: The Melt Gun is out of the engine

- The component `MeltWeapon`, its shapes, sounds and effects, the four entries of the Create menu, the tool `melt_weapon` and `melt.fire`, `hold`, `aim` and `target` are gone (Taskitty 296, REND-48).
  The gun is an entry of the library, made of Lua, two shaders, models, sounds and particles: `games/tools/library/melt_gun.py` and the folder next to it. Its script `fire` does what the component did.
  Meltdown has the same files. Melting itself stays: `Meltable`, `real_melt`, `melt.heat`, `blast`, `ray` and so on.
- For it, `melt.heat` can say how much heat arrives at the second place, and `melt.blast` can throw hot pieces, in all languages. The checker of the library knows parts of models and scripts named by `require`.
- Scenes with a `MeltWeapon` still open. The console says that the gun is in the library now.
- Checked: all tests, clippy, fmt; each of the four ways on a rock, two of them as the turret of the guide; pictures of Meltdown beside those from before; the entry in two new projects, seen
  from behind, from above and through the eyes, with mouse and fingers; Meltdown in Chrome with WebGPU and WebGL. Not checked: how it sounds, real phones.

## 2026-12-27: Own shaders run with WebGL again

- Bounced light had brought one texture too many: with a shader file of a game, a program read 17, and WebGL2 has 16, so the game stopped (Taskitty 301, REND-49). Never released.
  The random numbers of the shaders now lie in the first rows of the texture of the bones. The renderer counts its textures when it starts, so every test finds one too many.
- Checked: all tests; 104 pictures of eight demos, the same except for flying particles and Meltdown's new gun; the speed of grass and ground, the same within a few percent; Meltdown, the custom shaders,
  Coin rush, Hybrid and Gem digger in Chrome with WebGPU and WebGL. Not checked: real phones.

## 2026-12-27: The renderer in folders

- `render/gpu.rs` and `render/shader.wgsl`, each over 5,000 lines, are now the folders `render/gpu` and `render/shaders`, one file for each job (Taskitty 295, REND-47). The longest
  functions are broken up: `collect` into the scene, solid things, shadows and flat things, `render_from` into its steps, the constructor into layouts and samplers. Nothing else changed: see
  `architecture.md` for what is where.
- Checked: all tests, clippy, fmt; pictures of eight demos before and after, which are the same except where they differ from one run to the next anyway; the same draws, triangles and
  speed with 3,600 objects; Coin rush, Gem digger, Meltdown, Glyph Mine and Hybrid in Chrome with WebGPU and WebGL; the old shader compiler of Windows. Not checked: the other games in a browser, real phones.
- Next, as agreed: the clean-up of models into a crate of its own (297), smaller games through parts that can be left out (298), then fields of scripts (293).

## 2026-12-27: Texture generator, and real terms

- New crate `real_textures` and a window in the editor (Taskitty 290, ASSET-23): **Assets > Add > New texture…**, or "Texture generator…" at a material. A recipe gives color, normal map, surface map,
  height map and, for lava, emission map, and a material that uses them. Realistic, stylized, low poly and pixel art; moss, snow, dirt, sand, water or plaster on top. Everything repeats without a seam.
  Materials have a new field `repeat`. Tools `texture_get` and `texture_set`, guide `docs/textures.md`.
- Labels say what others call it (Taskitty 292, EDIT-21): Volumetric light, Depth of field, Focus distance, Auto exposure, Ambient occlusion, Reflections, Bloom, Vignette, Normal map, Emission and so on, with a
  short explanation. Names in files and scripts stayed as they were, so old projects open as before. "Made from numbers" is gone.
- Checked: all tests, clippy, fmt; every kind in every look on balls; the editor's window in all views and at four sizes; textures on objects of a scene; the new guide and the front page at two sizes.
  Not checked: a game with such textures in a browser, painting over an image in another program by hand.
- Known: the editor ended by itself twice while taking pictures of the landscape guide, at different places, and not in 26 other runs (Taskitty 294).

## 2026-12-27: Realistic light

- Light bounces (Taskitty 289, REND-33). An object with `BouncedLight` keeps a grid of places in a box. For each, `render/bounce` follows rays through everything that stands
  still, several times over, and keeps the light from six sides and how much sky is seen. The shader reads it from a 3D texture, so it also lights what moves and costs next to nothing.
  The sun and lamps themselves stay live. Found out in the background by the button "Find out the light", by the tool `light_bake`, or by `--light <project> <scene>`.
- Light in the air (REND-44): `air_light` in the environment. A pass of half the size walks along each view ray through the shadow map and past the first lamps; the last pass
  smooths it between neighbors that are as far away. Needs pictures that keep true light, so the quality of Glow.
- A camera like a real one (REND-45): `blur`, `focus` and `adaptation` in the look. A picture of one pixel (`meter`) remembers how bright and how far things are. Curtains and leaves
  let light through (second number of `extra` of Lit).
- The demo Quiet room (`games/quiet_room`), all of it made from numbers by `games/tools/quiet_room`. Guide: `docs/realistic-light.md`.
- Sliders in the inspector no longer change a value outside their range just by being shown, which marked scenes as changed.
- Known: soft spots on the wall below the windows, where the grid mixes light from above the sill into the shade below it. A smaller `spacing` makes them smaller.
  This computer's Rust compiler crashed several times at full load, with a different error each time, and worked with fewer jobs (`-j 8`).
- Checked: all tests, clippy, fmt; pictures of the room with and without it; the editor with its button; the room in Chrome with WebGPU and WebGL at the quality of phones and at High,
  and the games with water, dug ground and melting rock there. Not checked: real phones, weak computers, Firefox and Safari. The room is not on the website.

## 2026-12-26: Open in A Real Engine

- The page of the library has a button "Open in A Real Engine" (Taskitty 286, LIB-12). It is a link such as `arealengine://library/locked-door`, which the installer registers and
  `links.rs` follows. An open editor gets it and comes to the front, otherwise a new one opens. Without a project, the hub says what waits, and the project that opens shows it.
  A link only shows an entry, it never adds one. Assistants have `library_show` for the same.
- The button shows by itself with the next release, on Windows only: 0.5.0 has neither the Library tab nor the link. It has a hint for whoever has no editor yet.
- Checked: tests; two real editors that hand over a link, also to a minimized window; pictures of the hub and the tab (`"library-link <folder>"`); the page in a browser at three sizes, with the
  state after the release set by hand; the installer's script compiles. Not checked: an installed version whose link is clicked in a real browser.

## 2026-12-26: Tests take a quarter of the time

- The editor's tests took 378 seconds and take 100 now, with all of them still there. The computer was only a third busy: they waited for each other.
- `real_engine::remembered` shares what is built from code (walls, plants, figures, cleaned vehicles) between the games of one program. Only tests switch it on
  (`remember_between_games`): a real game has one store and would only need more memory.
- The interface made its list of letters anew in every picture and grew it letter by letter. It takes over that of the last picture now, which helps games too.
- Long tests of the presets have six parts each (`in_parts!`). What Lua shows is played once and compared with both other languages. JavaScript is compared with
  TypeScript as text (`presets_in_javascript_are_those_in_typescript_without_the_types`), and TypeScript plays one project of each game instead of all.
- Checked: all tests, clippy, fmt. Tried without a gain, so not in: optimizing `real_props` more, all systems on one thread, the segment heap of Windows. Not measured: GitHub.

## 2026-12-26

- The pull request for Linux is merged with the newest `main` (Taskitty 282, SHIP-11). Checked on Windows: all tests, clippy, fmt, and that nothing it changes
  behaves differently there. Not checked: Linux itself, `linux.yml` on GitHub, and a game for Windows that was built with MinGW.
- Horses keep their speed when physics holds them for a single step on even ground. It also happened on Windows, at low speed. That is why the test of
  riding failed on Linux. Only being held for two steps counts as a wall now (`moves/ride.rs`).
- "Open in A Real Engine" already shows on the page of the library (Taskitty 288). Until a version that knows the link is out, it says that it comes with the next one.
- Games and the editor go on after the graphics card was taken away (Taskitty 259, REND-1): a driver that starts again, a browser that cleans up, a phone that needs
  the memory. Everything on the card is gone then, but the world still has it all, so a new renderer shows it again. `comeback.rs` decides when to ask for the card again
  (twice a second, about 20 seconds long) and when to give up (also when it goes away a third time within a minute). A game stands still until then. The editor
  first writes the recovery file, and if the card stays away, the system asks whether to start the editor again. Sprites that are made just then have to be made again.
  In browsers the page says that it waits (`data-lost` is `back`, then `no`, or `yes` when it gave up). WebGL can go away in the middle of a picture, and wgpu ends the
  program then: its context now gives useless things instead of none until the picture is over.
  Checked: tests; Coin rush and the editor in their windows on Windows with Vulkan, with a card that was closed on purpose (`REAL_GRAPHICS_LOSE=400` in debug builds takes it
  away every 400 pictures); all games of the website in Chrome with `node web/lost.mjs`, which really crashes Chrome's graphics process. Not checked: a driver that really
  starts again, real phones, Firefox, Safari, macOS and Linux.
- The editor's tests crashed now and then in NVIDIA's driver for Direct3D, which every renderer without a window started although it draws with Vulkan. Vulkan is asked
  first and alone now. The tests passed once in full since, so whether that ends the crashes is not proven. All games are built again for the website, but not uploaded.
- The editor and games run on a real Linux with Wayland (SHIP-11). Wayland can name formats with 16 bits per color first, and the window took one: colors
  were pale, and the editor stopped soon after a project was opened, when it made the picture for the hub. Windows now take a format with four bytes per pixel.
  The editor also crashed whenever it was closed, because the clipboard outlived the connection to Wayland. Fixed.
  Checked on Arch Linux with Hyprland and Intel graphics: the editor with and without a project, also over X11, closing it, Play with music and sounds, and Coin rush in the player.
  Not checked: other desktops and graphics cards, gamepads, and the same change on Windows.
- Exports from Linux were tried for the first time (SHIP-11), after merging `main`. `installer/players.sh` also fetches .NET for browsers, and the paths in the
  C code of Lua and JavaScript no longer name the user's folder in the player for Windows. The library works on Linux: its checksums came from Windows only.
  Checked: Coin rush in Lua and in C# exported for Linux and started, and for browsers and played in Chrome with WebGL. Coin rush for Windows is built with MinGW.
  All tests of the editor and the games pass on Linux. Not checked: starting the game for Windows, WebGPU in browsers on Linux, and `linux.yml` on GitHub.
  Known: the test `a_walker_rides_a_horse_and_gets_off` fails on Linux every time. For single steps, physics does not move the horse at all, and `ride.rs` then
  takes its speed away.
- Games for Linux do not name the user's folder when `installer/players.sh linux` made their player. Without it, the export says so (SHIP-11).
- The editor compiles for Linux again, and exports games for Linux, Windows and browsers there (SHIP-11). `installer/players.sh` builds the
  players for the last two on Linux. Windows still exports for Windows and browsers. A game
  whose name has a dot, such as "My game 1.5", finds its pack without `.exe` too. `linux.yml` builds and tests everything on Linux, apart from releases.
  Checked: the types of all code for Linux from a Windows computer, exporting on Windows, and Coin rush in a browser with a player that
  `players.sh` built. Not checked: the player for Windows built with MinGW, linking, the window, sound, gamepads and an
  exported game on a real Linux, and the pages of the website for the changed guides. Not done: a setup, updates, and the game's own icon in programs for Windows that were exported on Linux.
- Hands and feet that reach (IK) in the games that did not have them (Taskitty 277, GAME-16). The hero of Coin rush stands on slopes in all three languages. Gem digger and Meltdown show the
  player's own arms, which hold the pickaxe and the weapons. In Car maker someone sits in the kart and turns its wheel, and in Ship maker someone stands at the helm (`makers/crew.rs`).
  New for it: `arms_only` of a Figure leaves only sleeves and closed hands, finer than usual (`grip` in `figure/person.rs`), `Car::seat`, `Ship::helm`, and `real_runtime::people` for
  games in Rust without scenes. Cars with a roof have dark glass and nobody in them. Glyph Mine and the Platformer are letters and pictures, and Sky garden has no figures.
  Checked: a test holds a tool with both hands; pictures of all five games on a computer. All games of the website in Chrome at the size of a phone, with WebGPU and WebGL. Not checked: real phones.
- Coin rush, Gem digger, Meltdown, Car maker and Ship maker are built again for browsers with it and uploaded. `publish_games.py` now asks the website which versions it loads and keeps
  those: before, a second upload without a deploy in between would have removed them from GitHub.
- The website's pictures of these four demos show it (Taskitty 279): the slides, cards, loading screens, link pictures and the guides about melting and digging. Car maker shows the kart with
  its driver, Ship maker a new view close to the helm (`00-helm`). `pictures.py small` and `docs_pictures.py melting digging` take them all; those about melting had no script before. No clip
  shows these demos. Looked at in Chrome, wide and at the size of a phone. Not checked: a real phone.
- Why games stutter in their first seconds (Taskitty 281), measured on the live website in Chrome at the size of a phone, each picture timed by itself. Nothing was changed.
  With WebGPU no game does, also not on a first visit (shaders that the graphics driver has never seen). Glyph Mine dips to about 60 for two seconds once.
  With WebGL only a first visit does: a few pictures of 0.2 to 0.5 seconds within some ten seconds. Chrome translates each large program aside (2 to 9 seconds with D3DCompile), and when one
  is done, its graphics process stands still for 0.2 to 0.45 seconds, most likely while the driver makes the program. Only smaller programs for WebGL, or waiting longer on the
  loading screen, would help. The low numbers that started this (24 to 44 a second) came in four starts in a row and did not come back in 12 later ones, so most likely the computer was busy.
- A test of the editor failed on GitHub after the last push: a script that was written twice at the same moment counted as unchanged. The editor now also compares the size of files.
  That this was the cause is a guess, as it never happened here.
- The way to the Discord server of URage (Taskitty 276): a button in the hub, an entry in the **File** menu, and on the website in the opening, in Get started, in the foot of every page and in the
  common questions. All of them use `https://urage.net/discord/`, which leads on to the invitation, so a new invitation needs no new version. `DISCORD` in `widgets.rs`, `discord` in `update.mjs`.
  Checked: hub and menu in two sizes, also with a newer version; the website from narrow phones to wide windows. Not checked: a click in the real window.
- ASCII is a switch of its own and goes with every style (Taskitty 274): `style.set_ascii(true)` and `style.is_ascii()` in place of `style.set("ascii")`, the resource
  `Ascii` in Rust. In Hybrid, T, a button beside the looks or B on a gamepad switch it, and it is remembered for worlds with depth and flat ones separately (`ascii_3d`,
  `ascii_2d`). The coins of the demo show every look, and ASCII once in a flat world and once in one with depth. Letters are calmer where nothing happens, so
  that figures and edges stand out.
- Letters keep their size when the window grows, and a larger one shows more of them (Taskitty 275): `letter_height` in `gpu.rs` goes by the pixel density of the
  display. Pictures without a window name it with the size, such as `--shot <folder> 2880x1620@2`.
- What is switched off is ready (also Taskitty 274): maps, ground, paths, texts and solid shapes are made while they are off, and `prepare_unseen` in `gpu.rs` brings their meshes
  and images to the graphics card, those of the other styles too, with the programs for the kind of picture that is not shown yet. Games with a window
  do it little by little; the editor does it when a game starts (`Preload`). Children that are made below something that is off are off too, and what makes trees, props and
  vehicles solid sees those that are off as well.
  `cargo run --release -p real_demos --example switching` measures it. Before, the first change to 2D took about 140 ms, the camera from above as well, and going from pixel
  art back to a world with depth about 45 ms every time.
  Checked: all tests, a bot that plays the demo to its end, and the owner played it on this computer. Hybrid in Chrome at the size of a phone, with WebGPU and WebGL, ASCII on and
  off (`web/check.mjs`). Not checked: how long a switch takes now in numbers, speed at 4K, real phones.
- New previews of Hybrid in the hub, new pictures of it on the website and for shared links, and all games of the website built again for browsers (Taskitty 278).
- C# scripts with `using UnityEngine;` do not compile any more (Taskitty 272): the owner does not want them. The whole layer is gone, with its tests, notes, the part of the
  C# guide and the page that led there. The engine's own functions that came with it stay (`active`, `copy`, `tune`, `find_with`, `physics.sweep`, `physics.overlap` and others),
  and `crates/real_runtime/tests/languages.rs` tests them in all languages. **The next release notes have to say that this was removed**: 0.4.0 and 0.5.0 have it.
- The library has a shelf **Models**, and things, nature, figures and vehicles are its parts (Taskitty 271, LIB-11): on the website, in the foot, in the editor and for assistants.
  The files of the entries still name one of the parts, so nothing online had to change. `Shelf` in `library/entry.rs`, `GROUPS` in `js/library.js`, `LIBRARY_KINDS` in `update.mjs`.
- The library has a shelf **Systems** for whole features, and the Melt Gun is the first on it (Taskitty 270, LIB-9): a stand, a gun with four ways to melt, crosshair, buttons
  for fingers. It holds itself in front of the eyes or in the hand of the figure, whatever the view is. `cargo run -p real_editor -- --shot <folder> "library-systems <its
  folder>"` plays it in two presets. Found on the way: `on_leave` came for things that were destroyed, and every script that asked for their name failed. It does not come any more.
  The entry is online; a website that does not know the shelf yet leaves it out.
  Checked: both views, all four ways, mouse, fingers on a wide and a high screen. Not checked: a real gamepad, a real phone, the sounds, 2D (it is for 3D only).
- Hybrid, a game type for new projects and a demo (Taskitty 264): one course of crates that is 3D, low poly, 2D, pixel art, ASCII, 2D in 3D or pixel art in 3D, seen
  in first person, third person, from the side, from above or isometric. L and V, a gamepad, or buttons that work with a finger change it while playing. The player always
  moves in the same 3D world: groups in "World" are switched off and on (`hybrid.lua`, `.ts`, `Hybrid.cs`), so colliders never depend on the look. The demo
  `games/hybrid` is written by `games/tools/hybrid/build.py` from the game type, and adds music, a pause menu, an end, and coins that each show the next look.
  Checked: a test in every language goes through all looks and cameras and over the crates; a bot plays the demo to its end; all looks with all cameras looked
  at in a window, on a phone upright and across. Not checked: real phones.
- ASCII is a style of the engine: `style.set("ascii")` shows any game as colored letters (`ArtStyle::Ascii`, `in_letters` in `shader.wgsl`). The last pass draws them, so the
  interface stays readable. Thick letters are bright, and lines follow edges. The size goes by the shorter side of the screen.
  In the first version the whole look ran inside a loop, and with WebGL every game lost its graphics card at the start: compilers there write out each round of a loop.
  Windows and WebGPU said nothing. Keep loops in the last pass small, and run `web/check.mjs`. Checked now with WebGPU and WebGL as a phone.
- All games of the website are built again with this engine and were played by `web/check.mjs` in Chrome as a phone, with WebGPU and WebGL. Their pictures
  showed that the website's bar covered the buttons of Hybrid on phones: `low` in `play.js` puts it between the buttons below. Uploaded to A-Real-Engine-Games and compared there, not deployed yet.
- Objects can start switched off (Taskitty 264): the component `Off`, an eye in the hierarchy and a switch in the inspector, `object.active` in all languages.
- New 3D projects have first and third person, and "Default camera" says which one is there at the start (Taskitty 266). A script made of nodes and
  `switch_view` name a variable of one script as `follow.active`.
- Clicks on buttons no longer catch the mouse in games that turn the view with it, and `follow` has a `height`.
- Side sessions in a worktree: do not share `CARGO_TARGET_DIR` with another worktree. Cargo mixes their crates, and imports are then missing.
- The guide "Scripts from Unity" is gone (Taskitty 268): the owner does not want a page about another engine. The C# guide has a short part about bringing scripts along, the old
  address leads there, and the list of what works is in `scripts-from-unity.md`. The scripts still run as before.
- The asset library (Taskitty 207 to 212, LIB-2 to LIB-7). The tab **Library** beside Assets (`crates/real_editor/src/library`) reads the list from assets.arealengine.com,
  and from GitHub if that does not answer; files count only with the right size and checksum. Added things land in `library/<id>/` of the project with all they need, and
  exports write `library-credits.txt`. Assistants have `library_search` and `library_add`. All entries are ours and written by `games/tools/library/build.py`; the editor
  takes their pictures. Scripts in C# are refused, because they can reach every file of the computer.
  Dragging one kind of thing over egui used to throw away the payload of any other: `widgets::dropped` is used everywhere now.
  Checked: tests, one against the real library on GitHub (`cargo test -p real_editor online -- --ignored`); by mouse in pictures: search, shelves, both styles, offline, drag, double-click;
  a course with key, door, chest, spring, checkpoint, spikes, portal and moving platform was played. Not checked: the lift, how the sounds sound.
- Website: `library/` shows the same list, with search, both styles, listening and ZIP files made in the browser. Until a version after 0.5.0 is out it says that the tab is still
  to come (`LIBRARY_AFTER` in `update.mjs`). For the server there are `fetch_library.sh` (every hour, from GitHub) and new nginx settings, which `assets_setup.ps1` installs.
  Checked: the page on a phone and wide screens, a ZIP unpacked and compared, the script in Ubuntu with the real repository. Not checked: the nginx settings
  (there is no nginx here; the setup takes them out again if nginx refuses them). Left out: links that open the installed editor.

- Website: AI agents are told where to start (Taskitty 262). ChatGPT got the front page and knew nothing of `agents.md`, because no page linked it, and it could not open
  the file with its address either, although the server answers well. So there is a page `agents/` with the same text, made like `changelog/`, and links at the top of the front
  page, in the foot and in the head of every page. Not known: why ChatGPT refused the file.
- Website: the foot goes down into a mine (Taskitty 263): gems, five groups, and URage at the bottom. The first groups made little sense to
  the owner ("Bring it to life"), so they are now Engine, Guides, Scripting, Library and Demo games, in one row. Only the most wanted guides are there, `docs/` has all. Looked at on a phone, a tablet and wide screens.
- Hub and editor rest (Taskitty 260): full speed for a moment after every touch, then 30 pictures a second where something in the scene moves, 5 where
  nothing does, 4 behind another window (`shell.rs`, `rate`). An assistant is still heard at once. Games have a frame limit (`real_engine::pace`), in windows and
  browsers: 60 in new projects, 15 in the background, and `auto_quality`. Old projects say nothing about it and stay as they were. A display that is not faster than the
  limit sets the pace alone, otherwise it would stutter. Scripts: `quality.frame_limit` and `quality.set_frame_limit`. Measured on a display with 143 Hz, untouched: the
  hub went from 15 to 1 % of the graphics card, Coin rush open in the editor from 37 to 23 % (water, grass and clouds move there).
- The editor starts with a small card with the logo (`splash.rs`, Windows only) instead of a black and white window, which stays cloaked until its first pictures are
  on the screen. Opening a project shows its picture, name and progress (`opening.rs`) and reads files in slices between frames; then the first picture of the scene is drawn
  behind it, which takes longest after an update, and it fades (Taskitty 261). Assistant tools and tests still open at once. Pictures: `--shot <folder> opening`.
- Shaders of three.js pages run (Taskitty 257): `ShaderMaterial` and `onBeforeCompile`. GLSL becomes the language of the engine in one pass (`js/glsl`), because
  naga's own reader would have been a download. The pieces of three.js that pages look for are in `three/chunks.js`; light, fog and mirror images come from the engine
  (`whole_shader.wgsl`, `whole_picture.wgsl`, `whole_depth.wgsl`). A shader with a mistake looks plain, and the console says why. Checked: tests, one of which draws
  the same scene with usual materials and through page shaders and compares the pictures, and a picture with holes, outline, waves, added light and cuts. All shaders
  that Bottlefield's Yard asks for in its first minute are translated without a complaint, without a window. `normalScale` used to change the shading instead of the bumps; fixed.
  Then compared with the real three.js, for Bottlefield's drinks and for `three_pages/pages/shaders.js`, and in Chrome with WebGPU and WebGL, also with the size of a
  phone. That found: glass casts whole shadows, things without `receiveShadow` get none, see-through things may hide each other (`covers`), images with hard pixels
  stay sharp, shadows do not follow a page's shader unless it gives a `customDepthMaterial`, programs of pages have no plainer stand-in (Chrome refused it, and the
  shader counted as broken), and a loop over the clipping planes took everything away with WebGL. With WebGL the programs take some seconds, and things appear one by one.
  Not checked: real phones and speed. Missing: numbers per copy, images in the vertex shader, points, lists of lights, `depthTexture`.
- No comparisons with other engines in visible text (Taskitty 258): the New project window and two guides had some.
- Browsers refused the shader since the clipping planes: `&&` and `||` next to each other need parentheses there, and Windows says nothing. No game would have
  shown anything with WebGPU. Fixed before any of it was pushed. A test looks for it in the engine's shaders, and a game's own shader files are told so in the console.
- First slice of Bottlefield (Taskitty 6): its own scripts, unchanged, build the map Yard and its drinks with faces and guns in the engine, and a drink walks
  with the game's own movement. For that, pages for three.js got `MutationObserver`, `URLSearchParams` and `Option`, a `performance.now()` that goes on during long
  work, and a minute instead of ten seconds to begin. Things that a page shows only while `shadowMap.render` runs are shadows without the thing
  itself: `OnlyShadow` in the engine, for all games written in Rust. Pages hear how many cores there are (it was always four, and Bottlefield chose its
  lowest quality). Shapes are moved and measured in tight loops, about six times as fast. The project is made by `tools/real-engine/build.mjs` in
  Bottlefield's own repository. It takes about half a minute to begin on this computer, nearly all of it Bottlefield painting its textures pixel by pixel.
  Labels had stripes: the engine gives far things fewer triangles, and a rougher can pokes through the label a hair above it. Pages now keep all of
  them (`AllTriangles`). In the editor it ran at 119 pictures a second, walking, running, jumping and walls work. Not checked: browsers and phones.
  Missing: own shaders (liquid, damage, frost and outlines look plain), guns that shoot, bots, sounds, the HTML of its menus and HUD.
- Better mirror images (Taskitty 254), after the owner's picture of the polished floor: the ball had a comb of gaps and stairs below it. Its lower half was
  never on the screen, so looking there could not find it. Flat things and water now get a true image: the scene is drawn again from behind the one that
  covers most of the picture (`mirror.rs`), with a slanted near plane, into the same texture as the surroundings, because browsers have no room for another.
  Rough things see clouds and surroundings blurred, and thin things have no specks in round mirrors any more. The surroundings are finer.
  Checked: tests (one looks at a red underside that only this shows), pictures before and after in both styles, cost: about a millisecond at 1920 x 1080 on this
  computer, and nothing without a mirror or water in view. In Chrome with WebGPU and WebGL the plate and the lake show the same. Only one mirror at a time gets it. Water leaves itself out of its own image.
- Rays no longer meet what was removed since the last step of physics (Taskitty 253). The rock of Glyph Mine met a crate that it had broken, its script failed and it
  hung in its shaft, on screens faster than 60 pictures per second. Tests: physics in 2D and 3D, and the real level at 240 pictures per second.
- three.js: `clippingPlanes`, `setViewport`, `setScissor`, `polygonOffset`, `alphaMap` and slanted near planes (Taskitty 192), for split screens, portals and
  things cut open. Checked: tests, and the page `cuts` beside the real three.js, where four pixels differ clearly. Not checked: phones.
- Cameras for screens, maps and mirrors in scene files, scripts and the editor (Taskitty 191). `CameraPicture` draws into the image `camera:<name>`, which
  sprites, materials and the interface name like any other, also before that camera is there (`real_scene::camera_image`). `Layers` count for all that is
  inside of an object, `on_top` in materials, `DrawOrder`, `OwnLight`, and `camera.draw` in all languages. The editor shows the pictures without
  playing. Two mistakes of the engine came to light and are fixed, with tests: solid things that are always in front and need no light were
  invisible where a picture keeps true light, and such things left holes in the images of cameras with a sky. New guide `cameras.md`.
  Checked: tests, and a race with a mirror, a map and a screen beside the road in the editor and the game. Not checked: browsers, phones. Images are not flipped as in a
  real mirror.
- New projects are places instead of boxes on a plane (Taskitty 252), after the owner found the demo projects basic. Each game has its own island, light, sky,
  plants and things in the air: a morning by the sea, an arena in autumn, a race track, an airfield, a meadow in blossom, gardens at night, a temple in snow.
  In 3D the ground is a terrain, which `real_terrain::shaped` makes from a function. In 2D, levels are tiles (new set `island` for worlds seen from above), and
  everything on them is a picture taken from one of the engine's own 3D models, with bumps and a version in pixel art. New for all games: `SpriteMoves` (the
  pictures of a figure follow its movement), `SpriteFoot` (who stands lower is in front) and `Parallax`. Checked: tests make and play every
  preset in each language, and pictures of all of them, wide and as on a phone. Not checked: real phones, how fast the new worlds run
  there and in browsers, and riding, swimming and climbing in them by hand.
- Bricks, boulders, slabs and boards of platforms are drawn instead of built (Taskitty 250), after the owner saw a long wall whose bricks were all
  triangles. `covering.rs` puts pictures on flat sides, `surface.rs` draws color, bumps and depth once, and materials of the engine use the depth
  like the ground does. A bare wall of 4 m has about 1300 triangles; grass on top is most of what is left. `.glb` files of the engine keep the depth in
  the `extras` of a material (`real_engine_heights`), which other programs ignore. In the low poly look each brick is one thin plate. WebGL shows bumps without
  depth. Checked: tests, and pictures of all bodies and toppings in both looks and of Coin rush. Not checked: browsers and phones; the
  games on the website still have to be built again.
- IK, swimming, climbing and horse riding (Taskitty 246 to 249). `Limbs` puts feet on steps and slopes and lets hands hold on and heads look (`reach`,
  `let_go`, `watch`). `Swimming`, `Climbing`, `Climbable` and `Mount` need no script but the one that walks. A horse is a new kind of `Figure`, with
  coats, a saddle, and idle, walk, trot, gallop, jump and graze. People got Swim, Float, Climb and Ride. In all script languages, the Create menu and
  the players of new 3D projects; whoever drives a kart holds the wheel. Checked: tests, and pictures of all of it (`--example moves`, `--example limbs`).
  Not checked: a glTF model from elsewhere in pictures, and phones. The scene view does not show IK, only the running game.

- C# runs in browsers, also on phones (Taskitty 245). The export compiles the scripts against .NET for browsers and puts that next to the page: Microsoft's
  files as they are, and one pack with the scripts and only the libraries that they use. `web\build.ps1 -Player` fetches .NET from nuget.org
  (`web/dotnet`), and the installer brings it along, so people who make games only need the .NET SDK as before, and players nothing. .NET and the engine
  have a memory each there: `web_csharp.js` copies between `csharp/browser.rs` and `Browser.cs`; computers keep the fast way (`native.rs`, `Native.cs`).
  The presets in C# got buttons for fingers. A game is about 3.5 MB larger with it, compressed. In Chrome on this computer the scripts of a
  preset take about 0.4 ms a picture, and 300 objects that a script moves 2 ms. Checked: every kind of preset, Coin rush in C# and a script from Unity in Chrome as
  a phone, two of them also with WebGL and moved with a finger. In browsers, a mistake names the function and not the line. Not checked: real phones,
  Firefox and Safari, a new installer, and the build on GitHub.
- New projects can be written in Lua, JavaScript, TypeScript, C# or nodes (Taskitty 243), after the owner missed the other languages on that page.
  The preset scripts exist in TypeScript, from which `tools/javascript.mjs` makes those in JavaScript, and in C#, where camera scripts share a class
  `View` and `Entity.Scripts<T>()` is new. C# cannot be chosen for browsers and phones, and has no buttons for fingers. Rust is compiled, so the page
  leads to its guide instead. Checked: tests make and play every preset in each language and compare objects and texts with Lua; TypeScript's
  own checker finds nothing wrong in the scripts; one project per language made with the mouse in the hub and played in the editor. Kart in JavaScript and Flying in TypeScript,
  exported, also run in Chrome. Not checked: real phones, and the page on a computer without .NET.
- Clean-up cuts faces where parts meet and gives them common corners there, now also for games (Taskitty 242), after the owner saw the ragged opening
  behind the car's mirror. `clean/fewer.rs` takes the corners out again that cutting made and nothing needs, so that car and plane still have fewer
  triangles than before; the ship has a little more. `CleanUp::spare` leaves cuts out that are too small to see, such as between thin ropes; those faces only
  get shorter. If cuts give over 1.1 times the triangles of before and 200 more, as in the chest of Coin rush,
  nothing is cut. "One closed shape" makes every cut. Checked: shape and light the same from everywhere (tests with heaps and a small wheel), the vehicles in Blender before and after, the window in all sizes.
  Open edges stay where sheets end. Not checked: a playing game.
- Build on GitHub (Taskitty 239): with caches from `main` it took 20 minutes instead of 30, and the installer was ready after 7. The longest part was
  "everything else" (11 minutes to compile, 8 to test), so the tests of the games are a part of their own now. That split has not run on GitHub yet.

## 2026-12-25

- Clean-up goes further (Taskitty 241), after the owner looked at the ship in Blender: triangles that go on inside of something are made shorter
  (`clean/shorten.rs`), so masts end just below the deck and gun ports at the hull, without any more triangles. Parts without a picture forget where one
  would lie, so more corners are shared; the window has a switch for it, "Share more corners". Works for vehicles, the window, the assistant's tool and
  models from parts, which keep their places on pictures. Checked: rays from everywhere see the same as before, in a test with heaps of shapes and on the
  car, ship and plane, which also look the same in Blender. Corners stay apart where color or light changes. Not checked: a playing game.
- **0.5.0 is released** on GitHub, with the setup, its checksum and the licenses. It took about an hour, so releases are built in parts at the same time now
  (Taskitty 239, `build.yml`). Not checked: installing this setup from GitHub, and how long the new build takes.
- The website has a changelog (Taskitty 237): `CHANGELOG.md` with all versions, as the page `changelog/` and as `changelog.md`. `update.mjs` adds each new
  release from its notes on GitHub. What AIs read is Markdown now: `llms.md` and `llms-full.md` instead of `.txt`, and a new `agents.md` (238) that says how
  to work with the engine. The old addresses lead to the new ones once nginx has its new settings (`deploy.ps1 -Setup`). Checked: the page wide and as on a
  phone, all links on it and in the Markdown files, and how the notes of 0.5.0 will look in it. Not checked: the new nginx settings on the server.
- The website no longer says how many of something there are (Taskitty 235): front page, guides, summaries and descriptions of pictures. Limits, settings and steps
  that a reader needs stay in the guides, and so do download sizes. The clips have no such words in them. Checked: three changed parts of the front page, wide and as on a phone.
- The website's download buttons find the newest setup by themselves (Taskitty 233): a click asks GitHub which one that is (`js/site.js`), and without an
  answer within 3 seconds it takes the version that the page knows. The file keeps its version in its name, and pages no longer name a version or size.
  `latest.json` for the updater still comes with a deploy, because its checksum is worth more from the own server. Checked in Chrome, with and without GitHub.
- Version 0.5.0 is prepared, not released (Taskitty 221): release notes, installer, and all eight games back on the website with the new objects, built anew.
  Each was played in Chrome as a phone, with WebGPU and WebGL, and looked at: no complaints, 133 to 144 pictures a second on the RTX 3090.
  The front page shows what is new: nodes, painted levels, sprites from any object, things from numbers, pathfinding, models built by an assistant,
  clean-up and updates. All its pictures and clips, and those of the guides, are taken anew. The updater and the installer script did not change since
  their tests on the same day, so those were not repeated.
- The window "New model" has three ways (Taskitty 218): what is built in, found by words and put into the scene with a click; a request for the
  user's assistant, with a picture, height, detail and moving parts; and URage Now last, which can also paint the picture for the assistant. It is always there now,
  not only while URage Now runs. While an assistant builds, the window shows the model and its low-poly version grow beside the picture.
- New tool `model_build`: models from boxes, cylinders, balls, turned shapes, tubes and outlines, with cut-outs, copies, mirrored parts and groups
  that move. Writes `.glb`, `_low.glb` and the list of parts `.parts.json`, and shows the result from four sides beside the original. Skill, guide and
  tool list tell how to use it; a test builds the skill's example.
- The editor and games stopped when the program that started them closed the pipe for messages. Fixed.
  Checked: all states in five window sizes in pictures; a real editor over MCP that made a project, built and changed a stool and placed it, also with Vulkan
  and DirectX 12. Seen once each, and not again in 8 more starts: "Device is lost" with Vulkan, and "not enough memory" from the shader compiler of
  DirectX 12, with 160 GB free. The cause is not known. Not checked: a real assistant that copies a difficult picture, and real URage Now with the new window.
- Things and figures are made from numbers (Taskitty 214, new crate `real_props`): 18 kinds of things and people, a crab and a spiky ball, with
  settings, seeds, low-poly versions, colliders, lids, doors and bones. In the editor under Create, Things and Figures, with pictures; "Save as model"
  writes a `.glb`, "Replace with…" puts a model in their place; tools and skill for assistants, a guide `docs/objects.md`. All 25 models of Hunyuan3D are
  gone from the current files, and with them the sprites of the Platformer, the letters of Glyph Mine, the pictures and clips of the website, the
  guides, the presets and the levels, which showed them. Commits and releases before still hold them; the history was not rewritten.
- Second round of the objects from numbers (Taskitty 214, 223): hero, people, spiky ball, crate, chest, brazier, ruin, spikes, door, window, coin,
  barrel and drum are designs of their own now. Toppings also lie on rock, jetty, raft, ruin and ice, with leaves as a new one and small things on
  top; platforms have a body of bricks, stone, earth, wood or ice. Footsteps and trails know toppings as ground. Sprites and pixel art of the
  Platformer, letters of Glyph Mine, cards of Coin rush, pictures of the menu and the presets are taken anew. The models of the spiky ball
  contained meshes without anything in them, which other programs refuse: fixed, with a test.
  Checked in pictures: Platformer in both looks, day and night; Coin rush, all levels in both styles; Glyph Mine; Gem digger. Not checked after this round:
  any browser build (left out, so that it is finished sooner), the other games (Knockdown, Sky garden, Meltdown, Walkers, Car maker, Ship maker), and the new settings of toppings in the inspector on screen. Coin rush in JavaScript stopped once with an access violation, and not in
  three runs after that: the cause is not known. Pictures and clips on the website still show the first round (221).
- Platforms (`Block`) have a topping to choose: bare, grass, snow, sand, earth, moss, slabs, planks, ice, lava, with thickness, overhang, tufts, color,
  and sides that go on in the next block. Bricks and blades keep their size when a block grows.
- Things and figures also work with "Turn into 2D" and with melting. The clean-up of vehicles did not compile for browsers, which stopped every
  browser build of a game with vehicles: it is left out there now.
- The bot that plays Coin rush in the tests could lose the last level in the same way forever, with the old models as well. Its tries differ now.
  Checked: all tests, clippy, format; every thing, figure and topping in both styles; all games in pictures; Coin rush, Landscape, Platformer, Gem digger and
  Glyph Mine in Chrome as a phone with WebGPU and WebGL, 134 to 144 pictures a second. Not checked: Car maker and Ship maker in a browser, real phones,
  slow computers. Meltdown stopped once with an access violation while its pictures were made, and not in three tries after that: the cause is not known.
  Not done: `website/play` has the old builds, and six games stay off the website until they are built anew (Taskitty 219, 221).
- Scripts made of nodes (Taskitty 185, GAME-16): files ending in `.nodes.ron`, connected with the mouse in the new tab Nodes,
  with every script function as a node. While the game runs, wires light up and show values, and a mistake marks its node.
  The same script can be read and saved as Lua or JavaScript. New Jump and run projects can be made of nodes. Assistants have
  `nodes_catalog`, `nodes_get`, `nodes_change` and `nodes_from_markdown`.
- Nodes as Markdown (Taskitty 222): an AI writes headings, bullets and formulas, and the editor makes nodes with frames of them.
  "As text", "Markdown" in the Nodes tab has a button that copies the rules and all nodes for an AI that is not connected.
  Wrong lines are listed, and nothing is made until they are right. Places of nodes are not in the Markdown.
  Checked: a coin, a door, a platform and a player made by mouse alone, by an assistant's tools and as Markdown play in the
  editor; the mouse-made game and both presets, exported, play on Windows and in Chrome with WebGPU and WebGL; undo and redo of every step
  give the same file; all preset scripts are the same after Markdown and back; pictures of all states from 900 to 2560 wide.
  Measured (release, 1000 objects with the script): a small script 0.73 ms a frame, 5.41 ms in Lua; 500 nodes 20.2 ms, and 8.6 ms as
  Lua. The editor with 504 nodes needs 1 to 8 ms a frame, 17 ms at worst. Not checked: a real AI in a chat window writing from the
  copied rules, a person at the mouse, phones.
  Tiles and finding a way are nodes as well, with the event "When it arrives".
- The bot that tests Coin rush failed the volcano in some builds: one step of physics earlier or later, and it died 33 times in the
  same rhythm. Even one empty resource more could cause it. It now waits a different time after each try. That the order
  of systems can shift a character by one step after it is put back to the start is still so, and not looked into.
- Who set off before the ground around the goal was worked out could say that it had arrived up to 4 m too early, and stay there
  (1 of 8 runs of the tests). A way now only counts as complete when nothing unknown lies closer to the goal.
- Vehicles did not build for browsers since their clean-up came: it is left out there now, so the player can be built again.
- Figures in a crowd all come to their goal (Taskitty 228). The test with a hundred of them failed by chance, because looking for ways
  may take 1.5 ms of real time in each step: tests now have no such limit and go the same way each time. It hid two mistakes. Who had
  arrived and was nudged aside stayed up to a meter away: it now steps back when nobody walks by, without a second `on_arrive`. And one in
  200 crowds had a figure wedged for good between two that stand at their goals: these now make room for who is held up. 2400 crowds with
  other starts all arrived, most within 40 seconds, the slowest after 68. Not looked at in a game.
  Two sessions fixed this at the same time (see Taskitty 229 below). The walking code is the one of 228, as the other called `on_arrive` again after
  every step back. The tests of both stay, and the crowd is looked at after 40 seconds again, as it now goes the same way each time.
- Fixed in pathfinding (Taskitty 229): the test with a hundred agents failed in about every second or third run, and was right to. Who had arrived and was
  pushed aside by others stayed there for good, up to a meter from its goal: now it goes back when nobody comes past. And somebody could be stuck for ever
  between two that stand, where a few centimeters were missing: now they step aside. Two tests repeat both. The test with the crowd no longer looks after exactly 40
  seconds, but waits until everybody is there and stays, at most 150: how long the jam lasts differs, as looking for ways has a time limit in each
  step. Good in 600 of 600 runs on a busy computer, the slowest after 51 seconds.
- Any object becomes a sprite (Taskitty 224, ASSET-16): "Turn into 2D…" in the menu of an object in the hierarchy and the scene, and of models
  and prefabs in the assets, opens the window that made sprites from models. Children, materials, tint, scale and objects made by components (cars, ships,
  plants, tiles) are all in the picture. A model or an unchanged prefab is used as it is; anything else is copied beside the recipe, and the window says so
  ("Copy it again"). "Put in its place" swaps the object for the sprite at the same place and size, with undo. 1, 4 or 8 sides, each with all animations; the
  script function `play_toward(name, x, y)` chooses the side, in all languages. Pixel art has ready-made palettes, own ones from a picture or a file
  (`palettes/`), and mixed colors. `sprite_set` does all of it for assistants. Older sprites show as outdated once, because their colors are more right now.
  Checked: pictures of the window at 430, 900, 1600 and 2560 points; a car, a figure, a painted box, a crate with something on it, a tree and a ship (and a tilemap alone),
  smooth and as pixel art, on one ground line with a lamp left, in the middle and right; a figure to 8 sides; undo; tests for copies, renewing after a
  changed material or palette, palettes from a file and a picture, export, and the script of the guide. Not checked: macOS and Linux, and a real project of
  somebody else. Known limit: a tilemap or sprite as the source gets a flat normal map, its own one is not taken over.
- Models made of parts are cleaned up (Taskitty 220, `real_engine::clean`): faces inside of others go, corners are joined, and each
  material becomes one mesh; also cutting where parts cross, closing gaps, and cutting by a plane with a lid. Cars, ships and planes made
  from code use it in the background while the game runs, 10 to 23 percent fewer triangles (small car 23906 to 19563, ship of 18 m 33076 to
  29815, biplane 28366 to 22857; low poly 5 to 18 percent). Their draw calls were at the least already. In the editor: "Clean up…" for objects, models and prefabs, with
  numbers before anything changes, undo, and the original kept; the tool `model_clean_up`; a part in the guide about models. A cannon of 15 shapes:
  6920 to 4577 triangles, 5 to 3 draw calls. Checked: tests (crossing boxes, a box in a box, open sheets, gaps along edges, 40 random heaps, model files written and
  read), pictures of ships, planes and all cars from many sides before and after, the window in all states from 480x640 to 2560x1440.
  Cars differ in a few pixels at the rims, whose never drawn inside-out flange no longer darkens its surroundings.
  Not checked: speed on slow computers, phones. In browsers vehicles are not cleaned, as there is no second thread.
- Assistants see how fast a game is and change its quality (Taskitty 225): `game_status` has pictures a second, the longest one, the
  time for scripts and physics, draw calls, triangles and memory; `quality_set` shows and sets the level, its parts and the size of
  images. The skill has a part about speed and names every group of script functions. Tests now stop when a menu, a window, a group of
  tools or a group of script functions is unknown to the assistant. Tried through MCP in Coin rush. The numbers leave out the time of
  the graphics card, which the engine does not measure.
- Tilemaps and pathfinding work together: ways lead around solid tiles and slopes, and through gaps that a script makes. Planks that
  one can jump up through count as walls in worlds seen from above. Smooth pictures of tiles are not compressed.
- Six games with models of Hunyuan3D are off the website until the new objects are in (Taskitty 219): Coin rush, Platformer, Gem digger, Landscape,
  Car maker and Ship maker (these two have its crates and drums at the pier). One word in `play/play.js`, `away: true`, does it for the front page, the
  page of the game, the sitemap, the server and the public repository of the games. Meltdown and Glyph Mine stay. Glyph Mine holds no models, but the letters of
  its hero, chest and crates were made from pictures of them: draw these anew too. Not yet uploaded. Pictures and clips still show the old models.
- Only one game at a time (Taskitty 216): `web/check.mjs` and the scripts for pictures and clips go one after the other, and Chromes of
  several checks on one computer take turns (`web/chrome.mjs`). All 16 games good in 3 minutes, at 100 to 142 pictures a second.
- New versions are downloaded and installed from within the editor (Taskitty 204, EDIT-15, `real_editor/src/updates`). The hub and the
  bar of an open project show a quiet sign, whose card says what is new, how large it is, and downloads in the background: it can be stopped, and goes on
  after a broken connection or another day. The next click asks about unsaved work, closes the editor, runs the installer without questions
  and opens the editor again with the same project. "Later", "Leave out this version", and "Check for updates" in the hub, the File menu and the
  settings. The address is built from the version, size and SHA-256 from `latest.json` are compared twice, and a wrong file is deleted. If the installation fails,
  the old programs come back and the old editor opens and says so. `real_mcp` may keep running: it is renamed, tells assistants what goes on and waits.
  "Check for updates" is a button in the hub above the version, and in the File menu and the settings. It looks whatever the switch and the limit
  of once a day say, and always answers: looking, the newest (with number and time), a newer one, or no connection with "Try again".
  An example that the user changed is no longer written over. From source, on macOS and on Linux the card links to the release.
  Checked on this computer with a pretended 0.4.1 and 99.0.0 beside the real installation (`installer/test_update.py`): the whole way from a
  project with unsaved changes and two assistants, and from the hub; stopping and going on; a connection that breaks every 8 MB; a forged file; a missing one; a full
  disk (pretended); a second window; an installation that fails in the middle. Pictures of every state at 1600x900 and 900x600. The real installation
  stayed as it was. Not checked: a real release from GitHub, an installation for all users (Windows asks for permission there), other computers and
  virus scanners, the messages of macOS and Linux on such computers. Versions up to 0.4.1 do not have this yet and need the installer once more.
- The window "New model" says before anything is made that the license of the AI model decides where a game may be released (Taskitty 215):
  Hunyuan3D leaves out the EU, the UK and South Korea. Also in `model_generate`, the skill and the guide about models.
- Planned, not built: a free asset library in the editor and on the website, after 0.5.0 (Taskitty 205, `asset-library.md`, LIB-1 to LIB-8).
- The front page shows the trees that grow from numbers, and the cars, planes and ships from code (Taskitty 201). Lines that called
  digging, own shaders and browser exports a thing of the next version are corrected. The example `plants` has a meadow for its picture.
- Fixed (Taskitty 202): the editor stopped with an error of the graphics card when a small picture without a sky, such as those of
  files, was drawn while a scene with mirror images showed. The surroundings now choose their programs themselves; a test repeats it.
- The logo is a new gem (Taskitty 197): a real cut shape with a flat top, seen from a little above and to the side, with the light
  from the top left. `website/tools/gem.mjs` holds the shape; `update.mjs` writes it into the website, its page icons, the letters in
  `site.js` and the editor's `gem.rs`, and `share.py` makes `logo.png`, `installer/icon.ico` and the pictures for links. The spikes at its
  corners in the editor came from a line around each face; now lines lie only below inner edges. Checked with pictures: the menu of the
  logo in the hub and in a project, as image and in letters, the website in Chrome as computer and phone, icons from 16 pixels on.
- The player drives in the Car maker and sails in the Ship maker (Taskitty 194, DEMO-7, `crates/real_demos/src/makers`). "Drive"
  or WASD starts, "Watch" is the old round, and all settings also work on the way. A coast road with two ramps goes around the island;
  ground, trunks, rocks, pier and crates are solid. `drive.rs` gives each kind its numbers for `CarPhysics`, changed by its size, weight,
  wheels and spoiler; a car turns level in the air, R puts it back on its wheels, and the sea gives it back. `sail.rs` moves the ship with
  sails, rudder and anchor; it stops at the shore, the pier and rocks. Keys, gamepad, five buttons for fingers, sounds made from code.
  The mouse is never caught here: dragging looks around. Rust games without scenes get the physics from `real_runtime::driving`.
- Roads (`real_paths`) took each new tire mark for ground and laid themselves anew, up to 137 ms for one step after a while of
  driving. What is see-through is no ground now, and a step stays at 2 ms.
  Checked: every kind of car, also the smallest and largest, drives around the island with the keys in a test; pictures of a drift, a jump and
  all menus from 360x640 to 1920x1080 in both styles; Chrome with WebGPU and WebGL with keys and with two fingers, also inside the pages
  of the website. Not checked: a person at the wheel, a gamepad, a real phone, how it sounds to an ear.
  The builds in `website/play` grew from 17.6 to 24.5 MB (8 MB to load), as the physics is in them now.
- Compressed images on the graphics card (Taskitty 198, REND-30): BC7 and BC5 on computers, ASTC, ETC2 and EAC on phones, today's
  way where a card reads none. `render/blocks` has encoders of our own, and the engine compresses when a game shows an image, not
  when it is exported (why: `decisions.md`). In a window the exact image shows first and the compressed one takes its place from
  the background. Exact stay: pixel art, sprites, interface, sky, fewer than 128 x 128 pixels, sides that 4 does not divide, images
  that scripts draw, and those that would lose too much. A project can turn it off (`compress_images`) or leave out files
  (`exact_images`): in the settings, with the right mouse button on an image or model, or with the tool `image_exact`. No script
  function was added. `FrameStats` has `image_memory` and `image_memory_saved`.
  Measured on the RTX 3090 at 1920x1080 (`--example images -- games/coin_rush <folder>`), three times each: Coin rush 64.5 to 17.0 MB,
  Night watch 55.9 to 15.0, Gem digger 19.5 to 5.9. A picture takes as long as before. The first one takes 15 to 160 ms
  longer when all is compressed at once, as for `--shot`; with a window it does not wait. In Chrome the work runs for about two
  seconds after the start, with 72 pictures a second instead of 144.
  Fixed on the way: the editor crashed when the small picture of a model came just before the surroundings of a scene that glows.
  Checked: pictures of seven scenes side by side, no difference to be seen; Coin rush, Gem digger, Sky garden and Glyph mine in Chrome with
  WebGPU and WebGL; blocks read by other decoders (Pillow, Chrome's software renderer); ASTC and ETC2 in Coin rush with
  that software renderer, for its first five or six images; the editor in three window sizes (`--shot <folder> images`).
  All eight games in `website/play` are built with it and were played in Chrome, twice, with both renderers. Pauses in Coin rush after the
  start: up to 70 ms, and up to 111 ms in the build from before (four runs each). Not checked: a real phone, a Mac, weak cards.
- Tilemaps (Taskitty 199, REND-12, part of EDIT-10), crate `real_tiles`: `Tilemap` shows a map
  (`levels/x.tilemap.ron`, text with a sign per tile) with a tileset (`tiles/x.tileset.ron`). Tiles choose their edges by their
  neighbors, move, glow, are solid, slopes or planks one can jump up through. Layers with depth, 2D lamps and shadows, stylized and
  pixel art. Solid tiles join into large shapes, so nobody gets stuck on seams. The editor has a panel with pencil,
  rectangle, fill, eraser, pick, mirror, turn and layers, and a window for tilesets. Scripts of all languages have `tiles.*`
  and keep changes in saved games. Assistants have `tilemap_make`, `tilemap_paint`, `tilemap_get`, `tilemap_layer` and
  `tileset_change`. The preset "Jump and run" in 2D stands on tiles drawn by `games/tools/tiles/build.py`.
  Measured with 1000 by 1000 tiles in two layers on an RTX 3090: 8 to 512 draws, prepared in under 1 ms; as a game in
  Chrome 144 pictures a second (the most of that screen) while running and breaking tiles, the longest took 8 ms.
  Checked: one level of three maps, painted by hand (with the mouse of the picture tour), by an assistant through MCP and broken by a script, plays in
  the editor, exported for Windows and in Chrome with WebGPU and WebGL, in both looks, with a lamp; the preset is
  finished by a bot; Windows' older shader compiler; pictures of every tool at four window sizes. Not checked: a person
  painting, phones, weak graphics cards, Firefox and Safari, the games on the website (not rebuilt).
- Pathfinding (Taskitty 200, GAME-9). The new crate `real_nav` works out from everything solid where a figure of a radius,
  height, step and slope can walk: on several floors, ramps, dug ground, and in 2D from above. `NavAgent` walks to a place or
  after an object, goes around others, and works without a body, with a RigidBody or with a CharacterController.
  Doors, crates, tunnels and melted rock only renew the tiles around them, in the background. `NavLink` leads over gaps and
  up ladders, `NavObstacle` changes how a thing is in the way. Scripts of all languages have `walk_to`, `on_arrive`, `nav.path` and
  more, and scripts from Unity have `NavMeshAgent`, `NavMeshObstacle` and `NavMesh`. The editor shows walkable ground in blue and ways in
  yellow, has Create > Walking, and the assistant has `nav_agent`, `nav_link`, `nav_show` and `nav_path`. The Adventure preset has a
  slime that hunts the player around walls. Guide: `docs/walking.md`.
  Rapier no longer looks for things to push once per hit when there is nothing loose near a character.
  Measured (`--example walkers -- --measure`, a hundred figures, a whole step without drawing, while other builds ran):
  0.5 ms without bodies, 0.7 to 1.4 ms with kinematic ones, 3 to 5 ms with CharacterControllers. With those, single steps took
  8 to 10 ms in quiet moments and up to 40 ms while the computer was busy; not measured on a quiet one.
  Checked: tests for corners, ramps, two floors, doors, digging, links and crowds; pictures of the editor in 3D and 2D; the slime in
  the editor and exported in Chrome with WebGPU and WebGL, in 3D and 2D (144 pictures a second); the exported game for Windows
  starts and shows its picture; the crowd in Chrome with both. Not checked: weak computers, a real phone,
  a person playing, and the slime's hunt in the Windows export. Not made: jump and run games seen from the side, and kinds of ground with a cost of their own.
- Many lamps (Taskitty 196, REND-34): 256 shine in one picture instead of the 8 nearest, and those out of sight do not count.
  `render/lamps.rs` cuts the space around the camera into 40 slices along each axis; each slice has a bit for every lamp that
  reaches into it, and a place only looks at lamps that are in all three of its slices. All of it fits into one buffer of
  16 KB, the most that WebGL2 allows, as there is no room for another image. Every surface uses it: usual, drawn, low poly,
  the plain one for weak cards, terrain, melting rock and smoke. Browsers refuse `fwidth` in such a loop, so drawn surfaces work it out
  themselves. Measured on the RTX 3090 at 1920x1080 (`--example lamps -- --time`): 8 lamps 2.4 ms, 256 lamps
  2.9 ms. With 8 lamps the picture is the same as before. Checked: Chrome with WebGPU and WebGL shows all lamps at
  144 pictures a second; Coin rush, Gem digger and Meltdown play in both. Not measured: weak cards and phones.
- Airplanes (Taskitty 195, PHYS-11). `PlanePhysics` (`real_physics/src/plane.rs`): wings carry by speed and by the
  angle of the air, stall when too slow or too steep, drag, flaps, rudders, three sprung wheels (shared with cars in `wheels.rs`), and
  a `help` that gets the plane level and keeps it from stalling. In 2D it flies from the side and rolls upright after half a
  loop. `real_vehicles` makes four planes from numbers: trainer, stunt plane, biplane, jet, with propeller, rudders,
  flaps, and wheels that fold in. The sounds `propeller` and `jet engine` and the mesh `ring` are built in. Scripts of all languages
  have `fly`, `air_speed`, `climb`, `bank` and `stalled`. New preset "Flying": a runway by the sea, rings between islands,
  landing, in 3D (behind the plane, over its nose or both) and in 2D, with buttons for fingers.
  The idea comes from Airplane_Tutorial (skiwee45), based on Aircraft-Physics (MIT, Ivan Pensionerov); no code or model is used.
  Checked: `real_editor --shot <folder> flying` flies with the keys of a player through all rings and lands, in 3D
  and 2D, and shows every plane in both styles and views; phone layouts upright and sideways; the exported game in Chrome with
  WebGPU and WebGL; an assistant made and flew one through MCP in the open editor. Not checked: a person at the stick, a gamepad, a real phone, how the engine sounds to an ear.
- The checks for the Windows user name in builds find it only at the start of a word now, as in every path. The word "Trainer"
  held it by chance and stopped the build of the browser player; `games.py` would have broken that word inside of the games.
- Cars drive with physics of their own (Taskitty 193, PHYS-10, `real_physics/src/car.rs`): `CarPhysics` holds a body
  over four wheels with springs, dampers and a bar against leaning. Grip depends on how hard a wheel is pressed down
  and falls when a tire slides, so cars lean, slide, drift with the handbrake and jump over ramps. They stand still on
  slopes, go along with moving ground, turn upright in the air and get back onto their wheels. In 2D it works from above. The
  idea of an arcade car that is simple to tune comes from ArcadeCarPhysics (MIT, Sergey Makeev); no code or
  model of it is used. `TireMarks` (`real_runtime/src/tires.rs`) leaves marks, smoke and dust in the colors of the
  ground. Generated cars show their wheels where the springs hold them. Scripts of all languages have `drive`,
  `car_speed` and `sliding`. The Kart preset drives with it: numbers for each of the six cars, handbrake for keys,
  gamepads and fingers, a ramp, R to start again, a camera that swings out in drifts.
  Checked with pictures of all six cars, of drifts and a jump, in 3D and 2D, on six kinds of ground in both styles
  (`cargo run -p real_runtime --example driving`), and the exported kart in Chrome with WebGPU and WebGL. Not checked:
  a person at the wheel, a gamepad and a real phone. Asphalt made from the ground material no longer counts as earth, so
  feet leave no prints on it either.
- Smaller meshes on the graphics card (Taskitty 121, REND-31, `render/packed.rs`): 28 bytes for a point instead of
  36, indices of 16 bits up to 65,535 points, and triangles sorted so that the card computes about 27% fewer points
  for models that share them. The hero takes 31% less memory. What is see-through and what changes while the game runs keeps
  its order. `FrameStats::mesh_memory` tells how much all meshes take. Pictures are the same as before. On this
  computer (RTX 3090) the time for a picture did not measurably change; weak cards were not measured. Checked in
  Chrome with WebGPU and WebGL: Coin rush, Gem digger, Meltdown and a three.js page.
- three.js scripts: the rest of the first layer (Taskitty 188, GAME-23). Canvases are drawn in Rust now
  (`js/canvas.rs`, `js/letters.rs`, `three/canvas.js`): text with fonts of the project or the computer, lines,
  shadows, clips, filters, all ways to mix. New in the engine: `PictureCamera` draws what one camera sees into an
  image, always or once (`render/picture.rs`), `Layers` says who sees what, `DrawOrder`, `OwnLight`, `on_top`
  and `turn_images` for materials. With them `WebGLRenderTarget`, a second camera on top, six images as the sky, flat
  pictures as the background, turned textures, `depthTest: false` and `renderOrder` work. Two new comparison pages,
  `canvas` and `targets`, look like the real three.js in Chrome, besides the smoothing of letters. Exported to a
  browser and checked in Chrome with WebGPU and WebGL, as a computer and as a phone. 6000 thrown away canvases do not pile up
  in memory. Not checked: a real phone. The shader changed, but the website's games stay as they are until they are built
  for another reason. Scene files, the editor and its tools do not know the new cameras yet (REND-43).
- The website's bar over the games no longer covers what the games write (Taskitty 190). Where it would break
  into more rows, it says the same shorter ("19 draws", icons without words, "Full", "Back" in Glyph Mine), but
  only if that saves a row. It covered the text at the start of a level and the stick in Glyph Mine, the
  number of crystals in Meltdown and Gem digger on small phones, and the keys in Glyph Mine's menu on the
  front page. Only `website/play` changed, the games are the same. Checked in Chrome: all games at 667x375 and
  390x844, Glyph Mine at five more sizes and inside the front page, turning the phone, the settings,
  and `web/check.mjs`. Not checked: a real phone. Not deployed yet.

## 2026-12-24

- The website's eight games are built again with the changed shader (Taskitty 189). Played in Chrome as a phone,
  each with WebGPU and WebGL, and compared with the builds before: they look the same, and the landscape
  measured alone keeps 144 pictures a second. `web/check.mjs` pressed Settings instead of Play in Glyph
  Mine, and now plays it. Not checked: a real phone. Not uploaded: `publish_games.py` has to run before
  the next deploy.
- Scripts written for three.js run in the engine (Taskitty 182, GAME-22). A file that imports `three` and
  has no `export default` is a page: math, shapes, materials, animation and add-ons are JavaScript of
  our own with the same names (`crates/real_script/src/js/three`), and `renderer.render` hands the scene to
  the engine (`three.rs`). New in the engine for it: `FixedMatrix`, `Tint`, `PlainLight`, `NoShadow`, `SpotCone`,
  other shapes of fog, light without the curve of film. "Spotlight" is a new kind of object in the editor.
  `games/three_js` is a small game with it, and `docs/threejs.md` the guide. Four pages are drawn by the engine and
  by the real three.js in Chrome for comparison (`games/tools/three_pages`): nearly the same, but very bright light
  keeps more color, and mirrors only show a plain sky. 3000 meshes with 500 of them moving take 9 ms a step on this
  computer in a build for development. Checked in Chrome with touch, WebGPU and WebGL: 144 pictures a second. Not
  checked: a real phone and `PointerLockControls` with a real mouse. Missing: text in canvases, pictures drawn into textures,
  skies of six images, own shaders, HTML.
- Programs start on computers whose graphics driver crashes (Taskitty 187, SHIP-4). Reported from a computer with
  an old Intel processor and its built-in graphics: white window, crash, and it worked at the second
  start. `real_engine::start_safely` runs the first start in a second process and tries Vulkan twice,
  DirectX 12 and OpenGL, until one shows 20 pictures. The way that worked is kept per program and version.
  Reports go to `%LOCALAPPDATA%\A Real Engine\reports`, and a message says when nothing works. The
  programs also have 16 MB of stack, and no longer need Microsoft's runtime library, which the
  installer did not bring. `WGPU_BACKEND` switches all of this off. Not checked: a computer with
  Intel graphics, so it is not proven that this was the cause.
  Checked with the release programs: a fresh computer, a second start, no Vulkan, a process that dies two or
  four times, a damaged game, no graphics library, and `editor_open` of the assistant. Version 0.4.1 is ready
  with it, with a setup in `dist/installer`. Published as release 0.4.1 on GitHub, checksum compared. The live
  website leads to it.
- The website's download is at the top (Taskitty 186): the first button starts it, with version and size
  below, and the bar of every page has a Download button. `update.mjs` takes all of them from the
  newest release, now 0.4.1. Checked in Chrome at six widths. Live.
- The kart preset has cars from the generator instead of the kart models, and players choose one
  of six kinds in eight colors, before driving and later with C or a button (Taskitty 184). Each
  kind has its own speed, acceleration and turning. 2D shows the same cars from straight above.
  Wheels of a scaled car now roll as far as they should. Checked: a test chooses and drives cars in all kart
  presets, and pictures of all six at four screen sizes in 2D and 3D. Not checked: a real
  phone or gamepad. After 0.4.0, so not part of that release.
- Cars no longer lose their body after many changes (Taskitty 183). The four wheels share their
  meshes, which went four times into the pile of meshes to be used again, so a later car got one
  for its body and its wheels. Checked: a test that compares 60 cars with fresh ones, and 40 surprises in
  Chrome for cars and ships in both looks.
- Version 0.4.0: everything since 0.3.1 below. The crash in Glyph Mine (Taskitty 164) is not solved
  and is named in the release notes.
- Vehicle maker became two demos, Car maker and Ship maker (Taskitty 181), because cars and ships have a
  builder each. Both programs are made from `real_demos/src/makers`, on the same island. Each has its
  card, page, share and loading picture, and the old address leads to the Car maker. Checked: tests of
  every control at three sizes, pictures, Chrome with WebGPU and WebGL as a phone and from the front
  page. Not checked: a real phone.
- The deploy with games on the own server works: it serves all seven, compressed.
- The programs of the website's games live in a repository of their own (SHIP-26, Taskitty 177),
  `sysoutch/A-Real-Engine-Games`, served by GitHub Pages. This repository no longer grows
  with every build (the old builds stay in its history), and a deploy sends 39 MB
  instead of about 200. `publish_games.py` uploads them, each named after its content, and
  `deploy.ps1` first checks that all are there. Checked: all seven games from GitHub in Chrome with
  WebGPU and WebGL, the message when GitHub cannot be reached, and what a deploy would send.
- The website's server keeps the games itself, and GitHub is the backup (Taskitty 180). With each
  deploy `fetch_games.sh` runs there: it links what the server has, fetches new versions from GitHub,
  checks them and keeps the versions of the website before. Checked: whole deploys into a folder on
  this computer (new, repeated), a new version, a damaged file, GitHub down, and all games in Chrome
  from either place.
- The website looks like the games (SHIP-25, Taskitty 174): between its parts stand grass,
  clouds, waves, melting rock, bushes, a fence, mushrooms, firs and more, in two layers that move
  against each other (`website/tools/edges.py`). Buttons are nailed boards, cards are slabs of
  slate, rock or taped paper (`materials.py`), and pictures are cut out as leaves, torn
  paper, boards or strokes of a brush. Cut and round corners were tried first and looked wrong.
- The first page has "Get it on GitHub", and a button under the slides that plays the game in the
  picture right there (Taskitty 175). New part "Dig, melt and build" with Meltdown, Gem digger and
  the new demo **Vehicle maker** (`real_demos/src/vehicle_maker`, DEMO-6, Taskitty 176). Sizes on
  the page now say what is loaded: servers send the games compressed.
- A pause menu in Meltdown, Gem digger and Vehicle maker (Taskitty 179): P, Escape, Start on a
  gamepad or the button at the top. It stops the game and frees the mouse. It also opens when a
  browser or another window takes the mouse, for which scripts have the new `input.mouse_locked`.
- New sounds for the Melt Gun (Taskitty 178, `real_runtime/src/melt/sounds.rs`). The old noise
  jumped between random values 3,200 times a second and had a seam in every loop, which
  crackled. Checked: a test for jumps and seams, and no gaps in Chrome while firing. Not heard by
  a person yet.
  Checked: the pages at 390, 768, 1024, 1440 and 2560 in Chrome, all seven games as a phone with
  WebGPU and WebGL. Not checked: a real phone, Firefox, Safari.
- C# scripts written for Unity work as they are (GAME-21, Taskitty 172): 17 files in
  `real_script/csharp/unity`, namespace `UnityEngine`, written from scratch. Guide `docs/unity.md`.
  Z is mirrored on the way, so forward stays forward (`decisions.md`). What is missing gives
  an error that says what to write instead. New for all languages, because the layer needed
  them: `active`, `copy`, `tune`, `playing`, `find_with`, `camera.pixels`, `physics.raycast_all`,
  `physics.sweep` and `physics.overlap`. `on_touch` and `on_leave` also give whether
  it was a sensor, and the collider.
  Checked: 17 tests in `real_runtime/tests/unity.rs` play ordinary scripts in scenes: player,
  camera, pickup, spawner, 2D platformer, character, menus, order of the calls, copies,
  a changed script in a running game, mistakes. The inspector in a picture of the editor.
  Not checked: large projects from Unity, Linux, macOS, exported games by hand. Code editors
  underline names that both sides have (`Input`, `Time`), although the game runs.
- New look of the website (SHIP-24, Taskitty 173). The first page opens with six pictures from
  the engine that fade into each other while the camera moves slowly (`pictures.py hero`). The
  landscape one can fly through has a section of its own. Sections are sheets with round
  corners, the facts are cards, and headings, cards and pictures come in while scrolling
  (`js/motion.js`, `_motion.scss`). Dust, snow, fireflies or letters drift behind some parts.
  Phones have a menu. Guides, 404 and the loading screens of the games follow. With reduced
  motion nothing moves by itself, and without scripts everything is there. Clips show
  their picture then, where Chrome used to paint them black.
  Checked: every screen at 390, 768, 1024, 1280, 1440 and 2560 in Chrome, frame rate about the
  same as before, all four games with WebGPU and WebGL. Not checked: a real phone, Firefox, Safari.

- C# scripts are named like their class (Taskitty 171): the editor makes `BigEnemy.cs`, and the
  scripts of `coin_rush_csharp` are renamed. `big enemy.cs` still works. Checked: tests, one of
  which plays the C# game to its end.
- Mirror images of what is not on the screen (REND-23, Taskitty 17): `render/around.rs` keeps six
  small sides around the camera in one image, with distances, and draws one of them every
  third picture at most. `around_image` in `shader.wgsl` follows a mirrored ray through it.
  The part Reflections has Off, Medium (screen only), High and Ultra. Costs 0.2 to 0.9 ms at
  1920x1080 here. WebGL has room for 16 images and all are in use, so the
  surroundings share one (`extra_map`) with the shadows of 2D lights: with those there are none. Checked: 3 tests, pictures of the Landscape example in both looks,
  all games in Chrome with WebGPU and WebGL. Not checked: a phone.
- Cars and ships made from code (GAME-18, crate `real_vehicles`, Taskitty 150): the components
  **Car** (go-kart, small, sports, off-roader, pickup, van) and **Ship** (1 to 3 masts, sails,
  cannons, pirate or not), each with a seed and settings, for both looks, with simple shapes
  far away. Wheels roll and steer by themselves, ships rock on the waves, one can walk on
  their decks. In the editor under Create > Vehicles, in the guide and for assistants.
  Checked: 5 tests, pictures of every kind in both looks and in the editor. Not checked:
  a browser, a phone, driving one by hand.
- Footprints and dust in the color of the ground (GAME-19, Taskitty 170): the component
  **Footsteps** in `real_runtime`. It reads what is shown below a foot: materials, paths,
  painted terrain, and sprites in 2D. Prints are children of the ground, so they ride on
  floes. In Coin rush (all three languages), Gem digger, the platformer and new projects.
  Checked: pictures of seven kinds of ground and of all levels of Coin rush in both looks,
  3 tests. Not checked: a phone.
- Paths and roads as one object (GAME-20, crate `real_paths`, Taskitty 167): **Pathway** with points,
  eight surfaces, sides and lines. It is cut out of the ground's own triangles, so it lies
  right in both looks. Its points are moved with the mouse. Worlds from maps use it.
  Checked: 4 tests, one with the mouse, pictures in the editor and of the Landscape example.
- Trunks sway with their leaves (Taskitty 168).
- A faster first start in the browser (REND-37, Taskitty 154): the programs of the graphics
  card are made aside while the loading picture is shown. Coin rush in Chrome with an empty
  cache: 11.1 s to 2.2 s with WebGPU, and 1.4 s with WebGL.
- Code blocks of the guides show their language and have a button that copies them; those
  inside of lists were not shown as code at all (Taskitty 165, 166).
- Characters and things ride on moving platforms (PHYS-9), in 2D and 3D: sideways, up, down,
  in circles, turning and tilting, moved by place, speed, a parent, an animation or as a
  floating body. Before, a character in 3D stayed behind on a floe, went down on a lift in
  hops, did not turn with it and lost its speed in a jump. `CharacterState` has a new
  `ground_velocity`; `Velocity` of a character is the one on the platform. Animation States
  do not count the speed of the platform, so the hero stands still on a floe. A dynamic body or
  character below a parent that moves is not dragged along any more, unless the parent jumps.
  Checked: 126 rides in 3D and 90 in 2D at 31, 60 and 144 frames a second, jumps, walls,
  squeezing and teleports, the floe, slab and stone of Coin rush,
  the platform of the 2D platformer, and all levels by the bots.
  400 colliders, 300 boxes and 40 characters without platforms take as long as before.
  The bot gets 600 seconds for the last level: it only passes its balls by luck.
  Not checked: by hand, in a browser, pictures. Known: balls roll on platforms that speed up,
  and an animated part of a model with a Rigid Body of its own does not carry.
- Rock that melts is merged into main (Taskitty 162), with its guide on the website and in the
  README. Checked in Chrome with WebGPU and WebGL: each of the four weapons fires and melts,
  "start again" makes the rock whole, about 140 frames a second while firing, and a crystal
  can be melted free and taken. All 326 tests passed. Open: the Lua library crashes the demo
  tests at times (Taskitty 164). Not checked: a real phone, and Meltdown as a whole.
- Rock that melts (REND-41, Taskitty 162), the crate `real_melt`: the component **Meltable**
  lets any closed mesh get hot, glow, run down, get real holes and cool down to scorched
  glass. Colliders follow the holes. The heat is worked out on the processor in a small
  grid, so it runs in WebGL2 too, and the grid and its surfaces are shared with
  `real_terrain`. **MeltWeapon** is a heat beam, a cutting laser, a plasma cannon or a
  thermite launcher, with beam, sparks, smoke, light and sound. In the editor under
  Create > Melting, for scripts as `melt.*`, for assistants as `melt_make` and
  `melt_weapon`. Demo `games/meltdown`, guide `docs/melting.md`.
  Checked: all states on High, Low and Lowest; the demo in Chrome with WebGPU and WebGL2, as
  a phone both ways up and at 1440x900; Lowest in both; DirectX 12 with the old compiler.
  Work of the page for each picture in Chrome on a fast computer: 1.2 ms cold, 2 to 2.5 ms
  while firing, 1.7 ms while it glows, and as before once it has cooled. With the processor
  slowed down to a quarter: 7, 13 and 10 ms.
  One test shoots and melts from Lua, TypeScript and C#.
  Not checked: a real phone, macOS, Linux. Not done: the pages for the website.
  Found while testing, and not from this: the Lua library (`omnilua` 0.7.6) sometimes ends
  the test program of `real_demos` with an access violation, in Glyph Mine's third level.
- "Lowest" draws with the small programs that until now only stood in where a driver refuses
  the large ones (Taskitty 161). They know lamps, glow, shadows, sand and the low-poly look
  now. Without a graphics card (Chrome's software drawing, 480x270), Coin rush went from 8 to
  about 19 pictures a second. All levels: no reading of shadow maps when shadows are off or
  the side faces away, one look instead of nine for crisp shadows, and no clouds mirrored in
  rough things. "Low" gained little, it stays at about 4 there. Not checked: a real weak
  computer.
- 2D lights keep what they found out until the lamp or something near it moves (Taskitty
  152). In four seconds of Glyph Mine in Chrome it took 640 ms before and 25 ms now, and all
  of the game's work went from 3.8 to 2.2 seconds.
- Shader files work on the surface Toon too: the file gives the color, the engine draws the
  steps of the shade (Taskitty 156). Files that move corners take away the outline.
- No foam on what the player holds into the water, and the shader demo's green glass is green
  on low quality too (Taskitty 163).
- Ground to dig in (REND-40, Taskitty 146), the crate `real_terrain`: ground made of volume
  with caves, arches, tunnels and overhangs, solid, with grass and flowers on it. The
  editor has a tool Shape (T) with brushes to add, dig, smooth, flatten and paint, and four
  starting shapes under Create > Ground. Scripts have `terrain.*`, assistants
  `terrain_make`, `terrain_shape` and `terrain_get`. Demo `games/gem_digger`, guide
  `docs/terrain.md`.
- A quality "Lowest" (Taskitty 158): half the width and height, no shadows, antialiasing or
  soft edges. Soft edges are on low in all others. Auto can go down to it.
- New trees and bushes (Taskitty 145): plants made by the engine (component **Plant** with
  kind, seed, height, colors, snow and blossoms) instead of the old models, everywhere, and
  a toon look for materials (Taskitty 149).
- Merged and built once for all of it: the four games of the website and the web player.
  The pictures of the front page have a script now, `website/tools/pictures.py`. All
  pictures and clips of the website and its guides are new, with the guides "Shaders" and
  "Ground to dig in" and a part on the front page for each.
  Checked: the four games in Chrome with WebGPU and WebGL, "Lowest" in Coin rush, and the
  website at 1440 and 390 pixels. Not checked: real phones, macOS, Linux.
- Custom shaders (REND-15, Taskitty 30). A material can name a `.wgsl` file of the project
  that sets the surface and moves corners. The engine adds light, shadows, fog and quality.
  Up to 16 values and 2 images, in the inspector per material and per object, and from Lua,
  C# and JavaScript. Files reload when saved. A mistake names its line, and the object
  turns pink and black. Example `custom_shaders`: a liquid, glass, bullet holes, cloth.
  WebGL2 has room for 16 images in a program, and all are used now: a test fails if one
  more is added.
  Checked after merging: all 304 tests; the example, Coin rush and Gem digger in Chrome
  with WebGPU and WebGL2; the example also at desktop size; the editor in pictures. Not
  checked: C# and JavaScript with shader values in a running game, real phones.
- The picture tests no longer hang (Taskitty 155). A renderer without a window opened all
  graphics interfaces, OpenGL too, and then drew with Vulkan. Each OpenGL instance of wgpu
  has a thread of its own. When it ended while another renderer opened or closed, NVIDIA's
  OpenGL driver locked up: the ending thread held the lock Windows has for libraries and
  waited for the driver, and the driver waited for threads to end. In all 7 hung
  runs an ending thread was stuck there. `Renderer::headless` now asks Vulkan, DirectX 12 and Metal first, and
  OpenGL only if they have no real graphics card. Windows of games open as before.
  Checked, four test programs at a time: before, 7 of 32 runs hung; the same program with
  OpenGL turned off, 0 of 40; with the fix, 0 of 60, and 0 of 24 with one test at a time.
  Not shown: the hangs and the one crash seen with one test at a time. They did not come
  back in 124 runs of the old program, so it is not proven that they have the same cause.
- Merged four branches: the new kart from single parts (Taskitty 144), JavaScript and
  TypeScript scripts (GAME-13, Taskitty 29), thinner far grass and loading in the
  background (REND-27, REND-36), and the ready-made interface parts (GAME-14, Taskitty 38).
  What no branch could know of the others was added: JavaScript and TypeScript have the
  functions for loading, themes and interface parts with their types, and the game finds
  models, images and materials that only a `.js` or `.ts` file names (backticks too).
- Glyph Mine burns with loose letters again that rise, sway and cool down, all of them
  text (Taskitty 151). The first version took 17 ms of every frame: each new size of a
  letter was drawn anew. A `Text2d` that is scaled now only gets letters of whole pixel
  sizes, for every game. Now the fire takes less than 1 ms in a build for tests.
  Fires outside the picture rest.
- The repository on GitHub is called `A-Real-Engine` now. Links to the old name, clones and
  the download of the installer are redirected (checked).
- The qualities Low and Medium have no antialiasing, High and Ultra four samples (Taskitty
  153). With Auto it stays as it is while the game plays, because changing it builds all
  programs anew.
- Better mirror images (Taskitty 159). Things that mirror were missing in each other: the
  floor showed the sky where the golden ball should be. Now the first step of the picture
  draws them too, without mirror images (`shiny_twice` in `gpu.rs`), ground as a cheap
  sketch. The ray goes over the screen in even steps, finds the exact place where it goes
  in, and reaches 250 meters instead of 43. That took the teeth from the rims.
  Costs up to 0.4 ms at 1920x1080 on a fast graphics card, measured against the version
  before.
- Weak computers (Taskitty 161): a player had 4 to 6 pictures a second on High, 20 to 28 on
  Low and 60 with the plain gray look, so it is the colors of the pixels that cost. The
  website started with a fixed High on computers. Now it starts with Auto everywhere, and
  Auto steps down without waiting below 25 pictures a second. Still to do: cheaper programs
  for Low.
- The website's pictures have smaller sizes for where they are shown small (Taskitty 160).
- Checked after the merges: all tests; the four games in Chrome with WebGPU and WebGL; three
  of them on an emulated Android phone in full screen; Coin rush in JavaScript and the
  interface parts exported for browsers, the first also played with WebGL; the front page and
  the guides at 1440 and 390 pixels. Not checked: a real phone, a gamepad.
- Found, not solved (Taskitty 154): without WebGPU, the first start of Coin rush on Windows
  takes 25 to 30 seconds, because the browser translates the shaders one after the other.
  The ground alone takes 12. It was the same before the merges. The next starts are quick.
- Found, not solved (Taskitty 152): in Glyph Mine the 2D lights take 2 of 9 ms per frame.

## 2026-12-23

- Full screen on phones (Taskitty 147): the games of the website and exported games hide
  the browser's address bar with the first touch, and again with the next one after it was
  left. The website's games have a button that ends it for good. For exported games it is
  `full_screen_on_phones` in the project's settings, on unless changed. Both have a
  `manifest.json` for the home screen, the only way on iPhones.
  Checked in Chrome on an emulated Android phone, upright and sideways, and an exported
  game with the option on and off. Not checked: Firefox on Android, iPhones, the home
  screen. Automated browsers on a computer refuse full screen, so only a phone shows it.
- Merged: prefabs can be edited (AI-12, Taskitty 89) and exports are smaller (Taskitty 88):
  the pack of Coin rush went from 11.3 to 8.7 MB, of Glyph Mine from 1.8 to 1.4 MB.
  Checked after the merge: all tests, the browser player built anew, an exported Glyph
  Mine on the emulated phone, a 2D prefab opened in the editor.
- 3D games on phones (Taskitty 133): Coin rush and the landscape stopped with "unreachable
  executed" on a phone. With WebGL a graphics driver may refuse a program, and wgpu then
  ends the game. Most likely that was the program of the ground, with 116,000 characters.
  Now `Pipelines::build_or_simpler` takes a small stand-in (`fs_*_simple`) for whatever is
  refused, the relief of the ground is left out for WebGL (`relief{` in `shader.wgsl`,
  92,000 characters), and the page shows the engine's own error, the graphics chip and
  the browser (`data-failed`, `data-graphics`, `data-refused`).
  Checked in desktop Firefox set up as a phone: the same message with that program
  refused, and with the fix both games run, also with nearly all large ones refused.
  All four games pass `web/check.mjs` in Chrome with WebGPU and WebGL.
  Not checked: the phone itself, so the reason there is not proven.
- 2D games on phones are sharp (Taskitty 135): they started at half the size and never
  grew. Flat games (`Quality::flat`, found out from the cameras) start with the full
  picture and only get smaller when the phone is too slow.
- Glyph Mine is text everywhere now (Taskitty 141): hearts, menus, buttons, sliders, the
  stick, the red of a hit and the dark between levels are letters on one grid, drawn by
  `ascii.lua`. Flames and sparks are letters on a grid too (`spray.lua`, no particles and
  no image any more). A letter that is found appears large, made of itself, with the
  count. The page around the game (loading, buttons, settings) is text as well.
  For the engine: `object.hovered`, `UiButton.focus_color`, `UiBar.knob_color` and
  `UiBar.focus_color`, so games can draw their own controls.
  Checked: pictures of all menus and moments at five sizes, bots finish all levels, in
  Chrome as a computer and as three phones (125 to 144 pictures a second), a test that
  no icon, bar or border comes back. Not checked: a real phone, Safari and Firefox.
- Pictures for shared links (Taskitty 140): each game and each guide has its own, made by
  `website/tools/share.py`. Services that show previews run no scripts and saw one page
  for all games, so each game has a page of its own now, such as `/play/glyph_mine/`,
  with its own title, text and picture. Older addresses with `?game=` lead there: the
  page does it for visitors, and a rule in `nginx.conf` does it for such services, once
  `deploy.ps1 -Setup` has installed it.
  Checked on this computer: picture, size, title and text of all 21 pages as they come
  without scripts, older addresses, games inside the first page, all four games with
  WebGPU and WebGL. Not checked: the rule for nginx, and a real preview in a chat.
- Music (AUD-5, Taskitty 138): Coin rush, the platformer, the landscape and Glyph Mine
  have a song each, made with the Beat Maker of URage (`games/tools/music.mjs`, songs in
  `games/tools/music`). Browsers have no threads for Kira's streaming, so `stream.rs`
  unpacks songs there in small steps. Compressed files are streamed from 150 KB on.
  Coin rush has a slider for music, M turns it off in the platformer and the landscape,
  and the website's games have Music, Sounds and a button for silence. The page hands
  its volumes to the game as `data-music` and `data-sounds`. The front page has a section
  on the tools of URage with the songs to listen to.
  Checked: in Chrome all three games are silent before the first click, play after it,
  go silent with the button and with Music off, and the platformer's song starts over
  without a hole; 144 pictures a second with music. The section from 390 to 2560 pixels.
  Not checked: how the songs sound (measured only), real phones, Safari and Firefox.
- Glyph Mine is prepared as the fourth game of the website, not deployed: its build in
  `website/play/glyph_mine`, a dark part of the first page after the 2D platformer, the
  README and `llms.txt`. The hero, crab, shade and ball below the picture are real text,
  which `update.mjs` writes from `games/glyph_mine/art`. The page's quality settings
  took the full resolution away from the game again, so `play.js` has `parts` that belong
  to a game. In a browser the game keeps its menus, banner and stick above the bar of the
  page. `games.py` can copy one game alone, and `web/check.mjs` plays all four.
  Checked in Chrome: WebGPU and WebGL as a phone, every menu that opens before the end of
  a level at four phone and tablet sizes, the first page at five widths, playing inside
  the page. Not checked: a real phone, Firefox, Safari, and the windows for a lost and a
  finished level in a browser.
- Platformer, after players told us (Taskitty 136): the hero cheers five times and then
  stands still, and a fall after the flag ends the cheering, so that the flag can be
  reached again (it went on forever). Trees no longer stand on a light plate that showed
  as a cut line, the ruins lost their thin plate, and the trees far away stand behind the
  edge of the meadow. The grass in front reaches a quarter of a meter over the feet of
  everybody. `platformer_pictures.py` does this for new pictures too. Checked: the whole
  level in eight places, smooth and in pixel art, by day, and the tests, one of them for the
  fall after the flag.
- Glyph Mine (DEMO-5), a second complete small game: a dark mine in which everything is
  letters. The hero looks for the letters of a word, which opens the door. Three
  levels: crabs and spikes, then fires against shades, then balls that roll when they
  see somebody and break crates. Menus, settings, best times and a stick for fingers.
  The art comes from models of this repository through the tool Image To Ascii of
  URage Now; the game is built from saved letters and needs neither. New in the engine
  for it (GAME-17): `Text2d`, colors for single letters, a monospace font, and the
  kinds "Text (2D)" and "Letter picture" in the editor.
  Checked: a bot wins all three levels in the tests (the third on its second try, 80 of
  80 runs), pictures of all menus and levels at 1600x900, 1280x800, 1024x768 and
  390x844, some at 2560x1080, and the browser build in Chrome as a phone with WebGPU
  and WebGL, about 144 pictures a second on this computer. That check found that
  letting go of the stick changed the picture quality, now fixed; `web/check.mjs` can
  play builds that are not on the website. Not checked: a person playing it, how it
  sounds, a real phone, Firefox, Safari. One test run ended with "illegal
  instruction" while a level was loaded again. It never came back, and the cause is
  not known. Merged with the new light and the lighter start on phones, where the game
  asks for the full resolution: with less, its letters were not readable.
- A clip of a 2D lamp that circles a crate, in the guide `docs/2d.md`: shadows and lit
  sides turn all the way round. The floor and its normal map are made in code
  (`stone_floor` in `crates/real_editor/src/pictures/docs.rs`), one round is six
  seconds, so it has no visible end. The same as a GIF to share, 8 MB, is made by hand
  with ffmpeg into `dist/gif`. Checked: frames of the clip and of the GIF, the tests of
  the editor.
- The games on the website are much lighter on phones. They started on High there, with
  325 MB of graphics memory for the landscape, and the page then read the whole picture
  back to see whether it was drawn, which froze a phone for 4.9 seconds. Touch devices
  start on Low now and go up a level after ten fast seconds (`starts_low`,
  `tune.rs`), Low has the lighter antialiasing, and the engine tells the page about its
  first picture (`data-drawn`) and about lost graphics (`data-lost`). If a game stops,
  the page says why and offers to start again with a lighter picture. If the browser
  closed the page while a game started, the next visit starts light by itself.
  Checked: Chrome as a phone (88 MB, longest stop 1.6 s), and Chrome on an Android 16
  emulator with 2 GB: ready after 8 to 14 seconds instead of 15 to 24, all three games,
  walking, turning and the button for the next place in the landscape. All tests,
  `web/check.mjs`. Not checked: a real phone, and an iPhone at all. The live version
  also started on the emulator, so the failure itself was never seen here.
  A warning for the next time: Chrome started with `--use-angle=gl` or `vulkan` on this
  computer loses the graphics by itself in its first seconds, even with one triangle.
- No more dots between blades of grass (ASSET-20). They did not come from corner shade,
  whose leftover pattern is at most 1.5 of 255, but from mirror images on wet ground and
  water: every pixel started its ray at a random place, so one hit a blade and the next
  missed it, up to 15 of 255 apart. All rays start alike now and take 45 shorter steps
  instead of 30, which is also closer to a picture with 700 steps in every view.
  Averaging groups of four pixels looked a little better still, but Chrome refuses
  derivatives there, and WebGL has coarser ones. Checked: a test with a fence and a
  mirror (213 stray pixels before, 8 now), 12 views before and after, the landscape on
  Ultra at 2560 by 1440 in Chrome (167, 151 and 264 pictures a second, 169, 150 and 261
  before), WebGPU and WebGL.
- Merged picture quality (REND-9, REND-25, REND-26) with soft edges and the logo menu,
  and renewed the three games, the export player and the pictures of the presets.
  Checked: all tests, `web/check.mjs` with WebGPU and WebGL (123 to 144 pictures a
  second), the settings windows. The landscape on Ultra at 2560 by 1440 in Chrome,
  soft edges off, three places: 186, 164 and 290 pictures a second before the merge,
  169, 150 and 261 after, so about half a millisecond more for each picture. It draws
  fewer calls (70 became 47). Other pictures of the website were not taken again.
- A click on the logo opens a menu, on every page of the website and in the hub and
  the bar of the editor: eight colors, a slider for any color, and the gem as an image
  or in ASCII. The letters come from the ASCII tool of URage Now, and are drawn as real
  text in the color of the face they lie on (`crates/real_editor/src/logo.rs`,
  `website/js/site.js`). The choice is kept, and the icon of the window or of the tab
  takes the color. On the website the name beside the gem still leads to the first
  page. Pictures: `real_editor -- --shot <folder> logo`. Checked: tests, both menus
  clicked through in pictures, the page at 1440, 1000 and 390 wide in Chrome.
- First real run of "New model" with URage Now: words to a finished model with a
  low-poly version in five minutes. The model sank into the ground halfway, because
  its zero point was in its middle. `urage/stand.rs` moves both versions onto it now.
  Checked with a test, not yet with a second real run.
- The website shows Coin rush with its five levels: new pictures in both styles, a strip
  with all levels, new text. All three games and the player for exports are built from
  the merged state, all pictures and clips of the guides are taken anew (first run of
  `docs_pictures.py` from start to end: 3 minutes), and "Games in Rust" is among the
  guides. Coin rush draws its own stick and button, so the page adds none. Checked in
  Chrome: games with WebGPU and WebGL as a phone, 120 to 144 pictures a second, the
  settings in all games, 16 pages at two widths without a broken link or picture. Not
  checked: a real phone, Firefox, Safari, a person playing all five levels.
- Soft edges are a quality part of their own (`soft edges`: off, low, high, ultra), and
  no level turns them on, not even Ultra. They were hidden in "ground" before. Measured
  in a Chrome window at 2560x1440 with WebGPU and no frame limit, landscape on Ultra,
  three places: with soft edges 112, 111 and 155 pictures a second, without 186, 164
  and 290. Ultra ground itself costs 0.1 to 0.4 ms more than High. Settings saved
  before this stay readable. In the editor under Details, in Lua and C# through
  `quality.part`, in the website's settings and in the guides.
- The platformer has a new house, new trees and new bushes. `bake_scenery` puts them
  together from single planks, stones, straws and leaves, and from three models that
  were each made on their own: door, window and trunk (each with a low-poly version).
  One model per part keeps its whole texture. The old hut, palm and jungle tree are
  gone. The website shows the 2D game in the place of its picture, with a switch for
  both looks; `games.py` writes the sizes for the loading bar again, which it had
  silently stopped doing. QuadRemesher hung on the trunk; a voxel remesh before it
  helped. Checked: tests, day and night on Windows, both looks, the page at three
  widths, all three games in Chrome with WebGPU and WebGL. Not checked: a real phone,
  Firefox, Safari.
- New guide `docs/rust.md`, "Games in Rust" (part of SHIP-6): a marble game from an
  empty folder, then a project of the editor with a component of its own, functions
  for Lua and C#, prefabs from Rust, an editor and a player built with the game, and
  the way to Windows and browsers. Its code is real: `crates/real_demos/examples/guide_*.rs`
  and `games/lighthouse`, and `crates/real_demos/tests/guide.rs` keeps guide and files
  the same and plays both games. The website's pages can link to a part of another
  guide now (`[x](id.md#part)` was shown as plain text). Checked: tests, clippy, new
  crates made only from the guide's text, with this branch as the source: release
  builds, exports for Windows and browsers, both games in Chrome with WebGPU and
  WebGL, the programs on Windows, the C# line, the page at phone and desktop width.
  Not checked: a person playing, newer versions of libraries than those in this
  `Cargo.lock`, Linux and macOS.
- Coin rush is a complete small game now (SHIP-9): five levels (meadow, stepping
  stones that sink, slippery ice with holes, a night with sleeping guards, a
  volcano with fire, floating slabs and a checkpoint), each with its own shape,
  sky and dangers. Main menu, choice of levels with locks, best time and coins,
  settings, pause, a screen after each level and one after the last. Progress is
  saved, and the old best time becomes that of level 1. Fingers get a stick and a
  jump button that the game draws itself. The C# version keeps the first level.
  - New in the engine, in Lua and C#: `ui.size()`, `object.held_at`, and
    `object:keep()` holds for everything inside. Fixed: in 3D, characters were left
    behind by ground that moved level or sank.
  - The example has `--tour` (pictures of every menu and level) and `--cards`.
  - Checked: all tests, with a bot that finishes each level, and a gamepad and two
    fingers in level 1; pictures of every menu and level at 1600x900, 390x844 and
    844x390 in both styles; all levels in Chrome as a phone, with WebGPU and WebGL.
    Not checked: a real phone or gamepad, Firefox, Safari, a person playing
    from start to end. The bot gets hurt several times in levels 4 and 5.
- Models from words or a picture inside the editor (ASSET-15, AI-8), when URage
  Now runs on this computer: picture, model, clean mesh with QuadRemesher and
  low-poly version, written to `models/x.glb` and `x_low.glb`. The picture can be
  looked at first. One at a time, also when somebody else uses URage Now, with
  progress, cancel, and going on after a failed step. One click makes a sprite of
  it. Tools: `model_generate`, `model_generate_status`. Checked with a stand-in
  for URage Now: tests and pictures of the window in every state from 480 to 1600
  pixels; and reading jobs and files from the real one. Not checked: a real run with URage Now itself, macOS and Linux.
- Sprites from 3D models inside the editor (ASSET-14): right-click a model, or
  Add → New sprite from a model. A recipe `sprites/x.sprite.ron` says which side
  is seen, how tall, still, turning or animated, and how it looks. A window shows
  the smooth picture, normal map and pixel art while something is changed, and
  writes the four images and a prefab with the animations. Outdated ones are
  marked in the assets and can be made again on their own. Images that somebody
  painted on are never replaced without asking. Exports leave the recipe and
  models out that only pictures were made from. Tools for assistants:
  `sprite_get`, `sprite_set`, `sprite_make`. The photos and the pixel step (before
  in Python) are the new crate `real_sprites`, which the demos use too. Checked:
  tests that make real sprites, and pictures of the window in every state from
  480 to 2560 pixels. Not checked: other graphics cards than one, macOS and Linux.
- Picture quality. Real HDR (REND-9): the picture of a 3D scene keeps true light in
  16-bit floats, so glow comes from how bright things are, and exposure and tone
  mapping happen once at the end. Low quality, glow off, flat games and graphics
  cards without such pictures keep the cheap way. Checked on Windows: pictures of all
  looks and skies, Coin rush, Knockdown and the platformer in both looks, before and
  after. The platformer and Low are the same to the last pixel; Vivid, Warm,
  Cinematic and Dreamy change by 1.3 to 1.7 of 255 on average, and torches glow
  more. In Chrome with WebGPU and WebGL the three games run without messages.
  It costs 0.1 to 0.4 ms per frame in `stress` (RTX 3090, other programs running).
  Building all programs of the shaders example with the old compiler FXC took 45
  seconds instead of 41. Not checked: a device without float pictures.
  Shadows (REND-25): up to four maps from near to far instead of one, and shadows of
  things that stand still are kept from picture to picture. `stress` at High: 25 draw
  calls become 17 and 3.4 million triangles 1.9 million, as many as without shadows.
  The time per picture stays the same: 2.6 to 2.8 ms at High before all three parts
  and 2.6 to 2.7 after, 4.5 to 4.6 and 4.4 at Ultra, 1.2 at Low (RTX 3090, two runs
  each in a quiet moment). When everything is drawn anew, four maps cost more than
  one did: 29 calls and 0.6 ms more. Checked: kept shadows are the same to the
  last pixel as new ones while things start, stop and vanish; a camera that comes
  from two sides sees the same shadows (7 of 16,384 pixels differ); pictures of the
  landscape, Coin rush and Knockdown before and after; Chrome with WebGPU and WebGL.
  At High the outer map is at most 2048 pixels wide, so 10 to 30 meters away shadows
  are half as sharp as before in scenes that ask for 4096.
  Resolution by itself (REND-26): with quality on auto, a slow 3D game draws a smaller
  picture before the level goes down, and a larger one again when there is room. The
  editor's Details show it as "Now 80 %", scripts have `quality.resolution`, and
  `data-quality-now` has `scale=80` for the page, with the closest choice as
  `resolution`. Checked: tests of slow graphics cards, slow processors and single slow
  pictures, and the landscape at 3840 by 2160 in Chrome with heavy settings. With WebGPU
  28 pictures a second became 64 to 66 within 5 seconds at 60 percent, with WebGL 48
  became 60 to 74 at 80 percent. It went up again when the settings got lighter, and a
  chosen resolution stayed. Not checked: a phone or a really weak computer, Firefox
  and Safari.
- 2D lights and shadows (REND-13): `Light2d` (lamp, sun, surroundings) and
  `Shadow2d`, with soft shadows, normal maps found by name (`x_normal.png`) and
  light that follows the pixels in pixel art. In the editor under Create → Light,
  in scenes, and through the assistant. A second look for 2D games: with
  `style.set("pixel art")` every image shows its `_pixel` version. New guide
  `docs/2d.md`. The platformer is made anew from 3D models: layers of depth, sea,
  crabs, torches as checkpoints, day, evening and night (key N, or the page's sky),
  in both looks. Its pictures come from `crates/real_demos/tools/platformer_pictures.py`.
  Also fixed: a game started in the editor did not know which pixel, normal and
  low-poly versions belong to its images and meshes. Checked: tests, a bot that
  finishes the level, pictures at day, evening and night in both looks on Windows.
- Each part of the picture has a setting of its own now (REND-31): resolution,
  antialiasing, shadows, water, snow, plants, ground, corner shade, glow,
  reflections, clouds and models. What is not set goes with the quality level. In
  the editor under Game → **Details**, in scripts `quality.part` and
  `quality.set_part`, and in the website's games in one compact window with an icon
  for each. Low quality keeps the stylized models and gives them fewer triangles
  sooner; low-poly models show only in the low-poly style, or from a distance that
  was set. The total of triangles goes with the style. The website has a
  `favicon.ico` and page icons with the gem in plain colors. Checked in Chrome: the
  window at eight sizes and inside the page, the lowest, a middle and the best
  setting of everything in three places, with WebGPU and WebGL. Not checked: each
  single choice on its own, a real phone, Firefox, Safari, weak computers.
- The website's games are built anew with everything since 0.3.1. Their build got
  stuck for minutes: with level 3, the compiler does not come to an end on
  `real_demos` for browsers, so that crate uses level 2 (7 seconds). In the
  landscape, the camera no longer goes into the ground or beyond its edge.
  Checked in Chrome as a phone, with WebGPU and WebGL.
- Scripts can save: `save.write(name, value)` and `save.read(name)` in Lua and
  C#. Files in the user's folder on Windows, the page's storage in browsers, and
  `.editor/saves` while a game is tried out in the editor. Coin rush keeps the
  fastest round and the volume. Checked: tests for Lua, and Coin rush in Chrome
  before and after loading the page again. Not checked: saving from a C# script
  in a real game, macOS and Linux.
- SHIP-2 File → **Export…** makes a game for Windows or for browsers. For browsers
  it writes `index.html` with a loading bar, the engine, the pack and an icon
  (tool `project_export` with `target`, `--export <project> <folder> web`). The
  player comes from `web/build.ps1 -Player` and is part of the installer now.
  **Start the game** shows it through a small server for this computer only
  (`serve.rs`). It never replaces an `index.html` that is not from an export.
  Checked in Chrome with `web/check_export.mjs`: all 14 game types and Coin rush, as
  a computer and as a phone, with WebGPU and WebGL. Not checked: a real phone,
  Firefox, Safari, a real website, the new installer, and the release workflow.
- WebGL starts faster. Windows copies a shader's functions into every place that
  calls them, so the ground took 25 seconds; it asks for its look in one place now
  and takes about 7. All 63 pictures of `roads` and `shaders` stayed the same.
  Built-in materials that no file of a game names are not prepared any more
  (`SpareMaterials`): 2D games start in 1.5 instead of 14 seconds.
- REND-28 Every model gets up to three simpler versions of itself, made while
  the game runs, about a millisecond of work per picture (`render/steps.rs`).
  Edges are pulled together, those first that change the shape least, and a
  version shows when its surface moves by less than a pixel. The `stress` example
  (1600 models without low-poly versions, 1080p, RTX 3090): 3.4 instead of 11.9
  million triangles, 2.8 instead of 4.0 ms. 0.4% of the pixels change slightly
  (`stress -- 40 save <folder>` saves both pictures). Not checked: weak computers.
- `water.height(place)` in Lua and C#: the surface of the water with its waves,
  for boats and swimmers.
- Fixed before it went online: the games were black in browsers with WebGPU,
  because Chrome refuses `a < b & c` in a shader without brackets, which Windows
  accepts. New: `node web/check.mjs` plays the three games as a phone with two
  fingers, with WebGPU and WebGL, and fails on black pictures and complaints.
- SHIP-15 The website lets search engines and assistants in: `robots.txt`
  allows everything, `nginx.conf` sends no `X-Robots-Tag` any more, sends `www`
  to the address without it, and shows `404.html`. `update.mjs` writes the
  sitemap with pictures, facts in JSON-LD, `llms.txt`, `llms-full.txt` and every
  guide as Markdown. New guide: common questions. Not checked: the new
  `nginx.conf` on a server (nginx tests it before it is used).
- The website loads faster. Fonts are small WOFF2 files (`fonts.py`, 86 KB instead
  of 1.4 MB; the full ones are in `website/tools/fonts`, and the editor uses
  those too), pictures come in several sizes (`small.py`), and pictures of clips
  wait until they are near. On a slowed down phone in a Chrome of its own, the
  largest picture shows after 2.1 s from this computer; the live page took 7.2 s.
- The guides have 33 pictures and 12 clips. `docs_pictures.py` takes most of them
  anew: `--shot <folder> "docs <guide>"` sets up each scene
  (`pictures/docs.rs`). They are plain Markdown, so GitHub shows them too.
- Fixed: something large, such as a wall as a backdrop, could hide itself for
  single pictures, because its own depth was rounded (`ROUNDING` in
  `culling.rs`, with a test).
- Nights are readable: Night, Aurora and Storm have more light from the sky, and
  contrast bends the dark end instead of cutting it off.
- Fixed: the fourth number of a row in the inspector was cut off.
- The hub shows a picture of the scene that was open last in each project
  (`hub/portraits.rs`).
- Fixed: the hero and the figure had arms and legs of the wrong side, because
  the model looked the other way than the bones (`fit.py`). Models, previews and
  clips are new. A test checks which way a step goes.
- Exported games have an icon of their own: **Icon** under **Project**.
- AI-13 `animation_play` has `at`, which stops at a moment in seconds.
- CORE-10, CORE-12 Several fingers at once, looking around by dragging
  (`input.dragged`), and buttons that hide until a finger is used. Tests and
  pictures only: no real phone was tried.
- Ground on steep slopes keeps its detail instead of stretching it. Not checked:
  what it costs, and WebGL.
- The website's clips are new. The dive into the pond takes 14 seconds instead
  of 7 and nearly stops at the water line, which used to pass in half a second.
  For that, `Material::wave_height` tells how high the water is at a place, so
  things can ride the waves (only in Rust so far). `python website/tools/clips.py`
  films, compresses and stores the clips.
- Version 0.3.1: the new look of the editor and the hub.
- EDIT-14 The editor has a new look with the same layout as before. `theme.rs`
  has the colors and fonts, `widgets.rs` the buttons, `icons.rs` which icon and
  color stands for what. New: a tool bar with large buttons (`bars.rs`), a status
  bar, assets as folders and thumbnails (`content.rs`; `thumbs.rs` renders models,
  prefabs and materials), a console with filters and search, tools that float
  over the scene, the scene's settings in groups, side panels that keep their
  size when the window changes, and pictures on the game types in the hub.
  Checked in pictures from 640x480 (hub) and 900x600 (editor) to 2560x1440
  (`--shot <folder> panels`), and in a real window with Coin rush playing. Not
  checked by hand: screens with scaling. A test drags an asset into the scene.
- Version 0.3.0: skies, looks and moods, worlds from text, export for Windows,
  more tools for assistants, generated models, less drawn that is hidden.
- ASSET-21 Generated models everywhere: Coin rush, the knockdown demo, the
  landscape and the 3D presets. `python games/tools/fit.py <folder>` turns and
  scales each one, makes its pictures small, and writes it with its low-poly
  version to where it is used. Hero and figure were made with spread arms: the
  tool poses them, weighs their points to the 11 bones of the old hero
  (`games/tools/moves.glb`) and carries its animations over; the figure also
  gets "Sit" for the kart.
- 3D presets bring `models/figure.glb`, `kart.glb`, `crate.glb` (only those they
  use). Their player walks, runs and jumps with `AnimationStates`.
- The walker in the landscape is that figure too, so `real_engine` uses
  `real_animation` for its examples only.
- The blocks of Coin rush are called `block_flat` and `block_tall` now: a name
  with "_low" at its end means a low-poly version.
- The knockdown demo has a wall of 56 chests, crates, 14 dominoes (one model, no
  low-poly version: only 806 triangles) and torches on stone posts.
- Website: all pictures and clips taken again, new clip of the skies, picture of
  a world from text, and parts about light versions of models and quality.
- Programs built ahead left out nothing: WebGL2 also got the one for deep ground,
  which it never uses. Without it the first visit to the landscape there waits
  12 seconds instead of 21 (WebGPU: about one). Later visits start at once.
- The small Coin rush on the page has its buttons in a strip below the game.
- Checked in Chrome: all three games at 144 pictures a second (1600x900, RTX
  3090) on WebGPU, landscape and Coin rush on WebGL2 too; touch at phone size,
  key hints hidden for fingers, embedded games, the page at 430 to 2560 wide.
  Not checked: a real phone, the mouse fix with a real mouse.

- ASSET-22 Worlds from text with Via (`real_editor/src/via`): the editor installs
  Via after a click, builds `worlds/<name>.toml` in the background and makes a
  prefab of it: ground in pieces with a painted picture, ponds and streams, one
  prefab for each kind of thing, named places. Building again keeps materials
  and those prefabs. Checked with the starter world and with Via's own example.
  Not checked: the download button itself, macOS and Linux.
- `input.touch()` (`Input.Touch()` in C#) says whether the player uses fingers.
  Coin rush hides its key hints then.
- Checked: the three web games at phone size, upright, on WebGPU and WebGL2 with
  every mood and sky, no errors (a crash there is fixed). No real phone.
- Water that runs downhill no longer tints everything below its spring as if
  under water: only flat water has a level to dive below.
- REND-10 Skies: `Skybox` in `Environment` (clouds, glow of a low sun, stars,
  moon, northern lights, or a panorama picture that also lights the scene) and
  nine ready-made ones, `SkyPreset`, which turn and color the scene's sun too.
  In the editor's scene settings, as tool `sky_set`, and as `sky.set` in Lua and
  `Sky.Set` in C#. New 3D projects, Coin rush and the landscape start with
  clouds. An empty sky costs nothing new. Panoramas are usual images, so no HDR.
- Moods on the website: every game has **Mood** (the looks), the 3D ones **Sky**.
  `Mood` in `render/mood.rs` lays them over a game and gives it its own back.
  The choices fold behind a Settings button.
- Looks did nothing for flat cameras. Now 2D games show them, also those that
  the 2D presets always asked for.
- REND-29 Texture sizes: `Quality::textures` (auto, full, half, quarter), changed
  while a game runs, one large image per picture. The landscape goes from 12 MB
  of images to 1. Each change took about 10 ms on a fast computer.
- Far water sparkled: waves finer than a pixel are now left out one by one, as
  in Bottlefield.
- Speed: hidden things are not drawn, and large meshes are cut into pieces.
  - What is outside of the camera was already left out, moving or not, for the
    picture and for shadows. New: a mesh with 8,000 triangles or more is sorted
    into blocks (`render/culling.rs`), and only the blocks in view are drawn.
    For meshes with up to four copies, with up to four ranges each.
  - What stands behind other things is left out too (occlusion culling). A
    small depth picture is drawn on the processor from the largest things,
    so it works in every browser and is never a frame late. It steps back when
    it saves less than 20,000 triangles. `Culling` turns both off.
  - Checked: 47 pictures of two games and 24 of a scene with walls are the same
    pixel by pixel with and without. In the walls scene 11.9 million triangles
    become 4.3 million, 8.2 become 0.5 without shadows. Times were noisy.
- Picture: the waterline follows the real surface when the camera looks down,
  and light beams under water run along the sun's direction and fade towards
  the ground. Stones have clean edges at flat angles, and a last step smooths
  stairs along painted edges (High and Ultra). Turf has small blades close up.
  Roots of grass reach into the ground on slopes. Trails in snow have twice the
  resolution, a smooth curve between pixels, and no beads any more.
- Fix for mouse jumps: browsers report a movement now and then that never
  happened. The engine leaves it out (`Input::move_in_browser`), on by default.
  It is in the project's settings, `input.fix_mouse_jumps` in Lua and
  `Input.FixMouseJumps` in C#, and a choice under the landscape on the website.
  Tested with made up movements only, not with a mouse that really jumps.
- New tool `project_settings` for assistants.
- The page that runs the games on the website shows what a game costs and
  lets the visitor change how it is drawn.
  - A panel at the bottom left: pictures per second, draw calls, triangles
    in view of all in the scene. The game writes its numbers into the page's
    `data-stats` twice a second (`share_stats` in `window.rs`); the page
    rewrites a number only when it changed.
  - Quality: Auto, Low, Medium, High, Ultra, remembered. The page sets
    `data-quality`, the game follows. Phones start with Auto.
  - View: Material, Solid, Wireframe. New `ViewMode` in the engine: solid is
    one gray lit from the camera, wireframe draws the edges of every mesh as
    lines in a color per object. Both have programs of their own, so the
    usual look pays nothing. The edge list of a mesh is made when first
    needed. Sprites do not change with the view.
  - Phones: buttons for fingers that press the same keys as a keyboard (a
    stick, left and right, jump, next place). On a phone a game opens on a
    page of its own, with a link back.
  - The loading screen stayed for ten seconds on every game, because the
    picture of a game can only be read in the moment it was drawn. It now
    goes when the first picture is there, after 0.2 to 3 seconds.
  - Programs are built ahead one per frame instead of all at once, which had
    kept a first visit with WebGL2 waiting about 20 seconds.
  - Draw calls: things that are equally far away are grouped by image, which
    takes the platformer from 55 to 37 calls with the same picture, pixel
    for pixel. The 3D games already draw each kind of object once per pass:
    Coin rush has 23 kinds in view, drawn for the picture, the scene depth
    and the shadows, about 68 calls.
  - `website/tools/games.py` copies the browser builds into the site,
    `website/tools/icons.py` draws Phosphor icons from the engine's font,
    and demo pictures take `solid` or `wire` as a last word.

## 2026-12-22 (more tools for assistants: AI-6, AI-9, AI-11)

- Ten new tools, 43 in the editor now (and `editor_open` in `real_mcp`). Each
  is tested on an editor without a window, and was tried through `real_mcp` on
  a copy of `games/coin_rush`.
  - Prefabs: `prefab_get` (list, uses in the scene, low-poly partner, parts of
    one), `prefab_make`, `prefab_unpack`, `prefab_replace` (also all alike).
  - Interface: `interface_get` lists the parts as a tree with where each is on
    the screen in pixels, and marks hidden ones and those outside the screen.
    `interface_set` places one by anchor, position and size in pixels, or by
    `at`, the place of its left top corner. Places are for a screen of
    1280 x 720 unless `screen` says another size.
  - Particles: `particles_get` shows all 35 settings with what they mean,
    `particles_set` changes single ones (`{"rate": 60, "lifetime": [0.5, 1.2]}`),
    starts over from a ready-made effect, or sets an image.
  - Animations: `animation_get` lists the clips of models and sprites,
    `animation_play` plays one in the scene view. That only changes the world
    on screen; `keep` writes it into the scene.
- `view_look` and `objects_select` say when something is in the way
  (`assistant/sight.rs`): nine lines of sight to the object, who blocks how
  many, and a yaw (and pitch) from which none is blocked. `Picker::distance`
  in `overlay.rs` is what picking with the mouse uses too.
- The editor draws at full speed for 5 seconds after every tool call, also
  behind other windows (`assistant::is_watched`, `shell.rs`). It now asks the
  window whether it has the focus when it opens: an editor that an assistant
  opened behind other windows never heard that it was not in front, and never
  saved power. `editor_status` says how many pictures a second are drawn.
- A picture of the game is always laid out for its own size, also when no size
  was asked for and the game view is hidden.
- `editor_close` did not close a minimized editor: only a drawn frame looked
  whether to quit, and a minimized window draws none. The program stayed, and
  kept `real_editor.exe` locked. Now checked in `Shell::about_to_wait`.
- Small changes outside `assistant/`: `Workspace::make_prefab` takes a name and
  returns the file, `replace` returns what it says, `arrange_game_for`,
  `element`, `is_listed` are public, `areas_on` is new (`interface.rs`).
- Checked: tests, clippy, format. In a real editor through `real_mcp`: a chest
  behind a pine was reported as hidden, and the named direction showed it in a
  picture; pines replaced by their low-poly version and undone; a coin and the
  hero unpacked; a prefab made and placed; interface parts moved and compared
  with a picture of the game; a fire changed and seen larger; the hero running
  in two pictures. Speed: 16 pictures a second behind other windows, 144 one
  and three seconds after a call.
- Not checked: the return to saving power 5 seconds after the last call was
  not measured cleanly, because the window was minimized during the trial (the
  rule itself has a test). Sprite animations only by reading the code, no
  project here has one. 2D projects. Other assistants. Linux and macOS.
## 2026-12-22 (Windows export, SHIP-1)

- **File → Export for Windows…** writes a game that runs without the engine
  (`real_editor/src/export.rs`): the player under the game's name, the
  project's files in `<name>.pack`, `licenses.txt`, and a folder `csharp` when
  the game has C# scripts. A dialog shows what was written and what to know
  before giving it away. The same from an assistant (`project_export`) and
  from a script (`real_editor --export <project> <folder>`).
- `real_player` without a folder plays the pack next to itself
  (`real_runtime/src/pack.rs`, format in `architecture.md`). A game that
  cannot start says why in a message box.
- C# scripts are compiled at export and loaded from the game's folder
  (`dotnet::export`, `dotnet::use_compiled`), so players need the .NET
  Runtime, not the SDK.
- The export stops, and says why, when the first scene is missing, a C#
  script does not compile, or the player is not next to the editor. It notes
  unsaved changes, a missing `licenses.txt` (built from source) and a debug
  build.
- SHIP-14 is done with this: exported games get the installer's licenses file.
- Checked: tests (Coin rush exported and opened from its pack, a C# game, a
  missing scene, names of files), clippy, format. With release builds of
  editor and player: Coin rush and a small C# game exported from the command
  line, started, and looked at in pictures of their windows: right title, no
  console, the C# script ran, licenses copied. The message box with a file
  missing. Pictures of the menu and of the dialog in its three states
  (`--shot <folder> export`).
- Not checked: the menu entry clicked by hand with the folder dialog (the
  pictures set the result directly), `project_export` through a real
  assistant, a computer without .NET or without the engine's build tools, an
  installed editor from the setup, sounds by ear.
- Open: the game has the engine's icon and file description, the pack is not
  compressed, a `.gltf` with separate images packs those twice, Windows warns
  about unsigned programs (SHIP-17).
## 2026-12-22 (presets that look good)

- What the hub's presets make looks like a small game now instead of a gray
  box (SHIP-7b). How they play is the same: colliders, sizes and places stayed.
- 3D: the level is an island with turf, in clear water with sand below and
  hills at the horizon. Grass and bushes grow on a strip behind the walls,
  where nobody walks. Walls and platforms are stone with a little moss. The
  scene has its own sky, light fog, soft shadows, corner shade and a mild look
  with some glow.
- The player is a figure of shapes (cap, head, pack, arms, legs) instead of a
  pill, the kart has a driver, a stripe and a wing. Coins are coins, gems
  stand on a corner, both shine a little light on the ground. Targets are red
  balls with a white band on a post, cover and crates are wooden boxes with
  bands, signs are a board on a post, building blocks stay single blocks. The
  kart track is asphalt with a middle line and a start line.
- 2D: a sky with haze and hills behind games seen from the side, an island
  with a beach in water for games seen from above. Ground has grass on earth,
  blocks have a lighter top or a darker front, the player has a face, targets
  have rings, pickups a shine.
- Everything is built in: shapes, the engine's ground, grass, bush and water
  surfaces. New projects still have no pictures or models.
- `build.rs` is split: `looks.rs` (materials and colors), `scenery.rs`
  (environment, water, hills, plants, 2D backdrop), `figure.rs` (player and
  kart). What only decorates goes into one group "Scenery" at the end of the
  scene, so the level comes first in the hierarchy.
- A new scene in a project that exists (`starter_scene`) uses only what comes
  with the engine, because that project has none of the preset's materials. A
  test checks it.
- Picking something up shows `glitter` instead of `sparks`.
- All 46 pictures in `crates/real_editor/previews` are new.
- One line of `crates/real_editor/src/tests.rs` changed: an empty project has
  materials now, so the test for recovery counts from there.
- Checked: tests, clippy, format; all 46 pictures looked at several times in
  the stylized style and once in low poly; pictures of the whole editor while
  editing and playing, and of the hub. Not checked: played by hand in a real
  window, a new scene made from the menu (only its test), phones and browsers,
  Low quality. The low-poly water has wide bands far out, as in Coin rush.
## 2026-12-22 (website: the assistant)

- The first page has a part about working with an assistant, after the editor
  and before the platformer: what the user asks ("Put a campfire next to the
  jetty, with a few bushes around it"), the four steps the assistant takes
  with the names of its tools, a picture of the editor after that request,
  and three short texts on undo, what it needs and what it cannot do yet.
  Links go to the guide and the tool list. The top bar has a link to it from
  768 pixels on; a phone keeps its five links in one row.
- The picture is real: `--shot <folder> website` now ends with Coin rush after
  the tool `objects_create` added a fire, a light, five stones and three
  bushes, with the blue line in the top bar. `--shot <folder> assistant`
  takes only that one. `assistant::note` is visible inside the crate for it.
- "Why another engine?" has six reasons in two rows of three. The new one says
  that every feature of the editor gets a tool, which the part above does not.
- `hub.webp` and `editor.webp` are retaken: the hub shows the preset's picture
  and "Look for new versions", the editor shows Coin rush with its pines.
  `icon-picker.webp` is the old one, because the site shows a cut of it.
- Eight more icons from the Phosphor font in `website/icons`, drawn with
  fontTools like the others.
- Checked: the page on screen at 430, 768, 1280, 1440, 1920 and 2560 pixels
  wide, the new part and the parts around it; nothing wider than a phone's
  screen; every link on the page leads somewhere; keyboard focus through the
  new part; `deploy.ps1 -Check`; clippy and the tests of `real_editor`.
  Not checked: other browsers than the one in the app, a real phone, a screen
  reader, the pictures opened large on a phone, the whole workspace's tests.
  Not deployed.

## 2026-12-22 (assistant tried from Claude Code, explosion sound)

- The MCP server was used from Claude Code itself (AI-10), on copies of both
  Coin rush projects. Fixed what that showed:
  - `game_status` listed hidden texts too.
  - `unsaved: "discard"` kept the autosaved copy, which the next start offered
    to bring back.
  - With two editors open, the server moved to whichever changed project last.
    It now stays with the one it talks to.
  - A game picture of another size than the view had the interface laid out
    for the view.
  - The hierarchy did not scroll to what was selected, and taking a picture
    replaced the bar's line about the last change.
- Menus in a game work with keys (`enter` twice), now said in the skill and the
  tool.
- The explosion is a low thump under noise that gets duller, at about half the
  loudness. A chain of barrels plays it once. The platformer's hurt sound is a
  short one of its own.
- Checked: tests, clippy, format; in a real editor with pictures; two editors
  and discard through `real_mcp`. Not checked: the sound by ear, the Assistant
  menu clicked by hand, other assistants, Linux and macOS. The browser builds
  on the website still have the old sound.

## 2026-12-22

- Four branches from parallel sessions are merged into main: the export of
  games for Windows, the better looking presets, ten more tools for
  assistants, and the website's part about working with an assistant. Their
  own notes follow below.
  - Checked on the merged code: `cargo test --workspace`, clippy and format;
    a copy of Coin rush exported from the command line, started, and its
    window looked at; in a real editor through `real_mcp`: `view_look` naming
    what hides the jetty, `interface_get`, `animation_get`, `particles_get`,
    `prefab_replace` and `project_export`. The guide and the website now say
    that an assistant can export for Windows.
  - Not checked: the export's menu entry clicked by hand, the presets played
    by hand, the website's new section on the live site.

- Games in the browser run more evenly.
  - On the web the loop no longer polls (`ControlFlow::Wait` on wasm, in
    `window.rs`): the browser's frame clock leads, and each frame asks for
    the next. Polling ran a stream of small tasks next to the drawing, and
    about one frame in a hundred came late.
  - The programs of all materials are built when the materials arrive, and
    both particle programs at the start (`gpu.rs`, `pipelines.rs`). Before,
    a look was built when it first came into view, which stopped the game
    for a moment.
  - Measured on a 144 Hz screen in Chrome, in a window of its own with the
    slowing of covered windows switched off (the app's built-in browser
    slows hidden pages and gave wrong numbers at first). Before: 99 of 100
    frames within 13 to 19 ms, and a stop of 87 ms while playing Coin rush.
    After: within 7.2 ms, longest gap while playing 10 ms, on all three
    games, also with WebGL2.
  - Not checked: a slower computer, a 60 Hz screen, phones, other browsers,
    the live site. If it still lags for the owner, the next thing to
    measure is their own browser and screen.

- Releases are made on GitHub (SHIP-19). `.github/workflows/release.yml`
  runs the tests, builds the installer and makes the release when a tag
  names the version in `Cargo.toml`; started by hand it makes a draft.
  Release 0.2.0 is out: https://github.com/sysoutch/arealengine/releases/tag/v0.2.0
  with the setup, its checksum and the licenses.
  - The website's download button leads to the newest release. `update.mjs`
    asks GitHub for it and writes `website/download/latest.json`, which tells
    editors about newer versions. The setup is no longer on the web server.
  - Checked: the draft run and the tagged run both passed (tests 19 minutes,
    installer 13); the setup from the draft was installed, its editor opened
    and played Coin rush, the programs hold no name of the build computer,
    uninstalled cleanly. Not checked: the published setup run by hand, how
    Windows SmartScreen treats it, a release made a second time.

- The hub shows a picture of what the chosen preset makes, at the top of the
  summary of a new project. It changes with kind, game type, camera and angle.
  - 46 pictures, one per preset, taken while the preset plays and without
    its texts, in `crates/real_editor/previews` (0.8 MB in the editor).
    `cargo run -p real_editor -- --shot crates/real_editor/previews previews`
    makes them and their list again; a test fails if a preset has none.
  - The Create button is above the list of what the project brings now, and
    the summary scrolls, so the button is in view in low windows too.
  - Checked: hub pictures at 640x480, 900x600, 1280x720 and larger. Not
    checked: clicked through by hand in a real window.

- The code is public: https://github.com/sysoutch/arealengine, branch `main`.
  - Before that, every file and every version of every file in the history
    was searched for the Windows user name, the server's address, mail
    addresses and keys: nothing. All commits got one author with GitHub's
    no-reply address. The history as it was before is the local branch
    `backup/before-public`, which is not pushed and must not be.
  - This checkout now commits as that author (`git config` of this
    repository only).
  - The website and the readme link to the repository. Not done: a GitHub
    Action that builds the installer and makes a release (SHIP-19).

- Version 0.2.0, with a new installer in `dist\installer` and in
  `website\download`. Once it is deployed, copies of 0.1.0 offer it in their
  hub.
  - Checked: installed into a test folder, the installed editor says 0.2.0,
    uninstalled cleanly; all tests. Not checked: 0.2.0 installed over a real
    0.1.0, and a 0.1.0 editor showing the offer (needs the deploy).

- The editor tells when a newer version is out. At most once a day the hub
  reads `download/latest.json` from the website, in the background and with
  `curl`, so no network library came in. A newer version shows as "Get
  version …" at the foot of the hub's menu and opens the download page.
  "Look for new versions" turns it off. Pictures and tests never ask.
  - What is read must be a plain version, and the page that opens is fixed,
    so the website cannot put other text or another address into the editor.
  - `--shot <folder> hub` takes the hub's pictures alone.
  - Checked: comparing versions (test), pictures of the entry and the switch
    in wide and narrow windows, and the real editor asking the live site once
    and remembering it. Not checked: a really newer version online, the
    button opening the browser by hand, a computer without `curl` or without
    a connection (then nothing shows).

- The website offers the installer: a "Download for Windows" button in Get
  started, with version and size, new steps that begin with the setup, and a
  plain note that it is not signed yet. The opening links there.
  - `installer\build.ps1` copies the setup to `website\download` (not in the
    repository) and writes its version and size; `update.mjs` puts them on
    the page; `deploy.ps1` stops if the setup is missing.
  - Checked: the section at 375, 1280 and 1920, the file served locally equal
    to the built one, the deploy check. Not checked: the download on the live
    site, the button clicked in other browsers.

- The installer brings the licenses of everything the programs are made of,
  as `licenses.txt`. `installer/licenses.mjs` reads the libraries from
  `cargo metadata` (328 for Windows, without what is only needed to build or
  test), takes the license texts from each library's folder, also those next
  to its fonts, and prints equal texts once. It stops if a library has a
  license that is not on its list, so a new library with other terms does
  not get in unnoticed.
  - 30 libraries name a license and bring no text. They are listed with
    authors and address, and the text of each of those licenses is in the
    file from other libraries.
  - Checked: the file is in the installed folder and equal to the built one,
    every license named in it has its text there, no user name in it. Not
    checked by a lawyer. Exported games do not get the file yet (SHIP-14).

- The engine has a Windows installer (SHIP-16): `installer\build.ps1` builds
  the editor, the player and the MCP server for release in `target\installer`
  and packs them with Inno Setup into `dist\installer` (18.5 MB).
  - Installs for the current user without an administrator: the three
    programs, the license, the guides, Coin rush as an example, a Start menu
    entry, an optional desktop icon and an entry under Apps to uninstall.
  - The programs carry the gem icon and their name (`build.rs` with
    winresource, icon in `installer/icon.ico`), and release builds open no
    console window.
  - The build replaces the user's folder in remembered paths and stops if a
    program still contains the user name.
  - Checked: silent install into a test folder, files, Start menu and Apps
    entries, icon; the installed editor started through the installed
    `real_mcp`, made and played a 2D project, opened the Coin rush example;
    silent uninstall left nothing. Not checked: the wizard clicked by hand,
    another computer, a computer without the graphics drivers or .NET,
    updating over an older version. Not signed, so Windows SmartScreen will
    warn (SHIP-17). License texts of the libraries are not in it yet (SHIP-14).

- Tried the assistant's tools on Coin rush, through `real_mcp` as an assistant
  uses it: read the scene, built a camp (fire, light, stones, a log with a new
  material), played and walked the hero to it. Nothing of it was saved.
  - New tool `game_click` clicks a part of the game's interface by its text
    or name, or a point (AI-5). Coin rush's menu, styles and pause work with it.
  - `console_read` leaves out warnings of graphics and sound libraries, which
    hid everything else. `libraries: true` shows them.
  - The note in the editor's bar is cut to fit.
  - Checked: tests, and by hand on Coin rush in a real editor. Not checked:
    as native tools inside Claude Code in this session (it started before
    `.mcp.json` existed), other assistants.

- Coin rush has only pines now: the six round trees are pines too, in both
  copies of the game, and the browser build no longer carries the round ones.
  New pictures in both styles, new browser builds of Coin rush and the
  platformer (which was older than the new explosion sound).
- Links to the site show a picture and text where they are shared: Open Graph
  and Twitter tags on the first page, every guide and the play page.
  `website/tools/share.py` draws `img/share.jpg` from the landscape picture,
  the gem and the fonts (needs Pillow). `update.mjs` writes the tags, and the
  list of guides from one line per guide (`abouts`).
  - Checked: Coin rush on WebGPU and WebGL2 and the platformer start in the
    browser, the page shows the new picture, the tags and the picture are
    served. Not checked: how Discord and others show the link (needs the live
    site), the C# copy of Coin rush started.
  - While `robots.txt` shuts everyone out, sites that obey it (X, Facebook)
    show no preview. Discord does.

- Paths, roads, soft edges and relief (ASSET-16 to ASSET-19), and a better opening
  and Coin rush part on the website.
  - Ground materials have a path (straight, bend, crossing), a road (earth,
    concrete, asphalt, cobblestones, gravel, sand, snow, ice) and an edge
    (stones, cobblestones, grass, dirt, snow, ice), in any combination. Create
    in the editor also has solid edges, railway tracks and ready path tiles.
  - Soft edges: colors run into each other where two things touch
    (`Environment.edge_blend`, `EdgeBlend`).
  - Relief: ground and height textures look deep close up
    (`Environment.relief`, High and Ultra).
  - Coin rush: new trees, a sand shore, grass in a few tufts instead of
    everywhere. Clean blades in front of water.
  - The ground shader took browsers minutes to get ready, and the tab went
    white. Random numbers now come from a small picture (`make_noise`), every
    search is written once, and ground without relief has its own program. With
    the old Windows shader compiler (FXC) it went from 219 to 9 seconds with
    relief and 3 without. WebGL2 never shows relief for that reason.
  - Checked: tests, clippy, every demo picture on the desktop, the page at 430,
    768, 1024, 1280, 1440, 1920 and 2560, the landscape on WebGPU and WebGL2.
    Not checked: what relief costs since the last changes, a phone, other
    browsers and graphics cards, the live site.
  - Known: faint dots in shade between blades of grass, from corner shade. Older
    than this work.

- LLM first: an assistant such as Claude works in the open editor while the
  user watches (AI-1 to AI-4).
  - `real_mcp` is the MCP server. The editor has 32 tools: make and open
    projects and scenes, add and change objects with any component, materials,
    environment, scene view, pictures of scene, game and window, play, keys,
    console, undo. Each call is one undo step, and wrong field names are
    refused with the right ones listed.
  - New projects get `.mcp.json`, the skill `real-engine`, `AGENTS.md` and
    `CLAUDE.md`. Assistant → Set up for this project does it for old ones.
  - The bar at the top shows what the assistant just did.
  - `docs/assistant.md`, and `docs/assistant-tools.md` written from the code.
  - Checked: the tools on an editor without a window (tests), and by hand
    through `real_mcp` with a real editor: opened it, made an Adventure
    project, added a pond, bushes, a fire and a light, changed a material and
    the fog, took pictures of scene, game and window, played with W held and
    read the score, saved, closed. Not checked: from Claude Code itself (it
    reads `.mcp.json` only at its next start), other assistants, C# projects,
    Linux and macOS, two editors at once.

- The website has a switch between stylized and low poly in the opening and in
  the Coin rush part. It changes the still picture, and the running game too;
  the game reports back when its style is changed with K or in its menu.
  - New pictures of the landscape, Coin rush (both styles), the editor, the
    hub, particles and knockdown, new clips, and new browser builds of all
    three games. Text over pictures sits on a card now.
  - Browsers show the full trees and barrels (`*_web.glb`, pictures as JPEG).
    Before, they only had the low-poly ones, so both styles looked alike there.
  - Landscape: bushes keep away from trunks, barrels and crates, and no grass
    grows through them. In low poly a bush had swallowed a barrel.
  - Demo pictures take a style and `plain`, which hides the game's interface:
    `-- --shot <folder> 2400x1200 "low poly" plain`.
  - Checked: the page at 430, 768, 1280, 1920 and 2560, the switch by mouse
    and keyboard, landscape and Coin rush on WebGPU and WebGL2. Not checked: a
    real phone, other browsers, weak graphics, the live site.

- Games can be drawn stylized or low poly, and change while they run.
  - `ArtStyle` is the resource, `SimpleMeshes` says which mesh stands in for
    another. The shader draws flat facets (`facet()`) and leaves patterns out.
  - Built-in shapes have their simpler partner. Models whose painted corners
    blend get one color per triangle, unless they have a texture or bones.
  - Scripts: `style.get()` and `style.set(name)`, in Lua and C#. Coin rush has
    two buttons in its menu, the landscape and knockdown use K.
  - On web pages the style is the attribute `data-style` of the game's page
    (`share_style` in `window.rs`). The website's switch uses it.
- Knockdown has a paved yard with walls, torches, hills and trees, and real
  crates, dominoes and drums. `games/tools/models.mjs` draws its models too.

- Editor: the gem is the logo in the hub and the icon of the window. A new
  Plane, Water, Grass or Bush lies on the ground instead of one meter above it.
  `cargo run -p real_editor -- --shot <folder> website` takes the pictures of
  the editor for the website, from a copy of Coin rush.
  - Checked with made-up input: adding a bush and grass, a new grass material,
    moving its **Flowers** slider. Not checked: the icon in the real taskbar.

- Particles look like what they are now.
  - An emitter picks a `picture` drawn in code (dot, cloud, flame, star, paper;
    `real_particles/src/pictures.rs`), several `tints`, `flutter`, `mirror`,
    `soft` (fades where it touches things) and `light` (how much the scene's
    light colors it).
  - Twelve effects instead of seven: embers, rain, splash, glitter and confetti
    are new, and the old ones were drawn again.
  - The renderer draws them with their own shader (`vs_billboard`,
    `fs_billboard`), leaves out what the camera does not see, and fades what is
    right in front of it. Low quality has no soft edges.
- Coin rush got its own models: coin, mossy blocks, a spiked ball with a face,
  three trees, rocks, a beach and a jetty. `node games/tools/models.mjs` draws
  them for both copies. New menu, coin and time display, best time (until the
  game closes), a camera that circles the island behind the menu, and confetti
  at the end.
  - Checked: both copies are won by the test bot, pictures of the menu and two
    moments of play. Not checked: the win screen by eye, playing by hand.

- The grass surface grows flowers and bushes now.
  - `Mesh::grass` adds a flower for about every 45 blades. The material's
    **Flowers** (last number of `extra`) says which share shows, and its
    **Flower color** (`emissive`) their color. Hidden flowers cost vertices but
    no pixels.
  - `Mesh::bushes` makes round bushes of leaves with a closed core and
    blossoms. Built-in mesh `bush`, built-in material `bush`, and **Bush** in
    the editor's Add menu.
  - A vertex says what it is with the whole part of its first texture
    coordinate (blade 0, stem 1, petal 2, heart 3, leaf 4). `mesh.rs` and
    `shader.wgsl` both hold these numbers.
- Coin rush is an island now: ground with turf, grass with flowers that gives
  way to the hero, bushes, more trees, a lake around it, hills far off, a sky,
  corner shade and a vivid look. Both copies (Lua and C#) share the scene and
  materials.
- The website has new pictures and clips of the landscape (the under-water
  clip was older than the waterline fix) and of Coin rush, and new browser
  builds of both.
  - Checked: pictures on desktop, all tests, clippy, fmt. Not checked: the
    editor's pictures on the website still show the old Coin rush level; the
    C# copy was not started; flowers and bushes by hand in the editor.

- The website opens with the landscape now, which also runs in that place.
  The clips follow it, then Coin rush as a part of its own before its script
  (`_rush.scss`). The separate landscape part further down is gone.
  - nginx tells browsers to ask each time for pictures and clips, because a
    deploy replaces them under the same name. Before, a browser kept the old
    ones for a week. Needs one deploy with `-Setup`.
  - Checked: opening at 430, 768, 1280, 1920 and 2560, the Coin rush part at
    430 and 1280, starting and stopping the landscape in the opening. Not
    checked: starting Coin rush from its new place, the live site.

- The logo is a cut gem of nine flat faces now, drawn once in
  `website/tools/update.mjs` (`gemFaces`). All its colors come from one hue,
  `--gem-hue`. The foot's game has eight gems in eight colors; picking one up
  gives the logo and the page icon that color, kept in the browser. The coin
  logo files are gone. `img/icon.png` and `img/icon-180.png` were drawn from
  the same points with a one-off Python script, so redraw them if the gem's
  shape changes.
  - Checked: first page and a guide at 1280 and 430, picking gems, the color
    staying on the next page, all eight and "Drop them again". Not checked:
    other browsers, the icon in a real browser tab, the hub and editor (they
    have no logo yet).

- The platformer has new art, all drawn in code in
  `crates/real_demos/src/platformer/art.rs`: ground tiles that know their open
  sides (16 shapes in 4 kinds), a hero with six poses, a turning coin, spikes,
  crate, plank, waving flag, plants, a sky that fades, sun, clouds, mountains,
  hills and bushes that move at different speeds, and a plate for the coin
  counter that shrinks in narrow windows.
  - `--shot <folder>` of the demos takes a size like `2000x1000` now, and tells
    the game that size.
  - The website has the new build and picture, and a "Why another engine?"
    section (`_why.scss`).
  - Checked: pictures on desktop at 1280x720, 2000x1000 and 430x800, the game
    in the browser on WebGPU and WebGL2, all tests, clippy, fmt, the new website
    section at 430, 768 and 1280. Not checked: walking by hand in the browser
    (the test's bot finishes the level), the flag at the end on screen, phones.

- SHIP-13: the website is online at https://arealengine.com and www, deployed
  by the user with `website\tools\deploy.ps1 -Setup`. HTTPS from Let's Encrypt
  (renews itself, first expiry 2027-03-22). Hidden from search engines:
  `robots.txt` forbids everything and every answer carries `X-Robots-Tag:
  noindex`. Checked from outside: both names, the redirect to HTTPS, the header
  on pages, files and error pages, `.wasm` as `application/wasm` and compressed,
  `tools/` not online, urage.net still answering.
  - The server's `/var/www/html` had to be given to the deploying user once,
    because the script swaps folders next to the site's own.
  - Later deploys: `website\tools\deploy.ps1`, which asks for the password.

- The plan was decided with the user: see the new rows in `decisions.md` and
  "Order of work" in `tasks.md`. Block 1 is speed.
- Website: a logo (a coin with a play sign, drawn by URage Now and cut out),
  a top bar that stays in view, four facts under the opening, pills in the
  platform table, numbered steps, pictures that open large, and a new foot on
  every page with a small coin game and the URage logo. Styles moved to SCSS.
  Icons are drawn out of the Phosphor font that the editor uses, with
  fontTools, into `website/icons`.
  - Looked at on screen at 430, 768 and 1280 pixels wide, first page and one
    guide. Not checked: 1920 and 2560 after the rework, other browsers, the
    play page. New fonts are not chosen yet.
- Under water is decided for every pixel against the waves now, so a camera
  half in the water shows both sides with a waterline.
- Block 1, second part:
  - REND-17: `Quality` resource with four levels and auto-tune (steps down
    below 50 pictures a second after 3 seconds, never up). A level only takes
    away from what the scene's `Environment` asks for. Low draws 75% of the
    width and height and stretches it in the last pass. Scripts: `quality.get`,
    `set`, `auto`, `is_auto`. The editor's Game view has a picker.
  - ASSET-13: `LowPoly` component, shown from far away (14 radii, less on
    Medium, more on Ultra) and everywhere on Low. `x.glb` and `x_low.glb` are
    paired on import. The hierarchy has "Replace with…" and "Replace all like
    this…", with undo.
  - Stress scene, 1600 models at 1080p on an RTX 3090: Ultra 2.9 ms, High 2.3,
    Medium 2.0, Low 1.1, and 3.2 without low-poly versions.
  - The website got new pictures and five clips. The landscape example records
    them: `--clip <folder>`, and `--shot <folder> 2000x1000` for a size.
  - Not checked: auto-tune stepping down in a real game, any weak computer, the
    replacer by hand in the real window.
- Block 1 started:
  - `FrameStats` resource: draws, objects, triangles, passes and the
    processor's time, written after every picture.
  - `Renderer::time_frames` and the `stress` example print what a scene costs
    with everything on and with one thing off at a time.
  - REND-11: things outside the camera's view are left out, and shadows have
    their own list of what the sun's box holds. All 19 pictures of the landscape
    stayed the same to the pixel.
  - Numbers on an RTX 3090 at 1080p, 1600 models, camera inside the field:
    3.1 ms with everything on (6.9 ms before culling), 2.5 without corner shade,
    2.8 without mirror images or with the plain look, 1.6 with low-poly models,
    0.9 with all of that off. With 64 models: 1.8 ms, of which corner shade is
    0.44, mirror images 0.37, the look 0.14 and shadows 0.2.
  - So triangles decide in big scenes, which is what LODs are for, and the
    screen effects decide in small ones. Nothing was measured on a weak
    computer yet: the target of 60 pictures a second on integrated graphics is
    untested.

- EDIT-13 and SHIP-7 done: the hub, and projects made from presets. Guide in
  `docs/projects.md`.
  - The hub (`real_editor/src/hub`) replaces the old start screen: a list of
    recent projects (open, take off the list, search from six on, folders that
    are gone are marked), **Open folder…**, and the page for a new project.
  - A new project is chosen as kind (2D, 3D), platforms (desktop, web, mobile,
    several), game type (empty, jump and run, shooter, kart, blocks, adventure,
    puzzle), camera (first person, third person, both with V) and angle (free,
    sidescroller, top-down, isometric). 46 combinations can be made. What does
    not fit is pale and says why below its row.
  - Presets are in `real_editor/src/templates`: `options.rs` has the choices
    and the rules, `build.rs` the pieces (level, player, camera, interface),
    `games/` one file per game type. The 25 Lua scripts are real files in
    `real_editor/templates/scripts`. A game says where things are on a plan,
    and the builder turns that into a 2D or a 3D world.
  - New for scripts: `object.held` (Lua) and `Held` (C#), whether the mouse or
    a finger holds a button down. Buttons on the screen need it.
  - `project.ron` has `platforms` now. Old files load as desktop. The editor
    shows it under **Project**.
  - A project is never made in a folder that has files in it. New scenes start
    with the scene of the empty preset, so `objects::starter` is gone.
  - `--shot` also saves every state of the hub in five window sizes (`hub/`)
    and every preset while it is edited and played (`presets/`).
  - Checked: tests make all 46 projects with and without touch buttons, run
    them, move the player, jump, shoot, push crates and collect coins, and fail
    on any message from a script. A test clicks through the hub from the empty
    list to a running project and back. All workspace tests, clippy, fmt.
    Pictures of all hub states and of all presets were looked at.
  - Not checked: the real window with a real mouse and keyboard (pictures come
    from a made-up one), the folder dialogs, a gamepad, real phones and
    browsers, and how the presets feel to play for longer than a few seconds.
  - Missing in the engine, see CORE-12: only one finger counts, so buttons on
    the screen cannot be held together, and nothing turns a first person camera
    on a phone. Exporting a project for web or phones does not exist yet, which
    the hub says.

- Checked on the new computer after the move. It needed `wasm-bindgen-cli`
  0.2.130 (0.2.100 was installed) and the .NET SDK 10 (only 8 and 9 were). Both
  are installed now. Rust 1.97.1 and Node 22 are older than on the old computer
  and work. Tests of C# pass silently when the SDK is missing: run one with
  `-- --nocapture` and look for "skipped".
- Landscape shaders, guide in `docs/landscape.md`, all shown by
  `cargo run -p real_engine --example shaders` (number keys jump to the views):
  - VOL-1: a scene depth pass before the picture, only when something reads it
    (corner shade is on, or there is water). Grass and water are not in it.
    WebGL2 only gives depth out through a sampler that does not blend.
  - REND-20, REND-21: ambient occlusion in two passes of its own after the
    scene depth: one finds how open every pixel is (ten places, turned by a
    pattern that repeats every 4 pixels), one blurs over 4 by 4 pixels without
    crossing depth edges. Shaders of the picture only read the result. It also
    dims direct light a little, or it would hardly show in sunlight.
  - REND-22, ASSET-12: mirror images found on the screen. Lit materials with a
    roughness below 0.45 show them (more with **Mirror**), ground has
    **Puddles**, and water mirrors its shore and bends the view of what lies
    below. The picture is then drawn in up to three steps, each resolved into a
    picture the next one reads: what mirrors nothing, shiny solid things, then
    water. Colors are read finished (tone mapped), so images are mixed in after
    `finish`. Only what is on screen can be mirrored. One switch in the
    environment, **Mirror images**, turns all of it off.
  - REND-9: looks. `Environment::look` holds exposure, contrast, saturation,
    warmth, glow (bloom), dark corners, fade and grain; `Look::preset` gives
    nine ready ones (Plain, Natural, Vivid, Warm, Cold, Cinematic, Dreamy, Noir,
    Retro). One pass over the finished picture, plus three small ones for the
    glow at a quarter of the size. Plain costs nothing. The picture is already
    tone mapped when it gets there, so the glow comes from what is bright on
    screen, not from real brightness. The underwater pass is part of it now.
  - Models are remeshed with QuadRemesher in URage Now after they are made
    (pine 5,800 faces, barrel 3,600, about 2.5 MB each with their picture).
  - ASSET-10: a pine tree and a barrel, made with URage Now (picture, then
    model, then low-poly version), in `crates/real_engine/examples/landscape/`.
    The full models are 4 MB each and stay out of browser builds, which use the
    low-poly ones (0.1 MB). L swaps them in the example. A boulder and a leafy
    tree are missing: their jobs hung in ComfyUI.
  - ASSET-11: grass is in the scene depth, moved by the same wind as in the
    picture. Grass takes only strong corner shade, because blades always hide
    each other.
  - REND-7: shadow detail (1024 to 8192), softness and strength in `Environment`.
  - ASSET-5: grass takes colors from a picture of the ground, varies in hue, and
    bends around anything with a `Presence`.
  - ASSET-6: `SnowTrail` with four kinds. Trails live in a 1024 pixel picture on
    the CPU (`SnowTrails`); only the changed part is sent to the graphics card.
  - ASSET-4, 7, 8: shore foam, clear shallows, light pattern below water, rings,
    and the underwater look. Under water the picture goes through one more pass.
  - ASSET-9: `Surface::Ground` for turf and earth.
  - `Material` has four more numbers, `extra`. Old material files load unchanged.
  - Checked: pictures of every view on desktop (Vulkan), the same views in the
    browser on WebGPU and WebGL2, all tests, clippy, fmt, editor and Coin rush
    pictures. Not checked: speed on weak graphics cards and phones, the new
    settings by hand in the editor, more than one body of water, trails in a
    saved scene.
- `--shot` makes its folder now.
- Taskitty tracks the work from now on; `taskitty.json` is not in git, because
  it holds a path with the user name.

- The engine is open source under the MIT license now. `README.md` and `CLAUDE.md`
  added. The project moves to another computer: see `moving.md`.
- GAME-10 and GAME-11 done: C# scripts with hot reload, also in the editor. Guide
  in `docs/csharp.md`. `games/coin_rush_csharp` is Coin rush in C#.
  - Needs the .NET SDK 10. Tests of C# are skipped without it.
  - Not in browsers and on phones (GAME-12). An exported game cannot bring its
    compiled scripts and .NET along yet; that belongs to export.
- EDIT-12 done: Phosphor icons instead of emojis in the editor, also in front of
  objects in the hierarchy.
- GAME-16 done: `UiIcon` shows Phosphor icons in games, outlined or filled, alone or
  in front of a text. Icon picker in the inspector, `icon` for scripts. Guide in
  `docs/interface.md`. Both versions of Coin rush use it.
  - The two fonts add 0.9 MB to every game before compression. Export should leave
    out icons that a game does not use, and add the license text to the credits.
- The website is made in its own session, in `website/`.
- The engine is called "A Real Engine" now.
- GAME-4 to 7 done: animation of models and sprites, in `real_animation`. Guide
  in `docs/animation.md`. Coin rush has a hero who stands, runs, jumps and cheers.
  - Smooth changes, mixing by a value (walk to run), rules that switch
    animations, one animation over another, tweens in Lua.
  - Models move while editing. **Animate** in the scene's toolbar turns it off.
  - Checked with one character made by a script (11 bones), on desktop, WebGPU
    and WebGL2. Not checked: characters from Blender or Mixamo, crowds and speed.
    Sprite animation was only checked by a test, not on screen.
  - Characters are drawn one by one, not many at once.
- REND-8, REND-5 and REND-19 done: glTF models, imported in the editor and used
  like prefabs. Guide in `docs/models.md`. Coin rush has trees.
  - `cargo run -p real_demos --example show_model -- <file>` shows any model.
  - New for all materials: bump, surface and glow textures, holes, glass, both
    sides, ignoring light. Objects with a negative scale are drawn correctly.
  - `MeshCollider` makes what an object shows solid.
  - Checked with models made by a script, on desktop, WebGPU and WebGL2. Not
    checked: models from Blender or a shop, and very large ones.
  - Not read: shape keys, lights, cameras, compressed files.
  - Parents in scene files are positions in the list. When editing one by hand,
    add objects at the end.
- GAME-8 done: game UI in `real_ui`, arranged in the editor's Game tab. Guide in
  `docs/interface.md`. Coin rush has a score, a menu, pause and a volume slider.
  - Checked in the browser with WebGPU (mouse, slider, keyboard) and WebGL2
    (made-up finger touch). The bot in the tests uses the menus.
  - Not checked: real gamepads and phones, importing a font by hand.
  - Not possible yet: typing text, scrolling lists, changing the size of an
    element with the mouse. Hidden elements cannot be seen while editing.
  - Coin rush in the browser grew from 15.5 to 18.5 MB before compression.
  - All windows now blend colors as sRGB, like the browser and the editor.
    Before, transparent things looked lighter in desktop games.
- GAME-1 to 3 done: Lua scripts with hot reload, also in the editor. Guide in
  `docs/scripting.md`. Example project in `games/coin_rush`, also
  `cargo run -p real_demos --example coin_rush`.
  - A bot wins the example in the tests. Played in a browser with WebGPU, drawn
    with WebGL2. A script error there stops that script, not the page.
  - 1000 objects that each read, compute and write a position take 11 ms per
    frame on this computer; 1000 nearly empty updates take 1.7 ms. Browser speed
    was not measured with whole games.
  - The example is 15.5 MB in the browser before compression.
- Editor started: EDIT-1 to 8 and 11 done. `cargo run -p real_editor` opens it,
  `cargo run -p real_runtime -- <project folder>` plays a project without it.
  - `real_editor --shot <folder>` saves pictures of a tour through the editor.
  - Tests drive the real panels with a made-up mouse. Not tried by hand: file
    dialogs, dropping files from Explorer, mouse capture in the game view.
  - Not possible yet: editing the entities inside a
    prefab, joints (references to entities cannot be saved), editing while the
    game runs, changing several selected objects in the inspector at once.
- DEMO-1 and DEMO-2 done: `cargo run -p real_demos --example platformer` and
  `--example knockdown`. A bot plays both in the tests. In the browser, keyboard
  and mouse clicks work and both draw correctly.
  - Not checked: frame rate on any platform, sound by ear, mouse look in a
    browser (the built-in browser refuses the mouse lock), gamepads, phones.
- PHYS-1 to 7, PART-1 to 6 and AUD-1 to 4 done. `EngineSet::Transforms`,
  `Stage::PreUpdate` and stretched billboards added to the core for them.

- SCEN-1 to SCEN-6 done in `real_scene`: registry, RON scenes, prefabs,
  loading and unloading, file versions, player saves.
  - Meshes, materials and images are saved by name (`Assets::add_named`).
  - Overrides apply to a prefab's first entity only, not to its children.
  - Player saves use files, so they do not work in the browser yet.
- Physics, particles and audio started in separate sessions.
- Renderer working, with water, snow and ice, and grass. See them with
  `cargo run --example shaders`.
  - Sprites and the orthographic camera are written but not checked on screen.
  - No glTF import, mipmaps, bloom or culling yet.
- Core done: app loop, time, input, transforms, window.
- SHIP-2 started: the shader showcase runs in a browser with WebGPU and with
  WebGL2 (5.7 MB before compression). Frame rate, input and phones not tested.
- Git is set up on branch `main`, on this computer only.
- Browser build: `web/build.ps1`, then `node web/serve.mjs`. Add `?webgl` to
  the address to test without WebGPU.
- Volumetrics (VOL) and optional ray tracing (RT) added to the plan.
- Taskitty is not installed, so planning lives in this folder.
