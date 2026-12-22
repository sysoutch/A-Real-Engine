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

Meshes, names, the hierarchy, vertex colors and materials: color, metal and
roughness, bumps, shading, glow, cut-out and see-through materials. Only PNG and
JPEG images work.

Not yet: animations, shape keys, lights and cameras. Characters appear in the
pose they were saved in. Files that were compressed with Draco or meshopt are
refused, so export them without compression.
