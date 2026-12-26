"""Writes the scene, the prefab and the materials of games/meltdown.

    python games/tools/meltdown/build.py

The ground, terrain/quarry.terrain, is written by a test of the demo:

    cargo test -p real_demos quarry -- --ignored
"""
import json
import math
from pathlib import Path

GAME = Path(__file__).parents[2] / "meltdown"
GLASS = "(0.02, 0.03, 0.05, 0.55)"


def numbers(values):
    return "(" + ", ".join(f"{value:.4g}" for value in values) + ")"


class Scene:
    def __init__(self, environment=""):
        self.environment = environment
        self.entities = []

    def add(self, name, parent=None, prefab=None, at=(0, 0, 0), turn=0, scale=1, rotation=None, **components):
        half = math.radians(turn) / 2
        rotation = rotation or (0, math.sin(half), 0, math.cos(half))
        scale = (scale,) * 3 if isinstance(scale, (int, float)) else scale
        text = f"        (\n            name: Some({json.dumps(name)}),\n"
        if parent is not None:
            text += f"            parent: Some({parent}),\n"
        if prefab:
            text += f"            prefab: Some({json.dumps(prefab)}),\n"
        text += "            components: {\n"
        if "UiElement" not in components:
            text += (f'                "Transform": (translation: {numbers(at)}, rotation: {numbers(rotation)}, '
                     f"scale: {numbers(scale)}),\n")
        text += "".join(f'                "{kind}": {value},\n' for kind, value in components.items())
        self.entities.append(text + "            },\n        ),\n")
        return len(self.entities) - 1

    def write(self, name):
        text = "(\n    version: 1,\n" + self.environment + "    entities: [\n"
        (GAME / name).write_text(text + "".join(self.entities) + "    ],\n)\n", encoding="utf-8", newline="\n")


def script(name, values=""):
    return f'[(file: "scripts/{name}.lua"{values})]'


# Late in the day, so that hot rock shines.
ENVIRONMENT = """    environment: Some((
        sky: (0.02, 0.05, 0.16, 1),
        horizon: (0.36, 0.24, 0.24, 1),
        skybox: (clouds: 0.45, cloud_softness: 0.7, cloud_size: 1.3),
        ambient: 0.8,
        fog_density: 0.006,
        shadow_distance: 50,
        shadow_resolution: 4096,
        shadow_softness: 1.4,
        shadow_strength: 0.9,
        ambient_occlusion: 0.7,
        ambient_occlusion_radius: 0.9,
        look: (contrast: 1.08, saturation: 1.08, temperature: 0.05, bloom: 0.28, bloom_threshold: 1.0, vignette: 0.2),
    )),
"""

STONE = "materials/stone.material.ron"

# What melts: name, mesh, place, turn, size, detail.
ROCKS = [
    ("Boulder", "rock", (-4.2, -0.1, 3.5), 20, (3.0, 2.7, 3.0), 72),
    ("Tower", "tall rock", (4.6, -0.1, 1.5), 65, (2.5, 2.1, 2.5), 80),
    ("Table", "flat rock", (-7.2, -0.1, -5.0), 40, (2.1, 2.6, 2.1), 80),
    ("Stone", "rock", (0.8, -0.1, 6.4), 140, (1.1, 0.9, 1.2), 40),
    ("Block", "flat rock", (8.2, -0.1, -4.6), 200, (1.3, 1.5, 1.3), 56),
    ("Pebble", "rock", (-1.8, -0.1, -1.2), 250, (1.6, 1.2, 1.5), 48),
]
CRYSTALS = [(-4.2, 1.15, 3.5), (4.6, 1.9, 1.5), (-7.2, 0.95, -5.0), (0.0, 1.2, -16.4), (15.4, 1.2, -2.0)]


def crystal():
    scene = Scene()
    top = scene.add("Crystal", Scripts=script("crystal"))
    scene.add("Shape", top, scale=0.85,
              MeshRenderer='(mesh: "models/crystal.glb#gem", material: "materials/crystal.material.ron")')
    scene.add("Glow", top, at=(0, 0.2, 0), PointLight="(color: (0.15, 0.85, 1), intensity: 5, range: 4)")
    scene.write("prefabs/crystal.prefab.ron")


def round_button(scene, parent, name, icon, at, size):
    return scene.add(
        name, parent, UiElement=f"(anchor: BottomRight, position: {at}, size: ({size}, {size}))",
        UiPanel=f"(color: {GLASS}, corner: {size // 2})",
        UiIcon=f'(name: "{icon}", filled: true, size: {size * 0.44:.0f})', UiButton="(keyboard: false)")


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
    scene.add("Sun", rotation=(-0.2, 0.5, 0.12, 0.83), DirectionalLight="(color: (1, 0.72, 0.48), intensity: 3)")
    scene.add("Ground", Terrain='(ground: "terrain/quarry.terrain", material: "materials/quarry.material.ron")')
    for name, mesh, at, turn, scale, detail in ROCKS:
        scene.add(name, at=at, turn=turn, scale=scale, MeshRenderer=f'(mesh: "{mesh}", material: "{STONE}")',
                  MeshCollider="()", Meltable=f"(detail: {detail}, glow: 0.7)")
    # Two chambers in the cliffs that are walled up.
    r = math.sqrt(0.5)
    for name, at, rotation in [("North plug", (0, 1.75, -14.6), (r, 0, 0, r)),
                               ("East plug", (13.6, 1.75, -2), (0.5, -0.5, 0.5, 0.5))]:
        scene.add(name, at=at, rotation=rotation, scale=(2.3, 1.5, 3.0),
                  MeshRenderer=f'(mesh: "flat rock", material: "{STONE}")', MeshCollider="()",
                  Meltable="(detail: 96, glow: 0.7)")
    for index, place in enumerate(CRYSTALS):
        values = f', values: {{"number": Number({index + 1})}}'
        scene.add("Crystal", prefab="prefabs/crystal.prefab.ron", at=place, turn=index * 77,
                  Scripts=script("crystal", values))

    scene.add("Player", at=(0, 1.1, 11.5), Collider="(shape: Capsule(radius: 0.35, height: 1.8))",
              CharacterController="()", Scripts=script("walk"))
    camera = scene.add("Camera", at=(0, 1.8, 11.5), Camera="()",
                       AudioListener="(ignore_z: false, pan_strength: 0.8)", Scripts=script("first_person"))
    scene.add("Weapon", camera, at=(0.2, -0.17, -0.42),
              MeshRenderer='(mesh: "heat beam", material: "heat beam")', MeltWeapon="()", Scripts=script("weapon"))
    # The player's own arms, which hold on to it.
    scene.add("Arms", camera, at=(0.1, -1.09, -0.2), scale=0.8,
              Figure="(arms_only: true, shirt: (0.16, 0.18, 0.21))",
              Limbs='(feet: false, fade: 0, reach: [(part: "Hand right", to: "Weapon", at: (0, -0.09, 0.08)), '
                    '(part: "Hand left", to: "Weapon", at: (0, -0.08, -0.1))])')

    screen = scene.add("Interface", UiElement="(fill: (1, 1))",
                       Scripts='[(file: "scripts/interface.lua"), (file: "scripts/pause.lua")]')
    scene.add("Crosshair", screen, UiElement="(anchor: Center)", UiIcon='(name: "plus", size: 22, outline: 2)')
    scene.add("Count", screen, UiElement="(anchor: TopLeft, position: (24, 20), padding: (18, 12))",
              UiPanel=f"(color: {GLASS}, corner: 14)",
              UiIcon='(name: "diamonds-four", filled: true, size: 26, color: (0.3, 0.9, 1, 1))',
              UiText='(text: "0 of 5 crystals", size: 24, align: Left)')
    scene.add("Pause", screen, UiElement="(anchor: TopRight, position: (-24, 20), size: (56, 56))",
              UiPanel=f"(color: {GLASS}, corner: 28)",
              UiIcon='(name: "pause", filled: true, size: 24)', UiButton="(keyboard: false)")
    scene.add("Help", screen, UiElement="(anchor: BottomLeft, position: (24, -24))",
              UiText='(text: "Melt the rock to free the crystals\\nHold the left mouse button to fire\\n'
                     'WASD to walk, Space to jump, P or Esc for a pause", size: 17, align: Left, outline: 2)')
    weapons = scene.add("Weapons", screen, UiElement="(anchor: Bottom, position: (0, -24))",
                        UiList="(gap: 10)")
    scene.add("Weapon name", weapons, UiElement="()", UiText='(text: "Heat beam", size: 22, outline: 2)')
    slots = scene.add("Slots", weapons, UiElement="()", UiList="(direction: Right, gap: 10)")
    for index, (name, icon, color) in enumerate([
        ("Heat beam slot", "fire", (0.4, 0.7, 1, 1)), ("Laser slot", "line-segment", (1, 0.28, 0.22, 1)),
        ("Plasma slot", "atom", (0.62, 0.45, 1, 1)), ("Thermite slot", "bomb", (1, 0.6, 0.2, 1)),
    ]):
        slot = scene.add(name, slots, UiElement="(size: (68, 68))",
                         UiPanel=f"(color: {GLASS}, corner: 16, border_color: {numbers(color)})",
                         UiIcon=f'(name: "{icon}", filled: true, size: 32, color: {numbers(color)})',
                         UiButton="(keyboard: false)")
        scene.add("Key", slot, UiElement="(anchor: TopLeft, position: (8, 4))",
                  UiText=f'(text: "{index + 1}", size: 14, color: (0.75, 0.8, 0.88, 1))')
    won = scene.add("Won", screen, UiElement="(anchor: Center, position: (0, -150), padding: (30, 20), visible: false)",
                    UiPanel="(color: (0.02, 0.03, 0.05, 0.75), corner: 18)", UiList="(gap: 6)")
    scene.add("Won title", won, UiElement="()",
              UiIcon='(name: "trophy", filled: true, size: 34, color: (1, 0.78, 0.25, 1))',
              UiText='(text: "All crystals found", size: 32)')
    scene.add("Won text", won, UiElement="()", UiText='(text: "Melt on as you like, or start again.", size: 18)')

    touch = scene.add("Touch", screen, UiElement="(fill: (1, 1), visible: false)", Scripts=script("touch"))
    stick = scene.add("Stick", touch, UiElement="(anchor: BottomLeft, position: (28, -28), size: (196, 196))",
                      UiPanel=f"(color: {GLASS}, corner: 98)", UiButton="(keyboard: false, pressed_color: (0, 0, 0, 0))")
    scene.add("Knob", stick, UiElement="(size: (84, 84))", UiPanel="(color: (0.8, 0.86, 0.95, 0.5), corner: 42)")
    round_button(scene, touch, "Fire", "fire", "(-28, -28)", 124)
    round_button(scene, touch, "Jump", "arrow-fat-up", "(-44, -172)", 92)
    pause_menu(scene, screen)
    scene.write("scenes/main.scene.ron")


def materials():
    for name, text in {
        "crystal": "(\n    color: (0.06, 0.6, 0.8, 1),\n    emissive: (0.02, 0.4, 0.64),\n    params: (0.12, 0, 0, 0),\n)\n",
        "stone": "(\n    surface: Rock,\n    color: (0.135, 0.125, 0.12, 1),\n    params: (0, 0.92, 1, 1),\n"
                 "    extra: (0, 0, 0, 1),\n)\n",
        # Bare rock and dry earth.
        "quarry": "(\n    surface: Terrain,\n    color: (0.085, 0.075, 0.045, 1),\n    color2: (0.15, 0.125, 0.11, 1),\n"
                  "    emissive: (0.3, 0.215, 0.13),\n    params: (1, 1, -100, 0.66),\n"
                  "    extra: (0.075, 0.055, 0.042, 1),\n)\n",
    }.items():
        (GAME / f"materials/{name}.material.ron").write_text(text, encoding="utf-8", newline="\n")


crystal()
materials()
main()
