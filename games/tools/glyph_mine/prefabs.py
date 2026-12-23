"""The things in the mine: their letters, colliders, lights and scripts."""

import glob
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

from art import drawn, read, text_2d
from ron import GAME, File, linear, number, script, text, vector

FIRE, EMBER, SHADE, WOOD, STONE = "#ffc65a", "#ff5a1c", "#9a6bff", "#d49a5a", "#a8a396"
OPEN, HURT = "#5dffb0", "#ff3a4a"
#: A space that hides what is behind it, unlike the usual one.
NOTHING = "\u00a0"

# ------------------------------------------------------------- flying letters

#: What fire and splinters are made of.
FLYING = "*+x^~%&#@$=o0:;!?/\\<>{}[]AWXMKZ"
FLYING_COLUMNS, FLYING_CELL = 8, 64


def hack():
    """The engine's monospace font, from the crate that brings it."""
    pattern = "registry/src/*/epaint_default_fonts-*/fonts/Hack-Regular.ttf"
    return glob.glob(str(Path.home() / ".cargo" / pattern))[0]


def flying_letters():
    rows = len(FLYING) // FLYING_COLUMNS
    image = Image.new("RGBA", (FLYING_COLUMNS * FLYING_CELL, rows * FLYING_CELL), (255, 255, 255, 0))
    mask = Image.new("L", image.size)
    draw, font = ImageDraw.Draw(mask), ImageFont.truetype(hack(), 56)
    for index, letter in enumerate(FLYING):
        x, y = index % FLYING_COLUMNS + 0.5, index // FLYING_COLUMNS + 0.5
        draw.text((x * FLYING_CELL, y * FLYING_CELL), letter, font=font, fill=255, anchor="mm")
    image.putalpha(mask)
    (GAME / "images").mkdir(exist_ok=True)
    image.save(GAME / "images" / "letters.png", optimize=True)


def letters_fly(**settings):
    """The component for particles that are letters."""
    book = f"Some((columns: {FLYING_COLUMNS}, rows: {len(FLYING) // FLYING_COLUMNS}, play: RandomFrame))"
    settings = {"flat": "true", "flipbook": book, **settings}
    pairs = ", ".join(f"{key}: {value}" for key, value in settings.items())
    return f'(image: Some("images/letters.png"), settings: ({pairs}))'


def span(low, high):
    return f"(min: {number(low)}, max: {number(high)})"


def fading(*colors):
    """Colors over the life of a particle, which ends invisible."""
    steps = [f"({number(at / len(colors))}, {linear(color)})" for at, color in enumerate(colors)]
    return f"[{', '.join(steps)}, (1, {linear(colors[-1], 0)})]"


def fire(rate, width, high, autoplay=True):
    return letters_fly(
        rate=rate, prewarm=1 if autoplay else 0, autoplay=str(autoplay).lower(), max_particles=60,
        shape=f"Box(size: {vector(width, 0.05, 0)})", lifetime=span(0.35, 0.8), speed=span(high * 0.7, high * 1.5),
        size=span(0.3, 0.5), size_curve="[(0, 1), (1, 0.4)]", color=fading("#fff0b0", FIRE, EMBER, "#8a1a08"),
        turbulence=1.2, turbulence_size=0.6, blend="Additive",
    )


def burst(name, count, colors, speed=4.5, size=(0.2, 0.36), life=(0.35, 0.9), gravity=0):
    file = File()
    file.add(
        "Burst",
        ParticleEmitter=letters_fly(
            rate=0, bursts=f"[(time: 0, count: {count})]", duration=0.2, looping="false", despawn_when_finished="true",
            shape="Circle(radius: 0.15)", lifetime=span(*life), speed=span(speed * 0.25, speed), drag=3,
            gravity=vector(0, -gravity, 0), size=span(*size), size_curve="[(0, 1), (1, 0.3)]", spin=span(-3, 3),
            color="[(0, (1, 1, 1, 1)), (0.6, (1, 1, 1, 0.9)), (1, (1, 1, 1, 0))]",
            tints=f"[{', '.join(linear(color) for color in colors)}]",
        ),
    )
    file.save(f"prefabs/{name}.prefab.ron")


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
    one("letter", "Letter", Text2d=text_2d([drawn(["A"], "#ffffff")], unlit=True, backing=False), Scripts=script("letter"))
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
    file.add("Flame", torch, Transform=at(0, 1.45, 0.05), ParticleEmitter=fire(17, 0.3, 1.1))
    file.add("Light", torch, Transform=at(0, -0.3), Light2d=lamp("#ff9a45", 1.7, 7.0))
    file.save("prefabs/torch.prefab.ron")

    file = File()
    brazier = file.add(
        "Brazier", **STILL, Text2d=text_2d(read("brazier")), Collider=solid(1.0, 0.7, 0.35), Scripts=script("brazier")
    )
    file.add("Flame", brazier, Transform=at(0, 1.55, 0.05), ParticleEmitter=fire(30, 0.8, 1.5, autoplay=False))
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


def bursts():
    burst("burst_gem", 26, ["#ffffff", "#ffe9a8", "#8ff5ff", "#ffb0d8"])
    burst("burst_hurt", 22, [HURT, "#ff8a5a", "#ffd0c0"], speed=5.5)
    burst("burst_shade", 34, [SHADE, "#c9b0ff", "#5a35c8"], speed=3.5, life=(0.6, 1.3), gravity=-1.5)
    burst("burst_wood", 26, [WOOD, "#a86a34", "#f0c890"], speed=6, gravity=3)
    burst("burst_dust", 14, [STONE, "#6d695f"], speed=3, size=(0.14, 0.24))
    burst("burst_fire", 40, ["#fff0b0", FIRE, EMBER], speed=5, gravity=-3)


def build():
    flying_letters()
    for part in (hero, enemies, treasure, fires, rest, bursts):
        part()
