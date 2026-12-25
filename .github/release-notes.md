## What is new in 0.5.0

**The editor**
- Scripts without code: connect nodes with the mouse. An AI can write them as Markdown, and the editor makes the nodes
- Tilemaps: paint 2D levels with tiles that choose their own edges. Colliders and light come with them
- Things and figures from numbers: 18 kinds, such as crates, doors, rocks and people, with sliders for their size and look
- Platforms have a topping to choose: grass, snow, sand, moss, planks, ice, lava and more
- "Turn into 2D" makes a sprite or pixel art from any object, also from all sides and with its animation
- "Clean up" removes faces that nobody can see, joins corners and saves draw calls
- "New model" finds what is built in, or asks your assistant to build a model from parts after a picture
- New versions are downloaded and installed from within the editor, when you say so. "Check for updates" looks at once

**For games**
- Pathfinding: characters find their way around walls, over links and past each other, in 2D and 3D
- Cars and airplanes have physics of their own, made to be fun to drive and fly
- Scripts written for three.js run in the engine, for Windows and in browsers
- Up to 256 lamps in one picture instead of the 8 nearest
- Images on models take a quarter of the graphics memory, and meshes about a fifth less

**For assistants**
- New tools for tilemaps, pathfinding, nodes, models from parts, sprites, clean-up, speed and quality

**Changed**
- The example games and presets no longer contain 3D models made by an AI model. Theirs are built by code, under the MIT license like the engine
- Fixed: the editor and games stopped when the program that started them went away

**Good to know:** 0.4.1 cannot update itself yet. Download this version once by hand; later ones install from within the editor.

## Installing

The setup for Windows 10 and 11 is `a-real-engine-…-setup.exe` below. It installs for you alone, without an administrator, and adds A Real Engine to the Start menu. You can remove it again under Apps.

The setup is not signed yet. Windows may say that it does not know the publisher: choose "More info", then "Run anyway". The `.sha256` file has its checksum, and `licenses.txt` the licenses of the libraries in it.

Games to try in the browser, and the guides: https://arealengine.com

