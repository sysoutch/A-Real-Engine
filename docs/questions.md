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

Yes. Scripts can be made of [nodes that you connect with the mouse](visual-scripting.md),
like Blueprints in Unreal. The preset **Jump and run** comes made of nodes if you want, and
any script of nodes can be shown as Lua or JavaScript when you are curious.

## Do I need to know Rust?

No. Games are written in [Lua](scripting.md),
[JavaScript or TypeScript](javascript.md) or [C#](csharp.md), and all have the same
functions. But you can write a whole game in Rust if you want, or only the parts
that have to be fast, next to scripts and scenes from the editor.
[Games in Rust](rust.md) shows both.

## Can I use my scripts from Unity?

Many of them, as they are: save the C# file into the project's `scripts` folder.
Scenes, prefabs and materials have to be made anew.
[Scripts from Unity](unity.md) lists what works, what is different and what is
missing. A Real Engine has no connection to Unity Technologies.

## Where do games run?

On Windows, and in browsers with WebGPU or WebGL2. On Linux, the engine is built
from source, and that is new and little tested. Android is next. macOS
and iOS are planned, and nobody has built or tested them yet.

The editor exports a finished game for the system it runs on with one click, and for
[browsers](projects.md#for-browsers) too. C#
scripts do not run in browsers yet, so use Lua or JavaScript there.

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

## Where is the source code?

On [GitHub](https://github.com/sysoutch/A-Real-Engine). Mistakes and wishes are
welcome there too.
