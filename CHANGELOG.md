# Changelog

What changed in A Real Engine, with the newest version first.

## 0.5.0

Released on 2026-12-25.

### The editor

- Scripts without code: connect nodes with the mouse. An AI can write them as Markdown, and the editor makes the nodes
- Tilemaps: paint 2D levels with tiles that choose their own edges. Colliders and light come with them
- Things and figures from numbers: crates, doors, rocks, people and more, with sliders for their size and look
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
- C# scripts written for Unity run with few or no changes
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
