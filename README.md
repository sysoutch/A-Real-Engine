# A Real Engine

[![A meadow with tall grass, bushes, pines, crates and barrels next to a pond, and snowy hills behind, drawn by the engine](website/img/landscape.webp)](https://arealengine.com)

A game engine for 2D and 3D games, written in Rust. Build scenes in the editor,
write the game in Lua, JavaScript, TypeScript or C#, or connect nodes without
writing code, and run it on Windows or in a browser.

- **Try it in the browser:** [arealengine.com](https://arealengine.com) has a
  landscape to fly through, Coin rush, Glyph Mine and a platformer. Nothing to install.
- **Get it for Windows:** the setup is on
  [arealengine.com](https://arealengine.com/#start).
- **Work with an assistant:** an assistant such as Claude can build and play
  your game in the open editor while you watch.
  [How that works](docs/assistant.md).

The engine is young. `memory-bank/tasks.md` shows what works and what is planned.

## Pictures

All of these come from the engine.

| | |
|---|---|
| ![Coin rush: an island with trees, coins and a hero](website/img/coin-rush-small.webp)<br>Coin rush, a whole small game with several levels. Soon back on the website | ![A 2D platformer with a cottage, trees and mountains in layers](website/img/platformer.webp)<br>The 2D platformer. Soon back on the website |
| [![Glyph Mine: a dark mine with torches, a door, a crab and a hero, all made of letters](website/img/glyph-mine-small.webp)](https://arealengine.com/play/glyph_mine/)<br>Glyph Mine, a small game made of letters. [Play it](https://arealengine.com/play/glyph_mine/) | ![A world with a stream, a lane, a cottage and trees, open in the editor](website/img/worlds.webp)<br>A world built from a text file |
| ![The editor with Coin rush open: hierarchy, scene view, inspector and files](website/img/editor.webp)<br>The editor | ![The hub, where a new project is put together from presets](website/img/hub.webp)<br>The hub makes a project from presets |
| ![Paths of sand, earth, asphalt and snow in grass, each with another edge](website/img/roads.webp)<br>Paths and roads with edges of stones, snow and ice | ![Balls knocking over crates and treasure chests and a row of dominoes, with an explosion](website/img/knockdown.webp)<br>Physics and particles |
| ![Fire, smoke, sparks, an explosion, magic, glitter, confetti and dust at night](website/img/particles.webp)<br>Ready-made particles | |

## Start

Install [Rust](https://rustup.rs), then run this in this folder:

```
cargo run -p real_editor
```

Open `games/coin_rush` in the editor and press Play, or play it without the
editor:

```
cargo run -p real_runtime -- games/coin_rush
```

C# scripts also need the .NET SDK 10.

On Linux, the build needs a C compiler, `pkg-config` and the development files of
ALSA, D-Bus and udev. The editor asks for files through the desktop's
`xdg-desktop-portal`. There is no setup for Linux yet.

```
# Arch
sudo pacman -S --needed base-devel alsa-lib dbus systemd-libs xdg-desktop-portal
# Debian and Ubuntu
sudo apt install build-essential pkg-config libasound2-dev libdbus-1-dev libudev-dev xdg-desktop-portal
```

## Guides

- [Working with an assistant](docs/assistant.md) such as Claude, which builds
  and plays the game in the open editor while you watch, and
  [its tools](docs/assistant-tools.md)
- [Scripts without code](docs/visual-scripting.md), made of nodes with the mouse
- [Scripting in Lua](docs/scripting.md),
  [in JavaScript and TypeScript](docs/javascript.md) and [in C#](docs/csharp.md), and
  [all script functions](docs/script-api.md)
- [Games written for three.js](docs/threejs.md), which run in the engine
- [Scripts from Unity](docs/unity.md), most of which work as they are
- [Games in Rust](docs/rust.md), without the editor or together with it
- [3D models](docs/models.md), [things and figures](docs/objects.md)
- [Landscapes](docs/landscape.md), [ground to dig in](docs/terrain.md) and [rock that melts](docs/melting.md)
- [Figures that find their way](docs/walking.md) around walls and each other
- [Shaders](docs/shaders.md) of your own, for liquids, glass, bullet holes and more
- [Animation](docs/animation.md)
- [User interfaces](docs/interface.md)

## In the browser

Needs `rustup target add wasm32-unknown-unknown` and
`cargo install wasm-bindgen-cli --version 0.2.130`. In PowerShell:

```
.\web\build.ps1 coin_rush -Package real_demos
node web/serve.mjs
```

Then open http://localhost:8080/coin_rush/.

## License

[MIT](LICENSE). Icons are from Phosphor, also under the
[MIT license](crates/real_ui/icons/LICENSE.txt). The libraries and fonts that the
engine uses have their own licenses.
