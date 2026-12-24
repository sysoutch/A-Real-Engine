# Animation

## Characters and other models

[Import the model](models.md) and drag it into the scene. If its file has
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

[![Six figures side by side: standing, walking, running, jumping, cheering and sitting](../website/clips/docs/movements.webp "The animations of the figure that 3D projects come with.")](../website/clips/docs/movements.mp4)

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

![The Animation States of a hero in the inspector, with states and transitions](../website/img/docs/states.webp "States and transitions in the inspector.")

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

[![A figure goes from standing to walking, running and jumping, while a label shows its speed and state](../website/clips/docs/rules.webp "The rules at work: only the speed of the figure changes.")](../website/clips/docs/rules.mp4)

`games/coin_rush` shows all of this: open it in the editor and select `Hero`.

## Sprites

Put the pictures side by side into one image, in rows of the same size. Add a
**Sprite Animation** to an object with a Sprite, and set how many columns and rows
the image has. Each clip has a name, the number of its first picture (counted from
0, row by row), how many pictures it has, and how many are shown per second.

![Eight pictures of a turning coin in one row](../website/img/docs/sheet.webp "One image with eight pictures: 8 columns, 1 row.")

[![The editor with a coin that turns in the scene, and its Sprite Animation in the inspector](../website/clips/docs/sprite.webp "The same image as a Sprite Animation.")](../website/clips/docs/sprite.mp4)

`play`, `animation`, `animations` and `on_animation_end` work the same way.
`fade` and `loop` do not apply, because each clip has its own setting for looping.

## Not yet

Shape keys (often used for faces), and moving a character by the movement inside
its animation. Export animations "in place".
