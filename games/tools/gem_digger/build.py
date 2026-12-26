"""Writes the scene, prefabs and small models of games/gem_digger.

    python games/tools/gem_digger/build.py

places.json says where things stand. The ground itself, terrain/cliffs.terrain,
is `Rock arch and tunnels` of the editor as it comes. Shape it there."""
import json
import math
import struct
from pathlib import Path

HERE = Path(__file__).parent
GAME = HERE.parents[1] / "gem_digger"
PLACES = json.loads((HERE / "places.json").read_text())


# ---------------------------------------------------------------- small models

def sub(a, b):
    return tuple(x - y for x, y in zip(a, b))


def unit(a):
    size = math.sqrt(sum(x * x for x in a)) or 1
    return tuple(x / size for x in a)


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def flat(faces):
    """Flat faces, given as corners that go around to the left."""
    points, normals, indices = [], [], []
    for face in faces:
        normal = unit(cross(sub(face[1], face[0]), sub(face[2], face[0])))
        first = len(points)
        points += face
        normals += [normal] * len(face)
        for at in range(1, len(face) - 1):
            indices += [first, first + at, first + at + 1]
    return points, normals, indices


def glb(path, meshes):
    data, views, accessors, shapes = b"", [], [], []

    def add(values, form, kind, target, component, bounds=False):
        nonlocal data
        raw = b"".join(struct.pack(form, *value) for value in values)
        views.append({"buffer": 0, "byteOffset": len(data), "byteLength": len(raw), "target": target})
        view = {"bufferView": len(views) - 1, "componentType": component, "count": len(values), "type": kind}
        if bounds:
            view["min"] = [min(v[i] for v in values) for i in range(3)]
            view["max"] = [max(v[i] for v in values) for i in range(3)]
        accessors.append(view)
        data += raw + b"\0" * (-len(raw) % 4)
        return len(accessors) - 1

    for name, faces in meshes.items():
        points, normals, indices = flat(faces)
        shapes.append({"name": name, "primitives": [{
            "attributes": {
                "POSITION": add(points, "<3f", "VEC3", 34962, 5126, True),
                "NORMAL": add(normals, "<3f", "VEC3", 34962, 5126),
            },
            "indices": add([(i,) for i in indices], "<H", "SCALAR", 34963, 5123),
        }]})
    text = json.dumps({
        "asset": {"version": "2.0"},
        "scene": 0,
        "scenes": [{"nodes": list(range(len(shapes)))}],
        "nodes": [{"name": shape["name"], "mesh": i} for i, shape in enumerate(shapes)],
        "meshes": shapes, "accessors": accessors, "bufferViews": views,
        "buffers": [{"byteLength": len(data)}],
    }).encode()
    text += b" " * (-len(text) % 4)
    whole = struct.pack("<III", 0x46546C67, 2, 28 + len(text) + len(data))
    whole += struct.pack("<II", len(text), 0x4E4F534A) + text
    whole += struct.pack("<II", len(data), 0x004E4942) + data
    path.write_bytes(whole)


def prism(at, lean, turn, wide, high, sides=6):
    """One crystal that grows from `at`, thinner at the foot and with a tip."""
    up = unit((math.sin(lean) * math.cos(turn), math.cos(lean), math.sin(lean) * math.sin(turn)))
    side = unit(cross(up, (0.3, 0.1, 1)))
    other = cross(side, up)

    def ring(height, radius):
        spots = []
        for index in range(sides):
            angle = -index / sides * math.tau + turn
            a, b = math.cos(angle) * radius, math.sin(angle) * radius
            spots.append(tuple(at[i] + up[i] * height + side[i] * a + other[i] * b for i in range(3)))
        return spots

    foot, neck = ring(0, wide * 0.72), ring(high * 0.74, wide)
    tip = tuple(at[i] + up[i] * high + side[i] * wide * 0.2 for i in range(3))
    faces = [list(reversed(foot))]
    for i in range(sides):
        j = (i + 1) % sides
        faces.append([foot[i], foot[j], neck[j], neck[i]])
        faces.append([neck[i], neck[j], tip])
    return faces


def tube(rings):
    """Joins rings of corners, with both ends closed."""
    faces = [list(reversed(rings[0])), rings[-1]]
    for low, high in zip(rings, rings[1:]):
        for i in range(len(low)):
            j = (i + 1) % len(low)
            faces.append([low[i], low[j], high[j], high[i]])
    return faces


def handle():
    rings = []
    for y, wide in [(-0.42, 0.03), (-0.39, 0.036), (-0.1, 0.026), (0.3, 0.03), (0.46, 0.036)]:
        corners = 8
        rings.append([(math.cos(-i / corners * math.tau) * wide * 0.8, y,
                       math.sin(-i / corners * math.tau) * wide * 1.15) for i in range(corners)])
    return tube(rings)


def head():
    """A bent bar with a point in front and a blade behind."""
    rings = []
    steps = 12
    for step in range(steps + 1):
        t = step / steps * 2 - 1  # from the blade to the point
        z = -t * 0.36
        y = 0.39 - t * t * 0.13
        point = max(0.0, t)
        blade = max(0.0, -t)
        wide = 0.034 * (1 - point ** 1.5 * 0.85) + blade ** 3 * 0.03
        high = 0.046 * (1 - point ** 1.3 * 0.85) * (1 - blade ** 1.5 * 0.72)
        rings.append([(-wide, y - high, z), (wide, y - high, z), (wide, y + high * 0.6, z),
                      (wide * 0.5, y + high, z), (-wide * 0.5, y + high, z), (-wide, y + high * 0.6, z)])
    return tube(rings)


def models():
    gem = prism((0, -0.3, 0), 0.05, 0.4, 0.15, 0.85)
    for turn, lean, wide, high in [(0.3, 0.5, 0.1, 0.55), (1.7, 0.62, 0.085, 0.45), (2.9, 0.42, 0.11, 0.62),
                                   (4.2, 0.7, 0.075, 0.4), (5.3, 0.5, 0.095, 0.5)]:
        foot = (math.cos(turn) * 0.09, -0.3, math.sin(turn) * 0.09)
        gem += prism(foot, lean, turn, wide, high)
    glb(GAME / "models/gem.glb", {"gem": gem})
    glb(GAME / "models/pickaxe.glb", {"handle": handle(), "head": head()})


# ----------------------------------------------------------------------- scene

def numbers(values):
    return "(" + ", ".join(f"{value:.4g}" for value in values) + ")"


def turned(degrees):
    half = math.radians(degrees) / 2
    return (0, math.sin(half), 0, math.cos(half))


class Scene:
    def __init__(self, environment=""):
        self.environment = environment
        self.entities = []

    def add(self, name, parent=None, prefab=None, at=None, turn=0, scale=None, rotation=None, **components):
        parts = []
        if at is not None or scale is not None or turn or rotation:
            place = []
            if at is not None:
                place.append(f"translation: {numbers(at)}")
            if turn or rotation:
                place.append(f"rotation: {numbers(rotation or turned(turn))}")
            if scale is not None:
                scale = (scale,) * 3 if isinstance(scale, (int, float)) else scale
                place.append(f"scale: {numbers(scale)}")
            parts.append(("Transform", f"({', '.join(place)})"))
        parts += components.items()
        text = f"        (\n            name: Some({json.dumps(name)}),\n"
        if parent is not None:
            text += f"            parent: Some({parent}),\n"
        if prefab:
            text += f"            prefab: Some({json.dumps(prefab)}),\n"
        text += "            components: {\n"
        text += "".join(f'                "{kind}": {value},\n' for kind, value in parts)
        self.entities.append(text + "            },\n        ),\n")
        return len(self.entities) - 1

    def write(self, name):
        text = "(\n    version: 1,\n" + self.environment + "    entities: [\n"
        (GAME / name).write_text(text + "".join(self.entities) + "    ],\n)\n", encoding="utf-8", newline="\n")


def script(*files):
    entries = [f'(file: "scripts/{file}.lua"{values})' for file, values in files]
    return "[" + ", ".join(entries) + "]"


ENVIRONMENT = """    environment: Some((
        sky: (0.03, 0.2, 0.72, 1),
        horizon: (0.5, 0.72, 0.92, 1),
        skybox: (clouds: 0.5, cloud_softness: 0.7, cloud_size: 1.3),
        ambient: 0.85,
        fog_density: 0.0022,
        shadow_distance: 70,
        shadow_resolution: 4096,
        shadow_softness: 1.4,
        shadow_strength: 0.85,
        ambient_occlusion: 0.7,
        ambient_occlusion_radius: 0.9,
        reflections: true,
        look: (contrast: 1.08, saturation: 1.14, temperature: 0.1, bloom: 0.35, bloom_threshold: 0.8, vignette: 0.16),
    )),
"""

FLAME = (
    "(settings: (rate: 46, prewarm: 1.5, max_particles: 120, autoplay: true, shape: Cone(angle: 0.12, radius: 0.2), "
    "lifetime: (min: 0.45, max: 1.05), speed: (min: 0.7, max: 1.5), gravity: (0, 1.5, 0), drag: 0.8, turbulence: 0.9, "
    "turbulence_size: 0.8, size: (min: 0.65, max: 1.2), size_curve: [(0, 0.55), (0.25, 1), (1, 0.45)], "
    "color: [(0, (1, 0.57, 0.107, 0)), (0.12, (1, 0.448, 0.055, 0.6)), (0.45, (1, 0.147, 0.009, 0.5)), "
    "(0.8, (0.692, 0.022, 0.002, 0.22)), (1, (0.214, 0.004, 0.002, 0))], brightness: (min: 0.65, max: 1), "
    "rotation: (min: -0.28, max: 0.28), spin: (min: -0.5, max: 0.5), mirror: true, picture: Flame, blend: Additive, "
    "soft: 0.25))"
)


def torch():
    scene = Scene()
    top = scene.add("Torch", Collider="(shape: Capsule(radius: 0.4, height: 1.2), offset: (0, 0.6, 0))")
    scene.add("Bowl", top, "models/brazier.glb", at=(0, 0.6, 0), scale=0.62)
    scene.add("Flame", top, at=(0, 1.05, 0), scale=0.7, ParticleEmitter=FLAME)
    scene.add("Glow", top, at=(0, 1.8, 0), PointLight="(color: (1, 0.56, 0.22), intensity: 15, range: 15)")
    scene.write("prefabs/torch.prefab.ron")


def gem():
    scene = Scene()
    top = scene.add("Gem", Scripts=script(("gem", "")))
    scene.add("Crystal", top, MeshRenderer='(mesh: "models/gem.glb#gem", material: "materials/gem.material.ron")')
    scene.add("Glow", top, at=(0, 0.2, 0), PointLight="(color: (0.15, 0.85, 1), intensity: 5, range: 4)")
    scene.write("prefabs/gem.prefab.ron")


def button(scene, parent, name, icon, anchor, at, size=96, **more):
    scene.add(
        name, parent,
        UiElement=f"(anchor: {anchor}, position: {at}, size: ({size}, {size}))",
        UiPanel=f"(color: (0.02, 0.03, 0.05, 0.45), corner: {size // 2})",
        UiIcon=f'(name: "{icon}", filled: true, size: {size * 0.46:.0f})',
        UiButton="(keyboard: false)",
        **more,
    )


def pause_menu(scene, screen):
    """What scripts/pause.lua shows."""
    veil = scene.add("Pause menu", screen, UiElement="(fill: (1, 1), visible: false)",
                     UiPanel="(color: (0, 0.005, 0.02, 0.6))")
    card = scene.add("Pause card", veil, UiElement="(anchor: Center, size: (340, 0), padding: (28, 26))",
                     UiPanel="(color: (0.012, 0.018, 0.032, 0.94), corner: 24, border: 2, border_color: (1, 1, 1, 0.08))",
                     UiList="(gap: 12, align: Stretch)")
    scene.add("Paused", card, UiElement="(padding: (0, 6))", UiText='(text: "Paused", size: 40)')
    gold, dark = "(1, 0.6, 0.06, 1)", "(0.055, 0.02, 0, 1)"
    gray, white = "(0.06, 0.075, 0.11, 1)", "(1, 1, 1, 1)"
    for name, icon, color, ink in [("Continue", "play", gold, dark), ("Start again", "arrow-counter-clockwise", gray, white),
                                   ("Quit", "sign-out", gray, white)]:
        scene.add(name, card, UiElement="(size: (0, 60))", UiPanel=f"(color: {color}, corner: 16)",
                  UiText=f'(text: "{name}", size: 24, color: {ink})',
                  UiIcon=f'(name: "{icon}", filled: true, size: 24, gap: 12, color: {ink})',
                  UiButton="(hover_color: (1, 1, 1, 0.2), pressed_color: (0, 0, 0, 0.2))")


def main():
    scene = Scene(ENVIRONMENT)
    scene.add("Sun", rotation=(-0.36, 0.42, 0.18, 0.81), DirectionalLight="(color: (1, 0.94, 0.84), intensity: 2.3)")
    scene.add("Ground", Terrain='(ground: "terrain/cliffs.terrain", material: "materials/cliffs.material.ron", '
                                'grass: Some("materials/grass.material.ron"))')
    scene.add("Water", scale=(26, 1, 26), MeshRenderer='(mesh: "water plane", material: "materials/lake.material.ron")')
    scene.add("Sea floor", at=(0, -8.4, 0), scale=(600, 1, 600),
              MeshRenderer='(mesh: "plane", material: "materials/sand.material.ron")')
    # Nobody walks off the edge of the world.
    for name, at, size in [("East", (47, 20, 0), "(1, 80, 96)"), ("West", (-47, 20, 0), "(1, 80, 96)"),
                           ("South", (0, 20, 47), "(96, 80, 1)"), ("North", (0, 20, -47), "(96, 80, 1)")]:
        scene.add(f"{name} border", at=at, Collider=f"(shape: Box(size: {size}))")
    for place in PLACES["torches"]:
        scene.add("Torch", prefab="prefabs/torch.prefab.ron", at=place)
    for index, (place, wall) in enumerate(PLACES["gems"]):
        values = f', values: {{"number": Number({index + 1}), "wall": Vector({numbers(wall)})}}'
        scene.add("Gem", prefab="prefabs/gem.prefab.ron", at=place, turn=index * 77 % 360,
                  Scripts=script(("gem", values)))
    for index, place in enumerate(PLACES["trees"]):
        size = 1.5 + (index * 37 % 10) / 12
        x, y, z = place
        scene.add("Fir", at=(x, y - 0.05, z), turn=index * 101 % 360, scale=size * 0.51,
                  Plant=f"(kind: Fir, seed: {index % 4 + 1})")
    for index, place in enumerate(PLACES["rocks"]):
        size = 0.8 + (index * 53 % 10) / 12
        x, y, z = place
        scene.add("Rock", prefab="models/rock.glb", at=(x, y - 0.15, z), turn=index * 67 % 360, scale=size,
                  MeshCollider="()")

    x, y, z = PLACES["player"]
    player = scene.add(
        "Player", at=(x, y + 1.05, z), Collider="(shape: Capsule(radius: 0.4, height: 1.8))",
        CharacterController="()", Presence="(radius: 0.8)", Footsteps="()", Scripts=script(("walk", ""), ("digger", "")))
    scene.add("Body", player, at=(0, 0, 0))
    camera = scene.add("Camera", at=(x, y + 1.7, z), Camera="()", AudioListener="(ignore_z: false, pan_strength: 0.8)",
                       Scripts=script(("first_person", ', values: {"turn": Number(-52)}')))
    # Whoever digs into the dark brings a lamp.
    scene.add("Headlamp", camera, at=(0, 0.15, 0.1), PointLight="(color: (1, 0.86, 0.66), intensity: 3.5, range: 11)")
    hand = scene.add("Pickaxe", camera, at=(0.36, -0.27, -0.76), rotation=(-0.1, 0.13, 0.12, 0.98),
                     scale=0.72)
    for part in ["handle", "head"]:
        scene.add(part.title(), hand, at=(0, 0, 0),
                  MeshRenderer=f'(mesh: "models/pickaxe.glb#{part}", material: "materials/{part}.material.ron")')
    # The player's own arms, which hold on to it.
    scene.add("Arms", camera, at=(0.2, -1.27, -0.36), scale=0.95,
              Figure="(arms_only: true, shirt: (0.66, 0.58, 0.44))",
              Limbs='(feet: false, fade: 0, reach: [(part: "Hand right", to: "Pickaxe", at: (0, -0.07, 0)), '
                    '(part: "Hand left", to: "Pickaxe", at: (0, -0.24, 0))])')

    screen = scene.add("Interface", UiElement="(fill: (1, 1))", Scripts=script(("interface", ""), ("pause", "")))
    scene.add("Crosshair", screen, UiElement="(anchor: Center)", UiIcon='(name: "plus", size: 22, outline: 2)',
              Scripts=script(("crosshair", "")))
    status = scene.add("Status", screen, UiElement="(anchor: TopLeft, position: (24, 20), padding: (16, 10))",
                       UiPanel="(color: (0.02, 0.03, 0.05, 0.5), corner: 14)", UiList="(gap: 2, align: Start)")
    scene.add("Count", status, UiElement="()", UiIcon='(name: "diamonds-four", filled: true, size: 26, color: (0.3, 0.9, 1, 1))',
              UiText='(text: "0 of 7 crystals", size: 24, align: Left)')
    scene.add("Nearest", status, UiElement="()", UiText='(text: "", size: 17, align: Left, color: (0.8, 0.86, 0.92, 1))')
    scene.add("Help", screen, UiElement="(anchor: BottomLeft, position: (24, -22))",
              UiText='(text: "Hold the left mouse button to dig, the right one to add ground\\n'
                     'WASD to walk, Space to jump and swim up, P or Esc for a pause", size: 17, align: Left, outline: 2)')
    won = scene.add("Won", screen, UiElement="(anchor: Center, position: (0, -120), padding: (30, 20), visible: false)",
                    UiPanel="(color: (0.02, 0.03, 0.05, 0.72), corner: 18)", UiList="(gap: 6)")
    scene.add("Won title", won, UiElement="()", UiIcon='(name: "trophy", filled: true, size: 34, color: (1, 0.78, 0.25, 1))',
              UiText='(text: "All crystals found", size: 32)')
    scene.add("Won text", won, UiElement="()", UiText='(text: "Dig on as you like. R hides them again.", size: 18)')
    button(scene, screen, "Pause", "pause", "TopRight", "(-24, 20)", 56)
    touch = scene.add("Touch", screen, UiElement="(fill: (1, 1))", Scripts=script(("touch", "")))
    for name, icon, anchor, at in [
        ("Left", "arrow-left", "BottomLeft", "(28, -28)"), ("Right", "arrow-right", "BottomLeft", "(244, -28)"),
        ("Up", "arrow-up", "BottomLeft", "(136, -136)"), ("Down", "arrow-down", "BottomLeft", "(136, -28)"),
        ("Jump", "arrow-fat-up", "BottomRight", "(-28, -28)"), ("Dig", "shovel", "BottomRight", "(-136, -28)"),
        ("Add", "stack-plus", "BottomRight", "(-28, -136)"),
    ]:
        button(scene, touch, name, icon, anchor, at)
    pause_menu(scene, screen)
    scene.write("scenes/main.scene.ron")


def materials():
    for name, text in {
        "gem": "(\n    color: (0.06, 0.6, 0.8, 1),\n    emissive: (0.01, 0.2, 0.32),\n    params: (0.12, 0, 0, 0),\n)\n",
        "handle": "(\n    color: (0.25, 0.115, 0.045, 1),\n    params: (0.75, 0, 0, 0),\n)\n",
        "head": "(\n    color: (0.17, 0.165, 0.16, 1),\n    params: (0.5, 0.35, 0, 0),\n)\n",
        # Red flowers in the grass.
        "grass": "(\n    surface: Grass,\n    color: (0.2, 0.42, 0.06, 1),\n    color2: (0.02, 0.1, 0.02, 1),\n"
                 "    emissive: (0.95, 0.05, 0.04),\n    params: (0.35, 1, 0.5, 0),\n    extra: (0.22, 1, 60, 0.5),\n)\n",
    }.items():
        (GAME / f"materials/{name}.material.ron").write_text(text, encoding="utf-8", newline="\n")


models()
materials()
torch()
gem()
main()
