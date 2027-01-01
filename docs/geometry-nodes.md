# Models made of geometry nodes

Some models are easier to describe as steps than to draw: a fence along a line, stairs, a
railing, a pipe, a tower. With **geometry nodes** you connect such steps, and the engine
builds the model from them. Such a list of connected steps is called a **node graph**, and
building models this way is called **procedural modeling**. Change one value, such as how many
steps the stairs have, and the whole model is built again to fit.

![A tower, a wall, a fence, stairs, a pipe and a bridge](https://arealengine.com/img/docs/geometry-models.webp "All of these are built by geometry nodes, and are in the library")

## The quickest way: take one from the library

1. Open the **Library** tab and search for **geometry nodes**.
2. Double-click one, such as the **Wooden fence**. It stands in the scene.
3. Select it. Its values are in the Inspector: how high it is, how far apart the posts are,
   the color of the wood. Each object can have its own.
4. Click it in the scene. A fence, a wall and a pipe follow a line, whose points you drag.
5. **Edit nodes** in the Inspector opens its graph, where you can change everything else.

![A fence with the points of its line, and its values in the Inspector](https://arealengine.com/img/docs/geometry-fields.webp "Drag the points of the line in the scene, and set the rest in the Inspector")

A **curve** is a line through points: drag one to move it level, or drag a plus to add one.
Click a point for arrows, which also move it up and down. **Delete** takes the chosen point
away, and **Esc** lets go of it.

## Stairs of your own

![Stairs in the Nodes tab](https://arealengine.com/img/docs/geometry-nodes.webp "How stairs are built: a step, a row of places, and a copy on each")

1. In the Assets tab choose **Add**, then **New geometry nodes…**, and name it **stairs**. It
   opens in the **Nodes** tab, which offers a few shapes to begin with. Choose **A box**.
2. Select the box and set its size to 1.4, 0.14 and 0.36. That is one step.
3. Drag from the dot at the right of the box into the empty space. The list only offers what
   fits there. Choose **Place copies**: it puts a copy of a shape on each point.
4. Its points come from the node **Row**. Set the count to 9 and the step to 0, 0.18 and -0.3,
   so each copy is a bit higher and further back than the one before.
5. Connect **Place copies** to the node **Result**. What arrives there is the finished model.
6. Choose **To the scene**, or drag the file from the Assets tab into the scene, as often as
   you like.

Watch the model beside the graph: drag to turn it, and use the wheel to come closer. The button
with the pointer shows what the selected node makes instead. That helps to find the step where
something goes wrong. Everything is written into the file at once, and **Ctrl+Z** takes a
step back.

## Values that each object can change

Values that objects should be able to change are **variables**. Add them at the left with the
plus, or right-click a socket, which is one of the dots at the sides of a node. With
**Show in the inspector** every object can have its own, so the same file makes short
stairs here and long ones there.

A wire made of dashes carries a value that differs for each place of a shape, such as
noise that makes a ball into a rock, or a random shade for each stone of a wall.

## How it looks and what it costs

- The node **Paint** gives parts a color, and **Material** covers them with a material of the
  project. Everything else has the material that is set at the object.
- Objects with the same file and the same values share one model in the memory and on the
  graphics card. So a hundred equal posts are better one file than a hundred files.
- From far away the engine shows models with fewer triangles by itself.
- In the **low-poly look** the same graph is built once more with fewer sides on what
  is round, such as balls, cylinders and tubes.
- Add the component **Mesh Collider** to make a model solid.

## Save it as a model file

**Save as model** in the Inspector writes what the object shows now into the folder `models`, as a
`.glb` file with its colors and materials, and a second one for the low-poly look. Use it
to go on in a modeling program, or for a model that never changes again. The
object itself keeps its nodes, so you can still change it and save another one. Materials with a
shader of their own become plain ones in the file, because other programs do not know it.

## Let an assistant do it

"Make a fence of geometry nodes whose path and height I can change." The assistant uses the tool
`geometry_from_markdown` and puts the file into `models`, such as `fence.geometry.ron`. Without
an assistant in the editor, choose **As text** in the Nodes tab, copy the description for the
AI of your choice, and paste its answer there. This is how the stairs look as text:

```markdown
# Stairs

## Variables
- steps: number = 9, shown: "How many steps there are"
- color: text = "#a5683a", shown

## Steps
- places = row(count: steps, step: [0, 0.18, -0.3])
- step = bevel(shape: box(size: [1.4, 0.14, 0.36]), width: 0.03)
- stairs = place copies(points: places, shape_1: step)
- result(shape: paint(shape: stairs, color: color))
```

## Change it while the game runs

Scripts change the variables of an object, such as a fence that grows or a bridge that
follows its builder:

```lua
function Fence:update(dt)
    self.height = math.min(self.height + dt, 2)
    self.entity:set_geometry("height", self.height)
end
```

```ts
fence.setGeometry("wood", "#3fae2a");
fence.setGeometry("path", [vec(0, 0, 0), vec(4, 0, 1)]);  // a curve is a list of places
fence.setGeometry("height");                              // as in the file again
const height = fence.getGeometry("height");
```

In C#, these are `Entity.SetGeometry("height", 2)` and `Entity.GetGeometry("height").Number`,
and nodes for scripts have both under **Geometry nodes**. The names are those of the
variables in the Nodes tab, also of ones that are not shown in the Inspector.

The new model is built in the background, so the game does not wait for it: it shows a
moment later, and large ones follow in larger steps. An object that a script has just made
with `spawn` has the right values from the first picture. To stretch something evenly, change its `scale`
instead, which costs nothing. And with a **Mesh Collider**, physics has to learn the new form
each time, so change large solid models now and then, and not in every frame.

## If something is wrong

- A node with a mistake has a yellow edge, and says what is missing. The object in the scene keeps
  its last working shape until then.
- Nothing shows: check that something is connected to **Result**.
- A surface is black or missing from one side: a flat shape only has a front. Turn it, or
  use a thin box.
- Editing gets slow: **Clean up** and **Subdivide** with many steps take the longest. Set their
  steps lower, as each one multiplies the triangles.
