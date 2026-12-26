# Ground to dig in

Ground made of volume can have caves, tunnels, arches and overhangs, and players
can dig in it while the game runs. It is solid, it gets rock on its walls, sand
near water and grass on flat tops by itself, and grass and flowers stand on it.

![A river between cliffs with a rock arch, a cave with a torch, and a pickaxe in the hand of the player](../website/img/docs/terrain.webp "Cliffs, a cave and an arch from one of the starting shapes.")

## Make ground

Choose one under **Create > Ground**, and it appears in the scene:

- **Flat ground**: a level field with rock below.
- **Hills**
- **Cliffs and river**: a river between two cliffs, with ledges.
- **Rock arch and tunnels**: a river, a rock arch over it, and tunnels
  lit from inside.

The two with a river bring their water. The ground is a file in the project's
`terrain` folder, and appears under **Grounds** in the content. It is 96 meters
wide and long.

A new 3D project has an island already, which is ground of this kind too: shape that one, or
delete it with the **Sea** and what stands on it before you make other ground. If a large flat object covers the new
ground, the editor says so.

## Shape it

Press **T**, or the shovel in the bar of tools. A ring on the ground shows what
the brush reaches.

![The editor with the bar of brushes and a ring on the ground where the brush digs](../website/img/docs/shape-ground.webp "Digging in the editor.")

| Key | Brush |
| --- | --- |
| **1** | Add ground |
| **2** | Dig |
| **3** | Smooth |
| **4** | Flatten, to the height where you started |
| **5** | Paint |

- **[** and **]** make the brush smaller and larger.
- Hold **Ctrl** to dig while you add, and the other way around. Hold **Shift** to
  smooth.
- Dig into a wall sideways for a cave, and go on to the other side for a tunnel.
  To make an overhang, add ground to a wall high up, or dig its foot away.
- Every stroke is one step for **Ctrl+Z**. Saving the scene saves the ground.

Paint puts grass, sand, rock or earth where you want it, whatever the slope.
**Auto** gives a place back to height and slope.

## What it is made of

Select the ground to change its material. **terrain** and **terrain with beach**
are ready-made. A copy of your own has the colors of grass, rock, sand and earth,
the size of the details, how strong the bumps are, below which height sand lies,
how steep a place may be until rock shows, and how clear the layers in the rock
are.

Pictures are laid on from three sides, so nothing is stretched on walls.

The ground also has a material for its **grass**. That one decides how high the
blades are and which color the flowers have. Without it no blades stand there.

## Dig while the game runs

![A hole in a cliff with dust and sparkling crystals around it](../website/img/docs/digging.webp "Gem digger: the hole was dug while playing.")

In Lua:

```lua
local Digger = {}

function Digger:update()
    if input.mouse_pressed("left") then
        local camera = find("Camera")
        local hit = physics.raycast(camera.world_position, camera.forward, 5, self.entity)
        if hit and terrain.dig(hit.point, 1.2, 0.5) > 0 then
            particles.play("dust", hit.point)
        end
    end
end

return Digger
```

The last number makes the walls uneven, from 0 for smooth to 1. `terrain.dig`
gives how many cubic meters went away, so that a game can count what a player
carries. `terrain.tunnel` digs from one place to another, and `terrain.add`,
`terrain.smooth`, `terrain.flatten` and `terrain.paint` do what the brushes do.

Ask what is there with `terrain.is_solid(place)`, `terrain.kind(place)`,
`terrain.depth(place)` and `terrain.floor(place)`. In C# the same functions are in
`Terrain`, such as `Terrain.Dig(place, 1.2f, 0.5f)`. In JavaScript two words are
written together, as in `terrain.isSolid(place)`. All of them are in the
[script functions](script-api.md).

What is solid changes with the ground, so characters fall into holes and walk
through new tunnels at once.

## Keep what players dug

A scene that starts again has its ground back as it was. To keep the changes:

```lua
save.write("dug", terrain.changes())

-- When the game starts the next time:
local dug = save.read("dug")
if dug then
    terrain.restore(dug)
end
```

Only the changed parts are kept. `terrain.reset()` undoes them.

## In Rust

The crate is `real_terrain`:

```rust
let hole = real_terrain::Form::Ball { at: place, radius: 2.0 };
let amount = real_terrain::dig(world, &hole, 0.5);
```

`real_terrain::make` gives one of the starting shapes. The example at the top of
`crates/real_terrain/src/lib.rs` puts it in a game.

## Gem digger

`games/gem_digger` is a small game with all of this: a river with a rock arch,
tunnels with torches, and seven crystals hidden in the rock. Open it in the editor,
or play it:

```
cargo run -p real_demos --example gem_digger
```

## Good to know

- One place of the ground is half a meter wide. Holes with a radius below one
  meter get rough, and walls thinner than a meter may vanish.
- The underside is open. Keep players from digging through, as `digger.lua` of Gem
  digger does with its `lowest`.
- It is dark inside of caves. Put lights there.
- Far away, the ground is drawn with fewer triangles by itself.
- Phones that refuse the full picture of the ground show a simpler one.
