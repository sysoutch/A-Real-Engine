# Rock that melts

Rock, walls and pillars can melt while the game runs. Where they are hit, they
glow, run down and get holes that one can look and walk through. Then they cool
down to scorched glass. Four ready-made weapons do this, and your own scripts can.

![A boulder that is melted open by a beam](../website/img/docs/melt-beam.webp "The heat beam opens a boulder with a crystal inside")

## Rock and a weapon in one minute

1. Choose **Create > Melting > Meltable rock**. It appears on the ground.
2. Choose **Create > Melting > Heat beam**. It goes into the hand of the scene's
   camera by itself. Any camera will do, a first-person preset is the most fun.
3. Press Play, look at the rock and hold the left mouse button.

To make something of your own melt, select it and add the component **Meltable**.
It needs a mesh. A model works too: add it to the topmost object of the model.
Things are solid if they have a **Collider** or a **MeshCollider**, and then what is
solid follows the holes.

![The states of melting rock](../website/img/docs/melt-states.webp "Cold, glowing, running down, a crater, a hole, and cooled down")

## The four weapons

| Weapon | What it does |
| --- | --- |
| **Heat beam** | A wide beam that heats rock until it runs |
| **Cutting laser** | A thin beam that cuts deep |
| **Plasma cannon** | Bolts that blast a crater at once |
| **Thermite launcher** | Charges that stick where they land and burn their way in for six seconds |

![The four weapons](../website/img/docs/melt-weapons.webp "Heat beam, cutting laser, plasma cannon and thermite launcher")

They bring their beam, sparks, smoke, light and sounds. The component
**MeltWeapon** has their settings:

- **Kind**: which of the four it is.
- **On click**: the left mouse button and the right trigger of a gamepad fire.
- **Firing**: fires all the time, for machines.
- **Aim**: at the middle of the screen, at the mouse, or forward, where the weapon
  itself points.
- **Power** and **Size**: how quickly things melt, and how large the holes get.
- **Range**, **Color** and **Volume**.
- **Muzzle**: where shots begin, if you give the weapon a model of your own.

How it looks in the hand is up to its **Mesh renderer**: choose the mesh and the material
with the name of the weapon there, or your own.

## What melts, and how

The component **Meltable** has these settings:

- **Detail**: how fine the holes are. The longest side is divided into so many
  cells. 64 is right for a boulder of three meters. Give long walls more, or build
  them from several pieces.
- **Hardness**: harder things melt more slowly.
- **Cooling** and **Spreading**: how quickly it gets cold, and how quickly heat goes
  through it.
- **Dripping**: how much runs down.
- **Inside** and **Glow**: the color where it broke open, and how strong it shines.
- **Solid**: turn it off, and what is solid keeps its first shape.

The material **rock** and the meshes **rock**, **tall rock** and **flat rock** come with
the engine. Other materials melt too, and keep their colors where they were not hit.

## In scripts

Heat something without a weapon, for example around a torch or a lava pool:

```lua
function Torch:update(dt)
    -- Place, radius, and how much hotter it gets in one second.
    melt.heat(self.entity.world_position, 0.5, 4 * dt)
end
```

Rock softens at a heat of 1.5, and nothing gets hotter than 3. With a second place
at the end, `melt.heat(from, 0.2, 9 * dt, to)` heats along a line. An explosion cuts
its crater at once:

```lua
melt.blast(place, 1.2)
```

Ask what happened:

```lua
if melt.gone(find("Door")) > 0.3 then
    find("Hint").text = "The way is free"
end
```

`melt.gone` gives how much of an object is gone, from 0 to 1. `melt.temperature(place)`
says how hot it is there, `melt.is_hot()` whether anything still glows, and
`melt.ray(origin, direction)` what a look through the holes meets. `melt.reset()` makes
everything whole again.

Weapons listen to scripts as well. This turret burns whoever comes near, and the
rock in between:

```lua
function Turret:update()
    local player = find("Player")
    local near = player.position:distance(self.entity.position) < 12
    melt.aim(self.entity, player.position)
    melt.hold(self.entity, near)
end
```

`melt.fire(weapon)` shoots once, and `melt.target(weapon)` says what it hits. For
phones, give fingers a button: `melt.hold(weapon, button.held)`. In C# the same
functions are in `Melt`, such as `Melt.Blast(place, 1.2f)`. In JavaScript two words are
written together, as in `melt.isHot()`. All of them are in the
[script functions](script-api.md).

## In Rust

The crate is `real_melt`, and the weapons are in `real_runtime`:

```rust
let hole = real_melt::Heat { melt: 1.5, ..real_melt::Heat::ball(place, 0.6, 2.0) };
real_melt::heat(world, &hole);
```

## Meltdown

`games/meltdown` is a small game with all of this: a quarry, five crystals locked up
in rock, and all four weapons. It works with a mouse, a gamepad and fingers. Open it
in the editor, or play it:

```
cargo run -p real_demos --example meltdown
```

![The quarry of Meltdown](../website/img/docs/melt-quarry.webp "Meltdown: the light of the crystals shows where they are")

## Good to know

- Rock that is cold costs nothing. While something glows, the heat takes some time of
  the processor, and more **Detail** takes more.
- On the lower quality levels the rock has simpler light and fewer sparks fly. The
  holes stay the same.
- Things that fall and roll, with a dynamic **RigidBody**, get holes too, but keep the
  shape they had for collisions.
- Small pieces that lose their hold fall down. Large ones stay where they are.
- Holes are not kept in saved games.
- Closed meshes work best. A plane has no inside that could melt.
- Ground is another matter: [ground to dig in](terrain.md) can be dug, but does not melt.
