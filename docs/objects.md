# Things and figures

Crates, chests, doors, rocks, people and a crab are built in. There is
no model file to look for: you change their size, colors and wear in the Inspector,
or from a script. The results are yours: use them in any game, free or
sold, in every country.

![Crates, a chest, a barrel, a door, a window, a torch and other things side by side](https://arealengine.com/img/docs/things.webp "All of these are built in, and are changed in the Inspector")

## Add one

1. Press **Create** and open **Things** or **Figures**. **Plants** and **Vehicles** work the same way.
2. Click a picture. The thing stands on the ground in the middle of the view.
3. Change it in the Inspector. Only settings that change something for this kind are shown.

**Vary** in the Inspector picks another seed: the same thing with other grain, cracks
and stones.

![The editor with a chest and its settings](https://arealengine.com/img/docs/things-editor.webp "A chest with an open lid and gold in it")

## Things

| Kind | What `parts` and `bands` count | Moves |
| --- | --- | --- |
| `Crate` | Boards, battens | Lid |
| `Chest` | Boards, metal strips | Lid |
| `Barrel` | Staves, hoops | Lid |
| `Drum` | Stripe, ribs | |
| `Raft` | Logs, crossbars | |
| `Jetty` | Boards, posts | |
| `Trunk`, a bare tree | Branches | |
| `Rock` | Faces | |
| `Block`, a [platform](#platforms) | Rows, bricks or posts per row. 0 is as many as fit | |
| `IceBlock` | | |
| `Ruin`, a pillar with a broken ring | Its stones, fallen stones | |
| `Brazier`, a fire bowl | Legs, steps below them | |
| `Torch` | Prongs, rings | |
| `Door` | Boards, stones of the arch | Door |
| `Window` | Panes across, panes up | Shutters |
| `Spikes` | Spikes, 1 or 2 rows | They sink |
| `Domino` | Upper dots, lower dots | |
| `Coin` | Corners of the gem, pearls | |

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
| `body`, `top` and what belongs to it, `join_…` | What a platform is made of and what lies on it, see [Platforms](#platforms) |
| `solid` | Other objects cannot pass. An open door lets them through |

A scene file needs only what differs from the usual, so `"Prop": (kind: Chest, open: 1.0)`
is a whole chest.

## Platforms

A `Block` is a platform of any size. Choose what it is made of and what lies on top. The same
toppings lie on a `Rock`, a `Jetty`, a `Raft`, an `IceBlock` and the foot of a `Ruin`.

![Blocks with different toppings, platforms of stone, earth, wood and ice, and in front a long platform with grass](https://arealengine.com/img/docs/toppings.webp "The platform in front is three blocks joined side by side")

| Setting | What it does |
| --- | --- |
| `body` | `Bricks`, `Stone`, `Earth`, `Wood` or `Ice`. Its color is `color`, and the color of the moss on it `accent` |
| `top` | `Bare`, `Grass`, `Snow`, `Sand`, `Earth`, `Moss`, `Slabs`, `Planks`, `Ice`, `Lava` or `Leaves` |
| `top_color` | Its color. Another topping starts with its own |
| `thick` | How thick it is, in meters. The block keeps its height |
| `hang` | How far it hangs down over the edges, from 0 to 1 |
| `uneven` | How different the drops and tongues at its edge are, from 0 to 1 |
| `litter` | What grows or lies on it: `Usual`, `Grass`, `Flowers`, `Pebbles`, `Leaves`, `Mushrooms`, `Icicles` or `Crystals` |
| `tufts` | How much of it, from 0 to 1 |
| `join_left`, `join_right`, `join_front`, `join_back` | No edge on this side, because another block goes on there |

Bricks, stones, slabs and boards are drawn, not built: pictures with bumps and depth lie on flat
sides, as on the ground. A wall takes as few triangles as a box, however large it is. In the
low poly look, bricks are thin plates in plain colors.

Bricks, grass and drops keep their size when the block grows, so stretch it with `size`
and not with the scale of the object.

To put a long platform together out of several blocks, give them the same height and
thickness, set them side by side, and switch on the joined sides, such as **Goes on right** on one
and **Goes on left** on the next. Left and right are as seen from above with the front, the blue
arrow, at the top.

Who walks there with `Footsteps` leaves prints in snow, sand and earth and raises what fits: blades of
grass, flakes or dust. Slabs, planks and bricks are hard, and lava is too.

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

![An explorer, a hiker, a farmer, a wizard, a child and a crab](https://arealengine.com/img/docs/figures.webp "People get their clothes, hair and hats from settings")

The component `Figure` has these kinds: `Person`, `Crab`, `Horse`, and `Chaser`, a ball with
spikes that hides behind an iron mask.

| Setting | What it does |
| --- | --- |
| `height` | In meters |
| `width`, `head` | How stout someone is and how large the head is. Usual is 1. For a crab, `head` is the size of its claws |
| `color`, `accent` | Skin or shell, and spikes or belly |
| `hair`, `hair_color` | `None`, `Short`, `Long`, `Tail`, `Curly`, `Bob`, `Bun` or `Quiff` |
| `hair_look` | What the hair is made of: `Cartoon`, `Stylized`, `Realistic` or `LowPoly`, see below |
| `beard` | `None`, `Stubble`, `Mustache`, `Goatee`, `Sideburns`, `Full`, `Long` or `Braided`, in the color and the look of the hair |
| `hat`, `hat_color` | `None`, `Cap`, `Straw`, `Pointed` or `Goggles`, whose glasses get the color |
| `eyes`, `freckles` | The color of the eyes, and spots on nose and cheeks |
| `shirt`, `sleeves`, `trousers`, `shoes` | Colors, and long sleeves |
| `boots` | Tall ones instead of shoes |
| `vest`, `scarf`, and `vest_color`, `scarf_color` | On or off, and their colors |
| `bag`, `bag_color` | `None`, `Backpack` or `Satchel` |
| `arms_only` | Shows only the arms, for a view out of someone's own eyes. [Hands that hold a tool](animation.md#arms-in-front-of-the-camera) |

A figure stands on the ground at its object and looks along the blue arrow. It has no
collision of its own: put it below a player with a `CharacterController`, half the
player's height down.

Figures have bones and bring their movements. Add an `AnimationPlayer` or
`AnimationStates` whose `model` is the name of the kind:

```ron
"Figure": (hat: Straw, shirt: (0.2, 0.5, 0.3)),
"AnimationPlayer": (model: "Person", clip: "Walk", looping: true),
```

`Person` knows `Idle`, `Walk`, `Run`, `Jump`, `Cheer`, `Sit`, `Wave`, `Swim`, `Float`, `Climb`
and `Ride`. `Crab` knows `Idle`, `Walk` and `Snap`, and `Horse` knows `Idle`, `Walk`, `Trot`,
`Gallop`, `Jump` and `Graze`.

Every hairstyle and every beard comes in four looks:

![A quiff with smooth locks, with strips, with single hairs and with flat sides](https://arealengine.com/img/docs/hair.webp "The same hairstyle: cartoon, stylized, realistic and low poly")

- `Cartoon`: large, smooth locks that end in points. It is the usual one, and the fastest after low poly.
- `Stylized`: many strips with painted strands on them (hair cards). Light runs across them in a
  band, as on real hair.
- `Realistic`: single hairs along thin locks, drawn in layers like [fur](shaders.md#fur). It costs the
  most, so keep it for figures one sees up close.
- `LowPoly`: the same locks with few flat sides. The low-poly look of a game shows all hair like that.

![A mustache, a goatee, sideburns, a full, a long and a braided beard](https://arealengine.com/img/docs/beards.webp "Beards, from a mustache to a braid")

Your own models can have that band of light too: **Anisotropy** in the Inspector of a material
with the surface **Lit**. The strands go down the texture. It also suits silk and brushed metal.

For a horse, `color` is its coat, `accent` its socks, `hair_color` its mane, `freckles` gives it
spots, and `vest` a saddle with reins, in `vest_color`, on a blanket in `scarf_color`.
[Someone can ride it](animation.md#swimming-climbing-and-riding).

How to switch between them is in
[Animation](animation.md).

## Save one as a model

**Save as model** in the Inspector writes the object as `.glb` into `models` of your
project, with its low-poly version `<name>_low.glb` next to it. Lids, doors and bones stay
parts of their own. Other programs such as Blender open the file. The object in the
scene stays as it is.

To put a model of your own in place of a thing or figure, right-click it and choose
**Replace with…**. It keeps its name, its place and its other components.

## Good to know

- Things with the same settings share their shapes. Use three or four seeds for a field
  of rocks and turn them, instead of giving each its own.
- Each has a simple version, which the low-poly style shows, and which stands in from afar.
- Their surfaces are drawn by the engine when a game starts, so they add nothing to the
  size of a game: wood has grain, cloth is woven, boots are leather, and horses have fur.
  Each surface has a color map, a normal map for its bumps, and one picture with ambient
  occlusion (the shade in gaps), roughness and metalness.
- Your colors tint these surfaces. Nearly black ones hide most of the detail.
- The low-poly style shows plain colors without them.
- A `.glb` of a figure contains its pictures, which makes the file larger than the object
  in a scene.

In Rust, spawn a `Prop` or a `Figure` from the crate `real_props`:

```rust
commands.spawn((
    Prop { open: 1.0, ..Prop::of(PropKind::Chest) },
    Transform::from_xyz(4.0, 0.0, -2.0),
));
```
