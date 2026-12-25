# Things and figures

Crates, chests, doors, rocks, people and a crab are built in. Each is made from a
few numbers, so there is no model file to look for, and you change its size, colors
and wear like any other setting. The results are yours: use them in any game, free or
sold, in every country.

![Crates, a chest, a barrel, a door, a window, a torch and other things side by side](../website/img/docs/things.webp "Every thing here is a few numbers in the scene file")

## Add one

1. Press **Create** and open **Things** or **Figures**. **Plants** and **Vehicles** work the same way.
2. Click a picture. The thing stands on the ground in the middle of the view.
3. Change it in the Inspector. Only settings that change something for this kind are shown.

**Vary** in the Inspector picks another seed: the same thing with other grain, cracks
and stones.

![The editor with a chest and its settings](../website/img/docs/things-editor.webp "A chest with an open lid and gold in it")

## Things

| Kind | What `parts` and `bands` count | Moves |
| --- | --- | --- |
| `Crate` | Boards, crossbars | Lid |
| `Chest` | Boards, metal strips | Lid |
| `Barrel` | Staves, hoops | Lid |
| `Drum` | Stripe, ribs | |
| `Raft` | Logs, crossbars | |
| `Jetty` | Boards, posts | |
| `Trunk`, a bare tree | Branches | |
| `Rock` | Faces | |
| `Block`, bricks with a [topping](#platforms) | Rows, bricks per row. 0 is as many as fit | |
| `IceBlock` | | |
| `Ruin`, a broken column | Its parts, fallen stones | |
| `Brazier`, a fire bowl | Rows, bricks per row | |
| `Torch` | Prongs, rings | |
| `Door` | Boards, stones of the arch | Door |
| `Window` | Panes across, panes up | Shutters |
| `Spikes` | Spikes, plates | They sink |
| `Domino` | Upper dots, lower dots | |
| `Coin` | Points of the star | |

These settings are in the component `Prop`:

| Setting | What it does |
| --- | --- |
| `kind` | Which thing it is |
| `seed` | Another number gives another one of its kind |
| `size` | Width, height and depth in meters. Boards and bricks keep their proportions, so set their number as well |
| `color`, `accent` | The main color, and the second one: metal, moss, hoops or dots |
| `parts`, `bands` | See the table above |
| `metal` | Corners, hinges and nails |
| `wear` | Chipped edges and scratches, from 0 to 1 |
| `moss` | Moss on stone, from 0 to 1 |
| `broken` | How much is missing, from 0 to 1. Crate, Chest, Barrel, Jetty and Ruin know it |
| `open` | From 0, shut, to 1, open |
| `filled` | Gold in a chest, water in a barrel, embers, or flowers at a window |
| `top`, `thick`, `hang`, `tufts`, `join_…` | What lies on a block, see [Platforms](#platforms) |
| `solid` | Other objects cannot pass. An open door lets them through |

A scene file needs only what differs from the usual, so `"Prop": (kind: Chest, open: 1.0)`
is a whole chest.

## Platforms

A `Block` is a platform of any size. Choose what lies on top:

![Eight blocks with snow, sand, earth, moss, slabs, planks, ice and lava, and in front a long platform with grass](../website/img/docs/toppings.webp "The platform in front is made of three blocks that go on in each other")

| Setting | What it does |
| --- | --- |
| `top` | `Bare`, `Grass`, `Snow`, `Sand`, `Earth`, `Moss`, `Slabs`, `Planks`, `Ice` or `Lava` |
| `accent` | Its color. Another topping starts with its own |
| `thick` | How thick it is, in meters. The block keeps its height |
| `hang` | How far it hangs down over the edges, from 0 to 1 |
| `tufts` | How much grows or lies on it: grass, stones or crystals, from 0 to 1 |
| `join_left`, `join_right`, `join_front`, `join_back` | No edge on this side, because another block goes on there |

Bricks, grass and drops keep their size when the block grows, so stretch it with `size`
and not with the scale of the object.

To put a long platform together out of several blocks, give them the same height and
thickness, set them side by side, and switch on the joined sides, such as **Goes on right** on one
and **Goes on left** on the next. Left and right are as seen from above with the front, the blue
arrow, at the top.

## Doors and lids

Set `open` and the door swings there by itself, with its collision. This script opens a
door when the player comes near:

```lua
local Area = {}

function Area:on_touch(other)
	if other.name == "Player" then
		self.entity.parent:set("Prop", { open = 1 })
	end
end

return Area
```

In JavaScript it is `this.entity.parent.set("Prop", { open: 1 })`. The script belongs on a
child object of the door with a `Collider` that has `sensor` on and covers the area in
front of it. The child is needed because an object with a collider of its own does not get
those of the thing.

To let a crate fall, give it a `RigidBody`.

## Figures

![A hiker, a farmer, a wizard, a child and a crab](../website/img/docs/figures.webp "People get their clothes, hair and hats from settings")

The component `Figure` has three kinds: `Person`, `Crab` and `Chaser`, a ball with
spikes and an angry face.

| Setting | What it does |
| --- | --- |
| `height` | In meters |
| `width`, `head` | How stout someone is and how large the head is. Usual is 1. For a crab, `head` is the size of its claws |
| `color`, `accent` | Skin or shell, and spikes or belly |
| `hair`, `hair_color` | `None`, `Short`, `Long`, `Tail` or `Curly` |
| `hat`, `hat_color` | `None`, `Cap`, `Straw` or `Pointed` |
| `shirt`, `sleeves`, `trousers`, `shoes` | Colors, and long sleeves |
| `backpack` | On or off |

A figure stands on the ground at its object and looks along the blue arrow. It has no
collision of its own: put it below a player with a `CharacterController`, half the
player's height down.

Figures have bones and bring their movements. Add an `AnimationPlayer` or
`AnimationStates` whose `model` is the name of the kind:

```ron
"Figure": (hat: Straw, shirt: (0.2, 0.5, 0.3)),
"AnimationPlayer": (model: "Person", clip: "Walk", looping: true),
```

`Person` knows `Idle`, `Walk`, `Run`, `Jump`, `Cheer`, `Sit` and `Wave`, and `Crab`
knows `Idle`, `Walk` and `Snap`. How to switch between them is in
[Animation](animation.md).

## Save one as a model

**Save as model** in the Inspector writes the object as `.glb` into `models` of your
project, with its low-poly version `<name>_low.glb` next to it. Lids, doors and bones stay
parts of their own. Other programs such as Blender open the file. The object in the
scene stays as it is.

To put a model of your own in place of a thing or figure, right-click it and choose
**Replace with…**. It keeps its name, its place and its other components.

## Good to know

- Things with the same numbers share their shapes. Use three or four seeds for a field
  of rocks and turn them, instead of giving each its own.
- Each has a simple version, which the low-poly style shows, and which stands in from afar.
- Things are drawn with colors at their corners instead of pictures, so they add
  nothing to the size of a game.

In Rust, spawn a `Prop` or a `Figure` from the crate `real_props`:

```rust
commands.spawn((
    Prop { open: 1.0, ..Prop::of(PropKind::Chest) },
    Transform::from_xyz(4.0, 0.0, -2.0),
));
```
