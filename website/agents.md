# A Real Engine, for AI agents

A Real Engine is a free, open source game engine for 2D and 3D games. It is made to be used with an assistant: you work in the open editor through an MCP server, while the user watches. This page says how to start and what to read.

## What to read

- [Overview](https://arealengine.com/llms.md): what the engine is, with a link to every guide.
- [Changelog](https://arealengine.com/changelog.md): what is new in each version. Read it if you know an older one.
- [Working with an assistant](https://arealengine.com/docs/assistant.md): the setup in detail.
- [The assistant's tools](https://arealengine.com/docs/assistant-tools.md): every tool with its arguments.
- [Script functions](https://arealengine.com/docs/script-api.md): everything a script can call.
- [All guides in one file](https://arealengine.com/llms-full.md)

Every guide is there twice: `https://arealengine.com/docs/<name>.html` is a page, and `<name>.md` the same as Markdown. If you cannot open Markdown files, read <https://arealengine.com/agents/>, <https://arealengine.com/changelog/> and the `.html` guides.

## Getting ready

1. The editor runs on Windows 10 and 11. The user downloads the setup at <https://arealengine.com/#start> and runs it. It is not signed yet, so Windows may ask. Let the user decide that.
2. A project made in the hub has everything set up. For an older one, the user chooses **Assistant → Set up for this project** in the editor.
3. Start in the project's folder. Its `.mcp.json` names the server `real-engine`, and `.claude/skills/real-engine/SKILL.md` teaches how to work in the editor. Read that file first: it belongs to the installed version.

Other programs that speak MCP over standard input and output can start the server themselves: `real_mcp --project <folder>`.

## Working

1. `editor_status` says what is open. `editor_open` starts the editor if it is not running.
2. `project_create` makes a project from a preset, which can be played at once.
3. `scene_objects` shows the scene, `catalog` what the engine brings, and `component_describe` the fields of a component.
4. After each change that can be seen, look at it with `view_picture`.
5. `game_start` plays the game, `console_read` shows mistakes in scripts, and `scene_save` keeps the work.

## Good to know

- Change scenes with the tools, not by editing scene files by hand. Each step then shows at once and can be undone.
- Do not guess names of fields or functions. Look them up in the tools and in the list of script functions.
- Scripts can be written in Lua, JavaScript, TypeScript or C#, or made of nodes. All of them run in browsers too.
- Trees, cars, ships, crates, doors, rocks and people are built in and made from numbers. Look in `catalog` before you make or load a model.
- Games run on Windows and in browsers. Android, Linux, macOS and iOS do not work yet.
- The engine is under the [MIT license](https://arealengine.com/license.txt), also for games that are sold. The code is at <https://github.com/sysoutch/A-Real-Engine>.
