# Landscapes

Water, snow and ice, grass and ground are surfaces that a material can have. They
need no textures. To see them all:

```
cargo run -p real_engine --example shaders
```

Fly with WASD, Q and E and the right mouse button. The number keys jump to places
worth seeing, such as the view from below the water.

For caves, cliffs and ground that players dig in, see
[Ground to dig in](terrain.md).

In the editor, make a material with **New material** and pick its **Surface**.
In code, start from `Material::water()`, `Material::snow_ice()`,
`Material::grass()` or `Material::ground()`. A surface for a [cartoon
look](#cartoon-look) is `Material::toon(color)`.

![A meadow with tall grass, bushes and pines next to a pond, with snowy hills behind](https://arealengine.com/img/landscape.webp "All of these surfaces in one place. You can fly through it in the browser.")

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

![A hill with turf on it and patches of bare earth with cracks and pebbles](https://arealengine.com/img/docs/ground.webp "Turf and bare earth on a hill.")

## Paths and roads

**Create > Paths** has a footpath, cobblestones, gravel, sand, snow, a road with
white lines and a pavement. Each is one object with the component `Pathway`, and
lies on whatever ground is below it: hills, shaped ground, a flat plane.

![Stylized](https://arealengine.com/img/docs/paths-stylized.webp) ![Low poly](https://arealengine.com/img/docs/paths-low-poly.webp "Every surface in both looks. In low poly the stones and slabs are real shapes in plain colors.")

Select a path to change it in the scene view:

- Drag a white point to move it. The path follows the ground.
- Drag a plus to add a point there, or to make the path longer at its ends.
- Click a point and press **Delete** to take it away. One undo brings it back.

![The editor with a selected path: white points on it, and a plus between them and beyond both ends](https://arealengine.com/img/docs/path-points.webp "Points of a path in the scene view.")

| Setting | What it does |
| --- | --- |
| **Surface** | Earth, concrete, asphalt, cobblestones, gravel, sand, snow or ice |
| **Sides** | Nothing, stones, cobblestones, grass, dirt, snow or ice along both sides, or red and white curbs in the bends, as beside a race track |
| **Lines** | White dashes in the middle of a road, or also a line along each side |
| **Smooth** | Round bends. Without it the path goes straight from point to point |
| **Closed** | Leads back to its first point, for a race track or around a pond |
| **On ground** | Without it the path stays at the height of its points, such as on a bridge |
| **Layer** | Where two paths cross, the higher number lies on top |

Grass that grows on shaped ground leaves a path free by itself. Paths are only
something to look at: the ground below them is what players walk on. In code,
spawn a `Pathway` from the crate `real_paths`:

```rust
commands.spawn(Pathway {
    surface: Road::Cobblestones,
    sides: PathSide::Stones,
    ..Pathway::new([Vec3::ZERO, Vec3::new(8.0, 0.0, 3.0), Vec3::new(15.0, 0.0, 0.0)])
});
```

## Paths painted into the ground

Pick a **Path** on a ground material: straight, a bend or a crossing. It goes
through the whole square, and **Path width** says how much of it the path takes
up. Squares with the same width fit together. **Create > Path tiles** has
ready pieces of 8 by 8 meters, which suit games on a grid. With a **Texture** instead, every brown or gray place in
the picture is a path, and the picture's alpha says where the road is laid.

Then choose two things. Every road goes with every edge:

| Road | Path edge |
| --- | --- |
| Earth, concrete, asphalt, cobblestones, gravel, sand, snow, ice | Soft, stones, cobblestones, grass, dirt, snow, ice |

- Concrete with an edge of dirt is a road in a field: grass, then loose soil,
  then concrete.
- Earth with an edge of snow is a track in spring.
- For a railway, take gravel and put **Railway track** or **Railway bend** from
  the same menu on top.

![Pieces of road: concrete with dirt, earth between snow, cobblestones in grass, sand between stones](https://arealengine.com/img/roads.webp "Some of the roads and edges.")

**Edge width** is in meters. In code:

```rust
Material::ground()
    .with_path(PathShape::Straight, 0.32)
    .with_road(Road::Concrete)
    .with_path_edge(PathEdge::Dirt, 0.6)
```

`Mesh::railway` lays rails along any line. To see many roads at once:
`cargo run --release -p real_engine --example roads`.

**Create > Path edges** has the same six edges as solid things, 4 meters long and
with the path at their positive Z side. Use them where stones or a bank of snow
should stand out. In code, `Mesh::path_edge` lays them along any line.

## Relief

Close to the camera the ground looks deep, although it is flat: stones hide what
is behind them and throw small shadows, and blades of turf stand up. **Bumps** on
the material says how much, and **Parallax depth** in the scene's environment does it for
everything.

![Cobblestones from close up that hide and shade each other](https://arealengine.com/img/docs/stones.webp "Cobblestones from close up. The ground is flat.")

Normal materials can do the same with a **Height map**, where white is high.
**Depth** says how far black lies below the surface, in meters. Bumps come from
it too, unless the material has a **Normal map** of its own.

![A brick wall whose bricks stand out from the mortar and shade it](https://arealengine.com/img/docs/wall.webp "A flat cube with a height texture of bricks.")

Relief shows with **ground** on High or Ultra quality, and not in the low-poly style. Browsers
without WebGPU show the ground without it. It is painted, so the outline of things stays straight and nothing collides with it.

## Soft edges

Where two things touch, their colors run into each other a little: a rock into
the sand, a step into the street. **Soft edges** in the scene's environment is how
far, in meters, and zero turns it off.

Every quality but Lowest shows them on low. Finer ones look softer and cost more
than most other parts of the picture. Choose them in the **Game** tab under
**Details**, or in a script with `quality.set_part("soft edges", "high")`. The choices are off, low,
high and ultra. The low-poly style never has them.

To keep one thing hard, give it an **Edge blend** component with the amount 0. It
also counts for everything inside the object. Characters that move are hard on
their own.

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

[![A figure walks through tall grass, which lies down and stands up again](https://arealengine.com/clips/grass.webp "Grass bends around a `Presence`.")](https://arealengine.com/clips/grass.mp4)

For grass in some places only, use **Create > 3D > Grass tufts**, or
`Mesh::grass_spots` in code.

### Large meadows

Far away, fewer plants stand, and each of them is wider. The meadow looks as full
as before, it does not end at a line, and it costs a fraction of the triangles.
Plants sink into the ground on the way, so none of them jumps up when you walk
towards it. There is nothing to set up. The distance goes with the quality: on
Low it starts nearer than on Ultra. In a menu, `quality.set_part("plants", "low")`
sets it on its own.

This is done for the camera's picture in the stylized look. The blades have to be
in one mesh, as `Mesh::grass`, `Mesh::grass_spots` and `Mesh::bushes` make them.

### Flowers

Every grass mesh has flowers among its blades. **Flowers** on the material says
which share of them shows, from none to all, and **Flower color** sets their
color. A third of them are nearly white, a third have that color and a third a
neighbor of it, so a meadow never looks sown in rows.

In code, `Mesh::bushes` scatters low, round bushes of single leaves over a large
area as one mesh. They use a grass material, such as `bush`, which is darker and
calmer than `grass`.

## Trees and bushes

Firs, leafy trees and bushes are built in. They need no model files. You set their height, crown and
colors in the Inspector, and the trunk and the crown are two separate parts. Add one with
**Create > Plants**, which has a **Fir**, a **Snowy fir**, a **Tree**, an
**Autumn tree**, a **Blossoming tree** and a **Bush**. All of them are an object
with the component `Plant`, and every number can be changed afterwards:

| Field | What it does |
| --- | --- |
| `kind` | `Fir`, `Leafy` or `Bush` |
| `seed` | Another number gives another plant of the same kind |
| `height`, `width` | The size of the whole plant, in meters |
| `trunk` | The radius of the trunk, in meters |
| `bare` | The part of the height below the crown, from 0 to 1 |
| `lean` | How far the top leans to the side |
| `fullness` | How many boughs or leaves. Usual is 1 |
| `leaf_color`, `wood_color` | Their colors. Shade and sunlit tips are mixed from them |
| `snow` | How much snow lies on it, from 0 to 1 |
| `blossoms`, `blossom_color` | Flowers between the leaves. Firs have none |
| `wind` | How far the crown sways. Usual is 1, and 0 stands still |
| `solid` | The trunk stops what runs into it. Bushes never do |
| `toon` | Drawn like a cartoon, see [Cartoon look](#cartoon-look) |

![Leafy trees in green, gold and pink, with firs behind them and bushes in front](https://arealengine.com/img/docs/plants.webp "Every plant here is a built-in one with other settings in the Inspector")

- What a scene file leaves out gets the usual value of that kind, so
  `"Plant": (kind: Leafy, seed: 3)` is a whole tree.
- Plants with the same settings share everything. For a forest, use three or four
  seeds, and turn and scale the objects, instead of giving each its own seed.
- Each plant has a version with flat facets, which the low-poly style shows.
- Bushes give way to anything with a `Presence`, like grass does.

In code, spawn a `Plant` from the crate `real_plants`:

```rust
commands.spawn((
    Plant { seed: 2, snow: 0.7, ..Plant::fir() },
    Transform::from_xyz(4.0, 0.0, -2.0),
));
```

It grows when the component is inserted, so insert it again to change it. The
example `cargo run -p real_demos --example plants` shows many of them.

## Cars, airplanes and ships

Cars, airplanes and wooden sailing ships are built in as well, and need no model files. Add
one with **Create > Vehicles**: a **Go-kart**, a **Small car**, a **Sports car**,
an **Off-roader**, a **Pickup**, a **Van**, an **Airplane**, a **Stunt plane**, a **Biplane**,
a **Jet**, a **Pirate ship**, a **Sailing ship**
and a **Sloop**.

![Stylized](https://arealengine.com/img/docs/vehicles-stylized.webp) ![Low poly](https://arealengine.com/img/docs/vehicles-low-poly.webp "Every car and ship is built in, here in both looks. Its shape is set in the Inspector.")

A car is an object with the component `Car`:

| Field | What it does |
| --- | --- |
| `kind` | `Kart`, `Small`, `Sports`, `OffRoad`, `Pickup` or `Van` |
| `seed` | Another number gives another car of the same kind |
| `length`, `width`, `height` | Its size, in meters |
| `wheels` | How large the wheels are. Usual is 1 |
| `color`, `accent` | The paint, and the color of stripes and rims |
| `stripes` | `None`, `One` or `Two` |
| `spoiler`, `rack` | A wing at the back, luggage on the roof |
| `solid` | Others run into it |

An airplane is one with the component `Airplane`:

| Field | What it does |
| --- | --- |
| `kind` | `Trainer`, `Stunt`, `Biplane` or `Jet` |
| `length`, `span` | Its size, in meters. `span` is from one wing tip to the other |
| `color`, `accent` | The paint, and the color of stripes and tips |
| `stripes` | `None`, `One` or `Two` |
| `solid` | Others run into it |

![A trainer and a stunt plane, and a biplane and a jet in low poly](https://arealengine.com/img/docs/airplanes.webp "Every kind of airplane has both looks")

And a ship is one with the component `Ship`:

| Field | What it does |
| --- | --- |
| `seed` | Other planks |
| `length`, `width` | Its size, in meters |
| `masts` | From 1 to 3 |
| `cannons` | How many there are on each side |
| `sails` | How far the sails are let down, from 0 to 1 |
| `wood_color`, `accent`, `sail_color` | Its colors |
| `pirate` | A black flag, and a skull on the front sail |
| `rocking` | How much it moves with the waves. Usual is 1, and 0 keeps it still |
| `solid` | One can walk on its decks and stairs |

- Just move the object, with a script, or [let the car drive](#driving) and [the plane fly](#flying). The wheels of a car roll as
  far as it drives, and the front ones steer into the bend, with the steering wheel.
- Put a ship at the height of the water. It follows the waves of the water below it.
- The front looks along -Z, as with a camera.
- Vehicles with the same settings share their shapes. In the low-poly style they get
  flat facets, and far away they are drawn with fewer triangles in every style.

In code, spawn a `Car`, an `Airplane` or a `Ship` from the crate `real_vehicles`:

```rust
commands.spawn((
    Car { color: Vec3::new(0.02, 0.2, 0.6), ..Car::of(CarKind::Pickup) },
    Transform::from_xyz(4.0, 0.0, -2.0),
));
```

`cargo run -p real_vehicles --example vehicles` shows all of them.

## Driving

`CarPhysics` lets a car drive: springs hold it over its four wheels, it leans in corners,
jumps over ramps, slides when it is too fast and drifts with the handbrake. Add three
components to a car from **Create > Vehicles**:

1. **CarPhysics**. It brings a `RigidBody` along.
2. **TireMarks**, for black marks and smoke on a road, and tracks and dust on snow, sand, earth and grass.
3. A script that says what the driver does:

```lua
local Drive = {}

function Drive:fixed_update()
	local way = input.direction()
	self.entity:drive(way.y, way.x, input.key("space"))
end

return Drive
```

`entity:drive(throttle, steer, handbrake)` takes a throttle from -1 to 1, which brakes while the
car still goes the other way, and steering from -1, left, to 1, right. The car keeps doing that until it is told
something else. `entity.car_speed` is how fast it drives in meters per second, `entity.sliding` how much
the tires slide, from 0 to 1, and `entity.grounded` whether it is on its wheels. All of these work in C#,
JavaScript and TypeScript too: `Entity.Drive`, `CarSpeed`, `Sliding`.

These settings change the most:

| Field | What it does |
| --- | --- |
| `top_speed`, `acceleration`, `braking` | How it gets faster and slower, in meters per second |
| `grip` | How well the tires hold. About 1 is a real car, 2 a game |
| `slide` | The part of the grip that is left once a tire slides. Low is like ice |
| `drift` | The part of the grip that the back wheels keep with the handbrake on |
| `help` | How much it steers against a slide by itself. 0 is hard to drive |
| `driven` | Which wheels push: `Front` is calm, `Back` lively, `All` best on hills |
| `steering` | How far the front wheels turn. When fast, they turn only as far as the grip allows |
| `stiffness`, `damping`, `travel` | The springs. Low stiffness and much travel are an off-road car |
| `lean` | How much the body leans in corners. With too much of it, a high car falls over |
| `downforce` | Presses the car onto the road when it is fast |

- A `Car` made by the engine shows its wheels where the springs hold them. It may also be inside of
  the object that drives.
- For a model of your own, put it inside an object with a `Collider`, and set `wheel_base`, `wheel_gap`,
  `wheel_radius` and `ride_height`. The collider is only the body: it has to end above the ground.
- A car turns upright in the air, and jumps back onto its wheels when it lies on its roof.
- It works in 2D games seen from above as well. Set `Dimension` to `D2` and the `gravity_scale` of the `RigidBody` to 0.
  The car then drives to where Y points, and there are no springs.
- The [Kart preset](projects.md#game-types) is a small game with all of this.

![A blue sports car slides around a corner and leaves black marks and smoke](https://arealengine.com/img/docs/driving.webp "A drift with the handbrake, in the Kart preset")

There is no motor and no gears inside. The idea of a car that is simple to tune and fun to
drive comes from [ArcadeCarPhysics](https://github.com/SergeyMakeev/ArcadeCarPhysics) by Sergey Makeev.

## Lamps

**Create > 3D > Point light** and **Spotlight** make lamps for streets, caves and
nights. Up to 256 of them shine in one picture, and a level can have many more:
those out of sight do not count. A lamp costs time only where its light
falls, so give it a **Range** no larger than you need. Lamps cast no shadows.

![Stylized](https://arealengine.com/img/docs/lamps-stylized.webp) ![Low poly](https://arealengine.com/img/docs/lamps-low-poly.webp "A square full of lamps, in both looks.")

## Flying

`PlanePhysics` lets an airplane fly. Its wings only carry when air flows over them: it needs speed to
take off, loses height in steep turns, and stalls when it gets too slow. Add these to
a plane from **Create > Vehicles**:

1. **PlanePhysics**. It brings a `RigidBody` along.
2. **TireMarks**, if its wheels should leave marks and dust.
3. A script that says what the pilot does:

```lua
local Pilot = { throttle = 0 }

function Pilot:fixed_update(dt)
	local way = input.direction()
	local more = input.key("space") and 0.5 or -0.2
	self.throttle = math.max(0, math.min(1, self.throttle + more * dt))
	self.entity:fly(self.throttle, way.y, way.x)
end

return Pilot
```

`entity:fly(throttle, pitch, roll, yaw, flaps, brake)` takes a throttle from 0 to 1, a nose from -1, down, to 1,
up, and how far to lean, from -1, left, to 1, right. The rest may be left out: the rudder from
-1 to 1, which also steers on the ground, the flaps from 0 to 1, and whether to brake. The plane keeps doing
that until it is told something else.

| Value | What it tells |
| --- | --- |
| `entity.air_speed` | How fast it flies, in meters per second |
| `entity.climb` | How fast it gains height. Below 0 it sinks |
| `entity.bank` | How far it leans to the right, in degrees |
| `entity.stalled` | How much its wings have lost their hold, from 0 to 1 |
| `entity.grounded` | Whether it is on its wheels |

All of these work in C#, JavaScript and TypeScript too: `Entity.Fly`, `AirSpeed`, `Climb`, `Bank`, `Stalled`.

These settings change the most:

| Field | What it does |
| --- | --- |
| `top_speed`, `acceleration` | How fast it gets with full throttle, and how soon |
| `stall_speed` | Slower than this, the wings cannot carry it |
| `pitch`, `roll`, `yaw` | How quickly it obeys |
| `load` | How tight its turns may be, in times of its own weight |
| `flaps` | How much more the wings carry with the flaps out, to land slowly |
| `help` | How much it helps the pilot. With 1 it gets level by itself, keeps its height in turns and does not stall. 0 is for real pilots |
| `limit` | How far it leans, climbs and dives at most. 0 has no limit, for loops and rolls |
| `tail_wheel` | The small wheel is at the tail, as with old planes |

- An `Airplane` made by the engine turns its propeller, moves its rudders and flaps, and a jet pulls its wheels in.
  It may also be inside of the object that flies.
- For a model of your own, put it inside an object with a `Collider`, and set `wheel_base`, `wheel_gap`,
  `wheel_radius` and `ride_height`. The collider is only the body: it has to end above the ground.
- It works in 2D games seen from the side as well. Set `Dimension` to `D2`. The plane then flies to where X
  points. Half a loop turns it around, and it rolls upright by itself.
- The sounds `propeller` and `jet engine` are built in. Let an `AudioSource` play one in a loop, and change its
  pitch with `entity:tune()`.
- The [Flying preset](projects.md#game-types) is a small game with all of this.

[![A white plane flies through a golden ring over the sea](https://arealengine.com/clips/docs/flying.webp "The Flying preset")](https://arealengine.com/clips/docs/flying.mp4)

This is made for games, not for learning to fly a real plane. The idea comes from
[Airplane_Tutorial](https://github.com/skiwee45/Airplane_Tutorial), which builds on
[Aircraft-Physics](https://github.com/gasgiant/Aircraft-Physics) by Ivan Pensionerov.

## Cartoon look

The surface **Toon** draws a thing like a cartoon, whatever its shape. Built in
are `toon`, `toon smooth`, `toon bands`, `toon dots` and `toon hatching`: pick one
as an object's material, or copy it to change it. To see them all, with houses,
trees and a character, by day and by night:

```
cargo run -p real_demos --example toon
```

- **Shade color** is what the color is multiplied with in the shade. A cool violet
  or blue looks more alive than gray. Shadows of other things get it too.
- **Steps** is the number of colors from light to shade, from 2 to 6, and
  **Softness** turns crisp edges into a smooth ramp.
- **Amount of shade** moves the border of light and shade.
- **Highlight** is the size of the bright patch, and **Rim light** the light
  around the edge. 0 leaves them out.
- **Shade drawn with** takes dots, lines or hatching instead of plain color. They
  grow as it gets darker, and keep their size on the screen.
- **Outline** draws a line around the thing, in its own color. The width is in
  pixels of a picture that is 1080 high, and gets thinner far away. Ordinary
  materials, and snow and ice, can have one too, but not things with holes or
  glass.
- Pictures for color, bumps and glow work as on ordinary materials.
- Together with the low-poly style, every facet gets one plain step.

A model keeps its own materials. To make it a cartoon, unpack it, choose **Edit
material** on a part, make a copy and set its **Surface** to Toon. The pictures
stay. Plants have the field `toon` for it.

In code:

```rust
let blue = Material::toon(srgb(0.3, 0.7, 0.95))
    .with_steps(3, 0.0)
    .with_shade(Vec3::new(0.4, 0.35, 0.8))
    .with_shade_pattern(ShadePattern::Dots, 1.0)
    .with_outline(Vec3::ZERO, 4.0);
```

## Snow and trails

![A path of earth leads up a snowy hill between banks of snow and ice](https://arealengine.com/img/docs/snow.webp "Snow and ice on hills, with an edge of each along a path.")

Add a `SnowTrail` component to a thing that moves over snow, at the height where
it touches the ground. It leaves marks on every snowy surface below it:

| Kind | Looks like |
| --- | --- |
| `Footprints` | Single prints, left and right in turn |
| `Path` | One wide groove with snow piled up along its sides |
| `Skis` | Two thin lines |
| `Treads` | Two bands with cross bars, as wheels and tank tracks leave them |

[![Balls leave footprints, a groove, ski lines and tire treads in snow](https://arealengine.com/clips/trails.webp "Every kind of trail.")](https://arealengine.com/clips/trails.mp4)

`width` is the width of the whole trail and `depth` how deep it presses. Turn
`active` off while the thing is in the air.

Trails are kept in a square of the world, set in the scene's environment:
**Snow trail middle** and **Snow trail area**. The square has 2048 pixels on each
side, so a smaller one gives finer trails: 32 units wide is fine enough for
footprints. **Snow trail refill** lets snow cover the trails again after that
many seconds. **Trail depth** on the material sets how strong they look.

## Footprints and dust

Add a `Footsteps` component to a player or anything else that walks. It leaves
prints and dust where its feet touch the ground, and both fit what is below them:

![The same steps on different kinds of ground](https://arealengine.com/img/docs/footsteps.webp "The same steps on snow, sand, earth, grass, ice, wet stone and a snowy path")

| Ground | Prints | What flies up |
| --- | --- | --- |
| Snow | deep and blue | white powder |
| Sand | deep | sand in its own color |
| Earth, ash | deep | dust in its own color |
| Grass | pressed down | bits of grass |
| Ice | faint | nothing |
| Stone, wood, metal | only from wet feet | nothing |
| Shallow water | none, but feet stay wet for a few steps | drops |

There is nothing to set up on the ground: it is read from the materials, from
paths and roads, and from what is painted on a terrain. A landing raises more than
a step, and running more than walking. Prints ride along on a raft or an ice floe,
and they fade after `lasts` seconds. Who only stands on something that moves leaves
none.

`dust` makes it more or less, `prints` turns the prints off, and `size`, `stride`
and `apart` fit them to larger or smaller feet. `below` says how far under the
object its feet are, if it has no collider. Where a `SnowTrail` presses real tracks
into snow, those are used in place of prints. In 2D there is dust in the color of the
sprite below, and no prints. New projects with a player who walks have it already.

## Water

- **Shore foam** is the width of the foam where water meets land or anything
  that stands in it.
- **Clarity** is how far one sees into the water. Shallow places show the
  ground, deep ones the deep color.
- **Caustics** are the bright net that waves throw on everything below
  the surface.
- **Rings** spread from every `Presence` that touches the surface.

![Clear water at a shore with foam along its edge](https://arealengine.com/img/docs/shore.webp "Foam, clear shallows and light on the ground.")

When the camera dives below the surface, the picture changes on its own: things
fade into the color of the water, red first, the picture sways, and beams of
light fall in from where the sun stands. The surface seen from below shows the
sky straight above and mirrors the water further out.

[![The camera sinks slowly into a pond, and the water line rises through the picture](https://arealengine.com/clips/under_water.webp "Diving into the pond.")](https://arealengine.com/clips/under_water.mp4)

The view under water works for water that lies flat. The nearest body of water to the camera is
the one that counts.

A script asks for the surface with `water.height(place)`, or
`Water.Height(place)` in C#. It says how high the water is there at this moment,
waves included, and `nil` (`null`) where there is no water. This makes a boat ride
the waves:

```lua
function Boat:update()
    local place = self.entity.position
    local height = water.height(place)
    if height then
        place.y = height
        self.entity.position = place
    end
end
```

## Reflections

Smooth things mirror what is around them:

- A normal material mirrors when its **Roughness** is below 0.45, more the
  smoother it is. **Reflection** adds to that, for polished floors that should show
  clear images even when seen from above.
- **Puddles** on a ground material fills hollows on level ground with water.
- Water mirrors what stands around it, and bends the view of what lies below.

[![The camera moves around a polished floor that mirrors pillars and a golden ball](https://arealengine.com/clips/mirror.webp "A polished floor.")](https://arealengine.com/clips/mirror.mp4)

Things that mirror show up in each other too, but without what they mirror
themselves. Outlines of a cartoon look are not part of reflections.

Flat things and water show a true mirror image: the engine draws the scene again
as it is seen from behind them, with the lower sides of things that no camera
sees. That is done for one flat surface at a time, the one that covers most of
the picture. All tiles of a floor count as one, and so does all water of one
height.

Everything else, such as metal balls, a wall next to such a floor or a second
mirror, finds its image on the screen. For what is not there, such as the top of
a tree or what stands behind the camera, the engine keeps a small picture of
everything around the camera and renews a part of it every few pictures. So
things that move may lag a little in there. Rough things show softer images, also
of the clouds. How much of this is done is the part **Reflections** of the
[quality](models.md):

- **Medium**: only what is on the screen. The sky shows for the rest.
- **High**: also the true image of the largest flat mirror or water, and what is
  around the camera.
- **Ultra**: the same, with finer pictures.

They are off on Medium quality and below. **Reflections** in the scene's
environment turns all of this off, which helps on phones and old computers.

## Skies

Select nothing, and the scene's settings show **Sky preset**: Clear, Fair,
Overcast, Storm, Golden hour, Sunset, Night, Aurora and Candy. Picking one sets
the colors, the clouds and the light from the sky, and gives the scene's sun the
color, the strength and the height that belong to it. The sun keeps shining from
the same side. Then adjust it under **Clouds, stars and picture**:

- **Clouds** says how much of the sky they cover. They have a softness, a size, a
  speed, and a color in the light and in the shade.
- **Glow at the horizon** is the light around a low sun.
- **Stars**, **Northern lights**, and a **Moon instead of the sun** for nights.
- **Picture** takes an image of a whole sky, twice as wide as high, such as a
  panorama photo. It takes the place of the colors, the sun and the stars, and
  the scene gets its light and fog from the picture. Clouds can still move over
  it.

![The same scene under every ready-made sky](https://arealengine.com/img/docs/skies.webp "The ready-made skies.")

Water and smooth things mirror the sky, clouds included. A script changes the sky
while the game runs with `sky.set("Sunset")`, or `Sky.Set("Sunset")` in C#.

[![The same landscape under one sky after another](https://arealengine.com/clips/skies.webp "Skies change the light of the whole scene.")](https://arealengine.com/clips/skies.mp4)

## Time of the day, seasons and weather

A new 3D scene starts as light as it is outside your window: with the hour of your computer's
clock, and the season of the month. Select nothing, and open **Time and weather** in the
scene's settings to change it:

- **Morning**, **Day**, **Evening** and **Night** switch between the four with one click. The
  sun, its color, the sky, the clouds, the stars and the fog follow. At night, the
  sun's light becomes that of the moon.
- **Hour** sets the time exactly. Write it like `18:30`.
- **Season**: summer has long days and a high sun, winter short days and a low one, and each
  has its own tint. The seasons do not change the plants or the ground.
- **Weather**: Clear, Fair, Overcast, Rain, Storm, Snow and Fog. Rain and snow fall around the
  camera, also under a roof, and do not collect on the ground.
- **Minutes per day** lets the time go on while the game runs, **Days per season** changes
  the season, and **Hours per weather** brings other weather that suits it.
- **Clock of the player** takes the hour and the season from the clock of whoever plays.
- **Turn off** gives the scene a sky of its own again, as above. Scenes that you made
  before have one, and 2D scenes too.

These are the settings of the component `DayCycle` on the sun, so a script can read and
change them too:

```lua
local sun = find("Sun")
sun:set("DayCycle", { hour = 21, weather = "Rain" })
if sun:get("DayCycle").hour > 20 then print("Good night") end
```

Weather changes softly while the game runs, over a few seconds. `sky.set` replaces the time of the day with a
ready-made sky.

## Looks

A look changes the finished picture and gives a scene its mood. Pick one under
**Look preset** under **Post-processing** in the scene's environment: Plain, Natural, Vivid, Warm, Cold,
Cinematic, Dreamy, Noir or Retro. Then adjust it with the sliders below:
exposure, contrast, saturation, temperature, bloom, vignette, fade and film grain.

![The same scene in every look](https://arealengine.com/img/docs/looks.webp "The ready-made looks.")

**Bloom** lets bright places shine into their surroundings, such as snow in the
sun, fire and lamps. **Bloom threshold** says how bright a place must be for that. The
engine keeps how bright things really are, even when the screen shows them all
as white: a lamp with a strong emission color shines much further than a white wall.
Sprites, plain colors and the interface are pictures, not light, so white text
glows no more than paper does. Exposure works on the light too, so a darker
picture brings back what was too bright to see.

On Low quality, with bloom off, and on the few devices that cannot draw such
pictures, bloom and exposure work on the finished picture. That is faster, and
strong lamps glow less.

**Depth of field**, **Auto exposure** and **Volumetric light** are in [Realistic light](realistic-light.md).

Plain leaves the picture as the lighting made it and costs nothing. In code:
`environment.look = Look::preset(LookPreset::Warm)`.

## Shadows and ambient occlusion

In the scene's environment:

- **Distance** (shadows) is how far from the camera sharp shadows reach. The engine
  draws several shadow pictures: small, sharp ones close to the camera, and
  wider ones around them. On High and Ultra, one more goes three times as far
  with softer shadows. Low has two of them, Medium three.
- **Resolution** is the size of each of these pictures: low, medium or high. A
  short distance with high detail gives the sharpest shadows. High shows on
  Ultra quality only.
- **Softness** blurs their edges, and **Strength** makes them
  lighter. Softness above 1 uses wider pictures close by, so shadows stay soft
  there too.
- **Ambient occlusion** darkens corners and gaps between things, where little light
  gets in. **Occlusion radius** is how far away something can be and still darken a place. Zero strength turns it off and saves the work. Grass
  takes part: it gets darker next to a wall or a crate.

![Without shadows and ambient occlusion](https://arealengine.com/img/docs/shade-without.webp) ![With both](https://arealengine.com/img/docs/shade-with.webp "Shadows and ambient occlusion hold things to the ground.")

A single object can do without a shadow: give it the component **Object shadow** and set
**Casts** to **Nothing**, for example for a blade of grass, a marker or a thin cable. With **Only
shadow** it is the other way around: the shadow is there, and the object itself is not seen.
A plain box can cast the shadow of a detailed machine that way, which is less work for the
graphics card, or a player who sees through the eyes of a figure still sees its shadow. The
setting counts for everything inside of the object too, unless a part has its own. From a script:
`object:set("ObjectShadow", { casts = "OnlyShadow" })`.

![Three chests in the editor: one with its shadow, one without, and of the third one only the shadow is there](https://arealengine.com/img/docs/object-shadow.webp "As usual, with Nothing, and with Only shadow, which is selected here.")

Shadows of things that stand still are kept and not drawn anew for every
picture. They cost next to nothing until the camera has walked on a bit. What
costs is a sun that moves all the time, and many things that do.

On phones and old computers, use low shadow detail and turn ambient occlusion off.

![All settings of a scene's environment: sky, shadows, surfaces and look](https://arealengine.com/img/docs/environment.webp "Everything on this page that belongs to the scene, in the inspector. It shows when nothing is selected.")
