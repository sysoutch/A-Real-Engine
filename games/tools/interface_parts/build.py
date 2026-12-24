"""Writes the scene of games/interface_parts: every ready-made part of the
interface, in every state. Run it after a part was added or renamed:

    python games/tools/interface_parts/build.py
"""

from pathlib import Path

SCENE = Path(__file__).parents[2] / "interface_parts/scenes/parts.scene.ron"
THEMES = ["Midnight", "Daylight", "Candy", "Terminal", "Parchment", "Contrast"]
SIDE = 28  # empty space at the sides of the screen
objects = []


def text(value):
    return '"' + value.replace("\\", "\\\\").replace('"', '\\"') + '"'


def add(name, parent=None, prefab=None, **components):
    objects.append((name, parent, prefab, components))
    return len(objects) - 1


def look(name, **more):
    fields = [f"look: {name}"] + [f"{key}: {value}" for key, value in more.items()]
    return f"({', '.join(fields)})"


def words(value, size=24, align="Center"):
    return f"(text: {text(value)}, size: {size}, align: {align})"


# ------------------------------------------------------------------ the screen

add("Camera", Camera="(projection: Orthographic(height: 10.0), sky: false, clear: Some((0.0, 0.0, 0.0, 1.0)))")
root = add("Gallery", UiElement="(fill: (1.0, 1.0))", Scripts='[(file: "scripts/gallery.lua")]')
add("Ground", root, UiElement="(size: (60.0, 60.0), fill: (1.0, 1.0))", UiStyle=look("Panel"))
wide = -2.0 * SIDE

head = add("Head", root, UiElement=f"(anchor: Top, position: (0.0, 20.0), size: ({wide}, 60.0), fill: (1.0, 0.0))")
add("Title", head, UiElement="(anchor: Left)", UiStyle=look("Title"), UiText=words("Interface parts", 40, "Left"))
add(
    "Theme",
    head,
    "ui choice list",
    UiElement="(anchor: Right, size: (250.0, 58.0), padding: (18.0, 0.0))",
    UiChoice=f"(options: [{', '.join(map(text, THEMES))}], chosen: 0, list: true)",
    UiHint='(text: "The theme of all parts")',
)

PAGES = ["Buttons", "Settings", "Show", "Boxes", "States"]
row = add(
    "Tab row",
    root,
    UiElement=f"(anchor: Top, position: (0.0, 92.0), size: ({wide}, 60.0), fill: (1.0, 0.0))",
    UiList="(direction: Right, gap: 0.0)",
)
pages = {}
for index, page in enumerate(PAGES):
    add(
        page,
        row,
        UiElement=f"(size: (0.0, 60.0), fill: ({1 / len(PAGES)}, 0.0))",
        UiStyle=look("Tab"),
        UiText=words(page),
        UiButton="()",
        UiToggle=f"(on: {str(index == 0).lower()}, one_of_many: true, shows: {text(page + ' page')})",
    )
for page in PAGES:
    pages[page] = add(
        page + " page",
        root,
        UiElement=f"(anchor: Bottom, position: (0.0, -52.0), size: ({wide + 24}, -204.0), fill: (1.0, 1.0), padding: (12.0, 20.0))",
        UiScroll="()",
        UiList="(direction: Right, gap: 28.0, align: Start, wrap: true)",
    )
foot = add(
    "Foot",
    root,
    UiElement=f"(anchor: Bottom, size: ({wide}, 52.0), fill: (1.0, 0.0))",
    UiStyle=look("Note"),
    UiText=words("Nothing was pressed yet", 22, "Left"),
)


def card(page, name, width=280.0, gap=10.0):
    """A place for one part, with its name above."""
    size = f"size: ({width}, 0.0)" if width else "fill: (1.0, 0.0)"
    place = add(name + " card", pages[page], UiElement=f"({size})", UiList=f"(gap: {gap}, align: Start)")
    add("Name", place, UiElement="()", UiStyle=look("Note"), UiText=words(name, 21, "Left"))
    return place


def part(page, name, width=280.0, **changes):
    add(name, card(page, name, width), "ui " + name.lower(), **changes)


# ------------------------------------------------------------------- the parts

for name in ["Main button", "Button", "Outlined button", "Plain button", "Danger button"]:
    part("Buttons", name)
part("Buttons", "Big button", 340.0)
part("Buttons", "Small button")
icons = card("Buttons", "Icon button")
line = add("Icons", icons, UiElement="()", UiList="(direction: Right, gap: 12.0)")
for kind, icon, hint in [
    ("Primary", "play", "Go on"),
    ("Secondary", "gear", "Settings"),
    ("Outlined", "question", "What is this?"),
    ("Plain", "x", "Close"),
]:
    add(
        f"Icon {icon}",
        line,
        "ui icon button",
        UiStyle=look(kind),
        UiIcon=f"(name: {text(icon)}, size: 32.0)",
        UiHint=f"(text: {text(hint)})",
    )

part("Settings", "Switch", UiElement="(size: (280.0, 56.0))")
part("Settings", "Checkbox")
part("Settings", "Options")
part("Settings", "Slider", UiElement="(size: (280.0, 50.0), padding: (18.0, 19.0))")
part("Settings", "Choice list", UiElement="(size: (280.0, 60.0), padding: (18.0, 0.0))")
part("Settings", "Stepper", UiElement="(size: (280.0, 60.0), padding: (18.0, 0.0))")
part("Settings", "Text field", UiElement="(size: (280.0, 60.0), padding: (18.0, 0.0))")
part("Settings", "Search field", UiElement="(size: (280.0, 60.0), padding: (18.0, 0.0))")
for name, kind, hint in [("Number field", "Number", "0"), ("Password field", "Secret", "Password")]:
    add(
        name,
        card("Settings", name),
        "ui text field",
        UiElement="(size: (280.0, 60.0), padding: (18.0, 0.0))",
        UiField=f"(hint: {text(hint)}, kind: {kind}, longest: 16)",
    )

part("Show", "Title")
part("Show", "Label")
part("Show", "Progress bar", UiElement="(size: (280.0, 20.0), padding: (3.0, 3.0))")
part("Show", "Health bar", 360.0)
part("Show", "Hint")
fade = card("Show", "Fades in and out")
add(
    "Fade",
    fade,
    "ui button",
    UiElement="(size: (230.0, 60.0))",
    UiText=words("Show and hide", 24),
    UiToggle="(on: true, shows: \"Faded\")",
)
add("Faded", fade, UiElement="(size: (230.0, 60.0))", UiStyle=look("Inset"), UiText=words("Here I am", 24), UiFade="(seconds: 0.4)")

windows = card("Boxes", "Windows")
OPENS = {
    "Dialog": "(size: (560.0, 0.0), padding: (36.0, 32.0), order: 10, visible: false)",
    "Window": "(size: (560.0, 380.0), padding: (28.0, 24.0), order: 9, visible: false)",
    "Main menu": "",
    "Pause menu": "",
    "Settings window": "",
}
for name in OPENS:
    add(
        "Open " + name.lower(),
        windows,
        "ui button",
        UiElement="(size: (280.0, 60.0))",
        UiText=words(name, 24),
        UiOpen=f"(opens: {text(name)})",
    )
part("Boxes", "Panel", 420.0)
part("Boxes", "Scroll list", 420.0)
part("Boxes", "Tabs", 560.0)

# ------------------------------------------------------------------ the states

STATES = [("Normal", "Own"), ("Hovered", "Hovered"), ("Pressed", "Pressed"), ("Chosen", "Chosen"), ("Disabled", "Own")]


def states(name, prefab, kind, size, **more):
    place = card("States", name, 0)
    line = add("Row", place, UiElement="(fill: (1.0, 0.0))", UiList="(direction: Right, gap: 16.0, wrap: true, align: Center)")
    for state, showing in STATES:
        given = {key: value.replace("STATE", state) for key, value in more.items()}
        add(
            f"{name}, {state.lower()}",
            line,
            prefab,
            UiElement=f"(size: ({size[0]}, {size[1]}), padding: (16.0, {19.0 if kind == 'Slider' else 0.0}))",
            UiStyle=look(kind, showing=showing),
            UiButton=f"(enabled: {str(state != 'Disabled').lower()})",
            **given,
        )


CELL = (196.0, 60.0)
for name, kind in [
    ("Main button", "Primary"),
    ("Button", "Secondary"),
    ("Outlined button", "Outlined"),
    ("Plain button", "Plain"),
    ("Danger button", "Danger"),
]:
    states(name, "ui button", kind, CELL, UiText=words("STATE"))
states("Tab, off", "ui button", "Tab", CELL, UiText=words("STATE"), UiToggle="(on: false)")
states("Tab, on", "ui button", "Tab", CELL, UiText=words("STATE"), UiToggle="(on: true)")
states("Row of a list, off", "ui button", "Item", CELL, UiText=words("STATE", 24, "Left"), UiToggle="(on: false)")
states("Row of a list, on", "ui button", "Item", CELL, UiText=words("STATE", 24, "Left"), UiToggle="(on: true)")
states("Switch, on", "ui switch", "Text", CELL)
states("Switch, off", "ui switch", "Text", CELL, UiToggle="(on: false)")
states("Checkbox, on", "ui checkbox", "Text", (0.0, 52.0))
states("Checkbox, off", "ui checkbox", "Text", (0.0, 52.0), UiToggle="(on: false)")
states("Slider", "ui slider", "Slider", (196.0, 50.0))
states("Choice list", "ui choice list", "Field", CELL)
states("Stepper", "ui stepper", "Secondary", CELL)
states("Text field", "ui text field", "Field", CELL, UiText=words("STATE", 24, "Left"))
states("Empty text field", "ui text field", "Field", CELL)

# ----------------------------------------------------------------- the windows

for name, place in OPENS.items():
    place = place or {
        "Main menu": "(size: (440.0, 0.0), padding: (40.0, 36.0), order: 10, visible: false)",
        "Pause menu": "(fill: (1.0, 1.0), order: 10, visible: false)",
        "Settings window": "(size: (640.0, 620.0), padding: (36.0, 30.0), order: 11, visible: false)",
    }[name]
    # A main menu has no ground of its own, because it is in front of a game.
    more = {"UiWindow": "(shade: (0.0, 0.0, 0.0, 0.9))"} if name == "Main menu" else {}
    add(name, root, "ui " + name.lower(), UiElement=place, **more)

lines = ["(", "    version: 1,", "    entities: ["]
for name, parent, prefab, components in objects:
    lines += ["        (", f"            name: Some({text(name)}),"]
    if parent is not None:
        lines.append(f"            parent: Some({parent}),")
    if prefab:
        lines.append(f"            prefab: Some({text(prefab)}),")
    lines.append("            components: {")
    lines += [f"                {text(key)}: {value}," for key, value in components.items()]
    lines += ["            },", "        ),"]
lines += ["    ],", ")", ""]
SCENE.write_text("\n".join(lines), encoding="utf-8", newline="\n")
print(f"{len(objects)} objects")
