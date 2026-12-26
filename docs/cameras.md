# Cameras for screens, maps and mirrors

A camera can draw into an image instead of onto the screen. Show that image on a wall, in the
interface or on any material, and you have a security screen, a small map, a mirror in a
car, a portal or the portrait of a hero.

[![A race with a mirror at the top, a map with a red dot at the side, and a large screen beside the road](../website/clips/docs/race.webp "The mirror, the map and the screen beside the road each have a camera of their own.")](../website/clips/docs/race.mp4)

## A screen in one minute

1. Choose **Create > Camera > Camera for a screen**, and put it where it should look from. It
   looks the way a normal camera does.
2. Choose **Create > Camera > Screen**, and put it on a wall.
3. The screen already shows what the camera sees, also while you edit.

A camera gives its image a name: `camera:` and the **Name** in its component **Camera
picture**. The image with that name is in every list of images, next to those of the
project. So for a second camera, change its name to `Gate`, and choose `camera:Gate` on the
second screen.

![The editor with the camera of the map selected, and the map on the game](../website/img/docs/camera-picture.webp "The camera of the map looks straight down and sees the layers 1 and 2.")

## Where to show it

- **Sprite**: a flat screen in the world. **Unlit** keeps it bright at night.
- **UiPanel**: in the interface, for maps, mirrors and portraits. Corners can be round.
- **Material**: as **Texture**, or as **Glow texture** for a screen that shines on its own.
  This also works on things that are not flat.

## The settings

- **Size**: pixels across and up. Give it the same shape as what shows it, or the picture is
  stretched. Small screens need few pixels.
- **Once**: draws one time and then costs nothing, for portraits and maps of a level that does
  not change. A script can ask for it again.
- **Times per second**: how often it draws. 0 is every time the screen does. A map is fine with
  10 to 15.
- **Projection**: Perspective as eyes see, or Orthographic without far and near, for maps.
- **Clear** and **Sky**: what is behind everything. Without the sky and with a **Clear** that is
  see-through, only the things themselves are in the image.

Each camera draws the scene again. So the size, how often it draws and what it sees decide
how much it costs. Phones manage a small one or two.

A camera that looks back is not turned around left to right as a real mirror is.

## Layers: who sees what

Give an object the component **Layers** and switch on the numbers it belongs to. That counts for
everything inside of it too, unless a part has **Layers** of its own. Without the component, everything
is on layer 1, and cameras see layer 1.

The red dot on the map is a ball above the car on layer 2. The camera of the map sees the layers
1 and 2, and the camera of the player only layer 1, so only the map shows the dot.

Lights with **Layers** shine only for cameras that share one of them. The component
**OwnLight** on a camera replaces all lights by a plain one from above and below, for portraits that
look the same at any time of the day.

The scene view of the editor shows all layers.

## In front of everything

- **Always in front** in a material shows something even behind a wall, such as a marker over a goal.
- The component **DrawOrder** decides between things that are see-through or always in front:
  higher numbers are drawn later, so they are on top.

## In scripts

A camera that draws **Once** does it again when a script asks for it, with the name of the
camera:

```lua
function Shop:on_choose()
    camera.draw("Portrait")
end
```

In JavaScript this is `camera.draw("Portrait")`, and in C# `Camera.Draw("Portrait")`.

In Rust the components are `CameraPicture` and `OnLayers` of `real_runtime`. Below them are
`PictureCamera` and `Layers` of `real_engine`, which work without scene files.

Scripts for three.js draw into images [their own way](threejs.md).
