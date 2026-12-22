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

An assistant such as Claude can do all of this too, and then go on working in
the editor while you watch: see [Working with an assistant](assistant.md).

## New versions

At the foot of the hub's menu is the version you have. When a newer one is
out, **Get version …** appears above it and opens the download on
arealengine.com. Run the new setup over the old one: your projects stay as
they are.

To know this, the editor reads one small file from arealengine.com, at most
once a day. It sends nothing about you or your projects. **Look for new
versions** turns it off.

## A new project

Choose what to start from, give it a name and a folder, and press **Create
project**. It opens in the editor, and **Play** runs it at once. What does not
fit together cannot be chosen, and says why when the mouse is on it.

| Choice | Meaning |
| --- | --- |
| Kind | 2D with flat pictures, or 3D with models, light and shadows |
| Platforms | Desktop, web and mobile, as many as you like. Mobile adds buttons on the screen |
| Game type | What the player does, see below |
| Camera | First person, third person, or both with **V** to change. Only in 3D |
| Angle | Where a camera outside of the player looks from: free, sidescroller, top-down or isometric |

Exporting a finished game for these platforms is not part of the engine yet. The
choice sets up the controls and is kept in `project.ron`. It can be changed in
the editor under **Project**.

## Game types

| Game type | You get | Scripts to look at |
| --- | --- | --- |
| Empty | A camera, a light and boxes that fall | none |
| Jump and run | Platforms and coins | `walk` or `run`, `pickup`, `counter` |
| Shooter | An arena with targets | `shoot`, `bullet`, `aim` |
| Kart | A track around an island | `kart`, `chase`, `seat` |
| Blocks | A grid to build on | `blocks`, `aim` |
| Adventure | Two rooms, signs and gems | `sign`, `pickup` |
| Puzzle | Crates to push onto marks | `step`, `puzzle` |

Every project is small on purpose: a scene, a player, a camera and a few short
Lua scripts in its `scripts` folder. They are starting points, so change and
delete what you like. [Scripting](scripting.md) explains how they work.

## Cameras

Each way of looking at the game is one script on the camera:

| Script | What it does |
| --- | --- |
| `first_person` | Looks out of the player. The mouse or the right stick turns it |
| `orbit` | Stays behind the player and turns around them. Comes closer instead of going through walls |
| `follow` | Keeps a fixed angle. Its **Offset** decides whether that is from the side, from above or from a corner |
| `chase`, `seat` | Behind a kart, and on its driver's seat |
| `switch_view` | Changes between two of them with a key |
| `camera_2d` | Keeps the player in the picture of a 2D game |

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
`held` of a button (see [user interfaces](interface.md)). On a computer the
buttons are hidden, unless the project is only for phones. For now one finger
counts at a time, so running and jumping together needs a keyboard or a gamepad.
