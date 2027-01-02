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
the editor while you watch: see [Working with an assistant](assistant.md).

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

A project starts from a **preset**, which is a small game put together from the choices below, or
from a [finished game](#finished-games).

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
in the editor under **Project**. A finished game can be exported for Windows,
Linux and browsers, see [below](#exporting-a-game). Apps for phones follow.

### In which language

![The end of the sidebar, with Lua, JavaScript, TypeScript, C# and nodes, and C# chosen](https://arealengine.com/img/docs/new-languages.webp "The same small game in the language that you know.")

Every game type comes in every language and plays the same in all of them. Not sure? Take
Lua, which is the shortest to read.

- [Lua](scripting.md), [JavaScript and TypeScript](javascript.md) and [C#](csharp.md) run on
  Windows, in browsers and on phones.
- C# needs the .NET SDK on your computer, and the page says so if that is missing. In browsers,
  it makes a game [larger to download](csharp.md#in-browsers).
- [Nodes](visual-scripting.md) are connected with the mouse. So far, only **Jump and run**
  is ready-made with them.
- [Rust](rust.md) is not among them, because it is compiled into a program of its own.
  The guide shows how to begin.

This is only the start. Scripts in other languages can be added to any project and work
together.

### Finished games

Choose **Finished game** under **Start from** to get a complete copy of one of our demos, with
all its scenes, models, materials, sounds and scripts. It is the fastest way to see how
something is done, and everything in it can be changed or used in your own game.

The games do not come with the editor, which keeps its installer small. The editor downloads one from
[GitHub](https://github.com/sysoutch/A-Real-Engine/tree/main/games) when you create a project from it. The size is on its
picture. The files stay on your computer, so the next project made from the same game needs no internet.

![The page for a new project with the finished games, and Landscape chosen](https://arealengine.com/img/docs/finished-games.webp "Each of them opens as a project of your own.")

| Game | What it shows |
| --- | --- |
| Landscape | Water, grass that bends, trails in snow, a road, a floor with reflections |
| Gem digger | Ground made of volume, which the player digs into |
| Meltdown | Rock that melts, a weapon in first person |
| Coin rush | Levels, a menu with settings, enemies, music |
| Glyph Mine | A 2D game made of ASCII letters, with light and traps |
| Crate crash | [Input actions](input.md), two players at one computer, keys that players can change |
| Race | A race with opponents and laps, in which cars and trees are [sprites with pictures from all around](2d.md#fake-3d), or models |
| Coin party | [Playing together](multiplayer.md) over the network |
| Sky garden | A game written with [three.js](threejs.md) |
| Custom shaders | Materials with [shader files](shaders.md) of their own: comic dots, a planet, a portal, a hologram, a statue that burns away, a shield, glass, liquid and more |
| Interface parts | Every ready-made button, setting and menu, in all themes |

They bring their own cameras and script language, so there is nothing else to choose but
the platforms. Sky garden is written in JavaScript, and the others in Lua. The scene of Sky garden
is almost empty in the editor, because its script makes the islands when the game starts.

## More room for a tab

| To | Do this |
| --- | --- |
| Fill the window with the Scene, the Game or any other tab | Double-click on the tab, or the arrows at the end of its row, or Shift+F11 |
| Use the whole screen | The corners beside the arrows, or F11 |
| Go back | The same again. Esc also leaves the full screen |

The Game tab in full screen shows only the game, as your players will see it. While
it plays, the first Esc gives you the mouse back and the second one leaves the full
screen. The **View** menu has all of this too, and every tab.

## The whole screen

Players of an exported game turn between a window and the whole screen with **F11** or
**Alt+Enter**, on computers and in browsers. You need no script for it. Two settings of the
project change that:

- **Full screen**: the game opens on the whole screen instead of in a window. A browser
  allows that only after the player did something, so there it happens with the first click.
- **Full screen keys**: turn this off if your game needs F11 or Alt+Enter for something else.

For a line in your settings menu, scripts can read and change it, in every language:

```lua
display.set_full_screen(not display.full_screen())
```

```ts
display.setFullScreen(!display.fullScreen());
```

```csharp
Display.SetFullScreen(!Display.FullScreen());
```

Ask `display.full_screen()` whenever the menu shows, because the player can change it without the
menu: with the keys, or in a browser with Esc. Browsers allow full screen only right
after a click or a key, so call it when the button is pressed and not when the game starts. Browsers on
iPhones do not allow it at all.

While you play in the editor, the function gives the Game tab the whole screen, and F11 does the same.

## How often a game draws

A game that draws as many pictures as the screen can show keeps the graphics card busy
and the fans loud, often for a difference that nobody sees. New projects therefore start
with sensible limits. They are in the settings of the project:

- **Frame limit**: at most 60 pictures a second. Choose more for a fast game, or 30 for
  a quiet one that should spare the battery of a phone. The game takes the nearest rate at
  which every picture stays on the screen equally long (*frame pacing*), so that movement
  looks even: 72 on a screen with 144 Hz, 60 on one with 60 or 120 Hz.
- **In the background**: at most 15 while another window is in front. The game goes on.
- **While paused**: at most 30 while the time of the game stands still, such as after
  `time.set_speed(0)` for a pause menu. A still picture needs no more. Stops shorter than a moment, such
  as that of a heavy blow, do not count.
- **Automatic quality**: where a computer or phone cannot keep up, the exported game draws
  a smaller picture, and then a simpler one.

A project from before has no limits until you choose them. In a menu, a script can let
the player decide, in every language:

```lua
quality.set_frame_limit(120) -- 0 is as many as the screen shows
quality.set_paused_frame_limit(30) -- the same while the game is paused
```

Some games pause in their own way, and their time goes on for the engine: a page made with three.js, or a
match over the network behind a menu. They say so with `quality.set_resting(true)`, and with `false` when it goes on.

Each picture waits until the screen begins its next turn, known as *vertical sync* or V-Sync. In games where every
moment counts, players like to turn that off with **V-Sync** in the settings of the project, or from a script. Then the exported game draws
as many pictures as the computer can, up to the limit, and answers the mouse a little sooner. Fast movement can show
a horizontal tear, and the graphics card has more to do. Browsers always wait.

```lua
quality.set_wait_for_display(false)
quality.set_frame_limit(0) -- as many as the computer can
```

Movement does not depend on it, as long as scripts use `dt`, the time since the last picture.

Keep a settings menu out of the limit for paused games: if it opens over a paused match that rests at 30 pictures
a second, no setting seems to change anything.

### Let players choose the graphics library

A game is drawn through a *graphics library*: Vulkan, DirectX 12 or OpenGL on Windows, WebGPU or WebGL in browsers.
The engine picks one that works, and tries the next if a driver fails. Players whose computer does better with another one
can choose it in your settings. A program can only change it when it starts, so offer to start again:

```lua
quality.graphics()         -- what draws now, such as "vulkan"
quality.graphics_choices() -- what one can choose here, empty where there is no choice
quality.set_graphics("directx")
restart()                  -- ends the game and starts it again
```

The choice is kept for the next starts. If it does not work on that computer, the game starts with another one and forgets it.
In the editor there is no choice, because the game shares its window.

The editor saves power as well: it draws at full speed while you work, less often when you
do not touch anything, and hardly at all while another window is in front.

## Exporting a game

**File → Export…** asks whether the game is for a computer or for browsers, then for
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
- **Version** and **Publisher** under **Project** stand in the properties of the program, on
  the page **Details**. Raise the version, such as `1.2.0`, for each one that you give away: then
  you know which one a player has. The publisher is you or your studio, and may stay empty.
- Windows may warn about a program it does not know. Only a signature with a certificate changes
  that, not the name of the publisher.

### Fast JavaScript

A game with scripts in JavaScript or TypeScript has one more choice in the window of the
export, and under **Project**. With **Fast JavaScript**, the game compiles its scripts while
it runs (*just-in-time compilation*), with V8, the JavaScript engine of Chrome.

- Scripts that calculate much get several times faster. Small ones that move a few
  things do not show a difference.
- The program gets about 60 MB larger.
- It is on by itself if a script imports [three.js](threejs.md), and off otherwise.
- It is for games on computers. Browsers always compile JavaScript.
- **Play** in the editor does without it, so an exported game can be faster than there.

An installed editor downloads the player for it at the first export, see [Players](#players).
One that was built from source needs it once, and again after changes to
the engine. Without it, the game is exported as usual and the message says so. On Windows:

```
cargo build --release --config .cargo/v8.toml --features real_runtime/v8 --bin real_player_fast
```

On Linux, `installer/players.sh` makes it with the others. The first build downloads V8.

### Shaders that are ready before the first level

A *shader* is a small program on the graphics card that draws a material. The graphics driver has to build
each one for its own card, which takes a moment, and keeps it afterwards. So a game waits longest the first time
a level is played on a computer, and again after an update of the driver.

Games whose scripts bring their own shaders, such as those made with [three.js](threejs.md), can do this while the
player is still in the menu. For that they need to know which ones will be needed:

1. Press **Play** and visit each level once, or whatever else looks different. The engine writes the file
   `shaders.list` into the project.
2. Export the game. The list comes along, and the game builds the shaders in the background from its start on.

- What the scene on the screen needs always comes first.
- A game adds to the list what it meets on a player's computer, for the next start.
- After changes to your shaders, play once more before you export. An old list does no harm: what it
  does not have is built when it is needed.
- Lists of another version of the engine are left aside. Games in browsers do without one.

### The start screen

Before its first scene, an exported game shows "Made with A Real Engine" for a moment.
The first scene is loaded meanwhile, and any key, click or touch ends it early. It is
the same on computers, on phones and in browsers.

It is yours to change, under **Project**:

- **Start text** and **Start picture**: for example "A game by" with the logo of your studio
- **Start picture** also has the engine's logo in four versions: in polished gold, in 3D, as a clear cut gem that
  turns and bends the light, in pixel art, and in ASCII, made of letters. Point at the small picture in the settings to see it move
- **Start color** and **Start time**: what is behind it, and how long it stays
- **Start screen**: untick it, and the game begins right away

**Play** in the editor leaves it out.

![The words Made with above a golden gem and the name A Real Engine: of polished gold, as a clear cut stone, in pixel art and made of letters](https://arealengine.com/img/docs/start-screen.webp "The start screen with the versions of the logo.")

### For Linux

The files are the same as [for Windows](#for-windows), but the program is called `My game`, without an ending,
and has no icon of its own.

- On Windows, the editor writes one packed file, `My game.tar.gz`. Give it away as it is: players unpack it
  and start `My game` in its folder.
- On Linux, the editor writes a folder that you can start right away. Pack it as `.tar.gz` to give it away.
- Do not use `.zip`. Linux keeps with each file whether it can be started, and many programs for
  `.zip` lose that.
- A downloaded editor on Windows fetches the player for Linux at the first export, see [Players](#players).
  One that was built from source looks for it in `dist/linux_player`, which `installer/players.sh linux` makes on Linux.
- On Linux, the downloaded editor comes with the player. One that was built from source needs the player next to it:
  `cargo build --release -p real_editor -p real_runtime` makes both. That player contains the
  names of your folders, and so your user name. For a game to give away, run
  `installer/players.sh linux` first, and again after changes to the engine.
- A game runs on systems that are as new as the one its player was built on, or newer. The player of a
  downloaded editor runs on 64-bit systems from about 2022 on, such as Ubuntu 22.04.

### Exporting on Linux

An editor on Linux exports for Linux, Windows and browsers. The downloaded one fetches the players for
Windows and browsers when you first export for them, see [Players](#players). For an editor that was built from source, they are built once, and again after changes to the engine:

```
installer/players.sh
```

Add `web`, `windows` or `linux` to build only one of them. It needs Rust from
[rustup](https://rustup.rs), `wasm-bindgen` in the version that it names, and the
compiler for Windows: `mingw-w64-gcc` on Arch, `gcc-mingw-w64-x86-64` on Debian and
Ubuntu. For games with C# scripts in browsers, it also needs the .NET SDK, and fetches
.NET for browsers.

A game for Windows that was exported on Linux has the engine's gem as the icon of
its program. Only an editor on Windows can put the game's own there.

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
- What scripts [save](scripting.md#saving) stays in the browser of each player.
- On phones, the game shows [buttons for fingers](interface.md) if it has some.
- On phones, the game fills the screen from the first touch on, without the
  browser's address bar. After leaving that, the next touch brings it back.
  Browsers on iPhones do not allow it: there, players choose **Add to Home Screen**
  and start the game from its icon. To keep the address bar, turn off **Phone full
  screen** in the project's settings.
- F11 fills the screen with the game, as on computers. See [the whole screen](#the-whole-screen).
- The engine is about 28 MB, and about 9 MB or less when the website compresses it (gzip
  or Brotli). Most hosts do. `game.pack` is compressed already.
- With WebGPU, the game is ready about a second after it is loaded. With WebGL 2 on
  Windows, a 3D game takes about ten seconds the first time, and a 2D game two.
- Each material that comes with the engine takes some of that time, so a game only
  gets those ready that its scenes, prefabs or scripts name.
- Export into an empty folder, or into the one of the last export. An
  `index.html` that is not from an export is never replaced.
- An editor that was built from source needs the player for browsers once:
  `web\build.ps1 -Player`, or on Linux `installer/players.sh web`.

### Players

A *player* is the program that runs an exported game. The editor comes with the one for the system it runs
on. To keep its own download small, it fetches the others when you first need them:

- for browsers
- with [fast JavaScript](#fast-javascript)
- on Windows for Linux, and on Linux for Windows

The window of the export shows how large the download is, and **Cancel** ends it. Each version of the editor
downloads a player once. After that, exporting works without internet. The files come from the release of the same
version on GitHub, and only those with the right checksum are used.

For a computer without internet, get the file with `player` in its name from the
[page of your version](https://github.com/sysoutch/A-Real-Engine/releases) on another one, and put it into the
folder of the editor, next to its program.

### Without the window

An assistant does the same with the tool `project_export`, and a script with
`real_editor --export <project folder> <folder>`, which opens no window. Add `windows`,
`linux` or `web` at the end to say what for.

## Game types

The names of the scripts are those in Lua. In C#, `fly_camera` is called `FlyCamera`.

| Game type | You get | Scripts to look at |
| --- | --- | --- |
| Empty | A small island, a camera, a light and boxes that fall | none |
| Jump and run | An island in the morning with platforms and coins, in 2D a [level of tiles](2d.md#levels-painted-with-tiles) | `walk` or `run`, `pickup`, `counter` |
| Shooter | An old arena in autumn, with targets | `shoot`, `bullet`, `aim` |
| Kart | A track over an island, with spectators, a pond and a ramp, and cars to choose from | `kart`, `garage`, `chase` |
| Flying | A runway by the sea, rings between islands, and four planes | `plane`, `hangar`, `fly_camera` |
| Blocks | A meadow of blossom trees to build on | `blocks`, `aim` |
| Adventure | Two walled gardens at night, with fires, signs, gems, a horse to ride in 3D, and a slime that [finds its way](walking.md) to the player | `sign`, `pickup`, `slime` |
| Puzzle | A temple in the snow, with crates to push onto marks | `step`, `puzzle` |
| Hybrid | A course of crates that is 3D, low poly, 2D or pixel art, all of it also in ASCII, seen from every side | `hybrid`, `walk`, `follow` |
| Realistic room | A furnished room in daylight that bounces off its walls, to walk through. Only in 3D and first person | `walk`, `first_person` |

Every project is small on purpose: a scene, a player, a camera and a few short
scripts in its `scripts` folder. They are starting points, so change and
delete what you like. [Scripting](scripting.md) explains how they work.

![Small games: a jump and run, a shooter, a kart race, a flight, blocks, an adventure and a puzzle](https://arealengine.com/img/docs/games.webp "What the game types make, most of them in 3D here.")

![The same kinds of games in 2D: from the side with trees, hills and clouds behind, and from above with roads, paths, walls and snow](https://arealengine.com/img/docs/games-2d.webp "The game types in 2D. All pictures in them are taken from 3D models of the engine.")

### Hybrid

One world, and whoever plays decides how it looks: 3D, low poly, 2D, pixel art,
or pictures that stand in the 3D world, painted or in pixel art. **L** changes the
look, **V** the camera, and **T** shows whatever is seen as ASCII, made of colored letters. The buttons at the top
do all of it, also with a finger. ASCII is remembered for the worlds with depth and for the flat ones separately:
`ascii_3d` and `ascii_2d` of the script `hybrid` say how the game starts. There is first person, third person, from the side, from above and isometric. The flat
worlds have those from the side and from above.

![One small world in its looks side by side: 3D, low poly, 2D, pixel art and colored letters](https://arealengine.com/img/docs/hybrid.webp "One world in several looks, the last of them in ASCII.")

[Play it in the browser](https://arealengine.com/play/hybrid/): the project `games/hybrid` adds music, a menu for
pauses and an end to it, and every coin shows the world in another look, some of them in ASCII.

The player always moves in the same 3D world, with the same collisions. The object **World** holds a group for
everything that is seen, and `hybrid` [switches the groups off and on](scripting.md#switch-objects-off-and-on),
together with the look of all images and the settings of the camera. All of them are loaded ahead of time, so that
changing the look does not stop the game. To make a game of your own from it, take out
what you do not need: delete a group, its button in **Choices** and its line in the script. As 2D, the
project starts with the flat look, and as 3D with the camera that you choose under **Default camera**.

### Realistic room

A start for games that should look like a photo. Sunlight falls through a window and bounces off the floor and the
walls (global illumination), the fabrics, stone and wood have normal maps, corners are shaded softly (ambient
occlusion), and dust floats in the light. Everything in it is a separate object, from the sofa to the cup on the table: move
it, delete it, or give it another material in the Inspector.

![A sofa, a table and a shelf in sunlight that falls through a large window](https://arealengine.com/img/docs/quiet-room.webp "The room of the demo Quiet room, which this project starts with.")

The bounced light is worked out ahead of time and kept in `light/main.light`. After moving large things or changing the
sun, work it out again: [Realistic light](realistic-light.md) shows where, and how to do the same in a scene of your own. To walk
through as a figure instead of only eyes, put one into **Body**, which is inside **Player**.

The models and textures take about 38 MB, which the editor downloads the first time. All other game types work without internet. For a game in the browser, make the images
smaller or take out what you do not need.

### What is around the game

Every game type has a place of its own, with its own light, sky and weather. All of it can
be changed, and nothing in it is special to a new project:

- In 3D, the island is [ground that can be shaped](terrain.md) from the folder `terrain`: press
  **T** and pull up a hill. Trees, bushes, rocks and ruins are [built in](objects.md) and change in the Inspector,
  and paths and roads follow [points that you move](landscape.md). What only decorates lies in **Scenery** in the
  hierarchy.
- In 2D, the ground is a [level of tiles](2d.md#levels-painted-with-tiles) that you paint on. Worlds
  seen from above use the tiles **island**, with grass, sand, paths, roads, water, snow and walls. Everything
  that stands on it is a picture from the folder `images`, made from one of the engine's 3D
  models. Each has bumps for [light](2d.md) and a version in pixel art, which
  `style.set("pixel art")` shows.
- The player in 2D has **Sprite Moves**, which picks the pictures by how the player moves, and
  **Sprite Foot**, so that players walk in front of a tree and behind it.

The figure and the crates of 3D projects are [built into the engine](objects.md), so they
need no files. Select **Figure** in the hierarchy to give it other clothes, hair and
colors. It has the animations Idle, Walk, Run, Jump, Cheer, Sit and Wave. Its
**AnimationStates** pick one by how fast the player moves, so no script has to. To use a
model of your own, put it into the `models` folder, right-click **Figure** and choose it with
**Replace with…** (see [Models](models.md)). Its animations need the same names, or
change the names in the states.

In the kart game, players first choose a car: a kart, a small car, a sports car, an
off-road car, a pickup or a van, in the color they like. Then they drive, drift with Space and jump over
a ramp. R brings them back to the start. C, or **Change car** on the screen,
brings the choice back. The cars are no models. The engine builds them from the
numbers of the component **Car** (see [Cars, airplanes and ships](landscape.md#cars-airplanes-and-ships)), and
**CarPhysics** makes them drive (see [Driving](landscape.md#driving)). The table at the top of
`scripts/garage.lua` has the size, speed, grip and extras of each. To use a model of your
own, put it inside **Player** in place of **Car** and delete **Garage**.

In the flying game, players take off, fly through the rings between the islands and land again.
W and S change the throttle, the arrows up and down move the nose, and A and D lean the plane into a turn. C
changes the plane while it stands: a trainer, a stunt plane, a biplane and a jet, all made by the
component **Airplane**. **PlanePhysics** makes them fly (see
[Flying](landscape.md#flying)). The table at the top of `scripts/hangar.lua` has the size, colors and speed of each.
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
| `switch_view` | Changes between two of them with the action "Change view" |
| `hybrid` | Changes between all of them, and how the world looks |
| `camera_2d` | Keeps the player in the picture of a 2D game. **Lowest** stops it from going further down |

![The same kind of game from different cameras: first person, free, from the side, isometric, from above and from a driver's seat](https://arealengine.com/img/docs/cameras.webp "Different ways of looking at a game.")

[![A player tries a van and a sports car in two colors, then drives around an island](https://arealengine.com/clips/docs/kart.webp "The kart preset: choose a car, then drive.")](https://arealengine.com/clips/docs/kart.mp4)

## Controls

Scripts ask what the player wants, such as "Move" or "Jump", and never for a key. So keys, gamepads and
fingers all work, and one place changes them: the tab **Input**.

```lua
function Player:fixed_update()
	local want = actions.vector("Move") -- x is right, y is up or forward
	self.entity.velocity = vec(want.x, 0, -want.y) * self.speed
end
```

More about it is in [Keys, gamepads and fingers](input.md).

With **Mobile** chosen, the scene has an object named **Touch** with a button for
every direction. Each one has the component **TouchControl**, which makes it a control for actions like a key. Any
number of fingers count at the same time. A finger that is dragged next to the
buttons turns the view, and in games seen from above or from
the side a tap shoots or builds at that place. On a computer the buttons are
hidden until someone touches the screen, unless the project is only for phones.

![A game on a phone, with round buttons for the directions and for jumping](https://arealengine.com/img/docs/phone.webp "A project for phones comes with buttons for fingers.")
