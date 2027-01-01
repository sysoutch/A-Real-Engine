# Geometry nodes

Taskitty 345. A model that is built by a graph of connected nodes instead of being modelled by hand. Each node makes or changes geometry and hands it
on. The graph stays editable: change the width of a fence, and everything after it follows.

The core is the crate `real_geometry`. It runs on the processor, needs no window and knows nothing of scenes. It depends on `real_engine` and
`real_clean`.

## Decisions

- **The same language as script nodes.** Files, sockets, wires, groups, titles, `get` with a variable, `Mistake` and the names of the math nodes are as in
  `real_script/src/nodes`. So one node editor can show both kinds. The types are written once more here, because feature crates do not depend on each other
  and `real_script` brings four script languages along. If the editor needs one type for both, the shared part (`Graph`, `Node`, `Input`, `Frame`) can
  move to a small crate without a change to any file.
- **Only values, no steps.** There are no white wires. A node is worked out when another one needs it, so the order follows from the wires alone.
- **Shapes have shared places.** A `Shape` is a list of places and of faces with any number of corners, not triangles with a normal in each corner. Neighbors share
  their places, so a closed shape cannot tear when places move, and bevel and subdivision see real edges. Triangles, normals and vertices are only
  made at the end, by `Shape::parts`.
- **Seeds are inputs.** Nothing is random by itself. The same file with the same values gives the same model on the same computer. Sine and cosine come from
  the system, so the last digits can differ between Windows and browsers: anything that has to match over a network is sent, not built twice.

## What wires carry

| Kind | What it is |
| --- | --- |
| `Number`, `Flag`, `Text`, `Place` | As in scripts, one or a value for each place (see below). Colors are texts such as `#8a5a2b`, whole numbers are numbers that get rounded |
| `Shape` | Places, faces, pictures (UV) and colors for each corner, a material slot and a smoothing angle for each face |
| `Curve` | A line through places, open or closed |
| `Points` | Places with a rotation and a size, where copies can stand |
| `Any` | Only the node `pick`, which passes on what it gets |

## Values that differ for every place

Decided by the owner on 2026-12-31: part of the core from the start. Example: one noise that makes some rocks larger and darker than others.

A number, a flag, a place or a color on a wire is either **one value** or **a value for each place**. The second one is a rule and not a list (`Field`): it says
how to work a value out, for example "the noise at the position, times 2". Only the node that uses it knows for what, and works it out there.

- **Sources**: `position`, `normal`, `place number`, `stored number`, `stored flag`, `stored place`, `stored color`. `noise at` and `random each` start from
  the position and the number if nothing else is connected.
- **Math, logic, places and `mix colors`** take both. If one input differs for each place, the result does. There is one version of each node, with one function.
  `pick` also chooses for each place, but not between shapes, curves or points.
- **Sockets say whether they take them** (`Socket::each`, written `each number` in the list of nodes). All others need one value, and the check says so. `varying`
  tells the editor which nodes give a value for each place, so that it can draw those wires another way.

### What they are worked out on

| On | Position | Normal | Used by |
| --- | --- | --- | --- |
| Places of a shape | the place | middle of its faces | `noise` (strength), `push`, `move places`, `paint`, `store` |
| Faces of a shape | its middle | the direction it looks to | `material`, `shade`, `paint` with `on: "faces"` |
| Points | the point | its up direction | `move points`, `thin out`, `place copies`, `store on points` |
| Tries on a surface | where the point would stand | that of the face | `scatter` (density) |

Corners have no values of their own in this version: they get those of their place or face. So a color can still end sharply at an edge, with `on: "faces"`.

### Stored values

A rule is worked out anew at each node that uses it. After noise has moved a place, its position is another one. `store` and `store on points` work a value out once and
keep it under a name, and `stored number` and the others read it later. They are kept for each place of a shape, or for each point:

| Node | What happens to them |
| --- | --- |
| `subdivide` | New places get what lies between their neighbors |
| `bevel` | Every new place has what the place had that it came from |
| `join shapes`, `mirror` | All names of all shapes. Where a shape has no value: 0, no, or white |
| `weld` | The first of the places that become one |
| `scatter` | The points get what the surface has at their place |
| `place copies` | Every place of a copy gets what its point has. What the shape itself stored under the same name stays |
| `clean up` | They are lost, because cutting makes a new surface. Store them afterwards |
| Everything that only moves, paints or covers | They stay |

Between two values lies: the mix of numbers, places and colors, and for yes or no what the larger part says. On faces a stored value is that of all its corners together.

The key of a rule in the cache is that of the node that made it, as for shapes. So a changed seed of a noise reaches everything that uses it. The file and the Markdown form do not change: it is
a wire like any other.

## File

`<name>.geometry.ron`, in the form of `.nodes.ron`: each node has a line of its own in the order of its number, and only what was changed is written. Reading and
writing a file changes nothing in it.

```
(
    variables: [
        (name: "length", kind: Number, usual: Some(Number(6.0)), shown: true, about: "How long the fence is"),
    ],
    nodes: {
        1: (kind: "get", of: "length", at: (0.0, 0.0)),
        2: (kind: "row", at: (240.0, 0.0), with: {"count": From(1, "value"), "step": Place(1.0, 0.0, 0.0)}),
        3: (kind: "box", at: (240.0, 160.0), with: {"size": Place(0.1, 1.0, 0.1)}),
        4: (kind: "place copies", at: (480.0, 0.0), with: {"points": From(2, "result"), "shape_1": From(3, "result")}),
        5: (kind: "result", at: (720.0, 0.0), with: {"shape": From(4, "result")}),
    },
)
```

Nodes that take any number of things have sockets with a number (`shape_1`, `shape_2`, `point_1` ...). The definition of such a node always has one free
socket after the last used one.

The Markdown form has no titles or boxes, and no places in the editor: reading it puts the nodes in order. `instructions` gives an assistant the rules, an
example and all nodes.

Assistants write the same graph as Markdown, one named value to a line:

```markdown
# Fence

## Variables
- length: number = 6, shown: "How long the fence is"

## Steps
- posts = row(count: length, step: [1, 0, 0])
- post = box(size: [0.1, 1, 0.1])
- result(shape: place copies(points: posts, shape_1: post))
```

## Nodes of the first version

- **Shapes**: box, ball, cylinder (also cones), ring, plane.
- **Change a shape**: join shapes, transform, put on ground, mirror, subdivide (plain or Catmull-Clark), bevel (up to three cuts, which makes edges round), smooth,
  noise, push (along the normal), move places, twist, weld, clean up (one surface without an inside, by `real_clean`), measure, result.
- **Curves**: curve, line, circle, rectangle, spiral, move curve, even curve, curve length, tube, sweep (an outline along a curve), extrude, fill.
- **Points and copies**: row, grid, points along, scatter, vary points, thin out, move points, count points, place copies (one shape or a random one of several).
- **Values for each place**: position, normal, place number, noise at, random each, store, store on points, stored number, flag, place and color.
- **Look**: paint, mix colors, paint by height, material, shade (soft or hard edges), lay picture (box projection).
- **Values, logic, maths, places**: as in scripts made of nodes. `random` and `random whole` have a seed.

`crates/real_geometry/src/nodes` has one file for each group. A node is one entry: its name, its sockets as text, its help and a function. The editor's list, the check and the
instructions for assistants all come from that entry, and the test `every_node_does_something` tries new ones by itself.

## How it is worked out

1. `mistakes` checks the graph: unknown nodes and sockets, wrong kinds, missing inputs, circles (named node by node), no result or several.
   Each mistake names its node and socket, so the editor can mark them.
2. `Cache::evaluate` sorts the nodes that the result needs, and works them out one after the other. Mistakes elsewhere do not hold it up.
3. Each result has a key made from the kind of its node and the keys of all inputs. If the cache has the key, the node is not run.
   Simple values are their own key: if a changed number leads to the same rounded number, everything after it is reused.
4. One cache serves many objects and graphs, because keys do not contain numbers of nodes. It has a limit in bytes and lets go of what was
   not used for the longest time.
5. Limits stop a typing mistake from filling the memory: a node says that it would make too much before it makes it.

## In a scene

The component `GeometryNodes { file, material, settings }` is in `crates/real_runtime/src/geometry.rs`.

- `settings` gives variables of the graph a value for this object (`Settings`, the same type as in the core). The others keep that of the file.
- Each part of the model is an entity below the object, marked `Generated` and `GeometryPart`, so that saving leaves it out. `Part::material` is the name of a material of the project. Parts
  without one get `material`. A material that is not there yet is taken as soon as it is.
- **The first model of an object is built at once**, so that nobody falls through a bridge that is still on its way. When the file or a value changes later, it is built in the background, one at a time, and
  the old one stays until then. Browsers have no thread for it and build it between two frames, which a large graph makes longer.
- Objects with the same file and values share their meshes (`GeometryModels`), so many of them are drawn in one go. Meshes that nothing shows any more are written over.
- With a mistake in the graph, the object keeps its last model, and the Console says `file: Title (node 3): what is wrong`.
- A `MeshCollider` on the object, or above it, makes the model solid, and follows when it changes.
- In the editor the files are in the folder "Geometry nodes" of the assets. They can be dragged into the scene, have pictures, and the Inspector offers them in a list.
- Exported games bring the files along and build on start.
- **Fields in the Inspector** (`crates/real_editor/src/fields/geometry.rs`): one for each variable marked `shown`, with its `about` as the tooltip, and for those that the object sets anyway. Only what differs
  from the file is stored; such names are blue and have a button back. A text gets a color, the materials or a list of choices, by the first socket that it is connected to (`Graph::names_of`). A curve lists its
  places, which can be added, removed and led back to the start. Values that the graph does not have any more are listed, to be removed.

- **Points of curves in the scene** (`crates/real_editor/src/path_points.rs`, shared with `Pathway`): dots to drag, a plus between two points and beyond the ends. A dragged point stays at its height, in 2D in its
  depth, and moves across the view if that looks nearly level. The chosen one has the arrows of the tool Move instead of its object. Delete keeps two points and never goes on to delete the object. Escape lets go.
- **Tools for assistants** (`crates/real_editor/src/assistant/geometry.rs`): `geometry_from_markdown` (the rules and all nodes without `markdown`) and `geometry_get`. A graph that has serious mistakes or does not
  build is not written, because undo does not reach files. A file is only replaced when it is named.

- **The tab Nodes shows both kinds of files** (`crates/real_editor/src/nodes`). `Sheet` is a graph of either kind: it holds the nodes and frames as the type of `real_script`, because both files look the
  same, and the variables of a model beside them. `language.rs` has one `Catalogue` for both, with the kinds, sockets and mistakes that the tab needs, so that no other file asks which kind it is unless it
  really differs: no white arrows, no functions, only `get` for variables, and Markdown as the only text. Tools and tests keep using the types of `real_script`.
- **The model beside the graph** (`nodes/preview.rs`) is worked out in the background, one at a time, for all nodes, also those that lead nowhere yet. It has a small world of its own and is only drawn again when
  something changed. Pills show what came out of each node. Mistakes that only show while building are added to those of the check.
- Every change is written at once, and shown on all objects. What others write into the file becomes one step that can be undone. Graphs without places get some when they are opened.

Scripts use `set_geometry` and `get_geometry` of an object (`crates/real_runtime/src/geometry/values.rs`). Up to four models are built in the background at once, one for each object, and the newest that is done shows.

Not there yet: "Turn into a model" for graphs that never change, a simple version for the low-poly look.

## Later

- A guide of its own (a part of `docs/models.md` for now), and starter graphs in the library.
- Values stored for each face or corner, models of the project as input, groups of nodes to use again.
- Cutting shapes out of each other, rounding with an own profile, collision shapes, simplified versions for the distance.
