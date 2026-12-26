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

[![Figures side by side: standing, walking, running, jumping, cheering and sitting](../website/clips/docs/movements.webp "The animations of the figure that 3D projects come with.")](../website/clips/docs/movements.mp4)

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

## Hands and feet that reach

Animations do not know what is around someone. Add **Limbs** to the object with the
Animation Player, and the feet stand on steps and slopes instead of in them. That works
for figures from the Create menu and for models with usual names for their bones, such as
those from Mixamo.

Hands and feet can also hold on to something, and the head can look at it:

```lua
local body = find("Figure")
body:reach("Hand right", find("Lever"))
body:reach("Hand left", find("Box"), { at = vec(-0.3, 0.5, 0) })
body:watch(find("Lever"))
body:let_go()
body:watch()
```

`at` is a place on the object, in its own space. The hand goes along when the object
moves. `strength` and `fade` make it softer. If something is held all the time, such as a
steering wheel, set it under **reach** of Limbs, without a script. This only shows while the
game runs, not in the scene view.

### Arms in front of the camera

In first person, players should see their own hands on the tool. Create a "Person" as a child of the
camera and switch on **Arms only** of its Figure: only the arms are left, and the hands are closed
around a handle. Then let Limbs hold on to the tool, which is another child of the camera:

```ron
"Figure": (arms_only: true, shirt: (0.16, 0.18, 0.21)),
"Limbs": (feet: false, fade: 0, reach: [
    (part: "Hand right", to: "Weapon", at: (0, -0.09, 0.08)),
    (part: "Hand left", to: "Weapon", at: (0, -0.08, -0.1)),
]),
```

Put the shoulders just below the view, about 1.3 meters below the camera for an adult. When
a script swings the tool, the hands go along. `games/gem_digger` and `games/meltdown` do this.

## Swimming, climbing and riding

These need a player with a Character Controller, and no other script than the one that
walks: the velocity that it sets then means something else.

| Component | What it does |
| --- | --- |
| `Swimming` | In water that is deep enough, the player floats, and swims where they walk to. A velocity upwards leaps out, and one downwards dives |
| `Climbing` | Walks up and down what has a `Climbable`, and pulls the player over the edge at the top. A jump lets go |
| `Climbable` | On a wall or a ladder with a collider. `rungs` says how far apart they are, so that hands and feet find them. Turn `sideways` off for a ladder. Rungs of a ladder need no collider of their own |
| `Mount` | On an animal with a Character Controller, such as the "Horse to ride" from the Create menu. It has its own top speed, and turns and gets faster more slowly than people |

Getting on and off takes a script:

```lua
function Player:update()
	if not input.key_pressed("e") then
		return
	end
	local horse = find("Horse to ride")
	if self.entity.riding then
		self.entity:get_off()
	elseif (horse.position - self.entity.position):length() < 2.5 then
		self.entity:ride(horse)
	end
end
```

The hands of the rider hold the reins and their feet stand in the stirrups if the model has
Limbs. Scripts can ask for `swimming`, `climbing` and `riding`, and the rules in Animation States know
the values `swimming`, `climbing`, `climb_speed` and `riding` too. A `Person` brings the
animations `Swim`, `Float`, `Climb` and `Ride`. The players of new 3D projects can
do all of this already: C dives and Space jumps.

## Sprites

Put the pictures side by side into one image, in rows of the same size. Add a
**Sprite Animation** to an object with a Sprite, and set how many columns and rows
the image has. Each clip has a name, the number of its first picture (counted from
0, row by row), how many pictures it has, and how many are shown per second.

![Eight pictures of a turning coin in one row](../website/img/docs/sheet.webp "One image with eight pictures: 8 columns, 1 row.")

[![The editor with a coin that turns in the scene, and its Sprite Animation in the inspector](../website/clips/docs/sprite.webp "The same image as a Sprite Animation.")](../website/clips/docs/sprite.mp4)

`play`, `animation`, `animations` and `on_animation_end` work the same way.
`fade` and `loop` do not apply, because each clip has its own setting for looping.

With **Sprite Moves** next to it, a figure needs no script for its pictures: it shows
`idle` while it stands, `run` while it moves and `jump` while a character is in the air.
Other names are set in the inspector. If its clips have sides, such as `run left` and
`run up`, it turns to where it goes. If they have none, it is mirrored when it goes to the
left, so draw it looking to the right. This works however the object moves: by
physics, by a script or by finding its way, also if the sprite is a part of what moves.

## Not yet

Shape keys (often used for faces), and moving a character by the movement inside
its animation. Export animations "in place".
