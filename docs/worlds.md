# Worlds from text

Write what a landscape is made of, such as a stream, a lane, a house next to it
and a wood, and get ground, water and things in the right places. The work is
done by [Via](https://github.com/softmarshmallow/via), a free program by other
people. The editor starts it and makes a prefab of the result.

![A world in the editor with a stream between green hills, a lane that crosses it, a cottage and round trees](../website/img/worlds.webp "A world that was built from text.")

Via is still new, and its files may change. This editor uses version `1.0.0a2`.

## Install Via

Via does not come with the engine. Open **File > Worlds…** and press **Download
and install**. It is loaded from PyPI together with NumPy, about 35 MB, into a
folder of its own. You need Python 3.11 or newer.

If you already have Via, the editor finds it on the `PATH`. The variable
`REAL_ENGINE_VIA` can name the folder of a Python environment that has it.

Finished games contain only the built world. Players need neither Via nor Python.

## Make a world

1. Open **File > Worlds…**, type a name and press **New world**. It starts with
   a small example: a stream with a ford, a lane, a cottage and a wood.
2. Press **Edit text**. The file is `worlds/<name>.toml` in your project.
3. Press **Build**. The world appears in the open scene, with its middle at the
   point zero.

Change the text and build again as often as you like. The world in the scene is
renewed, and everything else in the scene stays.

```toml
[feature.stream]
kind = "beck"
authority = "anchored"
path = [[95, 160], [84, 104], [102, 52], [92, 0]]

[instance.cottage]
asset = "house_low"
ground = "pad"
margin = 1
on = { ref = "lane_west", t = 0.55, offset = 12 }
face = "toward"
```

All sizes are meters. `x` goes east and `y` goes north. In the engine, north is
`-Z`. Everything else that Via understands is in
[its own documentation](https://github.com/softmarshmallow/via).

## What you get

The files are in `worlds/<name>/`:

| File | What it is | When you build again |
|---|---|---|
| `<name>.prefab.ron` | The whole world | renewed |
| `land.glb`, `ground.png` | The ground, its water and its colors | renewed |
| `ground.material.ron`, `water.material.ron` | How they look | kept |
| `tree_oak.prefab.ron` and others | One for each kind of thing | kept |
| `house_small.glb` and others | The simple shape of each kind, except plants | renewed |

- The ground is solid, and so are the things that Via calls solid. A tree is
  solid only at its trunk.
- Trees and bushes grow by themselves: each is a `Plant`, see
  [Landscapes](landscape.md#trees-and-bushes), in the size and color Via gives.
- Roads, lanes and trails become paths in **Paths**, see
  [Landscapes](landscape.md#paths-and-roads). A freeway is asphalt with white
  lines, a street has cobblestones, a road gravel, and the rest is earth.
- Houses and rocks are simple shapes at first. To use a better
  model, open the prefab of that kind and put your model in place of the shape.
  Every house of that kind changes, and building again keeps it.
- Points with a name become empty objects in **Places**. Scripts can find them,
  for example to know where the player starts.
- One can dive in a flat pond. A stream that runs downhill has no single level,
  so it is only a surface.
- The ground has at most 512 squares along its longer side. Larger worlds get
  coarser ground.

Do not change the world's prefab itself, because the next build overwrites it.
Put your own things next to it in the scene.

## Steps that run programs

A world can bring programs of its own. Via skips those until you allow them, and
the editor then tells you which ones were skipped. Read them first. To allow
them, run `via trust worlds/<name>.toml` in a terminal. The editor and its
assistant never do that for you.

## With an assistant

An assistant builds worlds with the tool `world_build`. It can write the text
itself, so you can ask for "a valley with a village at the ford". It cannot
install Via: that download is up to you.
