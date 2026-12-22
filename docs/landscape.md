# Landscapes

Water, snow and ice, grass and ground are surfaces that a material can have. They
need no textures. To see them all:

```
cargo run -p real_engine --example shaders
```

Fly with WASD, Q and E and the right mouse button. The number keys jump to places
worth seeing, such as the view from below the water.

In the editor, make a material with **New material** and pick its **Surface**.
In code, start from `Material::water()`, `Material::snow_ice()`,
`Material::grass()` or `Material::ground()`.

## Ground

Fine detail on the floor of a landscape: turf with short strokes, and bare earth
with grains, cracks and pebbles.

- With a **Texture**, the picture says what grows where. Greenish and yellowish
  places get turf, brownish and gray ones bare earth. The picture can be small
  and blurred, because the detail is drawn on top of it.
- Without one, **Color** is the turf, **Earth color** the earth, and **Bare
  patches** says how much of the ground is earth.
- **Detail size** makes everything larger or smaller. **Bumps** and **Pebbles**
  set how rough it looks.

## Grass

Use it with a mesh of blades from `Mesh::grass`.

- **Color from ground** takes the color of each blade from a picture of the
  ground seen from above, set as **Texture**. Use the same picture as the ground
  below, and the meadow turns yellow where the ground is dry and stops looking
  like one green carpet. **Ground image width** is the width of the square that
  the picture covers, around the place of the grass object.
- **Hue variation** gives every clump and every blade a slightly different hue,
  more towards yellow than towards blue.
- **Bending** makes blades lie down around anything that has a `Presence`
  component. Add one to the player, with a radius a little wider than the
  player. The eight nearest to the camera count.
- **Wind strength**, **Wind speed** and **Color variation** are as before.

### Flowers and bushes

Every grass mesh has flowers among its blades. **Flowers** on the material says
which share of them shows, from none to all, and **Flower color** sets their
color. A third of them are nearly white, a third have that color and a third a
neighbor of it, so a meadow never looks sown in rows.

A **Bush** from the Add menu is a round bush of single leaves. In code,
`Mesh::bushes` scatters many of them over an area. Bushes use a grass material
too, so they sway in the wind, give way to anything with a `Presence`, and carry
blossoms when **Flowers** is above zero. The material `bush` that comes with the
engine is darker and calmer than `grass`.

## Snow and trails

Add a `SnowTrail` component to a thing that moves over snow, at the height where
it touches the ground. It leaves marks on every snowy surface below it:

| Kind | Looks like |
| --- | --- |
| `Footprints` | Single prints, left and right in turn |
| `Path` | One wide groove with snow piled up along its sides |
| `Skis` | Two thin lines |
| `Treads` | Two bands with cross bars, as wheels and tank tracks leave them |

`width` is the width of the whole trail and `depth` how deep it presses. Turn
`active` off while the thing is in the air.

Trails are kept in a square of the world, set in the scene's environment:
**Snow trail middle** and **Snow trail area**. The square has 1024 pixels on each
side, so a smaller one gives finer trails: 32 units wide is fine enough for
footprints. **Snow trail refill** lets snow cover the trails again after that
many seconds. **Trail depth** on the material sets how strong they look.

## Water

- **Shore foam** is the width of the foam where water meets land or anything
  that stands in it.
- **Clearness** is how far one sees into the water. Shallow places show the
  ground, deep ones the deep color.
- **Light on the ground** is the bright net that waves throw on everything below
  the surface.
- **Rings** spread from every `Presence` that touches the surface.

When the camera dives below the surface, the picture changes on its own: things
fade into the color of the water, red first, the picture sways, and beams of
light fall in from where the sun stands. The surface seen from below shows the
sky straight above and mirrors the water further out.

This works for water that lies flat. The nearest body of water to the camera is
the one that counts.

## Mirror images

Smooth things mirror what is on the screen:

- A normal material mirrors when its **Roughness** is below 0.45, more the
  smoother it is. **Mirror** adds to that, for polished floors that should show
  clear images even when seen from above.
- **Puddles** on a ground material fills hollows on level ground with water.
- Water mirrors what stands around it, and bends the view of what lies below.

Only things that are on the screen can be mirrored. Where an image would show
something else, the sky shows instead. **Mirror images** in the scene's
environment turns all of this off, which helps on phones and old computers.

## Looks

A look changes the finished picture and gives a scene its mood. Pick one under
**Look** in the scene's environment: Plain, Natural, Vivid, Warm, Cold,
Cinematic, Dreamy, Noir or Retro. Then adjust it with the numbers below:
brightness, contrast, color, warmth, glow, dark corners, fade and grain.

**Glow** lets bright places shine into their surroundings, such as snow in the
sun, fire and lamps. **Glow from** says how bright a place must be for that.

Plain leaves the picture as the lighting made it and costs nothing. In code:
`environment.look = Look::preset(LookPreset::Warm)`.

## Shadows and corner shade

In the scene's environment:

- **Shadow detail** is the size of the shadow picture: low, medium, high or very
  high. **Shadow distance** is how far from the camera shadows reach. A short
  distance with high detail gives the sharpest shadows.
- **Shadow softness** blurs their edges, and **Shadow strength** makes them
  lighter.
- **Corner shade** darkens corners and gaps between things, which is called
  ambient occlusion. **Corner shade reach** is how far away something can be and
  still darken a place. Zero strength turns it off and saves the work. Grass
  takes part: it gets darker next to a wall or a crate.

On phones and old computers, use low shadow detail and turn corner shade off.
