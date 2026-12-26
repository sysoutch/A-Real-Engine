# Working with an assistant

A Real Engine is made to be used together with an assistant such as Claude.
The assistant works in the open editor: it makes a project, builds scenes,
changes materials, writes scripts, starts the game and plays it. You see every
step in the editor's window as it happens, and every step can be undone.

[![The editor while an assistant builds a camp: a fire, stones and bushes appear one after the other, and the light turns golden](../website/clips/docs/camp.webp "An assistant builds a camp in Coin rush. Each step shows up at once.")](../website/clips/docs/camp.mp4)

It does this through an MCP server, the program `real_mcp`, that comes with
the engine. The server has no logic of its own. It passes each call on to the
editor, where the [tools](assistant-tools.md) are.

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

![The Assistant menu of the editor is open and offers to set up the project](../website/img/docs/menu.webp "The Assistant menu.")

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

![Coin rush in the editor with a campfire, stones and bushes that are selected in the list](../website/img/assistant.webp "After a request: the new objects are selected, and the bar at the bottom says what was done.")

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
  the scene waits as it was. See [Editing a prefab](models.md#editing-a-prefab).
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
- Export the game for Windows or Linux, whichever the editor runs on, as a folder that runs without the engine.

[The assistant's tools](assistant-tools.md) lists every tool.

Scripts, models, images and sounds are ordinary files. The assistant writes
them into the project's folder with its own means, and the editor notices.

## What it cannot do yet

- Use the right mouse button, the wheel or a gamepad in the game.
- Build the game for a browser. It can export it for the system it runs on.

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
