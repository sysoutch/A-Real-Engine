## What is new in 0.7.0

**Fake 3D**
- Turn an object into a sprite with pictures from all around. It looks like 3D, takes light and shadows, and things can stand on it
- Turn a whole scene into fake 3D: smooth, as pixel art or like old games. The objects stay, and you can switch back at any time
- Sprites with 1, 4 or 8 sides turn to the camera in 3D projects, and look right from above
- One side of a 2D sprite can be the other one mirrored, which saves pictures

**New projects**
- Camera, angle and script language are in the sidebar at the right, and the button to create the project is always in view
- Start from a finished game: a race, a landscape, digging, melting rock, an ASCII game and more, with all scenes and scripts to change
- The realistic room is a starter project for games in first person
- Cars of the kart starter come back on land after they drove into water, also where it is shallow. In the race they come back onto the road

**Models made of geometry nodes**
- Connect steps in the tab Nodes, and the engine builds a model from them: a fence along a line, stairs, a pipe, a tower
- Each object sets its own values in the Inspector, and the points of a line are dragged in the scene
- Scripts change them while the game runs, such as a fence that grows
- The library has models to start from, assistants write them from a description, and "Save as model" makes a normal model file

**Day, night and weather**
- New 3D scenes start as light as it is outside your window. Switch between morning, day, evening and night with one click
- Seasons, rain, storms, snow and fog. Time can go on by itself while a game runs, or follow the clock of whoever plays

**The editor**
- Click a message in the Console to select the object it is from. The Hierarchy scrolls there and lights it up
- Flying through the scene is smooth, and the camera speeds up and slows down softly
- The editor goes on answering while a file window is open, while it exports, and at the first start after an update
- "Set up for this project" also repairs the setup for an assistant when a project comes from another computer

**Vehicles and figures**
- Cars, airplanes and ships have real surfaces: paint with fine flakes, tires with a tread, brushed metal, seats, planks and sail cloth
- Figures wear woven cloth, denim, knitwear and leather, hair has strands, and horses have fur. Your colors stay as they are

**Fur**
- Animals, hats and rugs with fur: short, long, combed or curly, with tips in another color, moved by the wind. Switch it on in the Inspector of a material
- Horses have a short coat and a mane with hairs

**Hair**
- Hair for people in the look you want: smooth cartoon locks, stylized strands, realistic hair drawn in layers like fur, or low poly
- Beards: stubble, a mustache, a goatee, sideburns, a full, a long or a braided beard, in the color and look of the hair
- New hairstyles: a quiff, a bob and a bun. Hair stays below hats and goggles
- Materials can let light run across fine strands (anisotropy), for hair, silk and brushed metal

**Playing together**
- "Relay only" in the settings of a project: players never see each other's network address (IP), because everything goes over a relay (TURN)
- Players whose network lets nobody through directly can take part once the lobby has a relay, also where only encrypted connections (TLS) get out
- A lobby for Cloudflare Workers, and a guide to put it online

**For games**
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

**Fixed**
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

**Changed**
- Sprites with 4 or 8 sides from earlier versions stay as they were. Choose the sides again and make the images to get the new ones

## Installing

The setup for Windows 10 and 11 is `a-real-engine-…-setup.exe` below. It installs for you alone, without an administrator, and adds A Real Engine to the Start menu. You can remove it again under Apps.

The setup is not signed yet. Windows may say that it does not know the publisher: choose "More info", then "Run anyway". The `.sha256` file has its checksum, and `licenses.txt` the licenses of the libraries in it.

For Linux, download `a-real-engine-…-linux-x86_64.tar.xz`, unpack it and start `real_editor`. The README in it says more.

The files with `player` in their names are for exported games. The editor downloads them by itself when it needs them.

Games to try in the browser, and the guides: https://arealengine.com

