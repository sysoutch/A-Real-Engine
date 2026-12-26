# A Real Engine

> A free, open source game engine for 2D and 3D games. It has an editor for Windows, scripts in Lua, JavaScript, TypeScript or C# or made of nodes without code, and games that run on Windows and in browsers (WebGPU or WebGL2). It is written in Rust under the MIT license. An AI assistant can build and play games in the open editor through its MCP server.

---

# Starting a project

The editor opens with the hub. It lists the projects you opened lately, and
makes new ones from presets. On Windows, the setup from
[arealengine.com](https://arealengine.com/#start) puts A Real Engine into the
Start menu. From the engine's own folder it starts with:

```
cargo run -p real_editor
```

A project is a folder with a `project.ron` in it. **Open folder…** opens any
such folder, and the cross at the end of a line takes a project off the list.
The folder stays where it is.

Every project in the list shows a picture of the scene that was open last: a 3D
scene as you last looked at it, a 2D scene through the game's camera. The
pictures are kept with the editor's own settings, not in the project.

![The hub with a list of projects, each with a picture of its last scene](https://arealengine.com/img/docs/hub.webp "The hub. Each project shows the scene that was open last.")

An assistant such as Claude can do all of this too, and then go on working in
the editor while you watch: see [Working with an assistant](https://arealengine.com/docs/assistant.md).

## New versions

When a newer version is out, **Get version …** appears at the foot of the hub's
menu, and a small sign at the top right of an open project. Click it to see
what is new. Nothing opens or downloads by itself.

1. **Download** gets the new version while you go on working. You can stop it
   and go on later, also after a broken connection or on another day.
2. **Install and reopen** asks about unsaved work, closes the editor, installs
   the new version and opens the editor again with the same project. This takes
   about a minute. Your projects stay as they are.

**Later** hides the sign until the next day. **Leave out this version** hides it
until a version after it is out.

**Check for updates** is a button in the hub, in the **File** menu, and in the
settings of a project under **A Real Engine**. It looks at once, also if **Look
for new versions** is off, and always answers: a newer version is out, you have
the newest one, or there is no connection and you can try again.

To know of new versions, the editor reads one small file from arealengine.com,
at most once a day. It sends nothing about you or your projects. **Look for new
versions** turns it off. The download comes from the
[releases on GitHub](https://github.com/sysoutch/A-Real-Engine/releases). It only
runs if its size and checksum are those that arealengine.com names. If not, it
is deleted.

If you built the editor yourself, or copied its folder, it cannot replace itself
and shows the link to the new version instead. Versions up to 0.4.1 also lead to
the website: run the new setup over the old one.

## A new project

Choose what to start from, give it a name and a folder, and press **Create
project**. It opens in the editor, and **Play** runs it at once. What does not
fit together cannot be chosen, and says why when the mouse is on it.

![The page for a new project, with game types, cameras and a picture of the chosen preset](https://arealengine.com/img/hub.webp "The page for a new project. The picture changes with what you choose.")

| Choice | Meaning |
| --- | --- |
| Kind | 2D with flat pictures, or 3D with models, light and shadows |
| Platforms | Desktop, web and mobile, as many as you like. Mobile adds buttons on the screen |
| Game type | What the player does, see below |
| Camera | First person, third person, or both with **V** to change. New 3D projects start with both |
| Default camera | Which of both the game starts with |
| Angle | Where a camera outside of the player looks from: free, sidescroller, top-down or isometric |
| Scripts | What the game is written in: Lua, JavaScript, TypeScript, C# or nodes |

The choice sets up the controls and is kept in `project.ron`. It can be changed
in the editor under **Project**. A finished game can be exported for Windows
and for browsers, see [below](#exporting-a-game). Apps for phones follow.

### In which language

![The last row of the page, with Lua, JavaScript, TypeScript, C# and nodes, and C# chosen](https://arealengine.com/img/docs/new-languages.webp "The same small game in the language that you know.")

Every game type comes in every language and plays the same in all of them. Not sure? Take
Lua, which is the shortest to read.

- [Lua](https://arealengine.com/docs/scripting.md), [JavaScript and TypeScript](https://arealengine.com/docs/javascript.md) and [C#](https://arealengine.com/docs/csharp.md) run on
  Windows, in browsers and on phones.
- C# needs the .NET SDK on your computer, and the page says so if that is missing. In browsers,
  it makes a game [larger to download](https://arealengine.com/docs/csharp.md#in-browsers).
- [Nodes](https://arealengine.com/docs/visual-scripting.md) are connected with the mouse. So far, only **Jump and run**
  is ready-made with them.
- [Rust](https://arealengine.com/docs/rust.md) is not among them, because it is compiled into a program of its own.
  The guide shows how to begin.

This is only the start. Scripts in other languages can be added to any project and work
together.

## How often a game draws

A game that draws as many pictures as the screen can show keeps the graphics card busy
and the fans loud, often for a difference that nobody sees. New projects therefore start
with sensible limits. They are in the settings of the project:

- **Frame limit**: at most 60 pictures a second. Choose more for a fast game, or 30 for
  a quiet one that should spare the battery of a phone.
- **In the background**: at most 15 while another window is in front. The game goes on.
- **Automatic quality**: where a computer or phone cannot keep up, the exported game draws
  a smaller picture, and then a simpler one.

A project from before has no limits until you choose them. In a menu, a script can let
the player decide, in every language:

```lua
quality.set_frame_limit(120) -- 0 is as many as the screen shows
```

Movement does not depend on it, as long as scripts use `dt`, the time since the last picture.

The editor saves power as well: it draws at full speed while you work, less often when you
do not touch anything, and hardly at all while another window is in front.

## Exporting a game

**File → Export…** asks whether the game is for Windows or for browsers, then for
a folder, and writes the game into it. Others can then play it without the engine.

- The export takes the project as it is saved, so save first.
- Only what a game uses is packed. Files of the editor, of an assistant and of
  code editors stay out.
- Scenes, scripts, models and `.wav` sounds are compressed in the pack, which makes
  it an eighth to a half smaller. Images, `.ogg` and `.mp3` are compressed already and stay
  as they are. Starting a game takes as long as without it.
- What several files have in common is packed once, such as a texture that ten
  `.gltf` models share. If only models use an image, it is not loaded a second time as
  an image of its own. The message after the export and the console name those.
  An image stays when a scene, a material or a script names it, or when a script
  puts names of images together, as in `"images/" .. name .. ".png"`.
- An editor that was built from source has no `licenses.txt` next to it and
  says so. `node installer/licenses.mjs licenses.txt` makes one.

### For Windows

| File | What it is |
| --- | --- |
| `My game.exe` | Starts the game. It is named after the project, opens no console, and shows the project's name in its window |
| `My game.pack` | The project's files in one: scenes, models, images, sounds, fonts and scripts |
| `licenses.txt` | The license texts of the libraries in the program. They have to come along |
| `csharp` | The compiled C# scripts. Only when the game has some |

![A message says that the game is exported, names its files and offers to start it](https://arealengine.com/img/docs/export.webp "An exported game, ready to start or to zip.")

The folder is the whole game: zip it to give it away. The game starts with the
scene that `project.ron` names as `main_scene`, as **Play** does.

- A game with scripts in Lua, JavaScript, TypeScript or made of nodes needs nothing else. One
  with C# scripts needs the free .NET Runtime on the computer it is played on,
  and tells so when it is missing. Exporting one needs the .NET SDK, as writing
  C# does.
- The program shows the project's name and icon in the Explorer, the taskbar and
  the Task Manager. Choose an image of the project as the **Icon** under
  **Project**, best a square one with 256 pixels or more. Without one, the game
  has the engine's gem.
- Windows may warn about a program it does not know.

### For browsers

| File | What it is |
| --- | --- |
| `index.html` | The page that shows the game, with a bar while it loads. Start here if you want to change how it looks |
| `game.pack` | The project's files in one |
| `game.js`, `game_bg.wasm` | The engine |
| `icon.png` | The project's icon, for the tab and for phones |
| `manifest.json` | How a phone opens the game from its home screen |
| `licenses.txt` | The license texts of the libraries |
| `csharp` | The compiled C# scripts, and .NET to run them. Only when the game has some |

Browsers do not start a game from a file. **Start the game** in the message after
the export shows it on your own computer. For others, upload the whole folder to a
website. Any host for plain files works, and pages like itch.io take it as a zip.

- Scripts can be in any language. With C# scripts, .NET comes along in the folder `csharp`,
  and exporting needs the .NET SDK.
- It plays with WebGPU, and with WebGL 2 where that is missing. Add `?webgl` to
  the address to see how it looks there.
- What scripts [save](https://arealengine.com/docs/scripting.md#saving) stays in the browser of each player.
- On phones, the game shows [buttons for fingers](https://arealengine.com/docs/interface.md) if it has some.
- On phones, the game fills the screen from the first touch on, without the
  browser's address bar. After leaving that, the next touch brings it back.
  Browsers on iPhones do not allow it: there, players choose **Add to Home Screen**
  and start the game from its icon. To keep the address bar, turn off **Phone full
  screen** in the project's settings.
- The engine is about 28 MB, and about 9 MB or less when the website compresses it (gzip
  or Brotli). Most hosts do. `game.pack` is compressed already.
- With WebGPU, the game is ready about a second after it is loaded. With WebGL 2 on
  Windows, a 3D game takes about ten seconds the first time, and a 2D game two.
- Each material that comes with the engine takes some of that time, so a game only
  gets those ready that its scenes, prefabs or scripts name.
- Export into an empty folder, or into the one of the last export. An
  `index.html` that is not from an export is never replaced.
- An editor that was built from source needs the player for browsers once:
  `web\build.ps1 -Player`.

### Without the window

An assistant does the same with the tool `project_export`, and a script with
`real_editor --export <project folder> <folder>`, which opens no window. Add `web`
at the end for browsers.

## Game types

The names of the scripts are those in Lua. In C#, `fly_camera` is called `FlyCamera`.

| Game type | You get | Scripts to look at |
| --- | --- | --- |
| Empty | A small island, a camera, a light and boxes that fall | none |
| Jump and run | An island in the morning with platforms and coins, in 2D a [level of tiles](https://arealengine.com/docs/2d.md#levels-painted-with-tiles) | `walk` or `run`, `pickup`, `counter` |
| Shooter | An old arena in autumn, with targets | `shoot`, `bullet`, `aim` |
| Kart | A track over an island, with spectators, a pond and a ramp, and cars to choose from | `kart`, `garage`, `chase` |
| Flying | A runway by the sea, rings between islands, and four planes | `plane`, `hangar`, `fly_camera` |
| Blocks | A meadow of blossom trees to build on | `blocks`, `aim` |
| Adventure | Two walled gardens at night, with fires, signs, gems, a horse to ride in 3D, and a slime that [finds its way](https://arealengine.com/docs/walking.md) to the player | `sign`, `pickup`, `slime` |
| Puzzle | A temple in the snow, with crates to push onto marks | `step`, `puzzle` |
| Hybrid | A course of crates that is 3D, low poly, 2D, pixel art or ASCII, seen from every side | `hybrid`, `walk`, `follow` |

Every project is small on purpose: a scene, a player, a camera and a few short
scripts in its `scripts` folder. They are starting points, so change and
delete what you like. [Scripting](https://arealengine.com/docs/scripting.md) explains how they work.

![Small games: a jump and run, a shooter, a kart race, a flight, blocks, an adventure and a puzzle](https://arealengine.com/img/docs/games.webp "What the game types make, most of them in 3D here.")

![The same kinds of games in 2D: from the side with trees, hills and clouds behind, and from above with roads, paths, walls and snow](https://arealengine.com/img/docs/games-2d.webp "The game types in 2D. All pictures in them are taken from 3D models of the engine.")

### Hybrid

One world, and whoever plays decides how it looks: 3D, low poly, 2D, pixel art, colored
letters, or pictures that stand in the 3D world, painted or in pixel art. **L** changes the
look, **V** the camera, and the buttons at the top do both, also with a finger. There is first person, third person, from the side, from above and isometric. The flat
worlds have those from the side and from above.

![One small world in its looks side by side: 3D, low poly, 2D, pixel art and colored letters](https://arealengine.com/img/docs/hybrid.webp "One world in its looks, in the order in which the key L goes through them.")

[Play it in the browser](https://arealengine.com/play/hybrid/): the project `games/hybrid` adds music, a menu for
pauses and an end to it, and every coin turns the world into the next look.

The player always moves in the same 3D world, with the same collisions. The object **World** holds a group for
everything that is seen, and `hybrid` [switches the groups off and on](https://arealengine.com/docs/scripting.md#switch-objects-off-and-on),
together with the look of all images and the settings of the camera. To make a game of your own from it, take out
what you do not need: delete a group, its button in **Choices** and its line in the script. As 2D, the
project starts with the flat look, and as 3D with the camera that you choose under **Default camera**.

### What is around the game

Every game type has a place of its own, with its own light, sky and weather. All of it can
be changed, and nothing in it is special to a new project:

- In 3D, the island is [ground that can be shaped](https://arealengine.com/docs/terrain.md) from the folder `terrain`: press
  **T** and pull up a hill. Trees, bushes, rocks and ruins are made [from numbers](https://arealengine.com/docs/objects.md),
  and paths and roads follow [points that you move](https://arealengine.com/docs/landscape.md). What only decorates lies in **Scenery** in the
  hierarchy.
- In 2D, the ground is a [level of tiles](https://arealengine.com/docs/2d.md#levels-painted-with-tiles) that you paint on. Worlds
  seen from above use the tiles **island**, with grass, sand, paths, roads, water, snow and walls. Everything
  that stands on it is a picture from the folder `images`, made from one of the engine's 3D
  models. Each has bumps for [light](https://arealengine.com/docs/2d.md) and a version in pixel art, which
  `style.set("pixel art")` shows.
- The player in 2D has **Sprite Moves**, which picks the pictures by how the player moves, and
  **Sprite Foot**, so that players walk in front of a tree and behind it.

The figure and the crates of 3D projects are made [from numbers](https://arealengine.com/docs/objects.md), so they
need no files. Select **Figure** in the hierarchy to give it other clothes, hair and
colors. It has the animations Idle, Walk, Run, Jump, Cheer, Sit and Wave. Its
**AnimationStates** pick one by how fast the player moves, so no script has to. To use a
model of your own, put it into the `models` folder, right-click **Figure** and choose it with
**Replace with…** (see [Models](https://arealengine.com/docs/models.md)). Its animations need the same names, or
change the names in the states.

In the kart game, players first choose a car: a kart, a small car, a sports car, an
off-road car, a pickup or a van, in the color they like. Then they drive, drift with Space and jump over
a ramp. R brings them back to the start. C, or **Change car** on the screen,
brings the choice back. The cars are no models. The engine builds them from the
numbers of the component **Car** (see [Cars, airplanes and ships](https://arealengine.com/docs/landscape.md#cars-airplanes-and-ships)), and
**CarPhysics** makes them drive (see [Driving](https://arealengine.com/docs/landscape.md#driving)). The table at the top of
`scripts/garage.lua` has the size, speed, grip and extras of each. To use a model of your
own, put it inside **Player** in place of **Car** and delete **Garage**.

In the flying game, players take off, fly through the rings between the islands and land again.
W and S change the throttle, the arrows up and down move the nose, and A and D lean the plane into a turn. C
changes the plane while it stands: a trainer, a stunt plane, a biplane and a jet, all made by the
component **Airplane**. **PlanePhysics** makes them fly (see
[Flying](https://arealengine.com/docs/landscape.md#flying)). The table at the top of `scripts/hangar.lua` has the size, colors and speed of each.
In 2D the plane flies from left to right, and half a loop turns it around.

[![A white plane takes off from a runway by the sea and flies through a golden ring](https://arealengine.com/clips/docs/flying.webp "The flying preset: take off, and through the rings.")](https://arealengine.com/clips/docs/flying.mp4)

## Cameras

Each way of looking at the game is one script on the camera:

| Script | What it does |
| --- | --- |
| `first_person` | Looks out of the player. The mouse or the right stick turns it |
| `orbit` | Stays behind the player and turns around them. Comes closer instead of going through walls |
| `follow` | Keeps a fixed angle. Its **Offset** decides whether that is from the side, from above or from a corner |
| `chase`, `seat` | Behind a car, and out of it |
| `fly_camera`, `cockpit` | Behind a plane, and over its nose |
| `switch_view` | Changes between two of them with a key |
| `hybrid` | Changes between all of them, and how the world looks |
| `camera_2d` | Keeps the player in the picture of a 2D game. **Lowest** stops it from going further down |

![The same kind of game from different cameras: first person, free, from the side, isometric, from above and from a driver's seat](https://arealengine.com/img/docs/cameras.webp "Different ways of looking at a game.")

[![A player tries a van and a sports car in two colors, then drives around an island](https://arealengine.com/clips/docs/kart.webp "The kart preset: choose a car, then drive.")](https://arealengine.com/clips/docs/kart.mp4)

## Controls

All scripts ask `controls.lua` what the player wants, so keys, gamepads and
fingers are in one place:

```lua
local Controls = require("controls")

function Player:fixed_update()
	local want = Controls.move() -- x is right, y is up or forward
	self.entity.velocity = vec(want.x, 0, -want.y) * self.speed
end
```

With **Mobile** chosen, the scene has an object named **Touch** with a button for
every direction. `touch.lua` tells `controls.lua` which of them are held, using
`held` of a button (see [user interfaces](https://arealengine.com/docs/interface.md)). Any
number of fingers count at the same time. A finger that is dragged next to the
buttons turns the view (`Controls.look()`), and in games seen from above or from
the side a tap shoots or builds at that place. On a computer the buttons are
hidden until someone touches the screen, unless the project is only for phones.

![A game on a phone, with round buttons for the directions and for jumping](https://arealengine.com/img/docs/phone.webp "A project for phones comes with buttons for fingers.")

---

# Working with an assistant

A Real Engine is made to be used together with an assistant such as Claude.
The assistant works in the open editor: it makes a project, builds scenes,
changes materials, writes scripts, starts the game and plays it. You see every
step in the editor's window as it happens, and every step can be undone.

[![The editor while an assistant builds a camp: a fire, stones and bushes appear one after the other, and the light turns golden](https://arealengine.com/clips/docs/camp.webp "An assistant builds a camp in Coin rush. Each step shows up at once.")](https://arealengine.com/clips/docs/camp.mp4)

It does this through an MCP server, the program `real_mcp`, that comes with
the engine. The server has no logic of its own. It passes each call on to the
editor, where the [tools](https://arealengine.com/docs/assistant-tools.md) are.

## A new project

Projects made in the hub, or by the assistant itself, have everything set up.
Start your assistant in the project's folder and ask for what you want:

```prompt
Add a pond next to the house and put a few bushes around it.
```

The first time, the assistant asks whether it may use the server named
`real-engine` from the project. After that it opens the editor by itself if it
is not open yet.

To start from nothing, start the assistant in any folder that has the server
set up, for example the engine's own, and say what game you want. It makes the
project from one of the editor's presets and opens it.

## A project you already have

Open it in the editor and choose **Assistant → Set up for this project**. That
writes a few small files into the project:

| File | What it is for |
|---|---|
| `.mcp.json` | Tells the assistant where the server is |
| `.claude/skills/real-engine/SKILL.md` | Teaches it how to work in the editor |
| `AGENTS.md` | A short note about the project, for assistants that read it |
| `CLAUDE.md` | Points Claude to `AGENTS.md` |

![The Assistant menu of the editor is open and offers to set up the project](https://arealengine.com/img/docs/menu.webp "The Assistant menu.")

Your own `AGENTS.md`, `CLAUDE.md` and other servers in `.mcp.json` are never
changed. The skill is renewed when the engine brings a newer one, so choose
the menu entry again after updating the engine.

`.mcp.json` names the server's program with its full path on your computer.
Leave it out of a repository that others use, or let them set it up again.

## What you see

- New and changed objects appear at once, and get selected.
- The bar at the bottom shows what the assistant just did, in blue, next to a
  robot.
- When it plays the game, the game view comes to the front. Your mouse stays
  yours: the game does not catch it while the assistant plays.
- **Edit → Undo** takes back the assistant's steps like your own. Each call
  that changed the scene is one step.

![Coin rush in the editor with a campfire, stones and bushes that are selected in the list](https://arealengine.com/img/assistant.webp "After a request: the new objects are selected, and the bar at the bottom says what was done.")

While the assistant works, the editor draws at full speed, also when its
window is behind the one you type in. A few seconds after the last step it
goes back to saving power.

You can work in the editor at the same time. The assistant reads the scene
anew before it changes something, so it sees what you did.

## What it can do

- Make and open projects, scenes and saves.
- Add, change, copy and remove objects, many at once, with any component.
- Save an object as a prefab, unpack one into its parts, and make objects use
  another prefab or model, also all alike at once.
- Open a prefab and change its own file, so that all its copies follow, while
  the scene waits as it was. See [Editing a prefab](https://arealengine.com/docs/models.md#editing-a-prefab).
- Lay out the game's interface in pixels: where a part sticks to, how far from
  there and how large it is, and see where every part ends up on the screen.
- Read and change the settings of a particle effect one by one.
- See which animations a model has, and play one in the scene view.
- Change materials and make new ones, and set the sky, fog, shadows and look.
- Turn the scene view, and take pictures of the scene, the game and the whole
  editor to check its own work. If a tree stands in front of the camera, the
  editor says so and names a direction with a free view.
- Start and stop the game, hold keys, click its buttons, read what the
  interface shows and where objects are, and read the console.
- Export the game for Windows, as a folder that runs without the engine.

[The assistant's tools](https://arealengine.com/docs/assistant-tools.md) lists every tool.

Scripts, models, images and sounds are ordinary files. The assistant writes
them into the project's folder with its own means, and the editor notices.

## What it cannot do yet

- Use the right mouse button, the wheel or a gamepad in the game.
- Build the game for a browser. It can export it for Windows.

## Safety

The editor listens on your own computer only, on a port that changes with
every start. A program needs a key to use it, which is in a file in your
temporary folder that only programs running as you can read. Nothing is sent
anywhere.

The assistant can change and save scenes and materials of the open project,
and it can close the editor. It cannot leave a scene with unsaved changes
without saying whether to save or discard them, and a dialog that the editor
shows you stays yours to answer.

## Other assistants

Any program that speaks the Model Context Protocol over standard input and
output can start `real_mcp`:

```
real_mcp [--project <folder>] [--editor <program>]
```

Without `--project`, the folder it is started in is the project. Without
`--editor`, it starts the `real_editor` next to itself, or the program named
in the environment variable `REAL_EDITOR`. A game that opens the editor from
its own program, to bring its own components, names that program there.

## Adding tools

Tools are plain functions. All are listed in `TOOLS` in
`crates/real_editor/src/assistant/tools.rs`, where most of them are too. Those
for prefabs, the interface, particles and animations have files of their own
next to it. Write the function, add it to `TOOLS`, and run

```
cargo run -p real_editor -- --tools docs/assistant-tools.md
```

`real_mcp` asks the editor for its tools, so it needs no change, and an
assistant that is connected hears about new tools when the editor is opened
again.

---

# The assistant's tools

What an assistant can do in the open editor, through the `real-engine` MCP server. [Working with an assistant](https://arealengine.com/docs/assistant.md) says how to set it up.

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

Makes a new project from one of the editor's presets and opens it. The folder must be empty or not exist yet. The preset brings a scene, a player, a camera and scripts that can be played at once. It also writes the files an assistant needs: .mcp.json, the real-engine skill and AGENTS.md.

- `angle`: Where a camera that is not in the player's head looks from. The usual one if left out. One of: Free, Sidescroller, Top-down, Isometric.
- `camera`: 3D only. Both if left out: the player changes between them with V. One of: First person, Third person, Both.
- `default_camera`: Which one a game with both cameras starts with. The usual one of the game if left out. One of: First person, Third person.
- `folder`, needed: The full path of the new project's folder.
- `game`, needed: Empty has a camera, a light and falling boxes, and no scripts. One of: Empty, Jump and run, Shooter, Kart, Flying, Blocks, Adventure, Puzzle, Hybrid.
- `kind`, needed: One of: 2D, 3D.
- `name`: The name of the game. The folder's name if left out.
- `platforms`: Desktop if left out. Mobile adds buttons on the screen.
- `scripts`: What the scripts of the preset are made of. Lua if left out. Ask the user which language they know. C# makes a game for browsers about 3.5 MB larger. Nodes are for people who do not write code, so far only for Jump and run. One of: Lua, JavaScript, TypeScript, C#, Nodes.
- `unsaved`: What to do with unsaved changes of the open scene, and of a prefab that is open for editing. Needed only if there are some. One of: save, discard.

## project_settings

Shows the project's settings: name, the icon of the exported game (an image of the project, best square with 256 pixels or more), the scene the game starts with, pixel art, whether images on models are compressed on the graphics card (`compress_images`, a quarter of the memory) and which files are left out (`exact_images`, see image_exact), whether it is 2D, how many pictures a second the game draws at most (`most_frames`, and `most_frames_in_background` while another window is in front; 0 is no limit), whether the picture gets cheaper by itself where a computer cannot keep up (`auto_quality`), the fix for mouse jumps in browsers, whether a game in a phone's browser fills the screen from the first touch on (`full_screen_on_phones`), and the platforms. Changes them if `change` is given, and saves them. Pixel art applies when the project is opened again.

- `change`: Only the fields to change, for example (name: "Racer", platforms: [Desktop, Web]).

## image_exact

Keeps one image, or all images of a model, exactly as they are on the graphics card instead of compressed, or lets them be compressed again. On models, images are compressed: a quarter of the memory, with a loss that is hard to see. Use it if an image shows blocks or wrong colors, such as a chart or thin writing on a sign. Pixel art, sprites, the interface, images below 128 x 128 pixels and images whose sides cannot be divided by 4 are never compressed. Without a file it only says how much memory the images in the view take and which files are kept exact.

- `exact`: true if left out.
- `file`: An image or model of the project, for example images/sign.png.

## project_files

Lists the project's files that the engine uses: scenes, prefabs, materials, images, models, sounds, scripts, shaders and fonts. Also looks for files that were just written, so call it after adding files to the project folder.

- `kind`: One of: scene, prefab, material, image, model, sound, script, shader, font, sprite, ground, tilemap, tileset.

## project_export

Exports the project as a game that runs without the engine. For Windows: a program named after the game, its files in a pack, and the licenses. For the web: a page with everything it loads, to upload to a website. C# scripts bring .NET along, and exporting them needs the .NET SDK. Uses the project as it is saved, so call scene_save first. Answers with the files it wrote and with what to know before giving the game away.

- `folder`, needed: The folder to write the game into. It is created if needed.
- `target`: windows if left out. One of: windows, web.

## world_build

Builds a world from text with the program Via and puts it into the open scene as one prefab: ground with collisions and a painted picture, water, roads, houses, trees and named places. The text is TOML and lies in worlds/<name>.toml. Give `text` to write it, or leave it out to build the file as it is, which for a new name starts from an example. Building again renews the ground and where things stand, but keeps the materials and the prefabs of the kinds of things in worlds/<name>/, so put a better model into such a prefab once. If Via is not installed, ask the user to install it under File, Worlds: it is a download that only the user can start.

- `name`, needed: Letters, digits, _ and -.
- `text`: The whole world as TOML. See the worlds page of the documentation for its parts.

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
- `unsaved`: What to do with unsaved changes of the open scene, and of a prefab that is open for editing. Needed only if there are some. One of: save, discard.

## scene_new

Makes a new scene with a camera and a light, saves it and opens it.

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

Writes a thing or figure that is made from numbers (an object with a Prop or a Figure) as a .glb file into the project's models, with its simple shapes for the low-poly look beside it as name_low.glb. A lid or door is a part of its own in it, and a figure has its bones and movements. For people who want the file, for other programs or to change it by hand. A game does not need it: the numbers are smaller, and scripts can change them. The object stays as it is.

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

## melt_make

Lets objects with a mesh melt: hit by a weapon from melt_weapon, or by the script functions melt.heat and melt.blast, they glow, run down and get holes that one can see and fall through, and cool down to scorched glass. For rocks, walls, pillars, floors and closed models up to about 10 meters. Costs nothing until something is hot. For a new rock, use objects_create with the kind Meltable rock. For a landscape that is dug, use terrain_make.

- `cooling`: How quickly it gets cold again. 1 is usual.
- `detail`: How many cells the longest side has, 16 to 128. 64 if left out. For long walls more.
- `dripping`: How much of it runs down. 1 is usual, 0 for none.
- `glow`: How strong hot places shine. 1 is usual.
- `hardness`: 1 is rock. Less melts sooner.
- `inside`: The color where it broke open.
- `objects`, needed: Numbers or names.
- `solid`: false: what is solid keeps its first shape.
- `spreading`: How quickly heat goes through it. 1 is usual.

## melt_weapon

Puts a weapon that melts things into a hand: `heat_beam` heats rock until it runs, `laser` cuts thin and deep, `plasma` shoots bolts that blast craters, `thermite` shoots charges that stick and burn their way in. It brings its model, beam, sparks, smoke, light and sound. For turrets, use another object as `parent`, `aim` forward and on_click false, and let a script call melt.aim and melt.hold.

- `aim`: At the middle of the screen, at the mouse, or where the weapon points. view if left out. One of: view, mouse, forward.
- `color`: Of the beam or the bolts. That of its kind if left out.
- `kind`, needed: One of: heat_beam, laser, plasma, thermite.
- `name`
- `on_click`: false: only scripts fire it.
- `parent`: What holds it: a number or a name. The 3D camera if left out.
- `position`: Seen from its parent. A place at the lower right of the view if left out.
- `power`: How quickly things melt. 1 is usual.
- `range`: In meters. 80 if left out.
- `rotation`: Degrees around x, y and z. It shoots along its negative z axis.
- `scale`
- `size`: How large holes get. 1 is usual.
- `volume`: Of its sounds, 0 to 1.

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

Turns any 3D object into a sprite for a 2D game: an object of the scene with everything inside it, a prefab or a model. Or changes how a sprite is made. It then takes the pictures and answers with them: the smooth ones above, pixel art below. Writes images/<name>.png and <name>_normal.png for 2D lights, <name>_pixel.png and <name>_pixel_normal.png for pixel art, and sprites/<name>.prefab.ron with the animations set up. Put it into the scene with objects_create and that prefab. A new sprite of a model starts with its first animations, seen from the front: look at the pictures, then set `turn` so that it looks to the right. One of an object stands as it does in the scene. With `directions`, turn it until it looks down (to you) and set `tilt` to about 40: the animations are then named "run down", "run down right", "run right" and so on, and scripts choose one with `play_toward("run", x, y)`. Lights, cameras, sounds, scripts and physics are never in the pictures.

- `change`: Only the fields to change. All of them: (turn: 90.0 degrees, tilt: 0.0 for how far from above, height: 1.8 meters or 0 for its own, cut: 0.0 to 0.95 missing at the bottom, tint: (1.0, 1.0, 1.0), shade: 0.0 to 1.0 of painted light, show: Still | Turn(pictures: 8, pictures_per_second: 10.0) | Animations([(animation: "Run", name: "run", pictures: 8, from: 0.0, to: 1.0, speed: 1.0, looping: true)]) where prefabs also know the animations "Moving ahead" with rolling wheels and "Swaying" in the wind, directions: One | Four | Eight, looks: Both | Smooth | PixelArt, pixels_per_meter: 96, pixel_art: (pixels_per_meter: 16, colors: 28, outline: true, brightness: 0.0, palette: Automatic | Ready("PICO-8") | File("palettes/own.hex"), dither: Off | Checks | Pattern | Scattered, dithering: 0.0 to 1.0 how much, calm: true to take away single pixels), by_itself: true to make the images again whenever the object changes).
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

Changes a material, or makes a new one. Only the fields that are given change. Colors are linear, not sRGB. Built-in materials cannot be changed: make a copy with `from`. For a surface with code of its own, write a file such as shaders/glass.wgsl into the project (see the real-engine skill) and name it: (shader: Some("shaders/glass.wgsl"), values: {"fill": 0.5, "tint": (0.8, 0.1, 0.1, 1.0)}, images: {"dirt": "images/dirt.png"}). Values and images that are not named stay as they are, and the answer tells mistakes in the file. Give a material to an object with object_change and the component MeshRenderer, field material.

- `change`: As in a material file, for example (color: (0.8, 0.2, 0.1, 1.0), params: (0.4, 1.0, 0.0, 0.0)).
- `from`: For a new material: the material to copy, such as water, grass, "snow and ice", toon or one of the project's.
- `material`, needed: Such as materials/rock.material.ron, or just rock.

## environment_get

Shows the scene's sky, clouds and stars, light from the sky, fog, shadows, ambient occlusion, reflections and the look of the finished picture.

## environment_set

Changes the scene's sky, fog, shadows and look. Only the fields that are given change, also inside `look` and `skybox`. For a whole sky with its light, use sky_set.

- `change`, needed: As shown by environment_get, for example (fog_density: 0.01, look: (bloom: 0.4, saturation: 1.2)).

## sky_set

Gives the scene a ready-made sky with clouds, stars or northern lights, and the scene's sun the color, strength and height that belong to it. Adjust it with environment_set, field `skybox`, where a panorama image of the project can be set too.

- `sky`, needed: One of: Clear, Fair, Overcast, Storm, Golden hour, Sunset, Night, Aurora, Candy.

## view_look

Moves the camera of the scene view, which is the editor's own and not the game's. Looks at an object or a point, from a direction and a distance. Says when something stands in between, such as a tree in front of the camera, and from where the view is free.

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

---

# Scripts without code

A script can be made of nodes that you connect with the mouse. It does the same as
a script in [Lua](https://arealengine.com/docs/scripting.md), [JavaScript](https://arealengine.com/docs/javascript.md) or [C#](https://arealengine.com/docs/csharp.md), and
all of them can be used in one game.

![The editor with the tab Nodes, in which a new script moves the ball with the arrow keys](https://arealengine.com/img/docs/nodes.webp "A new script moves its object with the arrow keys.")

## A coin

Select an object that others can touch, press **Add script**, then **New script…**, and
choose **Nodes**. The tab **Nodes** opens. A new script moves its object with the arrow
keys, so for a coin press Ctrl+A and Delete first.

1. Click with the right mouse button where the first node shall be, type `touch` and
   press Enter. **When touched** is an event: this is where something begins.
2. Drag from the white arrow of the node into the empty space. The list shows what fits
   there. Type `play` and press Enter, and write `coin` into the field **Sound**.
3. Drag from the white arrow of **Play a sound** and choose **Remove an object**. Its
   field **Object** says *this object*, which is the coin.

[![The mouse makes a script of a few nodes: when touched, play a sound, remove an object](https://arealengine.com/clips/docs/nodes-by-mouse.webp "A coin that disappears with a sound.")](https://arealengine.com/clips/docs/nodes-by-mouse.mp4)

Press play, and the coin can be collected. The coin needs a collider that is a sensor, as
in the preset **Jump and run**. That preset can also be made of nodes from the start:
choose **Nodes** under **Scripts** when you make the project.

## White and colored wires

- **White wires** say what happens next. They begin at an event with a red title.
- **Colored wires** carry values, such as a number or a place. The color says what kind
  it is, and only what fits can be connected. A number also fits where a text is wanted.
- A socket without a wire has a field, in which you type the value. A socket for an object
  that is left empty means the object that the script is on.

| Color | Kind |
| --- | --- |
| Green | Number |
| Pink | Text |
| Orange | Yes or no |
| Yellow | A place, a direction or a size, with X, Y and Z |
| Blue | An object of the scene |
| Purple | A list |
| Gray | Anything |

## Finding a node

![The list of nodes with a field to search in, sorted by events, flow, logic, maths and more](https://arealengine.com/img/docs/nodes-list.webp "The list opens with the right mouse button, the space bar, or when a wire is let go.")

There is a node for every function that the other languages have, and some for what is
written with words there:

- **Events**: when it starts, every frame, when a key is pressed, when touched, when a
  button is clicked, again and again after some seconds, and more.
- **Flow**: if, repeat, for each in a list, only once, wait, one after the other, and
  **Change smoothly**, which leads something from one value to another in some seconds.
- **Logic**, **Maths**, **Places**, **Texts** and **Lists** work with values.
- **Finding a way** lets figures [walk around walls](https://arealengine.com/docs/walking.md): **Walk to** sends one off, and
  **When it arrives** goes on from there. **Tiles** changes the ground of a [2D level](https://arealengine.com/docs/2d.md).

What a node does is said below the list, and when the mouse is on its title.

## Variables and functions

Press the plus next to **Variables** for something that the script shall remember, such as
points. Drag its name into the graph to get or to change it. With **Show in the
inspector** each object can have a value of its own, like the speed of a new script.

A **function** is a part that is used in several places. It can take values and give one
back.

## While the game plays

[![While the game plays, wires light up and show their values](https://arealengine.com/clips/docs/nodes-live.webp "The player presses the right and the left arrow key.")](https://arealengine.com/clips/docs/nodes-live.mp4)

Open the tab while the game runs in the editor. What happens lights up, and each value
stands beside its socket. If several objects have the script, choose at the top which one
you see. Changes count at once, and the variables keep their values.

If something goes wrong, only that script stops. The node gets a red border, and below it
stands what is wrong. The console says it too, with a button that leads to the node. A loop
that never ends is stopped as well.

## Talking to other scripts

**Variable of another** and **Set variable of another** reach what a script made of
nodes on another object remembers. If several scripts there have a variable with the same name,
write the name of the script in front of it: `follow.active` is the variable `active` of
`follow.nodes.ron`.

**Send a message** calls a part of the scripts on another object, whatever they are written
in. The node **When told** with the same message hears it:

```lua
-- A coin in Lua tells a player made of nodes.
function Coin:on_touch(other)
	other:send("got_coin", 5)
end
```

**When told** with the message `got_coin` gives the 5 as **First**. The other way round, a
node that sends `open` calls `function Door:open()` in a Lua script.

## Let an AI write it

A script of nodes can also be written as Markdown: headings, bullets and simple formulas.
Any AI can write that, and you get nodes that you can go on with by mouse.

![A script as Markdown beside the nodes that were made of it](https://arealengine.com/img/docs/nodes-markdown.webp "The Markdown on the right became the nodes on the left.")

1. Open a script, press **As text** and choose **Markdown**. A new, empty script has the
   button **Let an AI write it** for this.
2. Press **Copy for an AI**. That copies how such a script is written, with all nodes there are,
   and with your script if it has one already.
3. Paste it into the AI of your choice, and say what the script should do.
4. Paste its answer into the editor and press **Make nodes**.

If the AI made something up, the lines that are wrong are listed below the text. Click one
to get there, or give the list back to the AI. Undo brings the old nodes back.

An [assistant](https://arealengine.com/docs/assistant.md) that is connected to the editor needs none of these steps: tell
it what you want, and the nodes appear.

This is what it looks like:

```markdown
# Door

## Variables
- needed: number = 3, shown
- coins: number = 0
- closed: place = [0, 0, 0]

## Opens once enough coins are found
- on message(message: "coin found")
  - coins += 1
  - if coins == needed
    - closed = this.position
    - audio.play(sound: "door")
    - glide(seconds: 1.5)
      - this.position = closed + [0, 3 * part, 0]
  - else
    - print(value: "Still missing: " + (needed - coins))
```

- A heading is the title of a frame. `## Variables` and `## Functions` list what the script
  has.
- A bullet at the margin says when something begins. The bullets inside of it happen one
  after the other, and what stands inside an `if` or a loop happens there.
- `name = value` changes a variable, or gives a name to a result that is needed later.
- The nodes are put in order anew, so their places are not kept. A frame without an event in
  it is not in the Markdown.

## Read it as code

![The same coin as nodes and as Lua next to each other](https://arealengine.com/img/docs/nodes-text.webp "The coin in Lua.")

**As text** shows the script in Lua or JavaScript, which is a good way to learn a language.
The disk saves it as a script of its own, if you want to go on in that language. There is no
way back from Lua or JavaScript to nodes, but there is one from Markdown.

## Keys and mouse

| Do | With |
| --- | --- |
| List of nodes | Right mouse button, or the space bar |
| Move the view | Drag with the middle or right mouse button |
| Closer and farther | Mouse wheel |
| Select several | Drag a frame around them, or click with Shift |
| Cut a wire | Click it with Alt, or select it and press Delete |
| Copy, cut, paste, duplicate | Ctrl+C, Ctrl+X, Ctrl+V, Ctrl+D |
| Undo and redo | Ctrl+Z, Ctrl+Y |
| Put in order | T |
| Show everything, or what is selected | F |
| A titled frame around the selected nodes | C |
| Move the selected nodes | Arrow keys |

## Good to know

- The script is a text file that ends in `.nodes.ron`, so git shows what changed.
- Games with nodes run on computers, phones and in browsers, like those in Lua.
- They are fast: a script of 500 nodes needs about 0.02 milliseconds per frame, and small
  scripts take less time than the same in Lua.
- An [assistant](https://arealengine.com/docs/assistant.md) can make and change them too, while you watch.

---

# Scripting

Scripts are written in Lua 5.4, in [JavaScript or TypeScript](https://arealengine.com/docs/javascript.md), or
in [C#](https://arealengine.com/docs/csharp.md). This page is about Lua. Scripts can also be made
[without code](https://arealengine.com/docs/visual-scripting.md), by connecting nodes.
Scripts are files in the project that end in `.lua`. All functions are listed in [script functions](https://arealengine.com/docs/script-api.md), and
`games/coin_rush` is a complete small game with levels, menus and saved
progress.

## A first script

Select an object in the editor, press **Add script**, then **New script…**.
The file opens in the program your computer uses for `.lua` files.

![The editor with a selected object whose script shows its values in the inspector](https://arealengine.com/img/docs/script.webp "A script on an object. The values at its top are fields in the inspector.")

```lua
local Player = {
	speed = 5, -- can be changed in the inspector
}

-- Once, before the first update.
function Player:start()
	self.home = self.entity.position
end

-- Every frame. `dt` is the time since the last one, in seconds.
function Player:update(dt)
	local entity = self.entity
	entity.position = entity.position + input.direction() * self.speed * dt
end

return Player
```

- `self` belongs to one object. Keep your own values in it.
- `self.entity` is the object in the scene.
- Numbers, text, true/false and `vec(x, y, z)` in the table at the top appear in
  the inspector. Names that start with `_` do not.
- Saving the file changes the running game at once. Objects keep their values.

## When functions are called

| Function | When |
| --- | --- |
| `start()` | Once, before the first update |
| `update(dt)` | Every frame |
| `fixed_update(dt)` | 60 times a second, before each physics step. Move physics objects here |
| `on_touch(other)` | Something started touching this object, or entered its sensor |
| `on_leave(other)` | It stopped touching |
| `on_arrive()` | It came to the goal of [`walk_to`](https://arealengine.com/docs/walking.md), or to what its NavAgent follows |
| `on_click(button)` | A button of the interface was pressed: this object, or one inside of it |
| `on_animation_end(name)` | An animation that does not repeat is over, here or on something that belongs to this object |
| `on_change(bar, value)` | The player moved a slider, in the same way |
| `on_toggle(part, on)` | The player turned a switch, a checkbox or a tab on or off |
| `on_choose(part, index, text)` | The player chose another option of a choice, counted from 0 |
| `on_type(field, text)` | The player changed what is written in a text field |
| `on_submit(field, text)` | The player ended writing with Enter |
| `on_close(window)` | A window of the interface was closed |

## Platforms that move

Give the platform a **Rigid Body** of the kind Kinematic and set its `position` or its
`velocity` in `fixed_update`:

```lua
function Lift:fixed_update(dt)
	self.clock = (self.clock or 0) + dt
	self.entity.position = self.home + vec(0, math.sin(self.clock) * 2, 0)
end
```

Characters and things on it go along, in 2D and 3D, also when an animation or another
object moves it. A character on it also turns with it. Its `velocity` does not contain the
speed of the platform, and a jump keeps that speed. Nothing has to be done for it in
the script of the player.

- `teleport` puts the platform somewhere else at once, and leaves behind what is on it. So
  does a new `position` that is far away, more than half a meter off in one step.
- Things stay on it by friction. If it starts or turns too fast, they slide, and balls roll.
- If an animation moves only a part of a model, do not give the model a Rigid Body. A
  **Mesh Collider** alone is enough.

## Vectors

`vec(1, 2, 3)` has `x`, `y` and `z`. Vectors can be added, subtracted, and
multiplied or divided by a number. They have `length()`, `normalized()`,
`dot(other)`, `cross(other)`, `distance(other)`, `lerp(other, part)`,
`limited(longest)` and `copy()`.

Reading `entity.position` gives a copy, so change it as a whole:

```lua
local place = entity.position
place.y = 0
entity.position = place
```

In 2D, `z` decides what is drawn in front.

## Waiting

```lua
self:after(2, function() self.entity:destroy() end)
local blinking = self:every(0.5, function() print("blink") end)
self:cancel(blinking)

self:task(function()
	print("three")
	wait(1)
	print("two")
end)
```

To change something smoothly, use `tween`. It calls the function every frame with
a number that goes from 0 to 1:

```lua
local from, to = self.entity.position, vec(0, 5, 0)
self:tween(0.5, function(part)
	self.entity.position = from:lerp(to, part)
end, { ease = "bounce", done = function() print("there") end })
```

`ease` can be `"smooth"` (the usual one), `"linear"`, `"in"`, `"out"`, `"back"`
(goes a little too far) or `"bounce"`.

[![Balls move from side to side at the same time, each with another easing, with the name of it next to the ball](https://arealengine.com/clips/docs/easing.webp "The kinds of `ease`, started at the same moment.")](https://arealengine.com/clips/docs/easing.mp4)

## Loading

Before a game starts, it loads the images and models of its first scene. The
others follow while it runs, so a large game starts as fast as a small one. They
can be used from the start, but they are not shown until they are there. If only
the low-poly version of a model is there, it stands in for the full one.

`scene.load` waits: this scene goes on until the other one is loaded, and then
changes without a stop. To make that wait short, or to show it, tell the engine
early where the player will go:

```lua
function Door:start()
	loading.start("cave")
end

function Door:update()
	print(math.floor(loading.progress("cave") * 100) .. " %")
end

function Door:on_touch(other)
	scene.load("cave")
end
```

The same works for a prefab, a model or an image, such as a large enemy that
comes later: `loading.is_ready` says whether it would show right away. The engine finds out what a scene needs from the names in its file
and in its prefabs, materials and scripts. A name that a script puts together
from parts is not found: call `loading.start` for it.

## Animations

[Animation](https://arealengine.com/docs/animation.md) explains how characters and sprites move.

## Saving

`save.write` keeps a value for the next time the game is played, and `save.read`
gives it back, or nil when there is none:

```lua
function Score:start()
	self.best = save.read("best") or 0
end

function Score:finish(points)
	if points > self.best then
		save.write("best", points)
	end
end
```

A value is a number, text, true or false, a vector, or a table of those, so one
table can hold a whole saved game. Objects cannot be saved: keep their names or
positions. `save.write("best", nil)` forgets a value.

On Windows, the values are files in `%APPDATA%\<name of the game>\saves`. In a
browser, the browser keeps them for the website. A game that is tried out in the
editor has its own in `.editor/saves` of the project. Delete that folder to start
fresh.

## Sounds and music

Sound files lie in the folder `sounds` of the project, as wav, ogg, mp3 or flac.
`audio.play("coin")` plays one once. Music runs in a loop until other music takes
its place:

```lua
function Game:start()
	audio.music("music", { fade = 2 })
end
```

Long files are unpacked bit by bit while they play, in browsers too, so a song
takes little memory. Ogg is the best choice for music: a minute has about half a
megabyte. A browser stays silent until the player clicks or presses a key, and the
engine pauses the music while its tab is hidden.

Give players a slider for each kind of sound, and keep what they chose:

```lua
audio.set_volume("music", 0.5)
save.write("music", 0.5)
```

No song yet? The [Beat Maker](https://urage.net/tools/audio/beat-maker/) by URage
makes one in the browser. Save it as a wav file and put it into `sounds`. The songs
of our own games come from it, too.

## Several scripts

```lua
other:script("health").points       -- a value of another object's script
other:script("health"):hurt(5)      -- calls one of its functions
other:send("hurt", 5)               -- calls it in all scripts that have it
local Game = require("game")        -- shares scripts/game.lua between scripts
```

## Text, buttons and bars

[User interfaces](https://arealengine.com/docs/interface.md) explains how to make them.

```lua
function Menu:on_click(button)
	if button.name == "Play" then
		self.entity.visible = false
	end
end

find("Score").text = "Score: " .. score
find("Health").value = 0.5 -- half full
if input.mouse_pressed("left") and not ui.hovered() then shoot() end
```

## Switch objects off and on

An object that is switched off is not in the game, with everything inside of it: it is neither
seen, heard nor touched, its scripts rest, and `find` does not find it.

```lua
local door = find("House").children[2]
door.active = not door.active
```

In the editor, click the eye next to an object's name in the hierarchy, or at the top of the inspector.
The game then starts without it. The editor does not show it either, and its name is pale. Group
things that belong together inside an empty object, and one line changes a whole
world: the game type [Hybrid](https://arealengine.com/docs/projects.md#hybrid) works like this. Objects that are switched off are still
among the `children` of their parent, so that is how a script finds them.

## Any component

Everything in the inspector can be read and changed by its name in the scene
file:

```lua
self.entity:set("PointLight", { intensity = 5 })
print(self.entity:get("PointLight").intensity)
spawn({ name = "Box", MeshRenderer = {}, Collider = {}, RigidBody = {} }, vec(0, 5, 0))
```

## Mistakes

A mistake is shown in the console with the file and line. That script then rests
on that object until the file is fixed, and everything else goes on. Endless
loops are stopped. Scripts cannot reach files or programs on the computer.

![The console names the script, the line and what went wrong](https://arealengine.com/img/docs/mistake.webp "A mistake in the console, with its file and line.")

## Adding functions from Rust

```rust
app.world.resource_mut::<ScriptApi>().function(
    "game.add_score",
    "points",
    "Adds to the score",
    |world, args| {
        world.resource_mut::<Score>().0 += args.number(0)?;
        Ok(())
    },
);
```

[Games in Rust](https://arealengine.com/docs/rust.md#functions-for-scripts) shows where this code goes.

---

# Scripting in JavaScript and TypeScript

JavaScript scripts do what [Lua scripts](https://arealengine.com/docs/scripting.md) do, and all languages can
be used in one game. `games/coin_rush_javascript` is a small game to look at: the
first level of Coin rush, with a simple menu.

They run on computers and in browsers. In a browser, the browser itself runs them. On a computer,
a small JavaScript engine inside the program does. There is nothing to install.

## A new game in JavaScript or TypeScript

Choose one of them under **Scripts** when you [make a project](https://arealengine.com/docs/projects.md#in-which-language).
Every game type comes with short scripts to read and change.

## A first script

Select an object in the editor, press **Add script**, then **New script…**, and
choose **JavaScript** or **TypeScript**.

![The window for a new script, with a name and the choice between Lua, JavaScript, TypeScript, C# and nodes](https://arealengine.com/img/docs/new-javascript.webp "A new script in JavaScript.")

```js
export default class Player extends Script {
	speed = 5; // can be changed in the inspector

	// Once, before the first update.
	start() {
		this.home = this.entity.position;
	}

	// Every frame. `dt` is the time since the last one, in seconds.
	update(dt) {
		const { entity } = this;
		entity.position = entity.position.plus(input.direction().times(this.speed * dt));
	}
}
```

- `this` belongs to one object. Keep your own values in it.
- `this.entity` is the object in the scene. It is there from `start` on, not yet
  in the fields at the top and in a constructor.
- Fields with a number, text, true/false or `vec(x, y, z)` appear in the
  inspector. Names that start with `_` or `#` do not.
- Everything of the engine is there without importing it.

## Names

All [script functions](https://arealengine.com/docs/script-api.md) exist, in the way names are written in
JavaScript:

| Lua | JavaScript |
| --- | --- |
| `input.key_pressed("space")` | `input.keyPressed("space")` |
| `entity:look_at(place)` | `entity.lookAt(place)` |
| `entity:script("health"):hurt(5)` | `other.script("health").hurt(5)`, or with its class: `other.script(Health)` |
| `entity:send("on_hit", 5)` | `other.send("onHit", 5)` |
| `entity:get("PointLight").intensity` | `entity.get("PointLight").intensity` |
| `spawn({ name = "Box" }, vec(0, 5, 0))` | `spawn({ name: "Box" }, vec(0, 5, 0))` |
| `nil` | `null` |

Settings of a function keep the names that the list shows, such as
`{ volume: 0.5 }`. So do the fields of components.

Functions that a script can have: `start`, `update`, `fixedUpdate`, `onTouch`,
`onLeave`, `onArrive`, `onClick`, `onChange`, `onToggle`, `onChoose`, `onType`, `onSubmit`,
`onClose` and `onAnimationEnd`. They are called
[when the ones in Lua are](https://arealengine.com/docs/scripting.md#when-functions-are-called).

`send` also reaches scripts in other languages, and the other way round. They
are told a moment later, at the latest in the next frame. `script(…)` only finds
JavaScript and TypeScript.

## Vectors

JavaScript cannot add vectors with `+`, so they have functions for it. Each
returns a new vector.

```js
const way = target.position.minus(this.entity.position);
this.entity.position = this.entity.position.plus(way.normalized().times(speed * dt));
```

`plus`, `minus`, `times` and `dividedBy` (with a number or a vector), `negated`,
`equals`, `length`, `normalized`, `dot`, `cross`, `distance`, `lerp`, `limited`
and `copy`. `a === b` only asks if both are the same vector in memory, so use
`a.equals(b)`.

Reading `entity.position` gives a copy, so change it as a whole:

```js
const place = this.entity.position;
place.y = 0;
this.entity.position = place;
```

## Waiting

```js
this.after(2, () => this.entity.destroy());
const blinking = this.every(0.5, () => print("blink"));
this.cancel(blinking);

this.task(function* () {
	print("three");
	yield 1; // seconds
	print("two");
	yield; // until the next frame
	this.entity.visible = false;
});

const from = this.entity.position;
this.tween(0.5, (part) => {
	this.entity.position = from.lerp(vec(0, 5, 0), part);
}, { ease: "bounce", done: () => print("there") });
```

`async`, `await`, promises and `setTimeout` cannot be used with the engine,
because it only listens while it runs a script. Use the functions above. (Pages for
[three.js](https://arealengine.com/docs/threejs.md) can wait with them.)

## Several files

```js
// scripts/game.js
export const game = { score: 0 };
export function addPoints(points) {
	game.score += points;
}

// scripts/coin.js
import { addPoints, game } from "./game.js";
```

- A file is looked for next to the one that imports it (`"./game.js"`), or in
  the project and its `scripts` folder (`"game"`).
- All scripts share one copy of each file. So a value that changes belongs into
  an object, as above. Importing a `let` by its name is an error.
- `import … from "three"` is built in: [games written for three.js](https://arealengine.com/docs/threejs.md)
  run in the engine.
- `import()` with brackets and other packages from npm do not work. A library that is
  one file with `export` and needs nothing from a browser or Node can be copied
  into the project.

## Saving

`save.write` keeps a value for the next time the game is played. `save.read`
gives it back, or `null` when there is none:

```js
const best = save.read("best") ?? 0;
if (points > best) save.write("best", points);
```

[Scripting](https://arealengine.com/docs/scripting.md#saving) says what can be saved, and where it goes.

## TypeScript

Files that end in `.ts` can be mixed with `.js`. Nothing has to be built: the
engine takes the types out when it loads the file, and does not check them. Your
code editor does that.

```ts
import type { Weapon } from "./weapons.ts";

export default class Enemy extends Script {
	health: number = 3;
	private weapon?: Weapon;

	onTouch(other: Entity): void {
		other.send("hurt", 1);
	}
}
```

What needs more than taking types out does not work, and the console says so:

| Instead of | Write |
| --- | --- |
| `enum Color { Red }` | `const Color = { Red: "red" } as const` |
| `constructor(private speed: number)` | A field, and set it in the constructor |
| `<Weapon>thing` | `thing as Weapon` |
| `namespace Tools { … }` | A file of its own |
| `import { Weapon }` for a type | `import type { Weapon }` or `import { type Weapon }` |

Decorators do not work either.

## Changing scripts while the game runs

Save the file, and the running game goes on with the new version at once.

- Objects keep their values, except `#private` ones, which start again. Names
  that start with `_` are kept and are not shown in the inspector either.
- Fields that nobody changed get the value of the new version.
- `after`, `every`, `task` and `tween` go on, with the functions of the old
  version until they are started again.
- Files that import the changed one are loaded again too. Values in
  such files outside of classes start again.
- If there is a mistake, the old version goes on.

## Mistakes

They are shown in the console with file and line. A script that fails rests on
that object until it is changed; everything else goes on. A wrong name of the
engine is a mistake as well, not `undefined`.

- On a computer, endless loops are stopped, and scripts cannot reach files or
  programs.
- **In a browser, an endless loop freezes the page**, and scripts can do
  whatever a page can. Only put projects on your website that you trust.
- A page with a `Content-Security-Policy` has to allow `'unsafe-eval'`, or the
  browser does not run scripts of a game.

## Code editors

The editor writes `.editor/real-engine.d.ts` into projects with JavaScript or
TypeScript, and `tsconfig.json` if there is none. Open the project's folder in
VS Code or another code editor, and it suggests the engine's functions and
explains them. The engine itself uses neither file. For mistakes in types to be
shown in `.js` files too, write `// @ts-check` at the top.

---

# Games written for three.js

Scripts written for [three.js](https://threejs.org) run in the engine. Their
meshes, lights and cameras become objects of the engine, which draws them on
computers, on phones and in browsers. There is no web page around it, and
nothing to install.

![A figure in a red sweater on a floating island with trees, flowers and gold coins](https://arealengine.com/img/docs/sky-garden.webp "Sky garden, a small game written for three.js.")

`games/three_js` is the game in the picture. `cargo run -p real_demos --example
sky_garden` plays it.

## A first page

Make a JavaScript file in `scripts`, and put it on any object of the scene, such
as an empty one named "Page":

```js
import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";

const scene = new THREE.Scene();
scene.background = new THREE.Color("skyblue");
const camera = new THREE.PerspectiveCamera(60, window.innerWidth / window.innerHeight, 0.1, 100);
camera.position.set(3, 2, 4);

const renderer = new THREE.WebGLRenderer({ antialias: true });
renderer.setSize(window.innerWidth, window.innerHeight);
document.body.appendChild(renderer.domElement);
const controls = new OrbitControls(camera, renderer.domElement);

const cube = new THREE.Mesh(
	new THREE.BoxGeometry(),
	new THREE.MeshStandardMaterial({ color: "tomato" }),
);
const sun = new THREE.DirectionalLight(0xffffff, 3);
sun.position.set(2, 4, 3);
scene.add(cube, sun, new THREE.AmbientLight(0xffffff, 0.5));

renderer.setAnimationLoop((time) => {
	cube.rotation.y = time / 1000;
	controls.update();
	renderer.render(scene, camera);
});
```

A file that imports `three` and has no `export default` is a page like this. It
runs once from top to bottom when its object appears. When the object is gone, so is
everything the page made. When you save the file while the game runs, the page
begins anew.

A file with `export default class … extends Script` stays a
[usual script](https://arealengine.com/docs/javascript.md), and can import `three` as well, for example for
its vectors.

## What works

- **Scenes**: groups, meshes, `InstancedMesh`, lines, points, sprites, LOD,
  fog, and as the background a color, an image, an image of a whole sky or six
  images (`CubeTexture`)
- **Shapes**: all ready-made ones, extruded and turned ones, tubes, and your own
  `BufferGeometry`
- **Materials**: Basic, Lambert, Phong, Standard, Physical, Toon and Normal, with
  images, vertex colors and wireframes
- **Images**: files of the project, `DataTexture`, `CanvasTexture`, and textures
  that are moved, repeated and turned
- **Canvases**: everything of a 2D context, such as text, lines, pictures, shadows,
  clips, filters and all ways to mix colors
- **Pictures drawn into textures** with `WebGLRenderTarget`, for screens, mirrors
  and portals, and more cameras on top of the first one (`autoClear = false`)
- **Order**: `renderOrder` and `depthTest: false`
- **Light**: ambient, hemisphere, directional, point and spot lights, and shadows
- **Movement**: `AnimationMixer`, clips, characters with bones, and curves
- **Clicks and touches**: `Raycaster`, and events for mouse, fingers and keys
- **Add-ons**: `GLTFLoader`, `SkeletonUtils`, `BufferGeometryUtils`,
  `RoundedBoxGeometry`, `RoomEnvironment`, `Sky`, `Octree`, `Capsule`, the
  controls Orbit, Map, Fly, FirstPerson, PointerLock and Drag, and
  `EffectComposer` with `UnrealBloomPass`

Files are looked for in the project: `loader.load("models/hero.glb")` is
`models/hero.glb` in its folder.

## Text in canvases

Canvases first look for a font among the files of the project, by its name: a file
"Bangers-Regular.ttf" is `"32px Bangers"`. Then they take a font of the computer.
**Browsers do not lend their fonts** to the engine, so there everything else is
written in the engine's own font. Put every font you want into the project.

Emojis have no colors.

## Pictures drawn into textures

```js
const target = new THREE.WebGLRenderTarget(512, 256, { samples: 4 });
screen.material.map = target.texture;

renderer.setRenderTarget(target);
renderer.render(scene, cameraOnTheWall);
renderer.setRenderTarget(null);
renderer.render(scene, camera);
```

What is hidden or on another layer when `render` is called is not in that picture.
Things can only be in one place, though: if you move one between two calls, both
show where it was last. A picture drawn a single time waits until everything
in it is loaded. Pages cannot read its pixels or a `depthTexture`.

## Your own shaders

Shaders in GLSL work: whole ones in a `ShaderMaterial`, and changes to the usual
materials with `onBeforeCompile`. The engine translates them.

```js
const time = { value: 0 };
const material = new THREE.MeshStandardMaterial({ color: "teal" });
material.onBeforeCompile = (shader) => {
	shader.uniforms.time = time;
	shader.vertexShader = shader.vertexShader
		.replace("#include <common>", "#include <common>\nuniform float time;")
		.replace("#include <begin_vertex>", `#include <begin_vertex>
			transformed.y += sin(time + position.x * 4.0) * 0.1;`);
};
```

A changed material keeps the light, shadows, fog and mirror images of the engine. As
usual with three.js, its shadow stays that of the shape itself. Give the object any
`customDepthMaterial`, and its shadow follows what the shader moves and cuts away; with
`alphaTest` or `clippingPlanes` it always does. The pieces have the names that
they have in three.js, such as `begin_vertex`, `map_fragment` or `opaque_fragment`, but
most of those that calculate light are empty, because the engine does that.

If a shader cannot be translated, the thing looks plain, and the console says why and
names the line. These are missing:

- Numbers that differ for each copy of an `InstancedMesh`, besides its place and color
- Images that `vertexShader` reads, or more of them than a material has room for
- The lists of lights, such as `directionalLights`
- Shaders for `Points` and lines
- `switch`, and images handed to functions

## Split screens and small pictures

`setViewport`, `setScissor` and `setScissorTest` work, for two players on one
screen or a map in a corner:

```js
renderer.setScissorTest(true);
players.forEach(({ camera }, i) => {
	const half = innerWidth / 2;
	renderer.setViewport(i * half, 0, half, innerHeight);
	renderer.setScissor(i * half, 0, half, innerHeight);
	renderer.render(scene, camera);
});
```

Each part is a picture of its own, so bloom and other effects of the whole screen
do not reach into it. As in three.js, a `WebGLRenderer` counts from the bottom and a
`WebGPURenderer` from the top.

## Cut things open

`clippingPlanes` of a material or of the renderer cut things, such as a drink at its
level. Up to four count for one material, each cuts by itself, and shadows are cut too.
A camera whose near plane was laid on a slanted plane, as for portals, works as well.

## What is different

The editor's console says so when a page uses something that has no effect here.

- **Text of a page** is not shown, so HTML and CSS have nothing to appear on.
  Make menus and scores with the [interface of the engine](https://arealengine.com/docs/interface.md).
- **Your own shaders** run with a few limits, see [above](#your-own-shaders).
- **One sun.** Only one `DirectionalLight` has a direction and casts shadows.
  Lamps give light without shadows, up to 256 in one picture.
- **Models** are glTF files, as `.glb` or `.gltf`.
- **Effects** besides bloom are missing. So are `CubeCamera`, `clipIntersection` and stencils.
- **Loops over every pixel** or millions of numbers take much longer on computers
  and phones than in a browser, because scripts are not compiled there. Paint
  such images once and load them. A page may take up to a minute to begin.
- **Things from npm** do not work, except single files that need only `three`.
- `fetch` and other ways into the internet do not exist.
- Colors are a little different where light is very bright.

## Together with the engine

A page can use all [functions of the engine](https://arealengine.com/docs/script-api.md) as well: sounds,
particles, saving, the interface and other objects of the scene.

```js
const score = find("Score"); // an object with a UiText

function collect(coin) {
	scene.remove(coin);
	score.text = "1";
	audio.play("coin");
	particles.play("glitter", vec(coin.position.x, coin.position.y, coin.position.z));
}
```

They work at the beginning of the page, in events, in timers and in every frame. They
do not work **after an `await`** and in a `.then(…)`, because the engine does not
listen there. Get objects before the first `await`, or do it in the next frame:

```js
const model = await new GLTFLoader().loadAsync("models/hero.glb");
scene.add(model.scene); // three.js always works
setTimeout(() => audio.play("coin")); // the engine, a moment later
```

What the page makes is not a part of the scene file. It is not in the editor's
list of objects, and it has no colliders of the engine. Walk on it with `Octree`
and `Capsule`, as `games/three_js/scripts/garden.js` does, or give the scene
colliders of its own.

## Speed

Every mesh is one object, as in three.js. A few thousand are fine. For grass,
stones and trees use `InstancedMesh`, or join them with `mergeGeometries`. Share
materials and shapes between meshes, which the engine then draws together.

On a computer, a small JavaScript engine without a compiler of its own runs the
scripts. Long calculations in every frame take longer there than in a browser.

---

# Scripting in C#

C# scripts do what [Lua scripts](https://arealengine.com/docs/scripting.md) do, and all languages can be
used in one game. `games/coin_rush_csharp` is a small game to look at: the first
level of Coin rush, with a simple menu.

Scripts that were written for Unity mostly work as they are:
[Scripts from Unity](https://arealengine.com/docs/unity.md) says what is different.

C# runs on Windows and [in browsers](#in-browsers), also on phones. Linux and macOS are not
tested yet.

## What you need

The .NET SDK 10 or newer from <https://dotnet.microsoft.com/download>. Start the
editor again after installing it. Nothing else is downloaded.

## In browsers

[Export](https://arealengine.com/docs/projects.md#for-browsers) the game for browsers as any other. Players need nothing
but the browser, because a small .NET comes with the game. Only you need the .NET SDK.

- The game is about 3.5 MB larger to download than one without C#, if the website compresses
  files as most do. Games in Lua or [JavaScript](https://arealengine.com/docs/javascript.md) do not have that.
- It starts a little later, by less than a second on a fast computer.
- What C# scripts ask the engine for has to be copied from one memory to the other. That is
  quick enough for hundreds of objects that move in every frame. If a phone has too much
  to do, look up less in each `Update`, and keep what `Find` returned.
- A browser has no threads and no files of the computer. Keep things with `Save`
  instead, and use `After` for what comes later.

## A new game in C#

Choose **C#** under **Scripts** when you [make a project](https://arealengine.com/docs/projects.md#in-which-language). Every
game type comes with short C# scripts to read and change.

## A first script

Select an object in the editor, press **Add script**, then **New script…**, and
choose **C#**.

![The window for a new script, with a name and the choice between Lua, JavaScript, TypeScript, C# and nodes](https://arealengine.com/img/docs/new-csharp.webp "A new script in C#.")

```csharp
public class Player : Script
{
    public float speed = 5; // can be changed in the inspector
    Vector home;

    // Once, before the first update.
    public override void Start() => home = Entity.Position;

    // Every frame. `dt` is the time since the last one, in seconds.
    public override void Update(float dt)
    {
        Entity.Position += Input.Direction() * speed * dt;
    }
}
```

- The class has the name of its file: `scripts/BigEnemy.cs` needs a class
  `BigEnemy`. Other files can hold whatever the scripts share.
- `Entity` is the object in the scene.
- Public fields with a number, text, true/false or a `Vector` appear in the
  inspector.
- An object's place is set as a whole, or changed with `+=`.
  `Entity.Position.X = 5` is a mistake that the compiler finds.
- A class of your own named like one of the engine's, such as `Camera`, hides
  that one. The engine's is then still there as `RealEngine.Camera`.

## Names

All [script functions](https://arealengine.com/docs/script-api.md) exist with C# names:

| Lua | C# |
| --- | --- |
| `input.key_pressed("space")` | `Input.KeyPressed("space")` |
| `audio.play("coin", { volume = 0.5 })` | `Audio.Play("coin", volume: 0.5f)` |
| `find("Player")`, `spawn(…)`, `quit()` | `Find("Player")`, `Spawn(…)`, `Quit()` |
| `entity:look_at(place)` | `Entity.LookAt(place)` |
| `entity:script("health")` | `other.Script<Health>()` |
| `entity:send("hurt", 5)` | `other.Send("Hurt", 5)` |
| `entity:get("PointLight").intensity` | `Entity.GetComponent("PointLight")["intensity"].Number` |
| `entity:set("PointLight", { intensity = 5 })` | `Entity.SetComponent("PointLight", new { intensity = 5 })` |
| `print(…)` | `Print(…)` or `Console.WriteLine(…)` |

Functions that a script can have: `Start`, `Update`, `FixedUpdate`, `OnTouch`,
`OnLeave`, `OnArrive`, `OnClick`, `OnChange`, `OnToggle`, `OnChoose`, `OnType`, `OnSubmit`,
`OnClose`, `OnAnimationEnd` and `Reloaded`.

`Send` also reaches scripts in other languages, and the other way round. In Lua
`OnHit` is called `on_hit`, and in JavaScript `onHit`. They are told a moment
later, at the latest in the next frame.
`Script<T>()` only finds C# scripts. `Scripts<T>()` gives all of an object that have a type
or are based on it: the presets have a class `View` for all cameras, so that other scripts
can turn them on and off.

Functions that a game adds [in Rust](https://arealengine.com/docs/rust.md) are called by name:
`Call("game.add_score", 5)`.

## Waiting

```csharp
After(2, () => Entity.Destroy());
var blinking = Every(0.5f, () => Print("blink"));
blinking.Cancel();

Run(Countdown());
IEnumerator Countdown()
{
    Print("three");
    yield return 1f;   // seconds
    Print("two");
    yield return null; // until the next frame
}

Tween(0.5f, part => Entity.Position = from.Lerp(to, part), ease: "bounce");
```

## Saving

`Save.Write("best", points)` keeps a value for the next time the game is played.
`Save.Read("best")` gives it back, and its `IsNil` says that there is none:

```csharp
var best = Save.Read("best");
float most = best.IsNil ? 0 : best.Number;
```

[Scripting](https://arealengine.com/docs/scripting.md#saving) says what can be saved, and where it goes.

## Changing scripts while the game runs

Save the file. The scripts are compiled in the background, and the game goes on
with the new version a moment later. Objects and `static` fields keep their
values.

- Fields that nobody changed get the value of the new version.
- `After`, `Every`, `Run` and `Tween` end, because they belong to the old
  version. Start them again in `Reloaded()`.
- If there is a mistake, the old version goes on.

## Mistakes

They are shown in the console with file and line. A script that fails rests on
that object until it is changed; everything else goes on.

![The console names the C# file, the line and what the compiler found](https://arealengine.com/img/docs/mistake-csharp.webp "A mistake that the compiler found.")

- **An endless loop freezes the program**, and a function that calls itself
  forever ends it, both also in the editor. Unlike in Lua, that cannot be stopped.
- **C# can do whatever a program can**, such as deleting files. Only play or edit
  projects from people you trust. Lua and JavaScript cannot do that.
- The engine can only be used while it runs a script, not from other threads.

## Code editors

The editor writes `Scripts.csproj` into the project. Open the project's folder in
Visual Studio, Rider or VS Code, and it suggests the engine's functions. The
engine does not use this file, and does not use NuGet packages.

---

# Scripts from Unity

Many C# scripts written for Unity work here as they are. Save the file into the
project's `scripts` folder, add it to an object, and play. There is no package to
install: `using UnityEngine;` at the top of a file is all it takes, and scripts
without that line stay as described in [Scripting in C#](https://arealengine.com/docs/csharp.md).

**A Real Engine has no connection to Unity Technologies.** Unity is a trademark of
that company, which neither made nor checked any of this. The names are there so that
you can bring your own scripts along. Behind them is this engine and code written for
it, not Unity's. Assets from Unity's store have terms of their own, so
read them before you use such a script or model here.

![The editor with a script from Unity on the ball: its private fields with SerializeField are in the inspector](https://arealengine.com/img/docs/unity.webp "A script as it was written for Unity. Its fields are in the inspector.")

```csharp
using UnityEngine;

public class PlayerController : MonoBehaviour
{
    [SerializeField] private float speed = 5f;
    [SerializeField] private float jumpForce = 6f;
    private Rigidbody rb;

    private void Awake() => rb = GetComponent<Rigidbody>();

    private void Update()
    {
        if (Input.GetButtonDown("Jump") && Physics.Raycast(transform.position, Vector3.down, 0.6f))
            rb.AddForce(Vector3.up * jumpForce, ForceMode.VelocityChange);
    }

    private void FixedUpdate() =>
        rb.velocity = new Vector3(Input.GetAxis("Horizontal") * speed, rb.velocity.y, Input.GetAxis("Vertical") * speed);
}
```

Only scripts come along. Scenes, prefabs, materials and animations of a Unity project
are made anew in the editor. Models as `.glb` or `.gltf`, images and sounds can be
used again. What [Scripting in C#](https://arealengine.com/docs/csharp.md#what-you-need) says about the .NET SDK,
browsers and phones is true for these scripts as well.

## What works unchanged

| Part | Names |
| --- | --- |
| **Functions that are called** | `Awake`, `OnEnable`, `Start` (also as a coroutine), `FixedUpdate`, `Update`, `LateUpdate`, `OnDisable`, `OnDestroy`, in this order, private ones too |
| **Touching** | `OnCollisionEnter`, `Stay` and `Exit`, `OnTriggerEnter`, `Stay` and `Exit`, all of them also in 2D, `OnMouseDown` and the others for the mouse |
| **Objects** | `Instantiate` for prefabs and objects of the scene, `Destroy` with a delay, `SetActive`, `Find`, `FindWithTag`, `FindObjectOfType`, `DontDestroyOnLoad`, `SendMessage`, `new GameObject`, `CreatePrimitive` |
| **Components** | `GetComponent`, `TryGetComponent`, `GetComponentInChildren`, `InParent`, `AddComponent`, `enabled`, `[RequireComponent]`, also with interfaces and your own scripts |
| **Places** | `transform`: position, rotation, `localScale`, `eulerAngles`, `forward`, `right`, `up`, `Translate`, `Rotate`, `RotateAround`, `LookAt`, `parent`, `Find`, `GetChild`, `foreach`, `TransformPoint` |
| **Time** | `Time`, `timeScale`, coroutines with `WaitForSeconds`, `WaitUntil`, `WaitForFixedUpdate` and others, `Invoke`, `InvokeRepeating` |
| **Physics** | `Rigidbody`, `Rigidbody2D`, the box, sphere, capsule and circle colliders, `CharacterController`, `Raycast`, `RaycastAll`, `SphereCast`, `OverlapSphere`, `Physics2D.OverlapCircle`, `BoxCast` and others, layer masks |
| **Finding ways** | `NavMeshAgent` with `SetDestination`, `remainingDistance`, `isStopped`, `velocity`, `Warp` and others, `NavMesh.SamplePosition`, `CalculatePath` and `Raycast`, `NavMeshObstacle`. [Nothing has to be baked](https://arealengine.com/docs/walking.md) |
| **Input** | `GetKey`, `GetAxis`, `GetButton`, the mouse, `Cursor.lockState`. The axes and buttons are those of a new Unity project: `Horizontal`, `Vertical`, `Mouse X`, `Mouse Y`, `Mouse ScrollWheel`, `Jump`, `Fire1` to `Fire3`, `Submit` and `Cancel` |
| **Numbers** | `Vector2`, `Vector3`, `Quaternion`, `Color`, `Mathf`, `Random`, `Bounds`, `Rect`, `Ray`, `AnimationCurve` |
| **Interface** | `TextMeshProUGUI`, `Text`, `Button.onClick`, `Slider`, `Toggle`, `Image.fillAmount`, input fields and dropdowns, `CanvasGroup.alpha`, `UnityEvent` |
| **The rest** | `Debug.Log`, `SceneManager.LoadScene`, `PlayerPrefs`, `JsonUtility`, `AudioSource`, `Camera.main` with `ScreenPointToRay`, `Light`, `SpriteRenderer.flipX`, `ParticleSystem.Play`, `Animator.SetBool` and others |
| **The inspector** | Public fields and private ones with `[SerializeField]`, `[HideInInspector]`, `[Range]` and `[Min]`, lists, enums, colors, and classes with `[Serializable]`. `[Header]`, `[Tooltip]` and `[Space]` are accepted, but not shown |

The engine's own functions are there as well. `gameObject.Entity` is the object that
the [script functions](https://arealengine.com/docs/script-api.md) are about, and scripts of both kinds can use
each other in one game.

## What is different

**Forward.** In Unity, forward is +Z. In this engine it is -Z, which is also where
cameras look and where models face. Scripts from Unity never notice: whatever they
read or write is mirrored on the way, so `transform.forward`, `LookAt` and turns
to the right do what they did. The editor and scripts of the other kind show the
engine's own numbers: an object at Z = -5 in the editor is at `position.z == 5` for a
script from Unity. A `Vector3` in the inspector of such a script counts as Unity
does. In 2D, X, Y and turning are the same, and a larger Z is further back for
the script and closer in the editor.

| In Unity | Here |
| --- | --- |
| A field for an object, prefab or component is filled by dragging | Write its name into the field: `Player`, `Body/Hand` or the name of a prefab. For a list, `Left, Right`. What is inside the script's own object is found first |
| Tags | The engine has none. The tag is the object's name without a number at its end, so `Enemy (3)` and `Enemy 3` have the tag `Enemy`. `CompareTag` is also true for the whole name, and scripts can set `tag` |
| Layers have names | They only have numbers, those of the Collider. `1 << 3` is the layer 3, and a `LayerMask` in the inspector is the sum of such numbers. An empty one (0) hits nothing in Unity; here it stands for everything but the object itself |
| `Instantiate` names a copy `Bullet(Clone)` | The name stays `Bullet` |
| A copy of an object of the scene has all changes | It has those of its components and the fields that Unity saves. What a prefab brought along begins as in the prefab |
| `mass` can be set | It comes from the Collider's size and density. `AddForce` with `ForceMode.Impulse` divides by it as usual, so use `VelocityChange` or change the density if things fly too far or not at all |
| `CharacterController.Move` moves at once | It becomes the speed of the next step, so the object is there a moment later |
| `Input.GetAxis("Mouse X")` | About the same, but compare the speed of looking around |
| `Light.intensity`, sizes of texts and `ParticleSystem` | They have the engine's own measure, so set them anew in the inspector |
| `SceneManager.LoadScene(1)` | Scenes have names, not numbers. The number of the scene that is open works, to begin again |
| `Cursor.visible` | The mouse is only hidden while `Cursor.lockState` is `Locked` |
| `ScriptableObject` as a file | There are no such files. `CreateInstance` works in scripts |
| Changing a script while the game runs starts it again | It goes on with its values. Coroutines end, and `OnEnable` is called to start them again |

## What is missing

If the engine cannot do something, the script does not start, and the console names
the line and what to write instead:

`scripts/Enemy.cs:14: A Real Engine has no NavMeshSurface. Where agents can walk is worked out by itself …`

| Missing | Instead |
| --- | --- |
| The Input System package (`InputAction`, `Keyboard.current`) | `Input.GetAxis`, `Input.GetButtonDown`, which also know gamepads |
| `NavMeshSurface`, baking | Nothing to do: [where agents can walk](https://arealengine.com/docs/walking.md) is worked out by itself |
| `RenderTexture`, `targetTexture`, culling mask | The components [CameraPicture and Layers](https://arealengine.com/docs/cameras.md) |
| `OffMeshLink`, `NavMeshLink` | The component [NavLink](https://arealengine.com/docs/walking.md#jumps-and-ladders) |
| Areas and costs of a `NavMeshAgent`, `avoidancePriority` | `NavMeshObstacle` keeps agents away from a place |
| Cinemachine | A script that moves the camera in `LateUpdate` |
| `material.color`, `Shader`, `Mesh` | Other materials by name, or `Entity.SetShader` for [your own shaders](https://arealengine.com/docs/shaders.md) |
| Joints | Children of an object |
| `WheelCollider` | [CarPhysics](https://arealengine.com/docs/landscape.md#driving) and `Entity.Drive` |
| `LineRenderer`, `TrailRenderer` | Thin cubes, particles |
| `Tilemap`, `TileBase` | [Tilemap](https://arealengine.com/docs/2d.md#levels-painted-with-tiles) and `Tiles.Set`, `Tiles.Get`, `Tiles.Remove` |
| `OnGUI`, `GUILayout`, layout groups, `RectTransform` | The engine's [interface](https://arealengine.com/docs/interface.md) |
| Several fingers, `Input.touches` | The first finger acts as the mouse |
| Contact points of a collision | `relativeVelocity`, or a `Raycast` |
| `LayerMask.NameToLayer` | The layer's number |
| `Rigidbody.centerOfMass`, `Physics.IgnoreCollision` | The Collider's offset, and its layers |
| Scripts for Unity's editor (`using UnityEditor;`) | Leave them out, or put them between `#if UNITY_EDITOR` and `#endif` |

This list is not complete, since Unity has thousands of names. For others, the
compiler says that it does not know them. An assistant can help to translate them:
the engine's own functions are in the [list of all functions](https://arealengine.com/docs/script-api.md).

## If something does not work

- **A field is empty.** The console names the empty fields of the script when it
  fails with `Object reference not set to an instance of an object`.
- **A name means the wrong thing.** The engine and Unity share some names, such as
  `Input` and `Time`. In files with `using UnityEngine;` they mean Unity's, and
  `RealEngine.Input` is the engine's.
- **The code editor underlines such names**, although the game runs. It does not know
  this rule. A line such as `using Input = UnityEngine.Input;` at the top helps.
- **The class has another name than the file.** They have to be the same, as in Unity.

---

# Games in Rust

The engine is a Rust library. A game can be a Rust program of its own, without
the editor, or a project of the editor with some Rust in it. This guide shows
both: first a small game from an empty folder, then an island with a flock of
gulls.

![A red marble on a small island with grass, coins around it and a pile of crates](https://arealengine.com/img/docs/marble.webp "The game that you write in the first half of this guide.")

You should know the basics of Rust: structs, functions, borrowing. You do not need
to know other engines.

## Rust or a script?

Most games do not need Rust. [Lua](https://arealengine.com/docs/scripting.md), [JavaScript](https://arealengine.com/docs/javascript.md)
and [C#](https://arealengine.com/docs/csharp.md) are the better choice for doors, enemies, menus and scores,
because a script changes while the game runs, and the editor can export the game with one click.

| Take Rust for | Take a script for |
| --- | --- |
| Many things at once: flocks, crowds, thousands of bullets | What a single object does |
| Work that must be fast: searching paths, making levels | What you want to try out and change often |
| Something that the engine does not have yet | Games that people without Rust work on too |
| A game that is only code, without the editor | Games that are ready to export from the installed editor |

You can mix them. In the second half of this guide, Rust moves the birds and a Lua
script scares them.

## A new game

Install Rust from <https://rustup.rs>, then make a crate:

```
cargo new marble
cd marble
```

Put this into its `Cargo.toml`, below `[package]`:

```toml
[dependencies]
bevy_ecs = "0.20"
real_audio = { git = "https://github.com/sysoutch/A-Real-Engine" }
real_engine = { git = "https://github.com/sysoutch/A-Real-Engine" }
real_particles = { git = "https://github.com/sysoutch/A-Real-Engine" }
real_physics = { git = "https://github.com/sysoutch/A-Real-Engine" }
real_ui = { git = "https://github.com/sysoutch/A-Real-Engine" }

# Without this, physics is very slow while you develop.
[profile.dev]
opt-level = 1

[profile.dev.package."*"]
opt-level = 2
```

- The engine is not on crates.io. Cargo takes it from GitHub and writes the exact
  version into `Cargo.lock`. `cargo update` takes a newer one, and that may need
  changes in your code, because the engine is young.
- Take only the parts that you use. `real_engine` has the window, the pictures and
  the input. The others add one thing each.
- `bevy_ecs` has to be the version that the engine uses.
  `#[derive(Component)]` does not work without it.

## A window

This is a whole program. Put it into `src/main.rs` and start it with `cargo run`.
The first time takes some minutes, because Cargo builds the engine. After that,
only your own code is built again.

```rust
use real_engine::prelude::*;

fn main() {
    let mut app = App::new();
    app.add_systems(Stage::Startup, setup);
    app.add_systems(Stage::Update, turn);
    app.run().expect("the window closed with an error");
}

#[derive(Component)]
struct Turning {
    speed: f32, // radians per second
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
) {
    commands.spawn((
        Camera::perspective(),
        Transform::from_xyz(0.0, 1.5, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight::default(),
        Transform::from_xyz(3.0, 5.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        MeshRenderer {
            mesh: meshes.add(Mesh::cuboid(Vec3::ONE)),
            material: materials.add(Material::lit(srgb(0.95, 0.55, 0.15))),
        },
        Turning { speed: 1.0 },
    ));
}

fn turn(time: Res<Time>, mut turning: Query<(&Turning, &mut Transform)>) {
    for (turning, mut transform) in &mut turning {
        transform.rotation *= Quat::from_rotation_y(turning.speed * time.delta);
    }
}
```

You see an orange cube that turns. X points right, Y up, and Z towards you.
Lengths are in meters. For a 2D game, take `Camera::orthographic(10.0)` and spawn a
`Sprite` instead of a `MeshRenderer`.

## How a game is put together

The engine uses `bevy_ecs`, a part of the engine Bevy. It has four ideas:

| Word | What it is |
| --- | --- |
| Entity | One thing in the game. It is only a number |
| Component | Data on an entity: `Transform` says where it is, `Turning` how fast it turns |
| System | A function that runs every frame. Its parameters say what it wants to read and change |
| Resource | Data that exists once: `Time`, `Input`, `Assets<Mesh>` |

`turn` asks for every entity that has a `Turning` and a `Transform`. So ten cubes
with `Turning` turn without another line of code.

A system runs at the stage where you add it:

| Stage | When | Good for |
| --- | --- | --- |
| `Startup` | Once, before the first frame | Loading, building the level |
| `FixedUpdate` | 60 times a second, also when the computer is slow | Everything that moves with physics |
| `Update` | Once per frame | The camera, effects, texts |

Systems of the same stage can run in any order. Where the order matters, write
`(first, second).chain()`. The [guide of bevy_ecs](https://docs.rs/bevy_ecs) explains
queries and systems in depth, and all of it holds here, except for the names of the
stages.

## The marble

Now the game from the picture. Empty `src/main.rs`, then put the pieces of the next
parts into it, one after the other. Together they are the whole game.

```rust
use real_audio::{Audio, AudioListener, Sound, Synth};
use real_engine::prelude::*;
use real_particles::{presets, ParticleEmitter};
use real_physics::prelude::*;
use real_ui::{Anchor, UiElement, UiText};

fn main() {
    real_engine::show_log();
    let mut app = App::new();
    app.insert_resource(WindowConfig {
        title: "Marble".into(),
        ..Default::default()
    });
    game(&mut app);
    app.run().expect("the window closed with an error");
}

pub fn game(app: &mut App) {
    app.add_plugin(real_physics::plugin)
        .add_plugin(real_audio::plugin)
        .add_plugin(real_particles::plugin)
        .add_plugin(real_ui::plugin)
        .insert_resource(Score::default())
        .add_systems(Stage::Startup, (load, build).chain())
        .add_systems(Stage::FixedUpdate, (roll, collect, fall))
        .add_systems(Stage::Update, (place_coins, spin, follow, show_score));
}

#[derive(Component)]
struct Marble;

#[derive(Component)]
struct Coin;

#[derive(Resource, Default)]
struct Score(u32);
```

Every part of the engine has a `plugin`, which adds its systems and resources. A
component without data, like `Marble`, only marks an entity, so that queries can
find it.

### Loading

What many entities share is made once and kept in a resource. A `Handle` is a small
number that stands for a mesh, a material or a sound, so copying it costs nothing.

```rust
/// What is used again and again while the game runs.
#[derive(Resource)]
struct Kit {
    coin: MeshRenderer,
    coin_sound: Handle<Sound>,
    jump_sound: Handle<Sound>,
    splash_sound: Handle<Sound>,
}

fn load(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
    mut sounds: ResMut<Assets<Sound>>,
) {
    let mut gold = Material::lit(srgb(1.0, 0.75, 0.15)).metallic_roughness(0.3, 0.3);
    gold.emissive = Vec3::new(0.35, 0.18, 0.0); // shines a little by itself
    commands.insert_resource(Kit {
        coin: MeshRenderer {
            mesh: meshes.add(Mesh::cylinder(0.45, 0.12)),
            material: materials.add(gold),
        },
        coin_sound: sounds.add(Synth::coin().into()),
        jump_sound: sounds.add(Synth::jump().into()),
        splash_sound: sounds.add(Synth::hit().into()),
    });
}
```

These sounds are computed. For a file, use
`Sound::from_bytes(include_bytes!("coin.ogg"))`, and for a picture
`Image::from_bytes`. Files that are built into the program with `include_bytes!`
also work in browsers.

### The island

```rust
const START: Vec3 = Vec3::new(0.0, 1.0, 4.0);
const RADIUS: f32 = 0.5;

fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
    mut environment: ResMut<Environment>,
) {
    // The sky, and a sun that suits it.
    let sky = SkyPreset::Fair;
    sky.change(&mut environment);
    commands.spawn((
        sky.light(DirectionalLight::default()),
        Transform::default().with_rotation(sky.turn(Quat::from_rotation_y(0.7))),
    ));
    commands.spawn((Camera::perspective(), AudioListener::three_d()));

    // Water all around. It is only a picture, nothing can touch it.
    commands.spawn((
        MeshRenderer {
            mesh: meshes.add(Mesh::plane(160.0, 200)),
            material: materials.add(Material::water()),
        },
        Transform::from_xyz(0.0, -1.2, 0.0),
    ));

    // The ground has a collider and no body, so it stays where it is.
    let size = Vec3::new(16.0, 3.0, 16.0);
    commands.spawn((
        MeshRenderer {
            mesh: meshes.add(Mesh::cuboid(size)),
            material: materials.add(Material::ground()),
        },
        Transform::from_xyz(0.0, -1.5, 0.0),
        Collider::cuboid(size),
    ));
    commands.spawn(MeshRenderer {
        mesh: meshes.add(Mesh::grass(15.4, 24_000, 0.28, |_, _| Some(0.0))),
        material: materials.add(Material::grass()),
    });

    // Crates to push around. A body makes them fall and tumble.
    let crates = MeshRenderer {
        mesh: meshes.add(Mesh::cuboid(Vec3::ONE)),
        material: materials.add(Material::lit(srgb(0.72, 0.45, 0.22))),
    };
    for (x, y) in [
        (-1.1, 0.5),
        (0.0, 0.5),
        (1.1, 0.5),
        (-0.55, 1.5),
        (0.55, 1.5),
        (0.0, 2.5),
    ] {
        commands.spawn((
            crates,
            Transform::from_xyz(x, y, -4.0),
            RigidBody::dynamic(),
            Collider::cuboid(Vec3::ONE).with_density(0.3),
        ));
    }

    let glossy = Material::lit(srgb(0.85, 0.08, 0.10)).metallic_roughness(0.0, 0.2);
    commands.spawn((
        Marble,
        MeshRenderer {
            mesh: meshes.add(Mesh::icosphere(RADIUS, 1).faceted()),
            material: materials.add(glossy),
        },
        Transform::from_translation(START),
        RigidBody::dynamic().with_damping(0.4, 0.4),
        Collider::sphere(RADIUS).with_friction(1.0),
        ExternalForces::default(),
        Presence { radius: 0.9 }, // the grass bends away from it
    ));

    commands.spawn((
        UiElement {
            anchor: Anchor::Top,
            position: Vec2::new(0.0, 24.0),
            ..Default::default()
        },
        UiText::new("", 36.0),
    ));
}
```

Physics takes what has the right components:

- `Collider` alone is solid and never moves: ground and walls.
- `RigidBody::dynamic()` with a collider falls, rolls and bounces.
- `RigidBody::kinematic()` moves only as you tell it, such as a platform.
- `CharacterController` is for figures that walk. It climbs steps and slopes.

Whatever stands on something that moves goes along with it, in 2D and 3D. It does not
matter if the platform gets a new `Transform` or a `Velocity`, hangs on something that
moves, or floats as a dynamic body. The velocity of a character is the one on the
platform, and a jump keeps the speed of the platform. If something should be elsewhere
at once and leave behind what is on it, add `Teleport` with the new `Transform`.

[Landscapes](https://arealengine.com/docs/landscape.md) shows more of water, grass and skies, and
[User interfaces](https://arealengine.com/docs/interface.md) more of texts and buttons.

### Rolling and jumping

```rust
fn roll(
    input: Res<Input>,
    physics: Res<Physics>,
    kit: Res<Kit>,
    mut audio: ResMut<Audio>,
    marble: Single<(Entity, &Transform, &mut ExternalForces), With<Marble>>,
) {
    let (entity, transform, mut forces) = marble.into_inner();
    let right = input.key_axis(KeyCode::KeyA, KeyCode::KeyD)
        + input.key_axis(KeyCode::ArrowLeft, KeyCode::ArrowRight)
        + input.pad_axis(GamepadAxis::LeftStickX);
    let ahead = input.key_axis(KeyCode::KeyS, KeyCode::KeyW)
        + input.key_axis(KeyCode::ArrowDown, KeyCode::ArrowUp)
        + input.pad_axis(GamepadAxis::LeftStickY);
    forces.force = Vec3::new(right, 0.0, -ahead).clamp_length_max(1.0) * 5.0;

    let jump = input.key_pressed(KeyCode::Space) || input.pad_pressed(GamepadButton::South);
    let ground = physics.raycast(
        Dimension::D3,
        transform.translation,
        Vec3::NEG_Y,
        RADIUS + 0.1,
        PhysicsFilter::default().excluding(entity),
    );
    if jump && ground.is_some() {
        forces.impulse = Vec3::Y * 3.0;
        audio.play(kit.jump_sound);
    }
}
```

`roll` runs in `FixedUpdate`, right before each step of the physics. That way the
marble rolls the same on every computer, however many pictures a second it draws.
Two things to know about this stage:

- A frame can have no fixed step, or several. `key_pressed` knows that: each press
  is seen by exactly one step, so no jump gets lost.
- Use `time.fixed_delta` there, and `time.delta` in `Update`.

`Single` is a query for something that exists once. The system does not run while
there is none.

### Coins

```rust
/// Keeps five coins on the island.
fn place_coins(
    mut commands: Commands,
    kit: Res<Kit>,
    coins: Query<(), With<Coin>>,
    mut placed: Local<u32>,
) {
    for _ in coins.iter().count()..5 {
        // Each coin lies a part of a turn further around the middle.
        let angle = *placed as f32 * 2.4;
        let distance = 3.0 + (*placed % 4) as f32;
        commands.spawn((
            Coin,
            kit.coin,
            Transform::from_xyz(angle.sin() * distance, 0.8, angle.cos() * distance),
            Collider::sphere(0.6).as_sensor(),
        ));
        *placed += 1;
    }
}

fn collect(
    mut commands: Commands,
    mut touches: MessageReader<TriggerStarted>,
    marble: Single<Entity, With<Marble>>,
    coins: Query<&Transform, With<Coin>>,
    kit: Res<Kit>,
    mut score: ResMut<Score>,
    mut audio: ResMut<Audio>,
) {
    for touch in touches.read().filter(|touch| touch.other == *marble) {
        let Ok(place) = coins.get(touch.sensor) else {
            continue;
        };
        commands.entity(touch.sensor).despawn();
        commands.spawn((ParticleEmitter::new(presets::glitter()), *place));
        audio.play(kit.coin_sound);
        score.0 += 1;
    }
}
```

- `spawn` makes an entity and `despawn` removes it, together with its children.
  Both happen after the system is done, not at once.
- A sensor reports what enters it and stops nothing. Solid things report
  `CollisionStarted` in the same way.
- `Local` is a value that only this system knows and keeps.
- The `glitter` effect removes itself when it is over. `presets` has fire, smoke,
  sparks, explosions and more.

### Falling, turning, following

```rust
fn fall(
    mut commands: Commands,
    kit: Res<Kit>,
    mut audio: ResMut<Audio>,
    marble: Single<(&mut Transform, &mut Velocity), With<Marble>>,
) {
    let (mut transform, mut velocity) = marble.into_inner();
    if transform.translation.y < -1.5 {
        commands.spawn((ParticleEmitter::new(presets::splash()), *transform));
        audio.play(kit.splash_sound);
        transform.translation = START;
        *velocity = Velocity::default();
    }
}

fn spin(time: Res<Time>, mut coins: Query<&mut Transform, With<Coin>>) {
    for mut transform in &mut coins {
        // On its edge, and turning.
        let turn = Quat::from_rotation_y(time.elapsed as f32 * 2.0);
        transform.rotation = turn * Quat::from_rotation_x(1.57);
    }
}

fn follow(
    time: Res<Time>,
    marble: Single<&Transform, (With<Marble>, Without<Camera>)>,
    mut camera: Single<&mut Transform, With<Camera>>,
    mut target: Local<Vec3>,
) {
    let part = 1.0 - (-4.0 * time.delta).exp();
    *target = target.lerp(marble.translation.with_y(0.5), part);
    let place = *target * 0.8 + Vec3::new(0.0, 4.2, 8.0);
    **camera = Transform::from_translation(place).looking_at(*target * 0.8 + Vec3::Y, Vec3::Y);
}

fn show_score(score: Res<Score>, mut texts: Query<&mut UiText>) {
    if score.is_changed() {
        for mut text in &mut texts {
            text.text = format!("Coins: {}", score.0);
        }
    }
}
```

The camera moves in `Update`, where the marble has the smooth place that is drawn.
`Without<Camera>` in `follow` is needed: a system may not read and change the same
`Transform`, and this tells it that the marble and the camera are never the same
entity. If you forget it, the program stops at the start and names the system.

That is the whole game. Roll with WASD, the arrow keys or a gamepad, and jump with
Space.

## Together with the editor

The second game is a project of the editor: the island, the lighthouse, the models
and the prefabs are made by hand there. Rust adds what the engine does not have, a
flock of gulls.

![A lighthouse on a small island in the evening, with gulls flying around it](https://arealengine.com/img/docs/lighthouse.webp "The scene comes from the editor, the gulls from Rust.")

It is finished in the engine's source code, in
[games/lighthouse](https://github.com/sysoutch/A-Real-Engine/tree/main/games/lighthouse).
These are its files:

| File | What it is |
| --- | --- |
| `project` | A project like any other. Make yours with the installed editor |
| `src/lib.rs` | What Rust adds to the game |
| `src/main.rs` | The program that plays it |
| `examples/editor.rs` | The editor, with the game's own Rust in it |
| `Cargo.toml` | The parts of the engine that it uses |

Start with `cargo new lighthouse`, and put this into its `Cargo.toml`:

```toml
[dependencies]
bevy_ecs = "0.20"
real_engine = { git = "https://github.com/sysoutch/A-Real-Engine" }
real_runtime = { git = "https://github.com/sysoutch/A-Real-Engine" }
real_scene = { git = "https://github.com/sysoutch/A-Real-Engine" }
real_script = { git = "https://github.com/sysoutch/A-Real-Engine" }
serde = { version = "1", features = ["derive"] }

[target.'cfg(target_arch = "wasm32")'.dependencies]
js-sys = "0.3"

[target.'cfg(not(target_arch = "wasm32"))'.dev-dependencies]
real_editor = { git = "https://github.com/sysoutch/A-Real-Engine" }

[profile.dev]
opt-level = 1

[profile.dev.package."*"]
opt-level = 2
```

`real_runtime` brings all other parts along, with physics, sounds, particles and
scripts. Its `plugin` adds them all at once, and `open` calls it for you.

### A component of your own

The next pieces together are `src/lib.rs`. A component that is registered can be
saved in scenes, shows up in the editor, and can be read and changed by scripts.

```rust
use real_engine::prelude::*;
use real_engine::render::Vertex;
use real_scene::{spawn_one, Registry, SceneEntity, Scenes};
use real_script::ScriptApi;
use serde::{Deserialize, Serialize};

/// Everything this game adds to the engine.
pub fn game(app: &mut App) {
    app.world
        .resource_mut::<Registry>()
        .register::<Flock>("Flock");
    add_functions(&mut app.world.resource_mut());
    app.add_systems(Stage::FixedUpdate, (hatch, fly).chain())
        .add_systems(Stage::Update, drop_crate);
}

/// Gulls that circle around this object.
#[derive(Component, Clone, Serialize, Deserialize)]
#[require(Transform)]
#[serde(default)]
pub struct Flock {
    pub birds: u32,
    pub speed: f32,
    pub radius: f32,
}

impl Default for Flock {
    fn default() -> Self {
        Self {
            birds: 150,
            speed: 6.0,
            radius: 9.0,
        }
    }
}
```

- Keep the name `"Flock"`, because scene files contain it.
- `#[serde(default)]` fills in fields that a scene does not have. So you can add
  fields later, and old scenes still open.
- `Registry::hint` tells the editor what a field means, such as a color, an angle or
  a range from 0 to 1. It then shows a fitting control.
- A component with a mesh, a sound or another handle needs `register_as`, which
  writes the name of the asset into the scene.

### The birds

```rust
#[derive(Component)]
struct Bird {
    velocity: Vec3,
}

/// Makes the birds of every new flock.
fn hatch(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
    flocks: Query<(Entity, &Flock), Added<Flock>>,
) {
    for (entity, flock) in &flocks {
        let mut white = Material::lit(srgb(0.96, 0.97, 1.0));
        white.double_sided = true;
        white.emissive = Vec3::splat(0.12); // not too dark from below
        let look = MeshRenderer {
            mesh: meshes.add(gull()),
            material: materials.add(white),
        };
        for number in 0..flock.birds {
            // Spread around the circle, a little higher and lower.
            let turn = Quat::from_rotation_y(number as f32 * 2.4);
            let height = (number as f32 * 1.7).sin() * 2.0;
            commands.spawn((
                look,
                Transform::from_translation(turn * Vec3::new(flock.radius, height, 0.0)),
                Bird {
                    velocity: turn * Vec3::NEG_Z * flock.speed,
                },
                ChildOf(entity),
            ));
        }
    }
}

/// Two wings that point up a little, flying towards -Z.
fn gull() -> Mesh {
    let mut mesh = Mesh::default();
    for side in [-1.0, 1.0] {
        let corners = [
            Vec3::new(0.0, 0.0, -0.2),
            Vec3::new(0.0, 0.0, 0.16),
            Vec3::new(side * 0.25, 0.12, 0.02),
            Vec3::new(side * 0.25, 0.12, -0.12),
            Vec3::new(side * 0.62, 0.05, 0.12),
        ];
        let first = mesh.vertices.len() as u32;
        let vertex = |corner| Vertex::new(corner, Vec3::Y, Vec2::ZERO);
        mesh.vertices.extend(corners.map(vertex));
        mesh.indices
            .extend([0, 1, 2, 0, 2, 3, 3, 2, 4].map(|corner| first + corner));
    }
    mesh
}
```

`Added<Flock>` finds only flocks that are new, so this also works when a scene is
loaded later or a script makes another flock. The birds are children of the flock:
they move with it, and disappear with it.

```rust
/// Birds look at all others of their flock: they keep some distance, fly where
/// their neighbors fly, and stay near the circle.
fn fly(
    time: Res<Time>,
    flocks: Query<(&Flock, &Children)>,
    mut birds: Query<(&mut Transform, &mut Bird)>,
) {
    for (flock, children) in &flocks {
        let others: Vec<(Vec3, Vec3)> = birds
            .iter_many(children)
            .flatten()
            .map(|(transform, bird)| (transform.translation, bird.velocity))
            .collect();
        for child in children {
            let Ok((mut transform, mut bird)) = birds.get_mut(*child) else {
                continue;
            };
            let here = transform.translation;
            let mut apart = Vec3::ZERO;
            let mut together = Vec3::ZERO;
            for (there, velocity) in &others {
                let away = here - *there;
                let distance = away.length();
                if distance > 0.0 && distance < 1.5 {
                    apart += away / distance * (1.5 - distance);
                }
                if distance < 3.0 {
                    together += *velocity;
                }
            }
            let outward = here.with_y(0.0).normalize_or(Vec3::X);
            let around = Vec3::Y.cross(outward);
            let back = outward * flock.radius - here;
            let wish = apart * 4.0 + together.normalize_or_zero() + around + back * 0.5;

            let velocity = bird.velocity + wish * flock.speed * time.fixed_delta;
            bird.velocity = velocity.clamp_length(flock.speed * 0.7, flock.speed * 2.0);
            transform.translation += bird.velocity * time.fixed_delta;
            let ahead = transform.translation + bird.velocity;
            *transform = transform.looking_at(ahead, Vec3::Y);
            // The wings beat, each bird at its own moment.
            let beat = time.elapsed as f32 * 9.0 + here.x + here.z;
            transform.scale.y = beat.sin();
        }
    }
}
```

180 birds that all look at each other are 32,400 pairs, 60 times a second. A script
would be too slow for that, and in Rust it is hardly noticed.

### Functions for scripts

```rust
fn add_functions(api: &mut ScriptApi) {
    api.function(
        "birds.scare",
        "place, [distance]",
        "Birds near a place fly away from it. Returns how many",
        |world, args| {
            let place = args.vector(0)?;
            let reach = args.maybe_number(1)?.unwrap_or(10.0);
            let mut scared = 0.0;
            let mut birds = world.query::<(&GlobalTransform, &mut Bird)>();
            for (transform, mut bird) in birds.iter_mut(world) {
                let away = transform.translation() - place;
                if away.length() < reach {
                    bird.velocity += away.normalize_or(Vec3::Y) * 25.0;
                    scared += 1.0;
                }
            }
            Ok(scared)
        },
    );
}
```

A function gets the whole world, so it can read and change everything. `args` checks
what the script passed: if it is wrong, the script's console says which value and in
which line. `[distance]` in the list of parameters only means that it can be left
out. `ScriptApi` also has `method`, `get` and `set`, for `object:name()` and
`object.name`.

A script on the lighthouse calls it like any other function:

```lua
-- Space sounds the horn of the lighthouse, and the gulls fly off.
local Horn = {
	reach = 12,
}

function Horn:update()
	if input.key_pressed("space") then
		audio.play("explosion", { pitch = 0.5 })
		local count = birds.scare(self.entity.position, self.reach)
		print(count .. " gulls fly off")
	end
end

return Horn
```

In JavaScript it is `birds.scare(this.entity.position, this.reach)`. In C#,
functions of a game are called by name:

```csharp
var count = Call("birds.scare", Entity.Position, 12).Number;
```

### Prefabs from Rust

Prefabs and [models](https://arealengine.com/docs/models.md) of the project have the names of their files.
`spawn_one` makes an object from one of them.

```rust
/// The C key lets a crate fall from the sky, made from a prefab of the editor.
fn drop_crate(input: Res<Input>, mut commands: Commands, mut count: Local<u32>) {
    if !input.key_pressed(KeyCode::KeyC) {
        return;
    }
    *count += 1;
    let angle = *count as f32 * 2.4;
    let place = Vec3::new(angle.sin() * 3.5, 9.0, angle.cos() * 3.5);
    commands.queue(move |world: &mut World| {
        let supplies = SceneEntity {
            prefab: Some("prefabs/crate.prefab.ron".into()),
            ..Default::default()
        };
        match spawn_one(world, &supplies) {
            Ok(entity) => {
                world
                    .entity_mut(entity)
                    .insert(Transform::from_translation(place));
            }
            Err(error) => eprintln!("no crate: {error}"),
        }
    });
}
```

`commands.queue` runs a function with the whole world as soon as the system is done.
Assets work the same way: `Assets<Material>` has a `find` that takes a name such as
`"materials/red.material.ron"`, and `real_scene::change` goes to another scene.

### Playing the project

```rust
/// Adds the game to a project that was opened.
pub fn with_game(mut app: App) -> Result<App, String> {
    game(&mut app);
    // The first scene was made before the program knew `Flock`, so make it again.
    let scene = app.world.resource::<Scenes>().current.clone();
    real_scene::change(&mut app.world, &scene).map_err(|error| error.to_string())?;
    Ok(app)
}
```

And `src/main.rs`:

```rust
// No console window next to the finished game.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() {
    real_engine::show_log();
    let app = open()
        .and_then(lighthouse::with_game)
        .expect("the game could not start");
    app.run().expect("the window closed with an error");
}

/// The pack of an exported game, or else the project's folder.
#[cfg(not(target_arch = "wasm32"))]
fn open() -> Result<real_engine::app::App, String> {
    match real_runtime::pack_of_program() {
        Some(pack) => real_runtime::open_pack(&pack),
        None => real_runtime::open("project".as_ref()),
    }
}

/// In a browser, the page of an exported game has loaded the pack.
#[cfg(target_arch = "wasm32")]
fn open() -> Result<real_engine::app::App, String> {
    let pack = js_sys::Reflect::get(&js_sys::global(), &"realPack".into());
    let pack = pack.map_err(|_| "the page brings no pack")?;
    real_runtime::open_pack_bytes(&js_sys::Uint8Array::new(&pack).to_vec())
}
```

`open` reads the project's folder and shows its first scene, `open_pack` does the
same with the one file that an export makes. Both do not know your components yet,
so the log says once that `Flock` is unknown, before `with_game` adds it and makes
the scene again.

`cargo run` now plays the game. C lets a crate fall, and Space sounds the horn.

## The editor with your Rust in it

The editor that you install knows only what comes with the engine. It opens the
project and keeps `Flock` in the scene when you save, but it cannot show or play it.
For that, the editor has to be built together with your code. It is a library too, so
this file, `examples/editor.rs`, is enough:

```rust
fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    real_editor::run(lighthouse::game);
}
```

Start it from the folder of the crate:

```
cargo run --example editor -- project
```

![The editor plays the lighthouse. The inspector shows the component Flock with its birds, speed and radius](https://arealengine.com/img/docs/rust-editor.webp "The component Flock in the inspector, next to those of the engine.")

**Add component** has `Flock` now, its fields can be changed, and **Play** runs your
systems.

- After changing Rust code, close the editor and start it again. Only scripts change
  while a game runs.
- Systems run only while the game plays. In the scene view, you do not see the birds.
- The parts of the installed editor that are programs of their own are not next to
  yours. An [assistant](https://arealengine.com/docs/assistant.md) needs `real_mcp`, which you find in the folder
  of the installed editor.

## For Windows

A game that is only code, like the marble, is one file:

```
cargo build --release
```

`target/release/marble.exe` is the game. Put
`#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` in the first line
of `src/main.rs`, so that no console opens next to it.

A game with a project needs its files as well. The export of the editor makes them,
but it takes the player that lies next to the editor, and that one does not know your
Rust. So put your own there, under the player's name:

```
cargo build --release
cargo build --release --example editor
copy target\release\lighthouse.exe target\release\examples\real_player.exe
cargo run --release --example editor -- --export project dist\windows
```

`dist\windows` then has your program, named after the project, and the project in one
`.pack` file. **Export** in the window of your own editor does the same.
[Starting a project](https://arealengine.com/docs/projects.md#exporting-a-game) says more about exports.

Your own editor packs every image, also those that only a model seems to use, because
your Rust could ask for them by name.

The libraries inside of your program have licenses that ask for their texts to come
along. The installed editor has them for the engine in `licenses.txt`. Add those of
the libraries that you use yourself.

## For browsers

A browser needs another build, and a small program that connects it with the page:

```
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown
cargo tree --target wasm32-unknown-unknown -i wasm-bindgen --depth 0
```

The last line prints the version of `wasm-bindgen` that your game uses. Install the
program with exactly that version, for example:

```
cargo install wasm-bindgen-cli --version 0.2.130
```

For the marble:

```
wasm-bindgen --target web --no-typescript --out-dir web --out-name game target/wasm32-unknown-unknown/release/marble.wasm
```

Then copy
[index.html](https://github.com/sysoutch/A-Real-Engine/blob/main/web/index.html) from the
engine into the folder `web`. It loads the game and shows it. Upload the folder to any
website.

For a project, the export makes the page. Like above, it needs your own player, this
time in `dist/web_player`:

```
wasm-bindgen --target web --no-typescript --out-dir dist/web_player --out-name game target/wasm32-unknown-unknown/release/lighthouse.wasm
cargo run --release --example editor -- --export project dist/web web
```

- Browsers do not open a game from a file. Any small web server works to try it out,
  such as `python -m http.server` in the folder of the game.
- Files cannot be read from the disk there. Use `include_bytes!`, or a project. C# scripts
  only run in a project that the editor exports.
- Sound starts with the first click or key, because browsers want it so.

If your game is an example inside of the engine's own source code,
`web\build.ps1 <name> -Package <crate>` does all of these steps. The marble is there as
`guide_marble`:

```
.\web\build.ps1 guide_marble -Package real_demos
node web/serve.mjs
```

## When something goes wrong

| What you see | What it means |
| --- | --- |
| `Component` is not implemented, or two versions of `bevy_ecs` | `bevy_ecs` in your `Cargo.toml` is another version than the engine's |
| The program stops and says that a system conflicts with a previous one | Two parameters of a system could change the same component. Add `Without<…>` to one of them |
| The program stops and says that a resource does not exist | Its plugin is missing. `Audio` needs `real_audio::plugin` |
| Nothing but black | There is no camera, or no light |
| `unknown component` in the log, and it stays missing | It is not registered, or registered under another name |
| A thing falls through the ground | One of them has no `Collider`, or it is so fast that it needs `with_ccd()` |

`real_engine::show_log()` at the start of `main` prints what the engine has to say,
such as a file that could not be read.

---

# Script functions

Made by `cargo run -p real_runtime --example script_api`. See [scripting](https://arealengine.com/docs/scripting.md)
for how to write scripts. Arguments in brackets can be left out.

## Functions

- `find(name)`: The object with this name, or nil
- `find_all(name)`: A list of all objects with this name
- `find_with(component)`: A list of all objects that have a component, such as `"Camera"`
- `platform()`: What the game runs on: `"windows"`, `"macos"`, `"linux"`, `"android"`, `"ios"` or `"web"`
- `quit()`: Ends the game
- `spawn(what, [position], [rotation])`: Adds an object: the name of a prefab, or a table of components such as `{ name = "Box", MeshRenderer = {} }`
- `audio.music(sound, [options])`: Plays music instead of the current one. Options: `volume`, `fade` in seconds and `loop`
- `audio.play(sound, [options])`: Plays a sound. Options: `volume`, `pitch`, `variation` (random pitch), `pan` and `position` in the world
- `audio.set_volume(group, volume)`: 0 to 1 for `"music"`, `"effects"`, `"voice"` or `"interface"`
- `audio.stop_music([fade])`: Ends the music, fading out over some seconds
- `camera.draw(name)`: Lets a camera that draws into an image do that again, for those that do it only once. The name is that of its `CameraPicture`
- `camera.mouse()`: Where the mouse is in a 2D world
- `camera.pixels()`: How many pixels wide and high the picture is, as X and Y. For places such as `input.cursor`
- `camera.ray([pixels])`: What the camera sees at a place on screen, or under the mouse: a table with `origin` and `direction`
- `input.axis(negative, positive)`: -1, 0 or 1 from two keys
- `input.cursor()`: The mouse position in pixels from the top left
- `input.direction()`: Where the player wants to go, from WASD, the arrow keys or the left stick. X is right, Y is up, and the length is at most 1
- `input.dragged()`: How far a finger was dragged over the game since the last frame, for looking around. The picture counts as 720 high, or as 720 wide if it is higher than wide. Fingers on a button do not count
- `input.fix_mouse_jumps(on)`: Whether false jumps of the mouse are left out, which browsers report now and then. The project's settings say how a game starts: on, unless changed. For a setting in the game's menu
- `input.key(name)`: Whether a key is held down, such as `"a"`, `"space"` or `"left"`
- `input.key_pressed(name)`: Whether a key was just pressed
- `input.key_released(name)`: Whether a key was just let go
- `input.lock_mouse(locked)`: Hides the mouse and keeps it in the window, for looking around
- `input.mouse(button)`: Whether a mouse button is held down: `"left"`, `"right"` or `"middle"`
- `input.mouse_locked()`: Whether the game holds the mouse now. In a browser Escape takes it away without a key press, and so does another window: a good moment for a pause menu
- `input.mouse_moved()`: How far the mouse moved since the last frame
- `input.mouse_pressed(button)`: Whether a mouse button was just pressed
- `input.mouse_released(button)`: Whether a mouse button was just let go
- `input.pad(button)`: Whether a gamepad button is held down, such as `"a"`, `"start"` or `"left trigger"`
- `input.pad_axis(axis)`: A gamepad stick from -1 to 1: `"left x"`, `"left y"`, `"right x"` or `"right y"`
- `input.pad_pressed(button)`: Whether a gamepad button was just pressed
- `input.scroll()`: How far the mouse wheel turned since the last frame
- `input.touch()`: Whether the player uses fingers: on a phone or tablet, or after touching the screen. For hints that name the right controls
- `loading.is_ready(name)`: Whether a scene, a prefab, a model or an image is loaded with everything in it. Until then it can be used already, but it is not shown, or only parts of it
- `loading.progress([name])`: How much of a scene, a prefab, a model or an image is loaded, from 0 to 1. Without a name, how much of the whole game
- `loading.start(name)`: Loads a scene, a prefab, a model or an image before all others, because the game needs it soon
- `material.get(material, name)`: A value of a material's shader file
- `material.set(material, name, [value])`: Changes a value of a material's shader file for everything that has the material, until the game ends: `material.set("glass", "tint", "#c2410c")`. Without a value it is as the shader file says
- `melt.aim(weapon, [place])`: Lets a weapon shoot at a place, for enemies and machines. Without a place it aims by its own setting again
- `melt.blast(place, radius, [power])`: Cuts a glowing crater into everything Meltable around a place at once. Gives whether anything was there
- `melt.fire(weapon)`: Lets an object with a MeltWeapon shoot once
- `melt.gone(object)`: How much of a Meltable object is gone, from 0 to 1
- `melt.heat(place, radius, heat, [to])`: Heats everything Meltable around a place, or along a line to a second place. Rock softens at 1.5 and nothing gets hotter than 3. For something that goes on, multiply the heat with the seconds that passed. Gives whether anything was there
- `melt.hold(weapon, on)`: Holds the trigger of an object with a MeltWeapon, or lets it go. The same as its setting `firing`
- `melt.is_hot([object])`: Whether an object still glows somewhere, or anything at all
- `melt.ray(origin, direction, [distance])`: The first Meltable thing in a direction, seen through its holes, or nil: a table with `object`, `point`, `normal` and `distance`
- `melt.reset([object])`: Makes an object whole and cold again, or everything
- `melt.target(weapon)`: What a weapon that fires hits right now, or nil: a table with `object`, `point`, `normal`, `distance` and `melts`, which is true for something Meltable
- `melt.temperature(place)`: How hot a Meltable thing is at a place: 0 is cold, rock softens at 1.5, 3 is white hot
- `nav.nearest(place, [distance], [options])`: The closest place where a figure can stand, at most `distance` (5) meters away, or nil. The options are those of nav.path
- `nav.path(from, to, [options])`: The way from one place to another around everything solid, or nil if there is no ground close to one of them: a table with `points`, the corners from start to end, `length` in meters, and `complete`, which is false when the way ends as close as one gets. Options say for whom: `agent`, an object with a NavAgent, or `radius`, `height` and `step`. Without them, it is for the first NavAgent of the scene
- `nav.random(place, [distance], [options])`: Some place that can be reached from another one, at most `distance` (10) meters away, or nil. For figures that wander about. The options are those of nav.path
- `nav.ray(from, to, [options])`: Walks straight from one place towards another and gives where a wall or an edge stops it, or nil if nothing does. The options are those of nav.path
- `nav.ready()`: Whether everything is worked out. After changes, that takes a moment, and until then figures walk by what was there before
- `particles.play(effect, place, [options])`: Shows `"fire"`, `"embers"`, `"smoke"`, `"sparks"`, `"explosion"`, `"snow"`, `"rain"`, `"splash"`, `"magic"`, `"glitter"`, `"confetti"` or `"dust"` once. Options: `scale`
- `physics.at(place)`: A list of the objects with a collider around a point, for example under the mouse
- `physics.near(place, radius, [ignore])`: A list of the objects with a collider that reach into a ball or circle
- `physics.overlap(what, place, [options])`: A list of the objects with a collider that reach into a ball or a box. `what` is the radius of a ball or the size of a box. Options: `rotation`, `mask`, `sensors` and `ignore`
- `physics.raycast(origin, direction, [distance], [ignore])`: The first thing in a direction, or nil: a table with `object`, `point`, `normal` and `distance`
- `physics.raycast_all(origin, direction, [options])`: Everything in a direction, nearest first: a list of tables with `object`, `collider`, `point`, `normal` and `distance`. The collider is a part of the object, or the object itself. Options: `distance`, `mask` (the layers of colliders), `sensors` and `ignore`
- `physics.set_gravity(gravity)`: Normally `vec(0, -9.81, 0)`. Use `vec()` for a game seen from above
- `physics.sweep(what, place, direction, [options])`: Moves a ball or a box and gives the first thing it bumps into, or nil: a table as in `physics.raycast_all`. `what` is the radius of a ball or the size of a box. Options: `rotation`, `distance`, `mask`, `sensors` and `ignore`
- `quality.auto(on)`: With `true` the picture gets cheaper by itself when the game stays below 50 pictures a second: first a 3D picture is drawn smaller, and larger again when there is room, then the quality steps down. It never steps up by itself, except on phones and tablets: there it starts low and goes up while the game is fast
- `quality.frame_limit()`: How many pictures a second the game draws at most, 0 for as many as the display shows
- `quality.get()`: How much the picture may cost on this computer: `"lowest"`, `"low"`, `"medium"`, `"high"` or `"ultra"`
- `quality.is_auto()`: Whether the quality steps down by itself
- `quality.part(part)`: How fine one part of the picture is: `"off"`, `"low"`, `"medium"`, `"high"` or `"ultra"`. The parts are resolution, antialiasing, shadows, water, snow, plants, ground, soft edges, corner shade, glow, reflections, clouds and models
- `quality.resolution()`: How much of the window's width and height is drawn now, 0 to 1. Texts and buttons are always drawn in full
- `quality.set(name)`: Changes the quality to `"lowest"`, `"low"`, `"medium"`, `"high"` or `"ultra"`, for example from a settings menu
- `quality.set_frame_limit(most)`: Draws at most so many pictures a second, such as 30, 60 or 120. Saves power and keeps a computer or phone cool. 0 is as many as the display shows. The project's settings say what a game starts with
- `quality.set_part(part, name)`: Sets one part of the picture on its own, such as `"shadows"` to `"low"`. With `"auto"` it goes with the quality again
- `quality.textures(size)`: How large the images on models are: `"full"`, `"half"`, `"quarter"`, or `"auto"` to go with the quality. Smaller ones need less memory. Can change while the game runs
- `save.read(name)`: What save.write kept under this name, or nil
- `save.write(name, value)`: Keeps a value for the next time the game is played: a number, text, true or false, a vector or a table of them. nil forgets it. The name is made of letters, digits, - and _
- `scene.load(name)`: Leaves this scene and shows another one. If that is not loaded yet, this scene goes on until it is
- `scene.name()`: The name of the scene that is shown
- `scene.restart()`: Starts this scene again
- `sky.set(name)`: Gives the game a ready-made sky and turns its sun to suit: Clear, Fair, Overcast, Storm, Golden hour, Sunset, Night, Aurora or Candy
- `style.get()`: How the game is drawn: `"stylized"`, `"low poly"`, `"pixel art"` or `"ascii"`
- `style.set(name)`: Draws the whole game `"stylized"`, `"low poly"` with flat facets and plain colors, `"ascii"` as colored letters, or in 2D `"pixel art"` with the images whose names end with `_pixel`
- `terrain.add(place, radius, [kind], [rough])`: Adds a ball of ground. `kind` is "auto", "grass", "sand", "rock", "earth" or "bare". Gives how many cubic meters were added
- `terrain.changes()`: Everything that was dug, added and painted since the scene started, as text. Keep it with save.write
- `terrain.depth(place)`: How many meters a place is inside the ground, negative outside, or nil without a Terrain. Only exact close to the surface
- `terrain.dig(place, radius, [rough])`: Digs a ball out of the ground of a Terrain. `rough`, 0 to 1, makes the walls uneven. Gives how many cubic meters went away, 0 when nothing was there
- `terrain.flatten(place, radius, [seconds])`: Brings the ground around a place to its height, as a brush does that is held there for some seconds (0.25)
- `terrain.floor(place)`: The height of the first floor below a place, also inside of caves, or nil
- `terrain.is_solid(place)`: Whether a place is inside the ground
- `terrain.kind(place)`: What the ground is painted with there: "auto", "grass", "sand", "rock", "earth" or "bare" for what was dug free. Nil where no ground is
- `terrain.paint(place, radius, kind)`: Changes what the ground around a place is made of, without its shape. "auto" lets height and slope decide again
- `terrain.reset()`: Undoes everything that was dug, added and painted since the scene started
- `terrain.restore(changes)`: Brings back what terrain.changes gave
- `terrain.smooth(place, radius, [seconds])`: Takes bumps and edges away, as a brush does that is held there for some seconds (0.25)
- `terrain.tunnel(from, to, radius, [rough])`: Digs a round tunnel between two places. Gives how many cubic meters went away
- `tiles.center(place)`: The middle of the tile at a place, also where none is, or nil without a Tilemap
- `tiles.changes()`: Everything that scripts changed about the tiles since the scene started, as text. Keep it with save.write
- `tiles.fill(from, to, tile, [layer])`: Puts a tile into every place between two corners. Nil takes them away. Gives how many changed
- `tiles.find(tile, [layer])`: The middle of every tile with this name, however it is turned. For coins, doors and enemies that are painted into the level
- `tiles.get(place, [layer])`: The name of the tile of a Tilemap at a place, such as "grass" or "slope, mirrored", or nil. Without a layer it is the one in front
- `tiles.is_solid(place)`: Whether figures cannot go there because of a tile
- `tiles.remove(place, [radius], [layer])`: Takes away the tile there, or all whose middle is not farther away than the radius. Without a layer it is from all that figures touch. Gives how many went away
- `tiles.reset()`: Undoes everything that scripts changed about the tiles since the scene started
- `tiles.restore(changes)`: Brings back what tiles.changes gave
- `tiles.set(place, tile, [layer])`: Puts a tile there, by its name in the tileset. "slope, mirrored", "slope, turned" and "slope, upside down" turn it. Nil takes it away. Without a layer it goes into the one that figures stand on. Gives whether anything changed
- `tiles.size()`: How wide and high a tile is in the world, or nil without a Tilemap
- `time.delta()`: Seconds since the last frame
- `time.now()`: Seconds since the game started
- `time.set_speed(speed)`: 1 is normal, 0.5 is slow motion, 0 stops everything
- `ui.focus([object])`: Chooses a button or slider for the arrow keys and gamepads, or none
- `ui.hovered()`: Whether the mouse is over a part of the interface, so that a click is not meant for the world behind it
- `ui.size()`: How many units wide and high the screen is, as X and Y. The shorter side always has 720. For menus that look different on wide and on high screens
- `ui.theme([name], [changes])`: Changes the theme of the whole interface: `ui.theme("Candy")`, or only some of it: `ui.theme(nil, { corner = 20 })`. The names are Midnight, Daylight, Candy, Terminal, Parchment and Contrast, and the fields those of a UiTheme
- `water.height(place)`: How high the surface of the water at a place is right now, with its waves, or nil where there is no water. For boats and swimmers

## Properties of objects

- `object.active`: Whether the object takes part in the game, with everything inside. If `false`, it is neither seen, heard nor touched, its scripts rest, and `find` does not find it
- `object.air_speed (read only)`: How fast an object with PlanePhysics flies, in meters per second
- `object.animation (read only)`: The name of the animation or state that is shown, or nil
- `object.animations (read only)`: A list of the names that `play` knows
- `object.arrived (read only)`: Whether an object with a NavAgent came to its goal
- `object.bank (read only)`: How far an object with PlanePhysics leans to the right, in degrees
- `object.car_speed (read only)`: How fast an object with CarPhysics drives, in meters per second. Below zero when it backs up
- `object.children (read only)`: A list of the objects that belong to it
- `object.choice`: Which option of a UiChoice is chosen, counted from 0
- `object.climb (read only)`: How fast an object with PlanePhysics gets higher, in meters per second. Below zero when it sinks
- `object.climbing (read only)`: Whether an object with `Climbing` holds on to something with `Climbable`
- `object.enabled`: Whether a UiButton can be pressed
- `object.forward (read only)`: Where it looks, with a length of 1
- `object.grounded (read only)`: Whether an object with a CharacterController stands on something, or one with CarPhysics or PlanePhysics on its wheels
- `object.held (read only)`: Whether the mouse or a finger holds this button or slider down
- `object.held_at (read only)`: Where the finger or the mouse is that holds this button, seen from its middle: X to the right and Y up, with 1 at its edges and more outside, or nil when nothing holds it. For a stick on a touch screen
- `object.hovered (read only)`: Whether the mouse is over this button or slider, or keys or a gamepad chose it. For buttons that show it in their own way
- `object.icon`: The name of a UiIcon, such as `"heart"`, or `""` for none
- `object.mass (read only)`: The mass in kilograms, or nil without a RigidBody
- `object.name`: The name from the editor
- `object.on`: Whether a UiToggle, such as a switch, a checkbox or a tab, is on
- `object.opacity`: 0 to 1, for an interface element and everything inside
- `object.parent`: The object it belongs to, or nil
- `object.picture`: Which picture of a Text2d is shown, counted from 0, if its text holds several
- `object.playing (read only)`: Whether the object's AudioSource makes a sound now
- `object.position`: The place inside its parent. Change it as a whole: writing to `position.x` only changes a copy
- `object.riding (read only)`: What an object rides, or nil
- `object.right (read only)`: The direction to its right, with a length of 1
- `object.rotation`: The rotation in degrees around X, Y and Z
- `object.scale`: The size along X, Y and Z
- `object.scroll`: How many units a UiScroll was moved
- `object.sliding (read only)`: How much the tires of an object with CarPhysics slide, from 0 to 1
- `object.spin`: The turning speed in degrees per second around X, Y and Z
- `object.stalled (read only)`: How far the wings of an object with PlanePhysics have lost the air, from 0 to 1. It is too slow, or its nose is too high
- `object.swimming (read only)`: Whether an object with `Swimming` is in water that is deep enough to swim. Its velocity then moves it up and down too
- `object.text`: What a UiText or a Text2d says
- `object.up (read only)`: The direction above it, with a length of 1
- `object.value`: How full a UiBar is, from 0 to 1
- `object.velocity`: The speed in meters per second along X, Y and Z
- `object.visible`: Whether an interface element and everything inside is shown
- `object.walking (read only)`: Whether an object with a NavAgent is on its way to a goal
- `object.way_left (read only)`: How many meters an object with a NavAgent still has to walk
- `object.world_position`: The place in the world, whatever its parent is
- `object.writing`: Whether the player writes in this UiField

## Functions of objects

- `object:animate(value, number)`: Sets a value that the rules in AnimationStates ask about. `speed`, `rise` and `grounded` are set by the engine if the object moves with physics
- `object:copy([position], [rotation])`: Adds another object like this one, with everything inside, and gives it. It has no parent. Its scripts begin anew with the values from the editor
- `object:destroy()`: Removes the object and everything that belongs to it, after all scripts have run
- `object:drive(throttle, steer, [handbrake])`: Drives an object with CarPhysics until it is told otherwise. The throttle goes from -1, brake and back, to 1, and the steering from -1, left, to 1, right
- `object:emit(on)`: Starts or stops the object's ParticleEmitter
- `object:fade(opacity, [seconds])`: Changes the opacity of an interface element and everything inside over some time, or 0.3 seconds: `panel:fade(0)`
- `object:fly(throttle, pitch, roll, [yaw], [flaps], [brake])`: Flies an object with PlanePhysics until it is told otherwise. The throttle goes from 0 to 1, pitch from -1, nose down, to 1, nose up, and roll and yaw, the rudder, from -1, left, to 1, right. Flaps go from 0, in, to 1, out. Roll and yaw also steer on the ground, where the brake works
- `object:get(component)`: A copy of a component's settings as a table, or nil if it has no such component
- `object:get_off()`: Ends what `ride` started, beside the animal
- `object:get_shader(name)`: A value of the shader file that the object's material names
- `object:keep()`: Keeps the object and everything inside when another scene is loaded
- `object:let_go([part])`: Ends what `reach` started, for one hand or foot or for all of them
- `object:look_at(place)`: Turns towards a place in the world
- `object:pause_walking(on)`: Stands still, or walks on to the same goal
- `object:play(animation, [options])`: Changes to an animation of the object or of what belongs to it. Does nothing if it is playing already. Options: `fade` in seconds, `speed`, `loop` and `restart`
- `object:play_over(animation, [options])`: Plays an animation on top of the current one, such as waving while walking. Options: `part` (only move this part of the model and what hangs on it), `fade`, `speed` and `loop`
- `object:play_toward(animation, x, y, [options])`: Changes to the pictures of an animation that look to where the object goes, for sprites made with 4 or 8 sides: `play_toward("run", 1, 0)` plays "run right". With 0, 0 it keeps looking to the same side. The name of a sprite without animations is "". Options: `speed`
- `object:push(impulse)`: Gives a body a single push. Heavier ones move less
- `object:reach(part, target, [options])`: Lets a hand or foot of a model with `Limbs` hold on to a place in the world or to an object, until `let_go`: `reach("Hand right", door)`. Options: `at` (where on the object, in its own space), `strength` (from 0 to 1) and `fade` (seconds until it is there)
- `object:remove(component)`: Takes a component away
- `object:ride(animal)`: Sits down on an object with `Mount`, such as a horse. The velocity that a script sets for the rider then moves the animal, until `get_off`
- `object:set(component, [changes])`: Changes some settings of a component, and adds it if it is missing: `object:set("PointLight", { intensity = 5 })`
- `object:set_force(force)`: Pushes a body all the time, until it is changed
- `object:set_shader(name, [value])`: Changes a value of the shader file that the object's material names, only for this object and everything inside it: `object:set_shader("fill", 0.5)`. Takes a number, a vector, a list of numbers, or for colors also `"#c2410c"`. Without a value it is as the material says again
- `object:set_variable(name, [value])`: Changes a variable of a script made of nodes on the object: `door:set_variable("is open", true)`
- `object:stop_over()`: Ends what `play_over` started
- `object:stop_walking()`: Ends what walk_to began, and what its NavAgent follows
- `object:teleport(place)`: Moves a body somewhere else without touching what is in between, and stops it
- `object:trigger(value)`: Sets off the rules in AnimationStates that wait for this trigger, for one frame
- `object:tune(options)`: Changes how the object's AudioSource sounds while it plays. `set` would start it from the beginning. Options: `volume`, `pitch`, `pan`, `paused`, and `restart`, which does start it from the beginning
- `object:turn(degrees)`: Turns by an angle around its own X, Y and Z
- `object:variable(name)`: What a variable of a script made of nodes on the object holds, or nil: `door:variable("is open")`. If several scripts have one of that name: `door:variable("lock.is open")`
- `object:walk_state()`: All about an object that walks, or nil without a NavAgent: a table with `walking`, `arrived`, `searching` while its way is worked out, `reachable`, `paused`, `crossing` while it is on a link, `goal`, the place it goes to, `left` in meters, `velocity`, and `points`, the corners that are still ahead
- `object:walk_to(target, [distance])`: Walks to a place or after an object, around walls and other figures, and stops `distance` meters before it. Then `on_arrive` is called. Uses the object's NavAgent, or gives it one
- `object:watch([target])`: Turns the head of a model with `Limbs` to a place in the world or to an object. Without a target, it looks ahead again

## In JavaScript and TypeScript

The same functions with their types. See [JavaScript](https://arealengine.com/docs/javascript.md). `Key` and the other short names stand for
names such as `"space"`, which code editors suggest.

```ts
find(name: string): Entity | null
findAll(name: string): Entity[]
findWith(component: string): Entity[]
platform(): "windows" | "macos" | "linux" | "android" | "ios" | "web"
quit(): void
spawn(what: string | ({ name?: string } & Record<string, unknown>), position?: Vector | null, rotation?: Vector | null): Entity
audio.music(sound: string, options?: { volume?: number; fade?: number; loop?: boolean }): void
audio.play(sound: string, options?: { volume?: number; pitch?: number; variation?: number; pan?: number; position?: Vector }): void
audio.setVolume(group: "music" | "effects" | "voice" | "interface", volume: number): void
audio.stopMusic(fade?: number): void
camera.draw(name: string): void
camera.mouse(): Vector | null
camera.pixels(): Vector
camera.ray(pixels?: Vector): { origin: Vector; direction: Vector } | null
input.axis(negative: Key, positive: Key): number
input.cursor(): Vector
input.direction(): Vector
input.dragged(): Vector
input.fixMouseJumps(on: boolean): void
input.key(name: Key): boolean
input.keyPressed(name: Key): boolean
input.keyReleased(name: Key): boolean
input.lockMouse(locked: boolean): void
input.mouse(button: MouseButton): boolean
input.mouseLocked(): boolean
input.mouseMoved(): Vector
input.mousePressed(button: MouseButton): boolean
input.mouseReleased(button: MouseButton): boolean
input.pad(button: PadButton): boolean
input.padAxis(axis: PadAxis): number
input.padPressed(button: PadButton): boolean
input.scroll(): number
input.touch(): boolean
loading.isReady(name: string): boolean
loading.progress(name?: string): number
loading.start(name: string): void
material.get(material: string, name: string): number | Vector | number[] | null
material.set(material: string, name: string, value?: number | Vector | number[] | string | null): void
melt.aim(weapon: Entity, place?: Vector | null): void
melt.blast(place: Vector, radius: number, power?: number): boolean
melt.fire(weapon: Entity): void
melt.gone(object: Entity): number
melt.heat(place: Vector, radius: number, heat: number, to?: Vector | null): boolean
melt.hold(weapon: Entity, on: boolean): void
melt.isHot(object?: Entity | null): boolean
melt.ray(origin: Vector, direction: Vector, distance?: number | null): { object: Entity; point: Vector; normal: Vector; distance: number } | null
melt.reset(object?: Entity | null): void
melt.target(weapon: Entity): { object: Entity | null; point: Vector; normal: Vector; distance: number; melts: boolean } | null
melt.temperature(place: Vector): number
nav.nearest(place: Vector, distance?: number | null, options?: { agent?: Entity; radius?: number; height?: number; step?: number }): Vector | null
nav.path(from: Vector, to: Vector, options?: { agent?: Entity; radius?: number; height?: number; step?: number }): { points: Vector[]; length: number; complete: boolean } | null
nav.random(place: Vector, distance?: number | null, options?: { agent?: Entity; radius?: number; height?: number; step?: number }): Vector | null
nav.ray(from: Vector, to: Vector, options?: { agent?: Entity; radius?: number; height?: number; step?: number }): Vector | null
nav.ready(): boolean
particles.play(effect: string, place: Vector, options?: { scale?: number }): void
physics.at(place: Vector): Entity[]
physics.near(place: Vector, radius: number, ignore?: Entity | null): Entity[]
physics.overlap(what: number | Vector, place: Vector, options?: { rotation?: Vector; mask?: number; sensors?: boolean; ignore?: Entity }): Entity[]
physics.raycast(origin: Vector, direction: Vector, distance?: number | null, ignore?: Entity | null): { object: Entity; point: Vector; normal: Vector; distance: number } | null
physics.raycastAll(origin: Vector, direction: Vector, options?: { distance?: number; mask?: number; sensors?: boolean; ignore?: Entity }): { object: Entity; collider: Entity; point: Vector; normal: Vector; distance: number }[]
physics.setGravity(gravity: Vector): void
physics.sweep(what: number | Vector, place: Vector, direction: Vector, options?: { rotation?: Vector; distance?: number; mask?: number; sensors?: boolean; ignore?: Entity }): { object: Entity; collider: Entity; point: Vector; normal: Vector; distance: number } | null
quality.auto(on: boolean): void
quality.frameLimit(): number
quality.get(): "lowest" | "low" | "medium" | "high" | "ultra"
quality.isAuto(): boolean
quality.part(part: QualityPart): QualityDetail
quality.resolution(): number
quality.set(name: "lowest" | "low" | "medium" | "high" | "ultra"): void
quality.setFrameLimit(most: number): void
quality.setPart(part: QualityPart, name: QualityDetail | "auto"): void
quality.textures(size: "auto" | "full" | "half" | "quarter"): void
save.read(name: string): any
save.write(name: string, value: unknown): void
scene.load(name: string): void
scene.name(): string
scene.restart(): void
sky.set(name: string): void
style.get(): "stylized" | "low poly" | "pixel art" | "ascii"
style.set(name: "stylized" | "low poly" | "pixel art" | "ascii"): void
terrain.add(place: Vector, radius: number, kind?: "auto" | "grass" | "sand" | "rock" | "earth" | "bare", rough?: number): number
terrain.changes(): string
terrain.depth(place: Vector): number | null
terrain.dig(place: Vector, radius: number, rough?: number): number
terrain.flatten(place: Vector, radius: number, seconds?: number): void
terrain.floor(place: Vector): number | null
terrain.isSolid(place: Vector): boolean
terrain.kind(place: Vector): "auto" | "grass" | "sand" | "rock" | "earth" | "bare" | null
terrain.paint(place: Vector, radius: number, kind: "auto" | "grass" | "sand" | "rock" | "earth" | "bare"): void
terrain.reset(): void
terrain.restore(changes: string): void
terrain.smooth(place: Vector, radius: number, seconds?: number): void
terrain.tunnel(from: Vector, to: Vector, radius: number, rough?: number): number
tiles.center(place: Vector): Vector | null
tiles.changes(): string
tiles.fill(from: Vector, to: Vector, tile: string | null, layer?: string): number
tiles.find(tile: string, layer?: string): Vector[]
tiles.get(place: Vector, layer?: string): string | null
tiles.isSolid(place: Vector): boolean
tiles.remove(place: Vector, radius?: number | null, layer?: string): number
tiles.reset(): void
tiles.restore(changes: string): void
tiles.set(place: Vector, tile: string | null, layer?: string): boolean
tiles.size(): Vector | null
time.delta(): number
time.now(): number
time.setSpeed(speed: number): void
ui.focus(object?: Entity | null): void
ui.hovered(): boolean
ui.size(): Vector
ui.theme(name?: string | null, changes?: Record<string, unknown>): void
water.height(place: Vector): number | null

object.active: boolean
object.airSpeed: number // read only
object.animation: string | null // read only
object.animations: string[] // read only
object.arrived: boolean // read only
object.bank: number // read only
object.carSpeed: number // read only
object.children: Entity[] // read only
object.choice: number
object.climb: number // read only
object.climbing: boolean // read only
object.enabled: boolean
object.forward: Vector // read only
object.grounded: boolean // read only
object.held: boolean // read only
object.heldAt: Vector | null // read only
object.hovered: boolean // read only
object.icon: string
object.mass: number | null // read only
object.name: string
object.on: boolean
object.opacity: number
object.parent: Entity | null
object.picture: number
object.playing: boolean // read only
object.position: Vector
object.riding: Entity | null // read only
object.right: Vector // read only
object.rotation: Vector
object.scale: Vector
object.scroll: number
object.sliding: number // read only
object.spin: Vector
object.stalled: number // read only
object.swimming: boolean // read only
object.text: string
object.up: Vector // read only
object.value: number
object.velocity: Vector
object.visible: boolean
object.walking: boolean // read only
object.wayLeft: number // read only
object.worldPosition: Vector
object.writing: boolean

object.animate(value: string, number: number | boolean): void
object.copy(position?: Vector, rotation?: Vector): Entity
object.destroy(): void
object.drive(throttle: number, steer: number, handbrake?: boolean): void
object.emit(on: boolean): void
object.fade(opacity: number, seconds?: number): void
object.fly(throttle: number, pitch: number, roll: number, yaw?: number, flaps?: number, brake?: boolean): void
object.get(component: string): any
object.getOff(): void
object.getShader(name: string): number | Vector | number[] | null
object.keep(): void
object.letGo(part?: string): void
object.lookAt(place: Vector): void
object.pauseWalking(on: boolean): void
object.play(animation: string, options?: { fade?: number; speed?: number; loop?: boolean; restart?: boolean }): void
object.playOver(animation: string, options?: { part?: string; fade?: number; speed?: number; loop?: boolean }): void
object.playToward(animation: string, x: number, y: number, options?: { speed?: number }): void
object.push(impulse: Vector): void
object.reach(part: string, target: Vector | Entity, options?: { at?: Vector; strength?: number; fade?: number }): void
object.remove(component: string): void
object.ride(animal: Entity): void
object.set(component: string, changes?: Record<string, unknown>): void
object.setForce(force: Vector): void
object.setShader(name: string, value?: number | Vector | number[] | string | null): void
object.setVariable(name: string, value?: any): void
object.stopOver(): void
object.stopWalking(): void
object.teleport(place: Vector): void
object.trigger(value: string): void
object.tune(options: { volume?: number; pitch?: number; pan?: number; paused?: boolean; restart?: boolean }): void
object.turn(degrees: Vector): void
object.variable(name: string): any
object.walkState(): { walking: boolean; arrived: boolean; searching: boolean; reachable: boolean; paused: boolean; crossing: boolean; goal: Vector | null; left: number; velocity: Vector; points: Vector[] } | null
object.walkTo(target: Vector | Entity, distance?: number): void
object.watch(target?: Vector | Entity | null): void
```

---

# 3D models

Crates, chests, doors, rocks, people and more are [built in](https://arealengine.com/docs/objects.md), and need no model.
For everything else there are models. They come in the glTF format: `.glb`, or `.gltf` with its other files. Blender
exports it with **File > Export > glTF 2.0**, and most model shops offer it.

To look at a model without a project:

```
cargo run -p real_demos --example show_model -- path/to/model.glb
```

## In the editor

1. Drop the file onto the **Assets** tab, or use **Import**. A `.gltf` and the
   files it refers to become one `.glb` in the `models` folder.
2. Drag the model from there into the scene.

![The editor with the models of a project below and one of them in the scene](https://arealengine.com/img/docs/models.webp "Models in the Assets tab, with a picture of each.")

When you export the model again over the file in `models`, the editor shows the
new version.

A model is one object in the hierarchy. Right-click it and choose **Unpack into
parts** to change, move or remove its parts. It then no longer follows the file.

The materials of a model belong to its file. To change one, unpack the model,
choose **Edit material** on a part, make a copy, and pick the copy as the
part's material.

## Models from words or a picture

**New model** at the top right, also under **File** and **Add**, offers three ways:

1. **Built in**: things, people, plants and vehicles that the engine makes from numbers.
   Type what you need, and click a picture to put it into the scene.
2. **Built by your assistant**: an AI such as Claude Code builds the model from parts.
   This is the usual way for everything that is not built in.
3. **AI model in URage Now**: a program on your computer makes it from a picture.
   Read [what the licenses say](#before-you-release-a-game) first.

![The window for a new model, with a street lamp that an assistant built, beside its low-poly version](https://arealengine.com/img/docs/new-model.webp "An assistant built this lamp from parts. It can be changed at any time.")

### Built by your assistant

1. Say what it is. A picture helps a lot: one from your computer, or an image of the
   project, where a right-click offers **Make a model of it…**. If URage Now runs,
   **Paint one from the words** makes one with Qwen-Image.
2. Choose how much detail it needs, how tall it is, and what shall move by itself, such
   as a lid or a wheel.
3. Click **Copy the request** and paste it to your assistant, which works in the open
   editor. If the project is not set up for one, the window does that with a click. See
   [Working with an assistant](https://arealengine.com/docs/assistant.md).
4. The window shows the model as soon as it is built, and again after every change. Tell
   your assistant what should be different, then choose **Put into the scene** or **Turn
   into 2D**.

The assistant uses the tool `model_build`: boxes with round edges, cylinders, balls,
turned shapes, tubes, outlines with holes, and cut-outs, each with its measurements,
color and material. It gets pictures from several sides next to yours, and corrects
what is off.

Three files are written into `models`: `lamp.glb`, `lamp_low.glb` for weak computers and
things far away, and `lamp.parts.json`, the list of its parts. Keep that one: with it, a
part can be changed months later. Pictures to build after are kept in the folder
`.references`. Neither the list nor the pictures get into an exported game.

What moves by itself is an object of its own inside the model. A script finds it by its
name, and turns it around its hinge or axle.

### With an AI model in URage Now

URage Now is a program of its own that makes pictures and 3D models on your
computer with ComfyUI. The engine works without it.

1. Describe one thing, or choose a picture of it on a plain background. An image
   of the project works too: right-click it and choose **Make a model of it…**.
2. Give it a name and choose how much detail it needs.
3. Choose **Paint the picture**, look at it, then **Make the model**, or
   **Another picture** if it is not right. **For my assistant** gives the picture to your
   assistant instead, which builds the model from parts.

URage Now paints the picture, builds the model and takes the light out of its
colors, makes a clean mesh with fewer faces, and a low-poly version. This takes
several minutes. You can close the window and go on working. In the end,
`models/name.glb` and `models/name_low.glb` are in the project, standing on their
zero point, and **Turn into 2D** or **Put into the scene** goes on from there.

- Only one thing is made at a time. If URage Now works on something else, the
  editor waits.
- **Cancel** stops the picture and the model at once. The two short steps after
  them come to their end first.
- If a step fails, the window says why. **Try again** goes on from there and
  keeps what is finished.
- The clean mesh needs QuadRemesher, set up in URage Now.
- The editor looks for URage Now at `http://127.0.0.1:4782`. The window shows the
  address when nothing answers, and only takes addresses of this computer. The
  environment variables `URAGE_API_BASE_URL` and `URAGE_API_TOKEN` work too.

This is for single things: a chest, a lamp, a tree, a figure. Put larger things
together from parts. Ground, hills, beaches and water are never made this way:
they need collisions and textures that repeat, so use [worlds](https://arealengine.com/docs/worlds.md) or
planes with a material.

An assistant does the same with `model_generate` and `model_generate_status`.

### Before you release a game

URage Now runs AI models made by others, and each has a license of its own. Some
also have rules for what comes out. Look at the license of the one that you use
**before** you fill a game with its results:

- **Hunyuan3D 2.0 and 2.1** (3D models): the results may not be used in the European
  Union, the United Kingdom and South Korea. This also counts for passing them on
  and showing them, so for every game that can be played there, sold or free. Above a million users a month, Tencent has to agree.
- **Qwen-Image** (pictures): Apache 2.0, with no limits by country. It says nothing
  about the pictures themselves.

What to look at:

- What counts is where you are **and** where your game can be bought or played. A
  game on Steam or on a website usually reaches all countries.
- It is not only about selling. A free game, a demo on a website and a public
  repository pass the models on as well.
- Does it help to clean a model up? Do not count on it. A new mesh, a low-poly version,
  clean textures and repairs by hand still start from the result, and the license of
  Hunyuan3D names changing it too. It does not say from when on a model counts as your own.
  Ask a lawyer if a game depends on it, or take a model without such a rule.
- A script that writes down all points and faces of a model, and builds it again from them,
  makes a copy. The license of the model stays.
- What does make a new model: a script with steps and measurements of its own, such as a box,
  six planks on each side, iron corners. This is what [your assistant](#built-by-your-assistant) builds. Do not
  have it copy a design that belongs to somebody else.
- Models that you make yourself or buy follow their own license. The trees, cars,
  planes, ships, grounds and shapes that the engine makes from numbers have no such limits.
- Read again before a release: licenses change with new versions. This is how we
  read the texts of [Hunyuan3D](https://github.com/Tencent-Hunyuan/Hunyuan3D-2.1/blob/main/LICENSE)
  and [Qwen-Image](https://github.com/QwenLM/Qwen-Image/blob/main/LICENSE) in December 2026, not the advice of a lawyer.

## Fewer triangles from afar

A model far away covers a few pixels, and most of its triangles are too small to
see. The engine makes up to three simpler versions of every model by itself while
the game runs, and shows one as soon as its surface differs by less than about a
pixel. There is nothing to set up. In a test with 1600 trees and barrels, this
left out seven of ten triangles, and the picture stayed the same to the eye.

Water, snow and ground keep all their points, because waves and trails move them.
Grass [thins out](https://arealengine.com/docs/landscape.md#large-meadows) instead. A low-poly version made by hand still helps: it can be much simpler,
and it gives a game its low-poly style.

## Cleaning up models made of parts

Something put together from many shapes has faces that nobody ever sees: the end
of a barrel inside its ring, the half of a wheel inside the wagon. They cost time
all the same. **Clean up…** takes them out and makes one mesh of all parts with
the same material. Where parts meet, faces are cut and get common corners, so a post
ends at the floor it stands in. Right-click objects in the hierarchy, or a model or
prefab in the assets.

![The window for cleaning up with a cannon made of many shapes, and its numbers before and after](https://arealengine.com/img/docs/clean-up.webp "The numbers are there before anything is changed.")

1. Choose what it is for. **A game** looks the same with few triangles, and
   leaves out cuts that are too small to see, such as where thin ropes cross. If
   cutting needs many more triangles, faces stay whole. **One
   closed shape** makes every cut, for 3D printing, for melting and for other
   programs. It often has more triangles. For the fewest triangles of all, turn off
   **Cut where parts cross** and **Close gaps along edges**.
2. Look at the numbers on the right: triangles, vertices and draw calls, before
   and after. They follow every choice.
3. Choose **Clean up**.

What matters stays:

- Objects become one. What they were is kept as the prefab `name original`, and
  undo brings them back.
- A model or prefab is never written over. The clean version is a new prefab,
  `name clean`, and its meshes are in `models/name clean.glb`. It uses the
  materials of the original, so keep that file too.
- Parts that do something stay objects of their own, and are cleaned by
  themselves: those with a body, a light, a script or another component, and those
  that an animation or a script names. The window lists them and says why.
- A part with nothing but a collider stays too, without its mesh, so everything is
  as solid as before.
- Corners in one place become one, except where color or light changes, such as at a
  hard edge: graphics cards need two there. Parts without a picture also forget where
  one would lie, which saves more. Turn off **Share more corners** if they get a
  texture later.
- What shows through glass, holes and open sides stays. A low-poly version is
  cleaned as well.
- Models with bones, waves or melting stay as they are.

Many copies of one mesh, such as a fence, are drawn together already. Clean up
one of them and use it often, instead of joining all.

The cars, ships and planes that the engine makes from numbers are cleaned by
themselves, in the background while the game runs. In a browser they are not.

In Rust, `real_engine::clean` does the same with meshes made by code:

```rust
use real_engine::clean::{clean_up, CleanUp, Part};

let (wood, iron) = (0, 1);
let parts = [
    Part::new(bed, wood),
    Part::new(barrel, iron).at(Mat4::from_translation(Vec3::Y)),
];
// One mesh for wood and one for iron.
let (meshes, report) = clean_up(&parts, &CleanUp::light());
```

## Low-poly versions and quality

A model named `tree_low.glb` next to `tree.glb` is the lighter version of the
tree. It is shown in the low-poly style. In the stylized look it shows only from
the **distance** set in its **LowPoly** component, and never at zero, because it
looks different: from afar, models get simpler versions of themselves instead.
Both files need the same number of parts.

The **Game** tab has a quality picker: Lowest, Low, Medium, High and Ultra show the
scene as a weaker or stronger computer would. **Auto** acts while the game plays
and stays below 50 pictures a second. First it draws a 3D picture smaller, down
to 60 percent of the usual width and height, and stretches it. Texts, buttons
and flat games stay sharp. After ten fast seconds it tries a larger picture
again, and waits longer each time that was too much. If a smaller picture is not
enough, or does not help, the quality steps down one level. Below 25
pictures a second it does not wait and steps down every few seconds. It never steps up by
itself, except in browsers on phones and tablets: there a game starts on Low with a
small picture, goes up to Medium and High while it stays fast, and down to Lowest if
it must. 2D games start with
the full picture there too, and only get smaller if the phone is too slow. **Details** shows how much is drawn now, and a resolution that you chose
there stays. Quality is a setting of the player's computer, so it is not saved with
the scene. Scripts read and change it with `quality.get()`, `quality.set(name)`,
`quality.auto(on)` and `quality.is_auto()`, and `quality.resolution()` tells how
much of the width and height is drawn.

**Details** next to it sets each part of the picture on its own: resolution,
antialiasing, shadows, water, snow, plants, ground, soft edges, corner shade, glow,
reflections, clouds and models. A part that was not set goes with the quality.
For a settings menu, scripts have `quality.part("shadows")` and
`quality.set_part("shadows", "low")`. The names of the settings are off, low,
medium, high and ultra, and `"auto"` lets the part go with the quality again.

| Part | What it changes |
| --- | --- |
| `resolution` | How much of the width and height is drawn: 50, 75 or 100 percent. Auto lowers it only when it was not set |
| `antialiasing` | Edges without stairs: off, a fast filter (low), four samples per pixel (high), or both and drawn larger (ultra). The qualities Low and Medium leave it off, High and Ultra use four samples |
| `shadows` | How sharp shadows are and how far they reach, or none |
| `water` | Ripples, foam, and the light that waves throw on the ground |
| `snow` | Bumps, cracks deep in the ice, and glitter |
| `plants` | How much grass is drawn, and how far away it [thins out](https://arealengine.com/docs/landscape.md#large-meadows) |
| `ground` | Stones that stand out, from high on, and from farther away with ultra |
| `soft edges` | Colors run into each other where things touch. Low with every quality, because finer ones cost a lot, and off with Lowest |
| `corner shade` | Darker corners, off or high |
| `glow` | Bright things shine over their edges, off or high. Off also skips the picture that keeps true light |
| `reflections` | Mirror images on water and polished things: off, medium (what is on the screen), high (also a true image of the largest flat mirror or water, and what is around the camera) or ultra (the same, finer) |
| `clouds` | How fine clouds are |
| `models` | How far away models keep all their triangles |

![The same scene on Low, Medium, High and Ultra quality](https://arealengine.com/img/docs/quality.webp "The same place on most of the levels. Lowest halves the picture, leaves out shadows and draws everything in a simpler way.")

**Images** next to it sets how large the images on models are: full, half or a
quarter of the width and height. A quarter needs a sixteenth of the memory. Auto
goes with the quality: a quarter on Low, half on Medium. It can change while the
game runs, with `quality.textures("half")` in a script, and the images follow
one after the other. Small images, pixel art and images for sprites and
interfaces keep their size.

### Images on the graphics card

Images on models are kept compressed on the graphics card: they take a quarter of
the memory, which matters most on phones and for large worlds. The files of the
project and of an exported game stay as small as they are, so nothing takes
longer to download. The engine compresses an image when a game shows it: first
the image appears as it is, and a moment later its compressed copy takes its
place in the background. Computers get BC7 and BC5, phones ASTC or ETC2. A card
that reads none of them keeps the images as they are.

These always stay exactly as they are:

- sprites, the interface, pictures of the sky, and pixel art
- images with fewer than 128 x 128 pixels, such as palettes
- images whose width or height cannot be divided by 4. Most textures have 512,
  1024 or 2048 pixels on each side
- images that a script draws into
- images that would lose too much. The engine measures that for each one

In a photo or a painted texture the difference is hard to find even up close. If
a chart or thin writing on a sign shows it, click the image or the model in the
content with the right mouse button and choose **Keep it exact**. **Compress
images** under **Project** turns it off for the whole game. Next to it is how
much memory the images in the view take, and how much compression saves.
`project.ron` keeps both as `compress_images` and `exact_images`.

## Stylized or low poly

A game can be drawn in two styles, and change between them while it runs:

- **Stylized**: soft shading, fine grass, rippling water. Every game starts
  with it.
- **Low poly**: flat facets, one color each. Models show their `_low` version
  from everywhere, blades of grass become tufts, and water gets large facets.
  Patterns of stylized materials and moving leaves are left out.

![Coin rush in the stylized and in the low poly style](https://arealengine.com/img/docs/styles.webp "The same game in both styles.")

`style.set("ascii")` draws the finished picture with colored letters, in 2D too, and leaves the interface as it is.
Scripts change it with `style.set("low poly")` and `style.set("stylized")`, and
`style.get()` says which one is on. The settings of Coin rush do it with two
buttons. In Rust it is the resource `ArtStyle`, and `SimpleMeshes` says which
mesh takes the place of another one.

On a web page the style is also the attribute `data-style` of the `<html>`
element around the game. Change it and the game follows, and the other way
round.

Pictures on materials stay as they are, so a model with a detailed picture
still shows it.

## Replacing objects

Right-click an object that was made from a model or prefab:

- **Replace with low-poly version** or **Replace with full version** swaps a
  model for its partner.
- **Replace with…** lists every other prefab and model of the project.
- **Replace all like this…** does the same for every object in the scene that
  was made from the same one. Undo takes it back in one step.

![A list of models with pictures, to choose what takes the place of an object](https://arealengine.com/img/docs/replace.webp "Replacing every rock of one kind.")

The object stays where it is, with its place in the hierarchy and the objects
inside it. It keeps its name, unless that was the name of the old model, then
it gets the new one. Components you added stay. Components that changed one of
the old prefab's own are left out, so the new one shows as it was made.

## Editing a prefab

Double-click a prefab under Assets, or choose **Edit prefab** in the inspector
or the right-click menu of an object made from it. The editor then shows the
prefab instead of the scene, with a blue bar on top and a blue frame around the
view. Everything works as in a scene, undo too.

- **Save prefab** (Ctrl+S) writes the file. Every copy shows the change, in all
  scenes.
- **Back** returns to the scene as you left it, unsaved changes included. If the
  prefab has unsaved changes, the editor asks first.
- A prefab inside the prefab opens the same way. The bar shows the path, and
  Back goes one step at a time.

A copy keeps what was changed on it alone. That counts for whole components: a
copy whose light you made red keeps its light, and follows the prefab in
everything else. Its place, turn and size are always its own.

A prefab cannot contain itself, not through another prefab either. Undo in the
scene does not take back a saved prefab: open it again to change it back. The
game cannot be played while a prefab is open. Models cannot be edited this way.

## Solid models

Add a **Mesh Collider** to the model, and everything it shows becomes solid.

| Shape | Use |
| --- | --- |
| Exact | Scenery: every triangle counts. Such a shape is hollow, so it does not suit things that move |
| Wrapped | Things with a Rigid Body: each part is wrapped tightly, without dents |

For characters, an ordinary Collider with a capsule works better.

## In scripts

A model can be used like a prefab:

```lua
local tree = spawn("tree", vec(3, 0, 5))
```

`find("Wheel")` finds a part by the name it has in the modeling program.

## What is read

Meshes, names, the hierarchy, bones, [animations](https://arealengine.com/docs/animation.md), vertex colors
and materials: color, metal and
roughness, bumps, shading, glow, cut-out and see-through materials. Only PNG and
JPEG images work.

Not yet: shape keys, lights and cameras. Files that were compressed with Draco or meshopt are
refused, so export them without compression.

---

# Things and figures

Crates, chests, doors, rocks, people and a crab are built in. Each is made from a
few numbers, so there is no model file to look for, and you change its size, colors
and wear like any other setting. The results are yours: use them in any game, free or
sold, in every country.

![Crates, a chest, a barrel, a door, a window, a torch and other things side by side](https://arealengine.com/img/docs/things.webp "Every thing here is a few numbers in the scene file")

## Add one

1. Press **Create** and open **Things** or **Figures**. **Plants** and **Vehicles** work the same way.
2. Click a picture. The thing stands on the ground in the middle of the view.
3. Change it in the Inspector. Only settings that change something for this kind are shown.

**Vary** in the Inspector picks another seed: the same thing with other grain, cracks
and stones.

![The editor with a chest and its settings](https://arealengine.com/img/docs/things-editor.webp "A chest with an open lid and gold in it")

## Things

| Kind | What `parts` and `bands` count | Moves |
| --- | --- | --- |
| `Crate` | Boards, battens | Lid |
| `Chest` | Boards, metal strips | Lid |
| `Barrel` | Staves, hoops | Lid |
| `Drum` | Stripe, ribs | |
| `Raft` | Logs, crossbars | |
| `Jetty` | Boards, posts | |
| `Trunk`, a bare tree | Branches | |
| `Rock` | Faces | |
| `Block`, a [platform](#platforms) | Rows, bricks or posts per row. 0 is as many as fit | |
| `IceBlock` | | |
| `Ruin`, a pillar with a broken ring | Its stones, fallen stones | |
| `Brazier`, a fire bowl | Legs, steps below them | |
| `Torch` | Prongs, rings | |
| `Door` | Boards, stones of the arch | Door |
| `Window` | Panes across, panes up | Shutters |
| `Spikes` | Spikes, 1 or 2 rows | They sink |
| `Domino` | Upper dots, lower dots | |
| `Coin` | Corners of the gem, pearls | |

These settings are in the component `Prop`:

| Setting | What it does |
| --- | --- |
| `kind` | Which thing it is |
| `seed` | Another number gives another one of its kind |
| `size` | Width, height and depth in meters. Boards and bricks keep their proportions, so set their number as well |
| `color`, `accent` | The main color, and the second one: metal, moss, hoops or dots |
| `parts`, `bands` | See the table above |
| `metal` | Corners, hinges and nails |
| `wear` | Chipped edges and scratches, from 0 to 1 |
| `moss` | Moss on stone, from 0 to 1 |
| `broken` | How much is missing, from 0 to 1. Crate, Chest, Barrel, Jetty and Ruin know it |
| `open` | From 0, shut, to 1, open |
| `filled` | Gold in a chest, water in a barrel, embers, or flowers at a window |
| `body`, `top` and what belongs to it, `join_…` | What a platform is made of and what lies on it, see [Platforms](#platforms) |
| `solid` | Other objects cannot pass. An open door lets them through |

A scene file needs only what differs from the usual, so `"Prop": (kind: Chest, open: 1.0)`
is a whole chest.

## Platforms

A `Block` is a platform of any size. Choose what it is made of and what lies on top. The same
toppings lie on a `Rock`, a `Jetty`, a `Raft`, an `IceBlock` and the foot of a `Ruin`.

![Blocks with different toppings, platforms of stone, earth, wood and ice, and in front a long platform with grass](https://arealengine.com/img/docs/toppings.webp "The platform in front is three blocks joined side by side")

| Setting | What it does |
| --- | --- |
| `body` | `Bricks`, `Stone`, `Earth`, `Wood` or `Ice`. Its color is `color`, and the color of the moss on it `accent` |
| `top` | `Bare`, `Grass`, `Snow`, `Sand`, `Earth`, `Moss`, `Slabs`, `Planks`, `Ice`, `Lava` or `Leaves` |
| `top_color` | Its color. Another topping starts with its own |
| `thick` | How thick it is, in meters. The block keeps its height |
| `hang` | How far it hangs down over the edges, from 0 to 1 |
| `uneven` | How different the drops and tongues at its edge are, from 0 to 1 |
| `litter` | What grows or lies on it: `Usual`, `Grass`, `Flowers`, `Pebbles`, `Leaves`, `Mushrooms`, `Icicles` or `Crystals` |
| `tufts` | How much of it, from 0 to 1 |
| `join_left`, `join_right`, `join_front`, `join_back` | No edge on this side, because another block goes on there |

Bricks, stones, slabs and boards are drawn, not built: pictures with bumps and depth lie on flat
sides, as on the ground. A wall takes as few triangles as a box, however large it is. In the
low poly look, bricks are thin plates in plain colors.

Bricks, grass and drops keep their size when the block grows, so stretch it with `size`
and not with the scale of the object.

To put a long platform together out of several blocks, give them the same height and
thickness, set them side by side, and switch on the joined sides, such as **Goes on right** on one
and **Goes on left** on the next. Left and right are as seen from above with the front, the blue
arrow, at the top.

Who walks there with `Footsteps` leaves prints in snow, sand and earth and raises what fits: blades of
grass, flakes or dust. Slabs, planks and bricks are hard, and lava is too.

## Doors and lids

Set `open` and the door swings there by itself, with its collision. This script opens a
door when the player comes near:

```lua
local Area = {}

function Area:on_touch(other)
	if other.name == "Player" then
		self.entity.parent:set("Prop", { open = 1 })
	end
end

return Area
```

In JavaScript it is `this.entity.parent.set("Prop", { open: 1 })`. The script belongs on a
child object of the door with a `Collider` that has `sensor` on and covers the area in
front of it. The child is needed because an object with a collider of its own does not get
those of the thing.

To let a crate fall, give it a `RigidBody`.

## Figures

![An explorer, a hiker, a farmer, a wizard, a child and a crab](https://arealengine.com/img/docs/figures.webp "People get their clothes, hair and hats from settings")

The component `Figure` has these kinds: `Person`, `Crab`, `Horse`, and `Chaser`, a ball with
spikes that hides behind an iron mask.

| Setting | What it does |
| --- | --- |
| `height` | In meters |
| `width`, `head` | How stout someone is and how large the head is. Usual is 1. For a crab, `head` is the size of its claws |
| `color`, `accent` | Skin or shell, and spikes or belly |
| `hair`, `hair_color` | `None`, `Short`, `Long`, `Tail` or `Curly` |
| `hat`, `hat_color` | `None`, `Cap`, `Straw`, `Pointed` or `Goggles`, whose glasses get the color |
| `eyes`, `freckles` | The color of the eyes, and spots on nose and cheeks |
| `shirt`, `sleeves`, `trousers`, `shoes` | Colors, and long sleeves |
| `boots` | Tall ones instead of shoes |
| `vest`, `scarf`, and `vest_color`, `scarf_color` | On or off, and their colors |
| `bag`, `bag_color` | `None`, `Backpack` or `Satchel` |

A figure stands on the ground at its object and looks along the blue arrow. It has no
collision of its own: put it below a player with a `CharacterController`, half the
player's height down.

Figures have bones and bring their movements. Add an `AnimationPlayer` or
`AnimationStates` whose `model` is the name of the kind:

```ron
"Figure": (hat: Straw, shirt: (0.2, 0.5, 0.3)),
"AnimationPlayer": (model: "Person", clip: "Walk", looping: true),
```

`Person` knows `Idle`, `Walk`, `Run`, `Jump`, `Cheer`, `Sit`, `Wave`, `Swim`, `Float`, `Climb`
and `Ride`. `Crab` knows `Idle`, `Walk` and `Snap`, and `Horse` knows `Idle`, `Walk`, `Trot`,
`Gallop`, `Jump` and `Graze`.

For a horse, `color` is its coat, `accent` its socks, `hair_color` its mane, `freckles` gives it
spots, and `vest` a saddle with reins, in `vest_color`, on a blanket in `scarf_color`.
[Someone can ride it](https://arealengine.com/docs/animation.md#swimming-climbing-and-riding).

How to switch between them is in
[Animation](https://arealengine.com/docs/animation.md).

## Save one as a model

**Save as model** in the Inspector writes the object as `.glb` into `models` of your
project, with its low-poly version `<name>_low.glb` next to it. Lids, doors and bones stay
parts of their own. Other programs such as Blender open the file. The object in the
scene stays as it is.

To put a model of your own in place of a thing or figure, right-click it and choose
**Replace with…**. It keeps its name, its place and its other components.

## Good to know

- Things with the same numbers share their shapes. Use three or four seeds for a field
  of rocks and turn them, instead of giving each its own.
- Each has a simple version, which the low-poly style shows, and which stands in from afar.
- Things are drawn with colors at their corners instead of pictures, so they add
  nothing to the size of a game.

In Rust, spawn a `Prop` or a `Figure` from the crate `real_props`:

```rust
commands.spawn((
    Prop { open: 1.0, ..Prop::of(PropKind::Chest) },
    Transform::from_xyz(4.0, 0.0, -2.0),
));
```

---

# 2D games

A 2D game is made of sprites: flat pictures that face the camera. This guide is
about how to give them depth, light and shadows, and how one game can have two
looks, smooth and pixel art.

[![A hut, a palm and barrels at night. A lamp moves past them, and their shadows turn with it](https://arealengine.com/clips/docs/lamp.webp "One lamp that moves. All shadows are made while the game runs.")](https://arealengine.com/clips/docs/lamp.mp4)

Choose **2D** in the hub to start with a camera that fits. The game
**Platformer** in [`crates/real_demos`](https://github.com/sysoutch/A-Real-Engine/tree/main/crates/real_demos)
uses everything described here.

## Sprites

Drag an image from the project into the scene, or add **2D > Sprite** and
choose its image. `size` is in meters. `region` shows only a part of an image:
`(0, 0, 0.5, 1)` is its left half, and `(0, 0, 4, 1)` repeats it four times.

What is in front is decided by the position's Z: higher is closer to the
viewer. Sprites that move and change their picture are part of the guide about
[animation](https://arealengine.com/docs/animation.md).

In a world seen from above, one walks behind a tree and in front of it. Give the
player and the tree the component **SpriteFoot** and the same Z: whoever stands lower
in the picture is then in front. `below` says how far below the middle of the object
its foot is.

## Pictures in a 3D world

Give a sprite the component **Standing**, and it stands in a 3D world like a figure made of
cardboard. It stands on its lower edge, turns to the camera, takes the light of the world and casts a
shadow that has its shape.

- **Turns** keeps it facing the camera. Without it, it stays as the object is turned, like a
  poster or a fence.
- **Lean** tilts it back when the camera looks down from above, from 0 to 1. With 0 it always stands
  upright, and with 1 it faces a camera above completely.
- `unlit` of the **Sprite** keeps it as bright as its picture.

**Sprite Moves** picks the pictures of a character as in 2D worlds, and `style.set("pixel art")` also
changes pictures that stand in 3D. In the game type [Hybrid](https://arealengine.com/docs/projects.md#hybrid) you can compare all of
that while you play.

## Depth

Three things make a flat scene deep:

- **Layers that move at different speeds.** Mountains hardly move when the
  camera walks past, hills a little more, and leaves close to the viewer move
  faster than the ground. Put each layer into an object with the component
  **Parallax**. Its `follow` says how much it moves with the camera, to the side and
  up: 0 stays with the level, 1 stays with the camera, and below 0 it is closer to the
  viewer than the level. In the scene, place it as it looks with the camera at 0, 0.

- **Air.** What is far away takes on the color of the sky. Give those sprites a
  paler `color`.
- **Something in front.** Grass, water or dark leaves with a higher Z than the
  player.

## Light

Add one of these from **Light** in the menu for new objects. All three are the
component `Light2d` with another `kind`:

| Object | What it does |
| --- | --- |
| **Lamp (2D)** | Shines in all directions, as far as its `range` |
| **Sun (2D)** | Shines on everything from one side. Turn the object to turn the light |
| **Surroundings (2D)** | The light that is everywhere. Low and blue makes a night |

As long as a scene has no such light, sprites are as bright as their images.
With the first one, only light makes them visible, so most scenes need
**Surroundings** as well. A sprite with `unlit` stays as it is: good for the sky,
the interface and anything that glows.

`layers` says how much Z may differ between a lamp and what it shines on. With a
small number, a torch does not light the mountains.

Up to 16 lights shine at the same time. If there are more, the ones that matter
least in the picture are left out.

![The editor with a lamp selected, its range drawn as a ring, and its settings in the inspector](https://arealengine.com/img/docs/lights-2d.webp "A lamp in the editor. The ring is its range.")

Scripts change lights like any other component:

```lua
local Torch = { flicker = 0 }

function Torch:update(dt)
    self.flicker = self.flicker + dt * 9
    self.entity:set("Light2d", { intensity = 1.4 + math.sin(self.flicker) * 0.1 })
end

return Torch
```

## Shadows

Objects with the component **Shadow2d** stop the light. Without a `size` it is
as large as the object's sprite. Give trees and figures a smaller one, or tick
`round`. **2D > Solid block** has it already.

Each light decides how its shadows look: `shadows` is how dark they are,
`softness` how blurred their edges get farther away, and `shadow_length` how far
they reach. `glow_depth` is how deep light enters the thing itself, so that the
top of the ground is lit and the inside is dark.

[![A stone floor from above with a crate in the middle and a barrel, a chest and a crab around it. A lamp circles the crate, and all shadows turn with it](https://arealengine.com/clips/docs/lamp-circle.webp "One lamp that circles a crate. The shadows and the lit sides turn with it.")](https://arealengine.com/clips/docs/lamp-circle.mp4)

This lamp has `shadows` at 1, `softness` at 0.2 and a script that moves it in a circle:

```lua
local Circle = { time = 0 }

function Circle:update(dt)
    self.time = self.time + dt
    self.entity.position = vec(math.cos(self.time) * 3.4, math.sin(self.time) * 2.6, 1)
end

return Circle
```

## Pictures that light can shape

A flat picture gets brighter as a whole. With a **normal map** next to it, light
knows where every spot of the picture faces, and a lamp on the left lights the
left side of a barrel. The engine finds it by its name:

| File | What it is |
| --- | --- |
| `barrel.png` | The colors, best without light and shadows painted in |
| `barrel_normal.png` | Where each spot faces |
| `barrel_pixel.png` | The same picture in pixel art |
| `barrel_pixel_normal.png` | A normal map for the pixel art. If there is none, the other one is used |

![A hut three times: its colors, its normal map and its pixel art](https://arealengine.com/img/docs/maps-2d.webp "The colors, the normal map and the pixel art of a hut.")

## Pixel art, or both

If a game is only pixel art, tick **Pixel art** in the project's settings. All
images keep their hard edges then.

If it should have both looks, put a `_pixel` version next to each image. It may
have any number of pixels, since the size in the scene is in meters. Then a
script, such as a button in the menu, changes the look of the whole game:

```lua
style.set("pixel art")
style.set("stylized")
```

![The same scene in both looks](https://arealengine.com/img/docs/looks-2d.webp "Stylized and pixel art. Lights and shadows follow the size of the pixels.")

Images without a `_pixel` version stay as they are. On a web page the look is
also the attribute `data-style` of the `<html>` element.

## Pictures from 3D models

The pictures of the platformer are photos of 3D models. That way they all have
the same light, any angle can be taken again, and normal maps come for free.
The editor does the same with every object of your game: a model, a prefab, or
something in a scene with all that is inside it, also cars, ships and trees that
the engine makes itself.

![The menu of an object in the hierarchy, with Turn into 2D](https://arealengine.com/img/docs/sprite-menu.webp "Any object of a scene can become a sprite.")

Right-click an object in the hierarchy or in the scene, or a model or prefab in
the assets, and choose **Turn into 2D…**. In the assets, **Add > Turn something
into 2D…** shows all of them to choose from. Lights, cameras, sounds, scripts and
physics are left out. The left side shows the result while you change it:

![The window for a sprite, with the smooth picture, the normal map and the pixel art](https://arealengine.com/img/docs/sprite-recipe.webp "A truck from a scene, as a smooth picture, a normal map and pixel art.")

- **Object**: which side is seen (drag the picture to turn it), whether the game
  looks from the side, at an angle or from above, how tall it is in the game, and
  how much is cut off at the bottom, such as the trunk of a bush.
- **Movement**: one picture, a full turn such as for a coin, or animations, each
  with its own number of pictures. Scripts start them by name. Prefabs also have
  **Moving ahead**, which rolls wheels and turns propellers, and **Swaying** for
  trees in the wind and ships on the waves. **4 sides** and **8 sides** make all of
  that for every direction, see below.
- **Look**: the smooth picture, pixel art or both, how many pixels a meter has,
  a tint, and how much light and shadow is painted into the picture. With 0,
  only the 2D lights of the game give it shape.
- **Pixel art**: pixels per meter, the colors, brightness, and the dark line
  around it. Use the same pixels per meter for the whole game.

**Make images** writes `images/hero.png`, `hero_normal.png`, `hero_pixel.png` and
`hero_pixel_normal.png`, and the prefab `sprites/hero.prefab.ron` with its size
and animations set up. **Put into the scene** adds that prefab.

If you came from an object of the scene, there is also **Put in its place**. The
sprite then stands where the object is, as large as it is, and faces the camera of
a 2D game. It keeps the name and the scripts. What only works in 3D goes, such as
physics, and the window says what that was. Undo brings the object back.

The settings are kept in `sprites/hero.sprite.ron`. When the model, the prefab,
one of its materials or a setting changes, the assets show the sprite as outdated
until its images are made again. With **Automatic** switched on, that happens on
its own. Scenes follow, because they use the prefab, and what you added to the
prefab stays. An image that you painted on is never replaced without asking.

An object that is no prefab or model of its own is saved as a copy beside the
recipe, `sprites/hero 3D.prefab.ron`. The pictures follow this copy, not the object
in the scene. After changing the object there, choose **Copy it again**.

### To all sides

![A figure that runs to eight sides, smooth and in pixel art](https://arealengine.com/img/docs/sprite-sides.webp "One recipe with 8 sides. Each side has all pictures of the animation.")

Games that are seen from above or at an angle need every animation to several
sides. Choose **4 sides** or **8 sides**, and turn the object until it looks at
you: that is **down**. The arrows below the picture show the others. An animation
`run` becomes `run down`, `run right`, `run up left` and so on, and
`play_toward` chooses the one that fits:

```lua
local Hero = { speed = 4 }

function Hero:update(dt)
    local x, y = input.axis("a", "d"), input.axis("s", "w")
    local moves = x ~= 0 or y ~= 0
    -- With 0, 0 the hero keeps looking to the same side.
    self.entity:play_toward(moves and "run" or "idle", x, y)
    if moves then
        self.entity.position = self.entity.position + vec(x, y, 0):normalized() * self.speed * dt
    end
end

return Hero
```

The steps go on when only the side changes. A sprite without animations has clips
that are named `down`, `right` and so on. For it, the name is empty:
`self.entity:play_toward("", x, y)`.

### Palettes

![A truck smooth, with its own colors, and with different palettes](https://arealengine.com/img/docs/sprite-palettes.webp "Smooth, automatic colors, PICO-8, and Commodore 64, Night and Game Boy with a pattern.")

With **Automatic**, the pixel art gets the colors that fit it best, as many as you
want. With a fixed palette, everything in a game has the same few colors:

- **Ready-made** ones are in the list, such as PICO-8, Game Boy or Meadow.
- **From a file or picture…** takes the colors from any picture, or from a palette
  file (`.hex`, `.gpl`, `.pal` or a list of colors in a `.txt`).
- **Keep these colors as a palette** saves those of this sprite, so that others can
  use them.

Own palettes are in the folder `palettes` of the project. When one changes, the
sprites that use it are outdated.

**Mix colors** lets two colors take turns where the palette has none between them,
like a chess board, in a regular pattern, or scattered. Scattered is softest, but
flickers in animations. **Calm** takes away single pixels that only disturb.

### More

No model yet? **New model** offers what is built in, and has your assistant build the
rest from words or a picture. **Turn into 2D** goes on from there. See
[3D models](https://arealengine.com/docs/models.md#models-from-words-or-a-picture).

An exported game contains only the images. Models, prefabs and materials that are
only there for the pictures stay out.

An assistant does the same with `sprite_set`, `sprite_make` and `sprite_get`.

## Worlds made of letters

`games/glyph_mine` is a small game in which everything is made of letters: the
rock, the hero and the enemies, the flames and the sparks, and also the hearts, the
menus and the sliders. Open it in the editor, or
play it with `cargo run -p real_runtime -- games/glyph_mine`.

![A mine made of letters, with torches, a hero, a gem and a crab](https://arealengine.com/img/docs/letters.webp "Glyph Mine. Lamps shine on letters as they do on images.")

Text in the world is the component **Text2d**. **2D > Text (2D)** adds a line to
read, such as a name over a door, and **2D > Letter picture** a small figure to
start from. The letters stay sharp however close the camera is.

- **size** is how high a line is, in meters.
- **column** gives every letter a place of the same width, 0.5 for half as wide as a
  line is high. That is what keeps the rows of a picture in order. With 0, letters
  are as wide as the font wants, which is easier to read.
- **colors** is laid out like the text, with a sign for each letter: `0` to `9`, then
  `a` to `z`, are the colors of the **palette**. The object's **color** is
  multiplied with them, and may be brighter than 1.
- **backing** hides what is behind the letters, so that a figure does not mix with
  the floor. Spaces hide nothing. A no-break space hides and draws nothing, for dark
  spots.
- **unlit** keeps the colors wherever the light is, for things that glow.

For a figure that moves, write its pictures below each other in one text. **rows** is
how many lines one of them has, and a script chooses:

```lua
self.entity.picture = 2
self.entity:set("Text2d", { mirrored = true }) -- looks to the other side
```

A whole wall, or the rock of a whole level, can be one object. Only the letters that
the camera sees are drawn.

Particles can be letters too: draw some in a grid on one image, and give the effect a
**flipbook** that plays a random frame. In the interface, **UiText** has the same
`colors` and `palette`, and the font `monospace`.

Buttons and sliders can be text as well. Give **UiButton** colors with an alpha of 0,
also its **focus color**, and let a script write how the button looks. `object.hovered`
is true while the mouse is over it, or while keys or a gamepad chose it:

```lua
local play = find("Play")
play.text = play.held and ". Play ." or play.hovered and "> Play <" or "[ Play ]"
```

A **UiBar** hides its own look the same way, with **color**, **knob color** and
**focus color**. `games/glyph_mine/scripts/ascii.lua` draws the frames, buttons,
sliders and large words of the game, and `spray.lua` its fire and sparks.

To turn an image into letters, use the tool Image To Ascii of URage Now, or any other
that gives plain text. `games/glyph_mine/art/README.md` tells how the art of the game
was made.

### A whole game as ASCII

Any game, 2D or 3D, can also be shown as letters while it plays, without changing anything in it:

```lua
style.set("ascii")
```

Each letter stands for a small part of the finished picture and has its color. Bright parts get thick letters, and
lines follow the edges of things. The interface stays as it is, so that it can be read. The game type
[Hybrid](https://arealengine.com/docs/projects.md#hybrid) has it as one of its looks.

## Levels painted with tiles

[![In the editor, ground, a slope and planks are painted with tiles. Then the game starts, and the player runs over them](https://arealengine.com/clips/docs/painting.webp "Painted and played. Grass, corners and edges come by themselves.")](https://arealengine.com/clips/docs/painting.mp4)

Add **2D > Tilemap**, and the panel for painting opens. The new map comes with a
tileset: a meadow with grass, stone, slopes, planks, water and plants, smooth and as
pixel art. The preset **Jump and run** in 2D stands on such a map. Select its object
**Level** and choose the brush in the toolbar (`T`) to paint on it.

- **Pencil** (`1`) paints with the chosen tile, up to nine tiles wide (`[` and `]`).
- **Rectangle** (`2`) fills from one corner to the other. `Esc` stops it.
- **Fill** (`3`) changes all the same tiles that hang together, or fills a closed room.
- **Eraser** (`4`) takes tiles away. So does every other tool while you hold `Ctrl`.
- **Pick** (`5`, or hold `Alt`) takes the tile and the layer under the mouse.
- `X` mirrors the tile and `C` turns it. Each stroke is one step for undo.

A map has **layers**. In a new one, tiles on **Ground** are solid, **Behind** is for
walls and plants, and **In front** covers the player. The sliders next to a layer change
its depth, its color, and whether it is solid or holds up light. The eye hides it.

Solid tiles next to each other become one shape, so nobody gets stuck between two of
them. The button at the end of the tools shows these shapes. Through planks one can jump
up and then stand on them. [Lights](#light) shine on tiles, and solid ones throw shadows.
Only what the camera sees is drawn, so a map may have a million tiles.

### Your own tiles

Put an image with tiles into the project, and choose **Make a tileset** in the menu of its
file. Say how large a tile is, and the **rim** and the **gap** if there are some between
them. Then click a tile and give it a name:

![The window for a tileset: its image with a grid, and next to it what the chosen tile does](https://arealengine.com/img/docs/tileset.webp "What a tile is and does. Tiles without a name can be painted too, but do nothing.")

- **Solid** is one of: only a picture, solid, jump up through it, or a slope with two heights.
- **Edges** let a tile choose its shape by its neighbors. **By itself, from 5 cells** needs the
  least drawing: next to each other are the tile alone, one with its left and right edge,
  one with its upper and lower edge, one with four inner corners, and one without edges.
  There are also 16 cells, by the sides, and all 47 shapes.
- **Goes with** names other tiles that count as the same, such as slopes in grass.
- **Pictures** are the frames of a movement, next to each other. **Looks** are below each
  other, and every place gets one of them.
- **Glows** keeps it bright without a light.

`x_normal.png` and `x_pixel.png` belong to the image `x.png`, as for [sprites](#pixel-art-or-both).

### Tiles in scripts

Scripts ask for tiles at places in the world and change them. With this one on the player,
`E` breaks the bricks in front:

```lua
local Hammer = {}

function Hammer:update()
    if not input.key_pressed("e") then
        return
    end
    local place = self.entity.position + vec(1, 0, 0)
    if tiles.get(place) == "brick" then
        tiles.remove(place)
        particles.play("explosion", tiles.center(place), { scale = 0.4 })
    end
end

return Hammer
```

`tiles.set` puts a tile somewhere, `tiles.fill` fills a rectangle, and `tiles.find("crystal")`
gives all places of a tile, for things that are painted into the level. The map in the
project never changes by that. To keep what a player broke, write it into the saved game:

```lua
save.write("broken", tiles.changes())

-- When the game starts the next time:
local broken = save.read("broken")
if broken then
    tiles.restore(broken)
end
```

The map is a small text file in `levels`, and the tileset one in `tiles`. Both are good to
read in git.

---

# Animation

## Characters and other models

[Import the model](https://arealengine.com/docs/models.md) and drag it into the scene. If its file has
animations, the model gets an **Animation Player**. It starts with the animation
that has "idle" in its name, or with the only one there is.

| Field | Meaning |
| --- | --- |
| Clip | The animation to play, such as `Run` |
| Model | The file whose animations can be named without it |
| Speed | 1 is normal, 2 is twice as fast, -1 is backwards |
| Looping | Start again at the end |
| Fade | Seconds to change from one animation to the next |
| Paused | Stand still |

Models move while you edit. The button with the running person,
at the upper right of the scene, turns that off.

[![Figures side by side: standing, walking, running, jumping, cheering and sitting](https://arealengine.com/clips/docs/movements.webp "The animations of the figure that 3D projects come with.")](https://arealengine.com/clips/docs/movements.mp4)

Animations fit every model whose parts have the same names. So a file can hold
only animations, and be used by many characters. Choose such a clip with the name
of its file, such as `models/dance.glb#Dance`.

## In scripts

```lua
self.entity:play("Run")
self.entity:play("Jump", { fade = 0.1, loop = false })
self.entity:play_over("Wave", { part = "Arm left" })  -- while it keeps running
self.entity:stop_over()
print(self.entity.animation, #self.entity.animations)

function Hero:on_animation_end(name)
	if name == "Jump" then
		self.entity:play("Idle")
	end
end
```

These also work on an object whose model is one of its children. Calling `play`
every frame is fine, because it does nothing if that animation is playing
already.

## Rules instead of scripts

**Animation States** next to the Animation Player switches animations by rules.

- **States**: each shows the clip with its own name, or those in its list. With
  several clips, the value called **Blend by** mixes them: `Walk` at 1.5 and `Run`
  at 6 show something in between at 3. The first state is the start.
- **Transitions**: from one state to another, or from any state if **From** is
  empty. All conditions must be true. **At end** also waits for the end of the
  animation. The first transition that fits is used.

![The Animation States of a hero in the inspector, with states and transitions](https://arealengine.com/img/docs/states.webp "States and transitions in the inspector.")

A condition compares a value (**Above**, **Below**) or waits for a trigger
(**Triggered**). If the object, or one it belongs to, moves with physics, these
are known already:

| Value | Meaning |
| --- | --- |
| `speed` | Meters per second along the ground. That of a platform it stands on does not count |
| `rise` | Meters per second upwards |
| `grounded` | 1 on the ground, 0 in the air. Only with a Character Controller |

Scripts can add their own. A value that was never set fits no condition.

```lua
self.entity:animate("tired", 0.7)
self.entity:trigger("attack")
```

With Animation States, `play` goes to the state with that name.

[![A figure goes from standing to walking, running and jumping, while a label shows its speed and state](https://arealengine.com/clips/docs/rules.webp "The rules at work: only the speed of the figure changes.")](https://arealengine.com/clips/docs/rules.mp4)

`games/coin_rush` shows all of this: open it in the editor and select `Hero`.

## Hands and feet that reach

Animations do not know what is around someone. Add **Limbs** to the object with the
Animation Player, and the feet stand on steps and slopes instead of in them. That works
for figures from the Create menu and for models with usual names for their bones, such as
those from Mixamo.

Hands and feet can also hold on to something, and the head can look at it:

```lua
local body = find("Figure")
body:reach("Hand right", find("Lever"))
body:reach("Hand left", find("Box"), { at = vec(-0.3, 0.5, 0) })
body:watch(find("Lever"))
body:let_go()
body:watch()
```

`at` is a place on the object, in its own space. The hand goes along when the object
moves. `strength` and `fade` make it softer. If something is held all the time, such as a
steering wheel, set it under **reach** of Limbs, without a script. This only shows while the
game runs, not in the scene view.

## Swimming, climbing and riding

These need a player with a Character Controller, and no other script than the one that
walks: the velocity that it sets then means something else.

| Component | What it does |
| --- | --- |
| `Swimming` | In water that is deep enough, the player floats, and swims where they walk to. A velocity upwards leaps out, and one downwards dives |
| `Climbing` | Walks up and down what has a `Climbable`, and pulls the player over the edge at the top. A jump lets go |
| `Climbable` | On a wall or a ladder with a collider. `rungs` says how far apart they are, so that hands and feet find them. Turn `sideways` off for a ladder. Rungs of a ladder need no collider of their own |
| `Mount` | On an animal with a Character Controller, such as the "Horse to ride" from the Create menu. It has its own top speed, and turns and gets faster more slowly than people |

Getting on and off takes a script:

```lua
function Player:update()
	if not input.key_pressed("e") then
		return
	end
	local horse = find("Horse to ride")
	if self.entity.riding then
		self.entity:get_off()
	elseif (horse.position - self.entity.position):length() < 2.5 then
		self.entity:ride(horse)
	end
end
```

The hands of the rider hold the reins and their feet stand in the stirrups if the model has
Limbs. Scripts can ask for `swimming`, `climbing` and `riding`, and the rules in Animation States know
the values `swimming`, `climbing`, `climb_speed` and `riding` too. A `Person` brings the
animations `Swim`, `Float`, `Climb` and `Ride`. The players of new 3D projects can
do all of this already: C dives and Space jumps.

## Sprites

Put the pictures side by side into one image, in rows of the same size. Add a
**Sprite Animation** to an object with a Sprite, and set how many columns and rows
the image has. Each clip has a name, the number of its first picture (counted from
0, row by row), how many pictures it has, and how many are shown per second.

![Eight pictures of a turning coin in one row](https://arealengine.com/img/docs/sheet.webp "One image with eight pictures: 8 columns, 1 row.")

[![The editor with a coin that turns in the scene, and its Sprite Animation in the inspector](https://arealengine.com/clips/docs/sprite.webp "The same image as a Sprite Animation.")](https://arealengine.com/clips/docs/sprite.mp4)

`play`, `animation`, `animations` and `on_animation_end` work the same way.
`fade` and `loop` do not apply, because each clip has its own setting for looping.

With **Sprite Moves** next to it, a figure needs no script for its pictures: it shows
`idle` while it stands, `run` while it moves and `jump` while a character is in the air.
Other names are set in the inspector. If its clips have sides, such as `run left` and
`run up`, it turns to where it goes. If they have none, it is mirrored when it goes to the
left, so draw it looking to the right. This works however the object moves: by
physics, by a script or by finding its way, also if the sprite is a part of what moves.

## Not yet

Shape keys (often used for faces), and moving a character by the movement inside
its animation. Export animations "in place".

---

# Landscapes

Water, snow and ice, grass and ground are surfaces that a material can have. They
need no textures. To see them all:

```
cargo run -p real_engine --example shaders
```

Fly with WASD, Q and E and the right mouse button. The number keys jump to places
worth seeing, such as the view from below the water.

For caves, cliffs and ground that players dig in, see
[Ground to dig in](https://arealengine.com/docs/terrain.md).

In the editor, make a material with **New material** and pick its **Surface**.
In code, start from `Material::water()`, `Material::snow_ice()`,
`Material::grass()` or `Material::ground()`. A surface for a [cartoon
look](#cartoon-look) is `Material::toon(color)`.

![A meadow with tall grass, bushes and pines next to a pond, with snowy hills behind](https://arealengine.com/img/landscape.webp "All of these surfaces in one place. You can fly through it in the browser.")

## Ground

Fine detail on the floor of a landscape: turf with short strokes, and bare earth
with grains, cracks and pebbles.

- With a **Texture**, the picture says what grows where. Greenish and yellowish
  places get turf, brownish and gray ones bare earth. The picture can be small
  and blurred, because the detail is drawn on top of it.
- Without one, **Color** is the turf, **Earth color** the earth, and **Bare
  patches** says how much of the ground is earth.
- **Detail size** makes everything larger or smaller. **Bumps** and **Pebbles**
  set how rough it looks.

![A hill with turf on it and patches of bare earth with cracks and pebbles](https://arealengine.com/img/docs/ground.webp "Turf and bare earth on a hill.")

## Paths and roads

**Create > Paths** has a footpath, cobblestones, gravel, sand, snow, a road with
white lines and a pavement. Each is one object with the component `Pathway`, and
lies on whatever ground is below it: hills, shaped ground, a flat plane.

![The same paths on hills, once stylized and once in low poly, with stones, grass, snow and ice along their sides](https://arealengine.com/img/docs/paths.webp "Every surface in both looks. In low poly the stones and slabs are real shapes in plain colors.")

Select a path to change it in the scene view:

- Drag a white point to move it. The path follows the ground.
- Drag a plus to add a point there, or to make the path longer at its ends.
- Click a point and press **Delete** to take it away. One undo brings it back.

![The editor with a selected path: white points on it, and a plus between them and beyond both ends](https://arealengine.com/img/docs/path-points.webp "Points of a path in the scene view.")

| Setting | What it does |
| --- | --- |
| **Surface** | Earth, concrete, asphalt, cobblestones, gravel, sand, snow or ice |
| **Sides** | Nothing, stones, cobblestones, grass, dirt, snow or ice along both sides |
| **Lines** | White dashes in the middle of a road, or also a line along each side |
| **Smooth** | Round bends. Without it the path goes straight from point to point |
| **Closed** | Leads back to its first point, for a race track or around a pond |
| **On ground** | Without it the path stays at the height of its points, such as on a bridge |
| **Layer** | Where two paths cross, the higher number lies on top |

Grass that grows on shaped ground leaves a path free by itself. Paths are only
something to look at: the ground below them is what players walk on. In code,
spawn a `Pathway` from the crate `real_paths`:

```rust
commands.spawn(Pathway {
    surface: Road::Cobblestones,
    sides: PathSide::Stones,
    ..Pathway::new([Vec3::ZERO, Vec3::new(8.0, 0.0, 3.0), Vec3::new(15.0, 0.0, 0.0)])
});
```

## Paths painted into the ground

Pick a **Path** on a ground material: straight, a bend or a crossing. It goes
through the whole square, and **Path width** says how much of it the path takes
up. Squares with the same width fit together. **Create > Path tiles** has
ready pieces of 8 by 8 meters, which suit games on a grid. With a **Texture** instead, every brown or gray place in
the picture is a path, and the picture's alpha says where the road is laid.

Then choose two things. Every road goes with every edge:

| Road | Path edge |
| --- | --- |
| Earth, concrete, asphalt, cobblestones, gravel, sand, snow, ice | Soft, stones, cobblestones, grass, dirt, snow, ice |

- Concrete with an edge of dirt is a road in a field: grass, then loose soil,
  then concrete.
- Earth with an edge of snow is a track in spring.
- For a railway, take gravel and put **Railway track** or **Railway bend** from
  the same menu on top.

![Pieces of road: concrete with dirt, earth between snow, cobblestones in grass, sand between stones](https://arealengine.com/img/roads.webp "Some of the roads and edges.")

**Edge width** is in meters. In code:

```rust
Material::ground()
    .with_path(PathShape::Straight, 0.32)
    .with_road(Road::Concrete)
    .with_path_edge(PathEdge::Dirt, 0.6)
```

`Mesh::railway` lays rails along any line. To see many roads at once:
`cargo run --release -p real_engine --example roads`.

**Create > Path edges** has the same six edges as solid things, 4 meters long and
with the path at their positive Z side. Use them where stones or a bank of snow
should stand out. In code, `Mesh::path_edge` lays them along any line.

## Relief

Close to the camera the ground looks deep, although it is flat: stones hide what
is behind them and throw small shadows, and blades of turf stand up. **Bumps** on
the material says how much, and **Relief** in the scene's environment does it for
everything.

![Cobblestones from close up that hide and shade each other](https://arealengine.com/img/docs/stones.webp "Cobblestones from close up. The ground is flat.")

Normal materials can do the same with a **Height texture**, where white is high.
**Depth** says how far black lies below the surface, in meters. Bumps come from
it too, unless the material has a **Bump texture** of its own.

![A brick wall whose bricks stand out from the mortar and shade it](https://arealengine.com/img/docs/wall.webp "A flat cube with a height texture of bricks.")

Relief shows with **ground** on High or Ultra quality, and not in the low-poly style. Browsers
without WebGPU show the ground without it. It is painted, so the outline of things stays straight and nothing collides with it.

## Soft edges

Where two things touch, their colors run into each other a little: a rock into
the sand, a step into the street. **Soft edges** in the scene's environment is how
far, in meters, and zero turns it off.

Every quality but Lowest shows them on low. Finer ones look softer and cost more
than most other parts of the picture. Choose them in the **Game** tab under
**Details**, or in a script with `quality.set_part("soft edges", "high")`. The choices are off, low,
high and ultra. The low-poly style never has them.

To keep one thing hard, give it an **Edge blend** component with the amount 0. It
also counts for everything inside the object. Characters that move are hard on
their own.

## Grass

Use it with a mesh of blades from `Mesh::grass`.

- **Color from ground** takes the color of each blade from a picture of the
  ground seen from above, set as **Texture**. Use the same picture as the ground
  below, and the meadow turns yellow where the ground is dry and stops looking
  like one green carpet. **Ground image width** is the width of the square that
  the picture covers, around the place of the grass object.
- **Hue variation** gives every clump and every blade a slightly different hue,
  more towards yellow than towards blue.
- **Bending** makes blades lie down around anything that has a `Presence`
  component. Add one to the player, with a radius a little wider than the
  player. The eight nearest to the camera count.
- **Wind strength**, **Wind speed** and **Color variation** are as before.

[![A figure walks through tall grass, which lies down and stands up again](https://arealengine.com/clips/grass.webp "Grass bends around a `Presence`.")](https://arealengine.com/clips/grass.mp4)

For grass in some places only, use **Create > 3D > Grass tufts**, or
`Mesh::grass_spots` in code.

### Large meadows

Far away, fewer plants stand, and each of them is wider. The meadow looks as full
as before, it does not end at a line, and it costs a fraction of the triangles.
Plants sink into the ground on the way, so none of them jumps up when you walk
towards it. There is nothing to set up. The distance goes with the quality: on
Low it starts nearer than on Ultra. In a menu, `quality.set_part("plants", "low")`
sets it on its own.

This is done for the camera's picture in the stylized look. The blades have to be
in one mesh, as `Mesh::grass`, `Mesh::grass_spots` and `Mesh::bushes` make them.

### Flowers

Every grass mesh has flowers among its blades. **Flowers** on the material says
which share of them shows, from none to all, and **Flower color** sets their
color. A third of them are nearly white, a third have that color and a third a
neighbor of it, so a meadow never looks sown in rows.

In code, `Mesh::bushes` scatters low, round bushes of single leaves over a large
area as one mesh. They use a grass material, such as `bush`, which is darker and
calmer than `grass`.

## Trees and bushes

Firs, leafy trees and bushes are built in. They need no model files: each grows
from a few numbers, the trunk and the crown as two separate parts. Add one with
**Create > Plants**, which has a **Fir**, a **Snowy fir**, a **Tree**, an
**Autumn tree**, a **Blossoming tree** and a **Bush**. All of them are an object
with the component `Plant`, and every number can be changed afterwards:

| Field | What it does |
| --- | --- |
| `kind` | `Fir`, `Leafy` or `Bush` |
| `seed` | Another number gives another plant of the same kind |
| `height`, `width` | The size of the whole plant, in meters |
| `trunk` | The radius of the trunk, in meters |
| `bare` | The part of the height below the crown, from 0 to 1 |
| `lean` | How far the top leans to the side |
| `fullness` | How many boughs or leaves. Usual is 1 |
| `leaf_color`, `wood_color` | Their colors. Shade and sunlit tips are mixed from them |
| `snow` | How much snow lies on it, from 0 to 1 |
| `blossoms`, `blossom_color` | Flowers between the leaves. Firs have none |
| `wind` | How far the crown sways. Usual is 1, and 0 stands still |
| `solid` | The trunk stops what runs into it. Bushes never do |
| `toon` | Drawn like a cartoon, see [Cartoon look](#cartoon-look) |

![Leafy trees in green, gold and pink, with firs behind them and bushes in front](https://arealengine.com/img/docs/plants.webp "Every plant here grew from a few numbers")

- What a scene file leaves out gets the usual value of that kind, so
  `"Plant": (kind: Leafy, seed: 3)` is a whole tree.
- Plants with the same numbers share everything. For a forest, use three or four
  seeds, and turn and scale the objects, instead of giving each its own seed.
- Each plant has a version with flat facets, which the low-poly style shows.
- Bushes give way to anything with a `Presence`, like grass does.

In code, spawn a `Plant` from the crate `real_plants`:

```rust
commands.spawn((
    Plant { seed: 2, snow: 0.7, ..Plant::fir() },
    Transform::from_xyz(4.0, 0.0, -2.0),
));
```

It grows when the component is inserted, so insert it again to change it. The
example `cargo run -p real_demos --example plants` shows many of them.

## Cars, airplanes and ships

Cars, airplanes and wooden sailing ships are built in as well, and need no model files. Add
one with **Create > Vehicles**: a **Go-kart**, a **Small car**, a **Sports car**,
an **Off-roader**, a **Pickup**, a **Van**, an **Airplane**, a **Stunt plane**, a **Biplane**,
a **Jet**, a **Pirate ship**, a **Sailing ship**
and a **Sloop**.

![Cars and a pirate ship, in both looks](https://arealengine.com/img/docs/vehicles.webp "Every car and ship is made from a few numbers, here in both looks")

A car is an object with the component `Car`:

| Field | What it does |
| --- | --- |
| `kind` | `Kart`, `Small`, `Sports`, `OffRoad`, `Pickup` or `Van` |
| `seed` | Another number gives another car of the same kind |
| `length`, `width`, `height` | Its size, in meters |
| `wheels` | How large the wheels are. Usual is 1 |
| `color`, `accent` | The paint, and the color of stripes and rims |
| `stripes` | `None`, `One` or `Two` |
| `spoiler`, `rack` | A wing at the back, luggage on the roof |
| `solid` | Others run into it |

An airplane is one with the component `Airplane`:

| Field | What it does |
| --- | --- |
| `kind` | `Trainer`, `Stunt`, `Biplane` or `Jet` |
| `length`, `span` | Its size, in meters. `span` is from one wing tip to the other |
| `color`, `accent` | The paint, and the color of stripes and tips |
| `stripes` | `None`, `One` or `Two` |
| `solid` | Others run into it |

![A trainer and a stunt plane, and a biplane and a jet in low poly](https://arealengine.com/img/docs/airplanes.webp "Every kind of airplane has both looks")

And a ship is one with the component `Ship`:

| Field | What it does |
| --- | --- |
| `seed` | Other planks |
| `length`, `width` | Its size, in meters |
| `masts` | From 1 to 3 |
| `cannons` | How many there are on each side |
| `sails` | How far the sails are let down, from 0 to 1 |
| `wood_color`, `accent`, `sail_color` | Its colors |
| `pirate` | A black flag, and a skull on the front sail |
| `rocking` | How much it moves with the waves. Usual is 1, and 0 keeps it still |
| `solid` | One can walk on its decks and stairs |

- Just move the object, with a script, or [let the car drive](#driving) and [the plane fly](#flying). The wheels of a car roll as
  far as it drives, and the front ones steer into the bend, with the steering wheel.
- Put a ship at the height of the water. It follows the waves of the water below it.
- The front looks along -Z, as with a camera.
- Vehicles with the same numbers share their shapes. In the low-poly style they get
  flat facets, and far away they are drawn with fewer triangles in every style.

In code, spawn a `Car`, an `Airplane` or a `Ship` from the crate `real_vehicles`:

```rust
commands.spawn((
    Car { color: Vec3::new(0.02, 0.2, 0.6), ..Car::of(CarKind::Pickup) },
    Transform::from_xyz(4.0, 0.0, -2.0),
));
```

`cargo run -p real_vehicles --example vehicles` shows all of them.

## Driving

`CarPhysics` lets a car drive: springs hold it over its four wheels, it leans in corners,
jumps over ramps, slides when it is too fast and drifts with the handbrake. Add three
components to a car from **Create > Vehicles**:

1. **CarPhysics**. It brings a `RigidBody` along.
2. **TireMarks**, for black marks and smoke on a road, and tracks and dust on snow, sand, earth and grass.
3. A script that says what the driver does:

```lua
local Drive = {}

function Drive:fixed_update()
	local way = input.direction()
	self.entity:drive(way.y, way.x, input.key("space"))
end

return Drive
```

`entity:drive(throttle, steer, handbrake)` takes a throttle from -1 to 1, which brakes while the
car still goes the other way, and steering from -1, left, to 1, right. The car keeps doing that until it is told
something else. `entity.car_speed` is how fast it drives in meters per second, `entity.sliding` how much
the tires slide, from 0 to 1, and `entity.grounded` whether it is on its wheels. All of these work in C#,
JavaScript and TypeScript too: `Entity.Drive`, `CarSpeed`, `Sliding`.

These settings change the most:

| Field | What it does |
| --- | --- |
| `top_speed`, `acceleration`, `braking` | How it gets faster and slower, in meters per second |
| `grip` | How well the tires hold. About 1 is a real car, 2 a game |
| `slide` | The part of the grip that is left once a tire slides. Low is like ice |
| `drift` | The part of the grip that the back wheels keep with the handbrake on |
| `help` | How much it steers against a slide by itself. 0 is hard to drive |
| `driven` | Which wheels push: `Front` is calm, `Back` lively, `All` best on hills |
| `steering` | How far the front wheels turn. When fast, they turn only as far as the grip allows |
| `stiffness`, `damping`, `travel` | The springs. Low stiffness and much travel are an off-road car |
| `lean` | How much the body leans in corners. With too much of it, a high car falls over |
| `downforce` | Presses the car onto the road when it is fast |

- A `Car` made by the engine shows its wheels where the springs hold them. It may also be inside of
  the object that drives.
- For a model of your own, put it inside an object with a `Collider`, and set `wheel_base`, `wheel_gap`,
  `wheel_radius` and `ride_height`. The collider is only the body: it has to end above the ground.
- A car turns upright in the air, and jumps back onto its wheels when it lies on its roof.
- It works in 2D games seen from above as well. Set `Dimension` to `D2` and the `gravity_scale` of the `RigidBody` to 0.
  The car then drives to where Y points, and there are no springs.
- The [Kart preset](https://arealengine.com/docs/projects.md#game-types) is a small game with all of this.

![A blue sports car slides around a corner and leaves black marks and smoke](https://arealengine.com/img/docs/driving.webp "A drift with the handbrake, in the Kart preset")

There is no motor and no gears inside. The idea of a car that is simple to tune and fun to
drive comes from [ArcadeCarPhysics](https://github.com/SergeyMakeev/ArcadeCarPhysics) by Sergey Makeev.

## Lamps

**Create > 3D > Point light** and **Spotlight** make lamps for streets, caves and
nights. Up to 256 of them shine in one picture, and a level can have many more:
those out of sight do not count. A lamp costs time only where its light
falls, so give it a **Range** no larger than you need. Lamps cast no shadows.

[![A square at night with colored lamps](https://arealengine.com/img/docs/lamps.webp "A square full of lamps, in both looks.")](https://arealengine.com/img/docs/lamps.webp)

## Flying

`PlanePhysics` lets an airplane fly. Its wings only carry when air flows over them: it needs speed to
take off, loses height in steep turns, and stalls when it gets too slow. Add these to
a plane from **Create > Vehicles**:

1. **PlanePhysics**. It brings a `RigidBody` along.
2. **TireMarks**, if its wheels should leave marks and dust.
3. A script that says what the pilot does:

```lua
local Pilot = { throttle = 0 }

function Pilot:fixed_update(dt)
	local way = input.direction()
	local more = input.key("space") and 0.5 or -0.2
	self.throttle = math.max(0, math.min(1, self.throttle + more * dt))
	self.entity:fly(self.throttle, way.y, way.x)
end

return Pilot
```

`entity:fly(throttle, pitch, roll, yaw, flaps, brake)` takes a throttle from 0 to 1, a nose from -1, down, to 1,
up, and how far to lean, from -1, left, to 1, right. The rest may be left out: the rudder from
-1 to 1, which also steers on the ground, the flaps from 0 to 1, and whether to brake. The plane keeps doing
that until it is told something else.

| Value | What it tells |
| --- | --- |
| `entity.air_speed` | How fast it flies, in meters per second |
| `entity.climb` | How fast it gains height. Below 0 it sinks |
| `entity.bank` | How far it leans to the right, in degrees |
| `entity.stalled` | How much its wings have lost their hold, from 0 to 1 |
| `entity.grounded` | Whether it is on its wheels |

All of these work in C#, JavaScript and TypeScript too: `Entity.Fly`, `AirSpeed`, `Climb`, `Bank`, `Stalled`.

These settings change the most:

| Field | What it does |
| --- | --- |
| `top_speed`, `acceleration` | How fast it gets with full throttle, and how soon |
| `stall_speed` | Slower than this, the wings cannot carry it |
| `pitch`, `roll`, `yaw` | How quickly it obeys |
| `load` | How tight its turns may be, in times of its own weight |
| `flaps` | How much more the wings carry with the flaps out, to land slowly |
| `help` | How much it helps the pilot. With 1 it gets level by itself, keeps its height in turns and does not stall. 0 is for real pilots |
| `limit` | How far it leans, climbs and dives at most. 0 has no limit, for loops and rolls |
| `tail_wheel` | The small wheel is at the tail, as with old planes |

- An `Airplane` made by the engine turns its propeller, moves its rudders and flaps, and a jet pulls its wheels in.
  It may also be inside of the object that flies.
- For a model of your own, put it inside an object with a `Collider`, and set `wheel_base`, `wheel_gap`,
  `wheel_radius` and `ride_height`. The collider is only the body: it has to end above the ground.
- It works in 2D games seen from the side as well. Set `Dimension` to `D2`. The plane then flies to where X
  points. Half a loop turns it around, and it rolls upright by itself.
- The sounds `propeller` and `jet engine` are built in. Let an `AudioSource` play one in a loop, and change its
  pitch with `entity:tune()`.
- The [Flying preset](https://arealengine.com/docs/projects.md#game-types) is a small game with all of this.

[![A white plane flies through a golden ring over the sea](https://arealengine.com/clips/docs/flying.webp "The Flying preset")](https://arealengine.com/clips/docs/flying.mp4)

This is made for games, not for learning to fly a real plane. The idea comes from
[Airplane_Tutorial](https://github.com/skiwee45/Airplane_Tutorial), which builds on
[Aircraft-Physics](https://github.com/gasgiant/Aircraft-Physics) by Ivan Pensionerov.

## Cartoon look

The surface **Toon** draws a thing like a cartoon, whatever its shape. Built in
are `toon`, `toon smooth`, `toon bands`, `toon dots` and `toon hatching`: pick one
as an object's material, or copy it to change it. To see them all, with houses,
trees and a character, by day and by night:

```
cargo run -p real_demos --example toon
```

- **Shade color** is what the color is multiplied with in the shade. A cool violet
  or blue looks more alive than gray. Shadows of other things get it too.
- **Steps** is the number of colors from light to shade, from 2 to 6, and
  **Softness** turns crisp edges into a smooth ramp.
- **Amount of shade** moves the border of light and shade.
- **Highlight** is the size of the bright patch, and **Rim light** the light
  around the edge. 0 leaves them out.
- **Shade drawn with** takes dots, lines or hatching instead of plain color. They
  grow as it gets darker, and keep their size on the screen.
- **Outline** draws a line around the thing, in its own color. The width is in
  pixels of a picture that is 1080 high, and gets thinner far away. Ordinary
  materials, and snow and ice, can have one too, but not things with holes or
  glass.
- Pictures for color, bumps and glow work as on ordinary materials.
- Together with the low-poly style, every facet gets one plain step.

A model keeps its own materials. To make it a cartoon, unpack it, choose **Edit
material** on a part, make a copy and set its **Surface** to Toon. The pictures
stay. Plants have the field `toon` for it.

In code:

```rust
let blue = Material::toon(srgb(0.3, 0.7, 0.95))
    .with_steps(3, 0.0)
    .with_shade(Vec3::new(0.4, 0.35, 0.8))
    .with_shade_pattern(ShadePattern::Dots, 1.0)
    .with_outline(Vec3::ZERO, 4.0);
```

## Snow and trails

![A path of earth leads up a snowy hill between banks of snow and ice](https://arealengine.com/img/docs/snow.webp "Snow and ice on hills, with an edge of each along a path.")

Add a `SnowTrail` component to a thing that moves over snow, at the height where
it touches the ground. It leaves marks on every snowy surface below it:

| Kind | Looks like |
| --- | --- |
| `Footprints` | Single prints, left and right in turn |
| `Path` | One wide groove with snow piled up along its sides |
| `Skis` | Two thin lines |
| `Treads` | Two bands with cross bars, as wheels and tank tracks leave them |

[![Balls leave footprints, a groove, ski lines and tire treads in snow](https://arealengine.com/clips/trails.webp "Every kind of trail.")](https://arealengine.com/clips/trails.mp4)

`width` is the width of the whole trail and `depth` how deep it presses. Turn
`active` off while the thing is in the air.

Trails are kept in a square of the world, set in the scene's environment:
**Snow trail middle** and **Snow trail area**. The square has 2048 pixels on each
side, so a smaller one gives finer trails: 32 units wide is fine enough for
footprints. **Snow trail refill** lets snow cover the trails again after that
many seconds. **Trail depth** on the material sets how strong they look.

## Footprints and dust

Add a `Footsteps` component to a player or anything else that walks. It leaves
prints and dust where its feet touch the ground, and both fit what is below them:

![The same steps on different kinds of ground](https://arealengine.com/img/docs/footsteps.webp "The same steps on snow, sand, earth, grass, ice, wet stone and a snowy path")

| Ground | Prints | What flies up |
| --- | --- | --- |
| Snow | deep and blue | white powder |
| Sand | deep | sand in its own color |
| Earth, ash | deep | dust in its own color |
| Grass | pressed down | bits of grass |
| Ice | faint | nothing |
| Stone, wood, metal | only from wet feet | nothing |
| Shallow water | none, but feet stay wet for a few steps | drops |

There is nothing to set up on the ground: it is read from the materials, from
paths and roads, and from what is painted on a terrain. A landing raises more than
a step, and running more than walking. Prints ride along on a raft or an ice floe,
and they fade after `lasts` seconds. Who only stands on something that moves leaves
none.

`dust` makes it more or less, `prints` turns the prints off, and `size`, `stride`
and `apart` fit them to larger or smaller feet. `below` says how far under the
object its feet are, if it has no collider. Where a `SnowTrail` presses real tracks
into snow, those are used in place of prints. In 2D there is dust in the color of the
sprite below, and no prints. New projects with a player who walks have it already.

## Water

- **Shore foam** is the width of the foam where water meets land or anything
  that stands in it.
- **Clearness** is how far one sees into the water. Shallow places show the
  ground, deep ones the deep color.
- **Light on the ground** is the bright net that waves throw on everything below
  the surface.
- **Rings** spread from every `Presence` that touches the surface.

![Clear water at a shore with foam along its edge](https://arealengine.com/img/docs/shore.webp "Foam, clear shallows and light on the ground.")

When the camera dives below the surface, the picture changes on its own: things
fade into the color of the water, red first, the picture sways, and beams of
light fall in from where the sun stands. The surface seen from below shows the
sky straight above and mirrors the water further out.

[![The camera sinks slowly into a pond, and the water line rises through the picture](https://arealengine.com/clips/under_water.webp "Diving into the pond.")](https://arealengine.com/clips/under_water.mp4)

The view under water works for water that lies flat. The nearest body of water to the camera is
the one that counts.

A script asks for the surface with `water.height(place)`, or
`Water.Height(place)` in C#. It says how high the water is there at this moment,
waves included, and `nil` (`null`) where there is no water. This makes a boat ride
the waves:

```lua
function Boat:update()
    local place = self.entity.position
    local height = water.height(place)
    if height then
        place.y = height
        self.entity.position = place
    end
end
```

## Mirror images

Smooth things mirror what is around them:

- A normal material mirrors when its **Roughness** is below 0.45, more the
  smoother it is. **Mirror** adds to that, for polished floors that should show
  clear images even when seen from above.
- **Puddles** on a ground material fills hollows on level ground with water.
- Water mirrors what stands around it, and bends the view of what lies below.

[![The camera moves around a polished floor that mirrors pillars and a golden ball](https://arealengine.com/clips/mirror.webp "A polished floor.")](https://arealengine.com/clips/mirror.mp4)

Things that mirror show up in each other too, but without what they mirror
themselves. Outlines of a cartoon look are not part of mirror images.

Flat things and water show a true mirror image: the engine draws the scene again
as it is seen from behind them, with the lower sides of things that no camera
sees. That is done for one flat surface at a time, the one that covers most of
the picture. All tiles of a floor count as one, and so does all water of one
height.

Everything else, such as metal balls, a wall next to such a floor or a second
mirror, finds its image on the screen. For what is not there, such as the top of
a tree or what stands behind the camera, the engine keeps a small picture of
everything around the camera and renews a part of it every few pictures. So
things that move may lag a little in there. Rough things show softer images, also
of the clouds. How much of this is done is the part **Reflections** of the
[quality](https://arealengine.com/docs/models.md):

- **Medium**: only what is on the screen. The sky shows for the rest.
- **High**: also the true image of the largest flat mirror or water, and what is
  around the camera.
- **Ultra**: the same, with finer pictures.

They are off on Medium quality and below. **Mirror images** in the scene's
environment turns all of this off, which helps on phones and old computers.

## Skies

Select nothing, and the scene's settings show **Ready-made sky**: Clear, Fair,
Overcast, Storm, Golden hour, Sunset, Night, Aurora and Candy. Picking one sets
the colors, the clouds and the light from the sky, and gives the scene's sun the
color, the strength and the height that belong to it. The sun keeps shining from
the same side. Then adjust it under **Clouds, stars and picture**:

- **Clouds** says how much of the sky they cover. They have a softness, a size, a
  speed, and a color in the light and in the shade.
- **Glow at the horizon** is the light around a low sun.
- **Stars**, **Northern lights**, and a **Moon instead of the sun** for nights.
- **Picture** takes an image of a whole sky, twice as wide as high, such as a
  panorama photo. It takes the place of the colors, the sun and the stars, and
  the scene gets its light and fog from the picture. Clouds can still move over
  it.

![The same scene under every ready-made sky](https://arealengine.com/img/docs/skies.webp "The ready-made skies.")

Water and smooth things mirror the sky, clouds included. A script changes the sky
while the game runs with `sky.set("Sunset")`, or `Sky.Set("Sunset")` in C#.

[![The same landscape under one sky after another](https://arealengine.com/clips/skies.webp "Skies change the light of the whole scene.")](https://arealengine.com/clips/skies.mp4)

## Looks

A look changes the finished picture and gives a scene its mood. Pick one under
**Look** in the scene's environment: Plain, Natural, Vivid, Warm, Cold,
Cinematic, Dreamy, Noir or Retro. Then adjust it with the numbers below:
brightness, contrast, color, warmth, glow, dark corners, fade and grain.

![The same scene in every look](https://arealengine.com/img/docs/looks.webp "The ready-made looks.")

**Glow** lets bright places shine into their surroundings, such as snow in the
sun, fire and lamps. **Glow from** says how bright a place must be for that. The
engine keeps how bright things really are, even when the screen shows them all
as white: a lamp with a strong glow color shines much further than a white wall.
Sprites, plain colors and the interface are pictures, not light, so white text
glows no more than paper does. Brightness works on the light too, so a darker
picture brings back what was too bright to see.

On Low quality, with glow off, and on the few devices that cannot draw such
pictures, glow and brightness work on the finished picture. That is faster, and
strong lamps glow less.

Plain leaves the picture as the lighting made it and costs nothing. In code:
`environment.look = Look::preset(LookPreset::Warm)`.

## Shadows and corner shade

In the scene's environment:

- **Shadow distance** is how far from the camera sharp shadows reach. The engine
  draws several shadow pictures: small, sharp ones close to the camera, and
  wider ones around them. On High and Ultra, one more goes three times as far
  with softer shadows. Low has two of them, Medium three.
- **Shadow detail** is the size of each of these pictures: low, medium or high. A
  short distance with high detail gives the sharpest shadows. High shows on
  Ultra quality only.
- **Shadow softness** blurs their edges, and **Shadow strength** makes them
  lighter. Softness above 1 uses wider pictures close by, so shadows stay soft
  there too.
- **Corner shade** darkens corners and gaps between things, which is called
  ambient occlusion. **Corner shade reach** is how far away something can be and
  still darken a place. Zero strength turns it off and saves the work. Grass
  takes part: it gets darker next to a wall or a crate.

![The same scene without and with shadows and corner shade](https://arealengine.com/img/docs/shade.webp "Shadows and corner shade hold things to the ground.")

Shadows of things that stand still are kept and not drawn anew for every
picture. They cost next to nothing until the camera has walked on a bit. What
costs is a sun that moves all the time, and many things that do.

On phones and old computers, use low shadow detail and turn corner shade off.

![All settings of a scene's environment: sky, shadows, surfaces and look](https://arealengine.com/img/docs/environment.webp "Everything on this page that belongs to the scene, in the inspector. It shows when nothing is selected.")

---

# Ground to dig in

Ground made of volume can have caves, tunnels, arches and overhangs, and players
can dig in it while the game runs. It is solid, it gets rock on its walls, sand
near water and grass on flat tops by itself, and grass and flowers stand on it.

![A river between cliffs with a rock arch, a cave with a torch, and a pickaxe in the hand of the player](https://arealengine.com/img/docs/terrain.webp "Cliffs, a cave and an arch from one of the starting shapes.")

## Make ground

Choose one under **Create > Ground**, and it appears in the scene:

- **Flat ground**: a level field with rock below.
- **Hills**
- **Cliffs and river**: a river between two cliffs, with ledges.
- **Rock arch and tunnels**: a river, a rock arch over it, and tunnels
  lit from inside.

The two with a river bring their water. The ground is a file in the project's
`terrain` folder, and appears under **Grounds** in the content. It is 96 meters
wide and long.

A new 3D project has an island already, which is ground of this kind too: shape that one, or
delete it with the **Sea** and what stands on it before you make other ground. If a large flat object covers the new
ground, the editor says so.

## Shape it

Press **T**, or the shovel in the bar of tools. A ring on the ground shows what
the brush reaches.

![The editor with the bar of brushes and a ring on the ground where the brush digs](https://arealengine.com/img/docs/shape-ground.webp "Digging in the editor.")

| Key | Brush |
| --- | --- |
| **1** | Add ground |
| **2** | Dig |
| **3** | Smooth |
| **4** | Flatten, to the height where you started |
| **5** | Paint |

- **[** and **]** make the brush smaller and larger.
- Hold **Ctrl** to dig while you add, and the other way around. Hold **Shift** to
  smooth.
- Dig into a wall sideways for a cave, and go on to the other side for a tunnel.
  To make an overhang, add ground to a wall high up, or dig its foot away.
- Every stroke is one step for **Ctrl+Z**. Saving the scene saves the ground.

Paint puts grass, sand, rock or earth where you want it, whatever the slope.
**Auto** gives a place back to height and slope.

## What it is made of

Select the ground to change its material. **terrain** and **terrain with beach**
are ready-made. A copy of your own has the colors of grass, rock, sand and earth,
the size of the details, how strong the bumps are, below which height sand lies,
how steep a place may be until rock shows, and how clear the layers in the rock
are.

Pictures are laid on from three sides, so nothing is stretched on walls.

The ground also has a material for its **grass**. That one decides how high the
blades are and which color the flowers have. Without it no blades stand there.

## Dig while the game runs

![A hole in a cliff with dust and sparkling crystals around it](https://arealengine.com/img/docs/digging.webp "Gem digger: the hole was dug while playing.")

In Lua:

```lua
local Digger = {}

function Digger:update()
    if input.mouse_pressed("left") then
        local camera = find("Camera")
        local hit = physics.raycast(camera.world_position, camera.forward, 5, self.entity)
        if hit and terrain.dig(hit.point, 1.2, 0.5) > 0 then
            particles.play("dust", hit.point)
        end
    end
end

return Digger
```

The last number makes the walls uneven, from 0 for smooth to 1. `terrain.dig`
gives how many cubic meters went away, so that a game can count what a player
carries. `terrain.tunnel` digs from one place to another, and `terrain.add`,
`terrain.smooth`, `terrain.flatten` and `terrain.paint` do what the brushes do.

Ask what is there with `terrain.is_solid(place)`, `terrain.kind(place)`,
`terrain.depth(place)` and `terrain.floor(place)`. In C# the same functions are in
`Terrain`, such as `Terrain.Dig(place, 1.2f, 0.5f)`. In JavaScript two words are
written together, as in `terrain.isSolid(place)`. All of them are in the
[script functions](https://arealengine.com/docs/script-api.md).

What is solid changes with the ground, so characters fall into holes and walk
through new tunnels at once.

## Keep what players dug

A scene that starts again has its ground back as it was. To keep the changes:

```lua
save.write("dug", terrain.changes())

-- When the game starts the next time:
local dug = save.read("dug")
if dug then
    terrain.restore(dug)
end
```

Only the changed parts are kept. `terrain.reset()` undoes them.

## In Rust

The crate is `real_terrain`:

```rust
let hole = real_terrain::Form::Ball { at: place, radius: 2.0 };
let amount = real_terrain::dig(world, &hole, 0.5);
```

`real_terrain::make` gives one of the starting shapes. The example at the top of
`crates/real_terrain/src/lib.rs` puts it in a game.

## Gem digger

`games/gem_digger` is a small game with all of this: a river with a rock arch,
tunnels with torches, and seven crystals hidden in the rock. Open it in the editor,
or play it:

```
cargo run -p real_demos --example gem_digger
```

## Good to know

- One place of the ground is half a meter wide. Holes with a radius below one
  meter get rough, and walls thinner than a meter may vanish.
- The underside is open. Keep players from digging through, as `digger.lua` of Gem
  digger does with its `lowest`.
- It is dark inside of caves. Put lights there.
- Far away, the ground is drawn with fewer triangles by itself.
- Phones that refuse the full picture of the ground show a simpler one.

---

# Rock that melts

Rock, walls and pillars can melt while the game runs. Where they are hit, they
glow, run down and get holes that one can look and walk through. Then they cool
down to scorched glass. Ready-made weapons do this, and your own scripts can.

![A boulder that is melted open by a beam](https://arealengine.com/img/docs/melt-beam.webp "The heat beam opens a boulder with a crystal inside")

## Rock and a weapon in one minute

1. Choose **Create > Melting > Meltable rock**. It appears on the ground.
2. Choose **Create > Melting > Heat beam**. It goes into the hand of the scene's
   camera by itself. Any camera will do, a first-person preset is the most fun.
3. Press Play, look at the rock and hold the left mouse button.

To make something of your own melt, select it and add the component **Meltable**.
It needs a mesh. A model works too: add it to the topmost object of the model.
Things are solid if they have a **Collider** or a **MeshCollider**, and then what is
solid follows the holes.

![The states of melting rock](https://arealengine.com/img/docs/melt-states.webp "Cold, glowing, running down, a crater, a hole, and cooled down")

## The weapons

| Weapon | What it does |
| --- | --- |
| **Heat beam** | A wide beam that heats rock until it runs |
| **Cutting laser** | A thin beam that cuts deep |
| **Plasma cannon** | Bolts that blast a crater at once |
| **Thermite launcher** | Charges that stick where they land and burn their way in for six seconds |

![The weapons](https://arealengine.com/img/docs/melt-weapons.webp "Heat beam, cutting laser, plasma cannon and thermite launcher")

They bring their beam, sparks, smoke, light and sounds. The component
**MeltWeapon** has their settings:

- **Kind**: which of the four it is.
- **On click**: the left mouse button and the right trigger of a gamepad fire.
- **Firing**: fires all the time, for machines.
- **Aim**: at the middle of the screen, at the mouse, or forward, where the weapon
  itself points.
- **Power** and **Size**: how quickly things melt, and how large the holes get.
- **Range**, **Color** and **Volume**.
- **Muzzle**: where shots begin, if you give the weapon a model of your own.

How it looks in the hand is up to its **Mesh renderer**: choose the mesh and the material
with the name of the weapon there, or your own.

## What melts, and how

The component **Meltable** has these settings:

- **Detail**: how fine the holes are. The longest side is divided into so many
  cells. 64 is right for a boulder of three meters. Give long walls more, or build
  them from several pieces.
- **Hardness**: harder things melt more slowly.
- **Cooling** and **Spreading**: how quickly it gets cold, and how quickly heat goes
  through it.
- **Dripping**: how much runs down.
- **Inside** and **Glow**: the color where it broke open, and how strong it shines.
- **Solid**: turn it off, and what is solid keeps its first shape.

The material **rock** and the meshes **rock**, **tall rock** and **flat rock** come with
the engine. Other materials melt too, and keep their colors where they were not hit.

## In scripts

Heat something without a weapon, for example around a torch or a lava pool:

```lua
function Torch:update(dt)
    -- Place, radius, and how much hotter it gets in one second.
    melt.heat(self.entity.world_position, 0.5, 4 * dt)
end
```

Rock softens at a heat of 1.5, and nothing gets hotter than 3. With a second place
at the end, `melt.heat(from, 0.2, 9 * dt, to)` heats along a line. An explosion cuts
its crater at once:

```lua
melt.blast(place, 1.2)
```

Ask what happened:

```lua
if melt.gone(find("Door")) > 0.3 then
    find("Hint").text = "The way is free"
end
```

`melt.gone` gives how much of an object is gone, from 0 to 1. `melt.temperature(place)`
says how hot it is there, `melt.is_hot()` whether anything still glows, and
`melt.ray(origin, direction)` what a look through the holes meets. `melt.reset()` makes
everything whole again.

Weapons listen to scripts as well. This turret burns whoever comes near, and the
rock in between:

```lua
function Turret:update()
    local player = find("Player")
    local near = player.position:distance(self.entity.position) < 12
    melt.aim(self.entity, player.position)
    melt.hold(self.entity, near)
end
```

`melt.fire(weapon)` shoots once, and `melt.target(weapon)` says what it hits. For
phones, give fingers a button: `melt.hold(weapon, button.held)`. In C# the same
functions are in `Melt`, such as `Melt.Blast(place, 1.2f)`. In JavaScript two words are
written together, as in `melt.isHot()`. All of them are in the
[script functions](https://arealengine.com/docs/script-api.md).

## In Rust

The crate is `real_melt`, and the weapons are in `real_runtime`:

```rust
let hole = real_melt::Heat { melt: 1.5, ..real_melt::Heat::ball(place, 0.6, 2.0) };
real_melt::heat(world, &hole);
```

## Meltdown

`games/meltdown` is a small game with all of this: a quarry, five crystals locked up
in rock, and all the weapons. It works with a mouse, a gamepad and fingers. Open it
in the editor, or play it:

```
cargo run -p real_demos --example meltdown
```

![The quarry of Meltdown](https://arealengine.com/img/docs/melt-quarry.webp "Meltdown: the light of the crystals shows where they are")

## Good to know

- Rock that is cold costs nothing. While something glows, the heat takes some time of
  the processor, and more **Detail** takes more.
- On the lower quality levels the rock has simpler light and fewer sparks fly. The
  holes stay the same.
- Things that fall and roll, with a dynamic **RigidBody**, get holes too, but keep the
  shape they had for collisions.
- Small pieces that lose their hold fall down. Large ones stay where they are.
- Holes are not kept in saved games.
- Closed meshes work best. A plane has no inside that could melt.
- Ground is another matter: [ground to dig in](https://arealengine.com/docs/terrain.md) can be dug, but does not melt.

---

# Cameras for screens, maps and mirrors

A camera can draw into an image instead of onto the screen. Show that image on a wall, in the
interface or on any material, and you have a security screen, a small map, a mirror in a
car, a portal or the portrait of a hero.

[![A race with a mirror at the top, a map with a red dot at the side, and a large screen beside the road](https://arealengine.com/clips/docs/race.webp "The mirror, the map and the screen beside the road each have a camera of their own.")](https://arealengine.com/clips/docs/race.mp4)

## A screen in one minute

1. Choose **Create > Camera > Camera for a screen**, and put it where it should look from. It
   looks the way a normal camera does.
2. Choose **Create > Camera > Screen**, and put it on a wall.
3. The screen already shows what the camera sees, also while you edit.

A camera gives its image a name: `camera:` and the **Name** in its component **Camera
picture**. The image with that name is in every list of images, next to those of the
project. So for a second camera, change its name to `Gate`, and choose `camera:Gate` on the
second screen.

![The editor with the camera of the map selected, and the map on the game](https://arealengine.com/img/docs/camera-picture.webp "The camera of the map looks straight down and sees the layers 1 and 2.")

## Where to show it

- **Sprite**: a flat screen in the world. **Unlit** keeps it bright at night.
- **UiPanel**: in the interface, for maps, mirrors and portraits. Corners can be round.
- **Material**: as **Texture**, or as **Glow texture** for a screen that shines on its own.
  This also works on things that are not flat.

## The settings

- **Size**: pixels across and up. Give it the same shape as what shows it, or the picture is
  stretched. Small screens need few pixels.
- **Once**: draws one time and then costs nothing, for portraits and maps of a level that does
  not change. A script can ask for it again.
- **Times per second**: how often it draws. 0 is every time the screen does. A map is fine with
  10 to 15.
- **Projection**: Perspective as eyes see, or Orthographic without far and near, for maps.
- **Clear** and **Sky**: what is behind everything. Without the sky and with a **Clear** that is
  see-through, only the things themselves are in the image.

Each camera draws the scene again. So the size, how often it draws and what it sees decide
how much it costs. Phones manage a small one or two.

A camera that looks back is not turned around left to right as a real mirror is.

## Layers: who sees what

Give an object the component **Layers** and switch on the numbers it belongs to. That counts for
everything inside of it too, unless a part has **Layers** of its own. Without the component, everything
is on layer 1, and cameras see layer 1.

The red dot on the map is a ball above the car on layer 2. The camera of the map sees the layers
1 and 2, and the camera of the player only layer 1, so only the map shows the dot.

Lights with **Layers** shine only for cameras that share one of them. The component
**OwnLight** on a camera replaces all lights by a plain one from above and below, for portraits that
look the same at any time of the day.

The scene view of the editor shows all layers.

## In front of everything

- **Always in front** in a material shows something even behind a wall, such as a marker over a goal.
- The component **DrawOrder** decides between things that are see-through or always in front:
  higher numbers are drawn later, so they are on top.

## In scripts

A camera that draws **Once** does it again when a script asks for it, with the name of the
camera:

```lua
function Shop:on_choose()
    camera.draw("Portrait")
end
```

In JavaScript this is `camera.draw("Portrait")`, and in C# `Camera.Draw("Portrait")`.

In Rust the components are `CameraPicture` and `OnLayers` of `real_runtime`. Below them are
`PictureCamera` and `Layers` of `real_engine`, which work without scene files.

Scripts for three.js draw into images [their own way](https://arealengine.com/docs/threejs.md).

---

# Figures that find their way

Enemies, helpers and whole crowds walk around walls, up ramps and stairs, over
bridges and through open doors, and make room for each other. You say where to, and
nothing has to be prepared: the engine works out by itself where they can walk, and
again where something changes.

[![Two crowds change places through a yard with walls, a door and a bridge](https://arealengine.com/clips/docs/crowd.webp "Whole crowds change places. The red door opens and closes.")](https://arealengine.com/clips/docs/crowd.mp4)

## A follower in one minute

1. Choose **Create > Walking > Walking figure**, or select an object of your own and
   add the component **NavAgent**.
2. Write the name of an object into **Follow**, such as `Player`.
3. Press Play. The figure comes after it, whatever is in between.

A new project of the type **Adventure** has a slime that does this. It sleeps behind
a wall until the player is near. Its script is `scripts/slime.lua`.

## See where they can walk

Press the button with the walker at the top right of the scene view. Everything blue is
ground that figures can stand on, and the lines are where it ends.

![The scene view with blue ground on two floors, a ramp, a ladder and a jump](https://arealengine.com/img/docs/walkable.webp "Blue ground on two floors. Pink are a ladder and a jump over the gap.")

The layer keeps a distance to walls, because the middle of a figure cannot get closer.
It is worked out for the selected NavAgent, or for the first one in the scene: a wide
figure does not fit through a narrow door. While the game runs, yellow lines show the way that
each figure takes. A red one ends where it cannot get any further.

Blue ground is wherever something solid is: a **Collider**, a **MeshCollider** or
[ground to dig in](https://arealengine.com/docs/terrain.md).

## The settings of a NavAgent

- **Speed** and **Acceleration**: how fast it walks, and how quickly it gets there.
- **Turning**: how quickly it turns to where it walks. 0 leaves its rotation alone.
- **Stop distance**: how far before the goal it stops.
- **Follow**: the name of an object that it walks after. Leave it empty if a script says where to.
- **Avoid**: whether it steps aside for others.
- **Radius** and **Height**: how much room it needs.
- **Step** and **Slope**: the highest step and the steepest slope that it walks up.

With a **CharacterController** it falls, stands on things and pushes them. A **RigidBody**
works too, and in 2D it needs a **Gravity scale** of 0. Without either it is
moved along the ground.

Give figures that are alike the same radius, height, step and slope. For every other
size the engine works out ground of its own.

## In scripts

```lua
local Guard = { sight = 8 }

function Guard:start()
    self.home = self.entity.position
end

function Guard:update()
    local player = find("Player")
    local near = player.position:distance(self.entity.position) < self.sight
    if near and not self.hunting then
        self.entity:walk_to(player)
    elseif self.hunting and not near then
        self.entity:walk_to(self.home)
    end
    self.hunting = near
end

function Guard:on_arrive()
    print("I am there")
end

return Guard
```

`walk_to` takes an object or a place. An object is followed, and `on_arrive()` is called whenever
the figure has caught up with it. It works on any object: one without a NavAgent gets
one. A second value is how far before the goal to stop.

| On an object | What it does |
| --- | --- |
| `walk_to(target, distance)` | Walks to a place, or after an object |
| `stop_walking()` | Forgets the goal |
| `pause_walking(on)` | Stands still, and later goes on to the same goal |
| `walking`, `arrived`, `way_left` | Whether it is on its way, whether it is there, and how many meters are left |
| `walk_state()` | All of that at once, and whether the goal can be reached |

These ask about the ground, without anybody walking:

| Function | What it gives |
| --- | --- |
| `nav.path(from, to)` | The `points`, the `length` and whether it is `complete`. If it is not, it ends as close as one gets |
| `nav.nearest(place, distance)` | The closest place to stand, for example to put a new enemy there |
| `nav.random(place, distance)` | Some place that can be reached from there, for figures that wander about |
| `nav.ray(from, to)` | Where a wall or an edge is on the straight line, or nothing if the way is free |

They count for a figure of the size of the scene's first NavAgent. For another one, add
`{ agent = object }`.

In C# they are `Entity.WalkTo`, `OnArrive` and `Nav.Path`, and in JavaScript
`entity.walkTo`, `onArrive` and `nav.path`. All of them are in the
[script functions](https://arealengine.com/docs/script-api.md). Scripts from Unity with a `NavMeshAgent`
[work as they are](https://arealengine.com/docs/unity.md).

## Doors, crates and dug tunnels

Whatever stands still for a moment is a wall, and ways lead around it. When a door
opens, a crate is pushed aside, a player digs a tunnel or rock melts away, only the ground
around it is worked out again. That happens in the background, so the game does not
stutter, and figures on their way look for a better one.

While something moves, figures step aside for it. The component **NavObstacle**
changes how an object is in the way:

- **Wall**: ways lead around it when it stands still, as without the component.
- **Avoid**: ways lead through it, and figures step aside. For what moves all the time.
- **Nothing**: figures walk as if it was not there, for curtains and things that give way.

With a **Size** it needs no Collider. **Create > Walking > No-go area** is such a box: it keeps
figures out, but not the player.

## Jumps and ladders

Where there is no ground between, a **NavLink** leads across. Choose **Create >
Walking > Jump** or **Ladder**, and put it on the ground where it begins. **To** is where it
ends, seen from there. Both ends must be on blue ground.

- **Kind**: `Jump` goes in an arc, `Climb` straight up, `Walk` straight ahead.
- **Both ways**: turn it off for ledges that one only jumps down from.
- **Height**: how high a jump goes above its higher end.
- **Cost**: how many meters longer it counts. With a large number, figures only take
  it if everything else is a long way round.

The link brings no picture. Put your own ladder there. While a figure is on a link,
`walk_state().crossing` is true, for its animation.

## In 2D

Games that are seen from above work in the same way: ways lead around everything that has a
**Collider** and the **Dimension** D2. Set **Turning** to 0 if the picture should not turn.

Games seen from the side, such as a jump and run, have no ground in this sense. Let
their enemies walk to and fro between two places, or fly straight.

## In Rust

The crate is `real_nav`:

```rust
fn hunt(mut hunters: Query<&mut NavState>, player: Single<Entity, With<Player>>) {
    for mut hunter in &mut hunters {
        hunter.walk_to(Goal::Object(*player));
    }
}
```

`Nav` answers questions about ways: `nav.way(&figure, from, to)`. The yard above is an
example, and `--measure` says how long it takes on your computer:

```
cargo run -p real_demos --example walkers
```

## Good to know

- Figures cannot walk onto a platform that is moving. Once it stands still, they can.
- They walk everywhere at the same cost. There are no kinds of ground that they would rather
  avoid, apart from NavObstacle.
- Trunks of a **Plant** are solid while the game runs. The layer shows them only then.
- Large crowds are no trouble. In a crowd, a **RigidBody** of the kind Kinematic costs about a third of a
  **CharacterController**, and no body at all even less.
- At a goal that is taken, the others stand around it.
- When a figure does not come: turn on the layer. If its goal is not on blue ground, the way
  ends as close as it gets, and `walk_state().reachable` is false.

---

# Shaders

A shader file changes how a material looks, or where the corners of a mesh are,
with a few lines of code that run on the graphics card. Light, shadows, fog,
reflections and the quality levels are added by the engine. The language is
[WGSL](https://www.w3.org/TR/WGSL/), and it works on Windows and in browsers with
WebGPU and WebGL2.

To see what is possible, open the project `games/custom_shaders` in the editor, or
start it with:

```
cargo run -p real_demos --example custom_shaders
```

Click the wall to shoot at it, or a glass to drink from it.

## The first one

1. Choose **Add > New shader…** in the **Assets** tab, and give it a name. The file
   opens in your code editor.
2. Drag it from the tab onto an object. Or open a material and pick the file under
   **Shader**.
3. Change the file and save it. The scene shows the new version at once, also while
   the game runs.

```wgsl
value tint: color = #c2410c;            // The color of the stripes
value stripes: f32 = 4.0 in 1.0..20.0;  // How many there are per meter

fn surface(at: Place, look: Look) -> Look {
    var out = look;
    let stripe = step(0.5, fract(at.world.y * stripes));
    out.color = mix(look.color, tint.rgb, stripe);
    return out;
}
```

`look` arrives with what the material has set: its color, texture, roughness and so
on. Change what you like and give it back. Only materials with the surface **Lit** or
**Toon** can have a shader file. On Toon, `metal` and `roughness` do nothing, and a file that
moves corners takes away the outline.

![The editor with a material that has a shader file, and its values in the inspector](https://arealengine.com/img/docs/shaders.webp "The values of the file appear in the inspector.")

## What `surface` gets and gives

| `at` | |
|---|---|
| `at.world` | The place in the world, in meters |
| `at.local` | The place inside the mesh |
| `at.uv` | The place on the texture, from 0 to 1 |
| `at.normal` | Where the surface faces |
| `at.view`, `at.distance` | The direction to the camera, and how far it is |
| `at.origin` | Where the object is. Good for making each one a little different |
| `at.color` | The color that is painted into the mesh |
| `at.pixel` | The place on the screen, in pixels |
| `at.front` | Whether it is seen from outside |
| `at.time` | Seconds since the start |

| `look` | |
|---|---|
| `look.color` | The color, as light: 0.2 looks like a middle gray |
| `look.alpha` | 0 is see-through. The material's **See-through** says how it is used |
| `look.normal` | Where the surface faces, for the light. `bumped(at, direction)` adds a normal map or your own bumps |
| `look.metal`, `look.roughness` | From 0 to 1 |
| `look.shade` | 0 where nothing from around gets in, such as deep inside a hole |
| `look.glow` | Light of its own |
| `look.behind` | What shows through, from `behind`. See [Glass](#glass) |

These functions are there too:

| | |
|---|---|
| `noise(place)` | Soft random numbers from 0 to 1 for a `vec2` |
| `fbm(place)` | The same with finer and finer detail, like clouds |
| `hash2(place)` | A random number that is different everywhere |
| `bumped(at, direction)` | The normal, turned by a direction: X to the right of the texture, Y to its top, Z out of the surface |
| `behind(at, bend)` | What is behind the surface, moved by a part of the picture's height |
| `on_screen(direction)` | How a direction in the world looks on the screen, for `behind` |

## Values and images

Values are written at the top of the file, each in one line. They appear in the
inspector, and the comment behind them is their help.

```wgsl
value fill: f32 = 0.7 in 0.0..1.0;   // A slider, because it has a range
value wind: vec2 = (1, 0);           // Also vec3 and vec4
value tint: color = #c0182a;         // tint.rgb and tint.a
image scratches;                     // Read it with scratches(at.uv)
image bumps: data;                   // For numbers such as normal maps
```

A file can have 16 values and 2 images, next to the textures that every
material has. An image that is not chosen is white, and one
with `data` is an even normal map: `bumped(at, bumps(at.uv).xyz * 2.0 - 1.0)`.

There are three places for a value, and the last one that is set counts:

1. The shader file has the usual one.
2. A material can have its own. Names that were changed are blue, and the arrow next to
   them takes the usual one back.
3. A single object can have its own, with the component **Shader values**. Objects with
   the same material are still drawn together.

## Changing values from scripts

```lua
self.entity:set_shader("fill", health / 100)
self.entity:set_shader("tint", "#3fae2a")
self.entity:set_shader("wind", { 1, 0.5 })
self.entity:set_shader("fill")                 -- takes the usual one back
local fill = self.entity:get_shader("fill")

-- For everything with a material:
material.set("materials/banner.material.ron", "wind", 0.4)
```

In C#, these are `Entity.SetShader("fill", 0.5f)`, `Entity.GetShader("fill")`,
`Material.Set(…)` and `Material.Get(…)`. `set_shader` also reaches everything inside the
object, so it works on a model with many parts.

## Moving corners

```wgsl
fn vertex(point: Point) -> Point {
    var out = point;
    out.position.y += sin(point.position.x * 4.0 + point.time * 2.0) * 0.1;
    return out;
}
```

`point` has `position` and `normal` in the world, `local`, `uv`, `color`, `origin` and
`time`. The shadow moves too, but an outline cannot:
a material whose shader file has `vertex` is drawn without one. A file can have
`surface`, `vertex` or both.

A mesh only bends where it has corners: a plane with two triangles stays flat. Things
that move more than 3 meters from their mesh may disappear at the edge of the picture.

## Mistakes

A mistake is written to the console with the line in your file, such as
`shaders/liquid.wgsl: line 12: …`. The material's inspector shows it too, and the
file gets the mark **Mistake** in the **Assets** tab. Until it is mended, objects with
the shader are pink and black. The game goes on.

A shader file cannot have bindings (`@group`) or entry points (`@fragment`).

## Examples

All of these are in `games/custom_shaders/shaders`.

![A striped banner on a wall with bullet holes, three glasses with colored liquids and a pane of green glass in front of a figure](https://arealengine.com/img/docs/own-shaders.webp "All of the examples in one scene.")

### A liquid that shows a number

`liquid.wgsl` cuts a closed mesh off at a level. **See-through** is **Holes** with
**Holes below** at 0.5, and **Show both sides** is on. Where the front is cut away, one sees the inside
of the back. It is painted like the surface of the liquid:

```wgsl
out.alpha = 0.5 + (level - at.world.y) * 20.0;
if !at.front {
    out.normal = vec3(0.0, 1.0, 0.0);
}
```

The script `drink.lua` sets `fill` to the number, and lets the surface swing with `tilt`.

### Glass

`glass.wgsl` needs **See-through: Glass**. `behind` gives the picture without the glass, a
little moved:

```wgsl
let seen = behind(at, on_screen(out.normal) * -bend);
out.behind = vec4(seen.rgb * tint.rgb, seen.a);
```

The last number is 0 where that picture is not made, as with low quality. The glass is
then blended over what is behind it with `color` and `alpha`, so set those too. Other
see-through things are not seen through glass.

### Bullet holes

`bullet_hole.wgsl` goes onto a small plane that a script puts where a ray hits. `vertex`
lifts it a little off the wall, and `at.origin` makes every hole look different. Hundreds
of them have one material, and are drawn at once.

```lua
local ray = camera.ray()
local hit = physics.raycast(ray.origin, ray.direction, 100)
if hit then
	local n = hit.normal
	spawn("bullet_hole", hit.point, vec(math.deg(math.acos(n.y)), math.deg(math.atan(n.x, n.z)), 0))
end
```

### Cloth in the wind

`banner.wgsl` moves the corners of a plane that has many of them, and paints stripes with
smooth edges.

## What it costs

A shader file is a program of its own, which is built when it is first seen. That takes a
moment in a browser, so use one file for many materials instead of one file each. Things
whose corners move, or which have holes, draw their shadow in every picture.

---

# Worlds from text

Write what a landscape is made of, such as a stream, a lane, a house next to it
and a wood, and get ground, water and things in the right places. The work is
done by [Via](https://github.com/softmarshmallow/via), a free program by other
people. The editor starts it and makes a prefab of the result.

![A world in the editor with a stream between green hills, a lane that crosses it, a cottage and round trees](https://arealengine.com/img/worlds.webp "A world that was built from text.")

Via is still new, and its files may change. This editor uses version `1.0.0a2`.

## Install Via

Via does not come with the engine. Open **File > Worlds…** and press **Download
and install**. It is loaded from PyPI together with NumPy, about 35 MB, into a
folder of its own. You need Python 3.11 or newer.

If you already have Via, the editor finds it on the `PATH`. The variable
`REAL_ENGINE_VIA` can name the folder of a Python environment that has it.

Finished games contain only the built world. Players need neither Via nor Python.

## Make a world

1. Open **File > Worlds…**, type a name and press **New world**. It starts with
   a small example: a stream with a ford, a lane, a cottage and a wood.
2. Press **Edit text**. The file is `worlds/<name>.toml` in your project.
3. Press **Build**. The world appears in the open scene, with its middle at the
   point zero.

Change the text and build again as often as you like. The world in the scene is
renewed, and everything else in the scene stays.

```toml
[feature.stream]
kind = "beck"
authority = "anchored"
path = [[95, 160], [84, 104], [102, 52], [92, 0]]

[instance.cottage]
asset = "house_low"
ground = "pad"
margin = 1
on = { ref = "lane_west", t = 0.55, offset = 12 }
face = "toward"
```

All sizes are meters. `x` goes east and `y` goes north. In the engine, north is
`-Z`. Everything else that Via understands is in
[its own documentation](https://github.com/softmarshmallow/via).

## What you get

The files are in `worlds/<name>/`:

| File | What it is | When you build again |
|---|---|---|
| `<name>.prefab.ron` | The whole world | renewed |
| `land.glb`, `ground.png` | The ground, its water and its colors | renewed |
| `ground.material.ron`, `water.material.ron` | How they look | kept |
| `tree_oak.prefab.ron` and others | One for each kind of thing | kept |
| `house_small.glb` and others | The simple shape of each kind, except plants | renewed |

- The ground is solid, and so are the things that Via calls solid. A tree is
  solid only at its trunk.
- Trees and bushes grow by themselves: each is a `Plant`, see
  [Landscapes](https://arealengine.com/docs/landscape.md#trees-and-bushes), in the size and color Via gives.
- Roads, lanes and trails become paths in **Paths**, see
  [Landscapes](https://arealengine.com/docs/landscape.md#paths-and-roads). A freeway is asphalt with white
  lines, a street has cobblestones, a road gravel, and the rest is earth.
- Houses and rocks are simple shapes at first. To use a better
  model, open the prefab of that kind and put your model in place of the shape.
  Every house of that kind changes, and building again keeps it.
- Points with a name become empty objects in **Places**. Scripts can find them,
  for example to know where the player starts.
- One can dive in a flat pond. A stream that runs downhill has no single level,
  so it is only a surface.
- The ground has at most 512 squares along its longer side. Larger worlds get
  coarser ground.

Do not change the world's prefab itself, because the next build overwrites it.
Put your own things next to it in the scene.

## Steps that run programs

A world can bring programs of its own. Via skips those until you allow them, and
the editor then tells you which ones were skipped. Read them first. To allow
them, run `via trust worlds/<name>.toml` in a terminal. The editor and its
assistant never do that for you.

## With an assistant

An assistant builds worlds with the tool `world_build`. It can write the text
itself, so you can ask for "a valley with a village at the ford". It cannot
install Via: that download is up to you.

---

# User interfaces

Text, pictures, buttons and bars on the screen. They are objects in a scene like
all others, made with **Create > Interface** and arranged in the **Game** tab:
click to select, drag to move, hold Ctrl for steps of 10.
`games/coin_rush` has a score, menus, a choice of levels, settings, and a stick for
fingers to look at.

[![The menu of Coin rush: a selection moves over its buttons, a slider changes, and the game starts](https://arealengine.com/clips/docs/menu.webp "The menu of Coin rush, used with the arrow keys only.")](https://arealengine.com/clips/docs/menu.mp4)

![The Create menu of the editor with the parts of an interface](https://arealengine.com/img/docs/create.webp "The parts in the Create menu.")

## Ready-made parts

The **Interface** tab next to the assets has finished buttons, switches, text
fields, windows and whole menus. Click one to add it, or drag it to its place in the
Game tab. They are also in **Create > Interface**. If a list is selected, a new part
goes into it.

![The Interface tab of the editor below the scene, with a picture of every part](https://arealengine.com/img/docs/parts.webp "The Interface tab. Click a part to add it.")

| Group | Parts |
| --- | --- |
| Buttons | Main, normal, outlined, plain, danger, big, small and icon button |
| Settings | Switch, checkbox, options, slider, choice list, stepper, text field, search field, tabs |
| Show | Title, label, progress bar, health bar, hint |
| Boxes | Panel, scroll list, window, dialog |
| Screens | Main menu, pause menu, settings window |

Each part is made of normal objects. Open it in the hierarchy, and change, move or
delete whatever is inside. Nothing links it to the original. To use your own version
again, make a prefab of it.

All of them work with the mouse, fingers, the keyboard and a gamepad, and look
different when they are hovered, pressed, chosen with keys or disabled.
`games/interface_parts` shows every part in every state and theme.

## Themes

A theme has the colors, corners, lines and fonts of all parts. Press **Theme** in the
Interface tab to choose one of six: Midnight, Daylight, Candy, Terminal, Parchment
or Contrast. The colors, corners, fonts and the speed of movements below them can be
changed, and the whole game follows at once.

![The same parts in different themes, from a dark blue to a green terminal and yellow on black](https://arealengine.com/img/docs/themes.webp "The themes. Every game can change them.")

- **UiStyle** makes any element follow the theme. **Look** says as what: `Primary`
  is the button most players want, `Panel` a box, `Note` a text that matters less.
  Turn off **Colors**, **Corners** or **Font** to use those of the element's
  UiPanel and UiText instead.
- **UiTheme** on an object gives it and everything inside a theme of its own.
- Interfaces without a UiStyle never change with the theme.
- A script changes it while the game runs: `ui.theme("Candy")`, or only a part
  with `ui.theme(nil, { corner = 20 })`.

## Sizes

Lengths are in units. The shorter side of the screen always has 720 of them, so
an interface looks the same on a phone and on a large monitor.

## UiElement: where it is

| Field | Meaning |
| --- | --- |
| Anchor | The corner, edge or middle of the surrounding area it sticks to |
| Position | How far from there, to the right and down |
| Size | 0 makes it as large as its content |
| Fill | Adds a part of the surrounding size. `1, 1` fills everything |
| Padding | Empty space inside its edges |
| Visible, Opacity | Also apply to everything inside |
| Order | Higher numbers are on top, and come later in lists |
| Follow | Stays at the object in the world that it belongs to, for names and health bars |

The surrounding area is the screen, or the element it is inside of in the
hierarchy.

![The Game tab with a selected button of the interface and its settings](https://arealengine.com/img/docs/editor.webp "A button in the Game tab. Drag it to move it.")

## What it shows

- **UiPanel**: a box or a picture. Slice keeps that many pixels at the edges of
  an image from being stretched, for frames.
- **UiText**: lines break where the element ends if it has a width. All
  languages work that the font has letters for. Import `.ttf` or `.otf` files to
  use other fonts. The engine brings one in which all letters are equally wide:
  write `monospace` as the font. `colors` and `palette` give single letters their own
  color, see [Worlds made of letters](https://arealengine.com/docs/2d.md#worlds-made-of-letters).
- **UiIcon**: an icon of the large set that comes with the engine, alone or in front of the element's UiText. Press
  its name in the inspector to search for one, or look at
  [phosphoricons.com](https://phosphoricons.com). **Filled** is easier to see on
  top of a game, and so is an **Outline**.

![A list of icons with a search field next to the settings of a button](https://arealengine.com/img/icon-picker.webp "Searching for an icon.")

- **UiBar**: health, progress, or a slider that players can move.
- **UiButton**: makes an element clickable. A normal button also has a UiPanel
  and a UiText.
- **UiList**: puts what is inside below or beside each other, in the order of
  the hierarchy. **Wrap** starts a new row where there is no more room to the
  right, so that the same list fits a wide screen and a phone.

## What it does

The ready-made parts use these. They can be added to any element.

- **UiToggle**: is on or off, and changes when it is pressed. With **One of many**,
  it turns off the others next to it, as tabs do. **Shows** is the name of an
  object that is only there while it is on, such as the page of a tab.
- **UiChoice**: one of several texts, in a list that opens or with an arrow on each
  side.
- **UiField**: players write in it. **Kind** is `Text`, `Number` or `Secret`, which
  shows dots, and **Longest** is the most letters it takes. It has one line.
- **UiScroll**: shows a part of what is inside, and moves it with the wheel, a
  finger, the bar, Page up and Page down, or the right stick. Give it a size, and a
  UiList for its rows.
- **UiWindow**: opens on top of the rest. **Blocks** keeps players from using what is
  behind it, **Escape** lets Escape and B close it, and **Moves** lets the mouse drag
  it.
- **UiOpen**: a button with it shows or hides the object with the name in **Opens**,
  and **Closes** closes the window it is in. Menus work without a script that way.
- **UiFade**: fades an element in and out when **Visible** changes, and lets it come
  from a little away.
- **UiHint**: explains the element in a small bubble, when the mouse rests on it, keys
  chose it or a finger stays on it.

A button that is not **Enabled** is pale and cannot be pressed.

## Control

Mouse and touch work by themselves. With the arrow keys, the control pad or the
left stick, players choose a button or slider, and Enter, Space or the lower
gamepad button (A) presses it. Turn off **Keyboard** for buttons that are on
screen while the game goes on, so that these keys only control the game.

Tab goes to the next one and Shift+Tab back, the shoulder buttons (LB and RB) change
tabs, and Escape or B closes the window in front. While a window blocks what is behind
it, keys stay inside of it.

In a text field, arrows, Home and End, Shift to select, Ctrl+A, C, X and V and double
clicks work as in other programs. Enter ends writing. In a browser on a phone, the
phone's keyboard opens. With a gamepad, up and down change the letter and right goes
on to the next.

Interfaces also work while the game is stopped with `time.set_speed(0)`.

## Scripts

A script hears about its own element and everything inside, so one script can
take care of a whole menu. See [scripting](https://arealengine.com/docs/scripting.md).

```lua
function Settings:on_toggle(part, on)
    if part.name == "Mute" then audio.set_volume("music", on and 0 or 1) end
end

function Settings:on_choose(part, index, text)
    print(part.name .. " is now " .. text)
end

function Settings:on_submit(field, text)
    self.player = text
end
```

`part.on`, `part.choice` (counted from 0), `part.scroll`, `field.text` and
`field.writing` can be read and set, and `part:fade(0)` lets something disappear.
`spawn("ui dialog")` makes a ready-made part: `ui ` and its name in small letters.

`find("Heart").icon = "heart-break"` shows another icon, and `""` shows none. In C#,
it is `Find("Heart").Icon`.

`find("Jump").held` says whether the mouse or a finger holds a button or slider
down right now, which is what buttons on a touch screen need. In C#, it is
`Find("Jump").Held`. Several fingers can hold a button each. A finger that came
down on the interface does not act as the mouse, so the next one on the game
does: `input.mouse("left")` and `input.cursor()` follow that one, and
`input.dragged()` says how far it was dragged, for looking around.

`find("Stick").held_at` says where on the button the finger is: X to the right and
Y up, with 1 at the edges, and `nil` when nothing holds it. That makes a round
button a stick to walk with:

```lua
local at = find("Stick").held_at
local walk = at and at:limited(1) or vec()
```

`ui.size()` is the size of the screen in units. Its shorter side always has 720, so
`ui.size().x < ui.size().y` is a phone held upright, and a script can put a menu
below the game instead of beside it. `scripts/interface.lua` in `games/coin_rush`
does all of this. In C#, they are `Find("Stick").HeldAt` and `Ui.Size()`.

## Icons in your own games

The icons are from Phosphor and free to use, also in games that you sell. Their
license (MIT) asks you to include its text, for example in the credits. It is in
`crates/real_ui/icons/LICENSE.txt`.

## From Rust

```rust
let menu = (UiElement::default(), UiPanel::default(), UiList::default());
let menu = world.spawn(menu).id();
world.spawn((UiText::new("Play", 30.0), UiButton::default(), ChildOf(menu)));

fn play(state: Res<UiState>) {
    for event in &state.events {
        if let UiEvent::Clicked(button) = event { /* ... */ }
    }
}
```

---

# Common questions

Short answers about A Real Engine: what it costs, where games run, and what is
missing.

## What is A Real Engine?

A game engine for 2D and 3D games, with an editor for Windows. You build scenes
in the editor and write the game in Lua, JavaScript, TypeScript or C#, or connect
nodes [without writing code](https://arealengine.com/docs/visual-scripting.md). The engine itself is written in Rust, and its source code is open.

## What does it cost?

Nothing. It has the MIT license: no fees, no share of your sales, no account and
no logo before your game. That also holds for games you sell. The libraries
inside have licenses of their own, and an exported game comes with their texts in
`licenses.txt`.

## Can I make a game without writing code?

Yes. Scripts can be made of [nodes that you connect with the mouse](https://arealengine.com/docs/visual-scripting.md).
The preset **Jump and run** comes made of nodes if you want, and
any script of nodes can be shown as Lua or JavaScript when you are curious.

## Do I need to know Rust?

No. Games are written in [Lua](https://arealengine.com/docs/scripting.md),
[JavaScript or TypeScript](https://arealengine.com/docs/javascript.md) or [C#](https://arealengine.com/docs/csharp.md), and all have the same
functions. But you can write a whole game in Rust if you want, or only the parts
that have to be fast, next to scripts and scenes from the editor.
[Games in Rust](https://arealengine.com/docs/rust.md) shows both.

## Can I use my scripts from Unity?

Many of them, as they are: save the C# file into the project's `scripts` folder.
Scenes, prefabs and materials have to be made anew.
[Scripts from Unity](https://arealengine.com/docs/unity.md) lists what works, what is different and what is
missing. A Real Engine has no connection to Unity Technologies.

## Where do games run?

On Windows, and in browsers with WebGPU or WebGL2. Android is next. Linux, macOS
and iOS are planned, and nobody has built or tested them yet.

The editor exports a finished game for Windows with one click, and for
[browsers](https://arealengine.com/docs/projects.md#for-browsers) too, whichever language its scripts are in.

## Can an AI assistant make games with it?

Yes, that is one of its main ideas. The editor comes with a server for the Model
Context Protocol (MCP). An assistant such as Claude Code can make a project,
build scenes, write scripts, take pictures of its work and play the game, all in
your open editor while you watch. Its steps can be undone like your own.
[Working with an assistant](https://arealengine.com/docs/assistant.md) explains how, and
[the list of tools](https://arealengine.com/docs/assistant-tools.md) says what it can do.

You do not need an assistant. Everything works by hand too.

## What is different from other engines?

Many good engines exist, and most are older and larger. This one puts a few
things together: an editor, games that run in a browser tab, scripts in Lua,
JavaScript or C#, tools for an assistant as a part of every feature, and water, snow, grass and
roads that are ready to use. It is small enough to read.

## What is missing?

The engine is young. There are no apps for phones, and
no way for characters to find a path around obstacles.

## What does the editor need?

Windows 10 or 11 and a graphics card with DirectX 12 or Vulkan. C# scripts also
need the .NET SDK 10.

## What if the editor or a game does not start?

At its first start, the program tries the ways to your graphics card one after
the other: Vulkan, DirectX 12 and OpenGL. If the driver
crashes with one of them, the next one is used, and what worked is remembered. If
none works, a message says so. A newer graphics driver often helps.

What happened is written to `%LOCALAPPDATA%\A Real Engine\reports`. Please add the
report to an [issue on GitHub](https://github.com/sysoutch/A-Real-Engine/issues).
It names your graphics card and the versions of its driver and of the program.
Nothing is sent by itself.

## How do I get a new version?

From within the editor: **Check for updates** in the hub or in the **File** menu.
[New versions](https://arealengine.com/docs/projects.md#new-versions) shows how it goes on.

## What if an update does not work?

The editor opens again as it was and says so. **Try again**, or download the
setup from its page and run it over the old version. What the installer did is
in `%LOCALAPPDATA%\A Real Engine\updates\install.log`. An assistant that is
connected can stay so: it waits until the editor is open again.

## How do I start?

[Download the setup](https://arealengine.com/#start), open A Real Engine, and make a
project from a preset. It can be played at once.
[Starting a project](https://arealengine.com/docs/projects.md) shows each step. To see what the engine can do
first, [play a game in the browser](https://arealengine.com/play/glyph_mine/).

## Where is the source code?

On [GitHub](https://github.com/sysoutch/A-Real-Engine). Mistakes and wishes are
welcome there too.
