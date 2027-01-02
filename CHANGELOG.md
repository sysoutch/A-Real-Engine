# Changelog

What changed in A Real Engine, with the newest version first.

## 0.7.0

Released on 2027-01-02.

### Fake 3D

- Turn an object into a sprite with pictures from all around. It looks like 3D, takes light and shadows, and things can stand on it
- Turn a whole scene into fake 3D: smooth, as pixel art or like old games. The objects stay, and you can switch back at any time
- Sprites with 1, 4 or 8 sides turn to the camera in 3D projects, and look right from above
- One side of a 2D sprite can be the other one mirrored, which saves pictures

### New projects

- Camera, angle and script language are in the sidebar at the right, and the button to create the project is always in view
- Start from a finished game: a race, a landscape, digging, melting rock, an ASCII game and more, with all scenes and scripts to change
- The realistic room is a starter project for games in first person
- Cars of the kart starter come back on land after they drove into water, also where it is shallow. In the race they come back onto the road

### Models made of geometry nodes

- Connect steps in the tab Nodes, and the engine builds a model from them: a fence along a line, stairs, a pipe, a tower
- Each object sets its own values in the Inspector, and the points of a line are dragged in the scene
- Scripts change them while the game runs, such as a fence that grows
- The library has models to start from, assistants write them from a description, and "Save as model" makes a normal model file

### Day, night and weather

- New 3D scenes start as light as it is outside your window. Switch between morning, day, evening and night with one click
- Seasons, rain, storms, snow and fog. Time can go on by itself while a game runs, or follow the clock of whoever plays

### The editor

- Click a message in the Console to select the object it is from. The Hierarchy scrolls there and lights it up
- Flying through the scene is smooth, and the camera speeds up and slows down softly
- The editor goes on answering while a file window is open, while it exports, and at the first start after an update
- "Set up for this project" also repairs the setup for an assistant when a project comes from another computer

### Vehicles and figures

- Cars, airplanes and ships have real surfaces: paint with fine flakes, tires with a tread, brushed metal, seats, planks and sail cloth
- Figures wear woven cloth, denim, knitwear and leather, hair has strands, and horses have fur. Your colors stay as they are

### Fur

- Animals, hats and rugs with fur: short, long, combed or curly, with tips in another color, moved by the wind. Switch it on in the Inspector of a material
- Horses have a short coat and a mane with hairs

### Hair

- Hair for people in the look you want: smooth cartoon locks, stylized strands, realistic hair drawn in layers like fur, or low poly
- Beards: stubble, a mustache, a goatee, sideburns, a full, a long or a braided beard, in the color and look of the hair
- New hairstyles: a quiff, a bob and a bun. Hair stays below hats and goggles
- Materials can let light run across fine strands (anisotropy), for hair, silk and brushed metal

### Playing together

- "Relay only" in the settings of a project: players never see each other's network address (IP), because everything goes over a relay (TURN)
- Players whose network lets nobody through directly can take part once the lobby has a relay, also where only encrypted connections (TLS) get out
- A lobby for Cloudflare Workers, and a guide to put it online

### For games

- Give your game a version and a publisher, which Windows shows for the exported program
- The start screen of exported games shows the engine's logo in polished gold, in 3D, in pixel art or in ASCII, or your own picture
- F11 and Alt+Enter turn between a window and the whole screen, also in browsers. Scripts can do it too, and a game can open that way
- Large scenes with many objects run faster, most of all where water or polished floors mirror them
- Even movement on fast displays: the frame rate fits the display
- Pixel-perfect 2D: pixel art is enlarged by whole numbers and moves without flicker
- Roads can have red and white curbs that follow the bends
- Smooth things in pages for three.js mirror the surroundings sharply, and rough ones blurred
- Pages for three.js make their own sound, and can wait until everything shows before a match begins
- Pages for three.js that hold the mouse give it back with Escape on computers too, so that their pause menus open

### Fixed

- A key or stick that is held while a game starts works at once, not only after it was let go
- Bounced light also shows while a game plays in the editor
- In browsers, things with a shader of their own have their colors from the start, and are no longer black or white at first
- A large model that a script changes while it plays, such as a growing fence, a prop, a plant or a vehicle, no longer disappears for a moment
- Normal maps of pages for three.js bend the right way, also of models and with a negative `normalScale`
- Bumpy surfaces no longer show small dots along the edges of their triangles
- People and vehicles look right from afar: they no longer turn into their simple shapes
- Chipped paint on drums looks deeper instead of raised
- A message that the host sends to a player who just joined arrives, also while that player still loads the scene
- On Linux, the system no longer says that a busy game or editor does not respond

### Changed

- Sprites with 4 or 8 sides from earlier versions stay as they were. Choose the sides again and make the images to get the new ones

## 0.6.0

Released on 2026-12-27.

### Play together

- Games over the network: one player is the host, and friends join from Windows, Linux or a browser
- In the same house they join with the address of the host. For the internet and for browsers, you run a small lobby program on a server
- Try it alone: the editor opens more windows for more players, with a network as slow as you like

### The editor

- Input actions: games ask for "Jump" instead of a key. Players can change keys, and gamepads and touch work by themselves
- A texture generator for ground, walls and floors, realistic, stylized, low poly or as pixel art
- A library of free models, effects, sounds and working systems, one double-click away
- New projects are places to walk around in. The game type Hybrid switches between 2D and 3D while you play
- Fields of scripts can hold objects and events, set in the Inspector, with tooltips from your comments
- The hub and the editor rest when nothing moves, and show a loading screen while a project opens

### For games

- Realistic light: light that bounces off walls, beams in the air, and a camera with depth of field
- Hands and feet that reach their goal, swimming, climbing and horse riding
- C# scripts run in browsers, and on phones there
- Cameras that draw into images, for minimaps, mirrors and screens
- Fewer draw calls: things that stand still are joined while the game runs
- A start screen "Made with A Real Engine", which you can change or turn off
- Games go on after the graphics card was lost, such as after a driver update

### Linux

- The editor runs on Linux, and exports games for Linux, Windows and browsers

### Changed

- C# scripts use the names of A Real Engine only
- The Melt Gun is no longer built in. Add it from the library

## 0.5.0

Released on 2026-12-25.

### The editor

- Scripts without code: connect nodes with the mouse. An AI can write them as Markdown, and the editor makes the nodes
- Tilemaps: paint 2D levels with tiles that choose their own edges. Colliders and light come with them
- Built-in things and figures: crates, doors, rocks, people and more, with sliders in the Inspector for their size and look
- Platforms have a topping to choose: grass, snow, sand, moss, planks, ice, lava and more
- "Turn into 2D" makes a sprite or pixel art from any object, also from all sides and with its animation
- "Clean up" removes faces that nobody can see, joins corners and saves draw calls
- "New model" finds what is built in, or asks your assistant to build a model from parts after a picture
- New versions are downloaded and installed from within the editor, when you say so. "Check for updates" looks at once

### For games

- Pathfinding: characters find their way around walls, over links and past each other, in 2D and 3D
- Cars and airplanes have physics of their own, made to be fun to drive and fly
- Scripts written for three.js run in the engine, for Windows and in browsers
- Many more lamps can shine in one picture, not only the nearest ones
- Images on models and meshes take much less graphics memory

### For assistants

- New tools for tilemaps, pathfinding, nodes, models from parts, sprites, clean-up, speed and quality

### Changed

- The example games and presets no longer contain 3D models made by an AI model. Theirs are built by code, under the MIT license like the engine
- Fixed: the editor and games stopped when the program that started them went away

**Good to know:** 0.4.1 cannot update itself yet. Download this version once by hand; later ones install from within the editor.

## 0.4.1

Released on 2026-12-24.

### Starting on more computers

- If the graphics driver crashes at the first start, the editor and finished games now try again by themselves, with Vulkan, DirectX 12 and OpenGL, and remember what worked
- If nothing works, a message says so, instead of a window that disappears
- What happened is written to a report in `%LOCALAPPDATA%\A Real Engine\reports`. Nothing is sent by itself
- Microsoft's runtime library (VCRUNTIME140.dll) is no longer needed. Export your games again, so that they profit too

### Kart preset

- Players choose what kind of car they drive, and its color

**Known problem:** in tests on one computer, the demo Glyph Mine sometimes crashed in its last level. The cause was not found, and it did not come back in many later test runs.

## 0.4.0

Released on 2026-12-24.

### Making worlds

- Ground to dig in, with caves, arches and tunnels, shaped with brushes in the editor or by scripts
- Rock and other things that melt, and weapons that melt them
- Trees and bushes that the engine grows itself, paths and roads, cars and sailing ships from a few settings
- Shaders of your own, a cartoon look with outlines, better mirror images, sharper shadows
- Light and shadows in 2D, and a pixel art look

### Scripts

- JavaScript and TypeScript, in games for Windows and for browsers
- Saved games

### Games

- Export for browsers with one click, next to Windows
- Ready-made interface parts with themes, scrolling and text fields
- Characters ride on moving platforms, and leave footprints and dust that fit the ground
- Each part of the picture has a quality setting of its own, and there is a "Lowest" for weak computers
- Models and images load in the background

### Editor

- Prefabs can be edited, sprites made from 3D models, and models made from words or a picture with URage Now
- The assistant can use all of it

## 0.3.1

Released on 2026-12-23.

- The editor has a modern look with large colored icons and small pictures of files

## 0.3.0

Released on 2026-12-23.

- Games can be exported for Windows from the editor
- Assistants have tools for prefabs, the interface, particles and animations
- The hub shows a picture of the chosen preset, and the presets look like small games
- Worlds can be built from text with Via
- Ready-made skies, and texture sizes that change while a game runs
- What is hidden behind something else is not drawn
- Games in browsers follow the browser's own frame clock, and false jumps of the mouse are ignored
- Far water no longer sparkles, and the waterline, stones and snow trails look better

## 0.2.0

Released on 2026-12-22. The first version with a setup for Windows.

- An editor for 2D and 3D scenes, and a hub that makes projects from presets
- Scripts in Lua and C#
- Games run on Windows and in browsers
- An assistant can build and play a game in the open editor
