"""Makes games/hybrid from the game type Hybrid of the editor.

    cargo run -p real_editor -- --shot <folder> "hybrid project"
    python games/tools/hybrid/build.py <folder>

The world, its looks and its cameras come from there as they are. This adds what makes a
whole game of it: a menu for pauses, music, coins that change the look, and an end. Change
the game type in crates/real_editor/src/templates/games/hybrid.rs or the scripts here,
never the files this writes. `node games/tools/music.mjs hybrid` makes the music."""
import re
import shutil
import sys
from pathlib import Path

HERE = Path(__file__).parent
GAME = HERE.parents[1] / "hybrid"
made = Path(sys.argv[1]) / "project"
assert (made / "project.ron").exists(), f"no project in {made}"

# Everything but the music, and what only an assistant reads.
for folder in ("images", "levels", "materials", "scenes", "scripts", "terrain", "tiles"):
    shutil.rmtree(GAME / folder, ignore_errors=True)
    shutil.copytree(made / folder, GAME / folder)
for script in (HERE / "scripts").glob("*.lua"):
    shutil.copy(script, GAME / "scripts" / script.name)


def change(path, *changes):
    text = (GAME / path).read_text(encoding="utf-8")
    for old, new in changes:
        assert text.count(old) == 1, (path, old, text.count(old))
        text = text.replace(old, new)
    (GAME / path).write_text(text, encoding="utf-8", newline="\n")


(GAME / "project.ron").write_text("""(
    name: "Hybrid",
    main_scene: "scenes/main.scene.ron",
    pixel_art: false,
    two_d: false,
    platforms: [Desktop, Web, Mobile],
)
""", encoding="utf-8", newline="\n")

# ---------------------------------------------------------------- scripts

change("scripts/controls.lua",
       ("local Controls = { held = {}, tapped = {} }", "local Controls = { paused = false, held = {}, tapped = {} }"),
       ("function Controls.move()\n", "function Controls.move()\n\tif Controls.paused then\n\t\treturn vec()\n\tend\n"),
       ("function Controls.jump()\n", "function Controls.jump()\n\tif Controls.paused then\n\t\treturn false\n\tend\n"),
       ("function Controls.look()\n", "function Controls.look()\n\tif Controls.paused then\n\t\treturn vec()\n\tend\n"))
# The menu catches the mouse and lets it go.
for name in ("orbit", "first_person"):
    path = f"scripts/{name}.lua"
    text = (GAME / path).read_text(encoding="utf-8")
    text, found = re.subn(r'\tif input\.key_pressed\("escape"\) then.*?input\.lock_mouse\(not self\.free\)\n\n', "", text, flags=re.S)
    assert found == 1, path
    text = text.replace("Click to catch the mouse, press Escape to let it go.", "pause.lua catches the mouse and lets it go.")
    (GAME / path).write_text(text, encoding="utf-8", newline="\n")
change("scripts/hybrid.lua", ("function Hybrid:update()\n", """function Hybrid:next_look()
	self.look = after(LOOKS, self.look, function()
		return true
	end)
	self:show()
end

function Hybrid:update()
"""), ("""		self.look = after(LOOKS, self.look, function()
			return true
		end)
		self:show()
	elseif""", "		self:next_look()\n	elseif"),
       ("\t\t-- A view that turns with the mouse catches it again by itself.\n\t\tinput.lock_mouse(false)\n", ""))

# ---------------------------------------------------------------- the scene

path = GAME / "scenes/main.scene.ron"
scene = path.read_text(encoding="utf-8")
names = re.findall(r'^            name: Some\("(.*?)"\),$', scene, flags=re.M)
screen = names.index("Interface")
interface = '''            name: Some("Interface"),
            components: {
                "UiElement": (fill: (1, 1)),
'''
assert scene.count(interface) == 1
scene = scene.replace(interface, interface + '                "Scripts": [(file: "scripts/pause.lua"), (file: "scripts/interface.lua")],\n')
keys = "Look: Mouse (click to catch it, Escape lets go)"
assert scene.count(keys) == 1
scene = scene.replace(keys, "Look: Mouse").replace("\\nCamera: V", "\\nCamera: V\\nPause: P or Escape")

count = len(names)
added = []


def thing(name, parent, components):
    """Adds an object and returns its number."""
    lines = "".join(f'                "{kind}": {value},\n' for kind, value in components.items())
    added.append(f'        (\n            name: Some("{name}"),\n            parent: Some({parent}),\n            components: {{\n{lines}            }},\n        ),\n')
    return count + len(added) - 1


def button(name, parent, icon, first=False):
    back, ink = ("(1, 0.62, 0.12, 1)", "(0.05, 0.02, 0, 1)") if first else ("(0.06, 0.075, 0.11, 1)", "(1, 1, 1, 1)")
    thing(name, parent, {
        "UiElement": "(size: (0, 60))",
        "UiPanel": f"(color: {back}, corner: 16)",
        "UiText": f'(text: "{name}", size: 24, color: {ink})',
        "UiIcon": f'(name: "{icon}", filled: true, size: 24, gap: 12, color: {ink})',
        "UiButton": "(hover_color: (1, 1, 1, 0.2), pressed_color: (0, 0, 0, 0.2))",
    })


CARD = "(color: (0.012, 0.018, 0.032, 0.94), corner: 24, border: 2, border_color: (1, 1, 1, 0.08))"
thing("Pause", screen, {
    "UiElement": "(anchor: TopRight, position: (-24, 20), size: (56, 56))",
    "UiPanel": "(color: (0.02, 0.03, 0.05, 0.6), corner: 28)",
    "UiIcon": '(name: "pause", filled: true, size: 26)',
    "UiButton": "(keyboard: false)",
})
won = thing("Won", screen, {
    "UiElement": "(anchor: Center, position: (0, -105), size: (340, 0), padding: (28, 24), visible: false)",
    "UiPanel": CARD,
    "UiList": "(gap: 12, align: Stretch)",
})
thing("Won title", won, {"UiElement": "()", "UiText": '(text: "You made it!", size: 40, color: (1, 0.72, 0.15, 1))'})
thing("Won text", won, {"UiElement": "(padding: (0, 4))", "UiText": '(text: "All coins", size: 24)'})
button("Play again", won, "arrow-counter-clockwise", first=True)
menu = thing("Pause menu", screen, {
    "UiElement": "(fill: (1, 1), visible: false)",
    "UiPanel": "(color: (0, 0.005, 0.02, 0.6))",
})
card = thing("Pause card", menu, {
    "UiElement": "(anchor: Center, position: (0, 40), size: (340, 0), padding: (28, 26))",
    "UiPanel": CARD,
    "UiList": "(gap: 12, align: Stretch)",
})
thing("Paused", card, {"UiElement": "(padding: (0, 6))", "UiText": '(text: "Paused", size: 40)'})
button("Continue", card, "play", first=True)
button("Start again", card, "arrow-counter-clockwise")
button("Quit", card, "sign-out")

end = scene.rindex("    ],\n)")
scene = scene[:end] + "".join(added) + scene[end:]


def last(text, name):
    """Puts an object, with all inside of it, behind the others, so that it is drawn over them. The
    numbers of the parents follow."""
    start = text.index("    entities: [\n") + len("    entities: [\n")
    stop = text.rindex("    ],\n)")
    parts = re.findall(r"        \(\n.*?\n        \),\n", text[start:stop], flags=re.S)
    assert "".join(parts) == text[start:stop]
    up = [int(found[1]) if (found := re.search(r"\n            parent: Some\((\d+)\)", part)) else None for part in parts]
    first = next(at for at, part in enumerate(parts) if part.startswith(f'        (\n            name: Some("{name}"),'))
    moved = {first}
    for at, parent in enumerate(up):
        if parent in moved:
            moved.add(at)
    order = [at for at in range(len(parts)) if at not in moved] + sorted(moved)
    now = {old: new for new, old in enumerate(order)}
    parts = [parts[at] if up[at] is None else parts[at].replace(f"parent: Some({up[at]})", f"parent: Some({now[up[at]]})", 1) for at in order]
    return text[:start] + "".join(parts) + text[stop:]


# Looks and cameras can be chosen in the pause too.
scene = last(scene, "Choices")
path.write_text(scene, encoding="utf-8", newline="\n")

files = sorted(file.relative_to(GAME).as_posix() for file in GAME.rglob("*") if file.is_file())
listed = "".join(f'    "{file}",\n' for file in files)
code = HERE.parents[2] / "crates/real_demos/src/hybrid.rs"
if code.exists():
    text = re.sub(r"(= project!\[\n).*?(\];)", lambda found: found[1] + listed + "];", code.read_text(encoding="utf-8"), count=1, flags=re.S)
    code.write_text(text, encoding="utf-8", newline="\n")
print(f"wrote {GAME.name} with {len(files)} files, {sum((GAME / file).stat().st_size for file in files) / 1e6:.1f} MB")
