# 3D models

Crates, chests, doors, rocks, people and more are [built in](objects.md), and need no model.
For everything else there are models. They come in the glTF format: `.glb`, or `.gltf` with its other files. Blender
exports it with **File > Export > glTF 2.0**, and most model shops offer it.

To look at a model without a project:

```
cargo run -p real_demos --example show_model -- path/to/model.glb
```

## In the editor

1. Drop the file onto the **Assets** tab, or use **Import**. A `.gltf` and the
   files it refers to become one `.glb` in the `models` folder.
2. Drag the model from there into the scene.

![The editor with the models of a project below and one of them in the scene](https://arealengine.com/img/docs/models.webp "Models in the Assets tab, with a picture of each.")

When you export the model again over the file in `models`, the editor shows the
new version.

A model is one object in the hierarchy. Right-click it and choose **Unpack into
parts** to change, move or remove its parts. It then no longer follows the file.

The materials of a model belong to its file. To change one, unpack the model,
choose **Edit material** on a part, make a copy, and pick the copy as the
part's material.

## Models from words or a picture

**New model** at the top right, also under **File** and **Add**, offers three ways:

1. **Built in**: things, people, plants and vehicles that come with the engine. You change them in the Inspector.
   Type what you need, and click a picture to put it into the scene.
2. **Built by your assistant**: an AI such as Claude Code builds the model from parts.
   This is the usual way for everything that is not built in.
3. **AI model in URage Now**: a program on your computer makes it from a picture.
   Read [what the licenses say](#before-you-release-a-game) first.

![The window for a new model, with a street lamp that an assistant built, beside its low-poly version](https://arealengine.com/img/docs/new-model.webp "An assistant built this lamp from parts. It can be changed at any time.")

### Built by your assistant

1. Say what it is. A picture helps a lot: one from your computer, or an image of the
   project, where a right-click offers **Make a model of it…**. If URage Now runs,
   **Paint one from the words** makes one with Qwen-Image.
2. Choose how much detail it needs, how tall it is, and what shall move by itself, such
   as a lid or a wheel.
3. Click **Copy the request** and paste it to your assistant, which works in the open
   editor. If the project is not set up for one, the window does that with a click. See
   [Working with an assistant](assistant.md).
4. The window shows the model as soon as it is built, and again after every change. Tell
   your assistant what should be different, then choose **Put into the scene** or **Turn
   into 2D**.

The assistant uses the tool `model_build`: boxes with round edges, cylinders, balls,
turned shapes, tubes, outlines with holes, and cut-outs, each with its measurements,
color and material. It gets pictures from several sides next to yours, and corrects
what is off.

Three files are written into `models`: `lamp.glb`, `lamp_low.glb` for weak computers and
things far away, and `lamp.parts.json`, the list of its parts. Keep that one: with it, a
part can be changed months later. Pictures to build after are kept in the folder
`.references`. Neither the list nor the pictures get into an exported game.

What moves by itself is an object of its own inside the model. A script finds it by its
name, and turns it around its hinge or axle.

### Models made of geometry nodes

Some models are easier to describe as steps than as parts: a fence along a line, stairs, a
railing, a pipe, a tower. Such a list of connected steps is called a **node graph**, and
building a model with it is called **procedural modeling**: change one value, and the whole
model is built again to fit.

![Stairs in the Nodes tab](https://arealengine.com/img/docs/geometry-nodes.webp "How stairs are built: a step, a row of places, and a copy on each")

1. In the Assets tab choose **Add**, then **New geometry nodes…**, and give it a name. It
   opens in the **Nodes** tab, which offers a few shapes to begin with.
2. Drag from the dot at the right of a node to add the next step. The list only offers what
   fits there. What arrives at the node **Result** is the finished model.
3. Watch the model beside the graph: drag to turn it, and use the wheel to come closer. The
   button with the pointer shows what the selected node makes instead. That helps to
   find the step where something goes wrong.
4. Values that objects should be able to change are **variables**: add them at the left with
   the plus, or right-click a socket. With **Show in the inspector** every
   object can have its own.
5. Choose **To the scene**, or drag the file from the Assets tab into the scene, as often as
   you like.

A wire made of dashes carries a value that differs for each place of a shape, such as noise
that makes a ball into a rock. Everything is written into the file at once, and **Ctrl+Z**
takes a step back.

An assistant can do all of it for you: "Make a fence of geometry nodes whose path and
height I can change." It uses the tool `geometry_from_markdown` and puts the file into
`models`, such as `fence.geometry.ron`. Without an assistant in the editor, choose
**As text** in the Nodes tab, copy the description for the AI of your choice, and paste
its answer there.

A **curve** is a line through points. Choose the object to see its points in the scene:
drag one to move it level, or drag a plus to add one. Click a point for arrows, which also
move it up and down. **Delete** takes the chosen point away, and **Esc** lets go of it.

Add the component **Mesh Collider** to make such a model solid.

Scripts change the variables of an object while the game runs, such as a fence that grows
or a bridge that follows its builder:

```lua
function Fence:update(dt)
    self.height = math.min(self.height + dt, 2)
    self.entity:set_geometry("height", self.height)
end
```

```typescript
fence.setGeometry("wood", "#3fae2a");
fence.setGeometry("path", [vec(0, 0, 0), vec(4, 0, 1)]);  // a curve is a list of places
fence.setGeometry("height");                              // as in the file again
const height = fence.getGeometry("height");
```

In C#, these are `Entity.SetGeometry("height", 2)` and `Entity.GetGeometry("height").Number`,
and nodes for scripts have both under **Geometry nodes**. The names are those of the
variables in the Nodes tab, also of ones that are not shown in the inspector.

The new model is built in the background, so the game does not wait for it: it shows a
moment later, and large ones follow in larger steps. An object that a script has just made
with `spawn` has the right values from the first picture. To stretch something evenly, change its `scale`
instead, which costs nothing. And with a **Mesh Collider**, physics has to learn the new form
each time, so change large solid models now and then, and not in every frame.

### With an AI model in URage Now

URage Now is a program of its own that makes pictures and 3D models on your
computer with ComfyUI. The engine works without it.

1. Describe one thing, or choose a picture of it on a plain background. An image
   of the project works too: right-click it and choose **Make a model of it…**.
2. Give it a name and choose how much detail it needs.
3. Choose **Paint the picture**, look at it, then **Make the model**, or
   **Another picture** if it is not right. **For my assistant** gives the picture to your
   assistant instead, which builds the model from parts.

URage Now paints the picture, builds the model and takes the light out of its
colors, makes a clean mesh with fewer faces, and a low-poly version. This takes
several minutes. You can close the window and go on working. In the end,
`models/name.glb` and `models/name_low.glb` are in the project, standing on their
zero point, and **Turn into 2D** or **Put into the scene** goes on from there.

- Only one thing is made at a time. If URage Now works on something else, the
  editor waits.
- **Cancel** stops the picture and the model at once. The two short steps after
  them come to their end first.
- If a step fails, the window says why. **Try again** goes on from there and
  keeps what is finished.
- The clean mesh needs QuadRemesher, set up in URage Now.
- The editor looks for URage Now at `http://127.0.0.1:4782`. The window shows the
  address when nothing answers, and only takes addresses of this computer. The
  environment variables `URAGE_API_BASE_URL` and `URAGE_API_TOKEN` work too.

This is for single things: a chest, a lamp, a tree, a figure. Put larger things
together from parts. Ground, hills, beaches and water are never made this way:
they need collisions and textures that repeat, so use [worlds](worlds.md) or
planes with a material.

An assistant does the same with `model_generate` and `model_generate_status`.

### Before you release a game

URage Now runs AI models made by others, and each has a license of its own. Some
also have rules for what comes out. Look at the license of the one that you use
**before** you fill a game with its results:

- **Hunyuan3D 2.0 and 2.1** (3D models): the results may not be used in the European
  Union, the United Kingdom and South Korea. This also counts for passing them on
  and showing them, so for every game that can be played there, sold or free. Above a million users a month, Tencent has to agree.
- **Qwen-Image** (pictures): Apache 2.0, with no limits by country. It says nothing
  about the pictures themselves.

What to look at:

- What counts is where you are **and** where your game can be bought or played. A
  game on Steam or on a website usually reaches all countries.
- It is not only about selling. A free game, a demo on a website and a public
  repository pass the models on as well.
- Does it help to clean a model up? Do not count on it. A new mesh, a low-poly version,
  clean textures and repairs by hand still start from the result, and the license of
  Hunyuan3D names changing it too. It does not say from when on a model counts as your own.
  Ask a lawyer if a game depends on it, or take a model without such a rule.
- A script that writes down all points and faces of a model, and builds it again from them,
  makes a copy. The license of the model stays.
- What does make a new model: a script with steps and measurements of its own, such as a box,
  six planks on each side, iron corners. This is what [your assistant](#built-by-your-assistant) builds. Do not
  have it copy a design that belongs to somebody else.
- Models that you make yourself or buy follow their own license. The trees, cars,
  planes, ships, grounds and shapes that are built into the engine have no such limits.
- Read again before a release: licenses change with new versions. This is how we
  read the texts of [Hunyuan3D](https://github.com/Tencent-Hunyuan/Hunyuan3D-2.1/blob/main/LICENSE)
  and [Qwen-Image](https://github.com/QwenLM/Qwen-Image/blob/main/LICENSE) in December 2026, not the advice of a lawyer.

## Fewer triangles from afar

A model far away covers a few pixels, and most of its triangles are too small to
see. The engine makes up to three simpler versions of every model by itself while
the game runs, and shows one as soon as its surface differs by less than about a
pixel. There is nothing to set up. In a test with 1600 trees and barrels, this
left out seven of ten triangles, and the picture stayed the same to the eye.

Water, snow and ground keep all their points, because waves and trails move them.
Grass [thins out](landscape.md#large-meadows) instead. A low-poly version made by hand still helps: it can be much simpler,
and it gives a game its low-poly style.

## Cleaning up models made of parts

Something put together from many shapes has faces that nobody ever sees: the end
of a barrel inside its ring, the half of a wheel inside the wagon. They cost time
all the same. **Clean up…** takes them out and makes one mesh of all parts with
the same material. Where parts meet, faces are cut and get common corners, so a post
ends at the floor it stands in. Right-click objects in the hierarchy, or a model or
prefab in the assets.

![The window for cleaning up with a cannon made of many shapes, and its numbers before and after](https://arealengine.com/img/docs/clean-up.webp "The numbers are there before anything is changed.")

1. Choose what it is for. **A game** looks the same with few triangles, and
   leaves out cuts that are too small to see, such as where thin ropes cross. If
   cutting needs many more triangles, faces stay whole. **One
   closed shape** makes every cut, for 3D printing, for melting and for other
   programs. It often has more triangles. For the fewest triangles of all, turn off
   **Cut where parts cross** and **Close gaps along edges**.
2. Look at the numbers on the right: triangles, vertices and draw calls, before
   and after. They follow every choice.
3. Choose **Clean up**.

What matters stays:

- Objects become one. What they were is kept as the prefab `name original`, and
  undo brings them back.
- A model or prefab is never written over. The clean version is a new prefab,
  `name clean`, and its meshes are in `models/name clean.glb`. It uses the
  materials of the original, so keep that file too.
- Parts that do something stay objects of their own, and are cleaned by
  themselves: those with a body, a light, a script or another component, and those
  that an animation or a script names. The window lists them and says why.
- A part with nothing but a collider stays too, without its mesh, so everything is
  as solid as before.
- Corners in one place become one, except where color or light changes, such as at a
  hard edge: graphics cards need two there. Parts without a picture also forget where
  one would lie, which saves more. Turn off **Share more corners** if they get a
  texture later.
- What shows through glass, holes and open sides stays. A low-poly version is
  cleaned as well.
- Models with bones, waves or melting stay as they are.

Many copies of one mesh, such as a fence, are drawn together already. Clean up
one of them and use it often, instead of joining all.

Different things that stand still are joined by the game itself while it runs, which is
called static batching. If neighbors share a material, or their materials differ only in
color, the graphics card gets one draw call for all of them. There is nothing to
set: as soon as one of them moves, changes or is hidden, it is drawn on its own again, and
scripts and physics notice nothing of it. So give things that look alike the same
material, and leave out differences that nobody sees. Leaves that sway in the wind, glass, and things with a
tint or a shader of their own are not joined.

The built-in cars, ships and planes are cleaned by
themselves, in the background while the game runs. In a browser they are not.

In Rust, `real_clean` does the same with meshes made by code:

```rust
use real_clean::{clean_up, CleanUp, Part};

let (wood, iron) = (0, 1);
let parts = [
    Part::new(bed, wood),
    Part::new(barrel, iron).at(Mat4::from_translation(Vec3::Y)),
];
// One mesh for wood and one for iron.
let (meshes, report) = clean_up(&parts, &CleanUp::light());
```

## Low-poly versions and quality

A model named `tree_low.glb` next to `tree.glb` is the lighter version of the
tree. It is shown in the low-poly style. In the stylized look it shows only from
the **distance** set in its **LowPoly** component, and never at zero, because it
looks different: from afar, models get simpler versions of themselves instead.
Both files need the same number of parts.

The **Game** tab has a quality picker: Lowest, Low, Medium, High and Ultra show the
scene as a weaker or stronger computer would. **Auto** acts while the game plays
and stays below 50 pictures a second. First it draws a 3D picture smaller, down
to 60 percent of the usual width and height, and stretches it. Texts, buttons
and flat games stay sharp. After ten fast seconds it tries a larger picture
again, and waits longer each time that was too much. If a smaller picture is not
enough, or does not help, the quality steps down one level. Below 25
pictures a second it does not wait and steps down every few seconds. It never steps up by
itself, except in browsers on phones and tablets: there a game starts on Low with a
small picture, goes up to Medium and High while it stays fast, and down to Lowest if
it must. 2D games start with
the full picture there too, and only get smaller if the phone is too slow. **Details** shows how much is drawn now, and a resolution that you chose
there stays. Quality is a setting of the player's computer, so it is not saved with
the scene. Scripts read and change it with `quality.get()`, `quality.set(name)`,
`quality.auto(on)` and `quality.is_auto()`, and `quality.resolution()` tells how
much of the width and height is drawn. `quality.set_resolution(0.7)` chooses that freely, from a
quarter to twice the window: more than 1 is drawn larger and shrunk, which smooths everything
(*supersampling*). 0 goes with the quality again.

**Details** next to it sets each part of the picture on its own: resolution,
antialiasing, shadows, water, snow, plants, ground, soft edges, corner shade, glow,
reflections, clouds and models. A part that was not set goes with the quality.
For a settings menu, scripts have `quality.part("shadows")` and
`quality.set_part("shadows", "low")`. The names of the settings are off, low,
medium, high and ultra, and `"auto"` lets the part go with the quality again.

| Part | What it changes |
| --- | --- |
| `resolution` | How much of the width and height is drawn: 50, 75 or 100 percent. Auto lowers it only when it was not set |
| `antialiasing` | Edges without stairs: off, a fast filter (low), four samples per pixel (high), or both and drawn larger (ultra). The qualities Low and Medium leave it off, High and Ultra use four samples |
| `shadows` | How sharp shadows are and how far they reach, or none |
| `water` | Ripples, foam, and the light that waves throw on the ground |
| `snow` | Bumps, cracks deep in the ice, and glitter |
| `plants` | How much grass is drawn, and how far away it [thins out](landscape.md#large-meadows) |
| `ground` | Stones that stand out, from high on, and from farther away with ultra |
| `soft edges` | Colors run into each other where things touch. Low with every quality, because finer ones cost a lot, and off with Lowest |
| `corner shade` | Ambient occlusion: darker corners, off or high |
| `glow` | Bright things shine over their edges, off or high. Off also skips the picture that keeps true light |
| `reflections` | Reflections on water and polished things: off, medium (what is on the screen), high (also a true image of the largest flat mirror or water, and what is around the camera) or ultra (the same, finer) |
| `clouds` | How fine clouds are |
| `models` | How far away models keep all their triangles |

![The same scene on Low, Medium, High and Ultra quality](https://arealengine.com/img/docs/quality.webp "The same place on most of the levels. Lowest halves the picture, leaves out shadows and draws everything in a simpler way.")

**Images** next to it sets how large the images on models are: full, half or a
quarter of the width and height. A quarter needs a sixteenth of the memory. Auto
goes with the quality: a quarter on Low, half on Medium. It can change while the
game runs, with `quality.textures("half")` in a script, and the images follow
one after the other. Small images, pixel art and images for sprites and
interfaces keep their size.

### Images on the graphics card

Images on models are kept compressed on the graphics card: they take a quarter of
the memory, which matters most on phones and for large worlds. The files of the
project and of an exported game stay as small as they are, so nothing takes
longer to download. The engine compresses an image when a game shows it: first
the image appears as it is, and a moment later its compressed copy takes its
place in the background. Computers get BC7 and BC5, phones ASTC or ETC2. A card
that reads none of them keeps the images as they are.

These always stay exactly as they are:

- sprites, the interface, pictures of the sky, and pixel art
- images with fewer than 128 x 128 pixels, such as palettes
- images whose width or height cannot be divided by 4. Most textures have 512,
  1024 or 2048 pixels on each side
- images that a script draws into
- images that would lose too much. The engine measures that for each one

In a photo or a painted texture the difference is hard to find even up close. If
a chart or thin writing on a sign shows it, click the image or the model in the
content with the right mouse button and choose **Keep it exact**. **Compress
images** under **Project** turns it off for the whole game. Next to it is how
much memory the images in the view take, and how much compression saves.
`project.ron` keeps both as `compress_images` and `exact_images`.

## Stylized or low poly

A game can be drawn in two styles, and change between them while it runs:

- **Stylized**: soft shading, fine grass, rippling water. Every game starts
  with it.
- **Low poly**: flat facets, one color each. Models show their `_low` version
  from everywhere, blades of grass become tufts, and water gets large facets.
  Patterns of stylized materials and moving leaves are left out.

![Stylized](https://arealengine.com/img/coin-rush.webp) ![Low poly](https://arealengine.com/img/coin-rush-low-poly.webp "The same game in both styles.")

`style.set_ascii(true)` draws the finished picture with colored letters, in each style and in 2D too, and leaves
the interface as it is.
Scripts change it with `style.set("low poly")` and `style.set("stylized")`, and
`style.get()` says which one is on. The settings of Coin rush do it with two
buttons. In Rust it is the resource `ArtStyle`, and `SimpleMeshes` says which
mesh takes the place of another one.

On a web page the style is also the attribute `data-style` of the `<html>`
element around the game. Change it and the game follows, and the other way
round.

Pictures on materials stay as they are, so a model with a detailed picture
still shows it.

## Replacing objects

Right-click an object that was made from a model or prefab:

- **Replace with low-poly version** or **Replace with full version** swaps a
  model for its partner.
- **Replace with…** lists every other prefab and model of the project.
- **Replace all like this…** does the same for every object in the scene that
  was made from the same one. Undo takes it back in one step.

![A list of models with pictures, to choose what takes the place of an object](https://arealengine.com/img/docs/replace.webp "Replacing every rock of one kind.")

The object stays where it is, with its place in the hierarchy and the objects
inside it. It keeps its name, unless that was the name of the old model, then
it gets the new one. Components you added stay. Components that changed one of
the old prefab's own are left out, so the new one shows as it was made.

## Editing a prefab

Double-click a prefab under Assets, or choose **Edit prefab** in the inspector
or the right-click menu of an object made from it. The editor then shows the
prefab instead of the scene, with a blue bar on top and a blue frame around the
view. Everything works as in a scene, undo too.

- **Save prefab** (Ctrl+S) writes the file. Every copy shows the change, in all
  scenes.
- **Back** returns to the scene as you left it, unsaved changes included. If the
  prefab has unsaved changes, the editor asks first.
- A prefab inside the prefab opens the same way. The bar shows the path, and
  Back goes one step at a time.

A copy keeps what was changed on it alone. That counts for whole components: a
copy whose light you made red keeps its light, and follows the prefab in
everything else. Its place, turn and size are always its own.

A prefab cannot contain itself, not through another prefab either. Undo in the
scene does not take back a saved prefab: open it again to change it back. The
game cannot be played while a prefab is open. Models cannot be edited this way.

## Solid models

Add a **Mesh Collider** to the model, and everything it shows becomes solid.

| Shape | Use |
| --- | --- |
| Exact | Scenery: every triangle counts. Such a shape is hollow, so it does not suit things that move |
| Wrapped | Things with a Rigid Body: each part is wrapped tightly, without dents |

For characters, an ordinary Collider with a capsule works better.

## In scripts

A model can be used like a prefab:

```lua
local tree = spawn("tree", vec(3, 0, 5))
```

`find("Wheel")` finds a part by the name it has in the modeling program.

## What is read

Meshes, names, the hierarchy, bones, [animations](animation.md), vertex colors
and materials: color, metal and
roughness, bumps, shading, glow, cut-out and see-through materials. Only PNG and
JPEG images work.

Not yet: shape keys, lights and cameras. Files that were compressed with Draco or meshopt are
refused, so export them without compression.
