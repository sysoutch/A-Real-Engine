"""Writes our own entries of the asset library, all of them made of numbers.

    python games/tools/library/build.py <folder of A-Real-Engine-Assets>

Then `cargo run -p real_editor -- --library <folder>` checks them, takes their
pictures and writes the list. Entries by others lie in the same folder and are
left as they are."""
import json
import shutil
import sys
from pathlib import Path

HERE = Path(__file__).parent
GAMES = HERE.parents[1]
REPOSITORY = HERE.parents[2]
AUTHOR = "A Real Engine"
ENGINE = "0.5.0"
SOUNDS = GAMES / "glyph_mine/sounds"

FLAME = (
    '(settings: (rate: 46, prewarm: 1.5, max_particles: 120, autoplay: %s, shape: Cone(angle: 0.12, radius: 0.2), '
    "lifetime: (min: 0.45, max: 1.05), speed: (min: 0.7, max: 1.5), gravity: (0, 1.5, 0), drag: 0.8, turbulence: 0.9, "
    "turbulence_size: 0.8, size: (min: 0.65, max: 1.2), size_curve: [(0, 0.55), (0.25, 1), (1, 0.45)], "
    "color: [(0, (1, 0.57, 0.107, 0)), (0.12, (1, 0.448, 0.055, 0.6)), (0.45, (1, 0.147, 0.009, 0.5)), "
    "(0.8, (0.692, 0.022, 0.002, 0.22)), (1, (0.214, 0.004, 0.002, 0))], brightness: (min: 0.65, max: 1), "
    "rotation: (min: -0.28, max: 0.28), spin: (min: -0.5, max: 0.5), mirror: true, picture: Flame, blend: Additive, soft: 0.25))"
)
EMBERS = (
    "(settings: (rate: 12, prewarm: 3, max_particles: 70, shape: Cone(angle: 0.35, radius: 0.2), "
    "lifetime: (min: 1.2, max: 2.6), speed: (min: 0.6, max: 1.6), gravity: (0, 0.9, 0), drag: 0.9, turbulence: 2.4, "
    "turbulence_size: 0.9, size: (min: 0.02, max: 0.045), size_curve: [(0, 1), (0.7, 0.7), (1, 0)], "
    "color: [(0, (1, 0.7, 0.21, 1)), (0.4, (1, 0.21, 0.013, 1)), (1, (0.6, 0.013, 0.002, 0.6))], blend: Additive))"
)
SMOKE = (
    "(settings: (rate: %s, prewarm: 5, max_particles: 160, shape: Cone(angle: 0.2, radius: 0.15), "
    "lifetime: (min: 2.8, max: 5), speed: (min: 0.8, max: 1.4), drag: 0.8, wind: (0.2, 0.75, 0), turbulence: 0.6, "
    "turbulence_size: 1.2, size: (min: 0.7, max: 1.2), size_curve: [(0, 0.35), (0.4, 1.1), (1, 2.1)], "
    "rotation: (min: 0, max: 6.28), spin: (min: -0.35, max: 0.35), picture: Cloud, "
    "color: [(0, (%s, 0)), (0.1, (%s, %s)), (0.5, (0.3, 0.3, 0.32, 0.3)), (1, (0.48, 0.48, 0.5, 0))], "
    "brightness: (min: 0.7, max: 1.1), soft: 0.6))"
)


def part(name, parent=0, at=None, turn=None, scale=None, prefab=None, **components):
    """An object. `turn` is a quaternion, `at` and `scale` are three numbers."""
    place = []
    if at:
        place.append(f"translation: ({', '.join(map(str, at))})")
    if turn:
        place.append(f"rotation: ({', '.join(map(str, turn))})")
    if scale:
        place.append(f"scale: ({', '.join(map(str, scale))})")
    if place:
        components = {"Transform": f"({', '.join(place)})", **components}
    return name, parent, prefab, components


def prefab(*parts):
    lines = ["(", "    version: 1,", "    entities: ["]
    for index, (name, parent, file, components) in enumerate(parts):
        lines += ["        (", f"            name: Some({json.dumps(name)}),"]
        if index:
            lines.append(f"            parent: Some({parent}),")
        if file:
            lines.append(f"            prefab: Some({json.dumps(file)}),")
        if components:
            lines.append("            components: {")
            lines += [f"                {json.dumps(key)}: {value}," for key, value in components.items()]
            lines.append("            },")
        lines.append("        ),")
    return "\n".join(lines + ["    ],", ")", ""])


def around_y(degrees):
    import math

    half = math.radians(degrees) / 2
    return (0, round(math.sin(half), 4), 0, round(math.cos(half), 4))


def around_x(degrees):
    _, sine, _, cosine = around_y(degrees)
    return (sine, 0, 0, cosine)


def around_z(degrees):
    _, sine, _, cosine = around_y(degrees)
    return (0, 0, sine, cosine)


def mesh(shape, material):
    return f"(mesh: {json.dumps(shape)}, material: {json.dumps(material)})"


def script(entry, name, values=""):
    more = f", values: {{{values}}}" if values else ""
    return f'[(file: "library/{entry}/{name}.lua"{more})]'


def sensor(size, offset=(0, 0, 0)):
    size, offset = (", ".join(map(str, one)) for one in (size, offset))
    return f"(shape: Box(size: ({size})), offset: ({offset}), sensor: true)"


def lit(color, metal=0.0, rough=0.6, glow=(0, 0, 0)):
    r, g, b = color
    return f"(surface: Lit, color: ({r}, {g}, {b}, 1), emissive: ({', '.join(map(str, glow))}), params: ({metal}, {rough}, 0, 0))\n"


ENTRIES = {}


def entry(id, kind, name, about, tags, main, files, needs=()):
    """`files` holds texts, or paths of files to copy, by their names."""
    assert id not in ENTRIES, id
    ENTRIES[id] = (kind, name, about, tags, main, files, needs)


def simple(id, kind, name, about, tags, *parts):
    entry(id, kind, name, about, tags, f"{id}.prefab.ron", {f"{id}.prefab.ron": prefab(*parts)})


# ---------------------------------------------------------------- ready to play


def ready():
    def add(id, name, about, tags, parts, files=(), sounds=(), needs=()):
        all_files = {f"{id}.prefab.ron": prefab(*parts)}
        for file in files:
            all_files[f"{file}.lua"] = HERE / f"scripts/{file}.lua"
        all_files.update({f"{to}.wav": SOUNDS / f"{source}.wav" for to, source in sounds})
        entry(id, "Play", name, about, tags, f"{id}.prefab.ron", all_files, needs)

    add("locked-door", "Locked door",
        "A door that opens for the player. While a key from the library is in the scene, it stays shut until someone takes the key.",
        ["door", "key", "gate", "dungeon", "puzzle"],
        [part("Locked door", Prop="(kind: Door, open: 0)"),
         part("Area", Collider=sensor((3, 2.4, 3.6), (0, 1.2, 0)), Scripts=script("locked-door", "door"))],
        ["door"], [("open", "door"), ("locked", "wood")], ["key"])
    brass = '"library/key/brass.material.ron"'
    brass = json.loads(brass)
    entry("key", "Play", "Key", "Floats and turns until the player takes it. A locked door from the library then opens.",
          ["key", "door", "pickup", "puzzle"], "key.prefab.ron", {
              "key.prefab.ron": prefab(
                  part("Key", Collider=sensor((0.9, 1.4, 0.9), (0, 0.8, 0)), Scripts=script("key", "key")),
                  part("Ring", at=(0, 1.2, 0), scale=(0.3, 0.3, 0.42), MeshRenderer=mesh("ring", brass)),
                  part("Collar", at=(0, 1.04, 0), scale=(0.1, 0.05, 0.1), MeshRenderer=mesh("cylinder", brass)),
                  part("Stem", at=(0, 0.85, 0), scale=(0.055, 0.42, 0.055), MeshRenderer=mesh("cylinder", brass)),
                  part("Bit", at=(0.075, 0.7, 0), scale=(0.13, 0.05, 0.035), MeshRenderer=mesh("cube", brass)),
                  part("Second bit", at=(0.06, 0.79, 0), scale=(0.1, 0.045, 0.035), MeshRenderer=mesh("cube", brass)),
              ),
              "brass.material.ron": lit((0.86, 0.52, 0.12), 1, 0.28),
              "key.lua": HERE / "scripts/key.lua",
              "taken.wav": SOUNDS / "light.wav",
          })
    add("coin", "Coin", "Turns until the player takes it, and counts. A text of the interface named Coins shows how many.",
        ["coin", "gold", "pickup", "money", "points"],
        [part("Coin", Collider=sensor((0.9, 1.2, 0.9), (0, 0.8, 0)), Scripts=script("coin", "coin")),
         part("Gold", at=(0, 0.8, 0), Prop="(kind: Coin, solid: false)")], ["coin"])
    add("moving-platform", "Moving platform",
        "Goes back and forth between two places and takes along who stands on it. Set the way, the seconds and the pause.",
        ["platform", "lift", "elevator", "platformer"],
        [part("Moving platform", Prop="(kind: Block, size: (2.6, 0.4, 2.6), body: Wood, top: Planks, moss: 0)",
              RigidBody="(kind: Kinematic)", Scripts=script("moving-platform", "platform"))], ["platform"])
    add("lift", "Lift", "A stone slab that carries the player up and down again. Set how high it goes in `way`.",
        ["platform", "lift", "elevator"],
        [part("Lift", Prop="(kind: Block, size: (2.4, 0.5, 2.4), body: Stone, top: Slabs, moss: 0.2)",
              RigidBody="(kind: Kinematic)", Scripts=script("moving-platform", "platform", '"way": Vector((0, 5, 0))'))],
        needs=["moving-platform"])
    add("crumbling-stone", "Crumbling stone", "Shakes when someone steps on it, falls, and is back after a while.",
        ["platform", "trap", "platformer", "stone"],
        [part("Crumbling stone", Prop="(kind: Block, size: (1.8, 0.45, 1.8), body: Stone, top: Bare, wear: 0.9, seed: 6)",
              RigidBody="(kind: Kinematic)"),
         part("Step", Collider=sensor((1.5, 0.6, 1.5), (0, 0.5, 0)), Scripts=script("crumbling-stone", "crumble"))],
        ["crumble"], [("crumble", "crash")])
    add("spike-trap", "Spike trap",
        "Spikes come out of the ground and go back in. Who touches them is thrown back, and its scripts get `hurt`.",
        ["trap", "spikes", "danger", "dungeon"],
        [part("Spike trap", Prop="(kind: Spikes, solid: false)", Collider=sensor((1.3, 0.9, 1.3), (0, 0.45, 0)),
              Scripts=script("spike-trap", "spikes"))],
        ["spikes"], [("spikes", "spikes")])
    add("treasure-chest", "Treasure chest",
        "Opens once when the player comes near, and coins come out. Any other prefab can be in it.",
        ["chest", "treasure", "gold", "loot", "box"],
        [part("Treasure chest", Prop="(kind: Chest, filled: true, open: 0.55)"),
         part("Area", Collider=sensor((3, 2, 3), (0, 1, 0)), Scripts=script("treasure-chest", "chest"))],
        ["chest"], [("open", "chest")], ["coin"])
    add("checkpoint", "Checkpoint",
        "A fire bowl that lights up when the player comes near. Who falls off the world comes back to the last one.",
        ["checkpoint", "save", "fire", "respawn"],
        [part("Checkpoint", Prop="(kind: Brazier)", Scripts=script("checkpoint", "checkpoint")),
         part("Flame", at=(0, 1.05, 0), scale=(0.7, 0.7, 0.7), ParticleEmitter=FLAME % "false"),
         part("Glow", at=(0, 1.9, 0), PointLight="(color: (1, 0.5, 0.18), intensity: 0, range: 9)")],
        ["checkpoint"], [("lit", "light")])
    entry("spring", "Play", "Spring cushion", "Throws whoever steps on it high into the air. Set the speed.",
          ["spring", "jump", "bounce", "trampoline", "platformer"], "spring.prefab.ron", {
              "spring.prefab.ron": prefab(
                  part("Spring cushion", Collider=sensor((1.2, 0.5, 1.2), (0, 0.4, 0)), Scripts=script("spring", "spring")),
                  part("Foot", at=(0, 0.08, 0), scale=(1.3, 0.16, 1.3),
                       MeshRenderer=mesh("cylinder", "library/spring/iron.material.ron")),
                  part("Cushion", at=(0, 0.3, 0)),
                  *[part("Coil", 2, at=(0, -0.1 + 0.07 * step, 0), turn=around_x(90), scale=(0.85, 0.85, 0.85),
                         MeshRenderer=mesh("ring", "library/spring/iron.material.ron")) for step in range(3)],
                  part("Pad", 2, at=(0, 0.12, 0), scale=(1.15, 0.14, 1.15),
                       MeshRenderer=mesh("cylinder", "library/spring/pad.material.ron")),
                  part("Dot", 2, at=(0, 0.195, 0), scale=(0.5, 0.02, 0.5),
                       MeshRenderer=mesh("cylinder", "library/spring/dot.material.ron")),
              ),
              "iron.material.ron": lit((0.2, 0.22, 0.26), 0.9, 0.4),
              "pad.material.ron": lit((0.78, 0.06, 0.05), 0, 0.45),
              "dot.material.ron": lit((0.95, 0.62, 0.08), 0, 0.45),
              "spring.lua": HERE / "scripts/spring.lua",
          })
    entry("portal", "Play", "Portal", "Brings the player to another object, such as a second portal, or into another scene.",
          ["portal", "teleport", "magic", "door", "gate"], "portal.prefab.ron", {
              "portal.prefab.ron": prefab(
                  part("Portal", Collider=sensor((1.6, 2.2, 0.6), (0, 1.2, 0)), Scripts=script("portal", "portal")),
                  part("Frame", at=(0, 1.35, 0), scale=(2.3, 2.3, 2.6),
                       MeshRenderer=mesh("ring", "library/portal/stone.material.ron")),
                  part("Swirl", at=(0, 1.35, 0)),
                  part("Light", 2, turn=around_x(90), scale=(2.2, 0.04, 2.2),
                       MeshRenderer=mesh("cylinder", "library/portal/light.material.ron")),
                  part("Glow", at=(0, 1.35, -0.6), PointLight="(color: (0.35, 0.6, 1), intensity: 9, range: 6)"),
                  part("Step", at=(0, 0.06, 0), scale=(2.2, 0.12, 1.1),
                       MeshRenderer=mesh("cube", "library/portal/stone.material.ron")),
              ),
              "stone.material.ron": lit((0.16, 0.17, 0.22), 0.1, 0.7),
              "light.material.ron": '(surface: Lit, color: (0, 0, 0, 1), params: (0, 0.5, 0, 0), '
                                    'shader: Some("library/portal/swirl.wgsl"), transparency: Blend, double_sided: true)\n',
              "swirl.wgsl": HERE / "shaders/swirl.wgsl",
              "portal.lua": HERE / "scripts/portal.lua",
              "through.wav": SOUNDS / "win.wav",
          })


# ---------------------------------------------------------------- systems

GLASS = "(0.02, 0.03, 0.05, 0.55)"
# The ways of the gun, as in scripts/melt_gun.lua: icon and color.
WAYS = [("fire", (0.4, 0.7, 1, 1)), ("line-segment", (1, 0.28, 0.22, 1)), ("atom", (0.62, 0.45, 1, 1)), ("bomb", (1, 0.6, 0.2, 1))]


def melt_gun():
    def rock(name, at, turn, size):
        return part(name, at=at, turn=around_y(turn), scale=size, MeshRenderer=mesh("rock", "rock"), MeshCollider="()", Meltable="()")

    screen = [part("Melt Gun screen", UiElement="(fill: (1, 1))"),
              part("Crosshair", 0, UiElement="(anchor: Center)", UiIcon='(name: "plus", size: 22, outline: 2)'),
              part("Way", 0, UiElement="(anchor: Bottom, position: (0, -84))", UiText='(text: "Heat beam", size: 20, outline: 2)'),
              part("Ways", 0, UiElement="(anchor: Bottom, position: (0, -16))", UiList="(direction: Right, gap: 8)")]
    for index, (icon, color) in enumerate(WAYS):
        color = f"({', '.join(map(str, color))})"
        screen.append(part(f"Way {index + 1}", 3, UiElement="(size: (60, 60))",
                           UiPanel=f"(color: {GLASS}, corner: 16, border: 2, border_color: {color})",
                           UiIcon=f'(name: "{icon}", filled: true, size: 28, color: {color})', UiButton="(keyboard: false)"))
        screen.append(part("Key", len(screen) - 1, UiElement="(anchor: TopLeft, position: (7, 3))",
                           UiText=f'(text: "{index + 1}", size: 13, color: (0.75, 0.8, 0.88, 1))'))
    touch = len(screen)
    screen += [part("Touch", 0, UiElement="(fill: (1, 1), visible: false)"),
               part("Melt fire", touch, UiElement="(anchor: Right, position: (-28, 0), size: (112, 112))",
                    UiPanel=f"(color: {GLASS}, corner: 56)", UiIcon='(name: "fire", filled: true, size: 50)', UiButton="(keyboard: false)")]
    entry("melt-gun", "Systems", "Melt Gun",
          "Rock glows, runs down and gets holes to walk through. Take the gun from its stand: heat beam, laser, plasma or thermite. "
          "Works in both camera views, with mouse, gamepad and fingers.",
          ["gun", "weapon", "melt", "laser", "plasma", "destruction", "shooter", "rock"], "melt-gun.prefab.ron", {
              "melt-gun.prefab.ron": prefab(
                  part("Melt Gun", Collider=sensor((1.9, 2.4, 1.9), (0, 1.2, 0)), Scripts=script("melt-gun", "stand")),
                  part("Stand", Prop="(kind: Block, size: (0.8, 0.85, 0.8), body: Stone, top: Slabs, moss: 0.2)"),
                  part("Shown gun", at=(0, 1.35, 0), turn=around_y(-60), scale=(3.2, 3.2, 3.2), MeshRenderer=mesh("heat beam", "heat beam")),
                  part("Glow", at=(0, 1.7, -0.4), PointLight="(color: (0.4, 0.7, 1), intensity: 5, range: 4)"),
                  rock("Large rock", (-1.35, -0.08, 1.3), 20, (2.0, 2.1, 1.9)),
                  rock("Rock", (1.35, -0.06, 0.9), 130, (1.3, 1.25, 1.3))),
              "gun.prefab.ron": prefab(
                  part("Melt Gun in hand", MeshRenderer=mesh("heat beam", "heat beam"), MeltWeapon="()", Scripts=script("melt-gun", "gun"))),
              "screen.prefab.ron": prefab(*screen),
              "stand.lua": HERE / "scripts/melt_stand.lua",
              "gun.lua": HERE / "scripts/melt_gun.lua",
              "taken.wav": SOUNDS / "light.wav",
          })


# ---------------------------------------------------------------- things


def things():
    def thing(id, name, about, tags, look, extra=()):
        simple(id, "Things", name, about, tags, part(name, Prop=look), *extra)

    flame = [part("Flame", at=(0, 0.88, 0), scale=(0.35, 0.35, 0.35), ParticleEmitter=FLAME % "true"),
             part("Glow", at=(0, 1.2, -0.3), PointLight="(color: (1, 0.5, 0.18), intensity: 6, range: 8)")]
    thing("crate", "Crate", "A wooden crate with metal corners.", ["box", "wood", "cargo"], "(kind: Crate)")
    thing("old-crate", "Old crate", "Worn boards, rust and a few holes.", ["box", "wood", "ruin", "broken"],
          "(kind: Crate, seed: 7, wear: 0.95, broken: 0.5, moss: 0.3)")
    thing("open-crate", "Open crate", "A crate whose lid stands open.", ["box", "wood"], "(kind: Crate, seed: 3, open: 0.8)")
    thing("barrel", "Barrel", "Wood with iron hoops.", ["wood", "cask", "tavern"], "(kind: Barrel)")
    thing("water-barrel", "Water barrel", "An open barrel, full of water.", ["wood", "farm", "cask"],
          "(kind: Barrel, seed: 5, open: 1, filled: true, moss: 0.4)")
    thing("metal-drum", "Metal drum", "Painted metal with ribs and some rust.", ["oil", "factory", "barrel"], "(kind: Drum)")
    thing("chest", "Chest", "A chest with a round lid, without a script. To open it, set `open`.",
          ["treasure", "box", "loot"], "(kind: Chest)")
    thing("gold-chest", "Chest full of gold", "Open, and full to the edge.", ["treasure", "gold", "loot"],
          "(kind: Chest, seed: 2, open: 1, filled: true)")
    thing("torch", "Torch", "Burns and lights up what is around.", ["fire", "light", "dungeon"], "(kind: Torch)", flame)
    thing("door", "Door", "A wooden door in an arch of stones. To open it, set `open`.", ["gate", "house", "dungeon"],
          "(kind: Door)")
    thing("window", "Window with flowers", "Shutters, a small roof and flowers.", ["house", "village"],
          "(kind: Window, filled: true, open: 1)")
    thing("jetty", "Jetty", "A walk of boards on posts, for the edge of a lake.", ["water", "bridge", "harbor", "wood"], "(kind: Jetty)")
    thing("raft", "Raft", "Logs tied together, to float on water.", ["boat", "water", "wood"], "(kind: Raft)")
    thing("ruin", "Ruin", "A broken pillar with moss and fallen stones.", ["temple", "pillar", "stone", "old"], "(kind: Ruin, moss: 0.6)")
    thing("domino", "Domino", "Put many in a row and push the first one.", ["toy", "game", "physics"], "(kind: Domino)")
    thing("grass-platform", "Grass platform", "Bricks with thick grass and flowers.", ["platform", "ground", "platformer"],
          "(kind: Block, size: (4, 1, 3), litter: Flowers)")
    thing("snow-platform", "Snow platform", "Stone below deep snow, with icicles.", ["platform", "winter", "platformer"],
          "(kind: Block, size: (4, 1, 3), body: Stone, top: Snow, litter: Icicles, tufts: 0.8)")
    thing("lava-platform", "Lava platform", "Bricks that lava runs over.", ["platform", "danger", "volcano"],
          "(kind: Block, size: (4, 1, 3), top: Lava, moss: 0)")
    wood = "library/signpost/wood.material.ron"
    entry("signpost", "Things", "Signpost", "Two boards that show the way, on a post.", ["sign", "way", "village", "wood"],
          "signpost.prefab.ron", {
              "signpost.prefab.ron": prefab(
                  part("Signpost", Collider="(shape: Capsule(radius: 0.12, height: 1.9), offset: (0, 0.95, 0))"),
                  part("Post", at=(0, 0.95, 0), scale=(0.13, 1.9, 0.13), MeshRenderer=mesh("cube", wood)),
                  part("Upper board", at=(0.22, 1.6, -0.09), turn=around_z(4), scale=(1.05, 0.24, 0.05), MeshRenderer=mesh("cube", wood)),
                  part("Upper tip", at=(0.745, 1.637, -0.09), turn=around_z(49), scale=(0.17, 0.17, 0.048), MeshRenderer=mesh("cube", wood)),
                  part("Lower board", at=(-0.2, 1.25, -0.09), turn=around_z(3), scale=(0.95, 0.24, 0.05), MeshRenderer=mesh("cube", wood)),
                  part("Lower tip", at=(-0.675, 1.225, -0.09), turn=around_z(48), scale=(0.17, 0.17, 0.048), MeshRenderer=mesh("cube", wood)),
                  part("Stone", at=(0.12, 0.02, -0.1), Prop="(kind: Rock, seed: 3, size: (0.35, 0.22, 0.3), solid: false)"),
                  part("Other stone", at=(-0.14, 0.0, 0.05), Prop="(kind: Rock, seed: 8, size: (0.28, 0.2, 0.3), solid: false)"),
              ),
              "wood.material.ron": '(surface: Lit, color: (1, 1, 1, 1), params: (0, 0.7, 0, 0), shader: Some("library/signpost/wood.wgsl"))\n',
              "wood.wgsl": HERE / "shaders/wood.wgsl",
          })
    logs = [part("Log", at=(0.22 * x, 0.13, 0.22 * z), turn=turn, scale=(0.13, 0.85, 0.13),
                 MeshRenderer=mesh("cylinder", "library/campfire/bark.material.ron"))
            for x, z, turn in ((0, 1, around_x(66)), (0, -1, around_x(-66)), (1, 0, around_z(66)), (-1, 0, around_z(-66)))]
    import math
    stones = [part("Stone", at=(round(0.72 * math.cos(a), 3), -0.02, round(0.72 * math.sin(a), 3)),
                   Prop=f"(kind: Rock, seed: {seed + 2}, size: (0.34, 0.24, 0.3), solid: false)")
              for seed, a in enumerate(math.tau * i / 9 for i in range(9))]
    entry("campfire", "Things", "Campfire", "Logs in a ring of stones, with flames, sparks and a light that flickers.",
          ["fire", "camp", "light", "night"], "campfire.prefab.ron", {
              "campfire.prefab.ron": prefab(
                  part("Campfire"), *stones, *logs,
                  part("Flame", at=(0, 0.25, 0), scale=(0.85, 0.85, 0.85), ParticleEmitter=FLAME % "true"),
                  part("Sparks", at=(0, 0.5, 0), ParticleEmitter=EMBERS),
                  part("Glow", at=(0, 1.1, 0), PointLight="(color: (1, 0.5, 0.18), intensity: 18, range: 11)",
                       Scripts=script("campfire", "flicker"))),
              "bark.material.ron": lit((0.09, 0.045, 0.02), 0, 0.95),
              "flicker.lua": HERE / "scripts/flicker.lua",
          })
    simple("supplies", "Things", "Pile of supplies", "Crates and barrels, as they stand in a harbor.",
           ["harbor", "camp", "cargo", "crate", "barrel"],
           part("Pile of supplies"),
           part("Crate", at=(-0.55, 0, 0), turn=around_y(8), Prop="(kind: Crate)"),
           part("Second crate", at=(0.6, 0, -0.1), turn=around_y(-12), Prop="(kind: Crate, seed: 4, wear: 0.7)"),
           part("Upper crate", at=(-0.35, 1.0, -0.05), turn=around_y(27), scale=(0.8, 0.8, 0.8), Prop="(kind: Crate, seed: 9)"),
           part("Barrel", at=(0.15, 0, -1.0), turn=around_y(40), Prop="(kind: Barrel, seed: 3)"),
           part("Second barrel", at=(1.15, 0, -0.95), Prop="(kind: Barrel, seed: 6, wear: 0.8)"))


# ---------------------------------------------------------------- nature


def nature():
    def plant(id, name, about, tags, look):
        simple(id, "Nature", name, about, ["plant", *tags], part(name, Plant=look))

    plant("fir", "Fir", "Sways in the wind.", ["tree", "forest", "conifer"], "(kind: Fir)")
    plant("snowy-fir", "Snowy fir", "Snow lies on its boughs.", ["tree", "winter", "christmas"], "(kind: Fir, seed: 2, snow: 0.75)")
    plant("tree", "Tree", "A round crown of leaves.", ["tree", "forest", "summer"], "(kind: Leafy)")
    plant("autumn-tree", "Autumn tree", "Orange leaves.", ["tree", "forest", "fall"],
          "(kind: Leafy, seed: 4, leaf_color: (0.85, 0.27, 0.02))")
    plant("golden-tree", "Golden tree", "Yellow leaves on a light trunk, like a birch in October.", ["tree", "fall", "birch"],
          "(kind: Leafy, seed: 9, leaf_color: (0.9, 0.56, 0.05), wood_color: (0.6, 0.56, 0.5), width: 2.6)")
    plant("cherry-tree", "Blossoming tree", "Pink, and full of flowers.", ["tree", "spring", "cherry"],
          "(kind: Leafy, seed: 2, leaf_color: (0.86, 0.36, 0.46), blossoms: 0.6)")
    plant("bush", "Bush", "Leaves from the ground up.", ["garden", "hedge"], "(kind: Bush)")
    plant("flower-bush", "Flowering bush", "White flowers between dark leaves.", ["garden", "hedge", "rose"],
          "(kind: Bush, seed: 5, blossoms: 0.8, blossom_color: (0.95, 0.9, 0.85))")
    simple("bare-tree", "Nature", "Bare tree", "An old trunk without a leaf.", ["tree", "dead", "swamp", "spooky"],
           part("Bare tree", Prop="(kind: Trunk)"))
    simple("rock", "Nature", "Rock", "Stands in the way, or lies in the grass.", ["stone", "boulder"], part("Rock", Prop="(kind: Rock)"))
    simple("mossy-rock", "Nature", "Mossy rock", "Moss on top, for woods and streams.", ["stone", "boulder", "forest"],
           part("Mossy rock", Prop="(kind: Rock, seed: 4, top: Moss, moss: 0.9, size: (2, 1.2, 1.7))"))
    simple("rocks", "Nature", "Group of rocks", "Large and small ones, ready to fill a corner.", ["stone", "boulder"],
           part("Group of rocks"),
           part("Large rock", Prop="(kind: Rock, seed: 2, size: (2.2, 1.7, 1.9))"),
           part("Rock", at=(1.6, 0, -0.5), turn=around_y(50), Prop="(kind: Rock, seed: 5, size: (1.2, 0.8, 1.1))"),
           part("Small rock", at=(-1.3, 0, -0.9), turn=around_y(130), Prop="(kind: Rock, seed: 7, size: (0.8, 0.5, 0.7))"),
           part("Pebble", at=(0.7, 0, -1.4), Prop="(kind: Rock, seed: 9, size: (0.45, 0.3, 0.4))"))
    simple("ice-block", "Nature", "Ice block", "Clear ice with snow on top.", ["winter", "frozen"], part("Ice block", Prop="(kind: IceBlock)"))
    simple("grove", "Nature", "Small wood", "Firs, a tree, bushes and rocks that belong together.", ["tree", "forest", "group", "plant"],
           part("Small wood"),
           part("Fir", at=(-1.6, 0, 1.2), Plant="(kind: Fir, seed: 3)"),
           part("Small fir", at=(-3, 0, -0.7), Plant="(kind: Fir, seed: 6, height: 3.2, width: 1.9)"),
           part("Tree", at=(1.9, 0, 0.7), Plant="(kind: Leafy, seed: 3)"),
           part("Bush", at=(0.2, 0, -1.4), Plant="(kind: Bush, seed: 2)"),
           part("Rock", at=(1.7, 0, -1.6), Prop="(kind: Rock, seed: 4, size: (1.1, 0.7, 0.9), top: Moss)"))


# ---------------------------------------------------------------- figures and vehicles

FIGURES = [
    ("explorer", "Explorer", "Goggles, a vest and a satchel.", ["hero", "adventure"],
     "(hair_color: (0.42, 0.115, 0.020), hat: Goggles, shirt: (0.66, 0.58, 0.44), vest: true, vest_color: (0.170, 0.035, 0.150), scarf: true, "
     "trousers: (0.030, 0.130, 0.135), shoes: (0.110, 0.055, 0.035), boots: true, bag: Satchel, bag_color: (0.330, 0.150, 0.055), "
     "eyes: (0.045, 0.250, 0.085), freckles: true)"),
    ("hiker", "Hiker", "Boots and a backpack.", ["hero", "mountain"],
     "(hair: Short, hat: None, shirt: (0.06, 0.26, 0.07), sleeves: true, bag: Backpack, bag_color: (0.33, 0.15, 0.055), boots: true, seed: 2)"),
    ("farmer", "Farmer", "A straw hat against the sun.", ["village", "field"],
     "(hair: Tail, hat: Straw, hat_color: (0.80, 0.56, 0.20), color: (0.24, 0.10, 0.055), hair_color: (0.012, 0.009, 0.010), "
     "shirt: (0.80, 0.70, 0.50), sleeves: true, vest: true, bag: Satchel, width: 0.95)"),
    ("wizard", "Wizard", "Long hair and a pointed hat.", ["magic", "fantasy"],
     "(hair: Long, hat: Pointed, hat_color: (0.24, 0.05, 0.30), color: (0.88, 0.58, 0.44), hair_color: (0.80, 0.70, 0.50), "
     "shirt: (0.24, 0.05, 0.30), sleeves: true)"),
    ("smith", "Smith", "Strong arms and a red shirt.", ["village", "strong"],
     "(hair: None, hat: None, color: (0.24, 0.10, 0.055), shirt: (0.60, 0.05, 0.04), sleeves: false, width: 1.35)"),
    ("child", "Child", "Curly hair and a scarf.", ["village", "kid"],
     "(height: 1.2, head: 1.25, hair: Curly, hat: None, color: (0.88, 0.58, 0.44), hair_color: (0.72, 0.42, 0.10), "
     "shirt: (0.86, 0.52, 0.035), sleeves: false, scarf: true, scarf_color: (0.05, 0.22, 0.45), freckles: true)"),
    ("courier", "Courier", "A cap, a blue jacket and a full bag.", ["city", "post"],
     "(hair: Short, hat: Cap, hat_color: (0.03, 0.12, 0.42), shirt: (0.03, 0.12, 0.42), sleeves: true, bag: Satchel, "
     "bag_color: (0.62, 0.42, 0.08), trousers: (0.05, 0.05, 0.07), seed: 5)"),
]
HORSE = ("(kind: Horse, height: 2.3, color: (0.34, 0.13, 0.045), accent: (0.84, 0.80, 0.72), hair_color: (0.04, 0.02, 0.014), "
         "vest: %s, vest_color: (0.26, 0.095, 0.035), scarf_color: (0.085, 0.13, 0.36))")


def figures():
    moves = "Knows how to walk, run, jump, wave, swim and climb."
    for id, name, about, tags, look in FIGURES:
        simple(id, "Figures", name, f"{about} {moves}", ["person", "people", "animated", *tags],
               part(name, Figure=look, AnimationPlayer='(model: "Person", clip: "Idle")'))
    simple("crab", "Figures", "Crab", "Walks and snaps with its claws.", ["animal", "beach", "enemy", "animated"],
           part("Crab", Figure="(kind: Crab)", AnimationPlayer='(model: "Crab", clip: "Idle")'))
    simple("horse", "Figures", "Horse", "Walks, trots, gallops, jumps and grazes.", ["animal", "farm", "animated"],
           part("Horse", Figure=HORSE % "false", AnimationPlayer='(model: "Horse", clip: "Graze")'))
    states = (
        '(states: [(name: "Idle"), (name: "Move", clips: [(clip: "Walk", at: 1.3), (clip: "Trot", at: 4), (clip: "Gallop", at: 9)]), '
        '(name: "Jump", looping: false)], transitions: [(from: "", to: "Jump", when: [(value: "grounded", is: Below(0.5))], fade: 0.12), '
        '(from: "Jump", to: "Move", when: [(value: "grounded", is: Above(0.5))], fade: 0.15), '
        '(from: "Idle", to: "Move", when: [(value: "speed", is: Above(0.2))], fade: 0.25), '
        '(from: "Move", to: "Idle", when: [(value: "speed", is: Below(0.2))], fade: 0.3)])')
    simple("riding-horse", "Figures", "Horse to ride", "With saddle and reins. A script lets the player get on: `player:ride(horse)`.",
           ["animal", "ride", "mount", "animated"],
           part("Horse to ride", Figure=HORSE % "true", AnimationPlayer='(model: "Horse")', AnimationStates=states, Mount="()",
                CharacterController="()", Collider="(shape: Capsule(radius: 0.5, height: 1.9), offset: (0, 0.95, 0))"))
    simple("spiky-ball", "Figures", "Spiky ball", "Hides behind an iron mask. Good for chasing the player.", ["enemy", "monster"],
           part("Spiky ball", Figure="(kind: Chaser)"))


def vehicles():
    def add(id, name, about, tags, **looks):
        simple(id, "Vehicles", name, about, tags, part(name, **looks))

    car = ["car", "road"]
    add("go-kart", "Go-kart", "Open, with free wheels.", ["race", *car], Car="(kind: Kart)")
    add("small-car", "Small car", "A short car for the city.", ["city", *car], Car="(kind: Small)")
    add("sports-car", "Sports car", "Low, wide and fast.", ["race", *car], Car="(kind: Sports)")
    add("off-roader", "Off-roader", "High above the ground, with a spare wheel.", ["jeep", *car], Car="(kind: OffRoad)")
    add("pickup-truck", "Pickup", "An open bed for loads.", ["truck", "farm", *car], Car="(kind: Pickup)")
    add("van", "Van", "Room for everything.", ["truck", "city", *car], Car="(kind: Van)")
    plane = ["plane", "airplane", "sky"]
    add("airplane", "Airplane", "For the first lessons in the air.", plane, Airplane="(kind: Trainer)")
    add("stunt-plane", "Stunt plane", "Made for loops.", ["race", *plane], Airplane="(kind: Stunt)")
    add("biplane", "Biplane", "Two wings above each other.", ["old", *plane], Airplane="(kind: Biplane)")
    add("jet", "Jet", "Swept wings and an engine at the back.", ["fast", *plane], Airplane="(kind: Jet)")
    ship = ["ship", "boat", "sea", "sail"]
    add("pirate-ship", "Pirate ship", "Black sails and cannons.", ["pirate", *ship], Ship="()")
    add("sailing-ship", "Sailing ship", "Blue stripes and white sails.", ship,
        Ship="(pirate: false, seed: 4, accent: (0.03, 0.10, 0.30))")
    add("sloop", "Sloop", "A small boat with one mast.", ship,
        Ship="(pirate: false, seed: 2, length: 9.0, width: 3.0, masts: 1, cannons: 0, accent: (0.75, 0.75, 0.72))")


# ---------------------------------------------------------------- effects, materials, sounds


def effects():
    def add(id, name, about, tags, high, settings):
        simple(id, "Effects", name, about, ["particles", *tags], *([part(name, ParticleEmitter=settings)] if not high else [part(name), part("Particles", at=(0, high, 0), ParticleEmitter=settings)]))

    white = "0.9, 0.93, 1"
    add("fire", "Fire", "Flames as high as a campfire.", ["flame", "hot"], 0, FLAME % "true")
    add("embers", "Embers", "Glowing bits that a fire carries up.", ["fire", "sparks"], 0, EMBERS)
    add("smoke", "Smoke", "A gray column that the wind bends.", ["fire", "chimney"], 0, SMOKE % ("26", "0.13, 0.13, 0.15", "0.16, 0.16, 0.18", "0.75"))
    add("steam", "Steam", "White and thin, for vents and hot water.", ["vent", "hot"], 0, SMOKE % ("14", white, white, "0.35"))
    add("sparks", "Sparks", "A fountain of hot metal, as from a grinder.", ["metal", "electric"], 0,
        "(settings: (rate: 260, prewarm: 1.5, max_particles: 500, shape: Cone(angle: 0.5, radius: 0.02), lifetime: (min: 0.5, max: 1.4), "
        "speed: (min: 2.5, max: 6.5), gravity: (0, -7.5, 0), drag: 0.5, size: (min: 0.025, max: 0.055), stretch: 0.06, "
        "size_curve: [(0, 1), (0.6, 0.75), (1, 0.2)], color: [(0, (1, 0.93, 0.6, 1)), (0.25, (1, 0.64, 0.13, 1)), "
        "(0.65, (1, 0.21, 0.013, 1)), (1, (0.79, 0.033, 0.002, 0))], blend: Additive))")
    add("magic", "Magic ring", "Stars that rise from a ring, for portals and pickups.", ["star", "portal"], 0.05,
        "(settings: (rate: 60, prewarm: 2, max_particles: 200, shape: Circle(radius: 0.7), from_edge: true, space: Local, "
        "lifetime: (min: 1.2, max: 2.2), speed: (min: -0.3, max: 0.1), gravity: (0, 0.7, 0), drag: 0.5, turbulence: 0.9, "
        "size: (min: 0.18, max: 0.48), size_curve: [(0, 0), (0.2, 1), (0.6, 0.7), (1, 0)], picture: Star, "
        "color: [(0, (0.17, 0.89, 1, 1)), (0.4, (0.17, 0.26, 1, 1)), (1, (0.69, 0.05, 1, 0.6))], blend: Additive))")
    box = "shape: Box(size: (%s))"
    add("snowfall", "Snowfall", "Soft flakes that fall over an area of twelve meters.", ["winter", "weather", "snow"], 6,
        f"(settings: (rate: 90, prewarm: 8, max_particles: 900, {box % '12, 0.5, 12'}, lifetime: (min: 7, max: 9), speed: (min: 0, max: 0), "
        "drag: 2, wind: (0.25, -0.9, 0), turbulence: 0.7, turbulence_size: 2.5, size: (min: 0.05, max: 0.13), "
        "color: [(0, (0.9, 0.94, 1, 0)), (0.08, (0.9, 0.94, 1, 0.95)), (0.85, (0.9, 0.94, 1, 0.95)), (1, (0.9, 0.94, 1, 0))], soft: 0.1))")
    add("rain", "Rain", "Falls over an area of twelve meters.", ["weather", "storm", "water"], 9,
        f"(settings: (rate: 700, prewarm: 1.2, max_particles: 900, {box % '12, 0.5, 12'}, lifetime: (min: 0.75, max: 0.85), "
        "speed: (min: -12, max: -10.5), wind: (0, 0, 0), size: (min: 0.018, max: 0.032), stretch: 0.045, "
        "color: [(0, (0.6, 0.75, 0.91, 0.6)), (1, (0.6, 0.75, 0.91, 0.6))]))")
    add("falling-leaves", "Falling leaves", "Orange leaves that turn in the wind.", ["autumn", "fall", "tree", "weather"], 4,
        f"(settings: (rate: 9, prewarm: 9, max_particles: 90, {box % '7, 1, 7'}, lifetime: (min: 5, max: 7), speed: (min: 0, max: 0.2), "
        "drag: 1.5, wind: (0.5, -0.8, 0.2), turbulence: 1.4, turbulence_size: 2, size: (min: 0.1, max: 0.18), rotation: (min: 0, max: 6.28), "
        "spin: (min: -2.5, max: 2.5), picture: Paper, mirror: true, color: [(0, (0.75, 0.24, 0.03, 0)), (0.1, (0.75, 0.24, 0.03, 1)), "
        "(0.9, (0.62, 0.32, 0.04, 1)), (1, (0.62, 0.32, 0.04, 0))]))")
    add("fireflies", "Fireflies", "Small lights that glow and fade between trees.", ["night", "forest", "light"], 1.2,
        f"(settings: (rate: 16, prewarm: 6, max_particles: 110, {box % '5, 1.6, 5'}, lifetime: (min: 4, max: 7), speed: (min: 0, max: 0.2), "
        "turbulence: 1.2, turbulence_size: 1.5, size: (min: 0.07, max: 0.13), color: [(0, (0.75, 1, 0.25, 0)), (0.3, (0.75, 1, 0.25, 1)), "
        "(0.5, (0.75, 1, 0.25, 0.2)), (0.7, (0.75, 1, 0.25, 1)), (1, (0.75, 1, 0.25, 0))], blend: Additive, soft: 0.1))")


def materials():
    def add(id, name, about, tags, text, shader=None):
        files = {f"{id}.material.ron": text}
        if shader:
            files[f"{shader}.wgsl"] = HERE / f"shaders/{shader}.wgsl"
        entry(id, "Materials", name, about, tags, f"{id}.material.ron", files)

    def shaded(id, shader, more="", look="params: (0, 0.5, 0, 0)", values=""):
        values = f", values: {{{values}}}" if values else ""
        return f'(surface: Lit, color: (1, 1, 1, 1), {look}, shader: Some("library/{id}/{shader}.wgsl"){values}{more})\n'

    glass = ", transparency: Blend"
    add("gold", "Gold", "Polished, and mirrors what is around.", ["metal", "shiny", "treasure"], lit((1, 0.62, 0.14), 1, 0.22))
    add("copper", "Copper", "Warm metal with a soft shine.", ["metal", "shiny"], lit((0.9, 0.36, 0.18), 1, 0.34))
    add("steel", "Brushed steel", "Gray metal for machines.", ["metal", "iron", "machine"], lit((0.5, 0.52, 0.56), 1, 0.42))
    add("clay", "Clay", "Dull and warm, for pots and walls.", ["earth", "wall"], lit((0.52, 0.19, 0.09), 0, 0.95))
    add("neon", "Neon", "Shines by itself. Change its color in the Inspector.", ["glow", "light", "city"],
        lit((0.02, 0.02, 0.03), 0, 0.5, (0.1, 1.9, 1.5)))
    add("marble", "Marble", "White stone with gray veins.", ["stone", "floor", "temple"], shaded("marble", "marble"), "marble")
    add("black-marble", "Black marble", "Dark stone with golden veins.", ["stone", "floor", "luxury"],
        shaded("black-marble", "marble", values='"stone": (0.012, 0.012, 0.018, 1.0), "vein": (0.72, 0.42, 0.10, 1.0)'), "marble")
    add("planed-wood", "Planed wood", "Grain and rings on every side.", ["wood", "board", "furniture"], shaded("planed-wood", "wood"), "wood")
    add("lava", "Lava", "Flows below a dark crust and glows.", ["hot", "volcano", "fire", "danger"], shaded("lava", "lava"), "lava")
    add("glass", "Glass", "Bends what is behind it.", ["window", "clear", "bottle"],
        shaded("glass", "glass", glass, "params: (0, 0.05, 0, 0)", '"bend": 0.012'), "glass")
    add("rippled-glass", "Rippled glass", "Green and uneven, like an old bottle.", ["window", "bottle", "bathroom"],
        shaded("rippled-glass", "glass", glass, "params: (0, 0.05, 0, 0)",
               '"ripples": 0.3, "bend": 0.1, "size": 5.0, "tint": (0.55, 0.86, 0.74, 1.0)'), "glass")
    add("hologram", "Hologram", "A thing of light with lines that run over it.", ["light", "future", "ghost"],
        shaded("hologram", "hologram", glass), "hologram")
    add("cartoon", "Cartoon", "Two tones and a dark line around.", ["toon", "comic", "outline"],
        "(surface: Toon, color: (0.89, 0.23, 0.07, 1), color2: (0.4, 0.38, 0.78, 0), params: (2, 0, 0.35, 0.3), extra: (0.5, 0, 1, 0), "
        "outline: (0.016, 0.01, 0.03, 3))\n")
    add("ice", "Ice", "Clear and blue, with a little snow.", ["winter", "frozen", "cold"],
        "(surface: SnowIce, color: (0.86, 0.93, 1, 1), color2: (0.13, 0.42, 0.62, 1), params: (0.12, 1, 1, 1), extra: (0.4, 0, 0, 0))\n")
    add("snow", "Snow", "Fresh and white. Feet leave trails in it.", ["winter", "cold", "ground"],
        "(surface: SnowIce, color: (0.86, 0.93, 1, 1), color2: (0.25, 0.5, 0.68, 1), params: (1, 1, 0, 1), extra: (1, 0, 0, 0))\n")
    add("lagoon", "Lagoon water", "Turquoise, with small waves and foam at the shore.", ["water", "sea", "beach"],
        "(surface: Water, color: (0.033, 0.42, 0.477, 1), color2: (0.002, 0.04, 0.119, 1), params: (0.12, 1, 1, 0.6), extra: (0.7, 3.5, 1.2, 1))\n")


SOUNDS_ = [
    ("chest-sound", "Chest opens", "Wood, then three bright notes.", ["wood", "treasure", "win"], "chest"),
    ("crash-sound", "Crash", "Something heavy falls down.", ["stone", "break", "fall"], "crash"),
    ("stone-door-sound", "Stone door", "A heavy slab grinds aside.", ["door", "stone", "dungeon"], "door"),
    ("gem-sound", "Gem", "A clear bell for something precious.", ["pickup", "bell", "coin"], "gem"),
    ("vanish-sound", "Vanish", "Falls away into nothing.", ["magic", "ghost", "gone"], "gone"),
    ("hurt-sound", "Hurt", "Short and low, when the player is hit.", ["hit", "damage"], "hurt"),
    ("light-sound", "Light a fire", "A flame catches, with a warm note.", ["fire", "torch", "magic"], "light"),
    ("lose-sound", "Lost", "Four notes that go down.", ["defeat", "end"], "lose"),
    ("shade-sound", "Whisper", "Air that trembles. For ghosts.", ["ghost", "spooky"], "shade"),
    ("spikes-sound", "Spikes", "Metal comes out of the ground.", ["trap", "metal"], "spikes"),
    ("step-sound", "Step", "One foot on hard ground.", ["foot", "walk"], "step"),
    ("tick-sound", "Tick", "For buttons and choices.", ["button", "interface", "click"], "tick"),
    ("growl-sound", "Growl", "Something wakes up in the dark.", ["monster", "enemy"], "wake"),
    ("win-sound", "Won", "A short tune for a finished level.", ["level", "tune", "end"], "win"),
    ("wood-sound", "Wood breaks", "Boards snap.", ["break", "crate"], "wood"),
]
SONGS = [
    ("sunny-hills-song", "Sunny hills", "Cheerful disco with a bouncing bass, made for a jump and run.", ["happy", "disco", "loop"],
     GAMES / "coin_rush/sounds/music.ogg"),
    ("deep-mine-song", "Deep mine", "Dark synthwave for caves and riddles.", ["dark", "synthwave", "loop"], GAMES / "glyph_mine/sounds/music.ogg"),
    ("evening-lake-song", "Evening lake", "Calm chords and a slow beat, for looking around.", ["calm", "lofi", "loop"],
     REPOSITORY / "crates/real_engine/examples/landscape/music.ogg"),
    ("pixel-run-song", "Pixel run", "Quick chiptune for small heroes.", ["chiptune", "retro", "fast", "loop"],
     REPOSITORY / "crates/real_demos/src/platformer/music.ogg"),
]


def heard():
    for id, name, about, tags, file in SOUNDS_:
        short = id.removesuffix("-sound")
        entry(id, "Sounds", name, about, tags, f"{short}.wav", {f"{short}.wav": SOUNDS / f"{file}.wav"})
    for id, name, about, tags, file in SONGS:
        short = id.removesuffix("-song")
        entry(id, "Music", name, about, ["song", *tags], f"{short}.ogg", {f"{short}.ogg": file})


def about_text(kind, name, about, tags, main, needs):
    lines = [f"name: {json.dumps(name)}", f"about: {json.dumps(about)}", f"kind: {kind}", f"tags: {json.dumps(list(tags))}",
             f'author: "{AUTHOR}"', 'license: "CC0-1.0"', "version: 1", f'engine: "{ENGINE}"', f"main: {json.dumps(main)}"]
    if needs:
        lines.append(f"needs: {json.dumps(list(needs))}")
    return "(\n" + "".join(f"    {line},\n" for line in lines) + ")\n"


def main(folder):
    if not (folder / "LICENSE-CC0.txt").exists():
        sys.exit(f"{folder} is not the repository of the assets")
    for make in (ready, melt_gun, things, nature, figures, vehicles, effects, materials, heard):
        make()
    for id, (kind, name, about, tags, main_file, files, needs) in ENTRIES.items():
        home = folder / "entries" / id
        if home.exists():
            # Only ours. Entries by others have another author.
            assert f'author: "{AUTHOR}"' in (home / "entry.ron").read_text(encoding="utf8"), f"{id} belongs to someone else"
            for old in home.iterdir():
                if old.suffix != ".jpg":
                    old.unlink()
        home.mkdir(parents=True, exist_ok=True)
        (home / "entry.ron").write_text(about_text(kind, name, about, tags, main_file, needs), encoding="utf8", newline="\n")
        for file, content in files.items():
            if isinstance(content, Path):
                shutil.copyfile(content, home / file)
            else:
                (home / file).write_text(content, encoding="utf8", newline="\n")
    print("Wrote the entries. Now check them and take their pictures.")


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
