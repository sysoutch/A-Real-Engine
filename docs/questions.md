# Common questions

Short answers about A Real Engine: what it costs, where games run, and what is
missing.

## What is A Real Engine?

A game engine for 2D and 3D games, with an editor for Windows. You build scenes
in the editor and write the game in Lua, JavaScript, TypeScript or C#, or connect
nodes [without writing code](visual-scripting.md). The engine itself is written in Rust, and its source code is open.

## What does it cost?

Nothing. It has the MIT license: no fees, no share of your sales, no account and
no logo before your game. That also holds for games you sell. The libraries
inside have licenses of their own, and an exported game comes with their texts in
`licenses.txt`.

## Can I make a game without writing code?

Yes. Scripts can be made of [nodes that you connect with the mouse](visual-scripting.md).
The preset **Jump and run** comes made of nodes if you want, and
any script of nodes can be shown as Lua or JavaScript when you are curious.

## Do I need to know Rust?

No. Games are written in [Lua](scripting.md),
[JavaScript or TypeScript](javascript.md) or [C#](csharp.md), and all have the same
functions. But you can write a whole game in Rust if you want, or only the parts
that have to be fast, next to scripts and scenes from the editor.
[Games in Rust](rust.md) shows both.

## Where do games run?

On Windows, and in browsers with WebGPU or WebGL2. On Linux, the engine is built
from source, and that is new and little tested. Android is next. macOS
and iOS are planned, and nobody has built or tested them yet.

The editor exports a finished game for Windows, [Linux](projects.md#for-linux) and
[browsers](projects.md#for-browsers) with one click, whichever language its scripts are in.

## Can an AI assistant make games with it?

Yes, that is one of its main ideas. The editor comes with a server for the Model
Context Protocol (MCP). An assistant such as Claude Code can make a project,
build scenes, write scripts, take pictures of its work and play the game, all in
your open editor while you watch. Its steps can be undone like your own.
[Working with an assistant](assistant.md) explains how, and
[the list of tools](assistant-tools.md) says what it can do.

You do not need an assistant. Everything works by hand too.

## What is different from other engines?

Many good engines exist, and most are older and larger. This one puts a few
things together: an editor, games that run in a browser tab, scripts in Lua,
JavaScript or C#, tools for an assistant as a part of every feature, and water, snow, grass and
roads that are ready to use. It is small enough to read.

## What is missing?

The engine is young. There are no apps for phones yet, no view that shows what costs time in a game, and no editor for animations.

## What does the editor need?

Windows 10 or 11, or [Linux](#how-do-i-get-it-on-linux), and a graphics card with DirectX 12 or Vulkan. C# scripts also
need the .NET SDK 10.

## How do I get it on Linux?

Versions from 0.6.0 on come with a package for 64-bit Linux, on the page of the
[newest release](https://github.com/sysoutch/A-Real-Engine/releases/latest). It needs a system
from about 2022 or newer, such as Ubuntu 22.04. Unpack it and start the editor:

```
tar xf a-real-engine-*-linux-x86_64.tar.?z
cd a-real-engine
./real_editor
```

`./menu.sh` puts it into the menu of your desktop. For a newer version, unpack its package over the
folder. `README.txt` in it names the libraries that it needs, which most desktops have. Linux is new and
little tested, so tell us what does not work.

You can also build the engine from its source code. Install [Rust](https://rustup.rs) and what the build needs:

```
# Debian and Ubuntu
sudo apt install git build-essential pkg-config libasound2-dev libdbus-1-dev libudev-dev xdg-desktop-portal
# Arch
sudo pacman -S --needed git base-devel alsa-lib dbus systemd-libs xdg-desktop-portal
```

Then get the code and start the editor. The first build takes a while:

```
git clone https://github.com/sysoutch/A-Real-Engine
cd A-Real-Engine
cargo run --release -p real_editor
```

The editor on Linux [exports games](projects.md#exporting-on-linux) for Linux, Windows and
browsers.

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
[New versions](projects.md#new-versions) shows how it goes on.

## What if an update does not work?

The editor opens again as it was and says so. **Try again**, or download the
setup from its page and run it over the old version. What the installer did is
in `%LOCALAPPDATA%\A Real Engine\updates\install.log`. An assistant that is
connected can stay so: it waits until the editor is open again.

## How do I start?

[Download the setup](https://arealengine.com/#start), open A Real Engine, and make a
project from a preset. It can be played at once.
[Starting a project](projects.md) shows each step. To see what the engine can do
first, [play a game in the browser](https://arealengine.com/play/glyph_mine/).

## Where can I ask or show my game?

On the [Discord server of URage](https://urage.net/discord/). In the editor, **URage on Discord**
in the hub and in the **File** menu leads there too.

## Where is the source code?

On [GitHub](https://github.com/sysoutch/A-Real-Engine). Mistakes and wishes are
welcome there too.
