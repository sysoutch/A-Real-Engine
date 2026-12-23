# Common questions

Short answers about A Real Engine: what it costs, where games run, and what is
missing.

## What is A Real Engine?

A game engine for 2D and 3D games, with an editor for Windows. You build scenes
in the editor and write the game in Lua or C#. The engine itself is written in
Rust, and its source code is open.

## What does it cost?

Nothing. It has the MIT license: no fees, no share of your sales, no account and
no logo before your game. That also holds for games you sell. The libraries
inside have licenses of their own, and an exported game comes with their texts in
`licenses.txt`.

## Do I need to know Rust?

No. Games are written in [Lua](scripting.md) or [C#](csharp.md), and both have the
same functions. Rust is only for those who want to add something to the engine.

## Where do games run?

On Windows, and in browsers with WebGPU or WebGL2. Android is next. Linux, macOS
and iOS are planned, and nobody has built or tested them yet.

The editor exports a finished game for Windows with one click. For browsers,
there is a build script in the engine's repository, and no button in the editor
yet. C# scripts do not run in browsers yet, so use Lua there.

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
things together: an editor, games that run in a browser tab, scripts in Lua or
C#, tools for an assistant as a part of every feature, and water, snow, grass and
roads that are ready to use. It is small enough to read.

## What is missing?

The engine is young. There is no export button for browsers and phones, no
JavaScript, no tilemap editor, no 2D lights and no way for characters to find a
path around obstacles. Saved games do not work in browsers yet.

## What does the editor need?

Windows 10 or 11 and a graphics card with DirectX 12 or Vulkan. C# scripts also
need the .NET SDK 10.

## How do I start?

[Download the setup](https://arealengine.com/#start), open A Real Engine, and make a
project from a preset. It can be played at once.
[Starting a project](projects.md) shows each step. To see what the engine can do
first, [play a game in the browser](https://arealengine.com/play/?game=coin_rush).

## Where is the source code?

On [GitHub](https://github.com/sysoutch/arealengine). Mistakes and wishes are
welcome there too.
