"""The files of the inventory: its window, the items and what lies on the ground.

Its scripts are in the folder `inventory`. This also writes the prefabs there, so that the tests in
`crates/real_runtime/tests/inventory.rs` can play with them:

    python games/tools/library/inventory.py"""
import json
from pathlib import Path

from parts import around_y, around_z, lit, mesh, part, prefab, script

HERE = Path(__file__).parent / "inventory"
ENTRY = "inventory"
# Where it lies in every project, because its files name each other.
HOME = f"library/{ENTRY}"

# In units of the interface. The script knows them too, and arranges the window by them.
SLOT, GAP, EDGE, SMALL = 72, 10, 10, 60


def look(name, **more):
    return f"({', '.join([f'look: {name}'] + [f'{key}: {value}' for key, value in more.items()])})"


def words(text, size, align="Left", **more):
    fields = [f"text: {json.dumps(text)}", f"size: {size}", f"align: {align}"]
    return f"({', '.join(fields + [f'{key}: {value}' for key, value in more.items()])})"


def icon(name, size, **more):
    fields = [f"name: {json.dumps(name)}", f"size: {size}"]
    return f"({', '.join(fields + [f'{key}: {value}' for key, value in more.items()])})"


def slot():
    return prefab(
        part("Slot", UiElement=f"(size: ({SLOT}, {SLOT}))", UiStyle=look("Field"), UiButton="()", UiToggle="()"),
        part("Picture", UiElement="(position: (0, -5))", UiIcon=icon("", 34, filled="true")),
        part("Count", UiElement="(anchor: BottomRight, position: (-7, -3))", UiStyle=look("Text"), UiText=words("", 20, "Right")),
        part("Key", UiElement="(anchor: TopLeft, position: (7, 3))", UiStyle=look("Note"), UiText=words("", 16)),
    )


def screen():
    parts = []

    def add(name, parent=None, **components):
        parts.append(part(name, parent or 0, **components))
        return len(parts) - 1

    def button(name, parent, kind, picture):
        add(name, parent, UiElement="(size: (0, 52), padding: (14, 0))", UiStyle=look(kind), UiButton="(enabled: false)",
            UiText=words(name, 24, "Center"), UiIcon=icon(picture, 26, gap=10))

    add("Inventory screen", UiElement="(fill: (1, 1))")
    bar = add("Bar", UiElement="(anchor: Bottom, position: (0, -16))", UiList="(direction: Right, gap: 8)")
    add("Bar slots", bar, UiElement="()", UiList="(direction: Right, gap: 8)")
    # Keys and gamepads have a button of their own for it.
    bag = add("Open", bar, UiElement=f"(size: ({SMALL}, {SMALL}))", UiStyle=look("Secondary"), UiButton="(keyboard: false)",
              UiIcon=icon("backpack", 32))
    add("Key", bag, UiElement="(anchor: TopLeft, position: (6, 2))", UiStyle=look("Note"), UiText=words("", 15))
    add("Note", UiElement="(anchor: Bottom, position: (0, -96), visible: false)", UiFade="(seconds: 0.15, from: (0, 8))",
        UiText=words("", 24, "Center", outline=2))

    window = add("Window", UiElement="(size: (862, 580), padding: (28, 24), order: 10, visible: false)", UiStyle=look("Window"),
                 UiWindow="()", UiFade="(seconds: 0.12)")
    add("Title", window, UiElement="(anchor: TopLeft, size: (-64, 48), fill: (1, 0))", UiStyle=look("Title"), UiText=words("Inventory", 34))
    content = add("Content", window, UiElement="(anchor: Bottom, size: (0, -64), fill: (1, 1))", UiScroll="()",
                  UiList="(direction: Right, gap: 24, align: Start)")
    left = add("Left", content, UiElement="(size: (502, 437))", UiList="(gap: 10, align: Start)")
    grid = {"UiList": f"(direction: Right, gap: {GAP}, align: Start, wrap: true)"}
    add("Slots", left, UiElement=f"(size: (502, 256), padding: ({EDGE}, {EDGE}))", UiStyle=look("Inset"), UiScroll="()", **grid)
    add("Quick title", left, UiElement="()", UiStyle=look("Note"), UiText=words("Quick bar", 20))
    add("Quick slots", left, UiElement=f"(size: (502, 92), padding: ({EDGE}, {EDGE}))", UiStyle=look("Inset"), **grid)
    # Which keys or buttons do what. The script writes them, for what the player uses.
    keys = add("Help", left, UiElement="(size: (0, 32))", UiList="(direction: Right, gap: 18)")
    for number in range(1, 5):
        one = add(f"Help {number}", keys, UiElement="()", UiList="(direction: Right, gap: 8)")
        add("Key", one, UiElement="(padding: (9, 3))", UiStyle=look("Field"), UiText=words("", 17, "Center"))
        add("What", one, UiElement="()", UiStyle=look("Note"), UiText=words("", 18))
    add("Finger help", keys, UiElement="(visible: false)", UiStyle=look("Note"), UiText=words("Pull a stack to another slot to move it", 18))

    details = add("Details", content, UiElement="(size: (280, 437), padding: (20, 20))", UiStyle=look("Inset"),
                  UiList="(gap: 12, align: Stretch)")
    add("Item picture", details, UiElement="(size: (0, 72))", UiIcon=icon("", 64, filled="true"))
    add("Item name", details, UiElement="()", UiStyle=look("Title"), UiText=words("", 26, "Center"))
    add("About", details, UiElement="(size: (0, 76))", UiStyle=look("Note"), UiText=words("", 20, "Top"))
    # Below each other, or in a row where the window is narrow.
    actions = add("Actions", details, UiElement="(size: (0, 180))", UiList="(gap: 12, align: Stretch)")
    button("Use", actions, "Primary", "hand")
    button("Split", actions, "Secondary", "arrows-split")
    button("Drop", actions, "Outlined", "arrow-line-down")

    # Last, so that keys and gamepads begin with the first slot.
    add("Close", window, UiElement="(anchor: TopRight, position: (8, 0), size: (48, 48))", UiStyle=look("Plain"), UiButton="()",
        UiIcon=icon("x", 26), UiOpen="(closes: true)", UiHint='(text: "Close")')
    # Follows the mouse while a stack is pulled.
    add("Pulled", UiElement="(anchor: TopLeft, order: 20, visible: false)", UiIcon=icon("", 44, filled="true", outline=2))
    return prefab(*parts)


def values(**fields):
    """Fields of a script that differ from what the script says."""
    def one(value):
        if isinstance(value, bool):
            return f"Bool({str(value).lower()})"
        if isinstance(value, (int, float)):
            return f"Number({float(value)})"
        if isinstance(value, tuple):
            return f"Vector(({', '.join(map(str, value))}))"
        return f"Text({json.dumps(value)})"
    return ", ".join(f"{json.dumps(key)}: {one(value)}" for key, value in fields.items())


RED, GREEN, GOLD, BROWN, STEEL, ORANGE = (
    (0.62, 0.05, 0.06), (0.09, 0.32, 0.09), (0.55, 0.27, 0.02), (0.4, 0.17, 0.06), (0.2, 0.25, 0.32), (0.7, 0.2, 0.02))
# The first ones to try it with. Every game has its own.
ITEMS = {
    "Healing potion": dict(about="Warm, red and far too sweet.", icon="flask", color=RED, most=5, does="heal", amount=25, model="potion"),
    "Bread": dict(about="A little dry, but it fills.", icon="bread", color=GOLD, most=10, does="heal", amount=5, model="bread"),
    "Herb": dict(about="Smells of the forest after rain.", icon="plant", color=GREEN, most=20, model="herb"),
    "Log": dict(about="Good for a fire or a fence.", icon="tree", color=BROWN, most=20, model="log"),
    "Torch": dict(about="Light for dark places. It lasts.", icon="flame", color=ORANGE, most=1, does="light", used_up=False, model="torch"),
    "Old key": dict(about="It has to fit somewhere.", icon="key", color=STEEL, most=1, model="key"),
}
MATERIALS = {
    "red": lit((0.6, 0.02, 0.03), 0, 0.15), "cork": lit((0.35, 0.17, 0.07), 0, 0.9), "crust": lit((0.45, 0.2, 0.05), 0, 0.85),
    "leaf": lit((0.07, 0.25, 0.05), 0, 0.8), "bark": lit((0.16, 0.08, 0.035), 0, 0.95), "wood": lit((0.5, 0.3, 0.13), 0, 0.8),
    "iron": lit((0.35, 0.38, 0.42), 1, 0.35), "ember": lit((1, 0.35, 0.05), 0, 0.6, (3, 0.9, 0.12)), "cloth": lit((0.3, 0.2, 0.11), 0, 0.95),
}


def shape(name, form, material, at, size, turn=None):
    return part(name, at=at, scale=size, turn=turn, MeshRenderer=mesh(form, f"{HOME}/{material}.material.ron"))


# What lies on the ground, made of the shapes that come with the engine.
MODELS = {
    "potion": [
        shape("Bottle", "sphere", "red", (0, 0.2, 0), (0.34, 0.34, 0.34)), shape("Neck", "cylinder", "red", (0, 0.4, 0), (0.11, 0.14, 0.11)),
        shape("Cork", "cylinder", "cork", (0, 0.5, 0), (0.13, 0.08, 0.13))],
    "bread": [
        shape("Loaf", "sphere", "crust", (0, 0.15, 0), (0.6, 0.27, 0.3)),
        shape("Cut", "cube", "wood", (-0.1, 0.27, 0), (0.03, 0.03, 0.18), around_y(25)),
        shape("Second cut", "cube", "wood", (0.08, 0.27, 0), (0.03, 0.03, 0.18), around_y(25))],
    "herb": [
        shape("Stem", "cylinder", "leaf", (0, 0.2, 0), (0.03, 0.4, 0.03)),
        shape("Leaf", "sphere", "leaf", (0.12, 0.26, 0), (0.24, 0.05, 0.12), around_z(30)),
        shape("Second leaf", "sphere", "leaf", (-0.12, 0.33, 0), (0.24, 0.05, 0.12), around_z(-30)),
        shape("Top leaf", "sphere", "leaf", (0.03, 0.46, 0), (0.08, 0.2, 0.05))],
    "log": [
        shape("Trunk", "cylinder", "bark", (0, 0.16, 0), (0.28, 0.7, 0.28), around_z(90)),
        shape("Cut wood", "cylinder", "wood", (0, 0.16, 0), (0.23, 0.72, 0.23), around_z(90))],
    "torch": [
        shape("Handle", "cylinder", "wood", (0, 0.25, 0), (0.07, 0.5, 0.07)), shape("Head", "sphere", "ember", (0, 0.56, 0), (0.16, 0.22, 0.16))],
    "key": [
        shape("Ring", "ring", "iron", (0, 0.42, 0), (0.2, 0.2, 0.3)), shape("Stem", "cylinder", "iron", (0, 0.2, 0), (0.045, 0.3, 0.045)),
        shape("Bit", "cube", "iron", (0.055, 0.09, 0), (0.1, 0.04, 0.03)), shape("Second bit", "cube", "iron", (0.045, 0.16, 0), (0.08, 0.035, 0.03))],
    # For everything that has no model of its own.
    "pickup": [
        shape("Bag", "sphere", "cloth", (0, 0.19, 0), (0.42, 0.38, 0.38)), shape("Knot", "cylinder", "cork", (0, 0.38, 0), (0.13, 0.05, 0.13)),
        shape("Top", "sphere", "cloth", (0, 0.44, 0), (0.18, 0.12, 0.18))],
}


def items():
    parts = [part("Items")]
    for name, fields in ITEMS.items():
        fields = {**fields, "pickup": f"{HOME}/{fields['model']}.prefab.ron"}
        del fields["model"]
        parts.append(part(name, Scripts=script(ENTRY, "item", values(**fields))))
    return prefab(*parts)


def inventory(ending):
    """The inventory with a few things around it to pick up. Without them it is only the first object."""
    first = [part("Inventory", Scripts=f'[(file: "{HOME}/inventory.{ending}")]')]
    if ending != "lua":
        # The library names the one that it adds "Inventory". This one is dragged into the scene and gets the name of its
        # file, but the pickups look for "Inventory".
        first = [part("Inventory in TypeScript"), part("Inventory", 0, Scripts=f'[(file: "{HOME}/inventory.{ending}")]')]
    around = [("potion", -1.2, 0.2), ("bread", -0.6, 0.9), ("herb", 0.2, 0.3), ("log", 0.9, 1.0), ("torch", 1.3, 0.1), ("key", 0.3, 1.5),
              ("potion", -1.4, 1.5)]
    return prefab(*first, *(part(f"{name} {index + 1}".capitalize(), at=(x, 0, z), prefab=f"{HOME}/{name}.prefab.ron")
                           for index, (name, x, z) in enumerate(around)))


def prefabs():
    """The texts that belong to it, by the names of their files."""
    files = {f"{name}.material.ron": text for name, text in MATERIALS.items()}
    for name, shapes in MODELS.items():
        item = next((item for item, fields in ITEMS.items() if fields["model"] == name), None)
        count = {"herb": 3, "log": 4, "bread": 2}.get(name, 1)
        fields = values(item=item, count=count) if item else ""
        files[f"{name}.prefab.ron"] = prefab(part(name.capitalize(), Scripts=script(ENTRY, "pickup", fields)), *shapes)
    files.update({
        "inventory.prefab.ron": inventory("lua"), "inventory-typescript.prefab.ron": inventory("ts"), "items.prefab.ron": items(),
        "screen.prefab.ron": screen(), "slot.prefab.ron": slot(),
        "sign.prefab.ron": prefab(part("Sign", UiElement="(follow: true)", UiIcon=icon("", 40, filled="true", outline=2))),
    })
    return files


def files():
    # C# can reach all files of a computer, so the library takes none. Those are only in this repository.
    scripts = {file.name: file for file in sorted(HERE.iterdir()) if file.suffix in (".lua", ".ts")}
    return {**prefabs(), **scripts}


def write():
    for name, text in prefabs().items():
        (HERE / name).write_text(text, encoding="utf8", newline="\n")


if __name__ == "__main__":
    write()
