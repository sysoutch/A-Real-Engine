# Shaders

A shader file changes how a material looks, or where the corners of a mesh are,
with a few lines of code that run on the graphics card. Light, shadows, fog,
reflections and the quality levels are added by the engine. The language is
[WGSL](https://www.w3.org/TR/WGSL/), and it works on Windows and in browsers with
WebGPU and WebGL2.

To see what is possible, open the project `games/custom_shaders` in the editor, or
start it with:

```
cargo run -p real_demos --example custom_shaders
```

Click the shield, the statue or the wall. The button **Bar** leads to the second place: click the
wall there to shoot at it, or a glass to drink from it.

## The first one

1. Choose **Add > New shader…** in the **Assets** tab, and give it a name. The file
   opens in your code editor.
2. Drag it from the tab onto an object. Or open a material and pick the file under
   **Shader**.
3. Change the file and save it. The scene shows the new version at once, also while
   the game runs.

```wgsl
value tint: color = #c2410c;            // The color of the stripes
value stripes: f32 = 4.0 in 1.0..20.0;  // How many there are per meter

fn surface(at: Place, look: Look) -> Look {
    var out = look;
    let stripe = step(0.5, fract(at.world.y * stripes));
    out.color = mix(look.color, tint.rgb, stripe);
    return out;
}
```

`look` arrives with what the material has set: its color, texture, roughness and so
on. Change what you like and give it back. Only materials with the surface **Lit** or
**Toon** can have a shader file. On Toon, `metal` and `roughness` do nothing, and a file that
moves corners takes away the outline.

![The editor with a material that has a shader file, and its values in the inspector](https://arealengine.com/img/docs/shaders.webp "The values of the file appear in the inspector.")

## What `surface` gets and gives

| `at` | |
|---|---|
| `at.world` | The place in the world, in meters |
| `at.local` | The place inside the mesh |
| `at.uv` | The place on the texture, from 0 to 1 |
| `at.normal` | Where the surface faces |
| `at.view`, `at.distance` | The direction to the camera, and how far it is |
| `at.origin` | Where the object is. Good for making each one a little different |
| `at.color` | The color that is painted into the mesh |
| `at.pixel` | The place on the screen, in pixels |
| `at.front` | Whether it is seen from outside |
| `at.time` | Seconds since the start |

| `look` | |
|---|---|
| `look.color` | The color, as light: 0.2 looks like a middle gray |
| `look.alpha` | 0 is see-through. The material's **Transparency** says how it is used |
| `look.normal` | Where the surface faces, for the light. `bumped(at, direction)` adds a normal map or your own bumps |
| `look.metal`, `look.roughness` | From 0 to 1 |
| `look.shade` | 0 where nothing from around gets in, such as deep inside a hole |
| `look.glow` | Light of its own |
| `look.behind` | What shows through, from `behind`. See [Glass](#glass) |

These functions are there too:

| | |
|---|---|
| `noise(place)` | Soft random numbers from 0 to 1 for a `vec2` |
| `fbm(place)` | The same with finer and finer detail, like clouds |
| `hash2(place)` | A random number that is different everywhere |
| `bumped(at, direction)` | The normal, turned by a direction: X to the right of the texture, Y to its top, Z out of the surface |
| `behind(at, bend)` | What is behind the surface, moved by a part of the picture's height |
| `on_screen(direction)` | How a direction in the world looks on the screen, for `behind` |

## Values and images

Values are written at the top of the file, each in one line. They appear in the
inspector, and the comment behind them is their help.

```wgsl
value fill: f32 = 0.7 in 0.0..1.0;   // A slider, because it has a range
value wind: vec2 = (1, 0);           // Also vec3 and vec4
value tint: color = #c0182a;         // tint.rgb and tint.a
image scratches;                     // Read it with scratches(at.uv)
image bumps: data;                   // For numbers such as normal maps
```

A file can have 16 values and 2 images, next to the textures that every
material has. An image that is not chosen is white, and one
with `data` is an even normal map: `bumped(at, bumps(at.uv).xyz * 2.0 - 1.0)`.

There are three places for a value, and the last one that is set counts:

1. The shader file has the usual one.
2. A material can have its own. Names that were changed are blue, and the arrow next to
   them takes the usual one back.
3. A single object can have its own, with the component **Shader values**. Objects with
   the same material are still drawn together.

## Changing values from scripts

```lua
self.entity:set_shader("fill", health / 100)
self.entity:set_shader("tint", "#3fae2a")
self.entity:set_shader("wind", { 1, 0.5 })
self.entity:set_shader("fill")                 -- takes the usual one back
local fill = self.entity:get_shader("fill")

-- For everything with a material:
material.set("materials/banner.material.ron", "wind", 0.4)
```

In C#, these are `Entity.SetShader("fill", 0.5f)`, `Entity.GetShader("fill")`,
`Material.Set(…)` and `Material.Get(…)`. `set_shader` also reaches everything inside the
object, so it works on a model with many parts.

## Moving corners

```wgsl
fn vertex(point: Point) -> Point {
    var out = point;
    out.position.y += sin(point.position.x * 4.0 + point.time * 2.0) * 0.1;
    return out;
}
```

`point` has `position` and `normal` in the world, `local`, `uv`, `color`, `origin` and
`time`. The shadow moves too, but an outline cannot:
a material whose shader file has `vertex` is drawn without one. A file can have
`surface`, `vertex` or both.

A mesh only bends where it has corners: a plane with two triangles stays flat. Things
that move more than 3 meters from their mesh may disappear at the edge of the picture.

## Mistakes

A mistake is written to the console with the line in your file, such as
`shaders/liquid.wgsl: line 12: …`. The material's inspector shows it too, and the
file gets the mark **Mistake** in the **Assets** tab. Until it is mended, objects with
the shader are pink and black. The game goes on.

A shader file cannot have bindings (`@group`) or entry points (`@fragment`).

## Examples

All of these are in `games/custom_shaders/shaders`.

![A ball with comic dots, a portal, a hologram of a horse, a planet, a box with crossed lines, a burning statue, a shimmering ball and a chest inside of a shield](https://arealengine.com/img/docs/own-shaders.webp "Every one of these surfaces is a short file.")

| File | What it shows |
|---|---|
| `comic.wgsl` | Shade made of dots, lines or crossed lines, as in a printed comic |
| `planet.wgsl` | Land, sea, clouds and air from noise, with cities on the dark side |
| `portal.wgsl` | A swirl with layers behind each other, cut out as a circle |
| `hologram.wgsl` | Moving lines, a bright rim, and parts that jump aside |
| `dissolve.wgsl` | Something that burns away with a glowing edge |
| `foil.wgsl` | Colors that depend on where one looks from, as on oil or foil |
| `force_field.wgsl` | A shield of six-sided cells, with a ring where it is hit |
| `liquid.wgsl` | A liquid that shows a number |
| `glass.wgsl` | Glass that bends what is behind it |
| `bullet_hole.wgsl` | Holes where a ray hits |
| `banner.wgsl` | Cloth in the wind |

### Shade like in a comic

`comic.wgsl` finds the light itself, so that it can turn shade into dots. The usual light is switched
off with a black `color`, and the result goes into `glow`:

```wgsl
let light = dot(at.normal, normalize(sun)) * 0.5 + 0.5;
let dark = clamp((0.72 - light) / 0.5, 0.0, 1.0);
out.color = vec3(0.0);
out.glow = mix(paper.rgb, ink.rgb, inked);   // `inked` is 1 inside of a dot
```

The dots get larger where `dark` is larger. `fwidth` tells how much a number changes from one pixel to
the next, which gives them smooth edges at every distance. The surface **Toon** adds the outline. If steps of
shade or a ready-made pattern are enough, that surface can do it without a shader file.

### Burning away

`dissolve.wgsl` compares noise with the value `gone`, and cuts away what is below it. What is just above
it glows. **Transparency** is **Cutout** with **Alpha cutoff** at 0.5, and **Double-sided** is on, so that one sees the
inside through the holes.

```wgsl
let left = pattern - gone;
out.alpha = 0.5 + left * 12.0;
out.glow = ember.rgb * (1.0 - smoothstep(0.0, edge, left));
```

A script plays it: `self.entity:set_shader("gone", since / seconds)`.

### A shield that is hit

A script tells `force_field.wgsl` where something hit the ball and how long ago, and the shader draws a
ring that runs away from there:

```lua
local off = hit.point - self.entity.position
self.entity:set_shader("hit", { off.x, off.y, off.z })
self.entity:set_shader("age", 0)   -- and more in every `update`
```

### A liquid that shows a number

`liquid.wgsl` cuts a closed mesh off at a level. **Transparency** is **Cutout** with
**Alpha cutoff** at 0.5, and **Double-sided** is on. Where the front is cut away, one sees the inside
of the back. It is painted like the surface of the liquid:

```wgsl
out.alpha = 0.5 + (level - at.world.y) * 20.0;
if !at.front {
    out.normal = vec3(0.0, 1.0, 0.0);
}
```

The script `drink.lua` sets `fill` to the number, and lets the surface swing with `tilt`.

### Glass

`glass.wgsl` needs **See-through: Glass**. `behind` gives the picture without the glass, a
little moved:

```wgsl
let seen = behind(at, on_screen(out.normal) * -bend);
out.behind = vec4(seen.rgb * tint.rgb, seen.a);
```

The last number is 0 where that picture is not made, as with low quality. The glass is
then blended over what is behind it with `color` and `alpha`, so set those too. Other
see-through things are not seen through glass.

![Three glasses with colored liquids, bullet holes and a striped banner on the wall, and a pane of green glass that bends the balls behind it](https://arealengine.com/img/docs/shaders-bar.webp "The bar: liquids that show a number, and glass that bends what is behind it.")

### Bullet holes

`bullet_hole.wgsl` goes onto a small plane that a script puts where a ray hits. `vertex`
lifts it a little off the wall, and `at.origin` makes every hole look different. Hundreds
of them have one material, and are drawn at once.

```lua
local ray = camera.ray()
local hit = physics.raycast(ray.origin, ray.direction, 100)
if hit then
	local n = hit.normal
	spawn("bullet_hole", hit.point, vec(math.deg(math.acos(n.y)), math.deg(math.atan(n.x, n.z)), 0))
end
```

### Cloth in the wind

`banner.wgsl` moves the corners of a plane that has many of them, and paints stripes with
smooth edges.

## Fur

Fur is built in, without a shader file. In the Inspector of a material with the surface **Lit**, switch on
**Fur**, or start with a copy of the ready-made materials `fur` and `fur curly`.

![Balls with short, long and curly fur, a striped rug and a horse](https://arealengine.com/img/docs/fur.webp "Short, long, combed and curly fur. The rug has a length map that leaves its middle bare.")

| Setting | What it does |
| --- | --- |
| **Fur length** | How long the longest hairs are |
| **Length map** | An image that says how long they are at each place: white is the full length, black is bare, such as around eyes |
| **Density** | Hairs side by side along a centimeter |
| **Combed** | Which way the hairs lie, along X, Y and Z of the object. Zeros let them stand up |
| **Curls**, **Tufts** | From straight to curly like a sheep, and how much hairs lean together |
| **Strands** | For hair on heads: how long the hairs are that lie along the surface instead of standing up. They follow the texture downwards, so the mesh needs UVs in meters. Combing and curls change nothing then |
| **Hair wind** | How much wind moves them |
| **Hair shade**, **Hair shine** | How dark it is between them, and how much light they mirror |
| **Tip color** | Another color towards the tips, as foxes and wolves have |

The engine draws the surface several times, each time a little further out, and every layer only shows
the hairs that go through it. That is called shell rendering. It works on every mesh, also without
UVs, and on figures that move. Near the camera it costs much more than a smooth
surface, and from afar hardly anything: fewer layers are drawn the smaller it is, and with lower quality. So use it for
animals, hats and rugs, not for a whole meadow. That is what [grass](landscape.md) is for.

The low-poly look shows no fur. Materials that are see-through, have holes or a shader file of their own have none
either, and hairs do not throw a shadow: the surface below does.

In Rust: `Material::lit(color).with_fur(Fur::new(0.04))`.

## What it costs

A shader file is a program of its own, which is built when it is first seen. That takes a
moment in a browser, so use one file for many materials instead of one file each. Things
whose corners move, or which have holes, draw their shadow in every picture.
