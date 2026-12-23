"""The things in the mine: their letters, colliders, lights and scripts."""

from art import SIZE, drawn, read, text_2d
from ron import File, linear, number, script, vector

OPEN = "#5dffb0"
#: A space that hides what is behind it, unlike the usual one.
NOTHING = "\u00a0"

# ------------------------------------------------------------- flying letters

def spray(kind, anchor="Center", **more):
    """Letters that fly, drawn by spray.lua."""
    return dict(
        Text2d=f'(text: "", size: {number(SIZE)}, column: 0.5, anchor: {anchor}, font: Some("monospace"), unlit: true)',
        Scripts=script("spray", kind=kind, **more),
    )


def bursts():
    for kind in ("gem", "door", "hurt", "shade", "wood", "dust", "fire"):
        one(f"burst_{kind}", "Burst", **spray(kind))


# --------------------------------------------------------------------- things

STILL = {"Dimension": "D2"}


def lamp(color, intensity, far, shadows=0.85, soft=0.35):
    """The light of fire. Rock lets it in as deep as its walls are high."""
    glow = linear(color).rsplit(",", 1)[0] + ")"
    return (
        f"(color: {glow}, intensity: {number(intensity)}, range: {number(far)}, shadows: {number(shadows)}, "
        f"softness: {number(soft)}, glow_depth: 2.3)"
    )


def solid(width, height, middle=0.0):
    return f"(shape: Box(size: {vector(width, height, 1)}), offset: {vector(0, middle, 0)})"


def at(x, y, z=0.0):
    return f"(translation: {vector(x, y, z)})"


def one(name, title, **components):
    file = File()
    file.add(title, **components)
    file.save(f"prefabs/{name}.prefab.ron")


# The hero is what one looks for first.
HERO_GLOW = 2.2


def hero():
    # The order that hero.lua counts on: 7 of each side, then the cheering.
    sides = [read(f"hero_{side}") for side in ("front", "back", "side")]
    pictures = [picture for side in sides for picture in side] + read("hero_cheer")
    file = File()
    body = file.add(
        "Hero", **STILL, RigidBody="(gravity_scale: 0, lock_rotation: (true, true, true))",
        Collider="(shape: Sphere(radius: 0.36), friction: 0)", Scripts=script("hero"),
    )
    file.add("Figure", body, Transform=at(0, -0.42), Text2d=text_2d(pictures, glow=HERO_GLOW))
    file.add("Lamp", body, Transform=at(0, 0.4), Light2d=lamp("#ffd9a0", 0.95, 4.6, shadows=0.9))
    file.save("prefabs/hero.prefab.ron")


def enemies():
    file = File()
    crab = file.add("Crab", Scripts=script("crab"))
    file.add("Figure", crab, Transform=at(0, -0.45), Text2d=text_2d(read("crab")))
    file.save("prefabs/crab.prefab.ron")

    file = File()
    shade = file.add("Shade", Scripts=script("shade"))
    file.add("Figure", shade, Transform=at(0, -0.5), Text2d=text_2d(read("shade"), unlit=True))
    file.save("prefabs/shade.prefab.ron")

    file = File()
    ball = file.add("Ball", Scripts=script("ball"))
    file.add("Figure", ball, Transform=at(0, -0.85), Text2d=text_2d(read("ball")))
    mark = drawn(["!"], "#ffe04a")
    file.add("Mark", ball, Transform=f"(translation: (0, 1.5, 0.1), scale: (0, 0, 0))", Text2d=text_2d([mark], unlit=True))
    file.save("prefabs/ball.prefab.ron")

    # Spikes come out of a row of holes.
    holes = drawn(["                ", "                ", "   .  .  .  .   ", "  .  .  .  .  . "], "#7d7688")
    tips = drawn(["                ", "                ", "  ,  ,  ,  ,  , ", "  '  '  '  '  ' "], "#c8b8b0")
    one("spikes", "Spikes", Text2d=text_2d([holes, tips, *read("spikes")], anchor="Center"), Scripts=script("spikes"))


def treasure():
    one("gem", "Gem", Text2d=text_2d(read("gem"), unlit=True), Scripts=script("gem"))
    one("letter", "Letter", Text2d=text_2d([drawn(["A"], "#ffffff")], unlit=True), Scripts=script("letter"))
    one(
        "chest", "Chest", **STILL, Text2d=text_2d(read("chest")), Collider=solid(1.2, 0.8, 0.4),
        Shadow2d=f"(size: Some({vector(1.4, 0.7)}), offset: {vector(0, 0.45)})", Scripts=script("chest"),
    )


def fires():
    file = File()
    torch = file.add("Torch", Scripts=script("torch"))
    # A dark niche, so that the flame is not lost between the bricks.
    niche = drawn([f" {NOTHING * 8} ", *[NOTHING * 10] * 7], "#000000")
    file.add("Niche", torch, Transform=at(0, 0.25, -0.005), Text2d=text_2d([niche]))
    file.add("Holder", torch, Transform=at(0, 0.4), Text2d=text_2d(read("torch")))
    file.add("Flame", torch, Transform=at(0, 1.4, 0.05), **spray("torch", "Bottom"))
    file.add("Light", torch, Transform=at(0, -0.3), Light2d=lamp("#ff9a45", 1.7, 7.0))
    file.save("prefabs/torch.prefab.ron")

    file = File()
    brazier = file.add(
        "Brazier", **STILL, Text2d=text_2d(read("brazier")), Collider=solid(1.0, 0.7, 0.35), Scripts=script("brazier")
    )
    file.add("Flame", brazier, Transform=at(0, 1.5, 0.05), **spray("bowl", "Bottom", burning=False))
    file.add("Light", brazier, Transform=at(0, 0.8), Light2d=lamp("#ffa04c", 0, 8.0, soft=0.5))
    file.save("prefabs/brazier.prefab.ron")


def rest():
    file = File()
    door = file.add("Door", Text2d=text_2d(read("door")), Scripts=script("door"))
    file.add("Glow", door, Transform=at(0, -0.4), Light2d=lamp(OPEN, 0, 6.5, shadows=0.7, soft=0.6))
    word = text_2d([drawn(["_"], "#ffffff")], unlit=True, backing=False)
    file.add("Word", door, Transform=at(0, 2.4, 0.05), Text2d=word)
    file.save("prefabs/door.prefab.ron")

    shadow = lambda width, height: f"(size: Some({vector(width, height)}), offset: {vector(0, height * 0.6)})"
    one("crate", "Crate", **STILL, Text2d=text_2d(read("crate")), Collider=solid(1, 1, 0.5), Shadow2d=shadow(0.95, 0.7))
    one("drum", "Drum", **STILL, Text2d=text_2d(read("drum")), Collider=solid(0.9, 0.7, 0.35), Shadow2d=shadow(0.8, 0.5))
    one("ruin", "Ruin", **STILL, Text2d=text_2d(read("ruin")), Collider=solid(1.2, 0.7, 0.35), Shadow2d=shadow(1.0, 0.5))


def build():
    for part in (hero, enemies, treasure, fires, rest, bursts):
        part()
