# 3D models

Models come in the glTF format: `.glb`, or `.gltf` with its other files. Blender
exports it with **File > Export > glTF 2.0**, and most model shops offer it.

To look at a model without a project:

```
cargo run -p real_demos --example show_model -- path/to/model.glb
```

## In the editor

1. Drop the file onto the **Assets** tab, or use **Import**. A `.gltf` and the
   files it refers to become one `.glb` in the `models` folder.
2. Drag the model from there into the scene.

When you export the model again over the file in `models`, the editor shows the
new version.

A model is one object in the hierarchy. Right-click it and choose **Unpack into
parts** to change, move or remove its parts. It then no longer follows the file.

The materials of a model belong to its file. To change one, unpack the model,
choose **Edit material** on a part, make a copy, and pick the copy as the
part's material.

## Low-poly versions and quality

A model named `tree_low.glb` next to `tree.glb` is the lighter version of the
tree. It is shown from far away, and everywhere on low quality. Both files need
the same number of parts.

The **Game** tab has a quality picker: Low, Medium, High and Ultra show the
scene as a weaker or stronger computer would. **Auto** steps down one level
while the game plays and stays below 50 pictures a second. It never steps up by
itself. Quality is a setting of the player's computer, so it is not saved with
the scene. Scripts read and change it with `quality.get()`, `quality.set(name)`,
`quality.auto(on)` and `quality.is_auto()`.

**Images** next to it sets how large the images on models are: full, half or a
quarter of the width and height. A quarter needs a sixteenth of the memory. Auto
goes with the quality: a quarter on Low, half on Medium. It can change while the
game runs, with `quality.textures("half")` in a script, and the images follow
one after the other. Small images, pixel art and images for sprites and
interfaces keep their size.

## Stylized or low poly

A game can be drawn in two styles, and change between them while it runs:

- **Stylized**: soft shading, fine grass, rippling water. Every game starts
  with it.
- **Low poly**: flat facets, one color each. Models show their `_low` version
  from everywhere, blades of grass become tufts, and water gets large facets.
  Patterns of stylized materials and moving leaves are left out.

Scripts change it with `style.set("low poly")` and `style.set("stylized")`, and
`style.get()` says which one is on. The menu of Coin rush does it with two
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
