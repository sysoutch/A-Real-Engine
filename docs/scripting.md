# Scripting

Scripts are written in Lua 5.4, in [JavaScript or TypeScript](javascript.md), or
in [C#](csharp.md). This page is about Lua. Scripts can also be made
[without code](visual-scripting.md), by connecting nodes.
Scripts are files in the project that end in `.lua`. All functions are listed in [script functions](script-api.md), and
`games/coin_rush` is a complete small game with levels, menus and saved
progress.

## A first script

Select an object in the editor, press **Add script**, then **New script…**.
The file opens in the program your computer uses for `.lua` files.

![The editor with a selected object whose script shows its values in the inspector](../website/img/docs/script.webp "A script on an object. The values at its top are fields in the inspector.")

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
| `on_leave(other)` | It stopped touching. Not called for something that was destroyed |
| `on_arrive()` | It came to the goal of [`walk_to`](walking.md), or to what its NavAgent follows |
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

[![Balls move from side to side at the same time, each with another easing, with the name of it next to the ball](../website/clips/docs/easing.webp "The kinds of `ease`, started at the same moment.")](../website/clips/docs/easing.mp4)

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

[Animation](animation.md) explains how characters and sprites move.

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

[User interfaces](interface.md) explains how to make them.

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
world: the game type [Hybrid](projects.md#hybrid) works like this. Objects that are switched off are still
among the `children` of their parent, so that is how a script finds them.

What is switched off is prepared too: its shapes are made, and its images and models come to the graphics
card soon after the start, also those for the [other styles](models.md). So the game does not have to stop for that when you
switch it on. It needs memory like everything else, so leave out what is never shown.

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

![The console names the script, the line and what went wrong](../website/img/docs/mistake.webp "A mistake in the console, with its file and line.")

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

[Games in Rust](rust.md#functions-for-scripts) shows where this code goes.
